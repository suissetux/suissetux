// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// suissetux-schluessel: Sicherheitsschlüssel (FIDO2, z. B. YubiKey) für die Plattenverschlüsselung verwalten.  SPDX-License-Identifier: GPL-3.0-or-later
// Ohne Passwort-Zugang wird nie ein Schlüssel eingerichtet oder entfernt: Niemand soll sich aussperren.
use std::{ffi::CString, fs, io::{BufRead, BufReader, IsTerminal, Write}, os::unix::{ffi::OsStrExt, fs::{DirBuilderExt, FileTypeExt, OpenOptionsExt}, process::CommandExt}, path::{Path, PathBuf}, process::{Command, ExitCode, Stdio}, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use zeroize::Zeroizing;

const HILFE: &str = "Aufruf: suissetux-schluessel <befehl> [--geraet=/dev/…]
  status       zeigt Schlüssel und Einrichtung als name=wert
  einrichten   richtet den eingesteckten Schlüssel ein (Passwort und PIN über die Standardeingabe, je eine Zeile)
  entfernen    entfernt alle Sicherheitsschlüssel; das Passwort bleibt
  freigeben    hebt eine Fingerabdrucksperre auf (fragt nach der PIN des Schlüssels)
Rückgabe: 0 gut, 2 falscher Aufruf, 3 kein oder mehrere Schlüssel, 4 Schlüssel ohne PIN/Finger, 5 kein Passwort-Zugang, 6 Einrichtung gescheitert, 7 PIN falsch, 8 PIN gesperrt";
type Ende<T = ()> = Result<T, (u8, String)>;
fn ende<T>(n: u8, t: impl Into<String>) -> Ende<T> { Err((n, t.into())) }

/// Nur die festen Orte des Systems: Der Aufrufer bestimmt nie, welches Programm läuft
fn befehl(p: &str, a: &[&str]) -> Command { let mut c = Command::new(p); c.args(a).env_clear().env("PATH", "/usr/sbin:/usr/bin").env("LC_ALL", "C").stdin(Stdio::null()); c }
fn text(p: &str, a: &[&str]) -> String { befehl(p, a).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }

#[derive(Debug, PartialEq, Clone, Copy)]
enum Art { Keiner, Mehrere, Ungeeignet, Finger, FingerLeer, Pin, Beruehren }
impl Art { fn wort(self) -> &'static str { match self { Art::Keiner => "keiner", Art::Mehrere => "mehrere", Art::Ungeeignet => "ungeeignet", Art::Finger => "finger", Art::FingerLeer => "finger-leer", Art::Pin => "pin", Art::Beruehren => "beruehren" } } }
#[derive(Debug, PartialEq)]
struct Schluessel { art: Art, hid: String, pin: bool, finger_versuche: Option<u32>, pin_versuche: Option<u32> }

/// Aus `fido2-token -L`: „/dev/hidraw3: vendor=…“
fn geraete(t: &str) -> Vec<String> { t.lines().filter_map(|z| z.split_once(':')).map(|(g, _)| g).filter(|g| g.strip_prefix("/dev/hidraw").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))).map(str::to_owned).collect() }
/// Aus `fido2-token -I`
fn beschreiben(hid: &str, info: &str) -> Schluessel {
    let feld = |n: &str| info.lines().find_map(|z| z.strip_prefix(n)).map(str::trim); let kann: Vec<&str> = feld("options:").unwrap_or("").split(',').map(str::trim).collect(); let hat = |n: &str| kann.contains(&n);
    let art = if !info.contains("hmac-secret") { Art::Ungeeignet } else if hat("uv") { Art::Finger } else if hat("nobioEnroll") || hat("nouv") { Art::FingerLeer } else if hat("clientPin") { Art::Pin } else { Art::Beruehren };
    Schluessel { art, hid: hid.into(), pin: hat("clientPin"), finger_versuche: feld("uv retries:").and_then(|z| z.parse().ok()), pin_versuche: feld("pin retries:").and_then(|z| z.parse().ok()) }
}
/// Ein Schlüssel, der nicht antwortet, soll niemanden warten lassen
fn mit_frist(p: &str, a: &[&str], frist: Duration) -> String {
    let Ok(mut k) = befehl(p, a).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return String::new() }; let bis = Instant::now() + frist; let aus = k.stdout.take();
    let lesen = std::thread::spawn(move || aus.map(|a| std::io::read_to_string(a).unwrap_or_default()).unwrap_or_default());
    while matches!(k.try_wait(), Ok(None)) { if Instant::now() > bis { let _ = k.kill(); let _ = k.wait(); break } std::thread::sleep(Duration::from_millis(20)) } lesen.join().unwrap_or_default()
}
fn eingesteckt() -> Schluessel {
    let v = geraete(&text("fido2-token", &["-L"])); let leer = |art| Schluessel { art, hid: String::new(), pin: false, finger_versuche: None, pin_versuche: None };
    match &v[..] { [] => leer(Art::Keiner), [g] => beschreiben(g, &mit_frist("fido2-token", &["-I", g], Duration::from_secs(10))), _ => leer(Art::Mehrere) }
}
/// Verschlüsseltes Laufwerk, von dem das System läuft
fn eigenes_laufwerk() -> Option<String> {
    let q = text("findmnt", &["-nvo", "SOURCE", "/"]); let t = text("lsblk", &["-nrspo", "NAME,FSTYPE", q.trim()]);
    t.lines().find_map(|z| { let mut w = z.split_whitespace(); let n = w.next()?; (w.next() == Some("crypto_LUKS") && n.starts_with("/dev/")).then(|| n.to_owned()) })
}
/// Zugänge einer Art aus `systemd-cryptenroll <gerät>` („   1 fido2“)
fn faecher(t: &str, art: &str) -> usize { t.lines().filter(|z| z.split_whitespace().nth(1) == Some(art)).count() }

