// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen des Desktops: `~/.config/suissetux/desktop.toml`
use crate::wetter::Ort;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thema { #[default] Hell, Dunkel }

/// Geschwindigkeit der Animationen, gilt für Desktop, Fenster (KWin) und die eigenen Programme gleich
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tempo { Aus, SehrSchnell, Schnell, #[default] Normal, Vollstaendig }
impl Tempo {
    pub const ALLE: [Tempo; 5] = [Tempo::Aus, Tempo::SehrSchnell, Tempo::Schnell, Tempo::Normal, Tempo::Vollstaendig];
    /// Mal so lange wie normal. Derselbe Wert steht für KWin und KDE-Programme als `AnimationDurationFactor` in kdeglobals.
    pub fn faktor(self) -> f32 { match self { Tempo::Aus => 0.0, Tempo::SehrSchnell => 0.25, Tempo::Schnell => 0.5, Tempo::Normal => 1.0, Tempo::Vollstaendig => 1.5 } }
    pub fn name(self) -> &'static str { match self { Tempo::Aus => "aus", Tempo::SehrSchnell => "sehr_schnell", Tempo::Schnell => "schnell", Tempo::Normal => "normal", Tempo::Vollstaendig => "vollstaendig" } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    pub thema: Thema,
    /// Kennung des Designs (`designs::ALLE`): Farben, Hintergrundbild und Fensterumrandung, je hell und dunkel
    pub design: String,
    /// Beim Wechsel des Designs wechselt auch das Hintergrundbild; aus: Das gewählte Bild bleibt
    pub design_bild: bool,
    /// Symbolsatz (`symbole::Satz`) und Farbe der Ordner (`symbole::Farbe`); „design“ heisst: passend zum Design
    pub symbolsatz: String, pub ordnerfarbe: String,
    /// Bilddatei; leer = gezeichnete Berge
    pub hintergrund: String, pub hintergrund_dunkel: String,
    pub leiste: Vec<String>, pub start: Vec<String>,
    pub nicht_stoeren: bool, pub nachtlicht: bool,
    /// Zwischenablage: Verlauf führen (Windows-Taste + V)
    pub ablage_verlauf: bool,
    /// An oder aus; steht für ältere Fassungen weiter in der Datei. Massgebend ist `tempo()`.
    pub animationen: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub tempo: Option<Tempo>,
    /// Textgrösse für alles in Prozent (90 bis 200), wie „Textgrösse“ bei Windows 11. Desktop und eigene Programme vergrössern damit ihre ganze Oberfläche.
    pub textgroesse: u32,
    /// Symbole der Taskleiste; die Leiste wird mit ihnen höher oder niedriger
    pub leiste_symbole: Symbolgroesse,
    /// Höhe der Taskleiste in Pixeln (`LEISTE_HOEHE`); 0 = passend zur Symbolgrösse
    pub leiste_hoehe: u32,
    /// Wo Startknopf und Apps in der Leiste stehen: `Mitte` oder `Links`. Die Stelle des Startmenüs steht in `menue.lage`;
    /// wer die Leiste umstellt, stellt sie gleich mit um (`leiste_lage_setzen`).
    pub leiste_lage: Lage, /// Die Taskleiste schwebt mit runden Ecken über dem Rand; berührt ein Fenster sie, legt sie sich an
    pub leiste_schwebend: bool,
    /// Titelleisten der Fenster schwarz, auch im hellen Modus
    pub titelleiste_schwarz: bool,
    /// Höhe der Fenstertitel in Pixeln (`TITEL_HOEHE`); 0 = Standard. Niedriger als die Schrift werden sie nie (`titel_hoch`, gleich gerechnet im Fensterrahmen).
    pub titel_hoehe: u32,
    /// Milchglas für Leiste, Startmenü, Menüs, Karten, Mitteilungen und Fenstertitel. Es braucht den Weichzeichner von KWin; ohne ihn bleibt alles deckend.
    pub glas: bool,
    /// Übersicht über den PC beim Öffnen des Terminals (liest `/usr/lib/suissetux/terminal-uebersicht`)
    pub terminal_uebersicht: bool,
    /// Kleine Symbole rechts in der Leiste
    pub infobereich_symbole: Symbolgroesse,
    /// Schriftart und Grösse je Bereich
    pub schriften: Schriften,
    pub wetter: Wetter, pub menue: Menue, pub desktop: Desktop, pub klaenge: Klaenge,
    /// An wartende Updates erinnern, bis sie eingespielt sind
    pub update_erinnerung: bool,
    /// Melden, wenn Toner oder Tinte zur Neige geht
    pub toner_erinnerung: bool,
    /// Drucker, die noch nicht eingerichtet sind, mit einer Mitteilung anbieten
    pub drucker_anbieten: bool,
    /// Wie oft eine App gestartet wurde (nur lokal, für die Reihenfolge der Suche)
    pub starts: BTreeMap<String, u32>,
    /// Felder, die eine neuere Fassung oder eine andere App geschrieben hat, bleiben erhalten
    #[serde(flatten)] pub rest: toml::Table,
    #[serde(skip)] pub basis: Basis,
}
/// Was beim Lesen in der Datei stand. Beim Speichern zählt nur, was sich seither geändert hat; was ein anderes Programm inzwischen schrieb, bleibt. Zwei Stände sind auch ohne sie gleich.
#[derive(Debug, Default)]
pub struct Basis(std::sync::Mutex<Option<toml::Table>>);
impl Basis { fn aus(e: &Einstellungen) -> Self { Self(std::sync::Mutex::new(toml::Table::try_from(e).ok())) } fn innen(&self) -> std::sync::MutexGuard<'_, Option<toml::Table>> { self.0.lock().unwrap_or_else(|e| e.into_inner()) } }
impl Clone for Basis { fn clone(&self) -> Self { Self(std::sync::Mutex::new(self.innen().clone())) } }
impl PartialEq for Basis { fn eq(&self, _: &Self) -> bool { true } }
/// Trägt ein, was sich von `alt` zu `neu` geändert hat
fn eintragen(ziel: &mut toml::Table, alt: Option<&toml::Table>, neu: &toml::Table) {
    use toml::Value::Table as T; if let Some(a) = alt { for k in a.keys().filter(|k| !neu.contains_key(*k)) { ziel.remove(k); } }
    for (k, w) in neu { let a = alt.and_then(|a| a.get(k)); if a == Some(w) && ziel.contains_key(k) { continue } match (ziel.get_mut(k), a, w) { (Some(T(z)), Some(T(a)), T(n)) => eintragen(z, Some(a), n), _ => { ziel.insert(k.clone(), w.clone()); } } }
}
/// Hält andere Programme davon ab, die Datei zu ändern, solange der Rückgabewert lebt. Gesperrt ist der Ordner: So bleibt nichts liegen, und die Datei lässt sich ersetzen.
/// Dieselbe Sperre nimmt Sui-Software (`umgebung::erinnern`). Hängt ein Programm, geht es nach einer Sekunde ohne weiter.
pub fn sperren(datei: &Path) -> Option<std::fs::File> {
    let o = datei.parent()?; std::fs::create_dir_all(o).ok()?; let f = std::fs::File::open(o).ok()?;
    for _ in 0..100 { match f.try_lock() { Ok(()) => return Some(f), Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(10)), Err(_) => return None } } None
}
/// Schriftart eines Bereichs. Leer heisst Standard; fehlt die gewählte Schrift später, gilt ebenfalls der Standard. `groesse` in Prozent, zusätzlich zur Textgrösse für alles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schrift { pub art: String, pub groesse: u32 }
impl Default for Schrift { fn default() -> Self { Self { art: String::new(), groesse: 100 } } }
impl Schrift { pub const GRENZEN: (u32, u32) = (80, 150); pub fn faktor(&self) -> f32 { self.groesse.clamp(Self::GRENZEN.0, Self::GRENZEN.1) as f32 / 100.0 } }
/// `programme`, `titel` und `code` gelten für KDE- und GTK-Programme und stehen darum zusätzlich in deren Dateien; die Schale nutzt `leiste` (auch Menüs und Schnelleinstellungen), `menue` und `desktop`.
/// Die Grösse des Startmenüs steht wie bisher in `Menue::schrift`, `menue.groesse` bleibt ungenutzt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schriften { pub programme: Schrift, pub titel: Schrift, pub leiste: Schrift, pub menue: Schrift, pub desktop: Schrift, pub code: Schrift }
/// Systemklänge: ein Schalter für alle und je einer für die drei Gruppen. `laut` in Prozent, zusätzlich zur Lautstärke des Geräts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Klaenge { pub an: bool, pub anmelden: bool, pub geraete: bool, pub mitteilungen: bool, pub laut: u32 }
impl Default for Klaenge { fn default() -> Self { Self { an: true, anmelden: true, geraete: true, mitteilungen: true, laut: 70 } } }
/// Wetterkarte neben dem Startmenü. Ohne Ort wird nie etwas abgefragt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wetter { pub an: bool, pub rechts: bool, pub breite: u32, pub schrift: u32, pub tage: u32, pub symbol: u32, pub tagsymbol: u32,
    /// Minuten zwischen zwei Abfragen
    pub takt: u32, pub fahrenheit: Option<bool>, pub ort: Option<Ort> }
impl Default for Wetter { fn default() -> Self { Self { an: true, rechts: false, breite: 240, schrift: 100, tage: 8, symbol: 80, tagsymbol: 40, takt: 10, fahrenheit: None, ort: None } } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lage { Links, #[default] Mitte, Rechts }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ansicht { #[default] Kategorie, Raster, Liste }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EigenerOrt { pub name: String, pub adresse: String }
/// Startmenü; Vorgaben wie bei der Start-Elf
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menue {
    pub lage: Lage, pub rand: u32, pub luecke: u32, pub breite: u32, pub hoehe: u32, pub schrift: u32,
    pub symbol: u32, pub spalten: u32, pub reihen: u32, pub kategoriesymbol: u32, pub ortesymbol: u32, pub zoom: u32,
    pub empfohlen: bool, pub empfohlen_anzahl: u32, pub alle: bool, pub ansicht: Ansicht,
    /// Kategorien nach Kennung: eigene Reihenfolge, ausgeblendete, eigene Namen
    pub reihenfolge: Vec<String>, pub ausgeblendet: Vec<String>, pub namen: BTreeMap<String, String>,
    pub benutzer: bool, pub knoepfe: Vec<String>,
    /// Ausgeblendete Orte (Adresse) und eigene
    pub orte: bool, pub orte_aus: Vec<String>, pub eigene_orte: Vec<EigenerOrt>,
    pub knopfsymbol: String, pub knopftext: String, pub knopfgroesse: u32,
}
impl Default for Menue {
    fn default() -> Self {
        Self { lage: Lage::Mitte, rand: 12, luecke: 12, breite: 742, hoehe: 819, schrift: 100, symbol: 48, spalten: 6, reihen: 2, kategoriesymbol: 32, ortesymbol: 26, zoom: 120, empfohlen: false, empfohlen_anzahl: 4, alle: true, ansicht: Ansicht::Kategorie,
            reihenfolge: vec![], ausgeblendet: vec![], namen: BTreeMap::new(), benutzer: true, knoepfe: ["standby", "neustart", "aus", "abmelden"].map(String::from).to_vec(), orte: true, orte_aus: vec![], eigene_orte: vec![], knopfsymbol: String::new(), knopftext: String::new(), knopfgroesse: 34 }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sortierung { #[default] Name, Groesse, Typ, Datum }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Symbolgroesse { Gross, #[default] Mittel, Klein }
/// Symbole auf dem Desktop
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop { pub symbole: bool, pub groesse: Symbolgroesse, pub sortierung: Sortierung, pub anordnen: bool,
    /// Feste Symbole: Übersicht aller Laufwerke und persönlicher Ordner
    pub arbeitsplatz: bool, pub heim: bool,
    /// Eigener Platz je Eintrag (Spalte, Reihe), wenn nicht automatisch angeordnet wird
    pub plaetze: BTreeMap<String, (i32, i32)> }
impl Default for Desktop { fn default() -> Self { Self { symbole: true, groesse: Symbolgroesse::Mittel, sortierung: Sortierung::Name, anordnen: false, arbeitsplatz: true, heim: true, plaetze: BTreeMap::new() } } }

impl Default for Einstellungen {
    fn default() -> Self {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Self { thema: Thema::Hell, design: designs::GRUND.into(), design_bild: true, symbolsatz: symbole::Satz::default().id().into(), ordnerfarbe: symbole::PASSEND.into(), hintergrund: crate::hintergrund::STANDARD[0].into(), hintergrund_dunkel: crate::hintergrund::STANDARD[1].into(),
            // Feste Vorgabe: nach dem Startknopf Einstellungen, Sui-Software, Dateien, Browser, Terminal
            leiste: l(&["suieinstellungen", "suisoftware", "org.kde.dolphin", "firefox", "org.kde.konsole"]),
            start: l(&["firefox", "org.kde.dolphin", "thunderbird", "suicalendar", "suiscanner", "suisoftware", "suieinstellungen", "onlyoffice-desktopeditors", "org.kde.kate", "org.kde.konsole", "org.kde.gwenview", "org.kde.okular", "vlc"]),
            nicht_stoeren: false, nachtlicht: false, ablage_verlauf: true, animationen: true, tempo: None, textgroesse: 100, leiste_symbole: Symbolgroesse::Mittel, leiste_hoehe: 0, leiste_lage: Lage::Mitte, leiste_schwebend: false, titelleiste_schwarz: false, titel_hoehe: 0, glas: false, terminal_uebersicht: true, infobereich_symbole: Symbolgroesse::Mittel, schriften: Schriften::default(), wetter: Wetter::default(), menue: Menue::default(), desktop: Desktop::default(), klaenge: Klaenge::default(), update_erinnerung: true, toner_erinnerung: true, drucker_anbieten: true, starts: BTreeMap::new(), rest: toml::Table::new(), basis: Basis::default() }
    }
}
/// Name für eine zur Seite gelegte Datei, ohne eine frühere zu überschreiben
fn frei(d: &Path) -> PathBuf { let p = d.with_extension("toml.fehlerhaft"); if std::fs::symlink_metadata(&p).is_err() { p } else { d.with_extension(format!("toml.fehlerhaft-{}", chrono::Local::now().format("%Y-%m-%d-%H%M%S"))) } }
fn beiseite(d: &Path) { if let Err(f) = std::fs::rename(d, frei(d)) { eprintln!("{}: {f}", d.display()) } }
/// Früher zur Seite gelegte Dateien
fn kopien(d: &Path) -> Vec<PathBuf> { let Some((o, n)) = d.parent().zip(d.file_name()) else { return vec![] }; let n = format!("{}.fehlerhaft", n.to_string_lossy()); std::fs::read_dir(o).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&n)).map(|e| e.path()).collect() }
impl Einstellungen {
    pub fn datei() -> PathBuf { crate::konfig_ordner().join("suissetux/desktop.toml") }
    /// Eine beschädigte Datei wird zur Seite gelegt, nie still überschrieben. Nur was unlesbar ist, fällt auf die Vorgabe zurück
    pub fn laden() -> Self { let mut e = Self::laden_von(&Self::datei()); e.basis = Basis::aus(&e); crate::hintergrund::nachgefuehrt(&mut e.hintergrund, &mut e.hintergrund_dunkel); e }
    fn laden_von(d: &Path) -> Self {
        use std::io::ErrorKind as E; let mut versuch = 0;
        let t = loop { match std::fs::read_to_string(d) {
            Ok(t) => break t, Err(f) if f.kind() == E::NotFound => return Self::default(),
            // Eine Störung kann vorübergehen; erst wenn sie bleibt, kommt die Datei zur Seite
            Err(f) if versuch < 3 && !matches!(f.kind(), E::InvalidData | E::PermissionDenied) => { versuch += 1; std::thread::sleep(std::time::Duration::from_millis(40)); eprintln!("{}: {f}", d.display()) }
            Err(f) => { eprintln!("{}: {f}", d.display()); beiseite(d); return Self::default() }
        } };
        let f = match toml::from_str::<Self>(&t) { Ok(e) => return e, Err(f) => f }; eprintln!("{}: {f}", d.display());
        match toml::from_str::<toml::Table>(&t) {
            // Ein einzelner unbekannter Wert, etwa aus einer neueren Ausgabe nach dem Zurückrollen: alles andere gilt weiter. Die Datei bleibt, wie sie ist, samt einer Kopie
            Ok(g) => { if !kopien(d).iter().any(|k| std::fs::read_to_string(k).is_ok_and(|k| k == t)) { let _ = std::fs::write(frei(d), &t); } Self::retten(g) }
            Err(_) => { beiseite(d); Self::default() }
        }
    }
    /// Behält jede Angabe, die sich einzeln lesen lässt, auch innerhalb einer Gruppe
    fn retten(t: toml::Table) -> Self {
        let geht = |t: &toml::Table| t.clone().try_into::<Self>(); let mut gut = toml::Table::new();
        for (k, w) in t {
            let mut p = gut.clone(); p.insert(k.clone(), w.clone()); if geht(&p).is_ok() { gut = p; continue } let toml::Value::Table(u) = w else { continue }; let mut innen = toml::Table::new();
            for (k2, w2) in u { let mut i = innen.clone(); i.insert(k2, w2); let mut p = gut.clone(); p.insert(k.clone(), i.clone().into()); if geht(&p).is_ok() { innen = i } } if !innen.is_empty() { gut.insert(k, innen.into()); }
        } geht(&gut).unwrap_or_default()
    }
    pub fn speichern(&self) { if let Err(f) = self.speichern_in(&Self::datei()) { eprintln!("Einstellungen nicht gespeichert: {f}") } }
    fn speichern_in(&self, d: &Path) -> std::io::Result<()> {
        let schlecht = std::io::Error::other::<Box<dyn std::error::Error + Send + Sync>>; let neu = toml::Table::try_from(self).map_err(|e| schlecht(e.into()))?; let _sperre = sperren(d); let mut b = self.basis.innen();
        let mut t = std::fs::read_to_string(d).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default(); eintragen(&mut t, b.as_ref(), &neu);
        crate::sicher_schreiben(d, &toml::to_string_pretty(&t).map_err(|e| schlecht(e.into()))?)?; *b = Some(neu); Ok(())
    }
    pub fn dunkel(&self) -> bool { self.thema == Thema::Dunkel }
    /// Farben des gewählten Designs; `None` beim Grunddesign, dann gelten die eigenen Werte jedes Programms
    pub fn farbsatz(&self) -> Option<&'static designs::Satz> { designs::eigen(&self.design, self.dunkel()) }
    /// Symbolsatz und Ordnerfarbe, wie sie gerade gelten
    pub fn symbolwahl(&self) -> symbole::Wahl { symbole::Wahl::aus(&self.symbolsatz, &self.ordnerfarbe, &self.design) }
    /// Kleinste und grösste frei wählbare Höhe der Taskleiste
    pub const LEISTE_HOEHE: (u32, u32) = (36, 120);
    /// Kleinste und grösste frei wählbare Höhe der Fenstertitel; mit grosser Schrift liegt die untere Grenze höher
    pub const TITEL_HOEHE: (u32, u32) = (24, 80);
    /// Kleinste Höhe, in der eine Schrift mit dieser Zeilenhöhe ganz Platz hat
    /// Gewählte Höhe der Fenstertitel im erlaubten Bereich, 0 = Standard
    pub fn titel_wahl(&self) -> u32 { if self.titel_hoehe == 0 { 0 } else { self.titel_hoehe.clamp(Self::TITEL_HOEHE.0, Self::TITEL_HOEHE.1) } }
    pub fn titel_mindest(zeile: f32) -> u32 { (zeile.ceil() as u32 + 6).max(Self::TITEL_HOEHE.0) }
    /// Höhe der Fenstertitel, wie der Rahmen sie zeichnet
    pub fn titel_hoch(&self, zeile: f32) -> u32 { if self.titel_hoehe == 0 { (zeile.ceil() as u32 + 14).max(40) } else { let u = Self::titel_mindest(zeile); self.titel_hoehe.clamp(u, Self::TITEL_HOEHE.1.max(u)) } }
    /// Höhe, die zur Symbolgrösse passt
    pub fn leiste_passend(&self) -> u32 { match self.leiste_symbole { Symbolgroesse::Klein => 46, Symbolgroesse::Mittel => 56, Symbolgroesse::Gross => 68 } }
    /// So viel Luft lässt die schwebende Taskleiste unten und an den Seiten: wie das Startmenü über ihr (13 Punkte sichtbar) und mindestens 10 % mehr. Ihre Kante liegt einen Punkt innerhalb des Streifens, darum unten 14
    pub const SCHWEBEN: (f32, f32) = (14.0, 15.0);
    /// Abstand der Karten rechts unten (Kalender, Schnelleinstellungen, Mitteilungen) zum Bildschirmrand: bündig mit der schwebenden Taskleiste
    pub fn kartenrand(&self, sonst: f32) -> f32 { if self.leiste_schwebend { Self::SCHWEBEN.1.max(sonst) } else { sonst } }
    /// Höhe der Fläche, auf der die Taskleiste liegt, samt der Luft unter einer schwebenden
    pub fn leiste_streifen(&self) -> f32 { self.leiste_hoch() + if self.leiste_schwebend { Self::SCHWEBEN.0 } else { 0.0 } }
    /// Luft unter der schwebenden Taskleiste; angelegt an den Rand gibt es keine
    pub fn leiste_luft(&self, angelegt: bool) -> f32 { if self.leiste_schwebend && !angelegt { Self::SCHWEBEN.0 } else { 0.0 } }
    /// Höhe der Taskleiste, wie sie gezeichnet wird. So viel Platz halten Fenster frei, auch unter einer schwebenden: Reichen sie bis dahin, legt sie sich an
    pub fn leiste_hoch(&self) -> f32 { if self.leiste_hoehe == 0 { self.leiste_passend() as f32 } else { self.leiste_hoehe.clamp(Self::LEISTE_HOEHE.0, Self::LEISTE_HOEHE.1) as f32 } }
    /// Kantenlänge der App-Symbole. In einer niedrigen Leiste werden sie kleiner, in einer hohen bleiben sie, wie gewählt.
    pub fn leiste_symbolmass(&self) -> f32 { (match self.leiste_symbole { Symbolgroesse::Klein => 22.0, Symbolgroesse::Mittel => 30.0, Symbolgroesse::Gross => 40.0f32 }).min(self.leiste_hoch() - 14.0) }
    /// Leiste nach links oder in die Mitte; das Startmenü geht mit und lässt sich danach einzeln umstellen
    pub fn leiste_lage_setzen(&mut self, l: Lage) { self.leiste_lage = l; self.menue.lage = l }
    /// `animationen = false` gewinnt immer: So schalten auch Programme aus, die nur den alten Schalter kennen
    pub fn tempo(&self) -> Tempo { if self.animationen { self.tempo.filter(|t| *t != Tempo::Aus).unwrap_or_default() } else { Tempo::Aus } }
    /// Faktor der Textgrösse, 0.9 bis 2.0
    pub fn text(&self) -> f32 { self.textgroesse.clamp(90, 200) as f32 / 100.0 }
    pub fn tempo_setzen(&mut self, t: Tempo) { self.animationen = t != Tempo::Aus; if t != Tempo::Aus { self.tempo = Some(t) } }
    /// Neu laden, wenn jemand anderes die Datei geändert hat; `None` bei halber oder unlesbarer Datei
    pub fn nachlesen() -> Option<Self> { let mut e: Self = toml::from_str(&std::fs::read_to_string(Self::datei()).ok()?).ok()?; e.basis = Basis::aus(&e); Some(e) }
    /// Eine deinstallierte App verschwindet aus Leiste, Start und Zählung; `true`, wenn sich etwas geändert hat
    pub fn vergessen(&mut self, ids: &[String]) -> bool {
        let vorher = self.clone(); let da = |x: &String| !ids.contains(x);
        self.leiste.retain(da); self.start.retain(da); self.starts.retain(|k, _| da(k)); *self != vorher
    }
    pub fn anheften(liste: &mut Vec<String>, id: &str, an: bool) { liste.retain(|x| x != id); if an { liste.push(id.into()) } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fenstertitel_nie_niedriger_als_die_schrift() {
        let m = |t: &str, z: f32| toml::from_str::<Einstellungen>(t).unwrap().titel_hoch(z); assert_eq!([m("", 16.0), m("", 32.0), m("titel_hoehe=30", 16.0), m("titel_hoehe=3", 16.0), m("titel_hoehe=900", 16.0)], [40, 46, 30, 24, 80]);
        for z in 8..=90 { for h in [1, 24, 30, 40, 80, 5000] { let n = m(&format!("titel_hoehe={h}"), z as f32); assert!(n >= z + 6, "{h} bei Schrift {z}: {n}") } }
        let e: Einstellungen = toml::from_str("").unwrap(); assert!(!e.glas && e.titel_hoehe == 0); let e: Einstellungen = toml::from_str("glas=true\n").unwrap(); assert!(e.glas && toml::from_str::<Einstellungen>(&toml::to_string_pretty(&e).unwrap()).unwrap() == e);
    }
    #[test] fn beschaedigte_datei() {
        let o = std::env::temp_dir().join(format!("sx-einst-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap(); let d = o.join("desktop.toml"); let l = || Einstellungen::laden_von(&d); let da = || kopien(&d).len();
        assert_eq!(l(), Einstellungen::default()); assert_eq!(da(), 0, "ohne Datei die Vorgabe");
        // Unbekannte Werte kosten nur sich selbst, auch in einer Gruppe; die Datei bleibt liegen
        let mut soll = Einstellungen { glas: true, nachtlicht: true, ..Default::default() }; soll.klaenge.laut = 40; let mut t = toml::Table::try_from(&soll).unwrap(); t.insert("thema".into(), "regenbogen".into()); t["klaenge"].as_table_mut().unwrap().insert("geraete".into(), "vielleicht".into()); let text = toml::to_string(&t).unwrap(); std::fs::write(&d, &text).unwrap();
        for _ in 0..3 { let e = l(); assert!(e.glas && e.nachtlicht && e.klaenge.laut == 40 && e.thema == Thema::Hell && e.leiste == soll.leiste); } assert_eq!(da(), 1, "nur eine Kopie"); assert_eq!(std::fs::read_to_string(&d).unwrap(), text);
        // Kaputte Datei, dann eine, die kein Text ist: zur Seite, die frühere Kopie bleibt
        std::fs::write(&d, "glas = tr").unwrap(); assert_eq!(l(), Einstellungen::default()); assert!(!d.exists()); assert_eq!(da(), 2); assert!(kopien(&d).iter().any(|k| std::fs::read_to_string(k).unwrap() == text)); let _ = std::fs::remove_file(o.join("desktop.toml.fehlerhaft")); std::fs::write(&d, [0xff, 0xfe, 0]).unwrap(); assert_eq!(l(), Einstellungen::default()); assert!(!d.exists()); std::fs::remove_dir_all(&o).unwrap();
    }
    /// Zwei Programme ändern gleichzeitig Verschiedenes: Beides bleibt, auch was keines von beiden kennt
    #[test] fn gleichzeitig_geaendert() {
        let o = std::env::temp_dir().join(format!("sx-gleich-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let d = o.join("desktop.toml"); let l = || { let mut e = Einstellungen::laden_von(&d); e.basis = Basis::aus(&e); e }; let roh = || toml::from_str::<toml::Table>(&std::fs::read_to_string(&d).unwrap()).unwrap();
        let mut a = l(); a.starts.insert("x".into(), 1); a.wetter.ort = Some(Ort { name: "Bern".into(), ..Default::default() }); a.speichern_in(&d).unwrap(); let mut b = l(); assert_eq!(a, b);
        b.thema = Thema::Dunkel; b.starts.insert("y".into(), 2); b.klaenge.laut = 40; b.speichern_in(&d).unwrap(); let mut t = roh(); t.insert("neuer".into(), 7.into()); std::fs::write(&d, toml::to_string(&t).unwrap()).unwrap();
        a.glas = true; a.starts.insert("z".into(), 3); a.wetter.ort = None; a.speichern_in(&d).unwrap(); let c = l(); assert!(c.glas && c.dunkel() && c.klaenge.laut == 40 && c.wetter.ort.is_none() && c.starts.len() == 3 && c.rest["neuer"].as_integer() == Some(7));
        // Ein zweites Mal gespeichert, holt es nichts Altes zurück
        let mut b = l(); b.glas = false; b.speichern_in(&d).unwrap(); a.nachtlicht = true; a.speichern_in(&d).unwrap(); let c = l(); assert!(!c.glas && c.nachtlicht && c.dunkel());
        // Gleichzeitig aus vielen Fäden geht kein Eintrag verloren
        std::thread::scope(|s| for i in 0..8 { let l = &l; let d = &d; s.spawn(move || for j in 0..5 { let mut e = l(); e.starts.insert(format!("f{i}-{j}"), 1); e.speichern_in(d).unwrap() }); }); assert_eq!(l().starts.len(), 43); assert_eq!(std::fs::read_dir(&o).unwrap().count(), 1, "keine Zwischendatei"); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn rundreise() {
        let mut e = Einstellungen::default(); e.thema = Thema::Dunkel; e.wetter.ort = Some(Ort { name: "Zürich".into(), breite: 47.4, laenge: 8.5, ..Default::default() }); e.starts.insert("org.kde.dolphin".into(), 3);
        assert_eq!(toml::from_str::<Einstellungen>(&toml::to_string_pretty(&e).unwrap()).unwrap(), e);
    }
    #[test] fn design_waehlen() {
        let l = |t: &str| toml::from_str::<Einstellungen>(t).unwrap(); let e = l("thema=\"dunkel\"\nhintergrund=\"/h/a.png\"\n"); assert!(e.design == designs::GRUND && e.design_bild && e.farbsatz().is_none() && e.hintergrund == "/h/a.png", "alte Datei");
        let e = l("thema=\"dunkel\"\ndesign=\"kupfer\"\ndesign_bild=false\n"); assert_eq!(e.farbsatz().unwrap().akzent, 0xFFA364); assert!(!e.design_bild); assert_eq!(l(&toml::to_string_pretty(&e).unwrap()), e); let e = l("design=\"aus-der-zukunft\"\n"); assert!(e.farbsatz().is_none() && toml::to_string_pretty(&e).unwrap().contains("aus-der-zukunft"));
    }
    #[test] fn symbole_waehlen() {
        let l = |t: &str| toml::from_str::<Einstellungen>(t).unwrap(); let thema = |t: &str| l(t).symbolwahl().thema(); assert_eq!(l("").symbolwahl(), symbole::Wahl::default());
        // Das Design bestimmt mit, eine eigene Wahl bleibt; eine alte Datei bekommt den neuen Satz
        assert_eq!([thema("design=\"kupfer\""), thema("design=\"kupfer\"\nordnerfarbe=\"gelb\""), thema("design=\"kupfer\"\nsymbolsatz=\"klassisch\"")], ["suissetux-kupfer", "suissetux-gelb", "suissetux-klassisch"]);
        let e = l("symbolsatz=\"klassisch\"\nordnerfarbe=\"blau\"\n"); assert_eq!(l(&toml::to_string_pretty(&e).unwrap()), e);
    }
    #[test] fn alte_datei_mit_unbekanntem() { let e: Einstellungen = toml::from_str("thema=\"dunkel\"\nalt=1\n[fremd]\nx=2\n").unwrap(); assert!(e.dunkel() && !e.leiste.is_empty() && e.menue == Menue::default()); assert!(toml::to_string_pretty(&e).unwrap().contains("alt = 1")) }
    #[test] fn schriften_je_bereich() { let e: Einstellungen = toml::from_str("infobereich_symbole=\"gross\"\n[schriften.desktop]\nart=\"Noto Sans\"\ngroesse=900\n").unwrap(); assert_eq!((e.schriften.desktop.art.as_str(), e.schriften.desktop.faktor(), e.schriften.leiste.faktor()), ("Noto Sans", 1.5, 1.0)); assert_eq!(e.infobereich_symbole, Symbolgroesse::Gross); assert_eq!(toml::from_str::<Einstellungen>(&toml::to_string_pretty(&e).unwrap()).unwrap(), e) }
    #[test] fn deinstalliertes_vergessen() { let mut e = Einstellungen::default(); e.starts.insert("vlc".into(), 2); assert!(e.vergessen(&["vlc".into(), "firefox".into()])); assert!(!e.leiste.contains(&"firefox".into()) && !e.start.contains(&"vlc".into()) && e.starts.is_empty() && e.start.contains(&"org.kde.kate".into())); assert!(!e.vergessen(&["vlc".into()])) }
    #[test] fn tempo_und_alter_schalter() {
        let l = |t: &str| toml::from_str::<Einstellungen>(t).unwrap(); assert_eq!(l("").tempo(), Tempo::Normal); assert_eq!(l("animationen=false\ntempo=\"schnell\"").tempo(), Tempo::Aus); assert_eq!(l("tempo=\"sehr_schnell\"").tempo().faktor(), 0.25);
        let mut e = l("tempo=\"vollstaendig\""); e.tempo_setzen(Tempo::Aus); assert!(!e.animationen && e.tempo == Some(Tempo::Vollstaendig)); for t in Tempo::ALLE { e.tempo_setzen(t); assert_eq!(l(&toml::to_string_pretty(&e).unwrap()).tempo(), t); if t != Tempo::Aus { assert!(toml::to_string_pretty(&e).unwrap().contains(t.name())) } }
    }
    #[test] fn textgroesse_in_grenzen() { let l = |t: &str| toml::from_str::<Einstellungen>(t).unwrap(); assert_eq!([l("").text(), l("textgroesse=125").text(), l("textgroesse=900").text(), l("textgroesse=0").text()], [1.0, 1.25, 2.0, 0.9]); assert_eq!(l("leiste_symbole=\"gross\"").leiste_symbole, Symbolgroesse::Gross) }
    #[test] fn leiste_frei_einstellbar() {
        let l = |t: &str| toml::from_str::<Einstellungen>(t).unwrap(); let m = |t: &str| (l(t).leiste_hoch(), l(t).leiste_symbolmass());
        assert_eq!([m(""), m("leiste_symbole=\"klein\""), m("leiste_symbole=\"gross\""), m("leiste_hoehe=90"), m("leiste_hoehe=36"), m("leiste_hoehe=5000")], [(56.0, 30.0), (46.0, 22.0), (68.0, 40.0), (90.0, 30.0), (36.0, 22.0), (120.0, 30.0)]);
        // Schweben: gleich hohe Leiste, höherer Streifen
        let (fest, frei) = (l(""), l("leiste_schwebend=true")); assert_eq!((fest.leiste_hoch(), fest.leiste_streifen(), frei.leiste_hoch(), frei.leiste_streifen()), (56.0, 56.0, 56.0, 56.0 + Einstellungen::SCHWEBEN.0)); assert_eq!((fest.kartenrand(12.0), frei.kartenrand(12.0)), (12.0, 15.0));
        let mut e = l(""); assert!(e.terminal_uebersicht && !e.titelleiste_schwarz); e.leiste_lage_setzen(Lage::Links); assert_eq!((e.leiste_lage, e.menue.lage), (Lage::Links, Lage::Links)); assert_eq!(l(&toml::to_string_pretty(&e).unwrap()), e);
    }
    #[test] fn anheften_ohne_doppelte() { let mut l = vec!["a".to_string(), "b".into()]; Einstellungen::anheften(&mut l, "a", true); assert_eq!(l, ["b", "a"]); Einstellungen::anheften(&mut l, "b", false); assert_eq!(l, ["a"]) }
}
