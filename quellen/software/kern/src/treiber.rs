// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! NVIDIA-Treiber: Welcher ist der neuste, der zu Karte und Kernel passt? Er kommt direkt aus der Paketquelle von NVIDIA; die Kernelmodule entstehen auf diesem Computer (dkms).
//! Hier wird nur gelesen und entschieden; installiert wird im Dienst (`Art::Treiber`), angestossen vom Zeitgeber `suissetux-treiber.timer`.
use crate::{apt::befehl, auftrag::Plan};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub const STAND: &str = "/var/lib/suissetux-software/treiber.json";
/// Gibt es diese Datei, bleibt der Treiber, wie er ist
pub const AUS: &str = "/var/lib/suissetux-software/treiber-aus";

/// Kennungen der eingebauten Grafikkarten von NVIDIA, wie sie der Kernel nennt (`pci:v000010DEd…bc03…`)
pub fn karten() -> Vec<String> { karten_in(&std::env::var_os("SUI_PCI").map_or_else(|| PathBuf::from("/sys/bus/pci/devices"), PathBuf::from)) }
pub fn karten_in(o: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(o).into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path().join("modalias")).ok()).map(|m| m.trim().to_string()).filter(|m| m.starts_with("pci:v000010DEd") && m.contains("bc03")).collect();
    v.sort();
    v
}
/// Geladener Treiber
pub fn geladen() -> Option<String> { std::fs::read_to_string("/sys/module/nvidia/version").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) }
pub fn an() -> bool { !Path::new(AUS).exists() }

/// Das Paket von NVIDIA, das alles Weitere mitbringt; an ihm hängen Kernelmodul, Bibliotheken und Firmware in genau derselben Fassung
pub const PAKET: &str = "nvidia-open";
const TREIBER: &str = "nvidia-driver"; const I386: &str = "nvidia-driver-libs:i386";
/// `620.70.10-1` → 620
pub fn serie(v: &str) -> Option<u32> { v.split(':').next_back()?.split('.').next()?.parse().ok() }
/// Karten ab der Generation Turing (GTX 16, RTX 20) kennen die offenen Kernelmodule, ältere nicht. Dieselbe Grenze wie im Installer
fn neu_genug(k: &str) -> bool { k.strip_prefix("pci:v000010DEd").and_then(|r| u32::from_str_radix(r.get(..8)?, 16).ok()).is_some_and(|n| n >= 0x1e00) }

/// Alles, was für die Entscheidung nötig ist
#[derive(Clone, Debug, Default)]
pub struct Umfeld { pub karten: Vec<String>, /// Installierte Pakete von NVIDIA und des Kernels
    pub da: BTreeMap<String, String>, /// Neuste Fassung in der Quelle von NVIDIA
    pub neu: String, pub i386: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ziel { pub version: String, pub pakete: Vec<String>, /// Kernel, die danach einen passenden Treiber haben
    pub kernel: Vec<String> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lage {
    #[default] Unbekannt,
    /// Alles auf dem neusten Stand
    Aktuell,
    /// Eine neuere Fassung gibt es, aber sie liess sich für diesen Kernel nicht bauen
    Wartet,
    /// Neuer Treiber liegt bereit
    Bereit,
    /// Eingespielt, wirkt nach dem Neustart
    Eingespielt,
    /// Die Karte ist zu alt für die Treiber von NVIDIA mit offenen Modulen und läuft mit nouveau
    Frei,
    Akku, Getaktet, KeinPlatz, KeinNetz, Fehler,
}

/// „7.3.8+deb13-amd64“ aus dem Paketnamen
fn nummer(p: &str, anfang: &str) -> Option<String> { p.strip_prefix(anfang).filter(|r| r.as_bytes().first().is_some_and(u8::is_ascii_digit)).map(str::to_string) }
/// Welche von zwei Paketfassungen ist neuer? NVIDIA zählt nur mit Ziffern, Punkten und Strich
fn neuer(a: &str, b: &str) -> bool { let z = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u64>().ok()).collect::<Vec<_>>(); z(a) > z(b) }

impl Umfeld {
    pub fn kernel(&self) -> Vec<String> { self.da.keys().filter_map(|p| nummer(p, "linux-image-")).collect() }
    pub fn installiert(&self) -> Option<&str> { self.da.get(TREIBER).map(String::as_str) }

