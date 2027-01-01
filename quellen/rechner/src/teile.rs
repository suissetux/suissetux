// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bausteine der Oberfläche: Text, der sich dem Platz anpasst, Flächen, die hereingleiten, Beschriftungen mit hoch- und tiefgestellten Zeichen
use crate::stil::{self, FORMEL};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer, text::{self as satz, Paragraph as _, Renderer as _}, widget::{Operation, Tree, tree}};
use iced::{Color, Element, Event, Font, Length, Padding, Pixels, Point, Rectangle, Size, Theme, Vector, widget::{Row, container, text}};
type R = iced::Renderer; type Absatz = <R as satz::Renderer>::Paragraph;

fn setzen(s: &str, px: f32, font: Font) -> Absatz { Absatz::with_text(satz::Text { content: s, bounds: Size::new(f32::INFINITY, f32::INFINITY), size: Pixels(px), line_height: satz::LineHeight::Relative(1.2), font, align_x: satz::Alignment::Left, align_y: iced::alignment::Vertical::Top, shaping: satz::Shaping::Advanced, wrapping: satz::Wrapping::None }) }
/// Breite eines Texts in Punkten
pub fn breite(s: &str, px: f32, font: Font) -> f32 { setzen(s, px, font).min_width() }

/// Eine Zeile, die sich dem Platz anpasst: Sie wird kleiner, teilt sich (bei Gruppen von Bits) in zwei Zeilen, bricht um oder zeigt mit … nur das Ende
pub struct Passend { s: String, gross: f32, klein: f32, font: Font, farbe: Color, anker: f32, teilen: bool, umbruch: bool }
pub fn passend(s: impl Into<String>, gross: f32, klein: f32, font: Font, farbe: Color) -> Passend { Passend { s: s.into(), gross, klein, font, farbe, anker: 0.0, teilen: false, umbruch: false } }
impl Passend { pub fn rechts(self) -> Self { Self { anker: 1.0, ..self } } pub fn mitte(self) -> Self { Self { anker: 0.5, ..self } } pub fn umbruch(self) -> Self { Self { umbruch: true, ..self } } pub fn teilen(self) -> Self { Self { teilen: true, ..self } } }
#[derive(Default)]
struct Satz { p: Vec<Absatz>, gekuerzt: bool, fuer: Option<(String, [u32; 3], Font)> }
/// Meldet der Prüfung, ob der Anfang wegfallen musste und wie breit der Text wirklich ist
pub struct Lesbar { pub gekuerzt: bool, pub breite: f32 }
impl Passend {
    /// Zeilen und ob etwas wegfallen musste
    fn zeilen(&self, platz: f32) -> (Vec<Absatz>, bool) {
        let p = setzen(&self.s, self.gross, self.font); let w = p.min_width(); if w <= platz { return (vec![p], false) } let px = self.gross * platz / w * 0.995; if px >= self.klein { return (vec![setzen(&self.s, px, self.font)], false) }
        if self.teilen && let Some(m) = self.s.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).min_by_key(|i| (i * 2).abs_diff(self.s.len())) { let teile = [&self.s[..m], &self.s[m + 1..]]; let w = teile.iter().map(|t| breite(t, self.gross, self.font)).fold(1.0, f32::max); let px = (self.gross * platz / w * 0.995).min(self.gross).min(self.klein * 1.25); return (teile.iter().map(|t| setzen(t, px, self.font)).collect(), false) }
        if self.umbruch {
            // Am liebsten bei einem Abstand, sonst mitten in der Zahl
            let mut v: Vec<String> = vec![]; let mut z = String::new(); for c in self.s.chars() { z.push(c); if breite(z.trim_end(), self.klein, self.font) > platz && z.chars().count() > 1 { let s = z.trim_end().rfind(' ').filter(|i| *i > 0).map_or(z.len() - c.len_utf8(), |i| i + 1); let rest = z.split_off(s); v.push(z.trim_end().to_owned()); z = rest } } v.push(z);
            let zu_viel = v.len().saturating_sub(4); v.drain(..zu_viel); if zu_viel > 0 { v[0].insert(0, '…') } return (v.iter().map(|z| setzen(z, self.klein, self.font)).collect(), zu_viel > 0)
        }
        // Das Ende ist wichtiger als der Anfang
        let c: Vec<char> = self.s.chars().collect(); let mut n = (c.len() as f32 * platz / w * self.gross / self.klein) as usize + 1; loop { n = n.min(c.len()); let t: String = std::iter::once('…').chain(c[c.len() - n..].iter().copied()).collect(); let p = setzen(&t, self.klein, self.font); if p.min_width() <= platz || n <= 1 { return (vec![p], true) } n -= 1 }
    }
}
impl<M> Widget<M, Theme, R> for Passend {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Satz>() }
    fn state(&self) -> tree::State { tree::State::new(Satz::default()) }
    fn size(&self) -> Size<Length> { Size::new(Length::Fill, Length::Shrink) }
    fn layout(&mut self, t: &mut Tree, _: &R, l: &layout::Limits) -> layout::Node {
        let b = l.max().width; let z = t.state.downcast_mut::<Satz>(); let fuer = (self.s.clone(), [b, self.gross, self.klein].map(f32::to_bits), self.font); if z.fuer.as_ref() != Some(&fuer) { (z.p, z.gekuerzt) = self.zeilen(b); z.fuer = Some(fuer) } layout::Node::new(Size::new(b, z.p.iter().map(|p| p.min_height()).sum()))
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, _: &R, o: &mut dyn Operation) { let z = t.state.downcast_ref::<Satz>(); o.custom(None, l.bounds(), &mut Lesbar { gekuerzt: z.gekuerzt, breite: z.p.iter().map(|p| p.min_width()).fold(0.0, f32::max) }); o.text(None, l.bounds(), &self.s) }
    fn draw(&self, t: &Tree, r: &mut R, _: &Theme, _: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, v: &Rectangle) { let b = l.bounds(); let mut y = b.y; for p in &t.state.downcast_ref::<Satz>().p { r.fill_paragraph(p, Point::new(b.x + (b.width - p.min_width()) * self.anker, y), self.farbe, *v); y += p.min_height() } }
}
impl<'a, M: 'a> From<Passend> for Element<'a, M> { fn from(p: Passend) -> Self { Element::new(p) } }

