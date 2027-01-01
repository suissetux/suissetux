// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Frühere Stände: Übersicht lesen (für alle lesbar), ändern über das kleine Programm mit Rechten
use super::*;
use crate::standseite::Standtat;
const PROGRAMM: &str = "/usr/lib/suissetux/staende";
/// `None`: Dieses System liegt nicht auf Btrfs
pub fn lesen() -> Option<::staende::Uebersicht> { ::staende::uebersicht_lesen() }
/// Lässt das System neu ansehen, wenn der letzte Befund älter als eine Minute ist, und wartet auf das Ergebnis. `true`, wenn es eines gibt
pub async fn ansehen() -> bool {
    let Some(alt) = lesen() else { return false }; if ::staende::jetzt().saturating_sub(alt.geprueft_am) < 60 { return false }
    if let Err(e) = starten("suissetux-staende-ansehen.service").await { eprintln!("Zustand: {e}"); return false }
    for _ in 0..120 { tokio::time::sleep(Duration::from_millis(250)).await; if lesen().is_some_and(|u| u.geprueft_am != alt.geprueft_am) { return true } } false
}
/// Diese zwei Dienste darf jeder starten, der vor dem PC sitzt (60-suissetux-staende.rules)
async fn starten(d: &str) -> Result<(), Fehler> { systembus().await?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StartUnit", &(d, "replace")).await?; Ok(()) }
pub async fn tun(s: &Standtat) -> Result<(), Fehler> {
    if let Some(w) = s.worte() {
        let a = tokio::process::Command::new("pkexec").arg(PROGRAMM).args(&w).stdin(std::process::Stdio::null()).output().await?;
        match a.status.code() { Some(0) => {} Some(126 | 127) => return Err("abgebrochen".into()), _ => return Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
    }
    if s.neustart() {
        let r = async { systembus().await?.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "Reboot", &(true,)).await?; Ok::<(), Fehler>(()) };
        // Kein Neustart (Passwortfrage geschlossen, ein Update läuft): Was vorgemerkt ist, darf kein späterer, gewöhnlicher Start ausführen
        if let Err(e) = r.await { if matches!(s, Standtat::Probe(_) | Standtat::AllesLoeschen) { starten("suissetux-staende-abbestellen.service").await? } return Err(e) }
    }
    Ok(())
}
