// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bausteine und Rahmen des Fensters; die Seiten stehen in `seiten.rs`
use crate::{app::{Auftrag, Dialog, INHALT, Laden, Laeuft, Message, SUCHFELD, Seite, Tun}, bewegung, bild, stil::{self, FETT, Farben, MITTEL, f, fa, sichtbar}, zeichen};
use iced::{Alignment, Background, Border, Element, Font, Length::{self, Fill, Shrink}, Padding, widget::{Space, button, column, container, image, mouse_area, opaque, row, scrollable, space, stack, text, text_input}};
use kern::{datei::{Datei, Dateiart, Fehler}, flatpak::Rechte, auftrag::{Art, Grund, Plan, Schritt}, auswahl, katalog::{App, Format}, sprache::{t, tf}, text::{groesse, kuerzen}};

pub type El<'a> = Element<'a, Message>;

pub fn txt<'a>(s: impl text::IntoFragment<'a>, g: f32, c: u32, schrift: Font) -> El<'a> { text(s).size(stil::px(g)).font(schrift).color(f(c)).into() }
/// Eine Zeile, die nie umbricht (abgeschnitten wird vorher nach Zeichen)
pub fn einzeilig<'a>(s: impl text::IntoFragment<'a>, g: f32, c: u32, schrift: Font) -> El<'a> { text(s).size(stil::px(g)).font(schrift).color(f(c)).wrapping(text::Wrapping::None).into() }
pub fn zeichnung<'a>(pfad: &'static str, farbe: u32, px: u32, dicke: f32) -> El<'a> { image(bild::linie(pfad, farbe, px, dicke)).width(px as f32).height(px as f32).opacity(sichtbar()).into() }
pub fn luft<'a>(h: f32) -> El<'a> { Space::new().height(h).into() }
pub fn ueberschrift<'a>(p: Farben, s: &'a str) -> El<'a> { txt(s, 20.0, p.text, *FETT) }

fn beschriftet<'a>(s: &'a str, g: f32) -> El<'a> { container(text(s).size(stil::px(g)).font(*FETT).wrapping(text::Wrapping::None)).center_y(Fill).into() }
pub fn knopf<'a>(s: &'a str, stil: Box<dyn Fn(&iced::Theme, button::Status) -> button::Style>, m: Option<Message>) -> El<'a> { button(beschriftet(s, 15.0)).height(40.0).padding([0.0, 20.0]).style(stil).on_press_maybe(m).into() }
pub fn klein<'a>(s: &'a str, stil: Box<dyn Fn(&iced::Theme, button::Status) -> button::Style>, m: Message) -> El<'a> { button(beschriftet(s, 14.0)).height(34.0).padding([0.0, 14.0]).style(stil).on_press(m).into() }

/// Symbol einer App; ohne Bild ihr Anfangsbuchstabe auf einer farbigen Kachel
pub fn symbol<'a>(l: &'a Laden, id: &str, name: &str, px: f32) -> El<'a> {
    let quelle = if px > 60.0 { 176 } else { l.logo_px() };
    let gut = |q: u32| l.symbole.get(&(id.to_string(), q)).cloned().flatten();
    if let Some(h) = gut(quelle).or_else(|| gut(272 - quelle)) { return image(h).width(px).height(px).content_fit(iced::ContentFit::Contain).opacity(sichtbar()).into() }
    // Das Logo ist gleich da: solange eine ruhige Fläche statt eines falschen Zeichens
    if l.laedt.contains(id) { return container(Space::new()).width(px).height(px).style(stil::flaeche(l.p.sanft, px * 0.24)).into() }
    let b: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    container(txt(b, px * 0.5, 0xFFFFFF, *FETT)).center(px).style(stil::kachel(zeichen::kachel(id), px)).into()
}
pub fn format_name(x: Format) -> &'static str { match x { Format::Sui => "SuisseTux", Format::Paket => t("Systempaket"), Format::Flatpak => "Flatpak", Format::AppImage => "AppImage" } }
pub fn format_farbe(p: Farben, x: Format) -> u32 {
    match (x, p.dunkel) { (Format::Sui, false) => 0xB3261E, (Format::Sui, true) => 0xFF9A9F, (Format::Paket, false) => 0x0B5FCC, (Format::Paket, true) => 0x8CC2FF, (Format::Flatpak, false) => 0x6D28D9, (Format::Flatpak, true) => 0xC9B0FF, (Format::AppImage, false) => 0xB45309, (Format::AppImage, true) => 0xFFC078 }
}
/// Paketformat als farbiges Schildchen, daneben die Version
pub fn schild<'a>(p: Farben, x: Format, version: &str, g: f32) -> El<'a> {
    let c = format_farbe(p, x);
    let h = fa(c, if p.dunkel { 0.18 } else { 0.10 });
    let s = container(einzeilig(format_name(x), g, c, *FETT)).padding([2.0, 7.0]).style(move |_| container::Style { background: Some(h.into()), border: Border { radius: 6.0.into(), ..Default::default() }, ..Default::default() });
    let v = kern::version::kurz(version);
    // Bei Eigenem genügt der Tag, die Uhrzeit des Baus sagt niemandem etwas
    if v.is_empty() { s.into() } else { row![s, einzeilig(if x == Format::Sui { v.chars().take(12).collect() } else { kuerzen(&v, 14) }, g, p.matt, *stil::SCHRIFT)].spacing(7).align_y(Alignment::Center).into() }
}

pub fn schritt_text(l: &Laeuft) -> String {
    let p = l.anteil.map(|a| format!(" {} %", (a.clamp(0.0, 1.0) * 100.0).round() as u32)).unwrap_or_default();
    match l.schritt {
        Schritt::Warten => t("Wartet auf ein anderes Programm …").into(), Schritt::Reparieren => t("Ein früherer Vorgang wird fertiggestellt …").into(), Schritt::Quellen => t("Paketlisten werden geladen …").into(),
        Schritt::Pruefen => t("Wird vorbereitet …").into(), Schritt::Ruhe => t("Wird abgebrochen …").into(),
        Schritt::Laden if l.auftrag.art() == Art::Entfernen => t("Wird deinstalliert …").into(),
        Schritt::Laden if matches!(l.auftrag.tun, Tun::Firmware(_)) => format!("{}{p}", t("Wird eingespielt")),
        Schritt::Laden => format!("{}{p}", t("Wird geladen")), Schritt::Einrichten if l.auftrag.art() == Art::Entfernen => format!("{}{p}", t("Wird entfernt")), Schritt::Einrichten => format!("{}{p}", t("Wird eingerichtet")),
    }
}

