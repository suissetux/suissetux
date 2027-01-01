// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Übernahme der Daten aus dem Clockenstein-Kalender.
//!
//! - Lokale Kalender samt Terminen werden kopiert (UID bleibt erhalten, erneuter Import aktualisiert).
//! - CalDAV-Konten werden mit Adresse und Benutzer angelegt; das Passwort wird direkt von
//!   Schlüsselbund zu Schlüsselbund übernommen (nie in Dateien oder Protokollen).
//! - Google-Konten müssen neu angemeldet werden (Clockensteins Anmeldung gilt nur für Clockenstein).
//! - Danach werden die Kalender-Erinnerungen von Clockenstein für die übernommenen Kalender
//!   abgeschaltet, damit keine doppelten Benachrichtigungen erscheinen. Clockenstein Clocks
//!   (Uhren, Wecker) bleibt unberührt.

use mk_core::i18n::{Tx, tf};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime};
use mk_core::ical::IcalTime;
use mk_core::model::{EventData, ItemKind};
use mk_core::store::{AccountKind, Store};
use rusqlite::{Connection, OpenFlags};

use crate::accounts;

pub fn data_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/share/clockenstein")
}

#[derive(Debug, Default)]
pub struct Report {
    pub calendars: usize,
    pub events_new: usize,
    pub events_updated: usize,
    pub caldav_accounts: usize,
    pub caldav_without_password: usize,
    pub google_accounts: Vec<String>,
    pub reminders_disabled: usize,
    pub errors: Vec<String>,
}

impl Report {
    pub fn text(&self) -> String {
        let mut l = vec![tf!(CkDone, self.calendars, self.events_new, self.events_updated)];
        if self.caldav_accounts > 0 {
            l.push(tf!(CkAccounts, self.caldav_accounts));
        }
        if self.caldav_without_password > 0 {
            l.push(tf!(CkNoPw, self.caldav_without_password));
        }
        if !self.google_accounts.is_empty() {
            l.push(tf!(CkGoogle, self.google_accounts.join(", ")));
        }
        if self.reminders_disabled > 0 {
            l.push(tf!(CkReminders, self.reminders_disabled));
        }
        if !self.errors.is_empty() {
            l.push(tf!(CkProblems, self.errors.join("; ")));
        }
        l.join("\n")
    }
}

struct CkCalendar {
    provider: String,
    account_id: String,
    id: String,
    name: String,
    color: String,
    visible: bool,
}

struct CkEvent {
    uid: String,
    summary: String,
    location: String,
    description: String,
    all_day: bool,
    start: String,
    end: String,
}

fn parse_time(s: &str, all_day: bool, tz: &chrono_tz::Tz) -> Option<IcalTime> {
    let s = s.trim();
    if all_day {
        return NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d").ok().map(IcalTime::Date);
    }
    let local = if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        dt.with_timezone(tz).naive_local()
    } else {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f")
            .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M"))
            .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S"))
            .ok()?
    };
    Some(IcalTime::Zoned(local, tz.name().to_string()))
}

fn to_event(e: &CkEvent, tz: &chrono_tz::Tz) -> Option<EventData> {
    let start = parse_time(&e.start, e.all_day, tz)?;
    let mut end = parse_time(&e.end, e.all_day, tz).unwrap_or_else(|| start.clone());
    if e.all_day {
        // Clockenstein speichert das letzte Datum einschließlich, iCalendar das Folgedatum.
        end = end.add(Duration::days(1));
    }
    if end.to_utc(tz) < start.to_utc(tz) {
        end = start.clone();
    }
    let mut d = EventData::new(&e.summary, start, end);
    d.uid = if e.uid.trim().is_empty() { mk_core::model::new_uid() } else { e.uid.trim().to_string() };
    d.location = e.location.clone();
    d.description = e.description.clone();
    Some(d)
}

fn open_ro(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?)
}

