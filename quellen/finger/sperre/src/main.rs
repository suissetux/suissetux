// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nimmt am Sperrbildschirm den Finger an, solange gesperrt ist. pam_exec startet es über /etc/pam.d/kde-fingerprint mit den Rechten des angemeldeten Benutzers.
//!
//! Warum nicht pam_fprintd: Es gibt nach 30 Sekunden, beim Standby und bei jedem Fehler des Sensors auf, und kscreenlocker fragt den Finger danach bis zur nächsten Sperre nicht mehr ab.
//! Hier beginnt nach jedem Aufwachen und nach jedem Fehler alles von vorn: Sensor suchen, neu öffnen, warten.
//!
//! Ende 0 heisst: Finger erkannt. Alles andere ändert nichts an der Anmeldung mit Passwort, die daneben immer läuft.
//! Meldungen an den Sperrbildschirm sind einzelne Wörter (siehe `LockScreen.qml`): bereit, warten, falsch, nochmal, pause, gesperrt.
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, MessageIterator, connection::Builder};
use zbus::{MatchRule, zvariant::OwnedObjectPath};

const DIENST: &str = "net.reactivated.Fprint";
const GERAET: &str = "net.reactivated.Fprint.Device";
/// So oft wird der Sensor nach einem Fehler gleich wieder geöffnet. Danach ruht es, bis sich fprintd von selbst beendet hat (30 Sekunden) und frisch startet.
const ANLAEUFE: u32 = 6;
const RUHE: Duration = Duration::from_secs(35);
/// Nach so vielen fremden Fingern hintereinander kommt jedes Mal eine Pause, nach `SPERRE` hilft bis zum Entsperren nur noch das Passwort
const PAUSE_NACH: u32 = 5;
const PAUSE: Duration = Duration::from_secs(30);
const SPERRE: u32 = 15;

#[derive(Debug, Clone, PartialEq)]
enum Ereignis { Status { von: String, pfad: String, ergebnis: String, fertig: bool }, Entsperrt }
#[derive(Debug, PartialEq)]
enum Urteil { Erkannt, Falsch, Nochmal, Stoerung }
/// Warum eine Runde am Sensor zu Ende ging
#[derive(Debug, PartialEq)]
enum Ausgang { Erkannt, Falsch, Geschlafen, Entsperrt, KeinSensor, KeinFinger, Besetzt, Stoerung(String) }

/// Meldung von fprintd. Erkannt gilt nur mit „fertig“
fn urteil(ergebnis: &str, fertig: bool) -> Urteil {
    match (ergebnis, fertig) { ("verify-match", true) => Urteil::Erkannt, ("verify-no-match", _) => Urteil::Falsch, ("verify-match" | "verify-disconnected" | "verify-unknown-error", _) | (_, true) => Urteil::Stoerung, _ => Urteil::Nochmal }
}
/// Die anderen Sensoren, der zuletzt gemeldete zuerst (fprintd zählt sie hoch: …/Device/0, 1, 2)
fn uebrige(mut alle: Vec<OwnedObjectPath>, erstes: &OwnedObjectPath) -> Vec<OwnedObjectPath> {
    alle.retain(|g| g != erstes); alle.sort_by_key(|g| std::cmp::Reverse(g.as_str().rsplit('/').next().and_then(|n| n.parse::<u32>().ok()))); alle
}
/// Fehler von fprintd nach ihrem Namen
fn einordnen(name: &str, text: String) -> Ausgang {
    match name.rsplit('.').next().unwrap_or("") { "NoSuchDevice" => Ausgang::KeinSensor, "NoEnrolledPrints" => Ausgang::KeinFinger, "AlreadyInUse" => Ausgang::Besetzt, _ => Ausgang::Stoerung(text) }
}
fn fehler(e: zbus::Error) -> Ausgang { match &e { zbus::Error::MethodError(n, t, _) => einordnen(n.as_str(), format!("{n}: {}", t.as_deref().unwrap_or(""))), _ => Ausgang::Stoerung(e.to_string()) } }
/// Wartezeit nach der n-ten Störung hintereinander
fn wartezeit(n: u32) -> Duration { if n > 0 && n % ANLAEUFE == 0 { RUHE } else { Duration::from_millis(300 << (n % ANLAEUFE).min(4)) } }

