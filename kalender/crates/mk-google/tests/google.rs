// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Autonome Tests gegen einen lokalen Schein-Google-Server (wiremock). Kein echtes Google.

use std::time::Duration;

use mk_core::ical::{self, IcalTime};
use mk_core::model::{self, Alarm, EventData, ItemKind, TaskData};
use mk_core::settings::Settings;
use mk_core::store::{Account, AccountKind, Calendar, Item, Store};
use mk_google::{Endpoints, oauth};
use mk_sync::secrets::{MemorySecrets, SecretStore};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path, query_param, query_param_is_missing};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const PRIMARY: &str = "anna@example.com";
const EVENTS: &str = "/calendar/v3/calendars/anna@example.com/events";
const HOLIDAY_EVENTS: &str = "/calendar/v3/calendars/de.german%23holiday@group.v.calendar.google.com/events";

struct HasQuery(&'static str);
impl Match for HasQuery {
    fn matches(&self, r: &Request) -> bool {
        r.url.query_pairs().any(|(k, _)| k == self.0)
    }
}

struct Env {
    server: MockServer,
    store: std::sync::Arc<Store>,
    account: Account,
    secrets: MemorySecrets,
    ep: Endpoints,
    settings: Settings,
}

impl Env {
    async fn new() -> Env {
        let server = MockServer::start().await;
        let store = std::sync::Arc::new(Store::open_in_memory().unwrap());
        let account = store.add_account(AccountKind::Google, PRIMARY, json!({"client_id": "test-client.apps.googleusercontent.com"})).unwrap();
        let secrets = MemorySecrets::default();
        secrets.set(&account.id, "refresh_token", "t", "rt-test").await.unwrap();
        secrets.set(&account.id, "client_secret", "t", "cs-test").await.unwrap();
        let ep = Endpoints::with_base(&server.uri());
        let mut settings = Settings::default();
        settings.kalender.zeitzone = "Europe/Berlin".into();
        let env = Env { server, store, account, secrets, ep, settings };
        env.mount_basics().await;
        env
    }

    async fn mount_basics(&self) {
        Mock::given(method("POST"))
            .and(path("/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "at-test", "expires_in": 3600})))
            .mount(&self.server)
            .await;
        Mock::given(method("GET"))
            .and(path("/calendar/v3/users/me/calendarList"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [
                {"id": PRIMARY, "summary": "Anna", "primary": true, "accessRole": "owner", "backgroundColor": "#9fe1e7",
                 "timeZone": "Europe/Berlin", "defaultReminders": [{"method": "popup", "minutes": 10}], "selected": true},
                {"id": "de.german#holiday@group.v.calendar.google.com", "summary": "Feiertage in Deutschland",
                 "accessRole": "reader", "backgroundColor": "#16a765"}
            ]})))
            .mount(&self.server)
            .await;
        Mock::given(method("GET"))
            .and(path(HOLIDAY_EVENTS))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [], "nextSyncToken": "h1"})))
            .mount(&self.server)
            .await;
        Mock::given(method("GET"))
            .and(path("/tasks/v1/users/@me/lists"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
            .mount(&self.server)
            .await;
    }

    async fn reset(&self) {
        self.server.reset().await;
        self.mount_basics().await;
    }

    async fn sync(&self) -> mk_sync::SyncReport {
        mk_google::sync_account_with(&self.store, &self.account, &self.settings, &self.secrets, &self.ep).await.unwrap()
    }

    fn cal(&self, remote: &str) -> Calendar {
        self.store.calendars_of(&self.account.id).unwrap().into_iter().find(|c| c.remote_id == remote).unwrap()
    }

    fn item(&self, cal: &Calendar, remote: &str) -> Item {
        self.store.item_by_remote(&cal.id, remote).unwrap().unwrap()
    }

    async fn requests(&self, m: &str, p: &str) -> Vec<Request> {
        self.server.received_requests().await.unwrap().into_iter().filter(|r| r.method.as_str() == m && r.url.path() == p).collect()
    }
}

fn series_master() -> Value {
    json!({
        "kind": "calendar#event", "id": "ser1", "iCalUID": "ser1@google.com", "etag": "\"e1\"", "status": "confirmed",
        "summary": "Teamrunde", "sequence": 0,
        "start": {"dateTime": "2026-12-01T10:00:00+01:00", "timeZone": "Europe/Berlin"},
        "end": {"dateTime": "2026-12-01T11:00:00+01:00", "timeZone": "Europe/Berlin"},
        "recurrence": ["RRULE:FREQ=WEEKLY;COUNT=5"],
        "reminders": {"useDefault": true},
        "organizer": {"email": PRIMARY, "self": true},
        "updated": "2026-11-01T10:00:00.000Z", "created": "2026-10-01T10:00:00.000Z"
    })
}

fn single_event(etag: &str, summary: &str) -> Value {
    json!({
        "kind": "calendar#event", "id": "ev2", "iCalUID": "ev2@google.com", "etag": etag, "status": "confirmed",
        "summary": summary, "description": "Hallo<br>Welt", "colorId": "11",
        "start": {"date": "2026-12-24"}, "end": {"date": "2026-12-25"},
        "attendees": [
            {"email": PRIMARY, "self": true, "responseStatus": "accepted", "organizer": true},
            {"email": "lea@example.org", "displayName": "Lea", "responseStatus": "needsAction", "comment": "Komme später"}
        ],
        "organizer": {"email": PRIMARY, "self": true},
        "extendedProperties": {"private": {"fremdApp": "bleibt"}, "shared": {"x": "1"}},
        "conferenceData": {"conferenceId": "abc-defg-hij", "entryPoints": [{"entryPointType": "video", "uri": "https://meet.google.com/abc-defg-hij"}]},
        "hangoutLink": "https://meet.google.com/abc-defg-hij",
        "guestsCanModify": true,
        "reminders": {"useDefault": false, "overrides": [{"method": "popup", "minutes": 60}, {"method": "email", "minutes": 1440}]},
        "updated": "2026-11-02T10:00:00.000Z"
    })
}

