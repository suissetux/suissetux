// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Speichermodule aus der SMBIOS-Tabelle (DSP0134): Typ 16 (Speicherfeld) und Typ 17 (Steckplatz).
//! Die Tabelle schreibt die Firmware, sie gilt als nicht vertrauenswürdig: Jede Länge wird geprüft, jeder Text gesäubert.
use crate::{Bestueckung, Modul, jedec};

/// Grösser ist keine echte Tabelle
pub const GRENZE: usize = 1 << 20;
const MODULE: usize = 256;

struct Teil<'a> { art: u8, daten: &'a [u8], texte: &'a [u8] }
impl Teil<'_> {
    fn b(&self, i: usize) -> Option<u8> { self.daten.get(i).copied() }
    fn zahl<const N: usize>(&self, i: usize) -> Option<u64> { let s = self.daten.get(i..i.checked_add(N)?)?; Some(s.iter().rev().fold(0, |a, b| a << 8 | *b as u64)) }
    /// Text Nummer `n` hinter dem festen Teil; 0 = keiner
    fn text(&self, i: usize) -> String {
        let n = self.b(i).unwrap_or(0) as usize; if n == 0 { return String::new() }
        self.texte.split(|b| *b == 0).nth(n - 1).map(sauber).unwrap_or_default()
    }
}
/// Druckbare Zeichen, höchstens 48; Platzhalter der Hersteller zählen als leer
fn sauber(b: &[u8]) -> String {
    let t: String = String::from_utf8_lossy(b).chars().map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { ' ' }).take(48).collect(); let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let k = t.to_ascii_lowercase(); if ["unknown", "not specified", "none", "undefined", "to be filled by o.e.m.", "no dimm", "not available", "n/a", "empty", "default string"].contains(&k.as_str()) || k.chars().all(|c| c == '0' || c == 'x' || c == ' ') { String::new() } else { t }
}
fn teile(tabelle: &[u8]) -> Vec<Teil<'_>> {
    let (mut v, mut i) = (vec![], 0); let t = &tabelle[..tabelle.len().min(GRENZE)];
    while let Some(kopf) = t.get(i..i + 4) {
        let laenge = kopf[1] as usize; if laenge < 4 { break } let Some(daten) = t.get(i..i + laenge) else { break };
        // Danach kommen die Texte bis zu zwei Nullbytes
        let rest = &t[i + laenge..]; let Some(ende) = rest.windows(2).position(|w| w == [0, 0]) else { break };
        v.push(Teil { art: kopf[0], daten, texte: &rest[..ende] }); if kopf[0] == 127 { break } i += laenge + ende + 2;
    }
    v
}
fn speicherart(a: u8) -> &'static str {
    match a { 0x12 => "DDR", 0x13 => "DDR2", 0x18 => "DDR3", 0x1a => "DDR4", 0x1b => "LPDDR", 0x1c => "LPDDR2", 0x1d => "LPDDR3", 0x1e => "LPDDR4", 0x20 => "HBM", 0x21 => "HBM2", 0x22 => "DDR5", 0x23 => "LPDDR5", _ => "" }
}
/// Bauform nach Steckplatz und Eigenschaften. LPDDR gibt es nicht als SO-DIMM: Was die Firmware dort behauptet, zählt nicht.
fn bauform(form: u8, art: &str, eigenschaften: u64) -> &'static str {
    let gepuffert = eigenschaften & 1 << 13 != 0; match form { 0x0b => "fest", 0x05 | 0x10 if art.starts_with("LPDDR") => "fest", 0x11 => "CAMM2", _ if art.starts_with("LPDDR") => "", 0x09 if gepuffert => "RDIMM", 0x09 => "DIMM", 0x0d => "SO-DIMM", 0x0f => "FB-DIMM", 0x12 => "CUDIMM", 0x13 => "CSO-DIMM", _ => "" }
}
/// Kleinstes Tempo, mit dem es diese Bauart gibt
fn langsamstes(art: &str) -> u32 { match art { "DDR2" => 400, "DDR3" => 800, "DDR4" => 1600, "DDR5" => 3200, _ => 0 } }
/// Eingestelltes Tempo in MT/s. Manche Firmware schreibt den Takt in MHz hin, also die Hälfte.
fn eingestellt(jetzt: u32, hoechst: u32, art: &str) -> u32 {
    let halb = jetzt > 0 && (jetzt < langsamstes(art) || hoechst > 0 && (jetzt * 2).abs_diff(hoechst) <= 2); if halb && jetzt < 20_000 { let d = jetzt * 2; if d.abs_diff(hoechst) <= 2 { hoechst } else { d } } else { jetzt }
}
fn modul(t: &Teil) -> Modul {
    let gross = match t.zahl::<2>(0x0c).unwrap_or(0) { 0 | 0xffff => 0, 0x7fff => t.zahl::<4>(0x1c).unwrap_or(0) & 0x7fff_ffff, n if n & 0x8000 != 0 => (n & 0x7fff) / 1024, n => n };
    // Ab 65535 steht die Geschwindigkeit in einem zweiten Feld
    let tempo = |kurz: usize, lang: usize| match t.zahl::<2>(kurz).unwrap_or(0) { 0xffff => (t.zahl::<4>(lang).unwrap_or(0) & 0x7fff_ffff) as u32, n => n as u32 };
    let platz = t.text(0x10); if gross == 0 { return Modul { platz, bank: t.text(0x11), ..Default::default() } }
    let art = speicherart(t.b(0x12).unwrap_or(0)); let max = tempo(0x15, 0x54); let mts_max = if max < langsamstes(art) { max.saturating_mul(2) } else { max };
    // Der Name kommt aus dem Text; steht dort nur eine Kennung oder nichts, aus der Kennung des Moduls
    let text = t.text(0x17); let kennung = || t.zahl::<2>(0x2c).and_then(|k| jedec::name(k as u8, (k >> 8) as u8)).unwrap_or("").to_string(); let hersteller = match jedec::aus_text(&text) { Some(Some(n)) => n.into(), Some(None) => kennung(), None if text.is_empty() => kennung(), None => text };
    let breite = |i: usize| t.zahl::<2>(i).filter(|b| (1..=1024).contains(b)).unwrap_or(0) as u32;
    let mts = eingestellt(tempo(0x20, 0x58), mts_max, art); /* Die Tabelle kennt nur LPDDR5; über 6400 MT/s ist es laut Norm immer LPDDR5X */ let art = if art == "LPDDR5" && mts.max(mts_max) > 6400 { "LPDDR5X" } else { art };
    Modul { platz, bank: t.text(0x11), hersteller, modell: t.text(0x1a), art: art.into(), mb: gross, mts, mts_max, millivolt: t.zahl::<2>(0x26).unwrap_or(0) as u32, form: bauform(t.b(0x0e).unwrap_or(0), art, t.zahl::<2>(0x13).unwrap_or(0)).into(), breite: breite(0x0a), rang: t.b(0x1b).unwrap_or(0) as u32 & 15 }
}
pub fn lesen(tabelle: &[u8]) -> Bestueckung {
    let mut b = Bestueckung::default(); let teile = teile(tabelle);
    // Nur der Arbeitsspeicher, nicht der Zwischenspeicher, der Grafikspeicher oder der Baustein mit der Firmware
    let fremd: Vec<u64> = teile.iter().filter(|t| t.art == 16 && t.b(5) != Some(3)).filter_map(|t| t.zahl::<2>(2)).collect(); let kein_ram = |t: &Teil| matches!(t.b(0x12), Some(5 | 8..=0x0c | 0x1f)) || t.zahl::<2>(4).is_some_and(|h| fremd.contains(&h));
    for t in teile {
        match t.art {
            16 if t.b(5) == Some(3) => {
                b.max_mb = b.max_mb.saturating_add(match t.zahl::<4>(7) { Some(0x8000_0000) => t.zahl::<8>(0x0f).unwrap_or(0) >> 20, Some(kb) => kb / 1024, None => 0 });
                if b.ecc != "ecc" { b.ecc = match t.b(6) { Some(5..=7) => "ecc", Some(3) => "keine", _ => "" }.into() }
            }
            17 if b.module.len() < MODULE && !kein_ram(&t) => b.module.push(modul(&t)),
            _ => {}
        }
    }
    b
}

