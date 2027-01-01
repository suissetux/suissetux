// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Linienzeichen 24×24 wie in den Einstellungen und in den Menüs des Desktops (quellen/grafik/aktionen.py); nach | stehen gefüllte Teile
use iced::{Color, Element, Theme, widget::svg};
pub const LUPE: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5";
pub const ZURUECK: &str = "M15 5l-7 7 7 7";
pub const RECHTS: &str = "M9 5l7 7-7 7";
pub const UNTEN: &str = "M6 9l6 6 6-6";
pub const HAKEN: &str = "M5 12.500l4.500 4.500L19 7.500";
pub const ZU: &str = "M6 6l12 12M18 6L6 18";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const MINUS: &str = "M5 12h14";
pub const OBEN: &str = "M6 15l6-6 6 6";
pub const NEU: &str = "M20 11a8 8 0 0 0-14.500-3.500L4 9M4 4v5h5M4 13a8 8 0 0 0 14.500 3.500L20 15M20 20v-5h-5";
pub const SEITE: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5";
pub const UHR: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3.500 2";
pub const INFO: &str = "M12 11v6M12 7.500v.1M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";
pub const HOCH: &str = "M12 19V6M6 12l6-6 6 6";
pub const PC: &str = "M4 5h16v11H4zM2 20h20";
pub const SCHLOSS: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
pub const PERSON: &str = "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4.500 20.500a7.500 7.500 0 0 1 15 0";
pub const SPEICHERN: &str = "M5 3.500h11.500L20.500 7.500V19.500a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V4.500a1 1 0 0 1 1-1zM8 3.500V8.500h7V3.500M8 20.500V14h8.500v6.500";
pub const DRUCKEN: &str = "M7 8V3h10v5M7 17H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1h16a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-3M7 14h10v7H7z";
pub const SCANNEN: &str = "M4 10.500L19 4M4 11h16a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1zM7 15h7";
pub const KOPIEREN: &str = "M10 8h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM5.500 16H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v.5";
pub const EINFUEGEN: &str = "M8.500 4.500H5a1 1 0 0 0-1 1V20a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1V5.500a1 1 0 0 0-1-1h-3.500M9 3h6v4H9zM8 12h8M8 16h5";
pub const EIMER: &str = "M4 6.500h16M9 6.500V3.500h6v3M6 6.500l1 13.500a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1l1-13.500M10 11v5.500M14 11v5.500";
pub const STIFT: &str = "M4 20l1-4.500L16.500 4a1.500 1.500 0 0 1 2.100 0L20 5.400a1.500 1.500 0 0 1 0 2.100L8.500 19zM14 6.500l3.500 3.500";
pub const ZURUECKNEHMEN: &str = "M8.500 4.500L4 9l4.500 4.500M4 9h10.500a5.500 5.500 0 0 1 0 11H9";
pub const WIEDERHOLEN: &str = "M15.500 4.500L20 9l-4.500 4.500M20 9H9.500a5.500 5.500 0 0 0 0 11H15";
pub const RESET: &str = "M4.500 12a7.500 7.500 0 1 0 2.500-5.600L4.500 8.700M4.500 4v5h5";
pub const ALLES: &str = "M4 7V5a1 1 0 0 1 1-1h2M11 4h2M17 4h2a1 1 0 0 1 1 1v2M20 11v2M20 17v2a1 1 0 0 1-1 1h-2M13 20h-2M7 20H5a1 1 0 0 1-1-1v-2M4 13v-2M8.500 8.500h7v7h-7z";
pub const GROESSE: &str = "M20 10V4h-6M4 14v6h6M20 4l-6.500 6.500M4 20l6.500-6.500";
pub const EXTERN: &str = "M13 4h7v7M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5";
pub const TAUSCHEN: &str = "M4 8h15M15.500 4.500L19 8l-3.500 3.500M20 16H5M8.500 12.500L5 16l3.500 3.500";
pub const BLAETTER: &str = "M8 3h7l4 4v9a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM15 21H5a1 1 0 0 1-1-1V8";
pub const RUNTER: &str = "M12 4v15M5.500 12.500L12 19l6.500-6.500";
pub const WHOCH: &str = "M5.500 15.500L12 9l6.500 6.500";
pub const WRUNTER: &str = "M5.500 9l6.500 6.500L18.500 9";
pub const WLINKS: &str = "M15 5.500L8.500 12l6.500 6.500";
pub const WRECHTS: &str = "M9 5.500l6.500 6.500L9 18.500";
pub const LADEN: &str = "M12 4v11M6.500 10L12 15.500 17.500 10M4.500 20h15";
pub const SORTIEREN: &str = "M7 4v16M3.500 16.500L7 20l3.500-3.500M13 6h8M13 11h6M13 16h4";
pub const KACHELN: &str = "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z";
pub const LISTE: &str = "M9 6h12M9 12h12M9 18h12|M3.0 6a1.5 1.5 0 1 1 3.0 0 1.5 1.5 0 1 1 -3.0 0zM3.0 12a1.5 1.5 0 1 1 3.0 0 1.5 1.5 0 1 1 -3.0 0zM3.0 18a1.5 1.5 0 1 1 3.0 0 1.5 1.5 0 1 1 -3.0 0z";
pub const VORSCHAU: &str = "M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
pub const VOLLBILD: &str = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5";
pub const BREITE: &str = "M3 5v14M21 5v14M6.500 12h11M9 9l-2.800 3L9 15M15 9l2.800 3L15 15";
pub const SEITEN: &str = "M3 5h8v14H3zM13 5h8v14h-8z";
pub const FENSTER: &str = "M21 11V5a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h7M3 9h18M17.500 14v7M14 17.500h7";
pub const TASTEN: &str = "M3 7h18v11H3zM8 14.500h8|M5.9 11a1.1 1.1 0 1 1 2.2 0 1.1 1.1 0 1 1 -2.2 0zM10.9 11a1.1 1.1 0 1 1 2.2 0 1.1 1.1 0 1 1 -2.2 0zM15.9 11a1.1 1.1 0 1 1 2.2 0 1.1 1.1 0 1 1 -2.2 0z";
pub const ZAUBER: &str = "M4 20L14.500 9.500M17 3v4M15 5h4M8 4v3M6.500 5.500h3M19 12v3M17.500 13.500h3";
pub const DREHEN_L: &str = "M4 11a7 7 0 1 1 2.500 6.500M4 5.500V11h5.500";
pub const DREHEN_R: &str = "M20 11a7 7 0 1 0-2.500 6.500M20 5.500V11h-5.500";
pub const SPIEGELN: &str = "M12 3v18M9 7v10H3.500zM15 7v10h5.500z";
pub const ZUSCHNEIDEN: &str = "M7 2.500V17h14.500M2.500 7H17v14.500";
pub const FARBE: &str = "M12 3C8.500 7 6 10.500 6 14a6 6 0 0 0 12 0c0-3.500-2.500-7-6-11z";
pub const SONNE: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400";
pub const KONTRAST: &str = "M12 3C8.500 7 6 10.500 6 14a6 6 0 0 0 12 0c0-3.500-2.500-7-6-11z|M12 5v14a5 5 0 0 0 5-5c0-3-2-6-5-9z";
pub const MESSEN: &str = "M3 15L15 3l6 6L9 21zM7 11l2 2M10 8l3 3M13 5l2 2";
pub const ZUSAMMEN: &str = "M7 8.500v7M7 8.500c1 4 4 5.500 7.500 5.500M7 3.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM17 11.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM7 15.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z";
pub const BRIEF: &str = "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM3.500 6.500l8.500 7 8.500-7";
pub const KLAMMER: &str = "M19.500 11.500l-7.800 7.800a4.700 4.700 0 0 1-6.700-6.700l8.300-8.300a3.200 3.200 0 0 1 4.500 4.500l-8 8a1.600 1.600 0 0 1-2.300-2.300l7-7";
pub const ORDNER: &str = "M3 18.500v-13a1 1 0 0 1 1-1h5l2.500 3H20a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z";
pub const ORDNER_AUF: &str = "M5.500 19.500H18a1.500 1.500 0 0 0 1.400-1l2.200-6.500a.8.800 0 0 0-.8-1H7.500a1.500 1.500 0 0 0-1.400 1zM5.500 19.500A2 2 0 0 1 3 17.500V5.500a1 1 0 0 1 1-1h4.500l2.500 3h7a1 1 0 0 1 1 1V11";
pub const REGLER: &str = "M4 7h8M17 7h3M4 17h3M12 17h8M14.500 4.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM9.500 14.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z";
pub const STERN: &str = "M12 3.500l2.600 5.400 5.900.8-4.300 4.100 1 5.900L12 16.900l-5.200 2.800 1-5.900L3.500 9.700l5.900-.8z";
pub const ACHTUNG: &str = "M12 4L21.500 20h-19zM12 10v4.500|M10.8 17.2a1.2 1.2 0 1 1 2.4 0 1.2 1.2 0 1 1 -2.4 0z";
pub const TEILEN: &str = "M8.200 10.700l7.600-4M8.200 13.300l7.600 4M5.500 9.200a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM18.500 2.700a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM18.500 15.700a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600z";
pub const WOLKE: &str = "M7 18a4.500 4.500 0 0 1-.5-9 6 6 0 0 1 11.500 1.500A3.800 3.800 0 0 1 18 18M12 20v-8M9 14.500L12 11.500l3 3";
pub const BLATT_NEU: &str = "M19 11V8.500L13.500 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h5M13 3v6h6M17.500 14v7M14 17.500h7";
pub const BLATT_WEG: &str = "M19 11V8.500L13.500 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h5M13 3v6h6M15 15l5.500 5.500M20.500 15L15 20.500";
pub const BLATT_TEXT: &str = "M6 3h7.500L19 8.500V20a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM8.500 12.500h7M8.500 16.500h7";
pub const LAUFWERK: &str = "M8 9h8v11a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1zM9.500 9V3h5v6";
pub const NETZ: &str = "M9 3v5M15 3v5M6 8h12v3.500a6 6 0 0 1-12 0zM12 17.500V21";
pub const MENUE: &str = "M4 6.500h16M4 12h16M4 17.500h16";
pub const SCHRIFT_: &str = "M3 14L7 4l4 10M4.500 10.500h5M12.500 17l3 3L21 13";
pub const ETIKETT: &str = "M4 4h8.500L21 12.500 12.500 21 4 12.500z|M6.9 8.5a1.6 1.6 0 1 1 3.2 0 1.6 1.6 0 1 1 -3.2 0z";
pub const UMKEHREN: &str = "M7 20V4M3.500 7.500L7 4l3.500 3.500M13 18h8M13 13h6M13 8h4";
pub const KREUZ: &str = "M6 6l12 12M18 6L6 18";
pub const PAUSE: &str = "M8 5v14M16 5v14";

