// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Google Tasks API v1: Aufgabenlisten und Aufgaben.
//!
//! Google Tasks kennt nur Titel, Notizen, Datum (ohne Uhrzeit!), erledigt und Unteraufgaben.
//! Alles andere (Uhrzeit, Priorität, Erinnerungen, Wiederholung, Kategorien …) bleibt nur im
//! lokalen ICS und wird beim Übernehmen der Serverfassung eingemischt statt verworfen.

use mk_core::i18n::{Tx, tf};
use std::collections::HashSet;

use anyhow::{Result, anyhow};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use mk_core::colors;
use mk_core::ical::{Component, IcalTime, Property};
use mk_core::model::{self, ItemKind, TaskData};
use mk_core::settings::Settings;
use mk_core::store::{Account, Calendar, Item, Store};
use mk_sync::SyncReport;
use mk_sync::secrets::SecretStore;
use reqwest::Method;
use serde_json::{Map, Value, json};

use crate::client::{GoogleClient, api_url, is_unauthorized};

pub const PREFIX: &str = "tasks:";

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Gleicht die Aufgabenlisten ab (→ Kalender mit `remote_id = "tasks:<id>"`).
/// Rückgabe: Listen, die behalten, aber jetzt nicht abgeglichen werden (siehe `remove_missing`).
pub(crate) async fn sync_lists<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, account: &Account, rep: &mut SyncReport) -> Result<HashSet<String>> {
    let url = api_url(&c.ep.tasks_base, &["users", "@me", "lists"])?;
    let (items, _) = c.list_all(&url, &[("maxResults", "100".into())]).await?;
    let existing = store.calendars_of(&account.id)?;
    let mut seen = HashSet::new();
    for (i, e) in items.iter().enumerate() {
        let id = s(e, "id");
        if id.is_empty() {
            continue;
        }
        let rid = format!("{PREFIX}{id}");
        seen.insert(rid.clone());
        let title = match s(e, "title") {
            "" => Tx::Tasks.s(),
            t => t,
        };
        let mut k = existing.iter().find(|k| k.remote_id == rid).cloned().unwrap_or_else(|| {
            // Google kennt keine Listenfarben → lokale Farbe aus der Google-Kalenderpalette.
            let color = colors::GOOGLE_CALENDAR_COLORS[(15 + i * 5) % colors::GOOGLE_CALENDAR_COLORS.len()];
            let mut k = Calendar::new(&account.id, &rid, title, color);
            k.sort = 1000 + i as i64;
            k
        });
        k.name = title.to_string();
        k.supports_events = false;
        k.supports_tasks = true;
        k.readonly = false;
        k.extra = e.clone();
        store.upsert_calendar(&k)?;
    }
    // Die Standardliste lässt sich bei Google nicht löschen: Eine leere Antwort ist eine Störung.
    let missing = existing.iter().filter(|k| k.remote_id.starts_with(PREFIX) && !seen.contains(&k.remote_id));
    mk_sync::remove_missing(store, missing, !seen.is_empty(), rep)
}

fn list_id(cal: &Calendar) -> &str {
    cal.remote_id.strip_prefix(PREFIX).unwrap_or(&cal.remote_id)
}

fn tasks_url<S: SecretStore>(c: &GoogleClient<'_, S>, cal: &Calendar, id: Option<&str>, tail: Option<&str>) -> Result<url::Url> {
    let lid = list_id(cal);
    let mut segs = vec!["lists", lid, "tasks"];
    if let Some(i) = id {
        segs.push(i);
    }
    if let Some(t) = tail {
        segs.push(t);
    }
    api_url(&c.ep.tasks_base, &segs)
}

/// Datum aus Google `due` (`2026-12-24T00:00:00.000Z` – nur das Datum zählt).
pub fn due_date(v: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(v.get(..10)?, "%Y-%m-%d").ok()
}

