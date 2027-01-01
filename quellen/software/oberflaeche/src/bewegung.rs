// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Weiche Bewegungen, die sich selbst zeichnen: Die Ansicht wird dafür nicht in jedem Bild neu gebaut.
//! `Rollen` macht aus Radschritten eine gleitende Bewegung, `Auftritt` blendet einen Bereich ein, `Balken` füllt sich ruhig.
use crate::{ansicht::El, app::Message, stil};
use iced::{Border, Event, Length, Rectangle, Renderer, Size, Theme, Vector, advanced::{self, Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer::{self, Quad}, widget::{Operation, Tree, tree}}, time::Instant, window};
use advanced::Renderer as _;
use std::cell::Cell;

/// Weg je Radschritt in Punkten
const SCHRITT: f32 = 104.0;
/// Zeit, in der rund zwei Drittel des Weges zurückgelegt sind (bei Tempo „normal“)
const TRAEGE: f32 = 0.055;

/// Anteil des restlichen Weges, der in `dt` Sekunden zurückgelegt wird; unabhängig von der Bildrate
fn anteil(dt: f32, traege: f32) -> f32 { if traege <= 0.0 { 1.0 } else { 1.0 - (-dt / traege).exp() } }

macro_rules! durchreichen {
    () => {
        fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.innen)] }
        fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.innen)) }
        fn size(&self) -> Size<Length> { self.innen.as_widget().size() }
        fn size_hint(&self) -> Size<Length> { self.innen.as_widget().size_hint() }
        fn layout(&mut self, t: &mut Tree, r: &Renderer, g: &layout::Limits) -> layout::Node { self.innen.as_widget_mut().layout(&mut t.children[0], r, g) }
        fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) { self.innen.as_widget_mut().operate(&mut t.children[0], l, r, o) }
        fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> mouse::Interaction { self.innen.as_widget().mouse_interaction(&t.children[0], l, c, v, r) }
        fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &Renderer, v: &Rectangle, d: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> { self.innen.as_widget_mut().overlay(&mut t.children[0], l, r, v, d) }
    };
}