pub fn linie<'a, M: 'a>(pfad: &str, px: f32, farbe: Color) -> Element<'a, M> {
    let (l, v) = pfad.split_once('|').unwrap_or((pfad, "")); let t = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{l}" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="{v}" fill="#000"/></svg>"##);
    svg::Svg::new(svg::Handle::from_memory(t.into_bytes())).width(px).height(px).style(move |_: &Theme, _| svg::Style { color: Some(Color { a: 1.0, ..farbe }) }).opacity(farbe.a).into()
}
/// Farbige Symbole im Stil des Ordners (quellen/symbole)
#[derive(Clone, Copy, Debug, PartialEq, Eq)] #[allow(missing_docs)]
pub enum Symbol { Bearbeiten, Beidseitig, Bilder, Drehen, Drucken, Einstellungen, Frage, Freigabe, Hoch, Leeren, Loeschen, Mail, Netzscanner, Oberflaeche, Ordnen, Pdf, Profile, Runter, Scannen, Schloss, Stapel, Suiscanner, Tasten, Texterkennung, Ueber, Uebernehmen, Verschraenken, Warnung, Wiederherstellen }
pub fn bild<'a, M: 'a>(s: Symbol, px: f32, da: f32) -> Element<'a, M> { let name = match s { Symbol::Bearbeiten => "bearbeiten", Symbol::Beidseitig => "beidseitig", Symbol::Bilder => "bilder", Symbol::Drehen => "drehen", Symbol::Drucken => "drucken", Symbol::Einstellungen => "einstellungen", Symbol::Frage => "frage", Symbol::Freigabe => "freigabe", Symbol::Hoch => "hoch", Symbol::Leeren => "leeren", Symbol::Loeschen => "loeschen", Symbol::Mail => "mail", Symbol::Netzscanner => "netzscanner", Symbol::Oberflaeche => "oberflaeche", Symbol::Ordnen => "ordnen", Symbol::Pdf => "pdf", Symbol::Profile => "profile", Symbol::Runter => "runter", Symbol::Scannen => "scannen", Symbol::Schloss => "schloss", Symbol::Stapel => "stapel", Symbol::Suiscanner => "suiscanner", Symbol::Tasten => "tasten", Symbol::Texterkennung => "texterkennung", Symbol::Ueber => "ueber", Symbol::Uebernehmen => "uebernehmen", Symbol::Verschraenken => "verschraenken", Symbol::Warnung => "warnung", Symbol::Wiederherstellen => "wiederherstellen" }; svg::Svg::new(svg::Handle::from_memory(symbole::bild("scanner", name))).width(px).height(px).opacity(da).into() }
