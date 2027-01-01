// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Linienzeichen aus den Entwürfen, 24×24, Strich 2,2
use crate::daten::Seite;
use iced::{Color, Element, Theme, widget::svg};

pub const LUPE: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5";
pub const ZURUECK: &str = "M15 5l-7 7 7 7";
pub const RECHTS: &str = "M9 5l7 7-7 7";
pub const UNTEN: &str = "M6 9l6 6 6-6";
pub const HAKEN: &str = "M5 12.500l4.500 4.500L19 7.500";
pub const ZU: &str = "M6 6l12 12M18 6L6 18";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const MINUS: &str = "M5 12h14";
pub const SCHRIFT: &str = "M4 19l6-14 6 14M6.200 14h7.600M16.500 19l2.500-6 2.500 6M17.400 17h3.200";
pub const GLOCKE: &str = "M6 17V11a6 6 0 0 1 12 0v6l1.500 1.500h-15zM10 21h4";
pub const LAUT: &str = "M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 0 1 0 6M19.500 6a8 8 0 0 1 0 12";
pub const STUMM: &str = "M4 9v6h4l5 4V5L8 9zM17 9.500l5 5M22 9.500l-5 5";
pub const MIKRO: &str = "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21";
pub const MIKRO_AUS: &str = "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21M4 4l16 16";
pub const SCHLOSS: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
pub const WLAN: &str = "M3 9.5a13 13 0 0 1 18 0M6.5 13.5a8 8 0 0 1 11 0M10 17.3a3 3 0 0 1 4 0";
const WLAN_MITTEL: &str = "M6.5 13.5a8 8 0 0 1 11 0M10 17.3a3 3 0 0 1 4 0";
const WLAN_SCHWACH: &str = "M10 17.3a3 3 0 0 1 4 0";
pub const BLAUZAHN: &str = "M7 7l10 10-5 4V3l5 4L7 17";
pub const KABEL: &str = "M4 4h16v9H4zM9 20h6M12 13v7M8 8v1M12 8v1M16 8v1";
pub const VPN: &str = "M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM8.500 12l2.500 2.500 4.500-5";
pub const PERSON: &str = "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4.500 20.500a7.500 7.500 0 0 1 15 0";
pub const FINGER: &str = "M12 11v3.500a8 8 0 0 0 1 4M8.500 17.500a11 11 0 0 1-.500-4V11a4 4 0 0 1 8 0v2a9 9 0 0 0 .6 4M5 14.500V11a7 7 0 0 1 14 0v2.500";
pub const MAUS: &str = "M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 7v3";
pub const TASTEN: &str = "M3 7h18v11H3zM7 11h.1M12 11h.1M17 11h.1M8 14.500h8";
pub const DRUCKER: &str = "M7 8V3h10v5M7 17H4V8h16v9h-3M7 14h10v7H7z";
pub const OBEN: &str = "M6 15l6-6 6 6";
pub const NEU: &str = "M20 11a8 8 0 0 0-14.500-3.500L4 9M4 4v5h5M4 13a8 8 0 0 0 14.500 3.500L20 15M20 20v-5h-5";
pub const SEITE: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5";
pub const UHR: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3.500 2";
pub const INFO: &str = "M12 11v6M12 7.500v.1M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";
pub const HOCH: &str = "M12 19V6M6 12l6-6 6 6";
pub const KAMERA: &str = "M4 8h3.500l1.500-2.500h6L16.500 8H20v11H4zM12 10a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z";
pub const TASSE: &str = "M5 9h11v6.500a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4zM16 10.800h1.300a2.600 2.600 0 0 1 0 5.200H16M8.500 3v2.600M12.500 3v2.600";
pub const FLUG: &str = "M12 3v7l8 5v2l-8-3v5l3 2H9l3-2v-5l-8 3v-2l8-5V3z";
pub const HOTSPOT: &str = "M12 13a1.500 1.500 0 1 0 0-3 1.500 1.500 0 0 0 0 3zM12 13v8M8 15.500a5.500 5.500 0 1 1 8 0M5.500 18a9 9 0 1 1 13 0";
pub const MOBIL: &str = "M5 20v-4M10 20v-7M15 20V9M20 20V5";
pub const GLOBUS: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3.500 12h17M12 3c3 3 3.500 6 3.500 9s-.500 6-3.500 9c-3-3-3.500-6-3.500-9s.500-6 3.500-9z";
pub const HANDY: &str = "M7 3h10v18H7zM10.500 18h3";
pub const TABLET: &str = "M5 3h14v18H5zM10 18h4";
pub const PC: &str = "M4 5h16v11H4zM2 20h20";

