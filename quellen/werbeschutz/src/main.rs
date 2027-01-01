// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-werbeschutz: sperrt Werbung und Tracker (keine Schadseiten) über einen eigenen Abschnitt in /etc/hosts.
//!
//!   an            einschalten (Vorgabe nach der Installation)
//!   aus           ausschalten, der Abschnitt verschwindet restlos
//!   aktualisieren neuste Liste laden und eintragen
//!   stand         zeigt, was gilt; `stand --kurz` für die Einstellungen
//! Für Dienste und Paket: `holen` (nur Netz, ohne Rechte), `anwenden` (nur /etc/hosts, ohne Netz), `austragen` (Paket wird entfernt).
//!
//! Zwei Schritte, zwei Dienste: Was mit dem Internet spricht, kann das System nicht ändern, und was /etc/hosts schreibt, hat kein Netz
//! und liest die Liste nochmals selbst durch.
// SPDX-License-Identifier: GPL-3.0-or-later
mod block; mod holen; mod liste;
use holen::Abruf;
use std::{fs, io::{self, Read, Write}, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, fchown}, path::{Path, PathBuf}, process::{Command, ExitCode}, time::{SystemTime, UNIX_EPOCH}};

const DIENST: &str = "suissetux-werbeschutz.service";

#[derive(Debug)]
pub enum Abbruch { /// Kein Netz, Seite nicht erreichbar: morgen wieder
    Netz(String), Abgelehnt(String), Marken, Anderes(String) }
impl From<io::Error> for Abbruch { fn from(e: io::Error) -> Self { Abbruch::Anderes(e.to_string()) } }
impl std::fmt::Display for Abbruch {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Abbruch::Netz(e) => write!(f, "Die Liste ist gerade nicht erreichbar, die alte gilt weiter ({e})"), Abbruch::Abgelehnt(e) => write!(f, "Liste abgelehnt, die alte gilt weiter: {e}"), Abbruch::Anderes(e) => f.write_str(e),
            Abbruch::Marken => write!(f, "In /etc/hosts stimmen die Marken des Werbeschutzes nicht mehr. Nichts wurde geändert. Bitte den Abschnitt zwischen diesen beiden Zeilen von Hand entfernen, samt den Zeilen selbst:\n  {}\n  {}", block::ANFANG, block::ENDE),
        }
    }
}
impl Abbruch { fn code(&self) -> u8 { match self { Abbruch::Netz(_) => 75, Abbruch::Abgelehnt(_) => 65, Abbruch::Marken => 4, Abbruch::Anderes(_) => 1 } } }

struct Orte { hosts: PathBuf, /// Schalter und Ausnahmen des Benutzers
    konfig: PathBuf, /// Von `holen` geladen
    geladen: PathBuf, /// Kopie aus dem Paket, für die Zeit bis zum ersten Abruf
    paket: PathBuf, /// Für alle lesbarer Merker
    ablage: PathBuf, rechner: Vec<PathBuf> }
impl Orte {
    fn unter(w: &str) -> Orte { let p = |s: &str| PathBuf::from(format!("{w}{s}")); Orte { hosts: p("/etc/hosts"), konfig: p("/etc/suissetux/werbeschutz"), geladen: p("/var/lib/suissetux-werbeschutz"), paket: p("/usr/share/suissetux/werbeschutz/hosts.txt"), ablage: p("/var/lib/suissetux/werbeschutz"), rechner: vec![p("/etc/hostname"), p("/proc/sys/kernel/hostname")] } }
    fn aus(&self) -> PathBuf { self.konfig.join("aus") }
}

fn jetzt() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// Erst vollständig daneben schreiben, dann umbenennen
pub fn schreiben(p: &Path, b: &[u8]) -> io::Result<()> {
    let neu = p.with_extension("neu"); let _ = fs::remove_file(&neu); let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&neu)?; f.write_all(b)?; f.sync_all()?; fs::rename(neu, p)
}
/// Nur echte Dateien bis zur erlaubten Grösse, keine Verweise: Der Ordner gehört dem Dienst ohne Rechte
fn vorsichtig(p: &Path) -> io::Result<Vec<u8>> {
    let f = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(p)?; if !f.metadata()?.is_file() { return Err(io::Error::other("keine gewöhnliche Datei")) }
    let mut b = vec![]; f.take(liste::BYTES + 1).read_to_end(&mut b)?; if b.len() as u64 > liste::BYTES { return Err(io::Error::other("zu gross")) } Ok(b)
}