/// Umhüllt ein `scrollable`. Touchpads liefern Punkte und bleiben unverändert.
pub struct Rollen<'a> { innen: El<'a>, faktor: f32, seite: Option<(&'a Cell<f32>, Instant)> }
#[derive(Default)]
struct Rollt { rest: f32, zuletzt: Option<Instant>, zeiger: mouse::Cursor, seite: Option<Instant> }
pub fn rollen<'a>(innen: impl Into<El<'a>>, faktor: f32) -> El<'a> { iced::Element::new(Rollen { innen: innen.into(), faktor, seite: None }) }
/// Der Inhalt einer ganzen Seite: `stand` weiss danach immer, wie weit gerollt ist. Wechselt `seit`, beginnt eine neue Seite, und der Rest einer Bewegung verfällt.
pub fn seite<'a>(innen: impl Into<El<'a>>, faktor: f32, stand: &'a Cell<f32>, seit: Instant) -> El<'a> { iced::Element::new(Rollen { innen: innen.into(), faktor, seite: Some((stand, seit)) }) }
/// Liest den Stand des obersten `scrollable`; dessen Inhalt wird nicht durchsucht
#[derive(Default)]
struct Lesen(Option<f32>);
impl Operation for Lesen {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}
    fn scrollable(&mut self, _: Option<&advanced::widget::Id>, _: Rectangle, _: Rectangle, weg: Vector, _: &mut dyn advanced::widget::operation::Scrollable) { self.0 = Some(weg.y) }
}
impl Rollen<'_> {
    fn bewegen(&mut self, u: &mut Rollt, children: &mut [Tree], e: &Event, l: Layout<'_>, z: mouse::Cursor, r: &Renderer, c: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        if let Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { y, .. } }) = e && *y != 0.0 {
            if s.is_event_captured() || !z.is_over(l.bounds()) { return }
            let weg = -y * SCHRITT;
            if self.faktor <= 0.0 { self.schieben(&mut children[0], weg, l, z, r, c, s, v); s.capture_event(); return }
            // Gegenrichtung: sofort umkehren statt erst auslaufen
            if u.rest * weg < 0.0 { u.rest = 0.0 }
            u.rest += weg;
            u.zeiger = z;
            s.capture_event();
            s.request_redraw();
            return
        }
        self.innen.as_widget_mut().update(&mut children[0], e, l, z, r, c, s, v);
        match e {
            Event::Window(window::Event::RedrawRequested(jetzt)) if u.rest != 0.0 => {
                let dt = u.zuletzt.map_or(1.0 / 120.0, |d| jetzt.saturating_duration_since(d).as_secs_f32()).min(0.05);
                let mut weg = u.rest * anteil(dt, TRAEGE * self.faktor);
                if (u.rest - weg).abs() < 0.5 { weg = u.rest }
                u.rest -= weg;
                u.zuletzt = (u.rest != 0.0).then_some(*jetzt);
                let z = u.zeiger;
                self.schieben(&mut children[0], weg, l, z, r, c, s, v);
                s.request_redraw();
            }
            // Wer klickt oder mit dem Finger rollt, will an Ort und Stelle bleiben
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. }) => { u.rest = 0.0; u.zuletzt = None }
            _ => {}
        }
    }
    fn schieben(&mut self, t: &mut Tree, weg: f32, l: Layout<'_>, z: mouse::Cursor, r: &Renderer, c: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        // Eigene Hülle: Das innere Ereignis darf das äussere nicht als erledigt kennzeichnen
        let mut post = Vec::new();
        let (neu_legen, neu_bauen, zeichnen) = {
            let mut h = Shell::new(&mut post);
            self.innen.as_widget_mut().update(t, &Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -weg } }), l, z, r, c, &mut h, v);
            (h.is_layout_invalid(), h.are_widgets_invalid(), h.redraw_request())
        };
        for m in post { s.publish(m) }
        if neu_legen { s.invalidate_layout() }
        if neu_bauen { s.invalidate_widgets() }
        s.request_redraw_at(zeichnen);
    }
}
impl Widget<Message, Theme, Renderer> for Rollen<'_> {
    durchreichen!();
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Rollt>() }
    fn state(&self) -> tree::State { tree::State::new(Rollt::default()) }
    fn draw(&self, t: &Tree, r: &mut Renderer, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { self.innen.as_widget().draw(&t.children[0], r, th, st, l, c, v) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, z: mouse::Cursor, r: &Renderer, c: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        let Tree { state, children, .. } = t;
        let u = state.downcast_mut::<Rollt>();
        if let Some((_, seit)) = self.seite && u.seite != Some(seit) { (u.rest, u.zuletzt, u.seite) = (0.0, None, Some(seit)) }
        self.bewegen(u, children, e, l, z, r, c, s, v);
        if let Some((stand, _)) = self.seite {
            let mut o = Lesen::default();
            self.innen.as_widget_mut().operate(&mut children[0], l, r, &mut o);
            if let Some(y) = o.0 { stand.set(y) }
        }
    }
}

/// Blendet seinen Inhalt ein und lässt ihn ein kleines Stück hochgleiten. Gemalt wird dafür nur ein Schleier in der Farbe des Grundes.
pub struct Auftritt<'a> { innen: El<'a>, seit: Instant, dauer: f32, weg: f32, grund: u32, ecken: f32 }
#[derive(Default)]
struct Tritt { jetzt: Option<Instant> }
pub fn auftritt<'a>(innen: impl Into<El<'a>>, seit: Instant, dauer: f32, weg: f32, grund: u32, ecken: f32) -> El<'a> { iced::Element::new(Auftritt { innen: innen.into(), seit, dauer, weg, grund, ecken }) }
impl Auftritt<'_> {
    fn da(&self, u: &Tritt) -> f32 {
        if self.dauer <= 0.0 { return 1.0 }
        let x = (u.jetzt.map_or(0.0, |j| j.saturating_duration_since(self.seit).as_secs_f32()) / self.dauer).clamp(0.0, 1.0);
        1.0 - (1.0 - x).powi(3)
    }
}
impl Widget<Message, Theme, Renderer> for Auftritt<'_> {
    durchreichen!();
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Tritt>() }
    fn state(&self) -> tree::State { tree::State::new(Tritt::default()) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, z: mouse::Cursor, r: &Renderer, c: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        if let Event::Window(window::Event::RedrawRequested(jetzt)) = e {
            let u = t.state.downcast_mut::<Tritt>();
            u.jetzt = Some(*jetzt);
            if self.da(u) < 1.0 { s.request_redraw() }
        }
        self.innen.as_widget_mut().update(&mut t.children[0], e, l, z, r, c, s, v)
    }
    fn draw(&self, t: &Tree, r: &mut Renderer, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        let da = self.da(t.state.downcast_ref::<Tritt>());
        if da >= 1.0 { return self.innen.as_widget().draw(&t.children[0], r, th, st, l, c, v) }
        r.with_translation(Vector::new(0.0, (1.0 - da) * self.weg), |r| self.innen.as_widget().draw(&t.children[0], r, th, st, l, c, v));
        let Some(b) = l.bounds().intersection(v) else { return };
        r.with_layer(b, |r| r.fill_quad(Quad { bounds: b, border: Border { radius: self.ecken.into(), ..Default::default() }, ..Default::default() }, stil::fa(self.grund, 1.0 - da)));
    }
}