/// Liest eine Zeile Byte für Byte: Was danach kommt, bleibt für die nächste Frage stehen
fn zeile() -> Zeroizing<String> {
    let mut b = Zeroizing::new(Vec::with_capacity(1024)); let mut z = Zeroizing::new([0u8; 1]);
    while b.len() < 1024 { let n = unsafe { libc::read(0, z.as_mut_ptr().cast(), 1) }; if n != 1 || z[0] == b'\n' { break } b.push(z[0]) }
    Zeroizing::new(String::from_utf8_lossy(&b).into_owned())
}
/// Frage im Terminal, ohne die Eingabe zu zeigen
fn verdeckt(frage: &str) -> Zeroizing<String> {
    eprint!("{frage}"); let mut vorher: libc::termios = unsafe { std::mem::zeroed() }; let gut = unsafe { libc::tcgetattr(0, &mut vorher) } == 0;
    if gut { let mut t = vorher; t.c_lflag &= !libc::ECHO; unsafe { libc::tcsetattr(0, libc::TCSAFLUSH, &t); } } let e = zeile(); if gut { unsafe { libc::tcsetattr(0, libc::TCSAFLUSH, &vorher); } } eprintln!(); e
}

/// Ordner für Passwort und PIN; /run liegt im Arbeitsspeicher. Verschwindet in jedem Fall wieder
struct Ablage(PathBuf);
impl Ablage {
    fn neu() -> std::io::Result<Self> { let o = PathBuf::from(format!("/run/suissetux-schluessel.{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::DirBuilder::new().mode(0o700).create(&o)?; Ok(Self(o)) }
    fn datei(&self, n: &str, t: &str) -> std::io::Result<()> { fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(self.0.join(n))?.write_all(t.as_bytes()) }
}
impl Drop for Ablage { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
/// Die PIN kommt über eine Leitung, die sie nur ein einziges Mal hergibt: systemd-cryptenroll würde eine falsche PIN
/// sonst dreimal nacheinander versuchen, und nach acht falschen Versuchen ist der Schlüssel für immer gesperrt.
fn leitung(ort: &Path, pin: Zeroizing<String>) -> std::io::Result<()> {
    let c = CString::new(ort.as_os_str().as_bytes())?; if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } != 0 { return Err(std::io::Error::last_os_error()) }
    let ort = ort.to_owned(); std::thread::spawn(move || if let Ok(mut f) = fs::OpenOptions::new().write(true).open(ort) { let _ = f.write_all(pin.as_bytes()); }); Ok(())
}
/// Was eine Zeile von systemd-cryptenroll über die PIN sagt
fn pin_fehler(z: &str) -> Option<u8> {
    if z.contains("PIN has been locked") || z.find("PIN").is_some_and(|i| z[i..].contains("blocked")) { Some(8) } else if z.contains("PIN incorrect") || z.contains("PIN of security token incorrect") { Some(7) } else { None }
}

fn einrichten(geraet: &str, s: &Schluessel) -> Ende {
    match s.art {
        Art::Keiner => return ende(3, "Kein Sicherheitsschlüssel eingesteckt."), Art::Mehrere => return ende(3, "Bitte nur einen Sicherheitsschlüssel einstecken."),
        Art::Ungeeignet => return ende(3, "Dieser Schlüssel kann keine Laufwerke entsperren (hmac-secret fehlt)."), Art::FingerLeer => return ende(4, "Auf dem Schlüssel ist noch kein Fingerabdruck gespeichert."), _ => {}
    }
    if faecher(&text("systemd-cryptenroll", &[geraet]), "password") == 0 { return ende(5, "Es gibt keinen Passwort-Zugang. Ohne Passwort wird kein Schlüssel eingerichtet.") }
    let (passwort, pin) = if std::io::stdin().is_terminal() {
        let p = verdeckt("Passwort der Festplatte: "); let pin = if s.pin { verdeckt("PIN des Sicherheitsschlüssels: ") } else { Zeroizing::default() };
        eprintln!("{}", if s.art == Art::Finger { "Gleich den Finger auf den Schlüssel legen, sobald er blinkt." } else { "Gleich den Schlüssel berühren, sobald er blinkt." }); (p, pin)
    } else { let p = zeile(); (p, zeile()) };
    if s.pin && pin.is_empty() { return ende(4, "Die PIN des Schlüssels fehlt.") }
    let nein = |e: std::io::Error| (6, format!("Der Schlüssel wurde nicht eingerichtet: {e}"));
    let o = Ablage::neu().map_err(nein)?; o.datei("cryptenroll.passphrase", &passwort).map_err(nein)?; if !pin.is_empty() { leitung(&o.0.join("cryptenroll.fido2-pin"), pin).map_err(nein)? }
    let ja = |b: bool| if b { "yes" } else { "no" }; let (lesen, schreiben) = std::io::pipe().map_err(nein)?;
    let mut k = befehl("systemd-cryptenroll", &[&format!("--fido2-device={}", s.hid), &format!("--fido2-with-user-verification={}", ja(s.art == Art::Finger)), &format!("--fido2-with-client-pin={}", ja(s.art == Art::Pin)), "--fido2-with-user-presence=yes", geraet])
        .env("CREDENTIALS_DIRECTORY", &o.0).stdout(schreiben.try_clone().map_err(nein)?).stderr(schreiben).spawn().map_err(nein)?;
    // Spätestens nach 90 Sekunden ist Schluss, auch wenn niemand den Schlüssel berührt
    let (pid, fertig) = (k.id() as i32, Arc::new(AtomicBool::new(false))); let f = fertig.clone();
    std::thread::spawn(move || { let bis = Instant::now() + Duration::from_secs(90); while !f.load(Ordering::SeqCst) { if Instant::now() > bis { unsafe { libc::kill(pid, libc::SIGTERM); } return } std::thread::sleep(Duration::from_millis(100)) } });
    let mut grund = None; for z in BufReader::new(lesen).split(b'\n').map_while(Result::ok) { let z = String::from_utf8_lossy(&z); eprintln!("{z}"); grund = pin_fehler(&z); if grund.is_some() { let _ = k.kill(); break } }
    fertig.store(true, Ordering::SeqCst); let gut = k.wait().is_ok_and(|s| s.success());
    match grund { Some(7) => ende(7, "Die PIN stimmt nicht."), Some(_) => ende(8, "Die PIN ist gesperrt. Schlüssel herausziehen und wieder einstecken."), None if gut => Ok(()), None => ende(6, "Der Schlüssel wurde nicht eingerichtet. Passwort, PIN und Finger prüfen.") }
}

fn lauf(a: &[String]) -> Ende {
    let Some(was) = a.first().map(String::as_str) else { return ende(2, HILFE) }; let mut geraet = None;
    if matches!(was, "-h" | "--help" | "hilfe") { println!("{HILFE}"); return Ok(()) } if !matches!(was, "status" | "einrichten" | "entfernen" | "freigeben") { return ende(2, HILFE) }
    for x in &a[1..] { match x.strip_prefix("--geraet=").filter(|g| g.starts_with("/dev/")) { Some(g) => geraet = Some(g.to_owned()), None => return ende(2, HILFE) } }
    if unsafe { libc::geteuid() } != 0 { return ende(2, "Bitte als root ausführen.") }
    let geraet = geraet.or_else(eigenes_laufwerk); let laufwerk = || geraet.clone().filter(|g| fs::metadata(g).is_ok_and(|m| m.file_type().is_block_device())).ok_or((2, "Kein verschlüsseltes Laufwerk gefunden.".to_owned()));
    match was {
        "status" => {
            let s = eingesteckt(); println!("schluessel={}\npin={}", s.art.wort(), if s.pin { "ja" } else { "nein" }); if let Some(n) = s.finger_versuche { println!("finger_versuche={n}") } if let Some(n) = s.pin_versuche { println!("pin_versuche={n}") }
            if let Some(g) = geraet { let t = text("systemd-cryptenroll", &[&g]); println!("laufwerk={g}\neingerichtet={}\npasswort={}", faecher(&t, "fido2"), faecher(&t, "password")) } Ok(())
        }
        "einrichten" => einrichten(&laufwerk()?, &eingesteckt()),
        "entfernen" => {
            let g = laufwerk()?; if faecher(&text("systemd-cryptenroll", &[&g]), "password") == 0 { return ende(5, "Es gibt keinen Passwort-Zugang. Der Schlüssel bleibt, sonst wäre das Laufwerk verloren.") }
            if befehl("systemd-cryptenroll", &["--wipe-slot=fido2", &g]).status().is_ok_and(|s| s.success()) { Ok(()) } else { ende(6, "Der Schlüssel liess sich nicht entfernen.") }
        }
        _ => {
            let s = eingesteckt(); if s.hid.is_empty() { return ende(3, "Bitte genau einen Sicherheitsschlüssel einstecken.") } if !std::io::stdin().is_terminal() { return ende(2, "Bitte in einem Terminal ausführen.") }
            let e = befehl("fido2-token", &["-L", "-e", &s.hid]).stdin(Stdio::inherit()).exec(); ende(6, e.to_string())
        }
    }
}
fn main() -> ExitCode { match lauf(&std::env::args().skip(1).collect::<Vec<_>>()) { Ok(()) => ExitCode::SUCCESS, Err((n, t)) => { eprintln!("{t}"); ExitCode::from(n) } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn liste() { assert_eq!(geraete("/dev/hidraw3: vendor=0x1050, product=0x0402 (Yubico YubiKey FIDO)\n/dev/hidraw12: x\nfido2-token: Fehler\n/dev/sda: x\n/dev/hidraw: x\n"), ["/dev/hidraw3", "/dev/hidraw12"]) }
    #[test] fn arten() {
        let t = |e: &str, o: &str| beschreiben("/dev/hidraw1", &format!("proto: 0x02\nextension strings: {e}\noptions: {o}\nuv retries: 3\npin retries: 8\n"));
        assert_eq!(t("credProtect, hmac-secret", "rk, up, uv, plat, clientPin, bioEnroll"), Schluessel { art: Art::Finger, hid: "/dev/hidraw1".into(), pin: true, finger_versuche: Some(3), pin_versuche: Some(8) });
        assert_eq!([t("hmac-secret", "rk, up, nouv, clientPin, nobioEnroll").art, t("hmac-secret", "rk, clientPin").art, t("hmac-secret", "rk, noclientPin").art, t("credProtect", "uv").art], [Art::FingerLeer, Art::Pin, Art::Beruehren, Art::Ungeeignet]);
        let s = beschreiben("/dev/hidraw1", "options: up, noclientPin\nextension strings: hmac-secret\nuv retries: undefined\n"); assert!(!s.pin && s.finger_versuche.is_none());
    }
    #[test] fn zugaenge() { let t = "SLOT TYPE\n   0 password\n   1 fido2\n   2 fido2\n"; assert_eq!((faecher(t, "password"), faecher(t, "fido2"), faecher("", "password")), (1, 2, 0)) }
    #[test] fn pin() {
        assert_eq!(["PIN of security token incorrect.", "PIN incorrect, please try again.", "PIN has been locked, please remove/reinsert token.", "PIN of security token is blocked, please remove/reinsert token.", "Please confirm presence on security token to unlock."].map(pin_fehler), [Some(7), Some(7), Some(8), Some(8), None]);
    }
    #[test] fn pin_nur_einmal() {
        let o = std::env::temp_dir().join(format!("schluessel-leitung-{}", std::process::id())); let _ = fs::remove_file(&o); leitung(&o, Zeroizing::new("4711".into())).unwrap(); assert_eq!(fs::read_to_string(&o).unwrap(), "4711");
        // Beim zweiten Mal kommt nichts mehr
        let mut f = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&o).unwrap(); let mut t = String::new(); std::io::Read::read_to_string(&mut f, &mut t).unwrap(); assert_eq!(t, ""); fs::remove_file(&o).unwrap();
    }
    #[test] fn falscher_aufruf() { for a in [&["status", "--geraet=/etc/passwd"][..], &["loeschen"], &[]] { assert_eq!(lauf(&a.iter().map(|x| x.to_string()).collect::<Vec<_>>()).unwrap_err().0, 2) } }
}
