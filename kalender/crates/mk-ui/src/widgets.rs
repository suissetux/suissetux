// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleine Bausteine, die in mehreren Ansichten vorkommen.

use mk_core::i18n::tf;
use iced::widget::text::Wrapping;
use iced::widget::{Space, Text, button, column, container, mouse_area, row, svg, text, stack};
use iced::{Color, Element, Length, Padding};
use mk_core::store::Occurrence;

use crate::app::{App, Message};
use crate::fmt;
use crate::style::{self, Ui, hex};

pub fn t<'a>(ui: &Ui, s: impl text::IntoFragment<'a>, size: f32, color: Color) -> Text<'a> {
    text(s).size(ui.size(size)).color(color).font(ui.font).wrapping(Wrapping::Word)
}

pub fn tb<'a>(ui: &Ui, s: impl text::IntoFragment<'a>, size: f32, color: Color) -> Text<'a> {
    text(s).size(ui.size(size)).color(color).font(ui.bold()).wrapping(Wrapping::Word)
}

/// Titeltext: umbrechen oder (Einstellung) einzeilig
pub fn title<'a>(ui: &Ui, s: impl text::IntoFragment<'a>, size: f32, color: Color) -> Text<'a> {
    let w = if ui.wrap { Wrapping::Word } else { Wrapping::None };
    text(s).size(ui.size(size)).color(color).font(ui.bold()).wrapping(w)
}

/// Kürzt einzelne Wörter, die nicht in eine Zeile der Breite `width` passen, mit „…“,
/// damit nie mitten im Wort umgebrochen wird (Lesbarkeit; die Schrift bleibt gleich groß).
/// Der volle Titel steht in den Tagesdetails bzw. der Detailkarte.
pub fn fit_words(s: &str, width: f32, font_px: f32) -> String {
    // Durchschnittliche Zeichenbreite der UI-Schriften ≈ 0,52 em.
    let max = ((width / (font_px * 0.52)).floor() as usize).max(3);
    s.split(' ')
        .map(|w| {
            if w.chars().count() <= max {
                w.to_string()
            } else {
                format!("{}…", w.chars().take(max - 1).collect::<String>())
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn hline<'a>(c: Color, h: f32) -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(h)).style(move |_| style::bg(c)).into()
}

/// Inhalt mit farbigem Balken links. Der Balken wächst mit der Höhe des Inhalts
/// (äußere Fläche in Balkenfarbe, innere Fläche deckt alles außer dem Balken ab).
pub fn barred<'a>(content: impl Into<Element<'a, Message>>, bar: Color, bar_w: f32, bg: Color, radius: f32) -> container::Container<'a, Message> {
    let inner = container(content).width(Length::Fill).style(move |_| container::Style {
        background: Some(bg.into()),
        border: iced::Border { radius: iced::border::Radius { top_left: 0.0, bottom_left: 0.0, top_right: radius, bottom_right: radius }, ..iced::Border::default() },
        ..container::Style::default()
    });
    container(inner).padding(Padding { left: bar_w, ..Padding::ZERO }).width(Length::Fill).style(move |_| style::rounded_bg(bar, radius))
}

/// Senkrechter Farbbalken (passt sich der Zeilenhöhe an)
pub fn vbar<'a>(c: Color, w: f32, radius: f32) -> Element<'a, Message> {
    container(Space::new().width(w).height(Length::Fill)).style(move |_| style::rounded_bg(c, radius)).into()
}

pub fn swatch<'a>(c: Color, size: f32, radius: f32) -> Element<'a, Message> {
    container(Space::new().width(size).height(size)).style(move |_| style::rounded_bg(c, radius)).into()
}

/// Knopf mit Text
pub fn btn<'a>(ui: &Ui, label: &'a str, msg: Message) -> button::Button<'a, Message> {
    button(t(ui, label, 13.0, ui.pal.text))
        .on_press(msg)
        .padding(Padding::from([ui.gap(5.0), ui.gap(12.0)]))
        .style(style::outline(ui.pal, ui.r(8.0)))
}

pub fn btn_primary<'a>(ui: &Ui, label: &'a str, msg: Message) -> button::Button<'a, Message> {
    button(t(ui, label, 14.0, ui.pal.on_accent))
        .on_press(msg)
        .padding(Padding::from([ui.gap(6.0), ui.gap(14.0)]))
        .style(style::primary(ui.pal, ui.r(9.0)))
}

pub fn btn_ghost<'a>(ui: &Ui, label: &'a str, size: f32, msg: Message) -> button::Button<'a, Message> {
    button(t(ui, label, size, ui.pal.text2)).on_press(msg).padding(Padding::from([ui.gap(4.0), ui.gap(9.0)])).style(style::ghost(ui.pal, 999.0))
}

/// Farbiges Bild aus dem gewählten Symbolsatz (Gruppe `kalender`), so gross wie eine Textzeile
pub fn bild<'a>(ui: &Ui, name: &str, size: f32) -> Element<'a, Message> {
    let px = (ui.size(size) * 1.4).round();
    svg::Svg::new(svg::Handle::from_memory(symbole::bild("kalender", name))).width(px).height(px).into()
}

