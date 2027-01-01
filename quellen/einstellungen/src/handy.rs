// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zwischenablage und Handy: KDE Connect schickt ab Werk alles Kopierte sofort an jedes gekoppelte Gerät, auch Passwörter.
//! Eine Vorgabe für alle Geräte kennt es nicht; jedes hat seine eigene Datei, und die wird beim Koppeln gelesen. Darum schreibt ein kleiner
//! Dienst sie, sobald ein Gerät in der Nähe auftaucht, also immer vor dem Koppeln, gleich ob am PC oder am Handy damit begonnen wird.
//! Was der Benutzer selbst gewählt hat, bleibt unangetastet, solange das Gerät gekoppelt ist. Empfangen vom Handy geht weiterhin.
use std::{collections::BTreeSet, io, path::{Path, PathBuf}, process::ExitCode, time::Duration};
use iced::futures::StreamExt;

pub const ZIEL: &str = "org.kde.kdeconnect"; pub const WURZEL: &str = "/modules/kdeconnect"; pub const TOR: &str = "org.kde.kdeconnect.daemon";
const TEIL: &str = "kdeconnect_clipboard"; const VORGABE: &str = "[General]\nautoShare=false\nsendPassword=false\nsendUnknown=false\n";
type Fehler = Box<dyn std::error::Error + Send + Sync>;

