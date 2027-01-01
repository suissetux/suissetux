// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nur ein Fenster je Benutzer: Ein weiterer Aufruf reicht seine Seite über D-Bus weiter
use crate::inhalt::Seite;
use std::{sync::{LazyLock, Mutex}, time::Duration};
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
const NAME: &str = "org.suissetux.Willkommen"; const PFAD: &str = "/org/suissetux/Willkommen"; const ART: &str = "org.suissetux.Willkommen1";
type Kanal = (UnboundedSender<Seite>, Mutex<Option<UnboundedReceiver<Seite>>>);
static KANAL: LazyLock<Kanal> = LazyLock::new(|| { let (a, b) = unbounded(); (a, Mutex::new(Some(b))) });
struct Fenster;
#[zbus::interface(name = "org.suissetux.Willkommen1")]
impl Fenster { async fn zeigen(&self, seite: &str) { if let Some(s) = Seite::aus(seite) { let _ = KANAL.0.unbounded_send(s); } } }
/// Wünsche weiterer Aufrufe
pub fn wuensche() -> impl iced::futures::Stream<Item = Seite> { use iced::futures::{StreamExt, stream}; match KANAL.1.lock().unwrap_or_else(|e| e.into_inner()).take() { Some(r) => r.left_stream(), None => stream::pending().right_stream() } }
/// `false`: Ein anderes Fenster hat übernommen. Ohne Sitzungsbus einfach öffnen
pub fn erstes(s: Seite) -> bool {
    // Eigener Faden: Die Verbindung muss leben, solange das Programm läuft
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(l) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { let _ = tx.send(true); return };
        l.block_on(async move {
            let Ok(c) = zbus::Connection::session().await else { let _ = tx.send(true); return }; let _ = c.object_server().at(PFAD, Fenster).await;
            for _ in 0..3 {
                if c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await.is_ok() { let _ = tx.send(true); std::future::pending::<()>().await }
                if tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(NAME), PFAD, Some(ART), "Zeigen", &(s.kennung(),))).await.is_ok_and(|r| r.is_ok()) { let _ = tx.send(false); return }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            let _ = tx.send(true);
        });
    });
    rx.recv_timeout(Duration::from_secs(12)).unwrap_or(true)
}
