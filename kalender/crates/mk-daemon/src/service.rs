// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! D-Bus-Schnittstelle org.suissetux.Calendar.Dienst1 (siehe docs/ARCHITEKTUR.md).

use mk_core::i18n::Tx;
use std::sync::Arc;

use chrono::{Duration, Utc};
use mk_sync::secrets::{Keyring, SecretStore};
use zbus::fdo;
use zbus::interface;

use crate::accounts;
use crate::shared::Shared;

pub struct Dienst {
    pub shared: Arc<Shared>,
}

fn err(e: impl std::fmt::Display) -> fdo::Error {
    fdo::Error::Failed(e.to_string())
}

/// Längenbegrenzung für Eingaben über D-Bus (Fremddaten).
fn arg(s: &str, max: usize) -> fdo::Result<String> {
    let t = s.trim();
    if t.len() > max {
        return Err(fdo::Error::InvalidArgs(Tx::InputTooLong.s().into()));
    }
    Ok(t.to_string())
}

#[interface(name = "org.suissetux.Calendar.Dienst1")]
impl Dienst {
    /// Sofort abgleichen.
    async fn sync_now(&self) {
        self.shared.sync_kick.notify_one();
    }

    /// Zustand als JSON.
    async fn status(&self) -> String {
        self.shared.status_json()
    }

    /// Nächste Termine und Anzahl überfälliger Aufgaben (für Applet-Tooltip), JSON.
    async fn upcoming(&self, count: u32) -> String {
        crate::upcoming_json(&self.shared.store, count.clamp(1, 50) as usize)
    }

    async fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    async fn add_local_calendar(&self, name: &str, color: &str) -> fdo::Result<String> {
        let name = arg(name, 200)?;
        let c = accounts::create_local_calendar(&self.shared.store, &name, &arg(color, 32)?).await.map_err(err)?;
        self.shared.sync_kick.notify_one();
        Ok(c.id)
    }

    async fn add_caldav_account(&self, url: &str, user: &str, password: &str) -> fdo::Result<String> {
        let a = accounts::add_caldav(&self.shared.store, &arg(url, 2048)?, &arg(user, 256)?, password).await.map_err(err)?;
        self.shared.sync_kick.notify_one();
        Ok(a)
    }

    async fn start_nextcloud_login(&self, server: &str) -> fdo::Result<String> {
        accounts::start_nextcloud_login(self.shared.clone(), &arg(server, 2048)?).await.map_err(err)
    }

    async fn start_google_login(&self, client_id: &str, client_secret: &str) -> fdo::Result<String> {
        accounts::start_google_login(self.shared.clone(), &arg(client_id, 512)?, &arg(client_secret, 512)?).await.map_err(err)
    }

    async fn add_webcal(&self, url: &str, name: &str) -> fdo::Result<String> {
        let a = accounts::add_webcal(&self.shared.store, &arg(url, 2048)?, &arg(name, 200)?).await.map_err(err)?;
        self.shared.sync_kick.notify_one();
        Ok(a)
    }

    async fn remove_account(&self, account_id: &str) -> fdo::Result<()> {
        accounts::remove_account(&self.shared.store, account_id).await.map_err(err)?;
        self.shared.alarm_kick.notify_one();
        self.shared.emit("Changed", None).await;
        Ok(())
    }

    async fn create_calendar(&self, account_id: &str, name: &str, color: &str, events: bool, tasks: bool) -> fdo::Result<String> {
        let id = accounts::create_calendar(&self.shared.store, account_id, &arg(name, 200)?, &arg(color, 32)?, events, tasks)
            .await
            .map_err(err)?;
        self.shared.emit("Changed", None).await;
        Ok(id)
    }

    async fn update_calendar(&self, calendar_id: &str) -> fdo::Result<()> {
        accounts::update_calendar(&self.shared.store, calendar_id).await.map_err(err)
    }

    async fn delete_calendar(&self, calendar_id: &str) -> fdo::Result<()> {
        accounts::delete_calendar(&self.shared.store, calendar_id).await.map_err(err)?;
        self.shared.alarm_kick.notify_one();
        self.shared.emit("Changed", None).await;
        Ok(())
    }

    async fn import_clockenstein(&self) -> fdo::Result<String> {
        let rep = crate::clockenstein::import(&self.shared.store, &crate::clockenstein::data_dir(), true).await.map_err(err)?;
        self.shared.sync_kick.notify_one();
        self.shared.emit("Changed", None).await;
        Ok(rep.text())
    }

    async fn snooze(&self, key: &str, item_id: &str, minutes: u32) -> fdo::Result<()> {
        let m = i64::from(minutes.clamp(1, 7 * 24 * 60));
        mk_core::alarms::snooze(&self.shared.store, key, item_id, Utc::now() + Duration::minutes(m)).map_err(err)?;
        self.shared.alarm_kick.notify_one();
        Ok(())
    }

    async fn dismiss(&self, key: &str, item_id: &str) -> fdo::Result<()> {
        mk_core::alarms::dismiss(&self.shared.store, key, item_id).map_err(err)
    }

    /// Testbenachrichtigung (Einstellungen → „Benachrichtigung testen“).
    async fn test_notification(&self) -> fdo::Result<()> {
        crate::test_notification(&self.shared).await.map_err(err)
    }

    #[zbus(signal)]
    async fn changed(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn sync_started(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn sync_finished(emitter: &zbus::object_server::SignalEmitter<'_>, json: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn login_finished(emitter: &zbus::object_server::SignalEmitter<'_>, ok: bool, message: &str) -> zbus::Result<()>;
}

/// Entfernt die Geheimnisse eines Kontos aus dem Schlüsselbund.
pub async fn forget_secrets(account_id: &str) {
    if let Ok(k) = Keyring::open().await {
        let _ = k.delete(account_id).await;
    }
}