fn rfc_to_utc(v: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(v).ok().map(|d| d.with_timezone(&Utc))
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Schreibt eine Google-Aufgabe in eine VTODO-Komponente und behält lokale Zusatzfelder.
pub fn apply_task(t: &Value, comp: &mut Component, parent_uid: Option<String>, tz: &Tz) {
    let mut td = TaskData::from_component(comp).unwrap_or_else(|| TaskData::new(""));
    if td.uid.is_empty() || comp.prop("UID").is_none() {
        td.uid = format!("{}@tasks.google.com", s(t, "id"));
    }
    td.summary = s(t, "title").to_string();
    td.description = s(t, "notes").to_string();
    if s(t, "status") == "completed" {
        if td.status != "CANCELLED" {
            td.status = "COMPLETED".into();
        }
        td.percent = 100;
        td.completed = rfc_to_utc(s(t, "completed")).or(td.completed).or_else(|| Some(Utc::now()));
    } else {
        if matches!(td.status.as_str(), "COMPLETED" | "CANCELLED") {
            td.status = "NEEDS-ACTION".into();
        }
        if td.percent == 100 {
            td.percent = 0;
        }
        td.completed = None;
    }
    // Fälligkeit: Google liefert nur das Datum. Gleiches Datum → lokale Uhrzeit behalten.
    td.due = match due_date(s(t, "due")) {
        Some(d) if td.due.as_ref().is_some_and(|x| x.date(tz) == d) => td.due.clone(),
        Some(d) => Some(IcalTime::Date(d)),
        None => None,
    };
    td.parent = parent_uid;
    let pos = s(t, "position");
    td.sort_order = pos.trim_start_matches('0').parse::<i64>().ok().or(if pos.is_empty() { None } else { Some(0) });
    td.apply_to(comp);
    let set = |c: &mut Component, name: &str, v: &str| {
        if v.is_empty() {
            c.remove(name)
        } else {
            c.set(Property::new(name, v))
        }
    };
    set(comp, "X-GOOGLE-POSITION", pos);
    set(comp, "X-GOOGLE-WEBVIEWLINK", s(t, "webViewLink"));
    let deadline = t
        .get("deadline")
        .and_then(|d| Some(format!("{:04}{:02}{:02}", d.get("year")?.as_i64()?, d.get("month")?.as_i64()?, d.get("day")?.as_i64()?)))
        .unwrap_or_default();
    set(comp, "X-GOOGLE-DEADLINE", &deadline);
    if let Some(u) = rfc_to_utc(s(t, "updated")) {
        let st = u.format("%Y%m%dT%H%M%SZ").to_string();
        comp.set(Property::new("LAST-MODIFIED", st.clone()));
        comp.set(Property::new("DTSTAMP", st));
    }
}

/// Abgeleitete Google-Felder einer VTODO-Komponente (`_parent` = UID der Elternaufgabe).
pub fn derive_task(comp: &Component, tz: &Tz) -> Value {
    let Some(td) = TaskData::from_component(comp) else { return json!({}) };
    let mut m = Map::new();
    m.insert("title".into(), json!(truncate(&td.summary, 1024)));
    m.insert("notes".into(), json!(truncate(&td.description, 8192)));
    let done = matches!(td.status.as_str(), "COMPLETED" | "CANCELLED") || td.completed.is_some();
    m.insert("status".into(), json!(if done { "completed" } else { "needsAction" }));
    m.insert(
        "due".into(),
        td.due.as_ref().map(|d| json!(format!("{}T00:00:00.000Z", d.date(tz).format("%Y-%m-%d")))).unwrap_or(Value::Null),
    );
    m.insert("_parent".into(), td.parent.map(Value::String).unwrap_or(Value::Null));
    Value::Object(m)
}

fn parent_uid(store: &Store, cal: &Calendar, t: &Value) -> Result<Option<String>> {
    let p = s(t, "parent");
    if p.is_empty() {
        return Ok(None);
    }
    Ok(Some(match store.item_by_remote(&cal.id, p)? {
        Some(it) => it.uid,
        None => format!("{p}@tasks.google.com"),
    }))
}

fn parent_remote(store: &Store, cal: &Calendar, uid: Option<&str>) -> Result<Option<String>> {
    let Some(uid) = uid else { return Ok(None) };
    Ok(store.item_by_uid(&cal.id, uid)?.and_then(|i| i.remote_id))
}

/// Baut das ICS aus Serverdaten auf Basis des vorhandenen lokalen Eintrags.
fn build_task(existing: Option<&Item>, t: &Value, parent: Option<String>, tz: &Tz) -> (String, Value) {
    let mut cal = existing
        .and_then(|e| e.calendar().ok())
        .filter(|c| model::master(c, ItemKind::Task).is_some())
        .unwrap_or_else(model::new_calendar);
    let idx = match cal.children.iter().position(|c| c.name == "VTODO") {
        Some(i) => i,
        None => {
            let mut c = Component::new("VTODO");
            if let Some(u) = rfc_to_utc(s(t, "updated")) {
                c.push(Property::new("CREATED", u.format("%Y%m%dT%H%M%SZ").to_string()));
            }
            cal.children.push(c);
            cal.children.len() - 1
        }
    };
    apply_task(t, &mut cal.children[idx], parent, tz);
    let derived = derive_task(&cal.children[idx], tz);
    (cal.to_ics(), json!({"google": "task", "task": t, "derived": derived}))
}

/// Aufgaben einer Liste abgleichen: erst hochladen, dann herunterladen.
pub(crate) async fn sync_tasks<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, settings: &Settings) -> Result<SyncReport> {
    let tz = settings.timezone();
    let mut rep = SyncReport::default();
    for item in store.dirty_items(&cal.id)? {
        if let Err(e) = push_task(c, store, cal, &tz, &item, &mut rep).await {
            if is_unauthorized(&e) {
                return Err(e);
            }
            rep.errors.push(format!("{}: {e:#}", cal.name));
        }
    }
    pull_tasks(c, store, cal, &tz, &mut rep).await?;
    Ok(rep)
}

