// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand und Ablauf des Fensters
use crate::{bild, bus::{self, Ruf}, firm, flat, mitteilung::{self, Mitteilung}, stil::{self, Farben}, umgebung::{self, Aussehen}};
use iced::{Subscription, Task, Theme, event, keyboard, mouse, time::Instant, widget::{image::Handle, operation}, window};
use kern::{datei::{Datei, Dateiart, Fehler}, auftrag::{Art, CLAUDE, Ergebnis, Grund, Plan, Posten, Schritt}, auswahl::{self, CLAUDE_ID}, firmware::{self, Firmware}, flatpak::{self, Eintrag, Ort}, kwin::{self, Fassung}, dauer::{Rest, Teile, Tempo, Umfeld}, treiber, katalog::{self, Angebot, App, Bereich, Format, Katalog}, sprache::{kuerzel, locale, t, tf}};
use std::{collections::{HashMap, HashSet, VecDeque}, sync::Arc, time::{Duration, SystemTime}};

pub const SUCHFELD: &str = "suche";
pub const INHALT: &str = "inhalt";
const SCHUB: usize = 48;
/// So viele Schritte merkt sich „Zurück“
const SCHRITTE: usize = 200;
const EINBLENDEN: f32 = 0.16;
const BANNER: Duration = Duration::from_secs(9);

/// Alles Gelesene; wird immer als Ganzes ersetzt
#[derive(Clone, Debug, Default)]
pub struct Daten {
    pub katalog: Katalog,
    pub index: HashMap<String, usize>,
    pub nach_paket: HashMap<String, String>,
    /// Installierte Programme ohne Eintrag im Katalog
    pub sonst: Vec<App>,
    pub pakete: HashMap<String, String>,
    pub flatpaks: Vec<Eintrag>,
    pub quellen: Vec<Quelle>,
    pub geprueft: Option<SystemTime>,
    /// Ein früherer Vorgang blieb halb fertig liegen (`apt::unterbrochen`)
    pub liegengeblieben: bool,
    pub neustart: Vec<String>,
    /// Kennungen der installierten Apps nach Name und der Apps von SuisseTux; Anzahl Apps je Bereich
    pub da: Vec<String>,
    pub sui: Vec<String>,
    pub zahlen: HashMap<Bereich, usize>,
    /// Nur mit Karte von NVIDIA
    pub treiber: Option<Treiber>,
    /// Nur mit abgeschlossenem KWin unter /opt
    pub kwin: Option<Kwin>,
    /// Eingerichtete AppImages und solche, die nur im Ordner liegen
    pub appimages: Vec<appimage::Eintrag>, pub lose: Vec<std::path::PathBuf>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Treiber { pub version: String, pub an: bool, pub stand: treiber::Stand }
impl Treiber {
    fn lesen(pakete: &HashMap<String, String>) -> Option<Self> {
        if treiber::karten().is_empty() { return None }
        let da = pakete.get("nvidia-driver").map(|v| kern::version::kurz(v)).unwrap_or_default();
        Some(Self { version: da, an: treiber::an(), stand: treiber::Stand::laden() })
    }
}
/// Fassungen von KWin, neuste zuerst
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kwin {
    pub da: Vec<Fassung>, /// Nummer des KWin von Debian
    pub system: String,
    /// Läuft gerade: Name einer Fassung oder `SYSTEM`
    pub laeuft: String, /// Angemeldet über „Normaler Desktop“; sonst läuft immer das von Debian
    pub neu: bool,
    pub an: bool, pub stand: kwin::Stand, pub buch: kwin::Merkbuch, pub umfeld: String,
}
impl Kwin {
    fn lesen(pakete: &HashMap<String, String>) -> Option<Self> {
        if !pakete.contains_key(kwin::PAKET) { return None }
        let e = |n: &str| std::env::var(n).unwrap_or_default();
        let laeuft = e("SUISSETUX_KWIN").strip_prefix(kwin::ORT).and_then(|r| Fassung::aus(r.trim_start_matches('/'))).map_or(kwin::SYSTEM.into(), |f| f.name);
        Some(Self { da: kwinwahl::installiert(), system: pakete.get("kwin-wayland").map(|v| kern::version::kurz(v)).unwrap_or_default(), neu: laeuft != kwin::SYSTEM || e("DESKTOP_SESSION").ends_with("suissetux-neu"), laeuft,
            an: kwin::an(), stand: kwin::Stand::laden(), buch: kwinwahl::ablage().map(|a| kwin::Merkbuch::laden(&a)).unwrap_or_default(), umfeld: kwinwahl::umfeld() })
    }
    /// Was die nächste Anmeldung zuerst versucht
    pub fn naechste(&self) -> String { if !self.neu { return kwin::SYSTEM.into() } self.buch.reihenfolge(&self.da, &self.umfeld).first().map_or(kwin::SYSTEM.into(), |f| f.name.clone()) }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Quelle { pub name: String, pub ort: String, pub format: Format, pub geprueft: bool }

impl Daten {
    pub fn aus(mut k: Katalog, pakete: HashMap<String, String>, flatpaks: Vec<Eintrag>) -> Self {
        k.installiertes(&pakete, &flatpaks);
        k.suchtexte();
        let index = k.apps.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        let nach_paket = k.apps.iter().flat_map(|a| a.angebote.iter().map(|x| (x.paket.clone(), a.id.clone()))).collect();
        Self { katalog: k, index, nach_paket, pakete, flatpaks, ..Default::default() }.ordnen()
    }
    /// Einmal rechnen statt bei jedem Zeichnen
    pub fn ordnen(mut self) -> Self {
        let alle = || self.katalog.apps.iter().chain(&self.sonst);
        let mut da: Vec<&App> = alle().filter(|a| a.installiert().is_some()).collect();
        da.sort_by_cached_key(|a| kern::text::falten(&a.name));
        let da = da.into_iter().map(|a| a.id.clone()).collect();
        let sui = alle().filter(|a| a.von_suissetux()).map(|a| a.id.clone()).collect();
        let zahlen = Bereich::ALLE.iter().map(|b| (*b, self.katalog.apps.iter().filter(|a| a.bereiche.contains(b)).count())).collect();
        (self.da, self.sui, self.zahlen) = (da, sui, zahlen);
        self
    }
    /// `schnell`: nur die Ablage vom letzten Mal
    pub fn laden(schnell: bool) -> Self {
        let alt = katalog::ablage().and_then(|o| katalog::aus_ablage(&o));
        let k = if schnell { alt.unwrap_or_default() } else { katalog::laden(kuerzel(), alt) };
        let mut d = Self::aus(k, kern::apt::installiert(), flatpak::installiert());
        (d.appimages, d.lose) = crate::appbild::bestand(schnell);
        let bilder = || d.appimages.iter().map(crate::appbild::als_app).collect::<Vec<_>>();
        if schnell { d.sonst = bilder(); return d.ordnen() }
        d.sonst = katalog::uebrige(&d.katalog, &d.pakete, kuerzel());
        d.sonst.extend(d.appimages.iter().map(crate::appbild::als_app));
        d.sonst.extend(katalog::uebrige_flatpaks(&d.katalog, &d.flatpaks));
        d.geprueft = kern::apt::zuletzt_geprueft();
        d.liegengeblieben = kern::apt::unterbrochen();
        d.neustart = kern::neustart::offen();
        d.quellen = quellen();
        d.treiber = Treiber::lesen(&d.pakete);
        d.kwin = Kwin::lesen(&d.pakete);
        d.ordnen()
    }
    pub fn app(&self, id: &str) -> Option<&App> { self.index.get(id).map(|i| &self.katalog.apps[*i]).or_else(|| self.sonst.iter().find(|a| a.id == id)) }
    pub fn mit_paket(&self, p: &str) -> Option<&App> { self.nach_paket.get(p).and_then(|i| self.app(i)).or_else(|| self.sonst.iter().find(|a| a.angebote.iter().any(|x| x.paket == p))) }
}
fn quellen() -> Vec<Quelle> {
    let mut v: Vec<Quelle> = Vec::new(); let namen = kern::apt::listennamen();
    for l in kern::apt::listen("Packages") {
        let q = Quelle { name: kern::apt::anbieter(&l.herkunft, &kern::apt::rechner(&l.ort)), ort: kern::text::zeile(&kern::apt::rechner(&l.ort), 90), format: if l.herkunft == "SuisseTux" { Format::Sui } else { Format::Paket }, geprueft: l.vertraut && kern::apt::unterschrieben(&l.datei, namen.as_deref()) };
        if !v.contains(&q) { v.push(q) }
    }
    for (n, o, _) in flatpak::quellen() { v.push(Quelle { name: if n == "flathub" { "Flathub".into() } else { kern::text::zeile(&n, 60) }, ort: kern::text::zeile(&kern::apt::rechner(&o), 90), format: Format::Flatpak, geprueft: true }) }
    v.sort_by(|a, b| (a.format, &a.name).cmp(&(b.format, &b.name)));
    v
}

#[derive(Clone, Debug, PartialEq)]
pub enum Seite { Entdecken, Kategorien, Bereich(Bereich), Sui, Extras, Suche, App(String), Installiert, Updates, Quellen }
impl Seite {
    /// Steht nicht selbst in der Leiste links, sondern gehört zu der Seite, von der man kam
    pub fn unter(&self) -> bool { matches!(self, Seite::App(_) | Seite::Bereich(_) | Seite::Extras) }
}
/// Eine besuchte Stelle, so wie man sie verlassen hat. „Zurück“ stellt sie genau so wieder her.
#[derive(Clone, Debug, PartialEq)]
pub struct Stelle { pub seite: Seite, pub frage: String, pub filter: Option<Format>, pub grenze: usize, pub rollstand: f32 }
/// Zurück und vor mit den Seitentasten der Maus und mit der Tastatur, auch wenn gerade das Suchfeld die Tasten bekommt.
/// Die Rücktaste gilt nur ausserhalb eines Textfelds; wer sie gedrückt hält, soll nicht durch alle Seiten fallen.
pub fn wege(e: iced::Event, s: event::Status, _: window::Id) -> Option<Message> {
    use keyboard::{Key, key::Named};
    match e {
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => Some(Message::Zurueck),
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Forward)) => Some(Message::Vorwaerts),
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(k), modifiers: m, repeat: false, .. }) => match k {
            Named::ArrowLeft if m == keyboard::Modifiers::ALT => Some(Message::Zurueck),
            Named::ArrowRight if m == keyboard::Modifiers::ALT => Some(Message::Vorwaerts),
            Named::BrowserBack | Named::GoBack => Some(Message::Zurueck),
            Named::BrowserForward => Some(Message::Vorwaerts),
            Named::Backspace if m.is_empty() && s == event::Status::Ignored => Some(Message::Zurueck),
            _ => None,
        },
        _ => None,
    }
}

/// Ergebnis der Suche nach Updates
#[derive(Clone, Debug, Default)]
pub struct Neues { pub plan: Plan, pub grund: Option<Grund>, pub flatpaks: Vec<Eintrag>, /// Quellen von Flatpak ohne Antwort
    pub stumm: Vec<String>, pub nvidia: Option<String>, /// AppImages mit neuer Fassung am Original-Ort
    pub appimages: Vec<appimage::Eintrag>, pub nicht_erreicht: Vec<String>, pub firmware: Firmware, pub wann: Option<SystemTime>, /// Wie schnell dieser Computer lädt und einrichtet, für die Zeitangaben
    pub tempo: Tempo, pub umfeld: Umfeld }
/// Was in einem Zug aktualisiert wird
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Umfang { Alles, System, Firmware }
impl Neues {
    pub fn zahl(&self) -> usize { gruppen(self).len() + self.firmware.updates.len() }
    fn rest(&self, u: Umfang) -> Rest {
        let (sys, fw) = (u != Umfang::Firmware, u != Umfang::System); let mut r = Rest::default();
        if sys { r.flatpak = (self.flatpaks.len() + usize::from(self.nvidia.is_some()), self.flatpaks.iter().map(|f| f.groesse).sum::<u64>() + if self.nvidia.is_some() { 250_000_000 } else { 0 }); r.appimage = (self.appimages.len(), self.appimages.iter().filter_map(|e| e.neu.as_ref()).map(|n| n.groesse).sum()) }
        if fw { r.firmware = (self.firmware.updates.len(), self.firmware.updates.iter().map(|x| x.groesse).sum()) } r
    }
    /// Zeilen auf der Seite „Updates“, die dazugehören
    pub fn zahl_von(&self, u: Umfang) -> usize { (if u == Umfang::Firmware { 0 } else { gruppen(self).len() }) + if u == Umfang::System { 0 } else { self.firmware.updates.len() } }
    pub fn laden_von(&self, u: Umfang) -> u64 { let r = self.rest(u); r.flatpak.1 + r.appimage.1 + r.firmware.1 + if u == Umfang::Firmware { 0 } else { self.plan.laden + self.plan.reserve.iter().map(|p| p.groesse).sum::<u64>() } }
    /// Geschätzte Sekunden je Abschnitt
    pub fn teile(&self, u: Umfang) -> Teile { let leer = Plan::default(); let (plan, reserve) = if u == Umfang::Firmware { (&leer, &[][..]) } else { (&self.plan, &self.plan.reserve[..]) }; Teile::schaetzen(plan, reserve, &self.rest(u), &self.tempo, &self.umfeld) }
    /// Ohne Firmware
    pub fn leer(&self) -> bool { self.plan.neu.is_empty() && self.plan.hoch.is_empty() && self.flatpaks.is_empty() && self.nvidia.is_none() && self.appimages.is_empty() }
}

