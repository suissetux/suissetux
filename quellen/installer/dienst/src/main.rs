//! SuisseTux-Installationsdienst. Läuft als root, nimmt nur die festen Anfragen aus `protokoll` an
//! und prüft jede Eingabe selbst. Es wird nie eine Shell mit Eingaben aufgerufen.
// SPDX-License-Identifier: GPL-3.0-only
mod finger;
mod geraete;
mod install;
mod lauf;
mod netz;
mod pakete;
mod schluessel;
mod spiegel;

use protokoll::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{PermissionsExt, chown};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use zeroize::Zeroizing;

/// Schutz vor zwei gleichzeitigen Einrichtungen oder Installationen
static ARBEIT: Mutex<()> = Mutex::new(());
static INSTALLIERT: AtomicBool = AtomicBool::new(false);

pub struct Fehler { pub kennung: Kennung, pub text: String }
pub type Erg<T> = Result<T, Fehler>;
pub fn fehler<T>(kennung: Kennung, text: impl Into<String>) -> Erg<T> { Err(Fehler { kennung, text: text.into() }) }
impl From<std::io::Error> for Fehler { fn from(e: std::io::Error) -> Self { Fehler { kennung: Kennung::Intern, text: e.to_string() } } }

/// Rückkanal zur Oberfläche. Bricht sie ab, läuft eine begonnene Installation trotzdem zu Ende.
pub struct Kanal(Mutex<UnixStream>);
impl Kanal {
    pub fn sende(&self, a: &Antwort) {
        let Ok(mut z) = serde_json::to_vec(a) else { return };
        z.push(b'\n');
        let _ = self.0.lock().unwrap_or_else(PoisonError::into_inner).write_all(&z);
    }
}

