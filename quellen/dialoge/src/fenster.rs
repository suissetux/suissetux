// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Verbindung zu KWin: zeigt genau einen Inhalt, entweder als Karte über allem (layer-shell) oder als gewöhnliches Fenster mit dem Rahmen von KWin.
//! Gezeichnet wird auf dem Prozessor. Darum erscheint die Passwortkarte auch ohne funktionierenden Grafiktreiber.
use crate::{Fehler, baukasten::{Farben, Maler, Rolle, Weich, Zone, Zonenart}, feld::Feld};
use calloop::{EventLoop, LoopHandle, channel, timer::{TimeoutAction, Timer}};
use calloop_wayland_source::WaylandSource;
use kern::einstellungen::Einstellungen;
use malen::{Leinwand, Mittel, Rechteck, Stil, plan::{self, Feld as Fleck, Schritt}};
use smithay_client_toolkit::{activation::{ActivationHandler, ActivationState, RequestData}, compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region}, data_device_manager::{DataDeviceManagerState, WritePipe, data_device::{DataDevice, DataDeviceHandler}, data_offer::{DataOfferHandler, DragOffer}, data_source::{CopyPasteSource, DataSourceHandler}}, delegate_dispatch2, delegate_registry, dispatch2::Dispatch2, output::{OutputHandler, OutputState}, registry::{ProvidesRegistryState, RegistryState}, registry_handlers,
    seat::{Capability, SeatHandler, SeatState, keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers}, pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer}, touch::TouchHandler},
    shell::{WaylandSurface, wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure}, xdg::{XdgShell, XdgSurface, window::{Window, WindowConfigure, WindowDecorations, WindowHandler}}}, shm::{Shm, ShmHandler, slot::{Buffer, SlotPool}}};
use std::{any::Any, collections::HashMap, io::{Read, Write}, num::NonZeroU32, time::{Duration, Instant, SystemTime}};
use wayland_client::{Connection, Proxy, QueueHandle, globals::registry_queue_init, protocol::{wl_callback::{self, WlCallback}, wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_keyboard::WlKeyboard, wl_output::{Transform, WlOutput}, wl_pointer::WlPointer, wl_seat::WlSeat, wl_shm, wl_surface::WlSurface, wl_touch::WlTouch}};
use wayland_protocols::{xdg::foreign::zv2::client::{zxdg_imported_v2::ZxdgImportedV2, zxdg_importer_v2::ZxdgImporterV2}, wp::{alpha_modifier::v1::client::{wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1, wp_alpha_modifier_v1::WpAlphaModifierV1}, fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::{self, WpFractionalScaleV1}}, text_input::zv3::client::{zwp_text_input_manager_v3::ZwpTextInputManagerV3, zwp_text_input_v3::{self, ZwpTextInputV3}}, viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter}},
    xdg::toplevel_icon::v1::client::{xdg_toplevel_icon_manager_v1::{self, XdgToplevelIconManagerV1}, xdg_toplevel_icon_v1::XdgToplevelIconV1}};

/// Platz um eine schwebende Karte für den Schatten
pub const RAND: f32 = 48.0;
pub const KENNUNG: &str = "suidialog";
#[derive(Clone, Debug, PartialEq)]
pub enum Art { Karte, /// `fest`: Grösse nicht verstellbar; sonst gilt `kleinst`
    Fenster { titel: String, symbol: String, fest: bool, eltern: String, kleinst: (f32, f32) } }
/// Was von aussen kommt (andere Fäden)
#[derive(Debug)]
pub enum Nachricht { /// Das erste Bild ist bei KWin angekommen
    Gezeigt, Anfrage(Box<crate::polkit::Anfrage>), Weg, Pam(u32, crate::helfer::Pam), Fort(crate::fortschritt::Fort), Netz(crate::netz::Meldung) }
