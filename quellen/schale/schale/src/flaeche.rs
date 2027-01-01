// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Flächen auf dem Bildschirm (wlr-layer-shell) und das Zeichnen hinein
use crate::{glas::{self, Scheibe}, ansicht::{LUFT, RAND, ablage, karten, leiste, schnell, start}, baukasten::{Farben, Maler, Marke, Rolle, Weich, Zone}, zustand::Zustand};
use malen::{Leinwand, Mittel, Pixmap, PixmapMut, Rechteck, plan::{self, Feld, Schritt}};
use smithay_client_toolkit::{compositor::{CompositorState, FrameCallbackData, Region}, shell::{WaylandSurface, wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface}}, shm::{Shm, slot::{Buffer, SlotPool}}};
use std::{collections::HashMap, time::{Duration, Instant}};
use wayland_client::{QueueHandle, protocol::{wl_output::WlOutput, wl_shm}};
use wayland_protocols::wp::{alpha_modifier::v1::client::wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1, fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1, viewporter::client::wp_viewport::WpViewport};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art { Grund, Leiste, Faenger, Start, Schnell, Kalender, Kontext, Frage, Meldungen, Anzeige, Hinweis, Name, Ablage }
/// Wie eine Fläche angelegt wird
pub struct Bau { pub ebene: Layer, pub name: &'static str, pub anker: Anchor, pub mass: (u32, u32), pub zone: i32, pub rand: (i32, i32, i32, i32), pub tasten: KeyboardInteractivity }
impl Art {
    /// `angelegt`: Die schwebende Taskleiste liegt auf diesem Bildschirm gerade am Rand an
    pub fn bau(self, z: &Zustand, m: &mut Mittel, schirm: (f32, f32), ort: (f32, f32), angelegt: bool) -> Bau {
        let alle = Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT; let (nie, immer) = (KeyboardInteractivity::None, KeyboardInteractivity::Exclusive);
        let b = |ebene, name, anker, (x, y): (f32, f32), zone, tasten| Bau { ebene, name, anker, mass: (x.round() as u32, y.round() as u32), zone, rand: (0, 0, 0, 0), tasten };
        let leiste = leiste::hoehe(&z.einst); let arbeit = schirm.1 - leiste;
        let mut bau = match self {
            Art::Grund => b(Layer::Background, "desktop", alle, (0.0, 0.0), -1, KeyboardInteractivity::OnDemand),
            Art::Leiste => b(Layer::Top, "dock", Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0.0, leiste), z.einst.leiste_hoch() as i32, nie),
            Art::Faenger => b(Layer::Overlay, "utility", alle, (0.0, 0.0), if z.frage.is_some() { -1 } else { 0 }, nie),
            Art::Start => { use kern::einstellungen::Lage::*; b(Layer::Overlay, "utility", match z.einst.menue.lage { Links => Anchor::BOTTOM | Anchor::LEFT, Mitte => Anchor::BOTTOM, Rechts => Anchor::BOTTOM | Anchor::RIGHT }, start::masse(z, schirm), 0, immer) }
            Art::Schnell => b(Layer::Overlay, "utility", Anchor::BOTTOM | Anchor::RIGHT, ((schnell::BREITE + LUFT + RAND).min(schirm.0), arbeit), 0, immer),
            Art::Kalender => b(Layer::Overlay, "utility", Anchor::BOTTOM | Anchor::RIGHT, (karten::KALENDER.0 + LUFT + RAND, (karten::KALENDER.1 + LUFT + RAND).min(arbeit)), 0, immer),
            Art::Ablage => b(Layer::Overlay, "utility", Anchor::BOTTOM | Anchor::RIGHT, ((ablage::BREITE + LUFT + RAND).min(schirm.0), (ablage::HOEHE + LUFT + RAND).min(arbeit)), 0, immer),
            Art::Meldungen => b(Layer::Overlay, "notification", Anchor::BOTTOM | Anchor::RIGHT, (karten::MELDUNG + LUFT + RAND, (arbeit * 0.75).min(760.0)), 0, nie),
            Art::Frage => b(Layer::Overlay, "utility", Anchor::empty(), (karten::FRAGE.0 + 2.0 * RAND, karten::FRAGE.1 + 2.0 * RAND), -1, immer),
            Art::Anzeige => { let mut v = b(Layer::Overlay, "on-screen-display", Anchor::BOTTOM, (karten::ANZEIGE.0 + 2.0 * RAND, karten::ANZEIGE.1 + 2.0 * RAND), 0, nie); v.rand.2 = 20; v }
            Art::Kontext => { let r = karten::kontextflaeche(m, &z.kontext, schirm, ort); let mut v = b(Layer::Overlay, "popup-menu", Anchor::TOP | Anchor::LEFT, (r.b, r.h), -1, immer); v.rand = (r.y.round() as i32, 0, 0, r.x.round() as i32); v }
            Art::Name => { let (x, y) = crate::ansicht::tisch::NAME; let mut v = b(Layer::Overlay, "utility", Anchor::TOP | Anchor::LEFT, (x + 2.0 * RAND, y + 2.0 * RAND), -1, immer); v.rand = (ort.1.round() as i32, 0, 0, ort.0.round() as i32); v }
            Art::Hinweis => { let (x, y) = karten::hinweismasse(m, &z.hinweis); let mut v = b(Layer::Overlay, "tooltip", Anchor::BOTTOM | Anchor::LEFT, (x, y), -1, nie); let l = (ort.0 - x / 2.0).clamp(-8.0, (schirm.0 - x + 8.0).max(0.0)); v.rand = (0, 0, (schirm.1 - ort.1 - 8.0).round() as i32, l.round() as i32); v }
        };
        // Fenster bekommen allen Platz bis zur anliegenden Leiste. Schwebt sie, rückt alles, was über ihr aufgeht, um ihre Luft nach oben
        if self.ueber_leiste() && bau.zone == 0 { bau.rand.2 += z.einst.leiste_luft(angelegt) as i32 }
        // Bis hier in Einheiten der Oberfläche; die Textgrösse macht daraus Punkte des Bildschirms
        let t = z.einst.text(); if t != 1.0 { let g = |v: i32| (v as f32 * t).round() as i32; bau.mass = (g(bau.mass.0 as i32) as u32, g(bau.mass.1 as i32) as u32); if bau.zone > 0 { bau.zone = g(bau.zone) } let r = bau.rand; bau.rand = (g(r.0), g(r.1), g(r.2), g(r.3)) } bau
    }
    /// Karten gleiten auf und zu
    fn gleiten(self) -> f32 { match self { Art::Start | Art::Schnell | Art::Kalender | Art::Ablage => 26.0, Art::Kontext | Art::Anzeige => 8.0, Art::Frage => 12.0, _ => 0.0 } }
    pub fn karte(self) -> bool { matches!(self, Art::Start | Art::Schnell | Art::Kalender | Art::Kontext | Art::Frage | Art::Name | Art::Ablage) }
    /// Geht über der Taskleiste auf und steht darum je nach Luft unter ihr höher oder tiefer
    pub fn ueber_leiste(self) -> bool { matches!(self, Art::Start | Art::Schnell | Art::Kalender | Art::Ablage | Art::Meldungen | Art::Anzeige | Art::Faenger) }
    /// Diese Flächen sind aus Glas, wenn es eingeschaltet ist. Desktop, Umbenennen und kleine Hinweise bleiben, wie sie sind.
    pub fn glas(self) -> bool { !matches!(self, Art::Grund | Art::Faenger | Art::Hinweis | Art::Name) }
    /// Lohnt es sich, das fertige Bild bis zum nächsten Öffnen zu behalten?
    pub fn behalten(self) -> bool { matches!(self, Art::Start | Art::Schnell | Art::Kalender) }
    /// Dauer des Öffnens in Sekunden bei normaler Geschwindigkeit
    fn dauer(self) -> f32 { match self { Art::Grund | Art::Leiste | Art::Meldungen => 0.0, Art::Faenger => 0.12, Art::Kontext | Art::Hinweis | Art::Name => 0.11, _ => 0.19 } }
}
/// Bildspeicher einer Fläche samt der Schritte, die darin schon gemalt sind. `offen`: was dem einzelnen Puffer noch fehlt.
/// Oben hat er so viele leere Zeilen, wie die Karte beim Öffnen gleitet: Die Bewegung selbst macht KWin auf der Grafikkarte.
#[derive(Default)]
pub struct Speicher { pool: Option<SlotPool>, puffer: Vec<(Buffer, Vec<Feld>)>, plan: Vec<Schritt>, mass: (i32, i32, i32) }
impl Speicher {
    /// Neue Schritte übernehmen; gibt die geänderten Felder zurück
    fn setzen(&mut self, neu: Vec<Schritt>, mass: (i32, i32, i32)) -> Vec<Feld> {
        let ganz = Feld::neu(0, 0, mass.0, mass.1); if self.mass != mass { *self = Self { mass, ..Default::default() } }
        let v = if self.puffer.is_empty() { vec![ganz] } else { plan::unterschied(&self.plan, &neu, ganz) }; self.plan = neu; for (_, o) in &mut self.puffer { o.extend(&v); if o.len() > 12 { *o = plan::zusammen(std::mem::take(o)) } } v
    }
    /// Einen freien Puffer auf den neusten Stand bringen
    fn malen(&mut self, shm: &Shm) -> Option<&Buffer> {
        let (b, h, oben) = self.mass; let zeile = b * 4; let voll = h + oben;
        if self.pool.is_none() { self.pool = SlotPool::new((zeile * voll) as usize, shm).map_err(|e| eprintln!("Bildspeicher: {e}")).ok() } let pool = self.pool.as_mut()?;
        let i = match (0..self.puffer.len()).find(|i| self.puffer[*i].0.canvas(pool).is_some()) { Some(i) => i, None => match pool.create_buffer(b, voll, zeile, wl_shm::Format::Argb8888) {
            // Der Platz kann von einem früheren Puffer stammen
            Ok((n, c)) => { c[..(oben * zeile) as usize].fill(0); self.puffer.push((n, vec![Feld::neu(0, 0, b, h)])); self.puffer.len() - 1 } Err(e) => { eprintln!("Bildspeicher: {e}"); return None } } };
        let felder = plan::zusammen(std::mem::take(&mut self.puffer[i].1)); let c = self.puffer[i].0.canvas(pool)?; plan::ausfuehren(&self.plan, &felder, &mut c[..(zeile * voll) as usize], b, oben); Some(&self.puffer[i].0)
    }
}
/// Alles, was beim Zeichnen einer Fläche entsteht und die Bedienung braucht
#[derive(Default)]
struct Notiz { zonen: Vec<Zone>, karten: Vec<Rechteck>, marken: HashMap<&'static str, Marke>, rollen: HashMap<String, Rolle>, weich: Weich }
struct Zeiger<'a> { maus: Option<(f32, f32)>, gedrueckt: Option<&'a str>, fokus: Option<&'a str> }
#[allow(clippy::too_many_arguments)]
fn planen(art: Art, n: &mut Notiz, zeiger: Zeiger, z: &Zustand, mittel: &mut Mittel, s: f32, (b, h): (f32, f32), schirm: (f32, f32), ort: (f32, f32), hier: bool, angelegt: bool) -> Vec<Schritt> {
    let f = if z.glas && art.glas() { Farben::glas(&z.einst) } else { Farben::von(&z.einst) }; n.zonen.clear(); n.karten.clear(); n.marken.clear(); for r in n.rollen.values_mut() { r.nr = 0 } let sa = &z.einst.schriften; mittel.schriftart(match art { Art::Start => &sa.menue.art, Art::Grund | Art::Name => &sa.desktop.art, _ => &sa.leiste.art }); let mut l = Leinwand::plan_neu(s, mittel);
    let mut m = Maler { l: &mut l, f, zonen: &mut n.zonen, weich: &mut n.weich, rollen: &mut n.rollen, maus: zeiger.maus, gedrueckt: zeiger.gedrueckt, fokus: zeiger.fokus, zo: (0.0, 0.0), schnitt: None, karten: &mut n.karten, marken: &mut n.marken };
    match art {
        Art::Grund => {} Art::Name => crate::ansicht::tisch::name(&mut m, z), Art::Leiste => leiste::leiste(&mut m, z, b, hier, angelegt),
        Art::Start => start::start(&mut m, z, (b, h), schirm),
        Art::Schnell => schnell::schnell(&mut m, z, b, h), Art::Ablage => ablage::ablage(&mut m, z, b, h), Art::Kalender => karten::kalender(&mut m, z, b, h), Art::Kontext => karten::kontext(&mut m, z, schirm, ort), Art::Frage => karten::frage(&mut m, z, b, h),
        Art::Meldungen => karten::meldungen(&mut m, z, b, h), Art::Anzeige => karten::anzeige(&mut m, z), Art::Hinweis => karten::hinweis(&mut m, z, b, h),
        // Fängt nur Klicks; bei der Nachfrage dunkelt er ab
        Art::Faenger => m.l.fuellen(malen::Farbe { r: 6, g: 8, b: 12, a: if z.frage.is_some() { 0.43 } else { 0.0 } })
    }
    n.weich.ende(); let p = l.plan(); mittel.schriftart(&sa.leiste.art); p // gemessen wird ausserhalb nur für Karten und Menüs
}
/// Eine Karte im Voraus malen, damit schon das erste Öffnen sofort da ist
pub fn vorbereiten(art: Art, sp: &mut Speicher, shm: &Shm, mittel: &mut Mittel, z: &Zustand, schirm: (f32, f32), s: f32) {
    let m = art.bau(z, mittel, schirm, (0.0, 0.0), false).mass; let t = z.einst.text(); let st = s * t; let mass = ((m.0 as f32 * s).round() as i32, (m.1 as f32 * s).round() as i32, (art.gleiten() * st).ceil() as i32);
    let mut n = Notiz::default(); n.weich.beginn(Duration::ZERO, 0.0); let p = planen(art, &mut n, Zeiger { maus: None, gedrueckt: None, fokus: None }, z, mittel, st, (m.0 as f32 / t, m.1 as f32 / t), schirm, (0.0, 0.0), true, false); sp.setzen(p, mass); sp.malen(shm);
}
pub struct Flaeche {
    pub nr: u64, pub art: Art, pub ausgabe: WlOutput,
    /// Bildschirm und Aufhängepunkt in Einheiten der Oberfläche (Punkte geteilt durch die Textgrösse `t`)
    pub schirm: (f32, f32), pub ort: (f32, f32), pub t: f32,
    pub viewport: Option<WpViewport>, pub bruch: Option<WpFractionalScaleV1>, alpha: Option<WpAlphaModifierSurfaceV1>, pub s: f32,
    /// Glas: Verbindung zum Weichzeichner, zuletzt gemeldeter Bereich; ob die Leiste als deckend gemeldet ist
    pub scheibe: Option<Scheibe>, weich: Vec<(i32, i32, i32, i32)>, deckend: bool, /// Die schwebende Leiste liegt gerade am Rand an
    pub angelegt: bool,
    /// Grösse in Punkten des Bildschirms, wie KWin sie vergibt
    pub mass: (u32, u32),
    pub bereit: bool, pub schmutzig: bool, wartet: bool, inhalt: bool, zuletzt: Option<Instant>,
    auf: f32, pub zu: bool, pub fertig: bool,
    n: Notiz, region: Vec<Rechteck>, pub druck: (f32, f32), lage: Option<kern::einstellungen::Lage>, gezeigt: (u32, u32), pub maus: Option<(f32, f32)>, pub fokus: Option<String>, pub gedrueckt: Option<String>,
    pub speicher: Speicher, karte: Option<Pixmap>, baender: Vec<(f32, f32)>, puffer: Vec<Buffer>, pool: Option<SlotPool>, pub layer: LayerSurface,
}
const GANZ: (f32, f32) = (0.0, 1e6);
impl Flaeche { /// Glas aus: KWin vergisst den Bereich mit dem nächsten Bild. Beim Wiedereinschalten entsteht er neu, denn das alte Protokoll verschwindet mit dem Effekt
    pub fn glas_weg(&mut self) { self.scheibe = None; self.weich.clear() } }
impl Drop for Flaeche { fn drop(&mut self) { self.scheibe = None; if let Some(a) = self.alpha.take() { a.destroy() } if let Some(b) = self.bruch.take() { b.destroy() } if let Some(v) = self.viewport.take() { v.destroy() } } }
/// Bildzeiten auf die Fehlerausgabe schreiben (nur zum Messen)
static MESSEN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("SUISSETUX_BILDZEITEN").is_some());
impl Flaeche {
    #[allow(clippy::too_many_arguments)]
    pub fn neu(nr: u64, art: Art, ausgabe: WlOutput, schirm: (f32, f32), ort: (f32, f32), t: f32, layer: LayerSurface, viewport: Option<WpViewport>, bruch: Option<WpFractionalScaleV1>, alpha: Option<WpAlphaModifierSurfaceV1>, s: f32, speicher: Speicher) -> Self {
        // Ohne die beiden Erweiterungen von KWin erscheint die Karte sofort
        let auf = if art.dauer() == 0.0 || viewport.is_none() || alpha.is_none() { 1.0 } else { 0.0 };
        Self { nr, art, ausgabe, schirm, ort, t, viewport, bruch, alpha, s, scheibe: None, weich: vec![], deckend: false, angelegt: false, mass: (0, 0), bereit: false, schmutzig: true, wartet: false, inhalt: true, zuletzt: None, auf, zu: false, fertig: false, n: Notiz::default(), region: vec![], druck: (0.0, 0.0), lage: None, gezeigt: (0, 0), maus: None, fokus: None, gedrueckt: None, speicher, karte: None, baender: vec![], puffer: vec![], pool: None, layer }
    }
    pub fn neu_zeichnen(&mut self) { if self.art == Art::Grund { self.karte = None; self.baender.fill(GANZ) } self.schmutzig = true; self.inhalt = true }
    /// Nur einen waagrechten Streifen neu zeichnen (Desktop)
    pub fn band(&mut self, a: f32, b: f32) { for v in &mut self.baender { *v = if v.0 > v.1 { (a, b) } else { (v.0.min(a), v.1.max(b)) } } self.schmutzig = true }
    /// Grösse in Einheiten der Oberfläche
    pub fn masse(&self) -> (f32, f32) { (self.mass.0 as f32 / self.t, self.mass.1 as f32 / self.t) }
    /// Masse und Lage neu bestimmen, ohne die Fläche zu ersetzen
    pub fn anpassen(&mut self, z: &Zustand, m: &mut Mittel) { let b = self.art.bau(z, m, self.schirm, self.ort, self.angelegt); self.layer.set_anchor(b.anker); self.layer.set_size(b.mass.0, b.mass.1); self.layer.set_exclusive_zone(b.zone); self.layer.set_margin(b.rand.0, b.rand.1, b.rand.2, b.rand.3); self.layer.commit(); self.neu_zeichnen() }
    /// Das gezeigte Bild füllt die ganze Breite (beim Ziehen am Rand des Startmenüs)
    pub fn ganz(&self) -> bool { self.gezeigt.0 as f32 / self.t + 1.5 >= self.schirm.0 }
    pub fn bild_gezeigt(&mut self) { self.wartet = false }
    /// Liegt der Punkt auf einer der sichtbaren Karten dieser Fläche?
    pub fn auf_karte(&self, x: f32, y: f32) -> bool { self.n.karten.iter().any(|k| k.innen(-14.0).enthaelt(x, y)) }
    /// Schliessen beginnt: keine Eingaben mehr, dann ausblenden
    pub fn schliessen(&mut self, comp: &CompositorState) { if self.zu { return } self.zu = true; self.schmutzig = true; self.zuletzt = None; self.n.zonen.clear(); self.layer.set_keyboard_interactivity(KeyboardInteractivity::None); if let Ok(r) = Region::new(comp) { self.layer.wl_surface().set_input_region(Some(r.wl_region())); } self.layer.commit(); if !self.bereit || self.auf <= 0.0 { self.fertig = true } }
    /// Tastatur zurückholen: KWin gibt sie nur bei einer Änderung des Wunsches
    pub fn tastatur_holen(&self) { for t in [KeyboardInteractivity::None, KeyboardInteractivity::Exclusive] { self.layer.set_keyboard_interactivity(t); self.layer.commit() } }
    /// Lage auf dem Schirm (linke obere Ecke)
    pub fn ursprung(&self, z: &Zustand) -> (f32, f32) {
        let (b, h) = (self.gezeigt.0 as f32 / self.t, self.gezeigt.1 as f32 / self.t); let unten = self.schirm.1 - z.einst.leiste_hoch() - z.einst.leiste_luft(self.angelegt); use kern::einstellungen::Lage;
        match self.art { Art::Leiste => (0.0, self.schirm.1 - leiste::hoehe(&z.einst)), Art::Start => (match self.lage { Some(Lage::Links) => 0.0, Some(Lage::Rechts) => self.schirm.0 - b, _ => (self.schirm.0 - b) / 2.0 }, unten - h), Art::Schnell | Art::Kalender | Art::Meldungen | Art::Ablage => (self.schirm.0 - b, unten - h), _ => (0.0, 0.0) }
    }
    pub fn zonen(&self) -> &[Zone] { &self.n.zonen }
    pub fn marke(&self, name: &str) -> Option<&Marke> { self.n.marken.get(name) }
    pub fn rollbar(&mut self, id: &str) -> Option<&mut Rolle> { self.n.rollen.get_mut(id).filter(|r| r.nr > 0) }
    pub fn rollstand(&self, id: &str) -> Option<&Rolle> { self.n.rollen.get(id).filter(|r| r.nr > 0) }
    pub fn rolle_weg(&mut self, id: &str) { self.n.rollen.remove(id); }
    pub fn rolle_nr(&mut self, nr: usize) -> Option<&mut Rolle> { self.n.rollen.values_mut().find(|r| nr > 0 && r.nr == nr) }
    /// Oberster rollbarer Bereich an dieser Stelle
    pub fn rolle(&mut self, x: f32, y: f32) -> Option<&mut Rolle> { self.n.rollen.values_mut().filter(|r| r.nr > 0 && r.r.enthaelt(x, y)).max_by_key(|r| r.nr) }
    /// In der Leiste gilt jeder Knopf über die ganze Höhe: Auch ganz am unteren Rand trifft die Maus ihn
    fn zeile(&self, (x, y): (f32, f32)) -> (f32, f32) { let h = self.masse().1; (x, if self.art == Art::Leiste && (0.0..=h).contains(&y) { h / 2.0 } else { y }) }
    pub fn treffer(&self, x: f32, y: f32) -> Option<&Zone> { let (x, y) = self.zeile((x, y)); self.n.zonen.iter().rev().find(|z| z.r.enthaelt(x, y)) }
    pub fn zone(&self, id: &str) -> Option<&Zone> { self.n.zonen.iter().rev().find(|z| z.id == id) }
    pub fn will_zeichnen(&self) -> bool { self.bereit && self.schmutzig && !self.wartet && !self.fertig }

