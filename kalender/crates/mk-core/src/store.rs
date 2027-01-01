// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Lokaler Speicher (SQLite). Gemeinsame Datenbasis für Hintergrunddienst und Oberfläche.
//!
//! - Jedes Kalenderobjekt wird als vollständiger iCalendar-Text gespeichert (verlustfrei).
//! - Lokale Änderungen sind mit `dirty` markiert und werden vom Dienst synchronisiert.
//! - Gelöschte Objekte bleiben als Grabstein (`deleted`), bis der Server sie entfernt hat.
//! - Mehrere Prozesse greifen gleichzeitig zu (WAL-Modus). Änderungen anderer Prozesse
//!   erkennt man über [`Store::data_version`].
//! - Jeder Eintrag trägt eine Inhaltsnummer (`rev`). Beim Hochladen wird der gelesene Stand
//!   mitgegeben; nur wenn `rev` danach noch gleich ist, gilt der Eintrag als abgeglichen.
//! - Lesen, Prüfen und Schreiben gehören immer in eine Transaktion ([`Store::tx`]).

use crate::i18n::{Tx, tf};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use anyhow::{Context, Result, anyhow, bail};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::ical::{self, Component, IcalTime};
use crate::model::{self, Alarm, EventData, ItemKind, TaskData};
use crate::recur;