pub fn wlan(staerke: u8) -> &'static str { match staerke { 60.. => WLAN, 30..60 => WLAN_MITTEL, _ => WLAN_SCHWACH } }
/// Farbiges Symbol eines Bereichs, im gewählten Symbolsatz (quellen/symbole)
pub fn seite(s: Seite) -> &'static [u8] {
    symbole::bild("schale", match s {
        Seite::Bildschirm => "e-bildschirm", Seite::Ton => "e-ton", Seite::Aussehen => "e-aussehen", Seite::Internet | Seite::Kabel | Seite::Wlan | Seite::Vpn | Seite::Proxy => "e-internet", Seite::Geraete => "e-geraete", Seite::Apps => "e-apps", Seite::Energie => "e-energie", Seite::Sicherheit | Seite::Benutzer => "e-sicherheit", Seite::System => "e-system",
        Seite::Handy => return symbole::bild("einstellungen", "e-handy"),
        Seite::Schriften => "e-schriften", Seite::Bluetooth => "e-bluetooth", Seite::Maus => "e-maus", Seite::Tastatur => "e-tastatur", Seite::Drucker => "e-drucker", Seite::Firewall => "e-firewall", Seite::Zeit => "e-zeit", Seite::Info => "e-info", Seite::Wiederherstellung => "e-wiederherstellung",
    })
}
pub fn farbig<'a, M: 'a>(d: &'static [u8], px: f32, da: f32) -> Element<'a, M> { svg::Svg::new(svg::Handle::from_memory(d)).width(px).height(px).opacity(da).into() }
pub fn bild<'a, M: 'a>(s: Seite, px: f32, da: f32) -> Element<'a, M> { farbig(seite(s), px, da) }
pub fn linie<'a, M: 'a>(pfad: &str, px: f32, farbe: Color) -> Element<'a, M> {
    let t = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{pfad}" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##);
    svg::Svg::new(svg::Handle::from_memory(t.into_bytes())).width(px).height(px).style(move |_: &Theme, _| svg::Style { color: Some(Color { a: 1.0, ..farbe }) }).opacity(farbe.a).into()
}
/// Angedeutetes Fenster und Taskleiste in den Farben eines Designs, liegt über dessen Hintergrundbild. `eigen`: Umrandung so kräftig wie bei den Designs
pub fn designfenster<'a, M: 'a>(s: &kern::designs::Satz, eigen: bool, (b, h): (f32, f32), da: f32) -> Element<'a, M> {
    let c = |v: u32| format!("#{v:06x}"); let (karte, feld, linie, akzent, weich, rahmen, text) = (c(s.karte), c(s.feld), c(s.linie), c(s.akzent), c(s.weich), c(s.rahmen), c(kern::designs::misch(s.matt, s.karte, 0.45))); let dick = if eigen { 1.8 } else { 0.9 };
    let t = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 90" preserveAspectRatio="none"><rect x="33" y="17" width="94" height="54" rx="5.500" fill="#0a1222" opacity=".22"/><clipPath id="f"><rect x="33" y="14" width="94" height="54" rx="5"/></clipPath><g clip-path="url(#f)"><rect x="33" y="14" width="94" height="54" fill="{karte}"/><rect x="33" y="14" width="94" height="10" fill="{feld}"/><rect x="33" y="24" width="28" height="44" fill="{feld}"/><rect x="33" y="23.500" width="94" height=".6" fill="{linie}"/><rect x="36" y="28" width="22" height="7" rx="2" fill="{weich}"/><rect x="36" y="29.500" width="1.400" height="4" rx=".7" fill="{akzent}"/><rect x="40" y="30.500" width="13" height="2" rx="1" fill="{text}"/><rect x="40" y="40" width="11" height="2" rx="1" fill="{linie}"/><rect x="40" y="47" width="14" height="2" rx="1" fill="{linie}"/><rect x="67" y="30" width="34" height="3" rx="1.500" fill="{text}"/><rect x="67" y="38" width="52" height="2.400" rx="1.200" fill="{linie}"/><rect x="67" y="43.500" width="44" height="2.400" rx="1.200" fill="{linie}"/><rect x="95" y="54" width="25" height="8" rx="2.500" fill="{akzent}"/><rect x="67" y="54" width="25" height="8" rx="2.500" fill="{weich}"/></g><rect x="33" y="14" width="94" height="54" rx="5" fill="none" stroke="{rahmen}" stroke-width="{dick}"/><rect y="79.400" width="160" height="10.600" fill="{karte}"/><rect y="79.400" width="160" height=".6" fill="{linie}"/><rect x="67" y="82.500" width="5.500" height="5.500" rx="1.500" fill="{akzent}"/><rect x="75" y="82.500" width="5.500" height="5.500" rx="1.500" fill="{linie}"/><rect x="83" y="82.500" width="5.500" height="5.500" rx="1.500" fill="{linie}"/><rect x="91" y="82.500" width="5.500" height="5.500" rx="1.500" fill="{linie}"/></svg>"##);
    svg::Svg::new(svg::Handle::from_memory(t.into_bytes())).width(b).height(h).content_fit(iced::ContentFit::Fill).opacity(da).into()
}
/// Kachel «Berge, gezeichnet»: die Berge in den Farben des Designs; nur oben rund, darunter steht der Name
pub fn berge<'a, M: 'a>(f: crate::stil::Farben, b: f32, h: f32) -> Element<'a, M> {
    let hex = |c: Color| { let c = c.into_rgba8(); u32::from_be_bytes([0, c[0], c[1], c[2]]) };
    let t = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 90"><clipPath id="r"><path d="M0 90V9a9 9 0 0 1 9-9h142a9 9 0 0 1 9 9v81z"/></clipPath><g clip-path="url(#r)"><rect width="160" height="90" fill="#{:06x}"/><g transform="translate(0 27.8) scale(.11111)">{}</g></g></svg>"##, hex(f.grund), kern::designs::landschaft::inhalt(f.berge.map(hex)));
    svg::Svg::new(svg::Handle::from_memory(t.into_bytes())).width(b).height(h).opacity(f.da).into()
}
