// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wohin damit? Verknüpfungen auf den Desktop und die Frage nach einem Zielordner (über das Portal, also mit derselben Seitenleiste wie überall, samt Netzlaufwerken).
use crate::{art, texte::{fehler, t}};
use kern::schreibtisch::{adressen, dauerhaft, netzverweis};
use std::{collections::HashMap, ffi::OsStr, io::{Error, ErrorKind, Write}, os::unix::ffi::OsStrExt, path::{Path, PathBuf}};
use zbus::{blocking::{Connection, MessageIterator}, zvariant::{OwnedObjectPath, OwnedValue, Value}};

/// Angabe aus dem Menü: Datei auf diesem Computer oder Adresse im Netz
#[derive(Clone, Debug, PartialEq)]
pub enum Ort { Hier(PathBuf), Netz(String) }
impl Ort {
    pub fn neu(a: &OsStr) -> Self {
        let hier = |p: &Path| Self::Hier(std::path::absolute(p).unwrap_or_else(|_| p.into())); let Some(s) = a.to_str() else { return hier(Path::new(a)) };
        if let Some(p) = kern::zuletzt::pfad_aus_adresse(s) { return hier(&p) } match adressen(s).pop() { Some(n) if !Path::new(a).exists() => Self::Netz(n), _ => hier(Path::new(a)) }
    }
}
pub fn desktop() -> Option<PathBuf> { kern::orte::benutzerordner("DESKTOP") }
/// Was schon auf dem Desktop liegt, braucht dort keine Verknüpfung
pub fn kann_auf_den_desktop(o: &[Ort], desktop: Option<&Path>) -> bool {
    let Some(d) = desktop.filter(|d| art::schreibbar(d)) else { return false }; !o.is_empty() && o.iter().all(|o| match o { Ort::Hier(p) => p != d && p.parent() != Some(d) && std::fs::symlink_metadata(p).is_ok(), Ort::Netz(a) => netzverweis(a).is_some() })
}
/// Gibt den Namen der neuen Verknüpfung zurück. Vorhandenes bleibt immer, es entsteht „Name (2)“.
pub fn auf_den_desktop(o: &Ort, d: &Path) -> Result<String, String> {
    let nicht = || t("Das geht mit dieser Auswahl nicht.").to_string();
    // Netzordner, die KDE für andere Apps eingehängt hat, sind nach dem Abmelden weg: Dort zählt die Adresse
    let netz = match o { Ort::Netz(a) => Some(a.clone()), Ort::Hier(p) => dauerhaft(p) };
    if let Some(a) = netz { let (n, text) = netzverweis(&a).ok_or_else(nicht)?; return anlegen(d, &n, ".desktop", |z| std::fs::OpenOptions::new().write(true).create_new(true).open(z).and_then(|mut f| f.write_all(text.as_bytes()))).map(|_| n) }
    let Ort::Hier(p) = o else { return Err(nicht()) }; let n = art::name(p); let (s, e) = if p.is_dir() { (n.as_str(), "") } else { art::stamm(&n) }; anlegen(d, s, e, |z| std::os::unix::fs::symlink(p, z))
}
fn anlegen(d: &Path, s: &str, e: &str, tun: impl Fn(&Path) -> std::io::Result<()>) -> Result<String, String> { loop { let z = art::frei(d, s, e); match tun(&z) { Ok(()) => return Ok(art::name(&z)), Err(f) if f.kind() == ErrorKind::AlreadyExists => continue, Err(f) => return Err(fehler(&f)) } } }

