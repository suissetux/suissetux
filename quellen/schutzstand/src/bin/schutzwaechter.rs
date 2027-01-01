// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `schutzwaechter`: läuft in der Sitzung und meldet einmal, wenn ein installiertes Antivirenprogramm ausfällt. Er wartet auf Signale
//! und sieht nie von sich aus nach; ohne Antivirenprogramm tut er nichts ausser warten.
#![forbid(unsafe_code)]
use futures_lite::StreamExt;
use rustix::fs::inotify::{self, WatchFlags};
use schutzstand::{Bericht, bus, waechter::{Ausfall, Merker, datei, sprache, text}};
use std::{collections::HashMap, mem::MaybeUninit, time::{Duration, Instant}};
use tokio::{sync::mpsc, task::JoinSet, time::sleep};
use zbus::{Connection, zvariant::Value};

/// Nach dem Anmelden starten Dienste noch; ein grosses Programm braucht dafür seine Zeit
const ANLAUF: Duration = Duration::from_secs(120);
/// So lange muss ein Ausfall dauern: Ein Update hält den Dienst kurz an
const BESTAETIGEN: Duration = Duration::from_secs(60);
/// Höchstens so oft wird im Hintergrund nachgesehen, auch wenn viele Dienste starten
const ABSTAND: Duration = Duration::from_secs(30);

fn main() {
    if std::env::args().len() > 1 { eprintln!("schutzwaechter: läuft als Dienst der Sitzung und nimmt keine Angaben an"); std::process::exit(2) }
    let r = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(zbus::Error::from).and_then(|l| l.block_on(laufen())); if let Err(e) = r { eprintln!("schutzwaechter: {e}"); std::process::exit(1) }
}
async fn laufen() -> zbus::Result<()> {
    let c = Connection::system().await?; bus::anmelden(&c).await?; let Some(ort) = datei() else { return Ok(()) }; let mut m = Merker::laden(&ort);
    let (tx, mut rx) = mpsc::channel(1); pakete(tx.clone()); let mut namen: Vec<String> = vec![]; let mut faeden = horchen(&c, &tx, &namen).await?; sleep(ANLAUF.saturating_sub(seit_start())).await;
    loop {
        while rx.try_recv().is_ok() {} let zuletzt = Instant::now(); let mut b = bus::bericht(Some(&c)).await;
        if m.verdacht(&b) { sleep(BESTAETIGEN).await; let mut runden = 0; while paketlauf() && runden < 30 { sleep(BESTAETIGEN / 2).await; runden += 1 } b = bus::bericht(Some(&c)).await }
        let alt = m.clone(); for a in m.uebernehmen(&b) { if let Err(e) = melden(&a).await { eprintln!("Mitteilung: {e}") } } if m != alt && let Err(e) = m.speichern(&ort) { eprintln!("{}: {e}", ort.display()) }
        let neu = dienste(&b); if neu != namen { faeden = horchen(&c, &tx, &neu).await?; namen = neu }
        if rx.recv().await.is_none() { return Ok(()) } sleep(ABSTAND.saturating_sub(zuletzt.elapsed()).max(Duration::from_secs(3))).await; if faeden.is_empty() { return Err(zbus::Error::Failure("Systembus ist weg".into())) }
    }
}
fn dienste(b: &Bericht) -> Vec<String> { let mut v: Vec<String> = b.programme.iter().flat_map(|p| p.dienste.iter().cloned()).collect(); v.sort(); v.dedup(); v }
/// Seit dem Start des PCs. Meldet sich jemand später an, sind die Dienste längst da
fn seit_start() -> Duration { std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split('.').next()?.parse().ok()).map_or(Duration::ZERO, Duration::from_secs) }
/// Wurde in den letzten zwei Minuten etwas installiert oder entfernt?
fn paketlauf() -> bool { std::fs::metadata(schutzstand::pakete::DATENBANK).ok().and_then(|m| m.modified().ok()?.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(120)) }
async fn horchen(c: &Connection, tx: &mpsc::Sender<()>, namen: &[String]) -> zbus::Result<JoinSet<()>> {
    let mut f = JoinSet::new(); for r in bus::regeln(namen) { let mut s = zbus::MessageStream::for_match_rule(r.as_str(), c, Some(64)).await?; let tx = tx.clone(); f.spawn(async move { while let Some(Ok(m)) = s.next().await { if bus::wichtig(&m) { let _ = tx.try_send(()); } } }); } Ok(f)
}
/// dpkg ersetzt seine Datenbank am Ende jedes Laufs; der Kernel meldet es
fn pakete(tx: mpsc::Sender<()>) {
    std::thread::spawn(move || {
        let Ok(fd) = inotify::init(inotify::CreateFlags::CLOEXEC) else { return }; if inotify::add_watch(&fd, "/var/lib/dpkg", WatchFlags::MOVED_TO).is_err() { return }
        let mut puffer = [MaybeUninit::uninit(); 4096]; let mut l = inotify::Reader::new(&fd, &mut puffer);
        loop { match l.next() { Ok(e) => if e.file_name().is_some_and(|n| n.to_bytes() == b"status") && matches!(tx.try_send(()), Err(mpsc::error::TrySendError::Closed(()))) { return }, Err(rustix::io::Errno::INTR) => {} Err(_) => return } }
    });
}
async fn melden(a: &Ausfall) -> zbus::Result<()> {
    const N: &str = "org.freedesktop.Notifications"; let (titel, text) = text(a, sprache()); let nichts: Vec<&str> = vec![];
    // Der Desktop macht aus der Seite einen Knopf „Ansehen“. 0: bleibt stehen, bis man sie wegklickt
    let h: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from("suieinstellungen")), ("x-suissetux-seite", Value::from("sicherheit"))]);
    Connection::session().await?.call_method(Some(N), "/org/freedesktop/Notifications", Some(N), "Notify", &("SuisseTux", 0u32, a.symbol.as_deref().unwrap_or("suieinstellungen"), titel, text, nichts, h, 0i32)).await?; Ok(())
}
