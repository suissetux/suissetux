// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// entsperren <name>: entsperrt die Platte beim Start mit einem FIDO2-Sicherheitsschlüssel.
// Läuft im initramfs vor der normalen Passwortabfrage. Bei jedem Problem endet das Programm einfach mit 0, dann fragt systemd nach dem Passwort.
//
// Ein YubiKey Bio sperrt seinen Fingerabdruck nach drei Fehlversuchen selbst, auch über Neustarts und Stromausfall hinweg, bis man ihm seine PIN gibt.
// Darum fragt dieses Programm den Zähler des Schlüssels ab, fordert nie einen Finger an, den er gar nicht mehr annimmt, und bietet nach der Sperre ein Feld
// für „PIN oder Passwort“ an. Die richtige PIN öffnet das Laufwerk und gibt den Fingerabdruck wieder frei; das Passwort geht im selben Feld ebenso.
// Schlüssel, die immer eine PIN verlangen, bekommen dasselbe Feld gleich zu Beginn: Wer die PIN nicht weiss, tippt einfach sein Passwort.
// SPDX-License-Identifier: GPL-3.0-or-later
use schluessel::*;
use std::{fs, io::{Read, Seek, Write}, os::{fd::{AsRawFd, FromRawFd}, unix::fs::{FileExt, PermissionsExt}}, path::Path, process::{Child, Command, Stdio}, thread::sleep, time::{Duration, Instant}};

/// Für die Oberfläche: Zustand des Schlüssels nach dem Start (bleibt über den Wechsel ins System bestehen, enthält nichts Geheimes)
const NOTIZ: &str = "/run/suissetux/schluessel";
/// Reagiert ein Schlüssel nicht, kommt danach von selbst die Passwortabfrage. Bei der PIN läuft keine Zeit: dort tippt jemand
const GEDULD: Duration = Duration::from_secs(90);

fn stumm(p: &str, a: &[&str]) -> bool { Command::new(p).args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn ausgabe(p: &str, a: &[&str]) -> Option<String> {
    let r = Command::new(p).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    // Ohne Kopie: Die Ausgabe kann ein Passwort sein, und nur was zurückgegeben wird, überschreibt der Aufrufer
    r.status.success().then(|| String::from_utf8(r.stdout).unwrap_or_else(|e| String::from_utf8_lossy(&zeroize::Zeroizing::new(e.into_bytes())).into_owned()))
}

struct Anzeige { plymouth: bool, letzte: String }
impl Anzeige {
    // Nur ASCII: Das Startbild erkennt diese Meldungen und zeigt dazu Symbol und Text mit Umlauten
    fn sage(&mut self, text: &str) {
        if self.plymouth && !self.letzte.is_empty() { stumm("plymouth", &["hide-message", &format!("--text={}", self.letzte)]); }
        self.letzte = text.into();
        if text.is_empty() { return; }
        if self.plymouth { stumm("plymouth", &["display-message", &format!("--text={text}")]); }
        else if let Ok(mut k) = fs::OpenOptions::new().write(true).open("/dev/console") { let _ = writeln!(k, "{text}"); }
    }
}
/// Nebenprogramm, das auf jedem Weg beendet und abgeräumt wird
struct Kind(Child);
impl Kind {
    fn fertig(&mut self) -> bool { !matches!(self.0.try_wait(), Ok(None)) }
    fn beenden(&mut self) {
        if self.fertig() { return; }
        unsafe { libc::kill(self.0.id() as i32, libc::SIGTERM); }
        let bis = Instant::now() + Duration::from_secs(2);
        while Instant::now() < bis { if self.fertig() { return; } sleep(Duration::from_millis(50)); }
        let _ = self.0.kill(); let _ = self.0.wait();
    }
}
impl Drop for Kind { fn drop(&mut self) { self.beenden() } }

/// Was am USB hängt, und ob der Kernel noch mit einem Gerät beschäftigt ist (angemeldet, aber noch ohne Einstellung)
fn usb() -> (Vec<String>, bool) {
    let mut g: Vec<String> = ["/sys/bus/usb/devices", "/sys/class/hidraw"].iter().filter_map(|o| fs::read_dir(o).ok()).flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    g.sort();
    let offen = g.iter().filter(|n| n.contains('-') && !n.contains(':')).any(|n| fs::read_to_string(format!("/sys/bus/usb/devices/{n}/bConfigurationValue")).is_ok_and(|w| w.trim().is_empty()));
    (g, offen)
}
/// Wartet auf den Schlüssel, aber nur solange der Kernel wirklich noch USB-Geräte findet. Ohne Schlüssel erscheint die Passwortabfrage darum ohne Leerlauf.
fn schluessel_da() -> bool {
    let (start, mut ruhig, mut vorher, mut gefragt) = (Instant::now(), Instant::now(), usb().0, None::<Instant>);
    loop {
        if gefragt.is_none_or(|g| g.elapsed() >= Duration::from_millis(200)) {
            if ausgabe("fido2-token", &["-L"]).is_some_and(|t| !t.trim().is_empty()) { return true; }
            gefragt = Some(Instant::now());
        }
        let (jetzt, offen) = usb();
        if jetzt != vorher || offen { vorher = jetzt; ruhig = Instant::now(); gefragt = None; }
        let seit_start = fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split('.').next()?.parse::<u64>().ok()).unwrap_or(99);
        if warten_vorbei(start.elapsed(), ruhig.elapsed(), seit_start) { return false; }
        sleep(Duration::from_millis(50));
    }
}