/// Verschiebt den Inhalt um `weg`, ohne ihn neu zu ordnen; was hinausragt, ist nicht zu sehen
pub struct Gleiten<'a, M> { inhalt: Element<'a, M>, weg: Vector }
pub fn gleiten<'a, M: 'a>(inhalt: impl Into<Element<'a, M>>, weg: Vector) -> Element<'a, M> { Element::new(Gleiten { inhalt: inhalt.into(), weg }) }
impl<M> Widget<M, Theme, R> for Gleiten<'_, M> {
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.inhalt)] }
    fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.inhalt)) }
    fn size(&self) -> Size<Length> { self.inhalt.as_widget().size() }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { let k = self.inhalt.as_widget_mut().layout(&mut t.children[0], r, l); layout::Node::with_children(k.size(), vec![k.translate(self.weg)]) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { self.inhalt.as_widget_mut().operate(&mut t.children[0], l.children().next().unwrap(), r, o) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) { self.inhalt.as_widget_mut().update(&mut t.children[0], e, l.children().next().unwrap(), c, r, cb, s, v) }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { let k = l.children().next().unwrap(); if self.weg == Vector::ZERO { return self.inhalt.as_widget().draw(&t.children[0], r, th, st, k, c, v) } if let Some(b) = v.intersection(&k.bounds()) { r.with_layer(b, |r| self.inhalt.as_widget().draw(&t.children[0], r, th, st, k, c, v)) } }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.inhalt.as_widget().mouse_interaction(&t.children[0], l.children().next().unwrap(), c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> { self.inhalt.as_widget_mut().overlay(&mut t.children[0], l.children().next().unwrap(), r, v, tr) }
}

/// Teil einer Beschriftung: normal, hochgestellt, tiefgestellt, Formelzeichen
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Z { N(&'static str), H(&'static str), T(&'static str), F(&'static str) }
pub fn marke<'a, M: 'a>(v: &[Z], px: f32, font: Font, c: Color) -> Element<'a, M> {
    let w = |s: &'static str, px: f32, font: Font| text(s).size(px).font(font).color(c).line_height(1.0).wrapping(text::Wrapping::None); let k = px * 0.68;
    if let [Z::N(s)] = v { return text(*s).size(px).font(font).color(c).wrapping(text::Wrapping::None).into() }
    Row::with_children(v.iter().map(|z| match z { Z::N(s) => w(s, px, font).into(), Z::F(s) => w(s, px * 1.06, Font { weight: iced::font::Weight::Normal, ..FORMEL }).into(), Z::H(s) => container(w(s, k, font)).padding(Padding { bottom: px * 0.62, ..Padding::ZERO }).into(), Z::T(s) => container(w(s, k, font)).padding(Padding { top: px * 0.6, ..Padding::ZERO }).into() })).align_y(iced::Alignment::Center).into()
}
/// Trennlinie
pub fn strich<'a, M: 'a>(c: Color, senkrecht: bool) -> Element<'a, M> { let (b, h) = if senkrecht { (Length::Fixed(1.0), Length::Fill) } else { (Length::Fill, Length::Fixed(1.0)) }; container(iced::widget::space().width(b).height(h)).width(b).height(h).style(move |_| stil::voll(c, 0.0)).into() }