#[cfg(test)]
pub mod beispiel {
    /// Baut einen Eintrag: fester Teil ab Byte 4 und Texte
    pub fn eintrag(art: u8, fest: &[(usize, &[u8])], laenge: usize, texte: &[&str]) -> Vec<u8> {
        let mut v = vec![0; laenge]; (v[0], v[1]) = (art, laenge as u8); for (i, b) in fest { v[*i..i + b.len()].copy_from_slice(b) }
        for t in texte { v.extend(t.as_bytes()); v.push(0) } if texte.is_empty() { v.push(0) } v.push(0); v
    }
    /// Ein Modul mit Text für Platz, Bank, Hersteller und Modell; `mehr` überschreibt einzelne Felder
    pub fn modul(texte: [&str; 4], art: u8, mb: u16, tempo: (u16, u16), millivolt: u16, mehr: &[(usize, &[u8])]) -> Vec<u8> {
        let (a, b, c, d) = (mb.to_le_bytes(), tempo.0.to_le_bytes(), tempo.1.to_le_bytes(), millivolt.to_le_bytes()); let mut f: Vec<(usize, &[u8])> = vec![(8, &[64, 0, 64, 0]), (0x0c, &a), (0x0e, &[9]), (0x10, &[1, 2, 0, 0]), (0x12, &[0]), (0x15, &b), (0x17, &[3]), (0x1a, &[4]), (0x1b, &[1]), (0x20, &c), (0x26, &d)]; let x = [art]; f.push((0x12, &x)); f.extend(mehr); eintrag(17, &f, 0x5c, &texte)
    }
    pub fn tabelle() -> Vec<u8> {
        let mut t = eintrag(16, &[(4, &[3]), (5, &[3]), (6, &[3]), (7, &(192u32 << 20).to_le_bytes()), (0x0d, &[4, 0])], 0x17, &[]);
        let voll = |platz: &str| eintrag(17, &[(0x0c, &0x7fffu16.to_le_bytes()), (0x10, &[1]), (0x11, &[2]), (0x12, &[0x22]), (0x15, &6000u16.to_le_bytes()), (0x17, &[3]), (0x18, &[4]), (0x1a, &[5]), (0x1c, &49152u32.to_le_bytes()), (0x20, &6000u16.to_le_bytes()), (0x26, &1400u16.to_le_bytes())], 0x5c, &[platz, "P0 CHANNEL A", "G Skill Intl", "GEHEIME-NUMMER", "F5-6000J3040G48G  "]);
        let leer = |platz: &str| eintrag(17, &[(0x10, &[1]), (0x17, &[2])], 0x5c, &[platz, "Unknown"]);
        t.extend(leer("DIMM_A1")); t.extend(voll("DIMM_A2")); t.extend(leer("DIMM_B1")); t.extend(voll("DIMM_B2")); t.extend(eintrag(127, &[], 4, &[])); t
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zwei_module_in_vier_plaetzen() {
        let b = lesen(&beispiel::tabelle()); assert_eq!((b.module.len(), b.max_mb, b.ecc.as_str()), (4, 192 << 10, "keine"));
        let m = &b.module[1]; assert_eq!((m.platz.as_str(), m.art.as_str(), m.mb, m.mts, m.millivolt, m.modell.as_str(), m.hersteller.as_str()), ("DIMM_A2", "DDR5", 49152, 6000, 1400, "F5-6000J3040G48G", "G Skill Intl"));
        assert_eq!((b.module[0].mb, b.module[0].platz.as_str()), (0, "DIMM_A1")); assert!(!format!("{b:?}").contains("GEHEIM"), "Seriennummern gehen nicht hinaus");
    }
    /// So verschieden schreiben es die Hersteller von Mainboards und Notebooks
    #[test] fn fremde_computer() {
        let l = |m: Vec<u8>| lesen(&m).module.pop().unwrap();
        // Takt in MHz statt MT/s, Kennung statt Name, Flash-Baustein der Firmware
        let m = l(beispiel::modul(["ChannelA-DIMM0", "BANK 0", "029E", "CMK16GX4M2B3200C16"], 0x1a, 8192, (3200, 1600), 1350, &[])); assert_eq!((m.mts, m.mts_max, m.hersteller.as_str(), m.form.as_str(), m.breite, m.rang), (3200, 3200, "Corsair", "DIMM", 64, 1));
        let m = l(beispiel::modul(["DIMM 0", "P0 CHANNEL A", "Unknown", "x"], 0x22, 16384, (5600, 2800), 1100, &[(0x0e, &[0x0d]), (0x2c, &[0x80, 0xce]), (0x1b, &[2])])); assert_eq!((m.mts, m.hersteller.as_str(), m.form.as_str(), m.rang), (5600, "Samsung", "SO-DIMM", 2));
        let m = l(beispiel::modul(["DIMM 0", "", "7E01", "x"], 0x1a, 8192, (1333, 1333), 1200, &[])); assert_eq!((m.mts, m.mts_max, m.hersteller.as_str()), (2666, 2666, ""), "DDR4 mit 1333 MT/s gibt es nicht");
        // Mit Absicht langsamer: nicht verdoppeln
        for (max, jetzt) in [(6000, 4800), (3600, 2133), (3200, 2400), (1600, 1333), (0, 6000)] { let m = l(beispiel::modul(["", "", "", ""], if max == 1600 { 0x18 } else if max > 4000 || max == 0 { 0x22 } else { 0x1a }, 8192, (max, jetzt), 0, &[])); assert_eq!(m.mts, jetzt as u32) }
        // Verlöteter LPDDR5, den die Firmware als SO-DIMM ausgibt, und richtig angegeben; gepuffertes Servermodul
        assert_eq!(l(beispiel::modul(["", "", "", ""], 0x23, 2048, (6400, 6400), 500, &[(0x0e, &[0x0d])])).form, ""); assert_eq!(l(beispiel::modul(["", "", "", ""], 0x23, 2048, (7500, 7500), 500, &[(0x0e, &[0x0b]), (8, &[16, 0, 16, 0])])).form, "fest"); assert_eq!(l(beispiel::modul(["", "", "", ""], 0x1a, 8192, (3200, 3200), 1200, &[(0x13, &[0x80, 0x20]), (8, &[72, 0, 64, 0])])).form, "RDIMM");
        let mut t = beispiel::eintrag(16, &[(2, &[7, 0]), (4, &[3]), (5, &[4])], 0x17, &[]); t.extend(beispiel::modul(["SYSTEM ROM", "", "", ""], 9, 16, (0, 0), 0, &[])); t.extend(beispiel::modul(["VRAM", "", "", ""], 0x1a, 4096, (0, 0), 0, &[(4, &[7, 0])])); assert!(lesen(&t).module.is_empty());
    }
    #[test] fn kaputte_tabellen() {
        let t = beispiel::tabelle(); for n in 0..t.len() { lesen(&t[..n]); }
        for b in [&[][..], &[17], &[17, 0, 0, 0], &[17, 255, 0, 0], &[17, 4, 0, 0, 1], &[17, 4, 0, 0, 0, 0]] { assert!(lesen(b).module.len() < 2) }
        // Steuerzeichen und Umlaute aus fremder Kodierung
        let e = beispiel::eintrag(17, &[(0x0c, &8192u16.to_le_bytes()), (0x10, &[1])], 0x28, &["A\u{1b}[31m\u{7f}ü"]); assert_eq!(lesen(&e).module[0].platz, "A [31m");
    }
    /// Zufall darf nie abstürzen, auch wenn einzelne Bytes einer echten Tabelle kippen
    #[test] fn zufall() {
        let mut z = 0x9e37_79b9_7f4a_7c15u64; let mut w = move || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z };
        for _ in 0..4000 { let n = (w() % 700) as usize; let b: Vec<u8> = (0..n).map(|_| w() as u8).collect(); lesen(&b); }
        let t = beispiel::tabelle(); for _ in 0..8000 { let mut b = t.clone(); for _ in 0..1 + w() % 6 { let i = (w() % b.len() as u64) as usize; b[i] = w() as u8 } for m in lesen(&b).module { assert!(m.platz.len() <= 48 && m.modell.is_ascii()) } }
    }
}
