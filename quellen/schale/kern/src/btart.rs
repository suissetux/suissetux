// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was für ein Bluetooth-Gerät ist das? Eine Stelle für Schnelleinstellungen und Einstellungen, samt Linienzeichen (24×24).
//! BlueZ liefert ein „Icon“, aber nicht für jedes Gerät (neuere Kopfhörer mit Bluetooth LE haben keins). Dann helfen Geräteklasse, Erscheinung, Dienste und zuletzt der Name.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Art { #[default] Unbekannt, Spiel, Headset, Kopfhoerer, Lautsprecher, Mikrofon, Tastatur, Maus, Stift, Handy, Pc, Uhr, Kamera, Drucker, Bildschirm, Fernbedienung }
impl Art {
    pub const ALLE: [Art; 16] = [Art::Unbekannt, Art::Spiel, Art::Headset, Art::Kopfhoerer, Art::Lautsprecher, Art::Mikrofon, Art::Tastatur, Art::Maus, Art::Stift, Art::Handy, Art::Pc, Art::Uhr, Art::Kamera, Art::Drucker, Art::Bildschirm, Art::Fernbedienung];
    /// Farbiges Bild für Taskleiste, Karte und Mitteilungen (Crate quellen/symbole, Gruppe schale)
    pub fn bild(self) -> &'static str { match self { Self::Unbekannt => ":bt-unbekannt", Self::Spiel => ":bt-spiel", Self::Headset => ":bt-headset", Self::Kopfhoerer => ":bt-kopfhoerer", Self::Lautsprecher => ":bt-lautsprecher", Self::Mikrofon => ":bt-mikrofon", Self::Tastatur => ":bt-tastatur", Self::Maus => ":bt-maus", Self::Stift => ":bt-stift", Self::Handy => ":bt-handy", Self::Pc => ":bt-pc", Self::Uhr => ":bt-uhr", Self::Kamera => ":bt-kamera", Self::Drucker => ":bt-drucker", Self::Bildschirm => ":bt-bildschirm", Self::Fernbedienung => ":bt-fernbedienung" } }
    pub fn zeichen(self) -> &'static str { match self {
        Self::Unbekannt => "M7 7l10 10-5 4V3l5 4L7 17",
        Self::Spiel => "M8 7h8a5 5 0 0 1 4.900 4l.900 4.600a2.500 2.500 0 0 1-4.400 2L15.600 15.500H8.400L6.600 17.600a2.500 2.500 0 0 1-4.400-2L3.100 11A5 5 0 0 1 8 7zM8.300 9.600v3.200M6.700 11.200h3.200M15.300 12.300v.01M17.300 10.200v.01",
        Self::Headset => "M4 14v-2.500a8 8 0 0 1 16 0V14M4 13h3.200v5.500H5.500A1.500 1.500 0 0 1 4 17zM20 13h-3.200v5.500h1.700A1.500 1.500 0 0 0 20 17zM18.500 18.500c0 1.700-1.600 2.500-4 2.500H12.500",
        Self::Kopfhoerer => "M4 15.500V12a8 8 0 0 1 16 0v3.500M4 14h3.500v6H5.500A1.500 1.500 0 0 1 4 18.500zM20 14h-3.500v6h2a1.500 1.500 0 0 0 1.500-1.500z",
        Self::Lautsprecher => "M7 3h10a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM12 11a3.300 3.300 0 1 0 0 6.600 3.300 3.300 0 0 0 0-6.600zM12 6.800v.01",
        Self::Mikrofon => "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21",
        Self::Tastatur => "M3 7h18v11H3zM7 11h.1M12 11h.1M17 11h.1M8 14.500h8",
        Self::Maus => "M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 7v3",
        Self::Stift => "M3 6h18v13H3zM9 16l.6-2.600L15.500 7.500l2 2-5.900 5.900z",
        Self::Handy => "M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM11 18h2",
        Self::Pc => "M4 5h16v11H4zM2 20h20",
        Self::Uhr => "M9 7h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM9.500 7l.5-4h4l.5 4M9.500 17l.5 4h4l.5-4M12 10v2.200l1.400 1",
        Self::Kamera => "M4 8h4l1.5-2.500h5L16 8h4v11H4zM12 10.200a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
        Self::Drucker => "M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7z",
        Self::Bildschirm => "M3 5h18v12H3zM9 21h6M12 17v4",
        Self::Fernbedienung => "M9.500 3h5a1.500 1.500 0 0 1 1.500 1.500v15a1.500 1.500 0 0 1-1.500 1.500h-5A1.500 1.500 0 0 1 8 19.500v-15A1.500 1.500 0 0 1 9.500 3zM12 7v.01M12 11.500v.01M12 15.500v.01",
    } }
}
/// Was BlueZ über ein Gerät sagt
#[derive(Clone, Copy, Debug, Default)]
pub struct Angaben<'a> { pub icon: &'a str, pub klasse: u32, pub erscheinung: u16, pub dienste: &'a [String], pub name: &'a str }

