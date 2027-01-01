// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleine Auswahl an der Stelle des Klicks: neuer Termin, neue Aufgabe oder den Tag öffnen.
//! Der erste Punkt liegt unter der Maus; ein Doppelklick legt darum wie gewohnt einen Termin an.

use chrono::{Datelike, NaiveDate, NaiveTime};
use iced::widget::{button, column, container, row};
use iced::{Alignment, Element, Length, Padding, Vector};
use mk_core::i18n::Tx;

use crate::app::{App, Message, WechselArt};
use crate::fmt;
use crate::style::{self, Ui};
use crate::widgets::{bild, t, tb};

/// Angeklicktes Feld
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Neu {
    pub tag: NaiveDate,
    /// Im Stundenraster die halbe Stunde
    pub zeit: Option<NaiveTime>,
    /// Stelle des Klicks im Feld
    pub ort: Vector,
}

impl Neu {
    pub fn termin(&self) -> Message {
        Message::NewEvent(Some(self.tag.and_time(self.zeit.unwrap_or(NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default()))), false)
    }
    pub fn aufgabe(&self) -> Message {
        Message::NewTaskAt(self.tag, self.zeit)
    }
}

/// Die Auswahl samt ihrer Lage im Feld, wenn sie genau hier offen ist. `oeffnen`: Der Tag lässt sich auch öffnen.
pub fn auswahl<'a>(app: &App, tag: NaiveDate, zeit: Option<NaiveTime>, oeffnen: bool) -> Option<(Element<'a, Message>, Vector)> {
    let n = app.neu.filter(|n| n.tag == tag && n.zeit == zeit)?;
    // Deckend, auch wenn die Übersicht aus Glas ist: Darunter liegt Text
    let ui = app.ui_deckend();
    let sicht = app.fortschritt(|a| a == WechselArt::Auswahl);
    let e = style::mit_deckkraft(sicht, || karte(&app.ui_deckend(), n, oeffnen));
    let (rand, kopf, zeile) = masse(&ui);
    Some((e, n.ort - Vector::new(rand + ui.gap(18.0), rand + kopf + zeile / 2.0)))
}

/// Rand, Höhe des Kopfs und Höhe einer Zeile
fn masse(ui: &Ui) -> (f32, f32, f32) {
    (ui.gap(6.0) + 2.0, (ui.size(13.0) * 2.1).round(), (ui.size(13.0) * 2.5).round())
}

fn karte<'a>(ui: &Ui, n: Neu, oeffnen: bool) -> Element<'a, Message> {
    let pal = ui.pal;
    let (rand, kopf, zeile) = masse(ui);
    let mut titel = format!("{} {}", fmt::day_long(n.tag), n.tag.year());
    if let Some(z) = n.zeit {
        titel = format!("{} · {}", fmt::day_long(n.tag), fmt::hm(z));
    }
    let r = ui.r(8.0);
    let bildbreite = (ui.size(14.0) * 1.4).round();
    let punkt = |zeichen: Element<'a, Message>, text: &'static str, msg: Message, id: &'static str| {
        let b = button(row![container(zeichen).center_x(bildbreite), t(ui, text, 14.0, pal.text)].spacing(ui.gap(10.0)).height(Length::Fill).align_y(Alignment::Center))
            .width(Length::Fill)
            .height(zeile)
            .padding(Padding::from([0.0, ui.gap(10.0)]))
            .on_press(msg)
            .style(style::punkt(pal, r));
        container(b).id(id)
    };
    let mut col = column![
        container(tb(ui, mk_core::i18n::gross(&titel), 13.0, pal.text2)).height(kopf).padding(Padding::from([0.0, ui.gap(10.0)])).align_y(Alignment::Center),
        punkt(bild(ui, "heute", 14.0), Tx::NewEvent.s(), n.termin(), "neu-termin"),
        punkt(bild(ui, "listen", 14.0), Tx::NewTask.s(), n.aufgabe(), "neu-aufgabe"),
    ];
    if oeffnen {
        col = col.push(punkt(tb(ui, "›", 18.0, pal.accent_text).into(), Tx::OpenDay.s(), Message::GoToDay(n.tag), "neu-tag"));
    }
    let r = ui.r(12.0);
    container(col).width(ui.size(13.0) * 17.0).padding(rand).style(move |_| style::popup_card(pal, r)).into()
}