async fn pull_tasks<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, tz: &Tz, rep: &mut SyncReport) -> Result<()> {
    let current = store.calendar(&cal.id)?;
    let started = Utc::now();
    let last_full = current.sync_token.as_deref().and_then(rfc_to_utc);
    let since = current.ctag.as_deref().and_then(rfc_to_utc);
    // Google Tasks hat kein Sync-Token: updatedMin mit 5 min Sicherheitsabstand, täglich Vollabgleich.
    let full = since.is_none() || last_full.is_none_or(|t| started - t > Duration::hours(24));
    let mut q: Vec<(&str, String)> = vec![
        ("showDeleted", "true".into()),
        ("showHidden", "true".into()),
        ("showCompleted", "true".into()),
        ("maxResults", "100".into()),
    ];
    if let (false, Some(t)) = (full, since) {
        q.push(("updatedMin", (t - Duration::minutes(5)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)));
    }
    let (mut items, _) = c.list_all(&tasks_url(c, cal, None, None)?, &q).await?;
    // Elternaufgaben zuerst, damit Unteraufgaben deren UID finden.
    items.sort_by_key(|t| !s(t, "parent").is_empty());
    let mut seen = HashSet::new();
    let mut incomplete = false;
    for t in &items {
        let id = s(t, "id");
        if id.is_empty() {
            continue;
        }
        let existing = store.item_by_remote(&cal.id, id)?;
        if t.get("deleted").and_then(Value::as_bool) == Some(true) {
            if existing.as_ref().is_some_and(|e| !e.dirty) {
                rep.deleted_local += 1;
            }
            store.purge_remote(&cal.id, id)?;
            continue;
        }
        seen.insert(id.to_string());
        if let Some(e) = &existing {
            if e.dirty {
                incomplete = true;
                continue;
            }
            if e.etag.is_some() && e.etag.as_deref() == t.get("etag").and_then(Value::as_str) {
                continue;
            }
        }
        let parent = parent_uid(store, cal, t)?;
        let (ics, extra) = build_task(existing.as_ref(), t, parent, tz);
        match store.upsert_remote(&cal.id, id, t.get("etag").and_then(Value::as_str), &ics, extra) {
            Ok(true) => rep.downloaded += 1,
            Ok(false) => incomplete = true,
            Err(e) => rep.errors.push(tf!(GTaskFail, cal.name, format!("{:#}", e))),
        }
    }
    if full {
        for it in store.items_of(&cal.id)? {
            if it.remote_id.as_ref().is_some_and(|r| !seen.contains(r)) && store.purge_if_clean(&it.id)? {
                rep.deleted_local += 1;
            }
        }
    }
    if !incomplete {
        let stamp = started.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let full_stamp = if full { Some(stamp.clone()) } else { current.sync_token.clone() };
        store.set_calendar_sync(&cal.id, full_stamp.as_deref(), Some(&stamp))?;
    }
    Ok(())
}

async fn fetch_task<S: SecretStore>(c: &GoogleClient<'_, S>, cal: &Calendar, id: &str) -> Result<Option<Value>> {
    let r = c.call(Method::GET, &tasks_url(c, cal, Some(id), None)?, &[], None, None).await?;
    match r.status.as_u16() {
        200 => {
            let v = r.json()?;
            Ok((v.get("deleted").and_then(Value::as_bool) != Some(true)).then_some(v))
        }
        404 | 410 => Ok(None),
        _ => Err(r.error()),
    }
}

