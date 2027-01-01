// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nur ein Fenster je Benutzer: Ein weiterer Aufruf reicht seine Seite über den Sitzungsbus weiter. Hier kommen auch die Messwerte und die Antworten von KWin an.
use daten::{messer::Meldung, modell::Seite};
use iced::futures::{StreamExt, channel::mpsc, stream::{self, BoxStream}};
use std::{sync::Mutex, time::Duration};
use zbus::Connection;
pub const NAME: &str = "org.suissetux.Systeminfo.Fenster"; pub const PFAD: &str = "/org/suissetux/Systeminfo/Fenster"; pub const SCHNITTSTELLE: &str = "org.suissetux.Systeminfo.Fenster1";
pub enum Ereignis { Messung(Meldung), Zeigen(Option<Seite>) }
type Rohr = (Option<mpsc::UnboundedSender<Ereignis>>, Option<mpsc::UnboundedReceiver<Ereignis>>);
static ROHR: Mutex<Rohr> = Mutex::new((None, None));
fn rohr<R>(f: impl FnOnce(&mut Rohr) -> R) -> R { let mut r = ROHR.lock().unwrap_or_else(|e| e.into_inner()); if r.0.is_none() { let (a, b) = mpsc::unbounded(); *r = (Some(a), Some(b)) } f(&mut r) }
pub fn melden(e: Ereignis) { rohr(|r| { let _ = r.0.as_ref().map(|s| s.unbounded_send(e)); }) }
pub fn meldungen() -> BoxStream<'static, Ereignis> { match rohr(|r| r.1.take()) { Some(r) => r.boxed(), None => stream::pending().boxed() } }
struct Fenster;
#[zbus::interface(name = "org.suissetux.Systeminfo.Fenster1")]
impl Fenster {
    async fn zeigen(&self, seite: &str) { melden(Ereignis::Zeigen(Seite::aus(seite))) }
    /// Antwort des Skripts in KWin
    async fn geschlossen(&self, antwort: &str) { crate::kwin::antwort(antwort) }
}
/// `false`: Ein anderes Fenster hat übernommen. Ohne Sitzungsbus einfach öffnen
pub fn erstes(s: Option<Seite>) -> bool {
    // Eigener Faden: Die Verbindung muss leben, solange das Programm läuft
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(l) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { let _ = tx.send(true); return };
        l.block_on(async move {
            let Ok(c) = Connection::session().await else { let _ = tx.send(true); return }; let _ = c.object_server().at(PFAD, Fenster).await;
            for _ in 0..3 {
                if c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await.is_ok() { let _ = tx.send(true); std::future::pending::<()>().await }
                if tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(NAME), PFAD, Some(SCHNITTSTELLE), "Zeigen", &(s.map_or("", Seite::kennung),))).await.is_ok_and(|r| r.is_ok()) { let _ = tx.send(false); return }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            let _ = tx.send(true);
        });
    });
    rx.recv_timeout(Duration::from_secs(12)).unwrap_or(true)
}
