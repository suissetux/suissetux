// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hülle um den ganzen Inhalt. Sie merkt, dass das Fenster gezeichnet wird: Ein verdecktes oder minimiertes Fenster zeichnet der Fensterverwalter nicht, und dann ruht auch das Messen.
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree}};
use iced::{Element, Event, Length, Rectangle, Size, Theme, Vector, window};
type R = iced::Renderer;
pub struct Wache<'a, M> { inhalt: Element<'a, M>, melden: Box<dyn Fn() + 'a> }
pub fn wache<'a, M: 'a>(inhalt: impl Into<Element<'a, M>>, melden: impl Fn() + 'a) -> Element<'a, M> { Element::new(Wache { inhalt: inhalt.into(), melden: Box::new(melden) }) }
impl<M> Widget<M, Theme, R> for Wache<'_, M> {
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.inhalt)] }
    fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.inhalt)) }
    fn size(&self) -> Size<Length> { self.inhalt.as_widget().size() }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { self.inhalt.as_widget_mut().layout(&mut t.children[0], r, l) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { self.inhalt.as_widget_mut().operate(&mut t.children[0], l, r, o) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) { if let Event::Window(window::Event::RedrawRequested(_)) = e { (self.melden)() } self.inhalt.as_widget_mut().update(&mut t.children[0], e, l, c, r, cb, s, v) }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { self.inhalt.as_widget().draw(&t.children[0], r, th, st, l, c, v) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.inhalt.as_widget().mouse_interaction(&t.children[0], l, c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> { self.inhalt.as_widget_mut().overlay(&mut t.children[0], l, r, v, tr) }
}
