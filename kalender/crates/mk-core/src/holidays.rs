// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gesetzliche Feiertage (offline berechnet) für Deutschland, Österreich und die Schweiz.
//!
//! Region: "DE", "DE-BY" (Bundesland), "AT", "CH", "CH-ZH" (Kanton). Leer = keine.

use crate::i18n::Tx;
use chrono::{Datelike, Duration, NaiveDate, Weekday};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: &'static str,
    /// Sprachneutraler Schlüssel
    pub tx: Tx,
}

/// Ostersonntag (gregorianisch, Gauss/Anonymer Algorithmus).
pub fn easter(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = ((h + l - 7 * m + 114) % 31) + 1;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32).unwrap()
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Buss- und Bettag (Sachsen): Mittwoch vor dem 23. November.
fn buss_und_bettag(y: i32) -> NaiveDate {
    let mut x = d(y, 11, 22);
    while x.weekday() != Weekday::Wed {
        x -= Duration::days(1);
    }
    x
}

/// Eidgenössischer Dank-, Buss- und Bettag: 3. Sonntag im September (Montag danach in einigen Kantonen frei).
fn bettag(y: i32) -> NaiveDate {
    let mut x = d(y, 9, 1);
    while x.weekday() != Weekday::Sun {
        x += Duration::days(1);
    }
    x + Duration::days(14)
}

pub fn holidays(region: &str, year: i32) -> Vec<Holiday> {
    let region = region.trim().to_ascii_uppercase();
    let (country, sub) = match region.split_once('-') {
        Some((c, s)) => (c.to_string(), s.to_string()),
        None => (region.clone(), String::new()),
    };
    let e = easter(year);
    let mut v: Vec<Holiday> = Vec::new();
    let mut add = |date: NaiveDate, tx: Tx| v.push(Holiday { date, name: tx.s(), tx });
    let s = sub.as_str();
    match country.as_str() {
        "DE" => {
            add(d(year, 1, 1), Tx::HNewYear);
            if matches!(s, "BW" | "BY" | "ST") {
                add(d(year, 1, 6), Tx::HEpiphany);
            }
            if matches!(s, "BE" | "MV") {
                add(d(year, 3, 8), Tx::HWomensDay);
            }
            add(e - Duration::days(2), Tx::HGoodFriday);
            if s == "BB" {
                add(e, Tx::HEasterSunday);
            }
            add(e + Duration::days(1), Tx::HEasterMonday);
            add(d(year, 5, 1), Tx::HLabourDay);
            add(e + Duration::days(39), Tx::HAscension);
            if s == "BB" {
                add(e + Duration::days(49), Tx::HWhitSunday);
            }
            add(e + Duration::days(50), Tx::HWhitMonday);
            if matches!(s, "BW" | "BY" | "HE" | "NW" | "RP" | "SL") {
                add(e + Duration::days(60), Tx::HCorpusChristi);
            }
            if matches!(s, "SL") {
                add(d(year, 8, 15), Tx::HAssumption);
            }
            if s == "TH" {
                add(d(year, 9, 20), Tx::HChildrensDay);
            }
            add(d(year, 10, 3), Tx::HGermanUnity);
            if matches!(s, "BB" | "MV" | "SN" | "ST" | "TH" | "HB" | "HH" | "NI" | "SH") {
                add(d(year, 10, 31), Tx::HReformation);
            }
            if matches!(s, "BW" | "BY" | "NW" | "RP" | "SL") {
                add(d(year, 11, 1), Tx::HAllSaints);
            }
            if s == "SN" {
                add(buss_und_bettag(year), Tx::HRepentance);
            }
            add(d(year, 12, 25), Tx::HChristmas1);
            add(d(year, 12, 26), Tx::HChristmas2);
        }
        "AT" => {
            add(d(year, 1, 1), Tx::HNewYear);
            add(d(year, 1, 6), Tx::HEpiphany);
            add(e + Duration::days(1), Tx::HEasterMonday);
            add(d(year, 5, 1), Tx::HAtStateDay);
            add(e + Duration::days(39), Tx::HAscension);
            add(e + Duration::days(50), Tx::HWhitMonday);
            add(e + Duration::days(60), Tx::HCorpusChristi);
            add(d(year, 8, 15), Tx::HAssumption);
            add(d(year, 10, 26), Tx::HAtNational);
            add(d(year, 11, 1), Tx::HAllSaints);
            add(d(year, 12, 8), Tx::HImmaculate);
            add(d(year, 12, 25), Tx::HAtChristmas);
            add(d(year, 12, 26), Tx::HAtStephen);
        }
        "CH" => {
            add(d(year, 1, 1), Tx::HNewYear);
            if !matches!(s, "NE" | "VS" | "GE" | "JU" | "TI") {
                add(d(year, 1, 2), Tx::HBerchtold);
            }
            if !matches!(s, "VS" | "TI") {
                add(e - Duration::days(2), Tx::HGoodFriday);
                add(e + Duration::days(1), Tx::HEasterMonday);
            }
            if matches!(s, "BS" | "BL" | "SH" | "ZH" | "AG" | "TG" | "NE" | "JU" | "SO" | "TI") {
                add(d(year, 5, 1), Tx::HLabourDay);
            }
            add(e + Duration::days(39), Tx::HChAscension);
            if !matches!(s, "VS") {
                add(e + Duration::days(50), Tx::HWhitMonday);
            }
            if matches!(s, "LU" | "UR" | "SZ" | "OW" | "NW" | "ZG" | "FR" | "SO" | "AI" | "AG" | "TI" | "VS" | "JU") {
                add(e + Duration::days(60), Tx::HCorpusChristi);
            }
            add(d(year, 8, 1), Tx::HSwissNational);
            if matches!(s, "LU" | "UR" | "SZ" | "OW" | "NW" | "ZG" | "FR" | "SO" | "AI" | "AG" | "TI" | "VS" | "JU") {
                add(d(year, 8, 15), Tx::HAssumption);
            }
            if s == "VD" {
                add(bettag(year) + Duration::days(1), Tx::HBettagMonday);
            }
            if matches!(s, "LU" | "UR" | "SZ" | "OW" | "NW" | "ZG" | "FR" | "SO" | "GL" | "AI" | "SG" | "AG" | "TI" | "VS" | "JU") {
                add(d(year, 11, 1), Tx::HAllSaints);
            }
            if matches!(s, "LU" | "UR" | "SZ" | "OW" | "NW" | "ZG" | "FR" | "AI" | "TI" | "VS") {
                add(d(year, 12, 8), Tx::HImmaculate);
            }
            add(d(year, 12, 25), Tx::HChristmas);
            if !matches!(s, "NE" | "VS" | "GE" | "JU" | "VD") {
                add(d(year, 12, 26), Tx::HStephen);
            }
            if s == "GE" {
                add(d(year, 12, 31), Tx::HGeneva);
            }
        }
        _ => {}
    }
    v.sort_by_key(|h| h.date);
    v
}

