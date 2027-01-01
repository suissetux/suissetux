// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Apps starten: als eigene systemd-Einheit, damit sie einen Neustart des Desktops überleben
use super::*;
use std::path::{Path, PathBuf};
use zbus::zvariant::Value;
const SD: &str = "org.freedesktop.systemd1";

/// Name für systemd: nur erlaubte Zeichen
pub fn einheit(id: &str, zahl: u64) -> String { let n: String = id.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'.' || b == b'_' { (b as char).to_string() } else { format!("\\x{b:02x}") }).collect(); format!("app-suissetux-{n}@{zahl:x}.service") }
fn im_pfad(p: &str) -> Option<String> { if p.starts_with('/') { return std::path::Path::new(p).exists().then(|| p.into()) } std::env::split_paths(&std::env::var_os("PATH")?).map(|o| o.join(p)).find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()) }
pub async fn starten(c: Option<&Connection>, id: &str, befehl: &[String], ordner: &str, marke: Option<&str>) -> Result<(), Fehler> {
    let prog = im_pfad(befehl.first().ok_or("leerer Befehl")?).ok_or("Programm fehlt")?; let heim = kern::heim_ordner().to_string_lossy().into_owned(); let ordner = if std::path::Path::new(ordner).is_dir() { ordner } else { &heim };
    if let Some(c) = c {
        let zahl = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos() as u64; let umgebung: Vec<String> = marke.map(|m| vec![format!("XDG_ACTIVATION_TOKEN={m}"), format!("DESKTOP_STARTUP_ID={m}")]).unwrap_or_default();
        // „no-env-expand“: Sonst ersetzt systemd ein „${NAME}“ in einem Dateinamen
        let e: Vec<(&str, Value)> = vec![("Description", id.into()), ("Type", "exec".into()), ("ExitType", "cgroup".into()), ("CollectMode", "inactive-or-failed".into()), ("Slice", "app.slice".into()), ("WorkingDirectory", ordner.into()), ("Environment", umgebung.into()), ("ExecStartEx", Value::from(vec![(prog.as_str(), befehl.to_vec(), vec!["no-env-expand"])]))];
        match c.call_method(Some(SD), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StartTransientUnit", &(einheit(id, zahl), "fail", e, Vec::<(String, Vec<(String, Value)>)>::new())).await { Ok(_) => return Ok(()), Err(f) => eprintln!("systemd startet {id} nicht, starte direkt: {f}") }
    }
    let mut p = tokio::process::Command::new(prog); p.args(&befehl[1..]).current_dir(ordner).stdin(std::process::Stdio::null()).process_group(0); if let Some(m) = marke { p.env("XDG_ACTIVATION_TOKEN", m).env("DESKTOP_STARTUP_ID", m); }
    let mut k = p.spawn()?; tokio::spawn(async move { let _ = k.wait().await; }); Ok(())
}
/// Meldet neue, geänderte und entfernte Programme samt ihren Symbolen: Pakete legen das Bild oft erst nach dem Eintrag im Menü ab.
/// Fehlt ein Ordner noch (neuer Benutzer, erste Flatpak-App), wird der nächste darüber beobachtet, bis es ihn gibt.
pub fn apps_beobachten(ev: Ev) {
    use notify::{RecursiveMode, Watcher}; let ziele: Vec<PathBuf> = kern::daten_ordner_alle().iter().flat_map(|o| ["applications", "icons/hicolor", "pixmaps"].map(|n| o.join(n))).collect();
    let _ = ev.send(Ereignis::AppsNeu); let (tx, rx) = std::sync::mpsc::channel(); let z = ziele.clone(); let Ok(mut w) = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access() && e.paths.iter().any(|p| betrifft(&z, p))) { let _ = tx.send(()); }) else { return };
    let mut dabei: Vec<PathBuf> = vec![];
    loop {
        dabei.retain(|d| d.exists());
        for z in &ziele { let o = vorhanden(z); if dabei.contains(&o) { continue } let art = if o == *z && z.ends_with("icons/hicolor") { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive }; if w.watch(&o, art).is_ok() { dabei.push(o) } }
        if rx.recv().is_err() { return } while rx.recv_timeout(Duration::from_millis(1500)).is_ok() {} if ev.send(Ereignis::AppsNeu).is_err() { return }
    }
}
/// Der Ordner selbst oder der nächste darüber, den es gibt
fn vorhanden(p: &Path) -> PathBuf { p.ancestors().find(|o| o.is_dir()).unwrap_or(Path::new("/")).to_path_buf() }
/// Liegt etwas in einem der Ordner oder ist es ein Teil des Wegs dorthin? Anderes im Ordner darüber (zuletzt benutzte Dateien …) zählt nicht
fn betrifft(ziele: &[PathBuf], p: &Path) -> bool { ziele.iter().any(|z| p.starts_with(z) || z.starts_with(p)) }
/// Meldet, wenn eine andere App (Einstellungen, Dolphin) `desktop.toml` geändert hat. Der Ordner wird beobachtet, weil die Datei beim sicheren Schreiben ersetzt wird.
pub fn einstellungen_beobachten(ev: Ev) {
    use notify::{RecursiveMode, Watcher}; let d = kern::einstellungen::Einstellungen::datei(); let Some(o) = d.parent().map(|o| o.to_path_buf()) else { return }; let _ = std::fs::create_dir_all(&o);
    let (tx, rx) = std::sync::mpsc::channel(); let name = d.file_name().map(|n| n.to_os_string()); let Ok(mut w) = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access() && e.paths.iter().any(|p| p.file_name() == name.as_deref())) { let _ = tx.send(()); }) else { return }; if w.watch(&o, RecursiveMode::NonRecursive).is_err() { return }
    while rx.recv().is_ok() { while rx.recv_timeout(Duration::from_millis(80)).is_ok() {} if ev.send(Ereignis::EinstNeu).is_err() { return } }
}
#[cfg(test)]
mod tests {
    #[test] fn ordner_der_apps() {
        use super::{Path, PathBuf}; let o = std::env::temp_dir().join(format!("sx-apps-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("share")).unwrap(); let z: Vec<PathBuf> = ["applications", "icons/hicolor"].iter().map(|n| o.join("share").join(n)).collect();
        assert_eq!(super::vorhanden(&z[1]), o.join("share")); std::fs::create_dir_all(&z[1]).unwrap(); assert_eq!(super::vorhanden(&z[1]), z[1]); std::fs::remove_dir_all(&o).unwrap();
        for (p, w) in [("share/icons", true), ("share/icons/hicolor/48x48/apps/x.png", true), ("share/applications/x.desktop", true), ("share/recently-used.xbel", false), ("share/icons/andere/x.png", false)] { assert_eq!(super::betrifft(&z, &o.join(p)), w, "{p}") } assert_eq!(super::vorhanden(Path::new("gibt/es/nicht")), Path::new("/"));
    }
    #[test] fn name() { assert_eq!(super::einheit("org.kde.dolphin", 255), "app-suissetux-org.kde.dolphin@ff.service"); assert_eq!(super::einheit("a-b c", 1), "app-suissetux-a\\x2db\\x20c@1.service"); } }
