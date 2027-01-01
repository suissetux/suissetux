// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Programme“: laufende Apps und eigene Prozesse, mit Suche, Sortierung und Beenden
use crate::{app::{App, JA, Message, NEIN, SUCHE, Spalte, Versuch}, halt::{Aussehen, Halt}, raster::raster, stil::{self, Farben, klein, knapp, misch, punkt}, symbole, teile::*};
use daten::{format, modell::Kopf, programme::Programm, texte::{t, tf}};
use iced::widget::{column, container, image, mouse_area, opaque, row, space, stack, text::Wrapping, text_input};
use iced::{Alignment::{Center, End}, Color, Length::Fill, Padding};

/// Was die Liste zeigt: gefiltert und sortiert, bei Gleichstand nach Namen
pub fn zeilen(a: &App) -> Vec<&Programm> {
    let p = &a.bild.programme; let s = a.suche.trim().to_lowercase(); let mut v: Vec<&Programm> = if a.alle { &p.prozesse } else { &p.apps }.iter().filter(|p| s.is_empty() || p.name.to_lowercase().contains(&s) || p.zusatz.to_lowercase().contains(&s)).collect();
    let name = |a: &&Programm, b: &&Programm| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.schluessel.cmp(&b.schluessel));
    v.sort_by(|x, y| { let o = match a.spalte { Spalte::Name => name(x, y), Spalte::Prozessor => x.cpu.unwrap_or(-1.0).total_cmp(&y.cpu.unwrap_or(-1.0)), Spalte::Speicher => x.speicher.cmp(&y.speicher) }; (if a.abwaerts { o.reverse() } else { o }).then_with(|| name(x, y)) }); v
}
const ZEILE: f32 = 60.0;
/// Breite der Spalten Prozessor, Speicher und Beenden
fn spalten(a: &App) -> [f32; 3] { (if a.platz() < 700.0 { [92.0, 92.0, 146.0] } else { [104.0, 110.0, 164.0] }).map(knapp) }
pub fn seite<'a>(a: &'a App, f: Farben) -> E<'a> {
    let p = &a.bild.programme; let bereit = !p.prozesse.is_empty(); let unter = if bereit { tf(if p.apps.len() == 1 { "1 App läuft, {p} eigene Prozesse" } else { "{a} Apps laufen, {p} eigene Prozesse" }, &[("{a}", &p.apps.len().to_string()), ("{p}", &p.prozesse.len().to_string())]) } else { t("Wird gelesen …").into() };
    let feld = text_input(t("Suchen"), &a.suche).id(SUCHE).on_input(Message::Suche).size(punkt(15.0)).padding([klein(11.0), klein(14.0)]).width(if a.platz() > 760.0 { iced::Length::Fixed(knapp(280.0)) } else { Fill }).style(stil::eingabe(f)); let v = zeilen(a);
    let mut liste = column![kopfzeile(a, f)]; let n = v.len(); for p in v { liste = liste.push(container(space().height(1)).width(Fill).style(move |_| stil::voll(f.linie, 0.0))).push(zeile(a, p, f)) }
    if bereit && n == 0 { liste = liste.push(container(matt(if a.suche.trim().is_empty() { t("Gerade ist keine App offen.") } else { t("Nichts gefunden.") }, f)).padding([klein(20.0), klein(20.0)])) }
    column![kopf(&Kopf { art: "pkg", titel: t("Programme").into(), unter, marke: None }, 84.0, Some(feld.into()), a.platz() > 760.0, f), auswahl(vec![(t("Apps").into(), !a.alle, Message::Alle(false)), (t("Alle Prozesse").into(), a.alle, Message::Alle(true))], f), karte(liste, 1, f),
        matt(t("Der Prozessor-Anteil bezieht sich auf den ganzen Prozessor. Teile des Desktops sind geschützt, damit die Sitzung nicht abbricht."), f)].spacing(klein(18.0)).into()
}
fn kopfzeile<'a>(a: &App, f: Farben) -> E<'a> {
    let k = |s: &'static str, x: Spalte, rechts: bool| { let an = a.spalte == x; let pfeil = if !an { "" } else if a.abwaerts { " ↓" } else { " ↑" }; Halt::neu(container(tx(format!("{s}{pfeil}"), 14.0, if an { stil::halbfett() } else { stil::mittel() }, if an { f.text } else { f.matt })).width(Fill).height(knapp(44.0)).align_x(if rechts { End } else { iced::Alignment::Start }).align_y(Center), move |z| Aussehen { grund: if z.drueber { misch(f.karte, f.sanft, 0.6) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }, f.akzent).druck(Message::Sortieren(x)).rand([klein(0.0), klein(8.0)]) };
    let [cpu, ram, tun] = spalten(a); row![k(t("Name"), Spalte::Name, false).breite(Fill), k(t("Prozessor"), Spalte::Prozessor, true).breite(cpu), k(t("Speicher"), Spalte::Speicher, true).breite(ram), space().width(tun)].spacing(klein(8.0)).padding([klein(4.0), klein(10.0)]).align_y(Center).into()
}
fn zeile<'a>(a: &'a App, p: &'a Programm, f: Farben) -> E<'a> {
    let bild: E = match a.symbole.get(&symbole::app(&p.schluessel, &p.symbol, a.f.dunkel)).and_then(Option::as_ref) { Some(h) => image(h.clone()).width(klein(32.0)).height(klein(32.0)).opacity(f.da).into(), None => space().width(klein(32.0)).height(klein(32.0)).into() };
    let mut name = column![wichtig(p.name.as_str(), 15.0, f).wrapping(Wrapping::None)].width(Fill).clip(true); let zahl_p = p.prozesse.len(); let zusatz = if a.alle || zahl_p < 2 || a.platz() < 700.0 && !p.zusatz.is_empty() { p.zusatz.clone() } else { [p.zusatz.clone(), tf("{n} Prozesse", &[("{n}", &zahl_p.to_string())])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ") }; if !zusatz.is_empty() { name = name.push(matt(zusatz, f).wrapping(Wrapping::None)) }
    let k = || p.schluessel.clone(); let tun: E = if p.geschuetzt { matt(t("Geschützt"), f).into() } else { match a.versuche.get(&p.schluessel) { None => knopf_leise(t("Beenden"), Some(Message::Beenden(k())), f.text, f).into(), Some(Versuch::Laeuft(_)) => matt(t("Wird beendet …"), f).into(), Some(Versuch::Bleibt) => knopf_leise(t("Sofort beenden"), Some(Message::Fragen(k())), f.gefahr, f).into(), Some(Versuch::Fehl) => matt(t("Nicht möglich"), f).into() } };
    let wert = |s: String, b: f32| container(zahl(&s, 15.0, stil::mittel(), f.text)).width(b).align_x(End).padding(Padding::ZERO.right(klein(8.0)));
    let [cpu, ram, breit] = spalten(a); row![container(bild).padding(Padding::ZERO.left(klein(8.0))), name, wert(p.cpu.map_or("–".into(), |c| format!("{} %", format::zahl(c as f64, 1))), cpu), wert(format::speicher(p.speicher), ram), container(tun).width(breit).align_x(End).padding(Padding::ZERO.right(klein(8.0)))].spacing(klein(8.0)).padding([klein(0.0), klein(10.0)]).height(klein(ZEILE)).align_y(Center).into()
}
/// Nachfrage vor „Sofort beenden“
pub fn dialog<'a>(p: &'a Programm, f: Farben) -> E<'a> {
    let rot = Halt::neu(container(tx(t("Sofort beenden"), 15.0, stil::halbfett(), f.karte)).width(Fill).height(knapp(44.0)).align_x(Center).align_y(Center), move |z| Aussehen { grund: if z.drueber { misch(f.gefahr, f.text, 0.12) } else { f.gefahr }, linie: Color::TRANSPARENT, text: f.karte, radius: 8.0 }, f.akzent).druck(Message::Sofort).kennung(JA).breite(Fill);
    let nein = Halt::neu(container(tx(t("Abbrechen"), 15.0, stil::halbfett(), f.text)).width(Fill).height(knapp(42.0)).align_x(Center).align_y(Center), move |z| Aussehen { grund: if z.drueber { f.sanft } else { f.karte }, linie: f.linie, text: f.text, radius: 8.0 }, f.akzent).druck(Message::Abbrechen).kennung(NEIN).breite(Fill).rand(1);
    let blatt = container(column![wichtig(tf("{n} sofort beenden?", &[("{n}", &p.name)]), 20.0, f), tx(t("Nicht gespeicherte Änderungen gehen dabei verloren."), 15.0, stil::schrift(), f.matt), raster(vec![nein.into(), rot.into()], 170.0, (12.0, 10.0))].spacing(klein(16.0))).padding(klein(24.0)).max_width(knapp(460.0)).style(move |_| iced::widget::container::Style { shadow: iced::Shadow { color: Color { a: if f.dunkel { 0.5 } else { 0.22 }, ..stil::rgb(0x0a1222) }, offset: iced::Vector::new(0.0, 12.0), blur_radius: 36.0 }, ..stil::kasten(f.karte, f.linie, 16.0) });
    stack![opaque(mouse_area(container(space()).width(Fill).height(Fill).style(|_| stil::voll(Color { a: 0.45, ..stil::rgb(0x0a1222) }, 0.0))).on_press(Message::Abbrechen)), container(opaque(blatt)).padding(20).center(Fill)].into()
}
