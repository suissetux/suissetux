// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was ein Speichermodul über sich selbst sagt (SPD): Grundtakt nach JEDEC und die Übertaktungsprofile XMP und EXPO mit ihrer Spannung.
//! Der Kernel macht die Bausteine für alle lesbar. Seriennummern stehen in einem eigenen Bereich dazwischen, der nie gelesen wird.
//! Aufbau: DDR5 nach JESD400-5 (XMP 3.0 ab Byte 640, EXPO 1.0 ab 832), DDR4 nach JESD21-C (XMP 2.0 ab 384), DDR3 (XMP 1.x ab 176). EXPO gibt es erst ab DDR5; „DOCP“, „EOCP“ und „A-XMP“ sind XMP unter anderem Namen.
use crate::{text::sauber, wurzel::Wurzel};
use dienst::jedec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte { Xmp, Expo }
impl Sorte { pub fn name(self) -> &'static str { match self { Sorte::Xmp => "XMP", Sorte::Expo => "EXPO" } } }
/// Ein Übertaktungsprofil. `nr` zählt wie im BIOS ab 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profil { pub sorte: Sorte, pub nr: u8, pub mts: u32, pub millivolt: u32, /// CL, tRCD, tRP und tRAS in Takten
    pub takte: Option<[u32; 4]> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spd { pub art: &'static str, /// Höchstes Tempo ohne Übertaktung in MT/s, 0 = unbekannt
    pub jedec: u32, pub form: &'static str, pub rang: u32, pub hersteller: String, pub modell: String, pub profile: Vec<Profil> }
impl Spd { /// Das Schnellste, was auf dem Modul steht
    pub fn hoechst(&self) -> (u32, Option<Profil>) { let p = self.profile.iter().copied().reduce(|a, b| if b.mts > a.mts { b } else { a }); match p { Some(p) if p.mts > self.jedec => (p.mts, Some(p)), _ => (self.jedec, None) } }
}

/// Tempo in MT/s aus der Taktdauer in Billionstelsekunden. Im Baustein steht sie gerundet (333 ps = 6006 MT/s), darum zählt die nächste übliche Stufe.
pub fn mts(ps: u32) -> u32 {
    if !(150..=3000).contains(&ps) { return 0 } let roh = 2_000_000 / ps; let hunderter = (roh + 50) / 100 * 100;
    DRITTEL.into_iter().chain([hunderter]).min_by_key(|s| s.abs_diff(roh)).unwrap_or(hunderter)
}
/// DDR3 und DDR4 kennen neben vollen Hundertern auch Drittelstufen
const DRITTEL: [u32; 20] = [800, 1066, 1333, 1866, 2133, 2666, 2933, 3333, 3466, 3733, 3866, 4133, 4266, 4533, 4666, 4733, 4866, 4933, 5133, 5333];
/// Passt das Tempo eines Profils zum eingestellten? Das BIOS rundet anders als der Baustein, benachbarte Stufen liegen weiter auseinander.
pub fn gleich(a: u32, b: u32) -> bool { a > 0 && b > 0 && a.abs_diff(b) * 100 <= a.max(b) }

/// Prüfsumme CRC-16 (0x1021), wie sie JEDEC, XMP 3.0 und EXPO benutzen
fn crc(b: &[u8]) -> u16 { b.iter().fold(0u16, |c, x| (0..8).fold(c ^ (*x as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 })) }
fn crc_gut(b: &[u8]) -> bool { b.len() > 2 && b.iter().any(|x| *x != 0) && { let (a, s) = b.split_at(b.len() - 2); crc(a) == u16::from_le_bytes([s[0], s[1]]) } }
fn w16(b: &[u8], i: usize) -> u32 { b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]) as u32) }
fn b8(b: &[u8], i: usize) -> u32 { b.get(i).copied().unwrap_or(0) as u32 }
/// Oberste drei Bits ganze Volt, der Rest in Schritten von 0,05 Volt
fn volt5(b: u32) -> u32 { (b >> 5) * 1000 + (b & 31) * 50 }
/// Zeiten in Takte umrechnen; was kein Speicher so macht, ist ein Lesefehler
fn takte(ck: u32, t: [u32; 4], gerade: bool) -> Option<[u32; 4]> {
    if ck == 0 { return None } let n = t.map(|t| (t * 1000 / ck).saturating_sub(25).div_ceil(1000)); let n = if gerade { [n[0] + n[0] % 2, n[1], n[2], n[3]] } else { n }; ((5..=80).contains(&n[0]) && (5..=99).contains(&n[1]) && (5..=99).contains(&n[2]) && (n[0]..=200).contains(&n[3])).then_some(n)
}
fn profil(sorte: Sorte, nr: u8, mts: u32, millivolt: u32, takte: Option<[u32; 4]>, grenzen: std::ops::RangeInclusive<u32>) -> Option<Profil> { (mts > 0 && grenzen.contains(&millivolt)).then_some(Profil { sorte, nr, mts, millivolt, takte }) }

