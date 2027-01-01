// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Passwörter für GnuPG (`pinentry`, Assuan-Protokoll) und SSH (`ssh-askpass`) auf derselben Karte wie die Systemrechte.
//! Lässt sich hier nichts zeigen, übernimmt `pinentry-qt`, bevor ein Wort gewechselt ist (es kann auch im Terminal fragen).
use crate::{Fehler, feld::{Feld, Geheim}, fenster::{Art, Inhalt, Lage}, helfer::Zeichen, karte::Bild, text::ohne_kuerzel, texte::{t, tf}, wer};
use malen::Mittel;
use std::{any::Any, io::{BufRead, Write}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, PartialEq)] pub enum Antwort { Ok, Nein, Abbruch, Zeit }
pub struct Karte { pub bild: Bild, zeit: Option<Duration>, /// Zweites Feld muss gleich sein; Meldung, wenn nicht
    ungleich: String, antwort: Antwort }
impl Karte { fn zeigen(self) -> Result<(Antwort, Geheim), Fehler> { let k: Box<dyn Any> = crate::fenster::laufen(Box::new(self), None)?; let mut k = k.downcast::<Karte>().map_err(|_| "Karte")?; Ok((k.antwort, k.bild.feld.nehmen())) } }
impl Inhalt for Karte {
    fn art(&self) -> Art { Art::Karte }
    fn beginn(&mut self, l: &mut Lage) { l.fokus = Some(if self.bild.mit_feld { "feld" } else { "enter" }.into()); if let Some(z) = self.zeit { l.frist(z, 1) } }
    fn masse(&mut self, m: &mut Mittel, l: &Lage) -> (f32, f32) { self.bild.masse(m, l.feststell, l.hoechst) }
    fn zeichnen(&mut self, m: &mut crate::baukasten::Maler, _: f32, h: f32, l: &Lage) { self.bild.zeichnen(m, h, l.feststell) }
    fn feld(&mut self, id: &str) -> Option<&mut Feld> { self.bild.feld(id) }
    fn druck(&mut self, id: &str, l: &mut Lage) {
        match id {
            "enter" => { if let Some(w) = &self.bild.wieder { if l.fokus.as_deref() == Some("feld") && w.ist_leer() { l.fokus = Some("wieder".into()); return } if w.text() != self.bild.feld.text() { self.bild.fehler = self.ungleich.clone(); if let Some(w) = &mut self.bild.wieder { w.leeren() } l.fokus = Some("wieder".into()); l.wackeln = Some(Instant::now()); return } } else if self.bild.mit_feld && self.bild.feld.ist_leer() { return } self.antwort = Antwort::Ok; l.ende = true }
            "nein" => { self.antwort = Antwort::Nein; l.ende = true } "ab" => self.schliessen(l), "details" => self.bild.details_auf = !self.bild.details_auf, _ => {}
        }
    }
    fn schliessen(&mut self, l: &mut Lage) { self.antwort = Antwort::Abbruch; l.ende = true }
    fn frist(&mut self, _: u32, l: &mut Lage) { self.antwort = Antwort::Zeit; l.ende = true }
}
// ---------------------------------------------------------------- pinentry
const ABGEBROCHEN: &str = "ERR 83886179 Operation cancelled <Pinentry>"; const NICHT_BESTAETIGT: &str = "ERR 83886194 Not confirmed <Pinentry>"; const ZEIT: &str = "ERR 83886142 Timeout <Pinentry>";
/// `%0A` → Zeilenumbruch
fn prozent(s: &str) -> String { let b = s.as_bytes(); let mut v = Vec::with_capacity(b.len()); let mut i = 0; while i < b.len() { if b[i] == b'%' && let Some(n) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into_owned() }
/// Datenzeilen, höchstens rund 900 Zeichen lang
fn daten(s: &str) -> zeroize::Zeroizing<Vec<u8>> { let mut v = zeroize::Zeroizing::new(Vec::with_capacity(4 * s.len() + 16)); let mut n = 0; for b in s.bytes() { if n == 0 { v.extend_from_slice(b"D ") } match b { b'%' => v.extend_from_slice(b"%25"), b'\n' => v.extend_from_slice(b"%0A"), b'\r' => v.extend_from_slice(b"%0D"), _ => v.push(b) } n += 1; if n >= 300 { v.push(b'\n'); n = 0 } } if n > 0 { v.push(b'\n') } v }
#[derive(Default, Debug, PartialEq)] struct Wunsch { text: String, frage: String, titel: String, fehler: String, ok: String, nein: String, ab: String, wieder: Option<String>, ungleich: String, zeit: Option<Duration>, besitzer: Option<u32>, vor_ok: String, vor_ab: String, vor_frage: String }
#[derive(Debug, PartialEq)] enum Tun { Nichts, Sagen(String), Passwort, Bestaetigen(bool), Ende }
impl Wunsch {
    fn zeile(&mut self, z: &str) -> Tun {
        let (b, a) = z.split_once(' ').unwrap_or((z, "")); let w = prozent(a.trim_start());
        match b.to_ascii_uppercase().as_str() {
            "SETDESC" => self.text = w, "SETPROMPT" => self.frage = w, "SETTITLE" => self.titel = w, "SETERROR" => self.fehler = w, "SETOK" => self.ok = w, "SETNOTOK" => self.nein = w, "SETCANCEL" => self.ab = w, "SETREPEAT" => self.wieder = Some(w), "SETREPEATERROR" => self.ungleich = w, "SETTIMEOUT" => self.zeit = w.trim().parse().ok().filter(|n| *n > 0).map(Duration::from_secs),
            "SETREPEATOK" | "SETKEYINFO" | "SETQUALITYBAR" | "SETQUALITYBAR_TT" | "SETGENPIN" | "SETGENPIN_TT" | "CLEARPASSPHRASE" | "NOP" => {} "RESET" => *self = Self { besitzer: self.besitzer, ..Default::default() },
            "OPTION" => { let (k, v) = w.split_once('=').map_or((w.trim(), ""), |(k, v)| (k.trim(), v.trim())); match k.trim_start_matches("--") { "default-ok" => self.vor_ok = v.into(), "default-cancel" => self.vor_ab = v.into(), "default-prompt" => self.vor_frage = v.into(), "owner" => self.besitzer = v.split(['/', ' ']).next().and_then(|n| n.parse().ok()), "ttyname" | "ttytype" | "ttyalert" | "display" | "lc-ctype" | "lc-messages" | "grab" | "no-grab" | "parent-wid" | "touch-file" | "allow-external-password-cache" | "allow-emacs-prompt" | "invisible-char" | "debug-wait" | "putenv" => {} k if k.starts_with("default-") || k.starts_with("formatted-") || k.starts_with("constraints-") => {} _ => return Tun::Sagen("ERR 83886254 Unknown option <Pinentry>".into()) } }
            "GETINFO" => return Tun::Sagen(match w.trim() { "pid" => format!("D {}\nOK", std::process::id()), "version" => "D 1.3.2\nOK".into(), "flavor" => "D suidialog\nOK".into(), "ttyinfo" => format!("D - - - ? {}/{} -\nOK", wer::uid(), wer::uid()), _ => "ERR 83886360 IPC parameter error <Pinentry>".into() }),
            "GETPIN" => return Tun::Passwort, "CONFIRM" => return Tun::Bestaetigen(w.contains("--one-button")), "MESSAGE" => return Tun::Bestaetigen(true), "BYE" => return Tun::Ende, "" => return Tun::Nichts, c if c.starts_with('#') => return Tun::Nichts, _ => return Tun::Sagen("ERR 536871187 Unknown IPC command <User defined source 1>".into())
        } Tun::Sagen("OK".into())
    }
    fn karte(&self, feld: bool, ein_knopf: bool) -> Karte {
        let k = |a: &str, b: &str, c: &str| ohne_kuerzel([a, b, c].into_iter().find(|t| !t.is_empty()).unwrap_or(""), '_'); let app = self.besitzer.and_then(|p| wer::app(&kern::apps::alle(), p).bekannt()); let (von, symbol) = app.unwrap_or_default();
        let frage = k(&self.frage, &self.vor_frage, "PIN:"); let frage = frage.trim().trim_end_matches(':').trim(); let leer = if frage.is_empty() || frage.eq_ignore_ascii_case("passphrase") || frage.eq_ignore_ascii_case("password") { t("Passwort").to_string() } else { frage.to_string() };
        let bild = Bild { symbol: if symbol.is_empty() { "dialog-password".into() } else { symbol }, titel: if !self.titel.is_empty() { self.titel.clone() } else if feld { t("Passwort nötig").into() } else { t("Bestätigung nötig").into() }, von, text: self.text.trim().into(), leer, mit_feld: feld, wieder: self.wieder.as_ref().filter(|_| feld).map(|_| Feld::geheim()), fehler: self.fehler.trim().into(), ok: k(&self.ok, &self.vor_ok, t("OK")), ab: if ein_knopf { String::new() } else { k(&self.ab, &self.vor_ab, t("Abbrechen")) }, nein: if feld || ein_knopf || self.nein.is_empty() { String::new() } else { ohne_kuerzel(&self.nein, '_') }, ..Default::default() };
        Karte { bild, zeit: self.zeit, ungleich: if self.ungleich.is_empty() { t("Die beiden Passwörter sind nicht gleich.").into() } else { self.ungleich.clone() }, antwort: Antwort::Abbruch }
    }
}
pub fn pinentry(argumente: &[std::ffi::OsString]) -> i32 {
    let original = || { let e = wer::werden("/usr/bin/pinentry-qt", argumente); eprintln!("pinentry-qt: {e}"); 1 }; if argumente.iter().any(|a| a == "--version" || a == "--help" || a == "-h") || !crate::kann_zeigen() { return original() }
    wer::abschotten(); let mut w = Wunsch::default(); if let Some(z) = argumente.iter().position(|a| a == "--timeout").and_then(|i| argumente.get(i + 1)).and_then(|z| z.to_str()?.parse().ok()).filter(|z| *z > 0) { w.zeit = Some(Duration::from_secs(z)) }
    let mut aus = std::io::stdout().lock(); let mut sagen = |b: &[u8]| aus.write_all(b).and_then(|_| aus.write_all(b"\n")).and_then(|_| aus.flush()).is_ok(); if !sagen(b"OK Pleased to meet you") { return 1 }
    for z in std::io::stdin().lock().lines() {
        let Ok(z) = z else { break }; let gut = match w.zeile(z.trim_end()) {
            Tun::Nichts => true, Tun::Sagen(s) => sagen(s.as_bytes()), Tun::Ende => { sagen(b"OK closing connection"); return 0 }
            Tun::Passwort => { let r = w.karte(true, false).zeigen(); w.fehler.clear(); let wieder = w.wieder.take().is_some(); match r { Ok((Antwort::Ok, g)) => { let mut v = zeroize::Zeroizing::new(Vec::with_capacity(4 * g.len() + 64)); if wieder { v.extend_from_slice(b"S PIN_REPEATED\n") } v.extend_from_slice(&daten(&g)); v.extend_from_slice(b"OK"); sagen(&v) } Ok((Antwort::Zeit, _)) => sagen(ZEIT.as_bytes()), Ok(_) => sagen(ABGEBROCHEN.as_bytes()), Err(e) => { eprintln!("{e}"); sagen(b"ERR 83886166 No pinentry <Pinentry>") } } }
            Tun::Bestaetigen(einer) => { let r = w.karte(false, einer).zeigen(); w.fehler.clear(); match r { Ok((Antwort::Ok, _)) => sagen(b"OK"), Ok(_) if einer => sagen(b"OK"), Ok((Antwort::Nein, _)) => sagen(NICHT_BESTAETIGT.as_bytes()), Ok((Antwort::Zeit, _)) => sagen(ZEIT.as_bytes()), Ok(_) => sagen(ABGEBROCHEN.as_bytes()), Err(e) => { eprintln!("{e}"); sagen(b"ERR 83886166 No pinentry <Pinentry>") } } }
        }; if !gut { return 1 }
    } 0
}
// ---------------------------------------------------------------- ssh-askpass
#[derive(Debug, PartialEq)] pub struct Frage { text: String, zusatz: String, leer: String, geheim: bool, /// Ja/Nein; mit Antwort als Wort (`yes`/`no`) oder nur als Rückgabewert
    janein: Option<bool>, /// Die letzte Eingabe war falsch
    falsch: bool }
