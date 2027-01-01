// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hilfsprogramm ausführen, ohne den Anmeldeprozess zu stören. Das Geheimnis geht nur über Leitungen, nie als Argument oder Umgebungsvariable.
//! Bewusst nicht mit std::process: Hier zählen Frist, SIGPIPE, SIGCHLD und offene Dateien des Aufrufers.
use libc::{c_char, c_int, pid_t};
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

const FRIST: Duration = Duration::from_secs(15);

fn paar() -> Option<(OwnedFd, OwnedFd)> {
    let mut f = [0; 2]; if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0, f.as_mut_ptr()) } != 0 { return None }
    Some(unsafe { (OwnedFd::from_raw_fd(f[0]), OwnedFd::from_raw_fd(f[1])) })
}
fn unterbrochen() -> bool { std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) }

/// Ignoriert der Aufrufer SIGCHLD, räumt der Kernel das Kind selbst weg und sein Ergebnis wäre verloren. Nur dann für die Dauer des Aufrufs auf Standard stellen.
struct Kindsignal(Option<libc::sigaction>);
impl Kindsignal {
    fn neu() -> Self {
        unsafe {
            let mut alt: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut alt) != 0 || (alt.sa_sigaction != libc::SIG_IGN && alt.sa_flags & libc::SA_NOCLDWAIT == 0) { return Self(None) }
            let mut normal: libc::sigaction = std::mem::zeroed(); normal.sa_sigaction = libc::SIG_DFL; libc::sigemptyset(&mut normal.sa_mask);
            Self((libc::sigaction(libc::SIGCHLD, &normal, std::ptr::null_mut()) == 0).then_some(alt))
        }
    }
}
impl Drop for Kindsignal { fn drop(&mut self) { if let Some(a) = &self.0 { unsafe { libc::sigaction(libc::SIGCHLD, a, std::ptr::null_mut()); } } } }