fn first_page() -> Value {
    json!({
        "items": [
            // Ausnahme vor dem Master (Reihenfolge bei Google nicht garantiert)
            {"id": "ser1_20261208T090000Z", "recurringEventId": "ser1", "iCalUID": "ser1@google.com", "etag": "\"x1\"", "status": "confirmed",
             "originalStartTime": {"dateTime": "2026-12-08T10:00:00+01:00", "timeZone": "Europe/Berlin"},
             "summary": "Teamrunde (verschoben)",
             "start": {"dateTime": "2026-12-08T14:00:00+01:00", "timeZone": "Europe/Berlin"},
             "end": {"dateTime": "2026-12-08T15:00:00+01:00", "timeZone": "Europe/Berlin"},
             "reminders": {"useDefault": false, "overrides": [{"method": "popup", "minutes": 30}]}},
            series_master(),
            {"id": "ser1_20261215T090000Z", "recurringEventId": "ser1", "status": "cancelled",
             "originalStartTime": {"dateTime": "2026-12-15T10:00:00+01:00", "timeZone": "Europe/Berlin"}},
            {"id": "gone", "status": "cancelled"}
        ],
        "nextPageToken": "p2"
    })
}

async fn mount_full_sync(env: &Env) {
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param_is_missing("syncToken"))
        .and(query_param_is_missing("pageToken"))
        .and(query_param("showDeleted", "true"))
        .and(query_param("singleEvents", "false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(first_page()))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param("pageToken", "p2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [single_event("\"e2\"", "Heiligabend")], "nextSyncToken": "tok1"})))
        .mount(&env.server)
        .await;
}

async fn mount_incremental(env: &Env, token: &str, items: Value, next: &str) {
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param("syncToken", token))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": items, "nextSyncToken": next})))
        .mount(&env.server)
        .await;
}

fn mins(a: &[Alarm]) -> Vec<i64> {
    a.iter().filter_map(Alarm::minutes_before).collect()
}

fn master_of(it: &Item) -> EventData {
    it.event().unwrap()
}

// ------------------------------------------------------------------ Kalenderliste + Erstsync

#[tokio::test]
async fn calendar_list_and_first_sync() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);

    // Kalenderliste
    let main = env.cal(PRIMARY);
    assert_eq!(main.name, "Anna");
    assert_eq!(main.color, "#9fe1e7");
    assert!(!main.readonly && main.supports_events && !main.supports_tasks);
    assert_eq!(main.default_alarms, vec![Alarm::before_minutes(10)]);
    assert_eq!(main.sync_token.as_deref(), Some("tok1"));
    let hol = env.cal("de.german#holiday@group.v.calendar.google.com");
    assert!(hol.readonly);
    assert_eq!(hol.sync_token.as_deref(), Some("h1"));

    // Serie mit Ausnahme und Absage in EINEM Objekt
    let items = env.store.items_of(&main.id).unwrap();
    assert_eq!(items.len(), 2, "Serie + Einzeltermin (gelöschter Termin nicht übernommen)");
    let ser = env.item(&main, "ser1");
    assert_eq!(ser.uid, "ser1@google.com");
    assert_eq!(ser.etag.as_deref(), Some("\"e1\""));
    let cal = ser.calendar().unwrap();
    let vevents: Vec<_> = cal.children_named("VEVENT").collect();
    assert_eq!(vevents.len(), 2);
    let m = master_of(&ser);
    assert_eq!(m.rrule.as_deref(), Some("FREQ=WEEKLY;COUNT=5"));
    assert_eq!(m.start, IcalTime::Zoned(ical::parse_datetime("20261201T100000").unwrap(), "Europe/Berlin".into()));
    assert_eq!(m.exdates, vec![IcalTime::Zoned(ical::parse_datetime("20261215T100000").unwrap(), "Europe/Berlin".into())]);
    assert_eq!(mins(&m.alarms), vec![10], "useDefault → Kalender-Standard");
    let exc = vevents.iter().find(|c| c.prop("RECURRENCE-ID").is_some()).unwrap();
    let ed = EventData::from_component(exc).unwrap();
    assert_eq!(ed.summary, "Teamrunde (verschoben)");
    assert_eq!(ed.recurrence_id, Some(IcalTime::Zoned(ical::parse_datetime("20261208T100000").unwrap(), "Europe/Berlin".into())));
    assert_eq!(mins(&ed.alarms), vec![30]);
    assert_eq!(ser.extra["exceptions"]["20261208T090000Z"]["id"], "ser1_20261208T090000Z");
    assert!(ser.extra["cancelled"]["20261215T090000Z"].is_object());
    assert_eq!(ser.extra["event"]["id"], "ser1");

    // Einzeltermin
    let ev2 = env.item(&main, "ev2");
    let e = master_of(&ev2);
    assert_eq!(e.start, IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()));
    assert_eq!(e.color.as_deref(), Some("#dc2127"));
    assert_eq!(e.description, "Hallo\nWelt");
    assert_eq!(e.url, "https://meet.google.com/abc-defg-hij");
    assert_eq!(e.attendees.len(), 2);
    assert_eq!(e.attendees[1].name.as_deref(), Some("Lea"));
    assert_eq!(e.alarms.len(), 2);
    assert!(e.alarms.iter().any(|a| a.action == "EMAIL" && a.minutes_before() == Some(1440)));
    assert_eq!(ev2.extra["self_email"], PRIMARY);
    assert!(ev2.ics.contains("X-GOOGLE-CONFERENCE:https://meet.google.com/abc-defg-hij"));

    // Erinnerungen werden über die Wiederholung korrekt berechnet (Abdeckung im Speicher)
    let occ = env
        .store
        .occurrences_in(std::slice::from_ref(&main), chrono::DateTime::parse_from_rfc3339("2026-12-01T00:00:00Z").unwrap().into(),
            chrono::DateTime::parse_from_rfc3339("2027-01-01T00:00:00Z").unwrap().into(), false)
        .unwrap();
    let teams: Vec<_> = occ.iter().filter(|o| o.summary.starts_with("Teamrunde")).collect();
    assert_eq!(teams.len(), 4, "5 Termine minus 1 Absage");
    assert!(teams.iter().any(|o| o.summary == "Teamrunde (verschoben)"));
}

// ------------------------------------------------------------------ Inkrementell + 410

