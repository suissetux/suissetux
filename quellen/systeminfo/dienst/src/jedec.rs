// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hersteller von Speichermodulen nach der JEDEC-Kennung (JEP106): Zahl der Fortsetzungsbytes und Kennung, beide ohne das Prüfbit.
//! Nur Marken, die es als Speichermodul gibt; was hier fehlt, bleibt ohne Namen, statt eine Zahl zu zeigen.
const NAMEN: &[(u8, u8, &str)] = &[
    (0, 0x2c, "Micron"), (0, 0x2d, "SK hynix"), (0, 0x41, "Infineon"), (0, 0x4e, "Samsung"), (0, 0x54, "HP"), (0, 0x5a, "Winbond"), (1, 0x14, "Smart Modular"), (1, 0x18, "Kingston"), (1, 0x32, "Mushkin"), (1, 0x3a, "PNY"), (1, 0x4f, "Transcend"), (1, 0x7a, "Apacer"), (2, 0x1e, "Corsair"), (2, 0x7e, "Elpida"), (3, 0x0b, "Nanya"), (3, 0x13, "GeIL"), (3, 0x25, "Kingmax"), (3, 0x5a, "Swissbit"),
    (4, 0x30, "OCZ"), (4, 0x43, "Ramaxel"), (4, 0x4b, "ADATA"), (4, 0x4d, "G.Skill"), (4, 0x6f, "TeamGroup"), (5, 0x02, "Patriot"), (5, 0x1b, "Crucial"), (5, 0x51, "Qimonda"), (6, 0x16, "Avexir"), (6, 0x34, "Super Talent"), (6, 0x5e, "Lexar"), (6, 0x6d, "V-Color"), (6, 0x71, "Innodisk"), (7, 0x46, "Gloway"), (7, 0x5d, "GOODRAM"), (8, 0x13, "Gloway"), (8, 0x18, "KLEVV"), (8, 0x71, "Asgard"), (8, 0x75, "Juhor"),
    (9, 0x03, "HPE"), (9, 0x22, "Maxsun"), (9, 0x6c, "Colorful"), (9, 0x72, "Gigabyte"), (9, 0x77, "Netac"), (10, 0x11, "CXMT"), (10, 0x2d, "Puskill"), (10, 0x31, "Biwin"), (10, 0x42, "Thermaltake"), (10, 0x56, "Longsys"), (10, 0x76, "Lexar"), (10, 0x7d, "Juhor"), (11, 0x12, "Kingbank"), (12, 0x2b, "Biwin"), (12, 0x7d, "Dell"),
];
/// `fort`: Fortsetzungsbytes, `id`: Kennung, so wie sie im Baustein stehen
pub fn name(fort: u8, id: u8) -> Option<&'static str> { let k = (fort & 0x7f, id & 0x7f); if k.1 == 0 || k.1 == 0x7f { return None } NAMEN.iter().find(|n| (n.0, n.1) == k).map(|n| n.2) }
/// Manche Firmware schreibt statt des Namens die Kennung hin: „04CD“, „0x029E“, „CE00“, „AD00000000000000“ oder „7F7F7F7F43000000“
pub fn aus_text(s: &str) -> Option<Option<&'static str>> {
    let h = s.trim(); let h = h.strip_prefix("0x").or(h.strip_prefix("0X")).unwrap_or(h); if h.len() < 4 || h.len() > 16 || h.len() % 2 != 0 || !h.bytes().all(|b| b.is_ascii_hexdigit()) || !h.bytes().any(|b| b.is_ascii_digit()) { return None }
    let b: Vec<u8> = (0..h.len()).step_by(2).filter_map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect();
    // Alte Schreibweise: so viele 7F, wie es Fortsetzungen gibt
    let vor = b.iter().take_while(|x| **x == 0x7f).count(); if vor > 0 { return Some(b.get(vor).and_then(|id| name(vor as u8, *id))) }
    // Zuerst Fortsetzung und Kennung; steht hinten nichts, ist das erste Byte schon die Kennung
    Some(if b[1] == 0 { name(0, b[0]) } else { name(b[0], b[1]).or_else(|| name(b[1], b[0])) })
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn kennungen() {
        for (s, n) in [("04CD", "G.Skill"), ("0x029E", "Corsair"), ("0198", "Kingston"), ("80CE", "Samsung"), ("CE00", "Samsung"), ("80AD000080AD", "SK hynix"), ("AD00000000000000", "SK hynix"), ("859B", "Crucial"), ("802C", "Micron"), ("2C00", "Micron"), ("04EF", "TeamGroup"), ("04CB", "ADATA"), ("7F7F7F7FCD000000", "G.Skill")] { assert_eq!(aus_text(s), Some(Some(n)), "{s}") }
        // Eine Kennung, die niemand kennt, ist trotzdem kein Name; echte Namen bleiben unberührt
        assert_eq!(aus_text("7E01"), Some(None)); for s in ["Kingston", "G Skill Intl", "Dada", "FACE", "", "0x", "04C", "Samsung 2"] { assert_eq!(aus_text(s), None, "{s}") } assert_eq!((name(0x80, 0), name(0, 0x7f), name(0x85, 0x9b)), (None, None, Some("Crucial")));
        let mut v: Vec<_> = NAMEN.iter().map(|n| (n.0, n.1)).collect(); v.sort(); let n = v.len(); v.dedup(); assert_eq!(n, v.len());
    }
}