/// Führt den Import aus. `dir` ist normalerweise [`data_dir`].
pub async fn import(store: &Store, dir: &Path, disable_reminders: bool) -> Result<Report> {
    let db = dir.join("calendars.db");
    if !db.exists() {
        anyhow::bail!(tf!(CkNone, db.display()));
    }
    let tz = mk_core::local_tz();
    let mut rep = Report::default();

    // Alles Benötigte lesen, danach die Verbindung schließen.
    let (accounts_rows, calendars, events) = {
        let c = open_ro(&db).context(Tx::CkUnreadable.s())?;
        let mut accs: Vec<(String, String, String, serde_json::Value)> = Vec::new();
        {
            let mut st = c.prepare("SELECT provider,id,name,details FROM accounts")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
            for r in rows.flatten() {
                accs.push((r.0, r.1, r.2, serde_json::from_str(&r.3).unwrap_or(serde_json::Value::Null)));
            }
        }
        let mut cals = Vec::new();
        {
            let mut st = c.prepare("SELECT provider,account_id,id,name,color,visible FROM calendars")?;
            let rows = st.query_map([], |r| {
                Ok(CkCalendar {
                    provider: r.get(0)?,
                    account_id: r.get(1)?,
                    id: r.get(2)?,
                    name: r.get(3)?,
                    color: r.get(4)?,
                    visible: r.get::<_, i64>(5)? != 0,
                })
            })?;
            cals.extend(rows.flatten());
        }
        let mut evs: HashMap<(String, String), Vec<CkEvent>> = HashMap::new();
        {
            let mut st = c.prepare(
                "SELECT account_id,calendar_id,uid,summary,location,description,all_day,start,end FROM events WHERE provider='local'",
            )?;
            let rows = st.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    CkEvent {
                        uid: r.get(2)?,
                        summary: r.get(3)?,
                        location: r.get(4)?,
                        description: r.get(5)?,
                        all_day: r.get::<_, i64>(6)? != 0,
                        start: r.get(7)?,
                        end: r.get(8)?,
                    },
                ))
            })?;
            for (a, k, e) in rows.flatten() {
                evs.entry((a, k)).or_default().push(e);
            }
        }
        (accs, cals, evs)
    };

    let mut imported_cals: Vec<(String, String, String)> = Vec::new();

    // Lokale Kalender
    for cal in calendars.iter().filter(|c| c.provider == "local") {
        let color = mk_core::colors::normalize(&cal.color).unwrap_or_else(|| mk_core::colors::LOCAL_DEFAULT.to_string());
        let mut target = match accounts::local_calendar_by_name(store, &cal.name)? {
            Some(c) => c,
            None => accounts::create_local_calendar(store, &cal.name, &color).await?,
        };
        target.visible = cal.visible || target.visible;
        let _ = store.update_calendar(&target);
        rep.calendars += 1;
        for e in events.get(&(cal.account_id.clone(), cal.id.clone())).map(|v| v.as_slice()).unwrap_or(&[]) {
            let Some(d) = to_event(e, &tz) else {
                rep.errors.push(tf!(CkBadTimes, e.summary));
                continue;
            };
            let existing = store.item_by_uid(&target.id, &d.uid)?;
            let res = match &existing {
                Some(it) => {
                    let mut c = it.calendar()?;
                    if let Some(m) = mk_core::model::master_mut(&mut c, ItemKind::Event) {
                        d.apply_to(m);
                    }
                    store.save_local(&target.id, Some(&it.id), &c, None)
                }
                None => store.save_local(&target.id, None, &d.to_new_calendar(), None),
            };
            match res {
                Ok(_) if existing.is_some() => rep.events_updated += 1,
                Ok(_) => rep.events_new += 1,
                Err(e2) => rep.errors.push(format!("{}: {e2}", mk_core::i18n::zitat(&e.summary))),
            }
        }
        imported_cals.push((cal.provider.clone(), cal.account_id.clone(), cal.id.clone()));
    }

    // Konten
    for (provider, id, name, details) in &accounts_rows {
        match provider.as_str() {
            "caldav" => {
                let url = details.get("url").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let user = details.get("username").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                if url.is_empty() {
                    continue;
                }
                let exists = store.accounts()?.into_iter().any(|a| {
                    a.kind == AccountKind::CalDav
                        && a.config.get("url").and_then(|v| v.as_str()) == Some(url.as_str())
                        && a.config.get("username").and_then(|v| v.as_str()) == Some(user.as_str())
                });
                if exists {
                    continue;
                }
                let password = clockenstein_password(id).await;
                let label = if name.is_empty() { user.clone() } else { name.clone() };
                match accounts::add_caldav_imported(store, &url, &user, &label, password.as_deref()).await {
                    Ok(_) => {
                        rep.caldav_accounts += 1;
                        if password.is_none() {
                            rep.caldav_without_password += 1;
                        }
                        for c in calendars.iter().filter(|c| c.provider == "caldav" && &c.account_id == id) {
                            imported_cals.push((c.provider.clone(), c.account_id.clone(), c.id.clone()));
                        }
                    }
                    Err(e) => rep.errors.push(tf!(CkAccountErr, label, format!("{:#}", e))),
                }
            }
            "google" => rep.google_accounts.push(if name.is_empty() { id.clone() } else { name.clone() }),
            _ => {}
        }
    }

    if disable_reminders && !imported_cals.is_empty() {
        match disable_clockenstein_reminders(&db, &imported_cals) {
            Ok(n) => rep.reminders_disabled = n,
            Err(e) => rep.errors.push(tf!(CkRemindersFail, e)),
        }
    }
    store.meta_set("clockenstein_import", &chrono::Utc::now().to_rfc3339())?;
    Ok(rep)
}

/// Schaltet in Clockenstein die Erinnerungen der übernommenen Kalender ab (Spalte `reminders`).
fn disable_clockenstein_reminders(db: &Path, cals: &[(String, String, String)]) -> Result<usize> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    let mut n = 0;
    for (p, a, k) in cals {
        n += c.execute("UPDATE calendars SET reminders=0 WHERE provider=?1 AND account_id=?2 AND id=?3", rusqlite::params![p, a, k])?;
    }
    Ok(n)
}