    /// Was zu tun ist; `gescheitert` sind Fassungen, die sich für die Kernel von heute nicht bauen liessen (siehe `Stand::gescheitert`)
    pub fn ziel(&self, gescheitert: &str) -> Option<Ziel> {
        if self.karten.is_empty() || self.neu.is_empty() || !self.karten.iter().all(|k| neu_genug(k)) { return None }
        // Der Treiber von Debian selbst (ohne Quelle von NVIDIA eingerichtet) bleibt, wie er ist
        if self.installiert().is_some() && !self.da.contains_key(PAKET) { return None }
        if self.installiert().is_some_and(|da| neuer(da, &self.neu)) || gescheitert == self.merkmal() { return None }
        let kernel = self.kernel(); if kernel.is_empty() { return None }
        let mut pakete = vec![PAKET.to_string()];
        if self.i386 { pakete.push(I386.into()) }
        // Ohne Kopfdateien des Kernels entsteht kein Modul
        if self.da.contains_key("linux-image-amd64") { pakete.push("linux-headers-amd64".into()) }
        pakete.extend(kernel.iter().map(|k| format!("linux-headers-{k}")));
        Some(Ziel { version: self.neu.clone(), pakete, kernel })
    }
    /// Kommt ein anderer Treiber oder ein anderer Kernel, lohnt sich ein neuer Versuch
    pub fn merkmal(&self) -> String { format!("{} {}", self.neu, self.kernel().join(" ")) }

    /// Fragt apt und dpkg
    pub fn lesen() -> Umfeld {
        let text = |p: &str, a: &[&str]| befehl(p).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let mut u = Umfeld { karten: karten(), i386: text("dpkg", &["--print-foreign-architectures"]).contains("i386"), ..Default::default() };
        if u.karten.is_empty() { return u }
        for z in text("dpkg-query", &["-W", "-f", "${Package}\t${Architecture}\t${db:Status-Status}\t${Version}\n"]).lines() {
            let f: Vec<&str> = z.split('\t').collect();
            if let [n, a, "installed", v] = f[..] && (n.contains("nvidia") || n.starts_with("linux-") || ["libcuda1", "libnvcuvid1", "libcudadebugger1", "libxnvctrl0"].contains(&n)) { u.da.insert(if a == "i386" { format!("{n}:i386") } else { n.into() }, v.into()); }
        }
        u.neu = kandidat(&text("apt-cache", &["policy", "--", PAKET]));
        u
    }
}
/// „  Candidate: 620.70.10-1“ (Ausgabe in der C-Sprache)
fn kandidat(t: &str) -> String { t.lines().find_map(|z| z.trim().strip_prefix("Candidate: ")).filter(|v| *v != "(none)").unwrap_or_default().to_string() }

/// Darf dieser Plan ohne Rückfrage laufen? Weg darf nur, was selbst zum Treiber gehört, und Neues kommt nur von NVIDIA oder Debian
pub fn erlaubt(p: &Plan) -> bool {
    p.geschuetzt.is_empty() && p.weg.iter().all(|x| x.name.contains("nvidia"))
        && p.neu.iter().chain(&p.hoch).all(|x| x.herkunft.starts_with("NVIDIA") || x.herkunft.starts_with("Debian"))
}

/// Läuft der Computer gerade mit Akku? Tastaturen und Mäuse mit eigenem Akku zählen nicht.
pub fn akku() -> bool { akku_in(&std::env::var_os("SUI_STROM").map_or_else(|| PathBuf::from("/sys/class/power_supply"), PathBuf::from)) }
pub fn akku_in(o: &Path) -> bool {
    let (mut akku, mut netz) = (false, false);
    for e in std::fs::read_dir(o).into_iter().flatten().flatten() {
        let w = |n: &str| std::fs::read_to_string(e.path().join(n)).map(|t| t.trim().to_string()).unwrap_or_default();
        if w("scope") == "Device" { continue }
        match w("type").as_str() { "Battery" => akku |= w("present") != "0", "Mains" | "USB" => netz |= w("online") == "1", _ => {} }
    }
    akku && !netz
}

/// Reicht der Strom für ein Update, das niemand mehr abbrechen kann? Mit Netzteil immer, sonst ab diesem Ladestand
pub const MINDESTENS: u32 = 30;
pub fn strom_reicht() -> bool { strom_reicht_in(&std::env::var_os("SUI_STROM").map_or_else(|| PathBuf::from("/sys/class/power_supply"), PathBuf::from)) }
pub fn strom_reicht_in(o: &Path) -> bool {
    if !akku_in(o) { return true } let w = |p: PathBuf| std::fs::read_to_string(p).map(|t| t.trim().to_string()).unwrap_or_default();
    // Ohne Angabe lieber nicht: Der Akku könnte leer sein
    std::fs::read_dir(o).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| w(p.join("type")) == "Battery" && w(p.join("scope")) != "Device").filter_map(|p| w(p.join("capacity")).parse::<u32>().ok()).max().is_some_and(|n| n >= MINDESTENS)
}