/// DDR5: `z` ab Byte 640 (384 Bytes)
fn ddr5(z: &[u8]) -> Vec<Profil> {
    let mut v = vec![]; let grenzen = 1000..=1800;
    // Kopf und jedes Profil haben eine eigene Prüfsumme. Die Plätze 4 und 5 füllt der Benutzer im BIOS.
    if let Some(k) = z.get(..64).filter(|k| k[..2] == [0x0c, 0x4a] && crc_gut(k)) { for i in 0..5usize {
        let Some(p) = z.get(64 * (i + 1)..64 * (i + 2)).filter(|p| crc_gut(p)) else { continue }; if i < 3 && k[3] >> i & 1 == 0 { continue }
        let ck = w16(p, 5); v.extend(profil(Sorte::Xmp, i as u8 + 1, mts(ck), volt5(b8(p, 1)), takte(ck, [13, 15, 17, 19].map(|i| w16(p, i)), true), grenzen.clone()))
    } }
    // EXPO liegt dort, wo sonst das dritte und vierte XMP-Profil stehen
    if let Some(e) = z.get(192..320).filter(|e| e[..4] == *b"EXPO" && crc_gut(e)) { for i in 0..2usize {
        if e[5] >> (4 * i) & 1 == 0 { continue } let p = &e[10 + 40 * i..50 + 40 * i]; let ck = w16(p, 4); v.extend(profil(Sorte::Expo, i as u8 + 1, mts(ck), volt5(b8(p, 0)), takte(ck, [6, 8, 10, 12].map(|i| w16(p, i)), true), grenzen.clone()))
    } } v
}
/// Zeit aus groben (125 ps) und feinen Schritten (1 ps, mit Vorzeichen)
fn zeit(grob: u32, fein: u32) -> u32 { (grob as i32 * 125 + fein as u8 as i8 as i32).max(0) as u32 }
/// DDR4: `z` ab Byte 384. XMP 2.0 hat keine Prüfsumme, darum müssen Kennung, Fassung und Werte stimmen.
fn ddr4(z: &[u8]) -> Vec<Profil> {
    if z.len() < 103 || z[..2] != [0x0c, 0x4a] || z[3] >> 4 != 2 { return vec![] }
    (0..2usize).filter(|i| z[2] >> i & 1 == 1).filter_map(|i| { let p = &z[9 + 47 * i..56 + 47 * i]; let b = |i| b8(p, i); let ck = zeit(b(3), b(38)); profil(Sorte::Xmp, i as u8 + 1, mts(ck), (b(0) >> 7) * 1000 + (b(0) & 127) * 10, takte(ck, [zeit(b(8), b(37)), zeit(b(9), b(36)), zeit(b(10), b(35)), zeit((b(11) & 15) << 8 | b(12), 0)], false), 1100..=1800) }).collect()
}
/// DDR3: `z` ab Byte 176. Die Schrittweite steht im Kopf, feine Schritte fehlen: 9 Achtel meinen 1866, nicht 1777.
fn ddr3(z: &[u8]) -> Vec<Profil> {
    if z.len() < 79 || z[..2] != [0x0c, 0x4a] || z[3] >> 4 != 1 && z[3] >> 4 != 0 { return vec![] }
    (0..2usize).filter(|i| z[2] >> i & 1 == 1).filter_map(|i| {
        let (n, d) = (b8(z, 4 + 2 * i), b8(z, 5 + 2 * i)); if n == 0 || d == 0 { return None } let p = &z[9 + 35 * i..44 + 35 * i]; let b = |i| b8(p, i); let ps = |x: u32| x * n * 1000 / d; let ck = ps(b(1));
        let mts = match (n * 8 == d, b(1)) { (true, 10) => 1600, (true, 9) => 1866, (true, 8) => 2133, (true, 7) => 2400, (true, 6) => 2666, _ => mts(ck) }; if mts == 0 { return None } let ck = 2_000_000 / mts; profil(Sorte::Xmp, i as u8 + 1, mts, volt5(b(0) & 127), takte(ck, [ps(b(2)), ps(b(7)), ps(b(6)), ps((b(9) & 15) << 8 | b(10))], false), 1200..=2000)
    }).collect()
}
fn form(art: &str, b: u32) -> &'static str { match (art, b & 15) { ("DDR5", 5) => "CUDIMM", ("DDR5", 6) => "CSO-DIMM", ("DDR5", 7) => "MRDIMM", ("DDR5", 8) => "CAMM2", ("DDR5", 11) => "fest", (_, 1) => "RDIMM", (_, 2) => "DIMM", (_, 3) => "SO-DIMM", ("DDR4" | "DDR5", 4) | ("DDR3", 11) => "LRDIMM", _ => "" } }
/// `lies(ab, laenge)` holt einen Ausschnitt des Bausteins
pub fn deuten(lies: &dyn Fn(u64, usize) -> Option<Vec<u8>>) -> Option<Spd> {
    let kopf = lies(0, 117)?; let text = |ab, n| lies(ab, n).map(|b| sauber(&b.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { ' ' }).collect::<String>(), 40)).unwrap_or_default(); let marke = |ab| lies(ab, 2).and_then(|b| jedec::name(b[0], b[1])).unwrap_or("").to_string();
    match kopf[2] {
        0x12 => { let a = lies(0, 512)?; if !crc_gut(&a) { return None } let z = lies(640, 384).unwrap_or_default(); let r = b8(&a, 234); Some(Spd { art: "DDR5", jedec: mts(w16(&a, 20)), form: form("DDR5", b8(&a, 3)), rang: (r >> 3 & 7) + 1, hersteller: marke(512), modell: text(521, 30), profile: ddr5(&z) }) }
        0x0c => { let a = lies(0, 128)?; if !crc_gut(&a) { return None } let z = lies(384, 128).unwrap_or_default(); Some(Spd { art: "DDR4", jedec: mts(zeit(b8(&a, 18), b8(&a, 125))), form: form("DDR4", b8(&a, 3)), rang: (b8(&a, 12) >> 3 & 7) + 1, hersteller: marke(320), modell: text(329, 20), profile: ddr4(&z) }) }
        // Bei DDR3 deckt die Prüfsumme je nach Bit 7 bis Byte 116 oder 125; dahinter liegt die Seriennummer, darum gilt nur die kürzere Form als geprüft
        0x0b => { let s = lies(126, 2)?; if b8(&kopf, 0) & 0x80 != 0 && crc(&kopf) != u16::from_le_bytes([s[0], s[1]]) { return None } let z = lies(176, 80).unwrap_or_default(); let ck = zeit(b8(&kopf, 12), b8(&kopf, 34)); Some(Spd { art: "DDR3", jedec: mts(ck), form: form("DDR3", b8(&kopf, 3)), rang: (b8(&kopf, 7) >> 3 & 7) + 1, hersteller: marke(117), modell: text(128, 18), profile: ddr3(&z) }) }
        _ => None,
    }
}
/// Alle Module in der Reihenfolge ihrer Adresse am Bus. Fehlen Treiber oder Bausteine (verlöteter Speicher, virtuelle Maschine), ist die Liste leer.
pub fn lesen(w: &Wurzel) -> Vec<Spd> {
    let mut v = vec![]; for t in ["spd5118", "ee1004", "at24"] { let o = format!("/sys/bus/i2c/drivers/{t}"); for n in w.ordner(&o) {
        // Speichermodule sitzen immer auf den Adressen 0x50 bis 0x57
        if !n.split_once('-').is_some_and(|(b, a)| b.bytes().all(|b| b.is_ascii_digit()) && a.len() == 4 && a.starts_with("005") && matches!(a.as_bytes()[3], b'0'..=b'7')) || v.len() >= 64 { continue }
        let d = format!("{o}/{n}/eeprom"); v.extend(deuten(&|ab, laenge| w.ausschnitt(&d, ab, laenge)))
    } } v
}

