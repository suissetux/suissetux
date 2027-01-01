// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Angaben eines Bildschirms (EDID, VESA E-EDID 1.4 und CTA-861). Seriennummern werden übersprungen.
use crate::text::sauber;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bildschirm { pub hersteller: String, pub modell: String, pub breite: u32, pub hoehe: u32, /// Zoll, 0 = unbekannt
    pub zoll: f32, pub hdr: bool }
/// Kennung der Hersteller (PNP) zu ihrem Namen, nur die verbreiteten
fn hersteller(k: &str) -> &str { match k { "GSM" | "LGD" => "LG", "SAM" | "SEC" | "SDC" => "Samsung", "DEL" => "Dell", "AUS" | "ACI" => "ASUS", "ACR" => "Acer", "BNQ" => "BenQ", "ENC" => "Eizo", "HWP" | "HPN" | "HPQ" => "HP", "LEN" => "Lenovo", "AOC" => "AOC", "PHL" => "Philips", "MSI" => "MSI", "GBT" => "Gigabyte", "VSC" => "ViewSonic", "IVM" => "Iiyama", "APP" => "Apple", "SNY" => "Sony", "BOE" => "BOE", "AUO" => "AU Optronics", "CMN" => "Innolux", "SHP" => "Sharp", "MED" => "Medion", _ => k } }
pub fn lesen(b: &[u8]) -> Option<Bildschirm> {
    if b.len() < 128 || b[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None }
    let n = u16::from_be_bytes([b[8], b[9]]); let k: String = [n >> 10 & 31, n >> 5 & 31, n & 31].iter().map(|z| if (1..=26).contains(z) { (b'A' + *z as u8 - 1) as char } else { '?' }).collect(); let mut s = Bildschirm::default(); if !k.contains('?') { s.hersteller = hersteller(&k).into() }
    let (cb, ch) = (b[21] as f32, b[22] as f32); if cb > 0.0 && ch > 0.0 { s.zoll = (cb * cb + ch * ch).sqrt() / 2.54 }
    for d in b[54..126].as_chunks::<18>().0 {
        // Beschreibung mit Takt: Das erste ist die eigene Auflösung. Sonst ein Text, 0xFC ist der Name.
        if d[0] != 0 || d[1] != 0 { if s.breite == 0 { s.breite = d[2] as u32 | (d[4] as u32 & 0xf0) << 4; s.hoehe = d[5] as u32 | (d[7] as u32 & 0xf0) << 4 } } else if d[3] == 0xfc { s.modell = sauber(&String::from_utf8_lossy(d[5..].split(|c| *c == 10).next().unwrap_or(&[])), 24) }
    }
    s.hdr = b[128..].as_chunks::<128>().0.iter().any(|b| hdr(b)); Some(s)
}
/// Erweiterung CTA-861: Block „HDR Static Metadata“ mit PQ (SMPTE ST 2084)
fn hdr(e: &[u8]) -> bool {
    if e[0] != 2 { return false } let ende = (e[2] as usize).min(127); let mut i = 4;
    while i < ende { let (art, n) = (e[i] >> 5, (e[i] & 31) as usize); if art == 7 && n >= 2 && i + 2 < 128 && e[i + 1] == 6 && e[i + 2] & 0b100 != 0 { return true } i += n + 1 } false
}
#[cfg(test)]
pub mod tests { use super::*;
    /// Erfundener Bildschirm ohne Seriennummer
    pub fn beispiel() -> Vec<u8> {
        let mut b = vec![0u8; 256]; b[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]); b[8..10].copy_from_slice(&(7u16 << 10 | 19 << 5 | 13).to_be_bytes()); (b[21], b[22]) = (87, 37); b[54] = 1; (b[56], b[58], b[59], b[61]) = (0, 0x40, 0x70, 0x80); b[56 + 2] = 0x50; b[56] = 0; b[72 + 3] = 0xfc; b[77..90].copy_from_slice(b"LG ULTRAWIDE\n"); b[90 + 3] = 0xff; b[95..102].copy_from_slice(b"GEHEIM\n"); b[126] = 1;
        let e = &mut b[128..]; (e[0], e[1], e[2]) = (2, 3, 12); e[4] = 0x41; e[5] = 0x10; (e[6], e[7], e[8], e[9]) = (7 << 5 | 3, 6, 0b101, 1); b
    }
    #[test] fn liest_einen_bildschirm() { let s = lesen(&beispiel()).unwrap(); assert_eq!((s.hersteller.as_str(), s.modell.as_str(), s.breite, s.hoehe, s.hdr, s.zoll.round()), ("LG", "LG ULTRAWIDE", 1280, 2160, true, 37.0)); assert!(!format!("{s:?}").contains("GEHEIM")) }
    #[test] fn kaputtes() {
        assert!(lesen(&[]).is_none() && lesen(&[0; 128]).is_none()); let g = beispiel(); for n in 0..g.len() { lesen(&g[..n]); }
        let mut z = 88172645463325252u64; let mut w = move || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z }; for _ in 0..20000 { let mut b = g.clone(); for _ in 0..1 + w() % 20 { let i = 8 + (w() % (b.len() as u64 - 8)) as usize; b[i] = w() as u8 } b.truncate((w() % 257) as usize); if let Some(s) = lesen(&b) { assert!(s.modell.chars().count() <= 24 && !s.modell.contains(char::is_control)) } }
    }
}
