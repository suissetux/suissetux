// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Google Calendar API v3: Kalenderliste und Termine (inkrementell mit syncToken).

use mk_core::i18n::{Tx, tf};
use std::collections::{HashMap, HashSet};

use anyhow::{Result, anyhow};
use mk_core::colors;
use mk_core::ical::{self, IcalTime};
use mk_core::settings::Settings;
use mk_core::store::{Account, Calendar, Item, Store};
use mk_sync::SyncReport;
use mk_sync::http::HttpError;
use mk_sync::secrets::SecretStore;
use reqwest::Method;
use serde_json::{Value, json};

use crate::client::{GoogleClient, api_url, is_unauthorized};
use crate::event_map::{self as em, Bundle, Ctx};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Farbe eines Eintrags der Kalenderliste.
fn entry_color(e: &Value) -> String {
    colors::normalize(s(e, "backgroundColor"))
        .or_else(|| {
            s(e, "colorId").parse::<usize>().ok().and_then(|i| colors::GOOGLE_CALENDAR_COLORS.get(i.wrapping_sub(1))).map(|c| c.to_string())
        })
        .unwrap_or_else(|| colors::GOOGLE_CALENDAR_COLORS[15].to_string())
}

/// Gleicht die Kalenderliste ab. Liefert die ID des Hauptkalenders (= E-Mail-Adresse des Kontos) und
/// die lokalen Kalender, die behalten, aber jetzt nicht abgeglichen werden (siehe `remove_missing`).
pub(crate) async fn sync_calendar_list<S: SecretStore>(
    c: &GoogleClient<'_, S>,
    store: &Store,
    account: &Account,
    rep: &mut SyncReport,
) -> Result<(Option<String>, HashSet<String>)> {
    let url = api_url(&c.ep.calendar_base, &["users", "me", "calendarList"])?;
    let (items, _) = c.list_all(&url, &[("showHidden", "true".into()), ("maxResults", "250".into())]).await?;
    let existing = store.calendars_of(&account.id)?;
    let mut seen = HashSet::new();
    let mut primary = None;
    for (i, e) in items.iter().enumerate() {
        let id = s(e, "id");
        if id.is_empty() || e.get("deleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        seen.insert(id.to_string());
        let name = [s(e, "summaryOverride"), s(e, "summary"), id].into_iter().find(|n| !n.is_empty()).unwrap_or(id);
        let color = entry_color(e);
        let is_primary = e.get("primary").and_then(Value::as_bool) == Some(true);
        let mut k = existing.iter().find(|k| k.remote_id == id).cloned().unwrap_or_else(|| {
            let mut k = Calendar::new(&account.id, id, name, &color);
            k.visible = e.get("selected").and_then(Value::as_bool).unwrap_or(true) && e.get("hidden").and_then(Value::as_bool) != Some(true);
            k.sort = if is_primary { 0 } else { i as i64 + 1 };
            k
        });
        k.name = name.to_string();
        k.color = color;
        k.supports_events = true;
        k.supports_tasks = false;
        k.readonly = matches!(s(e, "accessRole"), "reader" | "freeBusyReader");
        k.default_alarms = em::reminders_to_alarms(e.get("defaultReminders"));
        k.extra = e.clone();
        store.upsert_calendar(&k)?;
        if is_primary {
            primary = Some(id.to_string());
        }
    }
    // Den Hauptkalender hat jedes Google-Konto: Fehlt er, ist die Liste leer oder unvollständig.
    let missing = existing.iter().filter(|k| !k.remote_id.starts_with(crate::tasks::PREFIX) && !seen.contains(&k.remote_id));
    let kept = mk_sync::remove_missing(store, missing, primary.is_some(), rep)?;
    Ok((primary, kept))
}

fn ctx_for(cal: &Calendar, settings: &Settings) -> (Vec<mk_core::model::Alarm>, chrono_tz::Tz, Option<String>) {
    (
        cal.default_alarms.clone(),
        settings.timezone(),
        cal.extra.get("timeZone").and_then(Value::as_str).map(str::to_string),
    )
}

/// Termine eines Kalenders abgleichen: erst hochladen, dann herunterladen.
pub(crate) async fn sync_events<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, settings: &Settings) -> Result<SyncReport> {
    let (defaults, tz, cal_tz) = ctx_for(cal, settings);
    let ctx = Ctx { defaults: &defaults, tz, cal_tz };
    let mut rep = SyncReport::default();
    if !cal.readonly {
        for item in store.dirty_items(&cal.id)? {
            if let Err(e) = push_event(c, store, cal, &ctx, &item, &mut rep).await {
                if is_unauthorized(&e) {
                    return Err(e);
                }
                rep.errors.push(format!("{}: {e:#}", cal.name));
            }
        }
    }
    pull_events(c, store, cal, &ctx, &mut rep).await?;
    Ok(rep)
}

