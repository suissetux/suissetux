// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gespräch mit dem Prüfprogramm von polkit (`polkit-agent-helper-1`): Es läuft als root und fragt PAM.
//! Ablauf wie in `polkitagentsession.c` von polkit 127: über den Anschluss von systemd zuerst der Benutzername, dann die Kennung der Anfrage;
//! ohne Anschluss das Programm selbst (setuid) mit der Kennung auf der Standardeingabe. Danach kommt je Zeile eine Meldung.
use crate::text::g_auf;
use std::{io::{self, BufRead, BufReader, Read, Write}, os::unix::net::UnixStream, process::{Child, Command, Stdio}};

pub const ANSCHLUSS: &str = "/run/polkit/agent-helper.socket";
pub const PROGRAMM: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
#[derive(Clone, Debug, PartialEq)]
pub enum Pam { /// PAM will eine Antwort; `sichtbar`: darf beim Tippen zu lesen sein
    Frage { text: String, sichtbar: bool }, Info(String), Fehler(String), Erfolg, Misserfolg }
/// Eine Zeile des Prüfprogramms. Unbekanntes gilt wie bei polkit als Misserfolg.
pub fn lesen(z: &str) -> Pam {
    let nach = |v: &str| z.strip_prefix(v).map(|t| g_auf(t.strip_prefix(' ').unwrap_or(t)));
    if let Some(t) = nach("PAM_PROMPT_ECHO_OFF") { Pam::Frage { text: t, sichtbar: false } } else if let Some(t) = nach("PAM_PROMPT_ECHO_ON") { Pam::Frage { text: t, sichtbar: true } } else if let Some(t) = nach("PAM_ERROR_MSG") { Pam::Fehler(t) } else if let Some(t) = nach("PAM_TEXT_INFO") { Pam::Info(t) } else if z.starts_with("SUCCESS") { Pam::Erfolg } else { Pam::Misserfolg }
}
enum Weg { Anschluss(UnixStream), Kind(Child) }
pub struct Helfer { weg: Weg }
impl Helfer {
    pub fn starten(benutzer: &str, kennung: &str, melden: impl Fn(Pam) + Send + 'static) -> io::Result<Self> {
        Self::auf(ANSCHLUSS, PROGRAMM, benutzer, kennung, melden)
    }
    fn auf(anschluss: &str, programm: &str, benutzer: &str, kennung: &str, melden: impl Fn(Pam) + Send + 'static) -> io::Result<Self> {
        if [benutzer, kennung].iter().any(|t| t.is_empty() || t.contains(['\n', '\0'])) { return Err(io::ErrorKind::InvalidInput.into()) }
        let (weg, aus): (Weg, Box<dyn Read + Send>) = match UnixStream::connect(anschluss) {
            Ok(mut s) => { s.write_all(format!("{benutzer}\n{kennung}\n").as_bytes())?; let l = s.try_clone()?; (Weg::Anschluss(s), Box::new(l)) }
            Err(_) => { let mut k = Command::new(programm).arg(benutzer).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?; k.stdin.as_mut().unwrap().write_all(format!("{kennung}\n").as_bytes())?; let l = k.stdout.take().unwrap(); (Weg::Kind(k), Box::new(l)) }
        };
        std::thread::spawn(move || {
            for z in BufReader::new(aus).lines() { let Ok(z) = z else { break }; let p = lesen(&z); let ende = matches!(p, Pam::Erfolg | Pam::Misserfolg); melden(p); if ende { return } }
            melden(Pam::Misserfolg)
        }); Ok(Self { weg })
    }
    /// Antwort auf die letzte Frage, in einem Stück geschrieben
    pub fn antworten(&mut self, t: &str) -> io::Result<()> {
        let mut v = zeroize::Zeroizing::new(Vec::with_capacity(t.len() + 1)); v.extend_from_slice(t.as_bytes()); v.push(b'\n'); match &mut self.weg { Weg::Anschluss(s) => s.write_all(&v), Weg::Kind(k) => k.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?.write_all(&v) }
    }
}
/// Abbrechen heisst: Verbindung zu. Das Prüfprogramm bekommt keine Antwort mehr und beendet sich.
impl Drop for Helfer { fn drop(&mut self) { match &mut self.weg { Weg::Anschluss(s) => { let _ = s.shutdown(std::net::Shutdown::Both); } Weg::Kind(k) => { drop(k.stdin.take()); let _ = k.kill(); let _ = k.wait(); } } } }

