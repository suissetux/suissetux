// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zugriff aufs Netz, austauschbar für Tests. Nur https, jede Menge begrenzt.
use crate::Fehler;
use std::{io::Read, time::Duration};

/// Was ein Server über eine Datei sagt, ohne sie zu senden
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Angabe { pub groesse: u64, /// `2026-11-24T10:31:32Z`, leer, wenn unbekannt
    pub stand: String, /// Dateiname, den der Server nennt, sonst aus der Adresse nach allen Umleitungen
    pub datei: String }

pub trait Netz {
    /// Kleine Antwort als Ganzes, höchstens `max` Bytes davon
    fn holen(&self, adresse: &str, max: u64) -> Result<Vec<u8>, Fehler>;
    fn angabe(&self, adresse: &str) -> Result<Angabe, Fehler>;
    /// Grosse Datei; umgeleitet wird nur auf Server, die `darf` kennt
    fn strom(&self, adresse: &str, darf: &dyn Fn(&str) -> bool) -> Result<Box<dyn Read>, Fehler>;
}
pub struct Echt { kurz: ureq::Agent, lang: ureq::Agent }
impl Default for Echt {
    fn default() -> Self {
        let b = |um: u32| ureq::Agent::config_builder().https_only(true).max_redirects(um).max_redirects_will_error(false).user_agent("suisoftware").timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(30)));
        Self { kurz: b(4).timeout_global(Some(Duration::from_secs(40))).build().into(), lang: b(0).timeout_recv_body(Some(Duration::from_secs(3 * 3600))).build().into() }
    }
}
fn grund(e: ureq::Error) -> Fehler { match e { ureq::Error::StatusCode(404 | 410 | 451) => Fehler::NichtDa, e => { eprintln!("AppImage: {e}"); Fehler::Netz } } }
/// Rechnername einer https-Adresse, klein geschrieben. Adressen mit Benutzer oder Anschluss kommen nicht vor.
pub fn rechner(a: &str) -> Option<String> { let r = a.strip_prefix("https://")?.split(['/', '?', '#']).next()?; (!r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')).then(|| r.to_ascii_lowercase()) }
/// `Tue, 24 Nov 2026 10:31:32 GMT` → `2026-11-24T10:31:32Z`, so lassen sich Zeitpunkte als Text vergleichen
pub fn zeitpunkt(s: &str) -> String {
    let t: Vec<&str> = s.split_whitespace().collect(); let [_, tag, monat, jahr, zeit, _] = t[..] else { return String::new() };
    let Some(m) = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == monat) else { return String::new() };
    let gut = |s: &str, l: usize| s.len() == l && s.bytes().all(|b| b.is_ascii_digit() || b == b':'); if !gut(tag, 2) || !gut(jahr, 4) || !gut(zeit, 8) { return String::new() }
    format!("{jahr}-{:02}-{tag}T{zeit}Z", m + 1)
}
/// Dateiname am Ende einer Adresse, entschlüsselt: `App%20Neu.AppImage?x=1` → `App Neu.AppImage`
pub fn dateiname(a: &str) -> String {
    let a = a.split(['?', '#']).next().unwrap_or(""); let a = a.strip_suffix("/download").unwrap_or(a); let b = a.rsplit('/').next().unwrap_or("").as_bytes(); let (mut aus, mut i) = (Vec::new(), 0);
    while i < b.len() { if b[i] == b'%' && let Some(z) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { aus.push(z); i += 3 } else { aus.push(b[i]); i += 1 } }
    kern::text::zeile(&String::from_utf8_lossy(&aus), 200)
}
impl Netz for Echt {
    fn angabe(&self, a: &str) -> Result<Angabe, Fehler> {
        use ureq::ResponseExt; rechner(a).ok_or(Fehler::Datei)?;
        // Manche Server beantworten die Frage nach dem Kopf nicht: dann ein einziges Byte holen, daneben steht die ganze Länge
        let r = match self.kurz.head(a).call() { Ok(r) if r.status().is_success() => r, Err(ureq::Error::StatusCode(404 | 410)) => return Err(Fehler::NichtDa), _ => self.kurz.get(a).header("range", "bytes=0-0").call().map_err(|e| match e { ureq::Error::StatusCode(401 | 403) => Fehler::NichtDa, e => grund(e) })? };
        let w = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let groesse = w("content-range").rsplit_once('/').map(|x| x.1.to_string()).unwrap_or_else(|| w("content-length")).parse().unwrap_or(0);
        let genannt = w("content-disposition").split(';').find_map(|t| t.trim().strip_prefix("filename=").map(|n| kern::text::zeile(n.trim_matches('"').rsplit('/').next().unwrap_or(""), 200))).unwrap_or_default();
        Ok(Angabe { groesse, stand: zeitpunkt(&w("last-modified")), datei: if genannt.is_empty() { dateiname(&r.get_uri().to_string()) } else { genannt } })
    }
    fn holen(&self, a: &str, max: u64) -> Result<Vec<u8>, Fehler> {
        rechner(a).ok_or(Fehler::Datei)?;
        let r = self.kurz.get(a).header("accept", "application/json, */*").call().map_err(grund)?;
        if !r.status().is_success() { return Err(Fehler::Netz) }
        let mut b = Vec::new(); r.into_body().into_reader().take(max).read_to_end(&mut b).map_err(|_| Fehler::Netz)?; Ok(b)
    }
    fn strom(&self, a: &str, darf: &dyn Fn(&str) -> bool) -> Result<Box<dyn Read>, Fehler> {
        let mut a = a.to_string();
        for _ in 0..6 {
            if !rechner(&a).is_some_and(|r| darf(&r)) { eprintln!("AppImage: Umleitung auf einen fremden Server"); return Err(Fehler::NichtDa) }
            let r = self.lang.get(&a).call().map_err(grund)?;
            if r.status().is_redirection() {
                let z = r.headers().get("location").and_then(|v| v.to_str().ok()).ok_or(Fehler::Netz)?;
                a = if z.starts_with('/') && !z.starts_with("//") { format!("https://{}{z}", rechner(&a).ok_or(Fehler::Netz)?) } else { z.to_string() }; continue
            }
            if !r.status().is_success() { return Err(Fehler::Netz) }
            return Ok(Box::new(r.into_body().into_reader()));
        }
        Err(Fehler::Netz)
    }
}