/// Eine Zeile auf der Seite „Updates“
#[derive(Clone, Debug, PartialEq)]
pub struct Zeile { pub art: Zeilenart, pub titel: String, pub alt: String, pub neu: String, pub groesse: u64, pub pakete: Vec<String>, pub zahl: usize }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zeilenart { Kernel, Grafik, SuisseTux, Mozilla(&'static str), App, Flatpak, AppImage, Teile, Laufzeiten }

/// `7.0.0-56-generic` → `7.0.0-56`
pub fn kernel_kurz(f: &str) -> String { f.trim_end_matches(|c: char| c.is_ascii_lowercase() || c == '-').to_string() }

/// Fasst zusammen, was zusammengehört: ein Kernel besteht aus vielen Paketen, ein Browser aus Programm und Sprache
pub fn gruppen(n: &Neues) -> Vec<Zeile> {
    let mut v: Vec<Zeile> = Vec::new();
    // Flatpak-Apps haben je eine eigene Zeile
    let flat = n.flatpaks.iter().filter(|f| !f.laufzeit).map(|f| Zeile { art: Zeilenart::Flatpak, titel: f.name.clone(), alt: String::new(), neu: f.version.clone(), groesse: f.groesse, pakete: vec![f.kennung.clone()], zahl: 1 });
    let mut dazu = |art: Zeilenart, titel: String, p: &Posten, haupt: bool| {
        let i = v.iter().position(|z| z.art == art && (!matches!(art, Zeilenart::App) || z.titel == titel)).unwrap_or_else(|| { v.push(Zeile { art, titel, alt: String::new(), neu: String::new(), groesse: 0, pakete: Vec::new(), zahl: 0 }); v.len() - 1 });
        let z = &mut v[i];
        z.groesse += p.groesse;
        z.zahl += 1;
        z.pakete.push(p.name.clone());
        if haupt || z.neu.is_empty() { (z.alt, z.neu) = kern::version::paar(&p.alt, &p.neu) }
        // Beim Kernel zählt die Nummer im Namen, sonst sähen zwei Fassungen gleich aus
        if haupt && z.art == Zeilenart::Kernel && let Some(f) = p.name.strip_prefix("linux-image-") { (z.alt, z.neu) = (String::new(), kernel_kurz(f)) }
    };
    for p in n.plan.hoch.iter().chain(&n.plan.neu) {
        let x = p.name.as_str();
        let app = p.herkunft == "\u{1}app";
        if x.starts_with("linux-") && !x.starts_with("linux-libc") && !x.starts_with("linux-firmware") && !x.contains("nvidia") { dazu(Zeilenart::Kernel, String::new(), p, x.starts_with("linux-image-") && x.as_bytes().get(12).is_some_and(u8::is_ascii_digit)) }
        else if x.contains("nvidia") && !["linux-firmware", "firmware-"].iter().any(|a| x.starts_with(a)) { dazu(Zeilenart::Grafik, String::new(), p, x.starts_with("nvidia-driver-")) }
        else if x.starts_with("suissetux-") { dazu(Zeilenart::SuisseTux, String::new(), p, x == "suissetux-desktop") }
        else if x == "firefox" || x.starts_with("firefox-l10n") { dazu(Zeilenart::Mozilla("firefox"), "Firefox".into(), p, x == "firefox") }
        else if x == "thunderbird" || x.starts_with("thunderbird-l10n") { dazu(Zeilenart::Mozilla("thunderbird"), "Thunderbird".into(), p, x == "thunderbird") }
        else if app { dazu(Zeilenart::App, x.into(), p, true) }
        else { dazu(Zeilenart::Teile, String::new(), p, false) }
    }
    for f in n.flatpaks.iter().filter(|f| f.laufzeit) { dazu(Zeilenart::Laufzeiten, String::new(), &Posten { name: f.kennung.clone(), neu: f.version.clone(), groesse: f.groesse, ..Default::default() }, false) }
    v.extend(flat);
    v.extend(n.appimages.iter().filter_map(|e| Some((e, e.neu.as_ref()?))).map(|(e, x)| Zeile { art: Zeilenart::AppImage, titel: e.name.clone(), alt: e.version.clone(), neu: x.version.clone(), groesse: x.groesse, pakete: vec![e.id.clone()], zahl: 1 }));
    if let Some(x) = &n.nvidia && !v.iter().any(|z| z.art == Zeilenart::Laufzeiten) { v.push(Zeile { art: Zeilenart::Laufzeiten, titel: String::new(), alt: String::new(), neu: String::new(), groesse: 0, pakete: vec![x.clone()], zahl: 1 }) }
    v.sort_by(|a, b| (&a.art, kern::text::falten(&a.titel)).cmp(&(&b.art, kern::text::falten(&b.titel))));
    v
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tun { Apt { art: Art, pakete: Vec<String>, bestaetigt: Vec<String> }, Flatpak { was: flat::Was, orte: Vec<Ort>, nvidia: Option<String> }, Datei { datei: Arc<Datei>, bestaetigt: Vec<String> }, Firmware(firmware::Update), AppImage(crate::appbild::Was) }
#[derive(Clone, Debug, PartialEq)]
pub struct Auftrag { pub tun: Tun, pub app: Option<String>, pub titel: String }
impl Auftrag {
    pub fn art(&self) -> Art {
        match &self.tun { Tun::Apt { art, .. } => *art, Tun::Datei { .. } => Art::Installieren, Tun::Firmware(_) => Art::Aktualisieren, Tun::AppImage(w) => match w { crate::appbild::Was::Einrichten { .. } => Art::Installieren, crate::appbild::Was::Entfernen(_) => Art::Entfernen, _ => Art::Aktualisieren }, Tun::Flatpak { was, .. } => match was { flat::Was::Installieren(_) => Art::Installieren, flat::Was::Entfernen(_) => Art::Entfernen, flat::Was::Aktualisieren(_) => Art::Aktualisieren } }
    }
}
#[derive(Debug)]
pub struct Laeuft { /// Jemand hat „Abbrechen“ gedrückt; spätere Meldungen ändern daran nichts
    pub abgebrochen: bool, pub auftrag: Auftrag, pub nummer: u64, pub schritt: Schritt, pub anteil: Option<f32>, pub paket: String, pub abbrechbar: bool }

#[derive(Clone, Debug)]
pub enum Dialog {
    /// Vor dem Auftrag zeigen, was geschieht
    Bestaetigen { auftrag: Auftrag, plan: Plan },
    Claude,
    /// Firmware einspielen? `akku`: gerade ohne Netzteil
    /// `alles`: zusammen mit System und Apps
    Firmware { updates: Vec<firmware::Update>, akku: bool, alles: bool },
    /// Eine heruntergeladene Datei wird gerade gelesen
    DateiLiest,
    /// Möchtest du das installieren? `plan`: nur bei `.deb`, `None` solange er berechnet wird
    Datei { datei: Arc<Datei>, plan: Option<Result<Plan, Grund>> },
    DateiFehler { fehler: Fehler, name: String },
    /// Ein AppImage einrichten?
    AppImage(Box<crate::appbild::Fund>),
    /// „Deinstallieren“ kam aus einem Menü des Desktops; gerade wird geprüft, was dazugehört
    WegSucht { name: String },
    /// Ein Symbol ohne Paket dahinter, zum Beispiel ein Spiel aus Steam
    Symbol { id: String, name: String, steam: Option<String> },
    Fehler { auftrag: Auftrag, grund: Grund, einzelheiten: String, offen: bool },
    /// Eine App ist gleich nach dem Öffnen mit einem Fehler zu Ende gegangen
    Beendet { id: String, name: String, einzelheiten: String, offen: bool },
    Neustart,
}
/// Was zu einem Starter gehört, der aus dem Menü des Desktops kam
#[derive(Clone, Debug, Default)]
pub struct Weg { pub id: String, pub name: String, pub bild: Option<Handle>, pub art: Option<entfernbar::Art>, pub benutzer: bool }
impl Weg {
    fn suchen(id: &str) -> Weg {
        let art = entfernbar::art(id);
        let datei = format!("{id}.desktop");
        let ort = match &art { Some(entfernbar::Art::Eigen(d)) => Some(d.clone()), Some(entfernbar::Art::AppImage(i)) => appimage::Buch::hier().map(|b| b.starter.join(format!("{i}.desktop"))), _ => kern::desktop::finden(id) };
        let e = ort.and_then(|p| kern::desktop::lesen(&p, kern::sprache::kuerzel()));
        let benutzer = !std::path::Path::new(entfernbar::FLATPAK).join(&datei).exists();
        Weg { id: id.into(), name: e.as_ref().map(|e| e.name.clone()).unwrap_or_default(), bild: e.and_then(|e| bild::aus_starter(&e, 128)), art, benutzer }
    }
}
/// Alle Symbole weg: Desktop, Autostart, Startmenü und Leiste
fn vergessen(s: &entfernbar::Spur) { let weg = s.aufraeumen(); if !weg.is_empty() { let mut a = vec!["--vergessen"]; a.extend(weg.iter().map(String::as_str)); umgebung::los("suissetux-schale", &a) } }
#[derive(Debug)]
pub struct Meldung { pub text: String, pub gut: bool, pub bis: Instant }

#[derive(Clone, Debug)]
pub enum Message {
    Gelesen(Arc<Daten>, bool),
    Zu(Seite), Zurueck, Vorwaerts, Suchen(String), SucheLeeren, Mehr,
    Symbole(Arc<bild::Satz>, bool), WegGefunden(Arc<Weg>), SymbolWeg, Foto(String, Option<Handle>), FotoGross(usize), FotoZu,
    Format(String, Format), Angaben(String, Option<Arc<flatpak::Fern>>), Herkunft(String, Option<(String, String)>),
    Installieren(String), Entfernen(String), Oeffnen(String), Adresse(String), Geoeffnet(String, umgebung::Start),
    Geplant(Auftrag, Result<Plan, Grund>), Bestaetigt, ClaudeJa, DialogZu, Einzelheiten, Nochmal,
    Apt(u64, bus::Lage), Flat(u64, flat::Lage), Abbrechen, /// Eine wartende App doch nicht
    NichtWarten(String),
    /// F5 oder Rechtsklick: Bestand und, auf der Seite „Updates“, auch die Quellen neu lesen
    Neu, Pruefen, Geprueft(Arc<Neues>), /// Jemand anders hat nach Updates gesehen: still nachgeführt, ohne «Prüft …»
    Nachgeprueft(Arc<Neues>), Umfang(Umfang), Aktualisieren(Vec<String>, String, bool), Ausklappen(&'static str),
    Firmware(firmware::Update), FirmwareJa, /// An Updates erinnern, bis sie eingespielt sind
    Erinnern(bool), TreiberAuto(bool), TreiberGing(Result<bool, Grund>), KwinAuto(bool), KwinGing(Result<bool, Grund>), /// Fassung ab der nächsten Anmeldung; ohne Namen immer die neuste
    KwinWahl(Option<String>),
    Neustart, NeustartJa, NeustartGing(Result<(), String>),
    DateiGelesen(Result<Arc<Datei>, (Fehler, String)>), DateiGeplant(Arc<Datei>, Result<Plan, Grund>), DateiBild(Arc<Datei>, Option<Handle>), DateiJa, DateiZeigen,
    Banner(usize), Filter(Option<Format>), AppImage(crate::appbild::Wunsch),
    Ruf(Ruf), FensterOffen, Groesse(window::Id, iced::Size), Schliessen(window::Id), Geschlossen(window::Id), Taste(keyboard::Event), Takt, /// Ein anderes Programm hat Pakete geändert
    VonAussen, /// Einen halb fertigen Vorgang zu Ende führen
    Fertigstellen, Weiterblaettern, Aussehen(Aussehen), Bild(Instant), Ueber, Nichts,
}

pub struct Laden {
    pub p: Farben,
    pub aussehen: Aussehen,
    pub fenster: Option<window::Id>,
    pub breite: f32,
    pub hoehe: f32,
    pub daten: Arc<Daten>,
    pub bereit: bool,
    pub seite: Seite,
    /// Besuchte Stellen, die letzte zuhinterst; `voraus`: von wo man mit „Zurück“ kam
    pub verlauf: Vec<Stelle>,
    pub voraus: Vec<Stelle>,
    /// Wie weit der Inhalt gerollt ist. Das Fenster schreibt es laufend hinein, ohne neu zu zeichnen (siehe `bewegung::seite`).
    pub rollstand: std::cell::Cell<f32>,
    /// Fragt die gezeigte App beim ersten Öffnen noch etwas? (siehe `auswahl::erststart`)
    pub erststart: Option<&'static auswahl::Erststart>,
    pub frage: String,
    /// Gefundene Apps bzw. Apps des Bereichs
    pub liste: Vec<String>,
    pub grenze: usize,
    pub filter: Option<Format>,
    pub symbole: HashMap<(String, u32), Option<Handle>>,
    pub fotos: HashMap<String, Option<Handle>>,
    geholt: HashSet<String>,
    pub foto_gross: Option<usize>,
    pub gewaehlt: HashMap<String, Format>,
    pub angaben: HashMap<String, Option<Arc<flatpak::Fern>>>,
    pub herkunft: HashMap<String, Option<(String, String)>>,
    pub laeuft: Option<Laeuft>,
    pub schlange: VecDeque<Auftrag>,
    zaehler: u64,
    /// Aufträge, deren Plan der Dienst noch rechnet. Läuft gerade etwas, warten sie hier, auch mehrere.
    pub plant: Vec<Auftrag>,
    /// Beim Prüflauf: was als Mitteilung hinausginge
    pub gemeldet: Vec<Mitteilung>,
    pub dialog: Option<Dialog>,
    pub meldung: Option<Meldung>,
    pub neues: Option<Arc<Neues>>,
    pub prueft: bool,
    /// Wie oft gerade gelesen wird
    pub liest: usize,
    /// Aufgeklappte Listen auf der Seite „Updates“
    pub offen: HashSet<&'static str>,
    /// Reihenfolge von „Beliebt“. Solange man sie sieht, kommt Neues nur hinten dazu.
    beliebt: Vec<String>,
    /// Bis dahin zählen Klicks auf „Installieren“ nicht, weil sich die Karten eben verschoben haben
    ruhe_bis: Instant,
    pub datei_bild: Option<Handle>,
    /// Eingetippte Projektseite eines AppImage; wird sie gerade geprüft?
    pub adresse: String, pub nennt: bool,
    /// Apps, deren Logo gerade geholt wird
    pub laedt: HashSet<String>,
    /// Starter der App, die gerade entfernt wird: Ihre Symbole gehen danach überall mit
    spur: Option<Arc<std::sync::Mutex<Option<entfernbar::Spur>>>>,
    verworfen: Vec<Auftrag>,
    /// Während der Suche nach Updates wurde etwas eingespielt; holte sie die Listen neu?
    ueberholt: bool, frisch: bool,
    /// Folgt auf einen Auftrag, den jemand zuerst bestätigen muss
    nachher: Vec<Auftrag>,
    /// Von einem grösseren Update ist schon etwas eingespielt; gemeldet wird es erst am Schluss
    teilweise: bool,
    /// Nur wegen einer Datei geöffnet: Nach „Abbrechen“ geht das Fenster wieder zu
    pub(crate) nur_datei: bool,
    /// Nach dem Einrichten der Datei diese App zeigen
    pub(crate) danach: Option<String>,
    pub banner: usize,
    banner_seit: Instant,
    seite_seit: Instant,
    dialog_seit: Instant,
    pub jetzt: Instant,
    beenden: bool,
    /// Ohne Zugriffe auf das System, für Tests
    pub trocken: bool,
}

/// Kleinstes Fenster: Bei grosser Schrift braucht es etwas mehr, damit nichts abgeschnitten wird
/// Bis 300 % (Textgrösse mal Grösse der Programme): Nie schmaler als 480 Punkte des Inhalts
fn mindestens(text: f32) -> iced::Size { iced::Size::new((640.0 * text.clamp(1.0, 1.5)).max(480.0 * text), (480.0 * text.clamp(1.0, 1.25)).max(250.0 * text)) }
async fn im_hintergrund<T: Send + 'static + Default>(f: impl FnOnce() -> T + Send + 'static) -> T { tokio::task::spawn_blocking(f).await.unwrap_or_default() }

/// Systempakete, Flatpak und Firmware gleichzeitig: Keines wartet auf das andere, und fällt eines aus, zeigen die übrigen trotzdem ihren Stand
pub(crate) async fn neues_suchen(auffrischen: bool) -> Neues {
    use iced::futures::StreamExt;
    let apt = async {
        let mut n = Neues::default();
        if auffrischen {
            let mut s = std::pin::pin!(bus::ausfuehren(Art::Auffrischen, Vec::new(), Vec::new()));
            while let Some(l) = s.next().await { if let bus::Lage::Fertig(e) = l { n.grund = e.grund; n.nicht_erreicht = e.quellen } }
        }
        match bus::planen(Art::Aktualisieren, Vec::new()).await { Ok(p) => n.plan = p, Err(g) => n.grund = Some(g) }
        n
    };
    let flat = im_hintergrund(move || {
        if auffrischen { flat::katalog(); }
        let da = flatpak::installiert();
        (flatpak::updates(&da), flatpak::nvidia_offen(&da))
    });
    let fest = im_hintergrund(move || { if auffrischen { firmware::auffrischen() } firmware::lesen() });
    let bilder = im_hintergrund(move || crate::appbild::updates(auffrischen));
    let (mut n, ((flatpaks, stumm), nvidia), firmware, appimages) = tokio::join!(apt, flat, fest, bilder);
    (n.tempo, n.umfeld) = im_hintergrund(|| (Tempo::lesen(), Umfeld::lesen())).await;
    n.appimages = appimages;
    (n.flatpaks, n.stumm, n.nvidia, n.firmware, n.wann) = (flatpaks, stumm, nvidia, firmware, Some(SystemTime::now()));
    n
}

impl Laden {
    pub fn leer(aussehen: Aussehen) -> Self {
        symbole::setzen(aussehen.symbole); let jetzt = Instant::now();
        Laden {
            p: stil::Farben::design(aussehen.dunkel, aussehen.design), aussehen, fenster: None, breite: 1180.0, hoehe: 800.0,
            daten: Default::default(), bereit: false, seite: Seite::Entdecken, verlauf: Vec::new(), voraus: Vec::new(), rollstand: Default::default(), erststart: None, frage: String::new(), liste: Vec::new(), grenze: SCHUB, filter: None,
            symbole: HashMap::new(), fotos: HashMap::new(), geholt: HashSet::new(), foto_gross: None, gewaehlt: HashMap::new(), angaben: HashMap::new(), herkunft: HashMap::new(),
            laeuft: None, schlange: VecDeque::new(), zaehler: 0, plant: Vec::new(), gemeldet: Vec::new(), dialog: None, meldung: None, neues: None, prueft: false, liest: 0, offen: HashSet::new(), banner: 0,
            beliebt: Vec::new(), ruhe_bis: jetzt, adresse: String::new(), nennt: false, datei_bild: None, laedt: HashSet::new(), spur: None, ueberholt: false, frisch: false, verworfen: Vec::new(), nachher: Vec::new(), teilweise: false, nur_datei: false, danach: None,
            banner_seit: jetzt, seite_seit: jetzt, dialog_seit: jetzt, jetzt, beenden: false, trocken: false,
        }
    }
    pub fn start(ruf: Ruf) -> (Self, Task<Message>) {
        let mut l = Self::leer(umgebung::aussehen());
        bild::mass(l.aussehen.text);
        l.nur_datei = matches!(ruf, Ruf::Datei(_) | Ruf::Entfernen(_));
        let auf = l.fenster_auf();
        let lesen = Task::perform(im_hintergrund(|| Daten::laden(true)), |d| Message::Gelesen(Arc::new(d), false)).chain(l.lesen());
        let erst = l.update(Message::Ruf(ruf));
        (l, Task::batch([auf, lesen, erst]))
    }
    pub(crate) fn lesen(&mut self) -> Task<Message> {
        if self.trocken { return Task::none() }
        self.liest += 1;
        Task::perform(im_hintergrund(|| Daten::laden(false)), |d| Message::Gelesen(Arc::new(d), true))
    }
    fn fenster_auf(&mut self) -> Task<Message> {
        if self.trocken { return Task::none() }
        if let Some(f) = self.fenster { return Task::batch([window::minimize(f, false), window::gain_focus(f), Task::perform(crate::vorne::vorne(), |()| Message::Nichts)]) }
        let (id, t) = window::open(window::Settings {
            // Die Grösse gilt in vergrösserten Punkten, die Mindestgrösse in gewöhnlichen
            size: { let t = self.aussehen.text; iced::Size::new(1320.0, 850.0) * (t.min(1.2) / t) }, min_size: Some(mindestens(self.aussehen.text)), exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific { application_id: "suisoftware".into(), override_redirect: false }, ..Default::default()
        });
        self.fenster = Some(id);
        t.map(|_| Message::FensterOffen)
    }
    pub fn titel(&self, _: window::Id) -> String { "Sui-Software".into() }
    pub fn thema(&self) -> Theme { stil::thema(self.p) }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![
            Subscription::run(bus::rufe).map(Message::Ruf), window::resize_events().map(|(i, g)| Message::Groesse(i, g)), window::close_requests().map(Message::Schliessen), window::close_events().map(Message::Geschlossen),
            keyboard::listen().map(Message::Taste), event::listen_with(wege), Subscription::run(umgebung::aenderungen).map(Message::Aussehen), Subscription::run(umgebung::von_aussen).map(|()| Message::VonAussen),
        ];
        // Ohne Anlass wacht das Fenster nicht auf
        if self.meldung.is_some() { v.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Takt)) }
        if self.aussehen.tempo > 0.0 && self.seite == Seite::Entdecken && self.dialog.is_none() && self.fenster.is_some() { v.push(iced::time::every(BANNER).map(|_| Message::Weiterblaettern)) }
        if self.bewegt() { v.push(window::frames().map(Message::Bild)) }
        Subscription::batch(v)
    }

