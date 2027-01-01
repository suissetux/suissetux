// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Freigabe des NVIDIA-Treibers unter Secure Boot. Gearbeitet wird in `/usr/lib/suissetux/nvidia`, hier nur gefragt und gezeigt.
use std::{collections::HashMap, path::Path, process::{Command, Stdio}};
const WERKZEUG: &str = "/usr/lib/suissetux/nvidia";
fn werte(t: &str) -> HashMap<&str, &str> { t.lines().filter_map(|z| z.split_once('=')).collect() }
/// Secure Boot ist an, der Treiber gebaut, aber noch nicht freigegeben
fn fehlt(t: &str) -> bool { let w = werte(t); w.get("secureboot") == Some(&"1") && w.get("geladen") != Some(&"1") && w.get("schluessel").is_some_and(|s| *s != "gut") && w.get("modul").and_then(|m| m.parse::<u32>().ok()).is_some_and(|n| n > 0) }
pub fn offen() -> bool { Path::new(WERKZEUG).exists() && Command::new(WERKZEUG).arg("stand").stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| fehlt(&String::from_utf8_lossy(&o.stdout))) }
/// Meldet den Schlüssel an (mit Passwortabfrage) und gibt den Einmal-Code zurück; `None`: nichts mehr zu tun
pub async fn freigeben() -> Result<Option<String>, String> {
    let o = tokio::process::Command::new("/usr/bin/pkexec").args([WERKZEUG, "freigeben"]).stdin(Stdio::null()).output().await.map_err(|e| e.to_string())?;
    if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) } let c = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if c.is_empty() { Ok(None) } else if c.len() == 8 && c.bytes().all(|b| b.is_ascii_digit()) { Ok(Some(c)) } else { Err(c) }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn nur_wenn_noetig() {
        assert!(fehlt("secureboot=1\nmodul=2\nkernel=2\nschluessel=wartet\ngeladen=0\n")); assert!(fehlt("secureboot=1\nmodul=1\nkernel=2\nschluessel=fehlt\ngeladen=0\n"));
        for t in ["secureboot=0\nmodul=2\nkernel=2\nschluessel=fehlt\ngeladen=1\n", "secureboot=1\nmodul=2\nkernel=2\nschluessel=gut\ngeladen=1\n", "secureboot=1\nmodul=0\nkernel=2\nschluessel=fehlt\ngeladen=0\n", ""] { assert!(!fehlt(t), "{t}") }
    }
}
