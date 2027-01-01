// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Temperatur- und Lüfterfühler unter `/sys/class/hwmon`
use crate::wurzel::Wurzel;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fuehler { pub ort: String, pub name: String }
/// Alle Fühlerchips mit ihrem Namen; die Nummern ändern sich von Start zu Start
pub fn chips(w: &Wurzel) -> Vec<Fuehler> { w.ordner("/sys/class/hwmon").into_iter().filter_map(|n| { let ort = format!("/sys/class/hwmon/{n}"); Some(Fuehler { name: w.text(&format!("{ort}/name"))?, ort }) }).collect() }
/// Tausendstel Grad; Unsinn (abgezogene Fühler melden gern -128 oder 255) zählt nicht
pub fn grad(w: &Wurzel, datei: &str) -> Option<f32> { let v: i64 = w.zahl(datei)?; (-40_000..=150_000).contains(&v).then_some(v as f32 / 1000.0) }
/// Volt aus Millivolt; was kein PC-Fühler sinnvoll messen kann, zählt nicht
pub fn volt(w: &Wurzel, datei: &str) -> Option<f32> { let v: i64 = w.zahl(datei)?; (150..=60_000).contains(&v).then_some(v as f32 / 1000.0) }
/// Fühlerchips von Nuvoton messen die Kernspannung, die 3,3-Volt-Leitung und die BIOS-Batterie immer an denselben Eingängen
pub fn nuvoton(c: &Fuehler) -> bool { c.name.strip_prefix("nct6").is_some_and(|r| r.starts_with('7')) }
/// Wo die Kernspannung des Prozessors steht
pub fn kernspannung(w: &Wurzel) -> Option<String> {
    let c = chips(w); c.iter().find_map(|c| mit_namen(w, &c.ort, "in", &["SVI2_Core", "SVI3_Core", "Vcore", "CPU Core Voltage", "CPU Core", "CPU VCore", "VDDCR_CPU"]))
        .or_else(|| c.iter().filter(|c| nuvoton(c)).map(|c| format!("{}/in0_input", c.ort)).find(|d| w.gibt(d)))
}
/// Eingang mit dieser Beschriftung, etwa („temp“, „Tctl“); die Reihenfolge der Namen zählt
pub fn mit_namen(w: &Wurzel, ort: &str, art: &str, namen: &[&str]) -> Option<String> {
    let alle: Vec<(String, String)> = w.ordner(ort).into_iter().filter_map(|n| { let k = n.strip_suffix("_label")?; k.starts_with(art).then(|| Some((format!("{ort}/{k}_input"), w.text(&format!("{ort}/{n}"))?)))? }).collect();
    namen.iter().find_map(|g| alle.iter().find(|(_, n)| n.eq_ignore_ascii_case(g)).map(|(d, _)| d.clone()))
}
/// Fühlerchip im Ordner eines Geräts: `…/hwmon/hwmon3` oder bei NVMe `…/hwmon1`
pub fn von_geraet(w: &Wurzel, geraet: &str) -> Option<String> {
    let in_hwmon = w.ordner(&format!("{geraet}/hwmon")).into_iter().find(|n| n.starts_with("hwmon")).map(|n| format!("{geraet}/hwmon/{n}")); in_hwmon.or_else(|| w.ordner(geraet).into_iter().find(|n| n.starts_with("hwmon") && n.len() > 5).map(|n| format!("{geraet}/{n}")))
}
