// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! SuisseTux-Willkommen: begrüsst nach der ersten Anmeldung, hilft beim Einrichten und zeigt das Wichtigste mit bewegten Bildern.
//! Knopf, Farben und Wahl der Grafikkarte sind dieselben wie bei Sui-Systeminfo und Sui-Calc (eine Quelle, kein zweiter Stand).
pub mod ansicht; pub mod app; pub mod bilder; pub mod grafik; pub mod inhalt; pub mod rundgang; pub mod stand; pub mod texte; pub mod fenster;
#[allow(dead_code)] #[path = "../../systeminfo/app/src/halt.rs"] pub mod halt;
#[allow(dead_code)] #[path = "../../systeminfo/app/src/symbole.rs"] pub mod symbolbild;
#[path = "../../systeminfo/app/src/vorne.rs"] pub mod vorne;
#[allow(dead_code)] #[path = "../../systeminfo/app/src/umgebung.rs"] pub mod umgebung;
#[allow(dead_code)] #[path = "../../rechner/src/stil.rs"] pub mod stil;