#[tokio::test]
async fn incremental_sync_and_gone() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);

    env.reset().await;
    let mut changed = single_event("\"e2b\"", "Heiligabend bei Oma");
    changed["location"] = json!("Bern");
    mount_incremental(
        &env,
        "tok1",
        json!([
            changed,
            {"id": "ser1_20261222T090000Z", "recurringEventId": "ser1", "status": "cancelled",
             "originalStartTime": {"dateTime": "2026-12-22T10:00:00+01:00", "timeZone": "Europe/Berlin"}},
            // geänderte Ausnahme zurückgesetzt → abgesagt
            {"id": "ser1_20261208T090000Z", "recurringEventId": "ser1", "status": "cancelled",
             "originalStartTime": {"dateTime": "2026-12-08T10:00:00+01:00", "timeZone": "Europe/Berlin"}}
        ]),
        "tok2",
    )
    .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(env.cal(PRIMARY).sync_token.as_deref(), Some("tok2"));
    let e = master_of(&env.item(&main, "ev2"));
    assert_eq!(e.summary, "Heiligabend bei Oma");
    assert_eq!(e.location, "Bern");
    let ser = env.item(&main, "ser1");
    let m = master_of(&ser);
    assert_eq!(m.exdates.len(), 3);
    assert_eq!(ser.calendar().unwrap().children_named("VEVENT").count(), 1, "Ausnahme entfernt");

    // 410: Token verworfen, Vollabgleich, verschwundene Einträge gelöscht
    env.reset().await;
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param("syncToken", "tok2"))
        .respond_with(ResponseTemplate::new(410).set_body_json(json!({"error": {"code": 410, "message": "Sync token is no longer valid"}})))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param_is_missing("syncToken"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [single_event("\"e2b\"", "Heiligabend bei Oma")], "nextSyncToken": "tok3"})))
        .mount(&env.server)
        .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(env.cal(PRIMARY).sync_token.as_deref(), Some("tok3"));
    assert!(env.store.item_by_remote(&main.id, "ser1").unwrap().is_none());
    assert!(env.store.item_by_remote(&main.id, "ev2").unwrap().is_some());
}

// ------------------------------------------------------------------ Hochladen

#[tokio::test]
async fn push_new_changed_deleted() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);

    // Einzeltermin ändern (nur Titel und Ort)
    let ev2 = env.item(&main, "ev2");
    let mut cal = ev2.calendar().unwrap();
    let comp = model::master_mut(&mut cal, ItemKind::Event).unwrap();
    let mut d = EventData::from_component(comp).unwrap();
    d.summary = "Heiligabend (neu)".into();
    d.location = "Zürich".into();
    d.apply_to(comp);
    env.store.save_local(&main.id, Some(&ev2.id), &cal, None).unwrap();

    // Neuer Termin
    let mut nd = EventData::new(
        "Zahnarzt",
        IcalTime::Zoned(ical::parse_datetime("20261228T150000").unwrap(), "Europe/Berlin".into()),
        IcalTime::Zoned(ical::parse_datetime("20261228T154500").unwrap(), "Europe/Berlin".into()),
    );
    nd.alarms = vec![Alarm::before_minutes(15)];
    nd.categories = vec!["Gesundheit".into()];
    let new_item = env.store.save_local(&main.id, None, &nd.to_new_calendar(), None).unwrap();

    // Serie löschen
    let ser = env.item(&main, "ser1");
    env.store.delete_local(&ser.id).unwrap();

    env.reset().await;
    let mut server_ev2 = single_event("\"e3\"", "Heiligabend (neu)");
    server_ev2["location"] = json!("Zürich");
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ev2")))
        .and(header("If-Match", "\"e2\""))
        .respond_with(ResponseTemplate::new(200).set_body_json(server_ev2))
        .mount(&env.server)
        .await;
    Mock::given(method("POST"))
        .and(path(EVENTS))
        .and(body_string_contains("Zahnarzt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "neu1", "etag": "\"n1\"", "status": "confirmed", "summary": "Zahnarzt", "iCalUID": nd.uid,
            "start": {"dateTime": "2026-12-28T15:00:00+01:00", "timeZone": "Europe/Berlin"},
            "end": {"dateTime": "2026-12-28T15:45:00+01:00", "timeZone": "Europe/Berlin"},
            "reminders": {"useDefault": false, "overrides": [{"method": "popup", "minutes": 15}]},
            "extendedProperties": {"private": {"mk_categories": "[\"Gesundheit\"]"}}
        })))
        .mount(&env.server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(format!("{EVENTS}/ser1")))
        .and(header("If-Match", "\"e1\""))
        .respond_with(ResponseTemplate::new(204))
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok2").await;

    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.uploaded, 2);
    assert_eq!(rep.deleted_remote, 1);

    // Geändert: PUT mit Original-JSON als Basis – unbekannte Felder bleiben erhalten
    let put = env.requests("PUT", &format!("{EVENTS}/ev2")).await;
    assert_eq!(put.len(), 1);
    let body: Value = serde_json::from_slice(&put[0].body).unwrap();
    assert_eq!(body["summary"], "Heiligabend (neu)");
    assert_eq!(body["location"], "Zürich");
    assert_eq!(body["extendedProperties"]["private"]["fremdApp"], "bleibt");
    assert_eq!(body["extendedProperties"]["shared"]["x"], "1");
    assert_eq!(body["conferenceData"]["conferenceId"], "abc-defg-hij");
    assert_eq!(body["guestsCanModify"], true);
    assert_eq!(body["description"], "Hallo<br>Welt", "unverändertes HTML bleibt unangetastet");
    assert_eq!(body["attendees"][1]["comment"], "Komme später");
    assert_eq!(body["colorId"], "11");
    assert_eq!(body["reminders"]["overrides"].as_array().unwrap().len(), 2);
    assert_eq!(put[0].url.query_pairs().find(|(k, _)| k == "sendUpdates").unwrap().1, "all");
    let ev2 = env.item(&main, "ev2");
    assert!(!ev2.dirty);
    assert_eq!(ev2.etag.as_deref(), Some("\"e3\""));

    // Neu: POST mit UID, Zeitzone, Erinnerung und Kategorien
    let post = env.requests("POST", EVENTS).await;
    assert_eq!(post.len(), 1);
    let body: Value = serde_json::from_slice(&post[0].body).unwrap();
    assert_eq!(body["iCalUID"], nd.uid);
    assert_eq!(body["start"], json!({"dateTime": "2026-12-28T15:00:00+01:00", "timeZone": "Europe/Berlin"}));
    assert_eq!(body["reminders"], json!({"useDefault": false, "overrides": [{"method": "popup", "minutes": 15}]}));
    assert_eq!(body["extendedProperties"]["private"]["mk_categories"], "[\"Gesundheit\"]");
    assert!(body.get("source").is_none());
    let ni = env.store.item(&new_item.id).unwrap();
    assert_eq!(ni.remote_id.as_deref(), Some("neu1"));
    assert!(!ni.dirty);
    assert_eq!(ni.event().unwrap().categories, vec!["Gesundheit".to_string()]);

    // Gelöscht
    assert!(env.store.item_by_remote(&main.id, "ser1").unwrap().is_none());
}

