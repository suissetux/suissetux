// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! dvd-einrichten: richtet libdvdcss2 ein, damit auch kopiergeschützte DVDs laufen (VLC und andere). Der Installer ruft das auf, wenn der PC ein DVD-Laufwerk hat;
//! später geht es mit: sudo /usr/lib/suissetux/dvd-einrichten
//! Der offizielle Weg von Debian: Das Paket libdvd-pkg holt den Quelltext von VideoLAN, prüft ihn und baut ihn hier. Es bleibt installiert und hält den Baustein aktuell.
use std::{io::Write, os::unix::fs::MetadataExt, process::{Command, ExitCode, Stdio}};

fn befehl(p: &str, a: &[&str]) -> Command { let mut c = Command::new(p); c.args(a).env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").env("DEBIAN_FRONTEND", "noninteractive").stdin(Stdio::null()); c }
fn da() -> bool { befehl("dpkg-query", &["-W", "-f", "${db:Status-Status}", "libdvdcss2"]).stderr(Stdio::null()).output().is_ok_and(|o| o.stdout == b"installed") }
fn antworten() -> std::io::Result<bool> {
    let t: String = ["first-install note", "upgrade note", "build boolean true", "post-invoke_hook-install boolean true", "post-invoke_hook-remove boolean true"].map(|z| format!("libdvd-pkg libdvd-pkg/{z}\n")).concat();
    let mut k = befehl("debconf-set-selections", &[]).stdin(Stdio::piped()).spawn()?; if let Some(mut e) = k.stdin.take() { e.write_all(t.as_bytes())? } Ok(k.wait()?.success())
}

fn main() -> ExitCode {
    if !std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0) { eprintln!("Bitte mit sudo starten"); return ExitCode::FAILURE }
    if da() { return ExitCode::SUCCESS } match antworten() { Ok(true) => {} a => { eprintln!("Voreinstellungen: {a:?}"); return ExitCode::FAILURE } }
    for (p, a) in [("apt-get", &["install", "-y", "-q", "--no-install-recommends", "libdvd-pkg"][..]), ("dpkg-reconfigure", &["-fnoninteractive", "libdvd-pkg"])] { match befehl(p, a).status() { Ok(s) if s.success() => {} a => { eprintln!("{p}: {a:?}"); return ExitCode::FAILURE } } }
    if da() { ExitCode::SUCCESS } else { eprintln!("libdvdcss2 ist nicht eingerichtet"); ExitCode::FAILURE }
}