/// Die Kennung kommt vom fremden Gerät und wird Teil eines Pfads
pub fn kennung_ok(id: &str) -> bool { (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') }
pub fn ordner() -> PathBuf { kern::konfig_ordner().join("kdeconnect") }
fn datei(ordner: &Path, id: &str) -> PathBuf { ordner.join(id).join(TEIL).join("config") }
/// Teilt der PC Kopiertes von selbst mit diesem Gerät? Ohne Datei gilt, was KDE Connect ab Werk tut
pub fn teilt(ordner: &Path, id: &str) -> bool {
    let t = std::fs::read_to_string(datei(ordner, id)).unwrap_or_default(); let w = |k| kern::ini::lesen(&t, "General", k).map(|w| w.trim() != "false"); w("autoShare").or_else(|| w("sendUnknown")).unwrap_or(true)
}
/// Schreibt die Vorgabe, wenn noch nichts gewählt ist; `true`, wenn sie neu ist
pub fn vorgeben(ordner: &Path, id: &str) -> io::Result<bool> {
    if !kennung_ok(id) { return Ok(false) } let p = datei(ordner, id);
    match std::fs::read_to_string(&p) { Ok(t) if t.contains('=') => return Ok(false), Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e), _ => {} }
    std::fs::create_dir_all(p.parent().unwrap_or(ordner))?; kern::sicher_schreiben(&p, VORGABE)?; Ok(true)
}
/// Nicht gekoppelt: KDE Connect hebt die Wahl von früher auf. Wer neu koppelt, fängt aber wieder mit der Vorgabe an; `true`, wenn etwas zu ändern war
fn zuruecksetzen(ordner: &Path, id: &str) -> io::Result<bool> { if vorgeben(ordner, id)? { return Ok(true) } if !kennung_ok(id) || std::fs::read_to_string(datei(ordner, id))? == VORGABE { return Ok(false) } kern::sicher_schreiben(&datei(ordner, id), VORGABE)?; Ok(true) }
/// Wahl des Benutzers. Als geheim gekennzeichnete Passwörter bleiben auch beim Teilen auf dem PC, ausser jemand hat es in KDE Connect anders gewählt
pub fn waehlen(ordner: &Path, id: &str, an: bool) -> io::Result<()> {
    if !kennung_ok(id) { return Err(io::ErrorKind::InvalidInput.into()) } vorgeben(ordner, id)?; let p = datei(ordner, id); let mut t = std::fs::read_to_string(&p)?;
    for k in ["autoShare", "sendUnknown"] { t = kern::ini::setzen(&t, "General", k, if an { "true" } else { "false" }) }
    if kern::ini::lesen(&t, "General", "sendPassword").is_none() { t = kern::ini::setzen(&t, "General", "sendPassword", "false") } kern::sicher_schreiben(&p, &t)
}
/// In fremden Netzen tauchen viele Geräte auf. Ordner von solchen, die nie gekoppelt wurden und weg sind, verschwinden wieder:
/// nur wenn darin nichts liegt ausser der unveränderten Vorgabe
fn aufraeumen(ordner: &Path, bekannt: &BTreeSet<String>) {
    for e in std::fs::read_dir(ordner).into_iter().flatten().flatten() {
        let Ok(id) = e.file_name().into_string() else { continue }; if !kennung_ok(&id) || bekannt.contains(&id) || !e.file_type().is_ok_and(|t| t.is_dir()) { continue }
        let allein = |o: &Path, n: &str| std::fs::read_dir(o).is_ok_and(|mut d| d.all(|e| e.is_ok_and(|e| e.file_name() == n))); let (o, teil, p) = (e.path(), e.path().join(TEIL), datei(ordner, &id));
        if allein(&o, TEIL) && allein(&teil, "config") && std::fs::read_to_string(&p).is_ok_and(|t| t == VORGABE) { let _ = std::fs::remove_file(&p).and_then(|()| std::fs::remove_dir(&teil)).and_then(|()| std::fs::remove_dir(&o)); }
    }
}
/// Ein schon gekoppeltes Gerät liest seine Datei nur auf diese Meldung hin neu
pub async fn neu_lesen(c: &zbus::Connection, id: &str) -> zbus::Result<()> { c.emit_signal(None::<&str>, format!("/kdeconnect/{id}/{TEIL}"), "org.kde.kdeconnect.config", "configChanged", &()).await }

async fn nachsehen(c: &zbus::Connection, ordner: &Path) -> Result<(), Fehler> {
    // Den Dienst nicht eigens dafür starten
    if !c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(ZIEL,)).await?.body().deserialize::<bool>()? { return Ok(()) }
    let liste = async |nur_gekoppelt: bool| -> Result<Vec<String>, Fehler> { Ok(tokio::time::timeout(Duration::from_secs(5), c.call_method(Some(ZIEL), WURZEL, Some(TOR), "devices", &(false, nur_gekoppelt))).await??.body().deserialize()?) };
    let gekoppelt = liste(true).await?; let da = liste(false).await?;
    for id in &da { match if gekoppelt.contains(id) { vorgeben(ordner, id) } else { zuruecksetzen(ordner, id) } { Ok(true) => neu_lesen(c, id).await?, Ok(false) => {} Err(e) => eprintln!("handy-vorgabe: {e}") } }
    aufraeumen(ordner, &da.into_iter().collect()); Ok(())
}
async fn dienst() -> Result<(), Fehler> {
    let c = zbus::Connection::session().await?; let ordner = ordner();
    let mut geraete = zbus::MessageStream::for_match_rule(format!("type='signal',sender='{ZIEL}'").as_str(), &c, Some(256)).await?;
    let mut da = zbus::MessageStream::for_match_rule(format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{ZIEL}'").as_str(), &c, Some(16)).await?;
    loop {
        if let Err(e) = nachsehen(&c, &ordner).await { eprintln!("handy-vorgabe: {e}") }
        // Akkustand und Ähnliches ändern nichts an den Geräten
        loop { tokio::select! { m = geraete.next() => { let Some(m) = m else { return Err("Verbindung weg".into()) }; if m.is_ok_and(|m| m.header().member().is_some_and(|n| ["deviceAdded", "deviceRemoved", "deviceVisibilityChanged", "deviceListChanged", "pairStateChanged"].contains(&n.as_str()))) { break } } m = da.next() => { if m.is_none() { return Err("Verbindung weg".into()) } break } } }
    }
}
pub fn haupt() -> ExitCode {
    match tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(Fehler::from).and_then(|r| r.block_on(dienst())) { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("handy-vorgabe: {e}"); ExitCode::FAILURE } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn platz(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("handy-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap(); o }
    #[test] fn vorgabe_ohne_eigene_wahl_zu_ueberschreiben() {
        let o = platz("vorgabe"); assert!(teilt(&o, "abc"), "ohne Datei teilt KDE Connect alles"); assert!(vorgeben(&o, "abc").unwrap()); assert!(!teilt(&o, "abc")); assert!(!vorgeben(&o, "abc").unwrap());
        waehlen(&o, "abc", true).unwrap(); assert!(teilt(&o, "abc") && !vorgeben(&o, "abc").unwrap() && teilt(&o, "abc")); let t = std::fs::read_to_string(datei(&o, "abc")).unwrap(); assert!(t.contains("sendPassword=false"), "{t}"); waehlen(&o, "abc", false).unwrap(); assert!(!teilt(&o, "abc"));
        // Entkoppelt: beim nächsten Koppeln gilt wieder die Vorgabe
        waehlen(&o, "abc", true).unwrap(); assert!(zuruecksetzen(&o, "abc").unwrap() && !teilt(&o, "abc") && !zuruecksetzen(&o, "abc").unwrap()); assert!(zuruecksetzen(&o, "neu").unwrap() && !teilt(&o, "neu") && !zuruecksetzen(&o, "../x").unwrap());
        // In KDE Connect selbst eingestellt, auch mit alten Namen
        std::fs::create_dir_all(o.join("alt").join(TEIL)).unwrap(); std::fs::write(datei(&o, "alt"), "[General]\nsendUnknown=false\nsendPassword=true\n").unwrap(); assert!(!teilt(&o, "alt") && !vorgeben(&o, "alt").unwrap()); waehlen(&o, "alt", true).unwrap(); assert!(teilt(&o, "alt") && std::fs::read_to_string(datei(&o, "alt")).unwrap().contains("sendPassword=true"));
        std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn fremde_kennungen() {
        let o = platz("kennung"); for id in ["", "..", "../x", "a/b", "a b", "ä", &"a".repeat(65)] { assert!(!kennung_ok(id) && !vorgeben(&o, id).unwrap() && waehlen(&o, id, true).is_err(), "{id}") } assert!(kennung_ok("a1b2c3d4_e5f6-7890")); assert_eq!(std::fs::read_dir(&o).unwrap().count(), 0); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn nur_eigene_reste_weg() {
        let o = platz("reste"); for id in ["weg", "da", "gewaehlt", "benutzt"] { vorgeben(&o, id).unwrap(); } waehlen(&o, "gewaehlt", true).unwrap(); std::fs::write(o.join("benutzt/config"), "[Plugins]\n").unwrap(); std::fs::write(o.join("config"), "[General]\n").unwrap(); std::fs::create_dir_all(o.join("fremd/x")).unwrap();
        aufraeumen(&o, &BTreeSet::from(["da".to_string()])); let mut v: Vec<String> = std::fs::read_dir(&o).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); assert_eq!(v, ["benutzt", "config", "da", "fremd", "gewaehlt"]); assert!(!teilt(&o, "benutzt")); std::fs::remove_dir_all(o).unwrap();
    }
}