fn events_url<S: SecretStore>(c: &GoogleClient<'_, S>, cal: &Calendar, id: Option<&str>) -> Result<url::Url> {
    match id {
        Some(id) => api_url(&c.ep.calendar_base, &["calendars", &cal.remote_id, "events", id]),
        None => api_url(&c.ep.calendar_base, &["calendars", &cal.remote_id, "events"]),
    }
}

// ------------------------------------------------------------------ Herunterladen

struct Work {
    existing: Option<Item>,
    bundle: Bundle,
    changed: bool,
}

fn load_work(store: &Store, cal: &Calendar, id: &str) -> Result<Option<Work>> {
    let existing = store.item_by_remote(&cal.id, id)?;
    let bundle = existing.as_ref().and_then(|e| Bundle::from_extra(&e.extra));
    Ok(bundle.map(|bundle| Work { existing, bundle, changed: false }))
}

fn take_master(store: &Store, cal: &Calendar, work: &mut HashMap<String, Work>, ev: &Value) -> Result<()> {
    let id = s(ev, "id").to_string();
    if !work.contains_key(&id) {
        match load_work(store, cal, &id)? {
            Some(w) => {
                work.insert(id.clone(), w);
            }
            None => {
                let existing = store.item_by_remote(&cal.id, &id)?;
                work.insert(id.clone(), Work { existing, bundle: Bundle::new(ev.clone()), changed: true });
            }
        }
    }
    let w = work.get_mut(&id).expect("vorhanden");
    if w.bundle.master.get("etag") != ev.get("etag") || w.changed {
        w.bundle.master = ev.clone();
        w.changed = true;
    }
    Ok(())
}

