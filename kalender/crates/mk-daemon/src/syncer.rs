// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Regelmäßiger Abgleich aller Konten (eigener Thread mit eigener Laufzeit).

use mk_core::i18n::tf;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::Utc;
use mk_core::store::AccountKind;
use mk_core::settings::Settings;
use mk_sync::secrets::Keyring;

use crate::backends;
use crate::shared::{AccountError, Shared};

pub async fn run_in_thread(shared: Arc<Shared>) -> anyhow::Result<()> {
    crate::supervisor::in_thread("abgleich", move || run(shared)).await
}

async fn run(shared: Arc<Shared>) {
    shared.status().syncing = false; // falls der vorige Lauf mittendrin abstürzte
    tokio::time::sleep(StdDuration::from_secs(2)).await;
    let mut keyring: Option<Keyring> = None;
    loop {
        // Ohne solches Konto den Schlüsselbund in Ruhe lassen: Er könnte nach einem Passwort fragen
        let noetig = shared.store.accounts().unwrap_or_default().iter().any(|a| a.enabled && braucht_schluesselbund(a.kind));
        if keyring.is_none() && noetig {
            match Keyring::open().await {
                Ok(k) => keyring = Some(k),
                Err(e) => tracing::warn!("{e}"),
            }
        }
        sync_all(&shared, keyring.as_ref()).await;
        let mins = Settings::load().sync.intervall_min.clamp(1, 24 * 60);
        tokio::select! {
            _ = tokio::time::sleep(StdDuration::from_secs(mins * 60)) => {}
            _ = shared.sync_kick.notified() => {
                // Mehrere schnelle Änderungen zusammenfassen.
                tokio::time::sleep(StdDuration::from_millis(1500)).await;
            }
        }
    }
}

/// Nur Konten mit Anmeldung haben Zugangsdaten.
pub fn braucht_schluesselbund(art: AccountKind) -> bool {
    matches!(art, AccountKind::CalDav | AccountKind::Google)
}

pub async fn sync_all(shared: &Shared, keyring: Option<&Keyring>) {
    let store = &shared.store;
    let settings = Settings::load();
    settings.apply_timezone();
    shared.status().syncing = true;
    shared.emit("SyncStarted", None).await;
    let mut errors = Vec::new();
    let mut changed = false;
    for acc in store.accounts().unwrap_or_default().into_iter().filter(|a| a.enabled) {
        let res = backends::sync_account(store, &acc, &settings, keyring).await;
        match res {
            Ok(rep) => {
                tracing::info!(
                    "Abgleich {} ({}): {} geholt, {} gesendet, {} Konflikte",
                    acc.name,
                    acc.kind.as_str(),
                    rep.downloaded,
                    rep.uploaded,
                    rep.conflicts
                );
                changed |= rep.downloaded + rep.uploaded + rep.deleted_local + rep.deleted_remote + rep.conflicts > 0;
                let msg = (!rep.errors.is_empty()).then(|| tf!(NEntriesErr, rep.errors.len(), rep.errors.join("; ")));
                let _ = store.set_account_sync_result(&acc.id, msg.as_deref());
                if let Some(m) = msg {
                    errors.push(AccountError { account: acc.id.clone(), name: acc.name.clone(), message: m });
                }
            }
            Err(e) => {
                let m = format!("{e:#}");
                tracing::warn!("Abgleich {} fehlgeschlagen: {m}", acc.name);
                let _ = store.set_account_sync_result(&acc.id, Some(&m));
                errors.push(AccountError { account: acc.id.clone(), name: acc.name.clone(), message: m });
            }
        }
    }
    let json = {
        let mut st = shared.status();
        st.syncing = false;
        st.last_sync = Some(Utc::now());
        st.errors = errors;
        drop(st);
        shared.status_json()
    };
    shared.alarm_kick.notify_one();
    if changed {
        shared.emit("Changed", None).await;
    }
    shared.emit("SyncFinished", Some(&json)).await;
}
