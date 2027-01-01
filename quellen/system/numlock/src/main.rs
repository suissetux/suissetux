// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! numlock: Ziffernblock vom Startbild bis zur Sitzung ein- oder ausschalten (gleich nach dem Bootmenü an).
//!
//!   stand         gibt „an“ oder „aus“ aus (ohne Rechte)
//!   an | aus      ändert es für Start, Anmeldung und neue Benutzer (root, aus den Einstellungen über pkexec)
//!   einrichten    beim ersten Start: legt die Vorgabe fest, wenn noch niemand gewählt hat (root)
//!   sitzung       vor KWin: übernimmt die Vorgabe, wenn der Benutzer keine eigene hat
//!   start         im Startabbild: schaltet Numlock ein, bevor das Passwort getippt wird, und prüft, ob es wirkt
//!
//! Vorgabe: an, ausser auf tragbaren PCs. Dort liegt der Ziffernblock oft auf den Buchstaben; aus „u“ würde „4“, und das Laufwerkspasswort
//! stimmte nicht mehr. Wer einen echten Ziffernblock hat, schaltet es in den Einstellungen ein.
//! Der Start kennt die Wahl aus der Umgebung von GRUB (/boot/grub/grubenv), dafür muss kein Startabbild neu entstehen.
//! Jeder Fehler endet still: Numlock ist nie ein Grund, dass etwas nicht startet.  SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io::{Read, Write}, os::{fd::AsRawFd, unix::fs::{MetadataExt, OpenOptionsExt, lchown}}, path::Path, process::{Command, ExitCode, Stdio}, thread::sleep, time::{Duration, Instant}};

const WAHL: &str = "/etc/suissetux/numlock"; const GRUBENV: &str = "/boot/grub/grubenv"; const MARKE: &str = "suissetux.numlock=";
const SDDM: &str = "/var/lib/sddm";

fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
/// Bauformen nach SMBIOS: Laptop, Notebook, Handgerät, Tablet, Convertible, Detachable …
fn tragbar(bauform: &str) -> bool { matches!(bauform, "8" | "9" | "10" | "11" | "14" | "30" | "31" | "32") }
fn vorgabe() -> bool { !tragbar(&text("/sys/class/dmi/id/chassis_type")) }
fn wahl(t: &str) -> Option<bool> { match t { "an" => Some(true), "aus" => Some(false), _ => None } }
fn stand() -> bool { wahl(&text(WAHL)).unwrap_or_else(vorgabe) }
/// `suissetux.numlock=0|1` von der Kernelzeile, das letzte zählt
fn aus_zeile(z: &str) -> Option<bool> { z.split_whitespace().filter_map(|w| w.strip_prefix(MARKE)).next_back().and_then(|w| match w { "1" => Some(true), "0" => Some(false), _ => None }) }

