// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen von SuisseTux
pub mod ablauf; pub mod app; pub mod benutzer; pub mod benutzerseite; pub mod daten; pub mod dienste; pub mod farbprofil; pub mod druckseite; pub mod finger; pub mod firewall; pub mod firewallseite; pub mod gesicht; pub mod halt; pub mod handy; pub mod kamera; pub mod monitore; pub mod schutzzeilen; pub mod standseite; pub mod netz; pub mod netzseite; pub mod rollen; pub mod seiten; pub mod stil; pub mod suche; pub mod teile; pub mod texte; pub mod umgebung; pub mod umstellen; pub mod zeichen;
#[path = "../../systeminfo/app/src/vorne.rs"] pub mod vorne;
pub use texte::t;
