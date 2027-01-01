// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Prüft beim Start den Finger, bevor der Anmeldebildschirm erscheint. Erkannt: einmalige Marke für die automatische Anmeldung in SDDM.
//! Mehrere Konten: Jeder Versuch vergleicht nur mit den Fingern eines einzigen Kontos und öffnet nur dieses. Wer zuletzt angemeldet war, ist zuerst an der Reihe,
//! der nächste Versuch gilt dem nächsten Konto. So kann ein Finger nie das falsche Konto öffnen; wer den PC von jemand anderem übernimmt, legt den Finger ein zweites Mal auf.
//! In jedem anderen Fall (kein Sensor, defekt, nicht erkannt, Enter gedrückt, Programmfehler) entsteht keine Marke, dann kommt die normale Anmeldung mit Passwort.
//! Das Programm endet immer mit 0: Der Start des Systems darf nie daran hängen bleiben.
use gemein::*;
use programme::{sprache::t, ausgabe, beenden, befehl, kennung, still, warten, zeilen};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::process::Child;
use std::sync::mpsc::RecvTimeoutError;
use std::thread::sleep;
use std::time::{Duration, Instant};

const VERSUCHE: u32 = 3;
const FRIST: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq)]
enum Urteil { Erkannt, Falsch, Abbruch(String) }

/// Meldung von fprintd-verify: „Verify result: verify-match (done)“
fn ergebnis(z: &str) -> Option<&str> { z.strip_prefix("Verify result: ")?.strip_suffix(" (done)") }
/// Erkannt gilt nur, wenn Meldung und Endstatus zusammenpassen
fn urteil(gemeldet: Option<&str>, ende: Option<i32>) -> Urteil {
    match (gemeldet, ende) {
        (Some("verify-match"), Some(0)) => Urteil::Erkannt,
        (Some("verify-no-match"), _) => Urteil::Falsch,
        (Some(e), _) => Urteil::Abbruch(format!("Sensor meldet: {e}")),
        (None, e) => Urteil::Abbruch(format!("Sensor meldet: Abbruch {}", e.map_or("ohne Endstatus".into(), |c| c.to_string()))),
    }
}
fn hat_geraet(liste: &str) -> bool { liste.lines().any(|z| z.strip_prefix("found ").and_then(|r| r.split_once(" device")).is_some_and(|(n, _)| n.parse::<u32>().is_ok_and(|n| n > 0))) }

/// Startbild (Plymouth), sonst die Konsole
struct Anzeige { plymouth: bool, letzte: String, enter: Option<Child> }
impl Anzeige {
    fn neu() -> Self {
        let plymouth = still(&["plymouth", "--ping"], 3);
        let enter = if plymouth { befehl(&["plymouth", "watch-keystroke", "--keys=\n\r"]).spawn().ok() } else { None };
        Anzeige { plymouth, letzte: String::new(), enter }
    }
    fn sage(&mut self, t: &str) {
        if self.plymouth {
            if !self.letzte.is_empty() { still(&["plymouth", "hide-message", &format!("--text={}", self.letzte)], 3); }
            if !t.is_empty() { still(&["plymouth", "display-message", &format!("--text={t}")], 3); }
        } else if !t.is_empty() {
            use std::io::Write;
            if let Ok(mut f) = fs::OpenOptions::new().write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open("/dev/console") { let _ = writeln!(f, "{t}\r"); }
        }
        self.letzte = t.to_owned();
    }
    /// Endet das Warten auf die Taste, wurde Enter gedrückt oder das Startbild ist weg: beides heisst Passwort
    fn enter_gedrueckt(&mut self) -> bool { self.enter.as_mut().is_some_and(|k| !matches!(k.try_wait(), Ok(None))) }
}
impl Drop for Anzeige { fn drop(&mut self) { if let Some(mut k) = self.enter.take() { beenden(&mut k) } self.sage(""); } }

