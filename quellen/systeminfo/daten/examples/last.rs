// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Misst, was das Auslesen selbst kostet, ohne Fenster: `./bauen run --release -p systeminfo-daten --example last`
use daten::{messer::Werk, modell::Seite, wurzel::Wurzel};
use std::time::{Duration, Instant};
fn zeit() -> f64 { let t = std::fs::read_to_string("/proc/self/stat").unwrap(); let f: Vec<f64> = t.rsplit(')').next().unwrap().split_whitespace().skip(11).take(2).map(|x| x.parse().unwrap()).collect(); (f[0] + f[1]) / 100.0 }
fn speicher() -> String { std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default().lines().find(|z| z.starts_with("Pss:")).unwrap_or("").to_string() }
fn main() {
    let w = Werk::starten(Wurzel::default(), Seite::Uebersicht, false, false, |_| {}); let kerne = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64; let warte = |s: u64, an: bool| { let e = Instant::now() + Duration::from_secs(s); while Instant::now() < e { if an { w.gezeichnet() } std::thread::sleep(Duration::from_millis(500)) } }; warte(8, true);
    for s in Seite::ALLE { w.seite(s); warte(4, true); let a = zeit(); warte(10, true); println!("{:<12} {:.2} % eines Kerns, {:.3} % des Prozessors, {}", s.kennung(), (zeit() - a) * 10.0, (zeit() - a) * 10.0 / kerne, speicher()) }
    warte(5, false); let a = zeit(); warte(10, false); println!("ohne Fenster {:.2} % eines Kerns", (zeit() - a) * 10.0);
}
