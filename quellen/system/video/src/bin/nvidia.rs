// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// nvidia <befehl>: Kernelmodul des NVIDIA-Treibers und seine Freigabe bei Secure Boot. Die Module entstehen auf dem Computer selbst (dkms) und tragen seinen eigenen Schlüssel;
// Secure Boot lässt sie erst zu, wenn der Mensch diesen Schlüssel einmal auf dem blauen Bildschirm beim Start bestätigt hat. Ohne Secure Boot braucht es davon nichts.
//   stand       (ohne besondere Rechte) name=wert: secureboot, modul (Zahl der Kernel mit Modul), kernel (Zahl aller), schluessel (gut | wartet | fehlt), geladen
//   freigeben   (root) meldet den Schlüssel zur Bestätigung an und gibt den Einmal-Code aus. Ist nichts zu tun, bleibt die Ausgabe leer
//   zurueckziehen (root) nimmt eine noch offene Anmeldung zurück
//   rueckfall   (root, beim Start) lädt kein NVIDIA-Modul, zeigt nouveau das Bild: nie ein schwarzer Bildschirm
use std::{fs, io::Read, path::Path, process::{Command, ExitCode, Stdio}, time::{Duration, Instant}};

const SCHLUESSEL: &str = "/var/lib/dkms/mok.pub"; const PRIVAT: &str = "/var/lib/dkms/mok.key";
fn lauf(p: &str, a: &[&str]) -> (bool, String) { Command::new(p).args(a).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).output().map(|o| (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())).unwrap_or_default() }

/// „SecureBoot enabled“; ist die Prüfung in shim abgeschaltet, gelten auch Module ohne Freigabe
fn an(t: &str) -> bool { t.contains("SecureBoot enabled") && !t.contains("validation is disabled in shim") }
fn secureboot() -> bool { an(&lauf("mokutil", &["--sb-state"]).1) }
#[derive(Debug, PartialEq, Clone, Copy)] enum Lage { Gut, Wartet, Fehlt }
/// Ausgabe von `mokutil --test-key`
fn lage(t: &str) -> Lage { if t.contains("already in the enrollment request") { Lage::Wartet } else if t.contains("is already enrolled") || t.contains("is already in") { Lage::Gut } else { Lage::Fehlt } }
fn schluessel() -> Lage { if !Path::new(SCHLUESSEL).is_file() { return Lage::Fehlt } lage(&lauf("mokutil", &["--test-key", SCHLUESSEL]).1) }

/// (Kernel mit NVIDIA-Modul, alle Kernel)
fn kernel(ort: &Path) -> (usize, usize) {
    let v: Vec<_> = fs::read_dir(ort).into_iter().flatten().flatten().filter(|e| e.path().join("modules.dep").is_file()).collect();
    (v.iter().filter(|e| fs::read_dir(e.path().join("updates/dkms")).into_iter().flatten().flatten().any(|m| m.file_name().to_string_lossy().starts_with("nvidia.ko"))).count(), v.len())
}
fn geladen() -> bool { Path::new("/sys/module/nvidia_drm").exists() }
/// Acht Ziffern. Der blaue Bildschirm kennt nur die amerikanische Tastatur; Ziffern liegen überall gleich
fn code() -> std::io::Result<String> { let mut f = fs::File::open("/dev/urandom")?; let mut t = String::new(); while t.len() < 8 { let mut b = [0u8]; f.read_exact(&mut b)?; if b[0] < 250 { t.push(char::from(b'0' + b[0] % 10)) } } Ok(t) }

/// Der Code geht über die Eingabe: In der Befehlszeile könnte ihn jedes Programm des Benutzers mitlesen
fn pruefwort(c: &str) -> Option<String> {
    use std::io::Write; let mut k = Command::new("mokutil").arg("--generate-hash").env("LC_ALL", "C.UTF-8").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    k.stdin.take()?.write_all(format!("{c}\n{c}\n").as_bytes()).ok()?; let o = k.wait_with_output().ok()?; if o.status.success() { summe(&String::from_utf8_lossy(&o.stdout)) } else { None }
}
/// Vor der Prüfsumme stehen die beiden Fragen nach dem Passwort
fn summe(t: &str) -> Option<String> { t.split_whitespace().last().filter(|h| h.starts_with("$6$") && h.len() > 90).map(str::to_owned) }

fn freigeben() -> Result<Option<String>, String> {
    if !secureboot() || schluessel() == Lage::Gut { return Ok(None) }
    if !Path::new(PRIVAT).is_file() || !Path::new(SCHLUESSEL).is_file() { let (gut, t) = lauf("dkms", &["generate_mok"]); if !gut { return Err(format!("Schlüssel: {t}")) } }
    // Eine frühere Anmeldung hätte noch ihren alten Code
    if schluessel() == Lage::Wartet { let _ = lauf("mokutil", &["--revoke-import"]); }
    let c = code().map_err(|e| e.to_string())?; let h = pruefwort(&c).ok_or("Der Einmal-Code liess sich nicht vorbereiten")?;
    let ort = format!("/run/suissetux-mok-{}", std::process::id()); { use std::{io::Write, os::unix::fs::OpenOptionsExt}; fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&ort).and_then(|mut f| f.write_all(h.as_bytes())).map_err(|e| e.to_string())?; }
    let (gut, t) = lauf("mokutil", &["--import", SCHLUESSEL, "--hash-file", &ort]); let _ = fs::remove_file(&ort);
    if gut && schluessel() == Lage::Wartet { Ok(Some(c)) } else { Err(format!("Anmeldung: {t}")) }
}

