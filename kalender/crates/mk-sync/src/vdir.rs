// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Lokale Kalender als Ordner (vdir-Konvention von vdirsyncer, khal und todoman).
//!
//! Aufbau: `<pfad>/<kalender>/` mit den Dateien `displayname` und `color` sowie je
//! Kalenderobjekt einer Datei `<name>.ics`. `Calendar.remote_id` = Ordnername,
//! `Item.remote_id` = Dateiname, `Item.etag` = Änderungszeit + Größe + Inode.
//!
//! Sicherheit: Ordner 0700, Dateien 0600, atomares Schreiben; Dateinamen nur aus sicheren
//! Zeichen (kein `../`, keine Pfadtrenner); symbolische Links werden nicht verfolgt;
//! Dateigröße begrenzt.

use mk_core::i18n::{Tx, tf};
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use mk_core::store::{Account, Calendar, Item, Store};
use mk_core::{colors, ical, model, paths};
use serde_json::{Value, json};

use crate::SyncReport;
use crate::caldav::safe_name;

/// Größte gelesene Datei (wie das Limit des iCalendar-Parsers).
const MAX_FILE: u64 = ical::MAX_INPUT_BYTES as u64;
/// Größte gelesene Metadatei (`displayname`, `color`).
const MAX_META: u64 = 4096;

/// Wurzelordner eines lokalen Kontos (`config.path`, sonst Standardordner).
pub fn root_of(account: &Account) -> PathBuf {
    account
        .config
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(paths::local_calendars_dir)
}

/// Ist der Name als einzelnes Pfadelement sicher?
fn safe_component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}

fn etag_of(meta: &std::fs::Metadata) -> String {
    format!("{}.{}-{}-{}", meta.mtime(), meta.mtime_nsec(), meta.size(), meta.ino())
}

/// Liest eine reguläre Datei (kein Link) mit Größenlimit.
fn read_limited(path: &Path, limit: u64) -> Result<Option<(String, String)>> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !meta.file_type().is_file() {
        return Ok(None);
    }
    if meta.len() > limit {
        bail!(tf!(FileTooBigN, meta.len()));
    }
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| anyhow!(Tx::FileNotUtf8.s()))?;
    Ok(Some((text, etag_of(&meta))))
}

fn read_meta(dir: &Path, name: &str) -> Option<String> {
    read_limited(&dir.join(name), MAX_META).ok().flatten().map(|(t, _)| t.trim().to_string()).filter(|s| !s.is_empty())
}

fn write_file(path: &Path, data: &str) -> Result<String> {
    paths::write_private(path, data.as_bytes()).with_context(|| tf!(FileWrite, format!("{:?}", path)))?;
    let meta = std::fs::symlink_metadata(path)?;
    Ok(etag_of(&meta))
}

/// Legt einen neuen lokalen Kalender (Ordner) an und übernimmt ihn in den Speicher.
pub fn create_calendar(store: &Store, account: &Account, name: &str, color: &str) -> Result<Calendar> {
    let root = root_of(account);
    paths::ensure_private_dir(&root)?;
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let mut dir_name = if slug.is_empty() || slug.len() > 64 { uuid::Uuid::new_v4().to_string() } else { slug };
    if root.join(&dir_name).exists() {
        dir_name = format!("{dir_name}-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    }
    let dir = root.join(&dir_name);
    paths::ensure_private_dir(&dir)?;
    let color = colors::normalize(color).unwrap_or_else(|| colors::LOCAL_DEFAULT.to_string());
    write_file(&dir.join("displayname"), name)?;
    write_file(&dir.join("color"), &color)?;
    let cal = Calendar::new(&account.id, &dir_name, name, &color);
    store.upsert_calendar(&cal)
}

/// Schreibt Name und Farbe eines lokalen Kalenders in seinen Ordner.
pub fn update_calendar(account: &Account, cal: &Calendar) -> Result<()> {
    let dir = calendar_dir(account, cal)?;
    paths::ensure_private_dir(&dir)?;
    write_file(&dir.join("displayname"), &cal.name)?;
    write_file(&dir.join("color"), &colors::normalize(&cal.color).unwrap_or_else(|| colors::LOCAL_DEFAULT.to_string()))?;
    Ok(())
}

/// Löscht einen lokalen Kalender: seine `.ics`-Dateien, die Metadateien und den Ordner
/// (fremde Dateien bleiben erhalten; dann bleibt auch der Ordner stehen). Danach im Speicher.
pub fn delete_calendar(store: &Store, account: &Account, cal: &Calendar) -> Result<()> {
    let dir = calendar_dir(account, cal)?;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let ft = e.file_type()?;
            if ft.is_file() && (name.ends_with(".ics") || name == "displayname" || name == "color") {
                std::fs::remove_file(e.path())?;
            }
        }
        let _ = std::fs::remove_dir(&dir);
    }
    store.delete_calendar(&cal.id)
}

