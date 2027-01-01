// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Übersetzungsdateien von gettext (`.mo`) lesen und schreiben
/// Schlüssel (mit Zusammenhang und Mehrzahl, wie er in der Datei steht) und Übersetzung
pub type Eintrag = (Vec<u8>, Vec<u8>);

pub fn lesen(b: &[u8]) -> Option<Vec<Eintrag>> {
    let klein = match b.get(..4)? { [0xde, 0x12, 0x04, 0x95] => true, [0x95, 0x04, 0x12, 0xde] => false, _ => return None };
    let z = |o: usize| -> Option<usize> { let v: [u8; 4] = b.get(o..o.checked_add(4)?)?.try_into().ok()?; Some(if klein { u32::from_le_bytes(v) } else { u32::from_be_bytes(v) } as usize) };
    let (n, von, nach) = (z(8)?, z(12)?, z(16)?); if n > b.len() / 16 { return None }
    let wort = |t: usize, i: usize| -> Option<Vec<u8>> { let o = t.checked_add(8 * i)?; let (l, a) = (z(o)?, z(o + 4)?); Some(b.get(a..a.checked_add(l)?)?.to_vec()) };
    (0..n).map(|i| Some((wort(von, i)?, wort(nach, i)?))).collect()
}
/// Die Einträge müssen nach Schlüssel geordnet sein, gettext sucht darin durch Halbieren
pub fn schreiben(e: &[Eintrag]) -> Vec<u8> {
    let n = e.len(); let mut kopf: Vec<u32> = vec![0x950412de, 0, n as u32, 28, 28 + 8 * n as u32, 0, 28 + 16 * n as u32]; let mut daten = vec![]; let anfang = 28 + 16 * n;
    for w in e.iter().map(|x| &x.0).chain(e.iter().map(|x| &x.1)) { kopf.push(w.len() as u32); kopf.push((anfang + daten.len()) as u32); daten.extend_from_slice(w); daten.push(0) }
    kopf.iter().flat_map(|v| v.to_le_bytes()).chain(daten).collect()
}
/// Zeile aus dem Kopf, etwa `Plural-Forms`
pub fn kopfzeile<'a>(e: &'a [Eintrag], name: &str) -> Option<&'a str> { let k = std::str::from_utf8(&e.iter().find(|x| x.0.is_empty())?.1).ok()?; k.lines().find_map(|z| z.strip_prefix(name)?.strip_prefix(':')).map(str::trim) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hin_und_zurueck() {
        let e: Vec<Eintrag> = [("", "Content-Type: text/plain; charset=UTF-8\nPlural-Forms: nplurals=2; plural=n != 1;\n"), ("a\0as", "ein\0zwei"), ("b", "Grösse")].map(|(a, b)| (a.into(), b.into())).to_vec();
        let b = schreiben(&e); assert_eq!(lesen(&b).unwrap(), e); assert_eq!(kopfzeile(&e, "Plural-Forms"), Some("nplurals=2; plural=n != 1;"));
        for i in 0..b.len() { let _ = lesen(&b[..i]); } assert!(lesen(b"kein").is_none()); let mut k = b.clone(); k[8..12].fill(0xff); assert!(lesen(&k).is_none());
    }
}
