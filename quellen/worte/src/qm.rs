// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Übersetzungsdateien von Qt (`.qm`). Qt mischt sie nicht mit denen der Grundsprache, darum entsteht hier immer die ganze Datei neu.
const MAGIE: [u8; 16] = [0x3c, 0xb8, 0x64, 0x18, 0xca, 0xef, 0x9c, 0x95, 0xcd, 0x21, 0x1c, 0xbf, 0x60, 0xa1, 0xbd, 0xdd];
/// Abschnitte der Datei
const STELLEN: u8 = 0x42; const TEXTE: u8 = 0x69; const ABHAENGIG: u8 = 0x96; const SPRACHE: u8 = 0xa7;
fn u32_(b: &[u8], o: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?) as usize) }
fn u16er(b: &[u8]) -> Option<String> { String::from_utf16(&b.chunks_exact(2).map(|p| u16::from_be_bytes([p[0], p[1]])).collect::<Vec<_>>()).ok() }
fn als_u16(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_be_bytes).collect() }

/// Jede Übersetzung geht durch `f`; `von` und `nach` sind die Kürzel der Sprache in den Namen der Dateien, auf die ein Sammelkatalog verweist
pub fn umschreiben(b: &[u8], von: &str, nach: &str, f: &dyn Fn(&str) -> String) -> Option<Vec<u8>> {
    if b.get(..16)? != MAGIE { return None } let mut teile = vec![]; let mut o = 16;
    while o < b.len() { let l = u32_(b, o + 1)?; teile.push((b[o], b.get(o + 5..(o + 5).checked_add(l)?)?.to_vec())); o += 5 + l }
    // Neue Lage jeder Meldung, damit die Verweise wieder stimmen
    let mut lage = vec![];
    if let Some((_, t)) = teile.iter_mut().find(|t| t.0 == TEXTE) { let (neu, l) = texte(t, f)?; *t = neu; lage = l }
    for (art, t) in &mut teile {
        match *art {
            STELLEN => for z in t.chunks_exact_mut(8) { let alt = u32_(z, 4)?; let i = lage.binary_search_by_key(&alt, |x: &(usize, usize)| x.0).ok()?; z[4..].copy_from_slice(&(lage[i].1 as u32).to_be_bytes()) },
            ABHAENGIG => { let mut neu = vec![]; let mut o = 0; while o < t.len() { let l = u32_(t, o)?; let n = u16er(t.get(o + 4..(o + 4).checked_add(l)?)?)?; o += 4 + l; let n = als_u16(&n.strip_suffix(&format!("_{von}")).map_or(n.clone(), |s| format!("{s}_{nach}"))); neu.extend((n.len() as u32).to_be_bytes()); neu.extend(n) } *t = neu }
            SPRACHE => *t = nach.as_bytes().to_vec(), _ => {}
        }
    }
    let mut aus = MAGIE.to_vec(); for (art, t) in teile { aus.push(art); aus.extend((t.len() as u32).to_be_bytes()); aus.extend(t) } Some(aus)
}
type Lage = Vec<(usize, usize)>;
fn texte(t: &[u8], f: &dyn Fn(&str) -> String) -> Option<(Vec<u8>, Lage)> {
    let (mut neu, mut lage, mut o, mut anfang) = (Vec::with_capacity(t.len()), vec![], 0, true);
    while o < t.len() {
        if anfang { lage.push((o, neu.len())); anfang = false } let art = t[o]; o += 1; neu.push(art);
        match art {
            1 => anfang = true,                                                      // Ende einer Meldung
            5 => { neu.extend(t.get(o..o + 4)?); o += 4 }                            // alte Prüfzahl
            2 | 3 | 4 | 6 | 7 | 8 => {
                let l = u32_(t, o)?; o += 4; if l == 0xffff_ffff { neu.extend([0xff; 4]); continue } let d = t.get(o..o.checked_add(l)?)?; o += l;
                let d = if art == 3 { als_u16(&f(&u16er(d)?)) } else { d.to_vec() }; neu.extend((d.len() as u32).to_be_bytes()); neu.extend(d)
            }
            _ => return None,
        }
    }
    Some((neu, lage))
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Zwei Meldungen, die zweite wird durch die erste verschoben
    #[test] fn verweise_bleiben_richtig() {
        let m = |x: &str| { let mut v = vec![3]; let t = als_u16(x); v.extend((t.len() as u32).to_be_bytes()); v.extend(t); v.extend([6, 0, 0, 0, 1, b'x', 1]); v }; let (a, b) = (m("Größe"), m("Schließen")); let mut st = vec![]; for (h, o) in [(7u32, 0u32), (9, a.len() as u32)] { st.extend(h.to_be_bytes()); st.extend(o.to_be_bytes()) }
        let mut d = vec![]; let n = als_u16("qtbase_de"); d.extend((n.len() as u32).to_be_bytes()); d.extend(n); let mut q = MAGIE.to_vec(); for (art, t) in [(SPRACHE, b"de".to_vec()), (STELLEN, st), (TEXTE, [a, b].concat()), (ABHAENGIG, d)] { q.push(art); q.extend((t.len() as u32).to_be_bytes()); q.extend(t) }
        let z = umschreiben(&q, "de", "de_CH", &|s| s.replace('ß', "ss")).unwrap(); let such = als_u16("Schliessen"); let p = z.windows(such.len()).position(|w| w == such).unwrap(); assert!(z.windows(als_u16("qtbase_de_CH").len()).any(|w| w == als_u16("qtbase_de_CH")));
        // Die zweite Stelle zeigt auf den Anfang der zweiten Meldung
        let mut o = 16; let (mut stelle, mut text) = (0, 0); while o < z.len() { let l = u32_(&z, o + 1).unwrap(); if z[o] == STELLEN { stelle = u32_(&z, o + 5 + 12).unwrap() } if z[o] == TEXTE { text = o + 5 } o += 5 + l } assert_eq!(text + stelle + 5, p);
        for i in 0..q.len() { let _ = umschreiben(&q[..i], "de", "de_CH", &|s| s.into()); }
    }
}
