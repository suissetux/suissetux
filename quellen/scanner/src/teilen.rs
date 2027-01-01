// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Verwaltung der freigegebenen Scanner (SharedDeviceManager aus NAPS2). Ab Werk ist nichts freigegeben; der Server startet
//! erst, wenn jemand einen Scanner freigibt, und nur in einem Programm zugleich.
use crate::{ablage, escl::{Regel, server::{Freigabe, Server}}, konfig::{self, Konfig}, profil::Profil, scannen::{self, Meldung}}; use serde::{Deserialize, Serialize}; use std::{fs::File, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::Duration};
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Freigaben { pub instanz: String, pub liste: Vec<Freigabe> }
const DATEI: &str = "freigaben.json"; pub const DIENST: &str = "suiscanner-freigabe.service";
impl Freigaben {
    pub fn laden() -> Self { std::fs::read(ablage::konfig().join(DATEI)).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default() }
    pub fn speichern(&mut self) -> Result<(), String> { if self.instanz.is_empty() { self.instanz = ablage::einmalig() } ablage::ordner(&ablage::konfig())?; ablage::schreiben(&ablage::konfig().join(DATEI), &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?) }
    /// Erste freie Anschlüsse ab 9801 und 9901
    pub fn anschluesse(&self) -> (u16, u16) { let frei = |ab: u16, f: fn(&Freigabe) -> u16| (ab..ab + 90).find(|p| !self.liste.iter().any(|l| f(l) == *p)).unwrap_or(0); (frei(9801, |f| f.port), frei(9901, |f| f.tls)) }
}
/// Läuft neben dem Fenster oder als Dienst; schaut alle paar Sekunden, ob sich die Freigaben geändert haben
pub struct Teiler { halt: Arc<AtomicBool>, faden: Option<std::thread::JoinHandle<()>> }
fn sperre() -> Option<File> { ablage::ordner(&ablage::daten()).ok()?; let f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(ablage::daten().join("freigabe.sperre")).ok()?; rustix::fs::flock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive).ok()?; Some(f) }
/// Was ein Gerät kann, steht im Profil dafür. So bietet die Freigabe keinen Einzug an, den es nicht gibt
fn bekannt(l: &[Freigabe], p: &[Profil]) -> Vec<Freigabe> { l.iter().map(|f| Freigabe { kann: p.iter().filter(|p| p.geraet.as_ref().is_some_and(|g| g.treiber == f.geraet.treiber && g.id == f.geraet.id)).find_map(|p| p.faehig.clone()), ..f.clone() }).collect() }
fn scan(r: Regel) -> crate::escl::server::Scan { Arc::new(move |p: &Profil, ab: &Arc<AtomicBool>, m: &mut dyn FnMut(Meldung)| scannen::scannen(p, false, r, ab, m)) }
impl Teiler {
    pub fn starten(k: &Konfig) -> Option<Self> {
        if k.keine_freigabe { return None } let halt = Arc::new(AtomicBool::new(false)); let (h, r) = (halt.clone(), k.escl); let faden = std::thread::spawn(move || { let mut lauf: Option<(Server, File)> = None; let mut stand = Freigaben::default(); let mut n = 0u32; while !h.load(Ordering::Relaxed) {
            if n.is_multiple_of(20) { let neu = Freigaben::laden(); let aktiv = lauf.as_ref().is_some_and(|l| l.0.aktiv()); if (neu != stand || lauf.is_none() && !neu.liste.is_empty()) && !aktiv { let s = lauf.take().map(|l| l.1).or_else(sperre); if !neu.liste.is_empty() { if let Some(s) = s { match Server::starten(&bekannt(&neu.liste, &konfig::profile()), &neu.instanz, r, scan(r)) { Ok(x) => lauf = Some((x, s)), Err(e) => eprintln!("suiscanner: {e}") } } } stand = neu } } n = n.wrapping_add(1); std::thread::sleep(Duration::from_millis(100))
        } }); Some(Self { halt, faden: Some(faden) })
    }
}
impl Drop for Teiler { fn drop(&mut self) { self.halt.store(true, Ordering::Relaxed); if let Some(f) = self.faden.take() { let _ = f.join(); } } }
/// `suiscanner server`: läuft, bis der Dienst beendet wird
pub fn dienst() { let Some(t) = Teiler::starten(&Konfig::laden()) else { return }; let halt = Arc::new(AtomicBool::new(false)); let _ = signale(&halt); while !halt.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(200)) } drop(t) }
static ENDE: AtomicBool = AtomicBool::new(false); extern "C" fn ende(_: libc::c_int) { ENDE.store(true, Ordering::Relaxed) }
/// Bei Strg+C oder „beenden“ sauber aufhören
pub fn signale(halt: &Arc<AtomicBool>) -> std::thread::JoinHandle<()> { unsafe { libc::signal(libc::SIGTERM, ende as *const () as libc::sighandler_t); libc::signal(libc::SIGINT, ende as *const () as libc::sighandler_t); } let h = halt.clone(); std::thread::spawn(move || while !h.load(Ordering::Relaxed) { if ENDE.load(Ordering::Relaxed) { h.store(true, Ordering::Relaxed) } std::thread::sleep(Duration::from_millis(50)) }) }

