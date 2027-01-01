// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppArmor und Antivirenprogramme erkennen. Nur lesend: Hier wird nichts geändert, nichts verschickt, keine Lizenz gelesen.
//!
//! Drei Schritte: `roh` liest, was nur root sieht (Zahl der AppArmor-Profile, wer Dateien beim Öffnen prüft). `erkennen`
//! verbindet das mit der Paketdatenbank, den Startdateien und der Liste bekannter Programme (`liste`). `bus` fragt systemd
//! nach dem Stand der Dienste und meldet Änderungen, ohne dauernd nachzusehen.
//!
//! Für andere Programme: `/usr/lib/suissetux/schutzstand` gibt den `Bericht` als JSON aus.
#![forbid(unsafe_code)]
#[cfg(feature = "bus")]
pub mod bus;
pub mod erkennen;
pub mod liste;
pub mod pakete;
pub mod roh;
pub mod startdateien;
#[cfg(feature = "waechter")]
pub mod waechter;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Fassung des JSON. Neue Felder dürfen dazukommen, ohne dass sie steigt; ändert ein Feld seinen Sinn, steigt sie
pub const FASSUNG: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lage { Aktiv, Eingeschraenkt, Aus, #[default] Unbekannt }
/// Warum AppArmor nicht ganz aktiv ist
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grund {
    #[default] Keiner,
    /// Der Kernel hat es ausgeschaltet (Startoption)
    Kernel,
    /// Eingeschaltet, aber es sind keine Regeln geladen
    KeineRegeln,
    /// Regeln melden nur und halten nichts auf
    NurMeldung,
    /// Der Dienst, der die Regeln lädt, ist gescheitert oder ausgeschaltet: Es fehlen vielleicht welche
    Dienst,
    /// Der Dienst mit den Rechten dafür hat nicht geantwortet
    NichtLesbar,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Apparmor { pub lage: Lage, pub grund: Grund, pub durchgesetzt: u32, pub nur_melden: u32 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stand { Aktiv, NichtAktiv, #[default] Unbekannt }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Echtzeit {
    /// Der Kernel wartet beim Öffnen einer Datei auf das Ja dieses Programms
    Blockiert,
    /// Es erfährt von geöffneten Dateien, hält sie aber nicht an
    Meldet,
    /// Sein Kernmodul ist geladen. Ob der Schutz darin eingeschaltet ist, zeigt nur das Programm selbst
    Geladen,
    Aus,
    #[default] Unbekannt,
}
impl Echtzeit { /// Nachweislich in Betrieb
    pub fn an(self) -> bool { matches!(self, Self::Blockiert | Self::Meldet) } }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Programm {
    /// Feste Kennung, zum Beispiel „clamav“; bei unbekannten Programmen „fremd-<name>“
    pub kennung: String,
    pub name: String,
    /// `false`: nicht in der Liste, am Verhalten oder an seiner Beschreibung erkannt
    pub bekannt: bool,
    pub stand: Stand,
    pub echtzeit: Echtzeit,
    /// Der Echtzeitschutz gilt nur für einzelne Ordner, nicht für ein ganzes Laufwerk
    pub nur_ordner: bool,
    /// Stand der Virenliste in Sekunden seit 1970; `None`: nicht feststellbar
    pub liste: Option<i64>,
    /// Startdatei der Oberfläche (ohne .desktop)
    pub oeffnen: Option<String>,
    /// Symbol aus der Startdatei des Programms: Name oder Pfad. `None`: neutrales Schild zeigen
    pub symbol: Option<String>,
    /// Dienste, auf die es ankommt
    pub dienste: Vec<String>,
}

/// Alles zusammen, so steht es im JSON
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bericht {
    pub fassung: u32,
    /// `false`: Der Teil mit Rechten fehlt. Unbekannte Programme und der Echtzeitschutz sind dann nicht sicher feststellbar
    pub vollstaendig: bool,
    pub apparmor: Apparmor,
    pub programme: Vec<Programm>,
}

/// Wurzel des Dateisystems, in Prüfungen ein nachgebauter Ordner
#[derive(Clone, Debug)]
pub struct Wurzel(PathBuf);
impl Default for Wurzel { fn default() -> Self { Self("/".into()) } }
impl Wurzel {
    pub fn neu(p: &Path) -> Self { Self(p.into()) }
    /// Das wirkliche System, kein nachgebauter Baum
    pub fn echt(&self) -> bool { self.0 == Path::new("/") }
    pub fn p(&self, absolut: &str) -> PathBuf { self.0.join(absolut.trim_start_matches('/')) }
    pub fn gibt(&self, absolut: &str) -> bool { self.p(absolut).symlink_metadata().is_ok() }
    /// Höchstens `grenze` Bytes; ungültige Zeichen werden ersetzt
    pub fn text(&self, absolut: &str, grenze: u64) -> Option<String> { lesen(&self.p(absolut), grenze) }
}
pub(crate) fn lesen(p: &Path, grenze: u64) -> Option<String> {
    use std::io::Read;
    let mut b = vec![]; std::fs::File::open(p).ok()?.take(grenze).read_to_end(&mut b).ok()?; Some(String::from_utf8_lossy(&b).into_owned())
}
/// Fremder Text für die Anzeige: ohne Steuerzeichen, höchstens `n` Zeichen
pub fn sauber(s: &str, n: usize) -> String {
    // Auch unsichtbare Zeichen, die die Schreibrichtung drehen, gehören in keinen Namen
    let s: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')).collect();
    let s = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "); if s.chars().count() <= n { s } else { s.chars().take(n.saturating_sub(1)).collect::<String>().trim_end().to_string() + "…" }
}