async fn pull_events<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, ctx: &Ctx<'_>, rep: &mut SyncReport) -> Result<()> {
    let url = events_url(c, cal, None)?;
    let current = store.calendar(&cal.id)?;
    let mut token = current.sync_token.clone();
    let (items, last) = loop {
        let q: Vec<(&str, String)> = match &token {
            Some(t) => vec![("syncToken", t.clone()), ("maxResults", "2500".into())],
            None => vec![("singleEvents", "false".into()), ("showDeleted", "true".into()), ("maxResults", "2500".into())],
        };
        match c.list_all(&url, &q).await {
            Ok(r) => break r,
            Err(e) if token.is_some() && matches!(e.downcast_ref::<HttpError>(), Some(HttpError::Gone)) => {
                // Sync-Token abgelaufen → verwerfen und vollständig neu abgleichen.
                tracing::info!("Google-Sync-Token abgelaufen, vollständiger Abgleich");
                store.set_calendar_sync(&cal.id, None, current.ctag.as_deref())?;
                token = None;
            }
            Err(e) => return Err(e),
        }
    };
    let full = token.is_none();
    let tz = ctx.tz;
    let mut work: HashMap<String, Work> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut incomplete = false;
    let (masters, instances): (Vec<&Value>, Vec<&Value>) = items.iter().filter(|e| !s(e, "id").is_empty()).partition(|e| e.get("recurringEventId").is_none());

    for ev in masters {
        let id = s(ev, "id");
        if s(ev, "status") == "cancelled" {
            if store.item_by_remote(&cal.id, id)?.is_some_and(|i| !i.dirty) {
                rep.deleted_local += 1;
            }
            store.purge_remote(&cal.id, id)?;
            work.remove(id);
            continue;
        }
        seen.insert(id.to_string());
        take_master(store, cal, &mut work, ev)?;
    }
    for ev in instances {
        let rid = s(ev, "recurringEventId").to_string();
        let Some(key) = em::key_of_instance(ev, &tz) else { continue };
        if !work.contains_key(&rid)
            && let Some(w) = load_work(store, cal, &rid)?
        {
            work.insert(rid.clone(), w);
        }
        match work.get_mut(&rid).filter(|w| !w.bundle.is_instance()) {
            Some(w) => {
                seen.insert(rid.clone());
                if s(ev, "status") == "cancelled" {
                    let had = w.bundle.exceptions.remove(&key).is_some();
                    if had || !w.bundle.cancelled.contains_key(&key) {
                        w.bundle.cancelled.insert(key, json!({"id": s(ev, "id"), "originalStartTime": ev.get("originalStartTime")}));
                        w.changed = true;
                    }
                } else {
                    if w.bundle.exceptions.get(&key).and_then(|x| x.get("etag")) != ev.get("etag") || !w.bundle.exceptions.contains_key(&key) {
                        w.bundle.exceptions.insert(key.clone(), ev.clone());
                        w.changed = true;
                    }
                    if w.bundle.cancelled.remove(&key).is_some() {
                        w.changed = true;
                    }
                }
            }
            None => {
                // Einzelne Instanz ohne Serie in diesem Kalender (z. B. Einladung zu einem Termin).
                let id = s(ev, "id");
                if s(ev, "status") == "cancelled" {
                    store.purge_remote(&cal.id, id)?;
                } else {
                    seen.insert(id.to_string());
                    take_master(store, cal, &mut work, ev)?;
                }
            }
        }
    }

    for (id, w) in work.into_iter().filter(|(_, w)| w.changed) {
        let res = em::build(w.existing.as_ref().map(|e| e.ics.as_str()), &w.bundle, ctx).and_then(|(ics, derived)| {
            let extra = w.bundle.to_extra(derived);
            store.upsert_remote(&cal.id, &id, w.bundle.etag(), &ics, extra)
        });
        match res {
            Ok(true) => rep.downloaded += 1,
            Ok(false) => incomplete = true, // lokal geändert – zuerst hochladen
            Err(e) => rep.errors.push(tf!(GEventFail, cal.name, format!("{:#}", e))),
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
        let next = last.get("nextSyncToken").and_then(Value::as_str);
        store.set_calendar_sync(&cal.id, next.or(token.as_deref()), current.ctag.as_deref())?;
    }
    Ok(())
}

// ------------------------------------------------------------------ Hochladen

async fn fetch_event<S: SecretStore>(c: &GoogleClient<'_, S>, cal: &Calendar, id: &str) -> Result<Option<Value>> {
    let r = c.call(Method::GET, &events_url(c, cal, Some(id))?, &[], None, None).await?;
    match r.status.as_u16() {
        200 => {
            let v = r.json()?;
            Ok((s(&v, "status") != "cancelled").then_some(v))
        }
        404 | 410 => Ok(None),
        _ => Err(r.error()),
    }
}

/// Gibt es im Kalender einen bestehenden (nicht gelöschten) Termin mit dieser UID?
async fn uid_in_use<S: SecretStore>(c: &GoogleClient<'_, S>, cal: &Calendar, uid: &str) -> Result<bool> {
    let (items, _) = c.list_all(&events_url(c, cal, None)?, &[("iCalUID", uid.to_string()), ("showDeleted", "true".into())]).await?;
    Ok(items.iter().any(|e| s(e, "status") != "cancelled"))
}

