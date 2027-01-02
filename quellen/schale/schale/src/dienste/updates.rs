// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sieht regelmässig nach, ob Updates warten. Gezählt wird in Sui-Software selbst (`suisoftware --stand`), damit hier nie etwas anderes steht als dort.
use super::{Ev, Fehler};
use crate::daten::{Ereignis, Updatestand};
use std::{path::{Path, PathBuf}, time::{Duration, SystemTime}};
/// Erst wenn der Desktop längst ruhig ist; danach alle vier Stunden
const ERST: Duration = Duration::from_secs(180);
pub const ALLE: Duration = Duration::from_secs(4 * 3600);
/// Was beim Ausschalten geschah, steht bald nach dem Anmelden da
const GLEICH: Duration = Duration::from_secs(8);
const TAKT: Duration = Duration::from_secs(20);
/// So oft eine kurze Nachfrage, ob in unserer Quelle etwas Neues liegt (1 KB). Erst dann wird gezählt
const NACHSEHEN: Duration = Duration::from_secs(5 * 60);
/// Liess sich Neues nicht übernehmen, nicht alle fünf Minuten dasselbe versuchen
const NOCHMALS: Duration = Duration::from_secs(30 * 60);

/// Wann zuletzt etwas geändert wurde, in Nanosekunden
pub type Spur = Vec<Option<u64>>;
fn zeiten(v: &[&Path]) -> Spur { v.iter().map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()?.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64)).collect() }
/// Ändert sich, sobald irgendwer Pakete, Flatpak-Apps oder Firmware einspielt
pub fn spur() -> Spur { zeiten(&[Path::new("/var/lib/dpkg/status"), Path::new("/var/lib/flatpak/.changed"), &kern::heim_ordner().join(".local/share/flatpak/.changed"), Path::new("/var/lib/fwupd/pending.db")]) }
/// Das Zählen legt beim ersten Mal selbst Dateien an (Flatpak, fwupd): Das ist keine Änderung. Wurde unterwegs etwas eingespielt, gilt die Spur von vorher, und es wird nochmals gezählt.
fn gilt(vor: Spur, nach: Spur) -> Spur { if vor.iter().zip(&nach).any(|(a, b)| a.is_some() && a != b) { vor } else { nach } }
/// Dazu: wenn die Listen erneuert wurden
fn neuigkeiten() -> Spur { let mut v = spur(); v.extend(zeiten(&[Path::new("/var/lib/apt/periodic/update-stamp"), Path::new("/var/lib/apt/periodic/update-success-stamp"), Path::new("/var/lib/suissetux-software/geprueft")])); v }