#[tokio::test]
async fn push_exception_of_series() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let ser = env.item(&main, "ser1");
    // Neue Ausnahme am 29.12. anlegen (Beginn eine Stunde später)
    let mut cal = ser.calendar().unwrap();
    let master = model::master(&cal, ItemKind::Event).unwrap().clone();
    let mut exc = master.clone();
    exc.remove("RRULE");
    exc.remove("EXDATE");
    let mut d = EventData::from_component(&exc).unwrap();
    d.recurrence_id = Some(IcalTime::Zoned(ical::parse_datetime("20261229T100000").unwrap(), "Europe/Berlin".into()));
    d.start = IcalTime::Zoned(ical::parse_datetime("20261229T110000").unwrap(), "Europe/Berlin".into());
    d.end = IcalTime::Zoned(ical::parse_datetime("20261229T120000").unwrap(), "Europe/Berlin".into());
    d.rrule = None;
    d.exdates.clear();
    d.apply_to(&mut exc);
    cal.children.push(exc);
    env.store.save_local(&main.id, Some(&ser.id), &cal, None).unwrap();

    env.reset().await;
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ser1_20261229T090000Z")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "ser1_20261229T090000Z", "recurringEventId": "ser1", "etag": "\"x9\"", "status": "confirmed", "summary": "Teamrunde",
            "originalStartTime": {"dateTime": "2026-12-29T10:00:00+01:00", "timeZone": "Europe/Berlin"},
            "start": {"dateTime": "2026-12-29T11:00:00+01:00", "timeZone": "Europe/Berlin"},
            "end": {"dateTime": "2026-12-29T12:00:00+01:00", "timeZone": "Europe/Berlin"}
        })))
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok2").await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert!(env.requests("PUT", &format!("{EVENTS}/ser1")).await.is_empty(), "Master unverändert → kein PUT");
    let put = env.requests("PUT", &format!("{EVENTS}/ser1_20261229T090000Z")).await;
    assert_eq!(put.len(), 1);
    let body: Value = serde_json::from_slice(&put[0].body).unwrap();
    assert_eq!(body["recurringEventId"], "ser1");
    assert_eq!(body["start"]["dateTime"], "2026-12-29T11:00:00+01:00");
    assert!(body.get("recurrence").is_none());
    let ser = env.item(&main, "ser1");
    assert!(!ser.dirty);
    assert!(ser.extra["exceptions"]["20261229T090000Z"].is_object());
}

#[tokio::test]
async fn conflict_412_keeps_both() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let ev2 = env.item(&main, "ev2");
    let mut cal = ev2.calendar().unwrap();
    let comp = model::master_mut(&mut cal, ItemKind::Event).unwrap();
    let mut d = EventData::from_component(comp).unwrap();
    d.summary = "Meine lokale Änderung".into();
    d.apply_to(comp);
    env.store.save_local(&main.id, Some(&ev2.id), &cal, None).unwrap();

    env.reset().await;
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ev2")))
        .respond_with(ResponseTemplate::new(412).set_body_json(json!({"error": {"code": 412, "message": "Precondition Failed"}})))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{EVENTS}/ev2")))
        .respond_with(ResponseTemplate::new(200).set_body_json(single_event("\"e9\"", "Server-Titel")))
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok2").await;
    let rep = env.sync().await;
    assert_eq!(rep.conflicts, 1);
    let ev2 = env.item(&main, "ev2");
    assert!(!ev2.dirty);
    assert_eq!(ev2.etag.as_deref(), Some("\"e9\""));
    assert_eq!(master_of(&ev2).summary, "Server-Titel");
    let copies: Vec<_> = env
        .store
        .items_of(&main.id)
        .unwrap()
        .into_iter()
        .filter(|i| i.event().is_some_and(|e| e.summary.contains("Meine lokale Änderung") && e.summary.contains("Konfliktkopie")))
        .collect();
    assert_eq!(copies.len(), 1, "lokale Fassung als Konfliktkopie erhalten");
    assert!(copies[0].dirty && copies[0].remote_id.is_none());
}

#[tokio::test]
async fn unauthorized_refreshes_once_then_relogin() {
    let env = Env::new().await;
    env.server.reset().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "at-x", "expires_in": 3600})))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/calendar/v3/users/me/calendarList"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&env.server)
        .await;
    let err = mk_google::sync_account_with(&env.store, &env.account, &env.settings, &env.secrets, &env.ep).await.unwrap_err();
    assert!(format!("{err:#}").contains("neu anmelden"), "{err:#}");
    assert_eq!(env.requests("POST", "/token").await.len(), 2, "einmal holen, einmal erneuern");
    assert_eq!(env.requests("GET", "/calendar/v3/users/me/calendarList").await.len(), 2);

    // invalid_grant beim Erneuern → ebenfalls „neu anmelden“
    env.server.reset().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": "invalid_grant", "error_description": "Token has been expired or revoked."})))
        .mount(&env.server)
        .await;
    let err = mk_google::sync_account_with(&env.store, &env.account, &env.settings, &env.secrets, &env.ep).await.unwrap_err();
    assert!(format!("{err:#}").contains("neu anmelden"));
    assert!(!format!("{err:#}").contains("rt-test"));
}

// ------------------------------------------------------------------ Aufgaben

fn task_list_mock() -> Mock {
    Mock::given(method("GET"))
        .and(path("/tasks/v1/users/@me/lists"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [{"id": "L1", "title": "Meine Aufgaben", "etag": "\"l\""}]})))
}

async fn mount_tasks_env(env: &Env) {
    env.server.reset().await;
    task_list_mock().mount(&env.server).await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "at-test", "expires_in": 3600})))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/calendar/v3/users/me/calendarList"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
        .mount(&env.server)
        .await;
}

