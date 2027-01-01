// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Der Teil, der root braucht: Zahl der AppArmor-Profile, wer den Kernel beim Öffnen von Dateien warten lässt, und das Alter
//! der Virenlisten in Ordnern, die nur root sieht. Liest nur und nimmt keine Angaben entgegen.
use crate::{Wurzel, liste::{Liste, Listenart, Listenort}, sauber};
use serde::{Deserialize, Serialize};
use std::{io::{BufRead, BufReader, ErrorKind, Read}, path::Path, time::UNIX_EPOCH};

const HOECHSTENS: usize = 32;
/// Ein Programm, das dem Kernel über fanotify beim Öffnen von Dateien zusieht
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bus", derive(zbus::zvariant::Type))]
pub struct Beobachter {
    pub pfad: String, /// Dienst von systemd; leer, wenn von Hand gestartet
    pub dienst: String, /// Der Kernel wartet auf seine Antwort, bevor sich eine Datei öffnet
    pub haelt_an: bool, /// Überwacht ein ganzes Laufwerk, nicht nur einzelne Ordner
    pub laufwerk: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bus", derive(zbus::zvariant::Type))]
pub struct Roh {
    /// Profile, die durchgesetzt werden, und solche, die nur melden. Namen gibt es hier nicht
    pub durchgesetzt: u32, pub nur_melden: u32, /// Die Liste der Profile liess sich lesen
    pub profile_gelesen: bool, /// AppArmor steht als Ganzes auf „nur melden“
    pub alles_nur_melden: bool, pub beobachter: Vec<Beobachter>, /// Jeder Prozess des Systems liess sich ansehen
    pub alle_gesehen: bool, /// Kennung und Stand der Virenliste in Sekunden seit 1970
    pub listen: Vec<(String, i64)>,
}
pub fn alles(w: &Wurzel, l: &Liste, jetzt: i64) -> Roh {
    let mut r = Roh { alles_nur_melden: w.text("/sys/module/apparmor/parameters/mode", 64).is_some_and(|t| t.trim() == "complain"), ..Default::default() };
    if let Ok(f) = std::fs::File::open(w.p("/sys/kernel/security/apparmor/profiles")) { let (d, m, ganz) = profile(BufReader::new(f.take(8 << 20))); (r.durchgesetzt, r.nur_melden, r.profile_gelesen) = (d, m, ganz) }
    (r.beobachter, r.alle_gesehen) = beobachter(w); r.listen = listen(w, l, jetzt); r
}
/// Zeilen wie „firefox (enforce)“; der Name darf Leerzeichen und Klammern enthalten. „unconfined“ schützt nicht und zählt nicht
pub fn profile(r: impl BufRead) -> (u32, u32, bool) {
    let (mut d, mut m) = (0u32, 0u32);
    for z in r.split(b'\n') { let Ok(z) = z else { return (d, m, false) }; let z = z.trim_ascii_end(); if [&b"(enforce)"[..], b"(kill)", b"(prompt)"].iter().any(|e| z.ends_with(e)) { d = d.saturating_add(1) } else if z.ends_with(b"(complain)") { m = m.saturating_add(1) } } (d, m, true)
}

const HAELT_AN: u64 = 0x1_0000 | 0x2_0000 | 0x4_0000; // FAN_OPEN_PERM, FAN_ACCESS_PERM, FAN_OPEN_EXEC_PERM
const SIEHT_ZU: u64 = 0x1 | 0x2 | 0x8 | 0x10 | 0x20 | 0x1000; // lesen, schreiben, schliessen, öffnen, ausführen
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marken { pub haelt_an: bool, pub sieht_zu: bool, pub laufwerk: bool }
/// Inhalt von `/proc/<pid>/fdinfo/<fd>` einer fanotify-Gruppe. Ohne Marken überwacht sie nichts
pub fn marken(r: impl BufRead) -> Marken {
    let mut m = Marken::default();
    for z in r.lines() { let Ok(z) = z else { break }; let Some(z) = z.strip_prefix("fanotify ") else { continue }; let Some(maske) = z.split(' ').find_map(|w| w.strip_prefix("mask:")).and_then(|w| u64::from_str_radix(w, 16).ok()) else { continue };
        let (h, s) = (maske & HAELT_AN != 0, maske & SIEHT_ZU != 0); if !h && !s { continue } let ganz = z.starts_with("mnt_id:") || z.starts_with("sdev:");
        // Was anhält, zählt mehr: Nur dessen Umfang ist dann wichtig
        if h && !m.haelt_an { m.laufwerk = false } if h || !m.haelt_an { m.laufwerk |= ganz } m.haelt_an |= h; m.sieht_zu |= s;
        if m.haelt_an && m.laufwerk { break } } m
}
/// `false`: Mindestens ein Prozess des Systems liess sich nicht ansehen
fn beobachter(w: &Wurzel) -> (Vec<Beobachter>, bool) {
    let (mut aus, mut ganz): (Vec<Beobachter>, bool) = (vec![], true); let Ok(v) = std::fs::read_dir(w.p("/proc")) else { return (aus, false) };
    for e in v.flatten() {
        let n = e.file_name(); if !n.to_str().is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) { continue } let p = e.path();
        // Programme eines angemeldeten Benutzers dürfen Dateien gar nicht anhalten (dazu braucht es root): nicht hinsehen
        let gruppe = crate::lesen(&p.join("cgroup"), 4096).unwrap_or_default(); if gruppe.starts_with("0::/user.slice/") && crate::lesen(&p.join("status"), 4096).and_then(|t| benutzer(&t)).is_none_or(|u| u != 0) { continue }
        // Ein Prozess, der inzwischen fertig ist, fehlt zu Recht
        let fds = match std::fs::read_dir(p.join("fd")) { Ok(v) => v, Err(e) => { ganz &= weg(&e); continue } }; let mut m = Marken::default();
        for f in fds { let f = match f { Ok(f) => f, Err(e) => { ganz &= weg(&e); break } }; match std::fs::read_link(f.path()) { Ok(z) if z.as_os_str() == "anon_inode:[fanotify]" => {} Ok(_) => continue, Err(e) => { ganz &= weg(&e); continue } }
            match std::fs::File::open(p.join("fdinfo").join(f.file_name())) { Ok(d) => { let n = marken(BufReader::new(d.take(16 << 20))); if n.haelt_an && !m.haelt_an { m = n } else if n.haelt_an == m.haelt_an { m.laufwerk |= n.laufwerk; m.sieht_zu |= n.sieht_zu } } Err(e) => ganz &= weg(&e) } }
        if !m.haelt_an && !m.sieht_zu { continue }
        let b = Beobachter { pfad: std::fs::read_link(p.join("exe")).map(|x| programmpfad(&x)).unwrap_or_default(), dienst: dienst(&gruppe), haelt_an: m.haelt_an, laufwerk: m.laufwerk };
        // Gleiches Programm in mehreren Prozessen: einmal genügt
        match aus.iter_mut().find(|x| x.pfad == b.pfad && x.dienst == b.dienst && x.haelt_an == b.haelt_an) { Some(x) => x.laufwerk |= b.laufwerk, None => aus.push(b) }
    }
    aus.sort_by(|a, b| b.haelt_an.cmp(&a.haelt_an).then_with(|| a.pfad.cmp(&b.pfad))); aus.truncate(HOECHSTENS); (aus, ganz)
}
fn weg(e: &std::io::Error) -> bool { e.kind() == ErrorKind::NotFound || e.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error()) }
/// Wirksame Nummer des Benutzers aus `/proc/<pid>/status`
fn benutzer(t: &str) -> Option<u32> { t.lines().find_map(|z| z.strip_prefix("Uid:"))?.split_whitespace().nth(1)?.parse().ok() }
/// Nur ein gewöhnlicher Pfad; nach einem Update des Programms hängt der Kernel „ (deleted)“ an
fn programmpfad(p: &Path) -> String { let s = p.to_str().unwrap_or(""); let s = s.strip_suffix(" (deleted)").unwrap_or(s); if s.starts_with('/') && s.len() <= 512 && sauber(s, 512) == s { s.into() } else { String::new() } }
/// Dienst des Systems aus `/proc/<pid>/cgroup`, zum Beispiel „0::/system.slice/clamav-clamonacc.service“
fn dienst(t: &str) -> String { t.lines().find_map(|z| z.strip_prefix("0::/system.slice/")).and_then(|z| z.split('/').find(|t| t.ends_with(".service"))).filter(|s| crate::liste::dienstname(s)).unwrap_or("").into() }

