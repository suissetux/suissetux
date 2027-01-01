// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Synchronisation: gemeinsamer HTTP-Client, Schlüsselbund, CalDAV/Nextcloud, lokale vdir-Kalender
//! und Abonnements (webcal).

pub mod caldav;
pub mod davxml;
pub mod http;
pub mod nextcloud;
pub mod secrets;
pub mod vdir;
pub mod webcal;

use mk_core::i18n::tf;
use std::collections::HashSet;

use mk_core::store::{Calendar, Store};

/// Entscheidet über lokale Kalender, die in der Kalenderliste des Servers fehlen.
///
/// - Liste nicht verlässlich (`reliable = false`: leer, unvollständig): nichts löschen.
/// - Ungesendete Änderungen im Kalender: nicht löschen, melden.
/// - Sonst wurde er auf dem Server entfernt → lokal entfernen.
///
/// Rückgabe: IDs der behaltenen Kalender. Sie dürfen in diesem Lauf nicht abgeglichen werden,
/// denn der Server kennt sie (gerade) nicht.
pub fn remove_missing<'a>(store: &Store, missing: impl IntoIterator<Item = &'a Calendar>, reliable: bool, report: &mut SyncReport) -> anyhow::Result<HashSet<String>> {
    let mut kept = HashSet::new();
    for k in missing {
        if !reliable {
            report.errors.push(tf!(CalMissingInReply, k.name));
        } else {
            match store.delete_calendar_if_clean(&k.id)? {
                0 => {
                    tracing::info!(calendar = k.id, "Kalender auf dem Server entfernt, lokal gelöscht");
                    continue;
                }
                n => report.errors.push(tf!(CalGoneKept, k.name, n)),
            }
        }
        kept.insert(k.id.clone());
    }
    Ok(kept)
}

/// Ergebnis eines Abgleichs.
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SyncReport {
    pub downloaded: usize,
    pub uploaded: usize,
    pub deleted_remote: usize,
    pub deleted_local: usize,
    pub conflicts: usize,
    /// Nicht fatale Fehler (einzelne Einträge); fatale Fehler kommen als `Err`.
    pub errors: Vec<String>,
}

impl SyncReport {
    pub fn merge(&mut self, o: SyncReport) {
        self.downloaded += o.downloaded;
        self.uploaded += o.uploaded;
        self.deleted_remote += o.deleted_remote;
        self.deleted_local += o.deleted_local;
        self.conflicts += o.conflicts;
        self.errors.extend(o.errors);
    }
}