/// Was ein Inhalt am Fenster ändern kann
pub struct Lage { pub ende: bool, pub fokus: Option<String>, pub ring: bool, pub wackeln: Option<Instant>, pub feststell: bool, pub kopieren: Option<String>, pub zeigen: Option<(&'static str, f32, f32)>, /// So hoch darf die Fläche höchstens sein
    pub hoechst: f32, fristen: Vec<(Duration, u32)> }
impl Lage { pub fn frist(&mut self, d: Duration, nr: u32) { self.fristen.push((d, nr)) } pub fn neu() -> Self { Self { ende: false, fokus: None, ring: false, wackeln: None, feststell: false, kopieren: None, zeigen: None, hoechst: f32::INFINITY, fristen: vec![] } } }
pub trait Inhalt: Any {
    fn art(&self) -> Art;
    /// Name der App für KWin und Taskleiste
    fn kennung(&self) -> &str { KENNUNG }
    /// Gibt es schon etwas zu zeigen? Eine vorbereitete Karte wartet so auf ihre Anfrage.
    fn sichtbar(&self) -> bool { true }
    /// Verbunden, Schriften geladen: Ab jetzt ginge es sofort
    fn bereit(&mut self) {}
    /// Einmal vor dem ersten Bild
    fn beginn(&mut self, _: &mut Lage) {}
    /// Gewünschte Grösse in Einheiten der Oberfläche
    fn masse(&mut self, m: &mut Mittel, l: &Lage) -> (f32, f32);
    fn zeichnen(&mut self, m: &mut Maler, b: f32, h: f32, l: &Lage);
    /// Knopf gedrückt; „enter“ ist die Eingabetaste ohne gewählten Knopf
    fn druck(&mut self, id: &str, l: &mut Lage);
    fn doppelt(&mut self, _: &str, _: &mut Lage) {}
    /// Regler verschoben, 0…1
    fn regler(&mut self, _: &str, _: f32, _: &mut Lage) {}
    fn feld(&mut self, _: &str) -> Option<&mut Feld> { None }
    fn geaendert(&mut self, _: &str, _: &mut Lage) {}
    /// Tasten, die kein Feld gebraucht hat; `true` = erledigt
    fn taste(&mut self, _: Keysym, _: Option<&str>, _: &mut Lage) -> bool { false }
    /// Esc, das Kreuz oben rechts
    fn schliessen(&mut self, l: &mut Lage);
    fn frist(&mut self, _: u32, _: &mut Lage) {}
    fn nachricht(&mut self, _: Nachricht, _: &mut Lage) {}
}
enum Huelle { Karte(LayerSurface), Fenster(Window) }
impl Huelle { fn o(&self) -> &WlSurface { match self { Self::Karte(l) => l.wl_surface(), Self::Fenster(w) => w.wl_surface() } } }
/// Bildspeicher samt der Schritte, die darin schon gemalt sind (gleiches Vorgehen wie im Desktop)
#[derive(Default)]
struct Speicher { pool: Option<SlotPool>, puffer: Vec<(Buffer, Vec<Fleck>)>, plan: Vec<Schritt>, mass: (i32, i32) }
impl Speicher {
    fn setzen(&mut self, neu: Vec<Schritt>, mass: (i32, i32)) -> Vec<Fleck> {
        let ganz = Fleck::neu(0, 0, mass.0, mass.1); if self.mass != mass { *self = Self { mass, ..Default::default() } }
        let v = if self.puffer.is_empty() { vec![ganz] } else { plan::unterschied(&self.plan, &neu, ganz) }; self.plan = neu; for (_, o) in &mut self.puffer { o.extend(&v); if o.len() > 12 { *o = plan::zusammen(std::mem::take(o)) } } v
    }
    fn malen(&mut self, shm: &Shm) -> Option<&Buffer> {
        let (b, h) = self.mass; let zeile = b * 4; if self.pool.is_none() { self.pool = SlotPool::new((zeile * h) as usize, shm).map_err(|e| eprintln!("Bildspeicher: {e}")).ok() } let pool = self.pool.as_mut()?;
        let i = match (0..self.puffer.len()).find(|i| self.puffer[*i].0.canvas(pool).is_some()) { Some(i) => i, None => match pool.create_buffer(b, h, zeile, wl_shm::Format::Argb8888) { Ok((n, _)) => { self.puffer.push((n, vec![Fleck::neu(0, 0, b, h)])); self.puffer.len() - 1 } Err(e) => { eprintln!("Bildspeicher: {e}"); return None } } };
        let felder = plan::zusammen(std::mem::take(&mut self.puffer[i].1)); let c = self.puffer[i].0.canvas(pool)?; plan::ausfuehren(&self.plan, &felder, &mut c[..(zeile * h) as usize], b, 0); Some(&self.puffer[i].0)
    }
}
struct Flaeche {
    huelle: Huelle, viewport: Option<WpViewport>, bruch: Option<WpFractionalScaleV1>, alpha: Option<WpAlphaModifierSurfaceV1>, s: f32, mass: (u32, u32), wunsch: (u32, u32), bereit: bool, schmutzig: bool, wartet: bool, gezeigt: bool, auf: f32, /// Zuletzt an KWin gemeldete Deckkraft
    auf_ist: f32, zuletzt: Option<Instant>, seit: Instant, sp: Speicher,
    zonen: Vec<Zone>, weich: Weich, rollen: HashMap<&'static str, Rolle>, maus: Option<(f32, f32)>, gedrueckt: Option<(String, (f32, f32), Zonenart)>, region: Option<Rechteck>, titel: String, symbol: String,
}
impl Drop for Flaeche { fn drop(&mut self) { if let Some(a) = self.alpha.take() { a.destroy() } if let Some(b) = self.bruch.take() { b.destroy() } if let Some(v) = self.viewport.take() { v.destroy() } } }
/// Dunkler Grund hinter der Karte, je Bildschirm einer: ein einziger Bildpunkt, den KWin streckt
struct Grund { layer: LayerSurface, viewport: WpViewport, alpha: Option<WpAlphaModifierSurfaceV1>, ausgabe: WlOutput, fertig: bool }
impl Drop for Grund { fn drop(&mut self) { if let Some(a) = self.alpha.take() { a.destroy() } self.viewport.destroy() } }
struct Fenster {
    registry: RegistryState, sitze: SeatState, ausgaben: OutputState, shm: Shm, comp: CompositorState, layer: Option<LayerShell>, xdg: Option<XdgShell>, viewporter: Option<WpViewporter>, bruch: Option<WpFractionalScaleManagerV1>, alpha: Option<WpAlphaModifierV1>, symbole: Option<XdgToplevelIconManagerV1>, eltern: Option<ZxdgImporterV2>, hilfe: Option<ZwpTextInputManagerV3>, aktivierung: Option<ActivationState>, daten: Option<DataDeviceManagerState>,
    qh: QueueHandle<Self>, conn: Connection, lh: LoopHandle<'static, Self>, sitz: Option<WlSeat>, tastatur: Option<WlKeyboard>, maus: Option<ThemedPointer>, finger: Option<WlTouch>, eingabe: Option<ZwpTextInputV3>, eingabe_an: bool, eingabe_nr: u32, eingabe_text: Option<String>, eingabe_weg: (u32, u32), ablage: Option<DataDevice>, quelle: Option<(CopyPasteSource, String)>, serie: u32, mods: Modifiers, zeiger: CursorIcon,
    mittel: Mittel, einst: Einstellungen, einst_stand: Option<SystemTime>, inhalt: Box<dyn Inhalt>, lage: Lage, fl: Option<Flaeche>, grund: Vec<Grund>, grund_seit: Option<Instant>, grundpool: Option<SlotPool>, begonnen: bool, los: Instant, klick: Option<(String, Instant)>, neu: bool,
}
struct Still; struct Bruch; struct Gezeigt; struct Hilfe;
macro_rules! still { ($($t:ty),*) => { $(impl Dispatch2<$t, Fenster> for Still { fn event(&self, _: &mut Fenster, _: &$t, _: <$t as Proxy>::Event, _: &Connection, _: &QueueHandle<Fenster>) {} })* } }
still!(WpViewporter, WpViewport, WpAlphaModifierV1, WpAlphaModifierSurfaceV1, WpFractionalScaleManagerV1, ZwpTextInputManagerV3, XdgToplevelIconV1, ZxdgImporterV2, ZxdgImportedV2);
impl Dispatch2<XdgToplevelIconManagerV1, Fenster> for Still { fn event(&self, _: &mut Fenster, _: &XdgToplevelIconManagerV1, _: xdg_toplevel_icon_manager_v1::Event, _: &Connection, _: &QueueHandle<Fenster>) {} }
impl Dispatch2<WpFractionalScaleV1, Fenster> for Bruch { fn event(&self, s: &mut Fenster, _: &WpFractionalScaleV1, e: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<Fenster>) { if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e && let Some(f) = &mut s.fl { let v = scale as f32 / 120.0; if f.s != v { f.s = v; f.schmutzig = true } } } }
impl Dispatch2<WlCallback, Fenster> for Gezeigt { fn event(&self, s: &mut Fenster, _: &WlCallback, _: wl_callback::Event, _: &Connection, _: &QueueHandle<Fenster>) { s.inhalt.nachricht(Nachricht::Gezeigt, &mut s.lage) } }
/// Bildschirmtastatur und Eingabehilfen (text-input): Auf einem Tablet ohne Tastatur käme man sonst nicht an sein Passwort
impl Dispatch2<ZwpTextInputV3, Fenster> for Hilfe { fn event(&self, s: &mut Fenster, _: &ZwpTextInputV3, e: zwp_text_input_v3::Event, _: &Connection, _: &QueueHandle<Fenster>) {
    use zwp_text_input_v3::Event as E; match e {
        E::Enter { .. } => { s.eingabe_an = true; s.eingabe_melden() } E::Leave { .. } => s.eingabe_an = false, E::CommitString { text } => s.eingabe_text = text, E::DeleteSurroundingText { before_length, after_length } => s.eingabe_weg = (before_length, after_length),
        E::Done { .. } => { let (vor, nach) = std::mem::take(&mut s.eingabe_weg); let text = s.eingabe_text.take(); let Some(id) = s.lage.fokus.clone() else { return }; let Some(f) = s.inhalt.feld(&id) else { return }; if vor + nach == 0 && text.is_none() { return } let ziel = f.stelle().saturating_sub(vor as usize); while f.stelle() > ziel { f.rueck(false) } if nach > 0 { f.entfernen(false) } if let Some(t) = text { f.ein(&t) } s.inhalt.geaendert(&id, &mut s.lage); s.neu = true }
        _ => {}
    }
} }
delegate_dispatch2!(Fenster); delegate_registry!(Fenster);
impl ProvidesRegistryState for Fenster { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } registry_handlers![OutputState, SeatState]; }
impl ShmHandler for Fenster { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl ActivationHandler for Fenster { type RequestUdata = (); fn new_token(&mut self, _: String, _: &RequestData<()>) {} }
impl CompositorHandler for Fenster {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: &WlSurface, n: i32) { if self.bruch.is_none() && let Some(f) = &mut self.fl && f.huelle.o() == o { f.s = n as f32; f.schmutzig = true } }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, o: &WlSurface, _: u32) { if let Some(f) = &mut self.fl && f.huelle.o() == o { f.wartet = false } }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}
impl OutputHandler for Fenster {
    fn output_state(&mut self) -> &mut OutputState { &mut self.ausgaben }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, o: WlOutput) {
        if self.grund_seit.is_none() { return } self.grund_dazu(o);
        // Was später kommt, liegt oben: Die Karte muss nach dem neuen Grund nochmals kommen, sonst läge sie darunter. Was getippt ist, bleibt
        if self.fl.as_ref().is_some_and(|f| matches!(f.huelle, Huelle::Karte(_))) { self.fl = None; self.neu = true; self.grund_seit = Some(Instant::now()); self.wecken(Duration::from_millis(90)) }
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: WlOutput) { self.grund.retain(|g| g.ausgabe != o) }
}
impl LayerShellHandler for Fenster {
    // Der Bildschirm mit der Karte wurde ausgesteckt: auf einem anderen neu zeigen
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface) { if self.fl.as_ref().is_some_and(|f| matches!(&f.huelle, Huelle::Karte(k) if k == l)) { self.fl = None; self.neu = true } else { self.grund.retain(|g| &g.layer != l) } }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        if let Some(f) = &mut self.fl && matches!(&f.huelle, Huelle::Karte(k) if k == l) { f.bereit = true; f.schmutzig = true; let n = c.new_size; f.mass = if n.0 > 0 && n.1 > 0 { n } else { f.wunsch }; return }
        let auf = self.fl.as_ref().map_or(0.0, |f| f.auf); let pool = &mut self.grundpool; if pool.is_none() { *pool = SlotPool::new(4096, &self.shm).ok() } let (Some(pool), Some(g)) = (pool, self.grund.iter_mut().find(|g| &g.layer == l)) else { return };
        // Vormultipliziert: Schwarz mit 43 % Deckkraft, wie bei den Fragen des Desktops
        if let Ok((b, c2)) = pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888) { c2[..4].copy_from_slice(&[5, 3, 3, 110]); let o = g.layer.wl_surface(); if b.attach_to(o).is_ok() { g.viewport.set_destination(c.new_size.0.max(1) as i32, c.new_size.1.max(1) as i32); if let Some(a) = &g.alpha { a.set_multiplier((auf as f64 * u32::MAX as f64) as u32) } o.damage_buffer(0, 0, 1, 1); o.commit(); g.fertig = true } }
    }
}
impl WindowHandler for Fenster {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) { self.inhalt.schliessen(&mut self.lage); self.neu = true }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, c: WindowConfigure, _: u32) { if let Some(f) = &mut self.fl { let g = |n: Option<NonZeroU32>, w: u32| n.map_or(w, |n| n.get()); let jetzt = if f.bereit { f.mass } else { f.wunsch }; f.mass = (g(c.new_size.0, jetzt.0), g(c.new_size.1, jetzt.1)); f.bereit = true; f.schmutzig = true } }
}
impl SeatHandler for Fenster {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.sitze }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, s: WlSeat, c: Capability) {
        self.sitz = Some(s.clone()); if self.ablage.is_none() { self.ablage = self.daten.as_ref().map(|m| m.get_data_device(qh, &s)) } if self.eingabe.is_none() { self.eingabe = self.hilfe.as_ref().map(|m| m.get_text_input(&s, qh, Hilfe)) }
        match c {
            Capability::Keyboard if self.tastatur.is_none() => self.tastatur = self.sitze.get_keyboard_with_repeat(qh, &s, None, self.lh.clone(), Box::new(|s: &mut Fenster, _: &WlKeyboard, e| s.taste(e))).map_err(|e| eprintln!("Tastatur: {e}")).ok(),
            Capability::Pointer if self.maus.is_none() => { let o = self.comp.create_surface(qh); self.maus = self.sitze.get_pointer_with_theme::<Self, ()>(qh, &s, self.shm.wl_shm(), o, ThemeSpec::default()).map_err(|e| eprintln!("Maus: {e}")).ok() }
            Capability::Touch if self.finger.is_none() => self.finger = self.sitze.get_touch(qh, &s).ok(), _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, c: Capability) { match c { Capability::Keyboard => if let Some(t) = self.tastatur.take() { t.release() }, Capability::Pointer => self.maus = None, Capability::Touch => if let Some(t) = self.finger.take() { t.release() }, _ => {} } }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl KeyboardHandler for Fenster {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, s: u32, _: &[u32], _: &[Keysym]) { self.serie = s }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, s: u32, e: KeyEvent) { self.serie = s; self.taste(e) }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, e: KeyEvent) { self.taste(e) }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, m: Modifiers, _: RawModifiers, _: u32) { self.mods = m; if self.lage.feststell != m.caps_lock { self.lage.feststell = m.caps_lock; self.neu = true } }
}
impl PointerHandler for Fenster {
    fn pointer_frame(&mut self, c: &Connection, _: &QueueHandle<Self>, _: &WlPointer, ev: &[PointerEvent]) {
        let t = self.t(); for e in ev {
            if self.fl.as_ref().is_none_or(|f| f.huelle.o() != &e.surface) { if let (PointerEventKind::Enter { .. }, Some(m)) = (&e.kind, &self.maus) { let _ = m.set_cursor(c, CursorIcon::Default); } continue } let (x, y) = (e.position.0 as f32 / t, e.position.1 as f32 / t);
            match e.kind {
                PointerEventKind::Enter { .. } => { self.zeiger = CursorIcon::Wait; self.bewegt(x, y) } PointerEventKind::Motion { .. } => self.bewegt(x, y),
                PointerEventKind::Leave { .. } => if let Some(f) = &mut self.fl { f.maus = None; f.gedrueckt = None; f.schmutzig = true },
                PointerEventKind::Press { button: 0x110, serial, .. } => { self.serie = serial; self.nieder(x, y) } PointerEventKind::Release { button: 0x110, serial, .. } => { self.serie = serial; self.los(x, y) }
                PointerEventKind::Axis { vertical, .. } => { let n = if vertical.value120 != 0 { vertical.value120 as f32 / 120.0 * 54.0 } else { vertical.absolute as f32 * 2.0 }; if n != 0.0 && let Some(f) = &mut self.fl && let Some(r) = f.rollen.values_mut().find(|r| r.r.enthaelt(x, y)) { r.rollen(n); f.schmutzig = true } }
                _ => {}
            }
        }
    }
}
impl TouchHandler for Fenster {
    fn down(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, s: u32, _: u32, o: WlSurface, _: i32, p: (f64, f64)) { if self.fl.as_ref().is_some_and(|f| f.huelle.o() == &o) { self.serie = s; let t = self.t(); self.bewegt(p.0 as f32 / t, p.1 as f32 / t); self.nieder(p.0 as f32 / t, p.1 as f32 / t) } }
    fn up(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: u32, _: u32, _: i32) { if let Some((x, y)) = self.fl.as_ref().and_then(|f| f.maus) { self.los(x, y); if let Some(f) = &mut self.fl { f.maus = None } } }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: u32, _: i32, p: (f64, f64)) {
        // Mit dem Finger rollt man am Inhalt selbst
        let t = self.t(); let (x, y) = (p.0 as f32 / t, p.1 as f32 / t); if let Some(f) = &mut self.fl && let Some((_, my)) = f.maus && matches!(f.gedrueckt, None | Some((_, _, Zonenart::Knopf))) && let Some(r) = f.rollen.values_mut().find(|r| r.r.enthaelt(x, y)) && r.hoechst() > 0.0 { if (y - my).abs() > 2.0 { r.rollen(my - y); f.gedrueckt = None } }
        self.bewegt(x, y)
    }
    fn shape(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64, _: f64) {}
    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64) {}
    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch) { if let Some(f) = &mut self.fl { f.maus = None; f.gedrueckt = None } }
}
impl DataDeviceHandler for Fenster {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, _: &WlSurface) {} fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {} fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {} fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}
impl DataOfferHandler for Fenster { fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {} fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {} }
impl DataSourceHandler for Fenster {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, q: &WlDataSource, _: String, fd: WritePipe) { if let Some((s, t)) = &self.quelle && s.inner() == q { let t = t.clone(); std::thread::spawn(move || { let mut f = std::fs::File::from(std::os::fd::OwnedFd::from(fd)); let _ = f.write_all(t.as_bytes()); }); } }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, q: &WlDataSource) { if self.quelle.as_ref().is_some_and(|(s, _)| s.inner() == q) { self.quelle = None } }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {} fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {} fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
fn stand() -> Option<SystemTime> { std::fs::metadata(Einstellungen::datei()).and_then(|m| m.modified()).ok() }
impl Fenster {
    fn t(&self) -> f32 { self.einst.text() }
    fn farben(&self) -> Farben { Farben::von(&self.einst) }
    fn eingabe_melden(&mut self) { let Some(e) = &self.eingabe else { return }; if !self.eingabe_an { return } let feld = self.lage.fokus.clone().and_then(|i| self.inhalt.feld(&i).map(|f| f.geheim)); use zwp_text_input_v3::{ContentHint as H, ContentPurpose as P}; if let Some(g) = feld { e.enable(); if g { e.set_content_type(H::SensitiveData | H::HiddenText, P::Password) } else { e.set_content_type(H::None, P::Normal) } } else { e.disable() } e.commit(); self.eingabe_nr += 1 }
    fn bewegt(&mut self, x: f32, y: f32) {
        let Some(f) = &mut self.fl else { return }; f.maus = Some((x, y)); f.schmutzig = true;
        if let Some((id, _, art)) = f.gedrueckt.clone() { match art { Zonenart::Regler { x: a, b } => return self.inhalt.regler(&id, ((x - a) / b).clamp(0.0, 1.0), &mut self.lage), Zonenart::Feld { x: a } => return self.hinsetzen(&id, x - a, true), Zonenart::Balken => return self.balken(&id, y), Zonenart::Knopf => {} } }
        let neu = match f.zonen.iter().rev().find(|z| z.r.enthaelt(x, y)).map(|z| z.art) { Some(Zonenart::Feld { .. }) => CursorIcon::Text, _ => CursorIcon::Default }; if neu != self.zeiger && let Some(m) = &self.maus { let _ = m.set_cursor(&self.conn, neu); self.zeiger = neu }
    }
    fn balken(&mut self, id: &str, y: f32) { if let Some(f) = &mut self.fl && let Some(r) = f.rollen.iter_mut().find(|(k, _)| **k == id).map(|(_, r)| r) { r.ziel = ((y - r.r.y) / r.r.h.max(1.0) * r.inhalt - r.r.h / 2.0).clamp(0.0, r.hoechst()); f.schmutzig = true } }
    /// Schreibmarke dahin, wo die Maus im Text ist
    fn hinsetzen(&mut self, id: &str, x: f32, halten: bool) {
        let st = Stil::neu(15.0, 400, malen::Farbe::hex(0)); let m = &mut self.mittel; if let Some(f) = self.inhalt.feld(id) { let mut beste = (0, x.abs()); for (i, c) in f.text().char_indices() { let e = i + c.len_utf8(); let d = (m.textbreite(&f.sichtbar(e), &st) - x).abs(); if d < beste.1 { beste = (e, d) } } f.hinsetzen(beste.0, halten) } self.neu = true
    }
    fn nieder(&mut self, x: f32, y: f32) {
        let halten = self.mods.shift; let Some(f) = &mut self.fl else { return }; self.lage.ring = false; let Some(z) = f.zonen.iter().rev().find(|z| z.r.enthaelt(x, y)).cloned() else { return }; f.gedrueckt = Some((z.id.clone(), (x, y), z.art)); f.schmutzig = true;
        match z.art { Zonenart::Feld { x: a } => { let zwei = self.klick.as_ref().is_some_and(|(i, t)| *i == z.id && t.elapsed() < Duration::from_millis(400)); self.fokus(&z.id); if zwei { if let Some(f) = self.inhalt.feld(&z.id) { f.alles() } if let Some(f) = &mut self.fl { f.gedrueckt = None } } else { self.hinsetzen(&z.id, x - a, halten) } self.klick = Some((z.id, Instant::now())) }
            Zonenart::Regler { x: a, b } => { self.fokus(&z.id); self.inhalt.regler(&z.id, ((x - a) / b).clamp(0.0, 1.0), &mut self.lage) } Zonenart::Balken => self.balken(&z.id, y), Zonenart::Knopf => {} }
    }
    fn los(&mut self, x: f32, y: f32) {
        let Some(f) = &mut self.fl else { return }; f.schmutzig = true; let Some((id, _, art)) = f.gedrueckt.take() else { return }; if art != Zonenart::Knopf || f.zonen.iter().rev().find(|z| z.r.enthaelt(x, y)).is_none_or(|z| z.id != id) { return }
        let zwei = self.klick.take().is_some_and(|(i, t)| i == id && t.elapsed() < Duration::from_millis(400)); if self.inhalt.feld(self.lage.fokus.as_deref().unwrap_or("")).is_none() { self.lage.fokus = Some(id.clone()) } if zwei { self.inhalt.doppelt(&id, &mut self.lage) } else { self.klick = Some((id.clone(), Instant::now())); self.druck(&id) } self.neu = true
    }
    /// Das Auge schaltet jedes geheime Feld selbst
    fn druck(&mut self, id: &str) { if let Some(f) = id.strip_suffix("#auge").and_then(|i| self.inhalt.feld(i)) { f.offen = !f.offen } else { self.inhalt.druck(id, &mut self.lage) } self.neu = true }
    fn fokus(&mut self, id: &str) { if self.lage.fokus.as_deref() != Some(id) { self.lage.fokus = Some(id.into()); self.neu = true; self.eingabe_melden() } }
    fn weiter(&mut self, zurueck: bool) {
        let Some(f) = &self.fl else { return }; let mut v: Vec<&str> = f.zonen.iter().filter(|z| z.tab).map(|z| z.id.as_str()).collect(); /* Die Augen kommen zuletzt: Von einem Passwort geht Tab zum nächsten Feld oder Knopf */ v.sort_by_key(|i| i.ends_with("#auge")); if v.is_empty() { return } let i = v.iter().position(|i| Some(*i) == self.lage.fokus.as_deref()); let n = v.len();
        let z = v[match (i, zurueck) { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n }].to_string(); self.lage.ring = true; if let Some(f) = self.inhalt.feld(&z) { f.alles() } self.fokus(&z); self.neu = true
    }
    fn taste(&mut self, e: KeyEvent) {
        use Keysym as K; if self.fl.is_none() || self.lage.ende { return } let (strg, um) = (self.mods.ctrl, self.mods.shift); self.neu = true;
        match e.keysym { K::Escape => return self.inhalt.schliessen(&mut self.lage), K::Tab if !strg => return self.weiter(um), K::ISO_Left_Tab => return self.weiter(true), _ => {} }
        let id = self.lage.fokus.clone().unwrap_or_default();
        if self.inhalt.feld(&id).is_some() {
            if matches!(e.keysym, K::Insert) && um || strg && matches!(e.keysym, K::v | K::V) { return self.einfuegen(id) } let mut kopie = None; let f = self.inhalt.feld(&id).unwrap();
            match e.keysym {
                K::Return | K::KP_Enter => return self.inhalt.druck("enter", &mut self.lage), K::BackSpace => f.rueck(strg), K::Delete | K::KP_Delete => f.entfernen(strg), K::Left | K::KP_Left => { f.gehen(false, strg, um); return } K::Right | K::KP_Right => { f.gehen(true, strg, um); return } K::Home | K::KP_Home => { f.rand(false, um); return } K::End | K::KP_End => { f.rand(true, um); return }
                K::a if strg => { f.alles(); return } K::c if strg => { self.lage.kopieren = f.gewaehlt().map(String::from); return } K::x if strg => { kopie = f.gewaehlt().map(String::from); if kopie.is_none() { return } f.rueck(false) }
                _ => match e.utf8.as_deref() { Some(t) if !strg && !self.mods.logo && !t.chars().all(char::is_control) => f.ein(t), _ => { self.inhalt.taste(e.keysym, None, &mut self.lage); return } }
            }
            if kopie.is_some() { self.lage.kopieren = kopie } return self.inhalt.geaendert(&id, &mut self.lage)
        }
        if self.inhalt.taste(e.keysym, e.utf8.as_deref().filter(|_| !strg), &mut self.lage) { return }
        match e.keysym { K::Return | K::KP_Enter => { let da = self.lage.ring && self.fl.as_ref().is_some_and(|f| f.zonen.iter().any(|z| z.id == id)); self.druck(if da { &id } else { "enter" }) } K::space if !id.is_empty() && self.lage.ring => self.druck(&id), K::Left | K::KP_Left => self.weiter(true), K::Right | K::KP_Right => self.weiter(false),
            K::Down | K::Up | K::Page_Down | K::Page_Up | K::KP_Down | K::KP_Up | K::Home | K::End => if let Some(f) = &mut self.fl && let Some(r) = f.rollen.values_mut().next() { r.rollen(match e.keysym { K::Down | K::KP_Down => 40.0, K::Up | K::KP_Up => -40.0, K::Page_Down => r.r.h - 30.0, K::Page_Up => 30.0 - r.r.h, K::Home => -1e9, _ => 1e9 }) }, _ => {} }
    }
    /// Text aus der Zwischenablage; gelesen wird in einem eigenen Faden, damit ein träges Programm die Karte nicht aufhält
    fn einfuegen(&mut self, id: String) {
        let Some(a) = self.ablage.as_ref().and_then(|a| a.data().selection_offer()) else { return }; let art = a.with_mime_types(|v| ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"].into_iter().find(|n| v.iter().any(|m| m == n))); let Some(art) = art else { return }; let Ok(rohr) = a.receive(art.into()) else { return }; let _ = self.conn.flush();
        let (tx, rx) = channel::channel::<crate::feld::Geheim>(); std::thread::spawn(move || { let mut v = zeroize::Zeroizing::new(Vec::with_capacity(64 << 10)); let _ = std::fs::File::from(std::os::fd::OwnedFd::from(rohr)).take(64 << 10).read_to_end(&mut v); let _ = tx.send(crate::feld::Geheim::new(String::from_utf8_lossy(&v).into_owned())); });
        let _ = self.lh.insert_source(rx, move |e, _, s: &mut Fenster| if let channel::Event::Msg(t) = e && let Some(f) = s.inhalt.feld(&id) { f.ein(&t); s.inhalt.geaendert(&id, &mut s.lage); s.neu = true });
    }
    fn grund_dazu(&mut self, o: WlOutput) {
        let (Some(l), Some(v)) = (&self.layer, &self.viewporter) else { return }; let s = self.comp.create_surface(&self.qh); let viewport = v.get_viewport(&s, &self.qh, Still); let alpha = self.alpha.as_ref().map(|m| m.get_surface(&s, &self.qh, Still));
        let layer = l.create_layer_surface(&self.qh, s, Layer::Overlay, Some("utility"), Some(&o)); layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT); layer.set_exclusive_zone(-1); layer.set_keyboard_interactivity(KeyboardInteractivity::None); layer.commit(); self.grund.push(Grund { layer, viewport, alpha, ausgabe: o, fertig: false })
    }
    /// Grösse in Punkten des Bildschirms, wie der Inhalt sie braucht
    fn wunsch(&mut self) -> (u32, u32) { let t = self.t(); self.schrift(); let (sb, sh) = self.ausgaben.outputs().filter_map(|o| self.ausgaben.info(&o)?.logical_size).fold((0, 0), |a, g| (a.0.max(g.0), a.1.max(g.1))); self.lage.hoechst = if sh > 200 { (sh - 20) as f32 / t } else { f32::INFINITY }; let (b, h) = self.inhalt.masse(&mut self.mittel, &self.lage); let g = |v: f32, s: i32| { let v = (v * t).ceil() as u32; if s > 200 { v.min(s as u32 - 20) } else { v }.max(1) }; (g(b, sb), g(h, sh)) }
    fn schrift(&mut self) { self.mittel.schriftart(&self.einst.schriften.programme.art) }
    fn oeffnen(&mut self) -> Result<(), Fehler> {
        if !self.begonnen { self.begonnen = true; self.inhalt.beginn(&mut self.lage) } let art = self.inhalt.art();
        if art == Art::Karte && self.layer.is_some() && self.viewporter.is_some() {
            if self.grund_seit.is_none() { self.grund_seit = Some(Instant::now()); let v: Vec<WlOutput> = self.ausgaben.outputs().collect(); for o in v { self.grund_dazu(o) } self.wecken(Duration::from_millis(90)) }
            // Erst der dunkle Grund, dann die Karte: Was später kommt, liegt oben
            if self.grund.iter().any(|g| !g.fertig) && self.grund_seit.is_some_and(|t| t.elapsed() < Duration::from_millis(80)) { return Ok(()) }
        }
        let w = self.wunsch(); let s = self.comp.create_surface(&self.qh); let v = self.viewporter.as_ref().map(|v| v.get_viewport(&s, &self.qh, Still)); let br = self.bruch.as_ref().filter(|_| v.is_some()).map(|m| m.get_fractional_scale(&s, &self.qh, Bruch));
        let skala = self.ausgaben.outputs().filter_map(|o| self.ausgaben.info(&o)).map(|i| i.logical_size.zip(i.modes.iter().find(|m| m.current)).filter(|(l, _)| l.0 > 0).map_or(i.scale_factor as f32, |(l, m)| { let (a, b) = (m.dimensions.0.max(m.dimensions.1) as f32, l.0.max(l.1) as f32); (a / b * 120.0).round() / 120.0 })).fold(1.0, f32::max);
        let mut al = None; let mut titel = String::new(); let mut symbol = String::new();
        let huelle = match (&art, &self.layer, &self.xdg) {
            (Art::Karte, Some(l), _) => { al = self.alpha.as_ref().map(|m| m.get_surface(&s, &self.qh, Still)); let l = l.create_layer_surface(&self.qh, s, Layer::Overlay, Some("utility"), None); l.set_anchor(Anchor::empty()); l.set_size(w.0, w.1); l.set_exclusive_zone(-1); l.set_keyboard_interactivity(KeyboardInteractivity::Exclusive); l.commit(); Huelle::Karte(l) }
            (_, _, Some(x)) => { let f = x.create_window(s, WindowDecorations::RequestServer, &self.qh); f.set_app_id(self.inhalt.kennung()); if let Art::Fenster { titel: t, symbol: y, .. } = &art { titel = t.clone(); symbol = y.clone() } f.set_title(&titel); self.symbol_setzen(&f, &symbol); if let (Some(i), Art::Fenster { eltern, .. }) = (&self.eltern, &art) && !eltern.is_empty() { i.import_toplevel(eltern.clone(), &self.qh, Still).set_parent_of(f.wl_surface()) } f.commit(); if let (Some(a), Ok(m)) = (&self.aktivierung, std::env::var("XDG_ACTIVATION_TOKEN")) { a.activate::<Self>(f.wl_surface(), m) } Huelle::Fenster(f) }
            _ => return Err("Weder layer-shell noch xdg-shell vorhanden".into()),
        };
        let auf = if al.is_some() && self.einst.tempo().faktor() > 0.0 { 0.0 } else { 1.0 };
        self.fl = Some(Flaeche { huelle, viewport: v, bruch: br, alpha: al, s: skala, mass: w, wunsch: w, bereit: false, schmutzig: true, wartet: false, gezeigt: false, auf, auf_ist: -1.0, zuletzt: None, seit: Instant::now(), sp: Speicher::default(), zonen: vec![], weich: Weich::default(), rollen: HashMap::new(), maus: None, gedrueckt: None, region: None, titel, symbol }); self.grenzen(&art); Ok(())
    }
    /// Eigenes Symbol in Leiste und Titel, wenn der Aufrufer eines nennt
    fn symbol_setzen(&self, f: &Window, name: &str) { if let Some(m) = self.symbole.as_ref().filter(|_| !name.is_empty() && !name.contains('/')) { let i = m.create_icon(&self.qh, Still); i.set_name(name.into()); m.set_icon(f.xdg_toplevel(), Some(&i)); i.destroy() } }
    fn grenzen(&self, art: &Art) { let t = self.t(); if let (Some(f), Art::Fenster { fest, kleinst, .. }) = (&self.fl, art) && let Huelle::Fenster(w) = &f.huelle { if *fest { w.set_min_size(Some(f.wunsch)); w.set_max_size(Some(f.wunsch)) } else { w.set_min_size(Some((((kleinst.0 * t) as u32).min(f.wunsch.0), ((kleinst.1 * t) as u32).min(f.wunsch.1)))) } } }
    fn wecken(&self, d: Duration) { let _ = self.lh.insert_source(Timer::from_duration(d), |_, _, _: &mut Fenster| TimeoutAction::Drop); }
    /// Nach jeder Runde: Wünsche des Inhalts ausführen, dann zeichnen
    fn nachher(&mut self) -> Result<(), Fehler> {
        for (d, nr) in std::mem::take(&mut self.lage.fristen) { let _ = self.lh.insert_source(Timer::from_duration(d), move |_, _, s: &mut Fenster| { s.inhalt.frist(nr, &mut s.lage); s.neu = true; TimeoutAction::Drop }); }
        if let Some(t) = self.lage.kopieren.take() && let (Some(m), Some(a)) = (&self.daten, &self.ablage) { let q = m.create_copy_paste_source(&self.qh, ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]); q.set_selection(a, self.serie); self.quelle = Some((q, t)) }
        if self.lage.ende || !self.inhalt.sichtbar() { return Ok(()) } if self.fl.is_none() { self.oeffnen()?; if self.fl.is_none() { return Ok(()) } }
        if std::mem::take(&mut self.neu) {
            let w = self.wunsch(); let art = self.inhalt.art(); let f = self.fl.as_mut().unwrap(); f.schmutzig = true; let mut grenzen = false;
            if w != f.wunsch { let fest = matches!(art, Art::Fenster { fest: true, .. }); f.wunsch = w; match &f.huelle { Huelle::Karte(l) => { l.set_size(w.0, w.1); l.commit() } Huelle::Fenster(_) => { if fest { f.mass = w } grenzen = true } } }
            if let (Huelle::Fenster(x), Art::Fenster { titel, symbol, .. }) = (&f.huelle, &art) { if *titel != f.titel { x.set_title(titel); f.titel = titel.clone() } if *symbol != f.symbol { let x = x.clone(); f.symbol = symbol.clone(); self.symbol_setzen(&x, symbol) } } if grenzen { self.grenzen(&art) }
        }
        if let (Some((id, y, h)), Some(f)) = (self.lage.zeigen.take(), &mut self.fl) && let Some(r) = f.rollen.get_mut(id) { r.zeigen(y, h) }
        // Kommt lange kein Bildtakt (gesperrter oder ausgeschalteter Bildschirm), erscheint die Karte ohne Übergang
        let f = self.fl.as_mut().unwrap(); if f.gezeigt && f.auf < 1.0 && f.seit.elapsed() > Duration::from_millis(600) { f.wartet = false; f.auf = 1.0; f.schmutzig = true }
        if f.bereit && f.schmutzig && !f.wartet { self.zeichnen() } Ok(())
    }
    fn zeichnen(&mut self) {
        let (t, farben, tempo) = (self.t(), self.farben(), self.einst.tempo().faktor()); self.schrift(); let zeit = self.los.elapsed().as_secs_f32(); let Some(f) = &mut self.fl else { return }; let jetzt = Instant::now(); let dt = f.zuletzt.map_or(Duration::from_millis(6), |v| jetzt - v).min(Duration::from_millis(34)); let erstes = !f.gezeigt;
        // Das erste Bild ist noch unsichtbar, danach blendet KWin die fertige Karte ein
        let bewegt = f.auf < 1.0 || f.auf_ist != f.auf; if f.auf < 1.0 && !erstes { f.auf = (f.auf + dt.as_secs_f32() / (0.15 * tempo).max(0.001)).min(1.0) }
        let sk = f.s * t; let (b, h) = (f.mass.0 as f32 / t, f.mass.1 as f32 / t); let mass = ((f.mass.0 as f32 * f.s).round().max(1.0) as i32, (f.mass.1 as f32 * f.s).round().max(1.0) as i32);
        let mut stoss = 0.0; if let Some(s) = self.lage.wackeln { let v = s.elapsed().as_secs_f32() / 0.42; if v >= 1.0 || tempo <= 0.0 { self.lage.wackeln = None } else { stoss = (v * std::f32::consts::TAU * 3.0).sin() * 9.0 * (1.0 - v) } }
        f.zonen.clear(); f.weich.beginn(dt, tempo); let ged = f.gedrueckt.as_ref().map(|g| g.0.clone()); let karte = matches!(f.huelle, Huelle::Karte(_)); let mut l = Leinwand::plan_neu(sk, &mut self.mittel); l.o.0 = stoss; if !karte { l.fuellen(farben.karte) }
        let mut m = Maler { l: &mut l, f: farben, zonen: &mut f.zonen, weich: &mut f.weich, rollen: &mut f.rollen, schrift: &self.einst.schriften.programme.art, maus: f.maus, gedrueckt: ged.as_deref(), fokus: self.lage.fokus.as_deref(), ring: self.lage.ring, zeit, laeuft: false, zo: 0.0, schnitt: None, karte: None }; self.inhalt.zeichnen(&mut m, b, h, &self.lage); let (laeuft, k) = (m.laeuft, m.karte); f.weich.ende();
        let schritte = l.plan(); let o = f.huelle.o().clone(); let mut felder = f.sp.setzen(schritte, mass); let laeuft = laeuft || f.weich.weiter || self.lage.wackeln.is_some() || f.auf < 1.0; f.schmutzig = laeuft; f.zuletzt = laeuft.then_some(jetzt);
        if erstes { felder = vec![Fleck::neu(0, 0, mass.0, mass.1)] } if felder.is_empty() && !laeuft && !bewegt { return }
        if !felder.is_empty() { let Some(p) = f.sp.malen(&self.shm) else { return }; if p.attach_to(&o).is_err() { return } for q in &felder { o.damage_buffer(q.x0, q.y0, q.b(), q.h()) } }
        if let Some(v) = &f.viewport { v.set_source(0.0, 0.0, mass.0 as f64, mass.1 as f64); v.set_destination(f.mass.0 as i32, f.mass.1 as i32) } else { o.set_buffer_scale(f.s.round().max(1.0) as i32) }
        if bewegt || erstes { let e = ((1.0 - (1.0 - f.auf).powi(3)) as f64 * u32::MAX as f64) as u32; if let Some(a) = &f.alpha { a.set_multiplier(e) } for g in &self.grund { if let Some(a) = &g.alpha { a.set_multiplier(e); g.layer.wl_surface().commit() } } f.auf_ist = f.auf }
        if let Huelle::Fenster(w) = &f.huelle { w.xdg_surface().set_window_geometry(0, 0, f.mass.0 as i32, f.mass.1 as i32) }
        // Der Schatten der Karte nimmt keine Maus an
        if karte && f.region != k && let (Some(k), Ok(r)) = (k, Region::new(&self.comp)) { r.add((k.x * t) as i32, (k.y * t) as i32, (k.b * t).ceil() as i32, (k.h * t).ceil() as i32); o.set_input_region(Some(r.wl_region())); f.region = Some(k) }
        o.frame(&self.qh, FrameCallbackData(o.clone())); o.commit(); f.wartet = true; if erstes { f.gezeigt = true; f.seit = jetzt; self.conn.display().sync(&self.qh, Gezeigt); self.wecken(Duration::from_millis(620)) }
        self.mittel.aufraeumen()
    }
}
/// Zeigt den Inhalt, bis er sich beendet, und gibt ihn zurück. Ein Fehler vor dem ersten Bild heisst: Hier lässt sich nichts zeigen.
pub fn laufen(inhalt: Box<dyn Inhalt>, quelle: Option<channel::Channel<Nachricht>>) -> Result<Box<dyn Inhalt>, Fehler> {
    let conn = Connection::connect_to_env()?; let (g, mut queue) = registry_queue_init::<Fenster>(&conn)?; let qh = queue.handle(); let mut schleife: EventLoop<'static, Fenster> = EventLoop::try_new()?; let lh = schleife.handle();
    let layer = LayerShell::bind(&g, &qh).ok(); let xdg = XdgShell::bind(&g, &qh).ok(); if layer.is_none() && xdg.is_none() { return Err("Weder layer-shell noch xdg-shell vorhanden".into()) }
    let mut s = Fenster { registry: RegistryState::new(&g), sitze: SeatState::new(&g, &qh), ausgaben: OutputState::new(&g, &qh), shm: Shm::bind(&g, &qh)?, comp: CompositorState::bind(&g, &qh)?, layer, xdg, viewporter: g.bind(&qh, 1..=1, Still).ok(), bruch: g.bind(&qh, 1..=1, Still).ok(), alpha: g.bind(&qh, 1..=1, Still).ok(), symbole: g.bind(&qh, 1..=1, Still).ok(), eltern: g.bind(&qh, 1..=1, Still).ok(), hilfe: g.bind(&qh, 1..=1, Still).ok(), aktivierung: ActivationState::bind(&g, &qh).ok(), daten: DataDeviceManagerState::bind(&g, &qh).ok(),
        qh, conn: conn.clone(), lh: lh.clone(), sitz: None, tastatur: None, maus: None, finger: None, eingabe: None, eingabe_an: false, eingabe_nr: 0, eingabe_text: None, eingabe_weg: (0, 0), ablage: None, quelle: None, serie: 0, mods: Modifiers::default(), zeiger: CursorIcon::Default,
        mittel: Mittel::neu(), einst: Einstellungen::nachlesen().unwrap_or_default(), einst_stand: stand(), inhalt, lage: Lage::neu(), fl: None, grund: vec![], grund_seit: None, grundpool: None, begonnen: false, los: Instant::now(), klick: None, neu: false };
    kern::symbole::setzen(s.einst.symbolwahl()); s.mittel.symbole_neu(s.einst.dunkel()); queue.roundtrip(&mut s)?; queue.roundtrip(&mut s)?; WaylandSource::new(conn, queue).insert(lh.clone())?;
    // Schrift schon einmal setzen: Das erste Bild ist damit sofort da
    s.schrift(); let st = |g: f32, w: u16| Stil::neu(g, w, malen::Farbe::hex(0)); for (g, w) in [(17.0, 600), (15.0, 400), (14.0, 400), (13.5, 500)] { s.mittel.textbreite("Passwort Abbrechen Bestätigen", &st(g, w)); }
    if let Some(q) = quelle { lh.insert_source(q, |e, _, s: &mut Fenster| match e { channel::Event::Msg(n) => { if matches!(n, Nachricht::Anfrage(_)) { s.einst_lesen() } s.inhalt.nachricht(n, &mut s.lage); s.neu = true } channel::Event::Closed => {} }).map_err(|e| e.to_string())?; }
    // Änderungen in den Einstellungen (hell/dunkel, Textgrösse, Schrift) wirken sofort
    lh.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, s: &mut Fenster| { if s.fl.is_some() { s.einst_lesen() } TimeoutAction::ToDuration(Duration::from_secs(1)) }).map_err(|e| e.to_string())?;
    s.inhalt.bereit(); s.nachher()?; while !s.lage.ende { schleife.dispatch(None, &mut s)?; s.nachher()? } s.fl = None; s.grund.clear(); if s.quelle.is_some() { s.conn.flush()?; let bis = Instant::now() + Duration::from_millis(400); while Instant::now() < bis && s.quelle.is_some() { schleife.dispatch(Some(Duration::from_millis(50)), &mut s)? } } else { s.conn.flush()? }
    let Fenster { inhalt, .. } = s; Ok(inhalt)
}
impl Fenster { fn einst_lesen(&mut self) { let n = stand(); if n != self.einst_stand && let Some(e) = Einstellungen::nachlesen() { if e.dunkel() != self.einst.dunkel() { self.mittel.symbole_neu(e.dunkel()) } kern::symbole::setzen(e.symbolwahl()); self.einst = e; self.einst_stand = n; self.neu = true } } }