fn calendar_dir(account: &Account, cal: &Calendar) -> Result<PathBuf> {
    if !safe_component(&cal.remote_id) {
        bail!(tf!(CalDirBad, cal.remote_id));
    }
    Ok(root_of(account).join(&cal.remote_id))
}

/// Kennung eines Ordners, die Neustarts überdauert, aber beim Ersetzen des Ordners wechselt.
fn root_identity(root: &Path) -> Result<String> {
    let m = std::fs::metadata(root)?;
    let created = m.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Ok(format!("{}:{created}", m.ino()))
}

fn account_state(store: &Store, account: &Account) -> Result<Value> {
    Ok(store.account(&account.id)?.state)
}

/// Gleicht ein lokales Konto mit seinem Ordner ab: Ausgangskorb schreiben, danach Ordner
/// einlesen (Änderungen anderer Programme wie khal/todoman übernehmen).
pub fn sync_account_blocking(store: &Store, account: &Account) -> Result<SyncReport> {
    let root = root_of(account);
    paths::ensure_private_dir(&root)?;
    let identity = root_identity(&root)?;
    let mut report = SyncReport::default();

    // Kalenderordner einlesen
    let mut found: Vec<String> = Vec::new();
    for e in std::fs::read_dir(&root).with_context(|| tf!(DirRead, format!("{:?}", root)))? {
        let e = e?; // Lesefehler: lieber abbrechen, als Kalender für verschwunden zu halten
        let name = e.file_name().to_string_lossy().into_owned();
        if !safe_component(&name) || !e.file_type()?.is_dir() {
            continue;
        }
        found.push(name);
    }
    found.sort();

    let locals = store.calendars_of(&account.id)?;
    // Ein leerer Wurzelordner ist nur glaubwürdig, wenn es derselbe ist, in dem schon Kalender lagen.
    // Sonst ist z. B. ein Laufwerk nicht eingehängt oder der Ordner wurde neu angelegt.
    let known = account_state(store, account)?.get("root_id").and_then(Value::as_str).map(str::to_string);
    let reliable = !found.is_empty() || known.as_deref() == Some(identity.as_str());
    if !found.is_empty() && known.as_deref() != Some(identity.as_str()) {
        let mut a = store.account(&account.id)?;
        if !a.state.is_object() {
            a.state = json!({});
        }
        a.state["root_id"] = json!(identity);
        store.update_account(&a)?;
    }
    for l in locals.iter().filter(|l| !found.contains(&l.remote_id)).cloned().collect::<Vec<_>>() {
        if reliable && safe_component(&l.remote_id) && !store.dirty_items(&l.id)?.is_empty() {
            // Anders als bei einem Server lässt sich der Ordner einfach wieder anlegen: die noch nicht
            // geschriebenen Änderungen landen darin, alles Unveränderte bleibt entfernt.
            tracing::info!(calendar = l.id, "Kalenderordner verschwunden, lege ihn für ungespeicherte Änderungen neu an");
            update_calendar(account, &l)?;
            found.push(l.remote_id);
        } else {
            crate::remove_missing(store, [&l], reliable, &mut report)?;
        }
    }

    for dir_name in found {
        let dir = root.join(&dir_name);
        let existing = locals.iter().find(|l| l.remote_id == dir_name);
        let name = read_meta(&dir, "displayname").unwrap_or_else(|| dir_name.clone());
        let color = read_meta(&dir, "color").and_then(|c| colors::normalize(&c)).unwrap_or_else(|| colors::LOCAL_DEFAULT.to_string());
        let mut cal = existing.cloned().unwrap_or_else(|| Calendar::new(&account.id, &dir_name, &name, &color));
        cal.name = name;
        cal.color = color;
        cal.readonly = false;
        let cal = store.upsert_calendar(&cal)?;
        if let Err(e) = sync_dir(store, &cal, &dir, &mut report) {
            report.errors.push(tf!(CalError, cal.name, format!("{:#}", e)));
        }
    }
    Ok(report)
}

/// Asynchrone Hülle mit der gemeinsamen Form aller Backends (siehe `ARCHITEKTUR.md`).
pub async fn sync_account(store: &Store, account: &Account) -> Result<SyncReport> {
    sync_account_blocking(store, account)
}

fn item_uid_of(text: &str) -> Option<String> {
    ical::parse_calendar(text).ok().and_then(|c| model::detect(&c)).map(|(_, u)| u)
}

