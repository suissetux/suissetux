// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tageskurse der Europäischen Zentralbank. Geholt wird nur, wenn die Seite Währung offen ist, und höchstens alle vier Stunden;
//! die Anfrage enthält nichts über den Benutzer. Ohne Netz gilt der letzte gespeicherte Stand mit seinem Datum.
use crate::zahl::Zahl;
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read, path::PathBuf, time::Duration};

pub const ADRESSE: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
const GROESSTE: u64 = 64 << 10; const ALLE: i64 = 4 * 3600; const NACH_FEHLER: i64 = 10 * 60;
/// Name (deutsch, zugleich Schlüssel der Übersetzung) und Nachkommastellen je Währung. Die EZB meldet nur diese; kommt eine dazu, erscheint sie mit ihrem Kürzel.
pub const NAMEN: &[(&str, &str, usize)] = &[("AUD", "Australischer Dollar", 2), ("BGN", "Bulgarischer Lew", 2), ("BRL", "Brasilianischer Real", 2), ("CAD", "Kanadischer Dollar", 2), ("CHF", "Schweizer Franken", 2), ("CNY", "Chinesischer Yuan", 2), ("CZK", "Tschechische Krone", 2), ("DKK", "Dänische Krone", 2), ("EUR", "Euro", 2), ("GBP", "Britisches Pfund", 2), ("HKD", "Hongkong-Dollar", 2), ("HUF", "Ungarischer Forint", 2), ("IDR", "Indonesische Rupiah", 2), ("ILS", "Israelischer Schekel", 2), ("INR", "Indische Rupie", 2), ("ISK", "Isländische Krone", 0), ("JPY", "Japanischer Yen", 0), ("KRW", "Südkoreanischer Won", 0), ("MXN", "Mexikanischer Peso", 2), ("MYR", "Malaysischer Ringgit", 2), ("NOK", "Norwegische Krone", 2), ("NZD", "Neuseeländischer Dollar", 2), ("PHP", "Philippinischer Peso", 2), ("PLN", "Polnischer Zloty", 2), ("RON", "Rumänischer Leu", 2), ("SEK", "Schwedische Krone", 2), ("SGD", "Singapur-Dollar", 2), ("THB", "Thailändischer Baht", 2), ("TRY", "Türkische Lira", 2), ("USD", "US-Dollar", 2), ("ZAR", "Südafrikanischer Rand", 2)];
pub fn name(k: &str) -> String { NAMEN.iter().find(|n| n.0 == k).map_or_else(|| k.to_owned(), |n| crate::texte::t(n.1).to_owned()) }

/// Kurse je Euro als Text, damit nichts gerundet wird. `versuch` und `geholt`: Sekunden seit 1970
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kurse { pub datum: Option<NaiveDate>, pub je_euro: BTreeMap<String, String>, #[serde(default)] pub geholt: i64, #[serde(default)] pub versuch: i64 }
impl Kurse {
    fn datei() -> PathBuf { kern::daten_ordner().join("suissetux/suicalc/kurse.json") }
    pub fn laden() -> Self { let k = std::fs::File::open(Self::datei()).ok().and_then(|f| { let mut s = String::new(); f.take(GROESSTE).read_to_string(&mut s).ok()?; serde_json::from_str::<Self>(&s).ok() }).unwrap_or_default(); if k.je_euro.is_empty() || k.gueltig(jetzt()) { k } else { Self::default() } }
    pub fn speichern(&self) -> std::io::Result<()> { kern::sicher_schreiben(&Self::datei(), &serde_json::to_string(self).map_err(std::io::Error::other)?) }
    fn gueltig(&self, jetzt: i64) -> bool { let heute = chrono::DateTime::from_timestamp(jetzt, 0).unwrap_or_default().date_naive(); self.datum.is_some_and(|d| d >= NaiveDate::from_ymd_opt(1999, 1, 4).unwrap() && d <= heute.succ_opt().unwrap_or(heute)) && (15..=200).contains(&self.je_euro.len()) && self.je_euro.iter().all(|(k, w)| k.len() == 3 && k.bytes().all(|b| b.is_ascii_uppercase()) && kurs(w).is_some()) && ["USD", "GBP", "JPY", "CHF"].iter().all(|k| self.je_euro.contains_key(*k)) && self.je_euro.get("EUR").is_some_and(|w| w == "1") }
    pub fn da(&self) -> bool { !self.je_euro.is_empty() }
    /// Ist es Zeit für eine neue Abfrage?
    pub fn faellig(&self, jetzt: i64) -> bool { let seit = |t: i64| if jetzt < t { i64::MAX } else { jetzt - t }; seit(self.geholt) >= ALLE && seit(self.versuch) >= NACH_FEHLER }
    pub fn umrechnen(&self, x: &Zahl, von: &str, nach: &str) -> Option<Zahl> { if von == nach { return self.je_euro.contains_key(von).then(|| x.clone()) } let (a, b) = (kurs(self.je_euro.get(von)?)?, kurs(self.je_euro.get(nach)?)?); x.mal(&b).ok()?.durch(&a).ok() }
}
fn kurs(w: &str) -> Option<Zahl> { if w.is_empty() || w.len() > 16 || !w.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return None } let z = Zahl::lesen(w)?; (1e-6..1e9).contains(&z.f64()).then_some(z) }
pub fn jetzt() -> i64 { Utc::now().timestamp() }

