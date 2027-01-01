// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! mozilla-start: startet Firefox und Thunderbird unter ihrem Namen aus dem Startmenü (`/usr/local/bin/firefox` und `…/thunderbird` zeigen hierher).
//! Beide vergleichen den Startbefehl des Standardprogramms mit ihrem eigenen Pfad. Ohne diese Angabe nehmen sie `/usr/lib/…/firefox-bin`,
//! erkennen sich nicht und melden, es gebe keinen Standardbrowser.
use std::{ffi::OsStr, os::unix::process::CommandExt, path::Path, process::{Command, ExitCode}};

fn name(aufruf: &OsStr) -> Option<&'static str> { let n = Path::new(aufruf).file_name()?; ["firefox", "thunderbird"].into_iter().find(|x| n == *x) }

fn main() -> ExitCode {
    let mut a = std::env::args_os(); let Some(n) = a.next().as_deref().and_then(name) else { eprintln!("Aufruf nur als firefox oder thunderbird"); return ExitCode::from(2) };
    let p = format!("/usr/bin/{n}"); if !Path::new(&p).exists() { eprintln!("{n} ist nicht installiert"); return ExitCode::from(127) }
    let e = Command::new(&p).args(a).env("MOZ_APP_LAUNCHER", format!("/usr/local/bin/{n}")).exec(); eprintln!("{p}: {e}"); ExitCode::from(126)
}
#[cfg(test)]
mod tests { use super::*; #[test] fn namen() { let n = |t: &str| name(OsStr::new(t)); assert_eq!([n("/usr/local/bin/firefox"), n("thunderbird"), n("/usr/lib/suissetux/mozilla-start"), n("")], [Some("firefox"), Some("thunderbird"), None, None]) } }
