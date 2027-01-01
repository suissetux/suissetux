// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Ansichten: jede zeichnet eine Fläche aus dem Zustand
pub mod ablage; pub mod karten;
pub mod einrichten;
pub mod leiste;
pub mod geraetekarten; pub mod schnell;
pub mod start; pub mod tisch;
use crate::{baukasten::Maler, zustand::Zustand};
use malen::{Farbe, Rechteck, Stil};

/// Platz um eine Karte für den Schatten
pub const RAND: f32 = 48.0;
/// Abstand der Karten zur Leiste und zum Bildschirmrand
pub const LUFT: f32 = 12.0;

/// Symbol einer App; ohne Bild das allgemeine für Programme, notfalls ein farbiges Feld mit dem Anfangsbuchstaben
pub fn appsymbol(m: &mut Maler, symbol: &str, name: &str, x: f32, y: f32, g: f32) {
    if !symbol.is_empty() && m.l.symbol(symbol, x, y, g) || ["preferences-system-windows-behavior", "application-x-executable"].iter().any(|s| m.l.symbol(s, x, y, g)) { return }
    let farben = [0x0B5FCC, 0x0F9D6B, 0xC2491D, 0x7A3FCB, 0xB3307A, 0x35618E]; let i = name.bytes().map(usize::from).sum::<usize>() % farben.len();
    m.l.rund(Rechteck::neu(x + g * 0.06, y + g * 0.06, g * 0.88, g * 0.88), g * 0.22, Farbe::hex(farben[i]));
    let b: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    m.l.text(&b, x + g / 2.0, y + g / 2.0, &Stil::neu(g * 0.5, 600, Farbe::hex(0xFFFFFF)).mitte());
}
/// Symbol einer Mitteilung oder eines Infobereich-Eintrags: mitgeliefertes Bild oder Symbolname
pub fn bildsymbol(m: &mut Maler, z: &Zustand, bild: Option<&str>, symbol: &str, name: &str, x: f32, y: f32, g: f32) {
    if let Some(b) = bild.and_then(|b| z.bilder.get(b)) { m.l.foto(b, Rechteck::neu(x, y, g, g), g * 0.16); return }
    appsymbol(m, symbol, name, x, y, g)
}
pub fn netzzeichen(z: &Zustand) -> &'static str {
    use crate::baukasten::zeichen::*;
    let n = &z.netz;
    match &n.wlan { _ if n.kabel => KABEL, Some((_, s)) if *s >= 60 => WLAN, Some((_, s)) if *s >= 30 => WLAN2, Some(_) => WLAN1, None if n.wlan_geraet => WLAN_AUS, None => KEIN_NETZ }
}
pub fn tonzeichen(z: &Zustand) -> &'static str {
    use crate::baukasten::zeichen::*;
    if z.ton.stumm || z.ton.laut <= 0.001 { STUMM } else if z.ton.laut < 0.34 { TON0 } else if z.ton.laut < 0.67 { TON1 } else { TON }
}
/// Liegender Akku mit Füllung, `g` breit
pub fn akku(m: &mut Maler, a: &crate::daten::Akku, x: f32, y: f32, g: f32, farbe: Farbe) {
    let e = g / 24.0; m.l.strich("M3 8h15v8H3zM21 11v2", x, y, g, 2.0, farbe);
    let f = if a.prozent <= 12 && !a.laedt { m.f.rot } else { farbe };
    m.l.rund(Rechteck::neu(x + 5.2 * e, y + 10.2 * e, 10.6 * e * (a.prozent as f32 / 100.0).clamp(0.08, 1.0), 3.6 * e), 0.5, f);
}
