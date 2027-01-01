// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kalenderblatt: sechs Wochen zu sieben Tagen
use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

pub struct Blatt { pub tage: Vec<NaiveDate>, pub monat: NaiveDate }
/// Blatt für den Monat, in dem `tag` liegt, versetzt um `versatz` Monate
pub fn blatt(tag: NaiveDate, versatz: i32, erster: Weekday) -> Blatt {
    let m = tag.with_day(1).unwrap();
    let monat = if versatz >= 0 { m.checked_add_months(Months::new(versatz as u32)) } else { m.checked_sub_months(Months::new(versatz.unsigned_abs())) }.unwrap_or(m);
    let vor = (7 + monat.weekday().num_days_from_monday() - erster.num_days_from_monday()) % 7;
    let a = monat.checked_sub_days(Days::new(vor.into())).unwrap_or(monat);
    Blatt { tage: (0..42).filter_map(|i| a.checked_add_days(Days::new(i))).collect(), monat }
}
/// Kalenderwoche nach ISO 8601 für die Zeile, die mit `tag` beginnt
pub fn woche(tag: NaiveDate) -> u32 {
    // Der Donnerstag der Zeile bestimmt die Woche
    (0..7).filter_map(|i| tag.checked_add_days(Days::new(i))).find(|d| d.weekday() == Weekday::Thu).unwrap_or(tag).iso_week().week()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u32, t: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, t).unwrap() }
    #[test] fn dezember() {
        let b = blatt(d(2026, 12, 27), 0, Weekday::Mon);
        assert_eq!(b.tage[0], d(2026, 11, 30)); assert_eq!(b.tage.len(), 42); assert_eq!(b.monat, d(2026, 12, 1));
        assert_eq!(blatt(d(2026, 12, 27), 0, Weekday::Sun).tage[0], d(2026, 11, 29));
    }
    #[test] fn blaettern() {
        assert_eq!(blatt(d(2026, 12, 31), 1, Weekday::Mon).monat, d(2027, 1, 1));
        assert_eq!(blatt(d(2026, 3, 31), -1, Weekday::Mon).monat, d(2026, 2, 1));
    }
    #[test] fn kalenderwoche() { assert_eq!(woche(d(2026, 12, 28)), 53); assert_eq!(woche(d(2027, 1, 4)), 1); }
}
