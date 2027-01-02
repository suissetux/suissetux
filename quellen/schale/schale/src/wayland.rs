// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Verbindung zu KWin: Bildschirme, Eingaben, Fensterliste und die Hauptschleife
use crate::{aktion::Aktion, baukasten::Regler, daten::*, dienste::{self, Dienste, ablage, ton}, flaeche::{self, Art, Flaeche, Speicher}, zustand::*};
use calloop::{EventLoop, LoopHandle, channel, timer::{TimeoutAction, Timer}};
use calloop_wayland_source::WaylandSource;
use malen::Mittel;
use smithay_client_toolkit::{activation::{ActivationHandler, ActivationState, RequestData}, data_device_manager::{DataDeviceManagerState, data_device::DataDevice}, compositor::{CompositorHandler, CompositorState}, delegate_dispatch2, delegate_registry, dispatch2::Dispatch2, output::{OutputHandler, OutputState}, registry::{ProvidesRegistryState, RegistryState}, registry_handlers,
    seat::{Capability, SeatHandler, SeatState, keyboard::{KeyEvent, KeyboardHandler, Keymap, Keysym, Modifiers, RawModifiers}, pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer}},
    shell::{WaylandSurface, wlr_layer::{LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure}}, shm::{Shm, ShmHandler}};
use std::{collections::HashMap, time::{Duration, Instant}};
use wayland_client::{Connection, Proxy, QueueHandle, globals::registry_queue_init, protocol::{wl_keyboard::WlKeyboard, wl_output::{Transform, WlOutput}, wl_pointer::WlPointer, wl_seat::WlSeat, wl_surface::WlSurface}};
use wayland_protocols::wp::{alpha_modifier::v1::client::{wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1, wp_alpha_modifier_v1::WpAlphaModifierV1}, fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::{self, WpFractionalScaleV1}}, viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter}};
use wayland_protocols_plasma::output_order::v1::client::kde_output_order_v1::{self, KdeOutputOrderV1};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;
use wayland_protocols_plasma::plasma_window_management::client::{org_kde_plasma_window::{self, OrgKdePlasmaWindow}, org_kde_plasma_window_management::{self as pwm, OrgKdePlasmaWindowManagement}};

