// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Google Kalender (Calendar API v3) und Google Aufgaben (Tasks API v1).
//!
//! - [`oauth`] – Anmeldung (RFC 8252, PKCE S256, Loopback nur 127.0.0.1)
//! - [`sync_account`] – Kalenderliste, Termine (inkrementell) und Aufgaben abgleichen
//! - [`create_calendar`], [`update_calendar`], [`delete_calendar`] – Kalender/Listen verwalten
//! - [`revoke_account`] – Zugang widerrufen und Schlüsselbund-Einträge löschen
//!
//! Geheimnisse: Refresh-Token (`refresh_token`) und Client-Secret (`client_secret`) liegen nur
//! im Schlüsselbund; das Access-Token nur im Arbeitsspeicher.

pub mod calendar;
pub mod client;
pub mod event_map;
pub mod oauth;
pub mod tasks;

use mk_core::i18n::{Tx, tf};
use anyhow::{Result, anyhow, bail};
use mk_core::settings::Settings;
use mk_core::store::{Account, AccountKind, Calendar, Store};
use mk_sync::SyncReport;
use mk_sync::secrets::SecretStore;
use reqwest::Method;
use serde_json::{Value, json};

use crate::client::{GoogleClient, api_url, is_unauthorized};

/// Adressen der Google-Dienste (für Tests auf einen lokalen Server umstellbar).
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoints {
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
    pub calendar_base: String,
    pub tasks_base: String,
    /// Erwarteter Wert des `iss`-Parameters der Weiterleitung
    pub issuer: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
            calendar_base: "https://www.googleapis.com/calendar/v3".into(),
            tasks_base: "https://tasks.googleapis.com/tasks/v1".into(),
            issuer: "https://accounts.google.com".into(),
        }
    }
}

impl Endpoints {
    /// Alle Adressen auf einen (Test-)Server umstellen.
    pub fn with_base(base: &str) -> Self {
        let b = base.trim_end_matches('/');
        Endpoints {
            auth_url: format!("{b}/o/oauth2/v2/auth"),
            token_url: format!("{b}/token"),
            revoke_url: format!("{b}/revoke"),
            calendar_base: format!("{b}/calendar/v3"),
            tasks_base: format!("{b}/tasks/v1"),
            issuer: "https://accounts.google.com".into(),
        }
    }

    /// Prüft die Adressen: nur https; http ausschließlich für Loopback (Tests).
    /// Rückgabe: ob der HTTP-Client unverschlüsselte Loopback-Verbindungen zulassen muss.
    pub fn allow_http(&self) -> Result<bool> {
        let mut need = false;
        for raw in [&self.auth_url, &self.token_url, &self.revoke_url, &self.calendar_base, &self.tasks_base] {
            let u = url::Url::parse(raw).map_err(|_| anyhow!(Tx::GUrlBad.s()))?;
            match u.scheme() {
                "https" => {}
                "http" => {
                    let loopback = match u.host() {
                        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                        Some(url::Host::Domain(d)) => d == "localhost",
                        None => false,
                    };
                    if !loopback {
                        bail!(Tx::GPlain.s());
                    }
                    need = true;
                }
                _ => bail!(Tx::GUrlBad.s()),
            }
        }
        Ok(need)
    }
}