/// Der eine passende Knopf auf einer Karte
pub fn tat<'a>(l: &'a Laden, a: &'a App) -> El<'a> {
    let p = l.p;
    if let Some(x) = l.auftrag_zu(&a.id) { return column![einzeilig(x.anteil.map(|a| format!("{} %", (a * 100.0).round() as u32)).unwrap_or_else(|| "…".into()), 13.0, p.matt, *MITTEL), l.balken(x, Length::Fixed(84.0))].spacing(6).align_x(Alignment::End).into() }
    if l.wartet(&a.id) { return einzeilig(t("Wartet …"), 13.0, p.matt, *MITTEL) }
    match a.installiert() {
        Some(x) if x.oeffenbar() => klein(t("Öffnen"), stil::neben(p), Message::Oeffnen(a.id.clone())),
        Some(_) => einzeilig(t("Installiert"), 13.0, p.matt, *MITTEL),
        None => klein(t("Installieren"), stil::haupt(p), Message::Installieren(a.id.clone())),
    }
}
/// Karte wie im Entwurf: Symbol, Name, Kurztext, darunter Format und Version
pub fn karte<'a>(l: &'a Laden, a: &'a App, breite: f32) -> El<'a> {
    let p = l.p;
    // Platz für Text in Zeichen, damit nichts mitten im Wort abgeschnitten wird
    // «Öffnen» ist schmaler als «Installieren»: Der Platz gehört dem Namen
    let knopf = if a.installiert().is_some_and(|x| x.oeffenbar()) && l.auftrag_zu(&a.id).is_none() { t("Öffnen").chars().count() as f32 * 7.0 + 26.0 } else { 104.0 };
    let zeichen = ((breite - 16.0 - 44.0 - 14.0 - 12.0 - knopf - 16.0) / 6.6).max(12.0) as usize;
    let x = a.haupt();
    let mitte = column![einzeilig(kuerzen(&a.name, (zeichen as f32 * 0.92) as usize), 15.0, p.text, *FETT), container(txt(kern::text::kuerzen_wort(&a.kurz, (zeichen as f32 * 2.0) as usize), 13.0, p.matt, *stil::SCHRIFT)).max_height(34.0).clip(true)].push(x.map(|x| container(schild(p, x.format, x.installiert.as_deref().unwrap_or(&x.version), 12.0)).padding(Padding::ZERO.top(3.0)))).spacing(2).width(Fill).clip(true);
    let inhalt = row![symbol(l, &a.id, &a.name, 44.0), mitte, tat(l, a)].spacing(14).align_y(Alignment::Center).height(Fill);
    button(inhalt).padding([0.0, 16.0]).height(100.0).width(Fill).style(stil::kartenknopf(p)).on_press(Message::Zu(Seite::App(a.id.clone()))).into()
}
/// Gleich breite Spalten; die letzte Reihe wird aufgefüllt
pub fn raster<'a>(v: Vec<El<'a>>, spalten: usize) -> El<'a> {
    let (mut c, mut z) = (column![].spacing(12), v.into_iter().peekable());
    while z.peek().is_some() {
        let mut r = row![].spacing(12);
        for _ in 0..spalten { r = r.push(z.next().unwrap_or_else(|| space::horizontal().into())) }
        c = c.push(r);
    }
    c.into()
}
pub fn karten<'a>(l: &'a Laden, v: impl IntoIterator<Item = &'a App>) -> El<'a> {
    let (n, b) = (l.spalten(), l.innen());
    let w = (b - 12.0 * (n as f32 - 1.0)) / n as f32;
    raster(v.into_iter().map(|a| karte(l, a, w)).collect(), n)
}
/// Zeilen in einer Karte, getrennt durch Linien
pub fn block<'a>(p: Farben, v: Vec<El<'a>>) -> El<'a> {
    let mut c = column![];
    for (i, e) in v.into_iter().enumerate() {
        if i > 0 { c = c.push(container(Space::new()).width(Fill).height(1.0).style(stil::flaeche(p.linie, 0.0))) }
        c = c.push(e);
    }
    container(c).width(Fill).padding(1).style(stil::karte(p)).into()
}
/// Zeile mit rundem Zeichen: grün gut, orange Vorsicht, grau nur zur Kenntnis
pub fn punkt<'a>(p: Farben, gut: Option<bool>, titel: String, s: String) -> El<'a> {
    let (z, b) = match gut { Some(true) => (zeichen::HAKEN, p.gut), Some(false) => (zeichen::ACHTUNG, if p.dunkel { 0x9A5B00 } else { p.warn }), None => (zeichen::INFO, 0x475569) };
    row![container(zeichnung(z, 0xFFFFFF, 14, 2.6)).center(26.0).style(stil::flaeche(b, 13.0)), column![txt(titel, 15.0, p.text, *FETT)].push((!s.is_empty()).then(|| txt(s, 14.0, p.matt, *stil::SCHRIFT))).spacing(2).width(Fill)].spacing(14).into()
}
/// Worauf eine Flatpak-App zugreifen darf
pub fn rechte<'a>(p: Farben, r: &Rechte) -> El<'a> {
    let mut w: Vec<&str> = Vec::new();
    if r.netz { w.push(t("Internet")) }
    if r.alle_dateien { w.push(t("alle Ihre Dateien")) } else if r.ordner { w.push(t("einzelne Ordner")) }
    if r.geraete { w.push(t("alle Geräte")) }
    if w.is_empty() { punkt(p, Some(true), t("Läuft abgeschottet").into(), t("Kein Zugriff auf Internet, Dateien und Geräte").into()) } else { punkt(p, if r.alle_dateien { Some(false) } else { None }, t("Läuft abgeschottet, darf aber zugreifen auf:").into(), w.join(", ")) }
}
/// Hinweisfläche in sanftem Blau
pub fn hinweis<'a>(p: Farben, pfad: &'static str, titel: String, s: String, dazu: Option<El<'a>>) -> El<'a> {
    container(row![zeichnung(pfad, p.text, 24, 2.0), column![txt(titel, 15.0, p.text, *FETT), txt(s, 14.0, p.text, *stil::SCHRIFT)].spacing(3).width(Fill)].push(dazu).spacing(20).align_y(Alignment::Center)).padding([16.0, 22.0]).width(Fill).style(stil::flaeche(p.sanft, 12.0)).into()
}