// ---------------------------------------------------------------------- KDE-Datei
/// Setzt `[Keyboard] NumLock` und lässt alles andere stehen. KDE: 0 = an, 1 = aus
fn kde(t: &str, an: bool) -> String {
    let neu = format!("NumLock={}", if an { 0 } else { 1 }); let (mut aus, mut drin, mut fertig) = (Vec::<String>::new(), false, false);
    for z in t.lines() {
        let k = z.trim(); if k.starts_with('[') { if drin && !fertig { let i = aus.iter().rposition(|z| !z.trim().is_empty()).map_or(aus.len(), |i| i + 1); aus.insert(i, neu.clone()); fertig = true } drin = k == "[Keyboard]" }
        else if drin && k.split_once('=').is_some_and(|(k, _)| k.trim() == "NumLock") { if !fertig { aus.push(neu.clone()); fertig = true } continue }
        aus.push(z.into());
    }
    if !fertig { if !drin { if aus.last().is_some_and(|z| !z.is_empty()) { aus.push(String::new()) } aus.push("[Keyboard]".into()) } aus.push(neu) }
    aus.join("\n") + "\n"
}
fn kde_gewaehlt(t: &str) -> bool { let mut drin = false; t.lines().any(|z| { let z = z.trim(); if z.starts_with('[') { drin = z == "[Keyboard]" } drin && z.split_once('=').is_some_and(|(k, _)| k.trim() == "NumLock") }) }
/// Daneben schreiben und umbenennen: nie eine halbe Datei. Verweise werden nicht verfolgt
fn schreiben(p: &Path, t: &str, wem: Option<(u32, u32)>) -> std::io::Result<()> {
    let neu = p.with_extension(format!("neu{}", std::process::id())); let _ = fs::remove_file(&neu);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(&neu)?; f.write_all(t.as_bytes())?; f.sync_all()?;
    if let Some((u, g)) = wem { lchown(&neu, Some(u), Some(g))? } fs::rename(&neu, p)
}
/// Echter Ordner dieses Kontos oder von root, als offener Griff: Wird er danach gegen einen Verweis getauscht, bleibt der Griff beim geprüften Ordner
fn ordner(p: &Path, wem: u32) -> Option<fs::File> {
    let f = fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(p).ok()?; f.metadata().is_ok_and(|m| m.uid() == wem || m.uid() == 0).then_some(f)
}
/// Kleine gewöhnliche Datei dieses Kontos. Verweise, Leitungen und Dateien anderer (etwa ein harter Verweis auf eine geschützte) zählen als leer
fn eigene(p: &Path, wem: u32) -> String {
    let mut t = String::new(); let Ok(f) = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(p) else { return t };
    if !f.metadata().is_ok_and(|m| m.is_file() && m.uid() == wem && m.nlink() == 1 && m.len() < 65_536) || f.take(65_536).read_to_string(&mut t).is_err() { return String::new() } t
}
fn anmeldung(an: bool) { let _ = anmeldung_in(Path::new(SDDM), an); }
/// Der Ordner gehört dem Konto sddm; es könnte dort jederzeit einen Verweis hinlegen. Darum läuft alles über geprüfte Griffe
fn anmeldung_in(sddm: &Path, an: bool) -> Option<()> {
    let m = fs::symlink_metadata(sddm).ok()?; let wem = (m.uid(), m.gid()); let h = ordner(sddm, wem.0)?; let o = Path::new("/proc/self/fd").join(h.as_raw_fd().to_string()).join(".config");
    if fs::create_dir(&o).is_ok() { lchown(&o, Some(wem.0), Some(wem.1)).ok()? }
    let k = ordner(&o, wem.0)?; let p = Path::new("/proc/self/fd").join(k.as_raw_fd().to_string()).join("kcminputrc");
    schreiben(&p, &kde(&eigene(&p, wem.0), an), Some(wem)).ok()
}
fn setzen(an: bool) -> std::io::Result<()> {
    fs::create_dir_all("/etc/suissetux")?; schreiben(Path::new(WAHL), if an { "an\n" } else { "aus\n" }, None)?; anmeldung(an);
    if Path::new(GRUBENV).exists() {
        let s = Command::new("grub-editenv").args([GRUBENV, "set", &format!("suissetux_numlock={}", an as u8)]).stdin(Stdio::null()).status()?;
        if !s.success() { return Err(std::io::Error::other("grub-editenv")) }
    } Ok(())
}
fn sitzung() {
    let o = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config"))); let Some(o) = o else { return };
    let p = o.join("kcminputrc"); let alt = match fs::read_to_string(&p) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(_) => return };
    if !kde_gewaehlt(&alt) { let _ = fs::create_dir_all(&o); let _ = schreiben(&p, &kde(&alt, stand()), None); }
}

