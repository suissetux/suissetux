// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Installierte Distributionen. Die App hängt dafür nichts ein: Sie liest das laufende System, schon eingehängte Partitionen und die Starteinträge des UEFI.
use crate::{laufwerke::{Mount, Platte, eingehaengt}, mainboard::{booteintraege, efivar}, modell::{Art, Distro, Laufwerk}, text::sauber, texte::{t, tf}, wurzel::Wurzel};
use std::collections::HashMap;

/// `/etc/os-release`: Zeilen „NAME="Wert"“
pub fn os_release(t: &str) -> HashMap<String, String> { t.lines().filter_map(|z| { let (k, v) = z.trim().split_once('=')?; (!k.starts_with('#')).then(|| (k.to_string(), sauber(v.trim_matches(['"', '\'']), 80))) }).collect() }
pub fn lesen(w: &Wurzel, ort: &str) -> Option<HashMap<String, String>> { ["etc/os-release", "usr/lib/os-release"].iter().find_map(|d| w.bytes(&format!("{}/{d}", ort.trim_end_matches('/')), 1 << 16)).map(|b| os_release(&String::from_utf8_lossy(&b))).filter(|o| o.contains_key("NAME")) }
/// Fassung der Paketquellen, etwa „Debian 13.8 (trixie)“: Danach richtet sich, welche fremden Pakete passen
pub fn basis(w: &Wurzel, o: &HashMap<String, String>) -> Option<String> {
    if !o.get("ID_LIKE").is_some_and(|l| l.split_whitespace().any(|x| x == "debian")) { return None }
    let c = sauber(o.get("VERSION_CODENAME").filter(|c| !c.is_empty())?, 40); let v = w.datei("/etc/debian_version").map(|t| sauber(t.trim(), 20)).filter(|v| v.starts_with(|c: char| c.is_ascii_digit())); Some(match v { Some(v) => format!("Debian {v} ({c})"), None => format!("Debian ({c})") })
}
fn version(o: &HashMap<String, String>) -> String { match o.get("VERSION").or(o.get("VERSION_ID")).filter(|v| !v.is_empty()) { Some(v) => tf("Version {v}", &[("{v}", v)]), None => t("Laufend erneuert").into() } }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start { pub name: String, pub partition: String, pub datei: String }
/// Ein Starteintrag des UEFI (`EFI_LOAD_OPTION`)
pub fn start(b: &[u8]) -> Option<Start> {
    let utf16 = |b: &[u8]| -> String { let v: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) }; let laenge = u16::from_le_bytes([*b.get(4)?, *b.get(5)?]) as usize; let r = b.get(6..)?; let name = utf16(r); let mut p = r.get((name.encode_utf16().count() + 1) * 2..)?; p = p.get(..laenge.min(p.len()))?;
    let mut s = Start { name: sauber(&name, 60), ..Default::default() };
    while let [art, unter, a, c, ..] = *p { let n = u16::from_le_bytes([a, c]) as usize; if n < 4 || n > p.len() || art == 0x7f { break } let d = &p[4..n]; match (art, unter) { (4, 1) if d.len() >= 38 && d[37] == 2 => s.partition = guid(&d[20..36]), (4, 4) => s.datei = utf16(d).to_lowercase(), _ => {} } p = &p[n..] } Some(s)
}
fn guid(b: &[u8]) -> String { let h = |r: std::ops::Range<usize>, um: bool| { let mut v = b[r].to_vec(); if um { v.reverse() } v.iter().map(|b| format!("{b:02x}")).collect::<String>() }; format!("{}-{}-{}-{}-{}", h(0..4, true), h(4..6, true), h(6..8, true), h(8..10, false), h(10..16, false)) }
/// Einträge des Mainboards selbst sind keine Betriebssysteme
fn system(n: &str) -> bool { let k = n.to_lowercase(); !k.is_empty() && !["uefi ", "uefi:", "linux firmware updater", "linux-firmware-updater", "setup", "boot menu", "network", "pxe", "usb", "cd", "dvd", "hard drive", "fwupd", "memory test", "diagnos", "recovery"].iter().any(|a| k.starts_with(a)) }

