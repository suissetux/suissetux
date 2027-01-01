// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Programme in eine andere Kategorie legen, umbenennen oder ausblenden: nur für den eigenen Benutzer.
//! Wie beim KDE-Menü-Editor liegt danach eine eigene Fassung der .desktop-Datei in `~/.local/share/applications`.
//! Der alte Zustand steht als Vermerk darin, darum lässt sich alles zurücknehmen.
use crate::apps::Gruppe;
use std::{io, path::{Path, PathBuf}};

pub const ALT: &str = "X-Start-Elf-Original-Categories";
const NEU: &str = "X-Start-Elf-Created";
pub const BEARBEITET: &str = "X-SuisseTux-Edited";
const KOPF: &str = "[Desktop Entry]";

fn fehler(s: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidInput, s) }
/// Kennung ohne `.desktop`: kein Pfad, keine Sonderzeichen
pub fn gueltig(id: &str) -> bool { !id.is_empty() && id.len() <= 200 && id.as_bytes()[0].is_ascii_alphanumeric() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+@-".contains(&b)) }
fn in_kopf(text: &str) -> impl Iterator<Item = (usize, &str, bool)> { let mut drin = false; text.lines().enumerate().map(move |(i, z)| { let s = z.trim(); if s.starts_with('[') { drin = s == KOPF; return (i, s, false) } (i, s, drin) }) }
fn wert(text: &str, k: &str) -> Option<String> { in_kopf(text).filter(|z| z.2).find_map(|(_, z, _)| { let (a, w) = z.split_once('=')?; (a.trim_end() == k).then(|| w.trim_start().to_string()) }) }
fn weg(text: &str, passt: impl Fn(&str) -> bool) -> String { let aus: Vec<bool> = in_kopf(text).map(|(_, z, drin)| drin && z.split_once('=').is_some_and(|(k, _)| passt(k.trim_end()))).collect(); text.lines().zip(aus).filter(|x| !x.1).map(|x| format!("{}\n", x.0)).collect() }
/// Setzt einen Wert gleich unter `[Desktop Entry]`; andere Gruppen bleiben unberührt
fn setzen(text: &str, k: &str, w: &str) -> String {
    let t = weg(text, |x| x == k); let mut aus = String::new(); let mut fertig = false;
    for z in t.lines() { aus.push_str(z); aus.push('\n'); if !fertig && z.trim() == KOPF { aus.push_str(&format!("{k}={}\n", w.replace(['\n', '\r'], " "))); fertig = true } } aus
}
fn eigene(id: &str) -> PathBuf { crate::daten_ordner().join("applications").join(format!("{id}.desktop")) }
/// Liest die gültige Fassung und merkt sich den alten Zustand, falls noch keiner vermerkt ist
fn beginnen(quelle: &Path, ziel: &Path) -> io::Result<String> {
    let mut t = String::from_utf8_lossy(&std::fs::read(quelle)?).into_owned(); if !t.lines().any(|z| z.trim() == KOPF) || wert(&t, "Type").is_some_and(|a| a != "Application") { return Err(fehler("kein Programm")) }
    if wert(&t, NEU).is_none() && wert(&t, ALT).is_none() && wert(&t, BEARBEITET).is_none() && std::fs::canonicalize(quelle).ok() != std::fs::canonicalize(ziel).ok() { t = setzen(&t, NEU, "true") } Ok(t)
}
pub fn verschieben(id: &str, quelle: &Path, nach: Gruppe) -> io::Result<()> { verschieben_in(id, quelle, &eigene(id), nach) }
fn verschieben_in(id: &str, quelle: &Path, ziel: &Path, nach: Gruppe) -> io::Result<()> {
    if !gueltig(id) { return Err(fehler("ungültige Kennung")) } let mut t = beginnen(quelle, ziel)?; let alt = wert(&t, "Categories").unwrap_or_default(); let haupt = nach.hauptkategorie();
    let neu: String = std::iter::once(haupt).chain(alt.split(';').filter(|k| !k.is_empty() && *k != haupt && !Gruppe::ALLE.iter().any(|g| g.hauptkategorie() == *k))).map(|k| format!("{k};")).collect();
    if wert(&t, ALT).is_none() { t = setzen(&t, ALT, if alt.is_empty() { ";" } else { &alt }) }
    crate::sicher_schreiben(ziel, &setzen(&t, "Categories", &neu))
}
pub fn zuruecksetzen(id: &str) -> io::Result<()> { zuruecksetzen_in(id, &eigene(id)) }
fn zuruecksetzen_in(id: &str, ziel: &Path) -> io::Result<()> {
    if !gueltig(id) { return Err(fehler("ungültige Kennung")) } let t = String::from_utf8_lossy(&std::fs::read(ziel)?).into_owned(); let alt = wert(&t, ALT).ok_or_else(|| fehler("nicht verschoben"))?;
    // Wurde die Datei nur fürs Verschieben angelegt, gilt danach wieder die des Systems
    if wert(&t, NEU).is_some() && wert(&t, BEARBEITET).is_none() { return std::fs::remove_file(ziel) }
    let t = weg(&t, |k| k == ALT); crate::sicher_schreiben(ziel, &if alt.trim_matches(';').is_empty() { weg(&t, |k| k == "Categories") } else { setzen(&t, "Categories", &alt) })
}
/// Name, Befehl und Sichtbarkeit ändern. Beim ersten Mal wird das Original daneben aufgehoben.
#[derive(Clone, Debug, PartialEq)]
pub struct Aenderung { pub name: String, pub exec: String, pub versteckt: bool,
    /// Neues Symbol (Name oder Bilddatei); `None` lässt das bisherige
    pub symbol: Option<String> }
pub fn bearbeiten(id: &str, quelle: &Path, a: &Aenderung) -> io::Result<()> { bearbeiten_in(id, quelle, &eigene(id), a) }
fn sicherung(ziel: &Path) -> PathBuf { ziel.with_extension("desktop.original") }
fn bearbeiten_in(id: &str, quelle: &Path, ziel: &Path, a: &Aenderung) -> io::Result<()> {
    if !gueltig(id) || a.name.trim().is_empty() || a.exec.trim().is_empty() { return Err(fehler("ungültige Angaben")) } let mut t = beginnen(quelle, ziel)?;
    if wert(&t, BEARBEITET).is_none() { if wert(&t, NEU).is_none() { std::fs::copy(ziel, sicherung(ziel))?; } t = setzen(&t, BEARBEITET, "true") }
    if wert(&t, "Exec").as_deref() != Some(a.exec.trim()) { t = weg(&t, |k| k == "TryExec"); t = setzen(&t, "Exec", a.exec.trim()) }
    t = weg(&t, |k| k == "Name" || k.starts_with("Name[") || k == "NoDisplay"); t = setzen(&t, "Name", &a.name.trim().replace('\\', "\\\\")); if a.versteckt { t = setzen(&t, "NoDisplay", "true") } if let Some(s) = a.symbol.as_deref().map(str::trim).filter(|s| !s.is_empty()) { t = setzen(&t, "Icon", &s.replace('\\', "\\\\")) }
    crate::sicher_schreiben(ziel, &t)
}
/// Nimmt alles zurück, was hier je geändert wurde
pub fn original(id: &str) -> io::Result<()> { original_in(id, &eigene(id)) }
fn original_in(id: &str, ziel: &Path) -> io::Result<()> {
    if !gueltig(id) { return Err(fehler("ungültige Kennung")) } let t = String::from_utf8_lossy(&std::fs::read(ziel)?).into_owned(); let s = sicherung(ziel);
    if wert(&t, NEU).is_some() { std::fs::remove_file(ziel) } else if s.exists() { std::fs::rename(s, ziel) } else { zuruecksetzen_in(id, ziel) }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::apps::lesen;
    const D: &str = "# Kommentar\n[Desktop Entry]\nType=Application\nName=Kate\nName[de]=Kate Editor\nExec=kate %U\nCategories=Qt;KDE;Utility;TextEditor;\n\n[Desktop Action neu]\nName=Neu\nExec=kate -n\nCategories=falsch\n";
    fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("kat-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("sys")).unwrap(); std::fs::write(o.join("sys/kate.desktop"), D).unwrap(); o }
    fn app(p: &Path) -> crate::apps::App { lesen(&std::fs::read_to_string(p).unwrap(), "kate", p, &["de".into()], &[]).unwrap() }
    #[test] fn verschieben_und_zurueck() {
        let o = ordner("a"); let (q, z) = (o.join("sys/kate.desktop"), o.join("eigen/kate.desktop"));
        verschieben_in("kate", &q, &z, Gruppe::Entwicklung).unwrap(); let a = app(&z); assert_eq!((a.gruppe(), a.name.as_str()), (Gruppe::Entwicklung, "Kate Editor")); assert_eq!(a.kategorien, ["Development", "Qt", "KDE", "TextEditor"]);
        verschieben_in("kate", &z, &z, Gruppe::Spiele).unwrap(); assert_eq!(app(&z).gruppe(), Gruppe::Spiele); assert!(std::fs::read_to_string(&z).unwrap().contains("[Desktop Action neu]\nName=Neu\nExec=kate -n\nCategories=falsch"));
        zuruecksetzen_in("kate", &z).unwrap(); assert!(!z.exists()); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn eigene_datei_bleibt() {
        let o = ordner("b"); let z = o.join("sys/kate.desktop"); verschieben_in("kate", &z, &z, Gruppe::Grafik).unwrap(); assert_eq!(app(&z).gruppe(), Gruppe::Grafik); zuruecksetzen_in("kate", &z).unwrap();
        assert_eq!(app(&z).gruppe(), Gruppe::Werkzeuge); assert!(zuruecksetzen_in("kate", &z).is_err()); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn alle_gruppen_erreichbar() { let o = ordner("c"); let (q, z) = (o.join("sys/kate.desktop"), o.join("eigen/kate.desktop")); for g in Gruppe::ALLE { verschieben_in("kate", if z.exists() { &z } else { &q }, &z, g).unwrap(); assert_eq!(app(&z).gruppe(), g); assert_eq!(Gruppe::aus(g.kennung()), Some(g)) } std::fs::remove_dir_all(o).unwrap(); }
    #[test] fn bearbeiten_und_original() {
        let o = ordner("d"); let (q, z) = (o.join("sys/kate.desktop"), o.join("eigen/kate.desktop")); let a = Aenderung { name: "Mein Editor".into(), exec: "kate -s x %U".into(), versteckt: true, symbol: Some("/home/a/b.png".into()) };
        bearbeiten_in("kate", &q, &z, &a).unwrap(); verschieben_in("kate", &z, &z, Gruppe::Buero).unwrap(); let b = app(&z); assert!(b.versteckt && b.ausgeblendet && b.bearbeitet && b.gruppe() == Gruppe::Buero); assert_eq!((b.name.as_str(), b.exec.as_str()), ("Mein Editor", "kate -s x %U")); assert!(std::fs::read_to_string(&z).unwrap().contains("\nIcon=/home/a/b.png\n"));
        // Verschieben zurücknehmen lässt die Bearbeitung stehen
        zuruecksetzen_in("kate", &z).unwrap(); assert_eq!(app(&z).name, "Mein Editor"); original_in("kate", &z).unwrap(); assert!(!z.exists());
        bearbeiten_in("kate", &q, &q, &a).unwrap(); original_in("kate", &q).unwrap(); assert_eq!(std::fs::read_to_string(&q).unwrap(), D); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn kennung() { for g in ["org.kde.kate", "a", "steam_app-1+2@x"] { assert!(gueltig(g)) } for s in ["", "../x", ".a", "a/b", "a b", "a;b"] { assert!(!gueltig(s), "{s}") } }
}
