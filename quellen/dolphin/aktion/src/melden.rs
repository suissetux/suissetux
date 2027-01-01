// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Mitteilungen über org.freedesktop.Notifications und kleine Hilfen zum Starten von Programmen
use crate::texte::{t, tf};
use std::{collections::HashMap, ffi::OsStr, io::{Read, Write}, os::unix::process::CommandExt, process::{Command, Stdio}, sync::Mutex, time::{Duration, Instant}};
use zbus::{blocking::{Connection, MessageIterator}, zvariant::Value};
const N: &str = "org.freedesktop.Notifications"; const P: &str = "/org/freedesktop/Notifications";
static LETZTE: Mutex<u32> = Mutex::new(0);

/// Zeigt eine Mitteilung. Eine frühere dieses Programms wird ersetzt. Ohne Mitteilungsdienst geht der Text auf die Fehlerausgabe.
pub fn melden(symbol: &str, titel: &str, text: &str) { if let Err(e) = zeigen(symbol, titel, text, None) { eprintln!("{titel}: {text} ({e})") } }
/// Mitteilung mit einem Knopf; `true`, wenn er innert zwei Minuten gedrückt wurde
pub fn melden_knopf(symbol: &str, titel: &str, text: &str, knopf: &str) -> bool { zeigen(symbol, titel, text, Some(knopf)).unwrap_or_else(|e| { eprintln!("{titel}: {text} ({e})"); false }) }
fn zeigen(symbol: &str, titel: &str, text: &str, knopf: Option<&str>) -> zbus::Result<bool> {
    // Prüfläufe sollen auf dem PC nichts anzeigen
    if cfg!(test) { return Err(zbus::Error::Failure("Prüflauf".into())) }
    let c = Connection::session()?; let mut l = LETZTE.lock().unwrap_or_else(|e| e.into_inner());
    // Vor dem Senden lauschen, damit ein schneller Druck nicht verloren geht
    let signale = match knopf { Some(_) => Some(MessageIterator::for_match_rule(zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(N)?.path(P)?.build(), &c, Some(32))?), None => None };
    let werte: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from("org.kde.dolphin"))]);
    let sicher = text.replace('&', "&amp;").replace('<', "&lt;");
    let akt: Vec<&str> = knopf.map(|k| vec!["knopf", k]).unwrap_or_default();
    let a = c.call_method(Some(N), P, Some(N), "Notify", &(t("Dateien"), *l, symbol, titel, sicher.as_str(), akt, werte, if knopf.is_some() { 20_000i32 } else { -1 }))?;
    *l = a.body().deserialize::<u32>()?; let id = *l; let Some(signale) = signale else { return Ok(false) };
    // Bleibt die Mitteilung in der Liste, soll der Vorgang trotzdem nicht ewig laufen
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(120)); std::process::exit(1) });
    for m in signale {
        let m = m?; let k = m.header(); let k = k.member().map(|x| x.to_string()).unwrap_or_default();
        if k == "ActionInvoked" && m.body().deserialize::<(u32, String)>().is_ok_and(|x| x.0 == id) { return Ok(true) }
        // Grund 1 = Zeit abgelaufen: Sie liegt noch in der Liste, der Knopf gilt dort weiter
        if k == "NotificationClosed" && m.body().deserialize::<(u32, u32)>().is_ok_and(|x| x.0 == id && x.1 != 1) { return Ok(false) }
    }
    Ok(false)
}
/// „Nicht gefunden“ heisst beim Starten: Das Programm fehlt
fn fehlt(prog: String) -> impl FnOnce(std::io::Error) -> std::io::Error { move |e| if e.kind() == std::io::ErrorKind::NotFound { std::io::Error::other(tf("Das Programm „{}“ fehlt.", &prog)) } else { e } }
pub struct Ergebnis { pub gut: bool, pub code: i32, pub aus: String }
/// Führt ein Programm aus, ohne Shell. `ein` geht auf die Standardeingabe. Dauert es länger als 1,5 s, erscheint `lange` als Mitteilung.
pub fn laufen(k: &mut Command, ein: Option<&[u8]>, hoechstens: Duration, lange: Option<(&str, &str, &str)>) -> std::io::Result<Ergebnis> {
    let k_name = k.get_program().to_string_lossy().into_owned(); let mut p = k.stdin(if ein.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(fehlt(k_name))?;
    if let (Some(d), Some(mut s)) = (ein, p.stdin.take()) { let d = d.to_vec(); std::thread::spawn(move || { let _ = s.write_all(&d); }); }
    let lesen = |mut r: Box<dyn Read + Send>| std::thread::spawn(move || { let mut v = vec![]; let _ = r.read_to_end(&mut v); String::from_utf8_lossy(&v).into_owned() });
    let o = p.stdout.take().map(|r| lesen(Box::new(r))); let f = p.stderr.take().map(|r| lesen(Box::new(r)));
    let an = Instant::now(); let mut gemeldet = false;
    let s = loop {
        if let Some(s) = p.try_wait()? { break s } let d = an.elapsed();
        if d > hoechstens { let _ = p.kill(); let _ = p.wait(); return Err(std::io::ErrorKind::TimedOut.into()) }
        if d > Duration::from_millis(1500) && !gemeldet { gemeldet = true; if let Some((a, b, c)) = lange { melden(a, b, c) } }
        std::thread::sleep(Duration::from_millis(if d.as_millis() < 300 { 5 } else { 40 }));
    };
    let mut aus = o.and_then(|h| h.join().ok()).unwrap_or_default(); if !s.success() { aus += &f.and_then(|h| h.join().ok()).unwrap_or_default() }
    Ok(Ergebnis { gut: s.success(), code: s.code().unwrap_or(-1), aus })
}
/// Startet ein Programm, das weiterläuft, wenn wir enden
pub fn starten<I: AsRef<OsStr>>(prog: &str, a: impl IntoIterator<Item = I>, ordner: Option<&std::path::Path>) -> std::io::Result<()> {
    let mut k = Command::new(prog); k.args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0); if let Some(o) = ordner { k.current_dir(o); } k.spawn().map(|_| ()).map_err(fehlt(prog.into()))
}
pub fn da(prog: &str) -> bool { finden(prog).is_some() }
pub fn finden(prog: &str) -> Option<std::path::PathBuf> { std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|o| o.join(prog)).find(|f| ausfuehrbar(f))) }
pub fn ausfuehrbar(p: &std::path::Path) -> bool { p.is_file() && rustix::fs::access(p, rustix::fs::Access::EXEC_OK).is_ok() }
/// Text in die Zwischenablage. wl-copy bleibt im Hintergrund, bis etwas anderes kopiert wird.
pub fn kopieren(text: &[u8]) -> std::io::Result<()> {
    let mut p = Command::new("wl-copy").args(["--type", "text/plain;charset=utf-8"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().map_err(fehlt("wl-copy".into()))?;
    p.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?.write_all(text)?; if p.wait()?.success() { Ok(()) } else { Err(std::io::Error::other(tf("Unerwarteter Fehler ({})", "wl-copy"))) }
}
