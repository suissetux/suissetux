// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bausteine der Seiten: Text, Zahlen, Symbole, Logo-Felder, Karten
use crate::{app::Message, halt::{Aussehen, Halt}, stil::{self, Farben, innen, klein, knapp, misch, punkt}};
use daten::modell::{Art, Kopf, Treiberfeld};
use iced::widget::{column, container, row, svg, text};
use iced::{Alignment::Center, Color, Element, Font, Length::{Fill, Shrink}};
use std::{collections::HashMap, sync::LazyLock};
pub type E<'a> = Element<'a, Message>;

// ---- Text ----
pub fn tx<'a>(s: impl text::IntoFragment<'a>, groesse: f32, schrift: Font, farbe: Color) -> text::Text<'a> { text(s).size(punkt(groesse)).font(schrift).color(farbe).line_height(1.4) }
/// Nebentext 14; alle Grössen im Mass des Entwurfs, siehe `stil::punkt`
pub fn matt<'a>(s: impl text::IntoFragment<'a>, f: Farben) -> text::Text<'a> { tx(s, 14.0, stil::schrift(), f.matt) }
pub fn wichtig<'a>(s: impl text::IntoFragment<'a>, groesse: f32, f: Farben) -> text::Text<'a> { tx(s, groesse, stil::halbfett(), f.text) }
pub fn titel<'a>(s: impl text::IntoFragment<'a>, f: Farben) -> text::Text<'a> { wichtig(s, 17.0, f) }
pub fn seitentitel<'a>(s: impl text::IntoFragment<'a>, f: Farben) -> text::Text<'a> { tx(s, 30.0, stil::fett(), f.text).line_height(1.2) }

/// Breite einer Ziffer in Figtree (Tabellenziffern) je Strichstärke. In iced lassen sie sich nicht einschalten; ohne feste Breite zittern laufende Zahlen.
fn ziffer(s: Font) -> f32 { use iced::font::Weight::*; match s.weight { Bold => 0.632, Semibold => 0.629, Medium => 0.626, _ => 0.623 } }
/// Zahl mit gleich breiten Ziffern
pub fn zahl<'a>(s: &str, groesse: f32, schrift: Font, farbe: Color) -> E<'a> {
    if stil::schriftname() != "Figtree" || !s.contains(|c: char| c.is_ascii_digit()) { return tx(s.to_string(), groesse, schrift, farbe).wrapping(text::Wrapping::None).into() }
    let hoch = if groesse >= 26.0 { 1.15 } else { 1.4 }; let breite = (ziffer(schrift) * punkt(groesse) * 2.0).round() / 2.0; let mut r = row![]; let mut rest = String::new(); let wort = |s: &mut String| tx(std::mem::take(s), groesse, schrift, farbe).line_height(hoch).wrapping(text::Wrapping::None);
    for c in s.chars() { if c.is_ascii_digit() { if !rest.is_empty() { r = r.push(wort(&mut rest)) } r = r.push(tx(c.to_string(), groesse, schrift, farbe).line_height(hoch).width(breite).align_x(Center).wrapping(text::Wrapping::None)) } else { rest.push(c) } } if !rest.is_empty() { r = r.push(wort(&mut rest)) } r.into()
}

// ---- Symbole ----
const BILDER: [(Art, &str); 51] = [
    ("cpu", "prozessor"), ("gpu", "grafikkarte"), ("ram", "arbeitsspeicher"), ("board", "mainboard"), ("nvme", "nvme-ssd"), ("ssd", "sata-ssd"), ("hdd", "festplatte"), ("exthdd", "externe-festplatte"), ("usb", "usb-stick"), ("sd", "speicherkarte"), ("floppy", "diskette"), ("cd", "cd"), ("dvd", "cd-dvd-laufwerk"), ("bluray", "blu-ray"),
    ("key", "sicherheitsschluessel"), ("cam", "webcam"), ("photo", "kamera"), ("mouse", "maus"), ("kbd", "tastatur"), ("screen", "monitor"), ("headset", "headset"), ("speaker", "lautsprecher"), ("mic", "mikrofon"), ("pad", "gamepad"), ("printer", "drucker"), ("scanner", "scanner"), ("hub", "usb-hub"), ("lan", "netzwerk"), ("down", "download"), ("up", "upload"),
    ("wifi", "wlan"), ("bt", "bluetooth"), ("phone", "smartphone"), ("pen", "zeichentablett"), ("fan", "luefter"), ("psu", "netzteil"), ("temp", "temperatur"), ("bolt", "stromverbrauch"), ("bios", "firmware"), ("shield", "secure-boot"), ("tpm", "sicherheitschip"), ("kernel", "kernel"), ("windows", "fenstermanager"), ("theme", "theme"), ("pkg", "pakete"), ("base", "distro-basis"),
    ("os", "betriebssystem"), ("battery", "akku"), ("nas", "netzwerkspeicher"), ("shield-aus", "secure-boot-aus"), ("info", "info"),
];
/// Bild im gewählten Symbolsatz
fn im_satz(name: &str) -> svg::Handle { svg::Handle::from_memory(symbole::bild("systeminfo", name)) }
pub fn symbol<'a>(art: Art, groesse: f32, f: Farben) -> E<'a> { symbol_genau(art, klein(groesse), f) }
/// Ohne Verkleinerung, für das Symbol neben dem Seitentitel
fn symbol_genau<'a>(art: Art, groesse: f32, f: Farben) -> E<'a> { let name = BILDER.iter().find(|b| b.0 == art).map_or("betriebssystem", |b| b.1); svg(im_satz(name)).width(groesse).height(groesse).opacity(f.da).into() }
pub fn titelbild<'a>(f: Farben) -> E<'a> { svg(im_satz("_titelbild-pc")).width(250).height(188).opacity(f.da).into() }

