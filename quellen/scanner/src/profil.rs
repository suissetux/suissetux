// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Profile: Gerät und alle Vorgaben für einen Scan (ScanProfile, ScanOptions, ScanCaps aus NAPS2).
use serde::{Deserialize, Serialize}; use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] pub enum Treiber { #[default] Sane, Escl }
impl Treiber { pub const ALLE: [Self; 2] = [Self::Sane, Self::Escl]; pub fn name(self) -> &'static str { match self { Self::Sane => "SANE", Self::Escl => "eSCL" } } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] pub enum Quelle { /** Einzug, wenn Papier darin liegt, sonst Glas */ #[default] Auto, Glas, Einzug, Beidseitig }
impl Quelle { pub const ALLE: [Self; 4] = [Self::Auto, Self::Glas, Self::Einzug, Self::Beidseitig]; }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] pub enum Tiefe { #[default] Farbe, Grau, Sw }
impl Tiefe { pub const ALLE: [Self; 3] = [Self::Farbe, Self::Grau, Self::Sw]; }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] pub enum Lage { Links, Mitte, #[default] Rechts }
impl Lage { pub const ALLE: [Self; 3] = [Self::Links, Self::Mitte, Self::Rechts]; }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] pub enum Einheit { Zoll, Cm, #[default] Mm }
impl Einheit { pub const ALLE: [Self; 3] = [Self::Mm, Self::Cm, Self::Zoll]; pub fn kurz(self) -> &'static str { match self { Self::Zoll => "in", Self::Cm => "cm", Self::Mm => "mm" } } pub fn zoll(self, x: f64) -> f64 { match self { Self::Zoll => x, Self::Cm => x * 0.393701, Self::Mm => x * 0.0393701 } } pub fn mm(self, x: f64) -> f64 { match self { Self::Zoll => x * 25.4, Self::Cm => x * 10., Self::Mm => x } } }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub struct Masse { pub b: f64, pub h: f64, pub einheit: Einheit }
impl Masse {
    pub fn zoll(self) -> (f64, f64) { (self.einheit.zoll(self.b), self.einheit.zoll(self.h)) } pub fn mm(self) -> (f64, f64) { (self.einheit.mm(self.b), self.einheit.mm(self.h)) }
    /// „210x297 mm“
    pub fn lesen(t: &str) -> Option<Self> { let t = t.trim().to_lowercase(); let (zahlen, einheit) = [("mm", Einheit::Mm), ("cm", Einheit::Cm), ("in", Einheit::Zoll)].iter().find_map(|(k, e)| Some((t.strip_suffix(k)?.trim_end().to_owned(), *e)))?; let (b, h) = zahlen.split_once('x')?; let z = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok().filter(|z| z.is_finite() && *z > 0.); Some(Self { b: z(b)?, h: z(h)?, einheit }) }
}
impl std::fmt::Display for Masse { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{}×{} {}", self.b, self.h, self.einheit.kurz()) } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub enum Papier { Letter, Legal, A5, A4, A3, B5, B4, Eigen { name: String, masse: Masse } }
impl Papier {
    pub const FEST: [Self; 7] = [Self::Letter, Self::Legal, Self::A5, Self::A4, Self::A3, Self::B5, Self::B4];
    pub fn masse(&self) -> Masse { let m = |b, h| Masse { b, h, einheit: Einheit::Mm }; let z = |b, h| Masse { b, h, einheit: Einheit::Zoll }; match self { Self::Letter => z(8.5, 11.), Self::Legal => z(8.5, 14.), Self::A5 => m(148., 210.), Self::A4 => m(210., 297.), Self::A3 => m(297., 420.), Self::B5 => m(176., 250.), Self::B4 => m(250., 353.), Self::Eigen { masse, .. } => *masse } }
    pub fn name(&self) -> String { match self { Self::Letter => "Letter".into(), Self::Legal => "Legal".into(), Self::A5 => "A5".into(), Self::A4 => "A4".into(), Self::A3 => "A3".into(), Self::B5 => "B5".into(), Self::B4 => "B4".into(), Self::Eigen { name, masse } => if name.is_empty() { masse.to_string() } else { format!("{name} ({masse})") } } }
    pub fn lesen(t: &str) -> Option<Self> { Self::FEST.iter().find(|p| p.name().eq_ignore_ascii_case(t.trim())).cloned().or_else(|| Masse::lesen(t).map(|masse| Self::Eigen { name: String::new(), masse })) }
    /// Übliche Grösse des Landes
    pub fn vorgabe() -> Self { let l = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default(); if ["_US", "_CA", "_MX", "_PH"].iter().any(|k| l.contains(k)) { Self::Letter } else { Self::A4 } }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] #[serde(default)]
pub struct Geraet { pub treiber: Treiber, pub id: String, pub name: String, /** Adresse, unter der ein Netzwerkscanner zuletzt erreichbar war */ pub adresse: Option<String>, pub symbol: Option<String> }

/// Was ein Gerät je Quelle kann; leer heisst „unbekannt, alles anbieten“
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Koennen { pub farbe: bool, pub grau: bool, pub sw: bool, pub dpi: Vec<u32>, /** grösste Fläche in Millimetern */ pub flaeche: Option<(f64, f64)> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Faehig { pub glas: Option<Koennen>, pub einzug: Option<Koennen>, pub beidseitig: Option<Koennen> }
pub const DPI: [u32; 10] = [100, 150, 200, 300, 400, 600, 800, 1200, 2400, 4800];
impl Faehig {
    pub fn bei(&self, q: Quelle) -> Option<&Koennen> { match q { Quelle::Auto => self.glas.as_ref().filter(|_| self.einzug.is_some()), Quelle::Glas => self.glas.as_ref(), Quelle::Einzug => self.einzug.as_ref(), Quelle::Beidseitig => self.beidseitig.as_ref() } }
    pub fn quellen(&self) -> Vec<Quelle> { let v: Vec<Quelle> = Quelle::ALLE.into_iter().filter(|q| self.bei(*q).is_some()).collect(); if v.is_empty() { Quelle::ALLE.to_vec() } else { v } }
}
impl Koennen {
    /// Aus vielen möglichen Auflösungen die üblichen herausgreifen (DpiCaps.CommonValues)
    pub fn uebliche(&self) -> Vec<u32> { let mut j = 0; let ziel: Vec<u32> = std::iter::once(0).chain(DPI).collect(); let mut v = vec![]; for (i, w) in self.dpi.iter().enumerate() { if i + 1 == self.dpi.len() { v.push(*w); continue } let mut ja = false; while j < ziel.len() && ziel[j] <= *w { ja = true; j += 1 } if ja { v.push(*w) } } v }
    pub fn passt(&self, p: &Papier) -> bool { self.flaeche.is_none_or(|(b, h)| { let m = p.masse().mm(); m.0 <= b * 1.05 + 2. && m.1 <= h * 1.05 + 2. }) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)] pub enum Trennung { #[default] JeSeite, JeScan, Trennblatt }
impl Trennung { pub const ALLE: [Self; 3] = [Self::JeScan, Self::JeSeite, Self::Trennblatt]; }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Selbst { pub pfad: String, pub fragen: bool, pub leeren: bool, pub trennung: Trennung }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Profil {
    pub name: String, /** `None` = immer fragen */ pub geraet: Option<Geraet>, pub treiber: Treiber, pub quelle: Quelle, pub papier: Papier, pub dpi: u32, pub tiefe: Tiefe, pub lage: Lage, pub skala: u32, pub helligkeit: i32, pub kontrast: i32,
    pub guete: u8, pub max_guete: bool, pub leere_weg: bool, pub leer_weiss: i32, pub leer_deckung: i32, pub gerade: bool, pub zuschneiden: bool, pub korrektur: bool, pub drehen: i32, pub strecken: bool, pub beschneiden: bool, pub rueck_drehen: bool,
    pub selbst_an: bool, pub selbst: Selbst, pub extra: BTreeMap<String, String>, pub faehig: Option<Faehig>, pub standard: bool,
}
impl Default for Profil { fn default() -> Self { Self { name: String::new(), geraet: None, treiber: Treiber::Sane, quelle: Quelle::Auto, papier: Papier::vorgabe(), dpi: 200, tiefe: Tiefe::Farbe, lage: Lage::Rechts, skala: 1, helligkeit: 0, kontrast: 0, guete: 75, max_guete: false, leere_weg: false, leer_weiss: 70, leer_deckung: 15, gerade: false, zuschneiden: false, korrektur: false, drehen: 0, strecken: false, beschneiden: false, rueck_drehen: false, selbst_an: false, selbst: Selbst::default(), extra: BTreeMap::new(), faehig: None, standard: false } } }
pub fn standard(l: &[Profil]) -> Option<usize> { if l.len() == 1 { Some(0) } else { l.iter().position(|p| p.standard) } }
pub fn als_standard(l: &mut [Profil], i: usize) { for (n, p) in l.iter_mut().enumerate() { p.standard = n == i } }

/// Warum ein Scan nicht ging
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub enum Fehler { KeinGeraet, EinzugLeer, KeinEinzug, KeinDuplex, Beschaeftigt, Offline, Papierstau, DeckelOffen, Verbindung, Treiber, Anders(String) }
impl Fehler {
    pub fn text(&self) -> &'static str { use crate::texte::t; match self { Self::KeinGeraet => t("Kein Scanner gefunden."), Self::EinzugLeer => t("Im Einzug liegt kein Papier."), Self::KeinEinzug => t("Der gewählte Scanner hat keinen Einzug."), Self::KeinDuplex => t("Der gewählte Scanner kann nicht beidseitig scannen."), Self::Beschaeftigt => t("Der Scanner ist gerade beschäftigt."), Self::Offline => t("Der Scanner ist ausgeschaltet oder nicht erreichbar."), Self::Papierstau => t("Im Scanner hat sich Papier gestaut."), Self::DeckelOffen => t("Der Deckel des Scanners ist offen."), Self::Verbindung => t("Die Verbindung zum Scanner ist abgebrochen."), Self::Treiber => t("Die Scannertreiber (SANE) sind nicht installiert."), Self::Anders(_) => t("Beim Scannen ist ein Fehler aufgetreten.") } }
    pub fn details(&self) -> Option<&str> { if let Self::Anders(t) = self { Some(t) } else { None } }
}
/// Was während eines Scans gemeldet wird
#[derive(Debug)] pub enum Ereignis { Seite, Anteil(f32), Bild(crate::bild::Bild), Geraet(Geraet) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn papier() {
        assert_eq!(Papier::lesen("a4"), Some(Papier::A4)); let p = Papier::lesen("10,5x20 cm").unwrap(); assert_eq!(p.masse().mm(), (105., 200.)); assert_eq!(p.name(), "10.5×20 cm"); assert!(Papier::lesen("0x4 mm").is_none() && Papier::lesen("x").is_none()); assert!((Papier::Letter.masse().mm().0 - 215.9).abs() < 1e-9);
        let k = Koennen { flaeche: Some((216., 297.)), dpi: (50..=600).collect(), ..Default::default() }; assert!(k.passt(&Papier::A4) && k.passt(&Papier::Letter) && !k.passt(&Papier::A3)); assert_eq!(k.uebliche(), [50, 100, 150, 200, 300, 400, 600]);
    }
    #[test] fn alte_datei_bleibt_lesbar() { let p: Profil = serde_json::from_str(r#"{"name":"X","dpi":300}"#).unwrap(); assert_eq!((p.dpi, p.guete, p.lage), (300, 75, Lage::Rechts)); let p = Profil { papier: Papier::lesen("9x5 in").unwrap(), ..p }; assert_eq!(serde_json::from_str::<Profil>(&serde_json::to_string(&p).unwrap()).unwrap(), p); }
}