/// Antwort streng lesen: nur der bekannte Aufbau, plausible Werte, keine doppelten Währungen
pub fn lesen(xml: &str, jetzt: i64) -> Option<Kurse> {
    const NS: &str = "http://www.ecb.int/vocabulary/2002-08-01/eurofxref"; let d = roxmltree::Document::parse(xml).ok()?; let r = d.root_element(); if r.tag_name().name() != "Envelope" { return None }
    let wuerfel = |n: roxmltree::Node| n.is_element() && n.tag_name().name() == "Cube" && n.tag_name().namespace() == Some(NS); let mut tage = r.children().filter(|n| wuerfel(*n)).flat_map(|n| n.children()).filter(|n| wuerfel(*n) && n.has_attribute("time")); let tag = tage.next()?; if tage.next().is_some() { return None }
    let mut k = Kurse { datum: Some(NaiveDate::parse_from_str(tag.attribute("time")?, "%Y-%m-%d").ok()?), je_euro: [("EUR".to_owned(), "1".to_owned())].into(), geholt: jetzt, versuch: jetzt };
    for n in tag.children().filter(|n| n.is_element()) { if !wuerfel(n) || k.je_euro.insert(n.attribute("currency")?.to_owned(), n.attribute("rate")?.to_owned()).is_some() { return None } } k.gueltig(jetzt).then_some(k)
}
/// Blockiert: auf eigenem Faden rufen
pub fn holen() -> Option<Kurse> {
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).https_only(true).max_redirects(0).user_agent("").build().into(); let mut r = a.get(ADRESSE).call().ok()?; if r.status() != 200 { return None }
    lesen(&r.body_mut().with_config().limit(GROESSTE).read_to_string().ok()?, jetzt())
}

#[cfg(test)]
pub mod tests { use super::*;
    pub const PROBE: &str = include_str!("../tests/kurse.xml"); const T: i64 = 1_798_500_000;
    #[test] fn echte_antwort() {
        let k = lesen(PROBE, T).unwrap(); assert_eq!(k.datum, NaiveDate::from_ymd_opt(2026, 12, 28)); assert_eq!(k.je_euro["CHF"], "0.9237"); let u = |x: &str, a: &str, b: &str| crate::zahl::text(&k.umrechnen(&Zahl::lesen(x).unwrap(), a, b).unwrap(), 8, false); assert_eq!(u("1", "EUR", "CHF"), "0.9237"); assert_eq!(u("100", "CHF", "EUR"), "108.26026"); assert_eq!(u("1", "USD", "USD"), "1"); assert_eq!(u("0.9237", "CHF", "USD"), "1.0677"); assert!(k.umrechnen(&Zahl::from(1), "CHF", "XXX").is_none());
        for (n, _) in &k.je_euro { assert!(NAMEN.iter().any(|x| x.0 == n), "{n}") }
    }
    #[test] fn falsches_faellt_durch() {
        for (a, b) in [("0.9237", "-1"), ("0.9237", "0"), ("0.9237", "1e5"), ("0.9237", "NaN"), ("0.9237", ""), ("0.9237", "99999999999"), ("'CHF'", "'chf'"), ("'CHF'", "'USD'"), ("'CHF'", "'CHFX'"), ("2026-12-28", "2030-01-01"), ("2026-12-28", "gestern"), ("eurofxref\"", "andere\""), ("<Cube currency='CHF' rate='0.9237'/>", ""), ("</gesmes:Envelope>", "")] { assert!(PROBE.contains(a), "{a}"); assert!(lesen(&PROBE.replace(a, b), T).is_none(), "{a} → {b}") }
        assert!(lesen("", T).is_none()); assert!(lesen("<html><body>Bitte anmelden</body></html>", T).is_none()); assert!(lesen(&format!("<!DOCTYPE x [<!ENTITY a \"b\">]>{}", &PROBE[PROBE.find("<gesmes").unwrap()..]), T).is_none());
    }
    #[test] fn selten_fragen() { let k = Kurse { geholt: T, versuch: T, ..Default::default() }; assert!(!k.faellig(T + 3600)); assert!(k.faellig(T + 4 * 3600)); let k = Kurse { geholt: 0, versuch: T, ..Default::default() }; assert!(!k.faellig(T + 60)); assert!(k.faellig(T + 700)); assert!(Kurse::default().faellig(T)); assert!(k.faellig(T - 1_000_000)); }
}
