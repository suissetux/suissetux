// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! CalDAV-Tests gegen einen simulierten Nextcloud-Server (wiremock, echte XML-Antworten
//! im Stil von sabre/dav). Kein echter Server, keine echten Zugangsdaten.

use mk_core::model;
use mk_core::settings::Settings;
use mk_core::store::{Account, AccountKind, Store};
use mk_sync::caldav;
use mk_sync::secrets::{MemorySecrets, SecretStore};
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const HOME: &str = "/remote.php/dav/calendars/anna/";
const PERSONAL: &str = "/remote.php/dav/calendars/anna/personal/";
const BDAY: &str = "/remote.php/dav/calendars/anna/contact_birthdays/";
const ABO: &str = "/remote.php/dav/calendars/anna/feiertage-abo/";
const TESTPW: &str = "test-app-passwort";

fn settings() -> Settings {
    let mut s = Settings::default();
    s.sync.http_erlauben = vec!["127.0.0.1".into()]; // wiremock läuft auf http://127.0.0.1
    s
}

fn ms(inner: &str, token: Option<&str>) -> String {
    let tok = token.map(|t| format!("<d:sync-token>{t}</d:sync-token>")).unwrap_or_default();
    format!(
        r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns">{inner}{tok}</d:multistatus>"#
    )
}

fn ok(href: &str, props: &str) -> String {
    format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>")
}

fn ok_missing(href: &str, props: &str, missing: &str) -> String {
    format!(
        "<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop>{missing}</d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response>"
    )
}

fn gone(href: &str) -> String {
    format!("<d:response><d:href>{href}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>")
}

fn xml(status: u16, body: String) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(body, "application/xml; charset=utf-8")
}

fn ics_event(uid: &str, summary: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Nextcloud calendar v4//EN\nBEGIN:VEVENT\nUID:{uid}\nDTSTAMP:20261220T100000Z\nDTSTART:20261228T090000Z\nDTEND:20261228T100000Z\nSUMMARY:{summary}\nEND:VEVENT\nEND:VCALENDAR\n"
    )
}

fn ics_task(uid: &str, summary: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Nextcloud Tasks v0.16//EN\nBEGIN:VTODO\nUID:{uid}\nDTSTAMP:20261220T100000Z\nSUMMARY:{summary}\nSTATUS:NEEDS-ACTION\nEND:VTODO\nEND:VCALENDAR\n")
}

fn caldata(href: &str, etag: &str, ics: &str) -> String {
    let esc = ics.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    ok(href, &format!("<d:getetag>{etag}</d:getetag><cal:calendar-data>{esc}</cal:calendar-data>"))
}

/// Discovery-Antworten (Principal, Home, Kalenderliste) einhängen.
async fn mount_discovery(server: &MockServer, personal_token: &str) {
    Mock::given(method("PROPFIND"))
        .and(path("/remote.php/dav"))
        .and(header("Depth", "0"))
        .respond_with(xml(
            207,
            ms(&ok_missing("/remote.php/dav/", "<d:current-user-principal><d:href>/remote.php/dav/principals/users/anna/</d:href></d:current-user-principal>", "<cal:calendar-home-set/>"), None),
        ))
        .mount(server)
        .await;
    Mock::given(method("PROPFIND"))
        .and(path("/remote.php/dav/principals/users/anna/"))
        .respond_with(xml(
            207,
            ms(
                &ok(
                    "/remote.php/dav/principals/users/anna/",
                    "<cal:calendar-home-set><d:href>/remote.php/dav/calendars/anna/</d:href></cal:calendar-home-set><cal:calendar-user-address-set><d:href>mailto:anna@example.org</d:href><d:href>/remote.php/dav/principals/users/anna/</d:href></cal:calendar-user-address-set><d:displayname>Anna</d:displayname>",
                ),
                None,
            ),
        ))
        .mount(server)
        .await;
    let rw = "<d:current-user-privilege-set><d:privilege><d:write/></d:privilege><d:privilege><d:read/></d:privilege><d:privilege><d:all/></d:privilege></d:current-user-privilege-set>";
    let ro = "<d:current-user-privilege-set><d:privilege><d:read/></d:privilege><d:privilege><d:read-current-user-privilege-set/></d:privilege></d:current-user-privilege-set>";
    let list = [
        ok_missing(HOME, "<d:resourcetype><d:collection/></d:resourcetype>", "<d:displayname/><x1:calendar-color xmlns:x1=\"http://apple.com/ns/ical/\"/>"),
        ok_missing(
            PERSONAL,
            &format!(
                "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Persönlich</d:displayname><x1:calendar-color xmlns:x1=\"http://apple.com/ns/ical/\">#0082C9FF</x1:calendar-color><x1:calendar-order xmlns:x1=\"http://apple.com/ns/ical/\">1</x1:calendar-order><cal:supported-calendar-component-set><cal:comp name=\"VEVENT\"/><cal:comp name=\"VTODO\"/><cal:comp name=\"VJOURNAL\"/></cal:supported-calendar-component-set><cs:getctag>http://sabre.io/ns/sync/{n}</cs:getctag><d:sync-token>http://sabre.io/ns/sync/{n}</d:sync-token>{rw}",
                n = personal_token
            ),
            "<cs:source/><nc:deleted-at/>",
        ),
        ok(
            BDAY,
            &format!("<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Geburtstage</d:displayname><x1:calendar-color xmlns:x1=\"http://apple.com/ns/ical/\">#E9D859</x1:calendar-color><cal:supported-calendar-component-set><cal:comp name=\"VEVENT\"/></cal:supported-calendar-component-set><d:sync-token>http://sabre.io/ns/sync/3</d:sync-token>{ro}"),
        ),
        ok(
            ABO,
            &format!("<d:resourcetype><d:collection/><cal:calendar/><cs:subscribed/></d:resourcetype><d:displayname>Feiertage</d:displayname><cs:source><d:href>https://example.org/feiertage.ics</d:href></cs:source>{rw}"),
        ),
        ok("/remote.php/dav/calendars/anna/inbox/", "<d:resourcetype><d:collection/><cal:schedule-inbox/></d:resourcetype>"),
        ok("/remote.php/dav/calendars/anna/outbox/", "<d:resourcetype><d:collection/><cal:schedule-outbox/></d:resourcetype>"),
        ok("/remote.php/dav/calendars/anna/trashbin/", "<d:resourcetype><d:collection/><nc:trash-bin/></d:resourcetype>"),
    ]
    .concat();
    Mock::given(method("PROPFIND")).and(path(HOME)).and(header("Depth", "1")).respond_with(xml(207, ms(&list, None))).mount(server).await;
}