/// Meldungen der üblichen PAM-Bausteine in der Sprache des Benutzers; das Prüfprogramm läuft als Dienst ohne Sprache
pub fn uebersetzen(t: &str) -> (Zeichen, String) {
    let t = t.trim(); let k = t.to_ascii_lowercase(); use Zeichen::*; let u = |s: &'static str| crate::texte::t(s).to_string();
    if k.contains("fingerprint") || k.contains("finger") {
        return (Finger, if k.contains("failed to match") || k.contains("no match") { u("Fingerabdruck nicht erkannt. Versuchen Sie es nochmals oder geben Sie das Passwort ein.") } else if k.contains("too short") || k.contains("not centered") || k.contains("remove your finger") { u("Bitte den Finger nochmals auflegen.") } else if k.contains("place") || k.contains("swipe") || k.contains("scan") || k.contains("touch") { u("Finger auf den Sensor legen oder das Passwort eingeben.") } else { t.into() })
    }
    if k.contains("verification timed out") { return (Finger, u("Der Fingersensor wartet nicht mehr. Bitte das Passwort eingeben.")) }
    if k.contains("touch") && (k.contains("device") || k.contains("key") || k.contains("authenticator")) { return (Schluessel, u("Sicherheitsschlüssel berühren.")) }
    if k.contains("insert your") { return (Schluessel, u("Sicherheitsschlüssel einstecken und Eingabetaste drücken.")) }
    if k.contains("account is locked") || k.contains("minutes left to unlock") || k.contains("minute left to unlock") { return (Warnung, u("Das Konto ist nach zu vielen falschen Versuchen kurz gesperrt. Bitte später nochmals versuchen.")) }
    if k.contains("account has expired") { return (Warnung, u("Dieses Konto ist abgelaufen.")) }
    (Hinweis, t.into())
}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Zeichen { Finger, Schluessel, Warnung, Hinweis }
/// Fragt PAM nach dem gewöhnlichen Passwort?
pub fn ist_passwort(t: &str) -> bool { let k = t.trim().trim_end_matches(':').trim().to_lowercase(); k.is_empty() || ["password", "passwort", "mot de passe", "contraseña"].iter().any(|w| k == *w || k.starts_with(w) && !k.contains("pin")) || k.ends_with("password") && !k.contains("one-time") }
#[cfg(test)]
mod tests {
    use super::*; use std::{os::unix::net::UnixListener, sync::mpsc};
    #[test] fn zeilen() {
        assert_eq!(lesen("PAM_PROMPT_ECHO_OFF Password: "), Pam::Frage { text: "Password: ".into(), sichtbar: false }); assert_eq!(lesen("PAM_PROMPT_ECHO_ON Code\\n"), Pam::Frage { text: "Code\n".into(), sichtbar: true }); assert_eq!(lesen("PAM_TEXT_INFO Gr\\303\\274ezi"), Pam::Info("Grüezi".into())); assert_eq!(lesen("PAM_ERROR_MSG"), Pam::Fehler(String::new()));
        assert_eq!([lesen("SUCCESS"), lesen("FAILURE"), lesen("quatsch")], [Pam::Erfolg, Pam::Misserfolg, Pam::Misserfolg]); assert!(ist_passwort("Password: ") && ist_passwort("Passwort:") && ist_passwort("") && !ist_passwort("PIN: ") && !ist_passwort("Verification code: "));
    }
    fn ordner() -> std::path::PathBuf { let o = std::env::temp_dir().join(format!("suidialog-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], "")); std::fs::create_dir_all(&o).unwrap(); o }
    #[test] fn ueber_den_anschluss() {
        let o = ordner(); let p = o.join("a"); let _ = std::fs::remove_file(&p); let l = UnixListener::bind(&p).unwrap();
        let f = std::thread::spawn(move || { let (s, _) = l.accept().unwrap(); let mut r = BufReader::new(s.try_clone().unwrap()); let mut s = s; let mut z = || { let mut t = String::new(); r.read_line(&mut t).unwrap(); t }; assert_eq!((z().as_str(), z().as_str()), ("hans\n", "7-abc\n")); s.write_all(b"PAM_TEXT_INFO Hallo\nPAM_PROMPT_ECHO_OFF Password: \n").unwrap(); let a = z(); s.write_all(if a == "ge heim\n" { b"SUCCESS\n" } else { b"FAILURE\n" }).unwrap(); });
        let (tx, rx) = mpsc::channel(); let mut h = Helfer::auf(p.to_str().unwrap(), "/gibt/es/nicht", "hans", "7-abc", move |p| tx.send(p).unwrap()).unwrap(); assert_eq!(rx.recv().unwrap(), Pam::Info("Hallo".into())); assert!(matches!(rx.recv().unwrap(), Pam::Frage { sichtbar: false, .. })); h.antworten("ge heim").unwrap(); assert_eq!(rx.recv().unwrap(), Pam::Erfolg); f.join().unwrap(); let _ = std::fs::remove_dir_all(o);
    }
    /// Startet ein anderer Test genau jetzt ein Programm, gilt das frisch geschriebene Skript kurz als belegt
    fn auf(p: &str, tx: mpsc::Sender<Pam>) -> Helfer { for _ in 0..50 { let tx = tx.clone(); match Helfer::auf("/gibt/es/nicht", p, "hans", "9", move |p| { let _ = tx.send(p); }) { Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => std::thread::sleep(std::time::Duration::from_millis(20)), h => return h.unwrap() } } panic!("Skript bleibt belegt") }
    #[test] fn ueber_das_programm_und_abbruch() {
        use std::os::unix::fs::PermissionsExt; let o = ordner(); let p = o.join("h"); std::fs::write(&p, "#!/bin/sh\nread c\n[ \"$1/$c\" = hans/9 ] || exit 1\necho 'PAM_PROMPT_ECHO_OFF Password: '\nread a || exit 1\n[ \"$a\" = gut ] && echo SUCCESS || echo FAILURE\n").unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (a, e) in [("gut", Pam::Erfolg), ("schlecht", Pam::Misserfolg)] { let (tx, rx) = mpsc::channel(); let mut h = auf(p.to_str().unwrap(), tx); assert!(matches!(rx.recv().unwrap(), Pam::Frage { .. })); h.antworten(a).unwrap(); assert_eq!(rx.recv().unwrap(), e); }
        let (tx, rx) = mpsc::channel(); let h = auf(p.to_str().unwrap(), tx); rx.recv().unwrap(); drop(h); assert_eq!(rx.recv().unwrap(), Pam::Misserfolg);
        assert!(Helfer::auf("/x", "/x", "a\nb", "9", |_| {}).is_err()); assert!(Helfer::auf("/x", "/x", "a", "9", |_| {}).is_err()); let _ = std::fs::remove_dir_all(o);
    }
    #[test] fn bekannte_meldungen() { assert_eq!(uebersetzen("Place your finger on the fingerprint reader").0, Zeichen::Finger); assert_eq!(uebersetzen("Please touch the device.").0, Zeichen::Schluessel); assert_eq!(uebersetzen("Etwas Eigenes"), (Zeichen::Hinweis, "Etwas Eigenes".into())) }
}
