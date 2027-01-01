// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeilen, Karten und Bedienelemente. Jede Zeile: links Name und kurze Erklärung, rechts genau ein Bedienelement.
use crate::{app::{Feld, Message, Regler}, halt::{Aussehen, HERVOR, Halt, Schalter}, stil::{self, Farben, halbfett, mittel, deck, misch}, t, zeichen};
use iced::{Alignment::Center, Color, Element, Fill, Shrink, widget::{Column, Row, column, container, row, slider, space, text}};
pub type El<'a> = Element<'a, Message>;

/// Baut die Teile einer Seite. `an` = bedienbar (nicht, solange ein Dialog darüber liegt)
#[derive(Clone, Copy)]
pub struct Bau { pub f: Farben, pub an: bool, pub tempo: f32, pub schmal: bool, /// So wenig Platz, dass breite Bedienelemente unter dem Text stehen
    pub eng: bool, /// Zeile, die nach der Suche kurz aufleuchtet
    pub hervor: Option<(&'static str, f32)> }
impl Bau {
    pub fn txt<'a>(&self, s: impl text::IntoFragment<'a>, px: f32) -> text::Text<'a> { text(s).size(stil::px(px)).color(self.f.text) }
    pub fn matt<'a>(&self, s: impl text::IntoFragment<'a>, px: f32) -> text::Text<'a> { text(s).size(stil::px(px)).color(self.f.matt) }
    fn halt<'a>(&self, i: impl Into<El<'a>>, stil: impl Fn(crate::halt::Zustand) -> Aussehen + 'a) -> Halt<'a, Message> { Halt::neu(i, stil, self.f.akzent).fokus(self.an) }
    pub fn zeile<'a>(&self, titel: &'static str, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>) -> El<'a> { self.zeile_mit(None, t(titel), unter, rechts, Some(titel)) }
    /// Für breite Bedienelemente (Segmente, Regler): bei wenig Platz darunter statt daneben
    pub fn zeile_breit<'a>(&self, titel: &'static str, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>) -> El<'a> {
        if !self.eng { return self.zeile(titel, unter, rechts) } let oben = self.zeile(titel, unter, space()); column![oben, container(rechts).padding(iced::Padding { left: 20.0, right: 20.0, bottom: 12.0, top: 0.0 })].into()
    }
    /// Überschrift einer Gruppe; leuchtet wie eine Zeile auf, wenn die Suche hierher führt
    pub fn ueberschrift<'a>(&self, titel: &'static str) -> El<'a> { let hell = self.hervor.filter(|h| h.0 == titel).map(|h| h.1); let c = deck(self.f.sanft, hell.unwrap_or(0.0)); let r = container(self.txt(t(titel), 14.0).font(halbfett())).padding([4, 8]).style(move |_| stil::voll(c, 8.0)); if hell.is_some() { r.id(HERVOR).into() } else { r.into() } }
    /// Mit Zeichen davor; `schluessel` ist der deutsche Titel für die Suche
    pub fn zeile_mit<'a>(&self, zeichen: Option<&'static str>, titel: impl text::IntoFragment<'a>, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>, schluessel: Option<&'static str>) -> El<'a> {
        let unter = unter.into_fragment(); let unter: Option<El> = (!unter.is_empty()).then(|| self.matt(unter, 13.0).into()); self.zeile_frei(zeichen, titel, unter, rechts, schluessel)
    }
    /// Mit farbigem Bild davor, zum Beispiel dem Symbol einer App
    pub fn zeile_bild<'a>(&self, bild: El<'a>, titel: impl text::IntoFragment<'a>, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>) -> El<'a> { self.zeile_bild_mit(bild, titel, unter, rechts, None) }
    /// Wie `zeile_bild`; `schluessel` ist der deutsche Titel für die Suche
    pub fn zeile_bild_mit<'a>(&self, bild: El<'a>, titel: impl text::IntoFragment<'a>, unter: impl text::IntoFragment<'a>, rechts: impl Into<El<'a>>, schluessel: Option<&'static str>) -> El<'a> {
        let unter = unter.into_fragment(); let unter: Option<El> = (!unter.is_empty()).then(|| self.matt(unter, 13.0).into()); let l = Column::new().spacing(2).push(self.txt(titel, 15.0).font(mittel())).push(unter);
        let hell = schluessel.zip(self.hervor).filter(|(a, b)| *a == b.0).map(|x| x.1.1); let c = deck(self.f.sanft, hell.unwrap_or(0.0));
        let r = container(row![bild, container(l).width(Fill), rechts.into()].spacing(14).align_y(Center)).padding([10, 20]).width(Fill).center_y(Shrink).style(move |_| stil::voll(c, 11.0)); if hell.is_some() { r.id(HERVOR).into() } else { r.into() }
    }
    /// Wie `zeile_mit`, unter dem Titel steht irgendein Teil
    pub fn zeile_frei<'a>(&self, zeichen: Option<&'static str>, titel: impl text::IntoFragment<'a>, unter: Option<El<'a>>, rechts: impl Into<El<'a>>, schluessel: Option<&'static str>) -> El<'a> {
        let l = Column::new().spacing(2).push(self.txt(titel, 15.0).font(mittel())).push(unter);
        let mut r = Row::new().spacing(14).align_y(Center); if let Some(z) = zeichen { r = r.push(zeichen::linie(z, 20.0, self.f.matt)) }
        let hell = schluessel.zip(self.hervor).filter(|(a, b)| *a == b.0).map(|x| x.1.1); let c = deck(self.f.sanft, hell.unwrap_or(0.0));
        let r = container(r.push(container(l).width(Fill)).push(rechts)).padding([10, 20]).width(Fill).center_y(Shrink).style(move |_| stil::voll(c, 11.0)); if hell.is_some() { r.id(HERVOR).into() } else { r.into() }
    }
    /// Ganze Zeile führt auf eine Unterseite
    pub fn geht_zu<'a>(&self, titel: &'static str, unter: impl text::IntoFragment<'a>, zeichen: &'static str, m: Message) -> El<'a> {
        let f = self.f; let i = row![zeichen::linie(zeichen, 20.0, f.matt), column![self.txt(t(titel), 15.0).font(mittel()), self.matt(unter, 13.0)].spacing(2).width(Fill), zeichen::linie(zeichen::RECHTS, 16.0, f.matt)].spacing(14).align_y(Center);
        self.halt(i, move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { deck(f.sanft, 0.5) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 11.0 }).druck(m).breite(Fill).rand([12, 20]).into()
    }
    /// Wie `geht_zu`, dazu rechts ein Schalter; `schluessel` ist der deutsche Titel für die Suche
    pub fn geht_zu_mit<'a>(&self, schluessel: &'static str, titel: impl text::IntoFragment<'a>, unter: impl text::IntoFragment<'a>, zeichen: &'static str, m: Message, rechts: Option<El<'a>>) -> El<'a> {
        let f = self.f; let art = move |z: crate::halt::Zustand| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { deck(f.sanft, 0.5) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 11.0 }; let hell = self.hervor.filter(|h| h.0 == schluessel).map(|h| h.1); let c = deck(f.sanft, hell.unwrap_or(0.0));
        let i = row![zeichen::linie(zeichen, 20.0, f.matt), column![self.txt(titel, 15.0).font(mittel()), self.matt(unter, 13.0)].spacing(2).width(Fill)].spacing(14).align_y(Center); let pfeil = self.halt(container(zeichen::linie(zeichen::RECHTS, 16.0, f.matt)).center(30), art).fokus(false).druck(m.clone());
        let r = container(Row::new().spacing(6).align_y(Center).push(self.halt(i, art).druck(m).breite(Fill).rand([12, 20])).push(rechts).push(pfeil)).padding(iced::Padding { right: 13.0, ..Default::default() }).width(Fill).style(move |_| stil::voll(c, 11.0)); if hell.is_some() { r.id(HERVOR).into() } else { r.into() }
    }
    pub fn karte<'a>(&self, zeilen: Vec<El<'a>>) -> El<'a> {
        let f = self.f; let mut c = Column::new().padding(1); for (i, z) in zeilen.into_iter().enumerate() { if i > 0 { c = c.push(container(space().width(Fill).height(1)).width(Fill).style(move |_| stil::voll(f.linie, 0.0))) } c = c.push(z) }
        container(c).width(Fill).style(move |_| stil::karte(f)).into()
    }
    /// Zeilen, die zu der darüber gehören: eingerückt und leicht getönt
    pub fn eingerueckt<'a>(&self, zeilen: Vec<El<'a>>) -> El<'a> {
        let f = self.f; let mut c = Column::new(); for (i, z) in zeilen.into_iter().enumerate() { if i > 0 { c = c.push(container(space().height(1)).width(Fill).style(move |_| stil::voll(f.linie, 0.0))) } c = c.push(z) }
        container(c).padding(iced::Padding { left: 56.0, ..Default::default() }).width(Fill).style(move |_| stil::voll(deck(f.sanft, 0.28), 0.0)).into()
    }
    pub fn gruppe<'a>(&self, titel: impl text::IntoFragment<'a>, zeilen: Vec<El<'a>>) -> El<'a> { column![container(self.txt(titel, 14.0).font(halbfett())).padding(iced::Padding { left: 4.0, ..Default::default() }), self.karte(zeilen)].spacing(8).into() }
    pub fn schalter<'a>(&self, an: bool, m: Message) -> El<'a> { self.halt(Schalter { an, farben: self.f, tempo: self.tempo }, |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: Color::BLACK, radius: 13.0 }).druck(m).into() }
    pub fn regler<'a>(&self, r: Regler, bereich: std::ops::RangeInclusive<f32>, schritt: f32, wert: f32, text: impl text::IntoFragment<'a>) -> El<'a> {
        let text = text.into_fragment(); let platz = match text.chars().count() { 0 => 0.0, 1..=6 => 54.0, _ => 76.0 }; let (u, o) = (*bereich.start(), *bereich.end()); let neu = move |v: f32| Message::Regler(r, v.clamp(u, o)); let s = slider(bereich, wert.clamp(u, o), neu).step(schritt).on_release(Message::ReglerLos(r)).style(stil::regler(self.f)).height(22).width(if self.schmal { 150.0 } else { 240.0 } + 54.0 - platz);
        let gross = ((o - u) / 20.0).max(schritt); let h = self.halt(s, |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: Color::BLACK, radius: 8.0 }).ohne_maus().pfeile(Some(Message::ReglerTaste(r, (wert - gross).clamp(u, o))), Some(Message::ReglerTaste(r, (wert + gross).clamp(u, o))));
        row![h, container(self.txt(text, 14.0).wrapping(text::Wrapping::None)).width(platz).align_right(platz)].spacing(12).align_y(Center).into()
    }
    /// Feld, das eine Liste öffnet
    pub fn wahl<'a>(&self, feld: Feld, jetzt: impl text::IntoFragment<'a>) -> El<'a> { self.wahl_in(feld, jetzt, (if self.schmal { 180.0 } else { 240.0 }).into()) }
    pub fn wahl_breit<'a>(&self, feld: Feld, jetzt: impl text::IntoFragment<'a>) -> El<'a> { self.wahl_in(feld, jetzt, Fill) }
    /// Mit dem Symbol der gewählten App
    pub fn wahl_app<'a>(&self, feld: Feld, bild: Option<El<'a>>, jetzt: impl text::IntoFragment<'a>) -> El<'a> { self.wahl_mit(feld, bild, jetzt, (if self.schmal { 180.0 } else { 240.0 }).into()) }
    fn wahl_in<'a>(&self, feld: Feld, jetzt: impl text::IntoFragment<'a>, breite: iced::Length) -> El<'a> { self.wahl_mit(feld, None, jetzt, breite) }
    fn wahl_mit<'a>(&self, feld: Feld, bild: Option<El<'a>>, jetzt: impl text::IntoFragment<'a>, breite: iced::Length) -> El<'a> {
        let eng = if bild.is_some() { 6 } else { 8 }; let f = self.f; let i = iced::widget::Row::new().push(bild).push(container(self.txt(jetzt, 14.5).wrapping(text::Wrapping::None)).width(Fill).clip(true)).push(zeichen::linie(zeichen::UNTEN, 16.0, f.matt)).spacing(8).align_y(Center);
        self.halt(i, move |z| Aussehen { grund: if z.drueber { misch(f.feld, f.sanft, 0.6) } else { f.feld }, linie: f.linie, text: f.text, radius: 9.0 }).druck_mit(move |r| Message::WahlAuf(feld.clone(), r)).breite(breite).hoehe(Shrink).rand([eng, 12]).into()
    }
    fn knopf_art<'a>(&self, s: impl text::IntoFragment<'a>, m: Option<Message>, farben: (Color, Color, Color)) -> Halt<'a, Message> {
        let (g, l, c) = farben; let f = self.f; let a = if m.is_some() { 1.0 } else { 0.45 };
        let i = text(s).size(stil::px(14.5)).font(mittel()).color(deck(c, a)).wrapping(text::Wrapping::None);
        self.halt(i, move |z| Aussehen { grund: deck(if z.gedrueckt { misch(g, f.akzent, 0.18) } else if z.drueber { misch(g, if g == f.akzent { f.text } else { f.akzent }, 0.1) } else { g }, a), linie: deck(l, a), text: c, radius: 9.0 }).druck_vielleicht(m).rand([8, 16])
    }
    pub fn knopf<'a>(&self, s: &'static str, m: Message) -> El<'a> { self.knopf_art(t(s), Some(m), (self.f.karte, self.f.linie, self.f.text)).into() }
    /// Knopf mit Zeichen hinter dem Text (auf- und zuklappen)
    pub fn knopf_mit<'a>(&self, s: &'static str, z: &'static str, m: Message) -> El<'a> {
        let f = self.f; let i = row![text(t(s)).size(stil::px(14.5)).font(mittel()).color(f.text).wrapping(text::Wrapping::None), zeichen::linie(z, 15.0, f.matt)].spacing(8).align_y(Center);
        self.halt(i, move |z| Aussehen { grund: if z.gedrueckt { misch(f.karte, f.akzent, 0.18) } else if z.drueber { misch(f.karte, f.akzent, 0.1) } else { f.karte }, linie: f.linie, text: f.text, radius: 9.0 }).druck(m).rand([8, 14]).into()
    }
    /// Sieht aus wie ein Knopf, solange etwas läuft
    pub fn still<'a>(&self, s: &'static str) -> El<'a> { self.knopf_art(t(s), None, (self.f.karte, self.f.linie, self.f.text)).into() }
    pub fn haupt<'a>(&self, s: &'static str, m: Option<Message>) -> El<'a> { self.knopf_art(t(s), m, (self.f.akzent, Color::TRANSPARENT, self.f.auf)).into() }
    pub fn gefahr<'a>(&self, s: &'static str, m: Message) -> El<'a> { self.knopf_art(t(s), Some(m), (self.f.karte, self.f.linie, self.f.gefahr)).into() }
    /// Runder Knopf nur mit Zeichen
    pub fn zeichenknopf<'a>(&self, z: &'static str, m: Message) -> El<'a> { let f = self.f; self.halt(container(zeichen::linie(z, 18.0, f.text)).center(34), move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { deck(f.sanft, 0.7) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 9.0 }).druck(m).into() }
    /// Zwei bis fünf Möglichkeiten nebeneinander; mit den Pfeiltasten umschalten
    pub fn segmente<'a>(&self, v: Vec<(&'static str, Message)>, aktiv: Option<usize>) -> El<'a> {
        let f = self.f; let n = v.len(); let bei = |i: Option<usize>| i.and_then(|i| v.get(i)).map(|x| x.1.clone()); let (l, r) = (bei(aktiv.and_then(|a| a.checked_sub(1))), bei(Some(aktiv.map_or(0, |a| a + 1)).filter(|a| *a < n)));
        let mut z = Row::new().spacing(2); for (i, (s, m)) in v.into_iter().enumerate() { let an = aktiv == Some(i);
            z = z.push(self.halt(text(t(s)).size(stil::px(14.0)).font(mittel()).color(if an { f.auf } else { f.text }).wrapping(text::Wrapping::None), move |z| Aussehen { grund: if an { f.akzent } else if z.drueber { misch(f.feld, f.sanft, 0.9) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 7.0 }).fokus(false).druck(m).rand([6, if self.schmal { 9 } else { 14 }])) }
        self.halt(z, move |_| Aussehen { grund: f.feld, linie: f.linie, text: f.text, radius: 10.0 }).ohne_maus().pfeile(l, r).rand(3).into()
    }
    /// Wert mit Minus und Plus; mit den Pfeiltasten verstellen. `None`: Grenze erreicht
    pub fn schrittwerk<'a>(&self, wert: impl text::IntoFragment<'a>, weniger: Option<Message>, mehr: Option<Message>) -> El<'a> {
        let f = self.f; let k = |z: &'static str, m: Option<Message>| { let c = deck(f.text, if m.is_some() { 1.0 } else { 0.35 }); self.halt(container(zeichen::linie(z, 15.0, c)).center(28), move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { misch(f.feld, f.sanft, 0.9) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 7.0 }).fokus(false).druck_vielleicht(m) };
        let i = row![k(zeichen::MINUS, weniger.clone()), container(self.txt(wert, 14.0).wrapping(text::Wrapping::None)).center_x(50), k(zeichen::PLUS, mehr.clone())].align_y(Center);
        self.halt(i, move |_| Aussehen { grund: f.feld, linie: f.linie, text: f.text, radius: 10.0 }).ohne_maus().pfeile(weniger, mehr).rand(3).into()
    }
    /// Wie `schrittwerk`, die Zahl lässt sich auch eintippen
    pub fn schrittfeld<'a>(&self, wert: &str, weniger: Option<Message>, mehr: Option<Message>, neu: fn(Option<String>) -> Message) -> El<'a> {
        let f = self.f; let k = |z: &'static str, m: Option<Message>| { let c = deck(f.text, if m.is_some() { 1.0 } else { 0.35 }); self.halt(container(zeichen::linie(z, 15.0, c)).center(28), move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { misch(f.feld, f.sanft, 0.9) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 7.0 }).fokus(false).druck_vielleicht(m) };
        let mut e = iced::widget::text_input("", wert).size(stil::px(14.0)).padding([5, 4]).width(50).align_x(Center).style(move |t, s| iced::widget::text_input::Style { background: Color::TRANSPARENT.into(), border: iced::Border { color: if matches!(s, iced::widget::text_input::Status::Focused { .. }) { f.akzent } else { Color::TRANSPARENT }, width: 1.5, radius: 7.0.into() }, ..stil::eingabe(f)(t, s) }); if self.an { e = e.on_input(move |s| neu(Some(s))).on_submit(neu(None)) }
        container(row![k(zeichen::MINUS, weniger), e, k(zeichen::PLUS, mehr)].align_y(Center)).padding(3).style(move |_| container::Style { background: Some(f.feld.into()), border: iced::Border { color: f.linie, width: 1.0, radius: 10.0.into() }, ..Default::default() }).into()
    }
    /// Zustand mit farbigem Punkt
    pub fn stand<'a>(&self, gut: bool, s: impl text::IntoFragment<'a>) -> El<'a> { let c = if gut { self.f.gut } else { self.f.matt }; row![container(space().width(8).height(8)).style(move |_| stil::voll(c, 4.0)), text(s).size(stil::px(14.0)).color(c).font(mittel())].spacing(8).align_y(Center).into() }
    pub fn hinweis<'a>(&self, s: impl text::IntoFragment<'a>) -> El<'a> { container(self.matt(s, 13.0)).padding([0, 4]).into() }
    pub fn knoepfe<'a>(&self, v: Vec<El<'a>>) -> El<'a> { Row::with_children(v).spacing(8).align_y(Center).into() }
    /// Farbiges Symbol eines Bereichs
    pub fn kachel<'a>(&self, s: crate::daten::Seite, px: f32) -> El<'a> { zeichen::bild(s, px, self.f.da) }
}