fn notiz(finger: &str) { let _ = fs::create_dir_all("/run/suissetux"); let _ = fs::write(NOTIZ, if finger.is_empty() { "eingerichtet=1\n".into() } else { format!("eingerichtet=1\nfinger={finger}\n") }); }

/// Datei nur im Arbeitsspeicher, auch für andere Programme lesbar über /proc
fn speicherdatei(name: &std::ffi::CStr) -> Option<fs::File> { let roh = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) }; if roh < 0 { return None } let f = unsafe { fs::File::from_raw_fd(roh) }; let _ = f.set_permissions(fs::Permissions::from_mode(0o600)); Some(f) }

struct Laufwerk { name: String, geraet: String, optionen: String }
impl Laufwerk {
    fn offen(&self) -> bool { Path::new(&format!("/dev/mapper/{}", self.name)).exists() }
    /// Öffnet mit einem Passwort. Falsch heisst nur „nein“: Es wird weder gefragt noch wiederholt.
    fn oeffnen(&self, passwort: &str, fach: &str) -> bool {
        let Some(mut f) = speicherdatei(c"zugang") else { return false }; if f.write_all(passwort.as_bytes()).is_err() { return false }
        let mut o = self.optionen.clone(); if !o.is_empty() { o.push(',') } o.push_str("tries=1,headless=yes,password-cache=no"); if !fach.is_empty() { o.push_str(&format!(",key-slot={fach}")) }
        stumm("systemd-cryptsetup", &["attach", &self.name, &self.geraet, &format!("/proc/{}/fd/{}", std::process::id(), f.as_raw_fd()), &o]);
        self.offen()
    }
}

