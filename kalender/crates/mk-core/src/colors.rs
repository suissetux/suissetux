// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben: Paletten der Anbieter, Normalisierung und lesbare Textfarbe.

use crate::i18n::Tx;

/// Google-Terminfarben (colorId 1–11), Stand der Calendar API `colors.get`.
/// Die App fragt die Werte zur Laufzeit ab; diese Liste ist der Ersatz ohne Netz.
pub const GOOGLE_EVENT_COLORS: [(&str, Tx, &str); 11] = [
    ("1", Tx::CLavender, "#a4bdfc"),
    ("2", Tx::CSage, "#7ae7bf"),
    ("3", Tx::CGrape, "#dbadff"),
    ("4", Tx::CFlamingo, "#ff887c"),
    ("5", Tx::CBanana, "#fbd75b"),
    ("6", Tx::CTangerine, "#ffb878"),
    ("7", Tx::CPeacock, "#46d6db"),
    ("8", Tx::CGraphite, "#e1e1e1"),
    ("9", Tx::CBlueberry, "#5484ed"),
    ("10", Tx::CBasil, "#51b749"),
    ("11", Tx::CTomato, "#dc2127"),
];

/// Google-Kalenderfarben (colorId 1–24).
pub const GOOGLE_CALENDAR_COLORS: [&str; 24] = [
    "#ac725e", "#d06b64", "#f83a22", "#fa573c", "#ff7537", "#ffad46", "#42d692", "#16a765", "#7bd148", "#b3dc6c", "#fbe983",
    "#fad165", "#92e1c0", "#9fe1e7", "#9fc6e7", "#4986e7", "#9a9cff", "#b99aff", "#c2c2c2", "#cabdbf", "#cca6ac", "#f691b2",
    "#cd74e6", "#a47ae2",
];

/// Farbwähler-Palette von Nextcloud Calendar.
pub const NEXTCLOUD_COLORS: [&str; 12] =
    ["#b6469d", "#bf678b", "#c98879", "#d3a967", "#ddcb55", "#a5b872", "#6ea68f", "#3794ac", "#0082c9", "#2d73be", "#5b64b3", "#8855a8"];

/// Standardfarbe neuer Nextcloud-Kalender (Theming-Farbe ab NC 28).
pub const NEXTCLOUD_DEFAULT: &str = "#00679e";

/// SuisseTux-Blau: Akzent der App und Farbe des ersten lokalen Kalenders.
pub const AKZENT: &str = "#0b5fcc";
/// Dasselbe Blau für dunkle Flächen
pub const AKZENT_DUNKEL: &str = "#6cb1ff";
pub const LOCAL_DEFAULT: &str = "#7f77dd";

/// CSS3-Farbnamen, die Nextcloud für Terminfarben (RFC 7986 COLOR) verwendet.
const CSS_COLORS: &[(&str, &str)] = &[
    ("black", "#000000"), ("white", "#ffffff"), ("red", "#ff0000"), ("green", "#008000"), ("blue", "#0000ff"),
    ("yellow", "#ffff00"), ("orange", "#ffa500"), ("purple", "#800080"), ("pink", "#ffc0cb"), ("gray", "#808080"),
    ("grey", "#808080"), ("brown", "#a52a2a"), ("teal", "#008080"), ("navy", "#000080"), ("maroon", "#800000"),
    ("olive", "#808000"), ("lime", "#00ff00"), ("aqua", "#00ffff"), ("cyan", "#00ffff"), ("fuchsia", "#ff00ff"),
    ("magenta", "#ff00ff"), ("silver", "#c0c0c0"), ("gold", "#ffd700"), ("indigo", "#4b0082"), ("violet", "#ee82ee"),
    ("coral", "#ff7f50"), ("salmon", "#fa8072"), ("tomato", "#ff6347"), ("crimson", "#dc143c"), ("darkred", "#8b0000"),
    ("darkgreen", "#006400"), ("darkblue", "#00008b"), ("darkorange", "#ff8c00"), ("darkviolet", "#9400d3"),
    ("deepskyblue", "#00bfff"), ("dodgerblue", "#1e90ff"), ("forestgreen", "#228b22"), ("seagreen", "#2e8b57"),
    ("skyblue", "#87ceeb"), ("steelblue", "#4682b4"), ("royalblue", "#4169e1"), ("slateblue", "#6a5acd"),
    ("slategray", "#708090"), ("turquoise", "#40e0d0"), ("khaki", "#f0e68c"), ("lavender", "#e6e6fa"),
    ("plum", "#dda0dd"), ("orchid", "#da70d6"), ("tan", "#d2b48c"), ("chocolate", "#d2691e"), ("sienna", "#a0522d"),
    ("firebrick", "#b22222"), ("hotpink", "#ff69b4"), ("deeppink", "#ff1493"), ("mediumseagreen", "#3cb371"),
    ("lightgreen", "#90ee90"), ("lightblue", "#add8e6"), ("lightgray", "#d3d3d3"), ("darkgray", "#a9a9a9"),
    ("cornflowerblue", "#6495ed"), ("cadetblue", "#5f9ea0"), ("darkcyan", "#008b8b"), ("olivedrab", "#6b8e23"),
    ("yellowgreen", "#9acd32"), ("goldenrod", "#daa520"), ("peru", "#cd853f"), ("rosybrown", "#bc8f8f"),
];

