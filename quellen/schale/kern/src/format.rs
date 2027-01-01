// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Uhr, Datum, Zahlen und Einheiten nach Systemeinstellung (LC_TIME, LC_NUMERIC, LC_MEASUREMENT)
use chrono::{DateTime, Datelike, Local, Locale, NaiveDate, Weekday};
use crate::sprache::{Sprache, t};

#[derive(Clone, Copy)]
pub struct Format { pub ort: Locale, pub zwoelf: bool, pub erster: Weekday, pub metrisch: bool, pub komma: char }

fn umgebung(fach: &str) -> String {
    ["LC_ALL", fach, "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default()
}
fn locale(wert: &str) -> Locale {
    let w = wert.split(['.', '@']).next().unwrap_or("");
    Locale::try_from(w).unwrap_or_else(|_| match w.split('_').next().unwrap_or("") { "de" => Locale::de_CH, "fr" => Locale::fr_CH, "it" => Locale::it_CH, _ => Locale::en_GB })
}
impl Format {
    pub fn system() -> Self { Self::aus(&umgebung("LC_TIME"), &umgebung("LC_NUMERIC"), &umgebung("LC_MEASUREMENT")) }
    pub fn aus(zeit: &str, zahl: &str, mass: &str) -> Self {
        let ort = locale(zeit);
        let land = |w: &str| w.split(['.', '@']).next().unwrap_or("").split_once('_').map(|x| x.1.to_string()).unwrap_or_default();
        let probe = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(15, 0, 0).unwrap();
        // Zeigt die Uhr des Landes nachmittags „03“ statt „15“, gilt die 12-Stunden-Uhr
        let zwoelf = !probe.and_utc().format_localized("%X", ort).to_string().contains("15");
        // Wochenbeginn nach CLDR; überall sonst Montag
        let erster = match land(zeit).as_str() {
            "US" | "CA" | "MX" | "BR" | "JP" | "IL" | "IN" | "KR" | "TW" | "ZA" | "CO" | "PE" | "VE" | "HK" | "PH" => Weekday::Sun,
            "EG" | "IR" | "AE" | "DZ" | "IQ" | "JO" | "KW" | "LY" | "OM" | "QA" | "SY" => Weekday::Sat,
            _ => Weekday::Mon,
        };
        let metrisch = !matches!(land(mass).as_str(), "US" | "LR" | "MM");
        let komma = match (zahl.split('_').next().unwrap_or(""), land(zahl).as_str()) { ("de" | "it", "CH") | ("de", "LI") | ("en" | "C" | "", _) => '.', _ => ',' };
        Self { ort, zwoelf, erster, metrisch, komma }
    }
    pub fn uhr(&self, d: &DateTime<Local>) -> String { d.format_localized(if self.zwoelf { "%-I:%M %p" } else { "%H:%M" }, self.ort).to_string() }
    /// 27.12.2026, 12/27/2026 …
    pub fn datum(&self, d: NaiveDate) -> String {
        let s = d.format_localized("%x", self.ort).to_string().replace(' ', "");
        // Manche Länder kürzen das Jahr: hier immer vierstellig
        let (j, k) = (d.year().to_string(), format!("{:02}", d.year() % 100));
        if s.contains(&j) { s } else if let Some(r) = s.strip_suffix(&k) { format!("{r}{j}") } else { s }
    }
    /// 27.12.
    pub fn tag_monat(&self, d: NaiveDate) -> String {
        let s = self.datum(d); let j = d.year().to_string();
        let r = s.replace(&j, "");
        if r.ends_with('.') { r } else { r.trim_matches(['/', '-', '.']).to_string() }
    }
    fn name(&self, d: NaiveDate, f: &str) -> String {
        let l = match crate::sprache::aktuell() { Sprache::De => Locale::de_CH, Sprache::Fr => Locale::fr_CH, Sprache::It => Locale::it_CH, Sprache::En => Locale::en_GB };
        d.format_localized(f, l).to_string()
    }
    pub fn wochentag(&self, d: NaiveDate) -> String { gross(&self.name(d, "%A")) }
    pub fn wochentag_kurz(&self, d: NaiveDate) -> String { gross(self.name(d, "%a").trim_end_matches('.')) }
    pub fn monat(&self, d: NaiveDate) -> String { gross(&self.name(d, "%B %Y")) }
    /// Sonntag, 27. Dezember 2026
    pub fn datum_lang(&self, d: NaiveDate) -> String { gross(&match crate::sprache::aktuell() {
        Sprache::De => self.name(d, "%A, %-d. %B %Y"), Sprache::En if self.metrisch => self.name(d, "%A, %-d %B %Y"), Sprache::En => self.name(d, "%A, %B %-d, %Y"), _ => self.name(d, "%A %-d %B %Y"),
    }) }
    /// Heute, 09:12 · Gestern · Freitag · 20. Dezember
    pub fn wann(&self, d: &DateTime<Local>, jetzt: &DateTime<Local>) -> String {
        let (a, b) = (d.date_naive(), jetzt.date_naive());
        match (b - a).num_days() {
            0 => format!("{}, {}", t("Heute"), self.uhr(d)),
            1 => t("Gestern").into(),
            2..=6 => self.wochentag(a),
            _ if a.year() == b.year() => self.name(a, if crate::sprache::aktuell() == Sprache::De { "%-d. %B" } else { "%-d %B" }),
            _ => self.datum(a),
        }
    }
    pub fn grad(&self, celsius: f64) -> String {
        let g = if self.metrisch { celsius } else { celsius * 9.0 / 5.0 + 32.0 }.round() as i64;
        if g < 0 { format!("−{}°", -g) } else { format!("{g}°") }
    }
    pub fn wind(&self, kmh: f64) -> String { if self.metrisch { format!("{} km/h", kmh.round()) } else { format!("{} mph", (kmh / 1.609344).round()) } }
}
fn gross(s: &str) -> String { let mut c = s.chars(); c.next().map(|e| e.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    fn tag() -> NaiveDate { NaiveDate::from_ymd_opt(2026, 12, 27).unwrap() }
    #[test] fn schweiz() {
        let f = Format::aus("de_CH.UTF-8", "de_CH.UTF-8", "de_CH.UTF-8");
        let z = Local.with_ymd_and_hms(2026, 12, 27, 10, 24, 0).unwrap();
        assert_eq!((f.uhr(&z).as_str(), f.datum(tag()).as_str(), f.tag_monat(tag()).as_str()), ("10:24", "27.12.2026", "27.12."));
        assert!(f.metrisch && f.erster == Weekday::Mon && f.komma == '.');
        assert_eq!((f.grad(-1.4).as_str(), f.grad(-0.3).as_str(), f.wind(8.2).as_str()), ("−1°", "0°", "8 km/h"));
    }
    #[test] fn usa() {
        let f = Format::aus("en_US.UTF-8", "en_US.UTF-8", "en_US.UTF-8");
        let z = Local.with_ymd_and_hms(2026, 12, 27, 15, 4, 0).unwrap();
        assert_eq!((f.uhr(&z).as_str(), f.datum(tag()).as_str()), ("3:04 PM", "12/27/2026"));
        assert!(!f.metrisch && f.erster == Weekday::Sun); assert_eq!(f.grad(0.0), "32°");
    }
    #[test] fn frankreich_und_ohne() {
        assert_eq!(Format::aus("fr_CH.UTF-8", "fr_CH", "fr_CH").datum(tag()), "27.12.2026");
        assert_eq!(Format::aus("fr_FR.UTF-8", "fr_FR", "fr_FR").datum(tag()), "27/12/2026");
        assert!(!Format::aus("C.UTF-8", "", "").zwoelf);
    }
}
