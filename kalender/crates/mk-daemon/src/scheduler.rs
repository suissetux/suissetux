// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Erinnerungen planen und anzeigen.
//!
//! Der Zeitplan richtet sich nach der Uhrzeit (nicht nach einem Zähler): Nach Standby,
//! Ruhezustand oder Zeitumstellung werden verpasste Erinnerungen sofort nachgeholt.

use mk_core::i18n::Tx;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Utc};
use futures_util::StreamExt;
use mk_core::alarms::{self, PendingAlarm};
use mk_core::settings::Settings;

use crate::notify::{self, NotificationsProxy, Options};
use crate::shared::Shared;

const META_LAST: &str = "alarm_last_check";

fn snooze_minutes(s: &Settings) -> i64 {
    s.erinnerungen.schlummern_min.iter().copied().find(|m| *m > 0).unwrap_or(10)
}

async fn notifications(conn: &zbus::Connection) -> NotificationsProxy<'static> {
    loop {
        match NotificationsProxy::new(conn).await {
            Ok(p) => return p,
            Err(e) => {
                tracing::warn!("Benachrichtigungsdienst nicht erreichbar: {e}");
                tokio::time::sleep(StdDuration::from_secs(5)).await;
            }
        }
    }
}

/// Plant und zeigt Erinnerungen. Läuft endlos (überwacht durch [`crate::supervisor`]).
pub async fn run(shared: Arc<Shared>, conn: zbus::Connection) -> anyhow::Result<()> {
    let proxy = notifications(&conn).await;
    let mut caps: Vec<String> = Vec::new();

    let store = &shared.store;
    let mut last_check: DateTime<Utc> = store
        .meta_get(META_LAST)
        .and_then(|v| v.parse::<i64>().ok())
        .and_then(|t| DateTime::from_timestamp(t, 0))
        .unwrap_or_else(Utc::now);
    let mut last_prune = Utc::now() - Duration::days(2);
    loop {
        let settings = Settings::load();
        settings.apply_timezone();
        let tz = settings.timezone();
        let now = Utc::now();
        let floor = now - Duration::hours(settings.erinnerungen.nachholen_stunden.max(0));
        let since = last_check.max(floor).min(now);
        // Regulär fällige Erinnerungen seit der letzten Prüfung, dazu nachträglich eingetroffene
        // Termine (z. B. per Abgleich), deren Erinnerungszeit schon vorbei ist, die aber noch laufen.
        let due = alarms::due(store, &settings, since, now).map(|mut list| {
            if since > floor {
                if let Ok(late) = alarms::due(store, &settings, floor, since) {
                    list.extend(late.into_iter().filter(|a| {
                        !a.snoozed && a.kind == mk_core::model::ItemKind::Event && a.end.or(a.start).is_some_and(|e| e > now)
                    }));
                }
                list.sort_by_key(|a| a.at);
                list.dedup_by(|a, b| a.key == b.key);
            }
            list
        });
        match due {
            Ok(list) => {
                if caps.is_empty() && !list.is_empty() {
                    // Der Benachrichtigungsdienst startet bei der Anmeldung evtl. erst nach uns.
                    caps = proxy.get_capabilities().await.unwrap_or_default();
                    tracing::info!("Benachrichtigungsdienst: {}", caps.join(", "));
                }
                let markup = caps.iter().any(|c| c == "body-markup");
                let actions = caps.is_empty() || caps.iter().any(|c| c == "actions");
                let opts = Options {
                    persistent: settings.erinnerungen.bis_bestaetigt,
                    sound: settings.erinnerungen.ton,
                    snooze_min: snooze_minutes(&settings),
                    markup,
                    actions,
                };
                for a in list {
                    // Bereits sichtbare Benachrichtigung für dieselbe Erinnerung ersetzen statt doppeln.
                    let old: Vec<u32> = shared.notes().iter().filter(|(_, v)| v.key == a.key).map(|(k, _)| *k).collect();
                    for id in old {
                        shared.notes().remove(&id);
                        let _ = proxy.close_notification(id).await;
                    }
                    match notify::show(&proxy, &a, now, &tz, &opts).await {
                        Ok(id) => {
                            tracing::info!("Erinnerung angezeigt (Eintrag {})", a.item_id);
                            shared.notes().insert(id, a.clone());
                            if let Err(e) = alarms::mark_fired(store, &a, now) {
                                tracing::warn!("Erinnerungsstatus nicht gespeichert: {e}");
                            }
                        }
                        Err(e) => tracing::warn!("Benachrichtigung fehlgeschlagen: {e}"),
                    }
                }
            }
            Err(e) => tracing::warn!("Erinnerungen konnten nicht berechnet werden: {e}"),
        }
        last_check = now;
        let _ = store.meta_set(META_LAST, &now.timestamp().to_string());
        if now - last_prune > Duration::days(1) {
            let _ = store.prune_alarm_state(now - Duration::days(60));
            last_prune = now;
        }
        let next = alarms::next_at(store, &settings, now, Duration::days(2)).ok().flatten();
        let version = store.data_version();

        // Warten: kurze Takte, damit Standby, Zeitsprünge und Änderungen schnell bemerkt werden.
        loop {
            tokio::select! {
                _ = tokio::time::sleep(StdDuration::from_secs(2)) => {}
                _ = shared.alarm_kick.notified() => break,
            }
            let n = Utc::now();
            if next.is_some_and(|t| t <= n) || store.data_version() != version || n - now > Duration::seconds(60) || n < now {
                break;
            }
        }
    }
}

