// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tests für Abonnements (webcal) und den Nextcloud Login Flow v2 (wiremock).

use std::time::Duration;

use mk_core::settings::Settings;
use mk_core::store::{AccountKind, Store};
use mk_sync::{nextcloud, webcal};
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn settings() -> Settings {
    let mut s = Settings::default();
    s.sync.http_erlauben = vec!["127.0.0.1".into()];
    s
}

fn feed(extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Feiertage//DE\r\nX-WR-CALNAME:Feiertage Schweiz\r\nREFRESH-INTERVAL;VALUE=DURATION:P1D\r\nCOLOR:crimson\r\n\
BEGIN:VEVENT\r\nUID:neujahr\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20270101\r\nSUMMARY:Neujahr\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:ostern\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20270328\r\nSUMMARY:Ostern\r\nEND:VEVENT\r\n{extra}END:VCALENDAR\r\n"
    )
}

#[tokio::test]
async fn webcal_subscription_lifecycle() {
    let server = MockServer::start().await;
    let store = Store::open_in_memory().unwrap();
    let url = format!("{}/feiertage.ics", server.uri());
    let acc = store.add_account(AccountKind::Webcal, "Abo", json!({"url": url, "refresh_min": 60})).unwrap();

    Mock::given(method("GET"))
        .and(path("/feiertage.ics"))
        .respond_with(ResponseTemplate::new(200).insert_header("ETag", "\"v1\"").insert_header("Last-Modified", "Tue, 22 Dec 2026 10:00:00 GMT").set_body_raw(feed(""), "text/calendar"))
        .expect(1)
        .mount(&server)
        .await;
    let rep = webcal::sync_account(&store, &acc, &settings()).await.unwrap();
    assert_eq!(rep.downloaded, 2);
    let cals = store.calendars_of(&acc.id).unwrap();
    assert_eq!(cals.len(), 1);
    let cal = &cals[0];
    assert_eq!(cal.remote_id, "feed");
    assert_eq!(cal.name, "Feiertage Schweiz");
    assert_eq!(cal.color, "#dc143c");
    assert!(cal.readonly);
    assert!(store.item_by_remote(&cal.id, "neujahr").unwrap().is_some());
    // Schreibschutz greift
    let it = store.item_by_remote(&cal.id, "ostern").unwrap().unwrap();
    assert!(store.delete_local(&it.id).is_err());

    // REFRESH-INTERVAL (1 Tag) > refresh_min (60) → noch nicht fällig, keine Anfrage
    let acc2 = store.account(&acc.id).unwrap();
    assert_eq!(webcal::refresh_minutes(&acc2), 24 * 60);
    assert!(!webcal::due(&acc2));
    let rep = webcal::sync_account(&store, &acc2, &settings()).await.unwrap();
    assert_eq!(rep, Default::default());
    server.verify().await;

    // Fällig machen: 304 mit bedingter Anfrage
    let mut a = store.account(&acc.id).unwrap();
    a.state["last_fetch"] = json!(0);
    store.update_account(&a).unwrap();
    server.reset().await;
    Mock::given(method("GET"))
        .and(header("If-None-Match", "\"v1\""))
        .and(wiremock::matchers::header_regex("If-Modified-Since", "^Tue, 22 Dec 2026 10:00:00 GMT$"))
        .respond_with(ResponseTemplate::new(304))
        .expect(1)
        .mount(&server)
        .await;
    let rep = webcal::sync_account(&store, &store.account(&acc.id).unwrap(), &settings()).await.unwrap();
    assert_eq!(rep.downloaded, 0);
    assert!(!webcal::due(&store.account(&acc.id).unwrap()));
    server.verify().await;

    // Geändert: Ostern weg, neuer Eintrag, Name vom Nutzer bleibt
    let mut c = store.calendar(&cal.id).unwrap();
    c.name = "Meine Feiertage".into();
    store.update_calendar(&c).unwrap();
    let mut a = store.account(&acc.id).unwrap();
    a.state["last_fetch"] = json!(0);
    store.update_account(&a).unwrap();
    server.reset().await;
    let changed = feed("BEGIN:VEVENT\r\nUID:weihnachten\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20271225\r\nSUMMARY:Weihnachten\r\nEND:VEVENT\r\n").replace(
        "BEGIN:VEVENT\r\nUID:ostern\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20270328\r\nSUMMARY:Ostern\r\nEND:VEVENT\r\n",
        "",
    );
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).insert_header("ETag", "\"v2\"").set_body_raw(changed, "text/calendar")).mount(&server).await;
    let rep = webcal::sync_account(&store, &store.account(&acc.id).unwrap(), &settings()).await.unwrap();
    assert_eq!(rep.downloaded, 1, "nur Weihnachten ist neu");
    assert_eq!(rep.deleted_local, 1);
    assert!(store.item_by_remote(&cal.id, "ostern").unwrap().is_none());
    assert!(store.item_by_remote(&cal.id, "weihnachten").unwrap().is_some());
    assert_eq!(store.calendar(&cal.id).unwrap().name, "Meine Feiertage");
    assert_eq!(store.account(&acc.id).unwrap().state["etag"], "\"v2\"");
}

#[tokio::test]
async fn webcal_rejects_invalid_and_http() {
    let server = MockServer::start().await;
    let store = Store::open_in_memory().unwrap();
    let acc = store.add_account(AccountKind::Webcal, "Abo", json!({"url": format!("{}/x.ics", server.uri())})).unwrap();
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_raw("<html>kein Kalender</html>", "text/html")).mount(&server).await;
    assert!(webcal::sync_account(&store, &acc, &settings()).await.is_err());
    assert!(store.calendars_of(&acc.id).unwrap().is_empty());
    // Ohne Erlaubnis kein http
    let err = webcal::sync_account(&store, &acc, &Settings::default()).await.unwrap_err();
    assert!(format!("{err}").contains("http://"));
}