// ---- Als Dienst des Benutzers ----
fn systemctl(a: &[&str]) -> bool { Command::new("systemctl").arg("--user").args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn an(o: &std::path::Path) -> bool { std::fs::symlink_metadata(o.join("default.target.wants").join(DIENST)).is_ok() || o.join(DIENST).is_file() }
pub fn dienst_an() -> bool { an(&kern::konfig_ordner().join("systemd/user")) }
/// Die Unit liegt im Paket; ein- und ausschalten lässt sie der Desktop, denn das Schutzprofil verbietet den Zugang zum Dienstverwalter
pub fn dienst_setzen(an: bool) -> Result<(), String> { if crate::dienste::desktop("Scannerfreigabe", an) || systemctl(&[if an { "enable" } else { "disable" }, "--now", DIENST]) { Ok(()) } else { Err(crate::texte::t("Der Dienst lässt sich nicht einrichten.").to_owned()) } }
#[cfg(test)] mod tests { use super::*; #[test] fn anschluesse() { let mut f = Freigaben::default(); assert_eq!(f.anschluesse(), (9801, 9901)); f.liste.push(Freigabe { port: 9801, tls: 9901, ..Default::default() }); assert_eq!(f.anschluesse(), (9802, 9902)); }
    #[test] fn faehigkeiten_aus_dem_profil() { use crate::profil::{Faehig, Geraet, Koennen}; let g = |id: &str| Geraet { id: id.into(), ..Default::default() }; let k = Some(Faehig { glas: Some(Koennen::default()), ..Default::default() }); let p = [Profil { geraet: Some(g("a")), ..Default::default() }, Profil { geraet: Some(g("a")), faehig: k.clone(), ..Default::default() }]; let v = bekannt(&[Freigabe { geraet: g("a"), ..Default::default() }, Freigabe { geraet: g("b"), ..Default::default() }], &p); assert_eq!((&v[0].kann, &v[1].kann), (&k, &None)); }
    #[test] fn eingeschaltet() { let z = crate::ablage::Zwischen::neu("test").unwrap(); let o = z.pfad(); assert!(!an(o)); std::fs::create_dir_all(o.join("default.target.wants")).unwrap(); std::os::unix::fs::symlink("/gibt/es/nicht", o.join("default.target.wants").join(DIENST)).unwrap(); assert!(an(o)); std::fs::remove_dir_all(o.join("default.target.wants")).unwrap(); assert!(!an(o)); std::fs::write(o.join(DIENST), "").unwrap(); assert!(an(o), "von einer früheren Ausgabe"); }
}
