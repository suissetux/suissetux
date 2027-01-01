// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sicherheitsschlüssel: wird vor dem Löschen des Laufwerks an einer Vorlage im Arbeitsspeicher eingerichtet.
//! Bei der Installation kommt der fertige LUKS2-Kopf samt Passwort- und Schlüsselzugang auf das Laufwerk.
use crate::geraete::ram_mib;
use crate::lauf::{laufend, oder_leer, still};
use crate::{Erg, Kanal, fehler};
use protokoll::*;
use std::sync::{Mutex, PoisonError};
use zeroize::Zeroizing;

const ORDNER: &str = "/run/suissetux-installer/geheim";
const VORLAGE: &str = "/run/suissetux-installer/geheim/vorlage";
/// Passwort, zu dem die Vorlage gehört, und ob der Schlüssel darin schon eingerichtet ist
static STAND: Mutex<Option<(Geheim, bool)>> = Mutex::new(None);
fn stand() -> std::sync::MutexGuard<'static, Option<(Geheim, bool)>> { STAND.lock().unwrap_or_else(PoisonError::into_inner) }

pub fn status() -> SchluesselStand {
    let roh = oder_leer(&["suissetux-schluessel", "status"]);
    let wert = |n: &str| roh.lines().find_map(|z| z.strip_prefix(n)?.strip_prefix('=')).unwrap_or("");
    let art = match wert("schluessel") { "finger" => SchluesselArt::Finger, "finger-leer" => SchluesselArt::FingerLeer, "pin" => SchluesselArt::Pin, "beruehren" => SchluesselArt::Beruehren, "ungeeignet" => SchluesselArt::Ungeeignet, "mehrere" => SchluesselArt::Mehrere, _ => SchluesselArt::Keiner };
    SchluesselStand { art, pin: wert("pin") == "ja", versuche: wert("pin_versuche").parse().ok(), eingerichtet: matches!(*stand(), Some((_, true))) }
}
/// Legt einen LUKS2-Kopf an. Gleiche Werte für Vorlage und Laufwerk.
pub fn luks_anlegen(ziel: &str, passwort: &Geheim) -> Erg<()> {
    // Ohne Vorgabe misst cryptsetup so lange, bis eine Prüfung rund 2 s dauert, beim Start sogar 3 s. Den Schutz gegen Grafikkarten bringt vor allem
    // der grosse Speicher: Der bleibt bei 1 GiB (Argon2id), nur die Durchgänge sinken auf 4, den kleinsten Wert, den cryptsetup zulässt.
    // Mit wenig Arbeitsspeicher wählt weiterhin cryptsetup, damit das Entsperren nie am Speicher scheitert.
    let schnell: &[&str] = if ram_mib() >= 3500 { &["--pbkdf", "argon2id", "--pbkdf-memory", "1048576", "--pbkdf-parallel", "4", "--pbkdf-force-iterations", "4"] } else { &[] };
    let befehl = [&["cryptsetup", "luksFormat", "--type", "luks2", "--sector-size", "4096"][..], schnell, &["--batch-mode", "--key-file", "-", ziel]].concat();
    laufend(&befehl, Some(passwort.lesen().as_bytes()), &[], |_| {}).or_else(|e| fehler(Kennung::Laufwerk, e))
}
pub fn verwerfen() { *stand() = None; let _ = std::fs::remove_file(VORLAGE); }

/// Legt die Vorlage an. Das dauert einige Sekunden, weil cryptsetup dabei die Rechenleistung misst.
pub fn vorbereiten(passwort: &Geheim) -> Erg<()> {
    if pruefe_laufwerkpasswort(passwort.lesen()).is_err() { return fehler(Kennung::Eingabe, "Passwort unzulässig") }
    if matches!(&*stand(), Some((p, false)) if p == passwort) { return Ok(()) }
    verwerfen();
    match std::fs::create_dir(ORDNER) { Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.into()), _ => {} }
    std::fs::set_permissions(ORDNER, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    std::fs::File::create(VORLAGE)?.set_len(32 << 20)?;
    luks_anlegen(VORLAGE, passwort)?;
    *stand() = Some((passwort.clone(), false));
    Ok(())
}

