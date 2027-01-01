// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nur ein Fenster je Benutzer: Ein weiterer Aufruf reicht seine Seite über D-Bus weiter
use super::*;
const NAME: &str = "org.suissetux.Einstellungen"; const PFAD: &str = "/org/suissetux/Einstellungen";
struct Fenster;
#[zbus::interface(name = "org.suissetux.Einstellungen1")]
impl Fenster { async fn zeigen(&self, seite: &str) { melden(Ereignis::Seite(Seite::aus(seite), Seite::stelle(seite))); if let Some(k) = Seite::drucker(seite) { melden(Ereignis::DruckerZeigen(k.into())) } if let Some(f) = Druckfund::aus_aufruf(seite) { melden(Ereignis::DruckerEinrichten(f)) } } }
/// `false`: Ein anderes Fenster hat übernommen. Ohne Sitzungsbus einfach öffnen
pub fn erstes(s: Option<String>) -> bool {
    // Eigener Faden: Die Verbindung muss leben, solange das Programm läuft
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(l) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { let _ = tx.send(true); return };
        l.block_on(async move {
            let Ok(c) = Connection::session().await else { let _ = tx.send(true); return }; let _ = c.object_server().at(PFAD, Fenster).await;
            for _ in 0..3 {
                if c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await.is_ok() { let _ = tx.send(true); std::future::pending::<()>().await }
                if tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(NAME), PFAD, Some("org.suissetux.Einstellungen1"), "Zeigen", &(s.as_deref().unwrap_or(""),))).await.is_ok_and(|r| r.is_ok()) { let _ = tx.send(false); return }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            let _ = tx.send(true);
        });
    });
    rx.recv_timeout(Duration::from_secs(12)).unwrap_or(true)
}
