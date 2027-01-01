// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Anbindung an mk-google.

use mk_core::i18n::{Tx, tf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use mk_core::settings::Settings;
use mk_core::store::{Account, Calendar, Store};
use mk_sync::SyncReport;
use mk_sync::secrets::Keyring;

use crate::shared::{INTERFACE, OBJECT_PATH, Shared};

pub async fn sync_account(store: &Store, acc: &Account, settings: &Settings, k: &Keyring) -> Result<SyncReport> {
    mk_google::sync_account(store, acc, settings, k).await
}

pub async fn create_calendar(store: &Store, acc: &Account, name: &str, color: &str, events: bool, tasks: bool) -> Result<Calendar> {
    mk_google::create_calendar(store, acc, &Keyring::open().await?, name, color, events, tasks).await
}

pub async fn update_calendar(store: &Store, acc: &Account, cal: &Calendar) -> Result<()> {
    mk_google::update_calendar(store, acc, &Keyring::open().await?, &cal.id).await
}

pub async fn delete_calendar(store: &Store, acc: &Account, cal: &Calendar) -> Result<()> {
    mk_google::delete_calendar(store, acc, &Keyring::open().await?, &cal.id).await
}

/// Startet die Google-Anmeldung im Browser; das Ergebnis kommt als Signal `LoginFinished`.
pub async fn start_login(shared: Arc<Shared>, client_id: &str, secret: &str) -> Result<String> {
    if client_id.is_empty() || !client_id.ends_with(".apps.googleusercontent.com") {
        anyhow::bail!(Tx::GClientLooks.s());
    }
    let session = mk_google::oauth::start(client_id, secret).await?;
    let url = session.auth_url.clone();
    crate::accounts::open_browser(&url);
    shared.status().login = Some("google".into());
    let (cid, sec) = (client_id.to_string(), secret.to_string());
    tokio::spawn(async move {
        let res = async {
            let tokens = session.wait(Duration::from_secs(10 * 60)).await?;
            let kr = Keyring::open().await?;
            mk_google::finish_login(&shared.store, &kr, &cid, &sec, &tokens).await
        }
        .await;
        shared.status().login = None;
        let (ok, msg) = match res {
            Ok(a) => (true, tf!(GConnected, a.name)),
            Err(e) => (false, format!("{e:#}")),
        };
        if let Some(c) = shared.conn.get() {
            let _ = c.emit_signal(None::<&str>, OBJECT_PATH, INTERFACE, "LoginFinished", &(ok, msg.as_str())).await;
        }
        shared.sync_kick.notify_one();
    });
    Ok(url)
}

/// Zugang bei Google widerrufen und Schlüsselbund-Einträge löschen.
pub async fn revoke(acc: &Account) {
    if let Ok(kr) = Keyring::open().await {
        if let Err(e) = mk_google::revoke_account(acc, &kr).await {
            tracing::info!("Google-Zugang nicht widerrufen: {e}");
        }
    }
}
