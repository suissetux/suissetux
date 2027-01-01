// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tastaturbelegung und Wiederholtempo der eigenen Sitzung.
//! Die Belegung für Start und Anmeldung (auch das Laufwerkspasswort!) bleibt bewusst, wie sie installiert wurde: Niemand soll sich aussperren.
use super::*;
/// (Pause in ms, Anschläge je Sekunde): langsam, normal, schnell
const TEMPI: [(u32, u32); 3] = [(800, 15), (600, 25), (300, 45)];

/// Liest `evdev.lst`: Belegungen und Varianten mit englischem Namen
pub fn auswerten(t: &str) -> Vec<Belegung> {
    let (mut teil, mut v) = ("", vec![]);
    for z in t.lines() { if let Some(k) = z.strip_prefix("! ") { teil = k.trim(); continue } let Some((k, name)) = z.trim().split_once(char::is_whitespace) else { continue }; let name = name.trim();
        match teil { "layout" if k != "custom" => v.push(Belegung { art: k.into(), form: String::new(), name: name.into() }), "variant" => if let Some((l, n)) = name.split_once(':') { v.push(Belegung { art: l.trim().into(), form: k.into(), name: n.trim().into() }) }, _ => {} } }
    v
}
/// Übersetzungen einer gettext-Datei (`.mo`), Schlüssel ist der englische Text
pub fn woerter(b: &[u8]) -> HashMap<String, String> {
    let z = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize); let mut m = HashMap::new(); if z(0) != Some(0x950412de) { return m }
    let (Some(n), Some(o), Some(t)) = (z(8), z(12), z(16)) else { return m };
    for i in 0..n.min(20000) { let s = |a: usize| { let (l, p) = (z(a + i * 8)?, z(a + i * 8 + 4)?); String::from_utf8(b.get(p..p.checked_add(l)?)?.to_vec()).ok() }; if let (Some(k), Some(w)) = (s(o), s(t)) && !w.is_empty() { m.insert(k, w); } } m
}
pub async fn lesen() -> Tastatur {
    let mut alle = auswerten(&std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default()); let l = kern::sprache::kuerzel();
    let w = std::fs::read(format!("/usr/share/locale/{l}/LC_MESSAGES/xkeyboard-config.mo")).ok().map(|b| woerter(&b)).unwrap_or_default();
    for b in &mut alle { if let Some(n) = w.get(&b.name) { b.name = n.clone() } } alle.sort_by_cached_key(|b| kern::suche::schlicht(&b.name));
    let l = |k| kde_lesen("kxkbrc", "Layout", k).unwrap_or_default(); let formen: Vec<String> = l("VariantList").split(',').map(|s| s.trim().into()).collect();
    let gewaehlt = l("LayoutList").split(',').map(str::trim).filter(|s| !s.is_empty()).enumerate().map(|(i, a)| { let f = formen.get(i).cloned().unwrap_or_default(); alle.iter().find(|b| b.art == a && b.form == f).cloned().unwrap_or(Belegung { name: a.into(), art: a.into(), form: f }) }).collect();
    let pause: u32 = kde_lesen("kcminputrc", "Keyboard", "RepeatDelay").and_then(|w| w.parse().ok()).unwrap_or(600); let tempo = (0..3).min_by_key(|i| TEMPI[*i].0.abs_diff(pause)).unwrap_or(1) as u8;
    Tastatur { alle, gewaehlt, tempo, numlock: numlock_stand().await }
}
/// Setzt es für Startbild, Anmeldung und Sitzung (`quellen/system/numlock`)
const NUMLOCK: &str = "/usr/lib/suissetux/numlock";
async fn numlock_stand() -> Option<bool> { if !std::path::Path::new(NUMLOCK).exists() { return None } match laufen(&[NUMLOCK, "stand"]).await.ok()?.trim() { "an" => Some(true), "aus" => Some(false), _ => None } }
/// Zuerst mit Rechten für den ganzen PC; erst wenn das geklappt hat, auch gleich in dieser Sitzung (KDE: 0 = an, 1 = aus)
pub async fn numlock(an: bool) -> Result<(), Fehler> {
    let a = tokio::process::Command::new("pkexec").args([NUMLOCK, if an { "an" } else { "aus" }]).stdin(std::process::Stdio::null()).output().await?;
    match a.status.code() { Some(0) => {} Some(126 | 127) => return Err("abgebrochen".into()), _ => return Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
    kde("kcminputrc", &[("Keyboard", "NumLock", if an { "0" } else { "1" })]).await?; sitzung().await?.emit_signal(None::<&str>, "/Layouts", "org.kde.keyboard", "reloadConfig", &()).await?; Ok(())
}
pub async fn belegen(v: &[Belegung]) -> Result<(), Fehler> {
    if v.is_empty() { return Err("keine Belegung".into()) } let reihe = |f: fn(&Belegung) -> &str| v.iter().map(f).collect::<Vec<_>>().join(",");
    kde("kxkbrc", &[("Layout", "LayoutList", &reihe(|b| &b.art)), ("Layout", "VariantList", &reihe(|b| &b.form)), ("Layout", "DisplayNames", &vec![""; v.len()].join(",")), ("Layout", "Use", "true")]).await?;
    sitzung().await?.emit_signal(None::<&str>, "/Layouts", "org.kde.keyboard", "reloadConfig", &()).await?; Ok(())
}
pub async fn tempo(n: u8) -> Result<(), Fehler> { let (p, r) = TEMPI[(n as usize).min(2)]; kde("kcminputrc", &[("Keyboard", "RepeatDelay", &p.to_string()), ("Keyboard", "RepeatRate", &r.to_string())]).await }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn liste() { let v = auswerten("! model\n  pc105 Generic\n\n! layout\n  ch              German (Switzerland)\n  custom          A user-defined custom Layout\n\n! variant\n  fr              ch: French (Switzerland)\n\n! option\n  grp Switch\n"); assert_eq!(v, [Belegung { art: "ch".into(), form: "".into(), name: "German (Switzerland)".into() }, Belegung { art: "ch".into(), form: "fr".into(), name: "French (Switzerland)".into() }]); }
    #[test] fn kaputte_mo() { assert!(woerter(b"").is_empty()); assert!(woerter(&[0xde, 0x12, 4, 0x95, 0, 0, 0, 0, 255, 255, 255, 255, 1, 0, 0, 0, 2, 0, 0, 0]).is_empty()); }
}