// ------------------------------------------------------------------ Datentypen

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountKind {
    /// Lokale Kalender als vdir-Ordner
    Local,
    /// Nextcloud oder anderer CalDAV-Server
    CalDav,
    /// Google Kalender + Google Tasks
    Google,
    /// Abonnierter Kalender (webcal/https, nur lesen)
    Webcal,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AccountKind::Local => "local",
            AccountKind::CalDav => "caldav",
            AccountKind::Google => "google",
            AccountKind::Webcal => "webcal",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "local" => AccountKind::Local,
            "caldav" => AccountKind::CalDav,
            "google" => AccountKind::Google,
            "webcal" => AccountKind::Webcal,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            AccountKind::Local => Tx::KindLocal.s(),
            AccountKind::CalDav => "Nextcloud / CalDAV",
            AccountKind::Google => "Google",
            AccountKind::Webcal => Tx::KindSubscription.s(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub kind: AccountKind,
    pub name: String,
    /// Kontoeinstellungen ohne Geheimnisse (Server-URL, Benutzername, Pfad …).
    pub config: serde_json::Value,
    /// Synchronisationszustand des Backends (Tokens o. ä., keine Zugangsdaten!).
    pub state: serde_json::Value,
    pub enabled: bool,
    pub last_sync: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    pub id: String,
    pub account_id: String,
    /// href (CalDAV), Kalender-/Listen-ID (Google), Ordnername (lokal)
    pub remote_id: String,
    pub name: String,
    /// #rrggbb
    pub color: String,
    pub supports_events: bool,
    pub supports_tasks: bool,
    pub readonly: bool,
    pub visible: bool,
    pub sort: i64,
    /// sync-token (CalDAV RFC 6578) bzw. nextSyncToken (Google)
    pub sync_token: Option<String>,
    /// getctag (CalDAV) bzw. Zeitstempel (Google Tasks updatedMin)
    pub ctag: Option<String>,
    /// Standard-Erinnerungen des Kalenders (Google defaultReminders)
    pub default_alarms: Vec<Alarm>,
    /// Weitere Anbieterdaten (verlustfrei mitgeführt)
    pub extra: serde_json::Value,
}

impl Calendar {
    pub fn new(account_id: &str, remote_id: &str, name: &str, color: &str) -> Self {
        Calendar {
            id: uuid::Uuid::new_v4().to_string(),
            account_id: account_id.to_string(),
            remote_id: remote_id.to_string(),
            name: name.to_string(),
            color: color.to_string(),
            supports_events: true,
            supports_tasks: true,
            readonly: false,
            visible: true,
            sort: 0,
            sync_token: None,
            ctag: None,
            default_alarms: Vec::new(),
            extra: serde_json::Value::Null,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub calendar_id: String,
    pub uid: String,
    pub kind: ItemKind,
    /// href (CalDAV), Event-/Task-ID (Google), Dateiname (lokal); `None` = noch nie hochgeladen
    pub remote_id: Option<String>,
    pub etag: Option<String>,
    /// Vollständiges VCALENDAR
    pub ics: String,
    /// Anbieterdaten (z. B. Original-JSON von Google), verlustfrei mitgeführt
    pub extra: serde_json::Value,
    pub dirty: bool,
    pub deleted: bool,
    /// Nummer des lokalen Inhalts: gleiche Nummer = gleicher Inhalt. Neue Nummern sind in der
    /// ganzen Datenbank einmalig; sie wird beim Speichern vergeben, nie vom Aufrufer.
    #[serde(default)]
    pub rev: i64,
}

impl Item {
    pub fn calendar(&self) -> Result<Component> {
        ical::parse_calendar(&self.ics).map_err(|e| anyhow!("{e}"))
    }
    pub fn event(&self) -> Option<EventData> {
        let cal = self.calendar().ok()?;
        EventData::from_component(model::master(&cal, ItemKind::Event)?)
    }
    pub fn task(&self) -> Option<TaskData> {
        let cal = self.calendar().ok()?;
        TaskData::from_component(model::master(&cal, ItemKind::Task)?)
    }
}

/// Ein einzelnes Vorkommen eines Termins (oder einer fälligen Aufgabe) für die Anzeige.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Occurrence {
    pub item_id: String,
    pub calendar_id: String,
    pub kind: ItemKind,
    pub summary: String,
    pub location: String,
    pub description: String,
    pub start: IcalTime,
    pub end: IcalTime,
    pub start_utc: DateTime<Utc>,
    pub end_utc: DateTime<Utc>,
    pub all_day: bool,
    /// Terminfarbe oder Kalenderfarbe (#rrggbb)
    pub color: String,
    pub recurrence_id: Option<IcalTime>,
    pub recurring: bool,
    pub status: String,
    pub class: String,
    pub transparent: bool,
    pub alarms: Vec<Alarm>,
    pub url: String,
    pub done: bool,
    pub readonly: bool,
}

/// Aufgabe für Listen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskRow {
    pub item_id: String,
    pub calendar_id: String,
    pub data: TaskData,
    pub color: String,
    pub readonly: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskFilter {
    Open,
    All,
    Done,
}

// ------------------------------------------------------------------ Store

pub struct Store {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL,
    config TEXT NOT NULL DEFAULT 'null', state TEXT NOT NULL DEFAULT 'null',
    enabled INTEGER NOT NULL DEFAULT 1, last_sync INTEGER, last_error TEXT,
    created INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS calendars (
    id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    remote_id TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL,
    supports_events INTEGER NOT NULL, supports_tasks INTEGER NOT NULL,
    readonly INTEGER NOT NULL, visible INTEGER NOT NULL, sort INTEGER NOT NULL DEFAULT 0,
    sync_token TEXT, ctag TEXT, default_alarms TEXT NOT NULL DEFAULT '[]', extra TEXT NOT NULL DEFAULT 'null',
    UNIQUE(account_id, remote_id)
);
CREATE TABLE IF NOT EXISTS items (
    id TEXT PRIMARY KEY, calendar_id TEXT NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    uid TEXT NOT NULL, kind TEXT NOT NULL, remote_id TEXT, etag TEXT, ics TEXT NOT NULL,
    extra TEXT NOT NULL DEFAULT 'null',
    summary TEXT NOT NULL DEFAULT '', search TEXT NOT NULL DEFAULT '',
    range_start INTEGER, range_end INTEGER,
    done INTEGER NOT NULL DEFAULT 0, parent_uid TEXT,
    dirty INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0,
    updated INTEGER NOT NULL, rev INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS items_cal ON items(calendar_id);
CREATE INDEX IF NOT EXISTS items_range ON items(range_start, range_end);
CREATE INDEX IF NOT EXISTS items_uid ON items(calendar_id, uid);
CREATE INDEX IF NOT EXISTS items_dirty ON items(dirty) WHERE dirty = 1;
CREATE TABLE IF NOT EXISTS alarm_state (
    key TEXT PRIMARY KEY, item_id TEXT NOT NULL, fired_at INTEGER,
    snoozed_until INTEGER, dismissed INTEGER NOT NULL DEFAULT 0, updated INTEGER NOT NULL
);
"#;

fn now_ts() -> i64 {
    Utc::now().timestamp()
}

fn to_dt(ts: Option<i64>) -> Option<DateTime<Utc>> {
    ts.and_then(|t| DateTime::from_timestamp(t, 0))
}

impl Store {
    /// Öffnet (oder erzeugt) die Datenbank. Datei 0600, Ordner 0700.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            crate::paths::ensure_private_dir(dir)?;
        }
        let conn = Connection::open(path).with_context(|| tf!(DbOpen, format!("{:?}", path)))?;
        crate::paths::restrict_file(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        Self::enable_wal(&conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::migrate(&mut conn).context(Tx::DbSetup.s())?;
        Ok(Store { conn: Mutex::new(conn) })
    }

    /// Öffnen Dienst und Oberfläche eine neue Datei gleichzeitig, meldet SQLite beim Umschalten auf
    /// WAL sofort „gesperrt“, ohne `busy_timeout` abzuwarten → selbst wiederholen.
    fn enable_wal(conn: &Connection) -> Result<()> {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match conn.pragma_update(None, "journal_mode", "WAL") {
                Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) && std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                r => return r.context(Tx::DbWal.s()),
            }
        }
    }

    /// Legt fehlende Tabellen an und hebt ältere Dateien auf den aktuellen Stand.
    /// Eine Transaktion, weil Dienst und Oberfläche gleichzeitig starten können.
    fn migrate(conn: &mut Connection) -> Result<()> {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        // Schema 1 → 2: Inhaltsnummer je Eintrag
        let has_rev: bool = tx.query_row("SELECT COUNT(*) FROM pragma_table_info('items') WHERE name='rev'", [], |r| r.get(0))?;
        if !has_rev {
            tx.execute("ALTER TABLE items ADD COLUMN rev INTEGER NOT NULL DEFAULT 0", [])?;
        }
        tx.execute("INSERT INTO meta(key, value) VALUES ('schema', '2') ON CONFLICT(key) DO UPDATE SET value='2' WHERE value='1'", [])?;
        tx.commit()?;
        Ok(())
    }

    /// Führt `f` in einer Schreib-Transaktion aus: entweder alles oder nichts, und kein anderer
    /// Prozess kann zwischen Lesen und Schreiben etwas ändern.
    fn tx<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let r = f(&tx)?;
        tx.commit()?;
        Ok(r)
    }

    fn c(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ändert sich, sobald ein anderer Prozess etwas gespeichert hat.
    pub fn data_version(&self) -> i64 {
        self.c().query_row("PRAGMA data_version", [], |r| r.get(0)).unwrap_or(0)
    }

    pub fn meta_get(&self, key: &str) -> Option<String> {
        self.c().query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn meta_set(&self, key: &str, value: &str) -> Result<()> {
        self.c().execute("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
        Ok(())
    }

    // -------------------------------------------------------------- Konten

    pub fn add_account(&self, kind: AccountKind, name: &str, config: serde_json::Value) -> Result<Account> {
        let acc = Account {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            name: name.to_string(),
            config,
            state: serde_json::Value::Null,
            enabled: true,
            last_sync: None,
            last_error: None,
        };
        self.c().execute(
            "INSERT INTO accounts(id,kind,name,config,state,enabled,created) VALUES(?1,?2,?3,?4,'null',1,?5)",
            params![acc.id, kind.as_str(), acc.name, acc.config.to_string(), now_ts()],
        )?;
        Ok(acc)
    }

    pub fn update_account(&self, a: &Account) -> Result<()> {
        self.c().execute(
            "UPDATE accounts SET name=?2, config=?3, state=?4, enabled=?5, last_sync=?6, last_error=?7 WHERE id=?1",
            params![
                a.id,
                a.name,
                a.config.to_string(),
                a.state.to_string(),
                a.enabled,
                a.last_sync.map(|d| d.timestamp()),
                a.last_error
            ],
        )?;
        Ok(())
    }

    pub fn set_account_sync_result(&self, id: &str, error: Option<&str>) -> Result<()> {
        if error.is_none() {
            self.c().execute("UPDATE accounts SET last_sync=?2, last_error=NULL WHERE id=?1", params![id, now_ts()])?;
        } else {
            self.c().execute("UPDATE accounts SET last_error=?2 WHERE id=?1", params![id, error])?;
        }
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> Result<()> {
        let c = self.c();
        c.execute("DELETE FROM alarm_state WHERE item_id IN (SELECT i.id FROM items i JOIN calendars k ON k.id=i.calendar_id WHERE k.account_id=?1)", [id])?;
        c.execute("DELETE FROM accounts WHERE id=?1", [id])?;
        Ok(())
    }

    fn row_account(r: &rusqlite::Row) -> rusqlite::Result<Account> {
        let kind: String = r.get(1)?;
        let config: String = r.get(3)?;
        let state: String = r.get(4)?;
        Ok(Account {
            id: r.get(0)?,
            kind: AccountKind::parse(&kind).unwrap_or(AccountKind::Local),
            name: r.get(2)?,
            config: serde_json::from_str(&config).unwrap_or_default(),
            state: serde_json::from_str(&state).unwrap_or_default(),
            enabled: r.get(5)?,
            last_sync: to_dt(r.get(6)?),
            last_error: r.get(7)?,
        })
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let c = self.c();
        let mut st = c.prepare("SELECT id,kind,name,config,state,enabled,last_sync,last_error FROM accounts ORDER BY created")?;
        let v = st.query_map([], Self::row_account)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn account(&self, id: &str) -> Result<Account> {
        self.c()
            .query_row("SELECT id,kind,name,config,state,enabled,last_sync,last_error FROM accounts WHERE id=?1", [id], Self::row_account)
            .optional()?
            .ok_or_else(|| anyhow!(tf!(AccountMissing, id)))
    }

    // -------------------------------------------------------------- Kalender

    pub fn upsert_calendar(&self, cal: &Calendar) -> Result<Calendar> {
        let c = self.c();
        let existing: Option<String> = c
            .query_row("SELECT id FROM calendars WHERE account_id=?1 AND remote_id=?2", params![cal.account_id, cal.remote_id], |r| r.get(0))
            .optional()?;
        let mut cal = cal.clone();
        let alarms = serde_json::to_string(&cal.default_alarms)?;
        match existing {
            Some(id) => {
                cal.id = id;
                // visible und sort gehören dem Benutzer – beim Sync nicht überschreiben.
                c.execute(
                    "UPDATE calendars SET name=?2, color=?3, supports_events=?4, supports_tasks=?5, readonly=?6, default_alarms=?7, extra=?8 WHERE id=?1",
                    params![cal.id, cal.name, cal.color, cal.supports_events, cal.supports_tasks, cal.readonly, alarms, cal.extra.to_string()],
                )?;
            }
            None => {
                c.execute(
                    "INSERT INTO calendars(id,account_id,remote_id,name,color,supports_events,supports_tasks,readonly,visible,sort,sync_token,ctag,default_alarms,extra)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
                    params![cal.id, cal.account_id, cal.remote_id, cal.name, cal.color, cal.supports_events, cal.supports_tasks, cal.readonly, cal.visible, cal.sort, cal.sync_token, cal.ctag, alarms, cal.extra.to_string()],
                )?;
            }
        }
        drop(c);
        self.calendar(&cal.id)
    }

    /// Benutzeränderungen (Name, Farbe, sichtbar, Reihenfolge).
    pub fn update_calendar(&self, cal: &Calendar) -> Result<()> {
        self.c().execute(
            "UPDATE calendars SET name=?2, color=?3, visible=?4, sort=?5, readonly=?6, default_alarms=?7, extra=?8 WHERE id=?1",
            params![cal.id, cal.name, cal.color, cal.visible, cal.sort, cal.readonly, serde_json::to_string(&cal.default_alarms)?, cal.extra.to_string()],
        )?;
        Ok(())
    }

    pub fn set_calendar_sync(&self, id: &str, sync_token: Option<&str>, ctag: Option<&str>) -> Result<()> {
        self.c().execute("UPDATE calendars SET sync_token=?2, ctag=?3 WHERE id=?1", params![id, sync_token, ctag])?;
        Ok(())
    }

    pub fn delete_calendar(&self, id: &str) -> Result<()> {
        self.tx(|c| delete_calendar_in(c, id))
    }

    /// Entfernt einen Kalender nur, wenn darin nichts auf das Hochladen wartet.
    /// Rückgabe: Anzahl ungesendeter Änderungen (0 = entfernt, sonst blieb alles bestehen).
    pub fn delete_calendar_if_clean(&self, id: &str) -> Result<usize> {
        self.tx(|c| {
            let n: i64 = c.query_row("SELECT COUNT(*) FROM items WHERE calendar_id=?1 AND dirty=1", [id], |r| r.get(0))?;
            if n == 0 {
                delete_calendar_in(c, id)?;
            }
            Ok(n as usize)
        })
    }

    fn row_calendar(r: &rusqlite::Row) -> rusqlite::Result<Calendar> {
        let alarms: String = r.get(12)?;
        let extra: String = r.get(13)?;
        Ok(Calendar {
            id: r.get(0)?,
            account_id: r.get(1)?,
            remote_id: r.get(2)?,
            name: r.get(3)?,
            color: r.get(4)?,
            supports_events: r.get(5)?,
            supports_tasks: r.get(6)?,
            readonly: r.get(7)?,
            visible: r.get(8)?,
            sort: r.get(9)?,
            sync_token: r.get(10)?,
            ctag: r.get(11)?,
            default_alarms: serde_json::from_str(&alarms).unwrap_or_default(),
            extra: serde_json::from_str(&extra).unwrap_or_default(),
        })
    }

    const CAL_COLS: &'static str =
        "id,account_id,remote_id,name,color,supports_events,supports_tasks,readonly,visible,sort,sync_token,ctag,default_alarms,extra";

    pub fn calendars(&self) -> Result<Vec<Calendar>> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {} FROM calendars k ORDER BY (SELECT created FROM accounts a WHERE a.id=k.account_id), sort, name",
            Self::CAL_COLS
        ))?;
        let v = st.query_map([], Self::row_calendar)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn calendars_of(&self, account_id: &str) -> Result<Vec<Calendar>> {
        Ok(self.calendars()?.into_iter().filter(|c| c.account_id == account_id).collect())
    }

    pub fn calendar(&self, id: &str) -> Result<Calendar> {
        calendar_in(&self.c(), id)
    }

    // -------------------------------------------------------------- Objekte

    fn row_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
        let kind: String = r.get(3)?;
        let extra: String = r.get(7)?;
        Ok(Item {
            id: r.get(0)?,
            calendar_id: r.get(1)?,
            uid: r.get(2)?,
            kind: ItemKind::parse(&kind).unwrap_or(ItemKind::Event),
            remote_id: r.get(4)?,
            etag: r.get(5)?,
            ics: r.get(6)?,
            extra: serde_json::from_str(&extra).unwrap_or_default(),
            dirty: r.get(8)?,
            deleted: r.get(9)?,
            rev: r.get(10)?,
        })
    }

    const ITEM_COLS: &'static str = "id,calendar_id,uid,kind,remote_id,etag,ics,extra,dirty,deleted,rev";

    pub fn item(&self, id: &str) -> Result<Item> {
        item_in(&self.c(), id)?.ok_or_else(|| anyhow!(tf!(EntryMissing, id)))
    }

    pub fn item_by_remote(&self, calendar_id: &str, remote_id: &str) -> Result<Option<Item>> {
        item_by_remote_in(&self.c(), calendar_id, remote_id)
    }

    pub fn item_by_uid(&self, calendar_id: &str, uid: &str) -> Result<Option<Item>> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {} FROM items WHERE calendar_id=?1 AND uid=?2 AND deleted=0", Self::ITEM_COLS),
                params![calendar_id, uid],
                Self::row_item,
            )
            .optional()?)
    }

    /// Alle Objekte eines Kalenders (inklusive Grabsteine).
    pub fn items_of(&self, calendar_id: &str) -> Result<Vec<Item>> {
        let c = self.c();
        let mut st = c.prepare(&format!("SELECT {} FROM items WHERE calendar_id=?1", Self::ITEM_COLS))?;
        let v = st.query_map([calendar_id], Self::row_item)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Lokal geänderte oder gelöschte Objekte eines Kalenders (Ausgangskorb).
    pub fn dirty_items(&self, calendar_id: &str) -> Result<Vec<Item>> {
        let c = self.c();
        let mut st = c.prepare(&format!("SELECT {} FROM items WHERE calendar_id=?1 AND dirty=1 ORDER BY updated", Self::ITEM_COLS))?;
        let v = st.query_map([calendar_id], Self::row_item)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn dirty_count(&self) -> i64 {
        self.c().query_row("SELECT COUNT(*) FROM items WHERE dirty=1", [], |r| r.get(0)).unwrap_or(0)
    }

    /// Speichert eine lokale Änderung (Oberfläche). Wird beim nächsten Sync hochgeladen.
    pub fn save_local(&self, calendar_id: &str, item_id: Option<&str>, cal: &Component, extra: Option<serde_json::Value>) -> Result<Item> {
        self.tx(|c| save_local_in(c, calendar_id, item_id, cal, extra))
    }

    /// Verschiebt einen Eintrag in einen anderen Kalender: zuerst im Ziel anlegen, dann den alten
    /// löschen – beides zusammen oder gar nicht.
    pub fn move_item(&self, item_id: &str, target_calendar: &str) -> Result<Item> {
        self.tx(|c| {
            let it = item_in(c, item_id)?.ok_or_else(|| anyhow!(tf!(EntryMissing, item_id)))?;
            if it.calendar_id == target_calendar {
                return Ok(it);
            }
            let new = save_local_in(c, target_calendar, None, &it.calendar()?, None)?;
            delete_local_in(c, item_id)?;
            Ok(new)
        })
    }

    /// Löscht lokal. Noch nie hochgeladene Einträge verschwinden sofort,
    /// andere bleiben als Grabstein bis zum Sync.
    pub fn delete_local(&self, item_id: &str) -> Result<()> {
        self.tx(|c| delete_local_in(c, item_id))
    }

    /// Stellt den Inhalt eines früheren Standes wieder her (Rückgängig). Was der Abgleich inzwischen
    /// über den Server erfahren hat (Pfad, ETag, Anbieterdaten), bleibt auf dem aktuellen Stand.
    pub fn restore(&self, item: &Item) -> Result<()> {
        self.tx(|c| restore_in(c, item))
    }

    /// Macht mehrere Änderungen zusammen rückgängig (oder wiederholt sie). Hat sich einer der Einträge
    /// seither anderswo geändert (Abgleich, zweites Fenster), wird nichts angetastet und ein Fehler gemeldet.
    pub fn revert_all(&self, steps: &[Revert]) -> Result<()> {
        self.tx(|c| {
            for s in steps {
                let live = |i: &Option<Item>| i.as_ref().filter(|i| !i.deleted).map(|i| i.rev);
                if live(&item_in(c, &s.item_id)?) != live(&s.expected) {
                    bail!(Tx::EntryChanged.s());
                }
            }
            for s in steps {
                match s.target.as_ref().filter(|t| !t.deleted) {
                    Some(t) => restore_in(c, t)?,
                    None => {
                        if item_in(c, &s.item_id)?.is_some_and(|i| !i.deleted) {
                            delete_local_in(c, &s.item_id)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }

    /// Übernimmt einen Eintrag vom Server. Lokale ungesicherte Änderungen werden NICHT überschrieben
    /// (Rückgabe `false`), damit der Sync sie zuerst hochladen bzw. den Konflikt lösen kann.
    pub fn upsert_remote(&self, calendar_id: &str, remote_id: &str, etag: Option<&str>, ics: &str, extra: serde_json::Value) -> Result<bool> {
        self.tx(|c| {
            let existing = item_by_remote_in(c, calendar_id, remote_id)?;
            if let Some(e) = &existing {
                if e.dirty {
                    return Ok(false);
                }
                if e.etag.as_deref() == etag && etag.is_some() && e.ics == ics {
                    return Ok(true);
                }
            }
            write_server_in(c, existing.as_ref(), calendar_id, remote_id, etag, ics, extra)?;
            Ok(true)
        })
    }

    /// Nach erfolgreichem Hochladen. `uploaded` ist genau der Stand, der gesendet wurde.
    ///
    /// Ist der Eintrag seither unverändert, gilt er als abgeglichen (`ics`: vom Server angepasste
    /// Fassung). Wurde er während des Hochladens geändert, werden nur Pfad, ETag und Anbieterdaten
    /// übernommen – Inhalt und Markierung bleiben, der nächste Abgleich lädt ihn hoch.
    pub fn mark_synced(&self, uploaded: &Item, remote_id: &str, etag: Option<&str>, ics: Option<&str>, extra: Option<serde_json::Value>) -> Result<()> {
        self.tx(|c| {
            let current = item_in(c, &uploaded.id)?;
            let gone = current.is_none();
            let mut it = match current {
                Some(it) => it,
                // Neu angelegt und während des ersten Hochladens wieder gelöscht: der Server hat ihn
                // jetzt, also dort beim nächsten Abgleich löschen.
                None if uploaded.remote_id.is_none() && !uploaded.deleted && calendar_exists(c, &uploaded.calendar_id)? => {
                    Item { deleted: true, dirty: true, rev: next_rev(c)?, ..uploaded.clone() }
                }
                None => return Ok(()),
            };
            let unchanged = !gone && it.rev == uploaded.rev;
            if unchanged && it.deleted {
                return purge_in(c, &it.id);
            }
            it.remote_id = Some(remote_id.to_string());
            it.etag = etag.map(str::to_string);
            if let Some(x) = extra {
                it.extra = x;
            }
            if unchanged {
                if let Some(i) = ics {
                    it.ics = i.to_string();
                    // Der Anbieter kann eine eigene Kennung vergeben haben.
                    if let Some((_, uid)) = it.calendar().ok().as_ref().and_then(model::detect) {
                        it.uid = uid;
                    }
                }
                it.dirty = false;
            }
            write_item_in(c, &it)
        })
    }

    /// Der Server hat den Eintrag gelöscht (bzw. kannte ihn nicht mehr). Wurde das Löschen inzwischen
    /// rückgängig gemacht, bleibt der Eintrag und wird als neuer hochgeladen.
    pub fn mark_deleted_remote(&self, item_id: &str) -> Result<()> {
        self.tx(|c| match item_in(c, item_id)? {
            Some(it) if !it.deleted => write_item_in(c, &Item { remote_id: None, etag: None, dirty: true, ..it }),
            _ => purge_in(c, item_id),
        })
    }

    /// Konflikt: übernimmt die Serverfassung und bewahrt die *aktuelle* lokale Fassung als Kopie auf,
    /// falls sie sich unterscheidet. Rückgabe: Wurde eine Kopie angelegt?
    pub fn adopt_server(&self, item_id: &str, remote_id: &str, etag: Option<&str>, ics: &str, extra: serde_json::Value) -> Result<bool> {
        self.tx(|c| {
            let Some(it) = item_in(c, item_id)? else { return Ok(false) };
            let copy = !it.deleted && !same_content(&it.ics, ics);
            if copy {
                conflict_copy_in(c, &it)?;
            }
            write_server_in(c, Some(&it), &it.calendar_id, remote_id, etag, ics, extra)?;
            Ok(copy)
        })
    }

    /// Der Server hat den Eintrag gelöscht, lokal wurde er geändert: als neue Kopie weiterführen.
    /// Rückgabe: Wurde eine Kopie angelegt?
    pub fn detach_as_copy(&self, item_id: &str) -> Result<bool> {
        self.tx(|c| {
            let Some(it) = item_in(c, item_id)? else { return Ok(false) };
            if !it.deleted {
                conflict_copy_in(c, &it)?;
            }
            purge_in(c, item_id)?;
            Ok(!it.deleted)
        })
    }

    /// Endgültig entfernen, weil er auf dem Server fehlt – ausser er wurde lokal geändert.
    /// Rückgabe: entfernt?
    pub fn purge_if_clean(&self, item_id: &str) -> Result<bool> {
        self.tx(|c| match item_in(c, item_id)? {
            Some(it) if !it.dirty => purge_in(c, item_id).map(|_| true),
            _ => Ok(false),
        })
    }

    /// Wie [`Store::purge_if_clean`], über die ID auf dem Server.
    pub fn purge_remote(&self, calendar_id: &str, remote_id: &str) -> Result<()> {
        self.tx(|c| match item_by_remote_in(c, calendar_id, remote_id)? {
            Some(it) if !it.dirty => purge_in(c, &it.id),
            _ => Ok(()),
        })
    }

    /// Bewahrt bei einem Konflikt die lokale Fassung als eigene Kopie auf (kein Datenverlust).
    pub fn save_conflict_copy(&self, item: &Item) -> Result<Item> {
        self.tx(|c| conflict_copy_in(c, item))
    }

    // -------------------------------------------------------------- Abfragen

    fn visible_calendars(&self) -> Result<Vec<Calendar>> {
        let enabled: Vec<String> = self.accounts()?.into_iter().filter(|a| a.enabled).map(|a| a.id).collect();
        Ok(self.calendars()?.into_iter().filter(|c| c.visible && enabled.contains(&c.account_id)).collect())
    }

    /// Alle sichtbaren Vorkommen im Zeitraum [from, to), sortiert nach Beginn.
    /// `with_tasks`: fällige Aufgaben als Einträge mit aufnehmen.
    pub fn occurrences(&self, from: DateTime<Utc>, to: DateTime<Utc>, with_tasks: bool) -> Result<Vec<Occurrence>> {
        let cals = self.visible_calendars()?;
        self.occurrences_in(&cals, from, to, with_tasks)
    }

    pub fn occurrences_in(&self, cals: &[Calendar], from: DateTime<Utc>, to: DateTime<Utc>, with_tasks: bool) -> Result<Vec<Occurrence>> {
        let tz = crate::local_tz();
        let mut out = Vec::new();
        let rows: Vec<Item> = {
            let c = self.c();
            let mut st = c.prepare(&format!(
                "SELECT {} FROM items WHERE deleted=0 AND range_start < ?1 AND range_end >= ?2 AND calendar_id=?3",
                Self::ITEM_COLS
            ))?;
            let mut v = Vec::new();
            for k in cals {
                // Grenzen großzügig: ganztägige Termine werden in Ortszeit gedeutet, und die Zeitzone kann
                // seit dem Speichern gewechselt haben (höchstens 26 Stunden Unterschied).
                let rows = st.query_map(params![to.timestamp() + 2 * 86_400, from.timestamp() - 2 * 86_400, k.id], Self::row_item)?;
                for r in rows {
                    v.push(r?);
                }
            }
            v
        };
        for it in rows {
            if it.kind == ItemKind::Task && !with_tasks {
                continue;
            }
            let Some(k) = cals.iter().find(|c| c.id == it.calendar_id) else { continue };
            let Ok(cal) = it.calendar() else { continue };
            for inst in recur::expand(&cal, it.kind, from, to, &tz) {
                let comp = &cal.children[inst.component];
                let (summary, location, description, status, class, transparent, alarms, url, color, done) = match it.kind {
                    ItemKind::Event => {
                        let Some(e) = EventData::from_component(comp) else { continue };
                        let color = e.color.as_deref().and_then(crate::colors::normalize).unwrap_or_else(|| k.color.clone());
                        let alarms = if e.alarms.is_empty() { k.default_alarms.clone() } else { e.alarms };
                        (e.summary, e.location, e.description, e.status, e.class, e.transparent, alarms, e.url, color, false)
                    }
                    ItemKind::Task => {
                        let Some(t) = TaskData::from_component(comp) else { continue };
                        let done = t.is_done();
                        (t.summary, t.location, t.description, t.status, t.class, true, t.alarms, t.url, k.color.clone(), done)
                    }
                };
                out.push(Occurrence {
                    item_id: it.id.clone(),
                    calendar_id: it.calendar_id.clone(),
                    kind: it.kind,
                    summary,
                    location,
                    description,
                    start_utc: inst.start.to_utc(&tz),
                    end_utc: inst.end.to_utc(&tz),
                    all_day: inst.start.is_date(),
                    start: inst.start,
                    end: inst.end,
                    recurring: inst.recurrence_id.is_some(),
                    recurrence_id: inst.recurrence_id,
                    status,
                    class,
                    transparent,
                    alarms,
                    url,
                    color,
                    done,
                    readonly: k.readonly,
                });
            }
        }
        out.sort_by(|a, b| (!a.all_day, a.start_utc, &a.summary).cmp(&(!b.all_day, b.start_utc, &b.summary)));
        Ok(out)
    }

    /// Vorkommen an einem Kalendertag (Ortszeit).
    pub fn occurrences_on(&self, day: NaiveDate, with_tasks: bool) -> Result<Vec<Occurrence>> {
        let tz = crate::local_tz();
        let from = ical::local_to_utc(&tz, day.and_hms_opt(0, 0, 0).unwrap());
        let to = ical::local_to_utc(&tz, (day + chrono::Duration::days(1)).and_hms_opt(0, 0, 0).unwrap());
        self.occurrences(from, to, with_tasks)
    }

    /// Aufgaben aus sichtbaren Kalendern.
    pub fn tasks(&self, filter: TaskFilter) -> Result<Vec<TaskRow>> {
        let cals = self.visible_calendars()?;
        let mut out = Vec::new();
        let rows: Vec<Item> = {
            let c = self.c();
            let sql = format!(
                "SELECT {} FROM items WHERE deleted=0 AND kind='task' AND calendar_id=?1 {}",
                Self::ITEM_COLS,
                match filter {
                    TaskFilter::Open => "AND done=0",
                    TaskFilter::Done => "AND done=1",
                    TaskFilter::All => "",
                }
            );
            let mut st = c.prepare(&sql)?;
            let mut v = Vec::new();
            for k in &cals {
                for r in st.query_map([&k.id], Self::row_item)? {
                    v.push(r?);
                }
            }
            v
        };
        for it in rows {
            let Some(t) = it.task() else { continue };
            let k = cals.iter().find(|c| c.id == it.calendar_id).unwrap();
            out.push(TaskRow { item_id: it.id, calendar_id: it.calendar_id, data: t, color: k.color.clone(), readonly: k.readonly });
        }
        let tz = crate::local_tz();
        out.sort_by(|a, b| {
            let da = a.data.due.as_ref().map(|d| d.to_utc(&tz));
            let db = b.data.due.as_ref().map(|d| d.to_utc(&tz));
            (da.is_none(), da, a.data.sort_order, a.data.summary.to_lowercase()).cmp(&(db.is_none(), db, b.data.sort_order, b.data.summary.to_lowercase()))
        });
        Ok(out)
    }

    /// Volltextsuche in Titel, Ort, Beschreibung, Kategorien und Teilnehmern.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Item>> {
        let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).filter(|w| !w.is_empty()).take(8).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let visible: Vec<String> = self.visible_calendars()?.into_iter().map(|c| c.id).collect();
        let c = self.c();
        let mut sql = format!("SELECT {} FROM items WHERE deleted=0", Self::ITEM_COLS);
        for i in 0..words.len() {
            sql.push_str(&format!(" AND search LIKE ?{} ESCAPE '\\'", i + 1));
        }
        sql.push_str(" ORDER BY range_start DESC");
        let mut st = c.prepare(&sql)?;
        let pats: Vec<String> = words
            .iter()
            .map(|w| format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
            .collect();
        let v = st
            .query_map(rusqlite::params_from_iter(pats.iter()), Self::row_item)?
            .filter_map(|r| r.ok())
            .filter(|i| visible.contains(&i.calendar_id))
            .take(limit)
            .collect();
        Ok(v)
    }

    // -------------------------------------------------------------- Erinnerungszustand

    pub fn alarm_state(&self, key: &str) -> Result<Option<AlarmState>> {
        Ok(self
            .c()
            .query_row("SELECT key,item_id,fired_at,snoozed_until,dismissed FROM alarm_state WHERE key=?1", [key], |r| {
                Ok(AlarmState { key: r.get(0)?, item_id: r.get(1)?, fired_at: to_dt(r.get(2)?), snoozed_until: to_dt(r.get(3)?), dismissed: r.get(4)? })
            })
            .optional()?)
    }

    /// Geschlummerte Erinnerungen, deren Schlummerzeit abgelaufen ist.
    pub fn snoozed_due(&self, now: DateTime<Utc>) -> Result<Vec<AlarmState>> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT key,item_id,fired_at,snoozed_until,dismissed FROM alarm_state WHERE dismissed=0 AND snoozed_until IS NOT NULL AND snoozed_until<=?1",
        )?;
        let rows = st.query_map([now.timestamp()], |r| {
            Ok(AlarmState { key: r.get(0)?, item_id: r.get(1)?, fired_at: to_dt(r.get(2)?), snoozed_until: to_dt(r.get(3)?), dismissed: r.get(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn set_alarm_state(&self, s: &AlarmState) -> Result<()> {
        self.c().execute(
            "INSERT INTO alarm_state(key,item_id,fired_at,snoozed_until,dismissed,updated) VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(key) DO UPDATE SET fired_at=excluded.fired_at, snoozed_until=excluded.snoozed_until, dismissed=excluded.dismissed, updated=excluded.updated",
            params![s.key, s.item_id, s.fired_at.map(|d| d.timestamp()), s.snoozed_until.map(|d| d.timestamp()), s.dismissed, now_ts()],
        )?;
        Ok(())
    }

    /// Alte Erinnerungszustände aufräumen.
    pub fn prune_alarm_state(&self, older_than: DateTime<Utc>) -> Result<()> {
        self.c().execute("DELETE FROM alarm_state WHERE updated < ?1", [older_than.timestamp()])?;
        Ok(())
    }

    /// Exportiert alle Einträge eines Kalenders als eine .ics-Datei.
    pub fn export_calendar(&self, calendar_id: &str) -> Result<String> {
        let mut out = model::new_calendar();
        let k = self.calendar(calendar_id)?;
        out.push(ical::Property::text("X-WR-CALNAME", &k.name));
        for it in self.items_of(calendar_id)?.into_iter().filter(|i| !i.deleted) {
            if let Ok(c) = it.calendar() {
                for ch in c.children {
                    if ch.name == "VTIMEZONE" && out.children.iter().any(|x| x.name == "VTIMEZONE" && x.text("TZID") == ch.text("TZID")) {
                        continue;
                    }
                    out.children.push(ch);
                }
            }
        }
        // VTIMEZONE nach vorn sortieren.
        out.children.sort_by_key(|c| c.name != "VTIMEZONE");
        Ok(out.to_ics())
    }

    /// Importiert eine .ics-Datei in einen Kalender. Vorhandene UIDs werden aktualisiert.
    /// Rückgabe: (neu, aktualisiert, Fehler)
    pub fn import_ics(&self, calendar_id: &str, text: &str) -> Result<(usize, usize, Vec<String>)> {
        let mut errors = Vec::new();
        let roots = ical::parse(text).map_err(|e| anyhow!(tf!(FileInvalid, e)))?;
        let (mut new, mut upd) = (0, 0);
        for root in roots.iter().filter(|r| r.name == "VCALENDAR") {
            for obj in model::split_objects(root) {
                let Some((_, uid)) = model::detect(&obj) else { continue };
                let existing = self.item_by_uid(calendar_id, &uid)?;
                match self.save_local(calendar_id, existing.as_ref().map(|e| e.id.as_str()), &obj, None) {
                    Ok(_) if existing.is_some() => upd += 1,
                    Ok(_) => new += 1,
                    Err(e) => errors.push(format!("{uid}: {e}")),
                }
            }
        }
        Ok((new, upd, errors))
    }
}

// ------------------------------------------------------------------ Bausteine innerhalb einer Transaktion

/// Ein Schritt von [`Store::revert_all`].
#[derive(Debug, Clone)]
pub struct Revert {
    pub item_id: String,
    /// Stand, der jetzt vorliegen muss
    pub expected: Option<Item>,
    /// Stand, der hergestellt wird (`None` = Eintrag gab es nicht)
    pub target: Option<Item>,
}

fn next_rev(c: &Connection) -> Result<i64> {
    Ok(c.query_row(
        "INSERT INTO meta(key,value) VALUES('item_rev','1') ON CONFLICT(key) DO UPDATE SET value=CAST(value AS INTEGER)+1 RETURNING CAST(value AS INTEGER)",
        [],
        |r| r.get(0),
    )?)
}

fn item_in(c: &Connection, id: &str) -> Result<Option<Item>> {
    Ok(c.query_row(&format!("SELECT {} FROM items WHERE id=?1", Store::ITEM_COLS), [id], Store::row_item).optional()?)
}

fn item_by_remote_in(c: &Connection, calendar_id: &str, remote_id: &str) -> Result<Option<Item>> {
    Ok(c.query_row(
        &format!("SELECT {} FROM items WHERE calendar_id=?1 AND remote_id=?2", Store::ITEM_COLS),
        params![calendar_id, remote_id],
        Store::row_item,
    )
    .optional()?)
}

fn calendar_in(c: &Connection, id: &str) -> Result<Calendar> {
    c.query_row(&format!("SELECT {} FROM calendars WHERE id=?1", Store::CAL_COLS), [id], Store::row_calendar)
        .optional()?
        .ok_or_else(|| anyhow!(tf!(CalendarMissing, id)))
}

fn calendar_exists(c: &Connection, id: &str) -> Result<bool> {
    Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM calendars WHERE id=?1)", [id], |r| r.get(0))?)
}

fn writable_in(c: &Connection, calendar_id: &str) -> Result<()> {
    let k = calendar_in(c, calendar_id)?;
    if k.readonly {
        bail!(tf!(CalendarReadonlyNamed, k.name));
    }
    Ok(())
}

fn delete_calendar_in(c: &Connection, id: &str) -> Result<()> {
    c.execute("DELETE FROM alarm_state WHERE item_id IN (SELECT id FROM items WHERE calendar_id=?1)", [id])?;
    c.execute("DELETE FROM calendars WHERE id=?1", [id])?;
    Ok(())
}

fn purge_in(c: &Connection, item_id: &str) -> Result<()> {
    c.execute("DELETE FROM alarm_state WHERE item_id=?1", [item_id])?;
    c.execute("DELETE FROM items WHERE id=?1", [item_id])?;
    Ok(())
}

fn same_content(a: &str, b: &str) -> bool {
    a.replace("\r\n", "\n").trim() == b.replace("\r\n", "\n").trim()
}

fn write_item_in(c: &Connection, it: &Item) -> Result<()> {
    let cal = ical::parse_calendar(&it.ics).map_err(|e| anyhow!(tf!(EntryInvalid, e)))?;
    let tz = crate::local_tz();
    let (range_start, range_end) = recur::coverage(&cal, it.kind, &tz).map(|(a, b)| (Some(a), Some(b))).unwrap_or((None, None));
    let (summary, search, done, parent) = match it.kind {
        ItemKind::Event => {
            let e = model::master(&cal, ItemKind::Event).and_then(EventData::from_component);
            let s = e.as_ref().map(|e| e.summary.clone()).unwrap_or_default();
            let search = e
                .map(|e| {
                    let att: Vec<String> = e.attendees.iter().map(|a| format!("{} {}", a.name.clone().unwrap_or_default(), a.email)).collect();
                    format!("{} {} {} {} {}", e.summary, e.location, e.description, e.categories.join(" "), att.join(" "))
                })
                .unwrap_or_default();
            (s, search, false, None)
        }
        ItemKind::Task => {
            let t = model::master(&cal, ItemKind::Task).and_then(TaskData::from_component);
            let s = t.as_ref().map(|t| t.summary.clone()).unwrap_or_default();
            let done = t.as_ref().is_some_and(|t| t.is_done() || t.status == "CANCELLED");
            let parent = t.as_ref().and_then(|t| t.parent.clone());
            let search = t.map(|t| format!("{} {} {} {}", t.summary, t.description, t.location, t.categories.join(" "))).unwrap_or_default();
            (s, search, done, parent)
        }
    };
    c.execute(
        "INSERT INTO items(id,calendar_id,uid,kind,remote_id,etag,ics,extra,summary,search,range_start,range_end,done,parent_uid,dirty,deleted,updated,rev)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)
         ON CONFLICT(id) DO UPDATE SET calendar_id=excluded.calendar_id, uid=excluded.uid, kind=excluded.kind, remote_id=excluded.remote_id,
           etag=excluded.etag, ics=excluded.ics, extra=excluded.extra, summary=excluded.summary, search=excluded.search,
           range_start=excluded.range_start, range_end=excluded.range_end, done=excluded.done, parent_uid=excluded.parent_uid,
           dirty=excluded.dirty, deleted=excluded.deleted, updated=excluded.updated, rev=excluded.rev",
        params![
            it.id,
            it.calendar_id,
            it.uid,
            it.kind.as_str(),
            it.remote_id,
            it.etag,
            it.ics,
            it.extra.to_string(),
            summary,
            search.to_lowercase(),
            range_start,
            range_end,
            done,
            parent,
            it.dirty,
            it.deleted,
            now_ts(),
            it.rev
        ],
    )?;
    Ok(())
}

fn save_local_in(c: &Connection, calendar_id: &str, item_id: Option<&str>, cal: &Component, extra: Option<serde_json::Value>) -> Result<Item> {
    let (kind, uid) = model::detect(cal).ok_or_else(|| anyhow!(Tx::NeitherEventNorTask.s()))?;
    writable_in(c, calendar_id)?;
    let mut it = match item_id {
        Some(id) => item_in(c, id)?.ok_or_else(|| anyhow!(tf!(EntryMissing, id)))?,
        None => Item {
            id: uuid::Uuid::new_v4().to_string(),
            calendar_id: calendar_id.to_string(),
            uid: uid.clone(),
            kind,
            remote_id: None,
            etag: None,
            ics: String::new(),
            extra: serde_json::Value::Null,
            dirty: true,
            deleted: false,
            rev: 0,
        },
    };
    if it.calendar_id != calendar_id {
        bail!(Tx::UseMoveItem.s());
    }
    it.uid = uid;
    it.kind = kind;
    it.ics = cal.to_ics();
    if let Some(x) = extra {
        it.extra = x;
    }
    it.dirty = true;
    it.deleted = false;
    it.rev = next_rev(c)?;
    write_item_in(c, &it)?;
    Ok(it)
}

fn delete_local_in(c: &Connection, item_id: &str) -> Result<()> {
    let it = item_in(c, item_id)?.ok_or_else(|| anyhow!(tf!(EntryMissing, item_id)))?;
    writable_in(c, &it.calendar_id)?;
    if it.remote_id.is_none() {
        return purge_in(c, item_id);
    }
    let rev = next_rev(c)?;
    c.execute("UPDATE items SET deleted=1, dirty=1, updated=?2, rev=?3 WHERE id=?1", params![item_id, now_ts(), rev])?;
    c.execute("DELETE FROM alarm_state WHERE item_id=?1", [item_id])?;
    Ok(())
}

fn restore_in(c: &Connection, snapshot: &Item) -> Result<()> {
    writable_in(c, &snapshot.calendar_id)?;
    let current = item_in(c, &snapshot.id)?;
    let (remote_id, etag, extra) = match current {
        Some(cur) => (cur.remote_id, cur.etag, cur.extra),
        // Auf dem Server bereits gelöscht (oder nie dort gewesen) → als neuer Eintrag hochladen.
        None => (None, None, snapshot.extra.clone()),
    };
    // Gleicher Inhalt wie damals → gleiche Nummer.
    write_item_in(c, &Item { remote_id, etag, extra, dirty: true, deleted: false, ..snapshot.clone() })
}

/// Schreibt eine Serverfassung (neu oder über `existing`).
fn write_server_in(c: &Connection, existing: Option<&Item>, calendar_id: &str, remote_id: &str, etag: Option<&str>, ics: &str, extra: serde_json::Value) -> Result<()> {
    let cal = ical::parse_calendar(ics).map_err(|e| anyhow!(tf!(ServerDataInvalid, e)))?;
    let (kind, uid) = model::detect(&cal).ok_or_else(|| anyhow!(Tx::ServerDataEmpty.s()))?;
    let rev = match existing {
        Some(e) if e.ics == ics && !e.deleted => e.rev,
        _ => next_rev(c)?,
    };
    write_item_in(
        c,
        &Item {
            id: existing.map(|e| e.id.clone()).unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            calendar_id: calendar_id.to_string(),
            uid,
            kind,
            remote_id: Some(remote_id.to_string()),
            etag: etag.map(str::to_string),
            ics: ics.to_string(),
            extra,
            dirty: false,
            deleted: false,
            rev,
        },
    )
}

fn conflict_copy_in(c: &Connection, item: &Item) -> Result<Item> {
    let mut cal = item.calendar()?;
    let kind = item.kind;
    let new_uid = model::new_uid();
    for c in cal.children.iter_mut().filter(|c| c.name == kind.component_name()) {
        c.set_text("UID", &new_uid);
        let s = c.text("SUMMARY").unwrap_or_default();
        c.set_text("SUMMARY", &tf!(ConflictCopy, s));
    }
    let copy = Item {
        id: uuid::Uuid::new_v4().to_string(),
        calendar_id: item.calendar_id.clone(),
        uid: new_uid,
        kind,
        remote_id: None,
        etag: None,
        ics: cal.to_ics(),
        extra: serde_json::Value::Null,
        dirty: true,
        deleted: false,
        rev: next_rev(c)?,
    };
    write_item_in(c, &copy)?;
    Ok(copy)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlarmState {
    pub key: String,
    pub item_id: String,
    pub fired_at: Option<DateTime<Utc>>,
    pub snoozed_until: Option<DateTime<Utc>>,
    pub dismissed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn setup() -> (Store, Calendar) {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_account(AccountKind::Local, "Lokal", serde_json::json!({})).unwrap();
        let k = s.upsert_calendar(&Calendar::new(&a.id, "persoenlich", "Persönlich", "#7f77dd")).unwrap();
        (s, k)
    }

    #[test]
    fn local_crud_and_occurrences() {
        let (s, k) = setup();
        let start = IcalTime::Zoned(ical::parse_datetime("20261222T150000").unwrap(), "Europe/Berlin".into());
        let end = start.add(chrono::Duration::minutes(45));
        let mut ev = EventData::new("Zahnarzt", start, end);
        ev.rrule = Some("FREQ=WEEKLY;COUNT=3".into());
        let it = s.save_local(&k.id, None, &ev.to_new_calendar(), None).unwrap();
        assert!(it.dirty);
        let from = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
        let to = Utc.with_ymd_and_hms(2027, 2, 1, 0, 0, 0).unwrap();
        let occ = s.occurrences(from, to, true).unwrap();
        assert_eq!(occ.len(), 3);
        assert_eq!(occ[0].color, "#7f77dd");
        assert_eq!(s.search("zahn", 10).unwrap().len(), 1);
        assert_eq!(s.search("100%_", 10).unwrap().len(), 0);
        // Ausblenden
        let mut k2 = k.clone();
        k2.visible = false;
        s.update_calendar(&k2).unwrap();
        assert!(s.occurrences(from, to, true).unwrap().is_empty());
        k2.visible = true;
        s.update_calendar(&k2).unwrap();
        // Lokal gelöscht, nie hochgeladen → weg
        s.delete_local(&it.id).unwrap();
        assert!(s.item(&it.id).is_err());
    }

    #[test]
    fn remote_does_not_overwrite_dirty() {
        let (s, k) = setup();
        let mut t = TaskData::new("Steuer");
        t.due = Some(IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()));
        let ics = t.to_new_calendar().to_ics();
        assert!(s.upsert_remote(&k.id, "/a.ics", Some("\"1\""), &ics, serde_json::Value::Null).unwrap());
        let it = s.item_by_remote(&k.id, "/a.ics").unwrap().unwrap();
        assert!(!it.dirty);
        // lokale Änderung
        let mut cal = it.calendar().unwrap();
        let mut d = it.task().unwrap();
        d.set_done(true);
        d.apply_to(model::master_mut(&mut cal, ItemKind::Task).unwrap());
        s.save_local(&k.id, Some(&it.id), &cal, None).unwrap();
        assert_eq!(s.tasks(TaskFilter::Open).unwrap().len(), 0);
        assert_eq!(s.tasks(TaskFilter::Done).unwrap().len(), 1);
        // Server schickt alte Fassung → wird nicht übernommen
        assert!(!s.upsert_remote(&k.id, "/a.ics", Some("\"2\""), &ics, serde_json::Value::Null).unwrap());
        assert_eq!(s.dirty_items(&k.id).unwrap().len(), 1);
        s.mark_synced(&s.item(&it.id).unwrap(), "/a.ics", Some("\"3\""), None, None).unwrap();
        assert_eq!(s.dirty_count(), 0);
        // Löschen mit Grabstein
        s.delete_local(&it.id).unwrap();
        assert!(s.item(&it.id).unwrap().deleted);
        assert_eq!(s.tasks(TaskFilter::All).unwrap().len(), 0);
        s.mark_synced(&s.item(&it.id).unwrap(), "/a.ics", None, None, None).unwrap();
        assert!(s.item(&it.id).is_err());
    }

    #[test]
    fn readonly_and_conflict_copy() {
        let (s, k) = setup();
        let ev = EventData::new("A", IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()), IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()));
        let it = s.save_local(&k.id, None, &ev.to_new_calendar(), None).unwrap();
        let copy = s.save_conflict_copy(&it).unwrap();
        assert_ne!(copy.uid, it.uid);
        assert!(copy.event().unwrap().summary.ends_with("(Konfliktkopie)"));
        let mut ro = k.clone();
        ro.readonly = true;
        s.update_calendar(&ro).unwrap();
        assert!(s.save_local(&k.id, None, &ev.to_new_calendar(), None).is_err());
        assert!(s.delete_local(&it.id).is_err());
    }

    #[test]
    fn import_export() {
        let (s, k) = setup();
        let src = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:x1\r\nDTSTART:20261224T100000Z\r\nSUMMARY:Eins\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:x2\r\nSUMMARY:Zwei\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert_eq!(s.import_ics(&k.id, src).unwrap(), (2, 0, vec![]));
        assert_eq!(s.import_ics(&k.id, src).unwrap(), (0, 2, vec![]));
        let out = s.export_calendar(&k.id).unwrap();
        assert!(out.contains("SUMMARY:Eins") && out.contains("SUMMARY:Zwei"));
        assert!(s.import_ics(&k.id, "Unsinn").is_err());
    }

    #[test]
    fn data_version_changes_across_connections() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("k.db");
        let a = Store::open(&p).unwrap();
        let b = Store::open(&p).unwrap();
        let v = a.data_version();
        b.add_account(AccountKind::Local, "x", serde_json::Value::Null).unwrap();
        assert_ne!(a.data_version(), v);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    }

    fn termin(titel: &str) -> Component {
        let tag = |d| IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, d).unwrap());
        EventData::new(titel, tag(24), tag(25)).to_new_calendar()
    }

    #[test]
    fn move_item_speichert_zuerst() {
        let (s, k) = setup();
        let mut ziel = Calendar::new(&k.account_id, "ziel", "Ziel", "#000000");
        ziel.readonly = true;
        let ziel = s.upsert_calendar(&ziel).unwrap();
        let it = s.save_local(&k.id, None, &termin("Bleibt"), None).unwrap();
        assert!(s.move_item(&it.id, &ziel.id).is_err());
        assert_eq!(s.item(&it.id).unwrap(), it, "Quelle unverändert, wenn das Ziel ablehnt");
        assert!(s.move_item(&it.id, "gibt-es-nicht").is_err());
        assert_eq!(s.item(&it.id).unwrap(), it);
        // Quelle schreibgeschützt: keine Kopie im Ziel
        let frei = s.upsert_calendar(&Calendar::new(&k.account_id, "frei", "Frei", "#000000")).unwrap();
        let mut ro = k.clone();
        ro.readonly = true;
        s.update_calendar(&ro).unwrap();
        assert!(s.move_item(&it.id, &frei.id).is_err());
        assert!(s.items_of(&frei.id).unwrap().is_empty(), "keine halbe Verschiebung");
        s.update_calendar(&k).unwrap();
        let neu = s.move_item(&it.id, &frei.id).unwrap();
        assert_eq!(neu.event().unwrap().summary, "Bleibt");
        assert!(s.item(&it.id).is_err());
    }

    #[test]
    fn mark_synced_behaelt_spaetere_aenderung() {
        let (s, k) = setup();
        let v1 = s.save_local(&k.id, None, &termin("Eins"), None).unwrap();
        let v2 = s.save_local(&k.id, Some(&v1.id), &termin("Zwei"), None).unwrap();
        s.mark_synced(&v1, "/a", Some("e1"), Some(&termin("Vom Server").to_ics()), Some(serde_json::json!({"x": 1}))).unwrap();
        let it = s.item(&v1.id).unwrap();
        assert_eq!((it.remote_id.as_deref(), it.etag.as_deref(), it.extra["x"].as_i64()), (Some("/a"), Some("e1"), Some(1)));
        assert_eq!((it.ics.as_str(), it.dirty, it.rev), (v2.ics.as_str(), true, v2.rev));
        s.mark_synced(&it, "/a", Some("e2"), None, None).unwrap();
        assert!(!s.item(&v1.id).unwrap().dirty);
        // Gelöscht, aber vor der Antwort des Servers wiederhergestellt
        s.delete_local(&it.id).unwrap();
        s.restore(&it).unwrap();
        s.mark_deleted_remote(&it.id).unwrap();
        let it = s.item(&it.id).unwrap();
        assert_eq!((it.remote_id, it.etag, it.dirty, it.deleted), (None, None, true, false));
        // Kalender inzwischen entfernt: kein Fehler, kein Geistereintrag
        let v = s.save_local(&k.id, None, &termin("Neu"), None).unwrap();
        s.delete_calendar(&k.id).unwrap();
        s.mark_synced(&v, "/b", None, None, None).unwrap();
        assert!(s.item(&v.id).is_err());
    }

    #[test]
    fn aeltere_datenbank_wird_uebernommen() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("alt.db");
        {
            // Stand der Version vor der Inhaltsnummer
            let c = Connection::open(&p).unwrap();
            c.execute_batch(&SCHEMA.replace(", rev INTEGER NOT NULL DEFAULT 0", "")).unwrap();
            let spalten: i64 = c.query_row("SELECT COUNT(*) FROM pragma_table_info('items') WHERE name='rev'", [], |r| r.get(0)).unwrap();
            assert_eq!(spalten, 0);
            c.execute_batch(
                "INSERT INTO meta VALUES('schema','1');
                 INSERT INTO accounts(id,kind,name,created) VALUES('a','caldav','A',1);
                 INSERT INTO calendars(id,account_id,remote_id,name,color,supports_events,supports_tasks,readonly,visible) VALUES('k','a','/k/','K','#000000',1,1,0,1);",
            )
            .unwrap();
            c.execute("INSERT INTO items(id,calendar_id,uid,kind,remote_id,etag,ics,dirty,updated) VALUES('i','k','u','event','/k/u.ics','e',?1,1,1)", [termin("Alt").to_ics()]).unwrap();
        }
        // Dienst und Oberfläche starten gleichzeitig
        let offen: Vec<Store> = std::thread::scope(|sc| {
            let h: Vec<_> = (0..4).map(|_| sc.spawn(|| Store::open(&p).unwrap())).collect();
            h.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let s = &offen[0];
        assert_eq!(s.meta_get("schema").as_deref(), Some("2"));
        let alt = s.item("i").unwrap();
        assert_eq!((alt.event().unwrap().summary.as_str(), alt.dirty, alt.rev), ("Alt", true, 0));
        let neu = offen[1].save_local("k", Some("i"), &termin("Neu"), None).unwrap();
        assert!(neu.rev > 0);
        s.mark_synced(&alt, "/k/u.ics", Some("e2"), None, None).unwrap();
        assert!(s.item("i").unwrap().dirty);
    }

    #[test]
    fn rueckgaengig_nur_auf_dem_erwarteten_stand() {
        let (s, k) = setup();
        let a = s.save_local(&k.id, None, &termin("A"), None).unwrap();
        let b = s.save_local(&k.id, Some(&a.id), &termin("B"), None).unwrap();
        let c = s.save_local(&k.id, None, &termin("C"), None).unwrap();
        let schritt = |i: &Item, e: Option<&Item>, t: Option<&Item>| Revert { item_id: i.id.clone(), expected: e.cloned(), target: t.cloned() };
        let undo = [schritt(&a, Some(&b), Some(&a)), schritt(&c, Some(&c), None)];
        let redo = [schritt(&a, Some(&a), Some(&b)), schritt(&c, None, Some(&c))];
        s.mark_synced(&b, "/b", Some("neu"), None, None).unwrap();
        s.revert_all(&undo).unwrap();
        assert_eq!(s.item(&a.id).unwrap().event().unwrap().summary, "A");
        assert_eq!(s.item(&a.id).unwrap().etag.as_deref(), Some("neu"));
        assert!(s.item(&c.id).is_err());
        s.revert_all(&redo).unwrap();
        assert_eq!(s.item(&a.id).unwrap().event().unwrap().summary, "B");
        assert!(s.item(&c.id).is_ok());
        // Inzwischen kam eine neue Fassung vom Server → nichts anfassen, auch C nicht
        s.mark_synced(&s.item(&a.id).unwrap(), "/b", Some("neu"), None, None).unwrap();
        s.upsert_remote(&k.id, "/b", Some("x"), &termin("Vom Handy").to_ics(), serde_json::Value::Null).unwrap();
        assert!(s.revert_all(&undo).is_err());
        assert_eq!(s.item(&a.id).unwrap().event().unwrap().summary, "Vom Handy");
        assert!(s.item(&c.id).is_ok());
    }

    #[test]
    fn kalender_nur_ohne_ungesendetes_entfernen() {
        let (s, k) = setup();
        s.upsert_remote(&k.id, "/a", Some("1"), &termin("A").to_ics(), serde_json::Value::Null).unwrap();
        s.delete_local(&s.item_by_remote(&k.id, "/a").unwrap().unwrap().id).unwrap();
        assert_eq!(s.delete_calendar_if_clean(&k.id).unwrap(), 1, "auch ein Löschauftrag ist eine Änderung");
        let g = s.dirty_items(&k.id).unwrap().remove(0);
        s.mark_deleted_remote(&g.id).unwrap();
        assert_eq!(s.delete_calendar_if_clean(&k.id).unwrap(), 0);
        assert!(s.calendar(&k.id).is_err());
    }
}
