// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Mauszeiger der Übersicht an der Uhr: Wo es nichts zu bedienen gibt, meldet iced „Idle“ (etwa aus `opaque`). `iced_layershell` macht daraus die Form
//! „bitte warten“, und der Ring drehte sich grundlos über der ganzen Karte. [`ruhig`] gibt alles unverändert weiter, nur diese Meldung nicht: Dann bleibt der Pfeil.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

pub fn form(i: mouse::Interaction) -> mouse::Interaction {
    if i == mouse::Interaction::Idle { mouse::Interaction::None } else { i }
}

pub fn ruhig<'a, M: 'a>(inhalt: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(Ruhig(inhalt.into()))
}

struct Ruhig<'a, M>(Element<'a, M>);

impl<M> Widget<M, Theme, Renderer> for Ruhig<'_, M> {
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.0.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        self.0.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.0.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.0.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.0.as_widget().diff(tree);
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(tree, r, limits)
    }
    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        self.0.as_widget().draw(tree, r, theme, st, l, c, v);
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.0.as_widget_mut().operate(tree, l, r, op);
    }
    fn update(&mut self, tree: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &Renderer, cb: &mut dyn Clipboard, sh: &mut Shell<'_, M>, v: &Rectangle) {
        self.0.as_widget_mut().update(tree, e, l, c, r, cb, sh, v);
    }
    fn mouse_interaction(&self, tree: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> mouse::Interaction {
        form(self.0.as_widget().mouse_interaction(tree, l, c, v, r))
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, l: Layout<'b>, r: &Renderer, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(tree, l, r, v, tr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::{Space, container, mouse_area, opaque};
    use iced::{Font, Pixels, Point};

    fn zeiger(e: Element<'_, ()>, x: f32) -> mouse::Interaction {
        let r = Renderer::Secondary(iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(14.0)));
        let mut e = e;
        let mut t = Tree::new(&e);
        let n = e.as_widget_mut().layout(&mut t, &r, &layout::Limits::new(Size::ZERO, Size::new(100.0, 100.0)));
        let l = Layout::new(&n);
        e.as_widget().mouse_interaction(&t, l, mouse::Cursor::Available(Point::new(x, 5.0)), &l.bounds(), &r)
    }

    /// Die Karte der Übersicht: links ein Tag zum Anklicken, rechts nichts
    fn karte<'a>() -> Element<'a, ()> {
        let tag = mouse_area(Space::new().width(20).height(20)).on_press(()).interaction(mouse::Interaction::Pointer);
        opaque(container(tag).width(100).height(100))
    }

    #[test]
    fn kein_warten_ohne_grund() {
        assert_eq!(zeiger(karte(), 60.0), mouse::Interaction::Idle);
        assert_eq!(zeiger(ruhig(karte()), 60.0), mouse::Interaction::None);
        assert_eq!(zeiger(ruhig(karte()), 5.0), mouse::Interaction::Pointer);
        assert_eq!(form(mouse::Interaction::Wait), mouse::Interaction::Wait);
    }
}