/// Wandelt `#rgb`, `#rrggbb`, `#rrggbbaa` oder CSS-Namen in `#rrggbb`.
pub fn normalize(c: &str) -> Option<String> {
    let c = c.trim();
    if let Some(hex) = c.strip_prefix('#') {
        let hex = hex.to_ascii_lowercase();
        if !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            3 => Some(format!("#{}", hex.chars().flat_map(|ch| [ch, ch]).collect::<String>())),
            6 => Some(format!("#{hex}")),
            8 => Some(format!("#{}", &hex[..6])),
            _ => None,
        };
    }
    let lc = c.to_ascii_lowercase();
    CSS_COLORS.iter().find(|(n, _)| *n == lc).map(|(_, h)| h.to_string())
}

/// Nächstgelegener CSS-Farbname (für das COLOR-Feld bei Nextcloud).
pub fn nearest_css_name(hex: &str) -> &'static str {
    let Some((r, g, b)) = rgb(hex) else { return "gray" };
    CSS_COLORS
        .iter()
        .filter(|(n, _)| *n != "grey" && *n != "cyan" && *n != "magenta")
        .min_by_key(|(_, h)| {
            let (r2, g2, b2) = rgb(h).unwrap();
            let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
            d(r, r2) + d(g, g2) + d(b, b2)
        })
        .map(|(n, _)| *n)
        .unwrap_or("gray")
}

/// Nächstgelegene Google-Terminfarbe (colorId).
pub fn nearest_google_event_color(hex: &str) -> &'static str {
    let Some((r, g, b)) = rgb(hex) else { return "8" };
    GOOGLE_EVENT_COLORS
        .iter()
        .min_by_key(|(_, _, h)| {
            let (r2, g2, b2) = rgb(h).unwrap();
            let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
            d(r, r2) + d(g, g2) + d(b, b2)
        })
        .map(|(id, _, _)| *id)
        .unwrap_or("8")
}

pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = normalize(hex)?;
    let v = u32::from_str_radix(&h[1..], 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn lin(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Relative Leuchtdichte nach WCAG.
pub fn luminance(hex: &str) -> f64 {
    let (r, g, b) = rgb(hex).unwrap_or((128, 128, 128));
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

pub fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Schwarz oder Weiß – je nachdem, was auf der Hintergrundfarbe besser lesbar ist.
pub fn text_on(bg: &str) -> &'static str {
    if contrast(bg, "#ffffff") >= contrast(bg, "#1a1a1a") { "#ffffff" } else { "#1a1a1a" }
}

/// Mischt eine Farbe mit einer zweiten (Anteil 0.0–1.0 der ersten).
pub fn mix(a: &str, b: &str, amount: f64) -> String {
    let (r1, g1, b1) = rgb(a).unwrap_or((128, 128, 128));
    let (r2, g2, b2) = rgb(b).unwrap_or((128, 128, 128));
    let m = |x: u8, y: u8| (x as f64 * amount + y as f64 * (1.0 - amount)).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", m(r1, r2), m(g1, g2), m(b1, b2))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        assert_eq!(normalize("#ABC").unwrap(), "#aabbcc");
        assert_eq!(normalize("#0082C9FF").unwrap(), "#0082c9");
        assert_eq!(normalize("Tomato").unwrap(), "#ff6347");
        assert!(normalize("javascript:").is_none());
        assert_eq!(text_on("#fbd75b"), "#1a1a1a");
        assert_eq!(text_on("#3f51b5"), "#ffffff");
        assert_eq!(nearest_google_event_color("#dc2127"), "11");
        assert_eq!(nearest_css_name("#ff0001"), "red");
        assert!(contrast("#000000", "#ffffff") > 20.0);
    }
}