    /// Geht gerade ein Dialog auf? Alle anderen Bewegungen zeichnen sich selbst (siehe `bewegung`).
    fn bewegt(&self) -> bool { self.dialog.is_some() && self.fenster.is_some() && self.dialog_seit.elapsed().as_secs_f32() < self.dauer(EINBLENDEN) }
    /// Dauer nach der Animationsstufe des Desktops
    pub fn dauer(&self, s: f32) -> f32 { s * self.aussehen.tempo }
    fn weich(&self, seit: Instant, dauer: f32) -> f32 {
        let dauer = self.dauer(dauer);
        if dauer <= 0.0 { return 1.0 }
        let x = (self.jetzt.saturating_duration_since(seit).as_secs_f32() / dauer).clamp(0.0, 1.0);
        1.0 - (1.0 - x).powi(3)
    }
    /// Wechselt mit jeder neuen Seite
    pub fn seite_seit(&self) -> Instant { self.seite_seit }
    pub fn seite_auf<'a>(&self, s: crate::ansicht::El<'a>) -> crate::ansicht::El<'a> { crate::bewegung::auftritt(s, self.seite_seit, self.dauer(0.2), 14.0, self.p.grund, 0.0) }
    pub fn banner_auf<'a>(&self, s: crate::ansicht::El<'a>, grund: u32) -> crate::ansicht::El<'a> { crate::bewegung::auftritt(s, self.banner_seit, self.dauer(0.4), 0.0, grund, 14.0) }
    pub fn dialog_da(&self) -> f32 { self.weich(self.dialog_seit, EINBLENDEN) }

    pub fn app(&self, id: &str) -> Option<&App> { self.daten.app(id) }
    /// Gewähltes oder bestes Format einer App
    pub fn angebot<'a>(&self, a: &'a App) -> Option<&'a Angebot> { self.gewaehlt.get(&a.id).and_then(|f| a.angebote.iter().find(|x| x.format == *f)).or_else(|| a.haupt()) }
    pub fn auftrag_zu(&self, id: &str) -> Option<&Laeuft> { self.laeuft.as_ref().filter(|l| l.auftrag.app.as_deref() == Some(id)) }
    pub fn wartet(&self, id: &str) -> bool { self.wartende().any(|a| a.app.as_deref() == Some(id)) }
    /// Alles, was noch nicht dran ist, in der Reihenfolge, in der es drankommt
    pub fn wartende(&self) -> impl Iterator<Item = &Auftrag> { self.schlange.iter().chain(&self.plant) }
    /// Der wievielte in der Reihe; `None`, solange nichts anderes läuft
    pub fn platz(&self, id: &str) -> Option<usize> { self.laeuft.as_ref()?; self.wartende().position(|a| a.app.as_deref() == Some(id)).map(|i| i + 1) }
    /// Die Empfehlung an dieser Stelle oder die nächste, die es im Katalog wirklich gibt
    pub fn empfehlung_ab(&self, i: usize) -> usize { let n = auswahl::EMPFEHLUNGEN.len(); (0..n).map(|k| (i + k) % n).find(|k| self.app(auswahl::EMPFEHLUNGEN[*k].id).is_some()).unwrap_or(i % n) }
    pub fn beliebt(&self) -> Vec<&App> { self.beliebt.iter().filter_map(|i| self.app(i)).collect() }
    /// `fest`: Was schon zu sehen ist, bleibt an seinem Platz
    fn beliebt_ordnen(&mut self, fest: bool) {
        let mut v = if fest { std::mem::take(&mut self.beliebt) } else { Vec::new() };
        v.retain(|i| self.app(i).is_some());
        for i in auswahl::BELIEBT { if self.app(i).is_some() && !v.iter().any(|x| x == i) { v.push((*i).to_string()) } }
        self.beliebt = v;
    }
    /// Was auf der jetzigen Seite anklickbar ist, in der gezeigten Reihenfolge
    fn karten(&self) -> Vec<String> {
        let id = |v: Vec<&App>| v.iter().map(|a| a.id.clone()).collect();
        match &self.seite {
            Seite::Entdecken => [id(self.beliebt()), id(self.sui()), id(self.extras())].concat(),
            Seite::Sui => id(self.sui()), Seite::Extras => id(self.extras()), Seite::Installiert => id(self.installierte()),
            Seite::Suche | Seite::Bereich(_) => self.liste.clone(),
            _ => Vec::new(),
        }
    }
    pub fn extras(&self) -> Vec<&App> { auswahl::EXTRAS.iter().filter_map(|i| self.app(i)).collect() }
    pub fn sui(&self) -> Vec<&App> { self.daten.sui.iter().filter_map(|i| self.app(i)).collect() }
    pub fn installierte(&self) -> Vec<&App> { self.daten.da.iter().filter_map(|i| self.app(i)).filter(|a| a.installiert().is_some_and(|x| self.filter.is_none_or(|f| f == x.format))).collect() }
    /// Breite der kleinen Logos in Bildpunkten; bei grosser Schrift braucht es mehr
    pub fn logo_px(&self) -> u32 { if self.aussehen.text > 1.15 { 176 } else { 96 } }
    /// Wartende Updates ohne die Paketnamen als Titel: aus dem Katalog kommen Name und Bild dazu
    pub fn zeilen(&self) -> Vec<Zeile> { self.neues.as_ref().map(|n| gruppen(n)).unwrap_or_default() }

    /// Bilder, die die jetzige Seite braucht
    fn bilder_holen(&mut self) -> Task<Message> {
        let mut v: Vec<(&App, u32)> = Vec::new();
        match &self.seite {
            Seite::Entdecken => v.extend(self.beliebt().into_iter().chain(self.sui()).chain(self.extras()).map(|a| (a, 96)).chain(auswahl::EMPFEHLUNGEN.iter().filter(|e| crate::zeichen::empfehlung_logo(e.id).is_some()).filter_map(|e| self.app(e.id)).map(|a| (a, 176)))),
            Seite::Sui => v.extend(self.sui().into_iter().map(|a| (a, 96))),
            Seite::Extras => v.extend(self.extras().into_iter().map(|a| (a, 96))),
            Seite::Installiert => v.extend(self.installierte().into_iter().take(self.grenze).map(|a| (a, 96))),
            Seite::Suche | Seite::Bereich(_) => v.extend(self.liste.iter().take(self.grenze).filter_map(|i| self.app(i)).map(|a| (a, 96))),
            Seite::App(i) => v.extend(self.app(i).map(|a| (a, 176))),
            Seite::Updates => v.extend(self.zeilen().iter().flat_map(|z| &z.pakete).chain(self.daten.flatpaks.iter().filter(|f| !f.laufzeit && self.offen.contains("flatpak")).map(|f| &f.kennung)).filter_map(|p| self.daten.mit_paket(p)).chain(["firefox", "thunderbird"].iter().filter_map(|i| self.app(i))).map(|a| (a, 96))),
            _ => {}
        }
        // Auch Fragen und der laufende Auftrag zeigen das Logo
        let frage = match &self.dialog { Some(Dialog::Bestaetigen { auftrag, .. } | Dialog::Fehler { auftrag, .. }) => auftrag.app.as_deref(), Some(Dialog::Claude) => Some(CLAUDE_ID), _ => None };
        v.extend(frage.into_iter().chain(self.laeuft.as_ref().and_then(|l| l.auftrag.app.as_deref())).chain(self.wartende().filter_map(|a| a.app.as_deref())).filter_map(|i| self.app(i)).map(|a| (a, 96)));
        let klein = self.logo_px();
        let mut fehlt: Vec<(Arc<App>, u32)> = Vec::new();
        for (a, px) in v { let px = px.max(klein); if !self.symbole.contains_key(&(a.id.clone(), px)) && !fehlt.iter().any(|(b, p)| b.id == a.id && *p == px) { fehlt.push((Arc::new(a.clone()), px)) } }
        // Vormerken, damit dasselbe Bild nur einmal gelesen wird
        for (a, px) in &fehlt { self.symbole.insert((a.id.clone(), *px), None); self.laedt.insert(a.id.clone()); }
        let mut t = Vec::new();
        if !fehlt.is_empty() { t.push(if self.trocken { let s = bild::symbole(fehlt); self.merken(&s); Task::none() } else { Task::perform(im_hintergrund(move || bild::symbole(fehlt)), |s| Message::Symbole(Arc::new(s), false)) }) }
        if !self.trocken && let Seite::App(i) = &self.seite && let Some(a) = self.app(i) {
            let fotos: Vec<String> = a.bilder.iter().take(6).map(|b| b.klein.clone()).chain(self.foto_gross.and_then(|n| a.bilder.get(n)).map(|b| b.gross.clone())).filter(|u| !self.geholt.contains(u)).collect();
            for u in fotos {
                self.geholt.insert(u.clone());
                t.push(Task::perform(im_hintergrund({ let u = u.clone(); move || bild::holen(&u, 1600) }), move |h| Message::Foto(u.clone(), h)));
            }
        }
        Task::batch(t)
    }
    fn merken(&mut self, s: &bild::Satz) { for (i, px, h) in s { self.laedt.remove(i); self.symbole.insert((i.clone(), *px), h.clone()); } }

    /// Angaben, die erst eine Abfrage liefert
    fn angaben_holen(&mut self) -> Task<Message> {
        if self.trocken { return Task::none() }
        let Seite::App(i) = &self.seite else { return Task::none() };
        let Some(x) = self.app(i).and_then(|a| self.angebot(a)).cloned() else { return Task::none() };
        if x.format == Format::Flatpak {
            if self.angaben.contains_key(&x.paket) { return Task::none() }
            self.angaben.insert(x.paket.clone(), None);
            let p = x.paket.clone();
            let ort = if x.benutzer { Ort::Benutzer } else { Ort::System };
            Task::perform(im_hintergrund(move || if x.quelle.is_empty() || x.quelle == "flathub" { flatpak::fern("flathub", &x.paket) } else { flatpak::lokal(&x.paket, ort) }), move |f| Message::Angaben(p.clone(), f.map(Arc::new)))
        } else {
            if x.paket == CLAUDE || self.herkunft.contains_key(&x.paket) { return Task::none() }
            self.herkunft.insert(x.paket.clone(), None);
            let p = x.paket.clone();
            Task::perform(im_hintergrund(move || kern::apt::quelle(&x.paket)), move |q| Message::Herkunft(p.clone(), q))
        }
    }
    fn liste_neu(&mut self) {
        let k = &self.daten.katalog;
        self.liste = match &self.seite {
            Seite::Suche => {
                let mut v: Vec<String> = k.suchen(&self.frage).into_iter().map(|a| a.id.clone()).collect();
                let f = kern::text::falten(self.frage.trim());
                v.extend(self.daten.sonst.iter().filter(|a| !f.is_empty() && kern::text::falten(&a.name).contains(&f)).map(|a| a.id.clone()));
                v
            }
            Seite::Bereich(b) => k.im_bereich(*b).into_iter().map(|a| a.id.clone()).collect(),
            _ => Vec::new(),
        };
    }
    fn rollen(&self, y: f32) -> Task<Message> { self.rollstand.set(y); operation::scroll_to(INHALT, iced::widget::scrollable::AbsoluteOffset { x: 0.0, y }) }
    fn hier(&self) -> Stelle { Stelle { seite: self.seite.clone(), frage: self.frage.clone(), filter: self.filter, grenze: self.grenze, rollstand: self.rollstand.get() } }
    /// Nur beim Wechsel nachsehen, nicht bei jedem Zeichnen
    fn erststart_neu(&mut self) {
        let i = match (&self.dialog, &self.seite) { (Some(Dialog::Beendet { id, .. }), _) | (_, Seite::App(id)) => id, _ => { self.erststart = None; return } };
        self.erststart = self.app(i).and_then(|a| self.angebot(a)).and_then(|x| auswahl::erststart(i, x.format).filter(|e| self.trocken || umgebung::fragt_noch(&x.paket, e.spur)));
    }
    /// Vor jedem Wechsel zu etwas Neuem: „Zurück“ führt danach hierher
    fn merken_stelle(&mut self) { let h = self.hier(); self.verlauf.push(h); if self.verlauf.len() > SCHRITTE { self.verlauf.remove(0); } self.voraus.clear() }
    fn hin(&mut self, z: Stelle) -> Task<Message> {
        (self.frage, self.filter) = (z.frage, z.filter);
        let _ = self.wechseln(z.seite);
        self.grenze = z.grenze;
        self.rollen(z.rollstand)
    }
    /// Auf der neuen Seite soll nicht noch das Suchfeld blinken
    fn ohne_eingabe(w: Task<Message>) -> Task<Message> { Task::batch([iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus()), w]) }
    /// Ein leeres Suchfeld beendet die Suche: dorthin, wo sie begann
    fn suche_zu(&mut self) -> Task<Message> {
        let w = match self.verlauf.pop() { Some(z) => self.hin(z), None => self.wechseln(Seite::Entdecken) };
        self.frage.clear();
        w
    }
    /// Zu welchem Punkt der Leiste die jetzige Seite gehört
    pub fn leistenpunkt(&self) -> &Seite { std::iter::once(&self.seite).chain(self.verlauf.iter().rev().map(|z| &z.seite)).find(|s| !s.unter()).unwrap_or(&Seite::Entdecken) }
    fn wechseln(&mut self, s: Seite) -> Task<Message> {
        // Inzwischen kann dieselbe App im neuen Katalog anders heissen
        let s = match s { Seite::App(i) if self.app(&i).is_none() => Seite::App(self.daten.katalog.finden(&i).or_else(|| self.daten.mit_paket(&i)).map(|a| a.id.clone()).unwrap_or(i)), s => s };
        if self.seite != s { self.seite_seit = Instant::now(); self.jetzt = self.seite_seit }
        self.seite = s;
        self.grenze = SCHUB;
        self.foto_gross = None;
        self.beliebt_ordnen(false);
        self.liste_neu();
        self.erststart_neu();
        self.rollen(0.0)
    }
    pub(crate) fn melden(&mut self, text: String, gut: bool) { self.meldung = Some(Meldung { text, gut, bis: Instant::now() + Duration::from_secs(if gut { 5 } else { 9 }) }) }
    /// Was auf die Antwort einer früheren Frage wartete, gehört nicht zu dieser
    pub(crate) fn dialog_auf(&mut self, d: Dialog) { self.nachher.clear(); self.dialog_seit = Instant::now(); self.jetzt = self.dialog_seit; self.dialog = Some(d) }

    fn planen(&mut self, art: Art, pakete: Vec<String>, app: Option<String>, titel: String) -> Task<Message> {
        let a = Auftrag { tun: Tun::Apt { art, pakete: pakete.clone(), bestaetigt: Vec::new() }, app, titel };
        if self.plant.contains(&a) { return Task::none() }
        self.verworfen.retain(|x| *x != a);
        self.plant.push(a.clone());
        if self.trocken { return Task::none() }
        Task::perform(bus::planen(art, pakete), move |r| Message::Geplant(a.clone(), r))
    }
    pub(crate) fn einreihen(&mut self, a: Auftrag) -> Task<Message> {
        if self.laeuft.as_ref().is_some_and(|l| l.auftrag == a) || self.schlange.contains(&a) { return Task::none() }
        self.meldung = None;
        self.schlange.push_back(a);
        self.weiter()
    }
    /// Immer nur ein Auftrag. Alles Weitere wartet sichtbar.
    fn weiter(&mut self) -> Task<Message> {
        if self.laeuft.is_some() { return Task::none() }
        let Some(a) = self.schlange.pop_front() else {
            if self.beenden && self.plant.is_empty() { return iced::exit() }
            return Task::none();
        };
        // Was wegkommt, jetzt merken: Danach weiss niemand mehr, welche Symbole dazu gehörten
        // Das liest viele Dateien, darum im Hintergrund; der Auftrag beginnt erst danach
        let was = a.tun.clone(); let platz = Arc::new(std::sync::Mutex::new(None)); self.spur = Some(platz.clone());
        let spur = move || { let s = match &was { Tun::AppImage(crate::appbild::Was::Entfernen(i)) => Some(entfernbar::Spur { starter: vec![i.clone()], ..Default::default() }), Tun::Flatpak { was: flat::Was::Entfernen(k), .. } => Some(entfernbar::Spur::flatpak(k)), Tun::Apt { bestaetigt, .. } | Tun::Datei { bestaetigt, .. } if !bestaetigt.is_empty() => Some(entfernbar::Spur::pakete(bestaetigt)), _ => None }; *platz.lock().unwrap_or_else(|e| e.into_inner()) = s };
        self.zaehler += 1;
        let n = self.zaehler;
        self.laeuft = Some(Laeuft { abgebrochen: false, auftrag: a.clone(), nummer: n, schritt: Schritt::Pruefen, anteil: None, paket: String::new(), abbrechbar: false });
        if self.trocken { return Task::none() }
        let los = match a.tun {
            Tun::Apt { art, pakete, bestaetigt } => Task::run(bus::ausfuehren(art, pakete, bestaetigt), move |l| Message::Apt(n, l)),
            Tun::Datei { datei, bestaetigt } => Task::run(bus::datei(datei.pfad.clone(), datei.abdruck.clone(), bestaetigt, datei.art != Dateiart::Deb), move |l| Message::Apt(n, l)),
            Tun::AppImage(w) => Task::run(crate::appbild::ausfuehren(w), move |l| Message::Flat(n, l)),
            Tun::Firmware(u) => Task::run(firm::einspielen(u.id), move |l| Message::Flat(n, l)),
            Tun::Flatpak { was, orte, nvidia } => {
                // Ohne Flathub zuerst die Quelle nachtragen lassen
                let braucht = matches!(was, flat::Was::Installieren(_));
                Task::future(async move {
                    use iced::futures::StreamExt;
                    if !braucht || im_hintergrund(|| flatpak::quellen().iter().any(|(q, _, o)| q == "flathub" && *o == Ort::System)).await { return None }
                    let mut s = std::pin::pin!(bus::ausfuehren(Art::Flathub, Vec::new(), Vec::new()));
                    let mut e = None;
                    while let Some(l) = s.next().await { if let bus::Lage::Fertig(x) = l { e = Some(x) } }
                    e.filter(|e| !e.gut)
                }).then(move |e| match e {
                    // Ohne Quelle geht es nicht: den wahren Grund nennen statt „nicht gefunden“
                    Some(e) => Task::done(Message::Apt(n, bus::Lage::Fertig(e))),
                    None => Task::run(flat::ausfuehren(was.clone(), orte.clone(), nvidia.clone()), move |l| Message::Flat(n, l)),
                })
            }
        };
        Task::perform(im_hintergrund(spur), |()| Message::Nichts).chain(los)
    }
    /// Auch auf dem Desktop sagen, wie es ausging. Ein Update des Systems besteht aus mehreren Aufträgen: Erst der letzte meldet den Erfolg.
    fn mitteilen(&mut self, a: &Auftrag, grund: Option<Grund>) -> Task<Message> {
        let gross = |x: &Auftrag| x.app.is_none() && (x.titel.is_empty() || matches!(x.tun, Tun::Firmware(_)));
        if !gross(a) { return self.mitteilung_raus(a, mitteilung::aus(a, grund)) }
        let offen = self.schlange.iter().any(gross); let gut = grund.is_none();
        if gut && offen { self.teilweise = true; return Task::none() }
        let ende = !offen || matches!(grund, Some(Grund::KeinRecht | Grund::Abgebrochen)); let schon = if ende { std::mem::take(&mut self.teilweise) } else { false };
        // Ein einzelnes Gerät nennt die Mitteilung beim Namen, sonst fasst sie alles zusammen
        let mut m = if gut && schon { mitteilung::aus(&Auftrag { tun: Tun::Apt { art: Art::Aktualisieren, pakete: Vec::new(), bestaetigt: Vec::new() }, app: None, titel: String::new() }, None) } else { mitteilung::aus(a, grund) };
        // Wartet die Firmware auf den Neustart, sagt es ihre eigene Meldung schon
        let firmware = matches!(&a.tun, Tun::Firmware(u) if gut && u.neustart);
        if self.trocken {
            let fehlt = firmware || !self.daten.neustart.is_empty(); if gut && fehlt { m.neustart_dazu(schon || !firmware) }
            self.gemeldet.push(m); if !gut && schon { let mut g = mitteilung::installiert(); if fehlt { g.neustart_dazu(true) } self.gemeldet.push(g) }
            return Task::none()
        }
        Task::perform(async move {
            let fehlt = firmware || !im_hintergrund(kern::neustart::offen).await.is_empty(); if gut && fehlt { m.neustart_dazu(schon || !firmware) }
            // Das Ende ging schief, der Anfang nicht: beides sagen
            let dazu = (!gut && schon).then(|| { let mut g = mitteilung::installiert(); if fehlt { g.neustart_dazu(true) } g });
            mitteilung::senden(m).await; if let Some(g) = dazu { mitteilung::senden(g).await }
        }, |()| Message::Nichts)
    }
    fn mitteilung_raus(&mut self, a: &Auftrag, mut m: Mitteilung) -> Task<Message> {
        let app = a.app.as_deref().or(match &a.tun { Tun::Datei { datei, .. } => Some(datei.kennung.as_str()), _ => None }).and_then(|i| self.app(i).or_else(|| self.daten.mit_paket(i))).cloned();
        // Aus einer Datei: das Bild, das eben im Fenster zu sehen war
        let notfalls = matches!(a.tun, Tun::Datei { .. } | Tun::AppImage(crate::appbild::Was::Einrichten { .. })).then(|| self.datei_bild.as_ref().and_then(bild::rgba)).flatten();
        if self.trocken { m.bild = app.and_then(|a| bild::symbol(&a, 96)).as_ref().and_then(bild::rgba); self.gemeldet.push(m); return Task::none() }
        Task::perform(async move { m.bild = im_hintergrund(move || app.and_then(|a| bild::symbol(&a, 96)).as_ref().and_then(bild::rgba).or(notfalls)).await; mitteilung::senden(m).await }, |()| Message::Nichts)
    }
    fn fertig(&mut self, e: Ergebnis) -> Task<Message> {
        let Some(l) = self.laeuft.take() else { return Task::none() };
        let a = l.auftrag;
        // Fürs Protokoll: Was über Flatpak läuft, schreibt sonst niemand auf
        if !e.gut && !self.trocken { eprintln!("{} {:?}: {:?}. {}", a.art().name(), a.titel, e.grund, e.einzelheiten) }
        let gemeldet = self.mitteilen(&a, if e.gut { None } else { Some(e.grund.unwrap_or(Grund::Fehlgeschlagen)) });
        // Erst die Mitteilung, dann weiter: Ohne Fenster wäre das Programm sonst schon beendet
        gemeldet.chain(self.danach_weiter(a, e))
    }
    fn danach_weiter(&mut self, a: Auftrag, e: Ergebnis) -> Task<Message> {
        let (nichts, alles) = (e.grund == Some(Grund::KeinRecht), a.app.is_none() && !matches!(a.tun, Tun::Firmware(_)));
        // Nur nach Erfolg gilt wieder das übliche Format; sonst bleibt die Wahl für den nächsten Versuch
        if e.gut && let Some(i) = &a.app { self.gewaehlt.remove(i); }
        if !e.gut { self.danach = None }
        if e.gut && matches!(&a.tun, Tun::Datei { datei, .. } if datei.art == Dateiart::Quelle) {
            self.melden(tf("{} wurde hinzugefügt", &a.titel), true);
        } else if e.gut && let Tun::Firmware(u) = &a.tun {
            self.melden(if u.neustart { t("Die Firmware liegt bereit und wird beim nächsten Neustart eingespielt").into() } else { tf("{} ist aktuell", &a.titel) }, true);
        } else if e.gut {
            let s = match (a.art(), a.titel.is_empty()) { (Art::Entfernen, _) => tf("{} wurde deinstalliert", &a.titel), (Art::Aktualisieren, true) | (Art::Reparieren, _) => t("Updates sind installiert").into(), (Art::Aktualisieren, _) => tf("{} ist aktuell", &a.titel), _ => tf("{} wurde installiert", &a.titel) };
            self.melden(s, true);
        } else {
            // Bei AppImages steht der genaue Grund in den Einzelheiten
            let offen = matches!(a.tun, Tun::AppImage(_));
            match e.grund.unwrap_or(Grund::Fehlgeschlagen) {
                // Flatpak kann gemeinsame Grundlagen oder einzelne Updates schon fertig haben
                Grund::Abgebrochen => self.melden(t(if matches!(&a.tun, Tun::Flatpak { .. }) || matches!(&a.tun, Tun::Datei { datei, .. } if datei.art != Dateiart::Deb) { "Abgebrochen." } else { "Abgebrochen. Es wurde nichts verändert." }).into(), false),
                Grund::KeinRecht => self.melden(t("Ohne Bestätigung mit dem Passwort geht es nicht. Es wurde nichts verändert.").into(), false),
                grund => self.dialog_auf(Dialog::Fehler { auftrag: a, grund, einzelheiten: if offen { kern::sprache::t_text(&e.einzelheiten) } else { e.einzelheiten }, offen }),
            }
        }
        // Ein Update des Systems besteht aus mehreren Aufträgen: Wer den ersten abbricht, meint alle
        if alles && matches!(e.grund, Some(Grund::KeinRecht | Grund::Abgebrochen)) { self.schlange.retain(|x| x.app.is_some()) }
        // Abgelehnt heisst unverändert: nichts neu lesen, die Auswahl bleibt
        if nichts { return self.weiter() }
        self.angaben.clear(); self.herkunft.clear();
        let spur = self.spur.take().filter(|_| e.gut).and_then(|s| s.lock().unwrap_or_else(|e| e.into_inner()).take());
        let mut t = vec![self.weiter(), self.lesen()];
        if let Some(s) = spur { t.push(Task::perform(im_hintergrund(move || vergessen(&s)), |()| Message::Nichts)) }
        // Läuft gerade eine Suche, kennt sie den neuen Stand noch nicht: Ihr Ergebnis gilt nicht mehr
        self.ueberholt = self.prueft;
        if self.laeuft.is_none() { t.push(self.pruefen(false)) }
        // Bilder installierter Apps können neu dazugekommen sein
        self.symbole.retain(|_, h| h.is_some());
        Task::batch(t)
    }
    fn pruefen(&mut self, auffrischen: bool) -> Task<Message> {
        if self.prueft { return Task::none() }
        self.prueft = true; self.frisch = auffrischen;
        if self.trocken { return Task::none() }
        Task::perform(neues_suchen(auffrischen), |n| Message::Geprueft(Arc::new(n)))
    }
    /// Alle Aufträge für einen Umfang, in dieser Reihenfolge: System, Flatpak, AppImages und zuletzt die Firmware
    fn aufgaben(n: &Neues, u: Umfang) -> Vec<Auftrag> {
        let a = |tun| Auftrag { tun, app: None, titel: String::new() }; let mut v = Vec::new();
        if u != Umfang::Firmware {
            if !(n.plan.neu.is_empty() && n.plan.hoch.is_empty()) { v.push(a(Tun::Apt { art: Art::Aktualisieren, pakete: Vec::new(), bestaetigt: Vec::new() })) }
            if !n.flatpaks.is_empty() || n.nvidia.is_some() { let mut orte: Vec<Ort> = Vec::new(); for f in &n.flatpaks { if !orte.contains(&f.ort) { orte.push(f.ort) } } v.push(a(Tun::Flatpak { was: flat::Was::Aktualisieren(Vec::new()), orte, nvidia: n.nvidia.clone() })) }
            if !n.appimages.is_empty() { v.push(a(Tun::AppImage(crate::appbild::Was::Aktualisieren(Vec::new())))) }
        }
        if u != Umfang::System { v.extend(n.firmware.updates.iter().map(|x| Auftrag { tun: Tun::Firmware(x.clone()), app: None, titel: crate::aktuell::firmware_name(&x.name) })) }
        v
    }
    /// `gefragt`: Was zur Firmware zu wissen ist, stand schon da
    fn aktualisieren(&mut self, u: Umfang, gefragt: bool) -> Task<Message> {
        let Some(n) = self.neues.clone() else { return Task::none() };
        if u != Umfang::System && !gefragt && !n.firmware.updates.is_empty() { return self.firmware_fragen(n.firmware.updates.clone(), u == Umfang::Alles && !n.leer()) }
        let mut v = Self::aufgaben(&n, u); self.teilweise = false;
        // Fällt dabei etwas weg, zuerst zeigen. Der Rest wartet auf das Ja.
        if !n.plan.weg.is_empty() && matches!(v.first().map(|a| &a.tun), Some(Tun::Apt { .. })) { let erster = v.remove(0); self.dialog_auf(Dialog::Bestaetigen { auftrag: erster, plan: n.plan.clone() }); self.nachher = v; return Task::none() }
        Task::batch(v.into_iter().map(|a| self.einreihen(a)).collect::<Vec<_>>())
    }
    fn firmware_fragen(&mut self, updates: Vec<firmware::Update>, alles: bool) -> Task<Message> { if self.laeuft.is_none() { let akku = !self.trocken && treiber::akku(); self.dialog_auf(Dialog::Firmware { updates, akku, alles }) } Task::none() }
    fn flat_auftrag(&self, a: &App, x: &Angebot, was: flat::Was) -> Auftrag { Auftrag { tun: Tun::Flatpak { was, orte: vec![if x.benutzer { Ort::Benutzer } else { Ort::System }], nvidia: None }, app: Some(a.id.clone()), titel: a.name.clone() } }

    pub fn update(&mut self, m: Message) -> Task<Message> {
        self.jetzt = Instant::now();
        let t = self.verarbeiten(m);
        // Erst nach der Änderung: Was sieht man jetzt?
        let b = self.bilder_holen();
        let c = self.angaben_holen();
        Task::batch([t, b, c])
    }
    pub(crate) fn verarbeiten(&mut self, m: Message) -> Task<Message> {
        match m {
            Message::Gelesen(d, ganz) => {
                if ganz { self.liest = self.liest.saturating_sub(1) }
                if d.katalog.apps.is_empty() && !ganz { return Task::none() }
                let erst = ganz && !self.bereit;
                let vorher = self.karten();
                self.daten = d;
                self.bereit |= ganz;
                if let Some(n) = self.neues.take() { self.neues = Some(Arc::new(self.kennzeichnen(&n))) }
                self.beliebt_ordnen(self.seite == Seite::Entdecken);
                if let Seite::App(i) = &self.seite && self.app(i).is_none() && let Some(j) = self.daten.katalog.finden(i).or_else(|| self.daten.mit_paket(i)).map(|a| a.id.clone()) { self.seite = Seite::App(j) }
                self.liste_neu();
                if !vorher.is_empty() && !self.karten().starts_with(&vorher) { self.ruhe_bis = self.jetzt + Duration::from_millis(700) }
                if ganz && self.laeuft.is_none() && let Some(k) = self.danach.take().map(|k| self.daten.appimages.iter().find(|e| e.sha256 == k).map(|e| e.id.clone()).unwrap_or(k)) && let Some(i) = self.daten.mit_paket(&k).filter(|a| a.installiert().is_some()).map(|a| a.id.clone()) { let w = self.verarbeiten(Message::Zu(Seite::App(i))); if !erst { return w } }
                if erst {
                    // Einmal täglich von selbst nachsehen; dafür braucht es kein Passwort
                    let alt = self.daten.geprueft.and_then(|z| z.elapsed().ok()).is_none_or(|d| d > Duration::from_secs(20 * 3600)) || !self.daten.katalog.apps.iter().any(|a| a.angebote.iter().any(|x| x.format == Format::Flatpak));
                    return self.pruefen(alt);
                }
                Task::none()
            }
            Message::Zu(s) => {
                if self.seite == s { return Task::none() }
                self.merken_stelle();
                if !s.unter() && s != Seite::Suche { self.frage.clear() }
                Self::ohne_eingabe(self.wechseln(s))
            }
            // Hinter einer offenen Frage bewegt sich nichts
            Message::Zurueck | Message::Vorwaerts if self.dialog.is_some() => Task::none(),
            Message::Zurueck => {
                if self.foto_gross.take().is_some() { return Task::none() }
                let Some(z) = self.verlauf.pop() else { return Task::none() };
                let h = self.hier();
                self.voraus.push(h);
                Self::ohne_eingabe(self.hin(z))
            }
            Message::Vorwaerts => {
                let Some(z) = self.voraus.pop() else { return Task::none() };
                let h = self.hier();
                self.verlauf.push(h);
                Self::ohne_eingabe(self.hin(z))
            }
            Message::Suchen(f) => {
                let neu: String = f.chars().take(100).collect();
                let (sucht, leer) = (self.seite == Seite::Suche, neu.trim().is_empty());
                // Die ganze Suche ist ein Schritt, nicht jeder Buchstabe
                if !sucht && !leer { self.merken_stelle() }
                self.frage = neu;
                match (sucht, leer) { (true, true) => self.suche_zu(), (true, false) => { self.liste_neu(); self.grenze = SCHUB; self.rollen(0.0) } (false, true) => Task::none(), (false, false) => self.wechseln(Seite::Suche) }
            }
            Message::SucheLeeren => { if self.seite == Seite::Suche { return self.suche_zu() } self.frage.clear(); Task::none() }
            Message::Mehr => { self.grenze += SCHUB; Task::none() }
            Message::Symbole(s, netz) => {
                self.merken(&s);
                if netz { return Task::none() }
                // Kein Logo auf dem Rechner: Flathub hat es vielleicht
                let mut t = Vec::new();
                for (i, px, _) in s.iter().filter(|x| x.2.is_none()) {
                    let Some(k) = self.app(i).and_then(|a| a.angebote.iter().find(|x| x.format == Format::Flatpak)).map(|x| x.paket.clone()) else { continue };
                    let (i, px) = (i.clone(), *px);
                    self.laedt.insert(i.clone());
                    t.push(Task::perform(im_hintergrund(move || vec![(i, px, bild::flathub(&k))]), |s| Message::Symbole(Arc::new(s), true)));
                }
                Task::batch(t)
            }
            Message::WegGefunden(w) => {
                let Some(Dialog::WegSucht { name }) = &mut self.dialog else { return Task::none() };
                if !w.name.is_empty() { *name = w.name.clone() }
                let titel = name.clone();
                self.datei_bild = w.bild.clone();
                match &w.art {
                    Some(entfernbar::Art::Paket(p)) => { let app = self.daten.mit_paket(p).map(|a| a.id.clone()).unwrap_or_else(|| w.id.clone()); self.planen(Art::Entfernen, vec![p.clone()], Some(app), titel) }
                    Some(entfernbar::Art::Flatpak(k)) => {
                        let app = self.daten.mit_paket(k).map(|a| a.id.clone()).unwrap_or_else(|| w.id.clone());
                        let orte = vec![if w.benutzer { Ort::Benutzer } else { Ort::System }];
                        self.dialog_auf(Dialog::Bestaetigen { auftrag: Auftrag { tun: Tun::Flatpak { was: flat::Was::Entfernen(k.clone()), orte, nvidia: None }, app: Some(app), titel }, plan: Plan::default() });
                        Task::none()
                    }
                    Some(entfernbar::Art::AppImage(i)) => { let auftrag = self.bild_auftrag(i, crate::appbild::Was::Entfernen(i.clone())); self.dialog_auf(Dialog::Bestaetigen { auftrag: Auftrag { titel, ..auftrag }, plan: Plan::default() }); Task::none() }
                    Some(entfernbar::Art::Eigen(d)) => { self.dialog_auf(Dialog::Symbol { id: w.id.clone(), name: titel, steam: entfernbar::steam(d) }); Task::none() }
                    None => { let auftrag = Auftrag { tun: Tun::Apt { art: Art::Entfernen, pakete: Vec::new(), bestaetigt: Vec::new() }, app: Some(w.id.clone()), titel }; self.dialog_auf(Dialog::Fehler { auftrag, grund: Grund::Geschuetzt, einzelheiten: String::new(), offen: false }); Task::none() }
                }
            }
            Message::SymbolWeg => {
                let Some(Dialog::Symbol { id, name, steam }) = self.dialog.take() else { return Task::none() };
                self.nur_datei = false;
                self.melden(tf("Das Symbol von {} ist weg", &name), true);
                if self.trocken { return Task::none() }
                Task::perform(im_hintergrund(move || { vergessen(&entfernbar::Spur { starter: vec![id], ..Default::default() }); if let Some(n) = steam { umgebung::los("steam", &[&format!("steam://uninstall/{n}")]) } }), |()| Message::Nichts)
            }
            Message::Foto(u, h) => { if self.fotos.len() > 40 { self.fotos.clear(); self.geholt.clear() } self.fotos.insert(u, h); Task::none() }
            Message::FotoGross(i) => { self.foto_gross = Some(i); self.dialog_seit = self.jetzt; Task::none() }
            Message::FotoZu => { self.foto_gross = None; Task::none() }
            Message::Format(i, f) => { self.gewaehlt.insert(i, f); Task::none() }
            Message::Angaben(p, f) => { self.angaben.insert(p, f); Task::none() }
            Message::Herkunft(p, q) => { self.herkunft.insert(p, q); Task::none() }
            Message::Installieren(_) | Message::Entfernen(_) if self.jetzt < self.ruhe_bis => Task::none(),
            Message::Installieren(i) => {
                let Some(a) = self.app(&i).cloned() else { return Task::none() };
                let Some(x) = self.angebot(&a).cloned() else { return Task::none() };
                if x.paket == CLAUDE { self.dialog_auf(Dialog::Claude); return Task::none() }
                if x.format == Format::Flatpak { let k = self.flat_auftrag(&a, &x, flat::Was::Installieren(x.paket.clone())); return self.einreihen(k) }
                let mut p = vec![x.paket.clone()];
                p.extend(auswahl::dazu(&x.paket, &locale()));
                self.planen(Art::Installieren, p, Some(a.id), a.name)
            }
            Message::ClaudeJa => { self.dialog = None; self.einreihen(Auftrag { tun: Tun::Apt { art: Art::Claude, pakete: Vec::new(), bestaetigt: Vec::new() }, app: Some(CLAUDE_ID.into()), titel: "Claude".into() }) }
            Message::Firmware(update) => self.firmware_fragen(vec![update], false),
            Message::FirmwareJa => {
                let Some(Dialog::Firmware { updates, akku: false, alles }) = self.dialog.take() else { return Task::none() };
                if alles { return self.aktualisieren(Umfang::Alles, true) }
                self.teilweise = false; let v: Vec<Auftrag> = updates.into_iter().map(|u| Auftrag { titel: crate::aktuell::firmware_name(&u.name), tun: Tun::Firmware(u), app: None }).collect();
                Task::batch(v.into_iter().map(|a| self.einreihen(a)).collect::<Vec<_>>())
            }
            Message::Erinnern(an) => { self.aussehen.erinnern = an; if !self.trocken && let Err(e) = umgebung::erinnern(an) { eprintln!("desktop.toml: {e}"); self.aussehen.erinnern = !an; self.melden(t("Das hat nicht geklappt").into(), false) } Task::none() }
            Message::TreiberAuto(an) => {
                // Gleich umlegen; lehnt jemand die Passwortfrage ab, geht der Schalter zurück
                self.treiber_an(an);
                if self.trocken { return Task::none() }
                Task::perform(bus::treiber_automatik(an), Message::TreiberGing)
            }
            Message::TreiberGing(r) => {
                match r { Ok(an) => self.treiber_an(an), Err(g) => { self.treiber_an(treiber::an()); self.melden(t(crate::ansicht::fehler_text(g).1).into(), false) } }
                Task::none()
            }
            Message::KwinAuto(an) => {
                self.kwin(|k| k.an = an);
                if self.trocken { return Task::none() }
                Task::perform(bus::kwin_automatik(an), Message::KwinGing)
            }
            Message::KwinGing(r) => {
                match r { Ok(an) => self.kwin(|k| k.an = an), Err(g) => { self.kwin(|k| k.an = kwin::an()); self.melden(t(crate::ansicht::fehler_text(g).1).into(), false) } }
                Task::none()
            }
            Message::KwinWahl(w) => {
                let waehlen = |b: &mut kwin::Merkbuch| b.waehlen(w.as_deref());
                if !self.trocken && let Err(e) = kwinwahl::ablage().ok_or_else(|| std::io::Error::other("HOME fehlt")).and_then(|a| kwin::Merkbuch::aendern(&a, waehlen)) { eprintln!("kwin.json: {e}"); self.melden(t("Das hat nicht geklappt").into(), false); return Task::none() }
                self.kwin(|k| k.buch.waehlen(w.as_deref()));
                self.melden(t("Gilt ab der nächsten Anmeldung").into(), true);
                Task::none()
            }
            Message::Entfernen(i) => {
                let Some(a) = self.app(&i).cloned() else { return Task::none() };
                let Some(x) = self.angebot(&a).filter(|x| x.installiert.is_some()).or_else(|| a.installiert()).cloned() else { return Task::none() };
                if x.format == Format::Flatpak { let k = self.flat_auftrag(&a, &x, flat::Was::Entfernen(x.paket.clone())); self.dialog_auf(Dialog::Bestaetigen { auftrag: k, plan: Plan::default() }); return Task::none() }
                if x.format == Format::AppImage { let k = self.bild_auftrag(&a.id, crate::appbild::Was::Entfernen(x.paket.clone())); self.dialog_auf(Dialog::Bestaetigen { auftrag: k, plan: Plan::default() }); return Task::none() }
                self.planen(Art::Entfernen, vec![x.paket], Some(a.id), a.name)
            }
            Message::Geplant(mut a, r) => {
                self.plant.retain(|x| *x != a);
                if let Some(i) = self.verworfen.iter().position(|x| *x == a) { self.verworfen.remove(i); return self.weiter() }
                match r {
                    Err(grund) => { let m = self.mitteilen(&a, Some(grund)); self.dialog_auf(Dialog::Fehler { auftrag: a, grund, einzelheiten: String::new(), offen: false }); m.chain(self.weiter()) }
                    Ok(p) if !p.geschuetzt.is_empty() => { let e = p.geschuetzt.join(", "); let m = self.mitteilen(&a, Some(Grund::Geschuetzt)); self.dialog_auf(Dialog::Fehler { auftrag: a, grund: Grund::Geschuetzt, einzelheiten: e, offen: true }); m.chain(self.weiter()) }
                    Ok(p) if p.weg.is_empty() && a.art() != Art::Entfernen => self.einreihen(a),
                    Ok(p) => {
                        if let Tun::Apt { bestaetigt, .. } = &mut a.tun { *bestaetigt = p.weg.iter().map(|x| x.name.clone()).collect() }
                        // Ohne Fenster kann niemand zustimmen: Es kommt für diese Frage zurück
                        let auf = if self.beenden { self.beenden = false; self.fenster_auf() } else { Task::none() };
                        self.dialog_auf(Dialog::Bestaetigen { auftrag: a, plan: p });
                        auf
                    }
                }
            }
            Message::Bestaetigt => {
                self.nur_datei = false;
                let Some(Dialog::Bestaetigen { mut auftrag, plan }) = self.dialog.take() else { return Task::none() };
                if let Tun::Apt { bestaetigt, .. } = &mut auftrag.tun { *bestaetigt = plan.weg.iter().map(|x| x.name.clone()).collect() }
                let mut v = vec![auftrag]; v.append(&mut self.nachher);
                Task::batch(v.into_iter().map(|a| self.einreihen(a)).collect::<Vec<_>>())
            }
            Message::DialogZu => {
                let zu = self.dialog.take(); self.nachher.clear();
                if matches!(zu, Some(Dialog::WegSucht { .. })) && let Some(i) = self.plant.iter().rposition(|a| a.art() == Art::Entfernen) { let a = self.plant.remove(i); self.verworfen.push(a) }
                if zu.is_some() && self.nur_datei && self.laeuft.is_none() && self.schlange.is_empty() && self.plant.is_empty() && let Some(f) = self.fenster { return self.verarbeiten(Message::Schliessen(f)) }
                Task::none()
            }
            Message::DateiGelesen(r) => {
                // Schon geschlossen: nicht nachträglich wieder aufgehen
                if !matches!(self.dialog, Some(Dialog::DateiLiest)) { return Task::none() }
                match r {
                    Err((fehler, name)) => { self.dialog_auf(Dialog::DateiFehler { fehler, name }); Task::none() }
                    Ok(d) => {
                        self.datei_bild = d.bild.as_deref().and_then(bild::aus_datei).or_else(|| self.daten.mit_paket(&d.kennung).and_then(|a| bild::symbol(a, 128)));
                        self.dialog_auf(Dialog::Datei { datei: d.clone(), plan: None });
                        if self.trocken { return Task::none() }
                        if d.art == Dateiart::Deb && !d.aelter { let p = d.clone(); return Task::perform(async move { let d = p.clone(); (p, tokio::task::spawn_blocking(move || kern::datei::deb_plan(&d.pfad)).await.unwrap_or(Err(Grund::Fehlgeschlagen))) }, |(d, r)| Message::DateiGeplant(d, r)) }
                        let bild = if d.art == Dateiart::Verweis && d.flathub && self.datei_bild.is_none() { let (k, x) = (d.kennung.clone(), d.clone()); Task::perform(im_hintergrund(move || bild::flathub(&k)), move |b| Message::DateiBild(x.clone(), b)) } else { Task::none() };
                        if d.art == Dateiart::Verweis && d.flathub && !self.angaben.contains_key(&d.kennung) {
                            let (k, p) = (d.kennung.clone(), d.kennung.clone());
                            let fern = Task::perform(im_hintergrund(move || flatpak::fern("flathub", &k)), move |f| Message::Angaben(p.clone(), f.map(Arc::new)));
                            return Task::batch([bild, fern]);
                        }
                        bild
                    }
                }
            }
            Message::DateiGeplant(d, r) => { if let Some(Dialog::Datei { datei, plan }) = &mut self.dialog && Arc::ptr_eq(datei, &d) { *plan = Some(r) } Task::none() }
            Message::DateiBild(d, b) => { if b.is_some() && matches!(&self.dialog, Some(Dialog::Datei { datei, .. }) if Arc::ptr_eq(datei, &d)) { self.datei_bild = b } Task::none() }
            Message::DateiZeigen => {
                let Some(Dialog::Datei { datei: d, .. }) = self.dialog.take() else { return Task::none() };
                self.nur_datei = false;
                let i = self.daten.mit_paket(&d.kennung).map(|a| a.id.clone()).unwrap_or_else(|| d.kennung.clone());
                self.verarbeiten(Message::Zu(if d.art == Dateiart::Quelle { Seite::Quellen } else { Seite::App(i) }))
            }
            Message::DateiJa => {
                let Some(Dialog::Datei { datei: d, plan }) = self.dialog.take() else { return Task::none() };
                self.nur_datei = false;
                let app = self.daten.mit_paket(&d.kennung).map(|a| a.id.clone());
                let titel = self.datei_name(&d);
                let was = |w| Tun::Flatpak { was: w, orte: vec![Ort::System], nvidia: None };
                let tun = match (d.art, plan) {
                    (Dateiart::Deb, Some(Ok(p))) if p.geschuetzt.is_empty() => Tun::Datei { datei: d.clone(), bestaetigt: p.weg.iter().map(|x| x.name.clone()).collect() },
                    (Dateiart::Deb, _) => return Task::none(),
                    (Dateiart::Verweis, _) if d.flathub => was(flat::Was::Installieren(d.kennung.clone())),
                    _ => Tun::Datei { datei: d.clone(), bestaetigt: Vec::new() },
                };
                self.danach = (d.art != Dateiart::Quelle).then(|| d.kennung.clone());
                let zu = match &app { Some(i) => self.verarbeiten(Message::Zu(Seite::App(i.clone()))), None if d.art == Dateiart::Quelle => self.verarbeiten(Message::Zu(Seite::Quellen)), None => Task::none() };
                Task::batch([zu, self.einreihen(Auftrag { tun, app: Some(app.unwrap_or_else(|| d.kennung.clone())), titel })])
            }
            Message::Einzelheiten => { if let Some(Dialog::Fehler { offen, .. } | Dialog::Beendet { offen, .. }) = &mut self.dialog { *offen = !*offen } Task::none() }
            Message::Nochmal => {
                let a = match self.dialog.take() { Some(Dialog::Fehler { auftrag, .. }) => auftrag, Some(Dialog::Beendet { id, .. }) => return self.verarbeiten(Message::Oeffnen(id)), _ => return Task::none() };
                match &a.tun {
                    // Die Datei kann sich geändert haben: von vorne lesen und zeigen
                    Tun::Datei { datei, .. } => { let p = datei.pfad.to_string_lossy().into_owned(); self.datei_lesen(p) }
                    Tun::Apt { art: Art::Installieren | Art::Entfernen | Art::Aktualisieren, pakete, .. } if !pakete.is_empty() => { let (art, p) = (a.art(), pakete.clone()); self.planen(art, p, a.app, a.titel) }
                    Tun::Apt { art: Art::Aktualisieren, .. } => self.planen(Art::Aktualisieren, Vec::new(), a.app, a.titel),
                    _ => self.einreihen(a),
                }
            }
            Message::Apt(n, l) => {
                if self.laeuft.as_ref().is_none_or(|x| x.nummer != n) { return Task::none() }
                match l {
                    bus::Lage::Fertig(e) => self.fertig(e),
                    bus::Lage::Stand(s) => { if let Some(x) = &mut self.laeuft { x.schritt = s.schritt; x.anteil = s.anteil; x.paket = s.paket; x.abbrechbar = s.abbrechbar } Task::none() }
                }
            }
            Message::Flat(n, l) => {
                if self.laeuft.as_ref().is_none_or(|x| x.nummer != n) { return Task::none() }
                match l {
                    flat::Lage::Anteil(a) => { if let Some(x) = self.laeuft.as_mut().filter(|x| !x.abgebrochen) { x.schritt = Schritt::Laden; x.abbrechbar = x.auftrag.art() != Art::Entfernen && !matches!(x.auftrag.tun, Tun::Firmware(_)); x.anteil = a } Task::none() }
                    flat::Lage::Fertig(r) => {
                        let ab = self.beendet_vom_nutzer();
                        let fest = self.laeuft.as_ref().is_some_and(|l| matches!(l.auftrag.tun, Tun::Firmware(_)));
                        let bild = self.laeuft.as_ref().is_some_and(|l| matches!(l.auftrag.tun, Tun::AppImage(_)));
                        self.fertig(match r { Ok(()) => Ergebnis { gut: true, grund: None, einzelheiten: String::new(), quellen: Vec::new() }, Err(e) => Ergebnis { gut: false, grund: Some(if ab { Grund::Abgebrochen } else if bild { crate::appbild::grund(&e) } else if fest { firmware::grund(&e) } else { flatpak::grund(&e) }), einzelheiten: e, quellen: Vec::new() } })
                    }
                }
            }
            Message::NichtWarten(id) => {
                let hier = |a: &Auftrag| a.app.as_deref() == Some(id.as_str());
                let (weg, bleibt): (Vec<_>, Vec<_>) = std::mem::take(&mut self.plant).into_iter().partition(|a| hier(a));
                self.plant = bleibt; self.verworfen.extend(weg); self.schlange.retain(|a| !hier(a));
                self.melden(t("Abgebrochen. Es wurde nichts verändert.").into(), false); Task::none()
            }
            Message::Abbrechen => {
                let Some(l) = &mut self.laeuft else { return Task::none() };
                if !l.abbrechbar { return Task::none() }
                l.abbrechbar = false; l.abgebrochen = true;
                l.schritt = Schritt::Ruhe;
                if matches!(l.auftrag.tun, Tun::Flatpak { .. }) { flat::abbrechen(); return Task::none() }
                if matches!(l.auftrag.tun, Tun::AppImage(_)) { crate::appbild::abbrechen(); return Task::none() }
                Task::perform(bus::abbrechen(), |_| Message::Nichts)
            }
            Message::Neu => {
                if self.dialog.is_some() { return Task::none() }
                self.seite_seit = Instant::now(); self.jetzt = self.seite_seit;
                let lesen = self.lesen();
                if self.seite == Seite::Updates { Task::batch([lesen, self.pruefen(true)]) } else { lesen }
            }
            Message::Pruefen => self.pruefen(true),
            Message::Geprueft(n) => {
                self.prueft = false;
                // Läuft noch etwas, sucht dessen Ende wieder
                if std::mem::take(&mut self.ueberholt) { let frisch = self.frisch; return if self.laeuft.is_none() { self.pruefen(frisch) } else { Task::none() } }
                let n = self.kennzeichnen(&n);
                if n.grund == Some(Grund::KeinRecht) { self.melden(t("Ohne Bestätigung mit dem Passwort geht es nicht. Es wurde nichts verändert.").into(), false) }
                self.neues = Some(Arc::new(n));
                self.lesen()
            }
            // Eine eigene Prüfung oder ein Auftrag bringt danach ohnehin Neueres; ohne Auskunft (apt arbeitet noch) bleibt der bisherige Stand
            Message::Nachgeprueft(n) => {
                if let (None, false, None, Some(alt)) = (&n.grund, self.prueft, &self.laeuft, &self.neues) { let mut n = self.kennzeichnen(&n); n.nicht_erreicht = alt.nicht_erreicht.clone(); self.neues = Some(Arc::new(n)) }
                Task::none()
            }
            Message::Umfang(u) => { if matches!(self.dialog, Some(Dialog::Firmware { .. })) { self.dialog = None } self.aktualisieren(u, false) }
            Message::Aktualisieren(p, titel, flatpak) => {
                if let Some(i) = p.first().filter(|i| self.appimage(i).is_some()).cloned() { return self.einreihen(Auftrag { tun: Tun::AppImage(crate::appbild::Was::Aktualisieren(p)), app: Some(i), titel }) }
                if flatpak {
                    let mut orte: Vec<_> = self.neues.iter().flat_map(|n| &n.flatpaks).filter(|f| p.contains(&f.kennung)).map(|f| f.ort).collect();
                    orte.dedup();
                    if orte.is_empty() { orte.push(Default::default()) }
                    let app = p.first().and_then(|x| self.daten.mit_paket(x)).map(|a| a.id.clone());
                    return self.einreihen(Auftrag { tun: Tun::Flatpak { was: flat::Was::Aktualisieren(p), orte, nvidia: None }, app, titel });
                }
                let app = p.iter().find_map(|x| self.daten.mit_paket(x)).map(|a| a.id.clone());
                self.planen(Art::Aktualisieren, p, app, titel)
            }
            Message::Ausklappen(w) => { if !self.offen.remove(w) { self.offen.insert(w); } Task::none() }
            Message::Oeffnen(i) => {
                let Some(x) = self.app(&i).and_then(|a| self.angebot(a).filter(|x| x.installiert.is_some()).or_else(|| a.installiert())).cloned() else { return Task::none() };
                // Wer zuerst eine Frage der App lesen muss, braucht länger bis zur Antwort
                let frist = if auswahl::erststart(&i, x.format).is_some_and(|e| umgebung::fragt_noch(&x.paket, e.spur)) { umgebung::LANGE } else { umgebung::KURZ };
                if self.trocken { return Task::none() }
                Task::perform(umgebung::oeffnen(x, frist), move |s| Message::Geoeffnet(i.clone(), s))
            }
            Message::Adresse(a) => Task::perform(umgebung::adresse(a), |s| Message::Geoeffnet(String::new(), s)),
            Message::Geoeffnet(i, s) => {
                let name = self.app(&i).map(|a| a.name.clone());
                match (s, name) {
                    (umgebung::Start::Gut, _) => {}
                    (umgebung::Start::Beendet(einzelheiten), Some(name)) if self.dialog.is_none() => { eprintln!("Öffnen: {i} endete mit einem Fehler"); self.dialog_auf(Dialog::Beendet { id: i, name, einzelheiten, offen: false }); self.erststart_neu() }
                    (umgebung::Start::Beendet(_), Some(name)) => self.melden(tf("{} hat sich wieder beendet", &name), false),
                    (umgebung::Start::Beendet(e) | umgebung::Start::Nicht(e), _) => { eprintln!("Öffnen: {e}"); self.melden(t("Das liess sich nicht öffnen.").into(), false) }
                }
                Task::none()
            }
            Message::Neustart => { self.dialog_auf(Dialog::Neustart); Task::none() }
            Message::NeustartJa => { self.dialog = None; if self.laeuft.is_some() { return Task::none() } Task::perform(umgebung::neustarten(), Message::NeustartGing) }
            Message::NeustartGing(r) => { if let Err(e) = r { eprintln!("Neustart: {e}"); self.melden(t("Der Neustart liess sich nicht auslösen. Bitte starten Sie über das Startmenü neu.").into(), false) } Task::none() }
            Message::Banner(i) => { self.banner = i % auswahl::EMPFEHLUNGEN.len(); self.banner_seit = self.jetzt; Task::none() }
            Message::AppImage(w) => self.appimage_wunsch(w),
            Message::Filter(f) => { self.filter = f; self.grenze = SCHUB; Task::none() }
            Message::Ruf(r) => {
                let auf = self.fenster_auf();
                self.beenden = false;
                let w = match r { Ruf::Zeigen => Task::none(), Ruf::Updates => self.verarbeiten(Message::Zu(Seite::Updates)), Ruf::Suche(s) => self.verarbeiten(Message::Suchen(s)), Ruf::Datei(p) => self.datei_lesen(p),
                    Ruf::Entfernen(i) => {
                        if self.seite != Seite::Installiert { let _ = self.verarbeiten(Message::Zu(Seite::Installiert)); }
                        self.datei_bild = None;
                        self.dialog_auf(Dialog::WegSucht { name: i.clone() });
                        if self.trocken { return Task::none() }
                        Task::perform(im_hintergrund(move || Weg::suchen(&i)), |w| Message::WegGefunden(Arc::new(w)))
                    }
                    Ruf::App(a) => { let i = self.daten.katalog.finden(&a).or_else(|| self.daten.mit_paket(&a)).map(|a| a.id.clone()).unwrap_or(a); self.verarbeiten(Message::Zu(Seite::App(i))) } };
                Task::batch([auf, w])
            }
            Message::FensterOffen => { self.seite_seit = self.jetzt; Task::none() }
            Message::Groesse(i, g) => { if self.fenster.is_none_or(|f| f == i) { self.breite = g.width; self.hoehe = g.height } Task::none() }
            Message::Schliessen(i) => { if self.fenster == Some(i) { self.fenster = None } window::close(i) }
            Message::Geschlossen(i) => {
                if self.fenster == Some(i) { self.fenster = None }
                if self.fenster.is_some() { return Task::none() }
                // Laufendes arbeitet ohne Fenster zu Ende; ein neuer Aufruf öffnet es wieder
                if self.laeuft.is_none() && self.plant.is_empty() { return iced::exit() }
                self.beenden = true;
                Task::none()
            }
            Message::Taste(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use keyboard::{Key, key::Named};
                match key.as_ref() {
                    Key::Named(Named::Escape) => self.verarbeiten(if self.dialog.is_some() { Message::DialogZu } else { Message::Zurueck }),
                    Key::Named(Named::Tab) if modifiers.shift() => operation::focus_previous(),
                    Key::Named(Named::Tab) => operation::focus_next(),
                    Key::Named(Named::Enter) => match &self.dialog { Some(Dialog::Bestaetigen { auftrag, .. }) if auftrag.art() != Art::Entfernen => self.verarbeiten(Message::Bestaetigt), Some(Dialog::Fehler { .. } | Dialog::Beendet { .. } | Dialog::DateiFehler { .. }) => self.verarbeiten(Message::DialogZu), _ => Task::none() },
                    Key::Character("f") if modifiers.command() => operation::focus(SUCHFELD),
                    Key::Character("q" | "w") if modifiers.command() => match self.fenster { Some(f) => self.verarbeiten(Message::Schliessen(f)), None => Task::none() },
                    _ => Task::none(),
                }
            }
            // Eigene Aufträge lesen am Schluss selbst neu ein; ohne Fenster liest das nächste Öffnen
            Message::Fertigstellen => self.einreihen(Auftrag { tun: Tun::Apt { art: Art::Reparieren, pakete: Vec::new(), bestaetigt: Vec::new() }, app: None, titel: t("Updates").into() }),
            Message::VonAussen => if self.laeuft.is_none() && self.fenster.is_some() {
                let nach = if self.trocken || self.prueft || self.neues.is_none() { Task::none() } else { Task::perform(neues_suchen(false), |n| Message::Nachgeprueft(Arc::new(n))) };
                Task::batch([self.lesen(), nach])
            } else { Task::none() },
            Message::Takt => { if self.meldung.as_ref().is_some_and(|m| m.bis < self.jetzt) { self.meldung = None } Task::none() }
            // Eben selbst gewählt: noch stehen lassen
            Message::Weiterblaettern => { if self.banner_seit.elapsed() > BANNER / 2 { self.banner = self.empfehlung_ab(self.banner + 1); self.banner_seit = self.jetzt } Task::none() }
            Message::Aussehen(a) => {
                // Das Fenster bleibt gleich gross, es passt nur mehr oder weniger hinein
                let v = self.aussehen.text / a.text;
                (self.breite, self.hoehe) = (self.breite * v, self.hoehe * v);
                self.aussehen = a;
                self.p = stil::Farben::design(a.dunkel, a.design);
                bild::mass(a.text);
                // Anderer Symbolsatz: alle Logos neu holen, ein Programm kann darin ein eigenes haben
                let bilder = if symbole::setzen(a.symbole) { self.symbole.clear(); self.bilder_holen() } else { Task::none() };
                Task::batch([bilder, match self.fenster { Some(f) if v != 1.0 => window::set_min_size(f, Some(mindestens(a.text) * (1.0 / a.text))) /* anders als beim Öffnen rechnet iced hier die Textgrösse selbst dazu */, _ => Task::none() }])
            }
            Message::Bild(z) => { self.jetzt = z; Task::none() }
            Message::Ueber => { if !self.trocken { herkunft::zeigen("suisoftware") } Task::none() }
            Message::Taste(_) | Message::Nichts => Task::none(),
        }
    }
    fn kwin(&mut self, f: impl FnOnce(&mut Kwin)) { if let Some(k) = &mut Arc::make_mut(&mut self.daten).kwin { f(k) } }
    fn treiber_an(&mut self, an: bool) { if let Some(x) = &mut Arc::make_mut(&mut self.daten).treiber { x.an = an } }
    pub(crate) fn datei_lesen(&mut self, p: String) -> Task<Message> {
        self.dialog_auf(Dialog::DateiLiest);
        if self.trocken { return Task::none() }
        let name = std::path::Path::new(&p).file_name().map(|n| kern::text::zeile(&n.to_string_lossy(), 80)).unwrap_or_default();
        let (pfad, n2) = (std::path::PathBuf::from(&p), name.clone());
        let lesen = move || {
            let o = match p.strip_prefix("flatpak+") { Some(a) => flat::verweis_holen(a).ok_or(Fehler::Netz)?, None => p.into() };
            kern::datei::lesen(&o)
        };
        Task::perform(async move {
            if let Ok(Some(r)) = tokio::task::spawn_blocking(move || crate::appbild::lesen(&pfad, &n2)).await { return Message::AppImage(crate::appbild::Wunsch::Gelesen(r)) }
            Message::DateiGelesen(tokio::task::spawn_blocking(lesen).await.unwrap_or(Err(Fehler::Unbekannt)).map(Arc::new).map_err(|e| (e, name)))
        }, |m| m)
    }
    /// Der Name aus dem Katalog ist oft schöner als der in der Datei
    pub fn datei_name(&self, d: &Datei) -> String { if d.art == Dateiart::Quelle { return d.name.clone() } self.daten.mit_paket(&d.kennung).map(|a| a.name.clone()).unwrap_or_else(|| d.name.clone()) }
    fn beendet_vom_nutzer(&self) -> bool { self.laeuft.as_ref().is_some_and(|l| l.abgebrochen) }
    /// Merkt sich, welche Pakete Apps mit eigenem Eintrag sind
    pub fn kennzeichnen(&self, n: &Neues) -> Neues {
        let mut n = n.clone();
        for p in &mut n.plan.hoch { if self.daten.mit_paket(&p.name).is_some_and(|a| a.angebote.iter().any(|x| x.paket == p.name && !x.start.is_empty())) { p.herkunft = "\u{1}app".into() } }
        // Flathub nennt in der Liste der Updates oft keine Fassung; der Katalog kennt sie
        for f in n.flatpaks.iter_mut().filter(|f| f.version.is_empty() && !f.laufzeit) {
            let da = self.daten.flatpaks.iter().find(|x| x.kennung == f.kennung && x.ort == f.ort).map_or("", |x| x.version.as_str());
            if let Some(x) = self.daten.mit_paket(&f.kennung).and_then(|a| a.angebote.iter().find(|x| x.format == Format::Flatpak && x.paket == f.kennung)).filter(|x| x.version != da) { f.version = x.version.clone() }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: &str, a: &str, b: &str) -> Posten { Posten { name: n.into(), alt: a.into(), neu: b.into(), groesse: 10, herkunft: String::new() } }
    #[test]
    fn updates_zusammenfassen() {
        let n = Neues { plan: Plan {
            hoch: vec![p("firefox", "161.0.1~build1", "162.0.2~build1"), p("firefox-l10n-de", "161.0.1~build1", "162.0.2~build1"), p("libc6", "1", "2"), p("nvidia-driver-595", "595.1", "595.2"), p("firmware-linux", "1", "2"), p("firmware-nvidia-graphics", "1", "2"), Posten { herkunft: "\u{1}app".into(), ..p("vlc", "1", "2") }],
            neu: vec![p("linux-modules-7.0.0-56-generic", "", "7.0.0-56.56"), p("linux-image-7.0.0-56-generic", "", "7.0.0-56.56")], ..Default::default() },
            flatpaks: vec![Eintrag { kennung: "org.a.B".into(), name: "B".into(), ..Default::default() }, Eintrag { kennung: "org.x.Platform".into(), laufzeit: true, ..Default::default() }], ..Default::default() };
        let g = gruppen(&n);
        assert_eq!(g.iter().map(|z| z.art.clone()).collect::<Vec<_>>(), [Zeilenart::Kernel, Zeilenart::Grafik, Zeilenart::Mozilla("firefox"), Zeilenart::App, Zeilenart::Flatpak, Zeilenart::Teile, Zeilenart::Laufzeiten]);
        assert_eq!((g[2].alt.as_str(), g[2].neu.as_str(), g[2].zahl, g[2].groesse), ("161.0.1", "162.0.2", 2, 20));
        assert_eq!((g[0].neu.as_str(), g[0].zahl), ("7.0.0-56", 2));
        assert_eq!(g[5].pakete, ["libc6", "firmware-linux", "firmware-nvidia-graphics"]);
    }
    /// Seitentasten der Maus und Tasten; im Suchfeld löscht die Rücktaste wie gewohnt
    #[test]
    fn zurueck_mit_tasten() {
        use event::Status::*;
        use keyboard::{Key, Modifiers, key::{self, Named}};
        let taste = |k: Named, m: Modifiers, repeat: bool, s| wege(iced::Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(k), modified_key: Key::Named(k), physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified), location: keyboard::Location::Standard, modifiers: m, text: None, repeat }), s, window::Id::unique());
        let maus = |b| wege(iced::Event::Mouse(mouse::Event::ButtonPressed(b)), Captured, window::Id::unique());
        assert!(matches!(maus(mouse::Button::Back), Some(Message::Zurueck)) && matches!(maus(mouse::Button::Forward), Some(Message::Vorwaerts)) && maus(mouse::Button::Left).is_none());
        for s in [Ignored, Captured] { assert!(matches!(taste(Named::ArrowLeft, Modifiers::ALT, false, s), Some(Message::Zurueck)) && matches!(taste(Named::ArrowRight, Modifiers::ALT, false, s), Some(Message::Vorwaerts))) }
        assert!(taste(Named::ArrowLeft, Modifiers::empty(), false, Ignored).is_none());
        assert!(matches!(taste(Named::Backspace, Modifiers::empty(), false, Ignored), Some(Message::Zurueck)));
        for (m, w, s) in [(Modifiers::empty(), false, Captured), (Modifiers::empty(), true, Ignored), (Modifiers::CTRL, false, Ignored)] { assert!(taste(Named::Backspace, m, w, s).is_none()) }
    }
}