/// Bild und Text nebeneinander, für Knöpfe und Listen
pub fn mit_bild<'a>(ui: &Ui, name: &str, label: Text<'a>) -> iced::widget::Row<'a, Message> {
    row![bild(ui, name, 13.0), label].spacing(ui.gap(7.0)).align_y(iced::Alignment::Center)
}

/// Bild für ein Konto: im Netz oder auf diesem Computer
pub fn konto_bild(kind: mk_core::store::AccountKind) -> &'static str {
    if kind == mk_core::store::AccountKind::Local { "pc" } else { "netz" }
}

/// Abhaken-Kreis
pub fn check<'a>(ui: &Ui, done: bool, color: Color, size: f32, msg: Option<Message>) -> Element<'a, Message> {
    let s = ui.size(size).max(16.0);
    let inner: Element<'a, Message> = if done {
        container(text("✓").size(s * 0.8).color(hex(mk_core::colors::text_on(&style::to_hex(color)))).font(ui.bold()))
            .center(Length::Fill)
            .into()
    } else {
        Space::new().into()
    };
    button(inner).width(s).height(s).padding(0).on_press_maybe(msg).style(style::check_circle(ui.pal, done, color)).into()
}

/// Zeile eines Termins (Popup-Detail und Agenda): Farbbalken, Titel, Zeit · Ort · Quelle, Notiz, Erinnerung.
pub fn occ_row<'a>(app: &'a App, ui: &Ui, o: &'a Occurrence, show_note: bool) -> Element<'a, Message> {
    let tz = app.tz();
    let pal = ui.pal;
    let mut meta = fmt::occ_time(o, &tz);
    if !o.location.is_empty() {
        meta.push_str(" · ");
        meta.push_str(&o.location);
    }
    let src = app.data.source(&o.calendar_id);
    if !src.is_empty() {
        meta.push_str(" · ");
        meta.push_str(&src);
    }
    let cancelled = o.status == "CANCELLED";
    let mut title_s = o.summary.clone();
    if o.kind == mk_core::model::ItemKind::Task {
        title_s = tf!(TaskNamed, title_s);
    }
    if cancelled {
        title_s = tf!(CancelledTitle, title_s);
    }
    let mut body = column![title(ui, title_s, 13.0, if cancelled { pal.muted } else { pal.text }), t(ui, meta, 13.0, pal.text2)].spacing(2);
    if show_note && !o.description.trim().is_empty() {
        let note: String = o.description.lines().next().unwrap_or("").chars().take(200).collect();
        body = body.push(t(ui, note, 13.0, pal.text2));
    }
    let mut inner = row![container(body).width(Length::Fill)].spacing(ui.gap(10.0));
    if let Some(a) = o.alarms.first() {
        let s = fmt::alarm_text(a, o.all_day, &tz);
        inner = inner.push(t(ui, tf!(ReminderIs, s), 13.0, pal.muted).wrapping(Wrapping::None));
    }
    // Balken neben dem Inhalt statt darunter, sonst schimmert er als feine Linie am Rand durch
    let r = stack![container(inner).width(Length::Fill).padding(Padding { left: ui.gap(10.0) + 4.0, ..Padding::ZERO }), vbar(hex(&o.color), 4.0, 2.0)];
    let id = o.item_id.clone();
    let rid = o.recurrence_id.clone();
    let msg = if o.kind == mk_core::model::ItemKind::Task { Message::OpenTask(id) } else { Message::OpenDetail(id, rid) };
    let content = container(r).padding(Padding::from([ui.gap(8.0), 0.0]));
    column![hline(pal.border, 1.0), mouse_area(content).on_press(msg).interaction(iced::mouse::Interaction::Pointer)].into()
}

/// Zeitzonen zur Auswahl im Editor
pub fn timezones(current: &str, local: &str) -> Vec<String> {
    let mut v: Vec<String> = [
        local, "Europe/Zurich", "Europe/Berlin", "Europe/Vienna", "Europe/London", "Europe/Paris", "Europe/Rome", "Europe/Madrid",
        "Europe/Lisbon", "Europe/Athens", "Europe/Istanbul", "Europe/Moscow", "America/New_York", "America/Chicago", "America/Denver",
        "America/Los_Angeles", "America/Sao_Paulo", "Asia/Dubai", "Asia/Kolkata", "Asia/Bangkok", "Asia/Shanghai", "Asia/Tokyo",
        "Australia/Sydney", "Pacific/Auckland", "UTC",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if !current.is_empty() && !v.iter().any(|x| x == current) {
        v.insert(0, current.to_string());
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.clone()));
    v
}

#[cfg(test)]
mod fit_tests {
    #[test]
    fn kuerzt_nur_lange_woerter() {
        assert_eq!(super::fit_words("Team-Call", 200.0, 13.0), "Team-Call");
        assert_eq!(super::fit_words("Jahresabschluss Bank", 60.0, 13.0), "Jahresa… Bank");
        assert!(super::fit_words("x", 1.0, 13.0).len() >= 1);
    }
}
