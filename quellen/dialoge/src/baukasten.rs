// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleiner Baukasten: Farben, Knöpfe, Felder, Listen, weiche Übergänge. Gleiche Farben und Masse wie im Desktop (`schale/src/baukasten.rs`).
//! Jedes Bild wird ganz neu geplant; dabei entstehen die Zonen für Maus und Tastatur.
use crate::feld::Feld;
use malen::{Farbe, Leinwand, Rechteck, Stil};
use std::{collections::HashMap, time::Duration};

#[derive(Clone, Copy)]
pub struct Farben { pub karte: Farbe, pub feld: Farbe, pub tinte: Farbe, pub matt: Farbe, pub linie: Farbe, pub akzent: Farbe, pub auf: Farbe, pub sanft: Farbe, pub rot: Farbe, pub gelb: Farbe, /// Rand schwebender Karten und seine Dicke
    pub rand: Farbe, pub dick: f32, pub dunkel: bool }
const fn h(v: u32) -> Farbe { Farbe::hex(v) }
pub const HELL: Farben = Farben { karte: h(0xFFFFFF), feld: h(0xF7F8FA), tinte: h(0x1B1B1F), matt: h(0x555963), linie: h(0xE1E3E8), akzent: h(0x0B5FCC), auf: h(0xFFFFFF), sanft: h(0xE3EDFB), rot: h(0xC42B1C), gelb: h(0x8A5A00), rand: h(0xE1E3E8), dick: 1.0, dunkel: false };
pub const DUNKEL: Farben = Farben { karte: h(0x292B31), feld: h(0x22242A), tinte: h(0xF4F5F7), matt: h(0xB9BDC7), linie: h(0x3D4048), akzent: h(0x6CB1FF), auf: h(0x0A1A2E), sanft: h(0x37465C), rot: h(0xFF8A7A), gelb: h(0xFFC95C), rand: h(0x3D4048), dick: 1.0, dunkel: true };
impl Farben {
    /// Hell oder dunkel im gewählten Design
    pub fn von(e: &kern::einstellungen::Einstellungen) -> Self {
        let f = if e.dunkel() { DUNKEL } else { HELL }; let Some(s) = e.farbsatz() else { return f };
        Self { karte: h(s.karte), feld: h(s.feld), tinte: h(s.text), matt: h(s.matt), linie: h(s.linie), akzent: h(s.akzent), auf: h(s.auf), sanft: h(s.weich), rand: h(s.rahmen), dick: 2.0, ..f }
    }
}

/// Pfade der Strichsymbole (24er-Raster)
pub mod zeichen {
    pub const AUGE: &str = "M2.500 12s3.500-6.500 9.500-6.500S21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9.200a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600z";
    pub const AUGE_ZU: &str = "M2.500 12s3.500-6.500 9.500-6.500S21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM4 20 20 4";
    pub const HAKEN: &str = "M5 12.500l4.500 4.500L19 7.500";
    pub const AB: &str = "M6 9l6 6 6-6";
    pub const HOCH: &str = "M6 15l6-6 6 6";
    pub const INFO: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8v.01";
    pub const ACHTUNG: &str = "M12 4 21 19.500H3zM12 10v4.500M12 17v.01";
    /// Feststelltaste
    pub const FEST: &str = "M12 4l7 8h-3.500v4h-7v-4H5zM8.500 20h7";
    pub const FINGER: &str = "M6 17.500c1-1.600 1.500-3.300 1.500-5.500a4.500 4.500 0 0 1 9 0c0 1.500-.1 3-.5 4.500M4 14c.3-.7.500-1.300.500-2a7.500 7.500 0 0 1 12.500-5.600M19 9.500c.4 1 .5 2 .5 3s-.1 2-.3 3M9 20c1.800-2.200 2.900-5 3-8M13.800 20c.6-1.200 1-2.500 1.300-3.800";
    pub const SCHLUESSEL: &str = "M15.500 4a4.500 4.500 0 1 0 0 9 4.500 4.500 0 0 0 0-9zM12.300 11.700 4 20M7 17l2.500 2.500";
}
/// Stelle, die Maus und Tastatur annimmt
#[derive(Clone, Debug)]
pub struct Zone { pub id: String, pub r: Rechteck, pub tab: bool, pub art: Zonenart }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zonenart { Knopf, /// Anfang des Textes und Rollstand darin
    Feld { x: f32 }, /// Anfang und Breite der Bahn
    Regler { x: f32, b: f32 }, Balken }