/// Bild eines Inhalts ohne Bildschirm, für Prüfungen
#[cfg(test)]
pub fn abbild(i: &mut dyn Inhalt, l: &mut Lage, dunkel: bool, skala: f32, mittel: &mut Mittel) -> malen::Pixmap { abbild_in(i, l, if dunkel { crate::baukasten::DUNKEL } else { crate::baukasten::HELL }, skala, mittel) }
#[cfg(test)]
pub fn abbild_in(i: &mut dyn Inhalt, l: &mut Lage, f: Farben, skala: f32, mittel: &mut Mittel) -> malen::Pixmap {
    let (b, h) = i.masse(mittel, l); let (pb, ph) = ((b * skala).ceil() as u32, (h * skala).ceil() as u32); let mut weich = Weich::default(); weich.beginn(Duration::ZERO, 0.0); let mut p = malen::Pixmap::new(pb, ph).unwrap(); let mut lw = Leinwand::bild_neu(p.as_mut(), skala, mittel, (0.0, 0.0)); lw.fuellen(if i.art() == Art::Karte { malen::Farbe::hex(0x7A97B5) } else { f.karte });
    let mut zonen = vec![]; let mut rollen = HashMap::new(); let mut m = Maler { l: &mut lw, f, zonen: &mut zonen, weich: &mut weich, rollen: &mut rollen, schrift: "", maus: None, gedrueckt: None, fokus: l.fokus.as_deref(), ring: l.ring, zeit: 0.3, laeuft: false, zo: 0.0, schnitt: None, karte: None }; i.zeichnen(&mut m, b, h, l); p
}
