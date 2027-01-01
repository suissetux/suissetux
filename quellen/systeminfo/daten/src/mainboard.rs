// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Mainboard, BIOS, Startschutz und Fühler. Seriennummern liest die App nicht.
use crate::{format, grafik::Karte, hwmon, modell::{Art, Eintrag, Gruppe, Kopf, Laufwerk, Liste, Ton}, netz::{Adapter, Funk, Sorte}, text::{hersteller, marke, platzhalter}, texte::{t, tf}, wurzel::Wurzel};
use dienst::Bestueckung;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brett { pub name: String, pub hersteller: String, pub fassung: String, pub bios: String, pub bios_datum: String, pub uefi: bool, pub secure_boot: Option<bool>, pub tpm: Option<String>, pub eintraege: usize, pub art: Bauart }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bauart { #[default] Brett, Tragbar, Virtuell }
/// „ROG CROSSHAIR X870E HERO“ wird „ROG Crosshair X870E Hero“; kurze Wörter und Typennummern bleiben
fn lesbar(s: &str) -> String { s.split_whitespace().map(|w| { if w == "WIFI" { return "WiFi".into() } let c: Vec<char> = w.chars().collect(); if c.len() > 3 && c.iter().all(|c| c.is_ascii_uppercase()) { c[0].to_string() + &w[1..].to_lowercase() } else { w.to_string() } }).collect::<Vec<_>>().join(" ") }
/// „11/22/2026“ in der Sprache der Oberfläche
fn datum(s: &str) -> String { chrono::NaiveDate::parse_from_str(s, "%m/%d/%Y").map(format::datum).unwrap_or_else(|_| s.to_string()) }
pub const EFIVARS: &str = "/sys/firmware/efi/efivars"; const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
pub fn efivar(w: &Wurzel, n: &str) -> Option<Vec<u8>> { w.bytes(&format!("{EFIVARS}/{n}-{GLOBAL}"), 1 << 16).filter(|b| b.len() > 4).map(|b| b[4..].to_vec()) }
pub fn booteintraege(w: &Wurzel) -> Vec<String> { w.ordner(EFIVARS).into_iter().filter_map(|n| { let k = n.strip_suffix(GLOBAL)?.trim_end_matches('-').to_string(); (k.len() == 8 && k.starts_with("Boot") && k[4..].bytes().all(|b| b.is_ascii_hexdigit())).then_some(k) }).collect() }
pub fn lesen(w: &Wurzel) -> Brett {
    let g = |d: &str| w.text(&format!("/sys/class/dmi/id/{d}")).filter(|s| !platzhalter(s)); let mut b = Brett { uefi: w.gibt("/sys/firmware/efi"), eintraege: booteintraege(w).len(), ..Default::default() };
    let sys = g("sys_vendor").unwrap_or_default(); let virt = ["QEMU", "VMware", "innotek", "Xen", "Bochs"].iter().any(|v| sys.starts_with(v)) || g("product_name").is_some_and(|p| p.contains("Virtual Machine") || p.contains("KVM")); let gehaeuse: u32 = w.zahl("/sys/class/dmi/id/chassis_type").unwrap_or(0);
    if virt { b.art = Bauart::Virtuell; b.name = t("Virtuelle Maschine").into(); b.hersteller = hersteller(&sys) }
    else if [8, 9, 10, 14, 30, 31, 32].contains(&gehaeuse) || g("board_name").is_none() {
        // Lenovo schreibt den lesbaren Namen in ein anderes Feld als alle anderen
        if g("board_name").is_some() || gehaeuse != 0 { b.art = Bauart::Tragbar } b.hersteller = hersteller(&sys); let p = if sys.eq_ignore_ascii_case("LENOVO") { g("product_version").or_else(|| g("product_name")) } else { g("product_name") }; b.name = p.unwrap_or_default(); b.fassung = g("board_version").unwrap_or_default()
    } else { b.hersteller = hersteller(&g("board_vendor").unwrap_or_default()); b.name = lesbar(&g("board_name").unwrap_or_default()); b.fassung = g("board_version").unwrap_or_default() }
    b.bios = g("bios_version").unwrap_or_default(); b.bios_datum = g("bios_date").map(|d| datum(&d)).unwrap_or_default();
    b.secure_boot = efivar(w, "SecureBoot").and_then(|v| v.first().copied()).map(|x| x == 1); if w.gibt("/sys/class/tpm/tpm0") { b.tpm = Some(match w.text("/sys/class/tpm/tpm0/tpm_version_major").as_deref() { Some("2") => "TPM 2.0".into(), Some("1") => "TPM 1.2".into(), _ => "TPM".into() }) } b
}
/// Fühler des Mainboards: wo die Werte stehen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fuehler { brett: Option<String>, zweiter: Option<(&'static str, String)>, luefter: Vec<(String, String)>, /// 3,3-Volt-Leitung und BIOS-Batterie
    volt: Option<(String, String)> }
