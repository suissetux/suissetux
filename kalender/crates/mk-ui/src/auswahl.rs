// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Datum und Uhrzeit mit der Maus wählen. Das Tippen im Feld bleibt jederzeit möglich.
//!
//! [`Klapp`] ist ein kleines Element, das unter einem Feld eine Fläche aufklappt (bei Platzmangel
//! darüber) und einen Klick daneben meldet.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::widget::{Space, button, canvas, column, container, row, text_input};
use iced::{Alignment, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use mk_core::i18n::{self, Tx};

use crate::app::{App, Message, WechselArt};
use crate::fmt;
use crate::style::{self, Ui};
use crate::widgets::{btn_ghost, t, tb};

/// Felder, für die es eine Auswahl gibt
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feld {
    Beginn,
    BeginnZeit,
    Ende,
    EndeZeit,
    Bis,
    Faellig,
    FaelligZeit,
    AufgabeBeginn,
    AufgabeBis,
}

impl Feld {
    pub fn zeit(self) -> bool {
        matches!(self, Feld::BeginnZeit | Feld::EndeZeit | Feld::FaelligZeit)
    }
    /// Darf das Feld leer sein?
    pub fn freiwillig(self) -> bool {
        matches!(self, Feld::Faellig | Feld::FaelligZeit | Feld::AufgabeBeginn)
    }
}

/// Offene Auswahl
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picker {
    pub feld: Feld,
    /// Gezeigter Monat (nur beim Datum)
    pub monat: NaiveDate,
}

/// Getroffene Wahl
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wert {
    Tag(NaiveDate),
    Stunde(u32),
    Minute(u32),
    Leer,
}

/// Eingabefeld mit Knopf für die Auswahl. `eingabe` ist das gewohnte Textfeld.
pub fn feld<'a>(app: &'a App, ui: &Ui, feld: Feld, wert: &str, breite: f32, eingabe: text_input::TextInput<'a, Message>) -> Element<'a, Message> {
    let offen = app.picker.filter(|p| p.feld == feld);
    let tag = fmt::parse_date(wert, app.today().year());
    let monat = fmt::first_of_month(tag.unwrap_or_else(|| app.today()));
    let pal = ui.pal;
    let farbe = if offen.is_some() { pal.accent } else { pal.text2 };
    let groesse = ui.s() + 4.0;
    let knopf = button(canvas(Zeichen { uhr: feld.zeit(), farbe }).width(groesse).height(groesse))
        .padding(ui.gap(6.0))
        .on_press(Message::Picker(if offen.is_some() { None } else { Some(Picker { feld, monat }) }))
        .style(style::ghost(pal, ui.r(7.0)));
    let zeile = row![eingabe.width(breite), container(knopf).id(format!("wahl-{feld:?}"))].spacing(ui.gap(2.0)).align_y(Alignment::Center);
    let flaeche = offen.map(|p| {
        let sicht = app.fortschritt(|a| a == WechselArt::Auswahl);
        style::mit_deckkraft(sicht, || {
            let ui = app.ui();
            let innen = if feld.zeit() { zeitwahl(&ui, feld, fmt::parse_time(wert)) } else { datumswahl(app, &ui, p, tag) };
            let pal = ui.pal;
            let r = ui.r(12.0);
            container(innen).padding(ui.gap(12.0)).style(move |_| style::popup_card(pal, r)).into()
        })
    });
    Klapp { unten: zeile.into(), flaeche, schliessen: Message::Picker(None) }.into()
}

fn zelle<'a>(ui: &Ui, text: String, breite: f32, gewaehlt: bool, heute: bool, blass: bool, msg: Message) -> button::Button<'a, Message> {
    let pal = ui.pal;
    let farbe = if gewaehlt { pal.on_accent } else if heute { pal.accent_text } else if blass { pal.muted } else { pal.text };
    let beschriftung = if gewaehlt || heute { tb(ui, text, 13.0, farbe) } else { t(ui, text, 13.0, farbe) };
    let r = ui.r(8.0);
    button(container(beschriftung.wrapping(iced::widget::text::Wrapping::None)).center(Length::Fill)).width(breite).height(ui.s() * 2.2).padding(0).on_press(msg).style(move |_, st| {
        let drauf = matches!(st, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if gewaehlt { Some(pal.accent.into()) } else if drauf { Some(pal.bg_accent.into()) } else { None },
            text_color: farbe,
            border: Border { color: if heute && !gewaehlt { pal.accent } else { Color::TRANSPARENT }, width: if heute { 1.0 } else { 0.0 }, radius: r.into() },
            ..button::Style::default()
        }
    })
}

fn datumswahl<'a>(app: &App, ui: &Ui, p: Picker, gewaehlt: Option<NaiveDate>) -> Element<'a, Message> {
    let pal = ui.pal;
    let b = ui.s() * 2.5;
    let blaettern = |n: i32| Message::Picker(Some(Picker { monat: fmt::add_months(p.monat, n), ..p }));
    let kopf = row![
        container(btn_ghost(ui, "‹", 18.0, blaettern(-1))).id("wahl-zurueck"),
        container(tb(ui, fmt::month_year(p.monat), 14.0, pal.text)).center_x(Length::Fill),
        container(btn_ghost(ui, "›", 18.0, blaettern(1))).id("wahl-vor"),
    ]
    .align_y(Alignment::Center);
    let tage = fmt::month_grid(p.monat, app.settings.kalender.wochenbeginn);
    let mut raster = column![].spacing(2);
    let mut namen = row![].spacing(2);
    for d in &tage[..7] {
        namen = namen.push(container(t(ui, fmt::wd_short(*d), 13.0, pal.muted)).center_x(b));
    }
    raster = raster.push(namen);
    for woche in tage.chunks(7) {
        let mut r = row![].spacing(2);
        for &d in woche {
            let z = zelle(ui, d.day().to_string(), b, gewaehlt == Some(d), d == app.today(), d.month() != p.monat.month(), Message::Pick(p.feld, Wert::Tag(d)));
            r = r.push(container(z).id(format!("wahltag-{d}")));
        }
        raster = raster.push(r);
    }
    let mut fuss = row![btn_ghost(ui, Tx::Today.s(), 13.0, Message::Pick(p.feld, Wert::Tag(app.today())))].align_y(Alignment::Center);
    if p.feld.freiwillig() {
        fuss = fuss.push(Space::new().width(Length::Fill)).push(btn_ghost(ui, Tx::ClearDate.s(), 13.0, Message::Pick(p.feld, Wert::Leer)));
    }
    column![kopf, raster, fuss].spacing(ui.gap(8.0)).width(b * 7.0 + 12.0).into()
}

fn zeitwahl<'a>(ui: &Ui, feld: Feld, gewaehlt: Option<NaiveTime>) -> Element<'a, Message> {
    let pal = ui.pal;
    let b = ui.s() * if i18n::format() == i18n::Format::Usa { 4.0 } else { 2.8 };
    let gitter = |werte: Vec<(u32, String, bool, Message)>, name: &'static str| {
        let mut c = column![].spacing(2);
        for z in werte.chunks(6) {
            let mut r = row![].spacing(2);
            for (n, l, an, m) in z {
                r = r.push(container(zelle(ui, l.clone(), b, *an, false, false, m.clone())).id(format!("{name}-{n}")));
            }
            c = c.push(r);
        }
        c
    };
    let stunden = (0..24).map(|h| {
        let l = if i18n::format() == i18n::Format::Usa { fmt::hour_label(h) } else { format!("{h:02}") };
        (h, l, gewaehlt.is_some_and(|z| z.hour() == h), Message::Pick(feld, Wert::Stunde(h)))
    });
    let minuten = (0..60).step_by(5).map(|m| (m, format!("{m:02}"), gewaehlt.is_some_and(|z| z.minute() == m), Message::Pick(feld, Wert::Minute(m))));
    let mut c = column![
        t(ui, Tx::Hour.s(), 13.0, pal.text2),
        gitter(stunden.collect(), "wahlstunde"),
        t(ui, Tx::Minute.s(), 13.0, pal.text2),
        gitter(minuten.collect(), "wahlminute"),
    ]
    .spacing(ui.gap(6.0));
    if feld.freiwillig() {
        c = c.push(btn_ghost(ui, Tx::ClearTime.s(), 13.0, Message::Pick(feld, Wert::Leer)));
    }
    c.into()
}