fn main() -> std::process::ExitCode {
    install::aufraeumen(); // falls der Dienst mitten in einer Installation neu gestartet wurde
    match dienst() { Ok(()) => std::process::ExitCode::SUCCESS, Err(e) => { eprintln!("Dienst beendet: {e}"); std::process::ExitCode::FAILURE } }
}
fn dienst() -> std::io::Result<()> {
    let ordner = std::path::Path::new(SOCKEL).parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(ordner)?;
    // Erst im verschlossenen Ordner anlegen und zuteilen, dann den Ordner öffnen
    std::fs::set_permissions(ordner, PermissionsExt::from_mode(0o700))?;
    match std::fs::remove_file(SOCKEL) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} }
    let s = UnixListener::bind(SOCKEL)?;
    std::fs::set_permissions(SOCKEL, PermissionsExt::from_mode(0o600))?;
    let uid = benutzer_id("installer").ok_or_else(|| std::io::Error::other("Benutzer installer fehlt"))?;
    chown(SOCKEL, Some(uid), None)?;
    std::fs::set_permissions(ordner, PermissionsExt::from_mode(0o711))?;
    // Eine misslungene Verbindung (etwa zu viele offene Dateien) darf eine laufende Installation nicht beenden
    for v in s.incoming() { match v { Ok(v) => { std::thread::spawn(move || verbindung(v)); } Err(e) => { eprintln!("Verbindung: {e}"); std::thread::sleep(Duration::from_millis(200)) } } }
    Ok(())
}
fn benutzer_id(name: &str) -> Option<u32> {
    std::fs::read_to_string("/etc/passwd").ok()?.lines().find_map(|z| { let t: Vec<_> = z.split(':').collect(); (t.first() == Some(&name)).then(|| t.get(2)?.parse().ok()).flatten() })
}
fn verbindung(s: UnixStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let Ok(lesen) = s.try_clone() else { return };
    let k = Kanal(Mutex::new(s));
    let mut z = Zeroizing::new(Vec::with_capacity(MAX_ANFRAGE as usize + 1));
    // Zwischenspeicher von einem Byte: So bleibt neben dem überschriebenen Puffer keine zweite Kopie der Passwörter liegen
    let gelesen = BufReader::with_capacity(1, lesen.take(MAX_ANFRAGE)).read_until(b'\n', &mut z);
    let r = match gelesen { Ok(_) if z.last() == Some(&b'\n') => match serde_json::from_slice(&z) { Ok(a) => bearbeite(a, &k), Err(_) => fehler(Kennung::Eingabe, "Anfrage nicht lesbar") }, _ => fehler(Kennung::Eingabe, "Anfrage unvollständig") };
    k.sende(&match r { Ok(()) => Antwort::Gut, Err(f) => { eprintln!("{:?}: {}", f.kennung, f.text); Antwort::Fehler { kennung: f.kennung, text: f.text } } });
}
fn bearbeite(a: Anfrage, k: &Kanal) -> Erg<()> {
    let allein = || ARBEIT.try_lock().map_or_else(|_| fehler(Kennung::Beschaeftigt, "Es läuft schon eine Einrichtung"), Ok);
    match a {
        Anfrage::Erkennen => k.sende(&Antwort::Hardware(geraete::hardware())),
        Anfrage::Netz => k.sende(&Antwort::Netz(netz::stand())),
        Anfrage::WlanVerbinden { ssid, passwort } => netz::verbinden(&ssid, &passwort)?,
        Anfrage::SchluesselStatus => k.sende(&Antwort::Schluessel(schluessel::status())),
        // Beide warten aufeinander: das Einrichten braucht die fertige Vorlage
        Anfrage::SchluesselVorbereiten { passwort } => { let _nur = ARBEIT.lock().unwrap_or_else(PoisonError::into_inner); schluessel::vorbereiten(&passwort)?; }
        Anfrage::SchluesselEinrichten { passwort, pin } => { let _nur = ARBEIT.lock().unwrap_or_else(PoisonError::into_inner); schluessel::einrichten(&passwort, &pin, k)?; }
        Anfrage::FingerStatus => k.sende(&Antwort::Finger(finger::status())),
        Anfrage::FingerEinlernen { benutzer, finger: f } => { let _nur = ARBEIT.lock().unwrap_or_else(PoisonError::into_inner); finger::einlernen(&benutzer, &f, k)?; }
        Anfrage::FingerVerwerfen => { finger::abbrechen(); let _nur = ARBEIT.lock().unwrap_or_else(PoisonError::into_inner); finger::verwerfen(); }
        Anfrage::Installieren(a) => {
            // Nie zweimal: eine zweite Anfrage darf nicht warten und danach das fertige System löschen
            if INSTALLIERT.swap(true, Ordering::SeqCst) { return fehler(Kennung::Beschaeftigt, "Die Installation läuft oder ist schon fertig") }
            // Die Vorlage für den Schlüssel kann noch in Arbeit sein, das dauert nur Sekunden
            let _nur = ARBEIT.lock().unwrap_or_else(PoisonError::into_inner);
            let r = install::installieren(&a, k);
            if r.is_err() { INSTALLIERT.store(false, Ordering::SeqCst) }
            r?;
        }
        Anfrage::Neustart | Anfrage::Ausschalten => { let _nur = allein()?; lauf::still(&["systemctl", if matches!(a, Anfrage::Neustart) { "reboot" } else { "poweroff" }])?; }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Schickt `z` wie die Oberfläche und liest die Antwort
    fn frage(z: &[u8]) -> Antwort {
        let (mut a, b) = UnixStream::pair().unwrap(); let f = std::thread::spawn(move || verbindung(b));
        let _ = a.write_all(z); let _ = a.shutdown(std::net::Shutdown::Write); let mut t = String::new(); BufReader::new(a).read_line(&mut t).unwrap(); f.join().unwrap(); serde_json::from_str(&t).unwrap()
    }
    fn kennung(z: &[u8]) -> (Kennung, String) { match frage(z) { Antwort::Fehler { kennung, text } => (kennung, text), _ => panic!("angenommen") } }
    #[test] fn anfragen() {
        // Ganz gelesen und verstanden: Erst der Inhalt wird abgelehnt
        let gut = serde_json::to_vec(&Anfrage::WlanVerbinden { ssid: "x".repeat(33), passwort: Geheim::neu(&"p".repeat(8000)) }).unwrap(); let zeile = [&gut[..], b"\n"].concat();
        assert_eq!(kennung(&zeile).1, "Netzname ungültig"); assert_eq!(kennung(&[&zeile[..], b"danach"].concat()).1, "Netzname ungültig");
        assert_eq!(kennung(&gut).1, "Anfrage unvollständig"); assert_eq!(kennung(b"").1, "Anfrage unvollständig"); assert_eq!(kennung(&vec![b'a'; MAX_ANFRAGE as usize + 9]).1, "Anfrage unvollständig");
        assert_eq!(kennung(b"quatsch\n").1, "Anfrage nicht lesbar"); assert!(kennung(b"{\"Neustart\":1}\n").0 == Kennung::Eingabe);
    }
}