/// Vollabgleich-Antworten für Geburtstage und Abo (unverändert über alle Phasen).
async fn mount_other_calendars(server: &MockServer) {
    let b1 = format!("{BDAY}anna-geb.ics");
    Mock::given(method("PROPFIND"))
        .and(path(BDAY))
        .respond_with(xml(207, ms(&[ok(BDAY, "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>"), ok(&b1, "<d:getetag>\"b1\"</d:getetag>")].concat(), None)))
        .mount(server)
        .await;
    Mock::given(method("REPORT"))
        .and(path(BDAY))
        .respond_with(xml(207, ms(&caldata(&b1, "\"b1\"", &ics_event("geb-1", "Geburtstag Bea")), None)))
        .mount(server)
        .await;
    Mock::given(method("PROPFIND"))
        .and(path(ABO))
        .respond_with(xml(207, ms(&ok(ABO, "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>"), None)))
        .mount(server)
        .await;
}

async fn setup(server: &MockServer, pw: &str) -> (Store, Account, MemorySecrets) {
    let store = Store::open_in_memory().unwrap();
    let acc = store
        .add_account(AccountKind::CalDav, "Nextcloud", json!({"url": format!("{}/remote.php/dav", server.uri()), "username": "anna", "server": "nextcloud"}))
        .unwrap();
    let secrets = MemorySecrets::default();
    secrets.set(&acc.id, "password", "Nextcloud", pw).await.unwrap();
    (store, acc, secrets)
}

fn ev(n: u32) -> String {
    format!("{PERSONAL}event{n}.ics")
}

async fn initial_sync(server: &MockServer, store: &Store, acc: &Account, secrets: &MemorySecrets) -> String {
    mount_discovery(server, "5").await;
    mount_other_calendars(server).await;
    let t1 = format!("{PERSONAL}task1.ics");
    let listing = [
        ok(PERSONAL, "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:getetag/>"),
        ok(&ev(1), "<d:getetag>\"e1-v1\"</d:getetag><d:getcontenttype>text/calendar; charset=utf-8; component=vevent</d:getcontenttype>"),
        ok(&ev(2), "<d:getetag>\"e2-v1\"</d:getetag>"),
        ok(&t1, "<d:getetag>\"t1-v1\"</d:getetag>"),
    ]
    .concat();
    Mock::given(method("PROPFIND")).and(path(PERSONAL)).and(header("Depth", "1")).respond_with(xml(207, ms(&listing, None))).expect(1).mount(server).await;
    let data = [
        caldata(&ev(1), "\"e1-v1\"", &ics_event("event1", "Zahnarzt")),
        caldata(&ev(2), "\"e2-v1\"", &ics_event("event2", "Team & Kaffee")),
        caldata(&t1, "\"t1-v1\"", &ics_task("task1", "Steuererklärung")),
    ]
    .concat();
    Mock::given(method("REPORT"))
        .and(path(PERSONAL))
        .and(body_string_contains("calendar-multiget"))
        .respond_with(xml(207, ms(&data, None)))
        .expect(1)
        .mount(server)
        .await;

    let acc = store.account(&acc.id).unwrap();
    let rep = caldav::sync_account(store, &acc, &settings(), secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.downloaded, 4);
    let cals = store.calendars_of(&acc.id).unwrap();
    cals.iter().find(|c| c.remote_id == PERSONAL).unwrap().id.clone()
}

#[tokio::test]
async fn discovery_via_well_known() {
    let server = MockServer::start().await;
    Mock::given(method("PROPFIND"))
        .and(path("/.well-known/caldav"))
        .respond_with(ResponseTemplate::new(301).insert_header("Location", "/remote.php/dav/"))
        .expect(1)
        .mount(&server)
        .await;
    // Nach der Weiterleitung: Pfad mit Schrägstrich
    Mock::given(method("PROPFIND"))
        .and(path("/remote.php/dav/"))
        .and(header("Depth", "0"))
        .respond_with(xml(207, ms(&ok("/remote.php/dav/", "<d:current-user-principal><d:href>/remote.php/dav/principals/users/anna/</d:href></d:current-user-principal>"), None)))
        .mount(&server)
        .await;
    mount_discovery(&server, "5").await;

    let d = caldav::discover(&server.uri(), "anna", TESTPW, &settings()).await.unwrap();
    assert_eq!(d.principal, "/remote.php/dav/principals/users/anna/");
    assert_eq!(d.home, HOME);
    assert_eq!(d.addresses[0], "mailto:anna@example.org");
    assert_eq!(d.calendars.len(), 3, "{:?}", d.calendars);
    let p = d.calendars.iter().find(|c| c.href == PERSONAL).unwrap();
    assert_eq!(p.name, "Persönlich");
    assert_eq!(p.color, "#0082c9");
    assert_eq!(p.color_raw.as_deref(), Some("#0082C9FF"));
    assert_eq!(p.order, Some(1));
    assert!(p.supports_events && p.supports_tasks && !p.readonly);
    assert_eq!(p.sync_token.as_deref(), Some("http://sabre.io/ns/sync/5"));
    let b = d.calendars.iter().find(|c| c.href == BDAY).unwrap();
    assert!(b.readonly && b.supports_events && !b.supports_tasks);
    assert_eq!(b.color, "#e9d859");
    let a = d.calendars.iter().find(|c| c.href == ABO).unwrap();
    assert!(a.readonly);
    assert_eq!(a.source.as_deref(), Some("https://example.org/feiertage.ics"));
    assert_eq!(a.color, mk_core::colors::NEXTCLOUD_DEFAULT);

    // Basic-Auth wurde gesendet, Passwort nie im Klartext in der URL
    for r in server.received_requests().await.unwrap() {
        assert!(r.headers.get("authorization").unwrap().to_str().unwrap().starts_with("Basic "));
        assert!(!r.url.as_str().contains(TESTPW));
    }
}

