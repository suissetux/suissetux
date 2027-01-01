// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gesundheit der Laufwerke (SMART) auf der Seite „Laufwerke“: je Laufwerk ein Urteil mit Grund, darunter die wichtigsten Werte mit einer kurzen Erklärung
use crate::{app::{App, Message}, halt::{Aussehen, Halt}, raster::raster, stil::{self, Farben, innen, klein, knapp, misch}, teile::*, zeichnung::balken};
use daten::{modell::{Laufwerk, Waerme}, smart::{self, Befund, Urteil, Wert, Zustand}, texte::t};
use iced::advanced::widget::{Id, Operation, operation};
use iced::widget::{column, container, row, space, svg, text::Wrapping};
use iced::{Alignment::Center, Color, Length::{Fill, Shrink}, Rectangle, Vector};
use std::sync::LazyLock;
/// Name des Abschnitts, damit er nach einem Klick in Sicht rollt
pub const GESUNDHEIT: &str = "gesundheit";

// ---- Zeichen und Farben ----
macro_rules! zeichen { ($n:ident, $d:literal) => { static $n: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(concat!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 20 20\" fill=\"none\" stroke=\"#000\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">", $d, "</svg>").as_bytes())); } }
zeichen!(HAKEN, "<circle cx=\"10\" cy=\"10\" r=\"8\"/><path d=\"M6.4 10.3l2.5 2.5 4.8-5.2\"/>");
zeichen!(AUGE, "<path d=\"M10 2.6l8 14H2z\"/><path d=\"M10 8v3.6M10 14.2v.1\"/>");
zeichen!(KREUZ, "<circle cx=\"10\" cy=\"10\" r=\"8\"/><path d=\"M7.2 7.2l5.6 5.6M12.8 7.2l-5.6 5.6\"/>");
/// Farbe eines Urteils. Das Gelb wird mit der Textfarbe gemischt, sonst wäre es auf Weiss nicht lesbar.
fn farbe(u: Urteil, f: Farben) -> Color { match u { Urteil::Gut => f.gut, Urteil::Beobachten => misch(f.strom, f.text, if f.dunkel { 0.1 } else { 0.5 }), Urteil::Ersetzen => f.gefahr } }
fn bild<'a>(u: Urteil, groesse: f32, f: Farben) -> E<'a> { let c = farbe(u, f); let h: &svg::Handle = match u { Urteil::Gut => &HAKEN, Urteil::Beobachten => &AUGE, Urteil::Ersetzen => &KREUZ }; svg(h.clone()).width(klein(groesse)).height(klein(groesse)).style(move |_, _| svg::Style { color: Some(c) }).into() }
/// Zeichen und Wort zusammen, damit das Urteil auch ohne Farbe klar ist
fn urteil<'a>(u: Urteil, groesse: f32, f: Farben) -> E<'a> { row![bild(u, groesse + 5.0, f), tx(u.name(), groesse, stil::halbfett(), farbe(u, f)).wrapping(Wrapping::None)].spacing(klein(6.0)).align_y(Center).into() }

// ---- Welches Laufwerk ----
fn zustand<'a>(a: &'a App, l: &Laufwerk) -> Option<&'a Zustand> { a.bild.smart.as_ref().map(|m| m.get(&l.kennung).unwrap_or(&Zustand::Fehler)) }
fn befund(a: &App, l: &Laufwerk) -> Option<Befund> { zustand(a, l)?.befund(l.waerme) }
/// Fehlt dem Kernel ein Fühler, gilt die Temperatur der letzten SMART-Messung
pub fn waerme(a: &App, l: &Laufwerk) -> Waerme { match l.waerme { Waerme::KeinSensor => zustand(a, l).and_then(Zustand::grad).map_or(Waerme::KeinSensor, Waerme::Grad), w => w } }
/// Das gewählte Laufwerk; ohne Wahl das mit dem ernstesten Urteil, bei gleichem das erste
fn gewaehlt(a: &App) -> Option<(&Laufwerk, Befund)> {
    let mut v: Vec<_> = a.bild.laufwerke.iter().filter_map(|l| Some((l, befund(a, l)?))).collect(); let i = v.iter().position(|(l, _)| Some(&l.kennung) == a.laufwerk.as_ref()).or_else(|| (0..v.len()).min_by_key(|i| std::cmp::Reverse(v[*i].1.urteil)))?; Some(v.swap_remove(i))
}

// ---- In der Karte eines Laufwerks ----
/// Unterste Zeile der Karte: Urteil und Grund, ein Klick zeigt die Werte. Bei CD-Laufwerken und Disketten gibt es nichts zu sagen.
pub fn zeile<'a>(a: &'a App, l: &'a Laufwerk, f: Farben) -> Option<E<'a>> {
    if matches!(l.art, "bluray" | "dvd" | "cd" | "floppy") || l.leer { return None }
    let inhalt: E = match befund(a, l) {
        Some(b) => { let r = column![urteil(b.urteil, 14.0, f), matt(b.gruende[0], f)].width(Fill).spacing(klein(3.0)); let zu = move |z: crate::halt::Zustand| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { misch(f.grund, f.sanft, 0.6) } else { f.grund }, linie: f.linie, text: f.text, radius: 8.0 }; Halt::neu(r, zu, f.akzent).druck(Message::Gesundheit(l.kennung.clone())).breite(Fill).rand([klein(9.0), klein(12.0)]).into() }
        None => matt(match zustand(a, l) { Some(z) => z.fehlt().unwrap_or_default(), None => t("Wird gelesen …") }, f).into(),
    }; Some(inhalt)
}

// ---- Eigener Abschnitt ----
pub fn abschnitt(a: &App, f: Farben) -> Option<E<'_>> {
    a.bild.smart.as_ref()?; let kopf = column![titel(t("Gesundheit"), f), matt(t("Die Laufwerke überwachen sich selbst (SMART). Hier steht, was sie melden und was es bedeutet."), f)].spacing(klein(3.0));
    let Some((l, b)) = gewaehlt(a) else { return Some(column![kopf, karte(matt(t("Keines der Laufwerke bietet Gesundheitswerte an. Bei USB-Sticks, Speicherkarten und virtuellen Laufwerken ist das normal."), f), klein(20.0), f)].spacing(klein(12.0)).into()) };
    let mut s = column![container(kopf).id(Id::new(GESUNDHEIT))].spacing(klein(12.0)); let v: Vec<_> = a.bild.laufwerke.iter().filter(|x| zustand(a, x).is_some_and(|z| z.fehlt().is_none())).map(|x| (x.name.clone(), x.kennung == l.kennung, Message::Gesundheit(x.kennung.clone()))).collect(); if v.len() > 1 { s = s.push(auswahl(v, f)) }
    let breit = a.platz() >= 560.0; let name = column![wichtig(l.name.as_str(), 18.0, f), matt(l.typ.as_str(), f)].width(Fill); let mut oben = row![symbol(l.art, 60.0, f), name].spacing(klein(16.0)).align_y(Center); if breit { oben = oben.push(marke(b.urteil, f)) }
    let mut k = column![oben].spacing(klein(16.0)); if !breit { k = k.push(marke(b.urteil, f)) }
    let mut gruende = column![].spacing(klein(4.0)); for g in &b.gruende { gruende = gruende.push(tx(*g, 15.0, stil::mittel(), f.text)) } k = k.push(gruende);
    k = k.push(raster(b.wichtig.iter().map(|w| feld(w, f)).collect(), 250.0, (12.0, 12.0)).lose());
    let stand = zustand(a, l).and_then(Zustand::gelesen).map(|g| smart::stand(g, smart::jetzt())).unwrap_or_default();
    let mut fuss = row![].spacing(klein(14.0)).align_y(Center); if !b.uebrige.is_empty() { fuss = fuss.push(knopf_leise(if a.alle_werte { t("Weniger anzeigen") } else { t("Alle Werte anzeigen") }, Some(Message::AlleWerte), f.text, f)) } fuss = fuss.push(space().width(Fill)).push(matt(stand, f).wrapping(Wrapping::None)); k = k.push(fuss);
    if a.alle_werte && !b.uebrige.is_empty() { let zeilen = b.uebrige.iter().map(|w| -> E { container(row![matt(w.a.clone(), f).width(Fill), tx(w.b.clone(), 14.0, stil::halbfett(), f.text)].spacing(klein(14.0))).padding(innen(7.0, 2.0, 7.0, 2.0)).into() }).collect(); k = k.push(column![container(space()).width(Fill).height(1.0).style(move |_| stil::voll(f.linie, 0.0)), matt(b.hilfe, f), raster(zeilen, 340.0, (32.0, 0.0))].spacing(klein(12.0))) }
    Some(s.push(karte(k, innen(20.0, 22.0, 20.0, 22.0), f)).into())
}
/// Das Urteil gross, auf einem Feld in seiner Farbe
fn marke<'a>(u: Urteil, f: Farben) -> E<'a> { let c = farbe(u, f); container(urteil(u, 17.0, f)).padding([klein(9.0), klein(16.0)]).width(Shrink).style(move |_| stil::kasten(misch(f.karte, c, 0.1), misch(f.karte, c, 0.45), 10.0)).into() }
/// Ein Wert mit Erklärung. Nur ein Wert, der gut oder schlecht sein kann, trägt ein Zeichen.
fn feld<'a>(w: &Wert, f: Farben) -> E<'a> {
    let mut kopf = row![tx(w.name, 14.0, stil::halbfett(), f.text).width(Fill)].spacing(klein(8.0)).align_y(Center); if let Some(u) = w.urteil { kopf = kopf.push(match u { Urteil::Gut => bild(u, 17.0, f), _ => urteil(u, 13.0, f) }) }
    let mut wert = row![zahl(&w.wert, 23.0, stil::fett(), w.urteil.filter(|u| *u != Urteil::Gut).map_or(f.text, |u| farbe(u, f)))].spacing(klein(10.0)).align_y(iced::Alignment::End); if !w.dazu.is_empty() { wert = wert.push(container(matt(w.dazu.clone(), f)).padding(innen(0.0, 0.0, 3.0, 0.0))) }
    let mut s = column![kopf, wert].spacing(klein(4.0)); if let Some(x) = w.anteil { s = s.push(container(balken(vec![(x, w.urteil.map_or(f.akzent, |u| farbe(u, f)))], 7.0, 0.0, f.sanft, false)).padding(innen(3.0, 0.0, 3.0, 0.0))) }
    container(s.push(matt(w.erklaerung.clone(), f))).padding([klein(14.0), klein(16.0)]).width(Fill).style(move |_| stil::kasten(f.grund, f.linie, 10.0)).into()
}

