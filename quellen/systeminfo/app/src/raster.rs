// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Raster aus gleich breiten Karten: so viele Spalten, wie Platz haben; alle Karten einer Reihe sind gleich hoch.
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree}};
use crate::stil::{klein, knapp};
use iced::{Element, Event, Length, Point, Rectangle, Size, Theme, Vector};
type R = iced::Renderer;
pub struct Raster<'a, M> { kinder: Vec<Element<'a, M>>, min: f32, luecke: (f32, f32), /// Wenige Karten auf die ganze Breite strecken
    strecken: bool, /// Feste Zahl Spalten statt Mindestbreite
    spalten: Option<usize>, /// Verschieden breite Spalten, wenn alle nebeneinander passen
    anteile: Vec<f32>, /// Kleinste Höhe einer Karte
    hoehe: f32 }
/// `min`: kleinste Breite einer Karte; `luecke`: Abstand nebeneinander und untereinander. Alles im Mass des Entwurfs.
pub fn raster<'a, M>(kinder: Vec<Element<'a, M>>, min: f32, luecke: (f32, f32)) -> Raster<'a, M> { Raster { kinder, min: knapp(min), luecke: (klein(luecke.0), klein(luecke.1)), strecken: true, spalten: None, anteile: vec![], hoehe: 0.0 } }
impl<M> Raster<'_, M> {
    /// Leere Plätze bleiben frei
    pub fn lose(mut self) -> Self { self.strecken = false; self }
    pub fn anteile(mut self, a: &[f32]) -> Self { self.anteile = a.into(); self }
    pub fn hoehe(mut self, h: f32) -> Self { self.hoehe = klein(h); self }
    pub fn spalten(mut self, n: usize) -> Self { self.spalten = Some(n.max(1)); self }
}
pub fn anzahl(breite: f32, min: f32, luecke: f32, kinder: usize, strecken: bool) -> usize { let n = ((breite + luecke) / (min + luecke)).floor().max(1.0) as usize; if strecken { n.min(kinder.max(1)) } else { n } }
impl<M> Widget<M, Theme, R> for Raster<'_, M> {
    fn children(&self) -> Vec<Tree> { self.kinder.iter().map(Tree::new).collect() }
    fn diff(&self, t: &mut Tree) { t.diff_children(&self.kinder) }
    fn size(&self) -> Size<Length> { Size::new(Length::Fill, Length::Shrink) }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node {
        let breite = l.max().width; let (lx, ly) = self.luecke; let n = self.spalten.unwrap_or_else(|| anzahl(breite, self.min, lx, self.kinder.len(), self.strecken)); let b = ((breite - lx * (n - 1) as f32) / n as f32).max(1.0); let gewichte: Vec<f32> = if self.anteile.len() == n && n > 1 { let s: f32 = self.anteile.iter().sum(); self.anteile.iter().map(|a| a / s * n as f32).collect() } else { vec![1.0; n] }; let breiten: Vec<f32> = gewichte.iter().map(|g| b * g).collect(); let mut y = 0.0; let mut knoten = Vec::with_capacity(self.kinder.len());
        for (reihe, baeume) in self.kinder.chunks_mut(n).zip(t.children.chunks_mut(n)) {
            let mut v: Vec<layout::Node> = reihe.iter_mut().zip(baeume.iter_mut()).zip(&breiten).map(|((k, t), b)| k.as_widget_mut().layout(t, r, &layout::Limits::with_compression(Size::new(*b, 0.0), Size::new(*b, f32::INFINITY), Size::new(false, true)))).collect(); let h = v.iter().map(|k| k.size().height).fold(self.hoehe, f32::max);
            for (((k, t), x), b) in reihe.iter_mut().zip(baeume.iter_mut()).zip(v.iter_mut()).zip(&breiten) { if (x.size().height - h).abs() > 0.1 { let g = Size::new(*b, h); *x = k.as_widget_mut().layout(t, r, &layout::Limits::new(g, g)) } }
            let mut x = 0.0; for (k, b) in v.into_iter().zip(&breiten) { knoten.push(k.move_to(Point::new(x, y))); x += b + lx } y += h + ly;
        }
        layout::Node::with_children(Size::new(breite, (y - ly).max(0.0)), knoten)
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { o.container(None, l.bounds()); o.traverse(&mut |o| for ((k, t), l) in self.kinder.iter_mut().zip(&mut t.children).zip(l.children()) { k.as_widget_mut().operate(t, l, r, o) }) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) { for ((k, t), l) in self.kinder.iter_mut().zip(&mut t.children).zip(l.children()) { k.as_widget_mut().update(t, e, l, c, r, cb, s, v) } }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { for ((k, t), l) in self.kinder.iter().zip(&t.children).zip(l.children()) { if l.bounds().intersects(v) { k.as_widget().draw(t, r, th, st, l, c, v) } } }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.kinder.iter().zip(&t.children).zip(l.children()).map(|((k, t), l)| k.as_widget().mouse_interaction(t, l, c, v, r)).max().unwrap_or_default() }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> { overlay::from_children(&mut self.kinder, t, l, r, v, tr) }
}
impl<'a, M: 'a> From<Raster<'a, M>> for Element<'a, M> { fn from(r: Raster<'a, M>) -> Self { Element::new(r) } }
#[cfg(test)]
mod tests { use super::*; #[test] fn spalten() { assert_eq!([(1076.0, 3), (860.0, 3), (620.0, 3), (300.0, 3), (100.0, 0)].map(|(b, n)| anzahl(b, 290.0, 14.0, n, true)), [3, 2, 2, 1, 1]); assert_eq!((anzahl(1076.0, 310.0, 12.0, 1, false), anzahl(1076.0, 310.0, 12.0, 1, true)), (3, 1)) } }
