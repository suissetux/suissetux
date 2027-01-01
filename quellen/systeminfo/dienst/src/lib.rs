// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gemeinsames von Dienst und App: Namen auf dem D-Bus, die Formen der beiden Antworten und der Ausleser für SMBIOS und RAPL.
#![forbid(unsafe_code)]
pub mod jedec;
pub mod rapl;
pub mod smbios;

use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

pub const BUS: &str = "org.suissetux.Systeminfo";
pub const PFAD: &str = "/org/suissetux/Systeminfo";
pub const SCHNITTSTELLE: &str = "org.suissetux.Systeminfo1";
/// Recht bei polkit: nur für die aktive Sitzung vor diesem Computer, ohne Passwort
pub const RECHT: &str = "org.suissetux.systeminfo.lesen";

/// Ein Steckplatz. `mb` = 0: leer. Seriennummern liest der Dienst nicht aus.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Modul {
    pub platz: String, pub bank: String, pub hersteller: String, pub modell: String, /// „DDR5“; leer, wenn unbekannt
    pub art: String, pub mb: u64, /// Eingestellte und höchste Übertragungen je Sekunde in Millionen, 0 = unbekannt
    pub mts: u32, pub mts_max: u32, pub millivolt: u32, /// „DIMM“, „SO-DIMM“, „RDIMM“; „fest“ = auf das Mainboard gelötet; leer, wenn unbekannt
    pub form: String, /// Datenleitungen und Ränge, 0 = unbekannt
    pub breite: u32, pub rang: u32,
}
/// Antwort von `Speichermodule`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Bestueckung { pub module: Vec<Modul>, /// So viel nimmt das Mainboard auf, 0 = unbekannt
    pub max_mb: u64, /// Fehlerkorrektur über das ganze Mainboard: „ecc“, „keine“ oder leer
    pub ecc: String }
/// Antwort von `Verbrauch`: Mittel über mindestens eine Sekunde in ganzen Watt, -1 = nicht messbar
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Verbrauch { pub prozessor: i32, pub speicher: i32 }
impl Default for Verbrauch { fn default() -> Self { Self { prozessor: -1, speicher: -1 } } }