async fn task_conflict<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, tz: &Tz, item: &Item, rep: &mut SyncReport) -> Result<()> {
    rep.conflicts += 1;
    let rid = item.remote_id.clone().unwrap_or_default();
    let server = fetch_task(c, cal, &rid).await?;
    let Some(t) = server else {
        store.detach_as_copy(&item.id)?;
        return Ok(());
    };
    let parent = parent_uid(store, cal, &t)?;
    let (ics, extra) = build_task(Some(item), &t, parent, tz);
    store.adopt_server(&item.id, &rid, t.get("etag").and_then(Value::as_str), &ics, extra)?;
    Ok(())
}

async fn push_task<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, tz: &Tz, item: &Item, rep: &mut SyncReport) -> Result<()> {
    if item.deleted {
        let Some(rid) = item.remote_id.as_deref() else {
            return store.mark_deleted_remote(&item.id);
        };
        let r = c.call(Method::DELETE, &tasks_url(c, cal, Some(rid), None)?, &[], None, item.etag.as_deref()).await?;
        return match r.status.as_u16() {
            200 | 204 | 404 | 410 => {
                store.mark_deleted_remote(&item.id)?;
                rep.deleted_remote += 1;
                Ok(())
            }
            412 => task_conflict(c, store, cal, tz, item, rep).await,
            _ => Err(r.error()),
        };
    }
    let local = item.calendar()?;
    let comp = model::master(&local, ItemKind::Task).ok_or_else(|| anyhow!(Tx::EntryNoTask.s()))?;
    let new_d = derive_task(comp, tz);
    let fields = ["title", "notes", "status", "due"];

    let Some(rid) = item.remote_id.clone() else {
        // ---- Neu anlegen
        let mut body = json!({});
        for f in fields {
            if !new_d[f].is_null() {
                body[f] = new_d[f].clone();
            }
        }
        let mut q: Vec<(&str, String)> = Vec::new();
        if let Some(p) = parent_remote(store, cal, new_d["_parent"].as_str())? {
            q.push(("parent", p));
        }
        let r = c.call(Method::POST, &tasks_url(c, cal, None, None)?, &q, Some(&body), None).await?;
        if !r.ok() {
            return Err(r.error());
        }
        let t = r.json()?;
        let id = s(&t, "id").to_string();
        let extra = json!({"google": "task", "task": t, "derived": new_d});
        store.mark_synced(item, &id, t.get("etag").and_then(Value::as_str), None, Some(extra))?;
        rep.uploaded += 1;
        return Ok(());
    };

    // ---- Ändern
    let old = item.extra.get("derived").cloned().unwrap_or_else(|| json!({}));
    let mut task = item.extra.get("task").cloned().unwrap_or(Value::Null);
    let mut body = json!({});
    for f in fields {
        if old.get(f) != Some(&new_d[f]) {
            body[f] = new_d[f].clone();
        }
    }
    if body.get("status").and_then(Value::as_str) == Some("needsAction") {
        body["completed"] = Value::Null; // wieder öffnen
    }
    if body.as_object().is_some_and(|o| !o.is_empty()) {
        let etag = task.get("etag").and_then(Value::as_str).map(str::to_string).or(item.etag.clone());
        let r = c.call(Method::PATCH, &tasks_url(c, cal, Some(&rid), None)?, &[], Some(&body), etag.as_deref()).await?;
        match r.status.as_u16() {
            200 => task = r.json()?,
            412 => return task_conflict(c, store, cal, tz, item, rep).await,
            404 | 410 => {
                store.detach_as_copy(&item.id)?;
                rep.conflicts += 1;
                return Ok(());
            }
            _ => return Err(r.error()),
        }
    }
    if old.get("_parent") != Some(&new_d["_parent"]) {
        // Unteraufgabe ändern geht nur über tasks.move.
        let mut q: Vec<(&str, String)> = Vec::new();
        if let Some(p) = parent_remote(store, cal, new_d["_parent"].as_str())? {
            q.push(("parent", p));
        }
        let r = c.call(Method::POST, &tasks_url(c, cal, Some(&rid), Some("move"))?, &q, None, None).await?;
        if !r.ok() {
            return Err(r.error());
        }
        task = r.json()?;
    }
    let etag = task.get("etag").and_then(Value::as_str).map(str::to_string).or(item.etag.clone());
    let extra = json!({"google": "task", "task": task, "derived": new_d});
    store.mark_synced(item, &rid, etag.as_deref(), None, Some(extra))?;
    rep.uploaded += 1;
    Ok(())
}
