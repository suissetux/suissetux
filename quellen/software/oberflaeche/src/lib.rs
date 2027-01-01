// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sui-Software: das Fenster. Läuft als Benutzer; was Administratorrechte braucht, erledigt `suisoftware-dienst`.
// Die Zeichenflächen von iced verlangen so viele Angaben und so lange Typen
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
pub mod ansicht;
pub mod aktuell;
pub mod app;
pub mod appbild;
pub mod bewegung;
pub mod bild;
pub mod bus;
pub mod firm;
pub mod flat;
pub mod mitteilung;
pub mod seiten;
pub mod stand;
pub mod stil;
pub mod umgebung;
#[path = "../../../systeminfo/app/src/vorne.rs"] pub mod vorne;
pub mod zeichen;