/// Der Finger geht nicht (mehr) oder der Schlüssel verlangt immer eine PIN: ein Feld, das die PIN des Schlüssels und das Passwort der Festplatte annimmt.
/// Zuerst wird die Eingabe als Passwort versucht. Nur wenn sie das nicht ist, bekommt sie der Schlüssel als PIN, denn der zählt Fehlversuche mit.
/// Ausnahme: Verlangt der Schlüssel immer eine PIN, gehen kurze Zahlen zuerst an ihn. Sonst kostete jeder Start die Rechenzeit eines falschen Passworts.
/// Das aber nur, solange der Zähler des Schlüssels voll ist: Wer eine kurze Zahl als Passwort hat, verbraucht so höchstens einen Versuch.
///
/// `bio`: Ein Schlüssel mit Finger ist gesperrt. Gefragt werden nur Schlüssel, die zu diesem Laufwerk gehören: Ein fremder daneben zählte die Eingabe sonst als seine falsche PIN.
fn pin_oder_passwort(l: &Laufwerk, kopf: &Kopf, anzeige: &mut Anzeige, bio: bool) -> String {
    let eigene = || { let alle = fido::geraete(); let n = alle.len(); (n, alle.into_iter().filter_map(|g| { let m: Vec<&Marke> = kopf.marken.iter().filter(|m| (m.finger || m.pin) && g.kennt(m) != Some(false)).collect(); (!m.is_empty()).then_some((g, m)) }).collect::<Vec<_>>()) };
    let grund = if bio { "Fingerabdruck am Schluessel gesperrt, bitte Passwort verwenden" } else { "PIN mehrmals falsch, bitte Passwort verwenden" }; let mut falsch = 0;
    loop {
        let (stand, stecken, unsere) = { let (n, e) = eigene(); (e.iter().map(|(g, _)| g.stand()).find(|s| if bio { s.finger } else { s.pin }), n, e.len()) };
        if unsere == 0 && !kopf.marken.is_empty() {
            if stecken > 0 { anzeige.sage("Sicherheitsschluessel fremd, bitte Passwort verwenden"); return "Dieser Sicherheitsschlüssel ist hier nicht eingerichtet".into() }
            anzeige.sage("bitte Passwort verwenden (gewaehlt)"); return "Sicherheitsschlüssel abgezogen".into()
        }
        if !stand.is_some_and(|s| pin_erlaubt(s.pin_uebrig)) || kopf.marken.is_empty() { anzeige.sage(grund); return format!("PIN nicht angeboten ({stand:?})") }
        anzeige.sage("");
        let frage = match (falsch, bio) { (0, true) => "Fingerabdruck am Schluessel gesperrt. PIN oder Passwort eingeben:", (0, false) => "PIN oder Passwort eingeben:", _ => "Nicht erkannt. PIN oder Passwort eingeben:" };
        let Some(e) = ausgabe("systemd-ask-password", &["--timeout=0", "--id=suissetux:schluessel", "--icon=drive-harddisk", frage]) else { anzeige.sage(grund); return "Eingabe nicht möglich".into() };
        let e = zeroize::Zeroizing::new(e); let e = e.trim_end_matches('\n');
        if e.is_empty() { anzeige.sage("bitte Passwort verwenden (gewaehlt)"); return "Passwort gewählt".into() }
        let zuerst_pin = !bio && kurze_zahl(e) && stand.is_some_and(|s| s.pin_uebrig == Some(PIN_VOLL));
        if !zuerst_pin && l.oeffnen(e, "") { anzeige.sage(""); return "Mit Passwort entsperrt".into() }
        if pin_moeglich(e) {
            for (g, marken) in eigene().1 { for m in marken {
                match g.pin_pruefen(m, e) { Err(fido::Fehler::Fremd) => continue, Err(f @ (fido::Fehler::PinFalsch | fido::Fehler::PinGesperrt)) => { println!("PIN: {f:?}"); break } Ok(()) => {} Err(f) => println!("PIN-Prüfung ohne Berührung nicht möglich: {f:?}") }
                anzeige.sage(if bio { "Sicherheitsschluessel antippen (PIN richtig)" } else { "Sicherheitsschluessel ohne Finger antippen (PIN richtig)" });
                match g.geheimnis(m, e) {
                    Ok(s) => { let s = zeroize::Zeroizing::new(s); if l.oeffnen(&zeroize::Zeroizing::new(als_passwort(&s)), &m.fach) { anzeige.sage(""); return if bio { "Mit PIN des Sicherheitsschlüssels entsperrt, Fingerabdruck wieder frei" } else { "Mit PIN des Sicherheitsschlüssels entsperrt" }.into() } println!("Das Geheimnis mit PIN passt nicht zum Laufwerk") }
                    Err(f) => println!("Entsperren mit PIN gescheitert: {f:?}"),
                }
                // Die PIN war richtig, der Finger geht also wieder. Nur das Öffnen klappte nicht (z. B. nicht berührt)
                anzeige.sage("Fingerabdruck wieder frei, bitte Passwort verwenden (gewaehlt)"); return "PIN richtig, aber nicht entsperrt".into();
            } }
        }
        if zuerst_pin && l.oeffnen(e, "") { anzeige.sage(""); return "Mit Passwort entsperrt".into() }
        falsch += 1; if falsch >= 3 { anzeige.sage("PIN mehrmals falsch, bitte Passwort verwenden"); return "PIN mehrmals falsch".into() }
    }
}