fn t1(etag: &str, notes: &str, due: &str) -> Value {
    json!({"kind": "tasks#task", "id": "t1", "etag": etag, "title": "Steuer", "notes": notes, "status": "needsAction",
           "due": due, "position": "00000000000000000001", "updated": "2026-12-01T10:00:00.000Z",
           "webViewLink": "https://tasks.google.com/task/t1"})
}

#[tokio::test]
async fn tasks_sync_date_only_and_local_extras() {
    let env = Env::new().await;
    mount_tasks_env(&env).await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .and(query_param_is_missing("updatedMin"))
        .and(query_param("showDeleted", "true"))
        .and(query_param("showHidden", "true"))
        .and(query_param("showCompleted", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [
            {"id": "t2", "etag": "\"t2a\"", "title": "Belege suchen", "parent": "t1", "status": "completed",
             "completed": "2026-12-20T10:00:00.000Z", "position": "00000000000000000000", "updated": "2026-12-20T10:00:00.000Z"},
            t1("\"t1a\"", "Belege", "2026-12-24T00:00:00.000Z"),
            {"id": "t3", "deleted": true}
        ]})))
        .mount(&env.server)
        .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let list = env.cal("tasks:L1");
    assert!(!list.supports_events && list.supports_tasks);
    assert!(list.ctag.is_some(), "Zeitstempel für updatedMin gespeichert");
    let it1 = env.item(&list, "t1");
    let td = it1.task().unwrap();
    assert_eq!(td.summary, "Steuer");
    assert_eq!(td.description, "Belege");
    assert_eq!(td.due, Some(IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap())));
    assert_eq!(td.sort_order, Some(1));
    let it2 = env.item(&list, "t2");
    let td2 = it2.task().unwrap();
    assert!(td2.is_done());
    assert_eq!(td2.parent.as_deref(), Some(it1.uid.as_str()));
    assert!(env.store.item_by_remote(&list.id, "t3").unwrap().is_none());

    // Lokal: Uhrzeit, Priorität, Erinnerung ergänzen und Titel ändern
    let mut cal = it1.calendar().unwrap();
    let comp = model::master_mut(&mut cal, ItemKind::Task).unwrap();
    let mut td = TaskData::from_component(comp).unwrap();
    td.summary = "Steuer 2026".into();
    td.due = Some(IcalTime::Zoned(ical::parse_datetime("20261224T150000").unwrap(), "Europe/Berlin".into()));
    td.priority = 1;
    td.alarms = vec![Alarm::before_minutes(30)];
    td.apply_to(comp);
    env.store.save_local(&list.id, Some(&it1.id), &cal, None).unwrap();

    mount_tasks_env(&env).await;
    Mock::given(method("PATCH"))
        .and(path("/tasks/v1/lists/L1/tasks/t1"))
        .respond_with(ResponseTemplate::new(200).set_body_json({
            let mut t = t1("\"t1b\"", "Belege", "2026-12-24T00:00:00.000Z");
            t["title"] = json!("Steuer 2026");
            t
        }))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .and(HasQuery("updatedMin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
        .mount(&env.server)
        .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let patch = env.requests("PATCH", "/tasks/v1/lists/L1/tasks/t1").await;
    assert_eq!(patch.len(), 1);
    let body: Value = serde_json::from_slice(&patch[0].body).unwrap();
    assert_eq!(body, json!({"title": "Steuer 2026"}), "Datum unverändert → nicht gesendet; Uhrzeit/Priorität bleiben lokal");
    assert_eq!(patch[0].headers.get("If-Match").unwrap(), "\"t1a\"");

    // Server ändert Notiz (gleiches Datum) → lokale Uhrzeit, Priorität, Erinnerung bleiben
    mount_tasks_env(&env).await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .and(HasQuery("updatedMin"))
        .respond_with(ResponseTemplate::new(200).set_body_json({
            let mut t = t1("\"t1c\"", "Belege sammeln", "2026-12-24T00:00:00.000Z");
            t["title"] = json!("Steuer 2026");
            json!({"items": [t]})
        }))
        .mount(&env.server)
        .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let td = env.item(&list, "t1").task().unwrap();
    assert_eq!(td.description, "Belege sammeln");
    assert_eq!(td.due, Some(IcalTime::Zoned(ical::parse_datetime("20261224T150000").unwrap(), "Europe/Berlin".into())));
    assert_eq!(td.priority, 1);
    assert_eq!(mins(&td.alarms), vec![30]);

    // Server verschiebt auf anderes Datum → Datum ohne Uhrzeit, Zusatzfelder bleiben
    mount_tasks_env(&env).await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .and(HasQuery("updatedMin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [t1("\"t1d\"", "Belege sammeln", "2026-12-27T00:00:00.000Z")]})))
        .mount(&env.server)
        .await;
    env.sync().await;
    let td = env.item(&list, "t1").task().unwrap();
    assert_eq!(td.due, Some(IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap())));
    assert_eq!(td.priority, 1);

    // Neue Unteraufgabe lokal anlegen, erledigen von t2 rückgängig, t2 löschen
    let mut nt = TaskData::new("Quittungen scannen");
    nt.parent = Some(env.item(&list, "t1").uid);
    nt.due = Some(IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()));
    let new_item = env.store.save_local(&list.id, None, &nt.to_new_calendar(), None).unwrap();
    env.store.delete_local(&env.item(&list, "t2").id).unwrap();
    mount_tasks_env(&env).await;
    Mock::given(method("POST"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .and(query_param("parent", "t1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "t9", "etag": "\"t9a\"", "title": "Quittungen scannen", "parent": "t1", "status": "needsAction", "due": "2026-12-30T00:00:00.000Z"})))
        .mount(&env.server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/tasks/v1/lists/L1/tasks/t2"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
        .mount(&env.server)
        .await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let post = env.requests("POST", "/tasks/v1/lists/L1/tasks").await;
    let body: Value = serde_json::from_slice(&post[0].body).unwrap();
    assert_eq!(body, json!({"title": "Quittungen scannen", "notes": "", "status": "needsAction", "due": "2026-12-30T00:00:00.000Z"}));
    assert_eq!(env.store.item(&new_item.id).unwrap().remote_id.as_deref(), Some("t9"));
    assert!(env.store.item_by_remote(&list.id, "t2").unwrap().is_none());
}