pub fn fuehler(w: &Wurzel) -> Fuehler {
    let chips = hwmon::chips(w); let mut f = Fuehler::default(); let eigene: Vec<_> = chips.iter().filter(|c| ["asusec", "asus_wmi_sensors", "asus", "gigabyte_wmi", "dell_smm", "thinkpad", "cros_ec"].contains(&c.name.as_str()) || ["nct", "it8", "f71"].iter().any(|a| c.name.starts_with(a))).collect();
    // Der Chipsatz von AMD-Mainboards hat einen eigenen Fühler im USB-Controller
    if let Some(c) = chips.iter().find(|c| c.name == "prom21_xhci") { f.zweiter = Some(("Chipsatz", format!("{}/temp1_input", c.ort))) }
    if let Some(c) = chips.iter().find(|c| hwmon::nuvoton(c)) { f.volt = Some((format!("{}/in3_input", c.ort), format!("{}/in8_input", c.ort))) }
    for c in &eigene {
        f.brett = f.brett.take().or_else(|| hwmon::mit_namen(w, &c.ort, "temp", &["Motherboard", "SYSTIN", "System", "Ambient"])); if f.zweiter.is_none() { f.zweiter = [("Chipsatz", ["Chipset", "PCH_CHIP_TEMP"]), ("Spannungswandler", ["VRM", "VRM MOS"])].into_iter().find_map(|(n, l)| hwmon::mit_namen(w, &c.ort, "temp", &l).map(|d| (n, d))) }
        for n in w.ordner(&c.ort).iter().filter_map(|n| n.strip_suffix("_input").filter(|n| n.starts_with("fan"))) { let l = w.text(&format!("{}/{n}_label", c.ort)).unwrap_or_default(); f.luefter.push((l, format!("{}/{n}_input", c.ort))) }
    } f
}
pub struct Umfeld<'a> { pub module: Option<&'a Bestueckung>, pub karten: &'a [Karte], pub platten: &'a [Laufwerk], pub netz: &'a [Adapter], pub funk: &'a Funk }
impl Brett {
    pub fn kopf(&self) -> Kopf { let titel = if self.name.is_empty() { t("Mainboard").to_string() } else { self.name.clone() }; Kopf { art: "board", titel, unter: self.hersteller.clone(), marke: marke(&self.hersteller) } }
    pub fn schutz(&self) -> (String, String) {
        let a = match self.secure_boot { Some(true) => t("Secure Boot ist aktiv"), Some(false) => t("Secure Boot ist ausgeschaltet"), None => t("Kein Secure Boot") }; let b = if self.uefi { "UEFI" } else { t("BIOS ohne UEFI") }; (a.into(), match &self.tpm { Some(x) => format!("{b}, {}", tf("{x} vorhanden", &[("{x}", x)])), None => format!("{b}, {}", t("kein Sicherheitschip")) })
    }
    pub fn liste(&self, w: &Wurzel, f: &Fuehler, u: &Umfeld) -> Liste {
        let e = |art: Art, a: &'static str, b: String, c: String| Eintrag::neu(art, t(a), b, c); let oder = |s: &str| if s.is_empty() { t("Nicht verfügbar").to_string() } else { s.to_string() }; let mut v = vec![];
        if self.art != Bauart::Virtuell { v.push(e("board", "Version", oder(&self.fassung), if self.hersteller.is_empty() { String::new() } else { tf("Hersteller {h}", &[("{h}", &self.hersteller)]) })) }
        v.push(e("bios", "BIOS-Version", oder(&self.bios), if self.bios_datum.is_empty() { String::new() } else { tf("Vom {d}", &[("{d}", &self.bios_datum)]) }));
        v.push(match self.secure_boot { Some(true) => e("shield", "Secure Boot", t("Aktiv").into(), t("Startkette wird geprüft").into()).ton(Ton::Gut), Some(false) => e("shield-aus", "Secure Boot", t("Ausgeschaltet").into(), t("Startkette wird nicht geprüft").into()), None => e("shield-aus", "Secure Boot", t("Nicht verfügbar").into(), String::new()) });
        v.push(match &self.tpm { Some(x) => { let da = w.gibt("/dev/tpmrm0") || w.gibt("/dev/tpm0"); e("tpm", "Sicherheitschip", x.clone(), if da { t("Bereit") } else { t("Erkannt") }.into()).gut(da) } None => e("tpm", "Sicherheitschip", t("Nicht vorhanden").into(), String::new()) });
        v.push(e("os", "Startmodus", if self.uefi { "UEFI" } else { t("BIOS ohne UEFI") }.into(), match self.eintraege { 0 => String::new(), 1 => t("Ein Booteintrag").into(), n => tf("{n} Booteinträge", &[("{n}", &n.to_string())]) }));
        v.push(match u.module.filter(|b| !b.module.is_empty()) { Some(b) if crate::speicher::verloetet(b) => e("ram", "Arbeitsspeicher", t("Fest verlötet").to_string(), String::new()), Some(b) => e("ram", "Speicherplätze", tf("{a} von {b} belegt", &[("{a}", &b.module.iter().filter(|m| m.mb > 0).count().to_string()), ("{b}", &b.module.len().to_string())]), if b.max_mb > 0 { tf("Maximal {g}", &[("{g}", &format::speicher(b.max_mb << 20))]) } else { String::new() }), None => e("ram", "Speicherplätze", t("Nicht verfügbar").into(), String::new()) });
        let mut s = vec![]; let grad = |d: &str| hwmon::grad(w, d).map(format::grad); let zweiter = f.zweiter.as_ref().and_then(|(n, d)| Some(format!("{} {}", t(n), grad(d)?)));
        s.push(match f.brett.as_ref().and_then(|d| grad(d)) { Some(g) => e("temp", "Mainboard-Temperatur", g, zweiter.unwrap_or_default()), None => e("temp", "Mainboard-Temperatur", t("Nicht messbar").into(), zweiter.unwrap_or_else(|| t("kein Sensor").into())) });
        let l: Vec<(String, u32)> = f.luefter.iter().filter_map(|(n, d)| Some((n.clone(), w.zahl::<u32>(d)?))).collect(); let dreht: Vec<&(String, u32)> = l.iter().filter(|l| l.1 > 0 && l.1 < 30_000).collect(); let u_min = |n: u32| tf("{n} U/min", &[("{n}", &n.to_string())]);
        s.push(match dreht.split_first() { Some((a, r)) => e("fan", if a.0.to_lowercase().contains("cpu") { "CPU-Lüfter" } else { "Lüfter" }, u_min(a.1), r.iter().take(2).map(|x| u_min(x.1)).collect::<Vec<_>>().join(", ")), None if !l.is_empty() => e("fan", "Lüfter", t("Steht still").into(), String::new()), None => e("fan", "Lüfter", t("Nicht messbar").into(), t("kein Sensor").into()) });
        if let Some((d3, db)) = &f.volt && let Some(x) = hwmon::volt(w, db).filter(|x| (1.0..4.0).contains(x)) { let leer = x < 2.7; let c = if leer { t("Schwach, bald ersetzen").to_string() } else { hwmon::volt(w, d3).filter(|x| (2.8..3.8).contains(x)).map(|x| tf("3,3-Volt-Leitung {x}", &[("{x}", &format::volt(x))])).unwrap_or_default() }; s.push(e("battery", "BIOS-Batterie", format::volt(x), c)) }
        let nv: Vec<&Laufwerk> = u.platten.iter().filter(|p| p.art == "nvme").collect(); if !nv.is_empty() { let mut st: std::collections::BTreeMap<&str, usize> = Default::default(); for p in &nv { if let Some(x) = p.typ.split("PCIe ").nth(1).and_then(|x| x.split(' ').next()) { *st.entry(x).or_default() += 1 } } s.push(e("nvme", "NVMe-Laufwerke", tf("{n} eingebaut", &[("{n}", &nv.len().to_string())]), st.iter().rev().map(|(k, n)| format!("{n} × PCIe {k}")).collect::<Vec<_>>().join(", "))) }
        for k in u.karten.iter().filter(|k| !k.pcie.is_empty()).take(2) { s.push(e("gpu", "Grafikkarte", k.pcie.clone(), k.name.clone()).marke(k.marke())) }
        for a in u.netz.iter().filter(|a| a.sorte != Sorte::Mobil).take(3) { let (z, ton) = a.stand(); s.push(e(a.art(), if a.sorte == Sorte::Wlan { "WLAN" } else { "Netzwerk" }, a.name.clone(), z).ton(ton).marke(a.marke.clone())) }
        if u.funk.da { s.push(e("bt", "Bluetooth", u.funk.name(), u.funk.stand().0)) }
        Liste { kopf: self.kopf(), gruppen: vec![Gruppe::neu(t("Mainboard und BIOS"), v), Gruppe::neu(t("Sensoren und Anschlüsse"), s)], distros: vec![] }
    }
}
#[cfg(test)]
mod tests { use super::*; #[test] fn namen() { assert_eq!([lesbar("ROG CROSSHAIR X870E HERO"), lesbar("MAG B650 TOMAHAWK WIFI"), lesbar("Z790 AORUS ELITE AX"), lesbar("ÄÖÜX Ünü")], ["ROG Crosshair X870E Hero", "MAG B650 Tomahawk WiFi", "Z790 Aorus Elite AX", "ÄÖÜX Ünü"]); assert_eq!(datum("11/22/2026"), "22. November 2026"); assert_eq!(datum("Quatsch"), "Quatsch") } }
