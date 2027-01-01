// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Verbindung zum Desktop: Dateidialoge über das XDG-Portal, Zwischenablage, Dateien öffnen, nur ein Fenster
use crate::{app::Post, texte::t}; use iced::futures::StreamExt; use std::{collections::HashMap, io::Write, os::unix::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration}; use zbus::{Connection, zvariant::{OwnedValue, Value}};
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Filter { Pdf, Bilder, Beides, Einlesen }
const BILDARTEN: [(&str, &[&str]); 4] = [("JPEG", &["*.jpg", "*.jpeg"]), ("PNG", &["*.png"]), ("TIFF", &["*.tif", "*.tiff"]), ("BMP", &["*.bmp"])];
fn filter(f: Filter) -> Vec<(String, Vec<(u32, String)>)> {
    let e = |n: &str, m: &[&str]| (n.to_owned(), m.iter().flat_map(|m| [(0, m.to_string()), (0, m.to_uppercase())]).collect::<Vec<_>>()); let bilder = || BILDARTEN.iter().map(|(n, m)| e(n, m));
    match f { Filter::Pdf => vec![e("PDF", &["*.pdf"])], Filter::Bilder => bilder().collect(), Filter::Beides => std::iter::once(e("PDF", &["*.pdf"])).chain(bilder()).collect(), Filter::Einlesen => vec![e(t("Alle lesbaren Dateien"), &["*.pdf", "*.jpg", "*.jpeg", "*.png", "*.tif", "*.tiff", "*.bmp", "*.gif", "*.webp", "*.zip", "*.cbz"]), e("PDF", &["*.pdf"]), e(t("Bilder"), &["*.jpg", "*.jpeg", "*.png", "*.tif", "*.tiff", "*.bmp", "*.gif", "*.webp"]), e("ZIP", &["*.zip", "*.cbz"]), (t("Alle Dateien").into(), vec![(0, "*".into())])] }
}
fn bytes(p: &Path) -> Value<'static> { Value::from([p.as_os_str().as_bytes(), &[0]].concat()) }
async fn portal(art: &'static str, titel: &str, mehr: HashMap<&'static str, Value<'static>>) -> zbus::Result<Option<Vec<PathBuf>>> {
    const ZIEL: &str = "org.freedesktop.portal.Desktop"; const PFAD: &str = "/org/freedesktop/portal/desktop"; let c = Connection::session().await?; let marke = format!("suiscanner_{}_{}", std::process::id(), chrono::Utc::now().timestamp_micros()); let ich = c.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // Vor dem Aufruf zuhören, sonst kann die Antwort verloren gehen
    let anfrage = zbus::Proxy::new(&c, ZIEL, format!("{PFAD}/request/{ich}/{marke}"), "org.freedesktop.portal.Request").await?; let mut antwort = anfrage.receive_signal("Response").await?; let mut o = mehr; o.insert("handle_token", Value::from(marke)); c.call_method(Some(ZIEL), PFAD, Some("org.freedesktop.portal.FileChooser"), art, &("", titel, o)).await?;
    let Some(m) = antwort.next().await else { return Ok(None) }; let b = m.body(); let (code, w): (u32, HashMap<String, OwnedValue>) = b.deserialize()?; if code != 0 { return Ok(None) } Ok(w.get("uris").and_then(|u| u.try_clone().ok()).and_then(|u| Vec::<String>::try_from(u).ok()).map(|u| u.iter().filter_map(|u| pfad(u)).collect()))
}
fn warten<T>(f: impl Future<Output = zbus::Result<T>>) -> Result<T, String> { tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?.block_on(f).map_err(|e| e.to_string()) }
/// Blockiert, bis der Dialog zu ist: nur auf eigenen Fäden rufen. `None` = abgebrochen
pub fn oeffnen(titel: &str, mehrere: bool, f: Filter, ordner: &Path) -> Result<Option<Vec<PathBuf>>, String> { warten(portal("OpenFile", titel, HashMap::from([("multiple", Value::from(mehrere)), ("filters", Value::from(filter(f))), ("current_folder", bytes(ordner))]))) }
/// Das Portal fragt selbst, bevor etwas überschrieben wird
pub fn speichern(titel: &str, vorgabe: &Path, f: Filter) -> Result<Option<PathBuf>, String> { let v = filter(f); let e = vorgabe.extension().map(|e| format!("*.{}", e.to_string_lossy().to_lowercase())); let jetzt = e.and_then(|e| v.iter().find(|x| x.1.iter().any(|m| m.1 == e)).cloned()); let mut o = HashMap::from([("filters", Value::from(v)), ("current_name", Value::from(vorgabe.file_name().unwrap_or_default().to_string_lossy().into_owned()))]); if let Some(j) = jetzt { o.insert("current_filter", Value::from(j)); } if let Some(p) = vorgabe.parent().filter(|p| p.is_dir()) { o.insert("current_folder", bytes(p)); } Ok(warten(portal("SaveFile", titel, o))?.and_then(|v| v.into_iter().next())) }
/// `file:///a%20b` wird zu `/a b`
pub fn pfad(uri: &str) -> Option<PathBuf> { let b = uri.trim().strip_prefix("file://")?.as_bytes(); let mut aus = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' && let Some(z) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { aus.push(z); i += 3 } else { aus.push(b[i]); i += 1 } } Some(std::ffi::OsString::from_vec(aus).into()) }
/// Datei, Ordner oder Adresse mit dem dafür eingestellten Programm öffnen
pub fn zeigen(was: &std::ffi::OsStr) { let was = was.to_owned(); std::thread::spawn(move || if !was.to_str().is_some_and(|w| desktop("Oeffnen", w.to_owned())) { direkt(&was) }); }
/// Andere Programme startet der Desktop: Mit seinem Schutzprofil darf Sui-Scanner nichts starten, was ohne Profil liefe. Falsch: Hier läuft kein Desktop, der das kann
pub fn desktop<B: serde::Serialize + zbus::zvariant::DynamicType + Send + 'static>(ruf: &'static str, was: B) -> bool {
    std::thread::spawn(move || warten(async move { let c = Connection::session().await?; tokio::time::timeout(Duration::from_secs(10), c.call_method(Some("org.suissetux.Desktop"), "/Desktop", Some("org.suissetux.Desktop"), ruf, &was)).await.map_err(|_| zbus::Error::InvalidReply)??; Ok(()) }).is_ok()).join().unwrap_or(false)
}
fn direkt(was: &std::ffi::OsStr) { if let Ok(mut k) = Command::new("xdg-open").arg(was).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { let _ = k.wait(); } }

