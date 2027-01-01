// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fenster anderer Programme schliessen: Unter Wayland kann das nur der Fensterverwalter, siehe `vorne.rs`.
use crate::fenster::{NAME, PFAD, SCHNITTSTELLE};
use std::{collections::BTreeMap, sync::{Mutex, atomic::{AtomicU32, Ordering::SeqCst}}, time::Duration};
use tokio::sync::oneshot;
use crate::vorne::ausfuehren;
static NUMMER: AtomicU32 = AtomicU32::new(1); /// Wer auf welche Nummer wartet: Zwei Programme kurz nacheinander dürfen sich die Antwort nicht wegnehmen
static WARTET: Mutex<BTreeMap<u32, oneshot::Sender<u32>>> = Mutex::new(BTreeMap::new());
/// Antwort des Skripts, kommt über den Sitzungsbus: „Nummer Anzahl“. Als Text, weil JavaScript nur eine Art Zahl kennt
pub fn antwort(s: &str) { let Some((nr, zahl)) = s.split_once(' ').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))) else { return }; let w = WARTET.lock().unwrap_or_else(|e| e.into_inner()).remove(&nr); if let Some(s) = w { let _ = s.send(zahl); } }
fn schliessen_skript(nr: u32, pids: &[i32]) -> String { format!("const p = {pids:?}; let n = 0;\nfor (const w of workspace.windowList()) if (p.includes(w.pid) && w.normalWindow && w.closeable) {{ n++; w.closeWindow(); }}\ncallDBus(\"{NAME}\", \"{PFAD}\", \"{SCHNITTSTELLE}\", \"Geschlossen\", \"{nr} \" + n);\n") }
/// Bittet die Fenster dieser Prozesse, sich zu schliessen; die App fragt dann selbst, ob gespeichert werden soll. Gibt zurück, wie viele es waren; `None`, wenn KWin nicht antwortete.
pub async fn schliessen(pids: Vec<i32>) -> Option<u32> {
    let nr = NUMMER.fetch_add(1, SeqCst); let (tx, rx) = oneshot::channel(); WARTET.lock().unwrap_or_else(|e| e.into_inner()).insert(nr, tx);
    let f = async { ausfuehren(&schliessen_skript(nr, &pids)).await.ok()?; rx.await.ok() }; let r = tokio::time::timeout(Duration::from_secs(3), f).await.ok().flatten(); WARTET.lock().unwrap_or_else(|e| e.into_inner()).remove(&nr); r
}
#[cfg(test)]
mod tests { use super::*; #[test] fn skripte() { let s = schliessen_skript(7, &[12, 34]); assert!(s.contains("const p = [12, 34];") && s.contains("\"Geschlossen\", \"7 \" + n)")); let (tx, mut rx) = oneshot::channel(); let (tx4, mut rx4) = oneshot::channel(); WARTET.lock().unwrap().extend([(3, tx), (4, tx4)]); antwort("2 9"); assert!(rx.try_recv().is_err()); antwort("x"); antwort("3 1"); assert_eq!(rx.try_recv(), Ok(1)); assert!(rx4.try_recv().is_err()); antwort("4 0"); assert_eq!(rx4.try_recv(), Ok(0)) } }