/// Inhalt und Zustand von /etc/hosts; `None`, wenn es die Datei nicht gibt
fn hosts_lesen(p: &Path) -> Result<(Vec<u8>, Option<fs::Metadata>), Abbruch> {
    match fs::symlink_metadata(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((vec![], None)), Err(e) => Err(e.into()),
        Ok(m) if !m.is_file() => Err(Abbruch::Anderes(format!("{} ist keine gewöhnliche Datei, nichts geändert", p.display()))), Ok(m) => Ok((fs::read(p)?, Some(m))),
    }
}
fn stempel(m: &Option<fs::Metadata>) -> Option<(u64, u64, i64, i64)> { m.as_ref().map(|m| (m.ino(), m.len(), m.mtime(), m.mtime_nsec())) }
/// Ersetzt die Datei in einem Zug; Rechte und Besitzer bleiben. Hat sie inzwischen jemand geändert, geschieht nichts.
fn hosts_schreiben(p: &Path, b: &[u8], alt: &Option<fs::Metadata>) -> Result<(), Abbruch> {
    let ordner = p.parent().unwrap_or(Path::new("/")); let neu = ordner.join(".hosts.suissetux-neu"); let _ = fs::remove_file(&neu);
    let tun = || -> Result<(), Abbruch> {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&neu)?; f.write_all(b)?;
        if let Some(m) = alt { let g = f.metadata()?; if (g.uid(), g.gid()) != (m.uid(), m.gid()) { fchown(&f, Some(m.uid()), Some(m.gid()))? } }
        f.set_permissions(fs::Permissions::from_mode(alt.as_ref().map_or(0o644, |m| m.mode() & 0o7777)))?; f.sync_all()?;
        if stempel(&hosts_lesen(p)?.1) != stempel(alt) { return Err(Abbruch::Anderes("/etc/hosts wurde gerade von jemand anderem geändert, bitte nochmals versuchen".into())) }
        fs::rename(&neu, p)?; fs::File::open(ordner)?.sync_all()?; Ok(())
    };
    tun().inspect_err(|_| { let _ = fs::remove_file(&neu); })
}
/// Nie zwei Änderungen zugleich
fn sperre(o: &Orte) -> io::Result<fs::File> { fs::create_dir_all(&o.ablage)?; let f = fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(o.ablage.join("sperre"))?; f.lock()?; Ok(f) }

/// Geladene Liste, sonst die aus dem Paket. Beide werden hier nochmals geprüft.
fn beste_liste(o: &Orte) -> Result<std::collections::BTreeSet<String>, Abbruch> {
    let mut warum = String::new();
    for p in [o.geladen.join("liste"), o.paket.clone()] {
        match vorsichtig(&p) { Ok(b) => { let n = liste::auslesen(&b); match liste::plausibel(n.len()) { Ok(()) => return Ok(n), Err(e) => warum = e } } Err(e) if e.kind() == io::ErrorKind::NotFound => continue, Err(e) => warum = e.to_string() }
        eprintln!("{}: {warum}", p.display());
    }
    Err(Abbruch::Abgelehnt(if warum.is_empty() { "keine Liste vorhanden".into() } else { warum }))
}
/// Abschnitt eintragen oder erneuern. Gibt die Zahl der gesperrten Namen zurück
fn eintragen(o: &Orte) -> Result<usize, Abbruch> {
    let _s = sperre(o)?; let (alt, m) = hosts_lesen(&o.hosts)?; let t = block::teilen(&alt).map_err(|_| Abbruch::Marken)?;
    let (frei, unklar) = liste::ausnahmen(&fs::read_to_string(o.konfig.join("ausnahmen")).unwrap_or_default()); for z in unklar { eprintln!("Ausnahme „{z}“ ist kein Domainname und wird übergangen") }
    let mut vergeben = t.vergeben(); vergeben.extend(o.rechner.iter().filter_map(|p| Some(fs::read_to_string(p).ok()?.trim().to_ascii_lowercase())));
    let namen = liste::sieben(beste_liste(o)?, &frei, &vergeben);
    let neu = t.mit(&namen); if neu != alt { hosts_schreiben(&o.hosts, &neu, &m)? }
    schreiben(&o.ablage.join("stand"), format!("geprueft={}\n", Abruf::lesen(&o.geladen).geprueft).as_bytes())?; Ok(namen.len())
}
fn austragen(o: &Orte) -> Result<(), Abbruch> {
    let _s = sperre(o)?; let (alt, m) = hosts_lesen(&o.hosts)?; let t = block::teilen(&alt).map_err(|_| Abbruch::Marken)?;
    if t.namen.is_some() { hosts_schreiben(&o.hosts, &t.ohne(), &m)? } Ok(())
}
fn ausschalten(o: &Orte) -> Result<(), Abbruch> { fs::create_dir_all(&o.konfig)?; schreiben(&o.aus(), b"")?; austragen(o) }
fn einschalten(o: &Orte) -> Result<usize, Abbruch> { let n = eintragen(o)?; match fs::remove_file(o.aus()) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()), _ => Ok(n) } }