#[tokio::test]
async fn redirect_to_foreign_host_is_refused() {
    let server = MockServer::start().await;
    Mock::given(method("PROPFIND"))
        .and(path("/.well-known/caldav"))
        .respond_with(ResponseTemplate::new(301).insert_header("Location", "https://evil.example.com/dav/"))
        .mount(&server)
        .await;
    let err = caldav::discover(&server.uri(), "anna", TESTPW, &settings()).await.unwrap_err();
    assert!(err.downcast_ref::<caldav::ForeignRedirect>().is_some(), "{err:#}");
    assert!(format!("{err}").contains("evil.example.com"));
}

#[tokio::test]
async fn full_then_incremental_sync() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;

    // Erst-Sync geprüft
    let cals = store.calendars_of(&acc.id).unwrap();
    assert_eq!(cals.len(), 3);
    let personal = store.calendar(&pid).unwrap();
    assert_eq!(personal.name, "Persönlich");
    assert_eq!(personal.color, "#0082c9");
    assert_eq!(personal.sync_token.as_deref(), Some("http://sabre.io/ns/sync/5"));
    assert!(cals.iter().find(|c| c.remote_id == BDAY).unwrap().readonly);
    assert!(cals.iter().find(|c| c.remote_id == ABO).unwrap().readonly);
    let e2 = store.item_by_remote(&pid, &ev(2)).unwrap().unwrap();
    assert_eq!(e2.event().unwrap().summary, "Team & Kaffee");
    assert_eq!(e2.etag.as_deref(), Some("\"e2-v1\""));
    assert!(store.item_by_remote(&pid, &format!("{PERSONAL}task1.ics")).unwrap().unwrap().task().is_some());
    // Zustand (Kalenderordner) gemerkt
    assert_eq!(store.account(&acc.id).unwrap().state["home"], HOME);

    // Inkrementell: event1 geändert, task1 gelöscht, neuer Token
    server.reset().await;
    mount_discovery(&server, "7").await;
    mount_other_calendars(&server).await;
    Mock::given(method("REPORT"))
        .and(path(PERSONAL))
        .and(body_string_contains("sync-collection"))
        .and(body_string_contains("http://sabre.io/ns/sync/5"))
        .respond_with(xml(207, ms(&[ok(&ev(1), "<d:getetag>\"e1-v2\"</d:getetag>"), gone(&format!("{PERSONAL}task1.ics"))].concat(), Some("http://sabre.io/ns/sync/7"))))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("REPORT"))
        .and(path(PERSONAL))
        .and(body_string_contains("calendar-multiget"))
        .and(body_string_contains("event1.ics"))
        .respond_with(xml(207, ms(&caldata(&ev(1), "\"e1-v2\"", &ics_event("event1", "Zahnarzt (verschoben)")), None)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PROPFIND")).and(path(PERSONAL)).respond_with(xml(500, String::new())).expect(0).mount(&server).await;

    let acc2 = store.account(&acc.id).unwrap();
    let rep = caldav::sync_account(&store, &acc2, &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.downloaded, 1);
    assert_eq!(rep.deleted_local, 1);
    let e1 = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    assert_eq!(e1.event().unwrap().summary, "Zahnarzt (verschoben)");
    assert_eq!(e1.etag.as_deref(), Some("\"e1-v2\""));
    assert!(store.item_by_remote(&pid, &format!("{PERSONAL}task1.ics")).unwrap().is_none());
    assert_eq!(store.calendar(&pid).unwrap().sync_token.as_deref(), Some("http://sabre.io/ns/sync/7"));
    server.verify().await;
}

fn find_req<'a>(reqs: &'a [Request], m: &str, p: &str) -> Vec<&'a Request> {
    reqs.iter().filter(|r| r.method.as_str() == m && r.url.path() == p).collect()
}

#[tokio::test]
async fn upload_new_changed_deleted_with_preconditions() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;

    // Lokale Änderungen
    let neu = mk_core::ical::parse_calendar(&ics_event("neu-1@suicalendar", "Neuer Termin")).unwrap();
    let new_item = store.save_local(&pid, None, &neu, None).unwrap();
    let e1 = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    let mut c = e1.calendar().unwrap();
    model::master_mut(&mut c, model::ItemKind::Event).unwrap().set_text("SUMMARY", "Zahnarzt lokal");
    store.save_local(&pid, Some(&e1.id), &c, None).unwrap();
    let e2 = store.item_by_remote(&pid, &ev(2)).unwrap().unwrap();
    store.delete_local(&e2.id).unwrap();

    server.reset().await;
    mount_discovery(&server, "5").await; // Token unverändert → kein Pull
    mount_other_calendars(&server).await;
    let new_path = format!("{PERSONAL}neu-1@suicalendar.ics");
    Mock::given(method("PUT")).and(path(new_path.as_str())).and(header("If-None-Match", "*")).respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"n1\"")).expect(1).mount(&server).await;
    Mock::given(method("PUT")).and(path(ev(1))).and(header("If-Match", "\"e1-v1\"")).respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e1-v2\"")).expect(1).mount(&server).await;
    Mock::given(method("DELETE")).and(path(ev(2))).and(header("If-Match", "\"e2-v1\"")).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;

    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.uploaded, 2);
    assert_eq!(rep.deleted_remote, 1);
    server.verify().await;

    let reqs = server.received_requests().await.unwrap();
    let put = find_req(&reqs, "PUT", &ev(1))[0];
    assert_eq!(put.headers.get("content-type").unwrap(), "text/calendar; charset=utf-8");
    assert!(String::from_utf8_lossy(&put.body).contains("SUMMARY:Zahnarzt lokal"));

    let n = store.item(&new_item.id).unwrap();
    assert!(!n.dirty);
    assert_eq!(n.remote_id.as_deref(), Some(new_path.as_str()));
    assert_eq!(n.etag.as_deref(), Some("\"n1\""));
    let e1 = store.item(&e1.id).unwrap();
    assert!(!e1.dirty);
    assert_eq!(e1.etag.as_deref(), Some("\"e1-v2\""));
    assert!(store.item(&e2.id).is_err(), "Grabstein muss entfernt sein");
    assert_eq!(store.dirty_count(), 0);
}