#[tokio::test]
async fn task_list_create_update_delete() {
    let env = Env::new().await;
    mount_tasks_env(&env).await;
    Mock::given(method("POST"))
        .and(path("/tasks/v1/users/@me/lists"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "L2", "title": "Einkauf"})))
        .mount(&env.server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/tasks/v1/users/@me/lists/L2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "L2", "title": "Einkaufen"})))
        .mount(&env.server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/tasks/v1/users/@me/lists/L2"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&env.server)
        .await;
    let k = mk_google::create_calendar_with(&env.store, &env.account, &env.secrets, "Einkauf", "#ff8800", false, true, &env.ep).await.unwrap();
    assert_eq!(k.remote_id, "tasks:L2");
    assert_eq!(k.color, "#ff8800");
    let mut k2 = k.clone();
    k2.name = "Einkaufen".into();
    env.store.update_calendar(&k2).unwrap();
    mk_google::update_calendar_with(&env.store, &env.account, &env.secrets, &k.id, &env.ep).await.unwrap();
    let patch = env.requests("PATCH", "/tasks/v1/users/@me/lists/L2").await;
    assert_eq!(serde_json::from_slice::<Value>(&patch[0].body).unwrap(), json!({"title": "Einkaufen"}));
    mk_google::delete_calendar_with(&env.store, &env.account, &env.secrets, &k.id, &env.ep).await.unwrap();
    assert!(env.store.calendar(&k.id).is_err());
}

// ------------------------------------------------------------------ OAuth

fn query(u: &str) -> std::collections::HashMap<String, String> {
    url::Url::parse(u).unwrap().query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect()
}

