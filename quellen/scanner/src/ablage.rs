// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Orte auf der Platte. Alles gehört nur dem Benutzer: Ordner 0700, Dateien 0600.
use std::{io::Write, os::unix::fs::{DirBuilderExt, OpenOptionsExt}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}, time::Duration};

/// Einstellungen und Profile
pub fn konfig() -> PathBuf { kern::konfig_ordner().join("suissetux/scanner") }
/// Angefangene Sitzungen zum Wiederherstellen
pub fn daten() -> PathBuf { kern::daten_ordner().join("suissetux/scanner") }
/// Zwischenstände, die beim Beenden verschwinden
pub fn zwischen() -> PathBuf { kern::zwischen_ordner().join("suissetux/scanner") }

pub fn ordner(p: &Path) -> Result<(), String> { std::fs::DirBuilder::new().recursive(true).mode(0o700).create(p).map_err(|e| e.to_string()) }
/// Neue Datei 0600 anlegen; eine vorhandene wird ersetzt, nie überschrieben (kein Folgen fremder Verknüpfungen)
pub fn schreiben(p: &Path, d: &[u8]) -> Result<(), String> { schreiben_mit(p, d, 0o600) }
/// Dokument des Benutzers: übliche Rechte, sonst gleich
pub fn dokument(p: &Path, d: &[u8]) -> std::io::Result<()> { ersetzen(p, d, 0o666) }
fn schreiben_mit(p: &Path, d: &[u8], rechte: u32) -> Result<(), String> { ersetzen(p, d, rechte).map_err(|e| e.to_string()) }
static NR: AtomicU64 = AtomicU64::new(0);
pub fn einmalig() -> String { let z = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()); format!("{:x}-{z:x}-{:x}", std::process::id(), NR.fetch_add(1, Ordering::Relaxed)) }
fn ersetzen(p: &Path, d: &[u8], rechte: u32) -> std::io::Result<()> {
    // Verknüpfungen folgen, damit eine verlinkte Datei verlinkt bleibt
    let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()); let neu = p.with_file_name(format!(".sui-{}", einmalig()));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(rechte).open(&neu)?; let r = f.write_all(d).and_then(|_| f.sync_all()).and_then(|_| { if let Ok(m) = std::fs::metadata(&p) { let _ = std::fs::set_permissions(&neu, m.permissions()); } std::fs::rename(&neu, &p) });
    if r.is_err() { let _ = std::fs::remove_file(&neu); } r
}

/// Ordner, der mit dem Wert verschwindet
#[derive(Debug)] pub struct Zwischen(PathBuf);
impl Zwischen { pub fn neu(art: &str) -> Result<Self, String> { let p = zwischen().join(format!("{art}-{}", einmalig())); ordner(&p)?; Ok(Self(p)) } pub fn pfad(&self) -> &Path { &self.0 } }
impl Drop for Zwischen { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
/// Reste früherer Läufe wegräumen: nur eigene Ordner, deren Prozess nicht mehr lebt. Anhänge und auswärts Bearbeitetes kann ein anderes Programm noch offen haben, sie bleiben eine Woche
pub fn aufraeumen() { reste(&zwischen()) }
fn reste(o: &Path) {
    use rustix::{io::Errno, process::{test_kill_process, Pid}}; for e in std::fs::read_dir(o).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned(); let mut t = n.split('-'); let (Some(art), Some(p)) = (t.next(), t.next().and_then(|p| i32::from_str_radix(p, 16).ok()).and_then(Pid::from_raw)) else { continue };
        let alt = || e.metadata().and_then(|m| m.modified()).is_ok_and(|z| z.elapsed().is_ok_and(|z| z > Duration::from_secs(7 * 86400))); if test_kill_process(p) == Err(Errno::SRCH) && (!matches!(art, "mail" | "bearbeiten") || alt()) { let _ = std::fs::remove_dir_all(e.path()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*; use std::os::unix::fs::PermissionsExt;
    #[test] fn reste_wegraeumen() {
        let z = Zwischen::neu("test").unwrap(); let (tot, ich) = ("7ffffffe", format!("{:x}", std::process::id())); let neu = |n: &str, tage: u64| { let p = z.pfad().join(n); ordner(&p).unwrap(); std::fs::write(p.join("a"), "1").unwrap(); std::fs::File::open(&p).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(tage * 86400)).unwrap(); };
        for (n, tage) in [(format!("ocr-{tot}-1-0"), 0), (format!("mail-{tot}-1-0"), 8), (format!("bearbeiten-{tot}-1-0"), 8)] { neu(&n, tage) } let bleibt = ["fremd".into(), format!("bearbeiten-{tot}-2-0"), format!("mail-{ich}-1-0"), format!("mail-{tot}-2-0"), format!("ocr-{ich}-1-0")]; for (n, tage) in bleibt.iter().zip([9, 6, 9, 6, 9]) { neu(n, tage) }
        reste(z.pfad()); let mut v: Vec<_> = std::fs::read_dir(z.pfad()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); let mut soll = bleibt.to_vec(); soll.sort(); assert_eq!(v, soll);
    }
    #[test] fn nur_fuer_mich() {
        let o = std::env::temp_dir().join(format!("sui-ablage-{}", einmalig())); ordner(&o).unwrap(); assert_eq!(std::fs::metadata(&o).unwrap().permissions().mode() & 0o777, 0o700);
        let p = o.join("a"); schreiben(&p, b"1").unwrap(); schreiben(&p, b"22").unwrap(); assert_eq!(std::fs::read(&p).unwrap(), b"22"); assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600); assert_eq!(std::fs::read_dir(&o).unwrap().count(), 1); std::fs::remove_dir_all(&o).unwrap();
    }
}