fn nach_icon(i: &str) -> Art { match i {
    "input-gaming" | "input-gamepad" => Art::Spiel, "input-keyboard" => Art::Tastatur, "input-mouse" | "input-touchpad" => Art::Maus, "input-tablet" => Art::Stift, "input-remote" | "input-tvremote" => Art::Fernbedienung,
    "audio-headset" => Art::Headset, "audio-headphones" => Art::Kopfhoerer, "audio-input-microphone" => Art::Mikrofon, "phone" => Art::Handy, "computer" => Art::Pc, "camera-photo" | "camera-video" => Art::Kamera, "printer" => Art::Drucker, "video-display" => Art::Bildschirm, "multimedia-player" => Art::Lautsprecher,
    i if i.starts_with("audio") => Art::Lautsprecher, _ => Art::Unbekannt } }
/// Bluetooth LE: „Appearance“, die oberen zehn Bit sind die Gruppe
fn nach_erscheinung(a: u16) -> Art { match (a >> 6, a & 0x3f) {
    (0x0f, 1) => Art::Tastatur, (0x0f, 2 | 9) => Art::Maus, (0x0f, 3 | 4) => Art::Spiel, (0x0f, 5 | 7) => Art::Stift, (0x0f, 10) => Art::Fernbedienung, (0x2a, _) => Art::Spiel,
    (0x25, 2) => Art::Headset, (0x25 | 0x29, _) => Art::Kopfhoerer, (0x21, _) => Art::Lautsprecher, (0x22, _) => Art::Mikrofon, (0x01, _) => Art::Handy, (0x02, _) => Art::Pc, (0x03, _) => Art::Uhr, (0x05, _) => Art::Bildschirm, (0x06, _) => Art::Fernbedienung, _ => Art::Unbekannt } }
/// Klassisches Bluetooth: Hauptgruppe Bit 8–12, Untergruppe Bit 2–7
fn nach_klasse(k: u32) -> Art { let unter = (k >> 2) & 0x3f; match (k >> 8) & 0x1f {
    1 => Art::Pc, 2 => Art::Handy, 4 => match unter { 1 | 2 => Art::Headset, 4 => Art::Mikrofon, 6 => Art::Kopfhoerer, 11..=13 => Art::Kamera, 14 | 15 => Art::Bildschirm, 18 => Art::Spiel, 0 => Art::Unbekannt, _ => Art::Lautsprecher },
    5 => match (unter >> 4, unter & 0xf) { (_, 1 | 2) => Art::Spiel, (_, 3) => Art::Fernbedienung, (_, 5) => Art::Stift, (1 | 3, _) => Art::Tastatur, (2, _) => Art::Maus, _ => Art::Unbekannt },
    6 => match unter { u if u & 0x20 != 0 => Art::Drucker, u if u & 0x08 != 0 => Art::Kamera, u if u & 0x04 != 0 => Art::Bildschirm, _ => Art::Unbekannt }, 7 => if unter == 1 { Art::Uhr } else { Art::Unbekannt }, 8 => if unter == 4 { Art::Spiel } else { Art::Unbekannt }, _ => Art::Unbekannt } }
