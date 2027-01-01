// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Liste laden. Läuft als eigener Dienst ohne Rechte: kein root, schreiben nur im eigenen Ordner, /etc bleibt ihm verschlossen.
use crate::{Abbruch, liste, schreiben};
#[cfg(test)] use std::fs;
use std::{path::Path, time::Duration};

const QUELLE: &str = "https://adaway.org/hosts.txt";

/// Merker neben der Liste
#[derive(Debug, Default, PartialEq)]
pub struct Abruf { /// Letzter Versuch, Sekunden seit 1970
    pub versuch: u64, /// Zuletzt gelungen (neu oder unverändert)
    pub geprueft: u64, pub ergebnis: String, etag: String, geaendert: String }
impl Abruf {
    pub fn lesen(o: &Path) -> Abruf {
        let t = crate::vorsichtig(&o.join("abruf")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(); let w = |k: &str| t.lines().find_map(|z| z.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default().to_string();
        Abruf { versuch: w("versuch").parse().unwrap_or(0), geprueft: w("geprueft").parse().unwrap_or(0), ergebnis: w("ergebnis"), etag: w("etag"), geaendert: w("geaendert") }
    }
    fn schreiben(&self, o: &Path) -> std::io::Result<()> { schreiben(&o.join("abruf"), format!("versuch={}\ngeprueft={}\nergebnis={}\netag={}\ngeaendert={}\n", self.versuch, self.geprueft, self.ergebnis, self.etag, self.geaendert).as_bytes()) }
}
/// Kopfzeilen kommen von aussen: nur kurze, druckbare Werte merken
fn sauber(s: &str) -> String { if s.len() <= 200 && s.bytes().all(|b| (0x20..0x7f).contains(&b)) { s.into() } else { String::new() } }

enum Antwort { Neu { text: Vec<u8>, etag: String, geaendert: String }, Gleich }
fn laden(a: &Abruf) -> Result<Antwort, String> {
    // Kein Name von Programm, Rechner oder Benutzer; Weiterleitungen gibt es nicht
    let netz: ureq::Agent = ureq::Agent::config_builder().https_only(true).max_redirects(0).user_agent("hosts-updater").timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(60))).build().into();
    let mut f = netz.get(QUELLE); if !a.etag.is_empty() { f = f.header("If-None-Match", &a.etag) } if !a.geaendert.is_empty() { f = f.header("If-Modified-Since", &a.geaendert) }
    let mut r = f.call().map_err(|e| e.to_string())?;
    match r.status().as_u16() { 304 => return Ok(Antwort::Gleich), 200 => {} s => return Err(format!("unerwartete Antwort {s}")) }
    let kopf = |k: &str| sauber(r.headers().get(k).and_then(|w| w.to_str().ok()).unwrap_or_default()); let (etag, geaendert) = (kopf("etag"), kopf("last-modified"));
    let text = r.body_mut().with_config().limit(liste::BYTES).read_to_vec().map_err(|e| e.to_string())?; Ok(Antwort::Neu { text, etag, geaendert })
}
/// Neue Liste nur ablegen, wenn sie plausibel ist; sonst bleibt die alte samt ihren Merkern
fn annehmen(o: &Path, a: &mut Abruf, w: Result<Antwort, String>, jetzt: u64) -> Result<String, Abbruch> {
    a.versuch = jetzt;
    let r = match w {
        Err(e) => { a.ergebnis = "netz".into(); Err(Abbruch::Netz(e)) }
        Ok(Antwort::Gleich) => { (a.ergebnis, a.geprueft) = ("gleich".into(), jetzt); Ok("Die Liste ist unverändert".into()) }
        Ok(Antwort::Neu { text, etag, geaendert }) => { let n = liste::auslesen(&text).len(); match liste::plausibel(n) {
            Ok(()) => { schreiben(&o.join("liste"), &text)?; (a.ergebnis, a.geprueft, a.etag, a.geaendert) = ("neu".into(), jetzt, etag, geaendert); Ok(format!("Neue Liste mit {n} Namen")) }
            Err(e) => { a.ergebnis = "abgelehnt".into(); Err(Abbruch::Abgelehnt(e)) } } }
    };
    a.schreiben(o)?; r
}
pub fn holen(o: &Path, jetzt: u64) -> Result<String, Abbruch> {
    let mut a = Abruf::lesen(o); if !o.join("liste").is_file() { (a.etag, a.geaendert) = Default::default() }
    let w = laden(&a); annehmen(o, &mut a, w, jetzt)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gross(n: usize) -> Vec<u8> { (0..n).map(|i| format!("127.0.0.1 a{i}.example.com\n")).collect::<String>().into() }
    #[test] fn ablauf() {
        let o = crate::tests::ordner("holen"); let neu = |t: Vec<u8>, e: &str| Ok(Antwort::Neu { text: t, etag: e.into(), geaendert: String::new() }); let mut a = Abruf::lesen(&o); assert_eq!(a, Abruf::default());
        assert!(annehmen(&o, &mut a, neu(gross(1500), "\"1\""), 100).is_ok()); let gut = fs::read(o.join("liste")).unwrap();
        // Kaputte Listen: alte bleibt, Merker und Zeitpunkt auch
        for t in [vec![], b"<html>Anmeldung im Hotel</html>".to_vec(), gross(900), "1.2.3.4 a.example.com\n".repeat(5000).into_bytes(), vec![0; 100_000]] {
            assert!(matches!(annehmen(&o, &mut a, neu(t, "\"2\""), 200), Err(Abbruch::Abgelehnt(_)))); let g = Abruf::lesen(&o); assert_eq!((g.versuch, g.geprueft, g.ergebnis.as_str(), g.etag.as_str()), (200, 100, "abgelehnt", "\"1\"")); assert_eq!(fs::read(o.join("liste")).unwrap(), gut);
        }
        assert!(matches!(annehmen(&o, &mut a, Err("kein Netz".into()), 300), Err(Abbruch::Netz(_)))); assert_eq!(Abruf::lesen(&o).geprueft, 100);
        assert!(annehmen(&o, &mut a, Ok(Antwort::Gleich), 400).is_ok()); assert_eq!((Abruf::lesen(&o).geprueft, fs::read(o.join("liste")).unwrap()), (400, gut));
    }
    #[test] fn kopfzeilen() { assert_eq!(sauber("W/\"6b-3\""), "W/\"6b-3\""); assert_eq!(sauber("a\nversuch=9"), ""); assert_eq!(sauber(&"a".repeat(201)), "") }
}
