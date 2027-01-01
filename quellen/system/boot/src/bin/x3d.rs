// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ryzen X3D mit zwei Kernblöcken: Programme laufen bevorzugt auf den Kernen mit dem grossen Cache. Dafür braucht es AMDs Treiber `amd_3d_vcache`. Er gehört zum
//! Linux-Kernel, Debian schaltet ihn aber nicht ein; darum liegt er bei und wird mit DKMS gebaut. Bringt ein Kernel ihn selbst mit, gilt der vom Kernel.
//!   bauen [Kernel]  baut das Modul für diesen oder alle installierten Kernel, nur auf passenden Prozessoren (SUISSETUX_X3D=immer übergeht das zum Prüfen)
//!   start           lädt es und stellt „cache“ ein. Ohne passenden Prozessor geschieht nichts
//!   entfernen       nimmt alle gebauten Module zurück
use std::{fs, path::Path, process::{Command, ExitCode, Stdio}, time::{Duration, Instant}};

const ACPI: &str = "/sys/bus/acpi/devices"; const TREIBER: &str = "/sys/bus/platform/drivers/amd_x3d_vcache"; const KERNE: &str = "/usr/lib/modules"; const NAME: &str = "suissetux-x3d/1.0"; const MODUL: &str = "amd_3d_vcache";
fn lauf(p: &str, a: &[&str]) -> (bool, String) { Command::new(p).args(a).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).output().map(|o| (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())).unwrap_or_default() }
/// Der Prozessor selbst meldet über die Firmware, dass er umschalten kann; so stimmt es auch für künftige Modelle
fn passt(ort: &Path) -> bool { fs::read_dir(ort).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("AMDI0101")) }