/// Kleines Kalender- oder Uhrzeichen in Linien
struct Zeichen {
    uhr: bool,
    farbe: Color,
}

impl<M> canvas::Program<M> for Zeichen {
    type State = ();
    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let g = bounds.width.min(bounds.height);
        let p = |x: f32, y: f32| Point::new(x * g / 16.0, y * g / 16.0);
        let strich = canvas::Stroke { style: self.farbe.into(), width: 1.4 * g / 16.0, line_cap: canvas::LineCap::Round, ..canvas::Stroke::default() };
        if self.uhr {
            f.stroke(&canvas::Path::circle(p(8.0, 8.0), 6.3 * g / 16.0), strich);
            f.stroke(&canvas::Path::line(p(8.0, 4.6), p(8.0, 8.2)), strich);
            f.stroke(&canvas::Path::line(p(8.0, 8.2), p(10.4, 9.6)), strich);
        } else {
            f.stroke(&canvas::Path::rounded_rectangle(p(2.0, 3.0), Size::new(12.0 * g / 16.0, 11.0 * g / 16.0), (2.0 * g / 16.0).into()), strich);
            f.stroke(&canvas::Path::line(p(2.2, 6.6), p(13.8, 6.6)), strich);
            f.stroke(&canvas::Path::line(p(5.2, 1.6), p(5.2, 4.2)), strich);
            f.stroke(&canvas::Path::line(p(10.8, 1.6), p(10.8, 4.2)), strich);
        }
        vec![f.into_geometry()]
    }
}

