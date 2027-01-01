// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zahlen, Grössen und Daten in der Sprache der Oberfläche. Komma als Dezimalzeichen, ausser auf Englisch.
use crate::texte::{t, tf};
use chrono::Datelike;
use kern::sprache::{Sprache, aktuell};

fn englisch() -> bool { aktuell() == Sprache::En }
/// Feste Zahl von Stellen nach dem Komma
pub fn zahl(x: f64, stellen: usize) -> String { let s = format!("{x:.stellen$}"); let s = if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { s.trim_start_matches('-').to_string() } else { s }; if englisch() { s } else { s.replace('.', ",") } }
/// Wie `zahl`, ohne Nullen am Ende
pub fn knapp(x: f64, stellen: usize) -> String { let s = zahl(x, stellen); if s.contains([',', '.']) { s.trim_end_matches('0').trim_end_matches([',', '.']).to_string() } else { s } }
fn stellen(x: f64) -> usize { if x < 9.995 { 2 } else if x < 99.95 { 1 } else { 0 } }
/// Laufwerke zählen in Tausendern wie auf der Packung
pub fn platz(b: u64) -> String { let b = b as f64; let (w, e) = if b >= 999.5e9 { (b / 1e12, "TB") } else if b >= 999.5e6 { (b / 1e9, "GB") } else if b >= 999.5e3 { (b / 1e6, "MB") } else { (b / 1e3, "kB") }; format!("{} {e}", knapp(w, if e == "TB" { stellen(w) } else { stellen(w).min(1) })) }
/// Arbeits- und Grafikspeicher zählt in 1024er-Schritten, wie überall bei Speichermodulen
pub fn speicher(b: u64) -> String { let g = b as f64 / (1u64 << 30) as f64; if g >= 1023.5 { format!("{} TB", knapp(g / 1024.0, 1)) } else if g >= 0.9995 { format!("{} GB", knapp(g, 1)) } else { format!("{} MB", zahl(b as f64 / (1u64 << 20) as f64, 0)) } }
/// „1,7 von 8 GB“; die Einheit steht nur dann zweimal, wenn sie verschieden ist
pub fn speicher_von(a: u64, b: u64) -> String { let (x, y) = (if a == 0 { "0".to_string() } else { speicher(a) }, speicher(b)); let x = match (x.split_once(' '), y.split_once(' ')) { (Some((z, e)), Some((_, f))) if e == f => z.to_string(), _ => x }; tf("{a} von {b}", &[("{a}", &x), ("{b}", &y)]) }
/// Bits je Sekunde
pub fn tempo(bit: f64) -> String { if bit >= 999.5e6 { format!("{} Gb/s", zahl(bit / 1e9, 2)) } else if bit >= 9.95e6 { format!("{} Mb/s", zahl(bit / 1e6, 0)) } else if bit >= 1e5 { format!("{} Mb/s", zahl(bit / 1e6, 1)) } else { format!("{} kb/s", zahl(bit / 1e3, 0)) } }
/// Anschlusstempo in Mb/s, ohne Nachkommastellen, die nichts sagen
pub fn leitung(mbit: f64) -> String { if mbit >= 1000.0 { format!("{} Gb/s", knapp(mbit / 1000.0, 1)) } else { format!("{} Mb/s", knapp(mbit, 1)) } }
pub fn grad(c: f32) -> String { format!("{} °C", zahl(c as f64, 0)) }
pub fn prozent(p: f32) -> String { format!("{} %", zahl(p as f64, 0)) }
pub fn takt(mhz: u32) -> String { if mhz >= 1000 { format!("{} GHz", zahl(mhz as f64 / 1000.0, 2)) } else { format!("{mhz} MHz") } }
/// „4,41 von 5,76 GHz“; ohne bekannte Obergrenze nur der Takt
pub fn takt_von(mhz: u32, max: Option<u32>) -> String { match max.filter(|m| *m >= mhz && *m > 0) { Some(m) if m >= 1000 && mhz >= 1000 => tf("{a} von {b}", &[("{a}", &zahl(mhz as f64 / 1000.0, 2)), ("{b}", &takt(m))]), Some(m) => tf("{a} von {b}", &[("{a}", &if m >= 1000 { takt(mhz) } else { mhz.to_string() }), ("{b}", &takt(m))]), None => takt(mhz) } }
pub fn volt(v: f32) -> String { format!("{} V", zahl(v as f64, 2)) }
/// Zwischenspeicher des Prozessors: „1,25 MB“
pub fn cache(kb: u64) -> String { if kb >= 1024 { format!("{} MB", knapp(kb as f64 / 1024.0, 2)) } else { format!("{kb} KB") } }
/// Grosse Zahl mit Tausendertrennung wie in der Schweiz: „14’827“
pub fn anzahl(n: u64) -> String { let s = n.to_string(); let t = match aktuell() { Sprache::En => ',', Sprache::Fr => '\u{202f}', _ => '’' }; if s.len() < 5 { return s } let mut r = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { r.push(t) } r.push(c) } r }
pub fn dauer(sek: u64) -> String { let (d, h, m) = (sek / 86400, sek / 3600 % 24, sek / 60 % 60); if d > 0 { tf("{a} Tg. {b} Std.", &[("{a}", &d.to_string()), ("{b}", &h.to_string())]) } else if h > 0 { tf("{a} Std. {b} Min.", &[("{a}", &h.to_string()), ("{b}", &m.to_string())]) } else { tf("{a} Min.", &[("{a}", &m.to_string())]) } }
const MONATE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/// „27. Dezember 2026“
pub fn datum(d: chrono::NaiveDate) -> String { let m = t(MONATE[d.month0() as usize]); match aktuell() { Sprache::De => format!("{}. {m} {}", d.day(), d.year()), Sprache::Fr if d.day() == 1 => format!("1er {m} {}", d.year()), Sprache::It if d.day() == 1 => format!("1º {m} {}", d.year()), _ => format!("{} {m} {}", d.day(), d.year()) } }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn takte() { assert_eq!([takt_von(4410, Some(5756)), takt_von(180, Some(3090)), takt_von(300, Some(800)), takt_von(6000, Some(5756)), takt_von(405, None)], ["4,41 von 5,76 GHz", "180 MHz von 3,09 GHz", "300 von 800 MHz", "6,00 GHz", "405 MHz"]); assert_eq!([anzahl(642), anzahl(2211), anzahl(14827), anzahl(1234567)], ["642", "2211", "14’827", "1’234’567"]); assert_eq!((cache(1280), cache(512), volt(1.216)), ("1,25 MB".into(), "512 KB".into(), "1,22 V".into())) }
    #[test] fn groessen() {
        assert_eq!([platz(2_000_398_934_016), platz(1_260_000_000_000), platz(742_300_000_000), platz(18_200_000_000), platz(7_140_000_000), platz(536_870_912), platz(5_900_000_000_000), platz(0)], ["2 TB", "1,26 TB", "742 GB", "18,2 GB", "7,1 GB", "537 MB", "5,9 TB", "0 kB"]);
        assert_eq!([speicher(48 << 30), speicher(28_883_000_000), speicher(512 << 20), speicher(1 << 40)], ["48 GB", "26,9 GB", "512 MB", "1 TB"]);
        assert_eq!([tempo(337e6), tempo(2.41e9), tempo(3.2e6), tempo(900.0), leitung(2500.0), leitung(480.0), leitung(1.5)], ["337 Mb/s", "2,41 Gb/s", "3,2 Mb/s", "1 kb/s", "2,5 Gb/s", "480 Mb/s", "1,5 Mb/s"]);
        assert_eq!([takt(5420), takt(800), grad(-0.2), prozent(20.4)], ["5,42 GHz", "800 MHz", "0 °C", "20 %"]); assert_eq!([dauer(11520), dauer(59), dauer(200_000)], ["3 Std. 12 Min.", "0 Min.", "2 Tg. 7 Std."]); assert_eq!(datum(chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap()), "27. Dezember 2026");
    }
}
