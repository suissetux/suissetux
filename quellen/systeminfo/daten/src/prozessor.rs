// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Prozessor: feste Angaben aus /proc/cpuinfo und /sys, Auslastung aus /proc/stat
use crate::{format, hwmon, modell::{Fakt, Kopf, fakt}, text::{marke, sauber}, texte::{t, tf}, wurzel::Wurzel};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prozessor { pub name: String, pub hersteller: String, pub kerne: u32, pub threads: u32, pub sockel: u32, pub l1_kb: u64, pub l2_kb: u64, pub l3_kb: u64, pub basis_mhz: u32, pub max_mhz: u32, /// Treiber der Taktsteuerung, etwa „amd-pstate-epp“
    pub regler: String, pub mikrocode: String, /// x86-64-v2 bis v4
    pub stufe: u8, pub bauart: &'static str, pub virtuell: &'static str, pub virtuell_an: bool, pub x3d: Option<String> }

/// „AMD Ryzen 9 9900X3D 12-Core Processor“ wird „AMD Ryzen 9 9900X3D“
fn name(s: &str) -> String {
    let mut s = sauber(s, 100); for w in ["(R)", "(TM)", "(tm)", "(r)"] { s = s.replace(w, "") } if let Some(i) = s.find(" @ ") { s.truncate(i) }
    let w: Vec<&str> = s.split_whitespace().collect(); let mut ende = w.len();
    if let Some(i) = w.iter().position(|x| x.ends_with("-Core") && x.starts_with(|c: char| c.is_ascii_digit())) { ende = i } let w: Vec<&str> = w[..ende].iter().copied().filter(|x| !["CPU", "Processor", "processor"].contains(x)).collect(); w.join(" ")
}
fn stufe(flags: &BTreeSet<&str>) -> u8 {
    let alle = |v: &[&str]| v.iter().all(|f| flags.contains(f));
    if !alle(&["cx16", "lahf_lm", "popcnt", "sse4_1", "sse4_2", "ssse3"]) { 1 } else if !alle(&["avx", "avx2", "bmi1", "bmi2", "f16c", "fma", "abm", "movbe"]) { 2 } else if !alle(&["avx512f", "avx512bw", "avx512cd", "avx512dq", "avx512vl"]) { 3 } else { 4 }
}
/// Bauart nach Familie und Modell; nur was sicher ist
fn bauart(hersteller: &str, familie: u32, modell: u32) -> &'static str {
    if hersteller != "AuthenticAMD" { return "" }
    match (familie, modell) { (0x17, 0x00..=0x2f) => "Zen", (0x17, _) => "Zen 2", (0x19, 0x10..=0x1f | 0x60..=0x7f | 0xa0..=0xaf) => "Zen 4", (0x19, _) => "Zen 3", (0x1a, 0x00..=0x4f | 0x60..=0x7f) => "Zen 5", _ => "" }
}
pub fn lesen(w: &Wurzel) -> Prozessor {
    let info = w.datei("/proc/cpuinfo").unwrap_or_default(); let mut p = Prozessor::default(); let mut kerne = BTreeSet::new(); let mut sockel = BTreeSet::new(); let (mut familie, mut modell, mut paket) = (0, 0, String::new()); let mut flags = BTreeSet::new();
    for z in info.lines() {
        let Some((k, v)) = z.split_once(':') else { continue }; let v = v.trim();
        match k.trim() { "processor" => p.threads += 1, "model name" if p.name.is_empty() => p.name = name(v), "vendor_id" if p.hersteller.is_empty() => p.hersteller = v.into(), "cpu family" => familie = v.parse().unwrap_or(0), "model" => modell = v.parse().unwrap_or(0), "microcode" if p.mikrocode.is_empty() => p.mikrocode = sauber(v, 20), "physical id" => { paket = v.into(); sockel.insert(paket.clone()); } "core id" => { kerne.insert((paket.clone(), v.to_string())); } "flags" if flags.is_empty() => flags = v.split_whitespace().collect(), _ => {} }
    }
    p.kerne = kerne.len().max((p.threads > 0) as usize) as u32; p.sockel = sockel.len().max((p.threads > 0) as usize) as u32; p.bauart = bauart(&p.hersteller, familie, modell); if !flags.is_empty() { p.stufe = stufe(&flags) }
    p.virtuell = if flags.contains("svm") { "AMD-V" } else if flags.contains("vmx") { "VT-x" } else { "" }; p.virtuell_an = w.gibt("/dev/kvm");
    // Jeder Zwischenspeicher nur einmal, auch wenn ihn viele Kerne teilen
    let mut lager: BTreeMap<(u8, String, String), u64> = BTreeMap::new(); let b = "/sys/devices/system/cpu";
    for c in w.ordner(b).into_iter().filter(|n| n.strip_prefix("cpu").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))) {
        p.max_mhz = p.max_mhz.max(w.zahl::<u32>(&format!("{b}/{c}/cpufreq/cpuinfo_max_freq")).unwrap_or(0) / 1000); p.basis_mhz = p.basis_mhz.max(w.zahl::<u32>(&format!("{b}/{c}/cpufreq/base_frequency")).map(|k| k / 1000).or_else(|| w.zahl(&format!("{b}/{c}/acpi_cppc/nominal_freq"))).unwrap_or(0));
        for i in (0..5).map(|i| format!("{b}/{c}/cache/index{i}")) { let (Some(g), Some(wer)) = (w.text(&format!("{i}/size")), w.text(&format!("{i}/shared_cpu_list"))) else { continue }; let stufe = w.zahl::<u8>(&format!("{i}/level")).unwrap_or(if i.ends_with('3') { 3 } else { 0 }); let kb = if let Some(m) = g.strip_suffix('M') { m.parse::<u64>().unwrap_or(0).saturating_mul(1024) } else { g.trim_end_matches('K').parse().unwrap_or(0) }; lager.insert((stufe, w.text(&format!("{i}/type")).unwrap_or_default(), wer), kb); }
    }
    let summe = |s: u8| lager.iter().filter(|l| l.0.0 == s).fold(0, |a: u64, l| a.saturating_add(*l.1)); (p.l1_kb, p.l2_kb, p.l3_kb) = (summe(1), summe(2), summe(3)); p.regler = w.text(&format!("{b}/cpu0/cpufreq/scaling_driver")).map(|s| sauber(&s, 30)).unwrap_or_default(); p.x3d = x3d(w); p
}
/// Betriebsart der Prozessoren mit 3D-Cache, falls das UEFI sie anbietet
fn x3d(w: &Wurzel) -> Option<String> { let o = "/sys/bus/platform/drivers/amd_x3d_vcache"; w.ordner(o).into_iter().find_map(|n| w.text(&format!("{o}/{n}/amd_x3d_mode"))) }