fn client_id(account: &Account) -> Result<String> {
    if account.kind != AccountKind::Google {
        bail!(Tx::GNoAccount.s());
    }
    account
        .config
        .get("client_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| anyhow!(Tx::GNoClient.s()))
}

/// Kalender, Termine und Aufgaben eines Google-Kontos abgleichen.
pub async fn sync_account<S: SecretStore>(store: &Store, account: &Account, settings: &Settings, secrets: &S) -> Result<SyncReport> {
    sync_account_with(store, account, settings, secrets, &Endpoints::default()).await
}

/// Wie [`sync_account`], mit frei wählbaren Adressen (Tests).
pub async fn sync_account_with<S: SecretStore>(
    store: &Store,
    account: &Account,
    settings: &Settings,
    secrets: &S,
    ep: &Endpoints,
) -> Result<SyncReport> {
    let cid = client_id(account)?;
    let c = GoogleClient::new(ep, &account.id, &cid, secrets)?;
    let mut rep = SyncReport::default();

    let (primary, kept) = calendar::sync_calendar_list(&c, store, account, &mut rep).await?;
    if let Some(p) = primary
        && account.config.get("email").and_then(Value::as_str).unwrap_or("").is_empty()
    {
        let mut a = store.account(&account.id)?;
        a.config["email"] = json!(p);
        store.update_account(&a)?;
    }
    for k in store.calendars_of(&account.id)?.into_iter().filter(|k| !k.remote_id.starts_with(tasks::PREFIX) && !kept.contains(&k.id)) {
        match calendar::sync_events(&c, store, &k, settings).await {
            Ok(r) => rep.merge(r),
            Err(e) if is_unauthorized(&e) => return Err(e),
            Err(e) => rep.errors.push(format!("{}: {e:#}", k.name)),
        }
    }
    match tasks::sync_lists(&c, store, account, &mut rep).await {
        Ok(kept) => {
            for k in store.calendars_of(&account.id)?.into_iter().filter(|k| k.remote_id.starts_with(tasks::PREFIX) && !kept.contains(&k.id)) {
                match tasks::sync_tasks(&c, store, &k, settings).await {
                    Ok(r) => rep.merge(r),
                    Err(e) if is_unauthorized(&e) => return Err(e),
                    Err(e) => rep.errors.push(format!("{}: {e:#}", k.name)),
                }
            }
        }
        Err(e) if is_unauthorized(&e) => return Err(e),
        Err(e) => rep.errors.push(tf!(GTasksErr, format!("{:#}", e))),
    }
    Ok(rep)
}

/// Neuen Kalender (`events = true`) bzw. neue Aufgabenliste (`events = false, tasks = true`)
/// bei Google anlegen. Google-Kalender können keine Aufgaben enthalten; für beides bitte
/// zwei Aufrufe. Hinweis: Kalender anlegen braucht bei Google eine Berechtigung, die die App
/// bewusst nicht anfragt (`calendar.calendars`) – dann kommt eine verständliche Fehlermeldung.
pub async fn create_calendar<S: SecretStore>(
    store: &Store,
    account: &Account,
    secrets: &S,
    name: &str,
    color: &str,
    events: bool,
    tasks: bool,
) -> Result<Calendar> {
    create_calendar_with(store, account, secrets, name, color, events, tasks, &Endpoints::default()).await
}

#[allow(clippy::too_many_arguments)]
pub async fn create_calendar_with<S: SecretStore>(
    store: &Store,
    account: &Account,
    secrets: &S,
    name: &str,
    color: &str,
    events: bool,
    tasks: bool,
    ep: &Endpoints,
) -> Result<Calendar> {
    let c = GoogleClient::new(ep, &account.id, &client_id(account)?, secrets)?;
    let name = name.trim();
    if name.is_empty() {
        bail!(Tx::NameNeeded.s());
    }
    let color = mk_core::colors::normalize(color).unwrap_or_else(|| mk_core::colors::GOOGLE_CALENDAR_COLORS[15].to_string());
    if events {
        let url = api_url(&c.ep.calendar_base, &["calendars"])?;
        let body = json!({"summary": name, "timeZone": mk_core::local_tz().name()});
        let r = c.call(Method::POST, &url, &[], Some(&body), None).await?;
        if r.status.as_u16() == 403 {
            bail!(Tx::GNoCreate.s());
        }
        if !r.ok() {
            return Err(r.error());
        }
        let v = r.json()?;
        let id = v.get("id").and_then(Value::as_str).ok_or_else(|| anyhow!(Tx::GNoCalId.s()))?.to_string();
        let mut k = Calendar::new(&account.id, &id, name, &color);
        k.supports_tasks = false;
        k.extra = v;
        let k = store.upsert_calendar(&k)?;
        // Farbe ist bei Google eine Einstellung der Kalenderliste.
        let _ = update_calendar_with(store, account, secrets, &k.id, ep).await;
        return store.calendar(&k.id);
    }
    if !tasks {
        bail!(Tx::GChooseKind.s());
    }
    let url = api_url(&c.ep.tasks_base, &["users", "@me", "lists"])?;
    let r = c.call(Method::POST, &url, &[], Some(&json!({"title": name})), None).await?;
    if !r.ok() {
        return Err(r.error());
    }
    let v = r.json()?;
    let id = v.get("id").and_then(Value::as_str).ok_or_else(|| anyhow!(Tx::GNoListId.s()))?;
    let mut k = Calendar::new(&account.id, &format!("{}{id}", tasks::PREFIX), name, &color);
    k.supports_events = false;
    k.extra = v.clone();
    store.upsert_calendar(&k)
}

/// Name und Farbe aus der Datenbank zu Google übertragen. Bei Kalendern über die Kalenderliste
/// (`summaryOverride`, `backgroundColor` – gilt nur für dieses Google-Konto), bei
/// Aufgabenlisten nur der Titel (Google kennt keine Listenfarben; die Farbe bleibt lokal).
pub async fn update_calendar<S: SecretStore>(store: &Store, account: &Account, secrets: &S, calendar_id: &str) -> Result<()> {
    update_calendar_with(store, account, secrets, calendar_id, &Endpoints::default()).await
}

pub async fn update_calendar_with<S: SecretStore>(store: &Store, account: &Account, secrets: &S, calendar_id: &str, ep: &Endpoints) -> Result<()> {
    let c = GoogleClient::new(ep, &account.id, &client_id(account)?, secrets)?;
    let k = store.calendar(calendar_id)?;
    if let Some(lid) = k.remote_id.strip_prefix(tasks::PREFIX) {
        let url = api_url(&c.ep.tasks_base, &["users", "@me", "lists", lid])?;
        let r = c.call(Method::PATCH, &url, &[], Some(&json!({"title": k.name})), None).await?;
        return if r.ok() { Ok(()) } else { Err(r.error()) };
    }
    let color = mk_core::colors::normalize(&k.color).unwrap_or_else(|| k.color.clone());
    let body = json!({
        "summaryOverride": k.name,
        "backgroundColor": color,
        "foregroundColor": mk_core::colors::text_on(&color),
    });
    let url = api_url(&c.ep.calendar_base, &["users", "me", "calendarList", &k.remote_id])?;
    let r = c.call(Method::PATCH, &url, &[("colorRgbFormat", "true".into())], Some(&body), None).await?;
    if r.ok() { Ok(()) } else { Err(r.error()) }
}

/// Kalender bzw. Aufgabenliste bei Google löschen und lokal entfernen. Fremde (abonnierte)
/// Kalender werden nur aus der eigenen Liste entfernt. Der Hauptkalender kann nicht gelöscht werden.
pub async fn delete_calendar<S: SecretStore>(store: &Store, account: &Account, secrets: &S, calendar_id: &str) -> Result<()> {
    delete_calendar_with(store, account, secrets, calendar_id, &Endpoints::default()).await
}

pub async fn delete_calendar_with<S: SecretStore>(store: &Store, account: &Account, secrets: &S, calendar_id: &str, ep: &Endpoints) -> Result<()> {
    let c = GoogleClient::new(ep, &account.id, &client_id(account)?, secrets)?;
    let k = store.calendar(calendar_id)?;
    let r = if let Some(lid) = k.remote_id.strip_prefix(tasks::PREFIX) {
        c.call(Method::DELETE, &api_url(&c.ep.tasks_base, &["users", "@me", "lists", lid])?, &[], None, None).await?
    } else {
        if k.extra.get("primary").and_then(Value::as_bool) == Some(true) {
            bail!(Tx::GPrimary.s());
        }
        if k.extra.get("accessRole").and_then(Value::as_str) == Some("owner") {
            let r = c.call(Method::DELETE, &api_url(&c.ep.calendar_base, &["calendars", &k.remote_id])?, &[], None, None).await?;
            if r.status.as_u16() == 403 {
                bail!(Tx::GNoDelete.s());
            }
            r
        } else {
            c.call(Method::DELETE, &api_url(&c.ep.calendar_base, &["users", "me", "calendarList", &k.remote_id])?, &[], None, None).await?
        }
    };
    if !(r.ok() || matches!(r.status.as_u16(), 404 | 410)) {
        return Err(r.error());
    }
    store.delete_calendar(&k.id)
}

/// Zugang bei Google widerrufen und die Schlüsselbund-Einträge des Kontos löschen.
/// Die Schlüsselbund-Einträge werden auch gelöscht, wenn der Widerruf scheitert (z. B. offline);
/// der Fehler wird dann zurückgegeben. Das Konto in der Datenbank entfernt der Aufrufer.
pub async fn revoke_account<S: SecretStore>(account: &Account, secrets: &S) -> Result<()> {
    revoke_account_with(account, secrets, &Endpoints::default()).await
}

pub async fn revoke_account_with<S: SecretStore>(account: &Account, secrets: &S, ep: &Endpoints) -> Result<()> {
    let token = secrets.get(&account.id, "refresh_token").await?;
    let res = match token {
        Some(t) => oauth::revoke(ep, &t).await,
        None => Ok(()),
    };
    client::forget_access_token(&account.id);
    secrets.delete(&account.id).await?;
    res
}

/// Nach erfolgreicher Anmeldung: E-Mail-Adresse ermitteln, Konto anlegen (oder vorhandenes
/// Konto mit derselben Adresse aktualisieren) und Geheimnisse im Schlüsselbund ablegen.
pub async fn finish_login<S: SecretStore>(store: &Store, secrets: &S, client_id: &str, client_secret: &str, tokens: &oauth::Tokens) -> Result<Account> {
    finish_login_with(store, secrets, client_id, client_secret, tokens, &Endpoints::default()).await
}

pub async fn finish_login_with<S: SecretStore>(
    store: &Store,
    secrets: &S,
    client_id: &str,
    client_secret: &str,
    tokens: &oauth::Tokens,
    ep: &Endpoints,
) -> Result<Account> {
    let refresh = tokens
        .refresh_token
        .as_deref()
        .ok_or_else(|| anyhow!(Tx::GNoRefresh.s()))?;
    let http = mk_sync::http::client(ep.allow_http()?)?;
    let url = api_url(&ep.calendar_base, &["users", "me", "calendarList", "primary"])?;
    let resp = mk_sync::http::send(|| http.get(url.clone()).bearer_auth(&tokens.access_token)).await?;
    let status = resp.status();
    let body = mk_sync::http::body_limited(resp).await?;
    if !status.is_success() {
        return Err(anyhow::Error::new(mk_sync::http::classify(status, "")).context(Tx::GQueryFail.s()));
    }
    let v: Value = serde_json::from_str(&body).map_err(|_| anyhow!(Tx::GBadData.s()))?;
    let email = v.get("id").and_then(Value::as_str).filter(|s| s.contains('@')).ok_or_else(|| anyhow!(Tx::GNoMail.s()))?.to_string();
    let existing = store.accounts()?.into_iter().find(|a| {
        a.kind == AccountKind::Google && a.config.get("email").and_then(Value::as_str).is_some_and(|e| e.eq_ignore_ascii_case(&email))
    });
    let account = match existing {
        Some(mut a) => {
            a.config["client_id"] = json!(client_id);
            store.update_account(&a)?;
            a
        }
        None => store.add_account(AccountKind::Google, &email, json!({"client_id": client_id, "email": email}))?,
    };
    let label = format!("SuiCalendar: Google ({email})");
    secrets.set(&account.id, "refresh_token", &label, refresh).await?;
    if !client_secret.trim().is_empty() {
        secrets.set(&account.id, "client_secret", &label, client_secret.trim()).await?;
    }
    client::cache_access_token(&account.id, &tokens.access_token, tokens.expires_in);
    Ok(account)
}
