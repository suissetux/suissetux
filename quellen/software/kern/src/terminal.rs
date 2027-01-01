// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Flatpak in einem Pseudo-Terminal: nur dort zeigt es Fortschritt und stellt Rückfragen
use crate::flatpak::Lauf;
use std::{io::Read, os::fd::OwnedFd, sync::atomic::{AtomicU32, Ordering}};

/// `kind`: Prozessnummer des laufenden Aufrufs, 0 wenn keiner läuft
pub fn abbrechen(kind: &AtomicU32) { if let Some(p) = rustix::process::Pid::from_raw(kind.load(Ordering::SeqCst) as i32) { let _ = rustix::process::kill_process(p, rustix::process::Signal::INT); } }

fn paar() -> rustix::io::Result<(OwnedFd, OwnedFd)> {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    let m = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
    grantpt(&m)?;
    unlockpt(&m)?;
    let s = rustix::fs::open(ptsname(&m, Vec::new())?, rustix::fs::OFlags::RDWR | rustix::fs::OFlags::NOCTTY | rustix::fs::OFlags::CLOEXEC, rustix::fs::Mode::empty())?;
    // Breit genug, damit Flatpak keine Zeilen umbricht
    let _ = rustix::termios::tcsetwinsize(&s, rustix::termios::Winsize { ws_row: 50, ws_col: 200, ws_xpixel: 0, ws_ypixel: 0 });
    Ok((m, s))
}
/// Antwort auf eine Rückfrage von Flatpak. Der Benutzer hat im Fenster schon zugestimmt; bei einer Auswahl brechen wir lieber ab.
fn antwort(rest: &[u8]) -> Option<&'static [u8]> {
    let z = rest.strip_suffix(b": ")?;
    if z.ends_with(b"[Y/n]") || z.ends_with(b"[y/n]") { return Some(b"y\n") }
    let auf = z.strip_suffix(b"]")?.rsplit(|c| *c == b'[').next()?;
    (auf.len() < 12 && auf.starts_with(b"0-") && auf[2..].iter().all(u8::is_ascii_digit)).then_some(b"0\n")
}
/// Ein Aufruf; ohne Terminal zeigt Flatpak keinen Fortschritt, darum ein Pseudo-Terminal.
/// Nie mit `-y`: Damit verbietet Flatpak auch die Passwortfrage und lehnt still ab.
pub fn flatpak(args: &[&str], kind: &AtomicU32, melde: &mut dyn FnMut(Option<f32>)) -> Result<(), String> { starten("/usr/bin/flatpak", args, kind, melde) }
/// Dasselbe mit einem Programm davor, etwa `runuser`
pub fn starten(prog: &str, args: &[&str], nummer: &AtomicU32, melde: &mut dyn FnMut(Option<f32>)) -> Result<(), String> {
    let (m, s) = paar().map_err(|e| e.to_string())?;
    let (zwei, ein) = (s.try_clone().map_err(|e| e.to_string())?, s.try_clone().map_err(|e| e.to_string())?);
    let mut c = std::process::Command::new(prog);
    c.args(args).env("LC_ALL", "C.UTF-8").env("TERM", "xterm").stdin(ein).stdout(s).stderr(zwei);
    let mut kind = c.spawn().map_err(|e| e.to_string())?;
    // Schliesst unsere Seite des Terminals, sonst käme nie ein Ende
    drop(c);
    nummer.store(kind.id(), Ordering::SeqCst);
    let (mut f, mut l, mut rest, mut b) = (std::fs::File::from(m), Lauf::default(), Vec::new(), [0u8; 8192]);
    while let Ok(n) = f.read(&mut b) {
        if n == 0 { break }
        rest.extend_from_slice(&b[..n]);
        while let Some(i) = rest.iter().position(|c| matches!(c, b'\n' | b'\r')) {
            let z = String::from_utf8_lossy(&rest[..i]).into_owned();
            rest.drain(..=i);
            l.zeile(&z);
        }
        if let Some(a) = antwort(&rest) { use std::io::Write; rest.clear(); if f.write_all(a).is_err() { break } }
        if rest.len() > 65536 { rest.clear() }
        melde(l.gesamt());
    }
    let e = kind.wait();
    nummer.store(0, Ordering::SeqCst);
    l.zeile(&String::from_utf8_lossy(&rest));
    match e { Ok(e) if e.success() => Ok(()), _ => Err(l.fehler.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rueckfragen() {
        assert_eq!(antwort(b"Proceed with these changes to the system installation? [Y/n]: "), Some(&b"y\n"[..]));
        assert_eq!(antwort(b"Do you want to install it? [y/n]: "), Some(&b"y\n"[..]));
        // Eine Auswahl trifft nicht das Programm
        assert_eq!(antwort(b"Which do you want to use (0 to abort)? [0-2]: "), Some(&b"0\n"[..]));
        for z in ["", "Installing 1/3", "Password: ", "[Y/n]", "x [0-a]: ", "Looking for matches: "] { assert_eq!(antwort(z.as_bytes()), None, "{z}") }
    }
    /// Wie Flatpak: fragt nur, wenn Ein- und Ausgabe ein Terminal sind
    #[test]
    fn terminal_beantwortet() {
        let sh = |s: &str| starten("/bin/sh", &["-c", s], &AtomicU32::new(0), &mut |_| {});
        assert_eq!(sh("[ -t 0 ] && [ -t 1 ] && printf 'Proceed? [Y/n]: ' && read a && [ \"$a\" = y ]"), Ok(()));
        assert_eq!(sh("printf 'Which (0 to abort)? [0-3]: '; read a; [ \"$a\" = 0 ] && echo 'error: abgebrochen' && exit 1"), Err("abgebrochen".into()));
    }
}
