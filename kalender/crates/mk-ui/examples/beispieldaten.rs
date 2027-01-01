// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Legt eine Datenbank mit erfundenen Beispielen rund um heute an (nur für Bilder und Prüfungen).
//! Aufruf: `beispieldaten <datei.db>`

use chrono::{Duration, Local, NaiveDate};
use mk_core::edit;
use mk_core::ical::IcalTime;
use mk_core::model::{Alarm, EventData, TaskData};
use mk_core::store::{AccountKind, Calendar, Store};

fn main() -> anyhow::Result<()> {
    let datei = std::env::args().nth(1).expect("Datei fehlt");
    let s = Store::open(std::path::Path::new(&datei))?;
    let ordner = std::path::Path::new(&datei).with_file_name("lokal");
    let konto = s.add_account(AccountKind::Local, "Auf diesem Computer", serde_json::json!({"path": ordner.to_string_lossy()}))?;
    let k = |id: &str, name: &str, farbe: &str| s.upsert_calendar(&Calendar::new(&konto.id, id, name, farbe)).map(|c| c.id);
    let (familie, arbeit, privat) = (k("familie", "Familie", "#1d9e75")?, k("arbeit", "Arbeit", "#378add")?, k("privat", "Privat", "#7f77dd")?);
    let heute = Local::now().date_naive();
    let z = |d: NaiveDate, h: u32, m: u32| IcalTime::Zoned(d.and_hms_opt(h, m, 0).unwrap(), "Europe/Zurich".into());
    for (kal, titel, tag, von, bis, ort) in [
        (&arbeit, "Team-Call", 1, (9, 30), (10, 0), "Videoanruf"),
        (&familie, "Zahnarzt", 1, (15, 0), (15, 45), "Bahnhofstrasse 12"),
        (&privat, "Kino mit Lea", 0, (20, 15), (22, 30), "Kino Rex"),
        (&familie, "Brunch", 0, (10, 0), (12, 0), "bei Oma"),
        (&arbeit, "Jahresabschluss", 2, (10, 0), (12, 0), "Raum 3"),
        (&privat, "Handwerker", 2, (10, 30), (11, 30), "Heizung prüfen"),
        (&privat, "Skitag", 3, (8, 0), (17, 0), "Flumserberg"),
        (&familie, "Elternabend", -10, (19, 0), (20, 30), "Schulhaus Mitte"),
        (&privat, "Yoga", -6, (17, 0), (18, 0), "Studio Nord"),
        (&arbeit, "Planung", -4, (14, 0), (15, 0), "Raum 1"),
        (&privat, "Silvesteressen", 4, (19, 0), (23, 0), "bei Jonas"),
    ] {
        let d = heute + Duration::days(tag);
        let mut e = EventData::new(titel, z(d, von.0, von.1), z(d, bis.0, bis.1));
        e.location = ort.into();
        e.alarms.push(Alarm::before_minutes(15));
        edit::create_event(&s, kal, &e)?;
    }
    for (kal, titel, tag) in [(&familie, "Steuerunterlagen sortieren", Some(-1)), (&privat, "Geschenke umtauschen", Some(0)), (&arbeit, "Präsentation vorbereiten", Some(4)), (&privat, "Zug buchen", None)] {
        let mut t = TaskData::new(titel);
        t.due = tag.map(|n| IcalTime::Date(heute + Duration::days(n)));
        edit::create_task(&s, kal, &t)?;
    }
    Ok(())
}