impl Laden {
    pub fn schmal(&self) -> bool { self.breite < 900.0 }
    fn rand(&self) -> f32 { if self.schmal() { 22.0 } else { 40.0 } }
    /// Breite des Inhalts ohne Seitenleiste und Rand
    pub fn innen(&self) -> f32 { (self.breite - if self.schmal() { 64.0 } else { 220.0 } - 2.0 * self.rand()).clamp(300.0, 1360.0) }
    pub fn spalten(&self) -> usize { ((self.innen() + 12.0) / 340.0).floor().clamp(1.0, 4.0) as usize }

    pub fn view(&self, _: iced::window::Id) -> El<'_> { self.ansicht() }
    pub fn ansicht(&self) -> El<'_> {
        let p = self.p;
        let grund = p.grund;
        let seite = container(container(self.seite()).width(self.innen())).center_x(Fill).padding(Padding { top: 24.0, bottom: 40.0, left: self.rand(), right: self.rand() });
        // Die Seite erscheint beim Wechsel weich und gleitet dabei ein kleines Stück nach oben
        let rollen = bewegung::seite(scrollable(self.seite_auf(seite.into())).id(INHALT).width(Fill).height(Fill).style(stil::rollen(p)), self.aussehen.tempo, &self.rollstand, self.seite_seit());
        // Auf jeder Seite am gleichen Ort: zurück und suchen
        let kopf = row![self.zurueck(), self.suchfeld()].spacing(12);
        let rechts = column![container(container(kopf).width(self.innen())).center_x(Fill).padding(Padding { top: 24.0, bottom: 0.0, left: self.rand(), right: self.rand() }), rollen];
        let mut s = stack![row![self.leiste(), rechts.width(Fill)]].width(Fill).height(Fill);
        if let Some(m) = &self.meldung {
            let (pf, c) = if m.gut { (zeichen::HAKEN, p.gut) } else { (zeichen::INFO, p.warn) };
            let k = container(row![container(zeichnung(pf, if m.gut || !p.dunkel { 0xFFFFFF } else { p.auf }, 14, 3.0)).center(26.0).style(stil::flaeche(c, 13.0)), container(txt(m.text.as_str(), 15.0, p.text, *MITTEL)).max_width(520.0)].spacing(14).align_y(Alignment::Center)).padding([14.0, 20.0]).style(stil::schwebend(p));
            s = s.push(container(k).align_x(iced::alignment::Horizontal::Center).align_y(iced::alignment::Vertical::Bottom).width(Fill).height(Fill).padding(26));
        }
        if let Some(e) = self.foto_ansicht() { s = s.push(e) }
        if let Some(d) = &self.dialog { s = s.push(stil::mit_deckkraft(self.dialog_da(), || self.dialog_ansicht(d))) }
        let ganz = container(s).width(Fill).height(Fill).style(move |_| container::Style { background: Some(Background::Color(f(grund))), ..Default::default() });
        auffrischen::auffrischen(ganz, t("Ansicht aktualisieren"), auffrischen::Farben { karte: f(p.karte), linie: f(p.linie), text: f(p.text), matt: f(p.matt), sanft: f(p.sanft) }, stil::px(14.0), Message::Neu)
    }
    pub fn balken<'a>(&self, l: &Laeuft, breite: Length) -> El<'a> { bewegung::balken(self.p, l.anteil, breite, self.aussehen.tempo) }
    /// Rollbarer Bereich in einem Dialog
    fn rollbar<'a>(&self, e: impl Into<El<'a>>) -> El<'a> { bewegung::rollen(scrollable(e.into()).style(stil::rollen(self.p)), self.aussehen.tempo) }

    /// So heisst eine besuchte Stelle
    fn stelle_name(&self, s: &Seite) -> String {
        match s {
            Seite::Entdecken => t("Entdecken").into(), Seite::Kategorien => t("Kategorien").into(), Seite::Bereich(b) => t(b.name()).into(), Seite::Sui => "SuisseTux".into(), Seite::Extras => t("Freiwillige Extras").into(), Seite::Suche => t("Suche").into(),
            Seite::App(i) => self.app(i).map_or_else(|| "App".into(), |a| kuerzen(&a.name, 40).to_string()), Seite::Installiert => t("Installiert").into(), Seite::Updates => t("Updates").into(), Seite::Quellen => t("Quellen").into(),
        }
    }
    /// Zurück zur letzten Stelle; matt, solange es keine gibt
    fn zurueck(&self) -> El<'_> {
        let p = self.p;
        let von = self.verlauf.last();
        let farbe = if von.is_some() { p.text } else { stil::blass(p) };
        let pfeil = zeichnung(zeichen::ZURUECK, farbe, 20, 2.2);
        let schmal = self.schmal();
        let inhalt: El<'_> = if schmal { container(pfeil).center(Fill).into() } else { container(row![pfeil, einzeilig(t("Zurück"), 15.0, farbe, *FETT)].spacing(8).align_y(Alignment::Center)).center_y(Fill).into() };
        let k = button(inhalt).height(46.0).width(if schmal { Length::Fixed(46.0) } else { Shrink }).padding(if schmal { Padding::ZERO } else { Padding { left: 13.0, right: 18.0, ..Padding::ZERO } }).style(stil::zurueck(p)).on_press_maybe(von.map(|_| Message::Zurueck));
        let Some(z) = von else { return k.into() };
        let wohin = tf("Zurück zu „{}“", &self.stelle_name(&z.seite));
        iced::widget::tooltip(k, container(einzeilig(wohin, 13.0, p.text, *MITTEL)).padding([6.0, 10.0]).style(stil::schwebend(p)), iced::widget::tooltip::Position::Bottom).gap(6).into()
    }
    fn suchfeld(&self) -> El<'_> {
        let p = self.p;
        let feld = text_input(t("Apps suchen"), &self.frage).id(SUCHFELD).on_input(Message::Suchen).size(stil::px(16.0)).padding(Padding::from([12.0, 0.0])).style(stil::eingabe(p)).width(Fill);
        let mut r = row![zeichnung(zeichen::LUPE, p.matt, 20, 2.2), feld].spacing(12).align_y(Alignment::Center);
        if !self.frage.is_empty() { r = r.push(button(container(zeichnung(zeichen::ZU, p.matt, 16, 2.2)).center(30.0)).padding(0).style(stil::still(p, false, 8.0)).on_press(Message::SucheLeeren)) }
        // Akzentlinie unten: die Karte liegt zwei Punkte höher als die blaue Fläche darunter
        container(container(r).height(44.0).padding([0.0, 16.0]).style(stil::karte(p)).center_y(44.0)).width(Fill).padding(Padding::ZERO.bottom(2.0)).style(stil::flaeche(p.akzent, 12.0)).into()
    }

    fn leiste(&self) -> El<'_> {
        let p = self.p;
        let schmal = self.schmal();
        let zahl = self.neues.as_ref().map_or(0, |n| n.zahl());
        let punkt = |s: Seite, pfad: &'static str, name: &'static str, aktiv: bool| -> El<'_> {
            let i = zeichnung(pfad, p.text, 19, 2.0);
            let marke = (matches!(s, Seite::Updates) && zahl > 0).then(|| container(einzeilig(if zahl > 99 { "99+".into() } else { zahl.to_string() }, 13.0, p.auf, *FETT)).center_y(22.0).center_x(Shrink).padding([0.0, if zahl > 9 { 7.0 } else { 7.5 }]).style(stil::flaeche(p.akzent, 11.0)));
            let inhalt: El<'_> = if schmal {
                let m: Option<El<'_>> = marke.map(|_| container(container(Space::new()).width(9.0).height(9.0).style(stil::flaeche(p.akzent, 4.5))).align_x(iced::alignment::Horizontal::Right).width(Fill).padding(Padding::ZERO.top(8.0)).into());
                stack![container(i).center(Fill)].push(m).into()
            } else { row![row![i, einzeilig(name, 15.0, p.text, if aktiv { *FETT } else { *stil::SCHRIFT })].spacing(13).width(Fill).align_y(Alignment::Center)].push(marke).spacing(6).align_y(Alignment::Center).height(Fill).into() };
            button(inhalt).height(44.0).width(Fill).padding(if schmal { [0.0, 8.0] } else { [0.0, 11.0] }).style(stil::still(p, aktiv, 8.0)).on_press(Message::Zu(s)).into()
        };
        let von = self.leistenpunkt();
        let mut c = column![
            punkt(Seite::Entdecken, zeichen::STERN, t("Entdecken"), matches!(von, Seite::Entdecken | Seite::Suche)),
            punkt(Seite::Kategorien, zeichen::KACHELN, t("Kategorien"), matches!(von, Seite::Kategorien)),
            punkt(Seite::Sui, zeichen::PINGUIN, "SuisseTux", *von == Seite::Sui),
            punkt(Seite::Installiert, zeichen::HAKEN, t("Installiert"), *von == Seite::Installiert),
            punkt(Seite::Updates, zeichen::PFEIL_HOCH, t("Updates"), *von == Seite::Updates),
            punkt(Seite::Quellen, zeichen::SCHILD, t("Quellen"), *von == Seite::Quellen),
            space::vertical(),
        ].spacing(4);
        if let Some(l) = &self.laeuft { c = c.push(if schmal { self.arbeit_schmal(l) } else { self.arbeit(l) }) }
        let i = zeichnung(zeichen::INFO, p.matt, 18, 2.0); let ueber: El<'_> = if schmal { container(i).center(Fill).into() } else { row![i, einzeilig(herkunft::ueber("suisoftware", kern::sprache::kuerzel()), 14.0, p.matt, *stil::SCHRIFT)].spacing(13).align_y(Alignment::Center).height(Fill).into() };
        c = c.push(button(ueber).height(38.0).width(Fill).padding(if schmal { [0.0, 8.0] } else { [0.0, 11.0] }).style(stil::still(p, false, 8.0)).on_press(Message::Ueber));
        let (k, li) = (f(p.karte), p.linie);
        row![container(c).width(if schmal { 63.0 } else { 219.0 }).height(Fill).padding(Padding { top: 22.0, bottom: 14.0, left: if schmal { 8.0 } else { 12.0 }, right: if schmal { 8.0 } else { 12.0 } }).style(move |_| container::Style { background: Some(k.into()), ..Default::default() }),
            container(Space::new()).width(1.0).height(Fill).style(stil::flaeche(li, 0.0))].into()
    }
    /// Unten links: was gerade läuft
    fn arbeit<'a>(&'a self, l: &'a Laeuft) -> El<'a> {
        let p = self.p;
        let titel = if l.auftrag.titel.is_empty() { t("Updates") } else { l.auftrag.titel.as_str() };
        let app = l.auftrag.app.as_deref().and_then(|i| self.app(i));
        let name = einzeilig(kuerzen(titel, if app.is_some() { 17 } else { 22 }), 14.0, p.text, *FETT);
        let kopf: El<'a> = match app { Some(a) => row![symbol(self, &a.id, &a.name, 26.0), name].spacing(9).align_y(Alignment::Center).into(), None => name };
        let mut c = column![kopf, txt(schritt_text(l), 13.0, p.matt, *stil::SCHRIFT), self.balken(l, Fill)].spacing(7);
        if l.abbrechbar { c = c.push(button(txt(t("Abbrechen"), 13.0, p.akzent, *FETT)).padding([3.0, 0.0]).style(stil::unsichtbar()).on_press(Message::Abbrechen)) }
        let n = self.wartende().count();
        if n > 0 {
            // Fünf Symbole je Zeile, höchstens drei Zeilen; ein Klick öffnet die Seite der App, dort lässt sie sich herausnehmen
            let (px, je) = (27.0, 5); let zeigt = if n > je * 3 { je * 3 - 1 } else { n };
            let mut v: Vec<El<'a>> = self.wartende().take(zeigt).map(|a| self.wartender(a, px)).collect();
            if n > zeigt { v.push(container(einzeilig(format!("+{}", n - zeigt), 12.0, p.matt, *FETT)).center(px).into()) }
            let mut reihen = column![].spacing(9); let mut v = v.into_iter().peekable();
            while v.peek().is_some() { reihen = reihen.push(iced::widget::Row::with_children(v.by_ref().take(je)).spacing(4)) }
            c = c.push(container(Space::new()).width(Fill).height(1.0).style(stil::flaeche(p.linie, 0.0))).push(row![txt(t("Danach an der Reihe"), 12.0, p.matt, *MITTEL), space::horizontal(), txt(n.to_string(), 12.0, p.matt, *FETT)]).push(reihen);
        }
        container(c).width(Fill).padding(14).style(stil::flaeche(p.sanft, 10.0)).into()
    }

    /// Kleines Symbol einer wartenden App mit einer Uhr in der Ecke; der Name steht beim Zeigen
    fn wartender<'a>(&'a self, a: &'a Auftrag, px: f32) -> El<'a> {
        let p = self.p;
        let app = a.app.as_deref().and_then(|i| self.app(i));
        let bild: El<'a> = match (app, &a.app) { (Some(x), _) => symbol(self, &x.id, &x.name, px), (None, Some(i)) => symbol(self, i, &a.titel, px), _ => container(zeichnung(zeichen::PFEIL_HOCH, p.akzent, (px * 0.6) as u32, 2.4)).center(px).style(stil::flaeche(p.karte, px * 0.24)).into() };
        let uhr = container(zeichnung(zeichen::UHR, p.text, 10, 2.6)).center(13.0).style(stil::flaeche(p.karte, 6.5));
        let i: El<'a> = stack![container(bild).padding(Padding { right: 3.0, bottom: 3.0, ..Padding::ZERO }), container(uhr).align_right(Fill).align_bottom(Fill)].width(px + 3.0).height(px + 3.0).into();
        let name = if a.titel.is_empty() { t("Updates") } else { a.titel.as_str() };
        let knopf = button(i).padding(0).style(stil::unsichtbar()).on_press(Message::Zu(match &a.app { Some(i) => Seite::App(i.clone()), None => Seite::Updates }));
        iced::widget::tooltip(knopf, container(einzeilig(tf("{}, wartet", kuerzen(name, 40).as_ref()), 13.0, p.text, *MITTEL)).padding([6.0, 10.0]).style(stil::schwebend(p)), iced::widget::tooltip::Position::Top).gap(6).into()
    }
    /// Schmales Fenster: nur die Symbole, das laufende mit Balken
    fn arbeit_schmal<'a>(&'a self, l: &'a Laeuft) -> El<'a> {
        let p = self.p; let app = l.auftrag.app.as_deref().and_then(|i| self.app(i));
        let kopf: El<'a> = match app { Some(a) => symbol(self, &a.id, &a.name, 28.0), None => zeichnung(zeichen::PFEIL_HOCH, p.akzent, 22, 2.4) };
        let mut c = column![kopf, self.balken(l, Length::Fixed(32.0))].spacing(8).align_x(Alignment::Center); let n = self.wartende().count();
        for a in self.wartende().take(if n > 3 { 2 } else { 3 }) { c = c.push(self.wartender(a, 22.0)) }
        if n > 3 { c = c.push(txt(format!("+{}", n - 2), 12.0, p.matt, *FETT)) }
        container(c).center_x(Fill).padding([10.0, 0.0]).style(stil::flaeche(p.sanft, 10.0)).into()
    }

    fn foto_ansicht(&self) -> Option<El<'_>> {
        let i = self.foto_gross?;
        let Seite::App(id) = &self.seite else { return None };
        let a = self.app(id)?;
        let b = a.bilder.get(i)?;
        let h = self.fotos.get(&b.gross).cloned().flatten().or_else(|| self.fotos.get(&b.klein).cloned().flatten())?;
        let bild = image(h).content_fit(iced::ContentFit::Contain).border_radius(12.0);
        let pfeil = |pfad, m: Option<Message>| -> El<'_> { button(container(zeichnung(pfad, 0xFFFFFF, 26, 2.4)).center(48.0)).padding(0).style(stil::unsichtbar()).on_press_maybe(m).into() };
        let r = row![pfeil(zeichen::ZURUECK, i.checked_sub(1).map(Message::FotoGross)), container(bild).center(Fill), pfeil(zeichen::RECHTS, (i + 1 < a.bilder.len().min(6)).then_some(Message::FotoGross(i + 1)))].align_y(Alignment::Center);
        Some(opaque(mouse_area(container(r).width(Fill).height(Fill).padding(24).style(|_| container::Style { background: Some(fa(0x0A0C12, 0.82).into()), ..Default::default() })).on_press(Message::FotoZu)))
    }

    fn dialog_ansicht<'a>(&'a self, d: &'a Dialog) -> El<'a> {
        let p = self.p;
        let absatz = |s: String| -> El<'a> { txt(s, 15.0, p.matt, *stil::SCHRIFT) };
        let (titel, inhalt, knoepfe): (String, Vec<El<'a>>, Vec<El<'a>>) = match d {
            Dialog::Bestaetigen { auftrag, plan } => self.bestaetigen(auftrag, plan),
            Dialog::Datei { datei, plan } => return self.fest(self.datei_ansicht(datei, plan.as_ref())),
            Dialog::AppImage(f) => return self.fest(self.appimage_ansicht(f)),
            Dialog::DateiLiest => return self.fest(container(column![txt(t("Datei wird gelesen …"), 18.0, p.text, *FETT), row![space::horizontal(), knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu))]].spacing(18)).width(420.0).padding(26).style(stil::schwebend(p)).into()),
            Dialog::WegSucht { name } => (tf("{} deinstallieren?", name), vec![absatz(t("Es wird geprüft, was dabei entfernt würde.").into())], vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu))]),
            Dialog::Symbol { name, steam, .. } => (tf(if steam.is_some() { "{} deinstallieren?" } else { "Symbol von {} entfernen?" }, name), vec![absatz(t(if steam.is_some() { "Das Symbol verschwindet. Danach fragt Steam, ob das Spiel deinstalliert werden soll." } else { "Dieses Programm wurde nicht über Sui-Software installiert. Entfernt wird nur sein Symbol, die Dateien des Programms bleiben." }).into())],
                vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu)), knopf(t(if steam.is_some() { "Deinstallieren" } else { "Entfernen" }), stil::haupt(p), Some(Message::SymbolWeg))]),
            Dialog::DateiFehler { fehler, name } => {
                let mut v = vec![absatz(datei_fehler(*fehler).into())];
                if !name.is_empty() { v.push(txt(name.as_str(), 14.0, p.text, *MITTEL)) }
                (t("Diese Datei lässt sich nicht installieren").into(), v, vec![knopf(t("Schliessen"), stil::haupt(p), Some(Message::DialogZu))])
            }
            Dialog::Claude => (tf("{} installieren?", "Claude"), vec![absatz(t("Dafür wird die Paketquelle von Anthropic eingerichtet. Updates kommen danach mit den Updates des Systems. Beim Entfernen verschwindet die Quelle wieder.").into()), absatz(t("Für die Nutzung brauchen Sie ein Konto bei Anthropic, für den Bereich „Code“ ein kostenpflichtiges Abo. Was Sie Claude geben, wird auf Servern von Anthropic verarbeitet.").into())],
                vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu)), knopf(t("Installieren"), stil::haupt(p), Some(Message::ClaudeJa))]),
            Dialog::Firmware { updates, akku, alles } => self.firmware_frage(updates, *akku, *alles),
            Dialog::Neustart => (t("Jetzt neu starten?").into(), vec![absatz(t("Speichern Sie zuerst offene Arbeiten. Alle Programme werden geschlossen.").into())], vec![knopf(t("Später"), stil::neben(p), Some(Message::DialogZu)), knopf(t("Neu starten"), stil::haupt(p), Some(Message::NeustartJa))]),
            Dialog::Fehler { auftrag, grund, einzelheiten, offen } => {
                let (titel, s) = fehler_text(*grund);
                let mut v = vec![absatz(s.into())];
                v.extend(self.einzelheiten(einzelheiten, *offen));
                let nochmal = !matches!(grund, Grund::Geschuetzt | Grund::Ungueltig | Grund::Unbekannt | Grund::Unvertraeglich | Grund::Probe);
                let mut k = vec![knopf(t("Schliessen"), if nochmal { stil::neben(p) } else { stil::haupt(p) }, Some(Message::DialogZu))];
                if nochmal { k.push(knopf(t("Erneut versuchen"), stil::haupt(p), Some(Message::Nochmal))) }
                (if auftrag.titel.is_empty() { t(titel).into() } else { format!("{}: {}", auftrag.titel, t(titel)) }, v, k)
            }
            Dialog::Beendet { id, name, einzelheiten, offen } => {
                // Stellt die App beim ersten Start eine Frage, war wohl die Antwort der Grund
                let mut v = match self.erststart.filter(|e| e.id == *id) {
                    Some(e) => vec![txt(t(e.titel), 15.0, p.text, *FETT), absatz(t(e.text).into())],
                    None => vec![absatz(t("Beim Öffnen gab es einen Fehler. Versuchen Sie es nochmals. Hilft das nicht, suchen Sie nach Updates oder starten Sie den Computer neu.").into())],
                };
                v.extend(self.einzelheiten(einzelheiten, *offen));
                (tf("{} hat sich wieder beendet", name), v, vec![knopf(t("Schliessen"), stil::neben(p), Some(Message::DialogZu)), knopf(t("Nochmals öffnen"), stil::haupt(p), Some(Message::Nochmal))])
            }
        };
        let titel: El<'a> = match self.dialog_logo(d) { Some(b) => row![b, container(txt(titel, 22.0, p.text, *FETT)).width(Fill)].spacing(16).align_y(Alignment::Center).into(), None => txt(titel, 22.0, p.text, *FETT) };
        let k = container(column![titel, column(inhalt).spacing(12), row![space::horizontal(), row(knoepfe).spacing(12)]].spacing(18)).width(520.0).padding(26).style(stil::schwebend(p));
        let schleier = fa(0x0A1222, if p.dunkel { 0.55 } else { 0.32 });
        opaque(mouse_area(container(opaque(k)).center(Fill).padding(20).style(move |_| container::Style { background: Some(schleier.into()), ..Default::default() })).on_press(Message::DialogZu))
    }
    /// Aufklappbare Meldungen für Kundige
    fn einzelheiten<'a>(&self, s: &'a str, offen: bool) -> Vec<El<'a>> {
        let p = self.p;
        if s.is_empty() { return Vec::new() }
        let mut v: Vec<El<'a>> = vec![button(row![txt(t("Einzelheiten"), 14.0, p.akzent, *FETT), zeichnung(if offen { zeichen::UNTEN } else { zeichen::RECHTS }, p.akzent, 14, 2.4)].spacing(8).align_y(Alignment::Center)).padding(0).style(stil::unsichtbar()).on_press(Message::Einzelheiten).into()];
        if offen { v.push(container(self.rollbar(container(txt(s, 13.0, p.text, *stil::CODE)).padding(12).width(Fill))).max_height(190.0).style(stil::flaeche(p.grund, 8.0)).into()) }
        v
    }
    /// Original-Logo der App, um die es in der Frage geht
    fn dialog_logo<'a>(&'a self, d: &'a Dialog) -> Option<El<'a>> {
        let id = match d { Dialog::Bestaetigen { auftrag, .. } | Dialog::Fehler { auftrag, .. } => auftrag.app.as_deref(), Dialog::Beendet { id, .. } => Some(id.as_str()), Dialog::Claude => Some(auswahl::CLAUDE_ID), Dialog::WegSucht { .. } | Dialog::Symbol { .. } => None, _ => return None };
        if let Some(a) = id.and_then(|i| self.app(i)) { return Some(symbol(self, &a.id, &a.name, 52.0)) }
        self.datei_bild.as_ref().map(|h| image(h.clone()).width(52.0).height(52.0).content_fit(iced::ContentFit::Contain).opacity(sichtbar()).into())
    }
    /// Dialog, der nur über seine Knöpfe zugeht: Ein Klick daneben soll die Frage nicht verlieren
    fn fest<'a>(&self, k: El<'a>) -> El<'a> {
        let schleier = fa(0x0A1222, if self.p.dunkel { 0.55 } else { 0.32 });
        opaque(container(k).center(Fill).padding(20).style(move |_| container::Style { background: Some(schleier.into()), ..Default::default() }))
    }
    /// „Möchtest du das installieren?“ für eine heruntergeladene Datei
    fn datei_ansicht<'a>(&'a self, d: &'a Datei, plan: Option<&'a Result<Plan, Grund>>) -> El<'a> {
        let p = self.p;
        let name = self.datei_name(d);
        let bekannt = self.daten.mit_paket(&d.kennung);
        let fern = self.angaben.get(&d.kennung).cloned().flatten();
        let deb = d.art == Dateiart::Deb;
        let da = d.installiert.is_some();
        let gleich = da && (!deb || d.installiert.as_deref() == Some(d.version.as_str()));
        let titel = match d.art {
            Dateiart::Quelle if da => tf("{} ist schon eingerichtet", &name), Dateiart::Quelle => tf("Quelle {} hinzufügen?", &name),
            _ if d.aelter => tf("{} ist schon neuer installiert", &name), _ if gleich && d.art != Dateiart::Buendel => tf("{} ist schon installiert", &name),
            _ if da => tf("{} aktualisieren?", &name), _ => tf("{} installieren?", &name),
        };
        let bild: El<'a> = match &self.datei_bild {
            Some(h) => image(h.clone()).width(64.0).height(64.0).content_fit(iced::ContentFit::Contain).opacity(sichtbar()).into(),
            None => container(txt(name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default(), 32.0, 0xFFFFFF, *FETT)).center(64.0).style(stil::kachel(zeichen::kachel(&d.kennung), 64.0)).into(),
        };
        let kurz = bekannt.map(|a| a.kurz.as_str()).filter(|k| !k.is_empty()).unwrap_or(&d.kurz);
        let version = if d.version.is_empty() { fern.as_ref().map(|f| f.version.clone()).unwrap_or_default() } else { d.version.clone() };
        let mut kopf = column![txt(titel, 22.0, p.text, *FETT)].spacing(5).width(Fill);
        if !kurz.is_empty() { kopf = kopf.push(txt(kuerzen(kurz, 110), 15.0, p.matt, *stil::SCHRIFT)) }
        kopf = kopf.push(container(schild(p, if deb { Format::Paket } else { Format::Flatpak }, &version, 13.0)).padding(Padding::ZERO.top(3.0)));
        let mut v: Vec<El<'a>> = Vec::new();
        let installierbar = !d.aelter && !(gleich && d.art != Dateiart::Buendel);
        if installierbar {
            v.push(match d.art {
                Dateiart::Verweis if d.flathub => punkt(p, Some(true), tf("Kommt von {}", "Flathub"), t("Die Unterschrift wird vor der Installation geprüft").into()),
                Dateiart::Verweis => punkt(p, Some(false), tf("Kommt von {}", &d.von), t("SuisseTux kennt diese Quelle nicht. Sie wird eingerichtet und liefert später auch die Updates. Installieren Sie nur, was Sie selbst gesucht haben.").into()),
                Dateiart::Quelle => punkt(p, Some(false), tf("Kommt von {}", &d.von), t("SuisseTux kennt diese Quelle nicht. Fügen Sie sie nur hinzu, wenn Sie dem Anbieter vertrauen.").into()),
                _ => punkt(p, Some(false), t("Aus einer Datei, die niemand geprüft hat").into(), if deb { t("Ein Systempaket bekommt vollen Zugriff auf den Computer. Installieren Sie es nur, wenn Sie es direkt beim Hersteller geholt haben.") } else { t("Installieren Sie sie nur, wenn Sie sie direkt beim Hersteller geholt haben.") }.into()),
            });
            if let Some(r) = d.rechte.as_ref().or(fern.as_ref().map(|f| &f.rechte)) { v.push(rechte(p, r)) }
            if deb && bekannt.is_some() && !da { v.push(punkt(p, None, t("Gibt es auch in Sui-Software").into(), t("Dort ist die App geprüft und bekommt Updates von selbst.").into())) }
            else if deb || d.art == Dateiart::Buendel { v.push(punkt(p, None, t("Updates kommen vielleicht nicht von selbst").into(), t("Das hängt vom Hersteller ab. Sonst laden Sie später eine neuere Datei herunter.").into())) }
        }
        let mut bereit = installierbar;
        let mut zahlen: Vec<String> = Vec::new();
        if deb && installierbar {
            match plan {
                None => { bereit = false; zahlen.push(t("Wird vorbereitet …").into()) }
                Some(Err(g)) => { bereit = false; let (a, b) = fehler_text(*g); v.push(punkt(p, Some(false), t(a).into(), b.into())) }
                Some(Ok(x)) if !x.geschuetzt.is_empty() => { bereit = false; let (a, b) = fehler_text(Grund::Geschuetzt); v.push(punkt(p, Some(false), t(a).into(), format!("{b} ({})", x.geschuetzt.join(", ")))) }
                Some(Ok(x)) => {
                    let weg: Vec<String> = x.weg.iter().map(|w| self.daten.mit_paket(&w.name).map_or(w.name.clone(), |a| a.name.clone())).collect();
                    if !weg.is_empty() { v.push(punkt(p, Some(false), t("Dafür müssen diese Pakete weg:").into(), kuerzen(&weg.join(", "), 300))) }
                    let mehr = x.neu.len() + x.hoch.len() - usize::from(x.neu.iter().chain(&x.hoch).any(|n| n.name == d.kennung));
                    if mehr > 0 { zahlen.push(if mehr == 1 { t("1 weiteres Paket kommt dazu").into() } else { tf("{} weitere Pakete kommen dazu", &mehr.to_string()) }) }
                    if x.laden > 0 { zahlen.push(tf("Download: {}", &groesse(x.laden))) }
                }
            }
        }
        if let Some(f) = fern.as_ref().filter(|f| installierbar && !deb && f.laden + f.grundlage > 0) { zahlen.push(tf("Download: {}", &groesse(f.laden + f.grundlage))) }
        let belegt = if d.belegt > 0 { d.belegt } else { fern.as_ref().map_or(0, |f| f.belegt) };
        if belegt > 0 && installierbar { zahlen.push(tf("Belegt: {}", &groesse(belegt))) }
        let herkunft = [if d.art == Dateiart::Quelle { "" } else { d.hersteller.as_str() }, if d.flathub || !matches!(d.art, Dateiart::Deb | Dateiart::Buendel) { "" } else { d.von.as_str() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let mut unten = column![].spacing(3);
        if !zahlen.is_empty() { unten = unten.push(txt(zahlen.join(" · "), 14.0, p.text, *MITTEL)) }
        if !herkunft.is_empty() { unten = unten.push(txt(tf("Hersteller laut Datei: {}", &herkunft), 13.0, p.matt, *stil::SCHRIFT)) }
        if let Some(n) = d.pfad.file_name().filter(|n| *n != "verweis.flatpakref") { unten = unten.push(txt(tf("Datei: {}", &kuerzen(&kern::text::zeile(&n.to_string_lossy(), 200), 60)), 13.0, p.matt, *stil::SCHRIFT)) }
        v.push(unten.into());
        let mut k: Vec<El<'a>> = Vec::new();
        if installierbar {
            k.push(knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu)));
            if deb && bekannt.is_some() && !da { k.push(knopf(t("Dort ansehen"), stil::neben(p), Some(Message::DateiZeigen))) }
            k.push(knopf(if d.art == Dateiart::Quelle { t("Hinzufügen") } else if da { t("Aktualisieren") } else { t("Installieren") }, stil::haupt(p), bereit.then_some(Message::DateiJa)));
        } else {
            k.push(knopf(t("Schliessen"), stil::neben(p), Some(Message::DialogZu)));
            k.push(knopf(t("Ansehen"), stil::haupt(p), Some(Message::DateiZeigen)));
        }
        container(column![row![bild, kopf].spacing(20).align_y(Alignment::Center), column(v).spacing(16), row![space::horizontal(), row(k).spacing(12)]].spacing(22)).width(580.0).padding(26).style(stil::schwebend(p)).into()
    }
    fn bestaetigen<'a>(&'a self, a: &'a Auftrag, plan: &'a Plan) -> (String, Vec<El<'a>>, Vec<El<'a>>) {
        let p = self.p;
        let flat = matches!(a.tun, Tun::Flatpak { .. } | Tun::AppImage(_));
        let weg = a.art() == Art::Entfernen;
        let selbst: &[String] = match &a.tun { Tun::Apt { pakete, .. } => pakete, _ => &[] };
        let andere: Vec<&str> = plan.weg.iter().map(|x| x.name.as_str()).filter(|n| !weg || !selbst.iter().any(|s| s == n)).collect();
        let mut v: Vec<El<'a>> = Vec::new();
        if weg { v.push(txt(if flat { t("Die App wird entfernt. Ihre eigenen Dateien bleiben.") } else { t("Das Programm wird entfernt. Ihre eigenen Dateien und Einstellungen bleiben.") }, 15.0, p.matt, *stil::SCHRIFT)) }
        if !andere.is_empty() {
            v.push(txt(if weg { t("Das wird mit entfernt:") } else { t("Dafür müssen diese Pakete weg:") }, 15.0, p.text, *FETT));
            let liste = column(andere.iter().map(|n| match self.daten.mit_paket(n) { Some(x) => txt(format!("{} ({n})", x.name), 14.0, p.text, *stil::SCHRIFT), None => txt((*n).to_string(), 14.0, p.text, *stil::SCHRIFT) })).spacing(5);
            v.push(container(self.rollbar(container(liste).padding(14).width(Fill))).max_height(200.0).style(stil::flaeche(p.grund, 8.0)).into());
        }
        if plan.belegt > 0 && !weg { v.push(txt(tf("Download: {}", &groesse(plan.laden)), 14.0, p.matt, *stil::SCHRIFT)) }
        let titel = if weg { tf("{} deinstallieren?", &a.titel) } else if a.art() == Art::Installieren { tf("{} installieren?", &a.titel) } else { t("Updates installieren?").to_string() };
        let ja = if weg { t("Deinstallieren") } else if a.art() == Art::Installieren { t("Installieren") } else { t("Aktualisieren") };
        (titel, v, vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu)), knopf(ja, stil::haupt(p), Some(Message::Bestaetigt))])
    }
}

