// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wer fragt, und wer darf antworten: Name und Symbol der App zu einem Prozess, Namen und Bilder der Konten
use crate::karte::Person;
use kern::apps::App;
use std::{ffi::CStr, sync::Arc};

pub fn person(uid: u32) -> Option<Person> {
    let mut p: libc::passwd = unsafe { std::mem::zeroed() }; let mut puffer = vec![0u8; 16 << 10]; let mut da = std::ptr::null_mut();
    // SAFETY: Puffer und Ziel leben bis zum Ende; die Zeichenketten werden gleich kopiert
    let r = unsafe { libc::getpwuid_r(uid, &mut p, puffer.as_mut_ptr().cast(), puffer.len(), &mut da) }; if r != 0 || da.is_null() { return None }
    let s = |z: *const libc::c_char| if z.is_null() { String::new() } else { unsafe { CStr::from_ptr(z) }.to_string_lossy().into_owned() }; let konto = s(p.pw_name); let name = s(p.pw_gecos).split(',').next().unwrap_or("").trim().to_string(); if konto.is_empty() { return None }
    let bild = [format!("/var/lib/AccountsService/icons/{konto}"), format!("{}/.face.icon", s(p.pw_dir)), format!("{}/.face", s(p.pw_dir))].iter().filter(|_| !konto.contains('/')).find_map(|d| { let p = std::path::Path::new(d); let m = std::fs::metadata(p).ok()?; if !m.is_file() || m.len() > 20 << 20 { return None } malen::bilddatei(p, 96, 96) }).map(Arc::new);
    Some(Person { uid, name: if name.is_empty() { konto.clone() } else { name }, konto, bild })
}
pub fn uid() -> u32 { unsafe { libc::getuid() } }
/// Name einer Einheit von systemd entschlüsseln: `\x2d` → `-`
fn auf(s: &str) -> String { let b = s.as_bytes(); let mut v = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'\\' && b.get(i + 1) == Some(&b'x') && let Some(n) = s.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 4 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into_owned() }
/// App-Kennung aus der Prozessgruppe: `app-suissetux-org.kde.dolphin@1f.service`, `app-flatpak-org.x.Y-123.scope`, `app-org.kde.kate-55.scope`
pub fn aus_gruppe(cgroup: &str) -> Option<String> {
    let e = cgroup.trim().rsplit('/').find(|t| t.starts_with("app-") && (t.ends_with(".service") || t.ends_with(".scope")))?; let k = e.strip_prefix("app-")?.rsplit_once('.')?.0; let k = k.split_once('@').map_or(k, |k| k.0); let k = if e.ends_with(".scope") { k.rsplit_once('-').filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit())).map_or(k, |k| k.0) } else { k };
    let k = ["suissetux-", "flatpak-", "gnome-", "KDE-"].iter().find_map(|v| k.strip_prefix(v)).unwrap_or(k); let k = auf(k); (!k.is_empty()).then_some(k)
}
pub fn grundname(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
/// Gehört diese Datei dem System, und kann sie kein Benutzer verändern?
pub fn fest(p: &std::path::Path) -> bool { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o002 == 0 && (m.mode() & 0o020 == 0 || m.gid() == 0)) }
/// Läuft dieser Prozess als Systemverwalter? Nur dann ist seine Befehlszeile echt
pub fn verwalter(pid: u32) -> bool { use std::os::unix::fs::MetadataExt; std::fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| m.uid() == 0) }
const DEUTER: &[&str] = &["sh", "bash", "dash", "zsh", "fish", "perl", "ruby", "node", "gjs"];
/// Das Skript, das ein Deuter wie `python3` oder `sh` gerade ausführt
fn skript(teile: &[&str]) -> Option<String> { for t in teile.iter().skip(1) { match *t { "-c" | "-m" | "-e" | "" => return None, t if t.starts_with('-') => {} t => return Some(t.into()) } } None }
/// Was in einem Prozess wirklich läuft: Datei, und ob sie dem System gehört. Den Namen, den sich ein Programm selbst gibt, glaubt das nicht
fn wirklich(pid: u32) -> Option<(String, bool)> {
    let exe = format!("/proc/{pid}/exe"); let pfad = std::fs::read_link(&exe).ok()?.to_string_lossy().trim_end_matches(" (deleted)").to_string(); if !fest(std::path::Path::new(&exe)) { return Some((pfad, false)) }
    let n = grundname(&pfad); if !DEUTER.contains(&n) && !n.starts_with("python") { return Some((pfad, true)) }
    let zeile = std::fs::read(format!("/proc/{pid}/cmdline")).ok().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(); let Some(s) = skript(&zeile.split('\0').collect::<Vec<_>>()) else { return Some((pfad, true)) };
    let s = if s.starts_with('/') { s.into() } else { std::fs::read_link(format!("/proc/{pid}/cwd")).ok()?.join(s) }; let gut = fest(&s); Some((s.to_string_lossy().into_owned(), gut))
}
/// Kommt diese App vom System, und startet sie genau dieses Programm?
fn passt(a: &App, programm: &str) -> bool { let n = grundname(programm); fest(&a.datei) && kern::apps::zerlegen(&a.exec).iter().any(|t| grundname(t.strip_prefix("--command=").unwrap_or(t)) == n) }
/// Wer fragt: eine bekannte App, oder ein Programm, das nicht dem System gehört und sich darum nennen könnte, wie es will
#[derive(Clone, Debug, PartialEq)]
pub enum Wer { App(String, String), Fremd(String), Offen }
impl Wer { /// Name und Symbol, wenn beides sicher ist
    pub fn bekannt(self) -> Option<(String, String)> { if let Wer::App(n, s) = self { Some((n, s)) } else { None } } }
