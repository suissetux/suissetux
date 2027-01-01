// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ein Feld im Kalender: ein Tag oder eine halbe Stunde. Es zeigt, wo die Maus gerade ist, und nimmt
//! den Klick für einen neuen Eintrag an. Einträge darin behalten ihren eigenen Klick.
//!
//! Das Hervorheben läuft ohne Umweg über den Zustand des Programms; so folgt es der Maus sofort.

use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Border, Color, Element, Event, Font, Length, Point, Rectangle, Renderer, Size, Theme, Vector, alignment, touch};

use crate::app::Message;
use crate::auswahl::Flaeche;
use crate::style::{self, Ui};

/// Aussehen eines Felds in Ruhe und unter der Maus
#[derive(Debug, Clone)]
pub struct Stil {
    pub grund: Color,
    pub rand: Color,
    pub dick: f32,
    pub radius: f32,
    /// Grund und Rand unter der Maus
    pub hell: Color,
    pub akzent: Color,
    /// Durchmesser des Pluszeichens; 0 = keines
    pub plus: f32,
    /// Farbe des Zeichens auf dem Kreis
    pub auf: Color,
    /// Das Plus ist ein eigener Knopf; daneben tut ein Klick etwas anderes
    pub eigen: bool,
    /// Kleine Angabe links, solange die Maus darauf steht (Uhrzeit), mit Schrift und Grösse
    pub marke: Option<(String, Font, f32)>,
}

impl Stil {
    pub fn neu(ui: &Ui, grund: Color, radius: f32) -> Stil {
        let pal = ui.pal;
        Stil {
            grund,
            rand: Color::TRANSPARENT,
            dick: 1.0,
            radius,
            hell: style::blend(grund, pal.bg_accent),
            akzent: pal.accent,
            plus: (ui.s() * 1.45).round(),
            auf: pal.on_accent,
            eigen: false,
            marke: None,
        }
    }
    pub fn rand(self, rand: Color) -> Stil {
        Stil { rand, ..self }
    }
}

type Klick<'a> = Box<dyn Fn(Vector, bool) -> Message + 'a>;

pub struct Feld<'a> {
    inhalt: Element<'a, Message>,
    stil: Stil,
    klick: Klick<'a>,
    /// Offene Auswahl an dieser Stelle des Felds
    auswahl: Option<(Element<'a, Message>, Vector)>,
}

/// `klick` bekommt die Stelle im Feld und ob das Plus getroffen wurde
pub fn feld<'a>(inhalt: impl Into<Element<'a, Message>>, stil: Stil, klick: impl Fn(Vector, bool) -> Message + 'a) -> Feld<'a> {
    Feld { inhalt: inhalt.into(), stil, klick: Box::new(klick), auswahl: None }
}

