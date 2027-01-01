// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wie lange dauert ein Update auf diesem Computer? Grundwerte für jede Art von Arbeit, dazu zwei gemessene Zahlen: wie schnell die Leitung lädt
//! und wie viel länger oder kürzer das Einrichten hier dauert. Der Dienst misst bei jedem Update nach, so wird die Angabe mit der Zeit genauer.
use crate::{auftrag::{Plan, Posten}, sprache::tf};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DATEI: &str = "/var/lib/suissetux-software/tempo.json";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tempo { /// Bytes je Sekunde
    pub laden: f64, /// Vielfaches der Grundwerte; 0: noch nie gemessen
    pub einrichten: f64 }
impl Default for Tempo { fn default() -> Self { Self { laden: 6e6, einrichten: 0.0 } } }
impl Tempo {
    pub fn lesen() -> Self { Self::aus(&std::fs::read_to_string(DATEI).unwrap_or_default()) }
    fn aus(t: &str) -> Self {
        let v: Self = serde_json::from_str(t).unwrap_or_default(); let gut = |x: f64, a: f64, b: f64, sonst: f64| if x.is_finite() && x > 0.0 { x.clamp(a, b) } else { sonst };
        Self { laden: gut(v.laden, LADEN.0, LADEN.1, 6e6), einrichten: gut(v.einrichten, EINRICHTEN.0, EINRICHTEN.1, 0.0) }
    }
    /// Ohne Messung nach der Zahl der Rechenkerne geschätzt; ganz schnelle Computer erreichen die Grundwerte
    fn faktor(&self, kerne: usize) -> f64 { if self.einrichten > 0.0 { self.einrichten } else { (1.36 * (16.0 / kerne.max(1) as f64).powf(0.45)).max(1.0) } }
    /// Die neue Messung zählt zur Hälfte: Ein einzelner langsamer Abend verdirbt nicht alles
    pub fn geladen(&mut self, bytes: u64, sekunden: f64) { if bytes > 3_000_000 && sekunden > 0.4 { self.laden = (self.laden * 0.5 + bytes as f64 / sekunden * 0.5).clamp(LADEN.0, LADEN.1) } }
    /// Der feste Anlauf zählt nicht mit, und je kleiner das Update, desto weniger sagt es über das Tempo aus: Sonst macht ein einzelnes kleines, langsames Update aus 20 Sekunden beim nächsten über 4 Minuten
    pub fn eingerichtet(&mut self, grundwert: f64, sekunden: f64, kerne: usize) {
        if grundwert > 1.5 && sekunden > 0.5 { let neu = ((sekunden - ANLAUF).max(0.0) / grundwert).clamp(EINRICHTEN.0, EINRICHTEN.1); let g = grundwert / (grundwert + 10.0); let g = if self.einrichten > 0.0 { g.min(0.5) } else { g }; self.einrichten = (self.faktor(kerne) * (1.0 - g) + neu * g).clamp(EINRICHTEN.0, EINRICHTEN.1) }
    }
    pub fn sichern(&self) -> std::io::Result<()> { let neu = format!("{DATEI}.neu"); std::fs::write(&neu, serde_json::to_string(self).unwrap_or_default())?; std::fs::rename(neu, DATEI) }
}
/// Was jedes Update braucht, auch das kleinste: prüfen, sperren, aufräumen
const ANLAUF: f64 = 2.0;
const LADEN: (f64, f64) = (50_000.0, 1e9); const EINRICHTEN: (f64, f64) = (0.3, 12.0);

/// Was auf diesem Computer bei einem neuen Kernel oder Startabbild zusätzlich anfällt
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Umfeld { /// Installierte Kernel
    pub kernel: usize, /// Kernelmodule für NVIDIA entstehen auf diesem Computer
    pub module: bool, pub kerne: usize }
impl Umfeld {
    pub fn lesen() -> Self {
        let kernel = std::fs::read_dir("/boot").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("vmlinuz-")).count();
        let module = Path::new("/var/lib/dkms/nvidia").is_dir(); Self { kernel: kernel.max(1), module, kerne: std::thread::available_parallelism().map_or(4, |n| n.get()) }
    }
}
/// Diese Pakete erneuern das Startabbild aller installierten Kernel
const ABBILD: &[&str] = &["systemd", "udev", "dracut", "dracut-core", "dracut-install", "plymouth", "plymouth-label", "cryptsetup", "cryptsetup-bin", "kmod", "btrfs-progs", "e2fsprogs", "busybox", "amd64-microcode", "intel-microcode", "suissetux-boot"];
fn kernelpaket(n: &str) -> bool { n.strip_prefix("linux-image-").is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_digit)) }