#[tokio::test]
async fn put_without_etag_fetches_server_version() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let e1 = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    let mut c = e1.calendar().unwrap();
    model::master_mut(&mut c, model::ItemKind::Event).unwrap().set_text("SUMMARY", "Geändert");
    store.save_local(&pid, Some(&e1.id), &c, None).unwrap();

    server.reset().await;
    mount_discovery(&server, "5").await;
    mount_other_calendars(&server).await;
    // sabre lässt den ETag weg, wenn es die Daten verändert hat
    Mock::given(method("PUT")).and(path(ev(1))).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;
    let server_ics = ics_event("event1", "Geändert (vom Server ergänzt)");
    Mock::given(method("GET"))
        .and(path(ev(1)))
        .respond_with(ResponseTemplate::new(200).insert_header("ETag", "\"e1-srv\"").set_body_raw(server_ics.clone(), "text/calendar"))
        .expect(1)
        .mount(&server)
        .await;
    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let e1 = store.item(&e1.id).unwrap();
    assert_eq!(e1.etag.as_deref(), Some("\"e1-srv\""));
    assert_eq!(e1.event().unwrap().summary, "Geändert (vom Server ergänzt)");
    server.verify().await;
}

#[tokio::test]
async fn conflict_412_keeps_local_copy() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;

    let e1 = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    let mut c = e1.calendar().unwrap();
    model::master_mut(&mut c, model::ItemKind::Event).unwrap().set_text("SUMMARY", "Meine lokale Fassung");
    store.save_local(&pid, Some(&e1.id), &c, None).unwrap();

    server.reset().await;
    mount_discovery(&server, "5").await;
    mount_other_calendars(&server).await;
    Mock::given(method("PUT")).and(path(ev(1))).and(header("If-Match", "\"e1-v1\"")).respond_with(ResponseTemplate::new(412)).expect(1).mount(&server).await;
    Mock::given(method("GET"))
        .and(path(ev(1)))
        .respond_with(ResponseTemplate::new(200).insert_header("ETag", "\"e1-v9\"").set_body_raw(ics_event("event1", "Fassung vom Handy"), "text/calendar; charset=utf-8"))
        .expect(1)
        .mount(&server)
        .await;
    // Konfliktkopie wird als neuer Eintrag hochgeladen
    Mock::given(method("PUT"))
        .and(wiremock::matchers::path_regex(r"^/remote.php/dav/calendars/anna/personal/[0-9a-f-]+@suicalendar\.ics$"))
        .and(header("If-None-Match", "*"))
        .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"copy1\""))
        .expect(1)
        .mount(&server)
        .await;

    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.conflicts, 1);
    server.verify().await;

    let e1 = store.item(&e1.id).unwrap();
    assert!(!e1.dirty);
    assert_eq!(e1.event().unwrap().summary, "Fassung vom Handy");
    assert_eq!(e1.etag.as_deref(), Some("\"e1-v9\""));
    let items = store.items_of(&pid).unwrap();
    let copy = items.iter().find(|i| i.event().is_some_and(|e| e.summary.contains("Konfliktkopie"))).expect("Konfliktkopie");
    assert!(copy.event().unwrap().summary.starts_with("Meine lokale Fassung"));
    assert!(!copy.dirty);
    assert_eq!(copy.etag.as_deref(), Some("\"copy1\""));
}

#[tokio::test]
async fn unauthorized_aborts_without_retry() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, "falsches-passwort").await;
    Mock::given(method("PROPFIND")).respond_with(ResponseTemplate::new(401).insert_header("WWW-Authenticate", "Basic realm=\"Nextcloud\"")).mount(&server).await;
    let err = caldav::sync_account(&store, &acc, &settings(), &secrets).await.unwrap_err();
    assert!(caldav::is_unauthorized(&err));
    assert!(format!("{err:#}").contains("neu anmelden"), "{err:#}");
    assert!(!format!("{err:#} {err:?}").contains("falsches-passwort"));
    assert_eq!(server.received_requests().await.unwrap().len(), 1, "401 darf nicht wiederholt werden");
}