/// Konflikt: lokale Fassung als Kopie sichern, Serverfassung übernehmen.
async fn resolve_conflict<S: SecretStore>(
    c: &GoogleClient<'_, S>,
    store: &Store,
    cal: &Calendar,
    ctx: &Ctx<'_>,
    item: &Item,
    mut bundle: Bundle,
    rep: &mut SyncReport,
) -> Result<()> {
    rep.conflicts += 1;
    let rid = item.remote_id.clone().unwrap_or_default();
    let server = fetch_event(c, cal, &rid).await?;
    let Some(server) = server else {
        store.detach_as_copy(&item.id)?;
        return Ok(());
    };
    bundle.master = server;
    let (ics, derived) = em::build(Some(&item.ics), &bundle, ctx)?;
    store.adopt_server(&item.id, &rid, bundle.etag(), &ics, bundle.to_extra(derived))?;
    Ok(())
}

/// Lädt geänderte Ausnahmen hoch. `Ok(true)` = Konflikt (412).
async fn push_exceptions<S: SecretStore>(
    c: &GoogleClient<'_, S>,
    cal: &Calendar,
    ctx: &Ctx<'_>,
    local: &ical::Component,
    bundle: &mut Bundle,
    old: Option<&Value>,
) -> Result<bool> {
    let tz = ctx.tz;
    let master_id = bundle.id().to_string();
    for comp in local.children.iter().filter(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").is_some()) {
        let Some(key) = em::key_of_component(comp, &tz) else { continue };
        let Some(rid_t) = comp.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok()) else { continue };
        let new_d = em::derive_event(comp, &tz, false);
        let old_d = old.and_then(|o| o.get(&key));
        if old_d == Some(&new_d) {
            continue;
        }
        let (mut body, etag, iid) = match bundle.exceptions.get(&key) {
            Some(ej) => (ej.clone(), ej.get("etag").and_then(Value::as_str).map(str::to_string), s(ej, "id").to_string()),
            None => (em::instance_template(&bundle.master, &rid_t, &tz), None, format!("{master_id}_{key}")),
        };
        let changed = em::merge_changes(&mut body, old_d.unwrap_or(&json!({})), &new_d);
        let q = [("sendUpdates", em::send_updates(&body, &changed).to_string())];
        let r = c.call(Method::PUT, &events_url(c, cal, Some(&iid))?, &q, Some(&body), etag.as_deref()).await?;
        match r.status.as_u16() {
            200 | 201 => {
                bundle.exceptions.insert(key.clone(), r.json()?);
                bundle.cancelled.remove(&key);
            }
            412 => return Ok(true),
            _ => return Err(r.error()),
        }
    }
    Ok(false)
}