impl<'a> Feld<'a> {
    pub fn auswahl(self, auswahl: Option<(Element<'a, Message>, Vector)>) -> Feld<'a> {
        Feld { auswahl, ..self }
    }
    /// Lage des Pluszeichens: oben rechts, in niedrigen Feldern in der Mitte der Höhe
    fn plus(&self, b: Rectangle) -> Rectangle {
        let p = self.stil.plus;
        let luft = 5.0f32.min(((b.height - p) / 2.0).max(0.0));
        Rectangle { x: b.x + b.width - p - 5.0, y: b.y + luft, width: p, height: p }
    }
    /// (Maus auf dem Feld, Maus auf dem Plus)
    fn lage(&self, b: Rectangle, c: mouse::Cursor) -> (bool, bool) {
        let auf = c.is_over(b);
        (auf, auf && self.stil.plus > 0.0 && c.is_over(self.plus(b)))
    }
}

impl<'a> From<Feld<'a>> for Element<'a, Message> {
    fn from(f: Feld<'a>) -> Self {
        Element::new(f)
    }
}

impl Widget<Message, Theme, Renderer> for Feld<'_> {
    fn size(&self) -> Size<Length> {
        self.inhalt.as_widget().size()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<(bool, bool)>()
    }
    fn state(&self) -> tree::State {
        tree::State::new((false, false))
    }
    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.inhalt).chain(self.auswahl.as_ref().map(|a| &a.0)).map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let v: Vec<&Element<'_, Message>> = std::iter::once(&self.inhalt).chain(self.auswahl.as_ref().map(|a| &a.0)).collect();
        tree.diff_children(&v);
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let n = self.inhalt.as_widget_mut().layout(&mut tree.children[0], r, limits);
        layout::Node::with_children(n.size(), vec![n])
    }
    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        let (b, s) = (l.bounds(), &self.stil);
        let Some(innen) = l.children().next().filter(|_| b.intersects(v)) else { return };
        let (drauf, am_plus) = self.lage(b, c);
        let hell = drauf || self.auswahl.is_some();
        let kasten = |bounds: Rectangle, radius: f32, width: f32, color: Color| renderer::Quad { bounds, border: Border { color, width, radius: radius.into() }, ..renderer::Quad::default() };
        let (grund, rand, dick) = if hell { (s.hell, s.akzent, 1.5) } else { (s.grund, s.rand, s.dick) };
        if grund.a > 0.0 || rand.a > 0.0 {
            r.fill_quad(kasten(b, s.radius, dick, rand), grund);
        }
        self.inhalt.as_widget().draw(&tree.children[0], r, theme, st, innen, c, v);
        if !hell {
            return;
        }
        if s.plus > 0.0 {
            let (q, voll) = (self.plus(b), !s.eigen || am_plus);
            let (kreis, zeichen) = if voll { (s.akzent, s.auf) } else { (s.hell, s.akzent) };
            r.fill_quad(kasten(q, q.width / 2.0, 1.5, s.akzent), kreis);
            let (lang, breit, m) = ((q.width * 0.5).round(), (q.width / 10.0).max(1.5), q.center());
            r.fill_quad(kasten(Rectangle { x: m.x - lang / 2.0, y: m.y - breit / 2.0, width: lang, height: breit }, 0.0, 0.0, Color::TRANSPARENT), zeichen);
            r.fill_quad(kasten(Rectangle { x: m.x - breit / 2.0, y: m.y - lang / 2.0, width: breit, height: lang }, 0.0, 0.0, Color::TRANSPARENT), zeichen);
        }
        if let Some((t, font, px)) = &s.marke {
            let t = text::Text {
                content: t.clone(),
                bounds: b.size(),
                size: (*px).into(),
                line_height: text::LineHeight::default(),
                font: *font,
                align_x: text::Alignment::Left,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::default(),
                wrapping: text::Wrapping::None,
            };
            r.fill_text(t, Point::new(b.x + 7.0, b.center_y()), s.akzent, b);
        }
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(innen) = l.children().next() {
            self.inhalt.as_widget_mut().operate(&mut tree.children[0], innen, r, op);
        }
    }
    fn update(&mut self, tree: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &Renderer, cb: &mut dyn Clipboard, sh: &mut Shell<'_, Message>, v: &Rectangle) {
        if let Some(innen) = l.children().next() {
            self.inhalt.as_widget_mut().update(&mut tree.children[0], e, innen, c, r, cb, sh, v);
        }
        let b = l.bounds();
        let neu = self.lage(b, c);
        let alt = tree.state.downcast_mut::<(bool, bool)>();
        if *alt != neu {
            *alt = neu;
            sh.request_redraw();
        }
        let druck = matches!(e, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }));
        if druck && neu.0 && !sh.is_event_captured() && let Some(p) = c.position_in(b) {
            sh.publish((self.klick)(p - Point::ORIGIN, neu.1));
            sh.capture_event();
        }
    }
    fn mouse_interaction(&self, tree: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> mouse::Interaction {
        let innen = l.children().next().map(|i| self.inhalt.as_widget().mouse_interaction(&tree.children[0], i, c, v, r)).unwrap_or_default();
        if innen == mouse::Interaction::None && c.is_over(l.bounds()) { mouse::Interaction::Pointer } else { innen }
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, l: Layout<'b>, r: &Renderer, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let (innen, rest) = tree.children.split_first_mut()?;
        match &mut self.auswahl {
            Some((inhalt, ort)) => Some(overlay::Element::new(Box::new(Flaeche { inhalt, tree: rest.first_mut()?, feld: l.bounds() + tr, ort: Some(l.bounds().position() + tr + *ort), schliessen: &Message::NeuZu }))),
            None => self.inhalt.as_widget_mut().overlay(innen, l.children().next()?, r, v, tr),
        }
    }
}