#[tokio::test]
async fn oauth_loopback_pkce_state_and_token_exchange() {
    let server = MockServer::start().await;
    let ep = Endpoints::with_base(&server.uri());
    Mock::given(method("POST"))
        .and(path("/token"))
        .and(body_string_contains("grant_type=authorization_code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "at-neu", "refresh_token": "rt-neu", "expires_in": 3599, "scope": "x"})))
        .mount(&server)
        .await;
    let sess = oauth::start_with(&ep, "test-client.apps.googleusercontent.com", "cs-test", None).await.unwrap();
    let q = query(&sess.auth_url);
    assert!(sess.auth_url.starts_with(&ep.auth_url));
    assert_eq!(q["code_challenge_method"], "S256");
    assert_eq!(q["code_challenge"].len(), 43);
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["access_type"], "offline");
    assert_eq!(q["prompt"], "consent");
    assert!(q["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert!(q["state"].len() >= 32);
    let scopes: Vec<&str> = q["scope"].split(' ').collect();
    assert!(scopes.contains(&"https://www.googleapis.com/auth/calendar.events"));
    assert!(scopes.contains(&"https://www.googleapis.com/auth/tasks"));
    assert!(!scopes.contains(&"https://www.googleapis.com/auth/calendar"), "kein Voll-Scope");
    let redirect = sess.redirect_uri.clone();
    let state = q["state"].clone();
    let challenge = q["code_challenge"].clone();
    let waiter = tokio::spawn(sess.wait(Duration::from_secs(20)));

    let http = mk_sync::http::client(true).unwrap();
    // Nebenanfrage des Browsers wird ignoriert
    let r = http.get(format!("{redirect}/favicon.ico")).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 404);
    // Echte Weiterleitung
    let r = http.get(format!("{redirect}/?state={state}&code=4%2Fcode-abc&scope=x")).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    assert_eq!(r.headers().get("referrer-policy").unwrap(), "no-referrer");
    let html = r.text().await.unwrap();
    assert!(html.contains("Anmeldung abgeschlossen"));
    assert!(html.contains("Fenster schliessen"));

    let tokens = waiter.await.unwrap().unwrap();
    assert_eq!(tokens.refresh_token.as_deref(), Some("rt-neu"));
    let reqs = server.received_requests().await.unwrap();
    let tok = reqs.iter().find(|r| r.url.path() == "/token").unwrap();
    let form: std::collections::HashMap<String, String> = url::form_urlencoded::parse(&tok.body).into_owned().collect();
    assert_eq!(form["code"], "4/code-abc");
    assert_eq!(form["redirect_uri"], redirect);
    assert_eq!(form["client_id"], "test-client.apps.googleusercontent.com");
    assert_eq!(oauth::code_challenge(&form["code_verifier"]), challenge, "PKCE-Verifier passt zur Challenge");
    assert!(form["code_verifier"].len() >= 43);
    // Listener ist geschlossen
    assert!(http.get(&redirect).send().await.is_err());
}

#[tokio::test]
async fn oauth_rejects_wrong_state_and_errors() {
    let server = MockServer::start().await;
    let ep = Endpoints::with_base(&server.uri());
    let http = mk_sync::http::client(true).unwrap();

    let sess = oauth::start_with(&ep, "test-client.apps.googleusercontent.com", "", None).await.unwrap();
    let redirect = sess.redirect_uri.clone();
    let waiter = tokio::spawn(sess.wait(Duration::from_secs(20)));
    let r = http.get(format!("{redirect}/?state=falsch&code=abc")).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 400);
    let err = waiter.await.unwrap().unwrap_err();
    assert!(err.to_string().contains("state"), "{err}");
    assert!(server.received_requests().await.unwrap().is_empty(), "kein Token-Tausch bei falschem state");

    // Nutzer bricht ab
    let sess = oauth::start_with(&ep, "test-client.apps.googleusercontent.com", "", None).await.unwrap();
    let state = query(&sess.auth_url)["state"].clone();
    let redirect = sess.redirect_uri.clone();
    let waiter = tokio::spawn(sess.wait(Duration::from_secs(20)));
    http.get(format!("{redirect}/?state={state}&error=access_denied")).send().await.unwrap();
    assert!(waiter.await.unwrap().unwrap_err().to_string().contains("abgebrochen"));

    // Zeitüberschreitung
    let sess = oauth::start_with(&ep, "test-client.apps.googleusercontent.com", "", None).await.unwrap();
    assert!(sess.wait(Duration::from_millis(200)).await.is_err());

    // Ungültige Client-ID und unsichere Adressen
    assert!(oauth::start_with(&ep, "x y", "", None).await.is_err());
    assert!(oauth::start_with(&Endpoints::with_base("http://example.org"), "abc", "", None).await.is_err());
}

#[tokio::test]
async fn finish_login_and_revoke() {
    let server = MockServer::start().await;
    let ep = Endpoints::with_base(&server.uri());
    Mock::given(method("GET"))
        .and(path("/calendar/v3/users/me/calendarList/primary"))
        .and(header("Authorization", "Bearer at-neu"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "bea@example.com", "primary": true})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/revoke"))
        .and(body_string_contains("token=rt-neu"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let store = Store::open_in_memory().unwrap();
    let secrets = MemorySecrets::default();
    let tokens = oauth::Tokens { access_token: "at-neu".into(), refresh_token: Some("rt-neu".into()), expires_in: 3600, scope: None };
    let acc = mk_google::finish_login_with(&store, &secrets, "cid.apps.googleusercontent.com", "geheim", &tokens, &ep).await.unwrap();
    assert_eq!(acc.config["email"], "bea@example.com");
    assert_eq!(acc.config["client_id"], "cid.apps.googleusercontent.com");
    assert!(!acc.config.to_string().contains("rt-neu") && !acc.config.to_string().contains("geheim"), "keine Geheimnisse in der Datenbank");
    assert_eq!(secrets.get(&acc.id, "refresh_token").await.unwrap().as_deref(), Some("rt-neu"));
    assert_eq!(secrets.get(&acc.id, "client_secret").await.unwrap().as_deref(), Some("geheim"));
    // Zweite Anmeldung mit derselben Adresse → kein doppeltes Konto
    let acc2 = mk_google::finish_login_with(&store, &secrets, "cid.apps.googleusercontent.com", "geheim", &tokens, &ep).await.unwrap();
    assert_eq!(acc.id, acc2.id);
    assert_eq!(store.accounts().unwrap().len(), 1);

    mk_google::revoke_account_with(&acc, &secrets, &ep).await.unwrap();
    assert_eq!(secrets.get(&acc.id, "refresh_token").await.unwrap(), None);
    assert_eq!(server.received_requests().await.unwrap().iter().filter(|r| r.url.path() == "/revoke").count(), 1);
}

// ------------------------------------------------------------------ Kein Datenverlust

/// Antwort, während der gleichzeitig jemand in der App etwas ändert.
struct Waehrenddessen<F: Fn(&Store) + Send + Sync> {
    store: std::sync::Arc<Store>,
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

#[tokio::test]
async fn aenderung_waehrend_des_hochladens_bleibt_erhalten() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let id = env.item(&main, "ev2").id;
    titel_setzen(&env.store, &id, "Erste");
    env.reset().await;
    let i = id.clone();
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ev2")))
        .and(header("If-Match", "\"e2\""))
        .respond_with(Waehrenddessen {
            store: env.store.clone(),
            aktion: move |s| titel_setzen(s, &i, "Zweite"),
            antwort: ResponseTemplate::new(200).set_body_json(single_event("\"e3\"", "Erste")),
        })
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    env.sync().await;
    let it = env.store.item(&id).unwrap();
    assert_eq!(it.event().unwrap().summary, "Zweite");
    assert!(it.dirty);

    env.reset().await;
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ev2")))
        .and(header("If-Match", "\"e3\""))
        .and(body_string_contains("Zweite"))
        .respond_with(ResponseTemplate::new(200).set_body_json(single_event("\"e4\"", "Zweite")))
        .expect(1)
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!((rep.uploaded, rep.conflicts), (1, 0));
    assert!(!env.store.item(&id).unwrap().dirty);
    env.server.verify().await;
}

#[tokio::test]
async fn aenderung_waehrend_der_konfliktloesung_bleibt_als_kopie() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let id = env.item(&main, "ev2").id;
    titel_setzen(&env.store, &id, "Erste");
    env.reset().await;
    Mock::given(method("PUT")).and(path(format!("{EVENTS}/ev2"))).respond_with(ResponseTemplate::new(412)).mount(&env.server).await;
    let i = id.clone();
    Mock::given(method("GET"))
        .and(path(format!("{EVENTS}/ev2")))
        .respond_with(Waehrenddessen {
            store: env.store.clone(),
            aktion: move |s| titel_setzen(s, &i, "Zweite"),
            antwort: ResponseTemplate::new(200).set_body_json(single_event("\"e9\"", "Server")),
        })
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    env.sync().await;
    let titel: Vec<String> = env.store.items_of(&main.id).unwrap().iter().filter_map(|i| i.event()).map(|e| e.summary).collect();
    assert!(titel.contains(&"Server".to_string()), "{titel:?}");
    assert!(titel.iter().any(|t| t.starts_with("Zweite")), "neueste lokale Fassung bleibt: {titel:?}");
}

#[tokio::test]
async fn rueckgaengig_nach_dem_abgleich() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let vorher = env.item(&main, "ev2");
    let alter_titel = vorher.event().unwrap().summary;
    titel_setzen(&env.store, &vorher.id, "Vertippt");
    env.reset().await;
    Mock::given(method("PUT")).and(path(format!("{EVENTS}/ev2"))).and(header("If-Match", "\"e2\"")).respond_with(ResponseTemplate::new(200).set_body_json(single_event("\"e3\"", "Vertippt"))).mount(&env.server).await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    env.sync().await;
    mk_core::edit::revert(&env.store, Some(vorher.clone()), &vorher.id).unwrap();

    env.reset().await;
    Mock::given(method("PUT"))
        .and(path(format!("{EVENTS}/ev2")))
        .and(header("If-Match", "\"e3\""))
        .and(body_string_contains(alter_titel.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(single_event("\"e4\"", &alter_titel)))
        .expect(1)
        .mount(&env.server)
        .await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!((rep.uploaded, rep.conflicts), (1, 0));
    env.server.verify().await;
}

#[tokio::test]
async fn geloeschten_termin_nach_dem_abgleich_wiederherstellen() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let main = env.cal(PRIMARY);
    let vorher = env.item(&main, "ev2");
    env.store.delete_local(&vorher.id).unwrap();
    env.reset().await;
    Mock::given(method("DELETE")).and(path(format!("{EVENTS}/ev2"))).respond_with(ResponseTemplate::new(204)).mount(&env.server).await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    env.sync().await;
    mk_core::edit::revert(&env.store, Some(vorher.clone()), &vorher.id).unwrap();

    // Google kennt die UID noch vom gelöschten Termin und lehnt sie ab → ohne UID neu anlegen
    env.reset().await;
    Mock::given(method("POST")).and(path(EVENTS)).and(body_string_contains("iCalUID")).respond_with(ResponseTemplate::new(409)).mount(&env.server).await;
    Mock::given(method("GET"))
        .and(path(EVENTS))
        .and(query_param("iCalUID", vorher.uid.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [{"id": "ev2", "status": "cancelled"}]})))
        .with_priority(1)
        .mount(&env.server)
        .await;
    let mut neu = single_event("\"n1\"", "Heiligabend");
    neu["id"] = json!("ev2neu");
    neu["iCalUID"] = json!("ev2neu@google.com");
    Mock::given(method("POST")).and(path(EVENTS)).respond_with(ResponseTemplate::new(200).set_body_json(neu)).with_priority(9).mount(&env.server).await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    let rep = env.sync().await;
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let it = env.store.item(&vorher.id).unwrap();
    assert_eq!(it.remote_id.as_deref(), Some("ev2neu"));
    assert!(!it.dirty);
    assert_eq!(it.event().unwrap().summary, vorher.event().unwrap().summary);
}

