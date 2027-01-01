// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Datumsberechnung: Abstand zwischen zwei Tagen und Tage dazu- oder wegzählen
use chrono::{Datelike, Months, NaiveDate};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abstand { pub jahre: u32, pub monate: u32, pub wochen: u32, pub tage: u32, pub alle: u32 }
/// Reihenfolge der beiden Tage ist gleichgültig. Der 31. Januar plus ein Monat ist der letzte Tag im Februar.
pub fn abstand(a: NaiveDate, b: NaiveDate) -> Abstand {
    let (a, b) = if a <= b { (a, b) } else { (b, a) }; let mut m = (b.year() - a.year()) as u32 * 12 + b.month() - a.month(); while a.checked_add_months(Months::new(m)).is_none_or(|d| d > b) { m -= 1 }
    let rest = (b - a.checked_add_months(Months::new(m)).unwrap()).num_days() as u32; Abstand { jahre: m / 12, monate: m % 12, wochen: rest / 7, tage: rest % 7, alle: (b - a).num_days() as u32 }
}
/// Beim Wegzählen zuerst die Tage, dann Monate und Jahre: So führt der Weg wieder zurück
pub fn zaehlen(a: NaiveDate, minus: bool, jahre: u32, monate: u32, tage: u32) -> Option<NaiveDate> {
    let m = Months::new(jahre * 12 + monate); let t = chrono::Duration::days(tage as i64); let d = if minus { a.checked_sub_signed(t)?.checked_sub_months(m)? } else { a.checked_add_months(m)?.checked_add_signed(t)? }; (1..=9999).contains(&d.year()).then_some(d)
}
/// Eingetipptes Datum lesen. `f` ist das Format des Landes, sein Muster entscheidet, was Tag und was Monat ist.
pub fn lesen(s: &str, f: &kern::format::Format) -> Option<NaiveDate> {
    let z: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|t| !t.is_empty()).collect(); let [a, b, c] = z[..] else { return None }; if z.iter().any(|t| t.len() > 4) { return None } let n = |t: &str| t.parse::<i32>().ok();
    let jahr = |t: &str| n(t).map(|j| if t.len() <= 2 { let heute = chrono::Local::now().year(); let j = heute / 100 * 100 + j; if j > heute + 50 { j - 100 } else { j } } else { j });
    let muster = f.datum(NaiveDate::from_ymd_opt(2033, 11, 22)?); let (j, m, t) = if a.len() == 4 || muster.starts_with("2033") { (jahr(a)?, n(b)?, n(c)?) } else if muster.starts_with("11") { (jahr(c)?, n(a)?, n(b)?) } else { (jahr(c)?, n(b)?, n(a)?) }; NaiveDate::from_ymd_opt(j, m as u32, t as u32).filter(|d| d.year() >= 1)
}
#[cfg(test)]
mod tests { use super::*;
    fn d(j: i32, m: u32, t: u32) -> NaiveDate { NaiveDate::from_ymd_opt(j, m, t).unwrap() }
    #[test] fn abstaende() {
        let a = |x, y| { let a = abstand(x, y); (a.jahre, a.monate, a.wochen, a.tage, a.alle) }; assert_eq!(a(d(2026, 12, 26), d(2027, 6, 30)), (0, 6, 0, 4, 186)); assert_eq!(a(d(2027, 6, 30), d(2026, 12, 26)), (0, 6, 0, 4, 186)); assert_eq!(a(d(2024, 2, 29), d(2025, 2, 28)), (1, 0, 0, 0, 365)); assert_eq!(a(d(2026, 1, 31), d(2026, 3, 1)), (0, 1, 0, 1, 29)); assert_eq!(a(d(1291, 8, 1), d(2026, 8, 1)).0, 735); assert_eq!(a(d(2026, 5, 5), d(2026, 5, 5)), (0, 0, 0, 0, 0)); assert_eq!(a(d(2026, 12, 1), d(2026, 12, 24)), (0, 0, 3, 2, 23)); assert_eq!(a(d(1, 1, 1), d(9999, 12, 31)).4, 3652058);
    }
    #[test] fn zaehlt() { assert_eq!(zaehlen(d(2026, 1, 31), false, 0, 1, 0), Some(d(2026, 2, 28))); assert_eq!(zaehlen(d(2026, 12, 29), false, 1, 2, 3), Some(d(2028, 3, 3))); assert_eq!(zaehlen(d(2026, 12, 29), true, 0, 0, 363), Some(d(2025, 12, 31))); assert_eq!(zaehlen(d(9999, 12, 31), false, 0, 0, 1), None); assert_eq!(zaehlen(d(1, 1, 1), true, 0, 0, 1), None); assert_eq!(zaehlen(d(2024, 2, 29), false, 999, 0, 0), Some(d(3023, 2, 28))); }
    #[test] fn liest() { let f = |l: &str| kern::format::Format::aus(l, l, l); let (ch, us) = (f("de_CH"), f("en_US")); assert_eq!(lesen("1.8.1291", &ch), Some(d(1291, 8, 1))); assert_eq!(lesen("31.12.26", &ch), Some(d(2026, 12, 31))); assert_eq!(lesen("12/31/2026", &us), Some(d(2026, 12, 31))); assert_eq!(lesen("2026-12-31", &ch), Some(d(2026, 12, 31))); assert_eq!(lesen("1.1.99", &ch), Some(d(1999, 1, 1))); for s in ["", "31.2.2026", "1.1", "1.2.3.4", "abc", "99999.1.1", "0.0.0"] { assert_eq!(lesen(s, &ch), None, "{s}") } }
}
