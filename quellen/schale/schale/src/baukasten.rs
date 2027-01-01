// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleiner Baukasten für die Oberfläche: Farben, Knöpfe, Regler, Textfeld, weiche Übergänge.
//! Jede Fläche wird bei Bedarf ganz neu gezeichnet; dabei entstehen die Zonen für Maus und Tastatur.
use crate::aktion::Aktion;
use malen::{Farbe, Leinwand, Rechteck, Stil};
use std::{collections::HashMap, time::Duration};

#[derive(Clone, Copy)]
pub struct Farben { pub bg: Farbe, pub karte: Farbe, pub feld: Farbe, pub tinte: Farbe, pub matt: Farbe, pub linie: Farbe, pub akzent: Farbe, pub auf: Farbe, pub sanft: Farbe, pub berge: [Farbe; 3], pub rot: Farbe, pub dunkel: bool, /// Umrandung der Popups und ihre Dicke
    pub rand: Farbe, pub dick: f32, /// Akzent als Schrift und feines Zeichen; auf Glas kräftiger, damit er überall lesbar ist
    pub link: Farbe, /// Immer deckend: für Karten, die über einer anderen aufgehen
    pub voll: Farbe, /// Glas: Tönung, Lichtkante und feine Linie aussen
    pub glas: Option<Glasfarben> }
#[derive(Clone, Copy, Debug)]
pub struct Glasfarben { pub ton: Farbe, pub licht: [Farbe; 3], pub aussen: Farbe }
const fn h(v: u32) -> Farbe { Farbe::hex(v) }
pub const HELL: Farben = Farben { bg: h(0xF7F8FA), karte: h(0xFFFFFF), feld: h(0xF7F8FA), tinte: h(0x1B1B1F), matt: h(0x555963), linie: h(0xE1E3E8), akzent: h(0x0B5FCC), auf: h(0xFFFFFF), sanft: h(0xE3EDFB), berge: [h(0xBFCBFA), h(0x8E92F4), h(0x5B53DE)], rot: h(0xC42B1C), dunkel: false, rand: h(0xE1E3E8), dick: 1.0, link: h(0x0B5FCC), voll: h(0xFFFFFF), glas: None };
pub const DUNKEL: Farben = Farben { bg: h(0x17181C), karte: h(0x292B31), feld: h(0x22242A), tinte: h(0xF4F5F7), matt: h(0xB9BDC7), linie: h(0x3D4048), akzent: h(0x6CB1FF), auf: h(0x0A1A2E), sanft: h(0x37465C), berge: [h(0x3B3A9C), h(0x322F86), h(0x24225F)], rot: h(0xFF8A7A), dunkel: true, rand: h(0x3D4048), dick: 1.0, link: h(0x6CB1FF), voll: h(0x292B31), glas: None };
impl Farben {
    /// Rot für Ränder und Punkte. `rot` selbst ist auf Glas für Schrift aufgehellt und wäre hier nur noch rosa
    pub fn signal(&self) -> Farbe { if self.dunkel { DUNKEL.rot } else { HELL.rot } }
    /// Hell oder dunkel im gewählten Design
    pub fn von(e: &kern::einstellungen::Einstellungen) -> Self {
        let f = if e.dunkel() { DUNKEL } else { HELL }; let Some(s) = e.farbsatz() else { return f };
        Self { bg: h(s.feld), karte: h(s.karte), feld: h(s.feld), tinte: h(s.text), matt: h(s.matt), linie: h(s.linie), akzent: h(s.akzent), auf: h(s.auf), sanft: h(s.weich), berge: s.berge().map(h), rand: h(s.rahmen), dick: 2.0, link: h(s.akzent), voll: h(s.karte), ..f }
    }
    /// Dasselbe Design aus Glas. Nur benutzen, wenn KWin dahinter wirklich weichzeichnet.
    pub fn glas(e: &kern::einstellungen::Einstellungen) -> Self {
        let f = Self::von(e); let g = kern::designs::glas::Glas::von(&e.design, e.dunkel()); let d = |v: kern::designs::glas::Deck| h(v.farbe).deck(v.deck); let rot = g.lesbar((f.rot.r as u32) << 16 | (f.rot.g as u32) << 8 | f.rot.b as u32);
        Self { karte: d(g.kachel), feld: d(g.kachel), tinte: h(g.text), matt: h(g.matt), linie: d(g.linie), sanft: d(g.weich), link: h(g.link), rot: h(rot), glas: Some(Glasfarben { ton: d(g.ton), licht: g.licht.map(|a| h(0xFFFFFF).deck(a)), aussen: h(0x0A1222).deck(g.schatten) }), ..f }
    }
}