#[tokio::test]
async fn missing_password_is_clear_error() {
    let server = MockServer::start().await;
    let store = Store::open_in_memory().unwrap();
    let acc = store.add_account(AccountKind::CalDav, "NC", json!({"url": format!("{}/remote.php/dav", server.uri()), "username": "anna"})).unwrap();
    let err = caldav::sync_account(&store, &acc, &settings(), &MemorySecrets::default()).await.unwrap_err();
    assert!(format!("{err}").contains("Schlüsselbund"));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn http_is_refused_without_setting() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let err = caldav::sync_account(&store, &acc, &Settings::default(), &secrets).await.unwrap_err();
    assert!(format!("{err}").contains("http://"), "{err}");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn invalid_sync_token_falls_back_to_full_sync() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;

    server.reset().await;
    mount_discovery(&server, "9").await;
    mount_other_calendars(&server).await;
    Mock::given(method("REPORT"))
        .and(path(PERSONAL))
        .and(body_string_contains("sync-collection"))
        .respond_with(xml(
            403,
            r#"<?xml version="1.0" encoding="utf-8"?><d:error xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns"><d:valid-sync-token/><s:message>Invalid or unknown sync token</s:message></d:error>"#.to_string(),
        ))
        .expect(1)
        .mount(&server)
        .await;
    // Vollabgleich: event1 unverändert, event2 geändert, task1 weg, event3 neu
    let listing = [
        ok(PERSONAL, "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>"),
        ok(&ev(1), "<d:getetag>\"e1-v1\"</d:getetag>"),
        ok(&ev(2), "<d:getetag>\"e2-v5\"</d:getetag>"),
        ok(&ev(3), "<d:getetag>\"e3-v1\"</d:getetag>"),
    ]
    .concat();
    Mock::given(method("PROPFIND")).and(path(PERSONAL)).and(header("Depth", "1")).respond_with(xml(207, ms(&listing, None))).expect(1).mount(&server).await;
    let data = [caldata(&ev(2), "\"e2-v5\"", &ics_event("event2", "Team neu")), caldata(&ev(3), "\"e3-v1\"", &ics_event("event3", "Ganz neu"))].concat();
    Mock::given(method("REPORT"))
        .and(path(PERSONAL))
        .and(body_string_contains("calendar-multiget"))
        .respond_with(xml(207, ms(&data, None)))
        .expect(1)
        .mount(&server)
        .await;

    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.downloaded, 2);
    assert_eq!(rep.deleted_local, 1);
    server.verify().await;
    let reqs = server.received_requests().await.unwrap();
    let mg = find_req(&reqs, "REPORT", PERSONAL).into_iter().find(|r| String::from_utf8_lossy(&r.body).contains("calendar-multiget")).unwrap();
    let body = String::from_utf8_lossy(&mg.body);
    assert!(!body.contains("event1.ics"), "unverändertes event1 nicht neu laden");
    assert_eq!(store.item_by_remote(&pid, &ev(2)).unwrap().unwrap().event().unwrap().summary, "Team neu");
    assert!(store.item_by_remote(&pid, &ev(3)).unwrap().is_some());
    assert_eq!(store.calendar(&pid).unwrap().sync_token.as_deref(), Some("http://sabre.io/ns/sync/9"));
}

#[tokio::test]
async fn removed_calendar_is_deleted_locally_and_foreign_href_rejected() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let _pid = initial_sync(&server, &store, &acc, &secrets).await;
    server.reset().await;
    // Home listet nur noch Geburtstage + einen Kalender mit fremdem Host
    let list = [
        ok(HOME, "<d:resourcetype><d:collection/></d:resourcetype>"),
        ok(BDAY, "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Geburtstage</d:displayname><d:sync-token>http://sabre.io/ns/sync/3</d:sync-token>"),
    ]
    .concat();
    Mock::given(method("PROPFIND")).and(path(HOME)).respond_with(xml(207, ms(&list, None))).mount(&server).await;
    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let cals = store.calendars_of(&acc.id).unwrap();
    assert_eq!(cals.len(), 1);
    assert_eq!(cals[0].remote_id, BDAY);

    server.reset().await;
    let evil = ok("https://evil.example.com/steal/", "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>");
    Mock::given(method("PROPFIND")).and(path(HOME)).respond_with(xml(207, ms(&[ok(HOME, "<d:resourcetype><d:collection/></d:resourcetype>"), evil].concat(), None))).mount(&server).await;
    let err = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await;
    // Fremder Server führt zu Neusuche bzw. Fehler – nie zu einer Anfrage dorthin
    assert!(err.is_err());
    assert_eq!(store.calendars_of(&acc.id).unwrap().len(), 1, "Kalender bleiben bei Fehlern erhalten");
}

#[tokio::test]
async fn create_update_delete_calendar() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let mut acc = store.account(&acc.id).unwrap();
    acc.state = json!({"home": HOME, "principal": "/remote.php/dav/principals/users/anna/"});
    store.update_account(&acc).unwrap();

    Mock::given(method("MKCALENDAR"))
        .and(wiremock::matchers::path_regex(r"^/remote.php/dav/calendars/anna/[0-9a-f-]+/$"))
        .and(body_string_contains("<d:displayname>Einkauf &amp; Co</d:displayname>"))
        .and(body_string_contains(r#"<c:comp name="VTODO"/>"#))
        .respond_with(ResponseTemplate::new(201))
        .expect(1)
        .mount(&server)
        .await;
    let cal = caldav::create_calendar(&store, &acc, &settings(), &secrets, "Einkauf & Co", "#3794ac", false, true).await.unwrap();
    assert!(cal.supports_tasks && !cal.supports_events);
    assert!(cal.remote_id.starts_with(HOME) && cal.remote_id.ends_with('/'));
    let body = String::from_utf8_lossy(&server.received_requests().await.unwrap()[0].body).into_owned();
    assert!(!body.contains("VEVENT"));

    let mut cal2 = cal.clone();
    cal2.name = "Einkauf".into();
    cal2.color = "#b6469d".into();
    Mock::given(method("PROPPATCH"))
        .and(path(cal.remote_id.as_str()))
        .and(body_string_contains("<d:displayname>Einkauf</d:displayname>"))
        .and(body_string_contains("#b6469d"))
        .respond_with(xml(207, ms(&ok(&cal.remote_id, "<d:displayname/><x1:calendar-color xmlns:x1=\"http://apple.com/ns/ical/\"/>"), None)))
        .expect(1)
        .mount(&server)
        .await;
    caldav::update_calendar(&store, &acc, &settings(), &secrets, &cal2).await.unwrap();

    Mock::given(method("DELETE")).and(path(cal.remote_id.as_str())).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;
    caldav::delete_calendar(&store, &acc, &settings(), &secrets, &cal2).await.unwrap();
    assert!(store.calendar(&cal.id).is_err());
    server.verify().await;
}

#[tokio::test]
async fn sync_collection_truncated_507_continues() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    server.reset().await;
    mount_discovery(&server, "8").await;
    mount_other_calendars(&server).await;
    let trunc = format!("<d:response><d:href>{PERSONAL}</d:href><d:status>HTTP/1.1 507 Insufficient Storage</d:status></d:response>");
    Mock::given(method("REPORT"))
        .and(body_string_contains("sync/5<"))
        .respond_with(xml(207, ms(&[gone(&ev(1)), trunc].concat(), Some("http://sabre.io/ns/sync/6"))))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("REPORT"))
        .and(body_string_contains("sync/6<"))
        .respond_with(xml(207, ms(&gone(&ev(2)), Some("http://sabre.io/ns/sync/8"))))
        .expect(1)
        .mount(&server)
        .await;
    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.deleted_local, 2);
    assert_eq!(store.calendar(&pid).unwrap().sync_token.as_deref(), Some("http://sabre.io/ns/sync/8"));
    server.verify().await;
}