pub fn art(a: &Angaben) -> Art {
    let n = a.name.to_lowercase(); let hat = |w: &[&str]| w.iter().any(|w| n.contains(w)); let dienst = |k: &str| a.dienste.iter().any(|d| d.to_lowercase().starts_with(&format!("0000{k}-"))); let hid = dienst("1812") || dienst("1124");
    let mut r = nach_icon(a.icon); if r == Art::Unbekannt { r = nach_erscheinung(a.erscheinung) } if r == Art::Unbekannt { r = nach_klasse(a.klasse) }
    // Spielcontroller geben sich je nach Betriebsart auch als Tastatur oder Maus aus
    let steuer = hat(&["xbox", "gamepad", "game pad", "dualsense", "dualshock", "joy-con", "joycon", "pro controller", "wireless controller", "8bitdo", "stadia", "joystick", "gamesir", "steam controller", "luna controller", "shield controller"]) || (hid && hat(&["controller"]));
    if steuer && matches!(r, Art::Unbekannt | Art::Tastatur | Art::Maus | Art::Stift) && !hat(&["keyboard", "headset"]) { return Art::Spiel }
    let ohr = hat(&["headphone", "kopfhörer", "earbuds", "buds", "airpods", "earphone", "ear (", "quietcomfort", "wh-1000", "wf-1000", "momentum"]); let headset = hat(&["headset"]);
    if matches!(r, Art::Unbekannt | Art::Lautsprecher) { if headset { return Art::Headset } if ohr { return Art::Kopfhoerer } }
    if r != Art::Unbekannt { return r }
    if hat(&["keyboard", "tastatur"]) { return Art::Tastatur } if hat(&["mouse", "maus"]) { return Art::Maus } if hat(&["watch"]) { return Art::Uhr }
    if hat(&["speaker", "soundbar", "lautsprecher", "soundlink", "boombox"]) { return Art::Lautsprecher }
    if dienst("1108") || dienst("111e") { return Art::Headset } if dienst("110b") || dienst("184e") { return Art::Kopfhoerer } Art::Unbekannt
}
#[cfg(test)]
mod tests {
    use super::*;
    fn a(icon: &str, klasse: u32, erscheinung: u16, dienste: &[&str], name: &str) -> Art { let d: Vec<String> = dienste.iter().map(|d| format!("0000{d}-0000-1000-8000-00805f9b34fb")).collect(); art(&Angaben { icon, klasse, erscheinung, dienste: &d, name }) }
    #[test] fn echte_geraete() {
        for (ist, soll, wer) in [
            (a("input-gaming", 0, 0x03c4, &["1812", "180f"], "Xbox Wireless Controller"), Art::Spiel, "Xbox LE"), (a("input-gaming", 0x000508, 0, &["1124"], "Xbox Wireless Controller"), Art::Spiel, "Xbox klassisch"), (a("", 0, 0, &[], "Xbox Wireless Controller"), Art::Spiel, "Xbox noch ohne Angaben"),
            (a("input-gaming", 0x002508, 0, &["1124"], "DualSense Wireless Controller"), Art::Spiel, "PS5"), (a("", 0x002508, 0, &["1124"], "Pro Controller"), Art::Spiel, "Switch"), (a("input-keyboard", 0x002540, 0, &["1124"], "8BitDo Zero 2"), Art::Spiel, "8BitDo als Tastatur"), (a("input-mouse", 0, 0x03c2, &["1812"], "GameSir-T4"), Art::Spiel, "GameSir als Maus"),
            (a("audio-headset", 0x240404, 0, &["110b", "111e"], "WH-1000XM4"), Art::Headset, "Sony"), (a("audio-headphones", 0x240418, 0, &["110b"], "Bose QC45"), Art::Kopfhoerer, "Bose"), (a("", 0, 0x0941, &["184e"], "Galaxy Buds3 Pro"), Art::Kopfhoerer, "LE Audio"), (a("", 0, 0x0942, &[], "Jabra"), Art::Headset, "LE-Headset"), (a("audio-card", 0x240414, 0, &["110b", "111e"], "JBL Flip 6"), Art::Lautsprecher, "JBL"), (a("audio-card", 0x240400, 0, &["110b"], "AirPods Pro"), Art::Kopfhoerer, "AirPods"), (a("", 0, 0, &["110b", "111e"], "Arctis 7"), Art::Headset, "nur Dienste"),
            (a("input-mouse", 0, 0x03c2, &["1812"], "MX Master 3S"), Art::Maus, "Maus"), (a("input-keyboard", 0, 0x03c1, &["1812"], "MX Keys"), Art::Tastatur, "Tastatur"), (a("", 0, 0x03c1, &["1812"], "K380"), Art::Tastatur, "Tastatur ohne Icon"), (a("input-tablet", 0, 0, &[], "Wacom Intuos"), Art::Stift, "Wacom"),
            (a("phone", 0x5a020c, 0, &["110a"], "Pixel 9"), Art::Handy, "Handy"), (a("computer", 0x2a010c, 0, &[], "Notebook"), Art::Pc, "PC"), (a("", 0, 0x00c2, &[], "Galaxy Watch"), Art::Uhr, "Uhr"), (a("printer", 0, 0, &[], "Selphy"), Art::Drucker, "Drucker"), (a("camera-photo", 0, 0, &[], "EOS"), Art::Kamera, "Kamera"), (a("video-display", 0x08043c, 0, &[], "TV"), Art::Bildschirm, "TV"),
            (a("", 0, 0, &[], "LED Controller"), Art::Unbekannt, "Lampe ist kein Gamepad"), (a("audio-headset", 0, 0, &[], "Xbox Wireless Headset"), Art::Headset, "Headset mit Namen Xbox"), (a("", 0, 0, &[], "Xbox Wireless Headset"), Art::Headset, "dasselbe ohne Icon") ] { assert_eq!(ist, soll, "{wer}") }
    }
    #[test] fn jede_art_hat_ihr_zeichen() { let mut v: Vec<_> = Art::ALLE.iter().map(|a| a.zeichen()).collect(); v.sort(); v.dedup(); assert_eq!(v.len(), Art::ALLE.len()) }
}