/// Feiertage in einem Datumsbereich (inklusive).
pub fn between(region: &str, from: NaiveDate, to: NaiveDate) -> Vec<Holiday> {
    if region.trim().is_empty() {
        return Vec::new();
    }
    (from.year()..=to.year())
        .flat_map(|y| holidays(region, y))
        .filter(|h| h.date >= from && h.date <= to)
        .collect()
}

/// Auswahlliste für die Einstellungen.
pub const REGIONS: &[(&str, Tx)] = &[
    ("", Tx::RegionNone),
    ("DE", Tx::CountryDe),
    ("DE-BW", Tx::DeBw),
    ("DE-BY", Tx::DeBy),
    ("DE-BE", Tx::DeBe),
    ("DE-BB", Tx::DeBb),
    ("DE-HB", Tx::DeHb),
    ("DE-HH", Tx::DeHh),
    ("DE-HE", Tx::DeHe),
    ("DE-MV", Tx::DeMv),
    ("DE-NI", Tx::DeNi),
    ("DE-NW", Tx::DeNw),
    ("DE-RP", Tx::DeRp),
    ("DE-SL", Tx::DeSl),
    ("DE-SN", Tx::DeSn),
    ("DE-ST", Tx::DeSt),
    ("DE-SH", Tx::DeSh),
    ("DE-TH", Tx::DeTh),
    ("AT", Tx::CountryAt),
    ("CH", Tx::CountryCh),
    ("CH-AG", Tx::ChAg),
    ("CH-BE", Tx::ChBe),
    ("CH-BL", Tx::ChBl),
    ("CH-BS", Tx::ChBs),
    ("CH-FR", Tx::ChFr),
    ("CH-GE", Tx::ChGe),
    ("CH-GR", Tx::ChGr),
    ("CH-LU", Tx::ChLu),
    ("CH-SG", Tx::ChSg),
    ("CH-SO", Tx::ChSo),
    ("CH-TG", Tx::ChTg),
    ("CH-TI", Tx::ChTi),
    ("CH-VD", Tx::ChVd),
    ("CH-VS", Tx::ChVs),
    ("CH-ZG", Tx::ChZg),
    ("CH-ZH", Tx::ChZh),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn easter_dates() {
        assert_eq!(easter(2026), d(2026, 4, 5));
        assert_eq!(easter(2027), d(2027, 3, 28));
        assert_eq!(easter(2024), d(2024, 3, 31));
    }
    #[test]
    fn regions() {
        let by = holidays("DE-BY", 2026);
        assert!(by.iter().any(|h| h.tx == Tx::HCorpusChristi && h.date == d(2026, 6, 4)));
        assert!(!holidays("DE-BE", 2026).iter().any(|h| h.tx == Tx::HCorpusChristi));
        assert_eq!(holidays("DE", 2026).len(), 9);
        assert!(holidays("CH-ZH", 2026).iter().any(|h| h.tx == Tx::HBerchtold));
        assert!(holidays("AT", 2026).iter().any(|h| h.tx == Tx::HAtNational));
        assert_eq!(buss_und_bettag(2026), d(2026, 11, 18));
        assert!(between("", d(2026, 1, 1), d(2026, 12, 31)).is_empty());
    }
}
