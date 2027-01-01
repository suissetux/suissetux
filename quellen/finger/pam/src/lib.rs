// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! pam_suissetux_finger: Anmeldung mit Fingerabdruck beim Start von SuisseTux.
//!
//! Auftrag `freigeben` (Dienst sddm-autologin, vor pam_unix):
//!     Der Startdienst hat den Finger geprüft und eine Marke in /run hinterlegt, die nur einmal und nur 60 Sekunden gilt.
//!     Mit gültiger Marke wird das versiegelte Passwort geöffnet und als PAM_AUTHTOK gesetzt; pam_unix prüft es danach wie ein getipptes.
//!     In jedem anderen Fall: PAM_AUTH_ERR. Dann erscheint die normale Anmeldung mit Passwort.
//!
//! Auftrag `ohne-passwort`, die Zeile danach: Auf einem Laufwerk ohne Verschlüsselung und ohne TPM liegt kein Passwort. Hat `freigeben` in dieser Anfrage den Finger bestätigt und genau das festgestellt,
//!     meldet diese Zeile Erfolg (`sufficient`), und Passwortprüfung und Schlüsselbunde entfallen. Sonst PAM_IGNORE, dann gilt die Passwortprüfung.
//!
//! Das Versiegeln nach einer Anmeldung mit Passwort macht das eigene Programm fingerabdruck-versiegeln (über pam_exec): Im Weg des Passworts läuft so kein eigener Code im Anmeldeprozess,
//! denn schon eine beschädigte Moduldatei würde ihn beim Laden abstürzen lassen.
//! Dieses Modul läuft in sddm-helper: Kein Rust-Fehler verlässt es (catch_unwind), Kindprozesse und Signale des Aufrufers bleiben unberührt. Stürzt es trotzdem ab, startet SDDM den Anmeldebildschirm.
mod marke;

use libc::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};
use std::panic::{AssertUnwindSafe, catch_unwind};
use tresor::Geheim;

const PAM_SUCCESS: c_int = 0;
const PAM_AUTH_ERR: c_int = 7;
const PAM_IGNORE: c_int = 25;
const PAM_USER: c_int = 2;
const PAM_AUTHTOK: c_int = 6;
/// Vermerk in der laufenden Anfrage: Finger bestätigt, kein Passwort abgelegt. Nur dieses Modul setzt ihn, von aussen ist er nicht erreichbar.
const OHNE: &CStr = c"suissetux-finger-ohne-passwort";

/// Undurchsichtig, gehört PAM
#[repr(C)] pub struct Griff { _privat: [u8; 0] }
unsafe extern "C" {
    fn pam_get_item(h: *const Griff, art: c_int, wert: *mut *const c_void) -> c_int;
    fn pam_set_item(h: *mut Griff, art: c_int, wert: *const c_void) -> c_int;
    fn pam_set_data(h: *mut Griff, name: *const c_char, wert: *mut c_void, ende: Option<unsafe extern "C" fn(*mut Griff, *mut c_void, c_int)>) -> c_int;
    fn pam_get_data(h: *const Griff, name: *const c_char, wert: *mut *const c_void) -> c_int;
    fn pam_syslog(h: *const Griff, stufe: c_int, form: *const c_char, ...);
}

