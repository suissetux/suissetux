// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bildschirme: Name und Fähigkeiten aus der EDID, die eingestellte Auflösung und Bildrate vom Fensterverwalter
use crate::{edid, format, wurzel::Wurzel};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, globals::{GlobalListContents, registry_queue_init}, protocol::{wl_output, wl_registry}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bildschirm { pub anschluss: String, pub edid: edid::Bildschirm, /// (Breite, Höhe, Tausendstel Hertz)
    pub modus: Option<(u32, u32, u32)>, /// Eigene Auflösung laut Kernel; die EDID allein nennt bei sehr breiten Bildschirmen oft eine kleinere
    pub eigene: Option<(u32, u32)>, pub intern: bool }
/// Anschluss mit Breite, Höhe und Tausendstel Hertz
type Modus = (String, (u32, u32, u32));
#[derive(Default)]
struct Sammler(Vec<Modus>);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Sammler { fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<wl_output::WlOutput, usize> for Sammler {
    fn event(s: &mut Self, _: &wl_output::WlOutput, e: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some(z) = s.0.get_mut(*i) else { return }; match e { wl_output::Event::Mode { flags: WEnum::Value(f), width, height, refresh } if f.contains(wl_output::Mode::Current) => z.1 = (width.max(0) as u32, height.max(0) as u32, refresh.max(0) as u32), wl_output::Event::Name { name } => z.0 = name, _ => {} }
    }
}
/// Eingestellte Modi je Anschluss; ohne Wayland leer
fn modi() -> Option<Vec<Modus>> {
    let c = Connection::connect_to_env().ok()?; let (g, mut q) = registry_queue_init::<Sammler>(&c).ok()?; let h = q.handle(); let mut s = Sammler::default(); let mut alle = vec![];
    for x in g.contents().clone_list() { if x.interface == "wl_output" && x.version >= 4 { s.0.push(Default::default()); alle.push(g.registry().bind::<wl_output::WlOutput, _, _>(x.name, 4, &h, s.0.len() - 1)) } } q.roundtrip(&mut s).ok()?; for o in alle { o.release() } let _ = c.flush(); Some(s.0)
}
pub fn bildschirme(w: &Wurzel) -> Vec<Bildschirm> {
    let modi = if w.echt() { modi().unwrap_or_default() } else { vec![] };
    w.ordner("/sys/class/drm").into_iter().filter(|n| n.starts_with("card") && n.contains('-')).filter_map(|n| {
        let o = format!("/sys/class/drm/{n}"); if w.text(&format!("{o}/status")).as_deref() != Some("connected") { return None } let a = n.split_once('-')?.1.to_string(); if a.starts_with("Writeback") { return None }
        Some(Bildschirm { edid: w.bytes(&format!("{o}/edid"), 4096).and_then(|b| edid::lesen(&b)).unwrap_or_default(), modus: modi.iter().find(|m| m.0 == a && m.1.0 > 0).map(|m| m.1), eigene: w.datei(&format!("{o}/modes")).and_then(|t| { let (b, h) = t.lines().next()?.split_once('x')?; Some((b.parse().ok()?, h.trim_end_matches('i').parse().ok()?)) }), intern: a.starts_with("eDP") || a.starts_with("LVDS") || a.starts_with("DSI"), anschluss: a })
    }).collect()
}
impl Bildschirm {
    /// „5120 × 2160“: eingestellt, sonst die eigene Auflösung des Geräts
    pub fn aufloesung(&self) -> String { let (b, h) = self.modus.map(|m| (m.0, m.1)).or(self.eigene).unwrap_or((self.edid.breite, self.edid.hoehe)); if b > 0 && h > 0 { format!("{b} × {h}") } else { String::new() } }
    pub fn hertz(&self) -> Option<String> { self.modus.filter(|m| m.2 > 0).map(|m| format!("{} Hz", format::knapp((m.2 as f64 / 1000.0).round(), 0))) }
    pub fn name(&self) -> String { let e = &self.edid; if e.modell.is_empty() { e.hersteller.clone() } else if e.modell.to_lowercase().starts_with(&e.hersteller.to_lowercase()) { e.modell.clone() } else { format!("{} {}", e.hersteller, e.modell).trim().into() } }
    pub fn buchse(&self) -> &str { let a = self.anschluss.as_str(); if self.intern { "" } else if a.starts_with("DP") { "DisplayPort" } else if a.starts_with("HDMI") { "HDMI" } else if a.starts_with("DVI") { "DVI" } else if a.starts_with("VGA") { "VGA" } else { "" } }
}