// ---- Logos ----
/// Original-Logos liegen, falls das Nutzungsrecht geklärt ist, neben dem Programm; sonst steht der Name im Feld
const LOGOS: &str = "/usr/share/suisysteminfo/logos";
/// Nur für Bilder aus dem Quellordner: anderer Ort der Logos
pub static LOGO_ORT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static LOGO: LazyLock<HashMap<String, svg::Handle>> = LazyLock::new(|| {
    let v: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../logos/logos.json")).unwrap_or_default();
    v.iter().filter_map(|l| { let d = l["datei"].as_str().filter(|d| !d.contains('/'))?; let b = std::fs::read(LOGO_ORT.get().map_or(std::path::Path::new(LOGOS), |o| o.as_path()).join(d)).ok().filter(|b| b.len() < 1 << 20)?; Some((l["name"].as_str()?.to_string(), svg::Handle::from_memory(b))) }).collect()
});
/// Logo zu einer Marke oder Distribution; „Debian GNU/Linux“ findet „Debian“
fn logo(name: &str) -> Option<&'static svg::Handle> { LOGO.get(name).or_else(|| LOGO.iter().filter(|(n, _)| name.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with(' '))).max_by_key(|(n, _)| n.len()).map(|(_, h)| h)) }
/// Weisses Feld mit dem Logo einer Marke
pub fn marke<'a>(name: &str, (breite, hoehe): (f32, f32), groesse: f32, radius: f32, f: Farben) -> E<'a> { marke_genau(name, (klein(breite), klein(hoehe)), groesse, radius, f) }
/// Ohne Verkleinerung, für das Feld neben dem Seitentitel
fn marke_genau<'a>(name: &str, (breite, hoehe): (f32, f32), groesse: f32, radius: f32, f: Farben) -> E<'a> {
    let inhalt: E = match logo(name) { Some(h) => svg(h.clone()).width(breite * 0.84).height(hoehe * 0.74).opacity(f.da).into(), None => text(name.to_string()).size(feldschrift(name, breite, hoehe, punkt(groesse))).font(stil::halbfett()).color(f.tinte).line_height(1.2).align_x(Center).into() };
    container(inhalt).width(breite).height(hoehe).align_x(Center).align_y(Center).style(move |_| stil::kasten(f.weiss, f.linie, radius)).into()
}
/// Grösste Schrift bis `hoechstens`, mit der ein Name ins Feld passt. Zwischen Wörtern darf er umbrechen, mitten im Wort nie.
fn feldschrift(name: &str, breite: f32, hoehe: f32, hoechstens: f32) -> f32 {
    let passt = |g: f32| { let je_zeile = (breite - 8.0) / (g * 0.6); let (mut zeilen, mut stand) = (1.0, 0.0); for w in name.split_whitespace().map(|w| w.chars().count() as f32) { if w > je_zeile { return false }
        if stand == 0.0 { stand = w } else if stand + 1.0 + w <= je_zeile { stand += 1.0 + w } else { zeilen += 1.0; stand = w } } zeilen * g * 1.2 <= hoehe - 2.0 };
    let mut g = hoechstens; while g > 6.0 && !passt(g) { g -= 0.25 } g
}
pub fn logo_klein<'a>(m: &Option<String>, breite: f32, f: Farben) -> Option<E<'a>> { m.as_ref().map(|m| marke(m, (breite, 32.0), 13.0, 7.0, f)) }

