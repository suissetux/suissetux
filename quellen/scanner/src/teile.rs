// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Zeilen, Karten und Bedienelemente wie in den Einstellungen. Jede Zeile: links Name und kurze Erklärung, rechts genau ein Bedienelement.
use crate::{app::{Eintrag, Message}, halt::{Aussehen, Halt, Schalter, Zustand}, stil::{self, Farben, halbfett, mittel, deck, misch}, texte::t, zeichen::{self, Symbol}};
use iced::{Alignment::Center, Color, Element, Fill, Shrink, widget::{Column, Row, column, container, row, slider, space, text, text_input, tooltip}}; use std::sync::Arc;
pub type El<'a> = Element<'a, Message>;
/// Baut die Teile einer Ansicht. `an` = bedienbar (nicht, solange etwas darüber liegt)
#[derive(Clone, Copy)] pub struct Bau { pub f: Farben, pub an: bool, pub tempo: f32, /** wenig Platz */ pub eng: bool }
impl Bau {
    pub fn txt<'a>(&self, s: impl text::IntoFragment<'a>, px: f32) -> text::Text<'a> { text(s).size(stil::px(px)).color(self.f.text) }
    pub fn matt<'a>(&self, s: impl text::IntoFragment<'a>, px: f32) -> text::Text<'a> { text(s).size(stil::px(px)).color(self.f.matt) }
    pub fn halt<'a>(&self, i: impl Into<El<'a>>, stil: impl Fn(Zustand) -> Aussehen + 'a) -> Halt<'a, Message> { Halt::neu(i, stil, self.f.akzent).fokus(self.an) }
    pub fn zeile<'a>(&self, titel: &'static str, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>) -> El<'a> { self.zeile_frei(None, t(titel), unter, rechts) }
    /// Mit Zeichen davor und freiem Titel
    pub fn zeile_frei<'a>(&self, vorne: Option<El<'a>>, titel: impl text::IntoFragment<'a>, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>) -> El<'a> { let unter = unter.into_fragment(); let l = Column::new().spacing(2).push(self.txt(titel, 14.5).font(mittel())).push((!unter.is_empty()).then(|| self.matt(unter, 12.5))); let r = Row::new().spacing(14).align_y(Center).push(vorne).push(container(l).width(Fill)).push(rechts); container(r).padding([9, 18]).width(Fill).center_y(Shrink).into() }
    pub fn strich<'a>(&self) -> El<'a> { let f = self.f; container(space().width(Fill).height(1)).width(Fill).style(move |_| stil::voll(f.linie, 0.0)).into() }
    pub fn karte<'a>(&self, zeilen: Vec<El<'a>>) -> El<'a> { let f = self.f; let mut c = Column::new().padding(1); for (i, z) in zeilen.into_iter().enumerate() { if i > 0 { c = c.push(self.strich()) } c = c.push(z) } container(c).width(Fill).style(move |_| container::Style { shadow: Default::default(), ..stil::karte(f) }).into() }
    pub fn gruppe<'a>(&self, titel: &'static str, zeilen: Vec<El<'a>>) -> El<'a> { column![container(self.txt(t(titel), 14.0).font(halbfett())).padding(iced::Padding { left: 4.0, ..Default::default() }), self.karte(zeilen)].spacing(8).into() }
    pub fn schalter<'a>(&self, an: bool, m: Message) -> El<'a> { self.halt(Schalter { an, farben: self.f, tempo: self.tempo }, |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: Color::BLACK, radius: 13.0 }).druck(m).into() }
    pub fn haken<'a>(&self, an: bool, s: impl text::IntoFragment<'a>, m: Message) -> El<'a> { let f = self.f; let k = container(if an { zeichen::linie(zeichen::HAKEN, 14.0, f.auf) } else { space().into() }).center(20).style(move |_| container::Style { border: iced::Border { color: if an { f.akzent } else { f.aus }, width: 1.5, radius: 6.0.into() }, ..stil::voll(if an { f.akzent } else { f.feld }, 6.0) }); self.halt(row![k, self.txt(s, 14.0)].spacing(10).align_y(Center), move |z| Aussehen { grund: if z.drueber { deck(f.sanft, 0.6) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }).druck(m).rand([6, 8]).into() }
    pub fn regler<'a>(&self, bereich: std::ops::RangeInclusive<f32>, schritt: f32, wert: f32, breite: impl Into<iced::Length>, neu: impl Fn(f32) -> Message + 'a) -> El<'a> {
        let (u, o) = (*bereich.start(), *bereich.end()); let gross = ((o - u) / 20.0).max(schritt); let wert = wert.clamp(u, o); let breite = breite.into(); let (l, r) = (neu((wert - gross).clamp(u, o)), neu((wert + gross).clamp(u, o)));
        self.halt(slider(bereich, wert, neu).step(schritt).style(stil::regler(self.f)).height(22).width(breite), |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: Color::BLACK, radius: 8.0 }).ohne_maus().pfeile(Some(l), Some(r)).breite(breite).into()
    }
    /// Regler mit Zahl daneben
    pub fn regler_zahl<'a>(&self, bereich: std::ops::RangeInclusive<f32>, schritt: f32, wert: f32, text: impl text::IntoFragment<'a>, neu: impl Fn(f32) -> Message + 'a) -> El<'a> { row![self.regler(bereich, schritt, wert, if self.eng { 130.0 } else { 190.0 }, neu), container(self.txt(text, 14.0).wrapping(text::Wrapping::None)).width(48).align_right(48)].spacing(10).align_y(Center).into() }
    /// Feld, das eine Liste öffnet
    pub fn wahl<'a>(&self, jetzt: impl text::IntoFragment<'a>, breite: impl Into<iced::Length>, v: Vec<Eintrag>) -> El<'a> { let f = self.f; let v = Arc::new(v); let i = row![container(self.txt(jetzt, 14.0).wrapping(text::Wrapping::None)).width(Fill).clip(true), zeichen::linie(zeichen::UNTEN, 15.0, f.matt)].spacing(8).align_y(Center); self.halt(i, move |z| Aussehen { grund: if z.drueber { misch(f.feld, f.sanft, 0.6) } else { f.feld }, linie: f.linie, text: f.text, radius: 9.0 }).druck_mit(move |r| Message::Liste(v.clone(), r)).breite(breite).hoehe(Shrink).rand([8, 12]).into() }
    fn knopf_art<'a>(&self, i: El<'a>, m: Option<Message>, (g, l): (Color, Color)) -> Halt<'a, Message> { let f = self.f; let a = if m.is_some() { 1.0 } else { 0.45 }; self.halt(i, move |z| Aussehen { grund: deck(if z.gedrueckt { misch(g, f.akzent, 0.18) } else if z.drueber { misch(g, if g == f.akzent { f.text } else { f.akzent }, 0.1) } else { g }, a), linie: deck(l, a), text: f.text, radius: 9.0 }).druck_vielleicht(m).rand([8, 16]) }
    fn wort<'a>(&self, s: impl text::IntoFragment<'a>, c: Color, an: bool) -> El<'a> { text(s).size(stil::px(14.0)).font(mittel()).color(deck(c, if an { 1.0 } else { 0.45 })).wrapping(text::Wrapping::None).into() }
    pub fn knopf<'a>(&self, s: &'static str, m: impl Into<Option<Message>>) -> El<'a> { let m = m.into(); let w = self.wort(t(s), self.f.text, m.is_some()); self.knopf_art(w, m, (self.f.karte, self.f.linie)).into() }
    pub fn haupt<'a>(&self, s: &'static str, m: impl Into<Option<Message>>) -> El<'a> { let m = m.into(); let w = self.wort(t(s), self.f.auf, m.is_some()); self.knopf_art(w, m, (self.f.akzent, Color::TRANSPARENT)).into() }
    pub fn gefahr<'a>(&self, s: &'static str, m: impl Into<Option<Message>>) -> El<'a> { let m = m.into(); let w = self.wort(t(s), self.f.gefahr, m.is_some()); self.knopf_art(w, m, (self.f.karte, self.f.linie)).into() }
    /// Knopf mit Zeichen vor dem Text
    pub fn knopf_mit<'a>(&self, z: &'static str, s: impl text::IntoFragment<'a>, m: impl Into<Option<Message>>) -> El<'a> { let m = m.into(); let an = m.is_some(); let i = row![zeichen::linie(z, 16.0, deck(self.f.matt, if an { 1.0 } else { 0.45 })), self.wort(s, self.f.text, an)].spacing(8).align_y(Center); self.knopf_art(i.into(), m, (self.f.karte, self.f.linie)).rand([8, 13]).into() }
    /// Knopf nur mit Zeichen, der Name steht im Hinweis
    pub fn zeichenknopf<'a>(&self, z: &'static str, name: impl text::IntoFragment<'a>, m: impl Into<Option<Message>>) -> El<'a> { self.zeichenknopf_an(z, name, false, m) }
    pub fn zeichenknopf_an<'a>(&self, z: &'static str, name: impl text::IntoFragment<'a>, gewaehlt: bool, m: impl Into<Option<Message>>) -> El<'a> { let f = self.f; let m = m.into(); let c = deck(if gewaehlt { f.akzent } else { f.text }, if m.is_some() { 1.0 } else { 0.35 }); let h = self.halt(container(zeichen::linie(z, 18.0, c)).center(34), move |z| Aussehen { grund: if gewaehlt || z.gedrueckt { f.sanft } else if z.drueber { deck(f.sanft, 0.7) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 9.0 }).druck_vielleicht(m); self.hinweis_an(h, name) }
    pub fn hinweis_an<'a>(&self, e: impl Into<El<'a>>, name: impl text::IntoFragment<'a>) -> El<'a> { let f = self.f; if !self.an { return e.into() } tooltip(e, container(self.txt(name, 12.5)).padding([5, 10]).style(move |_| container::Style { border: iced::Border { color: f.linie, width: 1.0, radius: 8.0.into() }, ..stil::schwebend(f) }), tooltip::Position::Bottom).gap(6).delay(std::time::Duration::from_millis(500)).into() }
    /// Mehrere Möglichkeiten nebeneinander; mit den Pfeiltasten umschalten
    pub fn segmente<'a>(&self, v: Vec<(&'static str, Message)>, aktiv: usize) -> El<'a> {
        let f = self.f; let n = v.len(); let l = aktiv.checked_sub(1).map(|i| v[i].1.clone()); let r = (aktiv + 1 < n).then(|| v[aktiv + 1].1.clone()); let mut z = Row::new().spacing(2);
        for (i, (s, m)) in v.into_iter().enumerate() { let an = aktiv == i; z = z.push(self.halt(text(t(s)).size(stil::px(13.5)).font(mittel()).color(if an { f.auf } else { f.text }).wrapping(text::Wrapping::None), move |z| Aussehen { grund: if an { f.akzent } else if z.drueber { misch(f.feld, f.sanft, 0.9) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 7.0 }).fokus(false).druck(m).rand([6, if self.eng { 8 } else { 12 }])) }
        self.halt(z, move |_| Aussehen { grund: f.feld, linie: f.linie, text: f.text, radius: 10.0 }).ohne_maus().pfeile(l, r).rand(3).into()
    }
    /// Eingabefeld; `erstes` bekommt beim Öffnen den Fokus
    pub fn eingabe<'a>(&self, w: &str, platzhalter: &'static str, erstes: bool, geheim: bool, neu: impl Fn(String) -> Message + 'a) -> El<'a> { let e = text_input(t(platzhalter), w).on_input(neu).on_submit(Message::DialogOk).secure(geheim).size(stil::px(14.5)).padding([9, 12]).style(stil::eingabe(self.f)); (if erstes { e.id(EINGABE) } else { e }).into() }
    pub fn feld<'a>(&self, titel: &'static str, i: impl Into<El<'a>>) -> El<'a> { column![self.matt(t(titel), 12.5), i.into()].spacing(5).into() }
    pub fn hinweis<'a>(&self, s: impl text::IntoFragment<'a>) -> El<'a> { container(self.matt(s, 13.0)).padding([0, 4]).into() }
    pub fn fehler<'a>(&self, s: impl text::IntoFragment<'a>) -> El<'a> { row![zeichen::linie(zeichen::ACHTUNG, 17.0, self.f.gefahr), text(s).size(stil::px(13.5)).color(self.f.gefahr)].spacing(8).align_y(Center).into() }
    pub fn knoepfe<'a>(&self, v: Vec<El<'a>>) -> El<'a> { Row::with_children(v).spacing(8).align_y(Center).into() }
    pub fn symbol<'a>(&self, s: Symbol, px: f32) -> El<'a> { zeichen::bild(s, px, self.f.da) }
    /// Auswählbare Zeile mit Symbol
    pub fn listenzeile<'a>(&self, i: impl Into<El<'a>>, an: bool, m: Message) -> El<'a> { let f = self.f; self.halt(i, move |z| Aussehen { grund: if an { f.sanft } else if z.drueber { deck(f.sanft, 0.5) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 10.0 }).druck(m).breite(Fill).rand([8, 12]).into() }
}
pub const EINGABE: &str = "eingabe";