async fn nur_kalenderliste(env: &Env, items: Value) {
    env.server.reset().await;
    Mock::given(method("GET"))
        .and(path("/calendar/v3/users/me/calendarList"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": items})))
        .mount(&env.server)
        .await;
    env.mount_basics().await;
}

#[tokio::test]
async fn fehlender_google_kalender_und_leere_liste() {
    let env = Env::new().await;
    mount_full_sync(&env).await;
    env.sync().await;
    let hol = env.cal("de.german#holiday@group.v.calendar.google.com");
    let projekt = env.store.upsert_calendar(&Calendar::new(&env.account.id, "projekt@group", "Projekt", "#112233")).unwrap();
    let ev = EventData::new("Ungesendet", IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()), IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()));
    let id = env.store.save_local(&projekt.id, None, &ev.to_new_calendar(), None).unwrap().id;

    // Leere Antwort: nichts löschen, nichts senden
    nur_kalenderliste(&env, json!([])).await;
    let rep = env.sync().await;
    assert_eq!(env.store.calendars_of(&env.account.id).unwrap().len(), 3);
    assert!(rep.errors.iter().any(|e| e.contains("Projekt")), "{:?}", rep.errors);

    // Vollständige Antwort: sauberer Kalender geht, der mit ungesendeten Änderungen bleibt
    nur_kalenderliste(&env, json!([{"id": PRIMARY, "summary": "Anna", "primary": true, "accessRole": "owner"}])).await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    let rep = env.sync().await;
    assert!(env.store.calendar(&hol.id).is_err());
    assert!(env.store.item(&id).unwrap().dirty);
    assert_eq!(rep.errors.len(), 1, "{:?}", rep.errors);
    assert!(!env.server.received_requests().await.unwrap().iter().any(|r| r.url.path().contains("projekt")));
}

#[tokio::test]
async fn fehlende_aufgabenliste_und_leere_antwort() {
    let env = Env::new().await;
    let mut listen = Vec::new();
    for (rid, name) in [("tasks:L1", "Haushalt"), ("tasks:L2", "Leer")] {
        let mut k = Calendar::new(&env.account.id, rid, name, "#112233");
        k.supports_events = false;
        listen.push(env.store.upsert_calendar(&k).unwrap());
    }
    let id = env.store.save_local(&listen[0].id, None, &TaskData::new("Ungesendet").to_new_calendar(), None).unwrap().id;
    mount_full_sync(&env).await;
    let rep = env.sync().await; // Aufgabenlisten: leere Antwort
    assert_eq!(env.store.calendars_of(&env.account.id).unwrap().iter().filter(|c| c.supports_tasks).count(), 2);
    assert_eq!(rep.errors.len(), 2, "{:?}", rep.errors);

    env.server.reset().await;
    Mock::given(method("GET"))
        .and(path("/tasks/v1/users/@me/lists"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [{"id": "L9", "title": "Andere"}]})))
        .mount(&env.server)
        .await;
    env.mount_basics().await;
    Mock::given(method("GET")).and(path("/tasks/v1/lists/L9/tasks")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []}))).mount(&env.server).await;
    mount_incremental(&env, "tok1", json!([]), "tok1").await;
    let rep = env.sync().await;
    assert!(env.store.item(&id).unwrap().dirty);
    assert!(env.store.calendar(&listen[1].id).is_err());
    assert_eq!(rep.errors.len(), 1, "{:?}", rep.errors);
}

#[tokio::test]
async fn aufgabe_waehrend_des_hochladens_geaendert() {
    let env = Env::new().await;
    mount_tasks_env(&env).await;
    let leer = || Mock::given(method("GET")).and(path("/tasks/v1/lists/L1/tasks")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})));
    leer().mount(&env.server).await;
    env.sync().await;
    let list = env.cal("tasks:L1");
    let id = env.store.save_local(&list.id, None, &TaskData::new("Erste").to_new_calendar(), None).unwrap().id;
    let i = id.clone();
    Mock::given(method("POST"))
        .and(path("/tasks/v1/lists/L1/tasks"))
        .respond_with(Waehrenddessen {
            store: env.store.clone(),
            aktion: move |s| titel_setzen(s, &i, "Zweite"),
            antwort: ResponseTemplate::new(200).set_body_json(json!({"id": "t9", "etag": "\"a\"", "title": "Erste", "status": "needsAction"})),
        })
        .mount(&env.server)
        .await;
    env.sync().await;
    let it = env.store.item(&id).unwrap();
    assert_eq!(it.task().unwrap().summary, "Zweite");
    assert!(it.dirty);
    assert_eq!(it.remote_id.as_deref(), Some("t9"));

    mount_tasks_env(&env).await;
    leer().mount(&env.server).await;
    Mock::given(method("PATCH"))
        .and(path("/tasks/v1/lists/L1/tasks/t9"))
        .and(header("If-Match", "\"a\""))
        .and(body_string_contains("Zweite"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "t9", "etag": "\"b\"", "title": "Zweite", "status": "needsAction"})))
        .expect(1)
        .mount(&env.server)
        .await;
    env.sync().await;
    assert_eq!(env.store.dirty_count(), 0);
    env.server.verify().await;
}