// ---- Flächen ----
pub fn karte<'a>(inhalt: impl Into<E<'a>>, innen: impl Into<iced::Padding>, f: Farben) -> container::Container<'a, Message> { container(inhalt).width(Fill).padding(innen).style(move |_| stil::kasten(f.karte, f.linie, 12.0)) }
/// Karte, die beim Anklicken eine Seite öffnet
pub fn karte_offen<'a>(inhalt: impl Into<E<'a>>, innen: impl Into<iced::Padding>, m: Message, f: Farben) -> Halt<'a, Message> { Halt::neu(inhalt, move |z| Aussehen { grund: if z.gedrueckt { misch(f.karte, f.sanft, 0.7) } else if z.drueber { misch(f.karte, f.sanft, 0.4) } else { f.karte }, linie: f.linie, text: f.text, radius: 12.0 }, f.akzent).druck(m).breite(Fill).rand(innen) }
/// Hauptknopf in Akzentfarbe
pub fn knopf<'a>(s: impl text::IntoFragment<'a>, m: Option<Message>, f: Farben) -> Halt<'a, Message> { let an = m.is_some(); Halt::neu(container(tx(s, 15.0, stil::halbfett(), f.auf)).height(knapp(44.0)).align_y(Center), move |z| Aussehen { grund: if !an { stil::deck(f.akzent, 0.6) } else if z.gedrueckt { misch(f.akzent, f.text, 0.2) } else if z.drueber { misch(f.akzent, f.text, 0.1) } else { f.akzent }, linie: Color::TRANSPARENT, text: f.auf, radius: 8.0 }, f.akzent).druck_vielleicht(m).rand([0.0, klein(20.0)]) }
/// Ruhiger Knopf mit Rand
pub fn knopf_leise<'a>(s: impl text::IntoFragment<'a>, m: Option<Message>, farbe: Color, f: Farben) -> Halt<'a, Message> { let an = m.is_some(); Halt::neu(container(tx(s, 14.0, stil::halbfett(), if an { farbe } else { f.matt })).height(knapp(42.0)).align_y(Center), move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { misch(f.karte, f.sanft, 0.7) } else { f.karte }, linie: f.linie, text: farbe, radius: 8.0 }, f.akzent).druck_vielleicht(m).rand([1.0, klein(16.0)]) }
/// Auswahl zwischen wenigen Möglichkeiten
pub fn auswahl<'a>(v: Vec<(String, bool, Message)>, f: Farben) -> E<'a> { let mut r = row![].spacing(klein(8.0)); for (s, an, m) in v { r = r.push(Halt::neu(container(tx(s, 14.0, if an { stil::halbfett() } else { stil::mittel() }, f.text)).height(knapp(42.0)).align_y(Center), move |z| Aussehen { grund: if an { f.sanft } else if z.drueber { misch(f.karte, f.sanft, 0.6) } else { f.karte }, linie: if an { f.akzent } else { f.linie }, text: f.text, radius: 8.0 }, f.akzent).druck(m).rand([1.0, klein(16.0)])) } r.wrap().vertical_spacing(klein(8.0)).into() }

/// Kopf einer Seite: grosses Symbol, Titel, Unterzeile und das Feld der Marke. Hier wird nur die Schrift kleiner.
pub fn kopf<'a>(k: &Kopf, groesse: f32, rechts: Option<E<'a>>, breit: bool, f: Farben) -> E<'a> {
    let mut t = column![seitentitel(k.titel.clone(), f)].spacing(6).width(Fill); if !k.unter.is_empty() { t = t.push(tx(k.unter.clone(), 16.0, stil::schrift(), f.matt)) }
    let mut r = row![symbol_genau(k.art, groesse, f), t].spacing(24).align_y(Center); if let Some(m) = &k.marke { r = r.push(marke_genau(m, (132.0, 66.0), 20.0, 7.0, f)) }
    match rechts { Some(x) if breit => r.push(x).into(), Some(x) => column![r, x].spacing(14).into(), None => r.into() }
}
/// „Grafiktreiber 610.47“ mit dem Feld des Herstellers
pub fn treiberkarte<'a>(t: &Treiberfeld, name: &'static str, breit: bool, f: Farben) -> E<'a> {
    let bild: E = if t.marke.is_empty() { symbol("kernel", 54.0, f) } else { marke(&t.marke, (150.0, 80.0), 16.0, 8.0, f) }; let fassung = if t.marke.is_empty() && !t.modul.is_empty() && t.modul != t.stand { format!("{} {}", t.fassung, t.modul) } else { t.fassung.clone() };
    let inhalt = row![bild, column![matt(name, f), tx(fassung, 24.0, stil::fett(), f.text).line_height(1.25), tx(t.stand.clone(), 14.0, stil::halbfett(), f.ton(t.ton))].width(if breit { Shrink } else { Fill })].spacing(klein(18.0)).align_y(Center);
    container(inhalt).padding(innen(14.0, 20.0, 14.0, 14.0)).width(if breit { Shrink } else { Fill }).max_width(if breit { knapp(420.0) } else { f32::INFINITY }).style(move |_| stil::kasten(f.karte, f.linie, 12.0)).into()
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn namen_im_feld() {
        // Kurze Namen bleiben gross, zwei Wörter stehen untereinander, ein langes Wort wird kleiner, nie abgeschnitten
        let g = |n| feldschrift(n, 60.0, 27.0, 11.7); assert_eq!(g("MSI"), 11.7); assert!(g("Western Digital") >= 9.0, "{}", g("Western Digital")); assert!((6.0..8.0).contains(&g("Thermaltake")), "{}", g("Thermaltake")); assert_eq!(feldschrift("Western Digital", 132.0, 66.0, 18.0), 18.0); assert_eq!(g(""), 11.7);
    }
}
