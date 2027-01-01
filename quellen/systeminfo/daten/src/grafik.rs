// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Grafikkarten: NVIDIA über NVML (erst zur Laufzeit geladen), AMD und Intel über /sys. Eine schlafende Karte wird nie angesprochen.
use crate::{format, hwmon, kennungen::{self, Namen}, modell::{Fakt, Kopf, fakt}, text::{marke, sauber}, texte::{t, tf}, wurzel::Wurzel};
use nvml_wrapper::{Nvml, enum_wrappers::device::{Clock, TemperatureSensor}};
use std::{collections::BTreeSet, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Karte { pub name: String, pub chip: String, pub treiber: String, pub fassung: String, /// PCI-Adresse „0000:01:00.0“
    pub pci: String, ort: String, pub vram: u64, pub vbios: String, pub pcie: String, pub vulkan: String, pub modul: String, pub angeschlossen: bool, /// Darf von selbst einschlafen (Notebooks)
    pub schlaefrig: bool, pub hersteller: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Messung { pub last: Option<f32>, pub grad: Option<f32>, pub watt: Option<f32>, pub watt_max: Option<f32>, pub vram: Option<(u64, u64)>, pub mhz: Option<u32>, pub mhz_max: Option<u32>, pub speicher_mhz: Option<u32>, pub speicher_max: Option<u32>, pub volt: Option<f32>, /// Videoeinheiten: Name und Auslastung in Prozent
    pub video: Vec<(&'static str, u32)>, pub luefter: Option<u32>, pub schlaeft: bool }

fn schlaeft(w: &Wurzel, ort: &str) -> bool { w.text(&format!("{ort}/power/runtime_status")).is_some_and(|s| s == "suspended" || s == "suspending") }
pub fn pcie_stufe(gt: &str) -> Option<&'static str> { let z: f32 = gt.split_whitespace().next()?.parse().ok()?; Some(match z as u32 { 2 => "1.0", 5 => "2.0", 8 => "3.0", 16 => "4.0", 32 => "5.0", 64 => "6.0", _ => return None }) }
/// Anbindung mit der höchsten Stufe, die Gerät und Steckplatz können: Im Leerlauf schaltet die Karte auf eine tiefere zurück
pub fn pcie(w: &Wurzel, ort: &str) -> String {
    let max = |o: &str| w.text(&format!("{o}/max_link_speed")).and_then(|s| pcie_stufe(&s)); let oben = w.ziel(ort).and_then(|z| z.rsplit_once('/').map(|x| x.0.to_string())); let s = [max(ort), oben.and_then(|o| max(&o))].into_iter().flatten().min_by_key(|s| s.bytes().next());
    let breite = w.zahl::<u32>(&format!("{ort}/current_link_width")).filter(|b| *b > 0 && *b < 64); match (s, breite) { (Some(s), Some(b)) => format!("PCIe {s} ×{b}"), (Some(s), None) => format!("PCIe {s}"), _ => String::new() }
}
/// Was der Treiber selbst als Vulkan-Fassung angibt; ohne die Karte anzusprechen
fn vulkan(w: &Wurzel, treiber: &str) -> String {
    let n = match treiber { "nvidia" => "nvidia_icd", "nouveau" => "nouveau_icd", "amdgpu" | "radeon" => "radeon_icd", "i915" | "xe" => "intel_icd", "virtio_gpu" | "virtio-pci" => "virtio_icd", _ => return String::new() };
    ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"].iter().flat_map(|o| w.ordner(o).into_iter().filter(|d| d.starts_with(n) && d.ends_with(".json") && !d.contains("i686") && !d.contains("i386")).map(move |d| format!("{o}/{d}"))).find_map(|d| { let j: serde_json::Value = serde_json::from_slice(&w.bytes(&d, 1 << 16)?).ok()?; let v = j.get("ICD")?.get("api_version")?.as_str()?; let v: Vec<&str> = v.split('.').take(3).collect(); (v.len() >= 2 && v.iter().all(|x| x.parse::<u32>().is_ok())).then(|| v.join(".")) }).unwrap_or_default()
}
struct Pci { ort: String, pci: String, treiber: String, h: u16, g: u16, sub: u16, karte: String }
/// Alle Karten; angesprochen wird dabei keine
/// Ändert sich, wenn eine Karte kommt oder geht oder ein Monitor umgesteckt wird
pub fn merkmal(w: &Wurzel) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); for n in w.ordner("/sys/class/drm") { if n.contains('-') { w.text(&format!("/sys/class/drm/{n}/status")).hash(&mut h) } n.hash(&mut h) } h.finish() }
pub fn karten(w: &Wurzel) -> Vec<Karte> {
    let drm = w.ordner("/sys/class/drm"); let mut gesehen = BTreeSet::new(); let mut v = vec![];
    for n in drm.iter().filter(|n| n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))) {
        let Some(ort) = w.ziel(&format!("/sys/class/drm/{n}/device")) else { continue }; if !gesehen.insert(ort.clone()) { continue } let k = |d: &str| w.hex(&format!("{ort}/{d}")).unwrap_or(0) as u16;
        v.push(Pci { treiber: w.verweis(&format!("{ort}/driver")).unwrap_or_default(), h: k("vendor"), g: k("device"), sub: k("subsystem_vendor"), pci: ort.rsplit('/').next().unwrap_or("").to_string(), karte: n.clone(), ort });
    }
    let namen = kennungen::lesen(w, kennungen::PCI, &v.iter().map(|p| (p.h, p.g)).collect::<Vec<_>>());
    let mut k: Vec<Karte> = v.into_iter().map(|p| { let an = drm.iter().any(|a| a.strip_prefix(p.karte.as_str()).is_some_and(|r| r.starts_with('-')) && w.text(&format!("/sys/class/drm/{a}/status")).as_deref() == Some("connected")); karte(w, p, &namen, an) }).collect();
    // Zuerst die Karte mit dem Bildschirm, dann die mit dem grösseren Speicher
    k.sort_by_key(|k| (!k.angeschlossen, std::cmp::Reverse(k.vram), k.pci.clone())); k
}
fn karte(w: &Wurzel, p: Pci, n: &Namen, angeschlossen: bool) -> Karte {
    let chip = n.geraet((p.h, p.g)).map(kennungen::handelsname).unwrap_or("").to_string(); let nvidia = w.text(&format!("/proc/driver/nvidia/gpus/{}/information", p.pci)).is_some().then(|| w.datei(&format!("/proc/driver/nvidia/gpus/{}/information", p.pci)).unwrap_or_default());
    let info = |k: &str| nvidia.as_ref().and_then(|t| t.lines().find_map(|z| z.strip_prefix(k)).map(|s| sauber(s.trim_start_matches(':'), 60))).filter(|s| !s.contains('?')).unwrap_or_default();
    // NVIDIA nennt den Handelsnamen selbst: „NVIDIA GeForce RTX 5080“
    let modell = Some(info("Model")).filter(|s| !s.is_empty()).map(|s| s.trim_start_matches("NVIDIA ").to_string()).unwrap_or_else(|| chip.clone()); let bauer = kennungen::kartenhersteller(p.sub);
    let hersteller = match p.h { 0x10de => "NVIDIA", 0x1002 | 0x1022 => "AMD", 0x8086 => "Intel", _ => "" }.to_string();
    let name = match (bauer, modell.is_empty()) { (Some(b), false) if !modell.to_lowercase().starts_with(&b.to_lowercase()) => format!("{b} {modell}"), (_, false) if !hersteller.is_empty() && !modell.starts_with(&hersteller) => format!("{hersteller} {modell}"), (_, false) => modell.clone(), _ if ["virtio-pci", "virtio_gpu", "bochs-drm", "qxl", "vmwgfx", "vboxvideo", "simple-framebuffer"].contains(&p.treiber.as_str()) => t("Virtuelle Grafikkarte").to_string(), _ if !hersteller.is_empty() => tf("Grafikkarte von {h}", &[("{h}", &hersteller)]), _ => t("Grafikkarte").to_string() };
    let fassung = if p.treiber == "nvidia" { w.text("/sys/module/nvidia/version").unwrap_or_default() } else { String::new() };
    let modul = if p.treiber == "nvidia" { if w.datei("/proc/driver/nvidia/version").is_some_and(|t| t.contains("Open Kernel Module")) { "nvidia-open".into() } else { "nvidia".into() } } else { p.treiber.clone() };
    let vram = w.zahl(&format!("{}/mem_info_vram_total", p.ort)).unwrap_or(0); let vulkan = vulkan(w, &p.treiber); let chip = n.geraet((p.h, p.g)).map(|s| s.split(" [").next().unwrap_or(s).to_string()).unwrap_or_default();
    Karte { name, chip, fassung, pcie: pcie(w, &p.ort), vulkan, modul, angeschlossen, schlaefrig: !angeschlossen && w.text(&format!("{}/power/control", p.ort)).as_deref() == Some("auto"), hersteller, vram, vbios: w.text(&format!("{}/vbios_version", p.ort)).unwrap_or_default(), treiber: p.treiber, pci: p.pci, ort: p.ort }
}
/// Der Treiber behält einen kleinen Teil für sich: 31,8 GB sind eine Karte mit 32 GB
fn rund(b: u64) -> u64 { let g = (b as f64 / (1u64 << 30) as f64).round(); if g >= 2.0 && (b as f64 / (1u64 << 30) as f64 / g - 1.0).abs() < 0.03 { (g as u64) << 30 } else { b } }
impl Karte {
    pub fn kopf(&self) -> Kopf {
        let v: Vec<String> = [Some([self.hersteller.as_str(), self.chip.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty()), (self.vram > 0).then(|| tf("{g} Grafikspeicher", &[("{g}", &format::speicher(rund(self.vram)))]))].into_iter().flatten().collect();
        Kopf { art: "gpu", titel: self.name.clone(), unter: v.join(", "), marke: None }
    }
    pub fn marke(&self) -> Option<String> { marke(&self.hersteller) }
    /// Für „NVIDIA 610.47“ in den Kurzdaten; sonst Kernelmodul und Kernelfassung
    pub fn treibertext(&self, kernel: &str) -> String { if self.treiber.is_empty() { t("Kein Treiber").into() } else if self.fassung.is_empty() { format!("{} {kernel}", self.treiber).trim().into() } else { format!("{} {}", self.hersteller, self.fassung) } }
    /// Laufende Werte
    pub fn jetzt(&self, m: &Messung) -> Vec<Fakt> {
        let nicht = || t("Nicht messbar").to_string(); let mut v = vec![fakt(t("Grafikspeicher"), match m.vram { Some((b, g)) => format::speicher_von(b, g), None if self.vram > 0 => format::speicher(self.vram), _ => nicht() })];
        v.push(fakt(t("GPU-Takt"), m.mhz.map_or_else(nicht, |x| format::takt_von(x, m.mhz_max)))); v.push(fakt(t("Speichertakt"), m.speicher_mhz.map_or_else(nicht, |x| format::takt_von(x, m.speicher_max)))); v.push(fakt(t("Lüfter"), m.luefter.map_or_else(nicht, |x| if x == 0 { t("Steht still").into() } else { format!("{x} %") }))); if let Some(u) = m.volt { v.push(fakt(t("Spannung"), format::volt(u))) } for (n, x) in &m.video { v.push(fakt(t(n), format!("{x} %"))) } v
    }
    /// Feste Angaben; `gl`: OpenGL-Fassungen aus `opengl`
    pub fn fakten(&self, m: &Messung, gl: &[(String, String)]) -> Vec<Fakt> {
        let mut v = vec![]; let gl = gl.iter().find(|g| if self.hersteller.is_empty() { !["NVIDIA", "AMD", "Intel"].iter().any(|h| g.0.contains(h)) } else { g.0.contains(&self.hersteller) || self.hersteller == "AMD" && g.0.contains("Radeon") }).map(|g| g.1.clone()).unwrap_or_default();
        for (a, b) in [(t("Anbindung"), &self.pcie), (t("Leistungsgrenze"), &m.watt_max.map(|w| format!("{} W", format::zahl(w as f64, 0))).unwrap_or_default()), (t("OpenGL"), &gl), (t("Vulkan"), &self.vulkan), (t("Kernelmodul"), &self.modul), (t("Grafikkarten-BIOS"), &self.vbios)] { if !b.is_empty() { v.push(fakt(a, b.as_str())) } } v
    }
}

/// OpenGL-Fassung je Grafikkarte: („NVIDIA GeForce RTX 5080/PCIe/SSE2“, „4.6“). Fragt die Treiber über `eglinfo`; das weckt schlafende Karten, darum nur ohne solche.
pub fn opengl(w: &Wurzel, karten: &[Karte]) -> Vec<(String, String)> { if !w.echt() || karten.iter().any(|k| k.schlaefrig || schlaeft(w, &k.ort)) { return vec![] } /* Fehlt eine der Umgebungen (etwa X11), endet eglinfo mit einem Fehler; der Rest stimmt trotzdem */ egl(&crate::paket::ausgabe("/usr/bin/eglinfo", &["-B"]).unwrap_or_default().1) }
fn egl(t: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![]; let mut karte = String::new();
    for z in t.lines() { if let Some(r) = z.trim().strip_prefix("OpenGL core profile renderer:") { karte = sauber(r, 80) } else if let Some(f) = z.trim().strip_prefix("OpenGL core profile version:").and_then(|f| f.split_whitespace().next()) && f.split('.').count() >= 2 && f.split('.').all(|x| x.parse::<u32>().is_ok()) && !karte.is_empty() && !v.iter().any(|e| e.0 == karte) { v.push((std::mem::take(&mut karte), f.split('.').take(2).collect::<Vec<_>>().join("."))) } } v
}
#[cfg(test)]
#[test] fn opengl_lesen() { let v = egl("GBM platform:\nOpenGL core profile vendor: NVIDIA Corporation\nOpenGL core profile renderer: NVIDIA GeForce RTX 5080/PCIe/SSE2\nOpenGL core profile version: 4.6.0 NVIDIA 620.85.02\nX11 platform:\nOpenGL core profile renderer: NVIDIA GeForce RTX 5080/PCIe/SSE2\nOpenGL core profile version: 4.6.0 NVIDIA 620.85.02\nOpenGL core profile renderer: llvmpipe (LLVM 22.1.2, 256 bits)\nOpenGL core profile version: 4.6 (Core Profile) Mesa 26.2.4\nOpenGL core profile version: quatsch"); assert_eq!(v, [("NVIDIA GeForce RTX 5080/PCIe/SSE2".into(), "4.6".to_string()), ("llvmpipe (LLVM 22.1.2, 256 bits)".into(), "4.6".into())]); assert!(egl("").is_empty()) }

/// So selten wird eine Karte gefragt, die einschlafen dürfte; dazwischen ist sie losgelassen
const SCHONEN: Duration = Duration::from_secs(20);
#[derive(Default)]
pub struct Messer { nvml: Option<Nvml>, versucht: Option<Instant>, zuletzt: Option<(String, Instant, Messung)>, energie: Option<(String, Instant, u64)> }
impl Messer {
    /// Ergänzt, was nur der Treiber weiss
    pub fn ergaenzen(&mut self, w: &Wurzel, k: &mut Karte) {
        if k.treiber != "nvidia" || schlaeft(w, &k.ort) || !w.echt() { return } self.laden();
        if let Some(d) = self.nvml.as_ref().and_then(|n| n.device_by_pci_bus_id(k.pci.as_str()).ok()) { if let Ok(m) = d.memory_info() { k.vram = m.total }
        if let Ok(b) = d.vbios_version() { k.vbios = sauber(&b, 30).to_uppercase() }
        if let Ok(a) = d.architecture() && a.to_string() != "Unknown" { k.chip = a.to_string() } }
        if k.schlaefrig { self.nvml = None }
    }
    fn laden(&mut self) { if self.nvml.is_none() && self.versucht.is_none_or(|t| t.elapsed() > SCHONEN / 2) { self.versucht = Some(Instant::now()); self.nvml = Nvml::builder().lib_path(std::ffi::OsStr::new("libnvidia-ml.so.1")).init().ok() } }
    pub fn messen(&mut self, w: &Wurzel, k: &Karte) -> Messung {
        if schlaeft(w, &k.ort) { self.nvml = None; self.zuletzt = None; return Messung { schlaeft: true, ..Default::default() } }
        if k.schlaefrig && let Some((p, seit, m)) = &self.zuletzt && *p == k.pci && seit.elapsed() < SCHONEN { return m.clone() }
        let m = if k.treiber == "nvidia" { self.nvidia(k) } else { self.sys(w, k) }; if k.schlaefrig { self.nvml = None; self.versucht = None; self.zuletzt = Some((k.pci.clone(), Instant::now(), m.clone())) } m
    }
    fn nvidia(&mut self, k: &Karte) -> Messung {
        self.laden(); let Some(d) = self.nvml.as_ref().and_then(|n| n.device_by_pci_bus_id(k.pci.as_str()).ok()) else { return Messung::default() };
        Messung { last: d.utilization_rates().ok().map(|u| u.gpu.min(100) as f32), grad: d.temperature(TemperatureSensor::Gpu).ok().map(|x| x as f32), watt: d.power_usage().ok().map(|x| x as f32 / 1000.0), watt_max: d.enforced_power_limit().ok().map(|x| x as f32 / 1000.0), vram: d.memory_info().ok().map(|m| (m.used, m.total)), mhz: d.clock_info(Clock::Graphics).ok(), speicher_mhz: d.clock_info(Clock::Memory).ok(), mhz_max: d.max_clock_info(Clock::Graphics).ok(), speicher_max: d.max_clock_info(Clock::Memory).ok(), /* Die Spannung gibt NVIDIA unter Linux nicht heraus */ volt: None, video: [("Video kodieren", d.encoder_utilization()), ("Video dekodieren", d.decoder_utilization())].into_iter().filter_map(|(n, u)| Some((n, u.ok()?.utilization.min(100)))).collect(), luefter: d.fan_speed(0).ok().map(|x| x.min(100)), schlaeft: false }
    }
    fn sys(&mut self, w: &Wurzel, k: &Karte) -> Messung {
        let o = &k.ort; let z = |d: &str| w.zahl::<u64>(&format!("{o}/{d}")); let h = hwmon::von_geraet(w, o); let hz = |d: &str| w.zahl::<u64>(&format!("{}/{d}", h.as_deref()?));
        // Aktiver Takt ist die Zeile mit dem Stern: „2: 2500Mhz *“
        let takt = |d: &str| w.datei(&format!("{o}/{d}"))?.lines().find(|z| z.trim_end().ends_with('*'))?.split_once(':')?.1.trim().trim_end_matches(['*', ' ']).to_lowercase().trim_end_matches("mhz").parse::<u32>().ok();
        let hoechst = |d: &str| w.datei(&format!("{o}/{d}"))?.lines().filter_map(|z| z.split_once(':')?.1.trim().trim_end_matches(['*', ' ']).to_lowercase().trim_end_matches("mhz").parse::<u32>().ok()).max(); let intel = |d: &str| w.zahl::<u32>(&format!("/sys/class/drm/{}/{d}", w.ordner(&format!("{o}/drm")).into_iter().find(|n| n.starts_with("card"))?));
        let mut watt = hz("power1_average").or_else(|| hz("power1_input")).map(|u| u as f32 / 1e6);
        // Intel zählt Energie statt Leistung
        if watt.is_none() && let Some(e) = hz("energy1_input") { let jetzt = Instant::now(); if let Some((p, seit, alt)) = &self.energie && *p == k.pci && e >= *alt { let dt = jetzt.duration_since(*seit).as_secs_f32(); if dt > 0.2 { watt = Some((e - alt) as f32 / 1e6 / dt) } } self.energie = Some((k.pci.clone(), jetzt, e)) }
        Messung { last: z("gpu_busy_percent").map(|x| x.min(100) as f32), grad: h.as_deref().and_then(|h| hwmon::grad(w, &format!("{h}/temp1_input"))), watt, watt_max: hz("power1_cap").or_else(|| hz("power1_max")).filter(|x| *x > 0).map(|u| u as f32 / 1e6), vram: z("mem_info_vram_used").zip(z("mem_info_vram_total")).filter(|v| v.1 > 0), mhz: takt("pp_dpm_sclk").or_else(|| intel("gt_cur_freq_mhz")), mhz_max: hoechst("pp_dpm_sclk").or_else(|| intel("gt_max_freq_mhz")), speicher_max: hoechst("pp_dpm_mclk"), volt: h.as_deref().and_then(|h| ["in0_input", "in1_input"].iter().find_map(|d| hwmon::volt(w, &format!("{h}/{d}")))).filter(|v| *v < 2.5), video: z("vcn_busy_percent").map(|x| ("Videoeinheit", x.min(100) as u32)).into_iter().collect(), speicher_mhz: takt("pp_dpm_mclk"), luefter: hz("pwm1").filter(|_| hz("fan1_input").is_some()).map(|p| (p.min(255) * 100 / 255) as u32), schlaeft: false }
    }
}