impl Prozessor {
    pub fn kopf(&self) -> Kopf {
        let unter = if self.kerne > 0 { self.kerne_text() } else { String::new() };
        Kopf { art: "cpu", titel: if self.name.is_empty() { t("Prozessor").into() } else { self.name.clone() }, unter, marke: marke(&self.hersteller).or_else(|| marke(&self.name)) }
    }
    pub fn kerne_text(&self) -> String { tf("{k} Kerne, {t} Threads", &[("{k}", &self.kerne.to_string()), ("{t}", &self.threads.to_string())]) }
    /// Laufende Werte
    pub fn jetzt(&self, m: &Messung, laufzeit: String) -> Vec<Fakt> {
        let mut v = vec![fakt(t("Takt"), m.mhz.map_or_else(|| t("Nicht messbar").into(), |x| format::takt_von(x, Some(self.max_mhz))))]; if let Some(u) = m.volt { v.push(fakt(t("Spannung"), format::volt(u))) }
        if !m.modus.is_empty() { v.push(fakt(t("Energiemodus"), match m.modus.as_str() { "performance" => t("Leistung"), "balance_performance" | "default" => t("Ausgewogen"), "balance_power" => t("Ausgewogen, sparsam"), "power" => t("Stromsparen"), x => x })) }
        if !laufzeit.is_empty() { v.push(fakt(t("Läuft seit"), laufzeit)) }
        if m.prozesse > 0 { v.push(fakt(t("Laufende Prozesse"), format::anzahl(m.prozesse as u64))) }
        if m.faeden > 0 { v.push(fakt(t("Laufende Threads"), format::anzahl(m.faeden as u64))) }
        if m.dateien > 0 { v.push(fakt(t("Offene Dateien"), format::anzahl(m.dateien))) } v
    }
    pub fn fakten(&self) -> Vec<Fakt> {
        let mut v = vec![]; if self.basis_mhz > 0 { v.push(fakt(t("Basistakt"), format::takt(self.basis_mhz))) }
        if self.max_mhz > 0 { v.push(fakt(t("Höchster Takt"), format::takt(self.max_mhz))) } v.push(fakt(t("Kerne und Threads"), format!("{} / {}", self.kerne, self.threads))); if self.sockel > 0 { v.push(fakt(t("Sockel"), self.sockel.to_string())) }
        for (n, kb) in [(t("L1-Cache"), self.l1_kb), (t("L2-Cache"), self.l2_kb), (t("L3-Cache"), self.l3_kb)] { if kb > 0 { v.push(fakt(n, format::cache(kb))) } }
        if let Some(m) = &self.x3d { v.push(fakt(t("Scheduler-Modus"), match m.as_str() { "cache" => t("X3D, Cache bevorzugt").to_string(), "frequency" => t("X3D, Takt bevorzugt").to_string(), _ => format!("X3D, {m}") })) }
        if !self.regler.is_empty() { v.push(fakt(t("Taktsteuerung"), &*self.regler)) }
        if !self.mikrocode.is_empty() { v.push(fakt(t("Mikrocode"), &*self.mikrocode)) }
        if self.stufe > 0 { let a = if self.stufe > 1 { format!("x86-64-v{}", self.stufe) } else { "x86-64".into() }; v.push(fakt(t("Architektur"), if self.bauart.is_empty() { a } else { format!("{a}, {}", self.bauart) })) }
        if !self.virtuell.is_empty() { v.push(fakt(t("Virtualisierung"), format!("{} {}", self.virtuell, if self.virtuell_an { t("aktiv") } else { t("nicht aktiv") }))) } v
    }
}

