// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Firewall: die zwei kleinen Programme mit Rechten aufrufen (siehe `crate::firewall`)
use super::*;
use crate::firewall::{AENDERN, Auftrag, STAND};
async fn pkexec(a: &[&str]) -> Result<String, Fehler> {
    let a = tokio::process::Command::new("pkexec").args(a).stdin(std::process::Stdio::null()).output().await?;
    match a.status.code() { Some(0) => Ok(String::from_utf8_lossy(&a.stdout).into_owned()), Some(126 | 127) => Err("abgebrochen".into()), _ => Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
}
/// Ohne Passwort: Das Programm kann nur lesen
pub async fn lesen() -> Result<Firewall, Fehler> { Ok(serde_json::from_str(&tokio::time::timeout(Duration::from_secs(20), pkexec(&[STAND])).await??)?) }
pub async fn aendern(a: &Auftrag) -> Result<(), Fehler> { let w = a.worte(); let v: Vec<&str> = std::iter::once(AENDERN).chain(w.iter().map(String::as_str)).collect(); pkexec(&v).await.map(|_| ()) }