fn datei_fehler(f: Fehler) -> &'static str {
    match f {
        Fehler::Fehlt => t("Die Datei ist nicht mehr da oder nicht lesbar."),
        Fehler::Unbekannt => t("Sie ist beschädigt oder nicht vollständig heruntergeladen. Laden Sie sie nochmals herunter."),
        Fehler::Architektur => t("Sie ist für eine andere Art von Computer gemacht. Suchen Sie beim Hersteller nach der Fassung für „x86_64“ oder „amd64“."),
        Fehler::System => t("Sie würde einen Teil des Systems ersetzen. Solche Teile kommen nur über die Updates."),
        Fehler::OhneUnterschrift => t("Der Anbieter hat keine Unterschrift hinterlegt. So liesse sich nie prüfen, von wem die App kommt."),
        Fehler::Netz => t("Der Server ist nicht erreichbar. Prüfen Sie die Internetverbindung und versuchen Sie es nochmals."),
    }
}
/// Titel und Erklärung zu jedem Grund: was ist los, was hilft
pub fn fehler_text(g: Grund) -> (&'static str, &'static str) {
    let (a, b) = match g {
        Grund::KeinNetz => ("Keine Verbindung", "Der Server ist nicht erreichbar. Prüfen Sie die Internetverbindung und versuchen Sie es nochmals."),
        Grund::Quelle => ("Quelle antwortet nicht", "Der Server mit den Apps hat gerade eine Störung, die Internetverbindung ist vermutlich in Ordnung. Versuchen Sie es später nochmals."),
        Grund::KeinPlatz => ("Zu wenig Speicherplatz", "Auf dem Laufwerk ist nicht genug Platz frei. Entfernen Sie nicht mehr gebrauchte Apps oder Dateien."),
        Grund::StartbereichVoll => ("Zu wenig Platz für den Kernel", "Der Bereich zum Starten des Computers ist fast voll. Es wurde nichts verändert."),
        Grund::Gesperrt => ("Ein anderes Programm ist beschäftigt", "Gerade installiert ein anderes Programm Software. Versuchen Sie es in ein paar Minuten nochmals."),
        Grund::Signatur => ("Unterschrift ungültig", "Die Herkunft der Pakete liess sich nicht bestätigen. Zur Sicherheit wurde nichts installiert."),
        Grund::Geschuetzt => ("Das braucht SuisseTux", "Ohne diese Teile liesse sich der Computer nicht mehr starten oder bedienen. Darum bleibt alles, wie es ist."),
        Grund::PlanGeaendert => ("Es hat sich etwas geändert", "Die Paketlisten sind seit Ihrer Bestätigung neu. Sehen Sie sich bitte nochmals an, was entfernt würde."),
        Grund::Unbekannt => ("Nicht gefunden", "Diese App gibt es in den Quellen nicht mehr. Suchen Sie nach Updates, damit die Listen neu sind."),
        Grund::KeinRecht => ("Keine Erlaubnis", "Ohne Bestätigung mit dem Passwort geht es nicht. Es wurde nichts verändert."),
        Grund::Beschaeftigt => ("Es läuft schon etwas", "Warten Sie, bis der laufende Vorgang fertig ist."),
        Grund::Datei => ("Die Datei passt nicht", "Sie ist beschädigt, hat sich verändert oder ist nicht für diesen Computer gemacht. Es wurde nichts verändert."),
        Grund::Netzteil => ("Netzteil fehlt", "Schliessen Sie zuerst das Netzteil an. Mit Akku wird zur Sicherheit nichts eingespielt."),
        Grund::Unvertraeglich => ("Passt nicht zu diesem System", "Es fehlen Teile, die es hier nicht gibt. Suchen Sie beim Hersteller nach einer neueren Fassung oder in Sui-Software nach der App."),
        Grund::OhneStart => ("Die Startpartition fehlt", "Der Bereich zum Starten des Computers ist nicht eingehängt. Starten Sie den Computer neu, bevor Sie etwas installieren. Es wurde nichts verändert."),
        Grund::Probe => ("Ein früherer Stand läuft zur Probe", "Entscheiden Sie zuerst in den Einstellungen unter „Wiederherstellung“, ob Sie ihn behalten. Danach lassen sich wieder Apps und Updates installieren."),
        Grund::Ungueltig | Grund::Abgebrochen | Grund::Fehlgeschlagen => ("Das hat nicht geklappt", "Versuchen Sie es nochmals. Halb fertige Vorgänge werden dabei von selbst zu Ende geführt."),
    };
    (a, t(b))
}
pub fn empfohlen(i: usize) -> &'static auswahl::Empfehlung { &auswahl::EMPFEHLUNGEN[i % auswahl::EMPFEHLUNGEN.len()] }