/// Zählerstände: (beschäftigt, gesamt)
type Stand = Vec<(u64, u64)>;
fn stand(w: &Wurzel) -> Stand {
    // Nutzer, nett, System, untätig, wartend, Unterbrechungen, weiche Unterbrechungen, gestohlen. Gastzeit steckt schon in Nutzer.
    w.datei("/proc/stat").unwrap_or_default().lines().take_while(|z| z.starts_with("cpu")).map(|z| { let v: Vec<u64> = z.split_whitespace().skip(1).take(8).map(|x| x.parse().unwrap_or(0)).collect(); let g = v.iter().fold(0u64, |a, b| a.saturating_add(*b)); (v.iter().skip(3).take(2).fold(g, |a, b| a.saturating_sub(*b)), g) }).collect()
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Messung { pub last: Option<f32>, pub kerne: Vec<f32>, pub mhz: Option<u32>, pub grad: Option<f32>, pub volt: Option<f32>, /// Vorliebe der Taktsteuerung, etwa „balance_performance“
    pub modus: String, pub prozesse: u32, pub faeden: u32, pub dateien: u64 }
/// Merkt sich den letzten Zählerstand und wo der Fühler liegt
pub struct Messer { alt: Stand, fuehler: Option<String>, spannung: Option<String>, takte: Vec<String> }
impl Messer {
    pub fn neu(w: &Wurzel) -> Self {
        let chips = hwmon::chips(w); let von = |n: &str, l: &[&str]| chips.iter().filter(|c| c.name == n).find_map(|c| hwmon::mit_namen(w, &c.ort, "temp", l).or_else(|| Some(format!("{}/temp1_input", c.ort)).filter(|d| w.gibt(d))));
        let fuehler = von("k10temp", &["Tdie", "Tctl"]).or_else(|| von("zenpower", &["Tdie", "Tctl"])).or_else(|| von("coretemp", &["Package id 0"])).or_else(|| von("cpu_thermal", &[]));
        let takte = w.ordner("/sys/devices/system/cpu/cpufreq").into_iter().filter(|n| n.starts_with("policy")).map(|n| format!("/sys/devices/system/cpu/cpufreq/{n}/scaling_cur_freq")).collect(); Self { alt: stand(w), fuehler, spannung: hwmon::kernspannung(w), takte }
    }
    pub fn messen(&mut self, w: &Wurzel) -> Messung {
        let neu = stand(w); let anteil = |(a, n): (&(u64, u64), &(u64, u64))| { let g = n.1.saturating_sub(a.1); if g == 0 { 0.0 } else { (n.0.saturating_sub(a.0) as f32 / g as f32 * 100.0).clamp(0.0, 100.0) } };
        let v: Vec<f32> = if neu.len() == self.alt.len() { self.alt.iter().zip(&neu).map(anteil).collect() } else { vec![] }; self.alt = neu;
        let o = "/sys/devices/system/cpu/cpu0/cpufreq"; let modus = w.text(&format!("{o}/energy_performance_preference")).or_else(|| w.text(&format!("{o}/scaling_governor"))).map(|s| sauber(&s, 30)).unwrap_or_default();
        // „0.87 1.82 3.06 1/2234 497359“: hinter dem Strich stehen alle Threads
        let faeden = w.text("/proc/loadavg").and_then(|t| t.split(' ').nth(3)?.split_once('/')?.1.parse().ok()).unwrap_or(0); let prozesse = w.ordner("/proc").iter().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).count() as u32; let dateien = w.text("/proc/sys/fs/file-nr").and_then(|t| t.split_whitespace().next()?.parse().ok()).unwrap_or(0);
        Messung { modus, faeden, prozesse, dateien, volt: self.spannung.as_ref().and_then(|d| hwmon::volt(w, d)).filter(|v| *v < 2.5), last: v.first().copied(), kerne: v.get(1..).unwrap_or_default().to_vec(), mhz: self.takte.iter().filter_map(|d| w.zahl::<u32>(d)).max().map(|k| k / 1000).filter(|m| *m > 0), grad: self.fuehler.as_ref().and_then(|d| hwmon::grad(w, d)) }
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn namen() {
        for (a, b) in [("AMD Ryzen 9 9900X3D 12-Core Processor", "AMD Ryzen 9 9900X3D"), ("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", "Intel Core i7-8700K"), ("13th Gen Intel(R) Core(TM) i9-13900K", "13th Gen Intel Core i9-13900K"), ("AMD Ryzen 7 7840U w/ Radeon 780M Graphics", "AMD Ryzen 7 7840U w/ Radeon 780M Graphics"), ("", "")] { assert_eq!(name(a), b) }
        assert_eq!([bauart("AuthenticAMD", 26, 68), bauart("AuthenticAMD", 25, 0x61), bauart("AuthenticAMD", 25, 0x21), bauart("GenuineIntel", 6, 1)], ["Zen 5", "Zen 4", "Zen 3", ""]);
    } }
