// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startet fprintd. Nur wenn ein CS9711-Sensor (USB 2541:0236) eingesteckt ist, mit der eigenen Bibliothek; sonst unverändert mit der von Debian.
//! Passt die eigene Bibliothek nach einer Aktualisierung nicht mehr zu fprintd, läuft fprintd ebenfalls mit der von Debian.
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

const FPRINTD: &str = "/usr/libexec/fprintd";
const EIGENE: &str = "/usr/lib/suissetux-cs9711";

fn cs9711() -> bool {
    let lies = |p: &Path, n: &str| std::fs::read_to_string(p.join(n)).unwrap_or_default().trim().to_owned();
    std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten().any(|e| lies(&e.path(), "idVendor") == "2541" && lies(&e.path(), "idProduct") == "0236")
}
/// Probelauf: Mit LD_BIND_NOW müssen beim Laden alle Funktionen vorhanden sein, sonst endet das Programm mit einem Fehler
fn passt() -> bool {
    let Ok(mut k) = Command::new(FPRINTD).arg("--help").env("LD_LIBRARY_PATH", EIGENE).env("LD_BIND_NOW", "1").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    let bis = Instant::now() + Duration::from_secs(5);
    while Instant::now() < bis { match k.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) => std::thread::sleep(Duration::from_millis(5)), Err(_) => return false } }
    let _ = k.kill(); let _ = k.wait(); false
}
fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut c = Command::new(FPRINTD); c.args(args);
    if cs9711() { if passt() { c.env("LD_LIBRARY_PATH", EIGENE); } else { eprintln!("Der Treiber für den CS9711 passt nicht zu diesem fprintd, es gilt der von Debian") } }
    eprintln!("fprintd startet nicht: {}", c.exec()); ExitCode::FAILURE
}
