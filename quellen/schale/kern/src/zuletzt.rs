// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zuletzt benutzte Dateien aus `recently-used.xbel` (schreiben GTK- und KDE-Programme)
use chrono::{DateTime, Local, Utc};
use quick_xml::{Reader, events::Event};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Eintrag { pub pfad: PathBuf, pub wann: DateTime<Local>, pub art: String,
    /// Programme, die sie geöffnet haben (nur der Name der Programmdatei)
    pub apps: Vec<String> }
pub fn datei() -> PathBuf { crate::daten_ordner().join("recently-used.xbel") }

/// Prozent-Schreibweise einer file-Adresse auflösen
pub fn pfad_aus_adresse(a: &str) -> Option<PathBuf> {
    let r = a.strip_prefix("file://")?.as_bytes();
    let r = &r[r.iter().position(|b| *b == b'/')?..];
    let mut v = Vec::with_capacity(r.len());
    let mut i = 0;
    while i < r.len() {
        if r[i] == b'%' && i + 2 < r.len() && let Ok(h) = u8::from_str_radix(std::str::from_utf8(&r[i + 1..i + 3]).ok()?, 16) { v.push(h); i += 3 } else { v.push(r[i]); i += 1 }
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(v).into())
}
pub fn lesen(xml: &str) -> Vec<Eintrag> {
    let mut r = Reader::from_str(xml);
    let mut aus: Vec<Eintrag> = vec![];
    let mut offen: Option<Eintrag> = None;
    loop {
        let ereignis = r.read_event();
        let leer = matches!(ereignis, Ok(Event::Empty(_)));
        match ereignis {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let w = |n: &str| e.try_get_attribute(n).ok().flatten().and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()).map(|v| v.into_owned());
                match e.local_name().as_ref() {
                    "bookmark" => {
                        let zeit = w("visited").into_iter().chain(w("modified")).filter_map(|z| DateTime::parse_from_rfc3339(&z).ok()).max();
                        offen = w("href").and_then(|h| pfad_aus_adresse(&h)).zip(zeit).map(|(pfad, z)| Eintrag { pfad, wann: z.with_timezone(&Utc).with_timezone(&Local), art: String::new(), apps: vec![] });
                        if leer { aus.extend(offen.take()) }
                    }
                    "mime-type" => if let (Some(o), Some(a)) = (&mut offen, w("type")) { o.art = a },
                    "application" => if let (Some(o), Some(a)) = (&mut offen, w("exec")) && let Some(p) = a.trim_matches(|c| c == '\'' || c == '"').split_whitespace().next().and_then(|p| p.rsplit('/').next()) { o.apps.push(p.to_string()) },
                    _ => {}
                }
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == "bookmark" => aus.extend(offen.take()),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    aus.sort_by(|a, b| b.wann.cmp(&a.wann));
    aus
}
/// Die neusten vorhandenen Einträge; Verstecktes und Temporäres bleibt draussen
pub fn neuste(anzahl: usize) -> Vec<Eintrag> {
    let Ok(x) = std::fs::read_to_string(datei()) else { return vec![] };
    lesen(&x).into_iter().filter(|e| !versteckt(&e.pfad) && e.pfad.exists()).take(anzahl).collect()
}
fn versteckt(p: &Path) -> bool { p.starts_with("/tmp") || p.components().any(|c| c.as_os_str().as_encoded_bytes().starts_with(b".")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn liest() {
        let x = r#"<?xml version="1.0"?><xbel version="1.0" xmlns:mime="http://x"><bookmark href="file:///home/a/Mein%20Bild%C3%A4.jpg" added="2026-12-01T10:00:00Z" modified="2026-12-01T10:00:00Z" visited="2026-12-02T10:00:00.5Z"><info><metadata owner="x"><mime:mime-type type="image/jpeg"/><b:applications><b:application name="Gwenview" exec="'gwenview %u'" count="1"/></b:applications></metadata></info></bookmark>
        <bookmark href="file:///home/a/neu.txt" modified="2026-12-03T10:00:00Z"/><bookmark href="https://x.ch" modified="2026-12-03T10:00:00Z"></bookmark></xbel>"#;
        let l = lesen(x); assert_eq!(l.len(), 2); assert_eq!(l[0].pfad, PathBuf::from("/home/a/neu.txt"));
        assert_eq!(l[l.len() - 1].pfad, PathBuf::from("/home/a/Mein Bildä.jpg")); assert_eq!(l[l.len() - 1].art, "image/jpeg"); assert_eq!(l[l.len() - 1].apps, ["gwenview"]);
    }
    #[test] fn kaputtes_stoert_nicht() { assert!(lesen("<xbel><bookmark href=").is_empty()); assert_eq!(pfad_aus_adresse("file:///a%zz"), Some("/a%zz".into())); }
}
