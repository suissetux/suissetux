// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Logik des SuisseTux-Desktops ohne Oberfläche. Alles hier ist ohne Bildschirm prüfbar.
/// Was sich gefahrlos deinstallieren lässt, gemeinsam mit Sui-Software
pub use entfernbar;
/// Farben der Designs, gemeinsam mit allen eigenen Programmen
pub use {designs, symbole};
pub mod ablage;
pub mod apps;
pub mod btart;
pub mod ddc;
pub mod klaenge; pub mod klang;
pub mod arten;
pub mod einstellungen;
pub mod energie;
pub mod format;
pub mod funk;
pub mod hintergrund;
pub mod ini;
pub mod kalender;
pub mod kategorie;
pub mod laufwerk;
pub mod orte;
pub mod papierkorb;
pub mod rechnen;
pub mod schreibtisch;
pub mod sprache;
pub mod suche;
pub mod vpn;
pub mod wetter;
pub mod zuletzt;
pub use sprache::{t, tf};

use std::path::PathBuf;
fn heim() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()) }
fn xdg(name: &str, ersatz: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| heim().join(ersatz))
}
/// `~/.config`
pub fn konfig_ordner() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config") }
/// `~/.local/share`
pub fn daten_ordner() -> PathBuf { xdg("XDG_DATA_HOME", ".local/share") }
/// `~/.cache`
pub fn zwischen_ordner() -> PathBuf { xdg("XDG_CACHE_HOME", ".cache") }
pub fn heim_ordner() -> PathBuf { heim() }
/// Alle Datenordner, eigener zuerst
pub fn daten_ordner_alle() -> Vec<PathBuf> {
    let mut v = vec![daten_ordner()];
    let d = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for p in d.split(':').map(PathBuf::from).chain([daten_ordner().join("flatpak/exports/share"), "/var/lib/flatpak/exports/share".into()]) {
        if p.is_absolute() && !v.contains(&p) { v.push(p) }
    }
    v
}
/// Umbenennen, ohne je etwas zu überschreiben: Ist der neue Name inzwischen besetzt, kommt `AlreadyExists`
pub fn umbenennen(von: &std::path::Path, nach: &std::path::Path) -> std::io::Result<()> {
    use rustix::{fs::{CWD, RenameFlags, renameat_with}, io::Errno};
    match renameat_with(CWD, von, CWD, nach, RenameFlags::NOREPLACE) {
        // Manche Dateisysteme kennen den Schutz nicht
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => if std::fs::symlink_metadata(nach).is_err() { std::fs::rename(von, nach) } else { Err(std::io::ErrorKind::AlreadyExists.into()) },
        r => Ok(r?),
    }
}
/// Fehlt die Datei, ist sie leer. Jede andere Störung bleibt ein Fehler: Wer sie für leer hielte und neu schriebe, löschte alles darin.
pub fn lesen_oder_leer(d: &std::path::Path) -> std::io::Result<String> { match std::fs::read_to_string(d) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()), r => r } }
/// Schreibt eine Datei so, dass bei einem Absturz nie eine halbe liegen bleibt. Ihre Rechte bleiben, wie sie waren
pub fn sicher_schreiben(ziel: &std::path::Path, inhalt: &str) -> std::io::Result<()> {
    use std::io::Write;
    // Verknüpfungen folgen, damit eine verlinkte Einstellungsdatei verlinkt bleibt
    let ziel = std::fs::canonicalize(ziel).unwrap_or_else(|_| ziel.to_path_buf());
    if let Some(o) = ziel.parent() { std::fs::create_dir_all(o)? }
    // Mit Zähler: Auch zwei Fäden desselben Programms schreiben nie in dieselbe Zwischendatei
    static NR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    // Der ganze Name bleibt vorn stehen („user-places.xbel.neu…“): So passt auch die Zwischendatei zu dem, was das Schutzprofil für die Datei erlaubt
    let mut neu = ziel.as_os_str().to_os_string(); neu.push(format!(".neu{}-{}", std::process::id(), NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed))); let neu = std::path::PathBuf::from(neu);
    let mut f = std::fs::File::create(&neu)?; let rechte = std::fs::metadata(&ziel).ok().map(|m| m.permissions());
    (|| { if let Some(r) = rechte { f.set_permissions(r)? } f.write_all(inhalt.as_bytes())?; f.sync_all()?; std::fs::rename(&neu, &ziel) })().inspect_err(|_| { let _ = std::fs::remove_file(&neu); })
}