/// Kurze Frist für Dinge, die von selbst verschwinden
#[derive(Clone, Debug)]
pub enum Spaeter { Meldung(u32), Anzeige(u32), Hinweis(u64, String), EndeWarten(u32, u32), TonNeu, Startmeldung(u32), Blaettern(u64), Unter(u64, String), Kwin(String, &'static str), /// Einfügen in das Fenster, das nach der Karte wieder vorne ist; noch so viele Versuche
    AblageWarten(u8), AblageTippen, Programmseite(f32), Vorwaermen(u32), Begruessen, Grusswarten, Orte(u64), SymboleFehlen, Tischbild, BtMelden(String), GeraetWeg, Enden(u32) }
pub struct Schale {
    pub registry: RegistryState, pub sitze: SeatState, pub ausgaben: OutputState, pub shm: Shm, pub comp: CompositorState, pub layer: LayerShell, pub viewporter: Option<WpViewporter>, pub bruch: Option<WpFractionalScaleManagerV1>, alpha: Option<WpAlphaModifierV1>, pub glaswerk: crate::glas::Glaswerk, lager: HashMap<Art, Speicher>, warm_nr: u32, pub fenster_verw: Option<OrgKdePlasmaWindowManagement>, pub aktivierung: Option<ActivationState>,
    pub qh: QueueHandle<Self>, pub lh: LoopHandle<'static, Self>, pub tastatur: Option<WlKeyboard>, pub maus: Option<ThemedPointer>, pub sitz: Option<WlSeat>, pub serie: u32, pub mods: Modifiers,
    pub mittel: Mittel, pub z: Zustand, pub fl: Vec<Flaeche>, pub skala: HashMap<String, f32>, pub nr: u64, pub proxys: HashMap<String, OrgKdePlasmaWindow>, pub dienste: Dienste, pub ton: Option<ton::Dienst>, pub ablage: ablage::Dienst, tippen: Option<OrgKdeKwinFakeInput>, /// Taste mit dem „v“ je Tastaturbelegung und die gewählte Belegung
    reihe: Reihe, v_tasten: Vec<u32>, belegung: u32, pub ev: channel::Sender<Ereignis>,
    /// Laufende Nummern, damit veraltete Antworten und Fristen verfallen
    pub such_nr: u64, pub kalender_auf: Option<WlOutput>, pub anzeige_nr: u32, pub frage_nr: u32, pub ende: bool, pub mini: HashMap<(String, u64), (u32, u32)>, pub aktion_marke: HashMap<u64, Aktion>, pub ton_gezogen: Option<Instant>, pub wetter_stand: Option<Instant>,
    pub conn: Connection, zeiger: CursorIcon, pub meldung_nr: u32, pub blaettert: bool, pub bildstand: Option<(std::path::PathBuf, Option<std::time::SystemTime>)>, /// Welche Aktionen zur zuletzt gewählten Datei passen, für „Teilen“
    pub teilbar: Vec<String>, pub dateimenue: Option<(u64, Vec<std::path::PathBuf>, WlOutput, (f32, f32), bool)>,
    /// Vorschau über der Leiste: Knopf und wann zuletzt darauf
    pub vorschau: Option<(String, Instant)>, pub leiste_gedrueckt: Option<Instant>, pub tisch: crate::tisch::Tischzug, pub daten_verw: Option<DataDeviceManagerState>, pub daten_ger: Option<DataDevice>,
    /// Klänge: was eben klang; Beginn, solange die Begrüssung noch aussteht. Updates: was zuletzt gemeldet wurde und wann erinnert
    pub takt: kern::klaenge::Takt, pub gruss: Option<Instant>, pub gruss_wartet: bool, pub symbolversuch: u8, pub symbol_wartet: bool, pub wache: kern::klaenge::Ausgangswache, pub updates: Option<(crate::daten::Updatestand, Option<std::time::SystemTime>)>, /// Für die Frage beim Ausschalten: was zuletzt offen war, und die Spur dazu
    pub offene: Option<(crate::daten::Updatestand, crate::dienste::updates::Spur)>,
    /// Bluetooth: schon einmal gelesen? Zuletzt gemeldeter Stand je Gerät; Geräte, deren Verbindung abgerissen ist
    pub bt_gelesen: bool, pub bt_gemeldet: HashMap<String, bool>, pub bt_verloren: std::collections::HashSet<String>,
}
/// Reihenfolge der Bildschirme nach KWin, der Hauptbildschirm zuerst. Dort stehen die Symbole des Desktops und die Mitteilungen
#[derive(Default)]
pub struct Reihe { _dienst: Option<KdeOutputOrderV1>, gilt: Vec<String>, kommt: Vec<String> }
impl Reihe {
    fn neu(g: &wayland_client::globals::GlobalList, qh: &QueueHandle<Schale>) -> Self { Self { _dienst: g.bind(qh, 1..=1, Still).ok(), ..Default::default() } }
    /// Der vorderste, den es gerade gibt; ohne Angabe von KWin der erste überhaupt
    fn vorderster(&self, da: &[String]) -> Option<usize> { self.gilt.iter().find_map(|n| da.iter().position(|d| d == n)).or((!da.is_empty()).then_some(0)) }
}
impl Dispatch2<KdeOutputOrderV1, Schale> for Still { fn event(&self, s: &mut Schale, _: &KdeOutputOrderV1, e: kde_output_order_v1::Event, _: &Connection, _: &QueueHandle<Schale>) {
    match e { kde_output_order_v1::Event::Output { output_name } => s.reihe.kommt.push(output_name), kde_output_order_v1::Event::Done => { let n = std::mem::take(&mut s.reihe.kommt); if n != s.reihe.gilt { s.reihe.gilt = n; s.haupt_neu() } } _ => {} }
} }
struct Still; struct Bruch(WlSurface); struct FensterNr(String);
impl Dispatch2<WpViewporter, Schale> for Still { fn event(&self, _: &mut Schale, _: &WpViewporter, _: <WpViewporter as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<WpViewport, Schale> for Still { fn event(&self, _: &mut Schale, _: &WpViewport, _: <WpViewport as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<WpAlphaModifierV1, Schale> for Still { fn event(&self, _: &mut Schale, _: &WpAlphaModifierV1, _: <WpAlphaModifierV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<WpAlphaModifierSurfaceV1, Schale> for Still { fn event(&self, _: &mut Schale, _: &WpAlphaModifierSurfaceV1, _: <WpAlphaModifierSurfaceV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<OrgKdeKwinFakeInput, Schale> for Still { fn event(&self, _: &mut Schale, _: &OrgKdeKwinFakeInput, _: <OrgKdeKwinFakeInput as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<WpFractionalScaleManagerV1, Schale> for Still { fn event(&self, _: &mut Schale, _: &WpFractionalScaleManagerV1, _: <WpFractionalScaleManagerV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<Schale>) {} }
impl Dispatch2<WpFractionalScaleV1, Schale> for Bruch { fn event(&self, s: &mut Schale, _: &WpFractionalScaleV1, e: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<Schale>) {
    if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e { let v = scale as f32 / 120.0; let Some(i) = s.fl.iter().position(|f| f.layer.wl_surface() == &self.0) else { return }; let n = s.ausgabename(&s.fl[i].ausgabe); s.skala.insert(n, v); let f = &mut s.fl[i]; if f.s != v { f.s = v; f.neu_zeichnen() } }
} }
impl Dispatch2<OrgKdePlasmaWindowManagement, Schale> for Still { fn event(&self, s: &mut Schale, p: &OrgKdePlasmaWindowManagement, e: pwm::Event, _: &Connection, qh: &QueueHandle<Schale>) {
    if let pwm::Event::WindowWithUuid { uuid, .. } = e && !s.proxys.contains_key(&uuid) { let w = p.get_window_by_uuid(uuid.clone(), qh, FensterNr(uuid.clone())); s.proxys.insert(uuid.clone(), w); s.z.fenster.push(Fenster { uuid, ..Default::default() }) }
} }
impl Dispatch2<OrgKdePlasmaWindow, Schale> for FensterNr { fn event(&self, s: &mut Schale, _: &OrgKdePlasmaWindow, e: org_kde_plasma_window::Event, _: &Connection, _: &QueueHandle<Schale>) {
    use org_kde_plasma_window::Event as E;
    if matches!(e, E::Unmapped) { s.z.fenster.retain(|f| f.uuid != self.0); if let Some(p) = s.proxys.remove(&self.0) { p.destroy() } s.mini.retain(|k, _| k.0 != self.0); s.z.bilder.remove(&format!("fen:{}", self.0)); s.schmutz(Art::Leiste); return }
    let Some(i) = s.z.fenster.iter().position(|f| f.uuid == self.0) else { return }; let f = &mut s.z.fenster[i];
    match e {
        E::TitleChanged { title } => { f.titel = title; if f.app.is_some() { return } }
        E::AppIdChanged { app_id } => { f.kennung = app_id; f.zuordnen(&s.z.apps) }
        E::PidChanged { pid } => { f.pid = pid; f.zuordnen(&s.z.apps) }
        E::IconChanged | E::InitialState => { let u = self.0.clone(); s.fensterbild(&u) }
        E::ThemedIconNameChanged { name } => f.symbol = name,
        E::StateChanged { flags } => { let h = |b: u32| flags & b != 0; let vorher = (f.aktiv, f.minimiert, f.verborgen, f.ruft); f.aktiv = h(1); f.minimiert = h(2); f.ruft = h(0x80); f.schliessbar = h(0x100); f.verborgen = h(0x1000); f.gross = h(4); f.vorne = h(0x10); f.voll = h(8); if vorher == (f.aktiv, f.minimiert, f.verborgen, f.ruft) { return } }
        // Nur für die schwebende Leiste; `nachher` prüft, ob ein Fenster sie berührt
        E::Geometry { x, y, width, height } => { f.ort = (x, y, width, height); return }
        _ => return,
    }
    s.schmutz(Art::Leiste)
} }
/// Reicht das Fenster auf diesem Bildschirm bis an den Streifen der Taskleiste?
fn beruehrt(f: &crate::zustand::Fenster, ((sx, sy), (sb, sh)): ((i32, i32), (i32, i32)), streifen: f32) -> bool {
    let (x, y, b, h) = (f.ort.0, f.ort.1, f.ort.2 as i32, f.ort.3 as i32); !f.minimiert && !f.verborgen && b > 0 && x < sx + sb && x + b > sx && y < sy + sh && (y + h) as f32 >= (sy + sh) as f32 - streifen - 1.0
}
#[cfg(test)]
#[test] fn hauptbildschirm() {
    let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>(); let r = Reihe { gilt: n(&["DP-2", "DP-1"]), ..Default::default() };
    assert_eq!(r.vorderster(&n(&["DP-1", "DP-2"])), Some(1)); assert_eq!(r.vorderster(&n(&["DP-1"])), Some(0), "der Hauptbildschirm ist abgesteckt"); assert_eq!(r.vorderster(&n(&["HDMI-1"])), Some(0)); assert_eq!(r.vorderster(&[]), None); assert_eq!(Reihe::default().vorderster(&n(&["DP-1", "DP-2"])), Some(0));
}
#[cfg(test)]
#[test] fn fenster_an_der_leiste() {
    let f = |ort| crate::zustand::Fenster { ort, ..Default::default() }; let (l, r) = (((0, 0), (1920, 1080)), ((1920, 0), (1920, 1080)));
    assert!(beruehrt(&f((0, 0, 1920, 1016)), l, 64.0) && !beruehrt(&f((0, 0, 1920, 1016)), r, 64.0), "maximiert, nur auf seinem Bildschirm"); assert!(!beruehrt(&f((100, 100, 800, 600)), l, 64.0) && beruehrt(&f((100, 500, 800, 600)), l, 64.0));
    assert!(!beruehrt(&crate::zustand::Fenster { minimiert: true, ..f((0, 0, 1920, 1080)) }, l, 64.0) && !beruehrt(&f((0, 0, 0, 0)), l, 64.0));
}
delegate_dispatch2!(Schale); delegate_registry!(Schale);
impl ProvidesRegistryState for Schale { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } registry_handlers![OutputState, SeatState, crate::glas::Glaswerk]; }
impl ShmHandler for Schale { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl ActivationHandler for Schale { type RequestUdata = u64; fn new_token(&mut self, m: String, d: &RequestData<u64>) { if let Some(a) = self.aktion_marke.remove(&d.udata) { self.starten_mit(a, Some(m)) } } }
impl CompositorHandler for Schale {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: &WlSurface, n: i32) { if self.bruch.is_none() && let Some(f) = self.fl.iter_mut().find(|f| f.layer.wl_surface() == o) { f.s = n as f32; f.neu_zeichnen() } }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, o: &WlSurface, _: u32) { if let Some(f) = self.fl.iter_mut().find(|f| f.layer.wl_surface() == o) { f.bild_gezeigt() } }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}
impl OutputHandler for Schale {
    fn output_state(&mut self) -> &mut OutputState { &mut self.ausgaben }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, o: WlOutput) { self.schirm_da(o) }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, o: WlOutput) { let n = self.schirmmass(&o); if !self.fl.iter().any(|f| f.ausgabe == o) { self.karten_weg(); self.tisch_ordnen(); return self.schirm_da(o) }
        // KWin meldet sich auch, wenn sich an der Grösse nichts ändert: Dann bleiben Startmenü, Mitteilungen und Anzeige stehen
        if !self.fl.iter().any(|f| f.ausgabe == o && f.schirm != n) { return } self.karten_weg(); for f in self.fl.iter_mut().filter(|f| f.ausgabe == o && f.schirm != n) { f.schirm = n; f.neu_zeichnen() } self.tisch_ordnen() }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: WlOutput) { self.karten_weg(); self.fl.retain(|f| f.ausgabe != o); self.haupt_neu() }
}
impl LayerShellHandler for Schale {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface) { self.fl.retain(|f| &f.layer != l); }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface, c: LayerSurfaceConfigure, _: u32) { if let Some(f) = self.fl.iter_mut().find(|f| &f.layer == l) { f.bereit = true; let n = c.new_size; if n.0 > 0 && n.1 > 0 && n != f.mass { f.mass = n; f.neu_zeichnen() } else { f.schmutzig = true } } }
}
impl SeatHandler for Schale {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.sitze }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, s: WlSeat, c: Capability) {
        self.sitz = Some(s.clone()); if self.daten_ger.is_none() { self.daten_ger = self.daten_verw.as_ref().map(|m| m.get_data_device(qh, &s)) }
        if c == Capability::Keyboard && self.tastatur.is_none() { self.tastatur = self.sitze.get_keyboard_with_repeat(qh, &s, None, self.lh.clone(), Box::new(|s: &mut Schale, _: &WlKeyboard, e| s.taste(e))).map_err(|e| eprintln!("Tastatur: {e}")).ok() }
        if c == Capability::Pointer && self.maus.is_none() { let o = self.comp.create_surface(qh); self.maus = self.sitze.get_pointer_with_theme::<Self, ()>(qh, &s, self.shm.wl_shm(), o, ThemeSpec::default()).map_err(|e| eprintln!("Maus: {e}")).ok() }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, c: Capability) { if c == Capability::Keyboard && let Some(t) = self.tastatur.take() { t.release() } if c == Capability::Pointer { self.maus = None } }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl KeyboardHandler for Schale {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, o: &WlSurface, s: u32, _: &[u32], _: &[Keysym]) { self.serie = s; self.tisch.fokus = Some(o.clone()) }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32) { self.tisch.fokus = None }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, s: u32, e: KeyEvent) { self.serie = s; self.taste(e) }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, e: KeyEvent) { if e.keysym != Keysym::F5 { self.taste(e) } }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, m: Modifiers, _: RawModifiers, l: u32) { self.mods = m; self.belegung = l }
    fn update_keymap(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, k: Keymap<'_>) { self.v_tasten = v_tasten(k.as_string()) }
}
impl PointerHandler for Schale {
    fn pointer_frame(&mut self, c: &Connection, _: &QueueHandle<Self>, _: &WlPointer, ev: &[PointerEvent]) {
        for e in ev {
            let Some(i) = self.fl.iter().position(|f| f.layer.wl_surface() == &e.surface) else { continue }; let (x, y) = (e.position.0 as f32 / self.fl[i].t, e.position.1 as f32 / self.fl[i].t);
            match e.kind {
                PointerEventKind::Enter { .. } => { if let Some(m) = &self.maus { let _ = m.set_cursor(c, CursorIcon::Default); } self.zeiger = CursorIcon::Default; self.maus_bewegt(i, x, y) }
                PointerEventKind::Leave { .. } => { if self.ist_tisch(i) { self.tisch_verlassen() } let f = &mut self.fl[i]; f.maus = None; f.gedrueckt = None; if self.z.leistenzug.take().is_some() { self.hinweis_weg(); self.schmutz(Art::Leiste) } if self.z.start.zug.take().is_some() || self.z.start.griff.is_some() { self.start_los(); } let f = &mut self.fl[i]; if !matches!(f.art, Art::Grund | Art::Faenger) { f.neu_zeichnen() } self.hinweis_weg() }
                PointerEventKind::Motion { .. } => self.maus_bewegt(i, x, y),
                PointerEventKind::Press { button, serial, .. } => { self.serie = serial; self.maus_druck(i, x, y, button) }
                PointerEventKind::Release { button, serial, .. } => { self.serie = serial; self.maus_los(i, x, y, button) }
                PointerEventKind::Axis { vertical, .. } => if !vertical.is_none() { let schritt = if vertical.value120 != 0 { vertical.value120 as f32 / 120.0 } else { vertical.absolute as f32 / 15.0 }; if schritt != 0.0 { self.rad(i, x, y, schritt) } },
            }
        }
    }
}
impl Schale {
    pub fn schmutz(&mut self, a: Art) { for f in self.fl.iter_mut().filter(|f| f.art == a) { f.neu_zeichnen() } }
    pub fn zeiger(&mut self, a: CursorIcon) { if self.zeiger != a && let Some(m) = &self.maus { let _ = m.set_cursor(&self.conn, a); self.zeiger = a } }
    pub fn farben(&self) -> crate::baukasten::Farben { crate::baukasten::Farben::von(&self.z.einst) }
    pub fn alles_schmutz(&mut self) { for f in &mut self.fl { f.neu_zeichnen() } }
    pub fn ausgabename(&self, o: &WlOutput) -> String { self.ausgaben.info(o).and_then(|i| i.name).unwrap_or_else(|| format!("{:?}", o.id())) }
    /// Grösse eines Bildschirms in Einheiten der Oberfläche: Mit grösserer Schrift passt weniger darauf
    pub fn schirmmass(&self, o: &WlOutput) -> (f32, f32) { let t = self.z.einst.text(); let (b, h) = self.ausgaben.info(o).and_then(|i| i.logical_size).map(|(b, h)| (b as f32, h as f32)).unwrap_or((1280.0, 720.0)); (b / t, h / t) }
    /// Andere Textgrösse oder andere Symbole der Leiste: alles, was offen bleibt, neu bemessen
    pub fn groesse_neu(&mut self) {
        self.karten_weg(); self.lager.clear(); let t = self.z.einst.text(); for i in 0..self.fl.len() { let s = self.schirmmass(&self.fl[i].ausgabe.clone()); let f = &mut self.fl[i]; f.t = t; f.schirm = s; if f.art == Art::Leiste { f.anpassen(&self.z, &mut self.mittel) } else { f.neu_zeichnen() } }
        self.mini.clear(); self.tisch_ordnen()
    }
    fn skala_von(&self, o: &WlOutput) -> f32 { self.skala.get(&self.ausgabename(o)).copied().unwrap_or_else(|| self.ausgaben.info(o).map(|i| i.scale_factor as f32).unwrap_or(1.0)) }
    /// Startmenü, Schnelleinstellungen und Kalender im Leerlauf vorbereiten: Symbole, Schrift und Schatten sind dann beim Öffnen schon da
    pub fn bald_vorwaermen(&mut self) { self.warm_nr += 1; self.spaeter(Duration::from_millis(900), Spaeter::Vorwaermen(self.warm_nr * 4)) }
    pub fn vorwaermen(&mut self, n: u32) {
        if n / 4 != self.warm_nr { return } if self.fl.iter().any(|f| f.art.karte()) { return self.spaeter(Duration::from_secs(2), Spaeter::Vorwaermen(n)) } let Some(o) = self.fl.iter().find(|f| f.art == Art::Leiste).map(|f| f.ausgabe.clone()) else { return };
        let Some(art) = [Art::Start, Art::Schnell, Art::Kalender].get(n as usize % 4).copied() else { return }; if art == Art::Start { self.plaetze_neu(); let (k, e) = (self.skala_von(&o) * self.z.einst.text(), &self.z.einst.menue); if e.zoom > 100 { let g = e.symbol as f32 * e.schrift.max(1) as f32 / 100.0 * k; for a in self.z.angeheftet() { self.mittel.vorladen(&symbol(a), g) } } }
        let (schirm, s) = (self.schirmmass(&o), self.skala_von(&o)); flaeche::vorbereiten(art, self.lager.entry(art).or_default(), &self.shm, &mut self.mittel, &self.z, schirm, s); self.spaeter(Duration::from_millis(120), Spaeter::Vorwaermen(n + 1))
    }
    fn schirm_da(&mut self, o: WlOutput) { if self.fl.iter().any(|f| f.ausgabe == o && f.art == Art::Leiste) { return } self.oeffnen(Art::Grund, &o, (0.0, 0.0)); self.oeffnen(Art::Leiste, &o, (0.0, 0.0)); self.haupt_neu() }
    /// Der Hauptbildschirm, wie er in den Einstellungen steht
    pub fn haupt(&self) -> Option<WlOutput> { let mut v: Vec<WlOutput> = self.ausgaben.outputs().collect(); let n: Vec<String> = v.iter().map(|o| self.ausgabename(o)).collect(); self.reihe.vorderster(&n).map(|i| v.swap_remove(i)) }
    /// Ein Bildschirm kam, ging oder wurde Hauptbildschirm: Symbole und Mitteilungen ziehen dorthin
    fn haupt_neu(&mut self) { self.tisch_ordnen(); let h = self.haupt(); self.fl.retain(|f| f.art != Art::Meldungen || Some(&f.ausgabe) == h.as_ref()); if !self.z.meldungen.is_empty() { self.meldungen_zeigen() } }
    pub fn oeffnen(&mut self, art: Art, o: &WlOutput, ort: (f32, f32)) -> u64 {
        let schirm = self.schirmmass(o); let angelegt = self.fl.iter().any(|f| f.art == Art::Leiste && f.ausgabe == *o && f.angelegt); let b = art.bau(&self.z, &mut self.mittel, schirm, ort, angelegt); let s = self.comp.create_surface(&self.qh);
        let v = self.viewporter.as_ref().map(|v| v.get_viewport(&s, &self.qh, Still)); let br = self.bruch.as_ref().filter(|_| v.is_some()).map(|m| m.get_fractional_scale(&s, &self.qh, Bruch(s.clone())));
        let skala = self.skala_von(o); let al = self.alpha.as_ref().map(|m| m.get_surface(&s, &self.qh, Still)); let sp = self.lager.remove(&art).unwrap_or_default();
        let l = self.layer.create_layer_surface(&self.qh, s, b.ebene, Some(b.name), Some(o)); l.set_anchor(b.anker); l.set_size(b.mass.0, b.mass.1); l.set_exclusive_zone(b.zone); l.set_margin(b.rand.0, b.rand.1, b.rand.2, b.rand.3); l.set_keyboard_interactivity(b.tasten); l.commit();
        self.nr += 1; let mut f = Flaeche::neu(self.nr, art, o.clone(), schirm, ort, self.z.einst.text(), l, v, br, al, skala, sp); f.angelegt = angelegt; self.fl.push(f); self.nr
    }
    /// Bild des Fensters von KWin holen, wenn es zu seinem Programm kein Symbol gibt
    fn fensterbild(&mut self, u: &str) {
        let Some(f) = self.z.fenster.iter().find(|f| f.uuid == u) else { return }; if let Some(s) = f.app.as_deref().and_then(|i| self.z.app(i)).map(crate::zustand::symbol) && self.mittel.gibt_es(&s) { return }
        let Some(p) = self.proxys.get(u).filter(|p| p.version() >= 7) else { return }; let Ok((mut lesen, schreiben)) = std::io::pipe() else { return }; use std::os::fd::AsFd; p.get_icon(schreiben.as_fd()); let _ = self.conn.flush(); drop(schreiben);
        let (ev, u) = (self.ev.clone(), u.to_string()); let px = (crate::ansicht::leiste::symbolmass(&self.z.einst) * self.fl.iter().filter(|f| f.art == Art::Leiste).map(|f| f.s).fold(1.0, f32::max)).ceil() as u32;
        std::thread::spawn(move || { use std::io::Read; let mut v = vec![]; if lesen.by_ref().take(16 << 20).read_to_end(&mut v).is_ok() && let Some(b) = malen::fensterbild(&v, px) { let _ = ev.send(Ereignis::Fensterbild(u, b)); } });
    }
    /// Der laufende Minutentakt passt erst wieder, wenn er einmal abgelaufen ist; bis dahin springt ein zweiter ein
    pub fn uhr_gestellt(&mut self) { self.minute(); let _ = self.lh.insert_source(Timer::from_duration(bis_minute()), |_, _, s: &mut Schale| { s.minute(); TimeoutAction::Drop }); }
    pub fn spaeter(&self, d: Duration, w: Spaeter) { let _ = self.lh.insert_source(Timer::from_duration(d), move |_, _, s: &mut Schale| { s.frist(w.clone()); TimeoutAction::Drop }); }
    /// Nach jeder Runde: fertige Flächen entfernen, geänderte zeichnen
    /// Die schwebende Leiste legt sich an den Rand, solange ein Fenster auf ihrem Bildschirm bis zu ihr reicht
    fn leiste_anlegen(&mut self) {
        let streifen = self.z.einst.leiste_streifen() * self.z.einst.text();
        for i in 0..self.fl.len() { if self.fl[i].art != Art::Leiste { continue }
            let an = self.z.einst.leiste_schwebend && self.ausgaben.info(&self.fl[i].ausgabe).and_then(|a| Some((a.logical_position?, a.logical_size?))).is_some_and(|s| self.z.fenster.iter().any(|f| beruehrt(f, s, streifen)));
            if an != self.fl[i].angelegt {
                // Offene Karten gehen mit
                let o = self.fl[i].ausgabe.clone(); for f in self.fl.iter_mut().filter(|f| f.ausgabe == o) { f.angelegt = an; if f.art == Art::Leiste { f.neu_zeichnen() } else if f.art.ueber_leiste() && !f.zu { f.anpassen(&self.z, &mut self.mittel) } }
            }
        }
    }
    fn nachher(&mut self) {
        // Fehlt ein Symbol, liegt es vielleicht erst in ein paar Sekunden da: Pakete legen den Eintrag im Menü oft vor dem Bild ab
        if self.mittel.fehlte { self.mittel.fehlte = false; if let Some(s) = [2u64, 4, 8, 20, 60, 180].get(self.symbolversuch as usize) && !self.symbol_wartet { self.symbol_wartet = true; self.symbolversuch += 1; self.spaeter(Duration::from_secs(*s), Spaeter::SymboleFehlen) } }
        // Glas nur, solange KWin dahinter wirklich weichzeichnet: Halb durchsichtig ohne Weichzeichner wäre nicht lesbar
        let g = self.z.einst.glas && self.glaswerk.kann(); if g != self.z.glas { self.z.glas = g; if !g { self.fl.iter_mut().for_each(|f| f.glas_weg()) } /* Der Weichzeichner kam oder ging: auch die Fenstertitel richten sich danach */ if self.z.einst.glas { self.dienste.tun(Befehl::RahmenNeu) } self.alles_schmutz(); self.bald_vorwaermen() }
        self.leiste_anlegen();
        for i in 0..self.fl.len() { if self.fl[i].will_zeichnen() { let f = &mut self.fl[i]; if self.z.glas && f.scheibe.is_none() && f.art.glas() { f.scheibe = self.glaswerk.fuer(f.layer.wl_surface(), &self.qh) } f.zeichnen(&self.qh, &self.shm, &self.comp, &mut self.mittel, &self.z); if f.art == Art::Leiste { self.ziele_melden(i) } } }
        if self.fl.iter().any(|f| f.fertig) { for f in self.fl.iter_mut().filter(|f| f.fertig && f.art.behalten()) { self.lager.insert(f.art, std::mem::take(&mut f.speicher)); } self.fl.retain(|f| !f.fertig); self.mittel.aufraeumen() }
    }
    /// KWin sagen, wohin Fenster beim Minimieren fliegen
    fn ziele_melden(&mut self, i: usize) {
        let f = &self.fl[i]; for a in self.z.leiste() { let Some(z) = f.zone(&format!("app:{}", a.id)) else { continue }; let r = z.r; let k = |v: f32| (v * f.t).round() as u32; let neu = (k(r.x), k(r.b)); for u in &a.fenster { if self.mini.get(&(u.clone(), f.nr)) == Some(&neu) { continue } if let Some(p) = self.proxys.get(u) { p.set_minimized_geometry(f.layer.wl_surface(), neu.0, k(r.y), neu.1, k(r.h)); self.mini.insert((u.clone(), f.nr), neu); } } }
    }
    /// Strg+V im aktiven Fenster auslösen, im Terminal mit Umschalt.
    pub fn einfuegen_tippen(&mut self) {
        let Some(t) = &self.tippen else { return }; let Some(f) = self.z.fenster.iter().find(|f| f.aktiv && !f.minimiert) else { return }; let terminal = f.app.as_deref().and_then(|a| self.z.app(a)).is_some_and(|a| a.kategorien.iter().any(|k| k == "TerminalEmulator"));
        let v = self.v_tasten.get(self.belegung as usize).copied().unwrap_or(47); let folge: Vec<u32> = if terminal { vec![29, 42, v] } else { vec![29, v] };
        for (k, an) in folge.iter().map(|k| (*k, 1)).chain(folge.iter().rev().map(|k| (*k, 0))) { t.keyboard_key(k, an) } let _ = self.conn.flush();
    }
    pub fn regler(&mut self, r: Regler, v: f32) { let v = v.clamp(0.0, 1.0); match r { Regler::Ton => { self.z.ton.laut = v; if v > 0.0 { self.z.ton.stumm = false } self.ton_gezogen = Some(Instant::now()); if let Some(t) = &self.ton { t.laut(v) } } Regler::Helligkeit => { self.z.hell = Some(v); self.ton_gezogen = Some(Instant::now()); self.dienste.tun(Befehl::Helligkeit(v)) } } self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
}
/// Auf welcher Taste je Belegung das „v“ liegt (Zahl des Kerns). Ohne lateinisches „v“ gilt die übliche Stelle: So erkennen Programme auch dort Strg+V.
fn v_tasten(text: String) -> Vec<u32> {
    use xkbcommon::xkb; let c = xkb::Context::new(xkb::CONTEXT_NO_FLAGS); let Some(k) = xkb::Keymap::new_from_string(&c, text, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS) else { return vec![] };
    (0..k.num_layouts()).map(|l| (k.min_keycode().raw()..=k.max_keycode().raw()).find(|n| k.key_get_syms_by_level((*n).into(), l, 0).contains(&xkb::Keysym::v)).map_or(47, |n| n - 8)).collect()
}
fn bis_minute() -> Duration { let ms = chrono::Local::now().timestamp_millis().rem_euclid(60_000) as u64; Duration::from_millis(60_020 - ms) }

pub fn laufen() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?; let (globals, queue) = registry_queue_init::<Schale>(&conn)?; let qh = queue.handle();
    let mut schleife: EventLoop<'static, Schale> = EventLoop::try_new()?; let lh = schleife.handle(); let (ev, ein) = channel::channel::<Ereignis>();
    let layer = LayerShell::bind(&globals, &qh).map_err(|e| format!("layer-shell fehlt: {e}"))?; let mut z = Zustand::neu(); z.wetter = crate::bedienung::wetter_gespeichert(&z);
    kern::symbole::setzen(z.einst.symbolwahl()); let mut mittel = Mittel::neu(); mittel.symbole_neu(z.einst.dunkel());
    let fenster_verw = globals.bind(&qh, 13..=18, Still).map_err(|e| eprintln!("Fensterliste fehlt (Berechtigung in der .desktop-Datei?): {e}")).ok();
    let ablage = ablage::Dienst::neu(ev.clone(), z.einst.ablage_verlauf); let tippen: Option<OrgKdeKwinFakeInput> = globals.bind(&qh, 4..=4, Still).map_err(|e| eprintln!("Einfügen aus der Zwischenablage: {e}")).ok(); if let Some(t) = &tippen { t.authenticate("SuisseTux".into(), "Zwischenablage".into()) }
    let mut s = Schale { reihe: Reihe::neu(&globals, &qh), registry: RegistryState::new(&globals), sitze: SeatState::new(&globals, &qh), ausgaben: OutputState::new(&globals, &qh), shm: Shm::bind(&globals, &qh)?, comp: CompositorState::bind(&globals, &qh)?, layer, viewporter: globals.bind(&qh, 1..=1, Still).ok(), bruch: globals.bind(&qh, 1..=1, Still).ok(), alpha: globals.bind(&qh, 1..=1, Still).ok(), glaswerk: crate::glas::Glaswerk::neu(&globals, &qh), lager: HashMap::new(), warm_nr: 0, fenster_verw, aktivierung: ActivationState::bind(&globals, &qh).ok(),
        qh, lh: lh.clone(), tastatur: None, maus: None, sitz: None, serie: 0, kalender_auf: None, mods: Modifiers::default(), mittel, z, fl: vec![], skala: HashMap::new(), nr: 0, proxys: HashMap::new(), dienste: dienste::beginnen(ev.clone()), ton: ton::Dienst::neu(ev.clone()), ablage, tippen, v_tasten: vec![], belegung: 0, ev: ev.clone(), such_nr: 0, anzeige_nr: 0, frage_nr: 0, ende: false, mini: HashMap::new(), aktion_marke: HashMap::new(), ton_gezogen: None, wetter_stand: None, conn: conn.clone(), zeiger: CursorIcon::Default, meldung_nr: 0, blaettert: false, bildstand: None, teilbar: vec![], dateimenue: None, vorschau: None, leiste_gedrueckt: None, tisch: Default::default(), daten_verw: None, daten_ger: None, takt: Default::default(), gruss: Some(Instant::now()), gruss_wartet: false, symbolversuch: 0, symbol_wartet: false, wache: Default::default(), updates: None, offene: None, bt_gelesen: false, bt_gemeldet: HashMap::new(), bt_verloren: Default::default() };
    s.daten_verw = DataDeviceManagerState::bind(&globals, &s.qh).map_err(|e| eprintln!("Zwischenablage: {e}")).ok();
    WaylandSource::new(conn, queue).insert(lh.clone())?;
    lh.insert_source(ein, |e, _, s: &mut Schale| if let channel::Event::Msg(e) = e { s.ereignis(e) }).map_err(|e| e.to_string())?;
    lh.insert_source(Timer::from_duration(bis_minute()), |_, _, s: &mut Schale| { s.minute(); TimeoutAction::ToDuration(bis_minute()) }).map_err(|e| e.to_string())?;
    s.dienste.tun(Befehl::Zuletzt); s.wetter_holen(false); s.bald_vorwaermen();
    // systemd: bereit
    if let Some(p) = std::env::var_os("NOTIFY_SOCKET") { use std::os::unix::net::UnixDatagram; if let Ok(d) = UnixDatagram::unbound() { let p = p.to_string_lossy().into_owned(); let r = if let Some(a) = p.strip_prefix('@') { use std::os::linux::net::SocketAddrExt; std::os::unix::net::SocketAddr::from_abstract_name(a).and_then(|a| d.send_to_addr(b"READY=1", &a)) } else { d.send_to(b"READY=1", &p) }; if let Err(e) = r { eprintln!("Bereitmeldung: {e}") } } }
    let signal = schleife.get_signal();
    schleife.run(None, &mut s, move |s| { s.nachher(); if s.ende { signal.stop() } })?; Ok(())
}
#[cfg(test)]
mod tests {
    use super::*; use xkbcommon::xkb;
    #[test] fn taste_mit_v() {
        let k = |l: &str, v: &str| { let c = xkb::Context::new(xkb::CONTEXT_NO_FLAGS); xkb::Keymap::new_from_names(&c, "evdev", "pc105", l, v, None, xkb::KEYMAP_COMPILE_NO_FLAGS).map(|k| v_tasten(k.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1))) };
        // Belegungen aus xkb-data; ohne das Paket gibt es nichts zu prüfen
        if let Some(v) = k("ch,ru,us", ",,dvorak") { assert_eq!(v, [47, 47, 52]) } assert!(v_tasten("quatsch".into()).is_empty());
    }
}
