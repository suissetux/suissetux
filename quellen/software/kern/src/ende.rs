// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Updates beim Ausschalten oder Neustarten: was die Desktop-Oberfläche vorher fragt, der Dienst unterwegs macht und nach der nächsten Anmeldung berichtet
use crate::dauer::Teile;
use serde::{Deserialize, Serialize};

/// Von der Desktop-Oberfläche über den Dienst an `suissetux-ende`
pub const AUFTRAG: &str = "/run/suissetux-software/ende.json";
/// Wie es ausging. Die Desktop-Oberfläche meldet es nach der nächsten Anmeldung
pub const BERICHT: &str = "/var/lib/suissetux-software/ende.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Auftrag { pub uid: u32, pub sprache: String }
/// `probleme`: was liegen blieb, `system`, `apps` oder `firmware`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bericht { pub wann: u64, pub uid: u32, pub zahl: usize, pub sekunden: u64, pub probleme: Vec<String> }

/// Was unter „Updates“ wartet (`suisoftware --stand`)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vorschau { pub zahl: usize, pub namen: Vec<String>, pub neustart: bool,
    /// Lässt sich ohne weitere Rückfrage alles einspielen? Nein, wenn dafür etwas entfernt würde oder ein Stand zur Probe läuft
    pub sofort: bool,
    /// Bytes, und dasselbe in Worten („412 MB“)
    pub laden: u64, pub umfang: String,
    /// Geschätzte Sekunden, und dasselbe in Worten („etwa 3 Minuten“)
    pub sekunden: u64, pub dauer: String, pub teile: Teile,
    /// Nach der Firmware fragt der Computer vielleicht einmal nach dem Passwort für die Verschlüsselung
    pub passwort: bool,
    /// Es wartet nur Firmware: Die gibt es bloss am Netzteil
    pub nur_firmware: bool }

/// Anteil am Ganzen (0 bis 1) und Sekunden, die noch fehlen. `anteil`: Fortschritt im Abschnitt `jetzt`, soweit bekannt; `seit`: Sekunden in diesem Abschnitt.
/// apt zählt Schritte, nicht Zeit: Ein Startabbild ist ein einziger Schritt und dauert am längsten. Darum zählt die verstrichene Zeit mit.
pub fn fortschritt(t: &Teile, jetzt: usize, anteil: Option<f32>, seit: f64) -> (f64, f64) {
    let v = [t.laden, t.system, t.flatpak, t.appimage, t.firmware].map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 }); let summe = v.iter().sum::<f64>().max(1.0); if jetzt >= v.len() { return (1.0, 0.0) }
    let soll = v[jetzt].max(1.0); let zeit = (seit / soll).clamp(0.0, 0.97); let a = anteil.map_or(zeit * 0.9, |a| (a as f64 + zeit) / 2.0).clamp(0.0, 1.0);
    let hier = match anteil.map(f64::from) { Some(a) if a > 0.15 && seit > 3.0 => (seit * (1.0 - a) / a + soll * (1.0 - zeit)) / 2.0, Some(a) => soll * (1.0 - a.min(zeit)), None => soll * (1.0 - zeit) };
    (((v[..jetzt].iter().sum::<f64>() + v[jetzt] * a) / summe).clamp(0.0, 1.0), v[jetzt + 1..].iter().sum::<f64>() + hier)
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: Teile = Teile { laden: 10.0, system: 60.0, flatpak: 20.0, appimage: 0.0, firmware: 10.0 };
    #[test] fn balken_und_rest() {
        assert_eq!(fortschritt(&T, 0, Some(0.0), 0.0), (0.0, 100.0)); let (a, r) = fortschritt(&T, 1, Some(0.5), 30.0); assert!((a - 0.4).abs() < 1e-6 && (r - 60.0).abs() < 1e-6, "{a} {r}");
        // Dauert es länger als geschätzt, wächst der Rest mit, statt bei null zu stehen
        let (a, r) = fortschritt(&T, 1, Some(0.5), 120.0); assert!(a < 0.7 && r > 80.0, "{a} {r}"); assert_eq!(fortschritt(&T, 5, None, 0.0), (1.0, 0.0)); let (a, r) = fortschritt(&Teile::default(), 1, None, 5.0); assert!((0.0..=1.0).contains(&a) && r.is_finite());
        let mut vorher = 0.0; for s in 0..60 { let (a, _) = fortschritt(&T, 1, Some(s as f32 / 60.0), s as f64); assert!(a >= vorher); vorher = a }
    }
}
