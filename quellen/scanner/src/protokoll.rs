// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Protokoll wie NAPS2: Fehler immer, alles Weitere nur auf Wunsch („Fehlerprotokoll schreiben“). Nur für den Benutzer lesbar, je Art höchstens zwei Dateien zu 100 kB.
use crate::ablage; use std::{io::Write, os::unix::fs::OpenOptionsExt, path::Path, sync::{Mutex, atomic::{AtomicBool, Ordering}}};
static AN: AtomicBool = AtomicBool::new(false); static SCHLOSS: Mutex<()> = Mutex::new(()); const GRENZE: u64 = 100_000;
/// Damit auch der eigene SANE-Prozess mitschreibt
pub const UMGEBUNG: &str = "SUISCANNER_PROTOKOLL";
pub fn schalten(an: bool) { AN.store(an, Ordering::Relaxed) }
pub fn an() -> bool { AN.load(Ordering::Relaxed) }
/// Fehler: steht immer im Protokoll
pub fn fehler(s: &str) { zeile(&ablage::daten(), "fehler.txt", s); schritt(s) }
/// Einzelner Schritt: nur, wenn eingeschaltet. Passwörter gehören nie hierher.
pub fn schritt(s: &str) { if an() { zeile(&ablage::daten(), "ablauf.txt", s) } }
fn zeile(o: &Path, name: &str, s: &str) {
    let _s = SCHLOSS.lock(); if ablage::ordner(o).is_err() { return } let p = o.join(name); if std::fs::symlink_metadata(&p).is_ok_and(|m| m.len() > GRENZE) { let _ = std::fs::rename(&p, p.with_extension("alt.txt")); }
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(4000).collect(); let z = format!("{} {} {s}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"), std::process::id());
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&p) { let _ = f.write_all(z.as_bytes()); }
}
#[cfg(test)]
mod tests { use super::*; use std::os::unix::fs::PermissionsExt;
    #[test] fn begrenzt_und_privat() { let o = ablage::Zwischen::neu("protokoll").unwrap(); let lang = "x".repeat(3000); for _ in 0..80 { zeile(o.pfad(), "a.txt", &lang) } zeile(o.pfad(), "a.txt", "eins\nzwei"); let p = o.pfad().join("a.txt"); let m = std::fs::metadata(&p).unwrap(); assert_eq!(m.permissions().mode() & 0o777, 0o600); assert!(m.len() < 110_000); assert!(o.pfad().join("a.alt.txt").exists()); assert_eq!(std::fs::read_dir(o.pfad()).unwrap().count(), 2); assert!(std::fs::read_to_string(&p).unwrap().trim_end().ends_with("eins zwei")); }
}