#[tokio::test]
async fn delete_conflict_restores_server_version_and_404_recreates() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;

    // event2 lokal gelöscht, auf dem Server inzwischen geändert → 412
    let e2 = store.item_by_remote(&pid, &ev(2)).unwrap().unwrap();
    store.delete_local(&e2.id).unwrap();
    // event1 lokal geändert, auf dem Server inzwischen gelöscht → 404 → neu anlegen
    let e1 = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    let mut c = e1.calendar().unwrap();
    model::master_mut(&mut c, model::ItemKind::Event).unwrap().set_text("SUMMARY", "Bleibt erhalten");
    store.save_local(&pid, Some(&e1.id), &c, None).unwrap();

    server.reset().await;
    mount_discovery(&server, "5").await;
    mount_other_calendars(&server).await;
    Mock::given(method("DELETE")).and(path(ev(2))).respond_with(ResponseTemplate::new(412)).expect(1).mount(&server).await;
    Mock::given(method("GET"))
        .and(path(ev(2)))
        .respond_with(ResponseTemplate::new(200).insert_header("ETag", "\"e2-v7\"").set_body_raw(ics_event("event2", "Wichtig geändert"), "text/calendar"))
        .mount(&server)
        .await;
    Mock::given(method("PUT")).and(path(ev(1))).and(header("If-Match", "\"e1-v1\"")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&server).await;
    Mock::given(method("PUT")).and(path(ev(1))).and(header("If-None-Match", "*")).respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"e1-neu\"")).expect(1).mount(&server).await;

    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.conflicts, 1);
    server.verify().await;
    let e2n = store.item_by_remote(&pid, &ev(2)).unwrap().unwrap();
    assert!(!e2n.deleted && !e2n.dirty);
    assert_eq!(e2n.event().unwrap().summary, "Wichtig geändert");
    let e1n = store.item(&e1.id).unwrap();
    assert_eq!(e1n.etag.as_deref(), Some("\"e1-neu\""));
    assert!(!e1n.dirty);
}

#[tokio::test]
async fn server_error_on_one_item_is_reported_not_fatal() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let neu = mk_core::ical::parse_calendar(&ics_event("x1", "Wird abgelehnt")).unwrap();
    let it = store.save_local(&pid, None, &neu, None).unwrap();
    server.reset().await;
    mount_discovery(&server, "5").await;
    mount_other_calendars(&server).await;
    Mock::given(method("PUT")).respond_with(ResponseTemplate::new(403)).mount(&server).await;
    let rep = caldav::sync_account(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets).await.unwrap();
    assert_eq!(rep.errors.len(), 1);
    assert!(rep.errors[0].contains("Wird abgelehnt") && rep.errors[0].contains("403"), "{:?}", rep.errors);
    assert!(store.item(&it.id).unwrap().dirty, "bleibt im Ausgangskorb");
}

// ------------------------------------------------------------------ Kein Datenverlust

use std::sync::Arc;

/// Antwort des Servers, während der gleichzeitig jemand in der App etwas ändert.
struct Waehrenddessen<F: Fn(&Store) + Send + Sync> {
    store: Arc<Store>,
    aktion: F,
    antwort: ResponseTemplate,
}

impl<F: Fn(&Store) + Send + Sync> wiremock::Respond for Waehrenddessen<F> {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        (self.aktion)(&self.store);
        self.antwort.clone()
    }
}

fn titel_setzen(store: &Store, id: &str, titel: &str) {
    let it = store.item(id).unwrap();
    let mut c = it.calendar().unwrap();
    model::master_mut(&mut c, it.kind).unwrap().set_text("SUMMARY", titel);
    store.save_local(&it.calendar_id, Some(id), &c, None).unwrap();
}

fn titel(store: &Store, id: &str) -> String {
    store.item(id).unwrap().event().unwrap().summary
}

async fn sync(store: &Store, acc: &Account, secrets: &MemorySecrets) -> mk_sync::SyncReport {
    caldav::sync_account(store, &store.account(&acc.id).unwrap(), &settings(), secrets).await.unwrap()
}

async fn neu_einhaengen(server: &MockServer) {
    server.reset().await;
    mount_discovery(server, "5").await; // Token unverändert → kein Pull
    mount_other_calendars(server).await;
}

