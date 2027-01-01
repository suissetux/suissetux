// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Speicherorte nach XDG und sichere Dateirechte.

use crate::i18n::tf;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub const APP: &str = "suicalendar";

pub(crate) fn xdg(env: &str, fallback: &str) -> PathBuf {
    std::env::var_os(env)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp")).join(fallback))
}

/// ~/.config/suicalendar
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(APP)
}

/// ~/.local/share/suicalendar
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(APP)
}

/// ~/.cache/suicalendar
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join(APP)
}

pub fn database() -> PathBuf {
    data_dir().join("kalender.db")
}

pub fn settings_file() -> PathBuf {
    config_dir().join("einstellungen.toml")
}

/// Standardordner für lokale Kalender (vdir, kompatibel mit khal/todoman).
pub fn local_calendars_dir() -> PathBuf {
    data_dir().join("lokal")
}

/// Legt einen Ordner an, der nur für den Benutzer zugänglich ist (0700).
pub fn ensure_private_dir(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).with_context(|| tf!(DirCreate, format!("{:?}", dir)))?;
    let meta = std::fs::metadata(dir)?;
    if meta.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Setzt Dateirechte auf 0600 (falls die Datei existiert).
pub fn restrict_file(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if path.exists() {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Schreibt eine neue Datei (0600). Gibt es sie schon, bleibt sie unberührt und der Fehler ist
/// `AlreadyExists` – für Exporte an Orte, die dem Nutzer gehören.
pub fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    let res = f.write_all(data).and_then(|_| f.sync_all());
    if res.is_err() {
        let _ = std::fs::remove_file(path); // selbst angelegt, unvollständig
    }
    res
}

/// Wie [`write_new`], weicht bei vorhandenen Dateien aus: `name.ics`, `name (2).ics`, …
pub fn write_unique(dir: &Path, stem: &str, ext: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    let mut n = 1;
    loop {
        let path = dir.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") });
        match write_new(&path, data) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            r => return r.map(|_| path),
        }
    }
}

/// Schreibt eine Datei atomar (temporär + umbenennen) mit Rechten 0600.
pub fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_ueberschreibt_nichts() {
        let d = tempfile::tempdir().unwrap();
        let a = write_unique(d.path(), "termin", "ics", b"eins").unwrap();
        let b = write_unique(d.path(), "termin", "ics", b"zwei").unwrap();
        assert_eq!((a.file_name().unwrap().to_str(), b.file_name().unwrap().to_str()), (Some("termin.ics"), Some("termin (2).ics")));
        assert_eq!(std::fs::read(&a).unwrap(), b"eins");
        // Auch ein Link ins Leere gilt als vorhanden
        let l = d.path().join("link.ics");
        std::os::unix::fs::symlink(d.path().join("fremd"), &l).unwrap();
        assert_eq!(write_new(&l, b"x").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert!(!d.path().join("fremd").exists());
    }
}