/// Was der Dienst zuletzt festgestellt hat; das Fenster und die Meldung lesen es
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    /// Sekunden seit 1970
    pub geprueft: u64, pub lage: Lage, pub version: String,
    /// Neuere Serie, auf die gewartet wird
    pub wartet: Option<u32>,
    /// Fassung und Kernel des letzten misslungenen Baus: Derselbe Versuch wiederholt sich nicht zweimal am Tag
    pub gescheitert: String,
    /// Zuletzt eingespielt: (vorher, nachher, wann)
    pub neu: Option<(String, String, u64)>,
    /// Videobeschleunigung für Browser war schon einmal da: Wer sie entfernt, bekommt sie nicht wieder aufgedrängt
    pub video: bool,
}
impl Stand {
    pub fn laden() -> Self { std::fs::read(STAND).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn sichern(&self) -> std::io::Result<()> {
        if let Some(o) = Path::new(STAND).parent() { std::fs::create_dir_all(o)? }
        let neu = format!("{STAND}.neu");
        std::fs::write(&neu, serde_json::to_vec(self).unwrap_or_default())?;
        std::fs::rename(neu, STAND)
    }
}
pub fn jetzt() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auftrag::Posten;
    const NEU: &str = "pci:v000010DEd00002B85sv000010DEsd00002057bc03sc00i00";
    const ALT: &str = "pci:v000010DEd00001B80sv000010DEsd0000119Ebc03sc00i00";
    fn umfeld(karte: &str, da: &str) -> Umfeld {
        let mut u = Umfeld { karten: vec![karte.into()], neu: "620.70.10-1".into(), i386: true, ..Default::default() };
        for p in ["linux-image-amd64", "linux-image-6.12.117+deb13-amd64", "linux-image-7.3.8+deb13-amd64"] { u.da.insert(p.into(), "1".into()); }
        if !da.is_empty() { for p in ["nvidia-open", "nvidia-driver", "nvidia-driver-libs:i386"] { u.da.insert(p.into(), da.into()); } }
        u
    }
    #[test]
    fn neue_fassung() {
        let z = umfeld(NEU, "615.71.10-1").ziel("").unwrap();
        assert_eq!((z.version.as_str(), z.kernel.len()), ("620.70.10-1", 2));
        for p in ["nvidia-open", "nvidia-driver-libs:i386", "linux-headers-amd64", "linux-headers-6.12.117+deb13-amd64", "linux-headers-7.3.8+deb13-amd64"] { assert!(z.pakete.iter().any(|x| x == p), "{p}") }
        // Karte neu eingebaut, noch kein Treiber
        assert!(umfeld(NEU, "").ziel("").is_some());
    }
    #[test]
    fn nicht_ohne_grund() {
        // Nie zurück auf eine ältere Fassung, und kein zweiter Versuch mit demselben Treiber und denselben Kerneln
        assert_eq!(umfeld(NEU, "630.1.2-1").ziel(""), None);
        let mut u = umfeld(NEU, "615.71.10-1"); let m = u.merkmal(); assert_eq!(u.ziel(&m), None);
        u.da.insert("linux-image-7.4.1+deb13-amd64".into(), "1".into()); assert!(u.ziel(&m).is_some());
        // Treiber von Debian, ohne die Quelle von NVIDIA
        let mut u = umfeld(NEU, "550.163.01-2"); u.da.remove("nvidia-open"); assert_eq!(u.ziel(""), None);
        assert_eq!((umfeld(ALT, "").ziel(""), Umfeld::default().ziel("")), (None, None));
    }
    #[test]
    fn plan_ohne_rueckfrage() {
        let p = |n: &str, h: &str| Posten { name: n.into(), herkunft: h.into(), ..Default::default() };
        let gut = Plan { neu: vec![p("nvidia-open", "NVIDIA CUDA:developer.download.nvidia.com"), p("dkms", "Debian:13.8/stable"), p("linux-headers-amd64", "Debian Backports:stable-backports")], weg: vec![p("libnvidia-gpucomp1", "")], ..Default::default() };
        assert!(erlaubt(&gut));
        assert!(!erlaubt(&Plan { weg: vec![p("steam-launcher", "")], ..gut.clone() }));
        assert!(!erlaubt(&Plan { neu: vec![p("nvidia-open", "Anderswo:1")], ..gut }));
    }
    #[test]
    fn fassungen() {
        assert!(neuer("620.70.10-1", "620.70.06-1") && neuer("620.70.10-1", "615.71.10-1") && neuer("615.71.09-2", "615.71.09-1") && !neuer("620.70.10-1", "620.70.10-1"));
        assert_eq!((serie("620.70.10-1"), serie("x")), (Some(620), None));
        assert_eq!([kandidat("nvidia-open:\n  Installed: (none)\n  Candidate: 620.70.10-1\n"), kandidat("x:\n  Candidate: (none)\n")], ["620.70.10-1", ""]);
    }
    #[test]
    fn strom() {
        let d = std::env::temp_dir().join(format!("suisoftware-strom-{}", std::process::id()));
        let s = |n: &str, v: &[(&str, &str)]| { std::fs::create_dir_all(d.join(n)).unwrap(); for (a, b) in v { std::fs::write(d.join(n).join(a), b).unwrap() } };
        assert!(!akku_in(&d));
        s("hidpp_battery_0", &[("type", "Battery\n"), ("scope", "Device\n")]);
        assert!(!akku_in(&d));
        s("BAT0", &[("type", "Battery\n"), ("present", "1\n")]);
        s("AC", &[("type", "Mains\n"), ("online", "0\n")]);
        assert!(akku_in(&d));
        // Ohne Angabe zum Ladestand nicht, ab 30 % schon; der Akku einer Maus zählt nie
        assert!(!strom_reicht_in(&d)); s("hidpp_battery_0", &[("capacity", "100\n")]); s("BAT0", &[("capacity", "29\n")]); assert!(!strom_reicht_in(&d)); s("BAT0", &[("capacity", "30\n")]); assert!(strom_reicht_in(&d));
        s("AC", &[("online", "1\n")]);
        assert!(!akku_in(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
