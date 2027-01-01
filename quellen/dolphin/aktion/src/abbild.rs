// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Abbild einer CD oder DVD (.iso) öffnen: nur lesend einhängen und den Inhalt zeigen. Beim Aushängen verschwindet das gedachte Laufwerk von selbst.
use crate::texte::{fehler, fehler_aus, t};
use std::{collections::HashMap, os::{fd::AsFd, unix::ffi::{OsStrExt, OsStringExt}}, path::{Path, PathBuf}, time::{Duration, Instant}};
use zbus::{blocking::Connection, zvariant::{Fd, OwnedObjectPath, OwnedValue, Value}};
const U: &str = "org.freedesktop.UDisks2"; const DATEIEN: &str = "org.freedesktop.UDisks2.Filesystem"; const SCHLEIFE: &str = "org.freedesktop.UDisks2.Loop"; const TEIL: &str = "org.freedesktop.UDisks2.Partition";
type Werte = HashMap<String, OwnedValue>; type Baum = HashMap<OwnedObjectPath, HashMap<String, Werte>>; type Ohne = HashMap<&'static str, Value<'static>>;

fn ohne_null(mut b: Vec<u8>) -> PathBuf { while b.last() == Some(&0) { b.pop(); } std::ffi::OsString::from_vec(b).into() }
fn wert<T: TryFrom<OwnedValue>>(w: &Werte, k: &str) -> Option<T> { w.get(k)?.try_clone().ok()?.try_into().ok() }
/// Das gedachte Laufwerk, das schon zu dieser Datei gehört: Ein zweiter Doppelklick legt kein zweites an
fn schon_da(b: &Baum, datei: &Path) -> Option<OwnedObjectPath> { b.iter().filter(|(_, o)| o.get(SCHLEIFE).and_then(|w| wert::<Vec<u8>>(w, "BackingFile")).is_some_and(|p| ohne_null(p) == datei)).map(|x| x.0).min_by_key(|p| p.as_str()).cloned() }
/// Was sich einhängen lässt: das Ganze, sonst der erste Bereich darauf
fn inhalt(b: &Baum, l: &OwnedObjectPath) -> Option<OwnedObjectPath> {
    if b.get(l)?.contains_key(DATEIEN) { return Some(l.clone()) }
    b.iter().filter(|(_, o)| o.contains_key(DATEIEN) && o.get(TEIL).and_then(|w| wert::<OwnedObjectPath>(w, "Table")).as_ref() == Some(l)).map(|x| x.0).min_by_key(|p| p.as_str()).cloned()
}
fn punkt(b: &Baum, p: &OwnedObjectPath) -> Option<PathBuf> { wert::<Vec<Vec<u8>>>(b.get(p)?.get(DATEIEN)?, "MountPoints")?.into_iter().next().map(ohne_null) }
fn baum(c: &Connection) -> zbus::Result<Baum> { c.call_method(Some(U), "/org/freedesktop/UDisks2", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())?.body().deserialize() }
fn anlegen(c: &Connection, datei: &Path) -> Result<OwnedObjectPath, String> {
    let f = std::fs::File::open(datei).map_err(|e| fehler(&e))?; let w: Ohne = HashMap::from([("read-only", Value::from(true))]);
    c.call_method(Some(U), "/org/freedesktop/UDisks2/Manager", Some("org.freedesktop.UDisks2.Manager"), "LoopSetup", &(Fd::from(f.as_fd()), w)).and_then(|a| a.body().deserialize()).map_err(|e| fehler_aus("UDisks", &e.to_string()))
}
/// Hängt das Abbild ein und liefert den Ordner
pub fn oeffnen(datei: &Path) -> Result<PathBuf, String> {
    let datei = std::fs::canonicalize(datei).map_err(|e| fehler(&e))?; let da = |e: zbus::Error| fehler_aus("UDisks", &e.to_string());
    let c = Connection::system().map_err(da)?; let alt = schon_da(&baum(&c).map_err(da)?, &datei); let neu = alt.is_none(); let l = match alt { Some(l) => l, None => anlegen(&c, &datei)? };
    let r = einhaengen(&c, &l);
    // Selbst angelegt und nichts Lesbares darin: wieder wegräumen. Sonst räumt es das System beim Aushängen weg
    if neu { let _ = if r.is_err() { c.call_method(Some(U), l.as_str(), Some(SCHLEIFE), "Delete", &(Ohne::new(),)) } else { c.call_method(Some(U), l.as_str(), Some(SCHLEIFE), "SetAutoclear", &(true, Ohne::new())) }; } r
}
fn einhaengen(c: &Connection, l: &OwnedObjectPath) -> Result<PathBuf, String> {
    let an = Instant::now(); let mut letzter = None;
    // Das System liest zuerst, was darauf ist. Vielleicht hängt es auch jemand anders im gleichen Augenblick ein; dann gilt dieser Ordner
    while an.elapsed() < Duration::from_secs(6) {
        if let Ok(b) = baum(c) && let Some(i) = inhalt(&b, l) {
            if let Some(p) = punkt(&b, &i) { return Ok(p) }
            match c.call_method(Some(U), i.as_str(), Some(DATEIEN), "Mount", &(Ohne::new(),)).and_then(|a| a.body().deserialize::<String>()) { Ok(p) => return Ok(p.into()), Err(e) => letzter = Some(e.to_string()) }
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Err(match letzter { Some(e) => fehler_aus("UDisks", &e), None => t("In dieser Datei ist nichts, was sich öffnen lässt.").into() })
}
/// Eigentlich gewöhnliche Pfade; was mit „-“ beginnt, darf Dolphin nicht als Angabe verstehen
pub fn sicher(p: &Path) -> bool { p.is_absolute() && !p.as_os_str().as_bytes().contains(&0) }
#[cfg(test)]
mod tests {
    use super::*;
    fn o(p: &str) -> OwnedObjectPath { OwnedObjectPath::try_from(p).unwrap() }
    fn w(v: Vec<(&str, Value)>) -> Werte { v.into_iter().map(|(k, v)| (k.to_string(), v.try_to_owned().unwrap())).collect() }
    #[test] fn laufwerk_und_inhalt() {
        let mut b: Baum = HashMap::new(); let l = |f: &str| w(vec![("BackingFile", Value::from([f.as_bytes(), b"\0"].concat()))]);
        b.insert(o("/x/loop0"), HashMap::from([(SCHLEIFE.into(), l("/h/a.iso")), (DATEIEN.into(), w(vec![("MountPoints", Value::from(vec![b"/media/t/A B\0".to_vec()]))]))]));
        // Nur Bereiche, kein ganzes Dateisystem: der erste zählt
        b.insert(o("/x/loop1"), HashMap::from([(SCHLEIFE.into(), l("/h/b.iso"))])); for n in ["/x/loop1p2", "/x/loop1p1"] { b.insert(o(n), HashMap::from([(TEIL.into(), w(vec![("Table", Value::from(o("/x/loop1")))])), (DATEIEN.into(), w(vec![("MountPoints", Value::from(Vec::<Vec<u8>>::new()))]))])); }
        b.insert(o("/x/loop2"), HashMap::from([(SCHLEIFE.into(), l(""))]));
        let a = schon_da(&b, Path::new("/h/a.iso")).unwrap(); assert_eq!((a.as_str(), inhalt(&b, &a), punkt(&b, &a)), ("/x/loop0", Some(o("/x/loop0")), Some(PathBuf::from("/media/t/A B"))));
        let z = schon_da(&b, Path::new("/h/b.iso")).unwrap(); let i = inhalt(&b, &z).unwrap(); assert_eq!((i.as_str(), punkt(&b, &i)), ("/x/loop1p1", None)); assert!(schon_da(&b, Path::new("/h/c.iso")).is_none() && inhalt(&b, &o("/x/loop2")).is_none());
    }
    #[test] fn pfade() { assert!(sicher(Path::new("/run/media/t/A")) && !sicher(Path::new("-x")) && !sicher(Path::new("a"))) }
}
