// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wird beim Start in KDE Connect geladen (`LD_PRELOAD`), sonst nirgends.
//! KDE Connect schaltet bei der Verbindung zum Handy nur `SO_KEEPALIVE` ein und überlässt Linux die Zeiten: Nachgefragt wird dann erst nach zwei Stunden.
//! So lange galt ein ausgeschaltetes Handy als verbunden. Hier kommen kurze Zeiten dazu; alles andere bleibt, wie es ist, auch nach Aktualisierungen.
use std::ffi::{c_char, c_int, c_void};
/// Ruht die Verbindung so lange, wird nachgefragt (Sekunden). Kürzer hielte das Handy wach und kostete dort Akku
pub const RUHE: c_int = 4;
/// Abstand der weiteren Nachfragen
pub const ABSTAND: c_int = 1;
/// So lange ohne jede Antwort: Verbindung zu Ende (Millisekunden). Gilt auch, wenn noch Daten unterwegs sind
pub const ENDE: c_int = 7000;
/// Hier liegt unser `sshfs`, das KDE Connect für das Laufwerk des Handys aufruft
#[cfg(not(test))]
const ORDNER: &str = "/usr/lib/suissetux/handy";
const SOL_SOCKET: c_int = 1; const SO_KEEPALIVE: c_int = 9; const TCP: c_int = 6; const KEEPIDLE: c_int = 4; const KEEPINTVL: c_int = 5; const KEEPCNT: c_int = 6; const USER_TIMEOUT: c_int = 18;
type Setzen = unsafe extern "C" fn(c_int, c_int, c_int, *const c_void, u32) -> c_int;
unsafe extern "C" { fn dlsym(h: *mut c_void, name: *const c_char) -> *mut c_void; }
#[cfg(not(test))]
unsafe extern "C" { fn setenv(n: *const c_char, w: *const c_char, neu: c_int) -> c_int; fn unsetenv(n: *const c_char) -> c_int; }
fn echt() -> Option<Setzen> {
    use std::sync::atomic::{AtomicPtr, Ordering::Relaxed}; static E: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut()); let mut p = E.load(Relaxed);
    // SAFETY: RTLD_NEXT (-1) nennt die nächste Fassung derselben Funktion, also die der libc mit genau dieser Form
    if p.is_null() { p = unsafe { dlsym(-1isize as *mut c_void, c"setsockopt".as_ptr()) }; E.store(p, Relaxed) } if p.is_null() { None } else { Some(unsafe { std::mem::transmute::<*mut c_void, Setzen>(p) }) }
}
/// Steht vor der Fassung der libc: Wer `SO_KEEPALIVE` einschaltet, bekommt die kurzen Zeiten dazu. Gelingt das nicht, bleibt es beim Gewohnten.
/// # Safety
/// Wie `setsockopt` der libc: `wert` zeigt auf `laenge` lesbare Bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setsockopt(s: c_int, ebene: c_int, was: c_int, wert: *const c_void, laenge: u32) -> c_int {
    let Some(f) = echt() else { return -1 }; let r = unsafe { f(s, ebene, was, wert, laenge) };
    if r == 0 && ebene == SOL_SOCKET && was == SO_KEEPALIVE && !wert.is_null() && laenge as usize >= size_of::<c_int>() && unsafe { wert.cast::<c_int>().read_unaligned() } != 0 {
        for (o, w) in [(KEEPIDLE, RUHE), (KEEPINTVL, ABSTAND), (KEEPCNT, 3), (USER_TIMEOUT, ENDE)] { unsafe { f(s, TCP, o, (&raw const w).cast(), size_of::<c_int>() as u32) }; }
    } r
}
/// Programme, die KDE Connect startet (auch eigene Befehle des Benutzers), sollen davon nichts mitbekommen; nur `sshfs` kommt von uns
#[cfg(not(test))]
extern "C" fn start() {
    let alt = std::env::var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into()); let mut p = std::ffi::OsString::from(ORDNER); p.push(":"); p.push(alt);
    // SAFETY: Läuft vor `main`, es gibt noch keinen zweiten Faden
    if let Ok(p) = std::ffi::CString::new(std::os::unix::ffi::OsStringExt::into_vec(p)) { unsafe { setenv(c"PATH".as_ptr(), p.as_ptr(), 1); unsetenv(c"LD_PRELOAD".as_ptr()); } }
}
#[cfg(not(test))]
#[used]
#[unsafe(link_section = ".init_array")]
static START: extern "C" fn() = start;

/// Angaben für das echte `sshfs`. KDE Connect wartet dort 90 Sekunden auf ein Handy, das weg ist, und jeder Blick auf das Laufwerk hängt so lange.
/// KDE sieht bei jedem Löschen auf allen Laufwerken nach einem Papierkorb; „gibt es nicht“ gilt darum eine Minute lang, ohne das Handy zu wecken.
pub fn angaben(v: impl Iterator<Item = std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    let mut v: Vec<_> = v.map(|a| if a.to_str().is_some_and(|a| a.starts_with("ServerAliveInterval=")) { "ServerAliveInterval=3".into() } else { a }).collect(); let nur_frage = v.iter().any(|a| a == "-h" || a == "--help" || a == "-V" || a == "--version");
    if !nur_frage { for o in ["ServerAliveCountMax=2", "ConnectTimeout=5", "negative_timeout=60"] { v.push("-o".into()); v.push(o.into()) } } v
}
#[cfg(test)]
mod tests {
    use super::*; use std::os::fd::AsRawFd;
    unsafe extern "C" { fn getsockopt(s: c_int, e: c_int, o: c_int, w: *mut c_void, l: *mut u32) -> c_int; }
    fn lies(s: c_int, o: c_int) -> c_int { let (mut w, mut l) = (0, 4u32); assert_eq!(unsafe { getsockopt(s, TCP, o, (&raw mut w).cast(), &mut l) }, 0); w }
    #[test] fn kurze_zeiten() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap(); let s = c.as_raw_fd(); let vorher = lies(s, KEEPIDLE); let setze = |w: c_int| unsafe { setsockopt(s, SOL_SOCKET, SO_KEEPALIVE, (&raw const w).cast(), 4) };
        assert_eq!(setze(0), 0); assert_eq!(lies(s, KEEPIDLE), vorher); assert_eq!(setze(1), 0); assert_eq!([lies(s, KEEPIDLE), lies(s, KEEPINTVL), lies(s, USER_TIMEOUT)], [RUHE, ABSTAND, ENDE]); assert_eq!(unsafe { setsockopt(-1, SOL_SOCKET, SO_KEEPALIVE, std::ptr::null(), 0) }, -1);
    }
    #[test] fn laufwerk_des_handys() {
        let f = |v: &[&str]| angaben(v.iter().map(|s| s.into())).into_iter().map(|s| s.into_string().unwrap()).collect::<Vec<_>>();
        assert_eq!(f(&["u@h:/", "/m", "-o", "ServerAliveInterval=30", "-o", "password_stdin"]), ["u@h:/", "/m", "-o", "ServerAliveInterval=3", "-o", "password_stdin", "-o", "ServerAliveCountMax=2", "-o", "ConnectTimeout=5", "-o", "negative_timeout=60"]); assert_eq!(f(&["--version"]), ["--version"]);
    }
}