/// Zählt fremde Finger. Derselbe aufgelegte Finger meldet sich mehrmals: Innert zwei Sekunden zählt nur einer.
#[derive(Default)]
struct Zaehler { n: u32, letzter: Option<Instant> }
#[derive(Debug, PartialEq)]
enum Folge { Weiter, Pause, Gesperrt }
impl Zaehler {
    fn falsch(&mut self, jetzt: Instant) -> Folge {
        if self.letzter.is_some_and(|l| jetzt.duration_since(l) < Duration::from_secs(2)) { return Folge::Weiter }
        self.letzter = Some(jetzt); self.n += 1;
        if self.n >= SPERRE { Folge::Gesperrt } else if self.n % PAUSE_NACH == 0 { Folge::Pause } else { Folge::Weiter }
    }
}

fn uhr(art: libc::clockid_t) -> Duration { let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 }; unsafe { libc::clock_gettime(art, &mut t); } Duration::new(t.tv_sec.max(0) as u64, t.tv_nsec.clamp(0, 999_999_999) as u32) }
/// Die eine Uhr läuft im Standby weiter, die andere nicht: Der Unterschied wächst genau um die verschlafene Zeit
struct Schlaf(Duration);
impl Schlaf {
    fn stand() -> Duration { let m = uhr(libc::CLOCK_MONOTONIC); uhr(libc::CLOCK_BOOTTIME).saturating_sub(m) }
    fn neu() -> Self { Schlaf(Self::stand()) }
    fn geschlafen(&mut self) -> bool { let s = Self::stand(); let ja = s.saturating_sub(self.0) > Duration::from_millis(300); if ja { self.0 = s } ja }
}
fn usb() -> BTreeSet<std::ffi::OsString> { std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten().map(|e| e.file_name()).collect() }
/// Für die Fehlersuche: `journalctl -t fingerabdruck-sperre`
fn notiz(t: &str) { if let Ok(t) = std::ffi::CString::new(t) { unsafe { libc::openlog(c"fingerabdruck-sperre".as_ptr(), 0, libc::LOG_AUTH); libc::syslog(libc::LOG_NOTICE, c"%s".as_ptr(), t.as_ptr()); } } }
/// Geht der Sperrbildschirm zu, soll auch dieses Programm enden: der Leser ist dann weg
fn melde(t: &str) { let mut o = std::io::stdout(); let _ = writeln!(o, "{t}"); let _ = o.flush(); }

/// Leitet Signale vom Systembus in den Kanal. Endet mit der Verbindung.
fn lauschen(bus: &Connection, kanal: Sender<Ereignis>, sitzung: Option<OwnedObjectPath>) -> zbus::Result<()> {
    let r = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(DIENST)?.interface(GERAET)?.member("VerifyStatus")?.build();
    let it = MessageIterator::for_match_rule(r, bus, Some(64))?; let k = kanal.clone();
    std::thread::spawn(move || for m in it.flatten() {
        let h = m.header(); if h.interface().is_none_or(|i| i.as_str() != GERAET) || h.member().is_none_or(|i| i.as_str() != "VerifyStatus") { continue }
        let (Some(von), Some(pfad), Ok((ergebnis, fertig))) = (h.sender(), h.path(), m.body().deserialize::<(String, bool)>()) else { continue };
        if k.send(Ereignis::Status { von: von.to_string(), pfad: pfad.to_string(), ergebnis, fertig }).is_err() { break }
    });
    // „loginctl unlock-session“: Der Sperrbildschirm wartet beim Beenden auf uns
    if let Some(s) = sitzung {
        let r = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.freedesktop.login1")?.path(s.into_inner())?.interface("org.freedesktop.login1.Session")?.member("Unlock")?.build();
        let it = MessageIterator::for_match_rule(r, bus, Some(8))?;
        std::thread::spawn(move || for m in it.flatten() { if m.header().member().is_some_and(|i| i.as_str() == "Unlock") && kanal.send(Ereignis::Entsperrt).is_err() { break } });
    }
    Ok(())
}
fn sitzung(bus: &Connection) -> Option<OwnedObjectPath> {
    let m = bus.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1/user/self", Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.login1.User", "Display")).ok()?;
    let v: zbus::zvariant::OwnedValue = m.body().deserialize().ok()?; let (_, p): (String, OwnedObjectPath) = v.try_into().ok()?; Some(p)
}

