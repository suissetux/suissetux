// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Esc bei offener Auswahlliste schliesst nur die Liste. iced kennt das nicht: Die Taste ginge ans Formular, und alles Getippte wäre weg.

use crate::app::Message;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// Um jede Auswahlliste
pub fn liste<'a>(inhalt: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Liste(inhalt.into()))
}

struct Liste<'a>(Element<'a, Message>);

impl Widget<Message, Theme, Renderer> for Liste<'_> {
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
    fn update(&mut self, tree: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &Renderer, cb: &mut dyn Clipboard, sh: &mut Shell<'_, Message>, v: &Rectangle) {
        let esc = matches!(e, Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::Escape), .. }));
        if esc && self.0.as_widget_mut().overlay(tree, l, r, v, Vector::ZERO).is_some() {
            // Ein Klick neben die Liste schliesst sie; die Meldung kommt vor der Taste beim Programm an
            sh.publish(Message::ListeZu);
            let klick = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
            self.0.as_widget_mut().update(tree, &klick, l, mouse::Cursor::Unavailable, r, cb, sh, v);
            sh.capture_event();
            sh.request_redraw();
            return;
        }
        self.0.as_widget_mut().update(tree, e, l, c, r, cb, sh, v);
    }
    fn mouse_interaction(&self, tree: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(tree, l, c, v, r)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, l: Layout<'b>, r: &Renderer, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(tree, l, r, v, tr)
    }
}
