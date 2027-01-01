// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Direkter Zugang zum Sicherheitsschlüssel über libfido2 (dieselbe Bibliothek, die auch systemd benutzt).
//! Sie wird erst zur Laufzeit geladen: Fehlt sie, gibt es einfach keine Auskunft, und es bleibt beim Passwort.
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::Marke;
use std::{ffi::{CString, c_char, c_int, c_void}, ptr::null, sync::OnceLock};

type Z = *mut c_void;
macro_rules! bibliothek { ($($n:ident: fn($($a:ty),*) $(-> $r:ty)?;)*) => {
    #[allow(non_snake_case)] struct Bib { $($n: unsafe extern "C" fn($($a),*) $(-> $r)?),* }
    fn laden() -> Option<Bib> { unsafe {
        let b = libc::dlopen(c"libfido2.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL); if b.is_null() { return None }
        Some(Bib { $($n: { let f = libc::dlsym(b, concat!(stringify!($n), "\0").as_ptr().cast()); if f.is_null() { return None } std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($a),*) $(-> $r)?>(f) }),* })
    } }
} }
bibliothek! {
    fido_init: fn(c_int);
    fido_dev_info_new: fn(usize) -> Z; fido_dev_info_free: fn(*mut Z, usize); fido_dev_info_manifest: fn(Z, usize, *mut usize) -> c_int;
    fido_dev_info_ptr: fn(Z, usize) -> Z; fido_dev_info_path: fn(Z) -> *const c_char;
    fido_dev_new: fn() -> Z; fido_dev_free: fn(*mut Z); fido_dev_open: fn(Z, *const c_char) -> c_int; fido_dev_close: fn(Z) -> c_int;
    fido_dev_is_fido2: fn(Z) -> bool; fido_dev_has_uv: fn(Z) -> bool; fido_dev_supports_uv: fn(Z) -> bool; fido_dev_has_pin: fn(Z) -> bool; fido_dev_set_timeout: fn(Z, c_int) -> c_int;
    fido_dev_get_uv_retry_count: fn(Z, *mut c_int) -> c_int; fido_dev_get_retry_count: fn(Z, *mut c_int) -> c_int;
    fido_assert_new: fn() -> Z; fido_assert_free: fn(*mut Z); fido_assert_set_rp: fn(Z, *const c_char) -> c_int;
    fido_assert_set_clientdata_hash: fn(Z, *const u8, usize) -> c_int; fido_assert_allow_cred: fn(Z, *const u8, usize) -> c_int;
    fido_assert_set_extensions: fn(Z, c_int) -> c_int; fido_assert_set_hmac_salt: fn(Z, *const u8, usize) -> c_int; fido_assert_set_up: fn(Z, c_int) -> c_int;
    fido_dev_get_assert: fn(Z, Z, *const c_char) -> c_int; fido_assert_hmac_secret_ptr: fn(Z, usize) -> *const u8; fido_assert_hmac_secret_len: fn(Z, usize) -> usize;
    fido_bio_template_array_new: fn() -> Z; fido_bio_template_array_free: fn(*mut Z); fido_bio_dev_get_template_array: fn(Z, Z, *const c_char) -> c_int;
}
fn bib() -> Option<&'static Bib> { static B: OnceLock<Option<Bib>> = OnceLock::new(); B.get_or_init(|| { let b = laden()?; unsafe { (b.fido_init)(0) } Some(b) }).as_ref() }

const HMAC: c_int = 1; const NEIN: c_int = 1; const JA: c_int = 2;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fehler { /// PIN falsch, der Schlüssel zählt mit
    PinFalsch, /// Dreimal falsch hintereinander: erst nach neuem Einstecken wieder; oder achtmal falsch: für immer
    PinGesperrt, /// Gehört nicht zu diesem Laufwerk
    Fremd, Anderes(c_int) }
