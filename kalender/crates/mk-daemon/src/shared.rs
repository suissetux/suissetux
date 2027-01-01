// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gemeinsamer Zustand des Dienstes.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use chrono::{DateTime, Utc};
use mk_core::alarms::PendingAlarm;
use mk_core::store::Store;
use serde::Serialize;
use tokio::sync::Notify;

pub const BUS_NAME: &str = "org.suissetux.Calendar.Dienst";
pub const OBJECT_PATH: &str = "/org/suissetux/Calendar/Dienst";
pub const INTERFACE: &str = "org.suissetux.Calendar.Dienst1";

#[derive(Debug, Clone, Default, Serialize)]
pub struct AccountError {
    pub account: String,
    pub name: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub syncing: bool,
    pub last_sync: Option<DateTime<Utc>>,
    pub errors: Vec<AccountError>,
    pub pending: i64,
    pub login: Option<String>,
}

pub struct Shared {
    pub store: Store,
    /// Sofortigen Abgleich anstoßen
    pub sync_kick: Notify,
    /// Erinnerungsplanung neu berechnen
    pub alarm_kick: Notify,
    status: Mutex<Status>,
    /// Offene Benachrichtigungen: ID → Erinnerung
    notes: Mutex<HashMap<u32, PendingAlarm>>,
    pub conn: OnceLock<zbus::Connection>,
}

impl Shared {
    pub fn new(store: Store) -> Self {
        Shared {
            store,
            sync_kick: Notify::new(),
            alarm_kick: Notify::new(),
            status: Mutex::new(Status::default()),
            notes: Mutex::new(HashMap::new()),
            conn: OnceLock::new(),
        }
    }

    /// Stürzt eine Aufgabe ab, während sie die Sperre hält, sollen die anderen weiterlaufen.
    pub fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn notes(&self) -> MutexGuard<'_, HashMap<u32, PendingAlarm>> {
        self.notes.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status_json(&self) -> String {
        let mut st = self.status().clone();
        st.pending = self.store.dirty_count();
        serde_json::to_string(&st).unwrap_or_else(|_| "{}".into())
    }

    /// Signal an alle Oberflächen senden (Fehler werden ignoriert).
    pub async fn emit(&self, name: &str, arg: Option<&str>) {
        if let Some(c) = self.conn.get() {
            let r = match arg {
                Some(a) => c.emit_signal(None::<&str>, OBJECT_PATH, INTERFACE, name, &(a,)).await,
                None => c.emit_signal(None::<&str>, OBJECT_PATH, INTERFACE, name, &()).await,
            };
            if let Err(e) = r {
                tracing::debug!("Signal {name} nicht gesendet: {e}");
            }
        }
    }
}
