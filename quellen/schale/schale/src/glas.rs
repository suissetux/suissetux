// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Glas: sagt KWin, wo es hinter unseren Flächen weichzeichnen soll, und weiss, ob es das gerade kann.
//! KWin ab 6.7 spricht `ext-background-effect-v1`, ältere das eigene Protokoll von KDE. Kann KWin es nicht (kein OpenGL, Effekt aus), bleibt alles deckend.
use crate::wayland::Schale;
use malen::{Rechteck, plan::treppe};
use smithay_client_toolkit::{compositor::{CompositorState, Region}, dispatch2::Dispatch2, registry::RegistryHandler};
use wayland_client::{Connection, Proxy, QueueHandle, WEnum, globals::GlobalList, protocol::wl_surface::WlSurface};
use wayland_protocols::ext::background_effect::v1::client::{ext_background_effect_manager_v1::{self as em, ExtBackgroundEffectManagerV1}, ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1};
use wayland_protocols_plasma::blur::client::{org_kde_kwin_blur::OrgKdeKwinBlur, org_kde_kwin_blur_manager::OrgKdeKwinBlurManager};

const NEU: &str = "ext_background_effect_manager_v1"; const ALT: &str = "org_kde_kwin_blur_manager";
#[derive(Default)]
pub struct Glaswerk { neu: Option<ExtBackgroundEffectManagerV1>, kann: bool, /// Das alte Protokoll gibt es nur, solange der Effekt läuft
    alt: Option<(u32, OrgKdeKwinBlurManager)> }
/// Was KWin zu einer Fläche weiss. Beim alten Protokoll beachtet KWin einen geänderten Bereich nur an einem neuen Objekt, darum gibt es je Änderung eines
pub enum Scheibe { Neu(ExtBackgroundEffectSurfaceV1), Alt(OrgKdeKwinBlurManager, WlSurface, QueueHandle<Schale>, Option<OrgKdeKwinBlur>) }
pub struct Still;
impl Dispatch2<ExtBackgroundEffectManagerV1, Schale> for Still { fn event(&self, s: &mut Schale, _: &ExtBackgroundEffectManagerV1, e: em::Event, _: &Connection, _: &QueueHandle<Schale>) {
    if let em::Event::Capabilities { flags } = e { s.glaswerk.kann = matches!(flags, WEnum::Value(f) if f.contains(em::Capability::Blur)) }
} }
impl Dispatch2<ExtBackgroundEffectSurfaceV1, Schale> for Still { fn event(&self, _: &mut Schale, _: &ExtBackgroundEffectSurfaceV1, _: <ExtBackgroundEffectSurfaceV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<OrgKdeKwinBlurManager, Schale> for Still { fn event(&self, _: &mut Schale, _: &OrgKdeKwinBlurManager, _: <OrgKdeKwinBlurManager as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<OrgKdeKwinBlur, Schale> for Still { fn event(&self, _: &mut Schale, _: &OrgKdeKwinBlur, _: <OrgKdeKwinBlur as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl RegistryHandler<Schale> for Glaswerk {
    fn new_global(s: &mut Schale, _: &Connection, qh: &QueueHandle<Schale>, name: u32, art: &str, _: u32) { let r = s.registry.registry().clone(); match art { ALT => s.glaswerk.alt = Some((name, r.bind(name, 1, qh, Still))), NEU if s.glaswerk.neu.is_none() => s.glaswerk.neu = Some(r.bind(name, 1, qh, Still)), _ => {} } }
    fn remove_global(s: &mut Schale, _: &Connection, _: &QueueHandle<Schale>, name: u32, _: &str) { if s.glaswerk.alt.as_ref().is_some_and(|a| a.0 == name) { s.glaswerk.alt = None } }
}
impl Glaswerk {
    pub fn neu(g: &GlobalList, qh: &QueueHandle<Schale>) -> Self {
        let alt = g.contents().with_list(|l| l.iter().find(|x| x.interface == ALT).map(|x| x.name)).map(|n| (n, g.registry().bind(n, 1, qh, Still))); Self { neu: g.bind(qh, 1..=1, Still).ok(), kann: false, alt }
    }
    /// Zeichnet KWin jetzt weich?
    pub fn kann(&self) -> bool { self.neu.is_some() && self.kann || self.neu.is_none() && self.alt.is_some() }
    pub fn fuer(&self, o: &WlSurface, qh: &QueueHandle<Schale>) -> Option<Scheibe> {
        if let Some(m) = &self.neu { return Some(Scheibe::Neu(m.get_background_effect(o, qh, Still))) } self.alt.as_ref().map(|(_, m)| Scheibe::Alt(m.clone(), o.clone(), qh.clone(), None))
    }
}
impl Scheibe {
    /// Gilt ab dem nächsten Bild der Fläche. Leer heisst: nirgends.
    pub fn setzen(&mut self, comp: &CompositorState, v: &[(i32, i32, i32, i32)]) {
        let r = (!v.is_empty()).then(|| Region::new(comp).ok()).flatten(); if let Some(r) = &r { for (x, y, b, h) in v { r.add(*x, *y, *b, *h) } }
        match self { Self::Neu(s) => s.set_blur_region(r.as_ref().map(|r| r.wl_region())),
            // Ein leerer Bereich hiesse im alten Protokoll „die ganze Fläche“
            Self::Alt(m, o, qh, b) => { let neu = r.as_ref().map(|r| { let n = m.create(o, qh, Still); n.set_region(Some(r.wl_region())); n.commit(); n }); if neu.is_none() { m.unset(o) } if let Some(alt) = std::mem::replace(b, neu) { alt.release() } } }
    }
}
impl Drop for Scheibe { fn drop(&mut self) { match self { Self::Neu(s) => s.destroy(), Self::Alt(m, o, _, b) => if let Some(b) = b.take() { m.unset(o); b.release() } } } }
/// Bereich in Punkten der Fläche: `s` Bildpunkte je Punkt, `dy` so weit ist die Karte noch verschoben
pub fn bereich(glas: &[(Rechteck, f32)], s: f32, dy: f32) -> Vec<(i32, i32, i32, i32)> { glas.iter().flat_map(|(q, r)| treppe(Rechteck::neu(q.x / s, q.y / s + dy, q.b / s, q.h / s), r / s)).collect() }
