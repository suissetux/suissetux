// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Umgebung, Sperren, Rechte und der Aufruf von apt und dpkg
use crate::Gemeinsam;
use kern::auftrag::{Grund, Schritt};
use std::{collections::HashMap, fs::File, io::Read, os::fd::AsRawFd, path::Path, process::Stdio, sync::atomic::Ordering, time::Duration};
use tokio::process::Command;
use zbus::{Connection, OwnedFd, Variant};

pub const LAUF: &str = "/run/suissetux-software";
pub const PROTOKOLL: &str = "/var/log/suissetux-software.log";

/// Fragt polkit nach dem Aufrufer (eindeutiger Busname). Die Passwortabfrage zeigt der Desktop, mit `zu` als Angabe, worum es genau geht (Datei, Pakete).
/// Solche Angaben nimmt polkit nur von Diensten des Systems an, ein Programm des Benutzers kann sie nicht fälschen.
pub async fn darf(c: &Connection, wer: &str, was: &str, zu: &str) -> bool {
    let gegenstand = ("system-bus-name", HashMap::from([("name", Variant::from(wer))]));
    let r = c.call_method(Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "CheckAuthorization", &(gegenstand, was, angaben(zu), 1u32, "")).await;
    match r {
        Ok(m) => m.body().deserialize::<(bool, bool, HashMap<String, String>)>().is_ok_and(|(ja, _, _)| ja),
        Err(e) => { eprintln!("polkit: {e}"); false }
    }
}

fn angaben(zu: &str) -> HashMap<&'static str, String> { let s: String = zu.chars().map(|c| if c.is_control() { ' ' } else { c }).take(400).collect(); if s.trim().is_empty() { HashMap::new() } else { HashMap::from([("suissetux.zu", s.trim().to_string())]) } }

/// Ist ausser diesem Benutzer noch jemand angemeldet? Der Anmeldebildschirm selbst zählt nicht. Lässt es sich nicht feststellen, gilt ja: Sonst verlöre jemand ungespeicherte Arbeit
pub async fn andere_angemeldet(c: &Connection, uid: u32) -> bool {
    type Sitzung = (String, u32, String, String, zbus::OwnedObjectPath);
    let Ok(m) = c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "ListSessions", &()).await else { return true };
    m.body().deserialize::<Vec<Sitzung>>().map_or(true, |v| v.iter().any(|s| s.1 != uid && s.1 >= 1000 && s.1 < 60000))
}
/// Solange dies lebt, fährt der PC nicht herunter und schläft nicht ein
pub async fn wachhalten(g: &Gemeinsam) -> Option<OwnedFd> {
    let c = g.verbindung.get()?;
    let r = c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "Inhibit", &("shutdown:sleep", "Sui-Software", "Software wird installiert", "block")).await;
    match r { Ok(m) => m.body().deserialize::<OwnedFd>().ok(), Err(e) => { eprintln!("Herunterfahren nicht gesperrt: {e}"); None } }
}

/// Fester Befehl mit sauberer Umgebung. Nichts davon kommt vom Aufrufer ausser geprüften Paketnamen.
pub fn befehl(prog: &str) -> Command {
    let mut c = Command::new(prog);
    c.env_clear().envs([("PATH", "/usr/sbin:/usr/bin:/sbin:/bin"), ("HOME", "/root"), ("LC_ALL", "C.UTF-8"), ("DEBIAN_FRONTEND", "noninteractive"), ("DEBCONF_NONINTERACTIVE_SEEN", "true"), ("APT_LISTCHANGES_FRONTEND", "none"), ("NEEDRESTART_MODE", "l")])
        .current_dir("/").stdin(Stdio::null()).process_group(0);
    c
}

/// Geänderte Einstellungsdateien bleiben, neue Vorgaben gelten nur für unberührte. Nichts ohne gültige Signatur, nie zurück auf Älteres.
pub const APT: &[&str] = &["-y", "-q", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "Dpkg::Use-Pty=0", "-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3", "-o", "APT::Get::AllowUnauthenticated=false", "-o", "Acquire::AllowInsecureRepositories=false", "-o", "APT::Color=0"];

pub async fn ausgabe(prog: &str, args: &[&str]) -> (bool, String) {
    match befehl(prog).args(args).output().await {
        Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
        Err(e) => (false, e.to_string()),
    }
}