/// Werte, die sich weich ihrem Ziel nähern
#[derive(Default)]
pub struct Weich { werte: HashMap<String, f32>, benutzt: Vec<String>, schritt: f32, pub weiter: bool }
impl Weich {
    /// `tempo`: so viel länger als normal
    pub fn beginn(&mut self, dt: Duration, tempo: f32) { self.schritt = if tempo > 0.0 { 1.0 - (-dt.as_secs_f32() / (0.045 * tempo)).exp() } else { 1.0 }; self.weiter = false; self.benutzt.clear() }
    pub fn ende(&mut self) { let b = std::mem::take(&mut self.benutzt); self.werte.retain(|k, _| b.contains(k)) }
    pub fn wert(&mut self, id: &str, anfang: f32, ziel: f32) -> f32 {
        let s = self.schritt; let v = self.werte.entry(id.to_string()).or_insert(anfang); *v += (ziel - *v) * s;
        if (ziel - *v).abs() < 0.012 * ziel.abs().max(1.0) { *v = ziel } else { self.weiter = true } let v = *v; self.benutzt.push(id.to_string()); v
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Rolle { pub r: Rechteck, pub inhalt: f32, pub ziel: f32 }
impl Rolle { pub fn hoechst(&self) -> f32 { (self.inhalt - self.r.h).max(0.0) } pub fn rollen(&mut self, d: f32) { self.ziel = (self.ziel + d).clamp(0.0, self.hoechst()) }
    /// So rollen, dass der Streifen `y`…`y+h` (vom Anfang des Inhalts) zu sehen ist
    pub fn zeigen(&mut self, y: f32, h: f32) { if y < self.ziel { self.ziel = y } else if y + h > self.ziel + self.r.h { self.ziel = y + h - self.r.h } self.rollen(0.0) } }

/// Was ein Fenster zum Zeichnen braucht
pub struct Maler<'a, 'b> {
    pub l: &'a mut Leinwand<'b>, pub f: Farben, pub zonen: &'a mut Vec<Zone>, pub weich: &'a mut Weich, pub rollen: &'a mut HashMap<&'static str, Rolle>,
    /// Gewählte Programmschrift, zum Zurückstellen nach festbreitem Text
    pub schrift: &'a str, pub maus: Option<(f32, f32)>, pub gedrueckt: Option<&'a str>, pub fokus: Option<&'a str>,
    /// Der Rahmen um den gewählten Knopf erscheint erst, wenn jemand die Tastatur benutzt
    pub ring: bool, /// Zeit in Sekunden für alles, was von selbst läuft
    pub zeit: f32, /// Läuft etwas von selbst weiter?
    pub laeuft: bool, pub zo: f32, pub schnitt: Option<Rechteck>, /// Hier nimmt die Fläche die Maus an
    pub karte: Option<Rechteck>,
}
impl<'b> Maler<'_, 'b> {
    /// Schwebende Karte mit weichem Schatten und feinem Rand
    pub fn schwebekarte(&mut self, r: Rechteck, radius: f32) {
        let s = Farbe::hex(0x0A1222); let d = self.f.dunkel; self.l.schatten(r, radius, 14.0, 44.0, s.deck(if d { 0.5 } else { 0.22 })); self.l.schatten(r, radius, 2.0, 8.0, s.deck(if d { 0.3 } else { 0.08 }));
        self.l.rund(r, radius, self.f.karte); self.l.rahmen(r, radius, self.f.dick, self.f.rand); self.karte = Some(r)
    }
    pub fn breite(&mut self, t: &str, groesse: f32, gewicht: u16) -> f32 { self.l.mittel.textbreite(t, &Stil::neu(groesse, gewicht, self.f.tinte)) }
    fn lage(&self, r: Rechteck) -> Rechteck { let v = Rechteck { y: r.y + self.zo, ..r }; self.schnitt.map(|s| s.schnitt(&v)).unwrap_or(v) }
    pub fn zone(&mut self, id: &str, r: Rechteck, tab: bool, art: Zonenart) { let r = self.lage(r); if !r.leer() || tab { self.zonen.push(Zone { id: id.into(), r, tab, art }) } }
    pub fn drueber(&self, r: Rechteck) -> bool { let v = self.lage(r); self.maus.is_some_and(|(x, y)| v.enthaelt(x, y)) }
    /// Überfahren 0…1
    pub fn ueber(&mut self, id: &str, r: Rechteck) -> f32 { let z = if self.drueber(r) { 1.0 } else { 0.0 }; self.weich.wert(id, 0.0, z) }
    fn ringeln(&mut self, id: &str, r: Rechteck, radius: f32) { if self.ring && self.fokus == Some(id) { self.l.rahmen(Rechteck::neu(r.x - 3.0, r.y - 3.0, r.b + 6.0, r.h + 6.0), radius + 3.0, 2.0, self.f.akzent) } }
    /// Durchsichtiger Knopf: Grund erscheint beim Überfahren
    pub fn knopf(&mut self, id: &str, r: Rechteck, radius: f32) {
        let u = self.ueber(id, r); let druck = if self.gedrueckt == Some(id) { 0.25 } else { 0.0 }; self.l.rund(r, radius, self.f.sanft.misch(self.f.akzent, druck).deck(u)); self.ringeln(id, r, radius); self.zone(id, r, true, Zonenart::Knopf)
    }
    pub fn knopfbreite(&mut self, t: &str) -> f32 { (self.breite(t, 13.5, 500).ceil() + 36.0).max(88.0) }
    pub fn textknopf(&mut self, id: &str, r: Rechteck, text: &str, haupt: bool, an: bool) {
        let (g, t) = if haupt { (self.f.akzent, self.f.auf) } else { (self.f.feld, self.f.tinte) }; let u = if an { self.ueber(id, r) } else { 0.0 }; let druck = if an && self.gedrueckt == Some(id) { 0.12 } else { 0.0 }; let (x, y) = r.mitte();
        if !an { self.l.rund(r, 7.0, self.f.linie.deck(0.55)); self.l.text(text, x, y, &Stil::neu(13.5, 500, self.f.matt.deck(0.7)).mitte().breit(r.b - 16.0)); return }
        self.l.rund(r, 7.0, if haupt { g.misch(self.f.tinte, 0.14 * u + druck) } else { g.misch(self.f.sanft, u).misch(self.f.akzent, druck) }); if !haupt { self.l.rahmen(r, 7.0, 1.0, self.f.linie) }
        self.ringeln(id, r, 7.0); self.l.text(text, x, y, &Stil::neu(13.5, 500, t).mitte().breit(r.b - 16.0)); self.zone(id, r, true, Zonenart::Knopf)
    }
    /// Knöpfe von rechts nach links; der erste ist die Hauptsache. Gibt die linke Kante zurück.
    pub fn knopfreihe(&mut self, knoepfe: &[(String, String, bool, bool)], rechts: f32, y: f32) -> f32 {
        let mut x = rechts; let mut r = vec![]; for (id, t, haupt, an) in knoepfe { let b = self.knopfbreite(t); x -= b; r.push((id, Rechteck::neu(x, y, b, 36.0), t, *haupt, *an)); x -= 10.0 }
        // Gezeichnet von links nach rechts: So geht auch die Tabulatortaste
        for (id, r, t, haupt, an) in r.into_iter().rev() { self.textknopf(id, r, t, haupt, an) } x + 10.0
    }
    /// Kästchen (`rund` = Wahl aus mehreren) mit Haken
    pub fn haken(&mut self, id: &str, x: f32, y: f32, an: bool, rund: bool) {
        let v = self.weich.wert(&format!("{id}#an"), if an { 1.0 } else { 0.0 }, if an { 1.0 } else { 0.0 }); let r = Rechteck::neu(x, y - 9.0, 18.0, 18.0); let q = if rund { 9.0 } else { 5.0 };
        self.l.rund(r, q, self.f.feld.misch(self.f.akzent, v)); self.l.rahmen(r, q, 1.5, self.f.matt.misch(self.f.akzent, v)); if v <= 0.02 { return }
        if rund { self.l.kreis(x + 9.0, y, 4.0 * v, self.f.auf) } else { self.l.strich(zeichen::HAKEN, x + 2.0, y - 7.0, 14.0, 3.0, self.f.auf.deck(v)) }
    }
    /// Textfeld mit Strich in der Akzentfarbe, wenn es den Fokus hat; geheime Felder haben rechts das Auge (`id` + „#auge“)
    pub fn feld(&mut self, id: &str, r: Rechteck, feld: &Feld, leer: &str, an: bool, schlecht: bool) {
        let fok = an && self.fokus == Some(id); let unten = if schlecht { self.f.rot } else if fok { self.f.akzent } else { self.f.matt.deck(0.55) }; let l_linie = self.f.linie; let dick = if fok || schlecht { 2.0 } else { 1.0 };
        self.l.rund(r, 8.0, l_linie); self.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - 8.0, r.b, 8.0), 0.0, |l| l.rund(r, 8.0, unten)); self.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - 8.0, r.b, 8.0 - dick), 0.0, |l| l.rund(Rechteck { h: r.h - dick, ..r }, 8.0, l_linie));
        self.l.rund(Rechteck::neu(r.x + 1.0, r.y + 1.0, r.b - 2.0, r.h - 1.0 - dick), 7.0, if an { self.f.feld } else { self.f.karte });
        self.l.mittel.geheim |= feld.geheim && feld.offen; let m = r.y + r.h / 2.0; let x = r.x + 14.0; let auge = if feld.geheim { 40.0 } else { 0.0 }; let platz = r.b - 28.0 - auge; let st = Stil::neu(15.0, 400, if an { self.f.tinte } else { self.f.matt });
        let vorn = self.l.mittel.textbreite(&feld.sichtbar(feld.stelle()), &st); let schub = (vorn - platz + 4.0).max(0.0); let f = self.f; let blinkt = fok;
        if feld.ist_leer() { self.l.text(leer, x + 2.0, m, &Stil::neu(15.0, 400, self.f.matt).breit(platz)); if blinkt { self.l.rund(Rechteck::neu(x - 1.0, m - 9.0, 1.5, 18.0), 0.0, self.f.akzent) } }
        else { let ganz = feld.sichtbar(feld.text().len()); let (a, b) = feld.wahl(); self.l.ausschnitt(Rechteck::neu(x - 2.0, r.y + 4.0, platz + 4.0, r.h - 9.0), 0.0, |l| {
            if a < b && fok { let (xa, xb) = (l.mittel.textbreite(&feld.sichtbar(a), &st), l.mittel.textbreite(&feld.sichtbar(b), &st)); l.rund(Rechteck::neu(x - schub + xa, m - 11.0, xb - xa, 22.0), 3.0, f.sanft.misch(f.akzent, 0.25)) }
            l.text(&ganz, x - schub, m, &st); if blinkt { l.rund(Rechteck::neu(x + vorn - schub, m - 9.0, 1.5, 18.0), 0.0, f.akzent) } }) }
        if an { self.zone(id, Rechteck { b: r.b - auge, ..r }, true, Zonenart::Feld { x: x - schub }) }
        if feld.geheim { let a = Rechteck::neu(r.x + r.b - 38.0, r.y + (r.h - 30.0) / 2.0 - 0.5, 32.0, 30.0); let i = format!("{id}#auge"); if an { self.knopf(&i, a, 7.0) } let (ax, ay) = a.mitte(); self.l.strich(if feld.offen { zeichen::AUGE_ZU } else { zeichen::AUGE }, ax - 9.0, ay - 9.0, 18.0, 2.0, if an { self.f.matt } else { self.f.matt.deck(0.5) }) }
    }
    /// Drehender Kreis
    pub fn kreisel(&mut self, x: f32, y: f32, r: f32) {
        self.laeuft = true; for i in 0..8 { let w = i as f32 / 8.0 * std::f32::consts::TAU; let v = ((i as f32 / 8.0 - self.zeit * 1.1).rem_euclid(1.0)).powi(2); self.l.kreis(x + r * w.cos(), y + r * w.sin(), r * 0.24, self.f.akzent.deck(0.15 + 0.85 * v)) }
    }
    /// Balken 0…1; `None` = läuft hin und her
    pub fn balken(&mut self, r: Rechteck, anteil: Option<f32>) {
        let q = r.h / 2.0; self.l.rund(r, q, self.f.linie.misch(self.f.matt, 0.12)); let a = self.f.akzent;
        match anteil { Some(v) => { let v = self.weich.wert("balken", v, v).clamp(0.0, 1.0); if v > 0.0 { self.l.rund(Rechteck { b: (r.b * v).max(r.h), ..r }, q, a) } }
            None => { self.laeuft = true; let v = (self.zeit * 0.55).rem_euclid(1.0); let t = if v < 0.5 { v * 2.0 } else { 2.0 - v * 2.0 }; let t = t * t * (3.0 - 2.0 * t); let b = r.b * 0.3; self.l.rund(Rechteck::neu(r.x + (r.b - b) * t, r.y, b, r.h), q, a) } }
    }
    pub fn regler(&mut self, id: &str, r: Rechteck, v: f32) {
        let m = r.y + r.h / 2.0; let u = self.ueber(id, r).max(if self.gedrueckt == Some(id) { 1.0 } else { 0.0 }); let (x, b) = (r.x + 9.0, r.b - 18.0); let k = x + b * v.clamp(0.0, 1.0);
        self.l.rund(Rechteck::neu(r.x, m - 3.0, r.b, 6.0), 3.0, self.f.linie.misch(self.f.matt, 0.12)); self.l.rund(Rechteck::neu(r.x, m - 3.0, k - r.x, 6.0), 3.0, self.f.akzent);
        self.l.schatten(Rechteck::neu(k - 9.0, m - 9.0, 18.0, 18.0), 9.0, 1.0, 6.0, Farbe::hex(0).deck(0.25)); self.l.kreis(k, m, 9.5, self.f.karte.misch(Farbe::hex(0xFFFFFF), if self.f.dunkel { 0.92 } else { 1.0 })); self.l.kreis(k, m, 4.5 + 1.5 * u, self.f.akzent);
        self.ringeln(id, r, 8.0); self.zone(id, r, true, Zonenart::Regler { x, b })
    }
    /// Rollbarer Bereich. `inhalt` zeichnet ab `r.y` und bekommt den sichtbaren Teil (von, bis) in Koordinaten des Inhalts.
    pub fn rollbar(&mut self, id: &'static str, r: Rechteck, hoehe: f32, inhalt: impl FnOnce(&mut Maler, (f32, f32))) {
        let alt = self.rollen.get(id).copied().unwrap_or_default(); let ziel = alt.ziel.clamp(0.0, (hoehe - r.h).max(0.0)); let v = self.weich.wert(id, ziel, ziel); let sicht = self.lage(r); self.rollen.insert(id, Rolle { r: sicht, inhalt: hoehe, ziel });
        let (zo, f, schrift, maus, gedrueckt, fokus, ring, zeit) = (self.zo - v, self.f, self.schrift, self.maus, self.gedrueckt, self.fokus, self.ring, self.zeit); let (zonen, weich, rollen) = (&mut *self.zonen, &mut *self.weich, &mut *self.rollen); let mut laeuft = false;
        self.l.ausschnitt(r, v, |l| { let mut m = Maler { l, f, zonen, weich, rollen, schrift, maus, gedrueckt, fokus, ring, zeit, laeuft: false, zo, schnitt: Some(sicht), karte: None }; inhalt(&mut m, (v, v + r.h)); laeuft = m.laeuft }); self.laeuft |= laeuft;
        if hoehe > r.h + 1.0 {
            let g = (r.h * r.h / hoehe).max(28.0); let y = r.y + (r.h - g) * (v / (hoehe - r.h)).clamp(0.0, 1.0); let bahn = Rechteck::neu(r.x + r.b - 12.0, r.y, 12.0, r.h); let u = self.ueber(&format!("{id}#balken"), bahn).max(if self.gedrueckt == Some(id) { 1.0 } else { 0.0 });
            self.l.rund(Rechteck::neu(r.x + r.b - 5.0 - 2.0 * u, y + 2.0, 3.0 + 2.0 * u, g - 4.0), 1.5 + u, self.f.matt.deck(0.45 + 0.2 * u)); self.zone(id, bahn, false, Zonenart::Balken)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn weich_kommt_an() {
        let mut w = Weich::default(); let mut n = 0; loop { w.beginn(Duration::from_millis(16), 1.0); let v = w.wert("a", 0.0, 1.0); w.ende(); n += 1; if !w.weiter { assert_eq!(v, 1.0); break } assert!(n < 60) }
        w.beginn(Duration::ZERO, 0.0); assert_eq!(w.wert("a", 0.0, 0.0), 0.0);
    }
    #[test] fn rolle_zeigt_zeile() { let mut r = Rolle { r: Rechteck::neu(0.0, 0.0, 100.0, 100.0), inhalt: 500.0, ziel: 0.0 }; r.zeigen(180.0, 20.0); assert_eq!(r.ziel, 100.0); r.zeigen(50.0, 20.0); assert_eq!(r.ziel, 50.0); r.rollen(9999.0); assert_eq!(r.ziel, 400.0) }
}
