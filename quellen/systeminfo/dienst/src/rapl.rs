// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Stromverbrauch des Prozessors aus den Energiezählern (RAPL). Die Zähler sind mit Absicht nur für root lesbar (CVE-2020-8694).
//! Darum gibt es hier nie einen Zählerstand, sondern nur das Mittel über mindestens eine Sekunde, auf ganze Watt gerundet.
use crate::Verbrauch;
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

pub const FENSTER: Duration = Duration::from_secs(1);
struct Zaehler { datei: PathBuf, grenze: u64, speicher: bool }
pub struct Rapl { zaehler: Vec<Zaehler>, alt: Option<(Instant, Vec<u64>)>, wert: Verbrauch }

fn zahl(p: &Path) -> Option<u64> { std::fs::read_to_string(p).ok()?.trim().parse().ok() }
impl Rapl {
    /// `basis`: sonst `/sys/class/powercap`
    pub fn neu(basis: &Path) -> Self {
        let mut zaehler: Vec<Zaehler> = std::fs::read_dir(basis).into_iter().flatten().flatten().filter_map(|e| {
            // intel-rapl:0 ist der ganze Prozessor (auch bei AMD), intel-rapl:0:2 ein Teil davon
            let n = e.file_name().to_string_lossy().into_owned(); let teil = n.strip_prefix("intel-rapl:")?.matches(':').count(); let art = std::fs::read_to_string(e.path().join("name")).ok()?; let art = art.trim();
            let speicher = teil == 1 && art == "dram"; if !(teil == 0 && art.starts_with("package") || speicher) { return None }
            Some(Zaehler { datei: e.path().join("energy_uj"), grenze: zahl(&e.path().join("max_energy_range_uj")).unwrap_or(0), speicher })
        }).collect();
        zaehler.retain(|z| zahl(&z.datei).is_some()); Self { zaehler, alt: None, wert: Verbrauch::default() }
    }
    fn stand(&self) -> Vec<u64> { self.zaehler.iter().map(|z| zahl(&z.datei).unwrap_or(0)).collect() }
    /// So lange muss vor der nächsten Messung noch gewartet werden; `None`: Es gibt schon einen gültigen Wert
    pub fn beginnen(&mut self, jetzt: Instant) -> Option<Duration> {
        if self.zaehler.is_empty() { return None }
        // Nach einer Pause gälte das Mittel über die ganze Pause: neu anfangen
        if self.alt.as_ref().is_none_or(|a| jetzt.duration_since(a.0) > Duration::from_secs(5)) { self.alt = Some((jetzt, self.stand())); self.wert = Verbrauch::default(); return Some(FENSTER) } None
    }
    pub fn messen(&mut self, jetzt: Instant) -> Verbrauch {
        let Some((seit, alt)) = &self.alt else { return self.wert }; let dt = jetzt.duration_since(*seit); if dt < FENSTER { return self.wert }
        let neu = self.stand(); let mut summe = [None::<f64>; 2];
        for ((z, a), n) in self.zaehler.iter().zip(alt).zip(&neu) {
            // Der Zähler fängt nach seiner Grenze wieder bei null an
            let d = if n >= a { n - a } else if z.grenze > *a { z.grenze - a + n } else { continue }; let s = &mut summe[z.speicher as usize]; *s = Some(s.unwrap_or(0.0) + d as f64 / 1e6 / dt.as_secs_f64());
        }
        // Mehr als 2000 Watt misst kein PC: Dann ist der Zähler zurückgesetzt worden
        let watt = |w: Option<f64>| w.filter(|w| *w < 2000.0).map_or(-1, |w| w.round() as i32); self.wert = Verbrauch { prozessor: watt(summe[0]), speicher: watt(summe[1]) }; self.alt = Some((jetzt, neu)); self.wert
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("sui-rapl-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&o); o }
    fn setzen(o: &Path, teil: &str, name: &str, uj: &str) { let p = o.join(teil); std::fs::create_dir_all(&p).unwrap(); std::fs::write(p.join("name"), name).unwrap(); std::fs::write(p.join("max_energy_range_uj"), "1000000000").unwrap(); std::fs::write(p.join("energy_uj"), uj).unwrap() }
    #[test] fn mittel_in_ganzen_watt() {
        let o = ordner("a"); setzen(&o, "intel-rapl:0", "package-0\n", "990000000\n"); setzen(&o, "intel-rapl:0:0", "core\n", "5\n"); setzen(&o, "intel-rapl:0:2", "dram\n", "100\n"); let mut r = Rapl::neu(&o); let t = Instant::now();
        assert_eq!(r.beginnen(t), Some(FENSTER)); assert_eq!(r.messen(t + Duration::from_millis(400)), Verbrauch::default(), "zu früh");
        // 10 J bis zur Grenze und 57,4 J danach in einer Sekunde
        setzen(&o, "intel-rapl:0", "package-0", "57400000"); setzen(&o, "intel-rapl:0:2", "dram", "4600100"); assert_eq!(r.beginnen(t + FENSTER), None); assert_eq!(r.messen(t + FENSTER), Verbrauch { prozessor: 67, speicher: 5 });
        setzen(&o, "intel-rapl:0", "package-0", "97400000"); assert_eq!(r.messen(t + FENSTER + Duration::from_millis(300)).prozessor, 67, "innerhalb der Sekunde bleibt der alte Wert"); assert_eq!(r.beginnen(t + Duration::from_secs(20)), Some(FENSTER)); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn ohne_zaehler() {
        let mut r = Rapl::neu(Path::new("/gibt/es/nicht")); assert_eq!(r.beginnen(Instant::now()), None); assert_eq!(r.messen(Instant::now()), Verbrauch::default());
        let o = ordner("b"); setzen(&o, "intel-rapl:0", "package-0", "quatsch"); assert_eq!(Rapl::neu(&o).beginnen(Instant::now()), None); std::fs::remove_dir_all(o).unwrap();
    }
}
