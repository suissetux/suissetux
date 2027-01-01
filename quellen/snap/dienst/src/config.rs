// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen wie unter Windows 11 › System › Multitasking › Fenster andocken.
//! Gespeichert als JSON in $XDG_CONFIG_HOME/suissetux/snap.json (nur für den Benutzer lesbar).

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// „Fenster andocken“ (Hauptschalter)
    pub enabled: bool,
    /// „Wenn ich ein Fenster andocke, zeige, was ich daneben andocken kann“ (Andockhilfe)
    pub assist: bool,
    /// „Andocklayouts anzeigen, wenn ich den Mauszeiger über die Schaltfläche zum Maximieren … bewege“
    pub flyout: bool,
    /// „Andocklayouts anzeigen, wenn ich ein Fenster an den oberen Rand meines Bildschirms ziehe“
    pub bar: bool,
    /// „Meine angedockten Fenster anzeigen, wenn ich … auf die Taskleisten-Apps fahre und Alt + TAB drücke“
    pub groups: bool,
    /// „Wenn ich ein Fenster ziehe, kann ich es andocken, ohne dass ich es bis zum Bildschirmrand ziehen muss“
    pub near_edge: bool,
}

impl Default for Options {
    fn default() -> Self {
        //: alles eingeschaltet
        Options { enabled: true, assist: true, flyout: true, bar: true, groups: true, near_edge: true }
    }
}

pub const KEYS: [&str; 6] = ["enabled", "assist", "flyout", "bar", "groups", "nearEdge"];

impl Options {
    pub fn set(&mut self, key: &str, value: bool) -> bool {
        match key {
            "enabled" => self.enabled = value,
            "assist" => self.assist = value,
            "flyout" => self.flyout = value,
            "bar" => self.bar = value,
            "groups" => self.groups = value,
            "nearEdge" => self.near_edge = value,
            _ => return false,
        }
        true
    }
}

pub fn path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(v) if PathBuf::from(&v).is_absolute() => PathBuf::from(v),
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    Some(base.join("suissetux").join("snap.json"))
}

pub fn load() -> Options {
    let Some(p) = path() else { return Options::default() };
    match fs::read(&p) {
        // kaputte oder fremde Datei: Standardwerte, nichts abbrechen
        Ok(bytes) if bytes.len() < 64 * 1024 => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => Options::default(),
    }
}

/// Atomar speichern: temporäre Datei (0600) schreiben, dann umbenennen.
pub fn save(opts: &Options) -> std::io::Result<()> {
    let p = path().ok_or_else(|| std::io::Error::other("kein Home-Verzeichnis"))?;
    let dir = p.parent().ok_or_else(|| std::io::Error::other("ungültiger Pfad"))?;
    fs::create_dir_all(dir)?;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    let tmp = dir.join(format!(".snap.json.{}", std::process::id()));
    {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(serde_json::to_string_pretty(opts)?.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &p).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_key_is_rejected() {
        let mut o = Options::default();
        assert!(!o.set("../etc", false));
        assert!(o.set("nearEdge", false));
        assert!(!o.near_edge);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let o: Options = serde_json::from_str(r#"{"bar": false}"#).unwrap();
        assert!(!o.bar && o.enabled && o.assist);
    }
}