/// Das Kind wird in jedem Fall beendet und abgeholt, auch bei einem Fehler unterwegs
struct Kind { pid: pid_t, geholt: bool }
impl Kind {
    fn toeten(&self) { if !self.geholt { unsafe { libc::kill(self.pid, libc::SIGKILL); } } }
    /// Endstatus; None = unbekannt (jemand anderes hat das Kind abgeholt), das gilt als Fehler
    fn warten(&mut self) -> Option<c_int> {
        for i in 0u32.. {
            let mut s = 0; let w = unsafe { libc::waitpid(self.pid, &mut s, libc::WNOHANG) };
            if w == self.pid { self.geholt = true; return Some(s) }
            if w < 0 && !unterbrochen() { self.geholt = true; return None }
            if i == 100 { self.toeten() }     // 2 s nach dem Ende der Ausgabe noch nicht fertig
            if i > 500 { return None }        // hängt im Kernel: nicht ewig warten
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }
}
impl Drop for Kind { fn drop(&mut self) { if !self.geholt { self.toeten(); let _ = self.warten(); } } }

/// Gibt die Zahl der gelesenen Bytes zurück, wenn das Programm mit 0 endet; sonst None. `aus` muss ein Byte grösser sein als erlaubt, eine volle Ausgabe gilt als Fehler.
pub fn ausfuehren(befehl: &[&str], ein: &[u8], aus: Option<&mut [u8]>) -> Option<usize> { mit_frist(befehl, ein, aus, FRIST) }

fn mit_frist(befehl: &[&str], ein: &[u8], mut aus: Option<&mut [u8]>, frist: Duration) -> Option<usize> {
    // Alles, was Speicher braucht, vor dem fork
    let worte: Vec<CString> = befehl.iter().map(|w| CString::new(*w)).collect::<Result<_, _>>().ok()?;
    let mut argv: Vec<*const c_char> = worte.iter().map(|w| w.as_ptr()).collect(); argv.push(std::ptr::null());
    let umgebung = [c"PATH=/usr/bin".as_ptr(), c"LC_ALL=C".as_ptr(), std::ptr::null()];
    let (ein_wir, ein_kind) = paar()?; let (aus_wir, aus_kind) = paar()?;
    let _signal = Kindsignal::neu();
    let pid = unsafe { libc::fork() };
    if pid < 0 { return None }
    if pid == 0 { unsafe {
        // Kind: ab hier nur Aufrufe, die nach fork erlaubt sind
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
        // Zuerst aus dem Bereich 0 bis 2 heraus, falls der Aufrufer ohne diese Dateien läuft
        let e = libc::fcntl(ein_kind.as_raw_fd(), libc::F_DUPFD, 3); let a = libc::fcntl(aus_kind.as_raw_fd(), libc::F_DUPFD, 3); let n = libc::fcntl(null, libc::F_DUPFD, 3);
        if e < 0 || a < 0 || libc::dup2(e, 0) < 0 || libc::dup2(a, 1) < 0 { libc::_exit(127) }
        if n < 0 || libc::dup2(n, 2) < 0 { libc::close(2); }
        if libc::close_range(3, libc::c_uint::MAX, 0) != 0 { for f in 3..1024 { libc::close(f); } }
        for s in [libc::SIGPIPE, libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { libc::signal(s, libc::SIG_DFL); }
        let mut leer: libc::sigset_t = std::mem::zeroed(); libc::sigemptyset(&mut leer); libc::sigprocmask(libc::SIG_SETMASK, &leer, std::ptr::null_mut());
        libc::umask(0o077);
        libc::execve(argv[0], argv.as_ptr(), umgebung.as_ptr()); libc::_exit(127)
    } }
    let mut kind = Kind { pid, geholt: false }; drop(ein_kind); drop(aus_kind);
    let bis = Instant::now() + frist;
    // MSG_NOSIGNAL: kein SIGPIPE im Anmeldeprozess, wenn das Programm früh endet
    let mut rest = ein;
    while !rest.is_empty() {
        let w = unsafe { libc::send(ein_wir.as_raw_fd(), rest.as_ptr().cast(), rest.len(), libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT) };
        match usize::try_from(w) { Ok(0) => break, Ok(w) => rest = rest.get(w..)?, Err(_) if unterbrochen() => {} Err(_) => break }
    }
    drop(ein_wir);
    let mut n = 0; let mut ab = [0u8; 64];
    let ende = loop {
        let Some(ms) = bis.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { break false };
        let mut p = libc::pollfd { fd: aus_wir.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        match unsafe { libc::poll(&mut p, 1, c_int::try_from(ms.as_millis()).unwrap_or(c_int::MAX).max(1)) } { -1 if unterbrochen() => continue, 1 => {} _ => break false }
        let ziel: &mut [u8] = match aus.as_deref_mut() { Some(a) => match a.get_mut(n..) { Some(z) if !z.is_empty() => z, _ => break false }, None => &mut ab };
        let r = unsafe { libc::read(aus_wir.as_raw_fd(), ziel.as_mut_ptr().cast(), ziel.len()) };
        match usize::try_from(r) { Ok(0) => break true, Ok(r) => if aus.is_some() { n += r }, Err(_) if unterbrochen() => {} Err(_) => break false }
    };
    ab.zeroize();
    if !ende { kind.toeten() }
    let status = kind.warten();
    let gut = ende && rest.is_empty() && status.is_some_and(|s| libc::WIFEXITED(s) && libc::WEXITSTATUS(s) == 0);
    if !gut { if let Some(a) = aus { a.zeroize() } return None }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sh(t: &str, ein: &[u8]) -> Option<Vec<u8>> { let mut p = vec![0; 101]; let n = ausfuehren(&["/bin/sh", "-c", t], ein, Some(&mut p))?; Some(p[..n].to_vec()) }
    // Ein Test, weil er Signale des ganzen Prozesses verstellt
    #[test] fn alles() {
        assert_eq!(sh("/usr/bin/cat", b"geheim").as_deref(), Some(&b"geheim"[..])); assert_eq!(sh("exit 0", b"").as_deref(), Some(&b""[..]));
        assert_eq!(sh("/usr/bin/cat; exit 1", b"x"), None); assert_eq!(sh("kill -9 $$", b""), None); assert_eq!(ausfuehren(&["/gibt/es/nicht"], b"", None), None); assert_eq!(ausfuehren(&["a\0b"], b"", None), None);
        // endet, ohne zu lesen: weder SIGPIPE noch falscher Erfolg mit halber Eingabe
        for _ in 0..50 { let _ = sh("exec 0<&-; exit 0", &[7; 1024]); }
        assert_eq!(sh("printf %0100d 0", b"").map(|t| t.len()), Some(100)); assert_eq!(sh("printf %0101d 0", b""), None); assert_eq!(sh("/usr/bin/yes", b""), None);
        assert_eq!(ausfuehren(&["/bin/sh", "-c", "echo viel; echo mehr"], b"", None), Some(0));
        assert_eq!(sh("echo $PATH $LC_ALL $HOME; ls /proc/self/fd | /usr/bin/wc -l", b"").as_deref(), Some(&b"/usr/bin C\n4\n"[..]));
        // Frist
        let t = Instant::now(); assert_eq!(mit_frist(&["/bin/sleep", "20"], b"", None, Duration::from_millis(300)), None); assert!(t.elapsed() < Duration::from_secs(2));
        let t = Instant::now(); assert_eq!(sh("exec >/dev/null; exec /bin/sleep 20", b""), None); assert!(t.elapsed() < Duration::from_secs(4));
        // SIGCHLD ignoriert (Kernel räumt Kinder selbst weg): Ergebnis trotzdem richtig, Einstellung danach wie vorher
        unsafe { libc::signal(libc::SIGCHLD, libc::SIG_IGN); }
        assert_eq!(sh("echo a", b"").as_deref(), Some(&b"a\n"[..])); assert_eq!(sh("exit 3", b""), None);
        assert_eq!(unsafe { libc::signal(libc::SIGCHLD, libc::SIG_DFL) }, libc::SIG_IGN);
        // keine Kinder übrig
        assert_eq!(unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) }, -1);
    }
}