/// Pfade der Strichsymbole (24er-Raster), aus den Entwürfen
pub mod zeichen {
    pub const SUCHE: &str = "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM15.5 15.5 21 21";
    pub const REGLER: &str = "M4 7h9M18 7h2M4 17h2M11 17h9M15.500 4.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM8.500 14.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z";
    pub const MOND: &str = "M20 14.500A8.500 8.500 0 0 1 9.500 4 8.500 8.500 0 1 0 20 14.500z";
    /// Halb gefüllter Kreis: hell/dunkel. Der Mond gehört dem Standby, sonst verwechselt man beides
    pub const HALB: &str = "M12 3.500a8.500 8.500 0 1 0 0 17a8.500 8.500 0 0 0 0-17zM12 3.500v17M12 7.500h7.200M12 11.200h8.500M12 14.900h8M12 18.200h5.800";
    pub const NEU: &str = "M20 12a8 8 0 1 1-2.500-5.800L20 9M20 4v5h-5";
    pub const AUS: &str = "M12 3v9M6.500 7a8 8 0 1 0 11 0";
    /// Energie; die Tasse steht für „bleibt wach“
    pub const BLITZ: &str = "M13.500 3L6 13.500h5.500L10.500 21 18 10.500h-5.500z";
    pub const TASSE: &str = "M5 9h11v6.500a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4zM16 10.800h1.300a2.600 2.600 0 0 1 0 5.200H16M8.500 3v2.600M12.500 3v2.600";
    pub const ABMELDEN: &str = "M10 4H5v16h5M14 8l4 4-4 4M18 12H9";
    pub const WLAN: &str = "M3 9.500a13 13 0 0 1 18 0M6.500 13.500a8 8 0 0 1 11 0M10 17.300a3 3 0 0 1 4 0";
    pub const WLAN2: &str = "M6.500 13.500a8 8 0 0 1 11 0M10 17.300a3 3 0 0 1 4 0";
    pub const WLAN1: &str = "M10 17.300a3 3 0 0 1 4 0";
    pub const WLAN_AUS: &str = "M3 9.500a13 13 0 0 1 18 0M6.500 13.500a8 8 0 0 1 11 0M10 17.300a3 3 0 0 1 4 0M4 21 20 4";
    pub const KABEL: &str = "M4 5h16v11H4zM9 20h6M12 16v4";
    pub const KEIN_NETZ: &str = "M4 5h16v11H4zM9 20h6M12 16v4M9.500 8l5 5M14.500 8l-5 5";
    pub const BLUETOOTH: &str = "M7 7l10 10-5 4V3l5 4L7 17";
    pub const FLUG: &str = "M12 3v7l8 5v2l-8-3v5l3 2H9l3-2v-5l-8 3v-2l8-5V3z";
    pub const SONNE: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.400 1.400M17.600 17.600 19 19M19 5l-1.400 1.400M6.400 17.600 5 19";
    pub const TON: &str = "M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 0 1 0 6M19.500 6a8 8 0 0 1 0 12";
    pub const TON1: &str = "M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 0 1 0 6";
    pub const TON0: &str = "M4 9v6h4l5 4V5L8 9z";
    pub const STUMM: &str = "M4 9v6h4l5 4V5L8 9zM17 9.500l5 5M22 9.500l-5 5";
    pub const MIKRO: &str = "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21";
    pub const VPN: &str = "M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM9 11.500h6v4H9zM10.200 11.500V10a1.800 1.800 0 0 1 3.600 0v1.500";
    pub const SCHLOSS: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
    pub const GLOCKE: &str = "M6 17V11a6 6 0 0 1 12 0v6l1.500 1.500h-15zM10 21h4";
    pub const RUHE: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8 12h8";
    pub const ZU: &str = "M6 6l12 12M18 6 6 18";
    pub const LINKS: &str = "M15 5l-7 7 7 7";
    pub const RECHTS: &str = "M9 5l7 7-7 7";
    pub const HAKEN: &str = "M5 12.500l4.500 4.500L19 7.500";
    pub const MINUS: &str = "M5 12h14";
    pub const NADEL: &str = "M9 4h6l-1 6 3 3H7l3-3zM12 13v7";
    pub const ORT: &str = "M12 21s7-6.500 7-11.500a7 7 0 0 0-14 0C5 14.500 12 21 12 21zM12 7.200a2.300 2.300 0 1 0 0 4.600 2.300 2.300 0 0 0 0-4.600z";
    pub const FENSTER: &str = "M4 5h16v14H4zM4 9h16";
    pub const TERMINAL: &str = "M4 5h16v14H4zM7.500 9.500l3 2.500-3 2.500M12.500 15h4";
    pub const BILD: &str = "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4";
    pub const KAMERA: &str = "M4 8h4l1.5-2.500h5L16 8h4v11H4zM12 10.200a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
    pub const FUNKE: &str = "M12 3v5M12 16v5M3 12h5M16 12h5M6 6l2.500 2.500M15.500 15.500 18 18M18 6l-2.500 2.500M8.500 15.500 6 18";
    // Rechtsklick-Menüs (Entwurf 11)
    pub const AUF: &str = "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5";
    pub const MIT: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16.500 13v7M13 16.500h7";
    pub const SCHERE: &str = "M6 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM8.500 8L20 19M8.500 16L20 5";
    pub const KOPIE: &str = "M9 8h10a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM16 8V4a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h3";
    pub const EINFUEGEN: &str = "M9 4H6a1 1 0 0 0-1 1v15a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5a1 1 0 0 0-1-1h-3M9 3h6v4H9z";
    pub const DATEI: &str = "M6 3h8l4 4v14H6zM14 3v4h4";
    pub const NAME: &str = "M4 20h16M14.500 4.500l4 4L10 17H6v-4z";
    pub const TEILEN: &str = "M12 15V3M8 7l4-4 4 4M5 12v8h14v-8";
    pub const TONNE: &str = "M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6";
    pub const DREHEN: &str = "M20 5v5h-5M20 10a8 8 0 1 0 0 5";
    pub const ZIP: &str = "M4 4h16v5H4zM5 9v11h14V9M10 13h4";
    pub const ENTPACK: &str = "M4 4h16v5H4zM5 9v11h14V9M12 11v6M9 14l3 3 3-3";
    pub const KETTE: &str = "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1";
    pub const SUMME: &str = "M9 4L7 20M17 4l-2 16M4 9h16M3 15h16";
    pub const PLUS: &str = "M12 5v14M5 12h14";
    pub const INFO: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8v.01";
    pub const RASTER: &str = "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z";
    pub const SORTIEREN: &str = "M7 4v16M4 17l3 3 3-3M13 6h8M13 12h6M13 18h4";
    pub const MONITOR: &str = "M3 5h18v12H3zM9 21h6M12 17v4";
    pub const PINSEL: &str = "M20 4L10 14M7 13a4 4 0 0 1 4 4c0 3-4 4-8 3 2-1 1-3 1-4a3 3 0 0 1 3-3z";
    pub const ORDNER: &str = "M3 6h7l2 3h9v10H3z";
    pub const ZURUECK: &str = "M8 5L4 9l4 4M4 9h10a5 5 0 0 1 0 10h-3";
    pub const STELLEN: &str = "M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4";
    pub const PULS: &str = "M3 12h4l3-7 4 14 3-7h4";
    pub const HOCH: &str = "M12 19V5M6 11l6-6 6 6";
    pub const UHR: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2";
    pub const LAUFWERK: &str = "M3 13l3-8h12l3 8v6H3zM3 13h18M17 16v.01";
    pub const MAX: &str = "M5 5h14v14H5z";
    pub const HAELFTE: &str = "M4 5h16v14H4zM12 5v14";
    pub const VORNE: &str = "M5 4h14M12 20V9M7 14l5-5 5 5";
    pub const AUSWERFEN: &str = "M12 5l7 9H5zM5 19h14";
    pub const DRUCKER: &str = "M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7z";
    pub const BRIEF: &str = "M3 6h18v12H3zM3 7l9 7 9-7";
    pub const HANDY: &str = "M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM11 18h2";
    // Startmenü
    pub const KACHELN: &str = "M4 4h4v4H4zM10 4h4v4h-4zM16 4h4v4h-4zM4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4zM4 16h4v4H4zM10 16h4v4h-4zM16 16h4v4h-4z";
    pub const LISTE: &str = "M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10";
    pub const RUNTER: &str = "M12 5v14M6 13l6 6 6-6";
    pub const AUGE: &str = "M2.500 12s3.500-6.500 9.500-6.500S21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9.200a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600z";
    pub const AUGE_ZU: &str = "M2.500 12s3.500-6.500 9.500-6.500S21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM4 20 20 4";
    pub const RUHEZUSTAND: &str = "M12 3v18M4.200 7.500l15.600 9M19.800 7.500l-15.600 9M9.500 4.500 12 7l2.500-2.500M9.500 19.500 12 17l2.500 2.500";
    pub const WECHSELN: &str = "M8 4.500a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM2.500 18c.700-3 2.800-4.500 5.500-4.500s4.800 1.500 5.500 4.500M15 8h6l-2-2M21 12h-6l2 2";
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Regler { Ton, Helligkeit }
#[derive(Clone, Debug)]
pub struct Zone { pub id: String, pub r: Rechteck, pub voll: Rechteck, pub links: Aktion, pub rechts: Aktion, pub mitte: Aktion, pub regler: Option<Regler>, pub hinweis: String, pub tastatur: bool,
    /// Nummer des rollbaren Bereichs, in dem sie liegt; 0 = keiner
    pub rolle: usize }

/// Ein Raster, in das man etwas ziehen kann: Lage samt Rollstand, sichtbarer Teil, Spalten, Zellmass, Anzahl
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marke { pub r: Rechteck, pub sicht: Rechteck, pub spalten: usize, pub b: f32, pub h: f32, pub n: usize }
impl Marke {
    /// Einfügestelle 0…n; über dem Raster zählt die Überschrift noch dazu
    pub fn luecke(&self, x: f32, y: f32) -> Option<usize> {
        let (qx, qy) = (x - self.r.x, y - self.r.y); if qx < 0.0 || qx > self.r.b || qy < -36.0 || qy > self.r.h || y < self.sicht.y - 4.0 || y > self.sicht.y + self.sicht.h { return None }
        let reihen = self.n.div_ceil(self.spalten).max(1); let reihe = ((qy / self.h.max(1.0)).floor().max(0.0) as usize).min(reihen - 1); let spalte = ((qx / self.b.max(1.0)).round().max(0.0) as usize).min(self.spalten); Some((reihe * self.spalten + spalte).min(self.n))
    }
    pub fn feld(&self, x: f32, y: f32) -> Option<usize> { if !self.r.schnitt(&self.sicht).enthaelt(x, y) { return None } let i = ((y - self.r.y) / self.h) as usize * self.spalten + (((x - self.r.x) / self.b) as usize).min(self.spalten - 1); (i < self.n).then_some(i) }
}
/// Werte, die sich weich ihrem Ziel nähern
#[derive(Default)]
pub struct Weich { werte: HashMap<String, f32>, benutzt: Vec<String>, schritt: f32, pub weiter: bool }
impl Weich {
    /// `tempo`: so viel länger als normal
    pub fn beginn(&mut self, dt: Duration, tempo: f32) { self.schritt = if tempo > 0.0 { 1.0 - (-dt.as_secs_f32() / (0.045 * tempo)).exp() } else { 1.0 }; self.weiter = false; self.benutzt.clear() }
    pub fn ende(&mut self) { let b = std::mem::take(&mut self.benutzt); self.werte.retain(|k, _| b.contains(k)) }
    pub fn wert(&mut self, id: &str, anfang: f32, ziel: f32) -> f32 {
        let s = self.schritt; let v = self.werte.entry(id.to_string()).or_insert(anfang);
        *v += (ziel - *v) * s;
        if (ziel - *v).abs() < 0.012 * ziel.abs().max(1.0) { *v = ziel } else { self.weiter = true }
        let v = *v; self.benutzt.push(id.to_string()); v
    }
}
/// Einzeiliges Textfeld
#[derive(Clone, Debug, Default)]
pub struct Feld { pub text: String, pub stelle: usize, pub alles: bool, pub geheim: bool,
    /// Bis hierher ist gewählt, wenn `alles` gilt; 0 = ganzer Text (beim Umbenennen bleibt die Endung stehen)
    pub bis: usize }
/// Text überschreiben, bevor sein Speicher frei wird
pub fn wischen(t: &mut String) { let mut b = std::mem::take(t).into_bytes(); b.clear(); b.resize(b.capacity(), 0); std::hint::black_box(&b); }
/// So viele Bytes fasst ein geheimes Feld: Es wächst nie, und darum bleibt keine Kopie des Passworts im Speicher liegen
const PLATZ: usize = 256;
impl Feld {
    pub fn geheim() -> Self { Self { text: String::with_capacity(PLATZ), geheim: true, ..Default::default() } }
    pub fn leeren(&mut self) { if self.geheim { wischen(&mut self.text); self.text.reserve_exact(PLATZ) } else { self.text.clear() } self.stelle = 0; self.alles = false; self.bis = 0 }
    fn weg(&mut self) -> bool { let a = self.alles && !self.text.is_empty(); if a { let b = self.wahlende(); self.text.replace_range(..b, ""); self.stelle = 0; self.bis = 0 } self.alles = false; a }
    pub fn ein(&mut self, s: &str) { let mut s: String = s.chars().filter(|c| !c.is_control()).collect(); if s.is_empty() { return } self.weg(); if self.geheim { let mut n = PLATZ.saturating_sub(self.text.len()).min(s.len()); while !s.is_char_boundary(n) { n -= 1 } s.truncate(n) } self.text.insert_str(self.stelle, &s); self.stelle += s.len(); if self.geheim { wischen(&mut s) } }
    pub fn wahlende(&self) -> usize { if self.bis == 0 { self.text.len() } else { self.bis.min(self.text.len()) } }
    fn vor(&self, wort: bool) -> usize {
        let v = &self.text[..self.stelle];
        if wort { /* Ein geschütztes Leerzeichen ist mehrere Bytes lang */ v.trim_end().char_indices().rfind(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8()) } else { v.char_indices().next_back().map(|x| x.0).unwrap_or(0) }
    }
    fn nach(&self, wort: bool) -> usize {
        let v = &self.text[self.stelle..];
        self.stelle + if wort { let l = v.len() - v.trim_start().len(); v[l..].find(char::is_whitespace).map(|i| i + l).unwrap_or(v.len()) } else { v.chars().next().map(char::len_utf8).unwrap_or(0) }
    }
    pub fn rueck(&mut self, wort: bool) { if !self.weg() { let a = self.vor(wort); self.text.replace_range(a..self.stelle, ""); self.stelle = a } }
    pub fn entfernen(&mut self, wort: bool) { if !self.weg() { let e = self.nach(wort); self.text.replace_range(self.stelle..e, "") } }
    pub fn gehen(&mut self, rechts: bool, wort: bool) { if self.alles { self.alles = false; self.stelle = if rechts { self.wahlende() } else { 0 }; self.bis = 0 } else { self.stelle = if rechts { self.nach(wort) } else { self.vor(wort) } } }
    pub fn rand(&mut self, ende: bool) { self.alles = false; self.stelle = if ende { self.text.len() } else { 0 } }
    pub fn alles_waehlen(&mut self) { self.bis = 0; self.alles = !self.text.is_empty(); self.stelle = self.text.len() }
}
/// Was eine Ansicht zum Zeichnen braucht
pub struct Maler<'a, 'b> {
    pub l: &'a mut Leinwand<'b>, pub f: Farben, pub zonen: &'a mut Vec<Zone>, pub weich: &'a mut Weich, pub rollen: &'a mut HashMap<String, Rolle>,
    pub maus: Option<(f32, f32)>, pub gedrueckt: Option<&'a str>, pub fokus: Option<&'a str>,
    /// Versatz der Zonen gegenüber den Zeichenkoordinaten, sichtbarer Ausschnitt
    pub zo: (f32, f32), pub schnitt: Option<Rechteck>,
    /// Karten auf der Fläche: nur dort nimmt sie die Maus an
    pub karten: &'a mut Vec<Rechteck>, pub marken: &'a mut HashMap<&'static str, Marke>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Rolle { pub r: Rechteck, pub inhalt: f32, pub ziel: f32,
    /// Reihenfolge beim Zeichnen; 0 = gerade nicht zu sehen
    pub nr: usize }
impl Rolle { pub fn hoechst(&self) -> f32 { (self.inhalt - self.r.h).max(0.0) } }

impl<'b> Maler<'_, 'b> {
    /// Schwebende Karte mit weichem Schatten und feinem Rand
    pub fn karte(&mut self, r: Rechteck, radius: f32) { self.kartenschatten(r, radius); self.kartenflaeche(r, radius) }
    /// Nur der Schatten: Liegen mehrere Karten dicht beisammen, kommen zuerst alle Schatten, sonst fällt einer auf die nächste Karte
    pub fn kartenschatten(&mut self, r: Rechteck, radius: f32) {
        let s = Farbe::hex(0x0A1222);
        self.l.schatten(r, radius, 14.0, 44.0, s.deck(if self.f.dunkel { 0.5 } else { 0.22 }));
        self.l.schatten(r, radius, 2.0, 8.0, s.deck(if self.f.dunkel { 0.3 } else { 0.08 }));
    }
    pub fn kartenflaeche(&mut self, r: Rechteck, radius: f32) {
        self.scheibe(r, radius, self.f.karte); self.karten.push(r);
    }
    /// Fläche und Rand einer Karte. Aus Glas: Lichtkante, dazu im Grunddesign eine feine Linie aussen, sonst die Umrandung des Designs.
    pub fn scheibe(&mut self, r: Rechteck, radius: f32, deckend: Farbe) {
        let f = self.f; let Some(g) = f.glas else { self.l.rund(r, radius, deckend); return self.l.rahmen(r, radius, f.dick, f.rand) };
        self.l.glas(r, radius, g.ton); if f.dick > 1.0 { self.l.rahmen(r, radius, f.dick, f.rand); self.l.kante(r.innen(f.dick), radius - f.dick, 1.0, g.licht) } else { self.l.rahmen(r.innen(-1.0), radius + 1.0, 1.0, g.aussen); self.l.kante(r, radius, 1.0, g.licht) }
    }
    /// Der Inhalt einiger Karten liegt auf der Feldfarbe; Glas bleibt frei
    pub fn grundieren(&mut self, r: Rechteck, radius: f32) { let f = self.f; if f.glas.is_none() { self.l.rund(r.innen(f.dick), radius - f.dick, f.feld) } }
    pub fn text(&mut self, t: &str, x: f32, y: f32, groesse: f32, gewicht: u16, farbe: Farbe) -> f32 { self.l.text(t, x, y, &Stil::neu(groesse, gewicht, farbe)) }
    pub fn zone(&mut self, id: &str, r: Rechteck, links: Aktion) -> &mut Zone {
        let voll = Rechteck { x: r.x + self.zo.0, y: r.y + self.zo.1, ..r };
        let sicht = self.schnitt.map(|s| s.schnitt(&voll)).unwrap_or(voll);
        self.zonen.push(Zone { id: id.into(), r: sicht, voll, links, rechts: Aktion::Nichts, mitte: Aktion::Nichts, regler: None, hinweis: String::new(), tastatur: true, rolle: 0 });
        self.zonen.last_mut().unwrap()
    }
    pub fn drueber(&self, r: Rechteck) -> bool {
        let v = Rechteck { x: r.x + self.zo.0, y: r.y + self.zo.1, ..r }; let v = self.schnitt.map(|s| s.schnitt(&v)).unwrap_or(v);
        self.maus.is_some_and(|(x, y)| v.enthaelt(x, y))
    }
    /// Überfahren 0…1, dazu Druck
    pub fn ueber(&mut self, id: &str, r: Rechteck) -> f32 { let z = if self.drueber(r) { 1.0 } else { 0.0 }; self.weich.wert(id, 0.0, z) }
    /// Durchsichtiger Knopf: Grund erscheint beim Überfahren. Gibt den Überfahrwert zurück.
    pub fn knopf(&mut self, id: &str, r: Rechteck, radius: f32, aktion: Aktion) -> f32 { self.knopf_auf(id, r, radius, self.f.sanft.deck(0.0), aktion) }
    /// Knopf mit eigenem Grund
    pub fn knopf_auf(&mut self, id: &str, r: Rechteck, radius: f32, grund: Farbe, aktion: Aktion) -> f32 {
        let u = self.ueber(id, r);
        self.l.rund(r, radius, grund);
        let druck = if self.gedrueckt == Some(id) { 0.25 } else { 0.0 };
        self.l.rund(r, radius, self.f.sanft.misch(self.f.akzent, druck).deck(u));
        if self.fokus == Some(id) { self.l.rahmen(r, radius, 2.0, self.f.link) }
        self.zone(id, r, aktion); u
    }
    /// Knopf mit Rand und Schrift, wie „Alle Apps“
    pub fn textknopf(&mut self, id: &str, r: Rechteck, text: &str, haupt: bool, aktion: Aktion) {
        let (g, t) = if haupt { (self.f.akzent, self.f.auf) } else { (self.f.feld, self.f.tinte) };
        let u = self.ueber(id, r); let druck = if self.gedrueckt == Some(id) { 0.12 } else { 0.0 };
        self.l.rund(r, 7.0, if haupt { g.misch(self.f.tinte, 0.14 * u + druck) } else { g.misch(self.f.sanft, u).misch(self.f.akzent, druck) });
        if !haupt { self.l.rahmen(r, 7.0, 1.0, self.f.linie) }
        if self.fokus == Some(id) { self.l.rahmen(Rechteck::neu(r.x - 3.0, r.y - 3.0, r.b + 6.0, r.h + 6.0), 10.0, 2.0, self.f.link) }
        let (x, y) = r.mitte(); self.l.text(text, x, y, &Stil::neu(13.5, 500, t).mitte().breit(r.b - 16.0));
        self.zone(id, r, aktion);
    }
    pub fn strichknopf(&mut self, id: &str, r: Rechteck, d: &str, groesse: f32, farbe: Farbe, hinweis: &str, aktion: Aktion) {
        self.knopf(id, r, 8.0, aktion); self.zonen.last_mut().unwrap().hinweis = hinweis.into();
        let (x, y) = r.mitte(); self.l.strich(d, x - groesse / 2.0, y - groesse / 2.0, groesse, 2.0, farbe);
    }
    /// Ein/Aus-Schalter, 40 × 22
    pub fn schalter(&mut self, id: &str, x: f32, y: f32, an: bool) {
        let v = self.weich.wert(&format!("{id}#an"), if an { 1.0 } else { 0.0 }, if an { 1.0 } else { 0.0 });
        let r = Rechteck::neu(x, y - 11.0, 40.0, 22.0);
        self.l.rund(r, 11.0, self.f.linie.misch(self.f.matt, 0.35).misch(self.f.akzent, v));
        self.l.kreis(x + 11.0 + 18.0 * v, y, 7.5 + v, if self.f.dunkel { self.f.tinte.misch(self.f.auf, v) } else { Farbe::hex(0xFFFFFF) });
    }
    pub fn regler(&mut self, id: &str, r: Rechteck, wert: f32, matt: bool, was: Regler) {
        let zieht = self.gedrueckt == Some(id);
        let v = if zieht { wert } else { self.weich.wert(&format!("{id}#w"), wert, wert) }.clamp(0.0, 1.0);
        let u = self.ueber(id, r).max(if zieht { 1.0 } else { 0.0 });
        let m = r.y + r.h / 2.0; let bahn = Rechteck::neu(r.x, m - 3.0, r.b, 6.0);
        let k = r.x + 9.0 + (r.b - 18.0) * v; let farbe = if matt { self.f.matt } else { self.f.akzent };
        self.l.rund(bahn, 3.0, self.f.linie.misch(self.f.matt, 0.12)); self.l.rund(Rechteck { b: k - r.x, ..bahn }, 3.0, farbe);
        self.l.schatten(Rechteck::neu(k - 9.0, m - 9.0, 18.0, 18.0), 9.0, 1.0, 6.0, Farbe::hex(0).deck(0.25));
        self.l.kreis(k, m, 9.5, self.f.voll.misch(Farbe::hex(0xFFFFFF), if self.f.dunkel { 0.92 } else { 1.0 })); self.l.kreis(k, m, 4.5 + 1.5 * u, farbe);
        if self.fokus == Some(id) { self.l.rahmen(r, 8.0, 2.0, self.f.link) }
        let z = self.zone(id, Rechteck::neu(r.x, r.y, r.b, r.h), Aktion::Nichts); z.regler = Some(was);
    }
    /// Raster als Ablage fürs Ziehen merken
    pub fn marke(&mut self, name: &'static str, r: Rechteck, spalten: usize, b: f32, h: f32, n: usize) { let r = Rechteck { x: r.x + self.zo.0, y: r.y + self.zo.1, ..r }; self.marken.insert(name, Marke { r, sicht: self.schnitt.unwrap_or(r), spalten: spalten.max(1), b, h, n }); }
    /// Feld, das man anklickt, um darin zu schreiben
    pub fn wahlfeld(&mut self, name: &'static str, r: Rechteck, feld: &Feld, leer: &str, an: bool) { if an { self.feld(r, feld, leer, "") } else { let u = self.ueber(name, r); self.l.rund(r, 8.0, self.f.feld.misch(self.f.sanft, 0.5 * u)); self.l.rahmen(r, 8.0, 1.0, self.f.linie); let m = r.y + r.h / 2.0; let (t, c) = if feld.text.is_empty() { (leer, self.f.matt) } else { (feld.text.as_str(), self.f.tinte) }; self.l.text(t, r.x + 14.0, m, &Stil::neu(15.0, 400, c).breit(r.b - 28.0)); if self.fokus == Some(name) { self.l.rahmen(r, 8.0, 2.0, self.f.link) } } self.zone(name, r, Aktion::Feld(name)); }
    pub fn feld(&mut self, r: Rechteck, feld: &Feld, leer: &str, symbol: &str) {
        // Unterer Akzentstrich folgt der Rundung wie im Entwurf
        let (akzent, l_linie) = (self.f.link, self.f.linie); if self.f.glas.is_some() { self.l.rund(r, 8.0, self.f.feld); self.l.rahmen(r, 8.0, 1.0, l_linie); self.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - 2.0, r.b, 2.0), 0.0, |l| l.rund(r, 8.0, akzent)) } else {
        self.l.rund(r, 8.0, l_linie);
        self.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - 8.0, r.b, 8.0), 0.0, |l| l.rund(r, 8.0, akzent)); self.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - 8.0, r.b, 6.0), 0.0, |l| l.rund(Rechteck { h: r.h - 2.0, ..r }, 8.0, l_linie));
        self.l.rund(Rechteck::neu(r.x + 1.0, r.y + 1.0, r.b - 2.0, r.h - 3.0), 7.0, self.f.feld) }
        let m = r.y + r.h / 2.0; let x = if symbol.is_empty() { r.x + 14.0 } else { self.l.strich(symbol, r.x + 15.0, m - 8.5, 17.0, 2.2, self.f.tinte); r.x + 46.0 };
        let platz = r.x + r.b - x - 12.0;
        if feld.text.is_empty() { self.l.text(leer, x + 2.0, m, &Stil::neu(15.0, 400, self.f.matt).breit(platz)); self.l.rund(Rechteck::neu(x - 1.0, m - 9.0, 1.5, 18.0), 0.0, self.f.akzent); return }
        let zeigen = |s: &str| if feld.geheim { "•".repeat(s.chars().count()) } else { s.to_string() };
        let st = Stil::neu(15.0, 400, self.f.tinte); let vorn = self.l.mittel.textbreite(&zeigen(&feld.text[..feld.stelle]), &st);
        let schub = (vorn - platz + 4.0).max(0.0); let (ganz, f) = (zeigen(&feld.text), self.f);
        self.l.ausschnitt(Rechteck::neu(x - 2.0, r.y + 4.0, platz + 4.0, r.h - 9.0), 0.0, |l| {
            if feld.alles { let b = l.mittel.textbreite(&zeigen(&feld.text[..feld.wahlende()]), &st); l.rund(Rechteck::neu(x - schub, m - 10.0, b, 20.0), 3.0, f.sanft.misch(f.akzent, 0.2)) }
            l.text(&ganz, x - schub, m, &st);
            if !feld.alles { l.rund(Rechteck::neu(x + vorn - schub, m - 9.0, 1.5, 18.0), 0.0, f.akzent) }
        });
    }
    /// Wie `rollbar`, aber nur, wenn es nötig ist
    pub fn rollbar_wenn(&mut self, noetig: bool, id: &str, r: Rechteck, inhalt: impl FnOnce(&mut Maler) -> f32) { if noetig { self.rollbar(id, r, inhalt) } else { inhalt(self); } }
    /// Rollbarer Bereich. `inhalt` zeichnet ab `r.y` und gibt seine Höhe zurück.
    pub fn rollbar(&mut self, id: &str, r: Rechteck, inhalt: impl FnOnce(&mut Maler) -> f32) {
        let alt = self.rollen.get(id).copied().unwrap_or_default();
        let ziel = alt.ziel.clamp(0.0, (alt.inhalt - r.h).max(0.0)); let v = self.weich.wert(&format!("{id}#rolle"), ziel, ziel);
        let sicht = Rechteck { x: r.x + self.zo.0, y: r.y + self.zo.1, ..r }; let sicht = self.schnitt.map(|s| s.schnitt(&sicht)).unwrap_or(sicht);
        let (zo, f, maus, gedrueckt, fokus) = ((self.zo.0, self.zo.1 - v), self.f, self.maus, self.gedrueckt, self.fokus);
        let erste = self.zonen.len(); let mut hoehe = 0.0; let (zonen, weich, rollen, karten) = (&mut *self.zonen, &mut *self.weich, &mut *self.rollen, &mut *self.karten); let marken = &mut *self.marken;
        self.l.ausschnitt(r, v, |l| { hoehe = inhalt(&mut Maler { l, f, zonen, weich, rollen, maus, gedrueckt, fokus, zo, schnitt: Some(sicht), karten, marken }) });
        let nr = 1 + self.rollen.values().map(|r| r.nr).max().unwrap_or(0); self.rollen.insert(id.into(), Rolle { r: sicht, inhalt: hoehe, ziel, nr }); for z in &mut self.zonen[erste..] { if z.rolle == 0 { z.rolle = nr } }
        // Dünner Rollbalken, nur wenn nötig
        if hoehe > r.h + 1.0 { let g = (r.h * r.h / hoehe).max(24.0); let y = r.y + (r.h - g) * (v / (hoehe - r.h)).clamp(0.0, 1.0); self.l.rund(Rechteck::neu(r.x + r.b - 4.0, y, 3.0, g), 1.5, self.f.matt.deck(0.45)) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn feld_bearbeiten() {
        let mut f = Feld::default(); f.ein("grüezi wohl"); f.rueck(true); assert_eq!(f.text, "grüezi "); f.rueck(false); f.gehen(false, false); f.entfernen(false); assert_eq!(f.text, "grüez");
        f.rand(false); f.gehen(true, false); f.gehen(true, false); f.gehen(true, false); f.rueck(false); assert_eq!(f.text, "grez"); f.alles_waehlen(); f.ein("neu\n"); assert_eq!((f.text.as_str(), f.stelle), ("neu", 3));
        f.rand(false); f.rueck(true); assert_eq!(f.text, "neu");
    }
    #[test] fn ablage() {
        let r = Rechteck::neu(10.0, 100.0, 600.0, 200.0); let m = Marke { r, sicht: Rechteck::neu(0.0, 60.0, 640.0, 240.0), spalten: 6, b: 100.0, h: 100.0, n: 9 };
        assert_eq!([m.luecke(12.0, 110.0), m.luecke(609.0, 110.0), m.luecke(12.0, 80.0), m.luecke(400.0, 250.0), m.luecke(0.0, 110.0), m.luecke(12.0, 320.0)], [Some(0), Some(6), Some(0), Some(9), None, None]); assert_eq!([m.feld(15.0, 210.0), m.feld(605.0, 210.0), m.feld(605.0, 105.0)], [Some(6), None, Some(5)]);
    }
    #[test] fn weich_kommt_an() {
        let mut w = Weich::default(); let mut n = 0;
        loop { w.beginn(Duration::from_millis(16), 1.0); let v = w.wert("a", 0.0, 1.0); w.ende(); n += 1; if !w.weiter { assert_eq!(v, 1.0); break } assert!(n < 60) }
        w.beginn(Duration::ZERO, 0.0); assert_eq!(w.wert("a", 0.0, 0.0), 0.0);
    }
}