// ------------------------------------------------------------------ Aufklappende Fläche

struct Klapp<'a> {
    unten: Element<'a, Message>,
    flaeche: Option<Element<'a, Message>>,
    schliessen: Message,
}

impl<'a> From<Klapp<'a>> for Element<'a, Message> {
    fn from(k: Klapp<'a>) -> Self {
        Element::new(k)
    }
}

impl Widget<Message, Theme, Renderer> for Klapp<'_> {
    fn size(&self) -> Size<Length> {
        self.unten.as_widget().size()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }
    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.unten).chain(&self.flaeche).map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let v: Vec<&Element<'_, Message>> = std::iter::once(&self.unten).chain(&self.flaeche).collect();
        tree.diff_children(&v);
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.unten.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(&self, tree: &Tree, r: &mut Renderer, theme: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        self.unten.as_widget().draw(&tree.children[0], r, theme, st, l, c, v);
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.unten.as_widget_mut().operate(&mut tree.children[0], l, r, op);
    }
    fn update(&mut self, tree: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &Renderer, cb: &mut dyn Clipboard, sh: &mut Shell<'_, Message>, v: &Rectangle) {
        self.unten.as_widget_mut().update(&mut tree.children[0], e, l, c, r, cb, sh, v);
    }
    fn mouse_interaction(&self, tree: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> mouse::Interaction {
        self.unten.as_widget().mouse_interaction(&tree.children[0], l, c, v, r)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, l: Layout<'b>, _r: &Renderer, _v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let inhalt = self.flaeche.as_mut()?;
        Some(overlay::Element::new(Box::new(Flaeche { inhalt, tree: &mut tree.children[1], feld: l.bounds() + tr, ort: None, schliessen: &self.schliessen })))
    }
}

pub(crate) struct Flaeche<'a, 'b> {
    pub inhalt: &'b mut Element<'a, Message>,
    pub tree: &'b mut Tree,
    pub feld: Rectangle,
    /// Genau hier statt unter dem Feld; dann schliesst auch ein Klick ins Feld
    pub ort: Option<Point>,
    pub schliessen: &'b Message,
}

/// Die gewünschte Stelle, aber immer ganz im Fenster
fn hier(p: Point, g: Size, fenster: Size) -> Point {
    const LUFT: f32 = 4.0;
    Point::new(p.x.min(fenster.width - g.width - LUFT).max(LUFT), p.y.min(fenster.height - g.height - LUFT).max(LUFT))
}

