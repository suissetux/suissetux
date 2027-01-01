// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand des Desktops: alles, was die Ansichten zeigen
use crate::{aktion::{Aktion, Seite}, baukasten::Feld, daten::*};
use kern::{apps::{App, Gruppe}, einstellungen::Einstellungen, format::Format, schreibtisch::{Eintrag, Raster}, wetter::{Lage, Ort}};
use malen::Rechteck;
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::Arc, time::Instant};

#[derive(Clone, Debug, Default)]
pub struct Fenster { pub uuid: String, pub titel: String, pub kennung: String, pub symbol: String, pub app: Option<String>, pub aktiv: bool, pub minimiert: bool, pub verborgen: bool, pub ruft: bool, pub schliessbar: bool, pub gross: bool, pub vorne: bool, pub voll: bool, /// Lage auf dem ganzen Arbeitsplatz: links, oben, Breite, Höhe
    pub ort: (i32, i32, u32, u32), pub pid: u32, /// App, aus der das Fenster geöffnet wurde; nur für das Symbol
    pub von: Option<String> }
impl Fenster { pub fn schluessel(&self) -> &str { self.app.as_deref().unwrap_or(if self.kennung.is_empty() { &self.uuid } else { &self.kennung }) } }
impl Fenster {
    /// Programm zum Fenster suchen: nach seiner Kennung, sonst nach der Einheit seines Prozesses
    pub fn zuordnen(&mut self, apps: &[App]) {
        self.app = kern::apps::zu_fenster(apps, &self.kennung).map(|a| a.id.clone()); self.von = None; if self.app.is_some() || self.pid == 0 || kern::apps::steamnummer(&self.kennung).is_some() { return }
        if let Some((a, sicher)) = std::fs::read_to_string(format!("/proc/{}/cgroup", self.pid)).ok().and_then(|c| kern::apps::aus_einheit(apps, &c).map(|(a, s)| (a.id.clone(), s))) { if sicher { self.app = Some(a) } else { self.von = Some(a) } }
    }
}
/// Ein Knopf in der Taskleiste
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leistenapp { pub id: String, pub name: String, pub symbol: String, /// Der Reihe nach, wenn es `symbol` nicht gibt; „fen:“ ist das eigene Bild eines Fensters
    pub ersatz: Vec<String>, pub fenster: Vec<String>, pub aktiv: bool, pub ruft: bool }
