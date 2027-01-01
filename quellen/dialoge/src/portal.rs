// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dateiauswahl von `zenity` über das Portal. So ist es dieselbe Auswahl wie in allen anderen Programmen und nicht die von GTK.
use crate::{Fehler, dialog::Ausgabe, texte::t};
use std::{collections::HashMap, os::unix::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
#[derive(Clone, Debug, Default, PartialEq)] pub struct Wunsch { pub titel: String, pub datei: String, pub mehrere: bool, pub ordner: bool, pub sichern: bool, pub trenner: String, pub filter: Vec<(String, Vec<String>)>, pub abbruch: i32 }
/// `Bilder | *.png *.jpg` oder nur Muster
pub fn filter(s: &str) -> (String, Vec<String>) { let (n, m) = s.split_once('|').map_or((s.trim(), s), |(n, m)| (n.trim(), m)); (n.into(), m.split_whitespace().map(str::to_string).collect()) }
/// Vorgabe → Ordner und Dateiname
fn vorgabe(s: &str, hier: &Path) -> (Option<PathBuf>, Option<String>) { if s.is_empty() { return (None, None) } let p = hier.join(s); if s.ends_with('/') || p.is_dir() { return (Some(p), None) } let ordner = p.parent().filter(|o| o.is_dir()).map(Path::to_path_buf); (ordner, p.file_name().map(|n| n.to_string_lossy().into_owned())) }
fn pfad(u: &str) -> Vec<u8> { let Some(r) = u.strip_prefix("file://") else { return u.as_bytes().to_vec() }; let r = &r[r.find('/').unwrap_or(0)..]; let b = r.as_bytes(); let mut v = Vec::with_capacity(b.len()); let mut i = 0; while i < b.len() { if b[i] == b'%' && let Some(n) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } v }
fn zeile(uris: &[String], trenner: &str) -> String { let v: Vec<String> = uris.iter().map(|u| std::ffi::OsString::from_vec(pfad(u)).to_string_lossy().into_owned()).collect(); v.join(trenner) + "\n" }
pub fn waehlen(w: &Wunsch) -> Result<Ausgabe, Fehler> { tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
    let c = zbus::connection::Builder::session()?.build().await?; let ich = c.unique_name().ok_or("Name")?.trim_start_matches(':').replace('.', "_"); let marke = format!("suidialog{}", std::process::id()); let stelle = format!("/org/freedesktop/portal/desktop/request/{ich}/{marke}");
    let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.freedesktop.portal.Request")?.member("Response")?.path_namespace(format!("/org/freedesktop/portal/desktop/request/{ich}"))?.build(); let mut s = zbus::MessageStream::for_match_rule(regel, &c, Some(4)).await?;
    let mut o: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(marke.as_str())), ("modal", Value::from(true))]); if w.mehrere { o.insert("multiple", true.into()); } if w.ordner { o.insert("directory", true.into()); } let (ordner, name) = vorgabe(&w.datei, &std::env::current_dir().unwrap_or_default()); if let Some(p) = ordner { let mut b = p.as_os_str().as_bytes().to_vec(); b.push(0); o.insert("current_folder", b.into()); } if w.sichern && let Some(n) = name { o.insert("current_name", n.into()); }
    if !w.filter.is_empty() && !w.ordner { let f: Vec<(String, Vec<(u32, String)>)> = w.filter.iter().map(|(n, m)| (n.clone(), m.iter().map(|m| (0, m.clone())).collect())).collect(); o.insert("filters", Value::from(f)); }
    let titel = if !w.titel.is_empty() { w.titel.as_str() } else if w.sichern { t("Speichern unter") } else if w.ordner { t("Ordner wählen") } else { t("Datei wählen") }; let r = c.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.FileChooser"), if w.sichern { "SaveFile" } else { "OpenFile" }, &("", titel, o)).await?; let echt: OwnedObjectPath = r.body().deserialize()?;
    // Stürzt das Portal ab, kommt nie eine Antwort: dann lieber aufhören, als ewig zu warten
    let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.freedesktop.DBus")?.interface("org.freedesktop.DBus")?.member("NameOwnerChanged")?.arg(0, "org.freedesktop.portal.Desktop")?.build(); let mut weg = zbus::MessageStream::for_match_rule(regel, &c, Some(4)).await?;
    while let Some(m) = tokio::select! { m = crate::polkit::naechste(&mut s) => m, _ = crate::polkit::naechste(&mut weg) => None } { let m = m?; let da = m.header().path().is_some_and(|p| p.as_str() == echt.as_str() || p.as_str() == stelle); if !da { continue } let (gut, mut e): (u32, HashMap<String, OwnedValue>) = m.body().deserialize()?; if gut == 1 { return Ok(Ausgabe::neu("", w.abbruch)) } if gut != 0 { return Err("Das Portal konnte die Auswahl nicht zeigen".into()) } let uris: Vec<String> = e.remove("uris").and_then(|v| v.try_into().ok()).unwrap_or_default(); return Ok(if uris.is_empty() { Ausgabe::neu("", w.abbruch) } else { Ausgabe::neu(zeile(&uris, &w.trenner), 0) }) }
    Err("Verbindung zum Portal verloren".into())
}) }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn umrechnen() {
        assert_eq!(filter("Bilder | *.png  *.jpg"), ("Bilder".into(), vec!["*.png".into(), "*.jpg".into()])); assert_eq!(filter("*.txt"), ("*.txt".into(), vec!["*.txt".into()])); assert_eq!(zeile(&["file:///home/a/Gr%C3%BCsse%20%25.txt".into(), "file://rechner/b".into()], "|"), "/home/a/Grüsse %.txt|/b\n");
        let h = std::env::temp_dir(); assert_eq!(vorgabe("", &h), (None, None)); assert_eq!(vorgabe("neu.txt", &h), (Some(h.clone()), Some("neu.txt".into()))); assert_eq!(vorgabe("/", &h), (Some("/".into()), None));
    }
}