/// Fortschritt: gleitet zum neuen Wert, statt zu springen
pub struct Balken { anteil: f32, breite: Length, grund: iced::Color, farbe: iced::Color, faktor: f32 }
#[derive(Default)]
struct Fuellung { gezeigt: f32, zuletzt: Option<Instant> }
pub fn balken<'a>(p: stil::Farben, anteil: Option<f32>, breite: Length, faktor: f32) -> El<'a> { iced::Element::new(Balken { anteil: anteil.unwrap_or(0.0).clamp(0.0, 1.0), breite, grund: stil::f(p.linie), farbe: stil::f(p.akzent), faktor }) }
impl Widget<Message, Theme, Renderer> for Balken {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Fuellung>() }
    fn state(&self) -> tree::State { tree::State::new(Fuellung { gezeigt: self.anteil, zuletzt: None }) }
    fn size(&self) -> Size<Length> { Size::new(self.breite, Length::Fixed(6.0)) }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, g: &layout::Limits) -> layout::Node { layout::atomic(g, self.breite, Length::Fixed(6.0)) }
    fn update(&mut self, t: &mut Tree, e: &Event, _: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, s: &mut Shell<'_, Message>, _: &Rectangle) {
        let Event::Window(window::Event::RedrawRequested(jetzt)) = e else { return };
        let u = t.state.downcast_mut::<Fuellung>();
        // Ein neuer Abschnitt beginnt wieder links
        if self.anteil < u.gezeigt || self.faktor <= 0.0 { u.gezeigt = self.anteil }
        if self.anteil - u.gezeigt < 0.001 { u.gezeigt = self.anteil; u.zuletzt = None; return }
        let dt = u.zuletzt.map_or(1.0 / 120.0, |d| jetzt.saturating_duration_since(d).as_secs_f32()).min(0.05);
        u.gezeigt += (self.anteil - u.gezeigt) * anteil(dt, 0.09 * self.faktor);
        u.zuletzt = Some(*jetzt);
        s.request_redraw();
    }
    fn draw(&self, t: &Tree, r: &mut Renderer, _: &Theme, _: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let b = l.bounds();
        let rund = Border { radius: 3.0.into(), ..Default::default() };
        r.fill_quad(Quad { bounds: b, border: rund, ..Default::default() }, self.grund);
        let w = b.width * t.state.downcast_ref::<Fuellung>().gezeigt;
        if w > 0.5 { r.fill_quad(Quad { bounds: Rectangle { width: w.max(6.0).min(b.width), ..b }, border: rund, ..Default::default() }, self.farbe) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Gleich weit in gleicher Zeit, egal ob 60 oder 165 Bilder je Sekunde
    #[test]
    fn unabhaengig_von_der_bildrate() {
        let nach = |hz: f32| { let mut rest = 100.0; for _ in 0..(hz * 0.2) as usize { rest -= rest * anteil(1.0 / hz, TRAEGE) } rest };
        assert!((nach(60.0) - nach(165.0)).abs() < 0.5, "{} {}", nach(60.0), nach(165.0));
        assert_eq!(anteil(0.001, 0.0), 1.0);
    }
}
