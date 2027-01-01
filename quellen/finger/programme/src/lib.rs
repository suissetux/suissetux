// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gemeinsames der beiden Programme: Befehle mit Frist, Benutzer nachschlagen
pub mod sprache;
use std::ffi::CString;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub fn befehl(worte: &[&str]) -> Command {
    let mut c = Command::new(worte.first().copied().unwrap_or("false"));
    c.args(worte.get(1..).unwrap_or_default()).env_clear().env("PATH", "/usr/bin:/usr/sbin").env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}
/// Zuerst höflich beenden, nach einer Sekunde hart
pub fn beenden(k: &mut Child) {
    if matches!(k.try_wait(), Ok(Some(_))) { return }
    if let Ok(p) = libc::pid_t::try_from(k.id()) { unsafe { libc::kill(p, libc::SIGTERM); } }
    for _ in 0..50 { if matches!(k.try_wait(), Ok(Some(_))) { return } sleep(Duration::from_millis(20)); }
    let _ = k.kill(); let _ = k.wait();
}
pub fn warten(k: &mut Child, frist: Duration) -> Option<ExitStatus> {
    let bis = Instant::now() + frist;
    loop {
        if let Ok(Some(s)) = k.try_wait() { return Some(s) }
        if Instant::now() >= bis { beenden(k); return None }
        sleep(Duration::from_millis(10));
    }
}
/// Gelungen (Ende 0) innert der Frist?
pub fn still(worte: &[&str], sekunden: u64) -> bool { befehl(worte).spawn().ok().and_then(|mut k| warten(&mut k, Duration::from_secs(sekunden))).is_some_and(|s| s.success()) }

/// Startet ein Programm und liefert seine Zeilen (Ausgabe und Fehler). Das Ende des Kanals heisst: Das Programm hat die Ausgabe geschlossen.
pub fn zeilen(worte: &[&str]) -> std::io::Result<(Child, Receiver<String>)> {
    let mut k = befehl(worte).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (s, e) = channel();
    let quellen: [Option<Box<dyn std::io::Read + Send>>; 2] = [k.stdout.take().map(|x| Box::new(x) as _), k.stderr.take().map(|x| Box::new(x) as _)];
    for q in quellen.into_iter().flatten() {
        let s = s.clone();
        std::thread::spawn(move || for z in BufReader::new(q).split(b'\n').map_while(Result::ok) { if s.send(String::from_utf8_lossy(&z).into_owned()).is_err() { break } });
    }
    Ok((k, e))
}
/// Ganze Ausgabe, höchstens `sekunden` lang
pub fn ausgabe(worte: &[&str], sekunden: u64) -> String {
    let Ok((mut k, e)) = zeilen(worte) else { return format!("{} lässt sich nicht starten", worte.first().unwrap_or(&"")) };
    let bis = Instant::now() + Duration::from_secs(sekunden); let mut t = String::new();
    while let Ok(z) = e.recv_timeout(bis.saturating_duration_since(Instant::now())) { if t.len() < 65536 { t.push_str(&z); t.push('\n'); } }
    warten(&mut k, bis.saturating_duration_since(Instant::now()));
    t.trim_end().to_owned()
}

/// Kennung eines gewöhnlichen Kontos (ab 1000)
pub fn kennung(wer: &str) -> Option<u32> {
    if !gemein::name_gut(wer) { return None }
    let n = CString::new(wer).ok()?; let mut e: libc::passwd = unsafe { std::mem::zeroed() }; let mut r = std::ptr::null_mut(); let mut puffer = vec![0; 16384];
    let f = unsafe { libc::getpwnam_r(n.as_ptr(), &mut e, puffer.as_mut_ptr(), puffer.len(), &mut r) };
    (f == 0 && !r.is_null() && (1000..65534).contains(&e.pw_uid)).then_some(e.pw_uid)
}
/// Der Sensor Chipsailing CS9711 braucht den Treiber aus suissetux-cs9711
pub fn cs9711() -> bool {
    let lies = |p: &std::path::Path, n: &str| std::fs::read_to_string(p.join(n)).unwrap_or_default().trim().to_owned();
    std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten().any(|e| lies(&e.path(), "idVendor") == "2541" && lies(&e.path(), "idProduct") == "0236")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fristen() {
        assert!(still(&["true"], 5) && !still(&["false"], 5) && !still(&["gibt-es-nicht"], 5)); let t = Instant::now(); assert!(!still(&["sleep", "9"], 1)); assert!(t.elapsed() < Duration::from_secs(3));
        assert_eq!(ausgabe(&["printf", "a\nb"], 5), "a\nb"); assert!(ausgabe(&["ls", "/gibt/es/nicht"], 5).contains("No such file")); let t = Instant::now(); assert_eq!(ausgabe(&["sleep", "9"], 1), ""); assert!(t.elapsed() < Duration::from_secs(3));
    }
    #[test] fn konten() { assert_eq!(kennung("root"), None); assert_eq!(kennung("nobody"), None); assert_eq!(kennung("../x"), None); }
}
