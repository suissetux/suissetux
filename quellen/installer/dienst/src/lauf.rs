// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Programme aufrufen: immer mit festen, einzelnen Argumenten, leerer Umgebung und ohne Shell.
use crate::{Erg, fehler};
use protokoll::Kennung;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn befehl(a: &[&str]) -> Command {
    let mut c = Command::new(a[0]);
    c.args(&a[1..]).env_clear().env("PATH", "/usr/sbin:/usr/bin").env("HOME", "/root").env("LC_ALL", "C.UTF-8").current_dir("/").stdin(Stdio::null());
    c
}
/// Ausgabe eines Programms; Fehler, wenn es scheitert
pub fn still(a: &[&str]) -> Erg<String> {
    let o = befehl(a).output()?;
    if o.status.success() { return Ok(String::from_utf8_lossy(&o.stdout).into_owned()) }
    let e = String::from_utf8_lossy(&o.stderr); let e = e.trim();
    fehler(Kennung::Intern, format!("{}: {}", a[0], if e.is_empty() { "ohne Meldung beendet" } else { e }))
}
/// Ausgabe eines Programms oder leerer Text
pub fn oder_leer(a: &[&str]) -> String { still(a).unwrap_or_default() }

/// Startet ein Programm, gibt ihm `ein` auf der Standardeingabe und meldet jede Ausgabezeile.
/// Rückgabe: letzte aussagekräftige Zeilen bei einem Fehler.
pub fn laufend(a: &[&str], ein: Option<&[u8]>, umgebung: &[(&str, &str)], mut zeile: impl FnMut(&str)) -> Result<(), String> {
    let io = |e: std::io::Error| format!("{}: {e}", a[0]);
    let (r, w) = std::io::pipe().map_err(io)?;
    let mut c = befehl(a);
    c.envs(umgebung.iter().copied()).stdout(w.try_clone().map_err(io)?).stderr(w);
    if ein.is_some() { c.stdin(Stdio::piped()); }
    let mut kind = c.spawn().map_err(io)?;
    drop(c); // schliesst die Schreibseite, sonst endet das Lesen nie
    if let (Some(b), Some(mut i)) = (ein, kind.stdin.take()) { let _ = i.write_all(b); }
    let mut letzte = std::collections::VecDeque::new();
    let mut l = BufReader::new(r); let mut puffer = Vec::new();
    while { puffer.clear(); l.read_until(b'\n', &mut puffer).map_err(io)? > 0 } {
        let z = String::from_utf8_lossy(&puffer); let z = z.trim_end();
        if z.is_empty() { continue }
        zeile(z);
        if letzte.len() == 4 { letzte.pop_front(); }
        letzte.push_back(z.to_owned());
    }
    if kind.wait().map_err(io)?.success() { Ok(()) } else { Err(format!("{}: {}", a[0], Vec::from(letzte).join("\n"))) }
}
