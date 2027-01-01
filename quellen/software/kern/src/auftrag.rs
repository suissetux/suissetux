// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sprache zwischen Fenster und Dienst: feste Aufträge, Plan und Stand. Übertragen als JSON-Text über D-Bus.
use serde::{Deserialize, Serialize};

/// Mehr nimmt der Dienst nicht an. Befehle, Pfade, Optionen oder Paketquellen kommen darin nicht vor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Art {
    /// Paketlisten neu laden
    Auffrischen,
    Installieren,
    Entfernen,
    /// Ohne Namen: alles
    Aktualisieren,
    /// Unterbrochene Vorgänge fertigstellen
    Reparieren,
    /// Claude Desktop aus der Quelle von Anthropic installieren
    Claude,
    /// Neuster passender NVIDIA-Treiber aus der Quelle von NVIDIA. Was das ist, bestimmt der Dienst selbst (siehe `treiber`)
    Treiber,
    /// Neue Fassung des abgeschlossenen KWin dazu, alte weg. Was das ist, bestimmt der Dienst selbst (siehe `kwin`)
    Kwin,
    /// Fehlt Flathub, aus der Datei des Systems nachtragen
    Flathub,
    /// Eine heruntergeladene `.deb`-Datei. Nur über den eigenen Aufruf mit Dateigriff, nie über Namen
    Datei,
}

impl Art {
    pub fn name(self) -> &'static str {
        match self {
            Art::Auffrischen => "auffrischen",
            Art::Installieren => "installieren",
            Art::Entfernen => "entfernen",
            Art::Aktualisieren => "aktualisieren",
            Art::Reparieren => "reparieren",
            Art::Claude => "claude",
            Art::Treiber => "treiber",
            Art::Kwin => "kwin",
            Art::Flathub => "flathub",
            Art::Datei => "datei",
        }
    }
    pub fn aus(s: &str) -> Option<Art> {
        [Art::Auffrischen, Art::Installieren, Art::Entfernen, Art::Aktualisieren, Art::Reparieren, Art::Claude, Art::Treiber, Art::Kwin, Art::Flathub].into_iter().find(|a| a.name() == s)
    }
}

/// Daran ist die Sperre in jeder Sprache zu erkennen: Der Befehl steht so in der Meldung von apt
pub const SPERRE: &str = "/suissetux/staende darf";
/// Ebenso die Sperre, solange die Startpartition fehlt (system/numlock/src/bin/notfall.rs)
pub const OHNE_START: &str = "/suissetux/notfall boot";
/// Läuft gerade ein früherer Stand nur zur Probe? Dann sperrt suissetux-staende jede Paketaktion
pub fn zur_probe() -> bool { std::fs::read_to_string("/proc/self/mountinfo").is_ok_and(|t| probe_in(&t)) }
fn probe_in(mountinfo: &str) -> bool { mountinfo.lines().any(|z| { let mut w = z.split(' ').skip(3); w.next().is_some_and(|u| u.starts_with("/@stand-")) && w.next() == Some("/") }) }

pub const HOECHSTENS: usize = 64;
pub const CLAUDE: &str = "claude-desktop";

/// Prüft Auftrag und Namen. Gleiche Prüfung im Fenster und im Dienst; massgebend ist der Dienst.
pub fn pruefen(art: Art, pakete: &[String]) -> Result<(), Grund> {
    let namen = match art {
        Art::Auffrischen | Art::Reparieren | Art::Claude | Art::Treiber | Art::Kwin | Art::Flathub => pakete.is_empty(),
        Art::Installieren | Art::Entfernen => !pakete.is_empty(),
        Art::Aktualisieren => true,
        Art::Datei => false,
    };
    if !namen || pakete.len() > HOECHSTENS { return Err(Grund::Ungueltig) }
    if pakete.iter().any(|p| !crate::namen::paket(p)) { return Err(Grund::Ungueltig) }
    Ok(())
}

