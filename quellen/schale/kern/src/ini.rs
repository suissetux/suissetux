// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleine Hilfe für KDE-Einstellungsdateien (kdeglobals, kwinrc): einzelne Werte setzen, alles andere unverändert lassen.
fn kopf(z: &str) -> Option<&str> { let z = z.trim(); (z.starts_with('[') && z.ends_with(']')).then_some(z) }

/// Setzt `[gruppe] schluessel=wert`; `gruppe` ohne Klammern, Untergruppen als `A][B`
pub fn setzen(text: &str, gruppe: &str, schluessel: &str, wert: &str) -> String {
    let g = format!("[{gruppe}]");
    let mut aus: Vec<String> = vec![];
    let (mut drin, mut fertig, mut gesehen) = (false, false, false);
    for z in text.lines() {
        if let Some(k) = kopf(z) {
            if drin && !fertig { einfuegen(&mut aus, schluessel, wert); fertig = true }
            drin = k == g;
            gesehen |= drin;
        } else if drin && z.split_once('=').is_some_and(|(k, _)| k.trim() == schluessel) {
            if !fertig { aus.push(format!("{schluessel}={wert}")); fertig = true }
            continue;
        }
        aus.push(z.to_string());
    }
    if !fertig {
        if !gesehen { if aus.last().is_some_and(|z| !z.is_empty()) { aus.push(String::new()) } aus.push(g) }
        einfuegen(&mut aus, schluessel, wert);
    }
    aus.join("\n") + "\n"
}
fn einfuegen(aus: &mut Vec<String>, k: &str, w: &str) {
    let mut i = aus.len();
    while i > 0 && aus[i - 1].trim().is_empty() { i -= 1 }
    aus.insert(i, format!("{k}={w}"));
}
/// Ersetzt ganze Gruppen durch die aus `quelle` (für Farbschemen)
pub fn gruppen_ersetzen(text: &str, quelle: &str, nur: impl Fn(&str) -> bool) -> String {
    let mut aus = String::new();
    let mut weg = false;
    for z in text.lines() {
        if let Some(k) = kopf(z) { weg = nur(k) }
        if !weg { aus.push_str(z); aus.push('\n') }
    }
    while aus.ends_with("\n\n") { aus.pop(); }
    let mut an = false;
    for z in quelle.lines() {
        if let Some(k) = kopf(z) { an = nur(k); if an && !aus.is_empty() { aus.push('\n') } }
        if an && !z.trim().is_empty() { aus.push_str(z); aus.push('\n') }
    }
    aus
}
pub fn lesen<'a>(text: &'a str, gruppe: &str, schluessel: &str) -> Option<&'a str> {
    let g = format!("[{gruppe}]");
    let mut drin = false;
    for z in text.lines() {
        if let Some(k) = kopf(z) { drin = k == g } else if drin && let Some((k, w)) = z.split_once('=') && k.trim() == schluessel { return Some(w.trim()) }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn setzt_und_laesst_rest() {
        let a = "[A]\nx=1\ny=2\n\n[B]\nz=3\n";
        assert_eq!(setzen(a, "A", "y", "9"), "[A]\nx=1\ny=9\n\n[B]\nz=3\n");
        assert_eq!(setzen(a, "A", "neu", "9"), "[A]\nx=1\ny=2\nneu=9\n\n[B]\nz=3\n");
        assert_eq!(setzen(a, "C", "k", "v"), "[A]\nx=1\ny=2\n\n[B]\nz=3\n\n[C]\nk=v\n");
        assert_eq!(setzen("", "C", "k", "v"), "[C]\nk=v\n");
        assert_eq!(lesen(a, "B", "z"), Some("3"));
        assert_eq!(lesen(a, "A", "z"), None);
    }
    #[test] fn gruppen() {
        let r = gruppen_ersetzen("[General]\na=1\n\n[Colors:View]\nalt=1\n", "[Colors:View]\nneu=2\n\n[Andere]\nq=1\n", |g| g.starts_with("[Colors:"));
        assert_eq!(r, "[General]\na=1\n\n[Colors:View]\nneu=2\n");
    }
}