/// Grundwert in Sekunden für das Einrichten, gemessen an einem schnellen Computer
pub fn grundwert<'a>(pakete: impl Iterator<Item = &'a Posten>, u: &Umfeld) -> f64 {
    let (mut s, mut neue, mut abbild, mut module) = (0.0, 0usize, false, false);
    for p in pakete {
        let n = p.name.split(':').next().unwrap_or(&p.name);
        if kernelpaket(n) { neue += 1; s += 30.0 } else if n.starts_with("linux-headers-") || n.starts_with("linux-kbuild-") { s += 5.0 } else { s += 0.35 + p.groesse as f64 / 15e6 }
        abbild |= ABBILD.contains(&n) || n.starts_with("firmware-") || n.starts_with("nvidia-kernel-"); module |= n.starts_with("nvidia-kernel-") && n.ends_with("-dkms");
    }
    if u.module { s += 30.0 * if module { u.kernel + neue } else { neue } as f64 } if abbild { s += 12.0 * u.kernel as f64 } s
}

/// Sekunden je Abschnitt
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Teile { pub laden: f64, pub system: f64, pub flatpak: f64, pub appimage: f64, pub firmware: f64 }
/// Was ausser den Systempaketen wartet: Zahl und Bytes
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest { pub flatpak: (usize, u64), pub appimage: (usize, u64), pub firmware: (usize, u64) }
impl Teile {
    /// `reserve`: Kernelpakete, die nach dem Update als Ersatzkernel dazukommen
    pub fn schaetzen(plan: &Plan, reserve: &[Posten], r: &Rest, t: &Tempo, u: &Umfeld) -> Self {
        let f = t.faktor(u.kerne); let laden = plan.laden + reserve.iter().map(|p| p.groesse).sum::<u64>(); let leer = plan.neu.is_empty() && plan.hoch.is_empty();
        let app = |(n, b): (usize, u64), je: f64| n as f64 * je + b as f64 / t.laden * 1.25;
        Self { laden: if leer { 0.0 } else { 1.0 + laden as f64 / t.laden }, system: if leer { 0.0 } else { ANLAUF + f * (grundwert(plan.neu.iter().chain(&plan.hoch), u) + grundwert(reserve.iter(), u) + plan.weg.len() as f64 * 0.3) }, flatpak: if r.flatpak.0 > 0 { 3.0 } else { 0.0 } + app(r.flatpak, 2.0), appimage: app(r.appimage, 3.0), firmware: app(r.firmware, 25.0) }
    }
    pub fn summe(&self) -> f64 { self.laden + self.system + self.flatpak + self.appimage + self.firmware }
}