use kern::apt::gesperrt;
/// Wartet, bis andere Programme (Hintergrund-Updates, Terminal) fertig sind
pub async fn sperren_abwarten(g: &Gemeinsam) -> Result<(), Grund> {
    for i in 0..3600 {
        if !gesperrt() { return Ok(()) }
        if i == 0 { g.setzen(|s| { s.schritt = Schritt::Warten; s.anteil = None; s.abbrechbar = true }).await }
        if g.abbruch.load(Ordering::SeqCst) { return Err(Grund::Abgebrochen) }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(Grund::Gesperrt)
}

/// Fortschritt aus den Statuszeilen von apt
pub fn meldung(z: &str) -> Option<(bool, String, f32)> {
    let mut f = z.splitn(4, ':');
    let laden = match f.next()? { "dlstatus" => true, "pmstatus" => false, _ => return None };
    let paket = f.next()?;
    // Fremde Architektur steht als „name:i386“ und verschiebt die Felder
    let (mut p, rest) = (f.next()?.to_string(), f.next().unwrap_or(""));
    if p.parse::<f32>().is_err() { p = rest.split(':').next()?.to_string() }
    let anteil: f32 = p.parse().ok()?;
    Some((laden, if laden { String::new() } else { kern::text::zeile(paket, 60) }, (anteil / 100.0).clamp(0.0, 1.0)))
}

/// Liest neue ganze Zeilen einer wachsenden Datei
struct Mitlesen { datei: Option<File>, rest: Vec<u8> }
impl Mitlesen {
    fn neu(p: &str) -> Self { Self { datei: File::open(p).ok(), rest: Vec::new() } }
    fn zeilen(&mut self, ende: bool) -> Vec<String> {
        if let Some(f) = &mut self.datei { let _ = f.take(32 << 20).read_to_end(&mut self.rest); }
        let mut v = Vec::new();
        while let Some(i) = self.rest.iter().position(|b| *b == b'\n') { v.push(String::from_utf8_lossy(&self.rest[..i]).into_owned()); self.rest.drain(..=i); }
        if ende && !self.rest.is_empty() { v.push(String::from_utf8_lossy(&std::mem::take(&mut self.rest)).into_owned()) }
        v
    }
}
fn anlegen(p: &str) -> std::io::Result<File> {
    let _ = std::fs::remove_file(p);
    std::fs::OpenOptions::new().append(true).create_new(true).open(p)
}

/// Lässt einen Befehl laufen und meldet den Fortschritt. Die Ausgabe geht in Dateien und nicht durch eine Leitung:
/// Endet dieser Dienst unerwartet, arbeitet apt ungestört zu Ende.
/// Der Status braucht einen eigenen Dateigriff: Mit `Status-Fd=1` nimmt apt den Paketskripten die normale Ausgabe weg.
pub async fn lauf(g: &Gemeinsam, prog: &str, args: &[&str], bereich: (f32, f32), abbrechbar: bool) -> (bool, String) {
    let (datei, status) = (format!("{LAUF}/ausgabe.log"), format!("{LAUF}/status"));
    let _ = std::fs::create_dir_all(LAUF);
    let vorbereitet = (|| { let a = anlegen(&datei)?; let b = a.try_clone()?; let s = anlegen(&status)?; rustix::io::fcntl_setfd(&s, rustix::io::FdFlags::empty())?; Ok::<_, std::io::Error>((a, b, s)) })();
    let (aus, zwei, sfd) = match vorbereitet { Ok(x) => x, Err(e) => return (false, format!("Protokoll nicht schreibbar: {e}")) };
    let mut c = befehl(prog);
    if prog == "apt-get" { c.arg("-o").arg(format!("APT::Status-Fd={}", sfd.as_raw_fd())); }
    let mut kind = match c.args(args).stdout(aus).stderr(zwei).spawn() { Ok(k) => k, Err(e) => return (false, e.to_string()) };
    drop(sfd);
    let (mut text, mut stand) = (Mitlesen::neu(&datei), Mitlesen::neu(&status));
    let (mut alles, mut gebeten) = (String::new(), false);
    g.setzen(|s| s.abbrechbar = abbrechbar).await;
    loop {
        let ende = kind.try_wait().ok().flatten();
        for z in text.zeilen(ende.is_some()) { alles.push_str(&z); alles.push('\n') }
        if let Some((_, paket, a)) = stand.zeilen(ende.is_some()).iter().filter_map(|z| meldung(z)).next_back() { g.setzen(|s| { s.anteil = Some(bereich.0 + (bereich.1 - bereich.0) * a); s.paket = paket }).await }
        if let Some(e) = ende {
            protokoll(&format!("{prog} {} ({e})\n{alles}", args.join(" ")));
            return (e.success(), alles)
        }
        if abbrechbar && !gebeten && g.abbruch.load(Ordering::SeqCst) {
            gebeten = true;
            if let Some(p) = kind.id().and_then(|p| rustix::process::Pid::from_raw(p as i32)) { let _ = rustix::process::kill_process_group(p, rustix::process::Signal::INT); }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Vollständige Ausgabe zum Nachlesen; ab 2 MB beginnt eine neue Datei, eine alte bleibt
pub fn protokoll(t: &str) {
    if std::fs::metadata(PROTOKOLL).is_ok_and(|m| m.len() > 2 << 20) { let _ = std::fs::rename(PROTOKOLL, format!("{PROTOKOLL}.1")); }
    let zeit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let zeit = chrono::DateTime::from_timestamp(zeit as i64, 0).map(|z| z.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M:%S").to_string()).unwrap_or_default();
    let datei = { use std::os::unix::fs::OpenOptionsExt; std::fs::OpenOptions::new().append(true).create(true).mode(0o640).open(PROTOKOLL) };
    if let Ok(mut f) = datei { let _ = std::io::Write::write_all(&mut f, format!("\n=== {zeit}  {t}\n").as_bytes()); }
}

pub fn frei(ort: &str) -> u64 { rustix::fs::statvfs(Path::new(ort)).map(|s| s.f_bavail * s.f_frsize).unwrap_or(u64::MAX) }
pub fn kernfassung() -> String { rustix::system::uname().release().to_string_lossy().into_owned() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statuszeilen() {
        assert_eq!(meldung("pmstatus:vlc:42.5:Installing vlc (amd64)"), Some((false, "vlc".into(), 0.425)));
        assert_eq!(meldung("dlstatus:3:10.0:Retrieving file 3 of 9 (12s remaining)"), Some((true, String::new(), 0.1)));
        assert_eq!(meldung("pmstatus:libc6:i386:50.0000:Preparing"), Some((false, "libc6".into(), 0.5)));
        assert_eq!(meldung("Setting up vlc"), None);
        assert_eq!(meldung("pmstatus:x"), None);
    }
}
