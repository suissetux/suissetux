// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Laufwerke aus /sys, /proc und der udev-Datenbank. Die App hängt nichts ein, wirft nichts aus, schreibt nie und weckt keine Platte.
use crate::{format, grafik, hwmon, modell::{Laufwerk, Teil, Waerme}, text::{geraetename, marke, sauber, udev as klar}, texte::{t, tf}, udev, wurzel::Wurzel};
use std::{collections::HashMap, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mount { pub nummer: String, pub ort: String, pub art: String, pub quelle: String }
/// Was wo eingehängt ist
pub fn mounts(w: &Wurzel) -> Vec<Mount> {
    let oktal = |s: &str| { let b = s.as_bytes(); let (mut v, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'\\' && let Some(z) = s.get(i + 1..i + 4).and_then(|h| u8::from_str_radix(h, 8).ok()) { v.push(z); i += 4 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into_owned() };
    w.datei("/proc/self/mountinfo").unwrap_or_default().lines().filter_map(|z| { let (a, b) = z.split_once(" - ")?; let a: Vec<&str> = a.split(' ').collect(); let mut b = b.split(' '); Some(Mount { nummer: a.get(2)?.to_string(), ort: oktal(a.get(4)?), art: b.next()?.to_string(), quelle: oktal(b.next()?) }) }).collect()
}
/// Ein Blockgerät am Ende der Kette: die Partition selbst, der entsperrte Inhalt oder ein LVM-Band
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blatt { pub ort: String, pub name: String, pub nummer: String, pub namen: Vec<String>, pub entsperrt: bool }
fn blaetter(w: &Wurzel, ort: &str, name: &str, tiefe: u8) -> Vec<Blatt> {
    let halter = w.ordner(&format!("{ort}/holders")); if tiefe < 6 && !halter.is_empty() { let krypt = |h: &str| w.text(&format!("/sys/block/{h}/dm/uuid")).is_some_and(|u| u.starts_with("CRYPT-")); return halter.iter().flat_map(|h| { let k = krypt(h); blaetter(w, &format!("/sys/block/{h}"), h, tiefe + 1).into_iter().map(move |mut b| { b.entsperrt |= k; b }) }).collect() }
    let mut namen = vec![format!("/dev/{name}")]; if let Some(d) = w.text(&format!("{ort}/dm/name")) { namen.push(format!("/dev/mapper/{d}")) } vec![Blatt { nummer: w.text(&format!("{ort}/dev")).unwrap_or_default(), ort: ort.into(), name: name.into(), namen, entsperrt: false }]
}
/// Kürzester Ort, an dem ein Gerät eingehängt ist. Btrfs hat eigene Nummern, dort zählt der Gerätename; so zählen Unterbände nur einmal.
pub fn eingehaengt<'a>(m: &'a [Mount], b: &Blatt) -> Option<&'a Mount> { m.iter().filter(|m| m.nummer == b.nummer || b.namen.contains(&m.quelle)).min_by_key(|m| m.ort.len()) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Partition { pub nummer: u32, pub ort: String, pub name: String, pub gross: u64, pub dateisystem: String, pub label: String, pub gpt_art: String, pub gpt_name: String, pub uuid: String, pub blaetter: Vec<Blatt> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Platte { pub name: String, pub ort: String, pub nummer: String, pub gross: u64, pub partitionen: Vec<Partition>, udev: HashMap<String, String> }
/// Alle echten Laufwerke mit ihren Partitionen
pub fn platten(w: &Wurzel) -> Vec<Platte> {
    w.ordner("/sys/block").into_iter().filter(|n| !["loop", "ram", "zram", "dm-", "md", "nbd", "drbd"].iter().any(|p| n.starts_with(p)) && !(n.starts_with("mmcblk") && (n.contains("boot") || n.contains("rpmb")))).map(|name| {
        let ort = format!("/sys/block/{name}"); let nummer = w.text(&format!("{ort}/dev")).unwrap_or_default(); let gross = w.zahl::<u64>(&format!("{ort}/size")).unwrap_or(0).saturating_mul(512); let u = udev::lesen(w, &format!("b{nummer}"));
        let partition = |ort: String, n: &str, nr: u32| { let nummer = w.text(&format!("{ort}/dev")).unwrap_or_default(); let u = udev::lesen(w, &format!("b{nummer}")); let g = |k: &str| u.get(k).map(|s| klar(s)).unwrap_or_default(); Partition { nummer: nr, name: n.into(), gross: w.zahl::<u64>(&format!("{ort}/size")).unwrap_or(0).saturating_mul(512), dateisystem: g("ID_FS_TYPE"), label: u.get("ID_FS_LABEL_ENC").or(u.get("ID_FS_LABEL")).map(|s| klar(s)).unwrap_or_default(), gpt_art: g("ID_PART_ENTRY_TYPE"), gpt_name: g("ID_PART_ENTRY_NAME"), uuid: g("ID_PART_ENTRY_UUID").to_lowercase(), blaetter: blaetter(w, &ort, n, 0), ort } };
        let mut p: Vec<Partition> = w.ordner(&ort).into_iter().filter(|n| n.starts_with(name.as_str())).filter_map(|n| { let o = format!("{ort}/{n}"); let nr = w.zahl(&format!("{o}/partition"))?; Some(partition(o, &n, nr)) }).collect(); p.sort_by_key(|p| p.nummer);
        // Ohne Einteilung ist das ganze Laufwerk ein Dateisystem
        if p.is_empty() && gross > 0 { let g = partition(ort.clone(), &name, 0); if !g.dateisystem.is_empty() || g.blaetter.iter().any(|b| b.entsperrt) { p.push(g) } }
        Platte { name, ort, nummer, gross, partitionen: p, udev: u }
    }).collect()
}
const EFI: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
/// Verständlicher Name einer Partition
pub fn partitionsname(p: &Partition, einhang: Option<&str>) -> String {
    match einhang { Some("/") => return t("System").into(), Some("/boot") => return "Boot".into(), Some("/boot/efi" | "/efi" | "/boot/EFI") => return "EFI".into(), Some("/home") => return t("Persönliche Daten").into(), _ => {} }
    if p.gpt_art == EFI { return "EFI".into() }
    if p.dateisystem == "swap" { return t("Auslagerung").into() } let guter = |s: &str| !s.is_empty() && !["primary", "Linux filesystem", "Basic data partition", "Microsoft basic data"].contains(&s);
    if guter(&p.label) { return p.label.clone() }
    if let Some(o) = einhang.and_then(|e| e.rsplit('/').next()).filter(|o| !o.is_empty() && o.len() < 36) { return sauber(o, 36) }
    if guter(&p.gpt_name) { return p.gpt_name.clone() }
    if p.nummer == 0 { return t("Ohne Namen").into() } tf("Partition {n}", &[("{n}", &p.nummer.to_string())])
}
/// (gross, belegt, frei) des eingehängten Dateisystems. Netzlaufwerke werden nie gefragt, sie könnten hängen
fn belegung(w: &Wurzel, ort: &str) -> Option<(u64, u64, u64)> { let s = rustix::fs::statvfs(w.pfad(ort)).ok()?; let f = s.f_frsize.max(1); (s.f_blocks > 0).then(|| (s.f_blocks * f, s.f_blocks.saturating_sub(s.f_bfree) * f, s.f_bavail * f)) }

/// Ordner des USB-Geräts oberhalb eines Blockgeräts
fn usb_ort(w: &Wurzel, ort: &str) -> Option<String> { let mut z = w.ziel(ort)?; while let Some((o, _)) = z.rsplit_once('/') { if o.is_empty() { return None }
if w.gibt(&format!("{o}/bcdDevice")) && w.gibt(&format!("{o}/speed")) { return Some(o.into()) } z = o.into() } None }
fn eines(w: &Wurzel, p: &Platte, m: &[Mount]) -> Option<Laufwerk> {
    let o = &p.ort; let g = |d: &str| w.text(&format!("{o}/{d}")); let u = |k: &str| p.udev.get(k).map(String::as_str).unwrap_or(""); let dreht = g("queue/rotational").as_deref() == Some("1"); let raus = g("removable").as_deref() == Some("1"); let n = p.name.as_str(); let pfad = w.ziel(o).unwrap_or_default(); let usb = usb_ort(w, o);
    let modell = || { let m = g("device/model").unwrap_or_default(); let v = g("device/vendor").filter(|v| !v.starts_with("ATA") && !v.starts_with("0x") && *v != "Generic" && *v != "USB"); let lang = u("ID_MODEL"); let m = if pfad.contains("/ata") && lang.len() > m.len() { lang.to_string() } else { m }; geraetename(v.as_deref().unwrap_or(""), &m) };
    let usbtempo = || usb.as_ref().and_then(|o| w.zahl::<f64>(&format!("{o}/speed"))).map(|s| format!("USB {}", format::leitung(s))).unwrap_or_else(|| "USB".into()); let hat = |k: &str| u(k) == "1";
    let (art, ersatz, typ): (_, &'static str, String) = if n.starts_with("nvme") {
        // Über Netz oder in einer VM gibt es keine PCIe-Leitung
        let l = grafik::pcie(w, &format!("{o}/device/device")); ("nvme", "NVMe-SSD", if l.is_empty() { "NVMe".into() } else { format!("NVMe, {l}") })
    } else if n.starts_with("mmcblk") { if g("device/type").as_deref() == Some("MMC") { ("ssd", "Interner Speicher", "eMMC".into()) } else { ("sd", "Speicherkarte", t("Im Kartenleser").into()) } }
    else if n.starts_with("sr") { let bd = p.udev.keys().any(|k| k.starts_with("ID_CDROM_BD")); let schreibt = ["ID_CDROM_BD_R", "ID_CDROM_BD_RE", "ID_CDROM_DVD_R", "ID_CDROM_DVD_RW", "ID_CDROM_DVD_PLUS_R", "ID_CDROM_CD_R"].iter().any(|k| hat(k)); (if bd { "bluray" } else { "dvd" }, if bd { "Blu-ray-Laufwerk" } else { "DVD-Laufwerk" }, if usb.is_some() { usbtempo() } else if schreibt { t("Brenner").into() } else { "SATA".into() }) }
    else if n.starts_with("fd") { ("floppy", "Diskettenlaufwerk", String::new()) }
    else if usb.is_some() {
        let karte = p.udev.keys().any(|k| k.starts_with("ID_DRIVE_FLASH")) || { let m = modell().to_lowercase(); raus && ["card", "sd/", "reader", "sd-", "sdxc", "microsd"].iter().any(|k| m.contains(k)) };
        if karte { ("sd", "Speicherkarte", usbtempo()) } else if raus { ("usb", "USB-Stick", usbtempo()) } else if dreht { ("exthdd", "Externe Festplatte", usbtempo()) } else { ("exthdd", "Externe SSD", usbtempo()) }
    } else if n.starts_with("vd") || n.starts_with("xvd") || modell().contains("QEMU") || modell().contains("VBOX") { ("ssd", "Virtuelles Laufwerk", t("In einer virtuellen Maschine").into()) }
    else {
        let s = pfad.split('/').find(|t| t.strip_prefix("ata").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))).and_then(|a| w.text(&format!("/sys/class/ata_link/link{}/sata_spd", &a[3..]))).filter(|s| s.starts_with(|c: char| c.is_ascii_digit())).map(|s| format!("SATA {} Gb/s", format::knapp(s.split_whitespace().next().and_then(|z| z.parse().ok()).unwrap_or(0.0), 1))).unwrap_or_else(|| "SATA".into());
        let rpm: u32 = u("ID_ATA_ROTATION_RATE_RPM").parse().unwrap_or(0); if dreht { ("hdd", "Festplatte", if rpm > 0 { format!("{s}, {}", tf("{n} U/min", &[("{n}", &rpm.to_string())])) } else { s }) } else { ("ssd", "SATA-SSD", s) }
    };
    let optisch = n.starts_with("sr"); let leer = p.gross == 0 || optisch && !hat("ID_CDROM_MEDIA"); if n.starts_with("fd") && leer { return None } let name = modell(); let marke = marke(&name);
    let teile = if leer { vec![] } else { p.partitionen.iter().flat_map(|q| {
        let mehrere = q.blaetter.len() > 1; q.blaetter.iter().map(move |b| (q, b, mehrere))
    }).map(|(q, b, mehrere)| {
        let e = eingehaengt(m, b); let zu = q.dateisystem == "crypto_LUKS" && !b.entsperrt; let voll = e.and_then(|e| belegung(w, &e.ort)); let mut label = q.clone(); if b.entsperrt || mehrere { let u = udev::lesen(w, &format!("b{}", b.nummer)); label.label = u.get("ID_FS_LABEL_ENC").map(|s| klar(s)).unwrap_or_default(); label.dateisystem = u.get("ID_FS_TYPE").cloned().unwrap_or_default() }
        Teil { name: partitionsname(&label, e.map(|e| e.ort.as_str())), gross: if mehrere { w.zahl::<u64>(&format!("{}/size", b.ort)).unwrap_or(0).saturating_mul(512) } else { q.gross }, belegt: voll.map(|v| v.1), frei: voll.map(|v| v.2), verschluesselt: zu, auslagerung: label.dateisystem == "swap" }
    }).collect() };
    Some(Laufwerk { kennung: p.name.clone(), art, name: if name.is_empty() { t(ersatz).into() } else { name }, typ, waerme: Waerme::KeinSensor, gross: p.gross, teile, marke, firmware: g("device/firmware_rev").or_else(|| g("device/rev")).unwrap_or_default(), leer })
}

