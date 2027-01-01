// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Helligkeit sofort am Monitor. Ohne HDR regelt KWin einen Monitor am Kabel über PowerDevil, und der wartet nach jeder Änderung eine
//! volle Sekunde (fest eingebaut): Der Regler wirkt zäh, beim Halten der Taste ändert sich gar nichts. Darum geht derselbe Wert hier
//! gleich zum Monitor. PowerDevil liest eine Sekunde später nach, findet ihn schon vor und schreibt nichts mehr; klappt es hier nicht,
//! stellt er ihn wie bisher ein. Bei HDR rechnet KWin die Helligkeit selbst, dann bleibt der Monitor in Ruhe.
use kern::ddc::{self, Monitor};
use std::{collections::HashMap, process::{Command, Stdio}, sync::mpsc, time::{Duration, Instant}};

/// Zwischen zwei Werten an denselben Monitor: flüssig genug fürs Auge, schonend für seinen Speicher
const ABSTAND: Duration = Duration::from_millis(90);
struct Kabel { edid: Vec<u8>, monitor: Option<Monitor>, max: u16, zuletzt: Option<u16>, fehler: u8, wann: Instant }
impl Kabel {
    fn neu(anschluss: &str, edid: Vec<u8>) -> Self {
        let m = Monitor::finden(anschluss).and_then(|m| m.lesen(ddc::HELLIGKEIT).map(|w| (m, w))); let (monitor, max, zuletzt) = match m { Some((m, (w, max))) => (Some(m), max, Some(w)), None => (None, 0, None) }; Self { edid, monitor, max, zuletzt, fehler: 0, wann: Instant::now() }
    }
    /// `true`, wenn etwas zum Monitor ging
    fn stellen(&mut self, hell: f64) -> bool {
        let Some(m) = &self.monitor else { return false }; let w = zielwert(hell, self.max); if self.zuletzt == Some(w) { return false }
        std::thread::sleep(ABSTAND.saturating_sub(self.wann.elapsed())); self.wann = Instant::now(); let r = m.setzen(ddc::HELLIGKEIT, w);
        match r { Ok(()) => { self.zuletzt = Some(w); self.fehler = 0 } Err(e) => { self.fehler += 1; if self.fehler == 3 { eprintln!("Monitor am Kabel: {e}"); self.monitor = None } } } true
    }
}
/// Genau wie KWin und PowerDevil rechnen, sonst stellten sie danach auf einen anderen Wert um
fn zielwert(hell: f64, max: u16) -> u16 { (hell.clamp(0.0, 1.0) * max as f64).round() as u16 }
/// Bildschirme, deren Helligkeit KWin gerade am Monitor regelt: DDC/CI festgestellt und erlaubt, kein HDR
fn am_kabel(j: &serde_json::Value) -> Vec<(String, f64)> {
    j["outputs"].as_array().into_iter().flatten().filter(|o| o["enabled"] == true && o["ddcCiAllowed"] == true && o["hdr"] != true).filter_map(|o| Some((o["name"].as_str()?.to_string(), o["brightness"].as_f64()?))).collect()
}
fn fragen(kd: &str) -> Vec<(String, f64)> { Command::new(kd).arg("-j").stdin(Stdio::null()).stderr(Stdio::null()).output().ok().and_then(|a| serde_json::from_slice(&a.stdout).ok()).map(|j| am_kabel(&j)).unwrap_or_default() }

/// Jeder Anstoss heisst: Die Helligkeit hat sich eben geändert. Danach nachführen, bis sie steht
pub fn beginnen() -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>(); std::thread::Builder::new().name("kabel".into()).spawn(move || laufen(rx)).map_err(|e| eprintln!("Monitor am Kabel: {e}")).ok(); tx
}
fn laufen(rx: mpsc::Receiver<()>) {
    let kd = kwinwahl::kscreen_doctor(std::env::var_os("SUISSETUX_KWIN")); let mut kabel: HashMap<String, Kabel> = HashMap::new();
    while rx.recv().is_ok() {
        // PowerDevil meldet einen Wert, bevor KWin ihn hat: darum mehrmals nachsehen
        let mut ruhig = 0; while ruhig < 5 {
            let mut etwas = rx.try_iter().count() > 0;
            for (n, hell) in fragen(&kd) {
                let Some(e) = ddc::edid(&n) else { continue }; if kabel.get(&n).is_none_or(|k| k.edid != e) { kabel.insert(n.clone(), Kabel::neu(&n, e)); }
                if let Some(k) = kabel.get_mut(&n) { etwas |= k.stellen(hell) }
            }
            if etwas { ruhig = 0 } else { ruhig += 1; std::thread::sleep(Duration::from_millis(30)) }
        }
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn nur_wo_kwin_den_monitor_regelt() {
        let j = serde_json::json!({"outputs": [{"name": "DP-1", "enabled": true, "brightness": 0.7, "ddcCiAllowed": true, "hdr": false}, {"name": "DP-2", "enabled": true, "brightness": 0.5, "ddcCiAllowed": true, "hdr": true}, {"name": "DP-3", "enabled": true, "brightness": 0.5, "ddcCiAllowed": false}, {"name": "HDMI-A-1", "enabled": true, "brightness": 0.4}, {"name": "HDMI-A-2", "enabled": false, "brightness": 0.4, "ddcCiAllowed": true}, {"name": "DP-4", "enabled": true, "brightness": 1.0, "ddcCiAllowed": true}]});
        assert_eq!(am_kabel(&j), [("DP-1".to_string(), 0.7), ("DP-4".to_string(), 1.0)]); assert!(am_kabel(&serde_json::json!({})).is_empty());
    }
    #[test] fn wert_wie_kwin() { assert_eq!([(0.75, 100), (0.5, 255), (0.05, 100), (1.0, 80), (0.0, 100), (1.7, 100)].map(|(h, m)| zielwert(h, m)), [75, 128, 5, 80, 0, 100]); }
}
