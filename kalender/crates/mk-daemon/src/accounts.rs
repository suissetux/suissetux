// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Konten und Kalender anlegen/entfernen.

use mk_core::i18n::Tx;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Result, anyhow};
use mk_core::store::{Account, AccountKind, Calendar, Store};
use std::sync::Arc;

use mk_core::settings::Settings;
use mk_sync::secrets::{Keyring, SecretStore};

use crate::shared::Shared;

static LOCAL_DIR_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

#[cfg(test)]
pub fn set_local_dir_for_tests(p: PathBuf) {
    *LOCAL_DIR_OVERRIDE.lock().unwrap() = Some(p);
}

fn local_dir() -> PathBuf {
    LOCAL_DIR_OVERRIDE.lock().unwrap().clone().unwrap_or_else(mk_core::paths::local_calendars_dir)
}

/// Name des lokalen Kontos; die Oberfläche zeigt ihn immer in der aktuellen Sprache.
pub fn local_account_name() -> &'static str {
    Tx::OnThisComputer.s()
}

/// Das lokale Konto (wird bei Bedarf angelegt).
pub fn ensure_local_account(store: &Store) -> Result<Account> {
    if let Some(a) = store.accounts()?.into_iter().find(|a| a.kind == AccountKind::Local) {
        return Ok(a);
    }
    let dir = local_dir();
    mk_core::paths::ensure_private_dir(&dir)?;
    store.add_account(AccountKind::Local, local_account_name(), serde_json::json!({ "path": dir.to_string_lossy() }))
}

pub fn local_calendar_by_name(store: &Store, name: &str) -> Result<Option<Calendar>> {
    let acc = ensure_local_account(store)?;
    Ok(store.calendars_of(&acc.id)?.into_iter().find(|c| c.name == name))
}

/// Neuer lokaler Kalender (Termine und Aufgaben) als Ordner im vdir-Format.
pub async fn create_local_calendar(store: &Store, name: &str, color: &str) -> Result<Calendar> {
    let acc = ensure_local_account(store)?;
    let color = mk_core::colors::normalize(color).unwrap_or_else(|| mk_core::colors::LOCAL_DEFAULT.to_string());
    let name = name.trim();
    if name.is_empty() {
        return Err(anyhow!(Tx::NameNeeded.s()));
    }
    mk_sync::vdir::create_calendar(store, &acc, name, &color)
}

/// Beim ersten Start: lokales Konto mit Kalender „Persönlich“, damit die App sofort nutzbar ist.
pub async fn first_run(store: &Store) -> Result<()> {
    if store.meta_get("first_run_done").is_some() {
        return follow_language(store);
    }
    let acc = ensure_local_account(store)?;
    if store.calendars_of(&acc.id)?.is_empty() {
        create_local_calendar(store, Tx::Personal.s(), mk_core::colors::AKZENT).await?;
    }
    store.meta_set("first_run_done", "1")?;
    Ok(())
}

/// Heisst der mitgelieferte Kalender noch „Persönlich“ in einer anderen Sprache, bekommt er den Namen in der heutigen.
fn follow_language(store: &Store) -> Result<()> {
    let now = Tx::Personal.s();
    for acc in store.accounts()?.into_iter().filter(|a| a.kind == AccountKind::Local) {
        let cals = store.calendars_of(&acc.id)?;
        if cals.iter().any(|c| c.name == now) {
            continue;
        }
        if let Some(mut c) = cals.into_iter().find(|c| Tx::Personal.alle().contains(&c.name.as_str())) {
            c.name = now.to_string();
            mk_sync::vdir::update_calendar(&acc, &c)?;
            store.update_calendar(&c)?;
        }
    }
    Ok(())
}

/// CalDAV-Konto aus Clockenstein übernehmen (Kalender werden beim nächsten Abgleich gesucht).
pub async fn add_caldav_imported(store: &Store, url: &str, user: &str, label: &str, password: Option<&str>) -> Result<Account> {
    let server = if url.contains("/remote.php/") { "nextcloud" } else { "caldav" };
    let acc = store.add_account(AccountKind::CalDav, label, serde_json::json!({ "url": url, "username": user, "server": server }))?;
    if let Some(pw) = password {
        let kr = Keyring::open().await?;
        kr.set(&acc.id, "password", &format!("SuiCalendar: {label}"), pw).await?;
    }
    Ok(acc)
}

// ------------------------------------------------------------------ Anbieter

fn host_of(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
}

