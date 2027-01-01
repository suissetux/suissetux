// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Jeder Text der Oberfläche steht in der Tabelle mit den vier Sprachen
use daten::texte::kennt;
use std::path::Path;

/// Zeichenketten eines Ausdrucks, ohne die, mit denen nur verglichen wird
fn texte(s: &str) -> Vec<String> {
    let mut v = vec![]; let b = s.as_bytes(); let mut i = 0; while i < b.len() { if b[i] != b'"' { i += 1; continue } let a = i + 1; i = a; while b[i] != b'"' { i += if b[i] == b'\\' { 2 } else { 1 } } let (vor, nach) = (s[..a - 1].trim_end(), s[i + 1..].trim_start()); if !["=>", "|", "if "].iter().any(|e| nach.starts_with(e)) && !["==", "!=", "("].iter().any(|e| vor.ends_with(e)) { v.push(s[a..i].to_string()) } i += 1 } v
}
/// Erstes Argument eines Aufrufs, `s` beginnt nach der Klammer
fn argument(s: &str) -> &str {
    let (mut tief, mut drin, mut weiter) = (0, false, false); for (i, c) in s.char_indices() { if weiter { weiter = false; continue } match c { '\\' if drin => weiter = true, '"' => drin = !drin, _ if drin => {} '(' | '[' | '{' => tief += 1, ')' | ']' | '}' if tief == 0 => return &s[..i], ')' | ']' | '}' => tief -= 1, ',' if tief == 0 => return &s[..i], _ => {} } } s
}
#[test] fn alles_uebersetzt() {
    let o = Path::new(env!("CARGO_MANIFEST_DIR")); let mut zahl = 0; let mut fehlt = vec![];
    for d in ["src", "../daten/src"].iter().flat_map(|d| std::fs::read_dir(o.join(d)).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs") && !p.ends_with("texte.rs")) {
        let q = std::fs::read_to_string(&d).unwrap(); let q = q.split("#[cfg(test)]").next().unwrap();
        for ruf in ["t(", "tf("] { for (i, _) in q.match_indices(ruf) { if q[..i].ends_with(|c: char| c.is_alphanumeric() || "_.".contains(c)) { continue } let a = argument(&q[i + ruf.len()..]).trim(); let v = if a.starts_with('"') { vec![a.trim_matches('"').to_string()] } else { texte(a) }; for s in v { zahl += 1; if !kennt(&s) { fehlt.push(s) } } } }
        // Namen, die erst später durch `t` gehen
        if d.ends_with("mainboard.rs") { for z in q.split("e(\"").skip(1) { if let Some(s) = z.split_once("\", \"").filter(|(a, _)| a.bytes().all(|b| b.is_ascii_lowercase())).and_then(|(_, r)| r.split('"').next()) { zahl += 1; if !kennt(s) { fehlt.push(s.into()) } } } }
        if d.ends_with("format.rs") { for s in texte(q.split("MONATE: [&str; 12] = [").nth(1).unwrap().split(']').next().unwrap()) { zahl += 1; if !kennt(&s) { fehlt.push(s) } } }
    }
    for s in ["Chipsatz", "Spannungswandler", "NVMe-SSD", "Interner Speicher", "Speicherkarte", "Blu-ray-Laufwerk", "DVD-Laufwerk", "Diskettenlaufwerk", "USB-Stick", "Externe Festplatte", "Externe SSD", "Virtuelles Laufwerk", "Festplatte", "SATA-SSD"] { if !kennt(s) { fehlt.push(s.into()) } }
    assert!(zahl > 300, "nur {zahl} Texte gefunden"); fehlt.sort(); fehlt.dedup(); assert!(fehlt.is_empty(), "{fehlt:#?}");
}