/// Stand der Virenlisten; was nicht lesbar ist, fehlt
pub fn listen(w: &Wurzel, l: &Liste, jetzt: i64) -> Vec<(String, i64)> {
    // Eine Zeit in der Zukunft sagt nichts aus
    l.programme.iter().filter_map(|e| Some((e.kennung.clone(), e.listen.iter().filter_map(|o| zeit(w, o)).filter(|t| (1..=jetzt + 86_400).contains(t)).max()?))).collect()
}
fn zeit(w: &Wurzel, o: &Listenort) -> Option<i64> {
    let p = w.p(&o.ort);
    match o.art {
        Listenart::Clamav => { let mut b = [0u8; 512]; let mut f = std::fs::File::open(p).ok()?; f.read_exact(&mut b).ok()?; clamav(&b) }
        Listenart::Neueste => { let aend = |m: std::fs::Metadata| m.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs() as i64); let m = std::fs::metadata(&p).ok()?; if m.is_file() { return aend(m) }
            // Nur dieser Ordner, nicht tiefer; die Zeit des Ordners selbst ändert sich auch durch anderes
            std::fs::read_dir(p).ok()?.take(4096).flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).filter_map(aend).max() }
    }
}
/// Kopf einer Virenliste von ClamAV: „ClamAV-VDB:17 Dec 2026 08-24 +0000:27873:…“
pub fn clamav(b: &[u8]) -> Option<i64> {
    let t = std::str::from_utf8(b.get(..64)?).ok()?.strip_prefix("ClamAV-VDB:")?.split(':').next()?; let v: Vec<&str> = t.split_whitespace().collect(); let [tag, monat, jahr, uhr, zone] = v[..] else { return None };
    let (h, m) = uhr.split_once('-')?; let z = |s: &str| if s.bytes().all(|b| b.is_ascii_digit()) { s.parse::<i64>().ok() } else { None }; let (tag, jahr, h, m) = (z(tag)?, z(jahr)?, z(h)?, z(m)?);
    let monat = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|x| *x == monat)? as i64 + 1; if !(1..=31).contains(&tag) || !(2000..=2200).contains(&jahr) || h > 23 || m > 59 { return None }
    let (vor, zone) = (if zone.starts_with('-') { -1 } else { 1 }, z(zone.get(1..)?).filter(|z| *z <= 1400)?);
    // Tage seit 1970 im gregorianischen Kalender (Jahr beginnt dabei im März)
    let (j, mo) = if monat <= 2 { (jahr - 1, monat + 9) } else { (jahr, monat - 3) }; let (aera, jj) = (j / 400, j % 400); let tage = aera * 146_097 + jj * 365 + jj / 4 - jj / 100 + (153 * mo + 2) / 5 + tag - 1 - 719_468;
    Some(tage * 86_400 + h * 3600 + m * 60 - vor * (zone / 100 * 3600 + zone % 100 * 60))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn profilliste() {
        assert_eq!(profile(&b"firefox (enforce)\n/usr/bin/man (x) (enforce)\nsteam (unconfined)\n alt (complain)\nx (kill)\nsnap.a (prompt)\n"[..]), (4, 1, true)); assert_eq!(profile(&b""[..]), (0, 0, true)); assert_eq!(profile(&b"enforce\n(enforce) x\n"[..]), (0, 0, true));
    }
    #[test] fn fanotify_marken() {
        let m = |t: &str| { let m = marken(t.as_bytes()); (m.haelt_an, m.sieht_zu, m.laufwerk) }; let kopf = "pos:\t0\nflags:\t02004002\nmnt_id:\t16\nino:\t1057\nfanotify flags:4 event-flags:8000\n";
        assert_eq!(m(kopf), (false, false, false));
        assert_eq!(m(&format!("{kopf}fanotify mnt_id:1d mflags:0 mask:10000 ignored_mask:0\n")), (true, false, true));
        assert_eq!(m(&format!("{kopf}fanotify ino:2a sdev:fd00001 mflags:0 mask:58010000 ignored_mask:0 fhandle-bytes:8 fhandle-type:1 f_handle:2a\n")), (true, false, false));
        assert_eq!(m(&format!("{kopf}fanotify sdev:fd00001 mflags:100 mask:28 ignored_mask:10000\n")), (false, true, true));
        // Zusehen am ganzen Laufwerk, anhalten nur in einem Ordner
        assert_eq!(m(&format!("{kopf}fanotify sdev:1 mflags:0 mask:20 ignored_mask:0\nfanotify ino:2 sdev:1 mflags:0 mask:10000 ignored_mask:0\n")), (true, true, false));
        // Nur neue und gelöschte Namen (Dateisuche), kaputte Zeilen
        assert_eq!(m(&format!("{kopf}fanotify sdev:1 mflags:0 mask:400003c0 ignored_mask:0\nfanotify mask:zz\nfanotify \n")), (false, false, false));
    }
    #[test] fn dienst_aus_gruppe() { for (t, d) in [("0::/system.slice/clamav-clamonacc.service\n", "clamav-clamonacc.service"), ("0::/system.slice/a.service/kind\n", "a.service"), ("0::/user.slice/user-1000.slice/user@1000.service/app.slice/x.service", ""), ("0::/", ""), ("0::/system.slice/b\u{202e}.service", "")] { assert_eq!(dienst(t), d, "{t}") } }
    #[test] fn benutzernummer() { assert_eq!(benutzer("Name:\tx\nUid:\t1000\t0\t0\t0\nGid:\t1\n"), Some(0)); assert_eq!(benutzer("Name:\tx\n"), None); }
    #[test] fn pfade() { for (p, s) in [("/usr/sbin/clamonacc", "/usr/sbin/clamonacc"), ("/opt/a b/x (deleted)", "/opt/a b/x"), ("/x\n/y", ""), ("a", "")] { assert_eq!(programmpfad(Path::new(p)), s) } }
    #[test] fn kopf_von_clamav() {
        let k = |t: &str| { let mut b = t.as_bytes().to_vec(); b.resize(512, b' '); clamav(&b) };
        assert_eq!(k("ClamAV-VDB:17 Dec 2026 08-24 +0000:27873:1:90:x"), Some(1_797_495_840)); assert_eq!(k("ClamAV-VDB:29 Feb 2024 00-00 -0430:1"), Some(1_709_164_800 + 16_200)); assert_eq!(k("ClamAV-VDB:01 Jan 1970 00-00 +0000:1"), None);
        for t in ["", "ClamAV-VDB:", "ClamAV-VDB:99 Dec 2026 08-24 +0000:1", "ClamAV-VDB:17 Dez 2026 08-24 +0000:1", "ClamAV-VDB:17 Dec 2026 08-24 x:1", "ClamAV-VDB:17 Dec 2026 08-24 é0000:1"] { assert_eq!(k(t), None, "{t}") } assert_eq!(clamav(b"ClamAV"), None);
    }
}
