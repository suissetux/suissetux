// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Fläche, auf der eine Seite liegt: einpassen, vergrössern (Strg und Mausrad), mit dem Rad gleiten, mit der Maus schieben (ScrollZoomImageViewer aus NAPS2).
//! Rollen und Schieben zeichnet nur neu, die Oberfläche wird dafür nicht aufgebaut.
use crate::{rollen::{massstab, schritt, RASTE}, stil::Farben}; use iced::advanced::{Clipboard, Layout, Shell, Widget, image, layout, mouse, renderer, widget::{Tree, tree}}; use iced::{Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Theme, Vector, keyboard, mouse::ScrollDelta, time::Instant, widget::image::{FilterMethod, Handle}, window}; type R = iced::Renderer;
pub const RAND: f32 = 14.0; pub const STUFE: f32 = 1.2;
/// Grösstmögliches Rechteck im Seitenverhältnis von `m`, mittig in `b`
pub fn einpassen(m: Size, b: Rectangle, rand: f32) -> Rectangle { let k = passend(m, b.size(), rand); mitte(Size::new(m.width * k, m.height * k), b) }
pub fn passend(m: Size, b: Size, rand: f32) -> f32 { ((b.width - 2. * rand) / m.width.max(1.)).min((b.height - 2. * rand) / m.height.max(1.)).max(0.001) }
fn mitte(g: Size, b: Rectangle) -> Rectangle { Rectangle::new(Point::new(b.x + (b.width - g.width) / 2., b.y + (b.height - g.height) / 2.), g) }
/// `masse`: Bildpunkte der ganzen Seite, `zoom`: Bildpunkte auf dem Schirm je Bildpunkt der Seite, `None` = eingepasst
pub struct Flaeche<'a, M> { pub bild: Option<Handle>, pub masse: Size, pub zoom: Option<f32>, pub f: Farben, pub tempo: f32, pub faktor: f32, pub melden: Box<dyn Fn(Option<f32>, Size) -> M + 'a> }
#[derive(Default)] struct Lage { ort: Vector, rest: Vector, zuletzt: Option<Instant>, zieht: Option<(Point, Vector)>, tasten: keyboard::Modifiers, zoom: Option<f32>, masse: Size, klick: Option<mouse::Click>, gross: Size }
impl<M> Flaeche<'_, M> {
    fn je(&self) -> f32 { (massstab() * self.faktor).max(0.1) } fn k(&self, b: Size) -> f32 { self.zoom.map_or_else(|| passend(self.masse, b, RAND), |z| z / self.je()) }
    fn grenze(&self, b: Size, k: f32) -> Vector { let g = |m: f32, b: f32| ((m * k + 2. * RAND - b) / 2.).max(0.); Vector::new(g(self.masse.width, b.width), g(self.masse.height, b.height)) }
    fn ort(&self, l: &mut Lage, b: Size) { let g = self.grenze(b, self.k(b)); l.ort = Vector::new(l.ort.x.clamp(-g.x, g.x), l.ort.y.clamp(-g.y, g.y)) }
}
impl<M> Widget<M, Theme, R> for Flaeche<'_, M> {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Lage>() } fn state(&self) -> tree::State { tree::State::new(Lage { zoom: self.zoom, masse: self.masse, ..Default::default() }) } fn size(&self) -> Size<Length> { Size::new(Length::Fill, Length::Fill) }
    fn layout(&mut self, _: &mut Tree, _: &R, l: &layout::Limits) -> layout::Node { layout::Node::new(l.max()) }
    fn diff(&self, t: &mut Tree) { let l = t.state.downcast_mut::<Lage>(); if l.masse != self.masse { *l = Lage { tasten: l.tasten, zoom: self.zoom, masse: self.masse, gross: l.gross, ..Default::default() } } }
    fn update(&mut self, t: &mut Tree, e: &Event, layout: Layout<'_>, c: mouse::Cursor, _: &R, _: &mut dyn Clipboard, s: &mut Shell<'_, M>, _: &Rectangle) {
        let l = t.state.downcast_mut::<Lage>(); let b = layout.bounds(); if l.gross != b.size() { l.gross = b.size(); s.publish((self.melden)(self.zoom, b.size())) }
        // Zoom von aussen (Knopf, Taste): Die Mitte bleibt stehen
        if l.zoom != self.zoom { let alt = l.zoom.map_or_else(|| passend(self.masse, b.size(), RAND), |z| z / self.je()); let q = self.k(b.size()) / alt; l.ort = l.ort * q; l.rest = Vector::ZERO; l.zoom = self.zoom; self.ort(l, b.size()); s.request_redraw() }
        match e {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => l.tasten = *m,
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if c.is_over(b) => {
                let (x, y, fein) = match delta { ScrollDelta::Lines { x, y } => (x * RASTE, y * RASTE, false), ScrollDelta::Pixels { x, y } => (x / self.je(), y / self.je(), true) };
                if l.tasten.command() { let alt = self.k(b.size()); let neu = (alt * STUFE.powf(y / RASTE * if fein { 3. } else { 1. })).clamp(passend(self.masse, b.size(), RAND).min(1. / self.je()) * 0.5, 16. / self.je()); if let Some(p) = c.position_from(b.center()) { let q = neu / alt; let v = Vector::new(p.x, p.y); l.ort = v - (v - l.ort) * q } let z = neu * self.je(); (l.zoom, self.zoom) = (Some(z), Some(z)); self.ort(l, b.size()); s.publish((self.melden)(Some(z), b.size())) }
                else { let v = if l.tasten.shift() && x == 0. { Vector::new(y, 0.) } else { Vector::new(x, y) }; if fein { l.rest = Vector::ZERO; l.ort = l.ort + v; self.ort(l, b.size()) } else { l.rest = l.rest + v; if l.zuletzt.is_none() { l.zuletzt = Some(Instant::now()) } } } s.request_redraw(); s.capture_event()
            }
            Event::Window(window::Event::RedrawRequested(jetzt)) if l.rest != Vector::ZERO => { let dt = l.zuletzt.map_or(0., |z| jetzt.saturating_duration_since(z).as_secs_f32()).clamp(0.002, 0.05); let w = Vector::new(schritt(l.rest.x, dt, self.tempo), schritt(l.rest.y, dt, self.tempo)); l.rest = l.rest - w; l.ort = l.ort + w; let vor = l.ort; self.ort(l, b.size()); if (vor.x != l.ort.x || w.x == 0.) && (vor.y != l.ort.y || w.y == 0.) { l.rest = Vector::ZERO } l.zuletzt = (l.rest != Vector::ZERO).then_some(*jetzt); s.request_redraw() }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if c.is_over(b) => { let p = c.position().unwrap_or_default(); let k = mouse::Click::new(p, mouse::Button::Left, l.klick); l.klick = Some(k); if k.kind() == mouse::click::Kind::Double { let z = if self.zoom.is_none() { Some(1.) } else { None }; s.publish((self.melden)(z, b.size())) } else { l.zieht = Some((p, l.ort)); l.rest = Vector::ZERO } s.capture_event() }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => if let (Some((a, o)), Some(p)) = (l.zieht, c.position()) { l.ort = o + (p - a); self.ort(l, b.size()); s.request_redraw() },
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => if l.zieht.take().is_some() { s.request_redraw() }, _ => {}
        }
    }
    fn draw(&self, t: &Tree, r: &mut R, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) { use iced::advanced::Renderer as _; let l = t.state.downcast_ref::<Lage>(); let b = layout.bounds(); let k = self.k(b.size()); let g = self.grenze(b.size(), k); let o = Vector::new(l.ort.x.clamp(-g.x, g.x), l.ort.y.clamp(-g.y, g.y)); let q = mitte(Size::new(self.masse.width * k, self.masse.height * k), b) + o; r.with_layer(b, |r| zeichnen(r, self.bild.as_ref(), q, b, self.f)) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, _: &Rectangle, _: &R) -> mouse::Interaction { let z = t.state.downcast_ref::<Lage>(); if z.zieht.is_some() { mouse::Interaction::Grabbing } else if c.is_over(l.bounds()) { let g = self.grenze(l.bounds().size(), self.k(l.bounds().size())); if g != Vector::ZERO { mouse::Interaction::Grab } else { mouse::Interaction::None } } else { mouse::Interaction::None } }
}
/// Seite mit feinem Schatten und Rand; solange das Bild fehlt, ein leeres Blatt
fn zeichnen(r: &mut R, bild: Option<&Handle>, q: Rectangle, b: Rectangle, f: Farben) { use iced::advanced::{Renderer as _, image::Renderer as _}; r.fill_quad(renderer::Quad { bounds: q, border: Border { color: f.linie, width: 1., radius: 1.0.into() }, shadow: Shadow { color: Color { a: if f.dunkel { 0.5 } else { 0.18 } * f.da, ..crate::stil::rgb(0x0a1222) }, offset: Vector::new(0., 2.), blur_radius: 10. }, snap: true }, Color { a: f.da, ..Color::WHITE }); if let Some(h) = bild { r.draw_image(image::Image { handle: h.clone(), filter_method: FilterMethod::Linear, rotation: 0.0.into(), border_radius: 0.0.into(), opacity: f.da, snap: true }, q, b) } }
impl<'a, M: 'a> From<Flaeche<'a, M>> for Element<'a, M> { fn from(x: Flaeche<'a, M>) -> Self { Element::new(x) } }
/// Festes Bild mit Rand und Schatten, eingepasst (für die Bearbeitung und die Miniaturen)
pub struct Blattbild { pub bild: Option<Handle>, pub masse: Size, pub f: Farben, pub rand: f32 }
impl<M> Widget<M, Theme, R> for Blattbild { fn size(&self) -> Size<Length> { Size::new(Length::Fill, Length::Fill) } fn layout(&mut self, _: &mut Tree, _: &R, l: &layout::Limits) -> layout::Node { layout::Node::new(l.max()) } fn draw(&self, _: &Tree, r: &mut R, _: &Theme, _: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, v: &Rectangle) { if l.bounds().intersects(v) { zeichnen(r, self.bild.as_ref(), einpassen(self.masse, l.bounds(), self.rand), l.bounds(), self.f) } } }
impl<'a, M: 'a> From<Blattbild> for Element<'a, M> { fn from(x: Blattbild) -> Self { Element::new(x) } }