struct Lauf { bus: Connection, kanal: Receiver<Ereignis>, schlaf: Schlaf, zaehler: Zaehler, bereit: bool }
impl Lauf {
    fn ruf(&self, pfad: &str, dienst: &str, name: &str, wert: Option<&str>) -> Result<zbus::Message, Ausgang> {
        match wert { Some(w) => self.bus.call_method(Some(DIENST), pfad, Some(dienst), name, &(w,)), None => self.bus.call_method(Some(DIENST), pfad, Some(dienst), name, &()) }.map_err(fehler)
    }
    /// Sensor öffnen, warten, wieder schliessen
    fn runde(&mut self) -> Ausgang {
        self.standby_abwarten();
        const VERWALTER: (&str, &str) = ("/net/reactivated/Fprint/Manager", "net.reactivated.Fprint.Manager");
        let erstes = match self.ruf(VERWALTER.0, VERWALTER.1, "GetDefaultDevice", None).and_then(|m| m.body().deserialize::<OwnedObjectPath>().map_err(|e| Ausgang::Stoerung(e.to_string()))) { Ok(g) => g, Err(a) => return a };
        // Signale zählen nur von dem fprintd, das unseren Auftrag angenommen hat: Ein fremdes Programm könnte uns sonst „erkannt“ schicken
        let besitzer = self.bus.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(DIENST,)).and_then(|m| m.body().deserialize::<String>());
        let besitzer = match besitzer { Ok(b) => b, Err(e) => return Ausgang::Stoerung(e.to_string()) };
        // Verlor der Sensor im Standby den Strom, führt fprintd ihn manchmal doppelt: den toten und den neuen. Lässt sich der erste nicht öffnen, die übrigen versuchen, den neusten zuerst
        let geraet = match self.ruf(&erstes, GERAET, "Claim", Some("")) {
            Ok(_) => erstes,
            Err(a @ Ausgang::Stoerung(_)) => {
                let alle = self.ruf(VERWALTER.0, VERWALTER.1, "GetDevices", None).ok().and_then(|m| m.body().deserialize::<Vec<OwnedObjectPath>>().ok()).unwrap_or_default();
                match uebrige(alle, &erstes).into_iter().find(|g| self.ruf(g, GERAET, "Claim", Some("")).is_ok()) { Some(g) => { notiz(&format!("{} ist tot, nehme {}", erstes.as_str(), g.as_str())); g } None => return a }
            }
            Err(a) => return a,
        };
        let a = self.warten(&geraet, &besitzer);
        if a != Ausgang::Erkannt { let _ = self.ruf(&geraet, GERAET, "Release", None); }
        a
    }
    fn warten(&mut self, geraet: &OwnedObjectPath, besitzer: &str) -> Ausgang {
        // Wer den Sensor hält, bekommt als Einziger Ergebnisse. Was vorher ankam, gehörte jemand anderem
        while let Ok(e) = self.kanal.try_recv() { if e == Ereignis::Entsperrt { return Ausgang::Entsperrt } }
        if let Err(a) = self.ruf(geraet, GERAET, "VerifyStart", Some("any")) { return a }
        let (mut geprueft, mut still) = (Instant::now(), 0);
        loop {
            match self.kanal.recv_timeout(Duration::from_millis(500)) {
                Ok(Ereignis::Entsperrt) => return Ausgang::Entsperrt,
                Ok(Ereignis::Status { von, pfad, ergebnis, fertig }) if von == besitzer && pfad == geraet.as_str() => {
                    let u = urteil(&ergebnis, fertig); if u == Urteil::Erkannt { return Ausgang::Erkannt }
                    if u == Urteil::Nochmal { melde("nochmal"); continue }
                    // Kurz vor dem Standby bricht fprintd selbst ab: Das war kein fremder Finger. Den Sensor jetzt zu schliessen liesse fprintd nach dem Aufwachen abstürzen
                    let standby = self.standby_abwarten(); let _ = self.ruf(geraet, GERAET, "VerifyStop", None);
                    return if standby || self.schlaf.geschlafen() { Ausgang::Geschlafen } else if u == Urteil::Falsch { Ausgang::Falsch } else { Ausgang::Stoerung(ergebnis) };
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => return Ausgang::Stoerung("Verbindung zum Systembus verloren".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.schlaf.geschlafen() { self.standby_abwarten(); let _ = self.ruf(geraet, GERAET, "VerifyStop", None); return Ausgang::Geschlafen }
            // Steht fprintd wirklich noch bereit? Nach einem Neustart oder dem Ausstecken käme sonst nie mehr eine Meldung
            if geprueft.elapsed() >= Duration::from_secs(3) {
                geprueft = Instant::now(); if self.wartet_sensor(geraet) { still = 0; if !self.bereit { self.bereit = true; melde("bereit") } } else { still += 1 }
                if still >= 3 { let _ = self.ruf(geraet, GERAET, "VerifyStop", None); return Ausgang::Stoerung("fprintd wartet nicht mehr".into()) }
            } else if !self.bereit && self.wartet_sensor(geraet) { self.bereit = true; melde("bereit") }
        }
    }
    /// Geht der PC gerade schlafen? Dann warten, bis er wieder wach ist. Wahr: Es war so
    fn standby_abwarten(&mut self) -> bool {
        let bald = |bus: &Connection| bus.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.login1.Manager", "PreparingForSleep")).ok()
            .and_then(|m| m.body().deserialize::<zbus::zvariant::OwnedValue>().ok()).and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
        if !bald(&self.bus) { return false }
        // Bleibt der PC doch wach, nicht ewig warten
        let beginn = Instant::now(); while beginn.elapsed() < Duration::from_secs(20) && bald(&self.bus) { std::thread::sleep(Duration::from_millis(150)); }
        std::thread::sleep(Duration::from_millis(200)); self.schlaf.geschlafen(); true
    }
    fn wartet_sensor(&self, geraet: &OwnedObjectPath) -> bool {
        ["finger-needed", "finger-present"].iter().any(|n| self.bus.call_method(Some(DIENST), geraet, Some("org.freedesktop.DBus.Properties"), "Get", &(GERAET, *n)).ok()
            .and_then(|m| m.body().deserialize::<zbus::zvariant::OwnedValue>().ok()).and_then(|v| bool::try_from(v).ok()).unwrap_or(false))
    }
    /// Pause ohne Kontakt zu fprintd. Standby oder ein neu eingestecktes Gerät beenden sie, wenn `wecken` gilt. Falsch: entsperrt, Schluss
    fn ruhen(&mut self, dauer: Option<Duration>, wecken: bool) -> bool {
        let (beginn, vorher) = (Instant::now(), usb());
        loop {
            let rest = dauer.map_or(Duration::from_secs(1), |d| d.saturating_sub(beginn.elapsed())); if rest.is_zero() { return true }
            match self.kanal.recv_timeout(rest.min(Duration::from_secs(1))) { Ok(Ereignis::Entsperrt) => return false, Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_secs(1)), _ => {} }
            if wecken && (self.schlaf.geschlafen() || usb() != vorher) { return true }
        }
    }
    fn nicht_bereit(&mut self) { if std::mem::take(&mut self.bereit) { melde("warten") } }
    fn lauf(&mut self) -> bool {
        let mut pech = 0; let mut seit = Instant::now();
        loop {
            let beginn = Instant::now(); let a = self.runde();
            // Lief der Sensor eine Weile, war die letzte Störung überstanden
            if beginn.elapsed() > Duration::from_secs(20) { pech = 0 }
            match a {
                Ausgang::Erkannt => return true,
                Ausgang::Entsperrt | Ausgang::KeinFinger => return false,
                Ausgang::Geschlafen => { notiz("aufgewacht, Sensor wird neu geöffnet"); self.nicht_bereit(); (pech, seit) = (0, Instant::now()) }
                Ausgang::Falsch => { pech = 0; match self.zaehler.falsch(Instant::now()) {
                    Folge::Weiter => melde("falsch"),
                    Folge::Pause => { self.bereit = false; melde("pause"); if !self.ruhen(Some(PAUSE), false) { return false } }
                    // Nicht enden: kscreenlocker würde uns nach dem nächsten falschen Passwort mit neuem Zähler starten
                    Folge::Gesperrt => { notiz("zu viele fremde Finger, bis zum Entsperren nur noch Passwort"); self.bereit = false; melde("gesperrt"); self.ruhen(None, false); return false }
                } }
                Ausgang::Besetzt => { self.nicht_bereit(); if !self.ruhen(Some(Duration::from_secs(2)), true) { return false } }
                // Nach dem Start und dem Aufwachen meldet sich ein Sensor an USB erst nach einem Moment
                Ausgang::KeinSensor => { self.nicht_bereit(); let gleich = seit.elapsed() < Duration::from_secs(15); if !self.ruhen(gleich.then_some(Duration::from_millis(700)), true) { return false } if !gleich { seit = Instant::now() } }
                Ausgang::Stoerung(t) => { notiz(&format!("Sensor gestört: {t}")); self.nicht_bereit(); pech += 1; if !self.ruhen(Some(wartezeit(pech)), true) { return false } }
            }
        }
    }
}

/// kscreenlocker merkt sich jeden Start und holt ihn nach, sobald wir enden. Nach dem Entsperren soll das nächste Mal gleich Schluss sein.
fn zettel() -> PathBuf { PathBuf::from(format!("/run/user/{}/suissetux-finger-ende", unsafe { libc::getuid() })) }
fn sperre() -> String { let p = unsafe { libc::getppid() }; let t = std::fs::read_to_string(format!("/proc/{p}/stat")).unwrap_or_default(); format!("{p} {}", t.rsplit(')').next().and_then(|r| r.split_whitespace().nth(19)).unwrap_or("")) }

fn main() -> ExitCode {
    unsafe {
        // Mit dem Sperrbildschirm enden, was auch geschieht. Er sperrt SIGTERM, das hätten wir geerbt
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); let mut leer: libc::sigset_t = std::mem::zeroed(); libc::sigemptyset(&mut leer); libc::sigprocmask(libc::SIG_SETMASK, &leer, std::ptr::null_mut());
        if libc::getppid() == 1 || libc::getuid() == 0 { return ExitCode::FAILURE }
    }
    if std::fs::read_to_string(zettel()).is_ok_and(|t| t == sperre()) { return ExitCode::FAILURE }
    let bus = match Builder::system().map(|b| b.method_timeout(Duration::from_secs(25))).and_then(|b| b.build()) { Ok(b) => b, Err(e) => { notiz(&format!("Systembus: {e}")); return ExitCode::FAILURE } };
    let (s, kanal) = channel(); if let Err(e) = lauschen(&bus, s, sitzung(&bus)) { notiz(&format!("Systembus: {e}")); return ExitCode::FAILURE }
    let mut l = Lauf { bus, kanal, schlaf: Schlaf::neu(), zaehler: Zaehler::default(), bereit: false };
    if l.lauf() { return ExitCode::SUCCESS }
    let _ = std::fs::write(zettel(), sperre()); ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn urteile() {
        assert_eq!(urteil("verify-match", true), Urteil::Erkannt);
        for (e, f) in [("verify-match", false), ("verify-match ", true), ("", true), ("verify-disconnected", false), ("verify-disconnected", true), ("verify-unknown-error", true), ("etwas-neues", true)] { assert_eq!(urteil(e, f), Urteil::Stoerung, "{e} {f}") }
        assert_eq!(urteil("verify-no-match", true), Urteil::Falsch); for e in ["verify-retry-scan", "verify-swipe-too-short", "verify-remove-and-retry"] { assert_eq!(urteil(e, false), Urteil::Nochmal) }
    }
    #[test] fn fehler_von_fprintd() {
        let f = |n: &str| einordnen(&format!("net.reactivated.Fprint.Error.{n}"), "t".into());
        assert_eq!(f("NoSuchDevice"), Ausgang::KeinSensor); assert_eq!(f("NoEnrolledPrints"), Ausgang::KeinFinger); assert_eq!(f("AlreadyInUse"), Ausgang::Besetzt); assert_eq!(f("Internal"), Ausgang::Stoerung("t".into())); assert_eq!(einordnen("org.freedesktop.DBus.Error.UnknownObject", "t".into()), Ausgang::Stoerung("t".into()));
    }
    #[test] fn toter_sensor() {
        let g = |n: &str| OwnedObjectPath::try_from(format!("/net/reactivated/Fprint/Device/{n}")).unwrap();
        assert_eq!(uebrige(vec![g("2"), g("0"), g("10"), g("3")], &g("3")), [g("10"), g("2"), g("0")]); assert!(uebrige(vec![g("0")], &g("0")).is_empty());
    }
    #[test] fn zuerst_schnell_dann_ruhe() {
        assert!((1..ANLAEUFE).all(|n| wartezeit(n) <= Duration::from_secs(5) && wartezeit(n) >= wartezeit(n - 1))); assert_eq!(wartezeit(ANLAEUFE), RUHE); assert!(wartezeit(ANLAEUFE + 1) < Duration::from_secs(1)); assert_eq!(wartezeit(ANLAEUFE * 2), RUHE);
    }
    #[test] fn fremde_finger() {
        let t = Instant::now(); let mut z = Zaehler::default(); let s = |n: u64| t + Duration::from_secs(n);
        assert_eq!(z.falsch(t), Folge::Weiter); for _ in 0..20 { assert_eq!(z.falsch(t + Duration::from_millis(900)), Folge::Weiter) } assert_eq!(z.n, 1);
        let f: Vec<Folge> = (1..15).map(|n| z.falsch(s(n * 3))).collect(); assert_eq!(f.iter().filter(|x| **x == Folge::Pause).count(), 2); assert_eq!(f[3], Folge::Pause); assert_eq!(f[8], Folge::Pause); assert_eq!(f[13], Folge::Gesperrt); assert_eq!(z.falsch(s(100)), Folge::Gesperrt);
    }
    #[test] fn wach() { let mut s = Schlaf::neu(); assert!(!s.geschlafen()); s.0 = s.0.saturating_sub(Duration::from_secs(5)); if Schlaf::stand() > Duration::from_secs(5) { assert!(s.geschlafen()) } assert!(!s.geschlafen()); }
}
