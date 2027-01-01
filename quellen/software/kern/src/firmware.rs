// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Firmware über fwupd: BIOS, Laufwerke, Docks, Empfänger. Hier wird nur gelesen; fwupd prüft Unterschriften, Strom und Rechte selbst.
use crate::{apt::{befehl, befristet}, text::zeile};
use serde_json::Value;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geraet { pub id: String, pub name: String, pub version: String }
/// Ein anstehendes Update
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Update { pub id: String, pub name: String, pub hersteller: String, pub alt: String, pub neu: String, pub groesse: u64, pub neustart: bool,
    /// Ändert, was der TPM beim Start misst: Danach fragt der Computer vielleicht einmal nach dem Passwort
    pub start: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Firmware { pub geraete: Vec<Geraet>, pub updates: Vec<Update>, pub geprueft: Option<SystemTime>, pub neustart: bool }

pub fn da() -> bool { std::path::Path::new("/usr/bin/fwupdmgr").exists() }

fn fragen(was: &str) -> Option<Value> {
    let o = befristet(befehl("fwupdmgr").args([was, "--json", "--no-unreported-check", "--no-metadata-check", "--no-remote-check", "--no-reboot-check", "--no-authenticate"]), Duration::from_secs(90)).map_err(|e| eprintln!("{e}")).ok()?;
    serde_json::from_slice(&o.stdout).ok()
}
pub fn lesen() -> Firmware {
    if !da() { return Firmware::default() }
    let g = fragen("get-devices").unwrap_or_default();
    let geraete = geraete_aus(&g);
    // Ohne Gerät, das sich erneuern lässt, spart man sich die zweite Frage
    let updates = if geraete.is_empty() { Vec::new() } else { updates_aus(&fragen("get-updates").unwrap_or_default()) };
    let geprueft = std::fs::read_dir("/var/lib/fwupd/metadata/lvfs").into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()?.modified().ok()).max();
    Firmware { neustart: wartet_auf_neustart(&g), geraete, updates, geprueft }
}
/// Angaben vom LVFS neu holen. Das darf jeder; sind sie noch frisch, macht fwupd nichts.
pub fn auffrischen() { if da() { if let Err(e) = befristet(befehl("fwupdmgr").args(["refresh", "--json", "--no-remote-check"]), Duration::from_secs(180)) { eprintln!("{e}") } } }

fn liste(v: &Value) -> impl Iterator<Item = &Value> { v.get("Devices").and_then(Value::as_array).into_iter().flatten() }
fn s(v: &Value, k: &str, n: usize) -> String { v.get(k).and_then(Value::as_str).map(|t| zeile(t, n)).unwrap_or_default() }
fn hat(v: &Value, f: &str) -> bool { v.get("Flags").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(f))) }
/// Nummern von fwupd: nur Buchstaben und Ziffern, damit daraus nie eine Option wird
pub fn kennung(id: &str) -> bool { id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()) }

/// Verständliche Namen für das, was fwupd technisch benennt; der Rest heisst wie das Gerät
fn name(d: &Value) -> String {
    match d.get("Plugin").and_then(Value::as_str).unwrap_or("") {
        "uefi_dbx" => "Sperrliste für Secure Boot".into(),
        "uefi_db" | "uefi_kek" | "uefi_pk" | "uefi_sbat" => "Schlüssel für Secure Boot".into(),
        "uefi_capsule" if s(d, "Name", 80) == "System Firmware" => "BIOS des Computers".into(),
        _ => s(d, "Name", 80),
    }
}
/// Diese Namen übersetzt das Fenster
pub const NAMEN: [&str; 3] = ["Sperrliste für Secure Boot", "Schlüssel für Secure Boot", "BIOS des Computers"];