#[tokio::test]
async fn aenderung_waehrend_des_hochladens_bleibt_und_geht_danach_raus() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let store = Arc::new(store);
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let id = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap().id;
    titel_setzen(&store, &id, "Erste Änderung");

    neu_einhaengen(&server).await;
    let i = id.clone();
    Mock::given(method("PUT"))
        .and(path(ev(1)))
        .and(header("If-Match", "\"e1-v1\""))
        .respond_with(Waehrenddessen {
            store: store.clone(),
            aktion: move |s| titel_setzen(s, &i, "Zweite Änderung"),
            antwort: ResponseTemplate::new(204).insert_header("ETag", "\"e1-v2\""),
        })
        .expect(1)
        .mount(&server)
        .await;
    sync(&store, &acc, &secrets).await;
    assert_eq!(titel(&store, &id), "Zweite Änderung");
    assert!(store.item(&id).unwrap().dirty, "die zweite Änderung wartet noch auf das Hochladen");

    neu_einhaengen(&server).await;
    Mock::given(method("PUT"))
        .and(path(ev(1)))
        .and(header("If-Match", "\"e1-v2\""))
        .and(body_string_contains("Zweite Änderung"))
        .respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e1-v3\""))
        .expect(1)
        .mount(&server)
        .await;
    let rep = sync(&store, &acc, &secrets).await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.conflicts, 0);
    assert_eq!(store.dirty_count(), 0);
    server.verify().await;
}

#[tokio::test]
async fn aenderung_waehrend_put_ohne_etag_wird_nicht_ueberschrieben() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let store = Arc::new(store);
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let id = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap().id;
    titel_setzen(&store, &id, "Erste Änderung");
    neu_einhaengen(&server).await;
    Mock::given(method("PUT")).and(path(ev(1))).respond_with(ResponseTemplate::new(204)).mount(&server).await;
    let i = id.clone();
    Mock::given(method("GET"))
        .and(path(ev(1)))
        .respond_with(Waehrenddessen {
            store: store.clone(),
            aktion: move |s| titel_setzen(s, &i, "Zweite Änderung"),
            antwort: ResponseTemplate::new(200).insert_header("ETag", "\"srv\"").set_body_raw(ics_event("event1", "Erste Änderung"), "text/calendar"),
        })
        .mount(&server)
        .await;
    sync(&store, &acc, &secrets).await;
    assert_eq!(titel(&store, &id), "Zweite Änderung");
    let it = store.item(&id).unwrap();
    assert!(it.dirty);
    assert_eq!(it.etag.as_deref(), Some("\"srv\""), "neuer Stand des Servers ist bekannt");
}

#[tokio::test]
async fn neuer_termin_waehrend_des_hochladens_geloescht_wird_auch_auf_dem_server_geloescht() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let store = Arc::new(store);
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let neu = mk_core::ical::parse_calendar(&ics_event("neu-1", "Doch nicht")).unwrap();
    let id = store.save_local(&pid, None, &neu, None).unwrap().id;
    let pfad = format!("{PERSONAL}neu-1.ics");
    neu_einhaengen(&server).await;
    Mock::given(method("PUT"))
        .and(path(pfad.as_str()))
        .respond_with(Waehrenddessen {
            store: store.clone(),
            aktion: move |s| s.delete_local(&id).unwrap(),
            antwort: ResponseTemplate::new(201).insert_header("ETag", "\"n1\""),
        })
        .mount(&server)
        .await;
    Mock::given(method("DELETE")).and(path(pfad.as_str())).and(header("If-Match", "\"n1\"")).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;
    sync(&store, &acc, &secrets).await;
    sync(&store, &acc, &secrets).await;
    server.verify().await;
    assert!(store.item_by_uid(&pid, "neu-1").unwrap().is_none());
}

#[tokio::test]
async fn loeschen_waehrenddessen_rueckgaengig_gemacht_legt_neu_an() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let store = Arc::new(store);
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let vorher = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    let id = vorher.id.clone();
    store.delete_local(&id).unwrap();
    neu_einhaengen(&server).await;
    let (v, i) = (vorher.clone(), id.clone());
    Mock::given(method("DELETE"))
        .and(path(ev(1)))
        .respond_with(Waehrenddessen {
            store: store.clone(),
            aktion: move |s| mk_core::edit::revert(s, Some(v.clone()), &i).unwrap(),
            antwort: ResponseTemplate::new(204),
        })
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(ev(1)))
        .and(header("If-None-Match", "*"))
        .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"wieder\""))
        .expect(1)
        .mount(&server)
        .await;
    sync(&store, &acc, &secrets).await;
    assert_eq!(titel(&store, &id), "Zahnarzt", "der wiederhergestellte Termin darf nicht verschwinden");
    // Neuer Pfad enthält die UID → derselbe Name wie vorher
    sync(&store, &acc, &secrets).await;
    server.verify().await;
    assert!(!store.item(&id).unwrap().dirty);
}

#[tokio::test]
async fn rueckgaengig_nach_dem_abgleich_erzeugt_keinen_konflikt() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let vorher = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap();
    titel_setzen(&store, &vorher.id, "Vertippt");
    neu_einhaengen(&server).await;
    Mock::given(method("PUT")).and(path(ev(1))).and(header("If-Match", "\"e1-v1\"")).respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e1-v2\"")).expect(1).mount(&server).await;
    sync(&store, &acc, &secrets).await;

    mk_core::edit::revert(&store, Some(vorher.clone()), &vorher.id).unwrap();
    let it = store.item(&vorher.id).unwrap();
    assert_eq!(it.etag.as_deref(), Some("\"e1-v2\""), "aktueller ETag bleibt");
    assert_eq!(it.event().unwrap().summary, "Zahnarzt");
    assert!(it.dirty);

    // Löschen, abgleichen, rückgängig: der Server kennt den Eintrag nicht mehr → neu anlegen
    store.delete_local(&vorher.id).unwrap();
    Mock::given(method("DELETE")).and(path(ev(1))).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;
    sync(&store, &acc, &secrets).await;
    assert!(store.item(&vorher.id).is_err());
    mk_core::edit::revert(&store, Some(vorher.clone()), &vorher.id).unwrap();
    let it = store.item(&vorher.id).unwrap();
    assert_eq!((it.remote_id, it.etag), (None, None));
}

const CAL_RT: &str = "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>";