fn ablauf() -> Option<String> {
    let name = std::env::args().nth(1).filter(|n| name_gueltig(n))?;
    let offen = format!("/dev/mapper/{name}");
    if Path::new(&offen).exists() { return None; }
    let ziel = ziel_aus_kernelzeile(&fs::read_to_string("/proc/cmdline").ok()?, &name)?;
    let geraet = format!("/dev/disk/by-uuid/{}", ziel.uuid);
    let kopf = kopf_lesen(&ausgabe("cryptsetup", &["luksDump", "--dump-json-metadata", &geraet])?)?;
    if kopf.fido2 == 0 { return None; }
    notiz("");

    let da = schluessel_da();
    if !da { return Some("Kein Sicherheitsschlüssel eingesteckt".into()); }

    let mut anzeige = Anzeige { plymouth: stumm("plymouth", &["--ping"]), letzte: String::new() };
    // Sind Schlüssel verschiedener Art eingerichtet, zuerst den eingesteckten fragen, zu welcher Einrichtung er gehört. Gehört keiner dazu, steckt der richtige vielleicht daneben und ist nur langsamer
    let kopf = if gemischt(&kopf.marken) {
        let kennt = |k: &Kopf| fido::geraete().iter().map(|g| k.marken.iter().map(|m| g.kennt(m)).collect()).collect::<Vec<Vec<_>>>(); let mut k = kennt(&kopf);
        if k.iter().flatten().all(|x| *x == Some(false)) { sleep(Duration::from_millis(800)); k = kennt(&kopf) }
        let Some(k) = passend(kopf, &k) else { anzeige.sage("Sicherheitsschluessel fremd, bitte Passwort verwenden"); return Some("Dieser Sicherheitsschlüssel ist hier nicht eingerichtet".into()) }; k
    } else { kopf };
    // Verlangt der Schlüssel immer eine PIN: gleich das gemeinsame Feld. Gibt er keine Auskunft, fragt wie bisher systemd
    if kopf.pin && !kopf.marken.is_empty() && fido::geraete().iter().any(|g| g.stand().pin) {
        let l = Laufwerk { name, geraet, optionen: ziel.optionen }; return Some(pin_oder_passwort(&l, &kopf, &mut anzeige, false));
    }
    // Enter: sofort zum Passwort. Nicht bei der PIN-Abfrage, dort gehört Enter zur Eingabe.
    let mut wache = if anzeige.plymouth && !kopf.pin {
        Command::new("plymouth").args(["watch-keystroke", "--keys=\n\r"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok().map(Kind)
    } else { None };

    let l = Laufwerk { name: name.clone(), geraet: geraet.clone(), optionen: ziel.optionen.clone() };
    let mut optionen = ziel.optionen.clone();
    if !optionen.is_empty() { optionen.push(','); }
    optionen.push_str("fido2-device=auto,tries=1,token-timeout=1s,password-cache=no");

    // Wie viele Finger nimmt der Schlüssel noch an? Ohne Auskunft (älterer Schlüssel) wie bisher drei Versuche
    let zaehler = || if kopf.finger { fido::geraete().iter().map(|g| g.stand()).find(|s| s.finger).and_then(|s| s.finger_uebrig) } else { None };
    let uebrig = zaehler(); if kopf.finger { println!("Fingerversuche laut Schlüssel: {uebrig:?}"); }
    let mut gesperrt = false;
    if let Some(erster) = erster_versuch(uebrig) { for n in erster..=VERSUCHE {
        if kopf.finger {
            // Liegt der Finger noch vom letzten Versuch auf, zählte der Schlüssel das sofort als nächsten Fehlversuch
            if n > erster { anzeige.sage(&format!("Fingerabdruck am YubiKey: abheben, Versuch {n} von {VERSUCHE} (Enter = Passwort)")); sleep(Duration::from_millis(1200)); }
            let schon = if n == erster && n > 1 { ", schon gezaehlt" } else { "" };
            anzeige.sage(&format!("Fingerabdruck am YubiKey, Versuch {n} von {VERSUCHE}{schon} (Enter = Passwort)"));
        } else if kopf.pin { anzeige.sage("") }
        else { anzeige.sage("Sicherheitsschluessel antippen (Enter = Passwort)") }

        let Some(mut protokoll) = speicherdatei(c"ablauf") else { anzeige.sage(""); return Some("Kein Speicher für das Protokoll".into()) };
        let mut lauf = Kind(Command::new("systemd-cryptsetup").args(["attach", &name, &geraet, "none", &optionen])
            .env("SYSTEMD_LOG_TARGET", "console").env("SYSTEMD_CRYPTSETUP_USE_TOKEN_MODULE", "0")
            .stdin(Stdio::null()).stdout(protokoll.try_clone().ok()?).stderr(protokoll.try_clone().ok()?).spawn().ok()?);
        let beginn = Instant::now();
        while !lauf.fertig() {
            if !kopf.pin && beginn.elapsed() > GEDULD { lauf.beenden(); anzeige.sage(""); return Some("Der Sicherheitsschlüssel reagiert nicht".into()); }
            if wache.as_mut().is_some_and(|w| w.fertig()) {
                lauf.beenden(); anzeige.sage("");
                return Some("Passwort gewählt".into());
            }
            // Mit eigener Stelle lesen: Den Schreibzeiger teilt sich die Datei mit systemd-cryptsetup
            let mut b = [0u8; 4096]; let mut n = 0; while let Ok(k @ 1..) = protokoll.read_at(&mut b[n..], n as u64) { n += k }
            if alle_fremd(&String::from_utf8_lossy(&b[..n])) {
                lauf.beenden(); anzeige.sage("Sicherheitsschluessel fremd, bitte Passwort verwenden");
                return Some("Dieser Sicherheitsschlüssel ist hier nicht eingerichtet".into());
            }
            sleep(Duration::from_millis(100));
        }
        let _ = protokoll.rewind(); let mut b = vec![]; let _ = protokoll.read_to_end(&mut b); let text = String::from_utf8_lossy(&b);
        print!("{text}");
        if l.offen() { anzeige.sage(""); if kopf.finger { notiz("frei") } return Some("Mit Sicherheitsschlüssel entsperrt".into()); }
        match fehler_lesen(&text) {
            Fehler::Gesperrt => { gesperrt = true; break }
            Fehler::FalscherFinger => if n == VERSUCHE || zaehler() == Some(0) { gesperrt = zaehler() == Some(0); break }
            Fehler::Anderes => { anzeige.sage(""); return None; }            // keine Reaktion, fremder Schlüssel, falsche PIN …
        }
    } } else { gesperrt = true }

    if gesperrt && kopf.finger {
        drop(wache.take()); notiz("gesperrt");
        let r = pin_oder_passwort(&l, &kopf, &mut anzeige, true);
        if zaehler().is_some_and(|n| n > 0) { notiz("frei") }
        return Some(r);
    }
    anzeige.sage(if kopf.pin { "PIN mehrmals falsch, bitte Passwort verwenden" } else { "Fingerabdruck nicht erkannt, bitte Passwort verwenden" });
    None
}
fn main() { if let Some(t) = ablauf() { println!("{t}"); } }
