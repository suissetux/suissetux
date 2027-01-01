// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Stand von AppArmor und Antivirenprogrammen (`quellen/schutzstand`). Gemerkt, bis systemd oder die Paketdatenbank etwas ankündigen:
//! So steht ein frisch installiertes Programm in Sekunden da, ohne dass jemand dauernd nachsieht.
use super::*;
use schutzstand::{Bericht, bus};
use std::time::Instant;
#[derive(Default)] struct Merker { bericht: Option<Bericht>, seit: Option<Instant>, runde: u32 }
static MERKER: Mutex<Merker> = Mutex::new(Merker { bericht: None, seit: None, runde: 0 });
fn merker<R>(f: impl FnOnce(&mut Merker) -> R) -> R { f(&mut MERKER.lock().unwrap_or_else(|e| e.into_inner())) }
/// Länger gilt ein Stand auch ohne Ankündigung nicht
const GILT: Duration = Duration::from_secs(60);
/// Nach einer Ankündigung noch einige Male: Ein Programm lädt zuerst seine Virenliste und prüft Dateien erst danach
const NACHSEHEN: [u64; 6] = [2, 3, 5, 10, 20, 40];

pub fn vergessen() { merker(|m| { m.seit = None; m.runde = m.runde.wrapping_add(1) }) }
pub async fn lesen() -> Option<Bericht> {
    let runde = match merker(|m| if m.seit.is_some_and(|s| s.elapsed() < GILT) { Err(m.bericht.clone()) } else { Ok(m.runde) }) { Err(b) => return b, Ok(r) => r };
    let lauf = tokio::spawn(async move { let b = bus::bericht(systembus().await.ok()).await; merker(|m| { m.bericht = Some(b.clone()); if m.runde == runde { m.seit = Some(Instant::now()) } }); b });
    // Dauert es einmal länger, wartet nicht die ganze Seite: Der letzte Stand bleibt stehen, der neue folgt
    match tokio::time::timeout(Duration::from_secs(2), lauf).await { Ok(b) => b.ok(), Err(_) => merker(|m| m.bericht.clone()) }
}
fn dienste() -> Vec<String> { merker(|m| m.bericht.iter().flat_map(|b| &b.programme).flat_map(|p| p.dienste.iter().cloned()).collect()) }
async fn horchen(c: &'static Connection, namen: &[String], tx: &tokio::sync::mpsc::Sender<()>) -> tokio::task::JoinSet<()> {
    let mut f = tokio::task::JoinSet::new();
    for r in bus::regeln(namen) { match zbus::MessageStream::for_match_rule(r.as_str(), c, Some(64)).await { Ok(mut s) => { let tx = tx.clone(); f.spawn(async move { while let Some(Ok(m)) = s.next().await { if bus::wichtig(&m) { let _ = tx.try_send(()); } } }); } Err(e) => eprintln!("{r}: {e}") } } f
}
/// Solange die Seite offen ist: bei jeder Ankündigung den Stand vergessen und die Seite anstossen
pub async fn beobachten(stoss: tokio::sync::mpsc::Sender<()>) {
    let Ok(c) = systembus().await else { return }; if let Err(e) = bus::anmelden(c).await { eprintln!("systemd: {e}") }
    let (tx, mut rx) = tokio::sync::mpsc::channel(1); let mut pakete = waechter::dateien(vec![schutzstand::pakete::DATENBANK.into()]); let mut namen = vec![]; let mut faeden = horchen(c, &namen, &tx).await; let mut stufe = NACHSEHEN.len();
    loop {
        let neu = dienste(); if neu != namen { faeden = horchen(c, &neu, &tx).await; namen = neu }
        // Ohne Ankündigung wird nur geprüft, ob inzwischen andere Dienste zu beobachten sind
        let (zeit, nachsehen) = NACHSEHEN.get(stufe).map_or((GILT, false), |s| (Duration::from_secs(*s), true)); let zeit = if namen.is_empty() && !nachsehen { Duration::from_secs(5) } else { zeit };
        let angekuendigt = tokio::select! { _ = rx.recv() => true, x = waechter::warten(&mut pakete, 3600) => x, _ = tokio::time::sleep(zeit) => false };
        if angekuendigt { stufe = 0 } else if nachsehen { stufe += 1 } else { continue }
        vergessen(); let _ = stoss.try_send(()); if faeden.is_empty() { return }
        // Beim Installieren kommen viele Signale: höchstens eines je Sekunde zählt
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