pub fn einrichten(passwort: &Geheim, pin: &Geheim, k: &Kanal) -> Erg<()> {
    if pruefe_laufwerkpasswort(passwort.lesen()).is_err() || (!pin.leer() && pruefe_pin(pin.lesen()).is_err()) { return fehler(Kennung::Eingabe, "Passwort oder PIN unzulässig") }
    match status() {
        SchluesselStand { art: SchluesselArt::Keiner | SchluesselArt::Mehrere, .. } => return fehler(Kennung::KeinSchluessel, "Kein einzelner Schlüssel eingesteckt"),
        SchluesselStand { art: SchluesselArt::Ungeeignet | SchluesselArt::FingerLeer, .. } => return fehler(Kennung::SchluesselUngeeignet, "Schlüssel nicht verwendbar"),
        SchluesselStand { pin: true, .. } if pin.leer() => return fehler(Kennung::PinFalsch, "PIN fehlt"),
        _ => {}
    }
    vorbereiten(passwort)?;
    let geraet = still(&["losetup", "--find", "--show", "--sector-size", "4096", VORLAGE])?.trim().to_owned();
    let ein = Zeroizing::new(format!("{}\n{}\n", passwort.lesen(), pin.lesen()));
    let mut alles = String::new();
    let r = laufend(&["suissetux-schluessel", "einrichten", &format!("--geraet={geraet}")], Some(ein.as_bytes()), &[], |z| {
        if z.contains("security token") && (z.contains("confirm presence") || z.contains("verify") || z.contains("presence")) { k.sende(&Antwort::SchluesselWartet) }
        eprintln!("Schlüssel: {z}"); alles.push_str(z); alles.push('\n');
    });
    let zugang = oder_leer(&["systemd-cryptenroll", &geraet]);
    let _ = still(&["losetup", "--detach", &geraet]);
    let da = |a: &str| zugang.lines().any(|z| z.split_whitespace().nth(1) == Some(a));
    if r.is_err() || !da("fido2") || !da("password") {
        // Nach einer falschen PIN ist die Vorlage unverändert und lässt sich weiterverwenden
        if da("fido2") || !da("password") { verwerfen() }
        let kennung = if alles.contains("Die PIN stimmt nicht") { Kennung::PinFalsch } else if alles.contains("Die PIN ist gesperrt") { Kennung::PinGesperrt } else if status().art == SchluesselArt::Keiner { Kennung::KeinSchluessel } else { Kennung::SchluesselAbgelehnt };
        if kennung == Kennung::PinFalsch { k.sende(&Antwort::Schluessel(status())) }
        return fehler(kennung, r.err().unwrap_or_else(|| "Zugang fehlt nach dem Einrichten".into()))
    }
    *stand() = Some((passwort.clone(), true));
    Ok(())
}
/// Ist ein Schlüssel eingerichtet, der zu diesem Passwort gehört?
pub fn passt(passwort: &Geheim) -> bool { matches!(&*stand(), Some((p, true)) if p == passwort) }
/// Überträgt den Kopf der Vorlage auf die neue Partition
pub fn uebertragen(ziel: &str, passwort: &Geheim) -> Erg<()> {
    if !passt(passwort) { return fehler(Kennung::Eingabe, "Der Schlüssel gehört zu einem anderen Passwort") }
    let kopie = format!("{VORLAGE}.kopf"); let _ = std::fs::remove_file(&kopie);
    still(&["cryptsetup", "luksHeaderBackup", VORLAGE, "--header-backup-file", &kopie])?;
    let r = still(&["cryptsetup", "luksHeaderRestore", "--batch-mode", ziel, "--header-backup-file", &kopie]);
    let _ = std::fs::remove_file(&kopie); r.map(|_| ())
}
