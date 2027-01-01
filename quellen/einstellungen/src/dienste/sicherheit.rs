// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Passwort, Fingerabdruck, Bildschirmsperre und der Zustand des Schutzes. Das Passwort bleibt immer der Rückweg.
use super::*;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
const FINGER: &str = "suissetux-fingerabdruck";
fn eintrag() -> (String, String) {
    let u = rustix::process::getuid().as_raw().to_string(); let t = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    t.lines().map(|z| z.split(':').collect::<Vec<_>>()).find(|f| f.len() > 4 && f[2] == u).map(|f| (f[0].to_string(), f[4].split(',').next().unwrap_or("").trim().to_string())).unwrap_or_else(|| (std::env::var("USER").unwrap_or_default(), String::new()))
}
pub fn benutzer() -> String { eintrag().0 }
/// Liegt das System auf einem verschlüsselten Laufwerk?
pub async fn verschluesselt() -> Option<bool> { let q = laufen(&["findmnt", "-nvo", "SOURCE", "/"]).await.ok()?; let a = laufen(&["lsblk", "-nrspo", "FSTYPE", q.trim()]).await.ok()?; Some(a.lines().any(|z| z.trim() == "crypto_LUKS")) }
async fn sensor() -> bool { let Ok(c) = systembus().await else { return false }; c.call_method(Some("net.reactivated.Fprint"), "/net/reactivated/Fprint/Manager", Some("net.reactivated.Fprint.Manager"), "GetDevices", &()).await.ok().and_then(|m| m.body().deserialize::<Vec<zbus::zvariant::OwnedObjectPath>>().ok()).is_some_and(|v| !v.is_empty()) }
/// Konten, für die der Fingerabdruck eingerichtet ist
pub fn mit_finger() -> Vec<String> { std::fs::read_to_string("/etc/suissetux/fingerabdruck.conf").unwrap_or_default().lines().filter_map(|z| z.trim().strip_prefix("BENUTZER=")).map(str::to_string).collect() }
/// Gespeicherte Finger des eigenen Kontos. Fragt fprintd, darum nur einmal je Minute; nach jeder eigenen Änderung neu
type Fingermerker = Option<(std::time::Instant, Option<Vec<usize>>)>; static FINGERLISTE: std::sync::Mutex<Fingermerker> = std::sync::Mutex::new(None);
fn finger_neu_lesen() { FINGERLISTE.lock().unwrap_or_else(|e| e.into_inner()).take(); }
async fn fingerliste(wer: &str) -> Option<Vec<usize>> {
    if let Some((z, v)) = &*FINGERLISTE.lock().unwrap_or_else(|e| e.into_inner()) && z.elapsed() < Duration::from_secs(if v.is_some() { 60 } else { 6 }) { return v.clone() }
    let fragen = async { let c = systembus().await.ok()?; const ZIEL: &str = "net.reactivated.Fprint"; let g: zbus::zvariant::OwnedObjectPath = c.call_method(Some(ZIEL), "/net/reactivated/Fprint/Manager", Some("net.reactivated.Fprint.Manager"), "GetDefaultDevice", &()).await.ok()?.body().deserialize().ok()?;
        let v: Vec<String> = match c.call_method(Some(ZIEL), &g, Some("net.reactivated.Fprint.Device"), "ListEnrolledFingers", &(wer,)).await { Ok(m) => m.body().deserialize().ok()?, Err(e) if e.to_string().contains("NoEnrolledPrints") => vec![], Err(_) => return None }; Some((0..protokoll::FINGER.len()).filter(|i| v.iter().any(|f| f == protokoll::FINGER[*i])).collect::<Vec<_>>()) };
    let v = tokio::time::timeout(Duration::from_secs(5), fragen).await.ok().flatten(); *FINGERLISTE.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), v.clone())); v
}
/// Letztes Byte der EFI-Variable
fn secureboot() -> Option<bool> { std::fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c").ok().and_then(|b| b.get(4).map(|x| *x == 1)) }
async fn firewall() -> bool {
    let an = std::fs::read_to_string("/etc/ufw/ufw.conf").is_ok_and(|t| t.lines().any(|z| z.trim().eq_ignore_ascii_case("ENABLED=yes")));
    an && laufen(&["systemctl", "is-active", "ufw.service"]).await.is_ok()
}
const WERBUNG: &str = "suissetux-werbeschutz";
/// „an 6538 1798430911“: Zustand, gesperrte Namen, zuletzt geprüft
fn werbestand(t: &str) -> Option<Werbeschutz> { let mut w = t.split_whitespace(); let z = w.next()?; Some(Werbeschutz { an: z == "an", kaputt: z == "kaputt", geprueft: w.nth(1)?.parse().ok()? }) }
async fn werbung() -> Option<Werbeschutz> { if !im_pfad(WERBUNG) { return None } werbestand(&laufen(&[WERBUNG, "stand", "--kurz"]).await.ok()?) }
/// Ändert /etc/hosts, darum mit Passwortfrage
pub async fn werbeschutz(an: bool) -> Result<(), Fehler> {
    let a = tokio::process::Command::new("pkexec").args([format!("/usr/bin/{WERBUNG}").as_str(), if an { "an" } else { "aus" }]).stdin(Stdio::null()).output().await?;
    match a.status.code() { Some(0) => Ok(()), Some(126 | 127) => Err("abgebrochen".into()), Some(4) => Err(Hinweis("Die Datei /etc/hosts wurde von Hand verändert").into()), _ => Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
}
const HILFE: &str = "/usr/lib/suissetux/schluessel-hilfe";
/// Was am USB hing, als der Schlüssel zuletzt gefragt wurde, und was er sagte. So bekommt er nicht alle paar Sekunden Besuch, während ein Browser ihn vielleicht braucht.
/// Nach einer Minute gilt die Antwort nicht mehr, denn der Stand kann sich anderswo ändern; eine ausgebliebene nur ein paar Sekunden.
static SCHLUESSEL: std::sync::Mutex<Option<(Vec<String>, std::time::Instant, Option<Schluessel>)>> = std::sync::Mutex::new(None);
/// F5: gleich wieder fragen
pub fn schluessel_neu() { *SCHLUESSEL.lock().unwrap_or_else(|e| e.into_inner()) = None }
pub fn schluesselstand(t: &str) -> Option<Schluessel> {
    let w = |n: &str| t.lines().find_map(|z| z.strip_prefix(n)?.strip_prefix('=')); let gesperrt = w("finger") == Some("gesperrt");
    (w("eingerichtet") == Some("1") || gesperrt).then(|| Schluessel { da: w("schluessel") == Some("1"), gesperrt, pin_uebrig: w("pin").and_then(|n| n.parse().ok()) })
}
async fn schluessel() -> Option<Schluessel> {
    if !std::path::Path::new(HILFE).exists() { return None }
    let mut usb: Vec<String> = std::fs::read_dir("/sys/class/hidraw").into_iter().flatten().flatten().filter_map(|e| std::fs::read_link(e.path()).ok()).map(|p| p.to_string_lossy().into_owned()).collect(); usb.sort();
    use std::time::Instant; if let Some((alt, bis, s)) = &*SCHLUESSEL.lock().unwrap_or_else(|e| e.into_inner()) && *alt == usb && Instant::now() < *bis { return *s }
    let r = tokio::time::timeout(Duration::from_secs(6), laufen(&[HILFE, "stand"])).await.ok().and_then(|r| r.inspect_err(|e| eprintln!("Schlüssel: {e}")).ok()); let bis = Instant::now() + Duration::from_secs(if r.is_some() { 60 } else { 15 }); let s = r.and_then(|t| schluesselstand(&t));
    *SCHLUESSEL.lock().unwrap_or_else(|e| e.into_inner()) = Some((usb, bis, s)); s
}
pub fn schluessel_fehler(code: Option<i32>) -> &'static str { match code { Some(3) => "Kein Sicherheitsschlüssel eingesteckt", Some(7) => "Die PIN stimmt nicht", Some(8) => "Die PIN ist gesperrt. Den Schlüssel herausziehen und neu einstecken", _ => "Der Schlüssel hat nicht geantwortet" } }
pub async fn schluessel_frei(pin: &str) -> Result<(), Fehler> {
    let mut k = tokio::process::Command::new(HILFE).arg("freigeben").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn()?;
    if let Some(mut e) = k.stdin.take() { let _ = e.write_all(pin.as_bytes()).await; }
    let s = tokio::time::timeout(Duration::from_secs(20), k.wait()).await; SCHLUESSEL.lock().unwrap_or_else(|e| e.into_inner()).take();
    let s = s??; if s.success() { Ok(()) } else { Err(Hinweis(schluessel_fehler(s.code())).into()) }
}
pub fn sperrzeit(auto: Option<&str>, frist: Option<&str>) -> u32 { if auto == Some("false") { 0 } else { frist.and_then(|f| f.parse().ok()).unwrap_or(5) } }
pub async fn lesen() -> Sicherheit {
    let schutz = tokio::spawn(super::schutz::lesen());
    let (benutzer, name) = eintrag(); let da = im_pfad(FINGER) && im_pfad("fprintd-enroll");
    let an = da && mit_finger().contains(&benutzer);
    let finger = if an { Finger::An } else if da && sensor().await { Finger::Aus } else if !crate::finger::sensor_am_usb() { Finger::KeinSensor } else if da { Finger::Aus } else { Finger::Fehlt };
    Sicherheit { bild: super::benutzer::eigenes(), fingerliste: if an { fingerliste(&benutzer).await } else { Some(vec![]) }, sperre: sperrzeit(kde_lesen("kscreenlockerrc", "Daemon", "Autolock").as_deref(), kde_lesen("kscreenlockerrc", "Daemon", "Timeout").as_deref()), finger, laufwerk: verschluesselt().await, firewall: firewall().await, secureboot: secureboot(), werbung: werbung().await, schluessel: schluessel().await, schutz: schutz.await.ok().flatten(), name: if name.is_empty() { benutzer.clone() } else { name }, benutzer }
}
pub async fn sperre(min: u32) -> Result<(), Fehler> {
    let m = min.to_string(); let mut w = vec![("Daemon", "Autolock", if min == 0 { "false" } else { "true" })]; if min > 0 { w.push(("Daemon", "Timeout", &m)) } kde("kscreenlockerrc", &w).await?;
    sitzung().await?.call_method(Some("org.kde.screensaver"), "/ScreenSaver", Some("org.kde.screensaver"), "configure", &()).await?; Ok(())
}
/// Meldung von `passwd` (auf Englisch) in unsere Worte fassen
pub fn passwort_fehler(t: &str) -> &'static str {
    let hat = |w: &[&str]| w.iter().any(|w| t.contains(w));
    if hat(&["longer", "too short"]) { "Das neue Passwort ist zu kurz" } else if hat(&["too similar", "case changes", "rotated"]) { "Das neue Passwort ist dem alten zu ähnlich" } else if hat(&["too simple", "palindrome"]) { "Das neue Passwort ist zu einfach" } else if hat(&["unchanged\n", "is the same", "already used"]) && t.contains("New password") { "Das neue Passwort ist gleich wie das alte" }
    else if !t.contains("New password") { "Das bisherige Passwort stimmt nicht" } else { "Das Passwort wurde nicht geändert" }
}
pub async fn passwort(alt: &str, neu: &str) -> Result<(), Fehler> {
    if [alt, neu].iter().any(|p| p.contains(['\n', '\0'])) { return Err("Zeichen".into()) }
    let mut k = tokio::process::Command::new("passwd").env("LC_ALL", "C").env_remove("LANGUAGE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn()?;
    if let Some(mut e) = k.stdin.take() { let _ = e.write_all(format!("{alt}\n{neu}\n{neu}\n").as_bytes()).await; }
    let a = tokio::time::timeout(Duration::from_secs(30), k.wait_with_output()).await??; if a.status.success() { return Ok(()) }
    Err(Hinweis(passwort_fehler(&format!("{}{}", String::from_utf8_lossy(&a.stdout), String::from_utf8_lossy(&a.stderr)))).into())
}
/// Gespeicherte Passwörter (KWallet) sind mit dem alten Anmeldepasswort verschlossen
pub fn brieftasche() -> bool { kern::daten_ordner().join("kwalletd/kdewallet.kwl").is_file() }
pub async fn brieftasche_aendern() -> Result<(), Fehler> { sitzung().await?.call_method(Some("org.kde.kwalletd6"), "/modules/kwalletd6", Some("org.kde.KWallet"), "changePassword", &("kdewallet", 0i64, "SuisseTux")).await?; Ok(()) }

/// Eingabe des laufenden Einlernens. Das Programm hat Rechte und lässt sich von hier nicht beenden; es hört auf, sobald sie zugeht.
static EINGABE: std::sync::Mutex<Option<tokio::process::ChildStdin>> = std::sync::Mutex::new(None);
pub fn finger_abbrechen() { EINGABE.lock().unwrap_or_else(|e| e.into_inner()).take(); }
/// Einlernen läuft als root mit Passwortabfrage; jede Berührung kommt als eigene Zeile. Schliessen die Einstellungen, bricht es von selbst ab.
pub async fn finger_ein(n: usize) -> Result<(), Fehler> {
    let finger = protokoll::FINGER.get(n).ok_or("Finger")?;
    let mut k = tokio::process::Command::new("pkexec").args([crate::finger::PROGRAMM, finger]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn()?;
    *EINGABE.lock().unwrap_or_else(|e| e.into_inner()) = k.stdin.take();
    let mut f = k.stderr.take(); let meldung = tokio::spawn(async move { let mut s = String::new(); if let Some(f) = f.as_mut() { let _ = f.read_to_string(&mut s).await; } s });
    if let Some(a) = k.stdout.take() { let mut z = tokio::io::BufReader::new(a).lines(); while let Ok(Some(z)) = z.next_line().await { melden(Ereignis::FingerSchritt(z)) } }
    let s = k.wait().await; finger_abbrechen(); finger_neu_lesen(); ergebnis(s?.code(), &meldung.await.unwrap_or_default())
}
fn ergebnis(code: Option<i32>, text: &str) -> Result<(), Fehler> { match code { Some(0) => Ok(()), Some(126 | 127) => Err("abgebrochen".into()), Some(4) => Err(Hinweis("Kein Fingerabdrucksensor gefunden").into()), Some(5) => Err(Hinweis("Der Finger wurde nicht eingelernt").into()), Some(7) => Err(Hinweis("Abgebrochen. Es bleibt alles, wie es war").into()), Some(8) => Err(Hinweis("Dieser Finger ist schon gespeichert, vielleicht bei einem anderen Benutzer. Bitte einen anderen nehmen.").into()), Some(9) => Err(Hinweis("Dieser Finger ist nicht mehr gespeichert").into()),
    Some(crate::finger::OHNE_NETZ) => Err(Hinweis("Keine Verbindung zum Internet. Sie wird nur dieses eine Mal gebraucht").into()), Some(crate::finger::NICHT_INSTALLIERT) => Err(Hinweis("Das Programm für den Fingerabdruck liess sich nicht installieren").into()), _ => Err(text.trim().to_string().into()) } }
/// Ein Finger, sonst alle des eigenen Kontos. Nach dem letzten ist überall wieder nur das Passwort gefragt
pub async fn finger_weg(n: Option<usize>) -> Result<(), Fehler> { let mut k = tokio::process::Command::new("pkexec"); k.arg(crate::finger::PROGRAMM); match n { Some(n) => k.args(["--loeschen", protokoll::FINGER.get(n).ok_or("Finger")?]), None => k.arg("--alle") }; let a = k.stdin(Stdio::null()).output().await?; finger_neu_lesen(); ergebnis(a.status.code(), &String::from_utf8_lossy(&a.stderr)) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn meldungen_von_passwd() {
        assert_eq!(passwort_fehler("Current password: passwd: Authentication token manipulation error\npasswd: password unchanged\n"), "Das bisherige Passwort stimmt nicht");
        assert_eq!(passwort_fehler("Current password: New password: Retype new password: You must choose a longer password.\nNew password: Password change has been aborted.\n"), "Das neue Passwort ist zu kurz");
        assert_eq!(passwort_fehler("Current password: New password: Bad: new password is too simple"), "Das neue Passwort ist zu einfach");
    }
    #[test] fn stand_des_werbeschutzes() { let w = |an, kaputt, geprueft| Some(Werbeschutz { an, kaputt, geprueft }); for (t, s) in [("an 6538 1798430911\n", w(true, false, 1798430911)), ("aus 0 0", w(false, false, 0)), ("fehlt 0 0", w(false, false, 0)), ("kaputt 0 5", w(false, true, 5)), ("", None), ("an", None)] { assert_eq!(werbestand(t), s, "{t}") } }
    #[test] fn stand_des_schluessels() {
        let w = |da, gesperrt, pin_uebrig| Some(Schluessel { da, gesperrt, pin_uebrig });
        for (t, s) in [("eingerichtet=1\nschluessel=1\nfinger=3\npin=8\n", w(true, false, Some(8))), ("eingerichtet=1\nschluessel=1\nfinger=gesperrt\npin=5\n", w(true, true, Some(5))), ("eingerichtet=1\nschluessel=0\n", w(false, false, None)), ("eingerichtet=0\nschluessel=1\nfinger=3\n", None), ("eingerichtet=0\nschluessel=1\nfinger=gesperrt\n", w(true, true, None)), ("", None)] { assert_eq!(schluesselstand(t), s, "{t}") }
    }
    #[test] fn sperre() { assert_eq!(sperrzeit(Some("false"), Some("10")), 0); assert_eq!(sperrzeit(None, Some("10")), 10); assert_eq!(sperrzeit(Some("true"), None), 5) }
}