/// Liest alles neu und merkt sich, welche Festplatte gerade arbeitet
#[derive(Default)]
pub struct Leser { tun: HashMap<String, (String, Instant, Option<f32>)> }
/// So lange nach der letzten Arbeit gilt eine Festplatte noch als wach
const WACH: Duration = Duration::from_secs(45);
impl Leser {
    pub fn lesen(&mut self, w: &Wurzel) -> Vec<Laufwerk> {
        let m = mounts(w); let mut v: Vec<Laufwerk> = platten(w).iter().filter_map(|p| { let mut l = eines(w, p, &m)?; l.waerme = self.waerme(w, p, l.art); Some(l) }).collect();
        // Leere Kartenleser mit vielen Fächern stünden sonst mehrfach da
        let mut leere = 0; v.retain(|l| !(l.leer && l.art == "sd") || { leere += 1; leere == 1 });
        let mut zahl: HashMap<String, u32> = HashMap::new(); for l in &mut v { let n = zahl.entry(l.name.clone()).or_default(); *n += 1; if *n > 1 { l.name = format!("{} {n}", l.name) } }
        // Zuerst das Laufwerk mit dem laufenden System
        let system = |l: &Laufwerk| l.teile.iter().any(|t| t.name == crate::texte::t("System") && t.belegt.is_some()); let rang = |l: &Laufwerk| ["nvme", "ssd", "hdd", "exthdd", "usb", "sd", "bluray", "dvd", "floppy"].iter().position(|a| *a == l.art); v.sort_by_key(|l| (!system(l), rang(l))); v
    }
    fn waerme(&mut self, w: &Wurzel, p: &Platte, art: &str) -> Waerme {
        let geraet = format!("{}/device", p.ort); let Some(h) = hwmon::von_geraet(w, &geraet) else { return Waerme::KeinSensor }; let lesen = || hwmon::grad(w, &format!("{h}/temp1_input"));
        if w.text(&format!("{geraet}/power/runtime_status")).is_some_and(|s| s == "suspended") || w.text(&format!("{geraet}/device/power/runtime_status")).is_some_and(|s| s == "suspended") { return Waerme::Ruht }
        if art != "hdd" && art != "exthdd" { return lesen().map_or(Waerme::KeinSensor, Waerme::Grad) }
        // Eine Festplatte nur fragen, wenn sie ohnehin gerade etwas getan hat: Sonst liefe sie an oder schliefe nie ein
        let jetzt = Instant::now(); let stand = w.text(&format!("{}/stat", p.ort)).unwrap_or_default(); let neu = lesen; match self.tun.get_mut(&p.name) {
            None => { self.tun.insert(p.name.clone(), (stand, jetzt.checked_sub(WACH).unwrap_or(jetzt), None)); Waerme::Ruht }
            Some(e) => { if e.0 != stand { *e = (stand, jetzt, neu()) }
            if jetzt.duration_since(e.1) < WACH { e.2.map_or(Waerme::KeinSensor, Waerme::Grad) } else { Waerme::Ruht } }
        }
    }
}
/// Ändert sich, sobald etwas ein- oder ausgesteckt oder eingehängt wird; billig genug für jede Sekunde
pub fn merkmal(w: &Wurzel) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); for n in w.ordner("/sys/block") { if n.starts_with("loop") { continue } w.text(&format!("/sys/block/{n}/size")).hash(&mut h); n.hash(&mut h) } for m in mounts(w) { if m.quelle.starts_with('/') { (m.ort, m.quelle).hash(&mut h) } } h.finish()
}
