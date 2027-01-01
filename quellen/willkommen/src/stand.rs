// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was sich die App merkt: `~/.config/suissetux/willkommen.json`
use std::path::PathBuf;
#[derive(Clone, Debug, PartialEq)]
pub struct Stand { /// Bei jeder Anmeldung zeigen
    pub beim_anmelden: bool, /// Erledigte Schritte beim Einrichten
    pub erledigt: Vec<String>, /// Nicht mehr an die Freigabe des Grafiktreibers erinnern
    pub grafik_nie: bool }
impl Default for Stand { fn default() -> Self { Self { beim_anmelden: true, erledigt: vec![], grafik_nie: false } } }
impl Stand {
    fn datei() -> PathBuf { kern::konfig_ordner().join("suissetux/willkommen.json") }
    pub fn laden() -> Self { std::fs::read_to_string(Self::datei()).ok().map(|t| Self::lesen(&t)).unwrap_or_default() }
    /// Unbekanntes oder Beschädigtes ergibt die Vorgabe
    pub fn lesen(t: &str) -> Self { let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default(); let d = Self::default(); Self { beim_anmelden: v["beim_anmelden"].as_bool().unwrap_or(d.beim_anmelden), erledigt: v["erledigt"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(), grafik_nie: v["grafik_nie"].as_bool().unwrap_or(false) } }
    pub fn text(&self) -> String { serde_json::json!({ "beim_anmelden": self.beim_anmelden, "erledigt": self.erledigt, "grafik_nie": self.grafik_nie }).to_string() }
    pub fn sichern(&self) { if let Err(e) = kern::sicher_schreiben(&Self::datei(), &self.text()) { eprintln!("suissetux-willkommen: {e}") } }
    pub fn haken(&mut self, k: &str, an: bool) { self.erledigt.retain(|x| x != k); if an { self.erledigt.push(k.into()) } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn merken() { let mut s = Stand::default(); assert!(s.beim_anmelden); s.haken("updates", true); s.haken("updates", true); s.beim_anmelden = false; assert_eq!(s.erledigt, ["updates"]); assert_eq!(Stand::lesen(&s.text()), s); assert_eq!(Stand::lesen("kaputt{"), Stand::default()); s.haken("updates", false); assert!(s.erledigt.is_empty()) }
}
