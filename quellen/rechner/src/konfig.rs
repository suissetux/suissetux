// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was einen Neustart überlebt: letzte Seite, Fenstergrösse, Speicher, Einheiten, Funktionen der Grafik
use crate::{einheiten::Gebiet, mass, rechenwerk::Wort, zahl::{Winkel, Zahl, text}};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seite { #[default] Standard, Wissenschaftlich, Grafik, Programmierer, Datum, Konverter(Gebiet) }
impl Seite {
    pub const RECHNER: [Seite; 5] = [Seite::Standard, Seite::Wissenschaftlich, Seite::Grafik, Seite::Programmierer, Seite::Datum];
    /// Name in der Oberfläche (deutsch, Schlüssel der Übersetzung)
    pub fn name(self) -> &'static str { match self { Seite::Standard => "Standard", Seite::Wissenschaftlich => "Wissenschaftlich", Seite::Grafik => "Grafik", Seite::Programmierer => "Programmierer", Seite::Datum => "Datumsberechnung", Seite::Konverter(g) => match g { Gebiet::Waehrung => "Währung", Gebiet::Laenge => "Länge", Gebiet::Volumen => "Volumen", Gebiet::Masse => "Gewicht und Masse", Gebiet::Temperatur => "Temperatur", Gebiet::Energie => "Energie", Gebiet::Flaeche => "Fläche", Gebiet::Tempo => "Geschwindigkeit", Gebiet::Zeit => "Zeit", Gebiet::Leistung => "Leistung", Gebiet::Daten => "Daten", Gebiet::Druck => "Druck", Gebiet::Winkel => "Winkel" } } }
    /// `suicalc wissenschaftlich`: deutscher Name oder der in einer der anderen Sprachen, ohne Akzente
    pub fn aus_wort(s: &str) -> Option<Self> {
        let e = |s: &str| s.to_lowercase().chars().filter(|c| !matches!(c, ' ' | '-' | '_')).map(|c| match c { 'ä' | 'à' | 'â' | 'á' => 'a', 'é' | 'è' | 'ê' => 'e', 'ö' | 'ô' | 'ò' => 'o', 'ü' | 'û' | 'ù' => 'u', 'î' | 'ì' => 'i', c => c }).collect::<String>().replace("ae", "a").replace("oe", "o").replace("ue", "u"); let w = e(s); if w.is_empty() { return None }
        Self::RECHNER.into_iter().chain(Gebiet::ALLE.into_iter().map(Seite::Konverter)).find(|x| crate::texte::alle(x.name()).iter().any(|n| e(n) == w)).or(match w.as_str() { "programmer" => Some(Seite::Programmierer), "scientific" => Some(Seite::Wissenschaftlich), "graph" => Some(Seite::Grafik), "datum" | "date" | "data" => Some(Seite::Datum), "gewicht" | "masse" => Some(Seite::Konverter(Gebiet::Masse)), _ => None })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Schieben { #[default] Arithmetisch, Logisch, Zyklisch, Uebertrag }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kurve { pub text: String, pub an: bool }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Konfig { pub seite: Seite, pub breite: f32, pub hoehe: f32, /** zuletzt gewählte Grösse der kleinen Ansicht */ pub mini: (f32, f32), pub speicher: Vec<String>, pub winkel: Winkel, pub fe: bool, pub basis: u32, pub wort: Wort, pub schieben: Schieben, pub bits: bool, /** je Gebiet zwei Einheiten, als Kürzel */ pub einheiten: BTreeMap<String, (String, String)>, pub kurven: Vec<Kurve>, pub kurvenwinkel: Winkel }
impl Default for Konfig { fn default() -> Self { Self { seite: Seite::Standard, breite: 472.0, hoehe: 710.0, mini: (mass::MINI.width, mass::MINI.height), speicher: vec![], winkel: Winkel::Deg, fe: false, basis: 10, wort: Wort::Qword, schieben: Schieben::Arithmetisch, bits: false, einheiten: BTreeMap::new(), kurven: vec![], kurvenwinkel: Winkel::Rad } } }
impl Konfig {
    fn datei() -> PathBuf { kern::konfig_ordner().join("suissetux/suicalc.json") }
    pub fn laden() -> Self {
        let p = Self::datei(); let Ok(d) = std::fs::read(&p) else { return Self::default() }; let mut k: Self = serde_json::from_slice(&d).unwrap_or_else(|_| { let _ = std::fs::rename(&p, p.with_extension("kaputt")); Self::default() });
        if !(k.breite.is_finite() && k.hoehe.is_finite()) { (k.breite, k.hoehe) = (472.0, 710.0) } if !(k.mini.0.is_finite() && k.mini.1.is_finite()) { k.mini = Self::default().mini } if ![2, 8, 10, 16].contains(&k.basis) { k.basis = 10 } k.speicher.truncate(100); k.kurven.truncate(20); k
    }
    pub fn speichern(&self) -> std::io::Result<()> { kern::sicher_schreiben(&Self::datei(), &serde_json::to_string_pretty(self).map_err(std::io::Error::other)?) }
    pub fn zahlen(&self) -> Vec<Zahl> { self.speicher.iter().filter_map(|s| Zahl::lesen(s)).collect() }
    pub fn zahlen_setzen(&mut self, v: &[Zahl]) { self.speicher = v.iter().map(|z| text(z, 68, false)).collect() }
    pub fn einheitenpaar(&self, g: Gebiet) -> (usize, usize) { let v = g.einheiten(); let i = |k: &str| v.iter().position(|e| e.kurz == k); self.einheiten.get(&format!("{g:?}")).and_then(|(a, b)| Some((i(a)?, i(b)?))).unwrap_or(g.anfang()) }
    pub fn waehrungen(&self) -> (String, String) { self.einheiten.get("Waehrung").filter(|(a, b)| [a, b].iter().all(|k| k.len() == 3 && k.bytes().all(|b| b.is_ascii_uppercase()))).cloned().unwrap_or(("CHF".into(), "EUR".into())) }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn hin_und_zurueck() { let mut k = Konfig { seite: Seite::Konverter(Gebiet::Tempo), ..Default::default() }; k.zahlen_setzen(&[Zahl::pi(), Zahl::from(-7), Zahl::from(1).durch(&Zahl::from(3)).unwrap()]); k.einheiten.insert("Laenge".into(), ("km".into(), "mi".into())); let t = serde_json::to_string(&k).unwrap(); let n: Konfig = serde_json::from_str(&t).unwrap(); assert_eq!(n, k); let z = n.zahlen(); assert_eq!(text(&z[0], 32, false), "3.1415926535897932384626433832795"); assert_eq!(z[1], Zahl::from(-7)); assert_eq!(text(&z[2].mal(&Zahl::from(3)).unwrap(), 32, false), "1"); assert_eq!(n.einheitenpaar(Gebiet::Laenge), (7, 11)); assert_eq!(n.waehrungen().0, "CHF"); assert_eq!(serde_json::from_str::<Konfig>("{}").unwrap(), Konfig::default()); }
    #[test] fn aufruf_mit_wort() { for (s, w) in [("standard", Seite::Standard), ("wissenschaftlich", Seite::Wissenschaftlich), ("scientific", Seite::Wissenschaftlich), ("Programmierer", Seite::Programmierer), ("programmeur", Seite::Programmierer), ("waehrung", Seite::Konverter(Gebiet::Waehrung)), ("Währung", Seite::Konverter(Gebiet::Waehrung)), ("currency", Seite::Konverter(Gebiet::Waehrung)), ("laenge", Seite::Konverter(Gebiet::Laenge)), ("datum", Seite::Datum), ("grafik", Seite::Grafik)] { assert_eq!(Seite::aus_wort(s), Some(w), "{s}") } assert_eq!(Seite::aus_wort("quatsch"), None); assert_eq!(Seite::aus_wort("--help"), None); }
}
