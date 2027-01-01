// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Aktualisieren“ in den eigenen Apps: F5, dazu ein kleines Menü bei einem Rechtsklick auf eine freie Stelle.
//! Wer selbst auf die rechte Maustaste oder auf F5 hört, geht vor; über offenen Dialogen erscheint das Menü nicht.
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree, tree}};
use iced::{Alignment::Center, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Theme, Vector, keyboard::{self, Key, key::Named}, touch, widget::{canvas, container, row, space, text}};
type R = iced::Renderer; type El<'a, M> = Element<'a, M, Theme, R>;

/// Farben der App im gewählten Design
#[derive(Clone, Copy)]
pub struct Farben { pub karte: Color, pub linie: Color, pub text: Color, pub matt: Color, pub sanft: Color }
/// Runder Pfeil, gleiche Form wie auf dem Desktop
struct Pfeil(Color, f32);
impl<M> canvas::Program<M> for Pfeil {
    type State = ();
    fn draw(&self, _: &(), r: &R, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size()); f.scale(b.width / 24.0);
        let p = canvas::Path::new(|p| { let ende = (-5.8f32).atan2(5.5) + std::f32::consts::TAU; p.arc(canvas::path::Arc { center: Point::new(12.0, 12.0), radius: 8.0, start_angle: iced::Radians(0.0), end_angle: iced::Radians(ende) }); p.line_to(Point::new(20.0, 9.0)); p.move_to(Point::new(20.0, 4.0)); p.line_to(Point::new(20.0, 9.0)); p.line_to(Point::new(15.0, 9.0)) });
        f.stroke(&p, canvas::Stroke::default().with_color(self.0).with_width(self.1).with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round)); vec![f.into_geometry()]
    }
}
struct Rahmen<'a, M> { teile: [El<'a, M>; 2], f: Farben, m: M }
#[derive(Default)]
struct Lage { ort: Option<Point>, drueber: bool, gedrueckt: bool }
/// Legt „Aktualisieren“ um den ganzen Inhalt eines Fensters. `wort` ist der übersetzte Eintrag, `gross` die Schriftgrösse der App.
pub fn auffrischen<'a, M: Clone + 'a>(inhalt: impl Into<El<'a, M>>, wort: &'a str, f: Farben, gross: f32, m: M) -> El<'a, M> {
    let g = gross * 1.28;
    let zeile = container(row![canvas(Pfeil(f.text, 1.8 * g / 24.0)).width(g).height(g), text(wort).size(gross).color(f.text), space().width(gross * 1.6), text("F5").size(gross * 0.9).color(f.matt)].spacing(gross * 0.8).align_y(Center)).padding([gross * 0.55, gross * 0.85]);
    Element::new(Rahmen { teile: [inhalt.into(), zeile.into()], f, m })
}
impl<'a, M: Clone + 'a> Widget<M, Theme, R> for Rahmen<'a, M> {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Lage>() }
    fn state(&self) -> tree::State { tree::State::new(Lage::default()) }
    fn children(&self) -> Vec<Tree> { self.teile.iter().map(Tree::new).collect() }
    fn diff(&self, t: &mut Tree) { t.diff_children(&self.teile) }
    fn size(&self) -> Size<Length> { self.teile[0].as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.teile[0].as_widget().size_hint() }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { self.teile[0].as_widget_mut().layout(&mut t.children[0], r, l) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { self.teile[0].as_widget_mut().operate(&mut t.children[0], l, r, o) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) {
        self.teile[0].as_widget_mut().update(&mut t.children[0], e, l, c, r, cb, s, v); if s.is_event_captured() { return } let lage = t.state.downcast_mut::<Lage>();
        match e {
            Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::F5), modifiers, repeat: false, .. }) if modifiers.is_empty() => { lage.ort = None; s.publish(self.m.clone()); s.capture_event() }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => if let Some(p) = c.position_over(l.bounds()) { *lage = Lage { ort: Some(p), ..Default::default() }; s.capture_event(); s.request_redraw() },
            _ => {}
        }
    }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { self.teile[0].as_widget().draw(&t.children[0], r, th, st, l, c, v) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.teile[0].as_widget().mouse_interaction(&t.children[0], l, c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> {
        let lage = t.state.downcast_mut::<Lage>(); let [inhalt, zeile] = &mut self.teile; let [ti, tz] = &mut t.children[..] else { return None };
        if lage.ort.is_some() { return Some(overlay::Element::new(Box::new(Menue { zeile, t: tz, lage, f: self.f, m: &self.m, tr }))) } inhalt.as_widget_mut().overlay(ti, l, r, v, tr)
    }
}
/// Rand um das Menü für den Schatten; ohne ihn schneidet iced ihn ab, und die Ecken werden grau
const RAND: f32 = 28.0;
fn karte(l: Layout<'_>) -> Rectangle { l.bounds().shrink(RAND) }
struct Menue<'a, 'b, M> { zeile: &'b mut El<'a, M>, t: &'b mut Tree, lage: &'b mut Lage, f: Farben, m: &'b M, tr: Vector }
impl<M: Clone> overlay::Overlay<M, Theme, R> for Menue<'_, '_, M> {
    fn layout(&mut self, r: &R, b: Size) -> layout::Node {
        let n = self.zeile.as_widget_mut().layout(self.t, r, &layout::Limits::new(Size::ZERO, b)); let g = n.size(); let g = Size::new(g.width + 10.0, g.height + 10.0); let p = self.lage.ort.unwrap_or_default() + self.tr;
        // Am Rand klappt das Menü zur anderen Seite auf
        let x = if p.x + g.width + 6.0 > b.width { p.x - g.width } else { p.x }.clamp(0.0, (b.width - g.width).max(0.0)); let y = if p.y + g.height + 6.0 > b.height { p.y - g.height } else { p.y }.clamp(0.0, (b.height - g.height).max(0.0));
        layout::Node::with_children(Size::new(g.width + 2.0 * RAND, g.height + 2.0 * RAND), vec![n.move_to(Point::new(RAND + 5.0, RAND + 5.0))]).move_to(Point::new(x - RAND, y - RAND))
    }
    fn update(&mut self, e: &Event, l: Layout<'_>, c: mouse::Cursor, _: &R, _: &mut dyn Clipboard, s: &mut Shell<'_, M>) {
        let drueber = c.is_over(karte(l));
        match e {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => if drueber != self.lage.drueber { self.lage.drueber = drueber; s.request_redraw() },
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }) => { if drueber { self.lage.gedrueckt = true } else { self.lage.ort = None } s.capture_event(); s.request_redraw() }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. }) if self.lage.gedrueckt => { self.lage.gedrueckt = false; if drueber { self.lage.ort = None; s.publish(self.m.clone()) } s.capture_event(); s.request_redraw() }
            // Nochmals rechts geklickt: an die neue Stelle
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => { self.lage.ort = c.position().map(|p| p - self.tr); s.capture_event(); s.request_redraw() }
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. }) => { self.lage.ort = None; s.request_redraw() }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => { self.lage.ort = None; if matches!(key, Key::Named(Named::Enter | Named::F5)) { s.publish(self.m.clone()) } s.capture_event(); s.request_redraw() }
            Event::Window(iced::window::Event::Unfocused) => { self.lage.ort = None; s.request_redraw() }
            _ => {}
        }
    }
    fn draw(&self, r: &mut R, th: &Theme, _: &renderer::Style, l: Layout<'_>, c: mouse::Cursor) {
        use iced::advanced::Renderer as _; let b = karte(l); let f = self.f; let v = Rectangle::with_size(Size::INFINITE);
        r.fill_quad(renderer::Quad { bounds: b, border: Border { color: f.linie, width: 1.0, radius: 12.0.into() }, shadow: Shadow { color: Color { a: 0.28, ..Color::BLACK }, offset: Vector::new(0.0, 6.0), blur_radius: 20.0 }, snap: true }, f.karte);
        let Some(z) = l.children().next() else { return }; if self.lage.drueber || self.lage.gedrueckt { r.fill_quad(renderer::Quad { bounds: z.bounds(), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }, f.sanft) }
        self.zeile.as_widget().draw(self.t, r, th, &renderer::Style { text_color: f.text }, z, c, &v)
    }
    fn mouse_interaction(&self, l: Layout<'_>, c: mouse::Cursor, _: &R) -> mouse::Interaction { if c.is_over(karte(l)) { mouse::Interaction::Pointer } else { mouse::Interaction::Idle } }
    fn index(&self) -> f32 { 9.0 }
}
#[cfg(test)]
mod tests {
    use super::*; use iced_test::simulator;
    fn maus(b: mouse::Button) -> [Event; 2] { [Event::Mouse(mouse::Event::ButtonPressed(b)), Event::Mouse(mouse::Event::ButtonReleased(b))] }
    #[derive(Clone, Debug, PartialEq)] enum M { Neu, Eigen }
    fn blatt() -> El<'static, M> { auffrischen(iced::widget::column![iced::widget::mouse_area(text("eigenes Menü")).on_right_press(M::Eigen), container(text("leer")).width(Length::Fill).height(Length::Fill)], "Aktualisieren", Farben { karte: Color::WHITE, linie: Color::BLACK, text: Color::BLACK, matt: Color::BLACK, sanft: Color::WHITE }, 14.0, M::Neu) }
    #[test] fn mit_der_taste() { let mut s = simulator(blatt()); s.tap_key(Key::Named(Named::F5)); s.tap_key(Key::Named(Named::F6)); assert_eq!(s.into_messages().collect::<Vec<_>>(), [M::Neu]); }
    #[test] fn mit_der_maus() {
        let mut s = simulator(blatt()); assert!(s.find("Aktualisieren").is_err()); s.point_at(Point::new(300.0, 300.0)); s.simulate(maus(mouse::Button::Right)); s.simulate(maus(mouse::Button::Left)); s.simulate(maus(mouse::Button::Left)); s.point_at(Point::new(700.0, 700.0)); s.simulate(maus(mouse::Button::Right)); s.point_at(Point::new(100.0, 300.0)); s.simulate(maus(mouse::Button::Left)); s.point_at(Point::new(710.0, 710.0)); s.simulate(maus(mouse::Button::Left)); assert_eq!(s.into_messages().collect::<Vec<_>>(), [M::Neu], "ein Klick in das Menü zählt, einer daneben schliesst es nur");
    }
    #[test] fn eigene_menues_gehen_vor() { let mut s = simulator(blatt()); s.point_at(Point::new(10.0, 8.0)); s.simulate(maus(mouse::Button::Right)); s.point_at(Point::new(20.0, 18.0)); s.simulate(maus(mouse::Button::Left)); assert_eq!(s.into_messages().collect::<Vec<_>>(), [M::Eigen]); }
}