/// Was SSH, Git und sudo fragen, in unseren Worten. Unbekanntes bleibt, wie es ist, und gilt als geheim.
pub fn frage(s: &str, art: &str) -> Frage {
    let s = s.trim(); let k = s.to_lowercase(); let ab = |s: &str| s.trim_end_matches([' ', ':']).to_string(); let zitat = || s.split('\'').nth(1).unwrap_or("").to_string(); let f = |text: String, zusatz: String, leer: &str, geheim: bool| Frage { text, zusatz, leer: leer.into(), geheim, janein: None, falsch: false };
    if art == "none" && k.starts_with("confirm user presence for key") { return f(t("Sicherheitsschlüssel berühren.").into(), s["confirm user presence for key".len()..].trim().into(), "", false) }
    if art == "confirm" && k.starts_with("allow use of key") { let (n, rest) = s["allow use of key".len()..].split_once('\n').unwrap_or((&s["allow use of key".len()..], "")); return Frage { janein: Some(false), ..f(t("Darf dieser SSH-Schlüssel benutzt werden?").into(), format!("{}\n{}", n.trim().trim_end_matches('?'), rest.trim().trim_start_matches("Key fingerprint ").trim_end_matches('.')).trim().into(), "", false) } }
    if art == "confirm" { return Frage { janein: Some(false), ..f(s.into(), String::new(), "", false) } } if k.contains("(yes/no") { return Frage { janein: Some(true), ..f(s.split("Are you sure").next().filter(|t| !t.trim().is_empty() && t.len() < s.len()).map_or_else(|| s.into(), |v| format!("{}\n\n{}", v.trim(), t("Trotzdem verbinden?"))), String::new(), "", false) } }
    for (kopf, falsch) in [("enter passphrase for", false), ("bad passphrase, try again for", true)] { if k.starts_with(kopf) { return Frage { falsch, ..f(t("Dieser SSH-Schlüssel ist mit einem Passwort geschützt.").into(), if s.contains('\'') { zitat() } else { ab(&s[kopf.len()..]).trim().trim_start_matches("key ").trim_end_matches(" (will confirm each use)").into() }, t("Passwort"), true) } } }
    if k.starts_with("enter pin for") { return f(t("Bitte die PIN des Sicherheitsschlüssels eingeben.").into(), ab(&s["enter pin for".len()..]).trim().into(), "PIN", true) }
    if let Some(i) = k.find("'s password").filter(|i| s.is_char_boundary(*i)) { return f(tf("Passwort für {}", s[..i].trim_start_matches('(').split(") ").last().unwrap_or("")), String::new(), t("Passwort"), true) }
    if k.starts_with("username for") { return f(tf("Benutzername für {}", &zitat()), String::new(), t("Benutzername"), false) } if k.starts_with("password for '") { return f(tf("Passwort für {}", &zitat()), String::new(), t("Passwort"), true) } if k.starts_with("[sudo]") { return f(t("Ein Programm möchte mit allen Rechten laufen und kann das ganze System verändern.").into(), String::new(), t("Passwort"), true) }
    let leer = if ["pin", "code", "otp", "token"].iter().any(|w| k.split(|c: char| !c.is_alphanumeric()).any(|t| t == *w)) { t("Antwort") } else { t("Passwort") }; f(ab(s), String::new(), leer, true)
}
pub fn askpass(argumente: &[String]) -> i32 {
    if !crate::kann_zeigen() { eprintln!("ssh-askpass: keine Anzeige"); return 1 } wer::abschotten(); let art = std::env::var("SSH_ASKPASS_PROMPT").unwrap_or_default(); let q = frage(&argumente.join(" "), &art); let app = wer::app(&kern::apps::alle(), std::os::unix::process::parent_id()).bekannt(); let (von, symbol) = app.unwrap_or_default(); let nur = art == "none"; let jn = q.janein.is_some();
    let bild = Bild { symbol: if symbol.is_empty() { "dialog-password".into() } else { symbol }, titel: if nur { t("Hinweis").into() } else if jn { t("Bestätigung nötig").into() } else if q.geheim { t("Passwort nötig").into() } else { t("Eingabe").into() }, von, text: q.text, zusatz: q.zusatz, leer: q.leer, mit_feld: !jn && !nur, fehler: if q.falsch { t("Das Passwort stimmt nicht.").into() } else { String::new() }, feld: if q.geheim { Feld::geheim() } else { Feld::default() }, ok: if nur { t("Schliessen") } else if jn { t("Ja") } else { t("OK") }.into(), ab: if nur { "" } else if jn { t("Nein") } else { t("Abbrechen") }.into(), hinweise: if nur { vec![(Zeichen::Schluessel, t("Das Fenster schliesst sich von selbst.").into())] } else { vec![] }, ..Default::default() };
    match (Karte { bild, zeit: None, ungleich: String::new(), antwort: Antwort::Abbruch }).zeigen() { Err(e) => { eprintln!("ssh-askpass: {e}"); 1 } Ok((a, g)) => { let mut aus = std::io::stdout().lock(); let mut sagen = |b: &[u8]| { let _ = aus.write_all(b).and_then(|_| aus.write_all(b"\n")).and_then(|_| aus.flush()); }; match (a, q.janein) { (Antwort::Ok, Some(wort)) => { if wort { sagen(b"yes") } 0 } (_, Some(true)) => { sagen(b"no"); 0 } (Antwort::Ok, None) => { if !nur { sagen(g.as_bytes()) } 0 } _ => 1 } } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn assuan() {
        let mut w = Wunsch::default(); let ok = Tun::Sagen("OK".into()); assert_eq!(w.zeile("SETDESC Zeile%0Azwei %25"), ok); assert_eq!(w.text, "Zeile\nzwei %"); assert_eq!(w.zeile("OPTION owner=4711/1000 rechner"), ok); assert_eq!(w.besitzer, Some(4711)); assert_eq!(w.zeile("option --default-ok=_Gut"), ok); assert_eq!(w.zeile("SETTIMEOUT 20"), ok); assert_eq!(w.zeit, Some(Duration::from_secs(20)));
        assert_eq!(w.zeile("GETPIN"), Tun::Passwort); assert_eq!(w.zeile("CONFIRM --one-button"), Tun::Bestaetigen(true)); assert_eq!(w.zeile("CONFIRM"), Tun::Bestaetigen(false)); assert_eq!(w.zeile("BYE"), Tun::Ende); assert!(matches!(w.zeile("QUATSCH"), Tun::Sagen(s) if s.starts_with("ERR 536871187"))); assert!(matches!(w.zeile("OPTION quatsch"), Tun::Sagen(s) if s.starts_with("ERR"))); assert!(matches!(w.zeile("GETINFO version"), Tun::Sagen(s) if s == "D 1.3.2\nOK"));
        let k = w.karte(true, false); assert_eq!(k.bild.ok, "Gut"); assert!(k.bild.mit_feld && k.bild.wieder.is_none()); w.zeile("SETREPEAT"); assert!(w.karte(true, false).bild.wieder.is_some()); w.zeile("RESET"); assert_eq!((w.text.as_str(), w.besitzer), ("", Some(4711)));
        assert_eq!(&*daten("a%b\nü"), "D a%25b%0Aü\n".as_bytes()); assert!(daten("").is_empty()); assert_eq!(daten(&"x".repeat(700)).split(|b| *b == b'\n').filter(|z| !z.is_empty()).count(), 3);
    }
    #[test] fn ssh_fragen() {
        let q = frage("Enter passphrase for key '/home/a/.ssh/id_ed25519': ", ""); assert_eq!((q.zusatz.as_str(), q.geheim, q.janein), ("/home/a/.ssh/id_ed25519", true, None)); assert_eq!(frage("Enter passphrase for /home/a/k: ", "").zusatz, "/home/a/k"); let q = frage("Bad passphrase, try again for /home/a/k (will confirm each use): ", ""); assert_eq!((q.zusatz.as_str(), q.falsch), ("/home/a/k", true));
        let q = frage("Allow use of key a@b?\nKey fingerprint SHA256:xy.", "confirm"); assert_eq!((q.zusatz.as_str(), q.janein), ("a@b\nSHA256:xy", Some(false))); assert_eq!(frage("Confirm user presence for key ED25519-SK SHA256:xy", "none").zusatz, "ED25519-SK SHA256:xy"); assert_eq!(frage("Enter PIN for ED25519-SK key /home/a/k: ", "").leer, "PIN"); assert_eq!(frage("anna@server.ch's password: ", "").text, "Passwort für anna@server.ch"); assert_eq!(frage("(anna@server.ch) anna@server.ch's password: ", "").text, "Passwort für anna@server.ch");
        let q = frage("The authenticity of host 'x' can't be established.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ", ""); assert_eq!(q.janein, Some(true)); assert!(q.text.starts_with("The authenticity") && !q.text.contains("yes/no")); assert_eq!(frage("Allow use of key x?", "confirm").janein, Some(false)); assert!(!frage("Username for 'https://github.com': ", "").geheim); assert!(frage("Something: ", "").geheim);
    }
}