#[tokio::test]
async fn nextcloud_login_flow_v2() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("POST"))
        .and(path("/index.php/login/v2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "poll": {"token": "poll-token-123", "endpoint": format!("{base}/login/v2/poll")},
            "login": format!("{base}/login/v2/flow/abc")
        })))
        .expect(1)
        .mount(&server)
        .await;
    // Erst 404 (noch nicht bestätigt), dann Erfolg
    Mock::given(method("POST"))
        .and(path("/login/v2/poll"))
        .and(body_string_contains("token=poll-token-123"))
        .respond_with(ResponseTemplate::new(404))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/login/v2/poll"))
        .and(body_string_contains("token=poll-token-123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"server": base, "loginName": "anna", "appPassword": "app-pw-xyz"})))
        .mount(&server)
        .await;

    let flow = nextcloud::start_login(&format!("{base}/index.php/apps/calendar/"), &settings()).await.unwrap();
    assert_eq!(flow.login_url, format!("{base}/login/v2/flow/abc"));
    assert!(!format!("{flow:?}").contains("poll-token-123"));
    assert_eq!(flow.poll().await.unwrap(), None);
    let (srv, user, pw) = flow.wait(Duration::from_millis(10)).await.unwrap();
    assert_eq!(srv, base);
    assert_eq!(user, "anna");
    assert_eq!(pw, "app-pw-xyz");
    assert_eq!(nextcloud::caldav_url(&srv), format!("{base}/remote.php/dav"));
    server.verify().await;

    Mock::given(method("DELETE"))
        .and(path("/ocs/v2.php/core/apppassword"))
        .and(header("OCS-APIREQUEST", "true"))
        .and(wiremock::matchers::basic_auth("anna", "app-pw-xyz"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    nextcloud::revoke_app_password(&srv, &user, &pw, &settings()).await.unwrap();
    server.verify().await;
}

#[tokio::test]
async fn nextcloud_login_rejects_foreign_endpoint() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("POST"))
        .and(path("/index.php/login/v2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "poll": {"token": "t", "endpoint": "http://evil.example.com/poll"},
            "login": format!("{base}/login/v2/flow/abc")
        })))
        .mount(&server)
        .await;
    let err = nextcloud::start_login(&base, &settings()).await.unwrap_err();
    assert!(format!("{err}").contains("anderen Server"), "{err}");
}

// ------------------------------------------------------------------ Weiterleitungen bei Abonnements

async fn abo_mit_weiterleitung(server: &MockServer, ziel: &str) -> (Store, anyhow::Result<mk_sync::SyncReport>) {
    server.reset().await;
    Mock::given(method("GET")).and(path("/start.ics")).respond_with(ResponseTemplate::new(302).insert_header("Location", ziel)).mount(server).await;
    Mock::given(method("GET"))
        .and(path("/ziel.ics"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(feed(""), "text/calendar"))
        .mount(server)
        .await;
    let store = Store::open_in_memory().unwrap();
    let acc = store.add_account(AccountKind::Webcal, "Abo", json!({"url": format!("{}/start.ics", server.uri())})).unwrap();
    let r = webcal::sync_account(&store, &acc, &settings()).await;
    (store, r)
}

#[tokio::test]
async fn webcal_weiterleitungen_sind_begrenzt() {
    let server = MockServer::start().await;
    let fremd = MockServer::start().await;
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_raw(feed(""), "text/calendar")).mount(&fremd).await;

    // Gleicher Server: erlaubt
    let (_, r) = abo_mit_weiterleitung(&server, "/ziel.ics").await;
    assert_eq!(r.unwrap().downloaded, 2);

    let port = fremd.address().port();
    for ziel in [
        format!("{}/x.ics", fremd.uri()),                  // anderer Server ohne TLS
        format!("https://127.0.0.1:{port}/x.ics"),         // lokale Adresse
        format!("https://[::1]:{port}/x.ics"),
        format!("https://[::ffff:127.0.0.1]:{port}/x.ics"),
        format!("https://localhost:{port}/x.ics"),         // Name, der auf eine lokale Adresse zeigt
        "https://192.168.1.1/x.ics".into(),
        "https://169.254.169.254/latest/meta-data".into(),
        "https://anna:geheim@example.org/x.ics".into(),    // Zugangsdaten in der Adresse
        "file:///etc/passwd".into(),
    ] {
        let beginn = std::time::Instant::now();
        let (store, r) = abo_mit_weiterleitung(&server, &ziel).await;
        let err = format!("{:#}", r.expect_err(&ziel));
        assert!(err.contains("Weiterleitung"), "{ziel}: {err}");
        assert!(!err.contains("geheim"), "{err}");
        assert!(beginn.elapsed() < Duration::from_secs(5), "{ziel}: ohne Wiederholungen ablehnen");
        assert!(store.calendars().unwrap().is_empty());
    }
    assert!(fremd.received_requests().await.unwrap().is_empty(), "keine Anfrage an den fremden Server");

    // Endlosschleife
    let (_, r) = abo_mit_weiterleitung(&server, "/start.ics").await;
    assert!(format!("{:#}", r.unwrap_err()).contains("Weiterleitung"));
    assert!(server.received_requests().await.unwrap().len() <= 6);
}