// ---- Zwischenablage (Bilder kann iced nicht) ----
pub enum Ablage { Bild(Vec<u8>), Dateien(Vec<PathBuf>), Nichts }
pub fn kopieren(png: &[u8]) -> bool { let Ok(mut k) = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false }; let gut = k.stdin.take().is_some_and(|mut s| s.write_all(png).is_ok()); let _ = k.wait(); gut }
pub fn einfuegen() -> Ablage {
    let lesen = |a: &[&str]| { let mut k = Command::new("wl-paste").args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let mut d = vec![]; let _ = std::io::Read::read_to_end(&mut std::io::Read::take(k.stdout.take()?, 512 << 20), &mut d); let _ = k.kill(); let _ = k.wait(); Some(d) }; let arten = lesen(&["--list-types"]).map(|d| String::from_utf8_lossy(&d).into_owned()).unwrap_or_default(); let hat = |n: &str| arten.lines().any(|l| l.trim() == n);
    if hat("text/uri-list") { let d: Vec<PathBuf> = lesen(&["--no-newline", "--type", "text/uri-list"]).map(|d| String::from_utf8_lossy(&d).lines().filter_map(pfad).filter(|p| crate::einlesen::lesbar(p)).collect()).unwrap_or_default(); if !d.is_empty() { return Ablage::Dateien(d) } } for n in ["image/png", "image/jpeg", "image/tiff", "image/bmp"] { if hat(n) && let Some(d) = lesen(&["--type", n]).filter(|d| !d.is_empty()) { return Ablage::Bild(d) } } Ablage::Nichts
}

// ---- Nur ein Fenster ----
const NAME: &str = "org.suissetux.Scanner"; const PFAD: &str = "/org/suissetux/Scanner"; struct Fenster(Post);
#[zbus::interface(name = "org.suissetux.Scanner1")] impl Fenster { async fn oeffnen(&self, dateien: Vec<String>) { let d: Vec<PathBuf> = dateien.into_iter().map(PathBuf::from).filter(|p| p.is_absolute()).collect(); self.0.senden(crate::app::einmal(move |a| { let h = a.haupt.map_or_else(iced::Task::none, iced::window::gain_focus); if d.is_empty() { h } else { iced::Task::batch([h, a.uebernehmen(d)]) } })); crate::vorne::vorne().await } }
/// Wahr: ein anderes Fenster hat die Dateien übernommen
pub fn weiterreichen(dateien: &[PathBuf]) -> bool { let d: Vec<String> = dateien.iter().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()).display().to_string()).collect(); warten(async move { let c = Connection::session().await?; tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(NAME), PFAD, Some("org.suissetux.Scanner1"), "Oeffnen", &(d,))).await.map_err(|_| zbus::Error::InvalidReply)??; Ok(()) }).is_ok() }
/// Verbindung lebt, solange das Programm läuft
pub fn anmelden(post: &Post) { let post = post.clone(); std::thread::spawn(move || { let _ = warten(async move { let c = Connection::session().await?; c.object_server().at(PFAD, Fenster(post)).await?; c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await?; std::future::pending::<zbus::Result<()>>().await }); }); }
#[cfg(test)] mod tests { use super::*; #[test] fn adressen() { assert_eq!(pfad("file:///home/a/Z%C3%BCrich%20See.jpg\r"), Some("/home/a/Zürich See.jpg".into())); assert_eq!(pfad("https://x"), None); assert!(filter(Filter::Beides)[1].1.contains(&(0, "*.JPG".into()))); } }