async fn kalenderliste(server: &MockServer, inhalt: String) {
    server.reset().await;
    Mock::given(method("PROPFIND")).and(path(HOME)).respond_with(xml(207, ms(&inhalt, None))).mount(server).await;
    mount_other_calendars(server).await;
}

#[tokio::test]
async fn fehlender_kalender_mit_ungesendeten_aenderungen_bleibt() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let id = store.item_by_remote(&pid, &ev(1)).unwrap().unwrap().id;
    titel_setzen(&store, &id, "Nur hier");
    let home = ok(HOME, "<d:resourcetype><d:collection/></d:resourcetype>");
    let bday = ok(BDAY, &format!("{CAL_RT}<d:displayname>Geburtstage</d:displayname><d:sync-token>http://sabre.io/ns/sync/3</d:sync-token>"));
    kalenderliste(&server, [home, bday].concat()).await;
    let rep = sync(&store, &acc, &secrets).await;
    assert_eq!(titel(&store, &id), "Nur hier");
    assert!(store.item(&id).unwrap().dirty);
    assert!(store.item_by_remote(&pid, &ev(2)).unwrap().is_some(), "auch die übrigen Einträge bleiben");
    assert!(rep.errors.iter().any(|e| e.contains("Persönlich")), "{:?}", rep.errors);
    let reqs = server.received_requests().await.unwrap();
    assert!(!reqs.iter().any(|r| r.url.path().starts_with(PERSONAL)), "kein Schreiben in einen Kalender, den es nicht gibt");
    // Der saubere, ebenfalls fehlende Abo-Kalender ist weg
    assert!(!store.calendars_of(&acc.id).unwrap().iter().any(|c| c.remote_id == ABO));
}

#[tokio::test]
async fn leere_oder_unvollstaendige_kalenderliste_loescht_nichts() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let home = ok(HOME, "<d:resourcetype><d:collection/></d:resourcetype>");
    let bday = ok(BDAY, &format!("{CAL_RT}<d:displayname>Geburtstage</d:displayname><d:sync-token>http://sabre.io/ns/sync/3</d:sync-token>"));
    let kaputt = format!("<d:response><d:href>{PERSONAL}</d:href><d:status>HTTP/1.1 503 Service Unavailable</d:status></d:response>");
    let ohne_typ = format!("<d:response><d:href>{PERSONAL}</d:href><d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 500 Internal Server Error</d:status></d:propstat></d:response>");
    let abgeschnitten = format!("<d:response><d:href>{HOME}</d:href><d:status>HTTP/1.1 507 Insufficient Storage</d:status></d:response>");
    for (name, liste) in [
        ("leer", home.clone()),
        ("ganz leer", String::new()),
        ("503 für einen Kalender", [home.clone(), bday.clone(), kaputt].concat()),
        ("Eigenschaften fehlen", [home.clone(), bday.clone(), ohne_typ].concat()),
        ("abgeschnitten (507)", [home.clone(), bday.clone(), abgeschnitten].concat()),
        ("Ordner selbst fehlt", bday.clone()),
    ] {
        kalenderliste(&server, liste).await;
        let rep = sync(&store, &acc, &secrets).await;
        assert_eq!(store.calendars_of(&acc.id).unwrap().len(), 3, "{name}");
        assert_eq!(store.items_of(&pid).unwrap().len(), 3, "{name}");
        assert!(rep.errors.iter().any(|e| e.contains("Persönlich")), "{name}: {:?}", rep.errors);
    }
}

#[tokio::test]
async fn abgelehnte_einladung_erinnert_nicht() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let einladung = |uid: &str, stat: &str| {
        ics_event(uid, uid).replace(
            "END:VEVENT",
            &format!("ORGANIZER:mailto:chef@example.org\nATTENDEE;PARTSTAT={stat}:MAILTO:Anna@Example.org\nATTENDEE;PARTSTAT=DECLINED:mailto:bea@example.org\nEND:VEVENT"),
        )
    };
    store.upsert_remote(&pid, "/x/nein.ics", Some("1"), &einladung("nein", "DECLINED"), serde_json::Value::Null).unwrap();
    store.upsert_remote(&pid, "/x/ja.ics", Some("1"), &einladung("ja", "ACCEPTED"), serde_json::Value::Null).unwrap();
    let t = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc);
    let namen = |s: &Settings| -> Vec<String> {
        let mut v: Vec<String> = mk_core::alarms::candidates(&store, s, t("2026-12-28T00:00:00Z"), t("2026-12-29T00:00:00Z")).unwrap().into_iter().map(|a| a.title).collect();
        v.sort();
        v
    };
    let mut s = Settings::default();
    assert!(!namen(&s).contains(&"nein".to_string()), "{:?}", namen(&s));
    assert!(namen(&s).contains(&"ja".to_string()));
    s.erinnerungen.bei_abgelehnten = true;
    assert!(namen(&s).contains(&"nein".to_string()));

    // Bestehendes Konto aus einer älteren Version: Adressen werden beim nächsten Abgleich nachgeholt
    let mut a = store.account(&acc.id).unwrap();
    a.state = json!({"home": HOME, "principal": "/remote.php/dav/principals/users/anna/"});
    store.update_account(&a).unwrap();
    neu_einhaengen(&server).await;
    sync(&store, &acc, &secrets).await;
    assert!(!namen(&Settings::default()).contains(&"nein".to_string()));
}

#[tokio::test]
async fn kaputte_serverfarbe_stuerzt_beim_umbenennen_nicht_ab() {
    let server = MockServer::start().await;
    let (store, acc, secrets) = setup(&server, TESTPW).await;
    let pid = initial_sync(&server, &store, &acc, &secrets).await;
    let mut cal = store.calendar(&pid).unwrap();
    cal.extra["color_raw"] = json!("#aaaaaäa"); // 9 Bytes, Schnitt mitten im Zeichen
    Mock::given(method("PROPPATCH")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
    caldav::update_calendar(&store, &store.account(&acc.id).unwrap(), &settings(), &secrets, &cal).await.unwrap();
}
