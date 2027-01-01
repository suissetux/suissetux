// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fingerabdruck für die Anmeldung am Desktop. Eingelernt wird in der Live-Umgebung mit fprintd, die Vorlage liegt dabei nur im Arbeitsspeicher.
//! Bei der Installation kommt sie auf das verschlüsselte Laufwerk und wird hier gelöscht.
use crate::lauf::{laufend, oder_leer, still};
use crate::{Erg, Kanal, fehler};
use protokoll::*;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

const ABLAGE: &str = "/var/lib/fprint";
/// Konto, für das ein Finger eingelernt ist
static STAND: Mutex<Option<String>> = Mutex::new(None);
static ABBRUCH: AtomicBool = AtomicBool::new(false);
fn stand() -> std::sync::MutexGuard<'static, Option<String>> { STAND.lock().unwrap_or_else(PoisonError::into_inner) }

/// Der Sensor Chipsailing CS9711 braucht unseren eigenen Treiber, alle anderen den aus fprintd
pub fn cs9711() -> bool {
    let lies = |p: &Path, n: &str| fs::read_to_string(p.join(n)).unwrap_or_default().trim().to_owned();
    fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten().any(|e| lies(&e.path(), "idVendor") == "2541" && lies(&e.path(), "idProduct") == "0236")
}
/// Erster Sensor, den fprintd kennt
fn sensor() -> Option<String> {
    let suche = || oder_leer(&["timeout", "6", "busctl", "--json=short", "call", "net.reactivated.Fprint", "/net/reactivated/Fprint/Manager", "net.reactivated.Fprint.Manager", "GetDevices"])
        .split('"').find(|t| t.strip_prefix("/net/reactivated/Fprint/Device/").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))).map(str::to_owned);
    // fprintd wählt den Treiber beim Start: läuft es schon und der CS9711 kommt erst dazu, muss es neu starten
    suche().or_else(|| { if !cs9711() { return None } let _ = still(&["systemctl", "stop", "fprintd.service"]); suche() })
}
pub fn status() -> FingerStand { FingerStand { sensor: sensor().is_some(), benutzer: stand().clone() } }

fn loeschen() {
    if let Some(b) = stand().take() { let _ = still(&["timeout", "20", "fprintd-delete", &b]); }
    // Auch Reste eines abgebrochenen Einlernens
    for e in fs::read_dir(ABLAGE).into_iter().flatten().flatten() { let _ = fs::remove_dir_all(e.path()); }
}
/// Laufendes Einlernen beenden
pub fn abbrechen() { ABBRUCH.store(true, Ordering::SeqCst); let _ = still(&["pkill", "-x", "fprintd-enroll"]); }
pub fn verwerfen() { loeschen() }

pub fn einlernen(benutzer: &str, finger: &str, k: &Kanal) -> Erg<()> {
    if pruefe_benutzer(benutzer).is_err() || !FINGER.contains(&finger) { return fehler(Kennung::Eingabe, "Unzulässige Angabe") }
    ABBRUCH.store(false, Ordering::SeqCst);
    let Some(geraet) = sensor() else { return fehler(Kennung::KeinSensor, "Kein Fingerabdrucksensor gefunden") };
    loeschen();
    let (mut nr, mut von, mut ende) = (0u8, 0u8, String::new());
    let r = laufend(&["timeout", "--foreground", "240", "fprintd-enroll", "-f", finger, benutzer], None, &[], |z| {
        eprintln!("Finger: {z}");
        if z.starts_with("Enrolling ") {
            von = oder_leer(&["timeout", "6", "busctl", "get-property", "net.reactivated.Fprint", &geraet, "net.reactivated.Fprint.Device", "num-enroll-stages"]).trim().strip_prefix("i ").and_then(|s| s.parse().ok()).unwrap_or(0);
            k.sende(&Antwort::FingerFortschritt { nr, von, hinweis: FingerHinweis::Bereit }); return
        }
        let Some(e) = z.strip_prefix("Enroll result: ") else { return };
        let hinweis = match e {
            "enroll-stage-passed" => { nr = nr.saturating_add(1); von = von.max(nr); FingerHinweis::Gut }
            "enroll-swipe-too-short" | "enroll-too-fast" => FingerHinweis::ZuKurz, "enroll-finger-not-centered" => FingerHinweis::Mitte, "enroll-remove-and-retry" => FingerHinweis::Abheben, "enroll-retry-scan" => FingerHinweis::Nochmal,
            _ => { ende = e.to_owned(); return }
        };
        k.sende(&Antwort::FingerFortschritt { nr, von, hinweis });
    });
    if ABBRUCH.load(Ordering::SeqCst) || r.is_err() || ende != "enroll-completed" || !Path::new(ABLAGE).join(benutzer).is_dir() {
        *stand() = Some(benutzer.to_owned()); loeschen();
        let kennung = if ende == "enroll-duplicate" { Kennung::FingerBekannt } else if ende == "enroll-disconnected" || sensor().is_none() { Kennung::KeinSensor } else { Kennung::FingerAbgelehnt };
        return fehler(kennung, if ende.is_empty() { r.err().unwrap_or_default() } else { ende })
    }
    *stand() = Some(benutzer.to_owned());
    Ok(())
}
pub fn gilt_fuer(benutzer: &str) -> bool { stand().as_deref() == Some(benutzer) && Path::new(ABLAGE).join(benutzer).is_dir() }
/// Kopiert die Vorlage in das neue System
pub fn uebertragen(benutzer: &str, wurzel: &str) -> Erg<()> {
    if !gilt_fuer(benutzer) { return fehler(Kennung::Eingabe, "Für dieses Konto ist kein Finger eingelernt") }
    still(&["cp", "--recursive", "--preserve=mode", "--no-target-directory", &format!("{ABLAGE}/{benutzer}"), &format!("{wurzel}{ABLAGE}/{benutzer}")])?;
    Ok(())
}
/// Nach geglückter Installation: die Vorlage im Arbeitsspeicher löschen. Nicht mit fprintd-delete, das löschte sie auch aus dem Speicher mancher Sensoren.
pub fn vergessen() { *stand() = None; for e in fs::read_dir(ABLAGE).into_iter().flatten().flatten() { let _ = fs::remove_dir_all(e.path()); } }