pub fn liste(w: &Wurzel, platten: &[Platte], laufwerke: &[Laufwerk], m: &[Mount]) -> Vec<Distro> {
    let name = |p: &Platte| laufwerke.iter().find(|l| l.kennung == p.name).map(|l| l.name.clone()).unwrap_or_default(); let art = |p: &Platte| -> Art { laufwerke.iter().find(|l| l.kennung == p.name).map(|l| l.art).unwrap_or("ssd") }; let wo = |p: &Platte, n: u32| { let l = name(p); if n == 0 { l } else { tf("{l}, Partition {n}", &[("{l}", &l), ("{n}", &n.to_string())]) } }; let mut v = vec![];
    let daraus = |o: &HashMap<String, String>, ort: String, art, laeuft| Distro { name: o.get("NAME").cloned().unwrap_or_default(), version: version(o), ort, art, stand: if laeuft { t("Läuft gerade") } else { t("Installiert") }.into(), laeuft, logo: o.get("LOGO").filter(|l| l.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))).cloned().unwrap_or_default() };
    // Alles, was eingehängt ist, mit seinem Ort
    let da: Vec<(&Platte, u32, &Mount)> = platten.iter().flat_map(|p| p.partitionen.iter().flat_map(move |q| q.blaetter.iter().filter_map(move |b| Some((p, q.nummer, eingehaengt(m, b)?))))).collect();
    if let Some(o) = lesen(w, "/") { let (ort, a) = da.iter().find(|d| d.2.ort == "/").map(|d| (wo(d.0, d.1), art(d.0))).unwrap_or((String::new(), "ssd")); v.push(daraus(&o, ort, a, true)) }
    for (p, n, e) in &da { if e.ort != "/" && !["/boot", "/boot/efi", "/home", "/usr", "/var"].contains(&e.ort.as_str()) && let Some(o) = lesen(w, &e.ort) { v.push(daraus(&o, wo(p, *n), art(p), false)) } }
    // Starteinträge: Der Name stammt vom Installer, darum steht „vermutlich“ dabei. Was zum laufenden oder zu einem schon gefundenen System gehört, fällt weg.
    let jetzt = efivar(w, "BootCurrent").and_then(|b| Some(format!("Boot{:04X}", u16::from_le_bytes([*b.first()?, *b.get(1)?])))); let alle: Vec<(String, Start)> = booteintraege(w).into_iter().filter_map(|k| { let s = start(&efivar(w, &k)?)?; Some((k, s)) }).collect(); let eigener = jetzt.and_then(|j| alle.iter().find(|a| a.0.eq_ignore_ascii_case(&j)).map(|a| a.1.clone()));
    for (_, s) in &alle {
        if !system(&s.name) || eigener.as_ref().is_some_and(|e| e.partition == s.partition && e.datei == s.datei) { continue } let Some((p, q)) = platten.iter().find_map(|p| p.partitionen.iter().find(|q| !s.partition.is_empty() && q.uuid == s.partition).map(|q| (p, q))) else { continue };
        let n = if s.name == "Windows Boot Manager" { "Windows".to_string() } else if s.name.chars().next().is_some_and(char::is_lowercase) { let mut c = s.name.chars(); c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } else { s.name.clone() };
        if v.iter().any(|d| d.name.eq_ignore_ascii_case(&n) && d.ort.starts_with(&name(p))) || v.iter().any(|d| !d.laeuft && d.ort == wo(p, q.nummer)) { continue } v.push(Distro { version: t("Laut Starteintrag des Computers").into(), ort: wo(p, q.nummer), art: art(p), stand: t("Vermutlich installiert").into(), laeuft: false, logo: String::new(), name: n })
    }
    for p in platten { for q in &p.partitionen { if q.dateisystem == "crypto_LUKS" && !q.blaetter.iter().any(|b| b.entsperrt) { v.push(Distro { name: t("Verschlüsselte Partition").into(), version: t("Inhalt unbekannt, solange sie gesperrt ist").into(), ort: wo(p, q.nummer), art: "shield", stand: t("Verschlüsselt").into(), laeuft: false, logo: String::new() }) } } } v
}
#[cfg(test)]
pub mod tests { use super::*;
    /// Erfundener Eintrag mit Partition und Startdatei
    pub fn eintrag(name: &str, datei: &str) -> Vec<u8> {
        let z = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>(); let mut p = vec![4, 1, 42, 0]; p.extend(1u32.to_le_bytes()); p.extend([0; 16]); p.extend([0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]); p.extend([2, 2]); let d = z(datei); p.extend([4, 4]); p.extend((d.len() as u16 + 4).to_le_bytes()); p.extend(d); p.extend([0x7f, 0xff, 4, 0]);
        let mut b = vec![1, 0, 0, 0]; b.extend((p.len() as u16).to_le_bytes()); b.extend(z(name)); b.extend(p); b
    }
    #[test] fn starteintraege() {
        let b = eintrag("ubuntu", "\\EFI\\ubuntu\\shimx64.efi"); assert_eq!(start(&b).unwrap(), Start { name: "ubuntu".into(), partition: "00112233-4455-6677-8899-aabbccddeeff".into(), datei: "\\efi\\ubuntu\\shimx64.efi".into() });
        for n in 0..b.len() { start(&b[..n]); } let mut z = 0x1234_5678_9abc_def1u64; for _ in 0..20000 { let mut k = b.clone(); for _ in 0..4 { z ^= z << 13; z ^= z >> 7; z ^= z << 17; let i = z as usize % k.len(); k[i] = (z >> 32) as u8 } start(&k); } assert!(!system("UEFI OS") && !system("USB Key") && system("ubuntu") && system("Windows Boot Manager"));
    }
}