    /// Desktop: das Hintergrundbild liegt fertig in `karte`, darüber kommen die Symbole. Gezeichnet und gemeldet werden nur geänderte Streifen.
    fn grund<D>(&mut self, qh: &QueueHandle<D>, shm: &Shm, comp: &CompositorState, mittel: &mut Mittel, z: &Zustand) where D: wayland_client::Dispatch<wayland_client::protocol::wl_callback::WlCallback, FrameCallbackData> + 'static {
        let (b, h) = self.masse(); let sk = self.s * self.t; let f = Farben::von(&z.einst); let (pb, ph) = ((self.mass.0 as f32 * self.s).round().max(1.0) as u32, (self.mass.1 as f32 * self.s).round().max(1.0) as u32); let zeile = pb as i32 * 4; let tisch = z.tisch.nr == self.nr;
        if self.puffer.first().is_some_and(|p| p.stride() != zeile || p.height() != ph as i32) { self.puffer.clear(); self.baender.clear() }
        if self.karte.as_ref().is_none_or(|k| k.width() != pb || k.height() != ph) {
            let Some(mut k) = Pixmap::new(pb, ph) else { return }; self.n.zonen.clear(); let mut l = Leinwand::bild_neu(k.as_mut(), sk, &mut *mittel, (0.0, 0.0));
            leiste::hintergrund(&mut Maler { l: &mut l, f, zonen: &mut self.n.zonen, weich: &mut self.n.weich, rollen: &mut self.n.rollen, maus: None, gedrueckt: None, fokus: None, zo: (0.0, 0.0), schnitt: None, karten: &mut self.n.karten, marken: &mut self.n.marken }, z, b, h); self.karte = Some(k); self.baender.fill(GANZ)
        }
        let Some(pool) = (match &mut self.pool { Some(p) => Some(p), None => { self.pool = SlotPool::new((pb * ph * 4) as usize, shm).map_err(|e| eprintln!("Bildspeicher: {e}")).ok(); self.pool.as_mut() } }) else { return };
        let i = match (0..self.puffer.len()).find(|i| self.puffer[*i].canvas(pool).is_some()) { Some(i) => i, None => match pool.create_buffer(pb as i32, ph as i32, zeile, wl_shm::Format::Argb8888) { Ok((n, _)) => { self.puffer.push(n); self.baender.push(GANZ); self.puffer.len() - 1 } Err(e) => { eprintln!("Bildspeicher: {e}"); return } } };
        let band = std::mem::replace(&mut self.baender[i], (1.0, 0.0)); let y0 = ((band.0 * sk).floor().max(0.0) as u32).min(ph); let y1 = ((band.1 * sk).ceil().max(0.0) as u32).min(ph); self.schmutzig = false; if y1 <= y0 { return }
        let (Some(px), Some(karte)) = (self.puffer[i].canvas(pool), &self.karte) else { return }; let (von, bis) = ((y0 * pb * 4) as usize, (y1 * pb * 4) as usize); let teil = &mut px[von..bis]; teil.copy_from_slice(&karte.data()[von..bis]);
        if tisch && let Some(pm) = PixmapMut::from_bytes(teil, pb, y1 - y0) { mittel.schriftart(&z.einst.schriften.desktop.art); crate::ansicht::tisch::zeichnen(&mut Leinwand::bild_neu(pm, sk, mittel, (0.0, -(y0 as f32) / sk)), f, z, karte, y0 as f32 / sk, y1 as f32 / sk); mittel.schriftart(&z.einst.schriften.leiste.art) } malen::nach_bgra(teil);
        let o = self.layer.wl_surface().clone(); if self.puffer[i].attach_to(&o).is_err() { return } if let Some(v) = &self.viewport { v.set_destination(self.mass.0 as i32, self.mass.1 as i32) } else { o.set_buffer_scale(self.s.round() as i32) }
        if let Ok(r) = Region::new(comp) { r.add(0, 0, self.mass.0 as i32, self.mass.1 as i32); o.set_opaque_region(Some(r.wl_region())) } o.damage_buffer(0, y0 as i32, pb as i32, (y1 - y0) as i32); o.frame(qh, FrameCallbackData(o.clone())); o.commit(); self.wartet = true; self.gezeigt = self.mass;
        // Weitere Bildschirme ohne Symbole ändern sich kaum: Speicher freigeben
        if !tisch { let p = self.puffer.swap_remove(i); self.puffer = vec![p]; self.baender = vec![(1.0, 0.0)] }
    }
    pub fn zeichnen<D>(&mut self, qh: &QueueHandle<D>, shm: &Shm, comp: &CompositorState, mittel: &mut Mittel, z: &Zustand) where D: wayland_client::Dispatch<wayland_client::protocol::wl_callback::WlCallback, FrameCallbackData> + 'static {
        if self.mass.0 == 0 || self.mass.1 == 0 { return } if self.art == Art::Grund { return self.grund(qh, shm, comp, mittel, z) }
        let tempo = z.einst.tempo().faktor(); let jetzt = Instant::now(); let erstes = self.gezeigt == (0, 0); let dt = self.zuletzt.map(|v| jetzt - v).unwrap_or(Duration::from_millis(6)).min(Duration::from_millis(34));
        // Öffnen und Schliessen. Das erste Bild ist noch unsichtbar: Die Bewegung beginnt erst, wenn der Inhalt auf der Grafikkarte liegt, darum springt sie nie.
        let ziel = if self.zu { 0.0 } else { 1.0 }; let d = self.art.dauer() * tempo * if self.zu { 0.65 } else { 1.0 }; let bewegt = self.auf != ziel;
        if bewegt { if d <= 0.0 || self.alpha.is_none() { self.auf = ziel } else if !erstes { let s = dt.as_secs_f32() / d; self.auf = if ziel > self.auf { (self.auf + s).min(1.0) } else { (self.auf - s).max(0.0) } } }
        if self.zu && self.auf <= 0.0 { self.fertig = true; return }
        let e = 1.0 - (1.0 - self.auf).powi(3); let sk = self.s * self.t;
        let mass = if self.art == Art::Faenger { (1, 1, 0) } else { ((self.mass.0 as f32 * self.s).round().max(1.0) as i32, (self.mass.1 as f32 * self.s).round().max(1.0) as i32, (self.art.gleiten() * sk).ceil() as i32) };
        let o = self.layer.wl_surface().clone(); let mut weiter = false; let mut neu = false; let mut felder = vec![]; let mut t_plan = Duration::ZERO;
        if self.inhalt || erstes || self.speicher.mass != mass {
            self.n.weich.beginn(dt, tempo); let hier = z.offen_auf.as_ref().is_none_or(|o| *o == self.ausgabe); let zeiger = Zeiger { maus: self.maus.map(|m| self.zeile(m)), gedrueckt: self.gedrueckt.as_deref(), fokus: self.fokus.as_deref() }; let m = self.masse();
            let p = planen(self.art, &mut self.n, zeiger, z, mittel, sk, m, self.schirm, self.ort, hier, self.angelegt); weiter = self.n.weich.weiter; if self.zu { self.n.zonen.clear() }
            felder = self.speicher.setzen(p, mass); t_plan = jetzt.elapsed(); if erstes || self.gezeigt != self.mass { felder = vec![Feld::neu(0, 0, mass.0, mass.1)] }
            if !felder.is_empty() { let Some(b) = self.speicher.malen(shm) else { return }; if b.attach_to(&o).is_err() { return } neu = true; for f in &felder { o.damage_buffer(f.x0, f.y0 + mass.2, f.b(), f.h()) } }
        }
        if let Some(v) = &self.viewport { if neu || bewegt { let y = (mass.2 as f32 - (1.0 - e) * self.art.gleiten() * sk).clamp(0.0, mass.2 as f32); v.set_source(0.0, y as f64, mass.0 as f64, mass.1 as f64); v.set_destination(self.mass.0 as i32, self.mass.1 as i32) } } else { o.set_buffer_scale(self.s.round() as i32) }
        if let Some(a) = &self.alpha && (bewegt || erstes) { a.set_multiplier((e as f64 * u32::MAX as f64) as u32) }
        // Maus nur auf den Karten annehmen, der Schatten lässt durch. Beim ersten Bild immer setzen, auch ohne Karte: Sonst nähme die ganze Fläche jeden Klick an
        let r2 = |r: &Region, k: &Rechteck, t: f32| r.add((k.x * t) as i32, (k.y * t) as i32, (k.b * t).ceil() as i32, (k.h * t).ceil() as i32);
        if self.art != Art::Faenger && !self.zu && (erstes || self.region != self.n.karten) { if let Ok(r) = Region::new(comp) { if !matches!(self.art, Art::Anzeige | Art::Hinweis) { for k in &self.n.karten { r2(&r, k, self.t) } } o.set_input_region(Some(r.wl_region())); } self.region = self.n.karten.clone() }
        let voll = !z.glas && !z.einst.leiste_schwebend; if self.art == Art::Leiste && self.deckend != voll { self.deckend = voll; if !voll { o.set_opaque_region(None) } else if let Ok(r) = Region::new(comp) { r.add(0, 0, 32767, 32767); o.set_opaque_region(Some(r.wl_region())) } }
        // Der Weichzeichner geht mit der Karte mit. KWin blendet ihn nicht aus, darum endet er beim Schliessen, sobald die Karte nur noch blass ist.
        if let Some(g) = &mut self.scheibe { let v = if z.glas && e > if self.zu { 0.4 } else { 0.0 } { glas::bereich(&plan::glasflaechen(&self.speicher.plan), self.s, (1.0 - e) * self.art.gleiten() * self.t) } else { vec![] }; if v != self.weich { g.setzen(comp, &v); self.weich = v } }
        self.inhalt = weiter; self.schmutzig = weiter || self.auf != ziel; self.zuletzt = self.schmutzig.then_some(jetzt); self.lage = Some(z.einst.menue.lage);
        if *MESSEN && self.art != Art::Faenger { eprintln!("BILD {:?} auf {:.2} {}x{} planen {:.2} ms malen {:.2} ms abstand {:.1} ms neu {:.0} kP", self.art, self.auf, mass.0, mass.1, t_plan.as_secs_f64() * 1e3, (jetzt.elapsed() - t_plan).as_secs_f64() * 1e3, dt.as_secs_f64() * 1e3, felder.iter().map(|f| f.punkte()).sum::<i64>() as f64 / 1e3) }
        // Hat sich nichts geändert, braucht auch KWin nichts zu tun – ausser eine Bewegung läuft noch
        if !neu && !bewegt && !self.schmutzig { o.commit(); return }
        o.frame(qh, FrameCallbackData(o.clone())); o.commit(); self.wartet = true; self.gezeigt = self.mass;
    }
}
