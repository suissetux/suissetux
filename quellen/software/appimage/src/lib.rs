// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppImages: ein Programm in einer einzigen Datei. Hier wird sie gelesen, ohne sie auszuführen, ihre Herkunft geprüft, ins Startmenü
//! eingerichtet, vom Original-Ort erneuert und wieder entfernt. Alles gehört dem Benutzer, Rechte braucht es nirgends.
pub mod buch;
pub mod finden;
pub mod lesen;
pub mod netz;
pub mod quelle;
pub mod unterschrift;

pub use buch::{Buch, Eintrag, Wahl};
pub use lesen::Inhalt;
pub use quelle::{Herkunft, Neu, Quelle};

/// Warum etwas nicht ging. Jeder Grund hat einen Satz für den Benutzer (siehe `satz`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler { Netz, NichtDa, AndererBesitzer, Pruefsumme, AndereApp, Unterschrift, Aelter, Platz, Datei, Architektur, Abgebrochen, Adresse, KeinAppImage, Veraendert }
impl Fehler {
    /// Deutsch; die Oberfläche übersetzt mit `t`
    pub fn satz(self) -> &'static str {
        match self {
            Fehler::Netz => "Der Server ist nicht erreichbar. Prüfen Sie die Internetverbindung und versuchen Sie es nochmals.",
            Fehler::NichtDa => "Am Original-Ort steht keine passende Datei mehr.",
            Fehler::AndererBesitzer => "Das Projekt gehört nicht mehr demselben Besitzer. Zur Sicherheit bleibt die heutige Fassung.",
            Fehler::Pruefsumme => "Die geladene Datei stimmt nicht mit der Prüfsumme des Herstellers überein. Zur Sicherheit wurde nichts verändert.",
            Fehler::AndereApp => "Am Original-Ort liegt jetzt ein anderes Programm. Zur Sicherheit wurde nichts verändert.",
            Fehler::Unterschrift => "Die Unterschrift des Herstellers fehlt oder ist eine andere als bisher. Zur Sicherheit wurde nichts verändert.",
            Fehler::Aelter => "Am Original-Ort liegt eine ältere Fassung. Die heutige bleibt.",
            Fehler::Platz => "Auf dem Laufwerk ist nicht genug Platz frei. Entfernen Sie nicht mehr gebrauchte Apps oder Dateien.",
            Fehler::Datei => "Die Datei ist beschädigt oder kein AppImage.",
            Fehler::Architektur => "Sie ist für eine andere Art von Computer gemacht. Suchen Sie beim Hersteller nach der Fassung für „x86_64“ oder „amd64“.",
            Fehler::Abgebrochen => "Abgebrochen.",
            Fehler::Adresse => "Das ist keine gültige Internetadresse. Kopieren Sie die Adresse aus dem Browser.",
            Fehler::KeinAppImage => "An dieser Adresse liegt kein AppImage dieser App.",
            Fehler::Veraendert => "Dort liegt unter demselben Namen eine andere Datei. Zur Sicherheit wurde die Adresse nicht übernommen.",
        }
    }
}
impl std::fmt::Display for Fehler { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.satz()) } }
impl From<std::io::Error> for Fehler { fn from(e: std::io::Error) -> Self { if matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded) { Fehler::Platz } else { Fehler::Datei } } }