/// App, deren Startbefehl dieses Programm ist
pub fn zu_programm<'a>(apps: &'a [App], pfad: &str) -> Option<&'a App> {
    let n = grundname(pfad); if n.is_empty() || ["sh", "bash", "dash", "zsh", "fish", "env", "pkexec", "sudo", "systemd", "python3", "perl", "ruby", "node", "gjs", "flatpak", "xdg-open"].contains(&n) || n.starts_with("python") { return None }
    apps.iter().filter(|a| kern::apps::zerlegen(&a.exec).iter().find(|t| !t.contains('=') && *t != "env").is_some_and(|b| grundname(b) == n)).min_by_key(|a| (a.versteckt, a.id.len()))
}
/// Name und Symbol zu einem Prozess. Geht zu den Eltern weiter, bis eine App passt, aber nie über ein fremdes Programm hinaus.
pub fn app(apps: &[App], pid: u32) -> Wer {
    let mut p = pid; for _ in 0..12 {
        if p <= 1 { break } let l = |n: &str| std::fs::read(format!("/proc/{p}/{n}")).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        if let Some((pfad, fest)) = wirklich(p) {
            if !fest { return Wer::Fremd(pfad) }
            let a = l("cgroup").and_then(|c| aus_gruppe(&c)).and_then(|k| kern::apps::zu_fenster(apps, &k)).filter(|a| passt(a, &pfad)).or_else(|| zu_programm(apps, &pfad).filter(|a| passt(a, &pfad))); if let Some(a) = a { return Wer::App(a.name.clone(), a.symbol.clone()) }
        }
        let Some(e) = l("stat").and_then(|s| s.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()) else { break }; p = e;
    } Wer::Offen
}
/// Programmdatei eines Prozesses, für die Einzelheiten
pub fn programm(pid: u32) -> Option<String> { std::fs::read_link(format!("/proc/{pid}/exe")).ok().map(|p| p.to_string_lossy().into_owned()).or_else(|| std::fs::read(format!("/proc/{pid}/cmdline")).ok().and_then(|b| b.split(|c| *c == 0).next().map(|t| String::from_utf8_lossy(t).into_owned())).filter(|t| !t.is_empty())) }
/// Befehlszeile eines Prozesses, Wort für Wort
pub fn befehl(pid: u32) -> Option<Vec<String>> { let b = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?; let b = b.strip_suffix(&[0]).unwrap_or(&b); (!b.is_empty()).then(|| b.split(|c| *c == 0).map(|t| String::from_utf8_lossy(t).into_owned()).collect()) }
/// Keine Speicherabbilder und kein Mitlesen durch andere Programme desselben Benutzers
pub fn abschotten() { unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0); let null = libc::rlimit { rlim_cur: 0, rlim_max: 0 }; libc::setrlimit(libc::RLIMIT_CORE, &null); } }
/// Dieses Programm durch ein anderes ersetzen; kommt nur bei einem Fehler zurück
pub fn werden(programm: &str, argumente: &[std::ffi::OsString]) -> std::io::Error { use std::os::unix::process::CommandExt; std::process::Command::new(programm).args(argumente).exec() }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn gruppen() {
        let g = |s: &str| aus_gruppe(&format!("0::/user.slice/user-1000.slice/user@1000.service/app.slice/{s}\n")); assert_eq!(g("app-suissetux-org.kde.dolphin@18f3.service").as_deref(), Some("org.kde.dolphin")); assert_eq!(g("app-suissetux-a\\x2db@1.service").as_deref(), Some("a-b")); assert_eq!(g("app-flatpak-org.mozilla.firefox-4312.scope").as_deref(), Some("org.mozilla.firefox")); assert_eq!(g("app-org.kde.kate-55.scope").as_deref(), Some("org.kde.kate")); assert_eq!(g("dbus.service"), None);
    }
    /// Dieser Test selbst liegt im Bauordner: Er darf sich nicht als App des Systems ausgeben können
    #[test] fn absender() {
        let a = |exec: &str, datei: &str| App { id: "x".into(), name: "Sui-Software".into(), exec: exec.into(), datei: datei.into(), ..Default::default() }; let ich = std::env::current_exe().unwrap(); let n = ich.to_string_lossy().into_owned();
        if fest(&ich) { return } assert_eq!(app(&[a(&n, "/etc/passwd")], std::process::id()), Wer::Fremd(n.clone()));
        assert!(passt(&a("/usr/bin/env A=1 /usr/bin/probe %U", "/etc/passwd"), "/usr/bin/probe") && !passt(&a("/usr/bin/probe", "/etc/passwd"), "/usr/bin/bash") && !passt(&a("/usr/bin/probe", &n), "/usr/bin/probe"));
        assert!(passt(&a("/usr/bin/flatpak run --branch=stable --command=foo org.x.Foo", "/etc/passwd"), "/app/bin/foo"));
        assert_eq!(skript(&["python3", "-I", "/usr/bin/x", "y"]).as_deref(), Some("/usr/bin/x")); assert_eq!(skript(&["sh", "-c", "echo"]), None); assert!(fest("/etc/passwd".as_ref()) && !fest("/tmp".as_ref()) && !fest("/gibt/es/nicht".as_ref()));
        assert!(verwalter(1));
    }
    #[test] fn konto() { let p = person(uid()).unwrap(); assert!(!p.konto.is_empty() && !p.name.is_empty() && p.uid == uid()); assert!(person(4_000_000_001).is_none()) }
    #[test] fn programme() { let a = |id: &str, e: &str| App { id: id.into(), name: id.into(), exec: e.into(), ..Default::default() }; let v = [a("gparted", "/usr/sbin/gparted %f"), a("t", "env X=1 timeshift-launcher")]; assert_eq!(zu_programm(&v, "/usr/sbin/gparted").unwrap().id, "gparted"); assert_eq!(zu_programm(&v, "timeshift-launcher").unwrap().id, "t"); assert!(zu_programm(&v, "/bin/bash").is_none()) }
}