/// Wohin gerollt werden muss, damit der Abschnitt zu sehen ist; nichts, wenn sein Anfang schon sichtbar ist
pub fn zeigen(rollen: &'static str) -> impl Operation<f32> {
    struct Suche { rollen: Id, ziel: Id, kasten: Option<Rectangle>, y: f32, nach: Option<f32> }
    impl Operation<f32> for Suche {
        fn traverse(&mut self, o: &mut dyn FnMut(&mut dyn Operation<f32>)) { o(self) }
        fn scrollable(&mut self, id: Option<&Id>, b: Rectangle, _: Rectangle, v: Vector, _: &mut dyn operation::Scrollable) { if id == Some(&self.rollen) { self.kasten = Some(b); self.y = v.y } }
        fn container(&mut self, id: Option<&Id>, b: Rectangle) { let Some(k) = self.kasten else { return }; if id != Some(&self.ziel) { return } let y = b.y - k.y; if y < self.y || y > self.y + k.height * 0.5 { self.nach = Some((y - knapp(20.0)).max(0.0)) } }
        fn finish(&self) -> operation::Outcome<f32> { self.nach.map_or(operation::Outcome::None, operation::Outcome::Some) }
    }
    Suche { rollen: Id::new(rollen), ziel: Id::new(GESUNDHEIT), kasten: None, y: 0.0, nach: None }
}
