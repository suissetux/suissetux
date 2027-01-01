// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fragen über den Systembus: Stand der Dienste (systemd) und der Teil mit Rechten (`schutzstand-dienst`).
//! `regeln` und `wichtig` sagen, bei welchen Signalen sich ein neuer Blick lohnt; so sieht niemand dauernd nach.
use crate::{Bericht, Wurzel, erkennen::{self, Dienst, Dienste}, liste::Liste, roh::{self, Roh}};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zbus::{Connection, zvariant::{ObjectPath, OwnedObjectPath}};

pub const BUS: &str = "org.suissetux.Schutzstand"; pub const PFAD: &str = "/org/suissetux/Schutzstand"; pub const SCHNITT: &str = "org.suissetux.Schutzstand1"; pub const RECHT: &str = "org.suissetux.schutzstand.lesen";
const SYSTEMD: &str = "org.freedesktop.systemd1"; const MANAGER: &str = "org.freedesktop.systemd1.Manager"; const MPFAD: &str = "/org/freedesktop/systemd1";
pub fn jetzt() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

/// Als root direkt, sonst über den Dienst. `None`: keine Antwort oder kein Recht
async fn roh(c: Option<&Connection>, l: &Liste) -> Option<Roh> {
    if rustix::process::geteuid().is_root() { let l = l.clone(); return tokio::task::spawn_blocking(move || roh::alles(&Wurzel::default(), &l, jetzt())).await.ok() }
    let r = tokio::time::timeout(Duration::from_secs(10), c?.call_method(Some(BUS), PFAD, Some(SCHNITT), "Lesen", &())).await.ok()?;
    match r { Ok(m) => m.body().deserialize().ok(), Err(e) => { eprintln!("{BUS}: {e}"); None } }
}
type Einheit = (String, String, String, String, String, String, OwnedObjectPath, u32, String, OwnedObjectPath);
pub async fn dienste(c: &Connection, namen: &[String]) -> Option<Dienste> {
    let m = tokio::time::timeout(Duration::from_secs(5), c.call_method(Some(SYSTEMD), MPFAD, Some(MANAGER), "ListUnitsByNames", &(namen,))).await.ok()?.map_err(|e| eprintln!("systemd: {e}")).ok()?;
    let v: Vec<Einheit> = m.body().deserialize().ok()?;
    Some(v.into_iter().map(|(name, beschreibung, geladen, stand, ..)| (name, Dienst { da: geladen == "loaded", laeuft: matches!(stand.as_str(), "active" | "reloading" | "refreshing"), gescheitert: stand == "failed", beschreibung })).collect())
}
/// Der ganze Bericht. Ohne Systembus bleibt vieles „unbekannt“, aber es kommt immer eine Antwort
pub async fn bericht(c: Option<&Connection>) -> Bericht {
    let Ok(l) = tokio::task::spawn_blocking(|| Liste::laden(&Wurzel::default())).await else { return Bericht::default() }; let roh = roh(c, &l).await;
    let Ok(v) = tokio::task::spawn_blocking(move || erkennen::suchen(&Wurzel::default(), &l, roh, jetzt())).await else { return Bericht::default() };
    let d = match c { Some(c) => dienste(c, &v.dienste()).await, None => None }; erkennen::beurteilen(v, d.as_ref())
}

/// systemd meldet Änderungen nur, wenn jemand darum bittet. Gilt, solange die Verbindung besteht
pub async fn anmelden(c: &Connection) -> zbus::Result<()> { match c.call_method(Some(SYSTEMD), MPFAD, Some(MANAGER), "Subscribe", &()).await { Ok(_) => Ok(()), Err(e) if e.to_string().contains("AlreadySubscribed") => Ok(()), Err(e) => Err(e) } }
/// Signale: ein Dienst wurde gestartet oder angehalten, Dienste kamen dazu oder gingen, einer der genannten änderte seinen Zustand (auch durch einen Absturz)
pub fn regeln(dienste: &[String]) -> Vec<String> {
    let mut v: Vec<String> = ["JobRemoved", "UnitFilesChanged"].iter().map(|m| format!("type='signal',sender='{SYSTEMD}',path='{MPFAD}',interface='{MANAGER}',member='{m}'")).collect();
    v.extend(dienste.iter().map(|d| format!("type='signal',sender='{SYSTEMD}',path='{}',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.systemd1.Unit'", einheitspfad(d)))); v
}
/// Pfad einer Einheit, wie systemd ihn bildet
pub fn einheitspfad(name: &str) -> String { let mut p = format!("{MPFAD}/unit/"); for (i, b) in name.bytes().enumerate() { if b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit() { p.push(b as char) } else { p.push_str(&format!("_{b:02x}")) } } p }
/// Der eigene Dienst und polkit laufen an, weil wir fragen: Das darf keinen neuen Blick auslösen, sonst nähme es kein Ende
pub fn wichtig(m: &zbus::Message) -> bool {
    if m.header().member().is_none_or(|n| n.as_str() != "JobRemoved") { return true }
    m.body().deserialize::<(u32, ObjectPath, String, String)>().is_ok_and(|(_, _, einheit, _)| zaehlt(&einheit))
}
fn zaehlt(einheit: &str) -> bool { [".service", ".socket"].iter().any(|e| einheit.ends_with(e)) && !["suissetux-schutzstand.service", "polkit.service", "polkit-agent-helper.socket"].contains(&einheit) && !["user@", "user-runtime-dir@"].iter().any(|a| einheit.starts_with(a)) && !einheit.starts_with("polkit-agent-helper@") }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pfade() { assert_eq!(einheitspfad("clamav-daemon.service"), "/org/freedesktop/systemd1/unit/clamav_2ddaemon_2eservice"); assert_eq!(einheitspfad("7a.service"), "/org/freedesktop/systemd1/unit/_37a_2eservice"); }
    #[test] fn regeln_gelten() { for r in regeln(&["f-secure-baseguard-accd.service".into(), "a\\x2db.service".into()]) { assert!(zbus::MatchRule::try_from(r.as_str()).is_ok(), "{r}") } }
    #[test] fn nur_wichtiges() { for (e, s) in [("eea.service", true), ("avast.socket", true), ("suissetux-schutzstand.service", false), ("polkit.service", false), ("user@1000.service", false), ("user-runtime-dir@0.service", false), ("a.timer", false)] { assert_eq!(zaehlt(e), s, "{e}") } }
}
