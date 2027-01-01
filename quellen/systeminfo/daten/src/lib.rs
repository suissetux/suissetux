// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Liest Hardware und System aus, ohne Oberfläche und ohne besondere Rechte. Fehlt ein Wert, bleibt er leer; geraten wird nichts.
#![forbid(unsafe_code)]
pub mod anzeige;
pub mod bild;
pub mod bus;
pub mod distro;
pub mod edid;
pub mod firmware;
pub mod format;
pub mod geraete;
pub mod grafik;
pub mod hwmon;
pub mod ipp;
pub mod kennungen;
pub mod laufwerke;
pub mod mainboard;
pub mod messer;
pub mod modell;
pub mod netz;
pub mod paket;
pub mod prozessor;
pub mod smart;
pub mod spd;
pub mod speicher;
pub mod system;
pub mod text;
pub mod texte;
pub mod udev;
pub mod usb;
pub mod vorfuehrung;
pub mod wurzel;
pub use dienst;
pub mod programme;
