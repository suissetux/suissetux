// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zugangsdaten im Schlüsselbund (Secret Service, z. B. KWallet oder GNOME Keyring).
//!
//! Passwörter und Tokens werden NIE in Dateien, der Datenbank oder Protokollen gespeichert.

use mk_core::i18n::tf;
use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Result, anyhow};

/// Schnittstelle, damit Tests ohne echten Schlüsselbund laufen können.
#[allow(async_fn_in_trait)]
pub trait SecretStore: Send + Sync {
    async fn get(&self, account_id: &str, kind: &str) -> Result<Option<String>>;
    async fn set(&self, account_id: &str, kind: &str, label: &str, secret: &str) -> Result<()>;
    async fn delete(&self, account_id: &str) -> Result<()>;
}

/// Echter Schlüsselbund über D-Bus.
pub struct Keyring {
    inner: oo7::Keyring,
}

const APP_ATTR: &str = "suicalendar";
/// Einträge von Mint-Kalender werden bei Bedarf gelesen und kopiert, nie geändert.
const ALT_ATTR: &str = "mint-kalender";

/// KWallet bietet `org.freedesktop.secrets` an, lässt sich unter diesem Namen aber nicht starten.
/// Läuft es noch nicht (z. B. Anmeldung ohne Passwort), über seinen eigenen Namen wecken.
async fn wecken() {
    const KDE: &str = "org.kde.secretservicecompat";
    let versuch = async {
        let c = zbus::Connection::session().await?;
        let d = zbus::fdo::DBusProxy::new(&c).await?;
        let name = zbus::names::BusName::try_from("org.freedesktop.secrets")?;
        if d.name_has_owner(name.clone()).await? || !d.list_activatable_names().await?.iter().any(|n| n.as_str() == KDE) {
            return zbus::Result::Ok(());
        }
        // Kurz nach der Anmeldung: Die Entsperrung durch die Anmeldung hat Vorrang
        for _ in 0..30 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            if d.name_has_owner(name.clone()).await? {
                return Ok(());
            }
        }
        d.start_service_by_name(zbus::names::WellKnownName::try_from(KDE)?, 0).await?;
        // Den allgemeinen Namen meldet KWallet kurz danach an
        for _ in 0..30 {
            if d.name_has_owner(name.clone()).await? {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        Ok(())
    };
    if let Err(e) = versuch.await {
        tracing::debug!("Schlüsselbund nicht geweckt: {e}");
    }
}

impl Keyring {
    pub async fn open() -> Result<Self> {
        wecken().await;
        let inner = oo7::Keyring::new().await.map_err(|e| anyhow!(tf!(KeyringGone, e)))?;
        Ok(Keyring { inner })
    }

    async fn lesen(&self, app: &str, account_id: &str, kind: &str) -> Result<Option<String>> {
        let attrs = HashMap::from([("application", app), ("account", account_id), ("kind", kind)]);
        let _ = self.inner.unlock().await;
        let items = self.inner.search_items(&attrs).await.map_err(|e| anyhow!(tf!(KeyringErr, e)))?;
        let Some(item) = items.into_iter().next() else { return Ok(None) };
        let _ = item.unlock().await;
        let secret = item.secret().await.map_err(|e| anyhow!(tf!(KeyringErr, e)))?;
        Ok(Some(String::from_utf8_lossy(&secret).into_owned()))
    }
}

impl SecretStore for Keyring {
    async fn get(&self, account_id: &str, kind: &str) -> Result<Option<String>> {
        if let Some(s) = self.lesen(APP_ATTR, account_id, kind).await? {
            return Ok(Some(s));
        }
        let Some(s) = self.lesen(ALT_ATTR, account_id, kind).await? else { return Ok(None) };
        self.set(account_id, kind, "SuiCalendar", &s).await?;
        Ok(Some(s))
    }

    async fn set(&self, account_id: &str, kind: &str, label: &str, secret: &str) -> Result<()> {
        let attrs = HashMap::from([("application", APP_ATTR), ("account", account_id), ("kind", kind)]);
        let _ = self.inner.unlock().await;
        self.inner
            .create_item(label, &attrs, secret.as_bytes(), true)
            .await
            .map_err(|e| anyhow!(tf!(KeyringErr, e)))?;
        Ok(())
    }

    async fn delete(&self, account_id: &str) -> Result<()> {
        let attrs = HashMap::from([("application", APP_ATTR), ("account", account_id)]);
        self.inner.delete(&attrs).await.map_err(|e| anyhow!(tf!(KeyringErr, e)))?;
        Ok(())
    }
}

/// Nur für Tests: Geheimnisse im Speicher.
#[derive(Default)]
pub struct MemorySecrets {
    map: Mutex<HashMap<(String, String), String>>,
}

impl SecretStore for MemorySecrets {
    async fn get(&self, account_id: &str, kind: &str) -> Result<Option<String>> {
        Ok(self.map.lock().unwrap().get(&(account_id.to_string(), kind.to_string())).cloned())
    }
    async fn set(&self, account_id: &str, kind: &str, _label: &str, secret: &str) -> Result<()> {
        self.map.lock().unwrap().insert((account_id.to_string(), kind.to_string()), secret.to_string());
        Ok(())
    }
    async fn delete(&self, account_id: &str) -> Result<()> {
        self.map.lock().unwrap().retain(|(a, _), _| a != account_id);
        Ok(())
    }
}