fn sync_dir(store: &Store, cal: &Calendar, dir: &Path, r: &mut SyncReport) -> Result<()> {
    paths::ensure_private_dir(dir)?;
    // 1. Ausgangskorb (Konfliktkopien entstehen dabei neu → zweite Runde).
    let mut tried: HashSet<String> = HashSet::new();
    for _ in 0..3 {
        let items: Vec<Item> = store.dirty_items(&cal.id)?.into_iter().filter(|i| !tried.contains(&i.id)).collect();
        if items.is_empty() {
            break;
        }
        for it in items {
            tried.insert(it.id.clone());
            if let Err(e) = push_item(store, dir, &it, r) {
                r.errors.push(format!("{}: {e:#}", it.remote_id.as_deref().unwrap_or(&it.uid)));
            }
        }
    }

    // 2. Ordner einlesen
    let mut present: HashSet<String> = HashSet::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let fname = e.file_name().to_string_lossy().into_owned();
        if !fname.ends_with(".ics") || !safe_component(&fname) {
            continue;
        }
        let path = dir.join(&fname);
        let local = store.item_by_remote(&cal.id, &fname)?;
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_file() => m,
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        present.insert(fname.clone());
        if local.as_ref().is_some_and(|l| l.etag.as_deref() == Some(etag_of(&meta).as_str())) {
            continue;
        }
        match read_limited(&path, MAX_FILE) {
            Ok(Some((text, etag))) => match store.upsert_remote(&cal.id, &fname, Some(&etag), &text, Value::Null) {
                Ok(true) => r.downloaded += 1,
                Ok(false) => {}
                Err(e) => r.errors.push(format!("{fname}: {e:#}")),
            },
            Ok(None) => {}
            Err(e) => r.errors.push(format!("{fname}: {e:#}")),
        }
    }
    // 3. Verschwundene Dateien entfernen
    for it in store.items_of(&cal.id)? {
        if let Some(rid) = &it.remote_id
            && !present.contains(rid) && store.purge_if_clean(&it.id)? {
                r.deleted_local += 1;
            }
    }
    Ok(())
}

fn push_item(store: &Store, dir: &Path, it: &Item, r: &mut SyncReport) -> Result<()> {
    // Dateiname prüfen (Schutz vor manipulierten Datenbankeinträgen)
    if let Some(rid) = &it.remote_id
        && (!safe_component(rid) || !rid.ends_with(".ics")) {
            bail!(Tx::FileNameBad.s());
        }
    if it.deleted {
        let Some(rid) = &it.remote_id else {
            return store.mark_deleted_remote(&it.id);
        };
        let path = dir.join(rid);
        match read_limited(&path, MAX_FILE) {
            Ok(Some((text, etag))) if it.etag.as_deref() != Some(etag.as_str()) && !same_text(&text, &it.ics) => {
                // Von außen geändert → Fassung aus der Datei behalten.
                store.adopt_server(&it.id, rid, Some(&etag), &text, Value::Null)?;
                r.conflicts += 1;
            }
            Ok(Some(_)) => {
                std::fs::remove_file(&path)?;
                store.mark_deleted_remote(&it.id)?;
                r.deleted_remote += 1;
            }
            Ok(None) => store.mark_deleted_remote(&it.id)?,
            Err(e) => return Err(e),
        }
        return Ok(());
    }

    if let Some(rid) = &it.remote_id {
        let path = dir.join(rid);
        match read_limited(&path, MAX_FILE) {
            Ok(Some((text, etag))) if it.etag.as_deref() != Some(etag.as_str()) && !same_text(&text, &it.ics) => {
                // Datei wurde von außen geändert, während lokal bearbeitet wurde → Konflikt.
                if ical::parse_calendar(&text).is_ok() {
                    store.adopt_server(&it.id, rid, Some(&etag), &text, Value::Null)?;
                    r.conflicts += 1;
                    return Ok(());
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
        let etag = write_file(&path, &it.ics)?;
        store.mark_synced(it, rid, Some(&etag), None, None)?;
        r.uploaded += 1;
        return Ok(());
    }

    // Neu
    let mut fname = format!("{}.ics", safe_name(&it.uid));
    if let Ok(Some((text, _))) = read_limited(&dir.join(&fname), MAX_FILE)
        && (item_uid_of(&text).as_deref() != Some(it.uid.as_str()) || !same_text(&text, &it.ics)) {
            fname = format!("{}.ics", uuid::Uuid::new_v4());
        }
    let taken = store.item_by_remote(&it.calendar_id, &fname)?.is_some_and(|o| o.id != it.id);
    if taken || dir.join(&fname).symlink_metadata().is_ok_and(|m| !m.file_type().is_file()) {
        fname = format!("{}.ics", uuid::Uuid::new_v4());
    }
    let etag = write_file(&dir.join(&fname), &it.ics)?;
    store.mark_synced(it, &fname, Some(&etag), None, None)?;
    r.uploaded += 1;
    Ok(())
}

fn same_text(a: &str, b: &str) -> bool {
    a.replace("\r\n", "\n").trim() == b.replace("\r\n", "\n").trim()
}
