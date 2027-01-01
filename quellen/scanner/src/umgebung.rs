// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Wer zeichnet: die Grafikkarte, sonst der Prozessor. Klappt das Einrichten der Karte nicht, nimmt iced von selbst den Prozessor.
use std::path::Path;
const TREIBER: [&str; 6] = ["amdgpu", "i915", "xe", "nvidia", "nouveau", "radeon"];
struct Karte { treiber: String, angeschlossen: bool }
fn karten(drm: &Path) -> Vec<Karte> {
    let namen: Vec<String> = std::fs::read_dir(drm).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    namen.iter().filter(|n| n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))).filter_map(|n| {
        let treiber = std::fs::read_link(drm.join(n).join("device/driver")).ok()?.file_name()?.to_string_lossy().into_owned(); if !TREIBER.contains(&treiber.as_str()) { return None }
        let angeschlossen = namen.iter().filter(|a| a.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with('-'))).any(|a| std::fs::read_to_string(drm.join(a).join("status")).is_ok_and(|s| s.trim() == "connected")); Some(Karte { treiber, angeschlossen })
    }).collect()
}
/// Einstellungen für die Grafik: (Name, Wert). Ohne echte Grafikkarte (VM, Notbetrieb) der Prozessor, denn eine nachgemachte Karte wäre langsamer.
/// Hängen alle Bildschirme an der sparsamen Karte eines Notebooks, bleibt die grosse aus.
fn wahl(k: &[Karte]) -> Option<(&'static str, &'static str)> {
    if k.is_empty() { return Some(("ICED_BACKEND", "tiny-skia")) }
    let nv = |k: &&Karte| k.treiber == "nvidia" || k.treiber == "nouveau"; (k.iter().any(|k| nv(&k)) && !k.iter().any(|k| nv(&k) && k.angeschlossen) && k.iter().any(|k| !nv(&k) && k.angeschlossen)).then_some(("WGPU_POWER_PREF", "low"))
}
/// Ganz am Anfang aufrufen, solange es nur einen Faden gibt. Was der Benutzer selbst gesetzt hat, gilt.
pub fn einrichten() {
    if let Some((n, w)) = wahl(&karten(Path::new("/sys/class/drm"))) && std::env::var_os(n).is_none_or(|v| v.is_empty()) {
        // SAFETY: noch kein zweiter Faden
        unsafe { std::env::set_var(n, w) }
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn richtige_karte() {
        let k = |t: &str, an| Karte { treiber: t.into(), angeschlossen: an }; assert_eq!(wahl(&[]), Some(("ICED_BACKEND", "tiny-skia"))); assert_eq!(wahl(&[k("nvidia", true)]), None);
        // PC mit Bild an der grossen Karte, Notebook mit Bild an der sparsamen, Notebook mit Bildschirm an beiden
        assert_eq!(wahl(&[k("amdgpu", false), k("nvidia", true)]), None); assert_eq!(wahl(&[k("i915", true), k("nvidia", false)]), Some(("WGPU_POWER_PREF", "low"))); assert_eq!(wahl(&[k("amdgpu", true), k("nvidia", true)]), None);
    } }