/// Passwort eines Clockenstein-CalDAV-Kontos aus dem Schlüsselbund (Schema org.x.clockenstein.CalDAV).
async fn clockenstein_password(account_id: &str) -> Option<String> {
    let kr = oo7::Keyring::new().await.ok()?;
    let _ = kr.unlock().await;
    let attrs = HashMap::from([("xdg:schema", "org.x.clockenstein.CalDAV"), ("account", account_id)]);
    let items = kr.search_items(&attrs).await.ok()?;
    let item = items.into_iter().next()?;
    let _ = item.unlock().await;
    let s = item.secret().await.ok()?;
    let p = String::from_utf8_lossy(&s).into_owned();
    (!p.is_empty()).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ck(dir: &Path) {
        let c = Connection::open(dir.join("calendars.db")).unwrap();
        c.execute_batch(
            r#"CREATE TABLE accounts (provider TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, details TEXT NOT NULL, PRIMARY KEY (provider, id));
            CREATE TABLE calendars (provider TEXT NOT NULL, account_id TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL, visible INTEGER NOT NULL, reminders INTEGER NOT NULL, writable INTEGER NOT NULL, is_primary INTEGER NOT NULL, sync_range TEXT NOT NULL, last_sync INTEGER, sync_error TEXT NOT NULL, revision TEXT NOT NULL, PRIMARY KEY (provider, account_id, id));
            CREATE TABLE events (provider TEXT NOT NULL, account_id TEXT NOT NULL, calendar_id TEXT NOT NULL, event_key TEXT NOT NULL, uid TEXT NOT NULL, summary TEXT NOT NULL, location TEXT NOT NULL, description TEXT NOT NULL, all_day INTEGER NOT NULL, start TEXT NOT NULL, end TEXT NOT NULL, editable INTEGER NOT NULL, event_type TEXT NOT NULL, remote_url TEXT, modified INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (provider, account_id, calendar_id, event_key));
            INSERT INTO accounts VALUES ('local','local','local','{}');
            INSERT INTO accounts VALUES ('google','g1','anna@example.org','{}');
            INSERT INTO calendars VALUES ('local','local','personal','Persönlich','#2aa198',1,1,1,0,'normal',NULL,'','');
            INSERT INTO events VALUES ('local','local','personal','u1','u1@ck','Zahnarzt','Praxis','',0,'2026-12-22T15:00:00+01:00','2026-12-22T15:45:00+01:00',1,'default',NULL,0);
            INSERT INTO events VALUES ('local','local','personal','u2','u2@ck','Urlaub','','',1,'2026-12-28','2026-12-30',1,'default',NULL,0);"#,
        )
        .unwrap();
    }

    #[test]
    fn datum_mit_umlaut() {
        let tz = chrono_tz::UTC;
        assert!(parse_time("2026-12-2ä", true, &tz).is_none());
        assert!(parse_time("2026-12-28T00:00", true, &tz).is_some());
    }

    #[tokio::test]
    async fn imports_local_calendar() {
        let tmp = tempfile::tempdir().unwrap();
        make_ck(tmp.path());
        unsafe { std::env::set_var("TZ", "Europe/Berlin") };
        mk_core::refresh_local_tz();
        let store = Store::open_in_memory().unwrap();
        accounts::set_local_dir_for_tests(tmp.path().join("lokal"));
        let rep = import(&store, tmp.path(), true).await.unwrap();
        assert_eq!((rep.calendars, rep.events_new, rep.events_updated), (1, 2, 0), "{}", rep.text());
        assert_eq!(rep.google_accounts, vec!["anna@example.org".to_string()]);
        assert_eq!(rep.reminders_disabled, 1);
        let cal = store.calendars().unwrap().into_iter().find(|c| c.name == "Persönlich").unwrap();
        assert_eq!(cal.color, "#2aa198");
        let items = store.items_of(&cal.id).unwrap();
        let urlaub = items.iter().find(|i| i.event().is_some_and(|e| e.summary == "Urlaub")).unwrap().event().unwrap();
        assert_eq!(urlaub.end, IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()));
        let za = items.iter().find(|i| i.event().is_some_and(|e| e.summary == "Zahnarzt")).unwrap().event().unwrap();
        assert_eq!(za.start.to_utc(&chrono_tz::UTC).format("%H:%M").to_string(), "14:00");
        // zweiter Import aktualisiert statt zu verdoppeln
        let rep2 = import(&store, tmp.path(), true).await.unwrap();
        assert_eq!((rep2.events_new, rep2.events_updated), (0, 2));
        let c = Connection::open(tmp.path().join("calendars.db")).unwrap();
        let r: i64 = c.query_row("SELECT reminders FROM calendars", [], |r| r.get(0)).unwrap();
        assert_eq!(r, 0);
    }
}