#[derive(Debug, PartialEq, Clone, Copy)] enum Stand { /** Der Kernel bringt den Treiber mit */ Eigen, /** wir haben ihn gebaut */ Gebaut, Fehlt }
fn stand(k: &Path) -> Stand {
    let da = |n: &str, vorn: &str| fs::read_to_string(k.join(n)).is_ok_and(|t| t.lines().any(|z| z.starts_with(vorn) && z.split(':').next().unwrap_or("").rsplit('/').next().is_some_and(|d| d.starts_with("amd_3d_vcache.ko"))));
    if da("modules.builtin", "kernel/") || da("modules.dep", "kernel/") { Stand::Eigen } else if da("modules.dep", "updates/") { Stand::Gebaut } else { Stand::Fehlt }
}
/// Kernelnamen kommen in Befehle und Pfade
fn sauber(k: &str) -> bool { !k.is_empty() && !k.starts_with(['.', '-']) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-._~".contains(&b)) }
fn bauen(k: &str) -> Result<(), String> {
    if !sauber(k) { return Err("kein Kernelname".into()) } let ort = Path::new(KERNE).join(k);
    match stand(&ort) {
        Stand::Eigen => { if Path::new("/var/lib/dkms/suissetux-x3d").exists() { let _ = lauf("dkms", &["remove", NAME, "-k", k]); } return Ok(()) } Stand::Gebaut => return Ok(()), Stand::Fehlt => {}
    }
    // Ohne Kopfdateien geht es nicht. Der Kernel aus den Backports hat sie, sobald ein Modul sie braucht
    if !ort.join("build/include").is_dir() { return Err("Kopfdateien fehlen".into()) }
    let (gut, t) = lauf("dkms", &["install", NAME, "-k", k]); if gut && stand(&ort) != Stand::Fehlt { println!("{k}: gebaut"); Ok(()) } else { Err(t.trim().lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")) }
}
fn alle() -> Vec<String> { let mut v: Vec<String> = fs::read_dir(KERNE).into_iter().flatten().flatten().filter(|e| e.path().join("modules.dep").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
fn schalter() -> Option<std::path::PathBuf> { fs::read_dir(TREIBER).ok()?.flatten().map(|e| e.path().join("amd_x3d_mode")).find(|p| p.is_file()) }
fn start() -> Result<(), String> {
    let k = fs::read_to_string("/proc/sys/kernel/osrelease").map_err(|e| e.to_string())?; let k = k.trim();
    if schalter().is_none() {
        bauen(k)?; let (gut, t) = lauf("modprobe", &[MODUL]);
        if !gut { return Err(if t.contains("Key was rejected") { "Secure Boot: Der Schlüssel der Kernelmodule ist noch nicht bestätigt".into() } else { t.trim().to_owned() }) }
    }
    let bis = Instant::now() + Duration::from_secs(5); let s = loop { if let Some(s) = schalter() { break s } if Instant::now() > bis { return Err("Der Prozessor bietet keinen Schalter an. Im UEFI muss die Einstellung für den X3D-Cache auf Auto oder Driver stehen".into()) } std::thread::sleep(Duration::from_millis(200)) };
    fs::write(&s, "cache").map_err(|e| e.to_string())?; let jetzt = fs::read_to_string(&s).map_err(|e| e.to_string())?; if jetzt.trim() == "cache" { println!("Kerne mit grossem Cache bevorzugt"); Ok(()) } else { Err(format!("steht auf {}", jetzt.trim())) }
}
fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(String::as_str).collect(); let da = || passt(Path::new(ACPI)) || std::env::var("SUISSETUX_X3D").is_ok_and(|w| w == "immer");
    match a[..] {
        // Nie ein Grund, ein Kernel-Update abzubrechen: Was nicht geht, steht im Protokoll, und der Dienst versucht es beim Start noch einmal
        ["bauen", ref k @ ..] if k.len() < 2 => { if da() && Path::new("/usr/sbin/dkms").exists() { for k in if let [k] = k { vec![(*k).to_owned()] } else { alle() } { if let Err(e) = bauen(&k) { eprintln!("X3D-Treiber für {k}: {e}") } } } ExitCode::SUCCESS }
        ["start"] => if !da() { ExitCode::SUCCESS } else { match start() { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("X3D: {e}"); ExitCode::FAILURE } } },
        ["entfernen"] => { if Path::new("/var/lib/dkms/suissetux-x3d").exists() { let _ = lauf("dkms", &["remove", NAME, "--all"]); } ExitCode::SUCCESS }
        _ => { eprintln!("x3d bauen [Kernel] | start | entfernen"); ExitCode::from(2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn staende() {
        let o = std::env::temp_dir().join(format!("sx-x3d-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(o.join("acpi/AMDI0100:00")).unwrap(); let s = |n: &str, t: &str| fs::write(o.join(n), t).unwrap();
        assert!(!passt(&o.join("acpi")) && !passt(&o.join("nichts"))); fs::create_dir(o.join("acpi/AMDI0101:00")).unwrap(); assert!(passt(&o.join("acpi")));
        assert_eq!(stand(&o), Stand::Fehlt); s("modules.dep", "kernel/a/amd_pmf.ko.xz:\nupdates/dkms/nvidia.ko.xz: updates/dkms/amd_3d_vcache.ko.xz\n"); assert_eq!(stand(&o), Stand::Fehlt);
        s("modules.dep", "updates/dkms/amd_3d_vcache.ko.xz:\n"); assert_eq!(stand(&o), Stand::Gebaut); s("modules.dep", "updates/dkms/amd_3d_vcache.ko.xz:\nkernel/drivers/platform/x86/amd/amd_3d_vcache.ko.xz:\n"); assert_eq!(stand(&o), Stand::Eigen);
        s("modules.dep", ""); s("modules.builtin", "kernel/drivers/platform/x86/amd/amd_3d_vcache.ko\n"); assert_eq!(stand(&o), Stand::Eigen); fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn namen() { assert!(sauber("7.3.11+deb13-amd64") && sauber("6.12.123+deb13-amd64")); for k in ["", "../x", "-k", "a b", "a;b"] { assert!(!sauber(k), "{k}") } }
}
