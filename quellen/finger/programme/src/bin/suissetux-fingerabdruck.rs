// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-fingerabdruck: Anmeldung mit Fingerabdruck verwalten (Terminal und Einstellungen)
use gemein::*;
use programme::{*, sprache::{HILFE, t}};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{ExitCode, Stdio};
use std::sync::Mutex;
use std::time::Duration;

/// Feste automatische Anmeldung aus dem Installer; sie verträgt sich nicht mit der Fingerprüfung
const FESTE_ANMELDUNG: &str = "/etc/sddm.conf.d/10-anmeldung.conf";

const PAM_UNSER: &str = "/usr/share/suissetux/finger/pam/sddm-autologin";
const VORGABE: &str = "right-index-finger";

type Erg = Result<(), (u8, String)>;
fn fehler(c: u8, text: &'static str) -> Erg { Err((c, t(text).to_owned())) }
/// Meldung mit dem Grund, den das System nennt
fn grund(c: u8, text: &str, e: &std::io::Error) -> (u8, String) { (c, text.replace("{e}", &e.to_string())) }

/// Erster Sensor, den fprintd kennt
fn geraet() -> Option<String> {
    ausgabe(&["busctl", "--json=short", "call", "net.reactivated.Fprint", "/net/reactivated/Fprint/Manager", "net.reactivated.Fprint.Manager", "GetDevices"], 10)
        .split('"').find(|t| t.strip_prefix("/net/reactivated/Fprint/Device/").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))).map(str::to_owned)
}
fn sensor() -> bool { geraet().is_some() }
/// Wie oft der Finger aufliegen muss. Erst bekannt, wenn das Einlernen läuft
fn stufen(geraet: &str) -> Option<u32> { ausgabe(&["busctl", "get-property", "net.reactivated.Fprint", geraet, "net.reactivated.Fprint.Device", "num-enroll-stages"], 6).trim().strip_prefix("i ")?.parse().ok().filter(|n| *n > 0) }

/// Das laufende Einlernen. Abbruch und Ende teilen sich die Sperre, darum trifft das Signal nie ein fremdes Programm
#[derive(Default)] struct Lauf { pid: Option<libc::pid_t>, abbruch: bool }
static LAUF_JETZT: Mutex<Lauf> = Mutex::new(Lauf { pid: None, abbruch: false });
fn lauf() -> std::sync::MutexGuard<'static, Lauf> { LAUF_JETZT.lock().unwrap_or_else(|e| e.into_inner()) }
/// Die Einstellungen laufen ohne Rechte und können dieses Programm nicht beenden. Schliessen sie die Eingabe, hört es selbst auf.
fn auf_eingabe_achten() {
    std::thread::spawn(|| { let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink()); let mut l = lauf(); l.abbruch = true; if let Some(p) = l.pid { unsafe { libc::kill(p, libc::SIGTERM); } } });
}
/// Alles, was zum Finger dieses Kontos gehört. fprintd löscht auch im Speicher des Sensors, falls er einen hat; ohne Sensor gehen wenigstens unsere Dateien weg.
fn loeschen(wer: &str) {
    if !name_gut(wer) { return }
    still(&["fprintd-delete", wer], 20);
    let _ = fs::remove_dir_all(Path::new(FINGER).join(wer));
    if let Some(u) = kennung(wer) { for d in [siegel(u), ohne(u), zaehler(u)] { let _ = fs::remove_file(d); } }
}
/// Nur ein Aufruf aufs Mal ändert die Einstellung
fn einzeln() -> Option<fs::File> { let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open("/run/suissetux-fingerabdruck.sperre").ok()?; f.lock().ok()?; Some(f) }
/// Schreibt die Liste der Konten. Ist sie leer, wird alles ausgeschaltet.
fn speichern(k: &[String]) -> std::io::Result<()> {
    if k.is_empty() {
        for d in [MARKE, ANMELDUNG] { let _ = fs::remove_file(Path::new(LAUF).join(d)); }
        let _ = fs::remove_dir_all(ABLAGE); return match fs::remove_file(KONF) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
    }
    fs::create_dir_all("/etc/suissetux")?; schreibe(Path::new(KONF), &k.iter().map(|n| format!("BENUTZER={n}\n")).collect::<String>())?; fs::set_permissions(KONF, fs::Permissions::from_mode(0o644))
}
/// Finger, versiegeltes Passwort und Einstellung eines Kontos entfernen. Andere Konten bleiben, wie sie sind.
fn ausschalten(wer: &str) -> std::io::Result<()> { loeschen(wer); let _s = einzeln(); let mut k = konten(); k.retain(|n| n != wer); speichern(&k) }
/// Welche PAM-Datei gilt für die automatische Anmeldung? `fest`: die von Debian, sie lässt den Namen aus der Einstellung ohne Prüfung zu. Sonst unsere, sie verlangt den Finger.
/// In einem Schritt ersetzt, damit es nie einen Augenblick ohne gültige Datei gibt.
fn pam_setzen(fest: bool) -> std::io::Result<()> {
    let t = fs::read_to_string(if fest { format!("{PAM_AUTO}.distrib") } else { PAM_UNSER.to_owned() })?; if fs::read_to_string(PAM_AUTO).is_ok_and(|a| a == t) { return Ok(()) }
    let neu = format!("{PAM_AUTO}.neu"); schreibe(Path::new(&neu), &t)?; fs::set_permissions(&neu, fs::Permissions::from_mode(0o644))?; fs::rename(&neu, PAM_AUTO)
}
fn ja(b: bool) -> &'static str { if b { "ja" } else { "nein" } }

