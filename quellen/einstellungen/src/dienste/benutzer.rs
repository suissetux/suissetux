// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite Benutzer: Lesen geht ohne Rechte, Ändern über die zwei kleinen Programme aus `crate::benutzer`
use super::*;
use crate::{benutzer::{self as konten, Auftrag, Ergebnis, Nein}, gesicht::{self, Gesicht}};
use std::{path::{Path, PathBuf}, process::Stdio};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn heim(n: &str) -> PathBuf { kern::heim_ordner().join(n) }
/// Eigenes Bild, so wie es auch Startmenü und Sperrbildschirm lesen
pub fn eigenes() -> Option<String> { [".face.icon", ".face"].iter().find_map(|n| gesicht::schluessel(&heim(n))) }
/// Kameras fragen wir nur neu, wenn sich am Anschluss etwas geändert hat
async fn kameras() -> Vec<(String, String)> {
    type Merker = Option<(Vec<std::ffi::OsString>, Vec<(String, String)>)>; static GEMERKT: std::sync::Mutex<Merker> = std::sync::Mutex::new(None);
    let mut da: Vec<_> = std::fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten().map(|e| e.file_name()).collect(); da.sort(); if da.is_empty() { return vec![] }
    if let Some((alt, v)) = &*GEMERKT.lock().unwrap_or_else(|e| e.into_inner()) && *alt == da { return v.clone() }
    let v = tokio::task::spawn_blocking(crate::kamera::geraete).await.unwrap_or_default(); *GEMERKT.lock().unwrap_or_else(|e| e.into_inner()) = Some((da, v.clone())); v
}
/// Wer ein eigenes Laufwerkspasswort hat. Fehlt das Programm oder die Erlaubnis, niemand
async fn laufwerksplaetze() -> Vec<String> { laufen(&["pkexec", konten::EIGEN, "laufwerk"]).await.ok().and_then(|t| serde_json::from_str(t.trim()).ok()).unwrap_or_default() }
pub async fn lesen() -> Benutzerseite {
    let ich = rustix::process::getuid().as_raw(); let verschluesselt = sicherheit::verschluesselt().await; let plaetze = if verschluesselt == Some(true) { laufwerksplaetze().await } else { vec![] };
    let leute = konten::konten().into_iter().map(|k| { let ich = k.uid == ich; Person { bild: if ich { eigenes() } else { gesicht::schluessel(&Path::new(konten::BILDER).join(&k.konto)) }, laufwerk: plaetze.contains(&k.konto), ich, konto: k.konto, name: k.name, verwalter: k.verwalter } }).collect();
    Benutzerseite { leute, auto: konten::autologin(), finger: !sicherheit::mit_finger().is_empty(), verschluesselt, kameras: kameras().await }
}
/// Auftrag und Bildpunkte gehen über die Eingabe, nie über die Befehlszeile
async fn rufen(a: &[&str], ein: &[u8]) -> Result<String, Fehler> {
    let mut k = tokio::process::Command::new("pkexec").args(a).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?; let (mut e, mut o, mut f) = (k.stdin.take().ok_or("Eingabe")?, k.stdout.take().ok_or("Ausgabe")?, k.stderr.take().ok_or("Meldung")?); let (mut aus, mut meldung) = (String::new(), String::new());
    // Bricht jemand die Passwortfrage ab, liest niemand mehr: kein Fehler für sich
    let schicken = async { let _ = e.write_all(ein).await; drop(e) }; let _ = tokio::join!(schicken, o.read_to_string(&mut aus), f.read_to_string(&mut meldung));
    match k.wait().await?.code() { Some(0) => Ok(aus), Some(126 | 127) => Err("abgebrochen".into()), Some(c) => { eprintln!("{}", meldung.trim()); Err(Nein::aus(c).map_or_else(|| meldung.trim().to_string().into(), |n| Hinweis(n.text()).into())) } None => Err("abgestürzt".into()) }
}
pub async fn tun(a: &Auftrag, bild: Option<&Gesicht>) -> Result<Ergebnis, Fehler> {
    let mut z = zeroize::Zeroizing::new(serde_json::to_vec(a)?); z.push(b'\n'); if let Some(b) = bild { z.extend_from_slice(&b.0) } let w = a.worte(); let v: Vec<&str> = std::iter::once(konten::PROGRAMM).chain(w.iter().map(String::as_str)).collect(); Ok(serde_json::from_str(rufen(&v, &z).await?.trim()).unwrap_or_default())
}
/// Im eigenen Ordner ohne Rechte, für den Anmeldebildschirm über das kleine Programm. `None`: wieder der Buchstabe
pub async fn eigenes_bild(b: Option<&Gesicht>) -> Result<(), Fehler> {
    let (icon, face) = (heim(".face.icon"), heim(".face")); let weg = |p: &Path| match std::fs::remove_file(p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) };
    match b {
        Some(b) => { let png = konten::png(&b.0).ok_or("Bild")?; let neu = heim(".face.icon.neu"); weg(&neu)?; std::fs::write(&neu, png)?; std::fs::rename(&neu, &icon)?; weg(&face)?; std::os::unix::fs::symlink(".face.icon", &face)?; rufen(&[konten::EIGEN, "bild"], &b.0).await?; }
        None => { weg(&icon)?; weg(&face)?; rufen(&[konten::EIGEN, "bild-weg"], &[]).await?; }
    } Ok(())
}
/// Eigene Bilddatei auswählen; `None` = abgebrochen
pub async fn datei() -> Result<Option<gesicht::Quelle>, Fehler> {
    let Some(p) = portal::datei("Bild auswählen", "Bilder", &["*.png", "*.jpg", "*.jpeg", "*.webp", "*.PNG", "*.JPG", "*.JPEG"], "PICTURES").await? else { return Ok(None) };
    let q = tokio::task::spawn_blocking(move || gesicht::oeffnen(Path::new(&p)).and_then(|b| gesicht::Quelle::neu(std::sync::Arc::new(b)))).await?; q.map(Some).ok_or_else(|| Hinweis("Dieses Bild lässt sich nicht öffnen").into())
}
