// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Einstellungen und Profile (CommonConfig und InternalDefaults aus NAPS2), als JSON mit Rechten nur für den Benutzer
use crate::{ablage, escl::Regel, pdf::{Angaben, Norm, Schutz}, profil::*, texte::t, tiff::Verdichtung}; use serde::{Deserialize, Serialize, de::DeserializeOwned}; use std::{collections::BTreeMap, path::PathBuf};
macro_rules! wahl { ($n:ident { $($v:ident),* }) => { #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)] pub enum $n { #[default] $($v),* } impl $n { pub const ALLE: &'static [Self] = &[$(Self::$v),*]; } } }
wahl!(Scanknopf { Standardprofil, Fragen }); wahl!(Speicherknopf { Alles, Auswahl, Fragen, FragenBeiAuswahl }); wahl!(Vorschauart { Zuletzt, Bereich, Fenster }); wahl!(Postart { Thunderbird, Standard }); wahl!(Aussehen { System, Hell, Dunkel });
wahl!(Stapelart { Einmal, MitPause, MitFrage }); wahl!(Stapelziel { Laden, EineDatei, MehrereDateien });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Pdf { pub pfad: String, pub ohne_frage: bool, pub einzeln: bool, pub angaben: Angaben, pub schutz: Schutz, pub norm: Norm, pub jbig2: bool }
impl Default for Pdf { fn default() -> Self { let bild = t("Gescanntes Bild").to_owned(); Self { pfad: String::new(), ohne_frage: false, einzeln: false, angaben: Angaben { titel: bild.clone(), autor: "Sui-Scanner".into(), thema: bild, stichworte: String::new() }, schutz: Schutz::default(), norm: Norm::Normal, jbig2: true } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Bilder { pub pfad: String, pub ohne_frage: bool, pub guete: u8, pub tiff_einzeln: bool, pub verdichtung: Verdichtung }
impl Default for Bilder { fn default() -> Self { Self { pfad: String::new(), ohne_frage: false, guete: 75, tiff_einzeln: false, verdichtung: Verdichtung::Automatisch } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Post { pub art: Option<Postart>, pub anhang: String }
impl Default for Post { fn default() -> Self { Self { art: None, anhang: "Scan.pdf".into() } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Texterkennung { pub an: bool, pub sprachen: Vec<String>, pub beste: bool, pub vorbereiten: bool, pub nach_scan: bool, pub zeitlimit: u64 }
impl Default for Texterkennung { fn default() -> Self { Self { an: false, sprachen: vec![schriftsprache(kern::sprache::kuerzel()).into()], beste: false, vorbereiten: false, nach_scan: true, zeitlimit: 600 } } }
/// Sprache der Texterkennung zur Sprache der Oberfläche
fn schriftsprache(k: &str) -> &'static str { match k { "de" => "deu", "fr" => "fra", "it" => "ita", _ => "eng" } }
impl Texterkennung { pub fn wahl(&self) -> Option<crate::ocr::Wahl> { (self.an && !self.sprachen.is_empty()).then(|| crate::ocr::Wahl { sprachen: self.sprachen.clone(), beste: self.beste, vorbereiten: self.vorbereiten, zeitlimit: self.zeitlimit }) } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Stapel { pub profil: String, pub art: Stapelart, pub zahl: usize, pub pause: f64, pub ziel: Stapelziel, pub trennung: Trennung, pub pfad: String }
impl Default for Stapel { fn default() -> Self { Self { profil: String::new(), art: Stapelart::Einmal, zahl: 1, pause: 0., ziel: Stapelziel::Laden, trennung: Trennung::JeSeite, pfad: String::new() } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Konfig {
    /** Sprache der Oberfläche beim letzten Speichern, leer vor dem 1. Januar 2027 */ #[serde(default = "String::new")] pub sprache: String,
    pub scan_setzt_standard: bool, pub scanknopf: Scanknopf, pub speicherknopf: Speicherknopf, pub vorschau_an: bool, pub vorschauart: Vorschauart, pub vorschau_zuletzt_bereich: bool, pub vorschaubreite: f32, pub sitzung_behalten: bool, pub nach_speichern_leeren: bool, pub ein_fenster: bool, pub keine_meldungen: bool, pub ohne_schlussfrage: bool,
    pub seitenzahlen: bool, pub seitenleiste: bool, pub miniatur: u32, pub auf_alle: bool, pub rueck_umkehren: bool, pub duplex_vorschau: bool, pub aussehen: Aussehen,
    pub pdf: Pdf, pub bilder: Bilder, pub post: Post, pub ocr: Texterkennung, pub stapel: Stapel, pub eigene_papiere: Vec<Papier>, pub letzte_dpi: u32, pub letzte_endung: String, pub letzter_ordner: String, pub bearbeiten_mit: Option<(String, String)>, pub geraet_merken: bool, pub geraete_als_text: bool, pub treiber: Treiber,
    /** Kürzel je Befehl; fehlende gelten ab Werk */ pub kuerzel: BTreeMap<String, String>, /** ausgeblendete Knöpfe der Werkzeugleiste */ pub ohne_knopf: Vec<String>, pub escl: Regel, pub keine_freigabe: bool, pub protokoll: bool,
}
impl Default for Konfig { fn default() -> Self { Self { sprache: kern::sprache::kuerzel().into(), scan_setzt_standard: true, scanknopf: Scanknopf::Standardprofil, speicherknopf: Speicherknopf::Alles, vorschau_an: true, vorschauart: Vorschauart::Zuletzt, vorschau_zuletzt_bereich: true, vorschaubreite: 430., sitzung_behalten: false, nach_speichern_leeren: false, ein_fenster: false, keine_meldungen: false, ohne_schlussfrage: false, seitenzahlen: false, seitenleiste: true, miniatur: 256, auf_alle: false, rueck_umkehren: false, duplex_vorschau: true, aussehen: Aussehen::System, pdf: Pdf::default(), bilder: Bilder::default(), post: Post::default(), ocr: Texterkennung::default(), stapel: Stapel::default(), eigene_papiere: vec![], letzte_dpi: 300, letzte_endung: "pdf".into(), letzter_ordner: String::new(), bearbeiten_mit: None, geraet_merken: false, geraete_als_text: false, treiber: Treiber::Sane, kuerzel: BTreeMap::new(), ohne_knopf: vec!["beidseitig".into(), "verschraenken".into()], escl: Regel::default(), keine_freigabe: false, protokoll: false } } }

fn laden<T: DeserializeOwned + Default>(name: &str) -> T { let p = ablage::konfig().join(name); let Ok(d) = std::fs::read(&p) else { return T::default() }; serde_json::from_slice(&d).unwrap_or_else(|_| { let _ = std::fs::rename(&p, p.with_extension("kaputt")); T::default() }) }
fn speichern<T: Serialize>(name: &str, w: &T) -> Result<(), String> { ablage::ordner(&ablage::konfig())?; ablage::schreiben(&ablage::konfig().join(name), &serde_json::to_vec_pretty(w).map_err(|e| e.to_string())?) }
impl Konfig {
    /// Vorgaben stehen als Text in der Datei. Hat die Sprache gewechselt, folgen sie, ausser jemand hat sie selbst geändert
    fn folgen(mut self, jetzt: &str) -> Self {
        for s in [&mut self.pdf.angaben.titel, &mut self.pdf.angaben.thema] { if crate::texte::ist(s, "Gescanntes Bild") { *s = t("Gescanntes Bild").into() } }
        // Alte Dateien nennen keine Sprache: Dort gilt die Vorgabe als unberührt, solange die Texterkennung nie eingeschaltet war
        let vorgabe = if self.sprache.is_empty() { !self.ocr.an && ["deu", "fra", "ita", "eng"].iter().any(|s| self.ocr.sprachen == [*s]) } else { self.ocr.sprachen == [schriftsprache(&self.sprache)] };
        if vorgabe { self.ocr.sprachen = vec![schriftsprache(jetzt).into()] } self.sprache = jetzt.into(); self
    }
    pub fn laden() -> Self { let k: Self = laden("einstellungen.json"); let k = k.folgen(kern::sprache::kuerzel()); crate::protokoll::schalten(k.protokoll); k } pub fn speichern(&self) -> Result<(), String> { speichern("einstellungen.json", self) } }
pub fn profile() -> Vec<Profil> { laden("profile.json") }
pub fn profile_speichern(p: &[Profil]) -> Result<(), String> { speichern("profile.json", &p) }
/// Letzter Ordner für Dateidialoge
pub fn dokumente() -> PathBuf { let t = std::fs::read_to_string(kern::konfig_ordner().join("user-dirs.dirs")).unwrap_or_default(); t.lines().find_map(|z| z.strip_prefix("XDG_DOCUMENTS_DIR=")).map(|w| PathBuf::from(w.trim_matches('"').replace("$HOME", &kern::heim_ordner().display().to_string()))).filter(|p| p.is_dir()).unwrap_or_else(kern::heim_ordner) }
#[cfg(test)]
mod tests { use super::*; #[test] fn hin_und_zurueck() { let k = Konfig { eigene_papiere: vec![Papier::lesen("9x5 in").unwrap()], ..Default::default() }; let t = serde_json::to_string(&k).unwrap(); assert_eq!(serde_json::from_str::<Konfig>(&t).unwrap(), k); assert_eq!(serde_json::from_str::<Konfig>("{\"pdf\":{\"einzeln\":true}}").unwrap().pdf.angaben.autor, "Sui-Scanner"); }
    #[test] fn vorgaben_folgen_der_sprache() {
        let alt = |sprache: &str, ocr: &str, an: bool| { let mut k = Konfig { sprache: sprache.into(), ..Default::default() }; (k.pdf.angaben.titel, k.pdf.angaben.thema) = ("Image numérisée".into(), "Steuern 2026".into()); k.ocr.sprachen = vec![ocr.into()]; k.ocr.an = an; k.folgen("it") };
        let k = alt("fr", "fra", true); assert_eq!((k.pdf.angaben.titel.as_str(), k.pdf.angaben.thema.as_str(), k.ocr.sprachen, k.sprache.as_str()), (t("Gescanntes Bild"), "Steuern 2026", vec!["ita".to_owned()], "it"));
        assert_eq!(alt("fr", "deu", true).ocr.sprachen, ["deu"], "selbst gewählt"); assert_eq!(alt("", "fra", false).ocr.sprachen, ["ita"]); assert_eq!(alt("", "fra", true).ocr.sprachen, ["fra"]);
    } }