/// Lage der Fläche: unter dem Feld, sonst darüber, immer ganz im Fenster
fn lage(feld: Rectangle, g: Size, fenster: Size) -> Point {
    const LUFT: f32 = 4.0;
    let unten = feld.y + feld.height + LUFT;
    let oben = feld.y - LUFT - g.height;
    let y = if unten + g.height <= fenster.height || oben < 0.0 { unten.min(fenster.height - g.height).max(0.0) } else { oben };
    Point::new(feld.x.min(fenster.width - g.width - LUFT).max(0.0), y)
}

impl overlay::Overlay<Message, Theme, Renderer> for Flaeche<'_, '_> {
    fn layout(&mut self, r: &Renderer, fenster: Size) -> layout::Node {
        let n = self.inhalt.as_widget_mut().layout(self.tree, r, &layout::Limits::new(Size::ZERO, fenster));
        let g = n.size();
        n.move_to(self.ort.map_or_else(|| lage(self.feld, g, fenster), |p| hier(p, g, fenster)))
    }
    fn draw(&self, r: &mut Renderer, theme: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor) {
        self.inhalt.as_widget().draw(self.tree, r, theme, st, l, c, &l.bounds());
    }
    fn operate(&mut self, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.inhalt.as_widget_mut().operate(self.tree, l, r, op);
    }
    fn update(&mut self, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &Renderer, cb: &mut dyn Clipboard, sh: &mut Shell<'_, Message>) {
        self.inhalt.as_widget_mut().update(self.tree, e, l, c, r, cb, sh, &l.bounds());
        // Klick daneben schliesst nur die Auswahl; Klicks ins Feld selbst gehen weiter.
        let daneben = matches!(e, Event::Mouse(mouse::Event::ButtonPressed(_)) | Event::Touch(iced::touch::Event::FingerPressed { .. })) && !c.is_over(l.bounds()) && (self.ort.is_some() || !c.is_over(self.feld));
        if daneben && !sh.is_event_captured() {
            sh.publish(self.schliessen.clone());
            sh.capture_event();
        }
    }
    fn mouse_interaction(&self, l: Layout<'_>, c: mouse::Cursor, r: &Renderer) -> mouse::Interaction {
        crate::ruhig::form(self.inhalt.as_widget().mouse_interaction(self.tree, l, c, &l.bounds(), r))
    }
}

/// Platzhalter in Datumsfeldern
pub fn datum_muster() -> String {
    let [t, m, j] = match i18n::sprache() {
        i18n::Sprache::De => ["TT", "MM", "JJJJ"],
        i18n::Sprache::Fr => ["JJ", "MM", "AAAA"],
        i18n::Sprache::It => ["GG", "MM", "AAAA"],
        i18n::Sprache::En => ["DD", "MM", "YYYY"],
    };
    match i18n::format() {
        i18n::Format::Punkt => format!("{t}.{m}.{j}"),
        i18n::Format::Strich => format!("{t}/{m}/{j}"),
        i18n::Format::Usa => format!("{m}/{t}/{j}"),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flaeche_bleibt_im_fenster() {
        let f = Size::new(800.0, 600.0);
        let g = Size::new(300.0, 250.0);
        let feld = |x, y| Rectangle { x, y, width: 120.0, height: 30.0 };
        assert_eq!(lage(feld(50.0, 100.0), g, f), Point::new(50.0, 134.0));
        // unten kein Platz: darüber
        assert_eq!(lage(feld(50.0, 500.0), g, f), Point::new(50.0, 246.0));
        // rechts kein Platz: nach links geschoben
        assert_eq!(lage(feld(700.0, 100.0), g, f).x, 496.0);
        // weder unten noch oben Platz: im Fenster halten
        let p = lage(feld(0.0, 200.0), Size::new(300.0, 450.0), f);
        assert!(p.y >= 0.0 && p.y + 450.0 <= 600.0);
        // an der Stelle des Klicks, am Rand nach innen gerückt
        assert_eq!([hier(Point::new(50.0, 90.0), g, f), hier(Point::new(790.0, 590.0), g, f), hier(Point::new(-9.0, -9.0), g, f)], [Point::new(50.0, 90.0), Point::new(496.0, 346.0), Point::new(4.0, 4.0)]);
    }
}
