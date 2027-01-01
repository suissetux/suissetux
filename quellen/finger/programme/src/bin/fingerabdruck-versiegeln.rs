// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Versiegelt nach einer geglückten Anmeldung mit Passwort dieses Passwort für die Anmeldung mit Fingerabdruck und setzt den Fehlerzähler zurück.
//! pam_exec startet es in /etc/pam.d/sddm als eigenen Prozess und gibt das Passwort über die Eingabe. Erlauben oder verbieten kann es nichts: Die Zeile ist „optional“.
//! Fehlt das Programm, ist es beschädigt oder stürzt es ab, geht die Anmeldung mit Passwort trotzdem weiter.
//!
//! Versiegelt wird mit systemd-creds: AES-256-GCM, Schlüssel aus TPM (PCR 7 = Zustand von Secure Boot) und dem geheimen Schlüssel dieses Systems.
//! Ist weder das Laufwerk verschlüsselt noch ein TPM da, wird nichts abgelegt; der Finger meldet dann trotzdem an, nur ohne die gespeicherten Passwörter zu öffnen.
use gemein::*;
use programme::kennung;
use std::ffi::CString;
use std::fs;
use std::io::Read;
use std::os::fd::FromRawFd;
use tresor::{Abgelegt, Geheim, MAX, gleich, oeffnen, versiegeln};

fn sage(t: &str) { if let Ok(t) = CString::new(t) { unsafe { libc::syslog(libc::LOG_AUTHPRIV | libc::LOG_INFO, c"%s".as_ptr(), t.as_ptr()) } } }

/// Liest das Passwort: bis zum Ende oder zur ersten Null (pam_exec schickt sie je nach Fassung mit). Zu lang: nichts versiegeln.
fn lesen(mut von: impl Read, g: &mut Geheim) -> bool {
    let mut n = 0;
    loop {
        let Some(platz) = g.puffer().get_mut(n..).filter(|p| !p.is_empty()) else { g.loeschen(); return false };
        match von.read(platz) { Ok(0) => break, Ok(m) => n += m, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => { g.loeschen(); return false } }
    }
    let n = g.puffer().iter().take(n).position(|b| *b == 0).unwrap_or(n);
    n > 0 && n <= MAX && g.setze_laenge(n)
}

fn tun() {
    // Nur für die Anmeldung selbst, nicht für „setcred“ oder Sitzungen
    if unsafe { libc::geteuid() } != 0 || std::env::var("PAM_TYPE").as_deref() != Ok("auth") { return }
    let Ok(wer) = std::env::var("PAM_USER") else { return };
    let Some(uid) = kennung(&wer) else { return };
    if !eingerichtet_fuer(&wer) || !hat_finger(&wer) {
        let _ = fs::remove_file(ohne(uid)); if fs::remove_file(siegel(uid)).is_ok() { sage("kein Finger mehr eingelernt, versiegeltes Passwort geloescht") }
        return
    }
    let (Some(mut getippt), Some(mut alt)) = (Geheim::neu(), Geheim::neu()) else { return };
    // Direkt vom Dateigriff: std::io::stdin() behielte eine Kopie des Passworts in seinem Zwischenspeicher
    let ein = std::mem::ManuallyDrop::new(unsafe { fs::File::from_raw_fd(0) });
    if !lesen(&*ein, &mut getippt) { return }
    let _ = fs::remove_file(zaehler(uid));
    if !(oeffnen(uid, &mut alt) && gleich(alt.bytes(), getippt.bytes())) { sage(match versiegeln(uid, getippt.bytes()) { Abgelegt::Versiegelt => "Passwort fuer die Anmeldung mit Fingerabdruck versiegelt", Abgelegt::Ohne => "Kein Passwort abgelegt, der Finger meldet ohne an", Abgelegt::Nein => "Passwort liess sich nicht versiegeln" }) }
    // Beim nächsten Start wird zuerst nach seinem Finger gefragt
    zuletzt_merken(uid);
}

fn main() {
    unsafe {
        libc::openlog(c"fingerabdruck-versiegeln".as_ptr(), libc::LOG_PID, libc::LOG_AUTHPRIV);
        libc::umask(0o077);
        // Die Anmeldung wartet auf dieses Programm: Nach 40 Sekunden beendet es der Kernel, auch wenn alles andere hängt
        let mut keine: libc::sigset_t = std::mem::zeroed(); libc::sigemptyset(&mut keine); libc::sigprocmask(libc::SIG_SETMASK, &keine, std::ptr::null_mut());
        libc::signal(libc::SIGALRM, libc::SIG_DFL); libc::alarm(40);
        // Kein Absturzabbild mit dem Passwort
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0);
    }
    let _ = std::panic::catch_unwind(tun);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn eingabe() {
        let l = |t: &[u8]| { let mut g = Geheim::neu().unwrap(); lesen(t, &mut g).then(|| g.bytes().to_vec()) };
        assert_eq!(l(b"abc").as_deref(), Some(&b"abc"[..])); assert_eq!(l(b"abc\0").as_deref(), Some(&b"abc"[..])); assert_eq!(l(b"a b\n").as_deref(), Some(&b"a b\n"[..]));
        assert_eq!(l(b""), None); assert_eq!(l(b"\0"), None); assert_eq!(l(&[b'x'; MAX]).map(|v| v.len()), Some(MAX)); assert_eq!(l(&[b'x'; MAX + 1]), None); assert_eq!(l(&[b'x'; 9000]), None);
    }
}