fn geraete_aus(v: &Value) -> Vec<Geraet> {
    let mut aus: Vec<Geraet> = liste(v).filter(|d| hat(d, "updatable")).map(|d| Geraet { id: s(d, "DeviceId", 60), name: name(d), version: s(d, "Version", 40) }).filter(|g| !g.name.is_empty()).collect();
    aus.sort_by_key(|g| (NAMEN.contains(&g.name.as_str()), crate::text::falten(&g.name), g.version.clone()));
    aus.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    aus
}
fn updates_aus(v: &Value) -> Vec<Update> {
    liste(v).filter_map(|d| {
        // Das erste ist das neuste
        let r = d.get("Releases")?.as_array()?.first()?;
        let u = Update { id: s(d, "DeviceId", 60), name: name(d), hersteller: s(d, "Vendor", 60), alt: s(d, "Version", 40), neu: s(r, "Version", 40), groesse: r.get("Size").and_then(Value::as_u64).unwrap_or(0),
            neustart: hat(d, "needs-reboot") || hat(d, "needs-shutdown"), start: hat(d, "affects-fde") || s(d, "Plugin", 40).starts_with("uefi") };
        (kennung(&u.id) && !u.neu.is_empty()).then_some(u)
    }).collect()
}
/// Schon übergeben, wirkt beim nächsten Start (Zustand 4: „needs-reboot“)
fn wartet_auf_neustart(v: &Value) -> bool { liste(v).any(|d| d.get("UpdateState").is_some_and(|z| z.as_u64() == Some(4) || z.as_str() == Some("needs-reboot"))) }

/// Fehler von fwupd einordnen
pub fn grund(t: &str) -> crate::auftrag::Grund {
    use crate::auftrag::Grund::*;
    let k = t.to_ascii_lowercase();
    if k.contains("ac power") || k.contains("battery") { Netzteil }
    else if k.contains("not authorized") || k.contains("authentication") || k.contains("auth-failed") || k.contains("permission-denied") { KeinRecht }
    else if k.contains("signature") || k.contains("checksum") || k.contains("not trusted") { Signatur }
    else if k.contains("resolve") || k.contains("download") || k.contains("network") || k.contains("timed out") { KeinNetz }
    else { Fehlgeschlagen }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = r#"{"Devices":[{"Name":"UEFI dbx","DeviceId":"362301da643102b9f38477387e2193e57abaa590","Plugin":"uefi_dbx","Flags":["internal","updatable","supported","needs-reboot"],"Vendor":"Microsoft","Version":"20230501","Releases":[{"Version":"20260707","Size":17256},{"Version":"20250902","Size":1}]},
        {"Name":"Dock","DeviceId":"0123456789012345678901234567890123456789","Plugin":"usb","Flags":["updatable"],"Version":"1.0","Releases":[{"Version":"1.1","Size":5}]},{"Name":"Böse","DeviceId":"--force","Releases":[{"Version":"1"}]},{"Name":"CPU","Plugin":"cpu","Flags":["internal"],"Version":"1"}]}"#;
    #[test]
    fn liest_fwupd() {
        let v: Value = serde_json::from_str(T).unwrap();
        let u = updates_aus(&v);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0], Update { id: "362301da643102b9f38477387e2193e57abaa590".into(), name: "Sperrliste für Secure Boot".into(), hersteller: "Microsoft".into(), alt: "20230501".into(), neu: "20260707".into(), groesse: 17256, neustart: true, start: true });
        assert!(!u[1].start && !u[1].neustart);
        assert_eq!(geraete_aus(&v).iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Dock", "Sperrliste für Secure Boot"]);
        assert!(updates_aus(&Value::Null).is_empty() && geraete_aus(&Value::Null).is_empty() && !wartet_auf_neustart(&v));
    }
    #[test]
    fn gruende() {
        use crate::auftrag::Grund::*;
        assert_eq!(grund("Cannot install update when not on AC power unless forced"), Netzteil);
        assert_eq!(grund("failed to download file: Could not resolve host"), KeinNetz);
        assert_eq!(grund("irgendwas"), Fehlgeschlagen);
    }
}