/// „etwa 40 Sekunden“, „etwa 2 Minuten 30 Sekunden“, „etwa 12 Minuten“
pub fn worte(sekunden: f64) -> String {
    let s = sekunden.max(0.0);
    if s < 55.0 { return tf("etwa {} Sekunden", &(((s / 10.0).ceil() * 10.0).max(10.0) as u64).to_string()) }
    let halbe = (s / 30.0).round() as u64; if halbe <= 2 { return crate::sprache::t("etwa 1 Minute").into() }
    if halbe < 10 && halbe % 2 == 1 { return if halbe == 3 { crate::sprache::t("etwa 1 Minute 30 Sekunden").into() } else { tf("etwa {} Minuten 30 Sekunden", &(halbe / 2).to_string()) } }
    tf("etwa {} Minuten", &((s / 60.0).round() as u64).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: &str, g: u64) -> Posten { Posten { name: n.into(), groesse: g, ..Default::default() } }
    const U: Umfeld = Umfeld { kernel: 2, module: true, kerne: 16 };
    #[test] fn grundwerte_passen() {
        // Richtwerte: viele mittlere Pakete rund 12 Sekunden, ein Kernel samt Kopfdateien und Modul für NVIDIA gut eine Minute, das Startabbild rund eine halbe
        let eigene: Vec<Posten> = (0..10).map(|i| p(&format!("suissetux-{i}"), 11_100_000)).collect(); let g = grundwert(eigene.iter(), &U); assert!((9.0..14.0).contains(&g), "{g}");
        let kernel = [p("linux-image-6.12.124+deb13-amd64", 110 << 20), p("linux-headers-6.12.124+deb13-amd64", 1 << 20), p("linux-kbuild-6.12.124+deb13", 1 << 20)]; let g = grundwert(kernel.iter(), &U); assert!((58.0..75.0).contains(&g), "{g}");
        assert!(grundwert(kernel.iter(), &Umfeld { module: false, ..U }) < 45.0); let g = grundwert([p("suissetux-boot", 2 << 20)].iter(), &U); assert!((22.0..34.0).contains(&g), "{g}"); assert!(grundwert([p("systemd:i386", 1)].iter(), &U) > 20.0);
    }
    #[test] fn lernt_dazu() {
        let mut t = Tempo::default(); assert!(t.faktor(64) == 1.0 && t.faktor(16) > 1.3 && t.faktor(4) > 2.0); t.eingerichtet(10.0, 32.0, 64); assert_eq!(t.einrichten, 2.0); t.eingerichtet(10.0, 42.0, 64); assert_eq!(t.einrichten, 3.0); t.eingerichtet(1.0, 900.0, 64); assert_eq!(t.einrichten, 3.0); for _ in 0..30 { t.eingerichtet(10.0, 1e6, 64) } assert!(t.einrichten > 11.9 && t.einrichten <= 12.0);
        t.geladen(60_000_000, 3.0); assert_eq!(t.laden, 13e6); t.geladen(1000, 9.0); assert_eq!(t.laden, 13e6); assert_eq!(Tempo::aus("{\"laden\":-3,\"einrichten\":1e99}"), Tempo { laden: 6e6, einrichten: 12.0 }); assert_eq!(Tempo::aus("kaputt"), Tempo::default());
    }
    #[test] fn kleines_update_verdirbt_die_schaetzung_nicht() {
        // So war es am 1.1.2027: Nach einem kleinen Update von 15 Sekunden hiess es beim nächsten „etwa 4 Minuten 30 Sekunden“, gedauert hat es 21
        let eigene: Vec<Posten> = (0..20).map(|i| p(&format!("suissetux-{i}"), 9_000_000)).collect(); let plan = Plan { hoch: eigene, ..Default::default() }; let u = Umfeld { kernel: 1, module: false, kerne: 8 };
        let mut t = Tempo::default(); let vorher = Teile::schaetzen(&plan, &[], &Rest::default(), &t, &u).system; t.eingerichtet(1.6, 15.0, 8); let nachher = Teile::schaetzen(&plan, &[], &Rest::default(), &t, &u).system;
        assert!(nachher < vorher * 1.6, "{vorher} {nachher}"); for _ in 0..4 { t.eingerichtet(19.0, 21.0, 8) } let gelernt = Teile::schaetzen(&plan, &[], &Rest::default(), &t, &u).system; assert!((18.0..26.0).contains(&gelernt), "{gelernt}");
    }
    #[test] fn alles_zusammen() {
        let plan = Plan { hoch: vec![p("firefox", 75_000_000)], laden: 75_000_000, ..Default::default() }; let t = Tempo { laden: 10e6, einrichten: 1.0 }; let z = Teile::schaetzen(&plan, &[], &Rest { flatpak: (2, 40_000_000), ..Default::default() }, &t, &U);
        assert!((8.0..9.0).contains(&z.laden) && (7.0..8.0).contains(&z.system) && z.flatpak == 12.0 && z.firmware == 0.0, "{z:?}"); assert_eq!(Teile::schaetzen(&Plan::default(), &[], &Rest::default(), &t, &U).summe(), 0.0);
        let mit = Teile::schaetzen(&plan, &[p("linux-image-6.12.125+deb13-amd64", 110_000_000)], &Rest::default(), &t, &U); assert!(mit.laden > z.laden + 10.0 && mit.system > z.system + 50.0);
    }
    #[test] fn in_worten() { assert_eq!([3.0, 34.0, 58.0, 88.0, 100.0, 145.0, 170.0, 290.0, 720.0].map(worte), ["etwa 10 Sekunden", "etwa 40 Sekunden", "etwa 1 Minute", "etwa 1 Minute 30 Sekunden", "etwa 1 Minute 30 Sekunden", "etwa 2 Minuten 30 Sekunden", "etwa 3 Minuten", "etwa 5 Minuten", "etwa 12 Minuten"]) }
}
