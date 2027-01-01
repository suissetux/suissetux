// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Erkennt Prozessor, Grafik, Speicher, Secure Boot und Laufwerke. Liest nur, schreibt nichts.
use crate::lauf::oder_leer;
use systeme::laufwerk::{kinder, text, untersuche, zahl};
use protokoll::*;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::read_to_string;
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

pub fn hardware() -> Hardware {
    let (prozessor, x3d) = prozessor(); let g = grafik(); let mib = ram_mib();
    Hardware { prozessor, x3d, grafik: g.name.clone(), nvidia: g.nvidia, ram_gb: ram_gb(mib), swap_gb: swap_gb(mib), secureboot: secureboot(), laufwerke: laufwerke(), andere: andere() }
}
#[cfg(feature = "pruefung")]
fn vorgabe(n: &str) -> Option<String> { std::env::var(n).ok() }

fn prozessor() -> (String, bool) {
    let roh = read_to_string("/proc/cpuinfo").unwrap_or_default();
    #[allow(unused_mut)] let mut n = roh.lines().find_map(|z| z.strip_prefix("model name").and_then(|r| r.split_once(':')).map(|x| x.1.trim().to_owned())).unwrap_or_else(|| std::env::consts::ARCH.into());
    #[cfg(feature = "pruefung")] if let Some(v) = vorgabe("PRUEF_CPU") { n = v }
    let x3d = x3d(&n);
    (prozessor_name(&n), x3d)
}
/// Prozessoren, bei denen nur ein Teil der Kerne den grossen Cache hat. Beim 9950X3D2 haben ihn alle, dort gibt es nichts zu bevorzugen.
fn x3d(n: &str) -> bool { ["7900X3D", "7950X3D", "9900X3D", "9950X3D"].iter().any(|m| n.contains(m)) && !n.contains("X3D2") }
fn prozessor_name(n: &str) -> String {
    let mut n = n.replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace(" CPU", "").replace(" Processor", "");
    for t in [" @", " with ", " w/"] { if let Some(i) = n.find(t) { n.truncate(i); } }
    let w: Vec<&str> = n.split_whitespace().filter(|w| !w.ends_with("-Core") && !matches!(*w, "AMD" | "Intel" | "Gen") && !(w.ends_with("th") && w.len() == 4)).collect();
    w.join(" ")
}
/// Tatsächlich verfügbarer Speicher in MiB
pub fn ram_mib() -> u64 { read_to_string("/proc/meminfo").unwrap_or_default().lines().find_map(|z| z.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024 }
/// Eingebaute Grösse: der Kern zieht einen kleinen Teil ab, darum auf die nächste übliche Stufe aufrunden
fn ram_gb(mib: u64) -> u32 { let g = mib.div_ceil(1024) as u32; let s = match g { 0..=8 => 1, 9..=32 => 2, _ => 4 }; g.div_ceil(s) * s }

pub struct Grafik { pub name: String, pub nvidia: Nvidia, pub amd: bool, pub intel: bool, /** Kernmodule der übrigen Karten für den frühen Start */ pub module: Vec<&'static str> }
pub fn grafik() -> Grafik {
    #[allow(unused_mut)] let mut roh = oder_leer(&["lspci", "-Dmmnnk"]);
    #[cfg(feature = "pruefung")] if let Some(v) = vorgabe("PRUEF_GPU") { roh = v }
    grafik_aus(&roh, modul_von)
}
/// Kernmodul, das diese Karte wirklich verwendet: das laufende, sonst das laut Kernel passende (etwa beim Start mit nomodeset).
/// Neue Intel-Karten brauchen xe statt i915, sehr alte AMD-Karten radeon statt amdgpu.
fn modul_von(platz: &str) -> Option<String> {
    let p = format!("/sys/bus/pci/devices/{platz}");
    if let Ok(z) = std::fs::read_link(format!("{p}/driver/module")) { return z.file_name().map(|n| n.to_string_lossy().into_owned()) }
    let a = std::fs::read_to_string(format!("{p}/modalias")).ok()?;
    oder_leer(&["modprobe", "-R", a.trim()]).lines().next().map(str::to_owned)
}
/// Offene NVIDIA-Kernmodule unterstützen Karten ab Turing (Gerätenummer 1E00)
fn grafik_aus(roh: &str, laeuft: impl Fn(&str) -> Option<String>) -> Grafik {
    let mut g = Grafik { name: String::new(), nvidia: Nvidia::Keine, amd: false, intel: false, module: vec![] };
    let mut namen = vec![];
    for z in roh.lines() {
        let f: Vec<&str> = z.split('"').collect();
        if f.len() < 6 || !["[0300]", "[0302]", "[0380]"].iter().any(|k| f[1].ends_with(k)) { continue }
        let nr = |s: &str| s.rsplit_once('[').and_then(|x| u32::from_str_radix(x.1.trim_end_matches(']'), 16).ok()).unwrap_or(0);
        let modul = |bekannt: &[&'static str]| { let m = laeuft(f[0].trim()); *bekannt.iter().find(|b| m.as_deref() == Some(b)).unwrap_or(&bekannt[0]) };
        let rang = match nr(f[3]) {
            0x10de => { g.nvidia = if nr(f[5]) >= 0x1e00 { Nvidia::Aktuell } else { Nvidia::Alt }; 0 }
            0x1002 => { g.amd = true; g.module.push(modul(&["amdgpu", "radeon"])); 1 }
            0x8086 => { g.intel = true; g.module.push(modul(&["i915", "xe"])); 2 }
            _ => 3,
        };
        namen.push((rang, karten_name(f[5])));
    }
    g.module.dedup();
    // Eine AMD-Karte mit eigenem Namen zeigen wir vor dem Grafikteil im Prozessor
    namen.sort_by_key(|n| n.0);
    g.name = namen.into_iter().next().map_or_else(|| "–".into(), |n| n.1);
    g
}
fn karten_name(s: &str) -> String {
    let s = s.rsplit_once(" [").map_or(s, |x| x.0); // Gerätenummer weg
    let s = match (s.rfind('['), s.rfind(']')) { (Some(a), Some(b)) if a < b => &s[a + 1..b], _ => s };
    s.split(" / ").next().unwrap_or(s).trim().chars().take(40).collect()
}

fn efi(name: &str) -> Option<u8> { std::fs::read(format!("/sys/firmware/efi/efivars/{name}-8be4df61-93ca-11d2-aa0d-00e098032b8c")).ok()?.get(4).copied() }
pub fn secureboot() -> SecureBoot {
    if !std::path::Path::new("/sys/firmware/efi/efivars").exists() { return SecureBoot::KeinUefi }
    match (efi("SetupMode"), efi("SecureBoot")) { (Some(1), _) => SecureBoot::Einrichtbar, (_, Some(1)) => SecureBoot::Aktiv, _ => SecureBoot::Aus }
}

fn eingehaengt(v: &Value) -> bool { v["mountpoints"].as_array().is_some_and(|m| m.iter().any(|x| !x.is_null())) || kinder(v).iter().any(eingehaengt) }

fn enthaelt(v: &Value, pfad: &str) -> bool { text(v, "path") == pfad || kinder(v).iter().any(|k| enthaelt(k, pfad)) }

use systeme::laufwerk::Merk;
/// Schon untersuchte Laufwerke, damit nicht alle paar Sekunden neu eingehängt wird
static BEKANNT: LazyLock<Mutex<HashMap<String, Merk>>> = LazyLock::new(Mutex::default);

/// Andere startbare Systeme. Neu gesucht wird nur, wenn sich an den Laufwerken etwas ändert
fn andere() -> Vec<Anderes> {
    static STAND: Mutex<Option<(String, Vec<Anderes>)>> = Mutex::new(None);
    let jetzt = oder_leer(&["lsblk", "-nro", "PATH,SIZE,SERIAL,UUID"]); let mut s = STAND.lock().unwrap_or_else(PoisonError::into_inner);
    if s.as_ref().is_none_or(|x| x.0 != jetzt) { *s = Some((jetzt, systeme::laufwerk::starter("").into_iter().map(|s| s.was).collect())) } s.as_ref().map(|x| x.1.clone()).unwrap_or_default()
}
pub fn laufwerke() -> Vec<Laufwerk> {
    let medium = oder_leer(&["findmnt", "-nro", "SOURCE", "/run/initramfs/live"]);
    // Ohne Baum wüssten wir nicht, welche Partition zu welchem Laufwerk gehört: dann lieber keines anbieten
    let Some(alle) = systeme::laufwerk::alle() else { eprintln!("lsblk ohne Baum"); return vec![] };
    let mut l: Vec<Laufwerk> = alle.iter().filter_map(|d| laufwerk(d, medium.trim())).collect();
    l.sort_by_key(|l| (l.sperre.is_some(), matches!(l.art, LaufwerkArt::Usb | LaufwerkArt::Extern)));
    l
}
/// Anschluss im PC, an dem ein Laufwerk hängt („pci-0000:00:14.0-usb-0:3:1.0-scsi-0:0:0:0“); leer, wenn udev keinen nennt
fn anschluss(ort: &Path, pfad: &str) -> String {
    let mut v: Vec<String> = std::fs::read_dir(ort).into_iter().flatten().flatten().filter(|e| std::fs::canonicalize(e.path()).is_ok_and(|p| p == Path::new(pfad))).map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v.into_iter().next().unwrap_or_default()
}
fn laufwerk(d: &Value, medium: &str) -> Option<Laufwerk> {
    let (pfad, bytes) = (text(d, "path"), zahl(d, "size"));
    if text(d, "type") != "disk" || bytes < 1_000_000_000 || ["/dev/zram", "/dev/loop", "/dev/fd", "/dev/ram"].iter().any(|p| pfad.starts_with(p)) || pfad.contains("boot") { return None }
    let art = match text(d, "tran").as_str() { "nvme" => LaufwerkArt::Nvme, "usb" if d["rm"].as_bool() == Some(true) => LaufwerkArt::Usb, "usb" => LaufwerkArt::Extern, _ if d["rota"].as_bool() == Some(true) => LaufwerkArt::Festplatte, _ => LaufwerkArt::Ssd };
    let sperre = if !medium.is_empty() && enthaelt(d, medium) { Some(Sperre::Installationsmedium) } else if eingehaengt(d) { Some(Sperre::InGebrauch) } else if d["ro"].as_bool() == Some(true) { Some(Sperre::Schreibgeschuetzt) } else if bytes < MIN_BYTES { Some(Sperre::ZuKlein) } else { None };
    let kennung = format!("{pfad}{}{}", text(d, "serial"), kinder(d).iter().map(|k| text(k, "uuid") + &text(k, "path")).collect::<String>());
    let (belegt, inhalt) = if sperre.is_some() { (None, vec![]) } else {
        let mut b = BEKANNT.lock().unwrap_or_else(PoisonError::into_inner);
        b.entry(kennung).or_insert_with(|| untersuche(d)).clone()
    };
    let mut modell = text(d, "model").replace('_', " "); if modell.is_empty() { modell = pfad.trim_start_matches("/dev/").to_owned() }
    let ort = format!("{} {}", text(d, "wwn"), anschluss(Path::new("/dev/disk/by-path"), &pfad));
    Some(Laufwerk { pfad, modell, serie: text(d, "serial"), ort, bytes, belegt, art, inhalt, sperre })
}
#[cfg(test)]
mod tests {
    use super::*;
    use systeme::laufwerk::blaetter;
    #[test] fn anschluss_im_pc() {
        let o = std::env::temp_dir().join(format!("sx-anschluss-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("by-path")).unwrap(); let p = |n: &str| o.join(n).to_string_lossy().into_owned();
        for n in ["sda", "sdb"] { std::fs::write(o.join(n), "").unwrap() } for (n, z) in [("pci-2", "../sdb"), ("pci-1", "../sda"), ("pci-1-zweit", "../sda"), ("weg", "../fehlt")] { std::os::unix::fs::symlink(z, o.join("by-path").join(n)).unwrap() }
        let echt = |n: &str| std::fs::canonicalize(p(n)).unwrap().to_string_lossy().into_owned(); assert_eq!((anschluss(&o.join("by-path"), &echt("sda")), anschluss(&o.join("by-path"), &echt("sdb"))), ("pci-1".into(), "pci-2".into())); assert_eq!(anschluss(&o.join("leer"), &echt("sda")), ""); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn cpu() {
        for (a, b) in [("AMD Ryzen 7 9700X 8-Core Processor", "Ryzen 7 9700X"), ("13th Gen Intel(R) Core(TM) i7-13700K", "Core i7-13700K"), ("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz", "Core i5-8250U"), ("AMD Ryzen 7 7840U w/ Radeon 780M Graphics", "Ryzen 7 7840U")] { assert_eq!(prozessor_name(a), b) }
    }
    #[test] fn grosser_cache() { for (n, x) in [("AMD Ryzen 9 9950X3D 16-Core Processor", true), ("AMD Ryzen 9 7950X3D", true), ("AMD Ryzen 7 9800X3D", false), ("AMD Ryzen 9 9950X3D2", false), ("AMD Ryzen 9 9950X", false)] { assert_eq!(x3d(n), x, "{n}") } }
    #[test] fn ram() { for (m, g) in [(94_000, 92), (95_500, 96), (31_900, 32), (15_800, 16), (7_700, 8), (3_900, 4), (128_600, 128)] { assert_eq!(ram_gb(m), g, "{m}") } }
    #[test] fn teile() {
        let d: Value = serde_json::from_str(r#"{"path":"/dev/sda","type":"disk","children":[{"path":"/dev/sda1","fstype":"vfat"},{"path":"/dev/sda2","fstype":"LVM2_member","children":[{"path":"/dev/mapper/a","fstype":"ext4"},{"path":"/dev/mapper/b","fstype":"crypto_LUKS","children":[{"path":"/dev/mapper/c"}]}]}]}"#).unwrap();
        let mut v = vec![]; blaetter(&d, &mut v); assert_eq!(v.iter().map(|x| text(x, "path")).collect::<Vec<_>>(), ["/dev/sda1", "/dev/mapper/a", "/dev/mapper/b"]);
        let leer: Value = serde_json::from_str(r#"{"path":"/dev/sdb","type":"disk"}"#).unwrap(); let mut v = vec![]; blaetter(&leer, &mut v); assert_eq!(v.len(), 1);
    }
    #[test] fn sperren() {
        let d: Value = serde_json::from_str(r#"{"path":"/dev/sda","size":100000000000,"type":"disk","tran":"usb","mountpoints":[null],"children":[{"path":"/dev/sda1","type":"part","mountpoints":[null],"children":[{"path":"/dev/mapper/x","type":"crypt","mountpoints":["/home"]}]}]}"#).unwrap();
        assert_eq!(laufwerk(&d, "").unwrap().sperre, Some(Sperre::InGebrauch)); assert_eq!(laufwerk(&d, "/dev/sda1").unwrap().sperre, Some(Sperre::Installationsmedium));
        let art = |x: &str| laufwerk(&serde_json::from_str(&format!(r#"{{"path":"/dev/sdc","size":2000000000000,"type":"disk","ro":true,{x}}}"#)).unwrap(), "").unwrap().art;
        for (x, a) in [(r#""tran":"usb","rm":true"#, LaufwerkArt::Usb), (r#""tran":"usb","rm":false,"rota":true"#, LaufwerkArt::Extern), (r#""tran":"nvme""#, LaufwerkArt::Nvme), (r#""tran":"sata","rota":true"#, LaufwerkArt::Festplatte), (r#""tran":"sata","rota":false"#, LaufwerkArt::Ssd)] { assert_eq!(art(x), a, "{x}") }
        let klein: Value = serde_json::from_str(r#"{"path":"/dev/sdb","size":32000000000,"type":"disk","mountpoints":[null]}"#).unwrap(); assert_eq!(laufwerk(&klein, "/dev/sda1").unwrap().sperre, Some(Sperre::ZuKlein));
    }
    #[test] fn karten() {
        let neu = r#"0000:01:00.0 "VGA compatible controller [0300]" "NVIDIA Corporation [10de]" "GB203 [GeForce RTX 5080] [2c02]" -ra1 "ASUS [1043]" "X [0001]"
0000:01:00.1 "Audio device [0403]" "NVIDIA Corporation [10de]" "GB203 Audio [22e9]" "" ""
0000:6c:00.0 "VGA compatible controller [0300]" "Advanced Micro Devices, Inc. [AMD/ATI] [1002]" "Granite Ridge [Radeon Graphics] [13c0]" -rc1 "" """#;
        let xe = r#"0000:03:00.0 "VGA compatible controller [0300]" "Intel Corporation [8086]" "Battlemage G21 [Arc B580] [e20b]" "" """#;
        let g = grafik_aus(xe, |p| (p == "0000:03:00.0").then(|| "xe".into())); assert!(g.intel && g.nvidia == Nvidia::Keine && g.module == ["xe"] && g.name == "Arc B580");
        assert!(grafik_aus(xe, |_| Some("vfio-pci".into())).module == ["i915"]);
        let g = grafik_aus(neu, |_| None); assert!(g.nvidia == Nvidia::Aktuell && g.amd && !g.intel && g.name == "GeForce RTX 5080" && g.module == ["amdgpu"]);
        let g = grafik_aus(r#"0000:01:00.0 "VGA compatible controller [0300]" "NVIDIA Corporation [10de]" "GP104 [GeForce GTX 1080] [1b80]" "" """#, |_| None); assert!(g.nvidia == Nvidia::Alt && g.name == "GeForce GTX 1080");
        let g = grafik_aus(r#"0000:03:00.0 "VGA compatible controller [0300]" "Advanced Micro Devices, Inc. [AMD/ATI] [1002]" "Navi 48 [Radeon RX 9070/9070 XT] [7550]" "" """#, |_| None); assert!(g.nvidia == Nvidia::Keine && g.name == "Radeon RX 9070/9070 XT");
        assert_eq!(grafik_aus("", |_| None).name, "–");
    }
}