/// Reagiert auf Knöpfe und Schliessen der Benachrichtigungen. `Err` = Sitzungsbus getrennt.
pub async fn listen(shared: Arc<Shared>, conn: zbus::Connection) -> anyhow::Result<()> {
    let proxy = notifications(&conn).await;
    let (mut acts, mut closed) = loop {
        match (proxy.receive_action_invoked().await, proxy.receive_notification_closed().await) {
            (Ok(a), Ok(c)) => break (a, c),
            // Erinnern geht auch ohne Knöpfe: weiter versuchen, aber den Dienst nicht beenden.
            (Err(e), _) | (_, Err(e)) => tracing::warn!("Aktionen der Benachrichtigungen nicht verfügbar: {e}"),
        }
        tokio::time::sleep(StdDuration::from_secs(30)).await;
    };
    loop {
        tokio::select! {
            Some(sig) = acts.next() => {
                if let Ok(args) = sig.args() {
                    let id = args.id;
                    let key = args.action_key.to_string();
                    let alarm = shared.notes().remove(&id);
                    if let Some(a) = alarm {
                        handle_action(&shared, &a, &key);
                        let _ = proxy.close_notification(id).await;
                    }
                }
            }
            Some(sig) = closed.next() => {
                if let Ok(args) = sig.args() {
                    let alarm = shared.notes().remove(&args.id);
                    // 2 = vom Benutzer geschlossen → als gesehen bestätigen
                    if let (Some(a), 2) = (alarm, args.reason) {
                        let _ = alarms::dismiss(&shared.store, &a.key, &a.item_id);
                    }
                }
            }
            else => anyhow::bail!(Tx::BusLost.s()),
        }
    }
}

pub fn handle_action(shared: &Shared, a: &PendingAlarm, action: &str) {
    let store = &shared.store;
    match action {
        "snooze" => {
            let m = snooze_minutes(&Settings::load());
            let _ = alarms::snooze(store, &a.key, &a.item_id, Utc::now() + Duration::minutes(m));
            shared.alarm_kick.notify_one();
        }
        "done" => {
            if let Err(e) = mk_core::edit::set_task_done(store, &a.item_id, true) {
                tracing::warn!("Aufgabe nicht erledigt: {e}");
            }
            let _ = alarms::dismiss(store, &a.key, &a.item_id);
            shared.sync_kick.notify_one();
        }
        "dismiss" => {
            let _ = alarms::dismiss(store, &a.key, &a.item_id);
        }
        _ => {
            // "default" bzw. „Öffnen“: Eintrag in der Oberfläche zeigen.
            let _ = alarms::dismiss(store, &a.key, &a.item_id);
            open_item(&a.item_id);
        }
    }
}

pub fn open_item(item_id: &str) {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("suicalendar")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| "suicalendar".into());
    match std::process::Command::new(exe).arg("--item").arg(item_id).spawn() {
        // Auf das Ende warten, damit kein Zombie-Prozess zurückbleibt.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => tracing::warn!("Oberfläche konnte nicht gestartet werden: {e}"),
    }
}
