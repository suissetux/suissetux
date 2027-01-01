// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Weiches Rollen um ein `scrollable` herum. iced springt je Raste um 60 Punkte; hier gleitet der Inhalt der Raste nach.
//! Das Touchpad gleitet schon selbst: Seine Punkte gehen ohne Umweg durch, nur auf den Massstab des Bildschirms umgerechnet.
//! Gerollt wird ohne neuen Aufbau der Seite, es wird nur neu gezeichnet.
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree, tree}};
use iced::time::Instant;
use iced::{Element, Event, Length, Rectangle, Size, Theme, Vector, mouse::ScrollDelta, window};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
type R = iced::Renderer;

/// Punkte je Raste und Zeit, in der etwa zwei Drittel des Wegs zurückgelegt sind
pub const RASTE: f32 = 110.0; const NACHLAUF: f32 = 0.05;
/// Massstab des Bildschirms: winit meldet Touchpad-Wege in echten Bildpunkten
static MASSSTAB: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn massstab() -> f32 { f32::from_bits(MASSSTAB.load(Relaxed)) }

/// Weg in diesem Bild bei `dt` Sekunden Abstand; der letzte halbe Punkt kommt auf einmal
pub fn schritt(rest: f32, dt: f32, tempo: f32) -> f32 { if tempo <= 0.0 || rest.abs() < 0.5 { rest } else { rest * (1.0 - (-dt / (NACHLAUF * tempo)).exp()) } }

pub struct Rollen<'a, M> { inhalt: Element<'a, M>, tempo: f32, faktor: f32 }
/// `tempo`: Faktor der Animationen (0 = sofort), `faktor`: Vergrösserung der Oberfläche
pub fn weich<'a, M: 'a>(inhalt: impl Into<Element<'a, M>>, tempo: f32, faktor: f32) -> Rollen<'a, M> { Rollen { inhalt: inhalt.into(), tempo, faktor } }
#[derive(Default)]
struct Lauf { rest: f32, zuletzt: Option<Instant> }

impl<M> Widget<M, Theme, R> for Rollen<'_, M> {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Lauf>() }
    fn state(&self) -> tree::State { tree::State::new(Lauf::default()) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.inhalt)] }
    fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.inhalt)) }
    fn size(&self) -> Size<Length> { self.inhalt.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.inhalt.as_widget().size_hint() }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { self.inhalt.as_widget_mut().layout(&mut t.children[0], r, l) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { self.inhalt.as_widget_mut().operate(&mut t.children[0], l, r, o) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) {
        let lauf = t.state.downcast_mut::<Lauf>(); let kind = &mut t.children[0];
        match e {
            Event::Window(window::Event::Rescaled(m)) if *m > 0.0 => MASSSTAB.store(m.to_bits(), Relaxed),
            Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Lines { y, x } }) if *x == 0.0 && *y != 0.0 && c.is_over(l.bounds()) => {
                // Richtungswechsel wirkt sofort
                let weg = y * RASTE; if lauf.rest * weg < 0.0 { lauf.rest = 0.0 } lauf.rest += weg; if lauf.zuletzt.is_none() { lauf.zuletzt = Some(Instant::now()) } s.capture_event(); s.request_redraw(); return
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x, y } }) => {
                lauf.rest = 0.0; let k = (massstab() * self.faktor).max(0.1); let e = Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x: x / k, y: y / k } });
                self.inhalt.as_widget_mut().update(kind, &e, l, c, r, cb, s, v); s.request_redraw(); return
            }
            Event::Window(window::Event::RedrawRequested(jetzt)) if lauf.rest != 0.0 => {
                let dt = lauf.zuletzt.map_or(0.0, |z| jetzt.saturating_duration_since(z).as_secs_f32()).clamp(0.002, 0.05); let weg = schritt(lauf.rest, dt, self.tempo); lauf.rest -= weg; lauf.zuletzt = Some(*jetzt);
                // Eigene Hülle, damit das Neuzeichnen selbst nicht als erledigt gilt
                let mut m = vec![]; let mut eigene = Shell::new(&mut m); self.inhalt.as_widget_mut().update(kind, &Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x: 0.0, y: weg } }), l, c, r, cb, &mut eigene, v); s.merge(eigene, |m| m);
                if !c.is_over(l.bounds()) { lauf.rest = 0.0 } if lauf.rest == 0.0 { lauf.zuletzt = None } s.request_redraw();
            }
            _ => {}
        }
        self.inhalt.as_widget_mut().update(kind, e, l, c, r, cb, s, v)
    }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { self.inhalt.as_widget().draw(&t.children[0], r, th, st, l, c, v) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.inhalt.as_widget().mouse_interaction(&t.children[0], l, c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> { self.inhalt.as_widget_mut().overlay(&mut t.children[0], l, r, v, tr) }
}
impl<'a, M: 'a> From<Rollen<'a, M>> for Element<'a, M> { fn from(r: Rollen<'a, M>) -> Self { Element::new(r) } }

#[cfg(test)]
mod tests { use super::*;
    /// Der ganze Weg kommt an, ohne Überschiessen, bei jeder Bildrate in etwa gleicher Zeit
    #[test] fn gleitet_genau_ans_ziel() {
        for hz in [60.0, 165.0, 240.0] { let (mut rest, mut weg, mut n) = (RASTE, 0.0, 0); while rest != 0.0 { let s = schritt(rest, 1.0 / hz, 1.0); assert!(s > 0.0 && s <= rest); rest -= s; weg += s; n += 1 } assert!((weg - RASTE).abs() < 0.01); let z = n as f32 / hz; assert!((0.2..0.36).contains(&z), "{hz} Hz: {z} s") }
        assert_eq!(schritt(80.0, 0.006, 0.0), 80.0); assert!(schritt(80.0, 0.006, 0.25) > schritt(80.0, 0.006, 1.0));
    } }