pub fn fehler(code: c_int) -> Result<(), Fehler> { match code { 0 => Ok(()), 0x31 | 0x33 => Err(Fehler::PinFalsch), 0x32 | 0x34 => Err(Fehler::PinGesperrt), 0x2e => Err(Fehler::Fremd), c => Err(Fehler::Anderes(c)) } }

/// Wie viele Versuche der Schlüssel noch zulässt. Das Abfragen selbst zählt nicht als Versuch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand { /// Kann Fingerabdrücke und hat einen gespeichert
    pub finger: bool, pub pin: bool, pub finger_uebrig: Option<u32>, pub pin_uebrig: Option<u32> }

pub struct Geraet { b: &'static Bib, d: Z }
impl Drop for Geraet { fn drop(&mut self) { unsafe { (self.b.fido_dev_close)(self.d); (self.b.fido_dev_free)(&mut self.d) } } }
/// So lange darf ein Schlüssel für eine kurze Auskunft brauchen. Ohne Grenze wartete ein hängendes Gerät am USB-Anschluss ewig, und das Passwort käme nie an die Reihe
const KURZ: c_int = 3_000;
/// Nach dieser Zeit wird kein weiteres Gerät mehr geöffnet
const GESAMT: std::time::Duration = std::time::Duration::from_secs(8);
/// Alle eingesteckten Schlüssel, geöffnet
pub fn geraete() -> Vec<Geraet> {
    let Some(b) = bib() else { return vec![] }; let mut aus = vec![]; let beginn = std::time::Instant::now();
    unsafe {
        let mut liste = (b.fido_dev_info_new)(16); if liste.is_null() { return aus } let mut n = 0usize;
        if (b.fido_dev_info_manifest)(liste, 16, &mut n) == 0 { for i in 0..n {
            let p = (b.fido_dev_info_path)((b.fido_dev_info_ptr)(liste, i)); if p.is_null() { continue } if beginn.elapsed() > GESAMT { break }
            let d = (b.fido_dev_new)(); if d.is_null() { continue } (b.fido_dev_set_timeout)(d, KURZ);
            if (b.fido_dev_open)(d, p) == 0 { let g = Geraet { b, d }; if (b.fido_dev_is_fido2)(d) { aus.push(g) } } else { let mut d = d; (b.fido_dev_free)(&mut d) }
        } }
        (b.fido_dev_info_free)(&mut liste, 16);
    }
    aus
}
impl Geraet {
    pub fn stand(&self) -> Stand { unsafe {
        (self.b.fido_dev_set_timeout)(self.d, KURZ);
        let zahl = |f: unsafe extern "C" fn(Z, *mut c_int) -> c_int| { let mut n = -1; (f(self.d, &mut n) == 0 && n >= 0).then_some(n as u32) };
        let pin = (self.b.fido_dev_has_pin)(self.d);
        // Ein gesperrter Schlüssel darf sich auch mit „kann Finger, zurzeit aus“ melden; ob er gesperrt ist, sagt allein der Zähler
        let kann = (self.b.fido_dev_has_uv)(self.d) || (self.b.fido_dev_supports_uv)(self.d); let finger_uebrig = if kann { zahl(self.b.fido_dev_get_uv_retry_count) } else { None };
        Stand { finger: (self.b.fido_dev_has_uv)(self.d) || (kann && finger_uebrig == Some(0)), pin, finger_uebrig, pin_uebrig: if pin { zahl(self.b.fido_dev_get_retry_count) } else { None } }
    } }
    fn abfrage(&self, m: &Marke, pin: Option<&str>, geheimnis: bool, zeit_ms: c_int) -> Result<Vec<u8>, Fehler> {
        let kaputt = Fehler::Anderes(-1); let pin = pin.map(CString::new).transpose().map_err(|_| Fehler::PinFalsch)?; let rp = CString::new(m.rp.as_str()).map_err(|_| kaputt)?; let b = self.b;
        unsafe {
            struct Antwort(&'static Bib, Z); impl Drop for Antwort { fn drop(&mut self) { unsafe { (self.0.fido_assert_free)(&mut self.1) } } }
            let a = Antwort(b, (b.fido_assert_new)()); if a.1.is_null() { return Err(kaputt) }
            fehler((b.fido_assert_set_rp)(a.1, rp.as_ptr()))?; fehler((b.fido_assert_set_clientdata_hash)(a.1, [0u8; 32].as_ptr(), 32))?; fehler((b.fido_assert_allow_cred)(a.1, m.kennung.as_ptr(), m.kennung.len()))?;
            if geheimnis { fehler((b.fido_assert_set_extensions)(a.1, HMAC))?; fehler((b.fido_assert_set_hmac_salt)(a.1, m.salz.as_ptr(), m.salz.len()))?; if m.beruehren { fehler((b.fido_assert_set_up)(a.1, JA))? } } else { fehler((b.fido_assert_set_up)(a.1, NEIN))? }
            (b.fido_dev_set_timeout)(self.d, zeit_ms);
            fehler((b.fido_dev_get_assert)(self.d, a.1, pin.as_ref().map_or(null(), |p| p.as_ptr())))?;
            if !geheimnis { return Ok(vec![]) }
            let (p, n) = ((b.fido_assert_hmac_secret_ptr)(a.1, 0), (b.fido_assert_hmac_secret_len)(a.1, 0)); if p.is_null() || n == 0 { return Err(kaputt) }
            Ok(std::slice::from_raw_parts(p, n).to_vec())
        }
    }
    /// Gehört dieser Schlüssel zu diesem Laufwerk? Ohne PIN, ohne Berührung, kein Versuch wird gezählt. `None`: keine klare Auskunft
    pub fn kennt(&self, m: &Marke) -> Option<bool> { match self.abfrage(m, None, false, 3_000) { Ok(_) => Some(true), Err(Fehler::Fremd) => Some(false), Err(_) => None } }
    /// Prüft die PIN ohne Berührung. Stimmt sie, nimmt der Schlüssel auch wieder Fingerabdrücke an.
    pub fn pin_pruefen(&self, m: &Marke, pin: &str) -> Result<(), Fehler> { self.abfrage(m, Some(pin), false, 10_000).map(|_| ()) }
    /// Dasselbe Geheimnis wie mit dem Finger: Für den Schlüssel ist die PIN eine gleichwertige Bestätigung der Person. Braucht eine Berührung.
    pub fn geheimnis(&self, m: &Marke, pin: &str) -> Result<Vec<u8>, Fehler> { self.abfrage(m, Some(pin), true, 40_000) }
    /// Hebt die Sperre des Fingerabdrucks im laufenden System auf (dort ist der LUKS2-Kopf nicht lesbar): Die Liste der Finger gibt der Schlüssel nur mit richtiger PIN heraus.
    pub fn freigeben(&self, pin: &str) -> Result<(), Fehler> {
        let pin = CString::new(pin).map_err(|_| Fehler::PinFalsch)?;
        unsafe { let mut l = (self.b.fido_bio_template_array_new)(); if l.is_null() { return Err(Fehler::Anderes(-1)) } (self.b.fido_dev_set_timeout)(self.d, 10_000); let r = (self.b.fido_bio_dev_get_template_array)(self.d, l, pin.as_ptr()); (self.b.fido_bio_template_array_free)(&mut l); fehler(r) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn codes() { assert_eq!(fehler(0), Ok(())); assert_eq!(fehler(0x31), Err(Fehler::PinFalsch)); assert_eq!(fehler(0x34), Err(Fehler::PinGesperrt)); assert_eq!(fehler(0x2e), Err(Fehler::Fremd)); assert_eq!(fehler(0x3c), Err(Fehler::Anderes(0x3c))) }
    #[test] fn alle_funktionen_da() { if std::path::Path::new("/usr/lib/x86_64-linux-gnu/libfido2.so.1").exists() { assert!(bib().is_some()) } }
}