/// CalDAV-Konto anlegen: Zugang wird vorher geprüft (Kalendersuche), Passwort in den Schlüsselbund.
pub async fn add_caldav(store: &Store, url: &str, user: &str, password: &str) -> Result<String> {
    add_caldav_kind(store, url, user, password, None).await
}

async fn add_caldav_kind(store: &Store, url: &str, user: &str, password: &str, server: Option<&str>) -> Result<String> {
    let settings = Settings::load();
    if user.is_empty() || password.is_empty() {
        return Err(anyhow!(Tx::UserPwNeeded.s()));
    }
    let u = mk_sync::http::check_url(url, mk_sync::http::http_allowed(&settings, url))?;
    let disc = mk_sync::caldav::discover(u.as_str(), user, password, &settings).await?;
    if disc.calendars.is_empty() {
        tracing::info!("Konto ohne Kalender angelegt");
    }
    let server = server.unwrap_or(if u.path().contains("/remote.php/") { "nextcloud" } else { "caldav" });
    let name = format!("{user}@{}", host_of(u.as_str()));
    if let Some(a) = store.accounts()?.into_iter().find(|a| {
        a.kind == AccountKind::CalDav
            && a.config.get("username").and_then(|v| v.as_str()) == Some(user)
            && a.config.get("url").and_then(|v| v.as_str()).map(host_of) == Some(host_of(u.as_str()))
    }) {
        // Bestehendes Konto: nur Zugang erneuern.
        let kr = Keyring::open().await?;
        kr.set(&a.id, "password", &format!("SuiCalendar: {name}"), password).await?;
        let _ = store.set_account_sync_result(&a.id, None);
        return Ok(a.id);
    }
    let acc = store.add_account(AccountKind::CalDav, &name, serde_json::json!({ "url": u.as_str(), "username": user, "server": server }))?;
    let kr = Keyring::open().await?;
    if let Err(e) = kr.set(&acc.id, "password", &format!("SuiCalendar: {name}"), password).await {
        let _ = store.delete_account(&acc.id);
        return Err(e);
    }
    Ok(acc.id)
}

/// Nextcloud-Anmeldung im Browser (Login Flow v2). Gibt die Anmelde-Adresse zurück;
/// das Ergebnis kommt als Signal `LoginFinished`.
pub async fn start_nextcloud_login(shared: Arc<Shared>, server: &str) -> Result<String> {
    let settings = Settings::load();
    let server = if server.contains("://") { server.to_string() } else { format!("https://{server}") };
    let flow = mk_sync::nextcloud::start_login(&server, &settings).await?;
    let url = flow.login_url.clone();
    open_browser(&url);
    shared.status().login = Some("nextcloud".into());
    tokio::spawn(async move {
        let res = async {
            let (srv, login, pw) = flow.wait(std::time::Duration::from_secs(3)).await?;
            add_caldav_kind(&shared.store, &mk_sync::nextcloud::caldav_url(&srv), &login, &pw, Some("nextcloud")).await
        }
        .await;
        shared.status().login = None;
        let (ok, msg) = match res {
            Ok(_) => (true, Tx::NcConnected.s().to_string()),
            Err(e) => (false, format!("{e:#}")),
        };
        if let Some(c) = shared.conn.get() {
            let _ = c.emit_signal(None::<&str>, crate::shared::OBJECT_PATH, crate::shared::INTERFACE, "LoginFinished", &(ok, msg.as_str())).await;
        }
        shared.sync_kick.notify_one();
    });
    Ok(url)
}

pub async fn start_google_login(shared: Arc<Shared>, client_id: &str, secret: &str) -> Result<String> {
    crate::google::start_login(shared, client_id, secret).await
}

/// Öffnet eine https-Adresse im Standardbrowser.
pub fn open_browser(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    mk_core::oeffnen::link(url);
}

pub async fn add_webcal(store: &Store, url: &str, name: &str) -> Result<String> {
    let u = mk_sync::http::check_url(url, mk_sync::http::http_allowed(&Settings::load(), url))?;
    let name = if name.is_empty() { u.host_str().unwrap_or(Tx::KindSubscription.s()).to_string() } else { name.to_string() };
    let a = store.add_account(AccountKind::Webcal, &name, serde_json::json!({ "url": u.as_str(), "refresh_min": 360 }))?;
    Ok(a.id)
}

