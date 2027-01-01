// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Linienzeichen 24×24 wie in den Einstellungen und Menüs des Desktops, dazu die farbigen Symbole aus dem Crate `symbole`
use iced::{Color, Element, Theme, widget::svg};
pub const MENUE: &str = "M4 6.500h16M4 12h16M4 17.500h16";
pub const RECHTS: &str = "M9 5l7 7-7 7";
pub const LINKS: &str = "M15 5l-7 7 7 7";
pub const RECHTS2: &str = "M6 5l7 7-7 7M12.5 5l7 7-7 7";
pub const LINKS2: &str = "M18 5l-7 7 7 7M11.5 5l-7 7 7 7";
pub const UNTEN: &str = "M6 9l6 6 6-6";
pub const INFO: &str = "M12 11v6M12 7.500v.1M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";
pub const HAKEN: &str = "M5 12.500l4.500 4.500L19 7.500";
pub const ZU: &str = "M6 6l12 12M18 6L6 18";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const MINUS: &str = "M5 12h14";
pub const LUPE: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5";
pub const NEU: &str = "M20 11a8 8 0 0 0-14.500-3.500L4 9M4 4v5h5M4 13a8 8 0 0 0 14.500 3.500L20 15M20 20v-5h-5";
pub const EIMER: &str = "M4 6.500h16M9 6.500V3.500h6v3M6 6.500l1 13.500a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1l1-13.500M10 11v5.500M14 11v5.500";
pub const VERLAUF: &str = "M4 12a8 8 0 1 0 2.600-5.900L4 8.500M4 4v4.500h4.500M12 8v4.300l3 1.700";
pub const RUECK: &str = "M8.500 6H19a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H8.500L3 12zM11.500 9.500l5 5M16.500 9.500l-5 5";
pub const KALENDER: &str = "M5 5.500h14a1 1 0 0 1 1 1V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6.500a1 1 0 0 1 1-1zM4 10h16M8.500 3.500v4M15.500 3.500v4";
/// Fenster vor anderen Fenstern, und zurück
pub const OBENAUF: &str = "M20 12V6a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h5M8 12.500V9h3.500M8 9l4.500 4.500|M14 14.500h7a1 1 0 0 1 1 1V20a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-4.500a1 1 0 0 1 1-1z";
pub const ZURUECK: &str = "M20 12V6a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h5M12.500 10v3.500H9M12.500 13.500L8 9|M14 14.500h7a1 1 0 0 1 1 1V20a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-4.500a1 1 0 0 1 1-1z";
pub const TASTEN: &str = "|M4 4h4v4H4zM10 4h4v4h-4zM16 4h4v4h-4zM4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4zM4 16h4v4H4zM10 16h4v4h-4zM16 16h4v4h-4z";
pub const BITS: &str = "M6.500 4a2.500 2.500 0 0 1 2.500 2.500v2a2.500 2.500 0 0 1-5 0v-2A2.500 2.500 0 0 1 6.500 4zM14.500 5.500L17 4v7M7 13.500V20M4.500 15L7 13.500M16.500 13a2.500 2.500 0 0 1 2.500 2.500v2a2.500 2.500 0 0 1-5 0v-2a2.500 2.500 0 0 1 2.500-2.500z";
pub const AUGE: &str = "M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
pub const AUGE_ZU: &str = "M4.500 4.500l15 15M9.900 5.700A9.500 9.500 0 0 1 12 5.500c6 0 9.500 6.500 9.500 6.500a17 17 0 0 1-2.800 3.500M6.300 7.500A16.500 16.500 0 0 0 2.500 12S6 18.500 12 18.500a9.500 9.500 0 0 0 4-.9M10 10a3 3 0 0 0 4 4";
/// Achsen mit einer Kurve
pub const KURVE: &str = "M4 3.500V20h16.500M7 15.500c2.500-11 5-9 6.500-5s3.500 4 6-5";
pub const MITTE: &str = "M12 3v4M12 17v4M3 12h4M17 12h4M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z";

pub fn linie<'a, M: 'a>(pfad: &str, px: f32, farbe: Color) -> Element<'a, M> {
    let (l, v) = pfad.split_once('|').unwrap_or((pfad, "")); let t = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{l}" fill="none" stroke="#000" stroke-width="1.900" stroke-linecap="round" stroke-linejoin="round"/><path d="{v}" fill="#000"/></svg>"##);
    svg::Svg::new(svg::Handle::from_memory(t.into_bytes())).width(px).height(px).style(move |_: &Theme, _| svg::Style { color: Some(Color { a: 1.0, ..farbe }) }).opacity(farbe.a).into()
}
/// Farbiges Symbol einer Seite
pub fn bild<'a, M: 'a>(s: crate::konfig::Seite, px: f32, da: f32) -> Element<'a, M> {
    use crate::{einheiten::Gebiet::*, konfig::Seite::*};
    let name = match s { Standard => "standard", Wissenschaftlich => "wissenschaftlich", Grafik => "grafik", Programmierer => "programmierer", Datum => "datum", Konverter(g) => match g { Waehrung => "waehrung", Laenge => "laenge", Volumen => "volumen", Masse => "masse", Temperatur => "temperatur", Energie => "energie", Flaeche => "flaeche", Tempo => "tempo", Zeit => "zeit", Leistung => "leistung", Daten => "daten", Druck => "druck", Winkel => "winkel" } };
    svg::Svg::new(svg::Handle::from_memory(symbole::bild("rechner", name))).width(px).height(px).opacity(da).into()
}
