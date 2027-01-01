// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Funksperre des Kerns (`/dev/rfkill`)
/// Eintrag für den Kern: Nummer, Art 2 = Bluetooth, Befehl 3 = alle dieser Art, weiche Sperre aus
fn eintrag() -> [u8; 8] { [0, 0, 0, 0, 2, 3, 0, 0] }
/// Weiche Sperre von Bluetooth lösen, z. B. nach einer Funktaste. Solange sie gilt, lehnt BlueZ das Einschalten ab.
/// Den Schalter am Gehäuse (harte Sperre) kann kein Programm lösen.
pub fn bluetooth_frei() {
    let gesperrt = std::fs::read_dir("/sys/class/rfkill").into_iter().flatten().flatten().any(|e| { let l = |n: &str| std::fs::read_to_string(e.path().join(n)).unwrap_or_default(); l("type").trim() == "bluetooth" && l("soft").trim() == "1" });
    if gesperrt { use std::io::Write; if let Err(e) = std::fs::OpenOptions::new().write(true).open("/dev/rfkill").and_then(|mut d| d.write_all(&eintrag())) { eprintln!("Funksperre: {e}") } }
}
