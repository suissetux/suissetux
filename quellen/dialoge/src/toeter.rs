// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Programm antwortet nicht“: KWin ruft dafür `kwin_killer_helper` auf (KWin 6.6: `--pid --windowname --applicationname --wid --hostname --timestamp`).
//! Fängt sich das Programm wieder, beendet KWin diesen Prozess von selbst.
use crate::{dialog::{Dialog, Wahl}, texte::{t, tf}, wer};
use std::{collections::HashMap, os::fd::{AsRawFd, FromRawFd, OwnedFd}, time::Duration};
pub const ORIGINAL: &str = "/usr/lib/x86_64-linux-gnu/libexec/kwin_killer_helper";
#[derive(Debug, PartialEq)] struct Auftrag { pid: i32, titel: String, app: String, fenster: String }
fn lesen(a: &[String]) -> Option<Auftrag> {
    let mut w = HashMap::new(); let mut i = a.iter(); while let Some(s) = i.next() { let o = s.strip_prefix("--").or_else(|| s.strip_prefix('-'))?; let (n, v) = match o.split_once('=') { Some((n, v)) => (n, v.to_string()), None => (o, i.next()?.clone()) }; if !["platform", "pid", "windowname", "applicationname", "wid", "hostname", "timestamp"].contains(&n) { return None } w.insert(n.to_string(), v); }
    let pid = w.get("pid")?.parse::<i32>().ok().filter(|p| *p > 1)?; let mut nimm = |n: &str| w.remove(n).unwrap_or_default(); if nimm("hostname") != "localhost" { return None } let a = Auftrag { pid, titel: nimm("windowname"), app: nimm("applicationname"), fenster: nimm("wid") }; (!a.app.is_empty()).then_some(a)
}
/// Fenstertitel ohne angehängten Programmnamen
fn ohne_app<'a>(titel: &'a str, app: &str) -> &'a str { [" — ", " – ", " - "].iter().find_map(|z| titel.strip_suffix(app)?.strip_suffix(z)).unwrap_or(titel).trim() }
/// Prozess über einen festen Griff ansprechen: Eine neu vergebene Nummer trifft so nie das falsche Programm
fn griff(pid: i32) -> Option<OwnedFd> { let n = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) }; (n >= 0).then(|| unsafe { OwnedFd::from_raw_fd(n as i32) }) }
fn senden(g: &OwnedFd, s: i32) -> bool { unsafe { libc::syscall(libc::SYS_pidfd_send_signal, g.as_raw_fd(), s, std::ptr::null::<libc::siginfo_t>(), 0) == 0 } }
fn zu_ende(g: &OwnedFd, warten: Duration) -> bool { let mut p = libc::pollfd { fd: g.as_raw_fd(), events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut p, 1, warten.as_millis() as i32) > 0 } }
/// Erst abbrechen (so entsteht ein Absturzbericht), nach vier Sekunden zwingend
fn beenden(g: &OwnedFd) -> bool { (senden(g, libc::SIGABRT) && zu_ende(g, Duration::from_secs(4))) || (senden(g, libc::SIGKILL) && zu_ende(g, Duration::from_secs(3))) }
fn dialog(a: &Auftrag, name: &str, symbol: &str, programm: Option<String>) -> Dialog {
    let titel = ohne_app(&a.titel, name); let mut text = if titel.is_empty() || titel == name { tf("{} antwortet nicht mehr.", name) } else { tf("{} antwortet nicht mehr.", &format!("{name} („{titel}“)")) }; text.push_str("\n\n"); text.push_str(t("Wenn Sie das Programm beenden, geht nicht Gespeichertes verloren.")); let mut details = format!("{}: {}", t("Prozess"), a.pid); if let Some(p) = programm { details.push_str(&format!("\n{}: {p}", t("Programm"))) }
    Dialog { titel: t("Keine Antwort").into(), symbol: if symbol.is_empty() { "dialog-warning".into() } else { symbol.into() }, ersatz: "dialog-warning", fenstersymbol: symbol.into(), text, details, vorgabe: Wahl::Abbruch, eltern: a.fenster.clone(), ..Default::default() }.knopf(Wahl::Abbruch, t("Weiter warten")).knopf(Wahl::Ok, t("Programm beenden"))
}
pub fn fragen(argumente: &[std::ffi::OsString]) -> i32 {
    let original = || { let e = wer::werden(ORIGINAL, argumente); eprintln!("{ORIGINAL}: {e}"); 1 }; let worte: Vec<String> = argumente.iter().map(|a| a.to_string_lossy().into_owned()).collect(); let Some(a) = lesen(&worte) else { return original() }; let Some(g) = griff(a.pid) else { return original() };
    // Programme anderer Benutzer beendet nur das Original (mit Passwortabfrage)
    use std::os::unix::fs::MetadataExt; if std::fs::metadata(format!("/proc/{}", a.pid)).map(|m| m.uid()).ok() != Some(wer::uid()) || !crate::kann_zeigen() { return original() }
    let apps = kern::apps::alle(); let app = apps.iter().find(|x| x.id.trim_end_matches(".desktop") == a.app.trim_end_matches(".desktop")).map(|x| (x.name.clone(), x.symbol.clone())).or_else(|| kern::apps::zu_fenster(&apps, &a.app).map(|x| (x.name.clone(), x.symbol.clone()))).or_else(|| wer::app(&apps, a.pid as u32).bekannt()); let (name, symbol) = app.unwrap_or_else(|| (a.app.clone(), String::new()));
    match dialog(&a, &name, &symbol, wer::programm(a.pid as u32)).zeigen(None) { Ok(d) => { if d.wahl == Some(Wahl::Ok) && !beenden(&g) { eprintln!("Prozess {} lässt sich nicht beenden", a.pid); return 1 } 0 } Err(e) => { eprintln!("{e}"); original() } }
}
#[cfg(test)]
pub mod tests { use super::*;
    pub fn beispiel() -> Dialog { dialog(&Auftrag { pid: 4711, titel: "Brief.odt – LibreOffice Writer".into(), app: "libreoffice-writer".into(), fenster: String::new() }, "LibreOffice Writer", "libreoffice-writer", Some("/usr/lib/libreoffice/program/soffice.bin".into())) }
    #[test] fn aufruf() {
        let a = |v: &[&str]| lesen(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()); let gut = ["-platform", "wayland", "--pid", "4711", "--windowname", "--pid x", "--applicationname", "org.kde.kate", "--wid", "abc", "--hostname", "localhost", "--timestamp", "0"]; assert_eq!(a(&gut), Some(Auftrag { pid: 4711, titel: "--pid x".into(), app: "org.kde.kate".into(), fenster: "abc".into() })); assert_eq!(a(&["--pid", "1", "--applicationname", "x", "--hostname", "localhost"]), None); assert_eq!(a(&["--pid", "99", "--applicationname", "x", "--hostname", "fern"]), None); assert_eq!(a(&["--help"]), None);
        assert_eq!(ohne_app("Brief – Kate", "Kate"), "Brief"); assert_eq!(ohne_app("Kate", "Kate"), "Kate"); assert!(beispiel().text.starts_with("LibreOffice Writer („Brief.odt“)"));
    }
    #[test] fn beendet() {
        // Ein Programm, das den Abbruch überhört, wird nach der Frist zwingend beendet
        let mut k = std::process::Command::new("sh").args(["-c", "trap '' ABRT; while :; do sleep 0.1; done"]).spawn().unwrap(); std::thread::sleep(Duration::from_millis(200)); let g = griff(k.id() as i32).unwrap(); let von = std::time::Instant::now(); assert!(beenden(&g)); assert!(von.elapsed() >= Duration::from_secs(4)); k.wait().unwrap(); let mut k = std::process::Command::new("sleep").arg("60").spawn().unwrap(); let von = std::time::Instant::now(); assert!(beenden(&griff(k.id() as i32).unwrap())); assert!(von.elapsed() < Duration::from_secs(2)); k.wait().unwrap();
    }
}