/// Erfundene Bausteine für die Tests
#[cfg(test)]
pub mod beispiel { use super::*;
    fn schluss(b: &mut [u8]) { let n = b.len() - 2; let c = crc(&b[..n]); b[n..].copy_from_slice(&c.to_le_bytes()) }
    fn v5(mv: u32) -> u8 { (((mv / 1000) << 5) | (mv % 1000 / 50)) as u8 }
    fn setzen(b: &mut [u8], i: usize, x: u32) { b[i..i + 2].copy_from_slice(&(x as u16).to_le_bytes()) }
    /// `xmp`: (Platz ab 1, ps, mV, CL), `expo` ebenso
    pub fn ddr5(art: u8, jedec_ps: u32, xmp: &[(usize, u32, u32, u32)], expo: &[(usize, u32, u32, u32)]) -> Vec<u8> {
        let mut b = vec![0u8; 1024]; (b[0], b[2], b[3], b[234]) = (0x30, 0x12, art, 8); setzen(&mut b, 20, jedec_ps); schluss(&mut b[..512]); b[512..514].copy_from_slice(&[4, 0xcd]); b[517..521].copy_from_slice(b"GEHE"); b[521..535].copy_from_slice(b"TEST-6000-32GB"); let zeiten = |p: &mut [u8], ab: usize, ck: u32, cl: u32| for (i, n) in [cl, cl + 6, cl + 6, 76].iter().enumerate() { setzen(p, ab + 2 * i, n * ck) };
        if !xmp.is_empty() { let an = xmp.iter().filter(|x| x.0 < 4).fold(0, |a, x| a | 1 << (x.0 - 1)); b[640..644].copy_from_slice(&[0x0c, 0x4a, 0x30, an]); schluss(&mut b[640..704]) }
        for (nr, ck, mv, cl) in xmp { let p = &mut b[640 + 64 * nr..704 + 64 * nr]; (p[0], p[1], p[2]) = (0x30, v5(*mv), v5(*mv)); setzen(p, 5, *ck); zeiten(p, 13, *ck, *cl); schluss(p) }
        if !expo.is_empty() { let e = &mut b[832..960]; e[..4].copy_from_slice(b"EXPO"); e[4] = 0x10; for (nr, ck, mv, cl) in expo { e[5] |= 3 << (4 * (nr - 1)); let p = &mut e[10 + 40 * (nr - 1)..10 + 40 * nr]; (p[0], p[1], p[2]) = (v5(*mv), v5(*mv), 0x30); setzen(p, 4, *ck); zeiten(p, 6, *ck, *cl) } schluss(e) } b
    }
    fn grob(ps: u32) -> (u8, u8) { let g = ps.div_ceil(125); (g as u8, (ps as i32 - g as i32 * 125) as i8 as u8) }
    /// `xmp`: (Platz ab 1, ps, mV, CL)
    pub fn ddr4(art: u8, jedec_ps: u32, xmp: &[(usize, u32, u32, u32)]) -> Vec<u8> {
        let mut b = vec![0u8; 512]; (b[0], b[2], b[3], b[12]) = (0x23, 0x0c, art, 0); (b[18], b[125]) = grob(jedec_ps); schluss(&mut b[..128]); b[320..322].copy_from_slice(&[1, 0x98]); b[325..329].copy_from_slice(b"GEHE"); b[329..338].copy_from_slice(b"TEST-DDR4"); if !xmp.is_empty() { b[384..388].copy_from_slice(&[0x0c, 0x4a, 0, 0x20]) }
        for (nr, ck, mv, cl) in xmp { b[386] |= 1 << (nr - 1); let p = &mut b[393 + 47 * (nr - 1)..393 + 47 * nr]; p[0] = 0x80 | ((mv - 1000) / 10) as u8; (p[3], p[38]) = grob(*ck); (p[8], p[37]) = grob(cl * ck); (p[9], p[36]) = grob((cl + 2) * ck); (p[10], p[35]) = grob((cl + 2) * ck); let ras = 38 * ck / 125; (p[11], p[12]) = ((ras >> 8) as u8, ras as u8) } b
    }
    pub fn ddr3(achtel: u8, mv: u32) -> Vec<u8> { let mut b = vec![0u8; 256]; (b[0], b[2], b[3], b[12]) = (0x92, 0x0b, 2, 10); let c = crc(&b[..117]); b[126..128].copy_from_slice(&c.to_le_bytes()); b[117..119].copy_from_slice(&[2, 0x9e]); b[122..126].copy_from_slice(b"GEHE"); b[176..184].copy_from_slice(&[0x0c, 0x4a, 1, 0x12, 1, 8, 1, 8]); b[185..198].copy_from_slice(&[v5(mv), achtel, 90, 0, 0, 0, 90, 90, 0, 0, 216, 0, 0]); b }
    pub fn von(b: &[u8]) -> Option<Spd> { deuten(&|ab, n| Some(b.get(ab as usize..ab as usize + n)?.to_vec())) }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn stufen() {
        for (ps, m) in [(625, 3200), (555, 3600), (750, 2666), (682, 2933), (937, 2133), (833, 2400), (536, 3733), (500, 4000), (454, 4400), (416, 4800), (384, 5200), (357, 5600), (333, 6000), (322, 6200), (312, 6400), (303, 6600), (294, 6800), (285, 7000), (277, 7200), (263, 7600), (250, 8000), (243, 8200), (238, 8400), (227, 8800), (1250, 1600), (1071, 1866), (0, 0), (65535, 0)] { assert_eq!(mts(ps), m, "{ps} ps") }
        assert!(gleich(6000, 5986) && gleich(6000, 6006) && gleich(2667, 2666) && !gleich(6000, 6200) && !gleich(8200, 8000) && !gleich(0, 0));
    }
    #[test] fn profile_je_generation() {
        let s = beispiel::von(&beispiel::ddr5(2, 416, &[(1, 312, 1400, 32), (2, 333, 1350, 30), (3, 416, 1100, 38)], &[])).unwrap(); assert_eq!((s.art, s.jedec, s.form, s.rang, s.hersteller.as_str(), s.modell.as_str()), ("DDR5", 4800, "DIMM", 2, "G.Skill", "TEST-6000-32GB")); assert_eq!(s.profile.iter().map(|p| (p.nr, p.mts, p.millivolt, p.takte.unwrap())).collect::<Vec<_>>(), [(1, 6400, 1400, [32, 38, 38, 76]), (2, 6000, 1350, [30, 36, 36, 76]), (3, 4800, 1100, [38, 44, 44, 76])]); assert_eq!(s.hoechst().0, 6400); assert!(!format!("{s:?}").contains("GEHE"));
        // XMP und EXPO auf demselben Modul: Das dritte XMP-Profil hat dann keinen Platz mehr
        let s = beispiel::von(&beispiel::ddr5(5, 357, &[(1, 250, 1450, 38)], &[(1, 333, 1400, 30), (2, 357, 1250, 36)])).unwrap(); assert_eq!((s.form, s.profile.iter().map(|p| (p.sorte, p.nr, p.mts, p.millivolt)).collect::<Vec<_>>()), ("CUDIMM", vec![(Sorte::Xmp, 1, 8000, 1450), (Sorte::Expo, 1, 6000, 1400), (Sorte::Expo, 2, 5600, 1250)]));
        let s = beispiel::von(&beispiel::ddr4(3, 750, &[(1, 625, 1350, 16), (2, 555, 1400, 18)])).unwrap(); assert_eq!((s.art, s.jedec, s.form, s.hersteller.as_str(), s.modell.as_str()), ("DDR4", 2666, "SO-DIMM", "Kingston", "TEST-DDR4")); assert_eq!(s.profile.iter().map(|p| (p.mts, p.millivolt, p.takte.unwrap())).collect::<Vec<_>>(), [(3200, 1350, [16, 18, 18, 38]), (3600, 1400, [18, 20, 20, 38])]);
        let s = beispiel::von(&beispiel::ddr3(8, 1650)).unwrap(); assert_eq!((s.art, s.jedec, s.hersteller.as_str(), s.profile[0].mts, s.profile[0].millivolt), ("DDR3", 1600, "Corsair", 2133, 1650));
    }
    /// Die Seriennummer steht mitten im Baustein: DDR5 Byte 517 bis 520, DDR4 325 bis 328, DDR3 122 bis 125. Kein Ausschnitt darf sie berühren.
    #[test] fn seriennummern_bleiben_ungelesen() {
        for (b, nummer) in [(beispiel::ddr5(2, 416, &[(1, 333, 1350, 30)], &[]), 517..521), (beispiel::ddr4(2, 625, &[(1, 555, 1350, 18)]), 325..329), (beispiel::ddr3(8, 1650), 122..126)] { assert_eq!(&b[nummer.clone()], b"GEHE"); let gelesen = std::cell::Cell::new(0); assert!(deuten(&|ab, n| { gelesen.set(gelesen.get() + 1); let (ab, bis) = (ab as usize, ab as usize + n); assert!(bis <= nummer.start || ab >= nummer.end, "{ab} bis {bis}"); Some(b.get(ab..bis)?.to_vec()) }).is_some()); assert!(gelesen.get() > 3) }
    }
    #[test] fn treiberordner() {
        let o = std::env::temp_dir().join(format!("systeminfo-spd-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let w = Wurzel::neu(&o); assert!(lesen(&w).is_empty());
        for (t, ort, b) in [("spd5118", "6-0053", beispiel::ddr5(2, 416, &[(1, 333, 1350, 30)], &[])), ("spd5118", "6-0051", beispiel::ddr5(2, 357, &[], &[])), ("spd5118", "bind", vec![]), ("at24", "3-0018", beispiel::ddr3(8, 1650)), ("ee1004", "0-0052", vec![0; 512]), ("ee1004", "0-0050", beispiel::ddr4(2, 625, &[]))] { let d = o.join(format!("sys/bus/i2c/drivers/{t}/{ort}")); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("eeprom"), b).unwrap() }
        let v = lesen(&w); std::fs::remove_dir_all(&o).unwrap(); assert_eq!(v.iter().map(|s| (s.art, s.jedec, s.profile.len())).collect::<Vec<_>>(), [("DDR5", 5600, 0), ("DDR5", 4800, 1), ("DDR4", 3200, 0)]);
    }
    #[test] fn kaputte_bausteine() {
        // Jedes gekippte Byte fällt der Prüfsumme auf: Es verschwindet das Profil, nie erscheint ein falsches
        let gut = beispiel::ddr5(2, 416, &[(1, 333, 1350, 30)], &[(1, 333, 1400, 30)]); let echt = beispiel::von(&gut).unwrap().profile; for i in (0..512).chain(640..1024) { let mut b = gut.clone(); b[i] ^= 0x10; if let Some(s) = beispiel::von(&b) { assert!(s.profile.iter().all(|p| echt.contains(p)), "Byte {i}") } }
        for n in 0..gut.len() { beispiel::von(&gut[..n]); } assert_eq!(beispiel::von(&[0; 1024]), None); assert_eq!(beispiel::von(&[0xff; 1024]), None); let mut b = beispiel::ddr4(2, 625, &[(1, 500, 1350, 16)]); b[393] = 0xff; assert!(beispiel::von(&b).unwrap().profile.is_empty(), "2,27 Volt gibt es nicht");
        let mut z = 0x9e37_79b9_7f4a_7c15u64; let mut w = move || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z }; for g in [beispiel::ddr4(2, 625, &[(1, 500, 1350, 16)]), beispiel::ddr3(9, 1500), gut] { for _ in 0..4000 { let mut b = g.clone(); for _ in 0..1 + w() % 5 { let i = (w() % b.len() as u64) as usize; b[i] = w() as u8 } if let Some(s) = beispiel::von(&b) { assert!(s.profile.iter().all(|p| (1000..=2000).contains(&p.millivolt) && p.mts < 14_000)) } } }
    }
}
