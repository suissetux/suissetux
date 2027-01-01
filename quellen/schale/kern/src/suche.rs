// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Suche im Startmenü: ohne Gross/Klein und Akzente, Anfang zählt mehr als Mitte
use crate::apps::App;
use std::path::{Path, PathBuf};

pub fn schlicht(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => aus.push('a'), 'ö' | 'ò' | 'ó' | 'ô' | 'õ' => aus.push('o'), 'ü' | 'ù' | 'ú' | 'û' => aus.push('u'),
            'é' | 'è' | 'ê' | 'ë' => aus.push('e'), 'í' | 'ì' | 'î' | 'ï' => aus.push('i'), 'ç' => aus.push('c'), 'ñ' => aus.push('n'), 'ß' => aus.push_str("ss"), 'œ' => aus.push_str("oe"),
            '\u{300}'..='\u{36f}' => {}
            _ => aus.push(c),
        }
    }
    aus
}
/// Punkte für einen Text, 0 = kein Treffer. Beide Seiten müssen `schlicht` sein.
fn punkte(text: &str, wort: &str) -> u32 {
    if text == wort { 100 } else if text.starts_with(wort) { 80 }
    else if text.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(wort)) { 60 }
    else if wort.len() > 1 && text.contains(wort) { 40 } else { 0 }
}
pub fn bewerten(a: &App, eingabe: &str) -> u32 {
    let e = schlicht(eingabe);
    let mut summe = 0;
    // Jedes Wort muss irgendwo passen
    for w in e.split_whitespace() {
        let kurz = a.id.rsplit('.').next().unwrap_or("");
        let p = [punkte(&schlicht(&a.name), w) * 10, punkte(&schlicht(&a.gattung), w) * 5, punkte(&schlicht(kurz), w) * 5, a.worte.iter().map(|k| punkte(&schlicht(k), w)).max().unwrap_or(0) * 4, punkte(&schlicht(&a.kommentar), w) * 2].into_iter().max().unwrap();
        if p == 0 { return 0 }
        summe += p;
    }
    summe
}
pub fn apps<'a>(alle: &'a [App], eingabe: &str, starts: impl Fn(&str) -> u32) -> Vec<&'a App> {
    let mut v: Vec<_> = alle.iter().filter(|a| !a.versteckt).filter_map(|a| { let p = bewerten(a, eingabe); (p > 0).then(|| (p + starts(&a.id).min(20) * 5, a)) }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    v.into_iter().map(|x| x.1).collect()
}
/// Dateien im Heimordner, deren Name alle Wörter enthält. Bricht ab, sobald `weiter` nein sagt.
pub fn dateien(wurzel: &Path, eingabe: &str, hoechstens: usize, weiter: impl Fn() -> bool) -> Vec<PathBuf> {
    let e = schlicht(eingabe);
    let worte: Vec<_> = e.split_whitespace().collect();
    if worte.is_empty() { return vec![] }
    let (mut treffer, mut offen, mut zahl) = (vec![], std::collections::VecDeque::from([(wurzel.to_path_buf(), 0u8)]), 0u32);
    while let Some((o, tiefe)) = offen.pop_front() {
        for d in std::fs::read_dir(&o).into_iter().flatten().flatten() {
            zahl += 1;
            if zahl > 60_000 || (zahl % 256 == 0 && !weiter()) { offen.clear(); break }
            let n = d.file_name(); let n = n.to_string_lossy();
            if n.starts_with('.') { continue }
            let ordner = d.file_type().is_ok_and(|t| t.is_dir());
            if ordner && tiefe < 6 && !matches!(n.as_ref(), "node_modules" | "target" | "__pycache__") { offen.push_back((d.path(), tiefe + 1)) }
            let s = schlicht(&n);
            // Verknüpfungen auf eine App (auf dem Desktop) stehen schon bei den Apps
            if s.ends_with(".desktop") && std::fs::read_link(d.path()).is_ok() { continue }
            if worte.iter().all(|w| s.contains(w)) { treffer.push((punkte(&s, worte[0]), tiefe, d.path())) }
        }
    }
    treffer.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    // Eine Verknüpfung auf etwas, das selbst gefunden wurde, wäre derselbe Treffer ein zweites Mal
    let echte: std::collections::HashSet<PathBuf> = treffer.iter().filter(|t| std::fs::read_link(&t.2).is_err()).filter_map(|t| std::fs::canonicalize(&t.2).ok()).collect(); let mut verweise = std::collections::HashSet::new();
    treffer.into_iter().map(|x| x.2).filter(|p| std::fs::read_link(p).is_err() || std::fs::canonicalize(p).is_ok_and(|z| !echte.contains(&z) && verweise.insert(z))).take(hoechstens).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn a(id: &str, name: &str, gattung: &str, worte: &[&str]) -> App { App { id: id.into(), name: name.into(), gattung: gattung.into(), worte: worte.iter().map(|s| s.to_string()).collect(), ..Default::default() } }
    #[test] fn reihenfolge() {
        let v = [a("org.kde.dolphin", "Dolphin", "Dateiverwaltung", &["files"]), a("firefox", "Firefox", "Webbrowser", &["Internet"]), a("x.partitionmanager", "KDE-Partitionsverwaltung", "", &[]), a("o", "Öffnen", "", &[])];
        let n = |e: &str| apps(&v, e, |_| 0).iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(n("datei"), ["Dolphin"]); assert_eq!(n("web"), ["Firefox"]); assert_eq!(n("offnen"), ["Öffnen"]); assert_eq!(n("part verw"), ["KDE-Partitionsverwaltung"]);
        assert!(n("zzz").is_empty());
    }
    #[test] fn nutzung_zaehlt() {
        let v = [a("a", "Karte A", "", &[]), a("b", "Karte B", "", &[])];
        assert_eq!(apps(&v, "karte", |i| if i == "b" { 3 } else { 0 })[0].id, "b");
    }
    #[test] fn dateisuche() {
        let o = std::env::temp_dir().join(format!("suche-{}", std::process::id()));
        std::fs::create_dir_all(o.join("Ünter/.geheim")).unwrap();
        for d in ["Ünter/Einkaufsliste.txt", "Ünter/.geheim/Einkauf", "Bild.jpg"] { std::fs::write(o.join(d), "").unwrap() }
        assert_eq!(dateien(&o, "einkauf", 9, || true), [o.join("Ünter/Einkaufsliste.txt")]);
        assert_eq!(dateien(&o, "unter", 9, || true), [o.join("Ünter")]);
        // Verknüpfungen nur, wenn das Ziel nicht selbst erscheint
        std::os::unix::fs::symlink(o.join("Ünter"), o.join("Ünter 2")).unwrap(); assert_eq!(dateien(&o, "unter", 9, || true), [o.join("Ünter")]); std::os::unix::fs::symlink(o.join("Ünter"), o.join("Kasse")).unwrap(); assert_eq!(dateien(&o, "kasse", 9, || true), [o.join("Kasse")]);
        std::os::unix::fs::symlink("/usr/share/applications/kasse.desktop", o.join("kasse.desktop")).unwrap(); assert_eq!(dateien(&o, "kasse", 9, || true).len(), 1);
        std::fs::remove_dir_all(o).unwrap();
    }
}
