// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! SuiCalendar-Dienst: gleicht Konten ab und zeigt Erinnerungen als Desktop-Benachrichtigung –
//! auch wenn die Oberfläche geschlossen ist.

mod accounts;
mod backends;
mod clockenstein;
mod google;
mod notify;
mod scheduler;
mod service;
mod shared;
mod supervisor;
mod syncer;

use mk_core::i18n::{Tx, tf};
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use mk_core::alarms::PendingAlarm;
use mk_core::model::ItemKind;
use mk_core::store::Store;

use crate::shared::{BUS_NAME, OBJECT_PATH, Shared};

#[tokio::main]
async fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("MK_LOG").unwrap_or_else(|_| "info,zbus=warn,oo7=warn".into());
    use std::io::IsTerminal;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .without_time()
        .with_ansi(std::io::stderr().is_terminal())
        .init();
    let arg = std::env::args().nth(1).unwrap_or_default();
    let res = match arg.as_str() {
        "--help" | "-h" => {
            println!("{}", Tx::DaemonHelp.s());
            Ok(())
        }
        "--version" | "-V" => {
            println!("suicalendar-dienst {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--import-clockenstein" => cli_import().await,
        "--test-benachrichtigung" => cli_test().await,
        "" => run().await,
        other => {
            eprintln!("{}\n\n{}", tf!(UnknownOption, other), Tx::DaemonHelp.s());
            std::process::exit(2);
        }
    };
    if let Err(e) = res {
        eprintln!("{}", tf!(ErrorE, format!("{:#}", e)));
        std::process::exit(1);
    }
}

fn open_store() -> Result<Store> {
    if let Err(e) = mk_core::uebernahme::beim_start() {
        tracing::warn!("{}", tf!(TakeOverFail, format!("{e:#}")));
    }
    mk_core::refresh_local_tz();
    mk_core::settings::Settings::load().apply_timezone();
    mk_core::paths::ensure_private_dir(&mk_core::paths::data_dir())?;
    mk_core::paths::ensure_private_dir(&mk_core::paths::config_dir())?;
    Store::open(&mk_core::paths::database()).context(Tx::DbNoOpen.s())
}

async fn cli_import() -> Result<()> {
    let store = open_store()?;
    let rep = clockenstein::import(&store, &clockenstein::data_dir(), true).await?;
    println!("{}", rep.text());
    Ok(())
}

async fn cli_test() -> Result<()> {
    let shared = Shared::new(Store::open_in_memory()?);
    test_notification(&shared).await
}

/// Kurzübersicht für Leiste und andere Programme: nächste Termine (laufende inklusive) und überfällige Aufgaben.
pub fn upcoming_json(store: &Store, count: usize) -> String {
    let now = Utc::now();
    let tz = mk_core::local_tz();
    let today = now.with_timezone(&tz).date_naive();
    let mut items = Vec::new();
    if let Ok(occ) = store.occurrences(now, now + Duration::days(14), false) {
        for o in occ.into_iter().filter(|o| o.end_utc > now && o.status != "CANCELLED").take(count) {
            let day = o.start_utc.with_timezone(&tz).date_naive();
            let d = match (day - today).num_days() {
                i64::MIN..=0 => Tx::Today.s().to_string(),
                1 => Tx::Tomorrow.s().to_string(),
                _ => mk_core::i18n::datum_ohne_jahr(day),
            };
            let when = if o.all_day { d } else { format!("{d} {}", mk_core::i18n::zeit(o.start_utc.with_timezone(&tz).time())) };
            items.push(serde_json::json!({ "when": when, "title": o.summary, "color": o.color, "item": o.item_id }));
        }
    }
    let overdue = store
        .tasks(mk_core::store::TaskFilter::Open)
        .map(|v| {
            v.iter()
                .filter(|t| t.data.due.as_ref().is_some_and(|d| if d.is_date() { d.date(&tz) < today } else { d.to_utc(&tz) < now }))
                .count()
        })
        .unwrap_or(0);
    serde_json::json!({ "items": items, "overdue": overdue }).to_string()
}

pub async fn test_notification(shared: &Shared) -> Result<()> {
    let conn = match shared.conn.get() {
        Some(c) => c.clone(),
        None => zbus::Connection::session().await?,
    };
    let proxy = notify::NotificationsProxy::new(&conn).await?;
    let now = Utc::now();
    let a = PendingAlarm {
        key: "test".into(),
        item_id: "test".into(),
        kind: ItemKind::Event,
        title: Tx::TestReminder.s().into(),
        location: "SuiCalendar".into(),
        url: String::new(),
        start: Some(now + Duration::minutes(15)),
        end: Some(now + Duration::minutes(45)),
        all_day: false,
        at: now,
        color: mk_core::colors::AKZENT.into(),
        snoozed: false,
    };
    let s = mk_core::settings::Settings::load();
    let opts = notify::Options { persistent: false, sound: s.erinnerungen.ton, snooze_min: 5, markup: true, actions: false };
    let id = notify::show(&proxy, &a, now, &s.timezone(), &opts).await?;
    println!("{}", tf!(NotificationShown, id));
    Ok(())
}

async fn run() -> Result<()> {
    let store = open_store()?;
    accounts::first_run(&store).await?;
    let shared = Arc::new(Shared::new(store));
    let conn = match zbus::connection::Builder::session()
        .name(BUS_NAME)
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .serve_at(OBJECT_PATH, service::Dienst { shared: shared.clone() })
        .build()
        .await
    {
        Ok(c) => c,
        Err(zbus::Error::NameTaken) => {
            eprintln!("{}", Tx::DaemonRunning.s());
            return Ok(());
        }
        Err(e) => return Err(e).context(Tx::BusNoRegister.s()),
    };
    let _ = shared.conn.set(conn.clone());
    tracing::info!("SuiCalendar-Dienst {} gestartet", env!("CARGO_PKG_VERSION"));

    // Alle drei laufen dauerhaft; kehrt eine Überwachung zurück, endet der Dienst mit Fehler.
    let policy = supervisor::Policy::default;
    let alarms = supervisor::supervise(Tx::Reminders.s(), policy(), || scheduler::run(shared.clone(), conn.clone()));
    let actions = supervisor::supervise(Tx::NotificationActions.s(), policy(), || scheduler::listen(shared.clone(), conn.clone()));
    let sync = supervisor::supervise(Tx::Sync.s(), policy(), || syncer::run_in_thread(shared.clone()));

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
        e = alarms => return Err(e),
        e = actions => return Err(e),
        e = sync => return Err(e),
    }
    tracing::info!("Dienst wird beendet");
    Ok(())
}