async fn push_event<S: SecretStore>(c: &GoogleClient<'_, S>, store: &Store, cal: &Calendar, ctx: &Ctx<'_>, item: &Item, rep: &mut SyncReport) -> Result<()> {
    let tz = ctx.tz;
    // ---- Löschen
    if item.deleted {
        let Some(rid) = item.remote_id.as_deref() else {
            return store.mark_deleted_remote(&item.id);
        };
        let bundle = Bundle::from_extra(&item.extra).unwrap_or_default();
        let q = [("sendUpdates", em::send_updates(&bundle.master, &[]).to_string())];
        let r = c.call(Method::DELETE, &events_url(c, cal, Some(rid))?, &q, None, item.etag.as_deref()).await?;
        return match r.status.as_u16() {
            200 | 204 | 404 | 410 => {
                store.mark_deleted_remote(&item.id)?;
                rep.deleted_remote += 1;
                Ok(())
            }
            // Inzwischen auf dem Server geändert: Serverfassung behalten statt löschen.
            412 => resolve_conflict(c, store, cal, ctx, item, bundle, rep).await,
            _ => Err(r.error()),
        };
    }

    let local = item.calendar()?;
    let midx = em::master_index(&local, false).ok_or_else(|| anyhow!(Tx::EntryNoEvent.s()))?;
    let master = &local.children[midx];

    // ---- Neu anlegen
    let Some(rid) = item.remote_id.clone() else {
        if master.prop("RECURRENCE-ID").is_some() {
            return Err(anyhow!(Tx::GLoneException.s()));
        }
        let derived = em::derive_event(master, &tz, true);
        let mut body = json!({});
        let changed = em::merge_changes(&mut body, &json!({}), &derived);
        body["iCalUID"] = json!(item.uid);
        let q = [("sendUpdates", em::send_updates(&body, &changed).to_string())];
        let mut r = c.call(Method::POST, &events_url(c, cal, None)?, &q, Some(&body), None).await?;
        if r.status.as_u16() == 409 && !uid_in_use(c, cal, &item.uid).await? {
            // Nur ein gelöschter Termin belegt die Kennung noch (Löschen nach dem Abgleich rückgängig
            // gemacht) → Google vergibt eine neue.
            body.as_object_mut().expect("Objekt").remove("iCalUID");
            r = c.call(Method::POST, &events_url(c, cal, None)?, &q, Some(&body), None).await?;
        }
        if r.status.as_u16() == 409 {
            return Err(anyhow!(Tx::GDupUid.s()));
        }
        if !r.ok() {
            return Err(r.error());
        }
        let mut bundle = Bundle::new(r.json()?);
        let id = bundle.id().to_string();
        let conflict = push_exceptions(c, cal, ctx, &local, &mut bundle, None).await?;
        if conflict {
            rep.conflicts += 1;
        }
        let (ics, derived) = em::build(Some(&item.ics), &bundle, ctx)?;
        store.mark_synced(item, &id, bundle.etag(), Some(&ics), Some(bundle.to_extra(derived)))?;
        rep.uploaded += 1;
        return Ok(());
    };

    // ---- Ändern
    let mut bundle = match Bundle::from_extra(&item.extra) {
        Some(b) => b,
        None => match fetch_event(c, cal, &rid).await? {
            Some(v) => Bundle::new(v),
            None => {
                // Auf dem Server gelöscht, lokal geändert → lokale Fassung als Kopie behalten.
                store.detach_as_copy(&item.id)?;
                rep.conflicts += 1;
                return Ok(());
            }
        },
    };
    let old = match item.extra.get("derived") {
        Some(d) => d.clone(),
        None => em::build(None, &bundle, ctx)?.1,
    };
    let new_d = em::derive_event(master, &tz, !bundle.is_instance());
    let mut body = bundle.master.clone();
    let changed = em::merge_changes(&mut body, old.get("master").unwrap_or(&json!({})), &new_d);
    if !changed.is_empty() {
        let q = [("sendUpdates", em::send_updates(&body, &changed).to_string())];
        let etag = bundle.etag().map(str::to_string).or(item.etag.clone());
        let r = c.call(Method::PUT, &events_url(c, cal, Some(&rid))?, &q, Some(&body), etag.as_deref()).await?;
        match r.status.as_u16() {
            200 | 201 => bundle.master = r.json()?,
            412 => return resolve_conflict(c, store, cal, ctx, item, bundle, rep).await,
            404 | 410 => {
                store.detach_as_copy(&item.id)?;
                rep.conflicts += 1;
                return Ok(());
            }
            _ => return Err(r.error()),
        }
    }
    if !bundle.is_instance() && push_exceptions(c, cal, ctx, &local, &mut bundle, old.get("exceptions")).await? {
        return resolve_conflict(c, store, cal, ctx, item, bundle, rep).await;
    }
    let (ics, derived) = em::build(Some(&item.ics), &bundle, ctx)?;
    store.mark_synced(item, &rid, bundle.etag(), Some(&ics), Some(bundle.to_extra(derived)))?;
    rep.uploaded += 1;
    Ok(())
}
