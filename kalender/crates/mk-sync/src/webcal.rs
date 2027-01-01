// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Abonnierte Kalender (webcal/https, nur lesen).
//!
//! Je Konto ein Kalender (`remote_id = "feed"`, schreibgeschützt). Einträge: `remote_id = UID`.
//! Abrufe mit `If-None-Match`/`If-Modified-Since`; nie öfter als `config.refresh_min`
//! (Standard 360 Minuten) bzw. das `REFRESH-INTERVAL` des Anbieters (RFC 7986), je nachdem,
//! was größer ist. Die Daten gelten als unsicher (Größen- und Strukturlimits des Parsers).

use mk_core::i18n::{Tx, tf};
use std::collections::HashSet;

use anyhow::{Result, anyhow};
use chrono::Utc;
use mk_core::settings::Settings;
use mk_core::store::{Account, Calendar, Store};
use mk_core::{colors, ical, model};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::SyncReport;
use crate::http;

/// Standard-Abrufabstand in Minuten.
pub const DEFAULT_REFRESH_MIN: u64 = 360;
/// Kleinster erlaubter Abstand (Schutz des Anbieters).
pub const MIN_REFRESH_MIN: u64 = 15;
/// Größter beachteter Abstand aus dem Feed (eine Woche).
const MAX_FEED_REFRESH_MIN: u64 = 7 * 24 * 60;

/// Wartezeit zwischen zwei Abrufen in Minuten.
pub fn refresh_minutes(account: &Account) -> u64 {
    let cfg = account.config.get("refresh_min").and_then(Value::as_u64).unwrap_or(DEFAULT_REFRESH_MIN);
    let feed = account.state.get("feed_refresh_min").and_then(Value::as_u64).unwrap_or(0).min(MAX_FEED_REFRESH_MIN);
    cfg.max(feed).max(MIN_REFRESH_MIN)
}

/// Ist ein Abruf fällig?
pub fn due(account: &Account) -> bool {
    match account.state.get("last_fetch").and_then(Value::as_i64) {
        Some(t) => Utc::now().timestamp() - t >= (refresh_minutes(account) * 60) as i64,
        None => true,
    }
}

fn save_state(store: &Store, account_id: &str, f: impl FnOnce(&mut Value)) -> Result<()> {
    let mut a = store.account(account_id)?;
    if !a.state.is_object() {
        a.state = json!({});
    }
    f(&mut a.state);
    store.update_account(&a)
}

/// Lädt das Abonnement, falls fällig, und übernimmt alle Einträge.
pub async fn sync_account(store: &Store, account: &Account, settings: &Settings) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    if !due(account) {
        return Ok(report);
    }
    let raw = account.config.get("url").and_then(Value::as_str).ok_or_else(|| anyhow!(Tx::SubNoUrl.s()))?;
    let allow_http = http::http_allowed(settings, raw);
    let url = http::check_url(raw, allow_http)?;
    let mut headers = vec![("Accept", "text/calendar, */*;q=0.5".to_string())];
    for (header, key) in [("If-None-Match", "etag"), ("If-Modified-Since", "last_modified")] {
        if let Some(v) = account.state.get(key).and_then(Value::as_str) {
            headers.push((header, v.to_string()));
        }
    }
    let resp = http::get_following(&url, allow_http, &headers).await?;
    let now = Utc::now().timestamp();
    if resp.status() == StatusCode::NOT_MODIFIED {
        save_state(store, &account.id, |s| s["last_fetch"] = json!(now))?;
        return Ok(report);
    }
    if !resp.status().is_success() {
        let st = resp.status();
        let body = http::body_limited(resp).await.unwrap_or_default();
        return Err(anyhow!(tf!(SubLoadFail, http::classify(st, &body))));
    }
    let new_etag = resp.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string);
    let new_lm = resp.headers().get("last-modified").and_then(|v| v.to_str().ok()).map(str::to_string);
    let text = http::body_limited(resp).await?;
    let vcal = ical::parse_calendar(&text).map_err(|e| anyhow!(tf!(SubBad, e)))?;

    let feed_refresh = vcal
        .text("REFRESH-INTERVAL")
        .or_else(|| vcal.text("X-PUBLISHED-TTL"))
        .and_then(|d| ical::parse_duration(&d).ok())
        .map(|d| d.num_minutes().max(0) as u64);

    // Kalender anlegen bzw. aktualisieren (Name/Farbe des Nutzers bleiben erhalten).
    let existing = store.calendars_of(&account.id)?.into_iter().find(|c| c.remote_id == "feed");
    let objects = model::split_objects(&vcal);
    let has_events = objects.iter().any(|o| o.children_named("VEVENT").next().is_some());
    let has_tasks = objects.iter().any(|o| o.children_named("VTODO").next().is_some());
    let mut cal = existing.unwrap_or_else(|| {
        let name = vcal.text("X-WR-CALNAME").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| account.name.clone());
        let color = vcal
            .text("COLOR")
            .or_else(|| vcal.text("X-APPLE-CALENDAR-COLOR"))
            .and_then(|c| colors::normalize(&c))
            .unwrap_or_else(|| colors::LOCAL_DEFAULT.to_string());
        Calendar::new(&account.id, "feed", name.trim(), &color)
    });
    cal.readonly = true;
    cal.supports_events = has_events || !has_tasks;
    cal.supports_tasks = has_tasks;
    let cal = store.upsert_calendar(&cal)?;

    let mut seen: HashSet<String> = HashSet::new();
    for obj in objects {
        let Some((_, uid)) = model::detect(&obj) else { continue };
        if uid.is_empty() || !seen.insert(uid.clone()) {
            continue;
        }
        let ics = obj.to_ics();
        if let Some(old) = store.item_by_remote(&cal.id, &uid)?
            && old.ics == ics && !old.deleted {
                continue;
            }
        match store.upsert_remote(&cal.id, &uid, None, &ics, Value::Null) {
            Ok(true) => report.downloaded += 1,
            Ok(false) => {}
            Err(e) => report.errors.push(format!("{uid}: {e:#}")),
        }
    }
    for it in store.items_of(&cal.id)? {
        if it.remote_id.as_ref().is_none_or(|r| !seen.contains(r)) && store.purge_if_clean(&it.id)? {
            report.deleted_local += 1;
        }
    }

    save_state(store, &account.id, |s| {
        s["last_fetch"] = json!(now);
        s["etag"] = json!(new_etag);
        s["last_modified"] = json!(new_lm);
        s["feed_refresh_min"] = json!(feed_refresh);
    })?;
    Ok(report)
}
