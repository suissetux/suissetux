// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeitzonen-Einstellung. Eigene Testdatei (= eigener Prozess), weil die Zeitzone prozessweit gilt.

use std::sync::Arc;

use chrono::{NaiveDate, TimeZone, Timelike, Utc};
use mk_core::edit;
use mk_core::ical::IcalTime;
use mk_core::model::EventData;
use mk_core::settings::Settings;
use mk_core::store::{AccountKind, Calendar, Store};
use mk_ui::app::{App, Message, SetMsg, StrKey};

#[test]
fn einstellung_wirkt_auf_die_anzeige() {
    unsafe { std::env::set_var("TZ", "Europe/Zurich") };
    mk_core::refresh_local_tz();
    let store = Arc::new(Store::open_in_memory().unwrap());
    let acc = store.add_account(AccountKind::Local, "Lokal", serde_json::Value::Null).unwrap();
    let k = store.upsert_calendar(&Calendar::new(&acc.id, "k", "K", "#000000")).unwrap();
    // 22.12., 23:30 UTC = 23.12. 00:30 in Zürich, 23.12. 08:30 in Tokio, 22.12. 18:30 in New York
    let t = Utc.with_ymd_and_hms(2026, 12, 22, 23, 30, 0).unwrap();
    edit::create_event(&store, &k.id, &EventData::new("Anruf", IcalTime::Utc(t), IcalTime::Utc(t + chrono::Duration::minutes(30)))).unwrap();
    let tag = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
    // Ganztägig, noch mit der alten Zeitzone gespeichert
    edit::create_event(&store, &k.id, &EventData::new("Ferien", IcalTime::Date(tag(23)), IcalTime::Date(tag(24)))).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let jetzt = t.with_timezone(&chrono_tz::Europe::Zurich);
    let mut a = App::new(store.clone(), Settings::default(), Some(dir.path().join("e.toml")), Some(jetzt));
    a.inline_io = true;
    let _ = a.reload();
    let tage = |a: &App, titel: &str| -> Vec<NaiveDate> {
        a.data.by_day.iter().filter(|(_, v)| v.iter().any(|i| a.data.occ[*i].summary == titel)).map(|(d, _)| *d).collect()
    };
    assert_eq!((tage(&a, "Anruf"), a.now.hour(), a.today()), (vec![tag(23)], 0, tag(23)));

    for (zone, d, h) in [("America/New_York", 22, 18), ("Asia/Tokyo", 23, 8), ("Pacific/Kiritimati", 23, 13), ("Pacific/Pago_Pago", 22, 12)] {
        let _ = a.update(Message::Set(SetMsg::Str(StrKey::Zeitzone, zone.into())));
        assert_eq!(a.tz().name(), zone);
        assert_eq!((tage(&a, "Anruf"), a.now.hour(), a.today()), (vec![tag(d)], h, tag(d)), "{zone}");
        assert_eq!(tage(&a, "Ferien"), vec![tag(23)], "ganztägig bleibt am selben Tag ({zone})");
    }
    // Unvollständige Eingabe oder leer: Zeitzone des Systems
    for zone in ["Asia/Tok", ""] {
        let _ = a.update(Message::Set(SetMsg::Str(StrKey::Zeitzone, zone.into())));
        assert_eq!((a.tz().name(), tage(&a, "Anruf")), ("Europe/Zurich", vec![tag(23)]));
    }
    // Verwerfen stellt die gespeicherte Zone wieder her
    let _ = a.update(Message::Set(SetMsg::Str(StrKey::Zeitzone, "Asia/Tokyo".into())));
    let _ = a.update(Message::SaveSettings);
    let _ = a.update(Message::DefaultSettings);
    assert_eq!(a.tz().name(), "Europe/Zurich");
    let _ = a.update(Message::RevertSettings);
    assert_eq!((a.tz().name(), a.now.hour()), ("Asia/Tokyo", 8));

    // Gespeicherte Einstellung gilt ab dem Start, und überall im Kern
    let gespeichert = Settings::load_from(&dir.path().join("e.toml"));
    let b = App::new(store, gespeichert, None, Some(jetzt));
    assert_eq!((b.now.hour(), mk_core::local_tz().name()), (8, "Asia/Tokyo"));
}