fn stand() -> Erg {
    println!("sensor={}", ja(sensor()));
    println!("cs9711={}\ncs9711-treiber={}", ja(cs9711()), ja(Path::new("/usr/lib/suissetux-cs9711/libfprint-2.so.2").is_file()));
    println!("feste-anmeldung={}", ja(!fs::read_to_string(PAM_AUTO).is_ok_and(|t| pam_verlangt_finger(&t))));
    println!("laufwerk-verschluesselt={}", ja(verschluesselt()));
    let k = konten(); println!("benutzer={}", k.join(" "));
    for w in &k { let u = kennung(w); println!("konto={w} finger={} versiegelt={} nur-finger={} fehlversuche={}", finger_von(w).join(","), ja(u.is_some_and(|u| siegel(u).is_file())), ja(u.is_some_and(tresor::nur_finger)), u.map_or(0, |u| fehlversuche(&zaehler(u)))); }
    Ok(())
}
fn einrichten(wer: &str, finger: &str, bis_eingabe_endet: bool) -> Erg {
    if !FINGERNAMEN.contains(&finger) { return fehler(2, "Diesen Finger gibt es nicht.") }
    if kennung(wer).is_none() { return fehler(2, "Diesen Benutzer gibt es nicht.") }
    let Some(geraet) = geraet() else { return fehler(4, if cs9711() && !Path::new("/usr/lib/suissetux-cs9711/libfprint-2.so.2").is_file() { "Für diesen Sensor fehlt der Treiber: sudo apt install suissetux-cs9711" } else { "Kein Fingerabdrucksensor gefunden." }) };
    if bis_eingabe_endet { auf_eingabe_achten() }
    let vorher = finger_von(wer);
    if vorher.contains(&finger) { return fehler(8, "Dieser Finger ist schon gespeichert.") }
    // Beim ersten Finger mit leerem Tisch beginnen: Reste eines früheren Kontos mit gleichem Namen oder gleicher Kennung dürfen nie mitgelten
    if vorher.is_empty() { loeschen(wer) }
    // Klappt es nicht, bleibt alles, wie es war. War es der erste Finger, darf die Anmeldung nicht auf ihn warten.
    let zurueck = || { if vorher.is_empty() { let _ = ausschalten(wer); } };
    println!("{}", t("Finger immer wieder auflegen, jedes Mal ein wenig anders ({finger}).").replace("{finger}", finger));
    let mut k = { let mut l = lauf(); if l.abbruch { zurueck(); return abgebrochen(&vorher) }
        let k = befehl(&["fprintd-enroll", "-f", finger, wer]).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().map_err(|e| grund(5, t("fprintd-enroll startet nicht: {e}"), &e))?; l.pid = libc::pid_t::try_from(k.id()).ok(); k };
    let (mut fertig, mut doppelt) = (false, false);
    if let Some(a) = k.stdout.take() { for z in BufReader::new(a).lines().map_while(Result::ok) {
        // Ist der Empfänger weg, trotzdem fertig werden
        let mut aus = std::io::stdout(); let _ = writeln!(aus, "{z}"); if z.starts_with("Enrolling ") && let Some(n) = stufen(&geraet) { let _ = writeln!(aus, "Berührungen: {n}"); } let _ = aus.flush(); fertig |= z.contains("enroll-completed"); doppelt |= z.contains("enroll-duplicate");
    } }
    let abbruch = { let mut l = lauf(); l.pid = None; l.abbruch }; warten(&mut k, Duration::from_secs(5));
    if doppelt { zurueck(); return fehler(8, "Dieser Finger ist schon gespeichert.") }
    if abbruch && !fertig { zurueck(); return abgebrochen(&vorher) }
    if !fertig || !finger_von(wer).contains(&finger) { zurueck(); return fehler(5, "Der Finger wurde nicht eingelernt.") }
    // Zuerst die strenge PAM-Datei, dann die Einstellung: Die automatische Anmeldung verlangt den Finger, sobald es einen gibt
    let schreiben = || -> std::io::Result<()> {
        pam_setzen(false)?; let _s = einzeln(); let mut k = konten(); if !k.iter().any(|n| n == wer) { k.push(wer.to_owned()); } speichern(&k)?;
        match fs::remove_file(FESTE_ANMELDUNG) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
    };
    schreiben().map_err(|e| grund(6, t("Die Einstellung liess sich nicht speichern: {e}"), &e))?;
    println!("{}", if kennung(wer).is_some_and(|u| siegel(u).is_file() || tresor::nur_finger(u)) { t("Fertig. Dieser Finger gilt ab sofort.") } else { t("Fertig. Melden Sie sich einmal mit dem Passwort an, danach genügt beim Start der Finger.") }); Ok(())
}
fn abgebrochen(vorher: &[&str]) -> Erg { fehler(7, if vorher.is_empty() { "Abgebrochen. Es bleibt beim Passwort." } else { "Abgebrochen. Die gespeicherten Finger bleiben." }) }
fn finger_loeschen(wer: &str, finger: &str) -> Erg {
    if !FINGERNAMEN.contains(&finger) { return fehler(2, "Diesen Finger gibt es nicht.") }
    if !name_gut(wer) { return fehler(2, "Diesen Benutzer gibt es nicht.") }
    if !finger_von(wer).contains(&finger) { return fehler(9, "Dieser Finger ist nicht gespeichert.") }
    if finger_von(wer).len() > 1 {
        still(&["fprintd-delete", wer, "-f", finger], 20);
        // Ohne Sensor erreicht fprintd nichts: die Datei selbst löschen, sonst gälte der Finger weiter
        for (n, d) in fingerdateien(&Path::new(FINGER).join(wer)) { if FINGERNAMEN[n] == finger { let _ = fs::remove_file(d); } }
        if finger_von(wer).contains(&finger) { return fehler(6, "Der Finger liess sich nicht löschen.") }
        println!("{}", t("Gelöscht. Die übrigen Finger gelten weiter.")); return Ok(())
    }
    entfernen(Some(wer))
}
fn entfernen(wer: Option<&str>) -> Erg {
    if wer.is_some_and(|w| !name_gut(w)) { return fehler(2, "Diesen Benutzer gibt es nicht.") }
    let weg = |r: std::io::Result<()>| r.map_err(|e| grund(6, t("Die Einstellung liess sich nicht ändern: {e}"), &e));
    // ohne Angabe auch Reste, falls die Einstellung schon weg oder beschädigt ist
    match wer { Some(w) => weg(ausschalten(w))?, None => { for w in konten() { loeschen(&w) } let _s = einzeln(); weg(speichern(&[]))? } }
    if wer.is_some_and(hat_finger) { return fehler(6, "Die Finger liessen sich nicht löschen.") }
    println!("{}", t("Entfernt. Die Anmeldung verlangt wieder das Passwort.")); Ok(())
}
fn feste_anmeldung(an: bool) -> Erg {
    if an && !konten().is_empty() { return fehler(10, "Solange ein Finger eingerichtet ist, meldet der Finger an.") }
    pam_setzen(an).map_err(|e| grund(6, t("Die Einstellung liess sich nicht ändern: {e}"), &e))
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let tun: Box<dyn FnOnce() -> Erg> = match a[..] {
        ["stand"] => Box::new(stand), ["entfernen"] => Box::new(|| entfernen(None)), ["entfernen", wer] => { let wer = wer.to_owned(); Box::new(move || entfernen(Some(&wer))) }
        ["loeschen", wer, finger] => { let (wer, finger) = (wer.to_owned(), finger.to_owned()); Box::new(move || finger_loeschen(&wer, &finger)) }
        ["feste-anmeldung", w @ ("an" | "aus")] => { let an = w == "an"; Box::new(move || feste_anmeldung(an)) }
        ["einrichten", wer, ref rest @ ..] if matches!(rest, [] | [_] | [_, "--bis-eingabe-endet"]) => {
            let (wer, ende) = (wer.to_owned(), rest.contains(&"--bis-eingabe-endet")); let finger = rest.first().copied().filter(|f| *f != "--bis-eingabe-endet").unwrap_or(VORGABE).to_owned(); Box::new(move || einrichten(&wer, &finger, ende))
        }
        ["-h" | "--help" | "hilfe"] => { println!("{}", t(HILFE)); return ExitCode::SUCCESS }
        _ => { eprintln!("{}", t(HILFE)); return ExitCode::from(2) }
    };
    if unsafe { libc::geteuid() } != 0 { eprintln!("{}", t("Bitte als root ausführen.")); return ExitCode::from(2) }
    match tun() { Ok(()) => ExitCode::SUCCESS, Err((c, t)) => { eprintln!("{t}"); ExitCode::from(c) } }
}