/// Steht in `Ergebnis::quellen` vor einer Quelle, die geantwortet hat, deren Unterschrift aber falsch war
pub const FALSCH: char = '!';
/// Warum etwas nicht ging. Den Satz dazu schreibt das Fenster in der Sprache des Benutzers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grund { Ungueltig, Unbekannt, Geschuetzt, PlanGeaendert, Beschaeftigt, KeinRecht, KeinNetz, Quelle, KeinPlatz, StartbereichVoll, Gesperrt, Signatur, Abgebrochen, Fehlgeschlagen, Datei, Unvertraeglich, Netzteil, /** Die Startpartition ist nicht eingehängt: Nichts installieren, bis der Computer neu gestartet ist */ OhneStart, /** Ein früherer Stand läuft nur zur Probe, bis dahin ist jede Paketaktion gesperrt */ Probe }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Posten {
    pub name: String,
    #[serde(default)]
    pub alt: String,
    #[serde(default)]
    pub neu: String,
    #[serde(default)]
    pub groesse: u64,
    #[serde(default)]
    pub herkunft: String,
}

/// Was ein Auftrag tun würde (vorher simuliert)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub neu: Vec<Posten>,
    pub hoch: Vec<Posten>,
    pub weg: Vec<Posten>,
    /// Zurückgehalten, zum Beispiel gestaffelte Updates von Debian
    pub zurueck: Vec<String>,
    /// Entfernungen, die der Dienst ablehnt
    pub geschuetzt: Vec<String>,
    pub laden: u64,
    pub belegt: i64,
    /// Vorher wird ein unterbrochener Vorgang fertiggestellt
    pub unterbrochen: bool,
    pub neustart: Vec<String>,
    /// Kommt nach dem Update als neuer Ersatzkernel dazu
    #[serde(default)]
    pub reserve: Vec<Posten>,
}
impl Plan {
    pub fn leer(&self) -> bool { self.neu.is_empty() && self.hoch.is_empty() && self.weg.is_empty() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Schritt { #[default] Ruhe, Warten, Reparieren, Quellen, Pruefen, Laden, Einrichten }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ergebnis {
    pub gut: bool,
    pub grund: Option<Grund>,
    /// Letzte Zeilen von apt, unübersetzt
    #[serde(default)]
    pub einzelheiten: String,
    /// Quellen, die nicht erreichbar waren
    #[serde(default)]
    pub quellen: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stand {
    /// Zählt je Auftrag hoch, damit das Fenster Meldungen zuordnen kann
    pub nummer: u64,
    pub art: Option<Art>,
    pub schritt: Schritt,
    pub anteil: Option<f32>,
    pub paket: String,
    pub abbrechbar: bool,
    pub ergebnis: Option<Ergebnis>,
}
impl Stand {
    pub fn laeuft(&self) -> bool { self.art.is_some() && self.ergebnis.is_none() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_erkennen() {
        let z = |u: &str, o: &str| format!("36 47 0:31 / /run rw shared:13 - tmpfs tmpfs rw\n47 1 0:37 {u} {o} rw,noatime shared:1 - btrfs /dev/nvme0n1p3 rw,subvol={u}\n");
        assert!(probe_in(&z("/@stand-3", "/"))); assert!(!probe_in(&z("/@", "/")) && !probe_in(&z("/@stand-3", "/mnt")) && !probe_in("47 1 8:2 / / rw - ext4 /dev/sda2 rw") && !probe_in(""));
    }
    #[test]
    fn nur_feste_auftraege() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pruefen(Art::Installieren, &n(&["vlc"])), Ok(()));
        assert_eq!(pruefen(Art::Installieren, &n(&[])), Err(Grund::Ungueltig));
        assert_eq!(pruefen(Art::Installieren, &n(&["vlc", "-o"])), Err(Grund::Ungueltig));
        assert_eq!(pruefen(Art::Claude, &n(&["vlc"])), Err(Grund::Ungueltig));
        assert_eq!(pruefen(Art::Aktualisieren, &n(&[])), Ok(()));
        assert_eq!(pruefen(Art::Installieren, &vec!["vlc".to_string(); 65]), Err(Grund::Ungueltig));
        assert_eq!(pruefen(Art::Datei, &n(&["vlc"])), Err(Grund::Ungueltig));
        assert!(Art::aus("datei").is_none() && Art::aus("sh -c x").is_none() && Art::aus("claude") == Some(Art::Claude) && Art::aus("claude-code").is_none());
    }
}
