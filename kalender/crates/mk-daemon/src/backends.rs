// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Verteilung auf die Abgleich-Module der einzelnen Anbieter.

use mk_core::i18n::Tx;
use anyhow::{Result, anyhow};
use mk_core::settings::Settings;
use mk_core::store::{Account, AccountKind, Store};
use mk_sync::SyncReport;
use mk_sync::secrets::Keyring;

fn need(keyring: Option<&Keyring>) -> Result<&Keyring> {
    keyring.ok_or_else(|| anyhow!(Tx::KeyringLocked.s()))
}

pub async fn sync_account(store: &Store, acc: &Account, settings: &Settings, keyring: Option<&Keyring>) -> Result<SyncReport> {
    match acc.kind {
        AccountKind::Local => mk_sync::vdir::sync_account(store, acc).await,
        AccountKind::Webcal => mk_sync::webcal::sync_account(store, acc, settings).await,
        AccountKind::CalDav => mk_sync::caldav::sync_account(store, acc, settings, need(keyring)?).await,
        AccountKind::Google => crate::google::sync_account(store, acc, settings, need(keyring)?).await,
    }
}