// ---------------------------------------------------------------------- Startabbild
const KEY_NUMLOCK: u16 = 69; const LED_NUML: u16 = 0; const EV_SYN: u16 = 0; const EV_KEY: u16 = 1;
/// Setzt Anzeige und Vorgabe der Textkonsole (Bits 0 bis 2 jetzt, 4 bis 6 Vorgabe); Bit 1 ist Numlock
const KDSKBLED: libc::c_ulong = 0x4B65; const NUM: libc::c_ulong = 0x22;
/// Was die Textkonsole an den Lämpchen zeigt: 0 = keines leuchtet, gleich was gilt; ab 8 wieder das, was gilt
const KDSETLED: libc::c_ulong = 0x4B32; const DUNKEL: libc::c_ulong = 0; const ECHT: libc::c_ulong = 8;
/// EVIOCGLED für 8 Bytes
const EVIOCGLED: libc::c_ulong = 2 << 30 | 8 << 16 | (b'E' as libc::c_ulong) << 8 | 0x19;
/// Bit in einer Liste wie „120013 0 0 10000 …“ aus /sys, das niederste Wort steht hinten
fn bit(liste: &str, n: u16) -> bool { liste.split_whitespace().rev().nth(n as usize / 64).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (n % 64) & 1 == 1) }
/// Tastaturen mit Ziffernblock und Lämpchen, die Plymouth geöffnet hat
fn tastaturen() -> Vec<String> {
    let mut v = vec![];
    for p in fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| text(p.path().join("comm")) == "plymouthd") {
        for f in fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten().filter_map(|f| fs::read_link(f.path()).ok()) {
            let Some(n) = f.to_str().and_then(|f| f.strip_prefix("/dev/input/")).filter(|n| n.starts_with("event")) else { continue }; let k = format!("/sys/class/input/{n}/device/capabilities");
            if bit(&text(format!("{k}/key")), KEY_NUMLOCK) && bit(&text(format!("{k}/led")), LED_NUML) { v.push(f.to_string_lossy().into_owned()) }
        }
    } v
}
fn leuchtet(f: &fs::File) -> bool { let mut b = [0u8; 8]; unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGLED, b.as_mut_ptr()) >= 0 && b[0] & 1 << LED_NUML != 0 } }
/// Ein Druck auf Numlock, als käme er von dieser Tastatur. Plymouth gibt den Zustand allen anderen weiter
fn druecken(f: &mut fs::File) -> std::io::Result<()> {
    for w in [1, 0] {
        let mut b = Vec::new(); for (t, c, w) in [(EV_KEY, KEY_NUMLOCK, w), (EV_SYN, 0, 0)] { let e = libc::input_event { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, type_: t, code: c, value: w }; b.extend_from_slice(unsafe { std::slice::from_raw_parts((&raw const e).cast::<u8>(), size_of::<libc::input_event>()) }) }
        f.write_all(&b)?; sleep(Duration::from_millis(20))
    } Ok(())
}
fn konsolen(lampe: libc::c_ulong) { for n in 1..=6 { if let Ok(f) = fs::File::open(format!("/dev/tty{n}")) { unsafe { libc::ioctl(f.as_raw_fd(), KDSKBLED, NUM); libc::ioctl(f.as_raw_fd(), KDSETLED, lampe); } } } }
/// Drückt, bis Plymouth „an“ bestätigt. Ein Druck kann verloren gehen, solange Plymouth die Tastatur noch einrichtet, und Numlock könnte schon an sein
fn einschalten(f: &mut fs::File, versuche: usize) -> std::io::Result<Option<usize>> {
    for n in 1..=versuche { druecken(f)?; for _ in 0..12 { sleep(Duration::from_millis(10)); if leuchtet(f) { return Ok(Some(n)) } } } Ok(None)
}
fn start() {
    if !aus_zeile(&text("/proc/cmdline")).unwrap_or_else(vorgabe) { return }
    // Das Lämpchen schalten sonst zwei: die Textkonsole und Plymouth. Ab hier schweigt die Konsole, und es zeigt genau den Zustand von Plymouth
    konsolen(DUNKEL); let ab = Instant::now(); sleep(Duration::from_millis(20));
    // Tastaturen am USB erscheinen nach und nach. Eine genügt; spätere übernehmen den Zustand von Plymouth
    'suche: while ab.elapsed() < Duration::from_secs(30) {
        for t in tastaturen() {
            let Ok(mut f) = fs::OpenOptions::new().read(true).write(true).open(&t) else { continue };
            match einschalten(&mut f, 12) { Ok(Some(n)) => { println!("Numlock an ({t}, {} ms, Druck {n})", ab.elapsed().as_millis()); break 'suche } Ok(None) => println!("Numlock ohne Bestätigung ({t})"), Err(_) => {} }
        }
        sleep(Duration::from_millis(60))
    }
    konsolen(ECHT);
}

fn main() -> ExitCode {
    let fertig = |r: std::io::Result<()>| match r { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("numlock: {e}"); ExitCode::FAILURE } };
    match std::env::args().nth(1).as_deref() {
        Some("stand") => { println!("{}", if stand() { "an" } else { "aus" }); ExitCode::SUCCESS }
        Some(w @ ("an" | "aus")) => fertig(setzen(w == "an")),
        Some("einrichten") => fertig(setzen(stand())),
        Some("sitzung") => { sitzung(); ExitCode::SUCCESS }
        Some("start") => { start(); ExitCode::SUCCESS }
        _ => { eprintln!("numlock stand | an | aus | einrichten | sitzung | start"); ExitCode::from(2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bauformen() { for b in ["9", "10", "14", "31", "32"] { assert!(tragbar(b), "{b}") } for b in ["", "1", "3", "7", "13", "35"] { assert!(!tragbar(b), "{b}") } }
    #[test] fn kernelzeile() { assert_eq!(aus_zeile("root=x quiet"), None); assert_eq!(aus_zeile("a suissetux.numlock=1 b"), Some(true)); assert_eq!(aus_zeile("suissetux.numlock=1 suissetux.numlock=0"), Some(false)); assert_eq!(aus_zeile("suissetux.numlock=ja"), None) }
    #[test] fn kde_datei() {
        assert_eq!(kde("", true), "[Keyboard]\nNumLock=0\n"); assert_eq!(kde("[Mouse]\nx=1\n", false), "[Mouse]\nx=1\n\n[Keyboard]\nNumLock=1\n");
        let t = "[Keyboard]\nRepeatDelay=600\nNumLock=1\n\n[Mouse]\nNumLock=7\n"; assert_eq!(kde(t, true), t.replace("NumLock=1", "NumLock=0")); assert!(kde_gewaehlt(t)); assert!(!kde_gewaehlt("[Mouse]\nNumLock=7\n[Keyboard]\nRepeatDelay=600\n"));
        assert_eq!(kde("[Keyboard]\nRepeatDelay=600\n\n[Mouse]\nx=1\n", true), "[Keyboard]\nRepeatDelay=600\nNumLock=0\n\n[Mouse]\nx=1\n"); assert_eq!(kde("[Mouse]\n[Keyboard]\nA=1", true), "[Mouse]\n[Keyboard]\nA=1\nNumLock=0\n");
    }
    #[test] fn faehigkeiten() { let k = "1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe"; assert!(bit(k, KEY_NUMLOCK) && bit("1f", LED_NUML) && !bit("10000 0", KEY_NUMLOCK) && !bit("", KEY_NUMLOCK) && !bit("fffffffffffffffe", KEY_NUMLOCK)); }
    #[test] fn schreiben_ersetzt_verweise_nicht() {
        let o = std::env::temp_dir().join(format!("numlock-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(&o).unwrap(); fs::write(o.join("fremd"), "bleibt").unwrap(); std::os::unix::fs::symlink(o.join("fremd"), o.join("kcminputrc")).unwrap();
        schreiben(&o.join("kcminputrc"), "neu", None).unwrap(); assert_eq!((text(o.join("fremd")).as_str(), text(o.join("kcminputrc")).as_str(), fs::read_dir(&o).unwrap().count()), ("bleibt", "neu", 2)); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn anmeldung_folgt_keinem_verweis() {
        use std::os::unix::fs::symlink;
        let o = std::env::temp_dir().join(format!("numlock-sddm-{}", std::process::id())); let _ = fs::remove_dir_all(&o); let (s, f) = (o.join("sddm"), o.join("fremd")); fs::create_dir_all(&s).unwrap(); fs::create_dir_all(&f).unwrap();
        // Neu angelegt, danach geändert; anderes in der Datei bleibt
        let d = s.join(".config/kcminputrc"); assert!(anmeldung_in(&s, true).is_some()); assert_eq!(fs::read_to_string(&d).unwrap(), "[Keyboard]\nNumLock=0\n");
        fs::write(&d, "[Mouse]\nx=1\n").unwrap(); anmeldung_in(&s, false).unwrap(); assert_eq!(fs::read_to_string(&d).unwrap(), "[Mouse]\nx=1\n\n[Keyboard]\nNumLock=1\n");
        // Verweis oder harter Verweis auf eine geheime Datei: Ihr Inhalt kommt nicht herüber, sie bleibt, wie sie ist
        fs::write(f.join("geheim"), "geheim=1\n").unwrap();
        fs::remove_file(&d).unwrap(); symlink(f.join("geheim"), &d).unwrap(); anmeldung_in(&s, true).unwrap(); assert_eq!(fs::read_to_string(&d).unwrap(), "[Keyboard]\nNumLock=0\n");
        fs::remove_file(&d).unwrap(); fs::hard_link(f.join("geheim"), &d).unwrap(); anmeldung_in(&s, true).unwrap(); assert_eq!(fs::read_to_string(&d).unwrap(), "[Keyboard]\nNumLock=0\n"); assert_eq!(fs::read_to_string(f.join("geheim")).unwrap(), "geheim=1\n");
        // Eine Leitung hält nichts auf
        fs::remove_file(&d).unwrap(); let c = std::ffi::CString::new(d.to_str().unwrap()).unwrap(); assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0); anmeldung_in(&s, true).unwrap(); assert!(fs::symlink_metadata(&d).unwrap().is_file());
        // Der Ordner selbst ist ein Verweis: nichts wird geschrieben
        fs::remove_dir_all(s.join(".config")).unwrap(); symlink(&f, s.join(".config")).unwrap(); assert!(anmeldung_in(&s, true).is_none()); assert!(!f.join("kcminputrc").exists());
        fs::remove_dir_all(o).unwrap();
    }
}