/// Karten von NVIDIA, an denen noch kein Treiber hängt
fn ohne_treiber(pci: &Path) -> usize {
    let lies = |p: std::path::PathBuf| fs::read_to_string(p).unwrap_or_default().trim().to_owned();
    fs::read_dir(pci).into_iter().flatten().flatten().filter(|e| lies(e.path().join("vendor")) == "0x10de" && lies(e.path().join("class")).starts_with("0x03") && !e.path().join("driver").exists()).count()
}
fn rueckfall() -> ExitCode {
    // Im Startabbild kann der Treiber noch am Laden sein
    let bis = Instant::now() + Duration::from_secs(4); let pci = Path::new("/sys/bus/pci/devices");
    while ohne_treiber(pci) > 0 && !geladen() { if Instant::now() > bis { break } if !lauf("modprobe", &["nvidia-drm"]).0 { break } std::thread::sleep(Duration::from_millis(200)) }
    if ohne_treiber(pci) == 0 { return ExitCode::SUCCESS }
    // Die Sperre von nouveau gilt nur für das Laden von selbst, nicht für diesen Aufruf
    let (gut, t) = lauf("modprobe", &["nouveau", "modeset=1"]); println!("NVIDIA-Treiber nicht geladen, nouveau übernimmt: {}", if gut { "gut" } else { t.trim() });
    let _ = lauf("udevadm", &["settle", "--timeout=10"]); if gut { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("stand") => { let (mit, alle) = kernel(Path::new("/usr/lib/modules")); println!("secureboot={}\nmodul={mit}\nkernel={alle}\nschluessel={}\ngeladen={}", secureboot() as u8, match schluessel() { Lage::Gut => "gut", Lage::Wartet => "wartet", Lage::Fehlt => "fehlt" }, geladen() as u8); ExitCode::SUCCESS }
        Some("freigeben") => match freigeben() { Ok(c) => { if let Some(c) = c { println!("{c}") } ExitCode::SUCCESS } Err(e) => { eprintln!("{e}"); ExitCode::FAILURE } },
        Some("zurueckziehen") => if lauf("mokutil", &["--revoke-import"]).0 { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        Some("rueckfall") => rueckfall(),
        _ => { eprintln!("nvidia stand | freigeben | zurueckziehen | rueckfall"); ExitCode::from(2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn einmal_code_ohne_befehlszeile() { let h = format!("$6$abc${}", "x".repeat(86)); assert_eq!(summe(&format!("input password: \ninput password again: \n{h}\n")), Some(h)); for t in ["", "input password: \n", "$6$kurz", "Passwords do not match\n"] { assert_eq!(summe(t), None, "{t}") } }
    #[test] fn antworten_von_mokutil() {
        assert!(an("SecureBoot enabled\n") && !an("SecureBoot disabled\n") && !an("SecureBoot enabled\nSecureBoot validation is disabled in shim\n") && !an("EFI variables are not supported on this system"));
        assert_eq!([lage("/var/lib/dkms/mok.pub is already enrolled\n"), lage("/var/lib/dkms/mok.pub is already in the enrollment request\n"), lage("/var/lib/dkms/mok.pub is not enrolled\n"), lage("")], [Lage::Gut, Lage::Wartet, Lage::Fehlt, Lage::Fehlt]);
    }
    #[test] fn nur_ziffern() { for _ in 0..50 { let c = code().unwrap(); assert!(c.len() == 8 && c.bytes().all(|b| b.is_ascii_digit())) } assert_ne!(code().unwrap(), code().unwrap()) }
    #[test] fn module_und_karten() {
        let o = std::env::temp_dir().join(format!("sx-nvidia-{}", std::process::id())); let _ = fs::remove_dir_all(&o);
        for k in ["7.3", "6.12"] { fs::create_dir_all(o.join(k)).unwrap(); fs::write(o.join(k).join("modules.dep"), "").unwrap() } fs::create_dir_all(o.join("rest")).unwrap(); fs::create_dir_all(o.join("7.3/updates/dkms")).unwrap(); fs::write(o.join("7.3/updates/dkms/nvidia.ko.xz"), "").unwrap(); assert_eq!(kernel(&o), (1, 2));
        let p = o.join("pci"); for (n, v, k) in [("a", "0x10de", "0x030000"), ("b", "0x10de", "0x040300"), ("c", "0x1002", "0x030000")] { fs::create_dir_all(p.join(n)).unwrap(); fs::write(p.join(n).join("vendor"), format!("{v}\n")).unwrap(); fs::write(p.join(n).join("class"), format!("{k}\n")).unwrap() } assert_eq!(ohne_treiber(&p), 1); fs::create_dir(p.join("a/driver")).unwrap(); assert_eq!(ohne_treiber(&p), 0); fs::remove_dir_all(&o).unwrap();
    }
}