/// Konto entfernen: Zugang beim Anbieter widerrufen (wenn möglich), Schlüsselbund und Daten löschen.
pub async fn remove_account(store: &Store, account_id: &str) -> Result<()> {
    let acc = store.account(account_id)?;
    // Zugänge aus Mint-Kalender gehören auch jener App: nur hier vergessen, nicht widerrufen.
    let uebernommen = acc.config.get("uebernommen").and_then(|v| v.as_bool()) == Some(true);
    match acc.kind {
        _ if uebernommen => {}
        AccountKind::CalDav if acc.config.get("server").and_then(|v| v.as_str()) == Some("nextcloud") => {
            if let Ok(kr) = Keyring::open().await {
                if let Ok(Some(pw)) = kr.get(&acc.id, "password").await {
                    let url = acc.config.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                    let user = acc.config.get("username").and_then(|v| v.as_str()).unwrap_or_default();
                    let server = url.split("/remote.php/").next().unwrap_or(url);
                    if let Err(e) = mk_sync::nextcloud::revoke_app_password(server, user, &pw, &Settings::load()).await {
                        tracing::info!("App-Passwort nicht widerrufen: {e}");
                    }
                }
            }
        }
        AccountKind::Google => crate::google::revoke(&acc).await,
        _ => {}
    }
    if crate::syncer::braucht_schluesselbund(acc.kind) {
        crate::service::forget_secrets(account_id).await;
    }
    store.delete_account(account_id)
}

pub async fn create_calendar(store: &Store, account_id: &str, name: &str, color: &str, events: bool, tasks: bool) -> Result<String> {
    let acc = store.account(account_id)?;
    let s = Settings::load();
    Ok(match acc.kind {
        AccountKind::Local => mk_sync::vdir::create_calendar(store, &acc, name, color)?.id,
        AccountKind::CalDav => mk_sync::caldav::create_calendar(store, &acc, &s, &Keyring::open().await?, name, color, events, tasks).await?.id,
        AccountKind::Google => crate::google::create_calendar(store, &acc, name, color, events, tasks).await?.id,
        AccountKind::Webcal => return Err(anyhow!(Tx::SubsReadonly.s())),
    })
}

/// Name/Farbe aus der Datenbank zum Anbieter übertragen.
pub async fn update_calendar(store: &Store, calendar_id: &str) -> Result<()> {
    let cal = store.calendar(calendar_id)?;
    let acc = store.account(&cal.account_id)?;
    match acc.kind {
        AccountKind::Local => mk_sync::vdir::update_calendar(&acc, &cal),
        AccountKind::CalDav => mk_sync::caldav::update_calendar(store, &acc, &Settings::load(), &Keyring::open().await?, &cal).await,
        AccountKind::Google => crate::google::update_calendar(store, &acc, &cal).await,
        AccountKind::Webcal => Ok(()),
    }
}

pub async fn delete_calendar(store: &Store, calendar_id: &str) -> Result<()> {
    let cal = store.calendar(calendar_id)?;
    let acc = store.account(&cal.account_id)?;
    match acc.kind {
        AccountKind::Local => mk_sync::vdir::delete_calendar(store, &acc, &cal),
        AccountKind::CalDav => mk_sync::caldav::delete_calendar(store, &acc, &Settings::load(), &Keyring::open().await?, &cal).await,
        AccountKind::Google => crate::google::delete_calendar(store, &acc, &cal).await,
        AccountKind::Webcal => store.delete_calendar(calendar_id),
    }
}

#[cfg(test)]
mod sprachwechsel {
    use super::*;
    use mk_core::i18n::{Format, Sprache, mit_sprache};
    #[test]
    fn mitgelieferter_kalender_folgt_der_sprache() {
        let d = std::env::temp_dir().join(format!("suicalendar-sprache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let store = Store::open_in_memory().unwrap();
        let acc = store.add_account(AccountKind::Local, "x", serde_json::json!({ "path": d.to_string_lossy() })).unwrap();
        mk_sync::vdir::create_calendar(&store, &acc, "Persönlich", "#1b72e0").unwrap();
        mk_sync::vdir::create_calendar(&store, &acc, "Verein", "#1b72e0").unwrap();
        let namen = || { let mut v: Vec<String> = store.calendars().unwrap().into_iter().map(|c| c.name).collect(); v.sort(); v };
        for (s, n) in [(Sprache::Fr, "Personnel"), (Sprache::It, "Personale"), (Sprache::En, "Personal"), (Sprache::De, "Persönlich")] {
            mit_sprache(s, Format::Punkt, || follow_language(&store)).unwrap();
            assert_eq!(namen(), [n, "Verein"]);
        }
        assert!(std::fs::read_dir(&d).unwrap().flatten().any(|e| std::fs::read_to_string(e.path().join("displayname")).is_ok_and(|t| t.trim() == "Persönlich")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