/// Eine laufende PAM-Anfrage
struct Pam(*mut Griff);
impl Pam {
    /// Text aus PAM; gilt, bis der Wert neu gesetzt wird. Das Modul setzt nur PAM_AUTHTOK, und erst nach der letzten Verwendung.
    fn text(&self, art: c_int) -> Option<&CStr> {
        let mut p: *const c_void = std::ptr::null();
        if unsafe { pam_get_item(self.0, art, &mut p) } != PAM_SUCCESS || p.is_null() { return None }
        Some(unsafe { CStr::from_ptr(p.cast()) })
    }
    fn sage(&self, t: &str) { if let Ok(t) = CString::new(t) { unsafe { pam_syslog(self.0, libc::LOG_NOTICE, c"%s".as_ptr(), t.as_ptr()) } } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Auftrag { Freigeben, OhnePasswort }
fn auftrag(argc: c_int, argv: *const *const c_char) -> Option<Auftrag> {
    if argc != 1 || argv.is_null() { return None }
    let a = unsafe { *argv }; if a.is_null() { return None }
    match unsafe { CStr::from_ptr(a) }.to_bytes() { b"freigeben" => Some(Auftrag::Freigeben), b"ohne-passwort" => Some(Auftrag::OhnePasswort), _ => None }
}

/// Kennung eines Benutzers; root nie
fn kennung(wer: &CStr) -> Option<u32> {
    let mut e: libc::passwd = unsafe { std::mem::zeroed() }; let mut r = std::ptr::null_mut(); let mut puffer = vec![0 as c_char; 16384];
    let f = unsafe { libc::getpwnam_r(wer.as_ptr(), &mut e, puffer.as_mut_ptr(), puffer.len(), &mut r) };
    (f == 0 && !r.is_null() && e.pw_uid != 0).then_some(e.pw_uid)
}

/// Ein gesperrtes Konto (`usermod -L`) hat ein „!“ vor dem Passwort. Sonst merkt das pam_unix beim Prüfen; ohne Passwort müssen wir selbst hinsehen. Im Zweifel gesperrt.
fn konto_gesperrt(wer: &CStr) -> bool {
    let mut e: libc::spwd = unsafe { std::mem::zeroed() }; let mut r = std::ptr::null_mut(); let mut puffer = vec![0 as c_char; 16384];
    if unsafe { libc::getspnam_r(wer.as_ptr(), &mut e, puffer.as_mut_ptr(), puffer.len(), &mut r) } != 0 || r.is_null() || e.sp_pwdp.is_null() { return true }
    !matches!(unsafe { CStr::from_ptr(e.sp_pwdp) }.to_bytes().first(), Some(b'$'))
}

fn freigeben(p: &Pam) -> c_int {
    if unsafe { libc::geteuid() } != 0 { return PAM_AUTH_ERR }
    let Some(wer) = p.text(PAM_USER).map(CStr::to_owned) else { return PAM_AUTH_ERR };
    let (Some(uid), Ok(name)) = (kennung(&wer), wer.to_str()) else { return PAM_AUTH_ERR };
    // Zuerst die Marke: Sie wird bei jedem Versuch verbraucht, auch wenn danach etwas nicht stimmt
    if !marke::einloesen(uid) { p.sage("keine gueltige Fingerpruefung, Anmeldung nur mit Passwort"); return PAM_AUTH_ERR }
    if !gemein::eingerichtet_fuer(name) || !gemein::hat_finger(name) { p.sage("Fingerabdruck ist fuer diesen Benutzer nicht eingerichtet"); return PAM_AUTH_ERR }
    if tresor::nur_finger(uid) {
        if konto_gesperrt(&wer) { p.sage("Konto gesperrt"); return PAM_AUTH_ERR }
        p.sage("Finger geprueft, kein Passwort abgelegt: Anmeldung ohne Schluesselbund");
        return if unsafe { pam_set_data(p.0, OHNE.as_ptr(), OHNE.as_ptr() as *mut c_void, None) } == PAM_SUCCESS { PAM_SUCCESS } else { PAM_AUTH_ERR }
    }
    let Some(mut g) = Geheim::neu() else { return PAM_AUTH_ERR };
    if !tresor::oeffnen(uid, &mut g) || g.leer() || g.bytes().contains(&0) { p.sage("Passwort nicht freigegeben (Secure Boot oder UEFI geaendert?), Anmeldung mit Passwort versiegelt es neu"); return PAM_AUTH_ERR }
    // Geheim ist grösser als der Inhalt und mit Nullen gefüllt: der Text ist abgeschlossen. PAM macht sich eine eigene Kopie und löscht sie selbst.
    if unsafe { pam_set_item(p.0, PAM_AUTHTOK, g.zeiger().cast()) } == PAM_SUCCESS { PAM_SUCCESS } else { PAM_AUTH_ERR }
}

fn ohne_passwort(p: &Pam) -> c_int { let mut d: *const c_void = std::ptr::null(); if unsafe { pam_get_data(p.0, OHNE.as_ptr(), &mut d) } == PAM_SUCCESS && d == OHNE.as_ptr().cast() { PAM_SUCCESS } else { PAM_IGNORE } }

/// # Safety
/// Wird von PAM mit gültigem Griff und gültigen Argumenten aufgerufen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_authenticate(h: *mut Griff, _flags: c_int, argc: c_int, argv: *const *const c_char) -> c_int {
    // Unbekannter Auftrag (Tippfehler in der PAM-Datei): ablehnen, nie erlauben
    let (false, Some(a)) = (h.is_null(), auftrag(argc, argv)) else { return PAM_AUTH_ERR };
    catch_unwind(AssertUnwindSafe(|| match a { Auftrag::Freigeben => freigeben(&Pam(h)), Auftrag::OhnePasswort => ohne_passwort(&Pam(h)) })).unwrap_or(PAM_AUTH_ERR)
}
/// # Safety
/// Wird von PAM aufgerufen; tut nichts. Ohne Passwort meldet hier kein anderes Modul Erfolg, darum wir; an der Prüfung davor ändert das nichts mehr.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_setcred(h: *mut Griff, _flags: c_int, argc: c_int, argv: *const *const c_char) -> c_int {
    if h.is_null() || auftrag(argc, argv) != Some(Auftrag::OhnePasswort) { return PAM_IGNORE }
    catch_unwind(AssertUnwindSafe(|| ohne_passwort(&Pam(h)))).unwrap_or(PAM_IGNORE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn auftraege() {
        let f = |a: &[&CStr]| { let v: Vec<*const c_char> = a.iter().map(|x| x.as_ptr()).collect(); auftrag(v.len() as c_int, v.as_ptr()) };
        assert_eq!((f(&[c"freigeben"]), f(&[c"ohne-passwort"])), (Some(Auftrag::Freigeben), Some(Auftrag::OhnePasswort))); for a in [&[][..], &[c"freigeben", c"x"], &[c"Freigeben"], &[c"versiegeln"], &[c""], &[c"ohne"]] { assert_eq!(f(a), None) } assert_eq!(auftrag(1, std::ptr::null()), None);
        let v = [c"freigeben".as_ptr()]; assert_eq!(unsafe { pam_sm_authenticate(std::ptr::null_mut(), 0, 1, v.as_ptr()) }, PAM_AUTH_ERR);
    }
    #[test] fn unbekannt_ist_gesperrt() { assert!(konto_gesperrt(c"gibt-es-nicht-xyz") && konto_gesperrt(c"")) }
    #[test] fn root_nie() { assert_eq!(kennung(c"root"), None); assert_eq!(kennung(c"gibt-es-nicht-xyz"), None); assert_eq!(kennung(c""), None); }
}