/// Ein Versuch. Err: nicht weiter versuchen
fn pruefen(wer: &str, a: &mut Anzeige) -> Result<bool, String> {
    // Ohne „any“ vergleicht fprintd-verify nur mit dem ersten gespeicherten Finger
    let (mut k, e) = zeilen(&["fprintd-verify", "-f", "any", wer]).map_err(|e| format!("fprintd-verify startet nicht: {e}"))?;
    let bis = Instant::now() + FRIST; let mut gemeldet = None;
    loop {
        if a.enter_gedrueckt() { beenden(&mut k); return Err("Passwort gewählt".into()) }
        if Instant::now() >= bis { beenden(&mut k); return Err("Kein Finger aufgelegt".into()) }
        match e.recv_timeout(Duration::from_millis(100)) {
            Ok(z) => if let Some(r) = ergebnis(&z) { gemeldet = Some(r.to_owned()) },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let ende = warten(&mut k, Duration::from_secs(3)).and_then(|s| s.code());
    match urteil(gemeldet.as_deref(), ende) { Urteil::Erkannt => Ok(true), Urteil::Falsch => Ok(false), Urteil::Abbruch(t) => Err(t) }
}

fn aufraeumen() { for d in [MARKE, ANMELDUNG] { let _ = fs::remove_file(Path::new(LAUF).join(d)); } }
/// Marke und SDDM-Einstellung schreiben. Die Marke kommt zuletzt: Ohne sie lehnt das PAM-Modul ab.
fn freigeben(wer: &str, uid: u32) -> std::io::Result<()> {
    schreibe(&Path::new(LAUF).join(ANMELDUNG), &format!("[Autologin]\nUser={wer}\nSession={}\nRelogin=false\n", sitzung()))?;
    let zeit = seit_start().ok_or_else(|| std::io::Error::other("keine Uhr"))?;
    schreibe(&Path::new(LAUF).join(MARKE), &marke_schreiben(uid, zeit))
}

/// Konto, dessen Finger beim Start gilt
struct Konto { name: String, uid: u32, fehl: u32 }
/// Konten mit Finger, versiegeltem Passwort (oder dem Vermerk, dass es ohne geht) und ohne Sperre, das zuletzt angemeldete zuerst. Err: warum es keines gibt
fn bereite() -> Result<Vec<Konto>, String> {
    let mut alle: Vec<(String, u32)> = konten().into_iter().filter_map(|n| kennung(&n).map(|u| (n, u))).collect(); let mut grund = "Kein Benutzer eingerichtet".to_owned(); nach_zuletzt(&mut alle);
    let mut v = vec![];
    for (name, uid) in alle {
        if !hat_finger(&name) { grund = "Kein Finger eingelernt".into(); continue }
        if !siegel(uid).is_file() && !tresor::nur_finger(uid) { grund = "Noch kein versiegeltes Passwort: einmal mit Passwort anmelden".into(); continue }
        let fehl = fehlversuche(&zaehler(uid)); if fehl >= SPERRE { grund = format!("Nach {fehl} Fehlversuchen gesperrt, bis zur Anmeldung mit Passwort"); continue }
        v.push(Konto { name, uid, fehl });
    }
    if v.is_empty() { Err(grund) } else { Ok(v) }
}
/// Welches der `offen` Konten beim n-ten Versuch (ab 0) an der Reihe ist: reihum, gesperrte ausgelassen
fn reihum(offen: &[bool], n: usize) -> Option<usize> { (0..offen.len()).map(|k| (n + k) % offen.len()).find(|i| offen[*i]) }

fn anmelden() -> String {
    aufraeumen();
    let mut v = match bereite() { Ok(v) => v, Err(t) => return t };
    // Ohne unsere PAM-Datei liesse SDDM die automatische Anmeldung ungeprüft zu
    if !Path::new(PAM_MODUL).is_file() || !fs::read_to_string(PAM_AUTO).is_ok_and(|t| pam_verlangt_finger(&t)) { return format!("{PAM_AUTO} oder das PAM-Modul ist nicht in Ordnung, nur Passwort") }

    // USB braucht beim Start einen Moment
    let mut liste = String::new();
    for _ in 0..10 { liste = ausgabe(&["fprintd-list", &v[0].name], 8); if hat_geraet(&liste) || !liste.contains("o devices available") { break } sleep(Duration::from_millis(300)); }
    if !hat_geraet(&liste) { return format!("Kein Sensor gefunden: {}", liste.replace('\n', " ")) }

    let mut a = Anzeige::neu();
    for n in 1..=VERSUCHE {
        let Some(k) = reihum(&v.iter().map(|k| k.fehl < SPERRE).collect::<Vec<_>>(), n as usize - 1).and_then(|i| v.get_mut(i)) else { return "Gesperrt bis zur Anmeldung mit Passwort".into() };
        // Nur ASCII und genau dieser Text: Das Startbild erkennt die Meldung und zeigt dazu Symbol und Text mit Umlauten
        // Ohne Startbild steht die Meldung selbst auf dem Bildschirm, dann in der Sprache des Systems
        let text = if a.plymouth { "Fingerabdruck am Sensor, Versuch {n} von {v} (Enter = Passwort)" } else { t("Fingerabdruck am Sensor, Versuch {n} von {v} (Enter = Passwort)") }; a.sage(&text.replace("{n}", &n.to_string()).replace("{v}", &VERSUCHE.to_string()));
        match pruefen(&k.name, &mut a) {
            Ok(true) => {
                let _ = fs::remove_file(zaehler(k.uid)); // gezählt werden nur Fehlversuche hintereinander
                return match freigeben(&k.name, k.uid) { Ok(()) => { zuletzt_merken(k.uid); format!("Finger erkannt, Versuch {n}") } Err(e) => { aufraeumen(); format!("Marke nicht geschrieben: {e}") } }
            }
            Ok(false) => {
                k.fehl += 1;
                if let Err(e) = schreibe(&zaehler(k.uid), &format!("{}\n", k.fehl)) { return format!("Fehlversuch lässt sich nicht zählen, nur Passwort: {e}") }
            }
            Err(t) => return t,
        }
    }
    if v.iter().all(|k| k.fehl >= SPERRE) { "Gesperrt bis zur Anmeldung mit Passwort".into() } else { "Finger nicht erkannt".into() }
}

fn main() {
    unsafe { libc::umask(0o077); }
    let _ = fs::DirBuilder::new().mode(0o700).create(LAUF); // legt sonst systemd an
    let t = std::panic::catch_unwind(anmelden).unwrap_or_else(|_| { aufraeumen(); "Programmfehler, nur Passwort".into() });
    println!("{t}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn meldungen() {
        assert_eq!(ergebnis("Verify result: verify-match (done)"), Some("verify-match")); assert_eq!(ergebnis("Verify result: verify-retry-scan (not done)"), None);
        assert_eq!(ergebnis("Verify result: verify-swipe-too-short (not done)"), None); assert_eq!(ergebnis("verify-match (done)"), None); assert_eq!(ergebnis(""), None);
    }
    #[test] fn urteile() {
        assert_eq!(urteil(Some("verify-match"), Some(0)), Urteil::Erkannt); assert_eq!(urteil(Some("verify-no-match"), Some(1)), Urteil::Falsch); assert_eq!(urteil(Some("verify-no-match"), Some(0)), Urteil::Falsch);
        for (m, e) in [(Some("verify-match"), Some(1)), (Some("verify-match"), None), (None, Some(0)), (None, None), (Some("verify-disconnected"), Some(0)), (Some("verify-unknown-error"), Some(1)), (Some("verify-match "), Some(0))] { assert!(matches!(urteil(m, e), Urteil::Abbruch(_)), "{m:?} {e:?}") }
    }
    #[test] fn jeder_versuch_ein_konto() {
        let f = |o: &[bool]| (0..3).map(|n| reihum(o, n)).collect::<Vec<_>>();
        assert_eq!(f(&[true]), [Some(0); 3]); assert_eq!(f(&[true, true]), [Some(0), Some(1), Some(0)]); assert_eq!(f(&[true, true, true, true]), [Some(0), Some(1), Some(2)]);
        assert_eq!(f(&[false, true]), [Some(1); 3]); assert_eq!(f(&[false, false]), [None; 3]); assert_eq!(f(&[]), [None; 3]);
    }
    #[test] fn geraete() {
        assert!(hat_geraet("found 1 devices\nDevice at /net/reactivated/Fprint/Device/0") && hat_geraet("found 12 devices"));
        for t in ["", "found 0 devices", "No devices available", "found x devices", "not found 1 devices", "Impossible to verify: found"] { assert!(!hat_geraet(t), "{t}") }
    }
}
