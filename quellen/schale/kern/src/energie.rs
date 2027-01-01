// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Energie: was in PowerDevil eingestellt ist. Eine Stelle für die Einstellungen und die Taskleiste.
//! PowerDevil liest `powerdevilrc`; ohne Eintrag gelten seine Vorgaben (Version 6.6), darum stehen sie hier nochmals.
pub const DATEI: &str = "powerdevilrc";

/// Minuten ohne Eingabe, 0 = nie
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zeiten { pub dunkler: u32, pub aus: u32, pub standby: u32 }
impl Zeiten { /// Ist überhaupt etwas eingestellt, das man blockieren könnte?
    pub fn etwas(&self) -> bool { self.dunkler + self.aus + self.standby > 0 } }

/// Gruppen in der Datei; mit wenig Akku gilt dasselbe wie sonst mit Akku
pub fn gruppen(akku: bool) -> &'static [&'static str] { if akku { &["Battery", "LowBattery"] } else { &["AC"] } }
fn vorgabe(akku: bool) -> Zeiten { if akku { Zeiten { dunkler: 2, aus: 5, standby: 10 } } else { Zeiten { dunkler: 5, aus: 10, standby: 15 } } }

/// `w` liest `(Gruppe, Schlüssel)`; `schlaeft`: PowerDevil schickt den Rechner ab Werk schlafen (nicht in virtuellen Maschinen)
pub fn zeiten(akku: bool, schlaeft: bool, w: impl Fn(&str, &str) -> Option<String>) -> Zeiten {
    let (g, v) = (gruppen(akku)[0], vorgabe(akku)); let (a, s) = (format!("{g}][Display"), format!("{g}][SuspendAndShutdown"));
    let min = |u: &str, k: &str, sonst: u32| w(u, k).and_then(|s| s.trim().parse::<u32>().ok()).map_or(sonst, |s| s.div_ceil(60)); let nein = |k: &str| w(&a, k).as_deref() == Some("false");
    Zeiten { dunkler: if nein("DimDisplayWhenIdle") { 0 } else { min(&a, "DimDisplayIdleTimeoutSec", v.dunkler) }, aus: if nein("TurnOffDisplayWhenIdle") { 0 } else { min(&a, "TurnOffDisplayIdleTimeoutSec", v.aus) },
        standby: match w(&s, "AutoSuspendAction").as_deref() { Some("0") => 0, None if !schlaeft => 0, _ => min(&s, "AutoSuspendIdleTimeoutSec", v.standby) } }
}
/// Eigener Wert, sonst Vorgabe des Systems
pub fn lesen(gruppe: &str, k: &str) -> Option<String> { [crate::konfig_ordner(), "/etc/xdg".into()].iter().find_map(|o| std::fs::read_to_string(o.join(DATEI)).ok().and_then(|t| crate::ini::lesen(&t, gruppe, k).map(str::to_string))) }

/// Farbe des Energiebalkens passend zum Stand
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fuellung { Gut, Mittel, Knapp }
pub fn fuellung(prozent: u8) -> Fuellung { match prozent { 50.. => Fuellung::Gut, 20..50 => Fuellung::Mittel, _ => Fuellung::Knapp } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vorgaben() { let leer = |_: &str, _: &str| None; assert_eq!(zeiten(false, true, leer), Zeiten { dunkler: 5, aus: 10, standby: 15 }); assert_eq!(zeiten(true, false, leer), Zeiten { dunkler: 2, aus: 5, standby: 0 }) }
    #[test] fn eigene() {
        let t = "[AC][Display]\nTurnOffDisplayWhenIdle=false\nDimDisplayIdleTimeoutSec=90\n\n[AC][SuspendAndShutdown]\nAutoSuspendAction=1\nAutoSuspendIdleTimeoutSec=3600\n"; let w = |g: &str, k: &str| crate::ini::lesen(t, g, k).map(Into::into);
        assert_eq!(zeiten(false, false, w), Zeiten { dunkler: 2, aus: 0, standby: 60 }); assert_eq!(zeiten(true, false, w), Zeiten { dunkler: 2, aus: 5, standby: 0 });
        let nie = "[AC][Display]\nTurnOffDisplayWhenIdle=false\nDimDisplayWhenIdle=false\n[AC][SuspendAndShutdown]\nAutoSuspendAction=0\n"; assert!(!zeiten(false, true, |g, k| crate::ini::lesen(nie, g, k).map(Into::into)).etwas());
        // Unsinn in der Datei: Vorgabe statt Absturz
        assert_eq!(zeiten(false, true, |_, k| k.ends_with("Sec").then(|| "abc".into())), Zeiten { dunkler: 5, aus: 10, standby: 15 });
    }
    #[test] fn balken() { assert_eq!([100, 50, 49, 20, 19, 0].map(fuellung), [Fuellung::Gut, Fuellung::Gut, Fuellung::Mittel, Fuellung::Mittel, Fuellung::Knapp, Fuellung::Knapp]) }
}