/// (Zustand, gesperrte Namen, zuletzt geprüft oder 0). Geht ohne Rechte
fn stand(o: &Orte) -> Result<(&'static str, usize, u64), Abbruch> {
    let g = Abruf::lesen_stand(&o.ablage);
    Ok(match block::teilen(&hosts_lesen(&o.hosts)?.0) { Err(_) => ("kaputt", 0, g), Ok(t) => match t.namen { Some(n) => ("an", n, g), None if o.aus().exists() => ("aus", 0, g), None => ("fehlt", 0, g) } })
}
impl Abruf { fn lesen_stand(o: &Path) -> u64 { fs::read_to_string(o.join("stand")).ok().and_then(|t| t.lines().find_map(|z| z.strip_prefix("geprueft=")?.parse().ok())).unwrap_or(0) } }

fn systemctl(a: &[&str]) -> bool { Path::new("/run/systemd/system").is_dir() && Command::new("systemctl").args(a).status().is_ok_and(|s| s.success()) }
/// Beide Dienste laufen lassen und sagen, was herauskam
fn aktualisieren(o: &Orte) -> Result<String, Abbruch> {
    if o.aus().exists() { return Err(Abbruch::Anderes("Der Werbeschutz ist ausgeschaltet. Einschalten mit: suissetux-werbeschutz an".into())) }
    let vorher = jetzt(); let gut = systemctl(&["start", DIENST]); let a = Abruf::lesen(&o.geladen); let (z, n, _) = stand(o)?;
    if z == "kaputt" { return Err(Abbruch::Marken) } if !gut { return Err(Abbruch::Anderes(format!("Das hat nicht geklappt, mehr dazu: journalctl -u {DIENST}"))) }
    match a.ergebnis.as_str() { _ if a.versuch < vorher => Err(Abbruch::Netz("der Abruf ist nicht gelaufen".into())), "neu" => Ok(format!("Neue Liste eingetragen, {n} Namen gesperrt")), "gleich" => Ok(format!("Schon auf dem neusten Stand, {n} Namen gesperrt")), "abgelehnt" => Err(Abbruch::Abgelehnt("sie sieht nicht wie eine Sperrliste aus".into())), _ => Err(Abbruch::Netz("keine Verbindung".into())) }
}
fn zeigen(o: &Orte) -> Result<String, Abbruch> {
    let (z, n, g) = stand(o)?; let zeit = || Command::new("date").args(["-d", &format!("@{g}"), "+%d.%m.%Y %H:%M"]).output().ok().map(|a| String::from_utf8_lossy(&a.stdout).trim().to_string()).unwrap_or_default();
    let wann = if g == 0 { "noch nie, es gilt die mitgelieferte Liste".into() } else { zeit() };
    match z { "kaputt" => Err(Abbruch::Marken), "an" => Ok(format!("Werbeschutz: an\nGesperrte Namen: {n}\nZuletzt aktualisiert: {wann}")), "aus" => Ok("Werbeschutz: aus".into()), _ => Ok("Werbeschutz: an, aber noch nicht eingetragen. Nachholen mit: suissetux-werbeschutz an".into()) }
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(String::as_str).collect(); let o = Orte::unter("");
    let root = fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0);
    if !root && matches!(a[..], ["an" | "aus" | "aktualisieren" | "anwenden" | "austragen"]) { eprintln!("suissetux-werbeschutz: Dafür braucht es Verwalterrechte, zum Beispiel: sudo suissetux-werbeschutz {}", a[0]); return ExitCode::from(2) }
    let r = match a[..] {
        // Die neuste Liste kommt im Hintergrund nach
        ["an"] => einschalten(&o).map(|n| { systemctl(&["start", "--no-block", DIENST]); format!("Werbeschutz ist an, {n} Namen gesperrt") }),
        ["aus"] => ausschalten(&o).map(|()| "Werbeschutz ist aus".into()),
        ["aktualisieren"] => aktualisieren(&o), ["stand"] => zeigen(&o), ["stand", "--kurz"] => stand(&o).map(|(z, n, g)| format!("{z} {n} {g}")),
        ["holen"] => holen::holen(&o.geladen, jetzt()), ["austragen"] => austragen(&o).map(|()| "Abschnitt entfernt".into()),
        ["anwenden"] => if o.aus().exists() { Ok("ausgeschaltet, nichts zu tun".into()) } else { eintragen(&o).map(|n| format!("{n} Namen gesperrt")) },
        _ => { eprintln!("Aufruf: suissetux-werbeschutz an | aus | aktualisieren | stand"); return ExitCode::from(2) }
    };
    match r { Ok(s) => { println!("{s}"); ExitCode::SUCCESS } Err(e) => { eprintln!("suissetux-werbeschutz: {e}"); ExitCode::from(e.code()) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("suissetux-werbeschutz-test/{n}")); let _ = fs::remove_dir_all(&o); fs::create_dir_all(&o).unwrap(); o }
    const HOSTS: &str = "127.0.0.1 localhost\n127.0.1.1 pc.example.com\n10.0.0.2 a7.example.com\n";
    fn liste(n: usize) -> String { (0..n).map(|i| format!("127.0.0.1 a{i}.example.com\n")).collect::<String>() + "127.0.0.1 pc.example.com\n127.0.0.1 archive.ubuntu.com\n6.6.6.6 ebanking.example.ch\n" }
    fn aufbau(n: &str) -> Orte {
        let w = ordner(n); let o = Orte::unter(w.to_str().unwrap()); for p in [&o.konfig, &o.geladen, &o.ablage, &o.paket.parent().unwrap().to_path_buf()] { fs::create_dir_all(p).unwrap() }
        fs::write(&o.hosts, HOSTS).unwrap(); fs::write(&o.paket, liste(1200)).unwrap(); fs::write(&o.rechner[0], "PC\n").unwrap(); o
    }
    fn text(o: &Orte) -> String { fs::read_to_string(&o.hosts).unwrap() }

    #[test] fn an_und_aus() {
        let o = aufbau("anaus"); fs::set_permissions(&o.hosts, fs::Permissions::from_mode(0o640)).unwrap(); assert_eq!(stand(&o).unwrap().0, "fehlt");
        // a7 hat der Benutzer selbst vergeben, pc und ubuntu.com sind geschützt
        assert_eq!(einschalten(&o).unwrap(), 1199); let t = text(&o); assert!(t.starts_with(HOSTS) && t.contains("\n0.0.0.0 a8.example.com\n") && !t.contains("6.6.6.6") && !t.contains("ebanking") && !t.contains("ubuntu") && !t.contains("0.0.0.0 a7.") && !t.contains("0.0.0.0 pc."));
        assert_eq!(stand(&o).unwrap(), ("an", 1199, 0)); let m = fs::metadata(&o.hosts).unwrap(); assert_eq!(m.mode() & 0o777, 0o640);
        // Ohne Änderung wird die Datei nicht angefasst
        einschalten(&o).unwrap(); assert_eq!(fs::metadata(&o.hosts).unwrap().ino(), m.ino());
        ausschalten(&o).unwrap(); assert_eq!(text(&o), HOSTS); assert_eq!(stand(&o).unwrap().0, "aus"); assert_eq!(fs::metadata(&o.hosts).unwrap().mode() & 0o777, 0o640); ausschalten(&o).unwrap();
        einschalten(&o).unwrap(); assert!(!o.aus().exists()); austragen(&o).unwrap(); assert_eq!((text(&o).as_str(), stand(&o).unwrap().0), (HOSTS, "fehlt")); assert_eq!(fs::read_dir(o.hosts.parent().unwrap()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with('.')).count(), 0);
    }
    #[test] fn geladene_liste_geht_vor() {
        let o = aufbau("vor"); fs::write(o.geladen.join("liste"), liste(3000)).unwrap(); fs::write(o.geladen.join("abruf"), "versuch=9\ngeprueft=7\n").unwrap(); assert_eq!(eintragen(&o).unwrap(), 2999); assert_eq!(stand(&o).unwrap().2, 7);
        // Unbrauchbar, zu gross oder ein Verweis: Es gilt die Liste aus dem Paket
        for b in ["", "127.0.0.1 a.example.com\n", &"127.0.0.1 a.example.com\n".repeat(300_000)] { fs::write(o.geladen.join("liste"), b).unwrap(); assert_eq!(eintragen(&o).unwrap(), 1199) }
        fs::remove_file(o.geladen.join("liste")).unwrap(); fs::write(o.hosts.with_file_name("fremd"), liste(3000)).unwrap(); std::os::unix::fs::symlink(o.hosts.with_file_name("fremd"), o.geladen.join("liste")).unwrap(); assert_eq!(eintragen(&o).unwrap(), 1199);
        // Gar keine brauchbare Liste: Der alte Abschnitt bleibt
        fs::remove_file(o.geladen.join("liste")).unwrap(); fs::remove_file(&o.paket).unwrap(); let alt = text(&o); assert!(matches!(eintragen(&o), Err(Abbruch::Abgelehnt(_)))); assert_eq!(text(&o), alt);
    }
    #[test] fn ausnahmen_wirken() { let o = aufbau("ausnahmen"); fs::write(o.konfig.join("ausnahmen"), "# x\na9.example.com\n").unwrap(); assert_eq!(eintragen(&o).unwrap(), 1198); assert!(!text(&o).contains("a9.example.com")); fs::write(o.konfig.join("ausnahmen"), "example.com\n").unwrap(); assert_eq!(eintragen(&o).unwrap(), 0) }
    #[test] fn kaputter_abschnitt_bleibt_stehen() {
        let o = aufbau("kaputt"); eintragen(&o).unwrap(); let t = text(&o).replace(block::ENDE, ""); fs::write(&o.hosts, &t).unwrap();
        assert!(matches!(einschalten(&o), Err(Abbruch::Marken))); assert!(matches!(ausschalten(&o), Err(Abbruch::Marken))); assert!(matches!(austragen(&o), Err(Abbruch::Marken))); assert_eq!(text(&o), t); assert_eq!(stand(&o).unwrap().0, "kaputt");
    }
    #[test] fn verweis_und_fehlende_datei() {
        let o = aufbau("verweis"); let ziel = o.hosts.with_file_name("ziel"); fs::rename(&o.hosts, &ziel).unwrap(); assert_eq!(eintragen(&o).unwrap(), 1201); austragen(&o).unwrap(); assert_eq!(text(&o), "");
        fs::remove_file(&o.hosts).unwrap(); std::os::unix::fs::symlink(&ziel, &o.hosts).unwrap(); assert!(eintragen(&o).is_err()); assert_eq!(fs::read_to_string(&ziel).unwrap(), HOSTS); assert!(fs::symlink_metadata(&o.hosts).unwrap().is_symlink());
    }
    #[test] fn gleichzeitige_aenderung() { let o = aufbau("zugleich"); let (_, m) = hosts_lesen(&o.hosts).unwrap(); fs::write(&o.hosts, "neu vom Benutzer\n").unwrap(); assert!(hosts_schreiben(&o.hosts, b"x", &m).is_err()); assert_eq!(text(&o), "neu vom Benutzer\n") }
}