/// Zeile in einem Rechtsklick-Menü (Entwurf 11). Untermenüs klappen seitlich auf, nichts wird hinter „Weitere“ versteckt.
#[derive(Clone, Debug)]
pub struct Punkt { pub text: String, pub zeichen: &'static str, pub symbol: String, pub kuerzel: &'static str, pub aktion: Aktion, pub aktiv: bool, pub trenner: bool, pub titel: bool, pub fett: bool, pub rot: bool, pub gewaehlt: bool, pub kinder: Vec<Punkt> }
impl Punkt {
    pub fn neu(text: impl Into<String>, zeichen: &'static str, aktion: Aktion) -> Self { Self { text: text.into(), zeichen, symbol: String::new(), kuerzel: "", aktion, aktiv: true, trenner: false, titel: false, fett: false, rot: false, gewaehlt: false, kinder: vec![] } }
    pub fn trenner() -> Self { Self { trenner: true, aktiv: false, ..Self::neu("", "", Aktion::Nichts) } }
    pub fn titel(text: impl Into<String>) -> Self { Self { titel: true, aktiv: false, ..Self::neu(text, "", Aktion::Nichts) } }
    pub fn mit(text: impl Into<String>, zeichen: &'static str, kinder: Vec<Punkt>) -> Self { Self { kinder, ..Self::neu(text, zeichen, Aktion::Nichts) } }
    pub fn taste(self, kuerzel: &'static str) -> Self { Self { kuerzel, ..self } }
    pub fn fett(self) -> Self { Self { fett: true, ..self } }
    pub fn rot(self) -> Self { Self { rot: true, ..self } }
    pub fn wahl(self, gewaehlt: bool) -> Self { Self { gewaehlt, ..self } }
    pub fn bild(self, symbol: String) -> Self { Self { symbol, ..self } }
}
/// Rechtsklick-Menü: Schnellreihe oben, Zeilen, offene Untermenüs
#[derive(Clone, Debug, Default)]
pub struct Kontext { pub schnell: Vec<Punkt>, pub punkte: Vec<Punkt>, pub offen: Vec<usize>, pub nach_unten: bool }
impl Kontext {
    pub fn ebene(&self, weg: &[usize]) -> &[Punkt] { let mut v = &self.punkte; for i in weg { match v.get(*i) { Some(p) => v = &p.kinder, None => return &[] } } v }
}
pub struct Frage { pub ende: Ende, pub laeuft: bool, pub offen: Vec<String>, /// Das liesse sich gleich mitnehmen: Die Karte fragt zuerst danach
    pub updates: Option<Updatestand>, /// Seit wann feststeht, dass die Updates mitgenommen werden
    pub mit: Option<Instant> }
impl Frage { pub fn neu(ende: Ende) -> Self { Self { ende, laeuft: false, offen: vec![], updates: None, mit: None } } }
#[derive(Clone, Copy, PartialEq)]
pub enum Anzeige { Ton, Helligkeit }
/// Seiten von „Startmenü einrichten“
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reiter { Darstellung, Inhalte, Kategorien, Programme, Orte, Wetter }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zugart { Angeheftet(usize), App, Kategorie(usize) }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ziel { #[default] Keins, Anheften(usize), In(usize), Kategorien(usize),
    /// Stelle in der Taskleiste
    Leiste(usize), /// Platz auf dem Desktop
    Tisch((i32, i32)) }
/// Eine App, die in der Taskleiste gezogen wird: Maus, Abstand zum linken Rand des Knopfs, neue Stelle, `weg` = beim Loslassen lösen
#[derive(Clone, Debug)]
pub struct Leistenzug { pub id: String, pub x: f32, pub griff: f32, pub platz: usize, pub weg: bool }
/// Etwas, das gerade mit der Maus gezogen wird
#[derive(Clone, Debug)]
pub struct Zug { pub art: Zugart, pub id: String, pub name: String, pub symbol: String, pub pos: (f32, f32), pub ziel: Ziel }
#[derive(Clone, Debug, PartialEq)]
pub enum Rueck { Verschoben(String), Angeheftet(String), Leiste(String) }
#[derive(Clone, Debug)]
pub struct Meldung { pub text: String, pub rueck: Option<Rueck> }
#[derive(Clone, Debug)]
pub struct Verschiebung { pub id: String, pub name: String, pub nach: Gruppe }
#[derive(Default)]
pub struct Start {
    pub suche: Feld, pub treffer: Vec<PathBuf>, pub mehr_angeheftet: bool, pub mehr_empfohlen: bool,
    /// Offener Kategorie-Ordner; der letzte bleibt fürs Ausblenden stehen
    pub ordner: Option<Gruppe>, pub ordner_alt: Option<Gruppe>, pub umbenennen: bool, pub frage: Option<Verschiebung>, pub frage_alt: Option<Verschiebung>, pub meldung: Option<Meldung>, pub meldung_alt: Option<Meldung>,
    pub einrichten: Option<Reiter>, pub felder: HashMap<&'static str, Feld>, pub feld: Option<&'static str>, pub orte: Option<Vec<Ort>>, pub ort_fehler: Option<&'static str>, pub programm: Option<String>, pub feld_fehler: bool,
    pub zug: Option<Zug>, pub griff: Option<(f32, f32, u32, u32)>, pub plaetze: Vec<kern::orte::Ort>,
}
impl Start { pub fn wort(&self) -> &str { self.suche.text.trim() } pub fn leer() -> &'static Feld { static L: std::sync::LazyLock<Feld> = std::sync::LazyLock::new(Feld::default); &L } pub fn feld(&self, n: &'static str) -> &Feld { self.felder.get(n).unwrap_or(Self::leer()) } }
/// Symbole auf dem Desktop (nur auf dem ersten Bildschirm: Fläche `nr`)
pub struct Tisch { pub nr: u64, pub eintraege: Vec<Eintrag>, pub plaetze: Vec<(i32, i32)>, pub raster: Raster, pub voll: bool, pub vorlagen: Vec<(String, String)>,
    pub wahl: HashSet<String>, pub maus: Option<String>, pub band: Option<Rechteck>, pub ziel: Option<String>, pub zieht: bool, pub schnitt: HashSet<PathBuf>, /// Einen Augenblick lang ohne Symbole, damit „Aktualisieren“ sichtbar ist
    pub blass: bool,
    /// Umbenennen: Kennung, Text, ungültiger Name
    pub name: Option<String>, pub feld: Feld, pub fehler: bool }
impl Default for Tisch { fn default() -> Self { Self { nr: 0, eintraege: vec![], plaetze: vec![], raster: Raster::neu(Default::default(), 1.0, 1280.0, 720.0), voll: false, vorlagen: vec![], wahl: HashSet::new(), maus: None, band: None, ziel: None, zieht: false, schnitt: HashSet::new(), blass: false, name: None, feld: Feld::default(), fehler: false } } }
impl Tisch {
    pub fn finden(&self, id: &str) -> Option<&Eintrag> { self.eintraege.iter().find(|e| e.id == id) }
    pub fn feldlage(&self, id: &str) -> Option<Rechteck> { let i = self.eintraege.iter().position(|e| e.id == id)?; let (x, y) = self.raster.ecke(*self.plaetze.get(i)?); Some(Rechteck::neu(x, y, self.raster.b, self.raster.h)) }
    /// Getroffen wird nur Bild und Schrift, nicht die Lücke daneben
    pub fn treffer(&self, x: f32, y: f32) -> Option<&Eintrag> { let r = &self.raster; self.eintraege.iter().zip(&self.plaetze).rev().find(|(_, p)| { let (a, b) = r.ecke(**p); Rechteck::neu(a + 6.0, b + 4.0, r.b - 12.0, r.h - 8.0).enthaelt(x, y) }).map(|x| x.0) }
    pub fn gewaehlt(&self) -> Vec<&Eintrag> { self.eintraege.iter().filter(|e| self.wahl.contains(&e.id)).collect() }
}
/// Eine Kategorie, wie das Menü sie zeigt
pub struct Kategorie<'a> { pub gruppe: Gruppe, pub name: String, pub apps: Vec<&'a App> }
pub struct Zustand {
    /// Glas ist eingeschaltet, und KWin zeichnet dahinter weich
    pub glas: bool,
    pub einst: Einstellungen, pub apps: Vec<App>, pub format: Format, pub jetzt: chrono::DateTime<chrono::Local>, pub benutzer: String,
    pub netz: Netz, pub netz_fehler: String, pub bt: Bluetooth, pub akku: Option<Akku>, pub energie: Energie, pub hell: Option<f32>, pub ton: Ton,
    pub verlauf: Vec<Mitteilung>, pub ungelesen: bool, pub meldungen: Vec<(Mitteilung, Option<Instant>)>,
    pub infos: Vec<Info>, pub sticks: Vec<Stick>, pub drucker: Vec<druckstand::Drucker>, pub handys: Vec<Handy>, /// Bei diesem Handy wurde einmal auf „Trennen“ geklickt
    pub handy_weg: Option<String>, pub bilder: HashMap<String, Arc<malen::Pixmap>>, pub kann: Kann,
    pub zuletzt: Vec<kern::zuletzt::Eintrag>, pub wetter: Option<Lage>, pub wetter_fehler: bool,
    pub ablage: Vec<Ablagezeile>, pub ablage_da: bool, /// Masse des Originals und kleines Bild
    pub ablage_bilder: HashMap<u64, ((u32, u32), Arc<malen::Pixmap>)>,
    pub fenster: Vec<Fenster>, pub start: Start, pub seite: Seite, /// Die Seite kam direkt aus der Taskleiste: „Esc“ schliesst sie ganz
    pub direkt: bool, pub wlan_wahl: Option<String>, pub wlan_wort: Feld, pub monat: i32,
    pub kontext: Kontext, pub frage: Option<Frage>, pub anzeige: Anzeige, pub gestartet: HashMap<String, u32>,
    /// Welche Karte gerade offen ist (hebt den Knopf in der Leiste hervor)
    pub offen: Option<crate::flaeche::Art>, pub offen_auf: Option<wayland_client::protocol::wl_output::WlOutput>, pub hinweis: String, pub tisch: Tisch, pub leistenzug: Option<Leistenzug>,
}
impl Zustand {
    /// Flugmodus heisst: Alles, was funkt, ist aus. Kein eigener Merker, sonst widersprechen sich Schnelleinstellungen und Einstellungen. Mit nur einer Art Funk wäre es derselbe Schalter ein zweites Mal
    pub fn flug(&self) -> Option<bool> { (self.netz.wlan_geraet && self.bt.da).then_some(!self.netz.wlan_an && !self.bt.an) }
    pub fn neu() -> Self {
        let benutzer = benutzername();
        Self { glas: false, einst: Einstellungen::laden(), apps: vec![], format: Format::system(), jetzt: chrono::Local::now(), benutzer, netz: Netz::default(), netz_fehler: String::new(), bt: Bluetooth::default(), akku: None, energie: Energie::default(), hell: None, ton: Ton::default(),
            verlauf: vec![], ungelesen: false, direkt: false, meldungen: vec![], infos: vec![], sticks: vec![], drucker: vec![], handys: vec![], handy_weg: None, bilder: HashMap::new(), kann: Kann { standby: true, ruhezustand: false, neustart: true, aus: true }, zuletzt: vec![], wetter: None, wetter_fehler: false, ablage: vec![], ablage_da: false, ablage_bilder: HashMap::new(), fenster: vec![], start: Start::default(), seite: Seite::Haupt,
            wlan_wahl: None, wlan_wort: Feld::geheim(), monat: 0, kontext: Kontext::default(), frage: None, anzeige: Anzeige::Ton, gestartet: HashMap::new(), offen: None, offen_auf: None, hinweis: String::new(), tisch: Tisch::default(), leistenzug: None }
    }
    pub fn app(&self, id: &str) -> Option<&App> { self.apps.iter().find(|a| a.id == id) }
    pub fn angeheftet(&self) -> Vec<&App> { self.einst.start.iter().filter_map(|i| self.app(i)).filter(|a| !a.versteckt).collect() }
    /// Alle Gruppen in der eigenen Reihenfolge; neue kommen ans Ende
    pub fn gruppen(&self) -> Vec<Gruppe> { let mut v: Vec<Gruppe> = vec![]; for g in self.einst.menue.reihenfolge.iter().filter_map(|k| Gruppe::aus(k)).chain(Gruppe::ALLE) { if !v.contains(&g) { v.push(g) } } v }
    /// Reihenfolge, nachdem `g` vor oder hinter `nachbar` gerückt ist
    pub fn versetzt(&self, g: Gruppe, nachbar: Gruppe, davor: bool) -> Vec<String> { let mut v = self.gruppen(); if g != nachbar { v.retain(|x| *x != g); let i = v.iter().position(|x| *x == nachbar).map(|i| if davor { i } else { i + 1 }).unwrap_or(v.len()); v.insert(i, g) } v.into_iter().map(|g| g.kennung().to_string()).collect() }
    pub fn gruppenname(&self, g: Gruppe) -> String { self.einst.menue.namen.get(g.kennung()).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| g.name().into()) }
    pub fn in_gruppe(&self, g: Gruppe) -> Vec<&App> { self.apps.iter().filter(|a| !a.versteckt && a.gehoert(g)).collect() }
    pub fn kategorien(&self) -> Vec<Kategorie<'_>> { self.gruppen().into_iter().filter(|g| !self.einst.menue.ausgeblendet.iter().any(|a| a == g.kennung())).map(|gruppe| Kategorie { gruppe, name: self.gruppenname(gruppe), apps: self.in_gruppe(gruppe) }).filter(|k| !k.apps.is_empty()).collect() }
    pub fn grad(&self, c: f64) -> String { let mut f = self.format; if let Some(v) = self.einst.wetter.fahrenheit { f.metrisch = !v } f.grad(c) }
    pub fn fahrenheit(&self) -> bool { self.einst.wetter.fahrenheit.unwrap_or(!self.format.metrisch) }
    pub fn zuordnen(&mut self) { for f in &mut self.fenster { f.zuordnen(&self.apps) } }
    /// Angeheftete zuerst, danach weitere offene Apps in der Reihenfolge des Öffnens
    pub fn leiste(&self) -> Vec<Leistenapp> {
        let mut v: Vec<Leistenapp> = self.einst.leiste.iter().filter_map(|i| self.app(i)).map(|a| Leistenapp { id: a.id.clone(), name: a.name.clone(), symbol: symbol(a), ..Default::default() }).collect();
        for f in self.fenster.iter().filter(|f| !f.verborgen) {
            let k = f.schluessel();
            let i = v.iter().position(|l| l.id == k).unwrap_or_else(|| {
                // Auswahl- und Fragefenster (unsere und die von kdialog) zeigen ihr eigenes Bild und ihren Titel, nicht das der Hilfsapp
                let a = f.app.as_deref().filter(|i| !matches!(*i, "org.kde.kdialog" | "suidialog") || f.symbol.is_empty()).and_then(|i| self.app(i));
                v.push(Leistenapp { id: k.into(), name: a.map(|a| a.name.clone()).unwrap_or_else(|| f.titel.clone()), symbol: a.map(symbol).unwrap_or_else(|| f.symbol.clone()), ..Default::default() }); v.len() - 1 });
            // Spiele aus Steam bringen ihr Symbol unter eigenem Namen mit; danach das Bild, das die App ihrem Fenster gibt, und zuletzt die App, die es geöffnet hat
            let mut e = vec![]; if let Some(n) = kern::apps::steamnummer(&f.kennung) { e.push(format!("steam_icon_{n}")) } if !["", "wayland", "xorg", "xwayland"].contains(&f.symbol.as_str()) { e.push(f.symbol.clone()) } e.push(format!("fen:{}", f.uuid)); if let Some(a) = f.von.as_deref().and_then(|i| self.app(i)) { e.push(symbol(a)) }
            let l = &mut v[i]; if ["wayland", "xorg", "xwayland"].contains(&l.symbol.as_str()) { l.symbol.clear() } l.ersatz.extend(e);
            v[i].fenster.push(f.uuid.clone()); v[i].aktiv |= f.aktiv && !f.minimiert; v[i].ruft |= f.ruft;
        }
        v
    }
}
/// Was der Rechner nach Auskunft des Anmeldedienstes kann
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kann { pub standby: bool, pub ruhezustand: bool, pub neustart: bool, pub aus: bool }
/// Symbol einer App: einige Apps tragen die Bilder aus den Entwürfen
pub fn symbol(a: &App) -> String {
    // Ein selbst gewähltes Bild geht immer vor
    if a.symbol.starts_with('/') { return a.symbol.clone() }
    match a.id.as_str() {
        // Browser, Thunderbird und andere fremde Programme zeigen immer ihr Original-Logo
        // Dateidialoge aller Apps kommen vom Portal; dessen eigenes Zeichen ist ein Zahnrad und sähe aus wie die Einstellungen
        "org.kde.dolphin" | "org.freedesktop.impl.portal.desktop.kde" => ":files",
        "suicalendar" | "org.kde.merkuro.calendar" => ":cal", "suisoftware" => ":store", "suieinstellungen" => ":set", "org.kde.gwenview" => ":photos", "suicalc" | "org.kde.kcalc" => ":calc", "suiscanner" | "org.kde.skanpage" => ":scan", "org.kde.elisa" => ":music", "org.kde.kamoso" => ":cam", _ => return a.symbol.clone(),
    }.into()
}
/// Symbol für eine Datei nach Endung
pub fn dateisymbol(p: &std::path::Path) -> &'static str {
    if p.is_dir() { return ":files" }
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" | "bmp" | "avif" | "heic" | "tif" | "tiff" => ":photos", "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => ":video", "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" => ":music",
        "pdf" => ":pdf", "ics" => ":cal", "eml" => ":mail",
        "docx" | "doc" | "odt" | "rtf" => "application-vnd.openxmlformats-officedocument.wordprocessingml.document", "xlsx" | "xls" | "ods" => "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet", "pptx" | "ppt" | "odp" => "application-vnd.openxmlformats-officedocument.presentationml.presentation",
        "csv" => "text-csv", "txt" | "md" | "log" => "text-plain", "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" => "application-zip",
        "flatpak" => "application-vnd.flatpak", "flatpakref" => "application-vnd.flatpak.ref", "flatpakrepo" => "application-vnd.flatpak.repo", "deb" => "application-x-deb", "iso" => "application-vnd.efi.iso", "appimage" => "application-x-iso9660-appimage", _ => ":note",
    }
}
fn benutzername() -> String {
    let u = std::env::var("USER").unwrap_or_default();
    let voll = std::fs::read_to_string("/etc/passwd").ok().and_then(|t| t.lines().find(|z| z.split(':').next() == Some(&u)).and_then(|z| z.split(':').nth(4)).map(|g| g.split(',').next().unwrap_or("").to_string())).filter(|s| !s.is_empty());
    voll.unwrap_or(u)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn leiste_gruppiert() {
        let mut z = Zustand::neu(); z.einst.leiste = vec!["a".into(), "fehlt".into()]; z.apps = vec![App { id: "a".into(), name: "A".into(), ..Default::default() }];
        let f = |u: &str, k: &str, aktiv| Fenster { uuid: u.into(), kennung: k.into(), titel: k.into(), aktiv, ..Default::default() };
        z.fenster = vec![f("1", "a", false), f("2", "fremd", false), f("3", "a", true), f("4", "", false), Fenster { verborgen: true, ..f("5", "x", false) }]; z.zuordnen();
        let l = z.leiste();
        z.apps = ["Game", "Office", "Network"].iter().map(|k| App { id: k.to_string(), kategorien: vec![k.to_string()], ..Default::default() }).collect(); z.einst.menue.reihenfolge = vec!["spiele".into(), "quatsch".into()]; z.einst.menue.ausgeblendet = vec!["buero".into()]; z.einst.menue.namen.insert("internet".into(), "Netz".into());
        assert_eq!(z.kategorien().iter().map(|k| (k.name.as_str(), k.apps.len())).collect::<Vec<_>>(), [("Spiele", 1), ("Netz", 1)]);
        assert_eq!(z.versetzt(Gruppe::Internet, Gruppe::Spiele, true)[..2], ["internet", "spiele"]); assert_eq!(z.versetzt(Gruppe::Spiele, Gruppe::Internet, false)[..2], ["internet", "spiele"]); assert_eq!(z.versetzt(Gruppe::Spiele, Gruppe::Spiele, false).len(), Gruppe::ALLE.len());
        assert_eq!(l.iter().map(|l| (l.id.as_str(), l.fenster.len(), l.aktiv)).collect::<Vec<_>>(), [("a", 2, true), ("fremd", 1, false), ("4", 1, false)]);
    }
}
