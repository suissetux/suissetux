// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sui-Software: alles ohne Fenster und ohne Rechte. Katalog, Paketnamen, Pläne, Versionen, Texte.
#![allow(clippy::type_complexity)]
pub mod apt;
pub mod auftrag;
pub mod auswahl;
pub mod datei;
pub mod dauer;
pub mod dep11;
pub mod desktop;
pub mod ende;
pub mod firmware;
pub mod flathub;
pub mod flatpak;
pub mod katalog;
pub mod kwin;
pub mod namen;
pub mod neustart;
pub mod plan;
pub mod quelle;
pub mod schutz;
pub mod sprache;
pub mod terminal;
pub mod text;
pub mod texte;
pub mod treiber;
pub mod version;

pub const BUS: &str = "org.suissetux.Software";
pub const PFAD: &str = "/org/suissetux/Software";
pub const SCHNITTSTELLE: &str = "org.suissetux.Software1";
