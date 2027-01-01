// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hilfsprogramm für den Durchlauftest: legt Testeinträge in einer Datenbank an.
//! Aufruf: e2e_seed <datenbank>

use chrono::{Duration, Utc};
use mk_core::ical::IcalTime;
use mk_core::model::{Alarm, AlarmTrigger, EventData, TaskData};
use mk_core::store::Store;

fn main() -> anyhow::Result<()> {
    let db = std::env::args().nth(1).expect("Pfad zur Datenbank");
    let store = Store::open(std::path::Path::new(&db))?;
    let cal = store.calendars()?.into_iter().find(|c| c.name == "Persönlich").expect("Kalender Persönlich");
    let now = Utc::now();
    // Termin in 10 Minuten, Erinnerung in ca. 3 Sekunden
    let start = now + Duration::minutes(10);
    let mut e = EventData::new("Zahnarzt <Kontrolle> & Co", IcalTime::Utc(start), IcalTime::Utc(start + Duration::minutes(45)));
    e.location = "Praxis Dr. Weber".into();
    e.alarms = vec![Alarm { trigger: AlarmTrigger::Relative { offset_secs: -(600 - 3), related_end: false }, action: "DISPLAY".into(), description: None }];
    mk_core::edit::create_event(&store, &cal.id, &e)?;
    // Verpasste Erinnerung (vor 2 Stunden), muss nachgeholt werden
    let s2 = now - Duration::minutes(90);
    let mut e2 = EventData::new("Team-Call", IcalTime::Utc(s2), IcalTime::Utc(s2 + Duration::hours(3)));
    e2.alarms = vec![Alarm { trigger: AlarmTrigger::Relative { offset_secs: -30 * 60, related_end: false }, action: "DISPLAY".into(), description: None }];
    mk_core::edit::create_event(&store, &cal.id, &e2)?;
    // Aufgabe fällig in 6 Sekunden
    let mut t = TaskData::new("Paket abholen");
    t.due = Some(IcalTime::Utc(now + Duration::seconds(6)));
    mk_core::edit::create_task(&store, &cal.id, &t)?;
    println!("ok");
    Ok(())
}