/// Ordner wählen; `None` = abgebrochen. Kein eigenes Kästchen im Fenster: KDE nähme sonst eines, in dem sich der offene Ordner nicht bestätigen lässt
pub fn waehlen(titel: &str, knopf: &str, start: Option<&Path>) -> std::io::Result<Option<PathBuf>> {
    let andere = |e: zbus::Error| { eprintln!("Portal: {e}"); Error::other(t("Das Fenster zur Auswahl lässt sich nicht öffnen.")) }; (|| -> zbus::Result<_> {
        const O: &str = "/org/freedesktop/portal/desktop"; const F: &str = "org.freedesktop.portal.FileChooser"; let c = Connection::session()?;
        // Vor dem Aufruf lauschen, damit eine schnelle Antwort nicht verloren geht
        let s = MessageIterator::for_match_rule(zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.freedesktop.portal.Request")?.member("Response")?.build(), &c, Some(8))?;
        let mut o: HashMap<&str, Value> = HashMap::from([("directory", true.into()), ("modal", true.into()), ("accept_label", knopf.into())]); if let Some(p) = start { let mut b = p.as_os_str().as_bytes().to_vec(); b.push(0); o.insert("current_folder", b.into()); }
        let anfrage: OwnedObjectPath = c.call_method(Some("org.freedesktop.portal.Desktop"), O, Some(F), "OpenFile", &("", titel, o))?.body().deserialize()?;
        for m in s {
            let m = m?; if m.header().path().is_none_or(|p| p.as_str() != anfrage.as_str()) { continue } let (gut, mut e): (u32, HashMap<String, OwnedValue>) = m.body().deserialize()?; if gut == 1 { return Ok(None) }
            let uris: Vec<String> = e.remove("uris").and_then(|v| v.try_into().ok()).unwrap_or_default();
            return match uris.first().and_then(|u| kern::zuletzt::pfad_aus_adresse(u)) { Some(p) if gut == 0 => Ok(Some(p)), _ => Err(zbus::Error::Failure(format!("Antwort {gut}"))) }
        }
        Err(zbus::Error::Failure("Verbindung verloren".into()))
    })().map_err(andere)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn angaben() { assert_eq!(Ort::neu(OsStr::new("file:///a%20b")), Ort::Hier("/a b".into())); assert_eq!(Ort::neu(OsStr::new("smb://nas/Daten")), Ort::Netz("smb://nas/Daten".into())); assert_eq!(Ort::neu(OsStr::new("/a/b")), Ort::Hier("/a/b".into())); assert_eq!(Ort::neu(OsStr::new("--x")), Ort::Hier(std::env::current_dir().unwrap().join("--x"))) }
    #[test] fn verknuepfungen() {
        let z = art::Zwischen::neu().unwrap(); let (d, o) = (z.0.join("Desktop"), z.0.join("Daten.alt")); std::fs::create_dir(&d).unwrap(); std::fs::create_dir(&o).unwrap(); let b = z.0.join("Brief.docx"); std::fs::write(&b, "x").unwrap(); let (hier, netz) = (Ort::Hier(b.clone()), Ort::Netz("smb://nas/Gemeinsame%20Daten".into()));
        for n in ["Brief.docx", "Brief (2).docx"] { assert_eq!(auf_den_desktop(&hier, &d).unwrap(), n); assert_eq!(std::fs::read_link(d.join(n)).unwrap(), b) } assert_eq!(auf_den_desktop(&Ort::Hier(o.clone()), &d).unwrap(), "Daten.alt"); assert_eq!(auf_den_desktop(&Ort::Hier(o.clone()), &d).unwrap(), "Daten.alt (2)");
        for n in ["Gemeinsame Daten.desktop", "Gemeinsame Daten (2).desktop"] { assert_eq!(auf_den_desktop(&netz, &d).unwrap(), "Gemeinsame Daten"); let x = std::fs::read_to_string(d.join(n)).unwrap(); assert!(x.contains("Type=Link") && x.contains("URL=smb://nas/Gemeinsame%20Daten\n")) }
        let k = |o: &[Ort]| kann_auf_den_desktop(o, Some(&d)); assert!(k(&[hier, netz])); assert!(!k(&[Ort::Hier(d.join("Brief.docx"))]) && !k(&[Ort::Hier(z.0.join("fehlt"))]) && !k(&[Ort::Netz("trash:/".into())]) && !k(&[])); assert!(!kann_auf_den_desktop(&[Ort::Hier(b)], None));
    }
}