/// Der letzte Stand, damit die Frage beim Ausschalten auch in den ersten Minuten nach dem Anmelden kommt. Die Worte darin gelten nur für eine Sprache.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Gemerkt { sprache: String, spur: Spur, stand: Updatestand }
impl Gemerkt {
    fn datei() -> PathBuf { kern::zwischen_ordner().join("suissetux/updates.json") }
    fn lesen() -> Option<(Updatestand, Spur)> { let g: Self = serde_json::from_str(&std::fs::read_to_string(Self::datei()).ok()?).ok()?; (g.sprache == kern::sprache::kuerzel() && g.spur == spur()).then_some((g.stand, g.spur)) }
    fn sichern(s: &Updatestand, spur: &Spur) { if let Ok(t) = serde_json::to_string(&Self { sprache: kern::sprache::kuerzel().into(), spur: spur.clone(), stand: s.clone() }) { let _ = kern::sicher_schreiben(&Self::datei(), &t); } }
}
/// Was `suissetux-ende` beim Ausschalten oder Neustarten erledigt hat: jedem Benutzer nur das eigene, und nur einmal
#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct Bericht { wann: u64, uid: u32, zahl: usize, probleme: Vec<String> }
fn bericht() -> Option<crate::daten::Nachricht> {
    let b: Bericht = serde_json::from_str(&std::fs::read_to_string("/var/lib/suissetux-software/ende.json").ok()?).ok()?; if b.uid != rustix::process::getuid().as_raw() { return None }
    let d = kern::daten_ordner().join("suissetux/updates-gemeldet"); if std::fs::read_to_string(&d).is_ok_and(|t| t.trim() == b.wann.to_string()) { return None } kern::sicher_schreiben(&d, &b.wann.to_string()).ok()?;
    (b.zahl > 0 || !b.probleme.is_empty()).then(|| crate::bedienung::berichttext(b.zahl, &b.probleme))
}
/// Liegt in unserer Quelle etwas Neues?
async fn neues() -> bool {
    let k = tokio::process::Command::new("suisoftware").arg("--neues").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).status();
    matches!(tokio::time::timeout(Duration::from_secs(40), k).await, Ok(Ok(s)) if s.success())
}
/// Vergangen, auch wenn die Uhr zurückgestellt wurde
fn vorbei(z: Option<SystemTime>, d: Duration) -> bool { z.is_none_or(|z| z.elapsed().map_or(true, |v| v >= d)) }
/// `frisch`: vorher die Listen erneuern, wenn sie alt sind oder Neues da ist
async fn fragen(frisch: bool) -> Result<Option<Updatestand>, Fehler> {
    let k = tokio::process::Command::new("suisoftware").args(&["--stand", "--frisch"][..if frisch { 2 } else { 1 }]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).output();
    let o = tokio::time::timeout(Duration::from_secs(20 * 60), k).await??; if !o.status.success() { return Ok(None) } Ok(Some(serde_json::from_slice(&o.stdout)?))
}
/// `an`: wird die Erinnerung gewünscht? Ohne sie geschieht hier gar nichts, auch keine Abfrage im Internet.
pub async fn laufen(ev: Ev, an: impl Fn() -> bool) {
    if an() && let Some((s, spur)) = Gemerkt::lesen() { let _ = ev.send(Ereignis::Updates(s, spur, false)); }
    tokio::time::sleep(GLEICH).await; if let Some(n) = bericht() { let _ = ev.send(Ereignis::Gemeldet(n)); } tokio::time::sleep(ERST - GLEICH).await;
    let (mut zuletzt, mut gesehen, mut vorher) = (None::<SystemTime>, vec![], neuigkeiten()); let mut war_an = true; let (mut nachgesehen, mut versucht) = (None::<SystemTime>, None::<SystemTime>);
    loop {
        let ist_an = an(); let jetzt = neuigkeiten();
        if ist_an {
            // Nach einer Änderung erst warten, bis sie einen Takt lang ruht: Beim Einspielen ändert sich dauernd etwas
            let mut frisch = vorbei(zuletzt, ALLE);
            if !frisch && vorbei(nachgesehen, NACHSEHEN) { nachgesehen = Some(SystemTime::now()); if !neues().await { versucht = None } else if vorbei(versucht, NOCHMALS) { versucht = Some(SystemTime::now()); frisch = true } }
            let faellig = frisch || jetzt != gesehen && jetzt == vorher;
            if faellig { gesehen = jetzt.clone(); let vor = spur(); let antwort = fragen(frisch).await; let nach = spur(); let still = gilt(vor.clone(), nach.clone()) == nach; let spur = gilt(vor, nach);
                // Die Listen hat diese Abfrage selbst erneuert: kein Grund, gleich nochmals zu zählen
                gesehen = if frisch && still { nachgesehen = Some(SystemTime::now()); neuigkeiten() } else { gilt(gesehen, neuigkeiten()) }; match antwort { Ok(Some(s)) => { zuletzt = Some(SystemTime::now()); Gemerkt::sichern(&s, &spur); if ev.send(Ereignis::Updates(s, spur, true)).is_err() { return } } Ok(None) => zuletzt = Some(SystemTime::now()), Err(e) => { eprintln!("Updates: {e}"); zuletzt = Some(SystemTime::now()) } } }
        } else if war_an { zuletzt = None; let _ = std::fs::remove_file(Gemerkt::datei()); if ev.send(Ereignis::Updates(Updatestand::default(), vec![], true)).is_err() { return } }
        war_an = ist_an; vorher = jetzt; tokio::time::sleep(TAKT).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn spur_nach_dem_zaehlen() { let (v, n) = (vec![Some(1), None], vec![Some(1), Some(5)]); assert_eq!(gilt(v.clone(), n.clone()), n); assert_eq!(gilt(v.clone(), vec![Some(2), Some(5)]), v); assert_eq!(gilt(n.clone(), v), n) }
}
