// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! CalDAV (RFC 4791) mit inkrementellem Abgleich (RFC 6578), getestet gegen das Verhalten
//! von Nextcloud (sabre/dav); robust gegen Radicale/Baïkal-Varianten.
//!
//! Ablauf je Konto (siehe `docs/ARCHITEKTUR.md`):
//! 1. Kalender suchen (`calendar-home-set`, PROPFIND Depth 1), verschwundene lokal entfernen,
//!    neue anlegen.
//! 2. Je Kalender den Ausgangskorb hochladen (`If-None-Match: *` / `If-Match`), bei 412 die
//!    Serverfassung übernehmen und die lokale Fassung als Konfliktkopie behalten.
//! 3. Änderungen holen: `sync-collection` mit sync-token, bei Fehler Vollabgleich per
//!    PROPFIND `getetag` + `calendar-multiget` in Blöcken.
//!
//! Sicherheit: nur geprüfte URLs (`http::check_url`), Antworten mit Größenlimit, keine
//! Weiterleitung oder href zu einem anderen Server (SSRF-Schutz), bei 401 sofortiger Abbruch
//! ohne Wiederholung (Brute-Force-Schutz von Nextcloud). Passwörter erscheinen nie in Logs
//! oder Fehlermeldungen.

use mk_core::i18n::{Tx, tf};
use std::collections::{HashMap, HashSet};
use std::fmt;

use anyhow::{Result, anyhow, bail};
use mk_core::colors;
use mk_core::settings::Settings;
use mk_core::store::{Account, Calendar, Item, Store};
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use url::Url;

use crate::SyncReport;
use crate::davxml::{self, DavResponse, Element, NS_APPLE, NS_CALDAV, NS_CS, NS_DAV, NS_NC};
use crate::http::{self, HttpError};
use crate::secrets::SecretStore;

/// Anzahl Einträge je `calendar-multiget`-Anfrage.
pub const MULTIGET_BLOCK: usize = 50;
/// Maximale Anzahl Folgeanfragen bei abgeschnittenen sync-collection-Antworten (507).
const MAX_SYNC_ROUNDS: usize = 100;
const MAX_REDIRECTS: usize = 5;

const XML_CT: &str = "application/xml; charset=utf-8";
const ICS_CT: &str = "text/calendar; charset=utf-8";

// ------------------------------------------------------------------ Client

/// Authentifizierter WebDAV-Client für genau einen Server (Ursprung = Schema, Host, Port).
pub struct DavClient {
    http: Client,
    base: Url,
    user: String,
    password: String,
}

impl fmt::Debug for DavClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DavClient").field("base", &self.base.as_str()).field("user", &self.user).field("password", &"***").finish()
    }
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// Ist der Fehler (oder eine seiner Ursachen) eine abgelehnte Anmeldung (401)?
pub fn is_unauthorized(e: &anyhow::Error) -> bool {
    e.chain().any(|c| matches!(c.downcast_ref::<HttpError>(), Some(HttpError::Unauthorized)))
}

/// ETag für If-Match in Anführungszeichen setzen (manche Server liefern getetag ohne).
fn quote_etag(e: &str) -> String {
    let e = e.trim();
    if e.starts_with('"') || e.starts_with("W/") { e.to_string() } else { format!("\"{e}\"") }
}

impl DavClient {
    /// `url`: Server- oder DAV-Adresse; sie legt fest, mit welchem Server gesprochen werden darf.
    pub fn new(url: &str, user: &str, password: &str, allow_http: bool) -> Result<Self> {
        let base = http::check_url(url, allow_http)?;
        Ok(DavClient { http: http::client(allow_http)?, base, user: user.to_string(), password: password.to_string() })
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    /// Löst ein href relativ zur Server-URL auf. Verweise auf andere Server werden abgelehnt.
    pub fn resolve(&self, href: &str) -> Result<Url> {
        let u = self.base.join(href.trim()).map_err(|_| anyhow!(tf!(HrefBad, href)))?;
        if !same_origin(&u, &self.base) {
            bail!(tf!(HrefForeign, u.host_str().unwrap_or("?")));
        }
        Ok(u)
    }

    /// Normalisierter Pfad eines hrefs (so wird er als `remote_id` gespeichert).
    pub fn path_of(&self, href: &str) -> Result<String> {
        Ok(self.resolve(href)?.path().to_string())
    }

    /// Sendet eine Anfrage. 401 wird sofort als [`HttpError::Unauthorized`] gemeldet.
    async fn req(&self, method: &str, url: &Url, depth: Option<&str>, body: Option<(&str, String)>, headers: &[(&str, String)]) -> Result<Response> {
        tracing::debug!(method, path = url.path(), "WebDAV-Anfrage");
        let resp = http::send(|| {
            let mut b = self.http.request(http::method(method), url.clone()).basic_auth(&self.user, Some(&self.password));
            if let Some(d) = depth {
                b = b.header("Depth", d);
            }
            for (k, v) in headers {
                b = b.header(*k, v.as_str());
            }
            if let Some((ct, body)) = &body {
                b = b.header("Content-Type", *ct).body(body.clone());
            }
            b
        })
        .await?;
        if resp.status() == StatusCode::UNAUTHORIZED {
            return Err(HttpError::Unauthorized.into());
        }
        Ok(resp)
    }

    async fn fail(resp: Response) -> anyhow::Error {
        let status = resp.status();
        let body = http::body_limited(resp).await.unwrap_or_default();
        http::classify(status, &body).into()
    }

    /// PROPFIND; erwartet 207 und liefert die ausgewertete Antwort.
    pub async fn propfind(&self, url: &Url, depth: &str, body: &str) -> Result<davxml::Multistatus> {
        let resp = self.req("PROPFIND", url, Some(depth), Some((XML_CT, body.to_string())), &[]).await?;
        if resp.status().as_u16() != 207 {
            return Err(Self::fail(resp).await);
        }
        davxml::parse_multistatus(&http::body_limited(resp).await?)
    }

    /// REPORT; erwartet 207.
    pub async fn report(&self, url: &Url, depth: &str, body: &str) -> Result<davxml::Multistatus> {
        let resp = self.req("REPORT", url, Some(depth), Some((XML_CT, body.to_string())), &[]).await?;
        if resp.status().as_u16() != 207 {
            return Err(Self::fail(resp).await);
        }
        davxml::parse_multistatus(&http::body_limited(resp).await?)
    }

    /// Holt ein Kalenderobjekt. `None`, wenn es nicht (mehr) existiert.
    pub async fn get(&self, url: &Url) -> Result<Option<(String, Option<String>)>> {
        let resp = self.req("GET", url, None, None, &[("Accept", "text/calendar".into())]).await?;
        match resp.status().as_u16() {
            200 => {
                let etag = header_etag(&resp);
                Ok(Some((http::body_limited(resp).await?, etag)))
            }
            404 | 410 => Ok(None),
            _ => Err(Self::fail(resp).await),
        }
    }
}

fn header_etag(resp: &Response) -> Option<String> {
    resp.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string).filter(|s| !s.is_empty())
}

// ------------------------------------------------------------------ Discovery

/// Ein auf dem Server gefundener Kalender.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscoveredCalendar {
    /// Absoluter Pfad mit abschließendem `/` (wird `Calendar.remote_id`).
    pub href: String,
    pub name: String,
    /// Normalisiert `#rrggbb` (Fallback: Nextcloud-Standardfarbe).
    pub color: String,
    /// Farbe im Originalformat des Servers (z. B. `#FF2968FF` von Apple-Geräten).
    pub color_raw: Option<String>,
    pub order: Option<i64>,
    pub description: Option<String>,
    pub supports_events: bool,
    pub supports_tasks: bool,
    pub readonly: bool,
    pub ctag: Option<String>,
    pub sync_token: Option<String>,
    /// Quell-URL bei Nextcloud-Abonnements (`cs:source`).
    pub source: Option<String>,
}

/// Ergebnis der Suche nach Kalendern.
#[derive(Debug, Clone, PartialEq)]
pub struct Discovery {
    /// Absoluter Pfad des Principals.
    pub principal: String,
    /// Absoluter Pfad des calendar-home-set.
    pub home: String,
    /// Eigene Adressen (`mailto:…`) aus `calendar-user-address-set`.
    pub addresses: Vec<String>,
    pub calendars: Vec<DiscoveredCalendar>,
}

const PROPFIND_PRINCIPAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/></d:prop></d:propfind>"#;

const PROPFIND_HOME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/><c:calendar-user-address-set/><d:displayname/></d:prop></d:propfind>"#;

const PROPFIND_CALENDARS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:a="http://apple.com/ns/ical/" xmlns:nc="http://nextcloud.org/ns"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><a:calendar-order/><c:calendar-description/><c:supported-calendar-component-set/><cs:getctag/><d:sync-token/><d:current-user-privilege-set/><cs:source/><nc:deleted-at/></d:prop></d:propfind>"#;

const PROPFIND_ETAGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getetag/><d:getcontenttype/></d:prop></d:propfind>"#;

/// Weiterleitung zu einem anderen Server (wird aus Sicherheitsgründen nicht verfolgt).
#[derive(Debug, thiserror::Error)]
#[error("{}", tf!(RedirForeign, self.0))]
pub struct ForeignRedirect(pub String);

/// PROPFIND mit eigener Behandlung von Weiterleitungen (nur gleicher Server, max. 5).
async fn propfind_follow(dav: &DavClient, start: &Url, depth: &str, body: &str) -> Result<(Url, davxml::Multistatus)> {
    let mut url = start.clone();
    for _ in 0..=MAX_REDIRECTS {
        let resp = dav.req("PROPFIND", &url, Some(depth), Some((XML_CT, body.to_string())), &[]).await?;
        let st = resp.status().as_u16();
        if matches!(st, 301 | 302 | 303 | 307 | 308) {
            let loc = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| anyhow!(Tx::RedirNoLoc.s()))?;
            let next = url.join(loc).map_err(|_| anyhow!(Tx::RedirBad.s()))?;
            if !same_origin(&next, dav.base()) {
                return Err(ForeignRedirect(next.host_str().unwrap_or("?").to_string()).into());
            }
            url = next;
            continue;
        }
        if st != 207 {
            return Err(DavClient::fail(resp).await);
        }
        let ms = davxml::parse_multistatus(&http::body_limited(resp).await?)?;
        return Ok((url, ms));
    }
    bail!(Tx::RedirTooMany.s())
}

fn has_child(e: Option<&Element>, ns: &str, name: &str) -> bool {
    e.is_some_and(|e| e.child(ns, name).is_some())
}

fn calendar_from_response(dav: &DavClient, r: &DavResponse) -> Result<Option<DiscoveredCalendar>> {
    let rt = r.prop(NS_DAV, "resourcetype");
    if !has_child(rt, NS_CALDAV, "calendar") || r.prop(NS_NC, "deleted-at").is_some_and(|e| !e.text().is_empty()) {
        return Ok(None);
    }
    let mut href = dav.path_of(&r.href)?;
    if !href.ends_with('/') {
        href.push('/');
    }
    let last = href.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    if matches!(last, "inbox" | "outbox" | "trashbin") {
        return Ok(None);
    }
    let (supports_events, supports_tasks) = match r.prop(NS_CALDAV, "supported-calendar-component-set") {
        Some(set) => {
            let comps: Vec<String> = set
                .children_named(NS_CALDAV, "comp")
                .filter_map(|c| c.attr("name").map(str::to_string))
                .map(|s| s.to_ascii_uppercase())
                .collect();
            (comps.iter().any(|c| c == "VEVENT"), comps.iter().any(|c| c == "VTODO"))
        }
        None => (true, true),
    };
    if !supports_events && !supports_tasks {
        return Ok(None);
    }
    let source = r.prop(NS_CS, "source").and_then(|e| e.child_text(NS_DAV, "href").map(str::to_string).or_else(|| Some(e.text().to_string()))).filter(|s| !s.is_empty());
    let subscribed = has_child(rt, NS_CS, "subscribed") || source.is_some();
    let writable = match r.prop(NS_DAV, "current-user-privilege-set") {
        Some(set) => set
            .children_named(NS_DAV, "privilege")
            .any(|p| p.child(NS_DAV, "write").is_some() || p.child(NS_DAV, "write-content").is_some() || p.child(NS_DAV, "all").is_some()),
        None => true,
    };
    let color_raw = r.prop_text(NS_APPLE, "calendar-color");
    let color = color_raw.as_deref().and_then(colors::normalize).unwrap_or_else(|| colors::NEXTCLOUD_DEFAULT.to_string());
    let name = r.prop_text(NS_DAV, "displayname").unwrap_or_else(|| percent_decode(last));
    Ok(Some(DiscoveredCalendar {
        href,
        name,
        color,
        color_raw,
        order: r.prop_text(NS_APPLE, "calendar-order").and_then(|s| s.parse().ok()),
        description: r.prop_text(NS_CALDAV, "calendar-description"),
        supports_events,
        supports_tasks,
        readonly: subscribed || !writable,
        ctag: r.prop_text(NS_CS, "getctag"),
        sync_token: r.prop_text(NS_DAV, "sync-token"),
        source,
    }))
}

fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={}", s.replace('+', "%2B")).as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_else(|| s.to_string())
}

/// Kalenderliste samt Aussage, ob man sich auf Fehlendes verlassen kann.
#[derive(Debug, Clone, PartialEq)]
struct Listing {
    calendars: Vec<DiscoveredCalendar>,
    /// Alle Einträge kamen vollständig und ohne Fehler an.
    complete: bool,
}

/// Listet die Kalender eines calendar-home-set.
pub async fn list_calendars(dav: &DavClient, home: &str) -> Result<Vec<DiscoveredCalendar>> {
    Ok(list_home(dav, home).await?.calendars)
}

async fn list_home(dav: &DavClient, home: &str) -> Result<Listing> {
    let url = dav.resolve(home)?;
    let ms = dav.propfind(&url, "1", PROPFIND_CALENDARS).await?;
    let mut calendars: Vec<DiscoveredCalendar> = Vec::new();
    let mut home_seen = false;
    let mut all_ok = true;
    for r in &ms.responses {
        home_seen |= dav.path_of(&r.href)?.trim_end_matches('/') == url.path().trim_end_matches('/');
        all_ok &= r.status.is_none_or(|s| (200..300).contains(&s)) && r.prop(NS_DAV, "resourcetype").is_some();
        if let Some(c) = calendar_from_response(dav, r)?
            && c.href != url.path() && !calendars.iter().any(|o| o.href == c.href) {
                calendars.push(c);
            }
    }
    // Gar kein Kalender ist eher eine Störung (App abgeschaltet, Rechte, Wartung) als Absicht.
    let complete = home_seen && all_ok && !calendars.is_empty();
    Ok(Listing { calendars, complete })
}

/// `calendar-user-address-set`: Adressen, unter denen der Nutzer eingeladen wird.
fn addresses_from(ms: &davxml::Multistatus) -> Vec<String> {
    ms.responses
        .iter()
        .filter_map(|r| r.prop(NS_CALDAV, "calendar-user-address-set"))
        .flat_map(|e| e.children_named(NS_DAV, "href").map(|h| h.text().to_string()))
        .collect()
}

/// Sucht Principal und calendar-home-set (ohne Kalenderliste).
async fn find_home(dav: &DavClient) -> Result<(String, String, Vec<String>)> {
    let base = dav.base().clone();
    let root = |p: &str| base.join(p).expect("gültiger Pfad");
    let candidates: Vec<Url> = if base.path() == "/" || base.path().is_empty() {
        vec![root("/.well-known/caldav"), root("/remote.php/dav/"), base.clone()]
    } else {
        vec![base.clone(), root("/.well-known/caldav")]
    };
    let mut last_err: Option<anyhow::Error> = None;
    for cand in candidates {
        match propfind_follow(dav, &cand, "0", PROPFIND_PRINCIPAL).await {
            Ok((_, ms)) => {
                let principal = ms.responses.iter().find_map(|r| r.prop_href(NS_DAV, "current-user-principal"));
                let home_direct = ms.responses.iter().find_map(|r| r.prop_href(NS_CALDAV, "calendar-home-set"));
                let Some(principal) = principal else {
                    if let Some(h) = home_direct {
                        let h = dav.path_of(&h)?;
                        return Ok((h.clone(), h, Vec::new()));
                    }
                    continue;
                };
                let principal = dav.path_of(&principal)?;
                let pu = dav.resolve(&principal)?;
                let ms = dav.propfind(&pu, "0", PROPFIND_HOME).await?;
                let addresses = addresses_from(&ms);
                let home = ms.responses.iter().find_map(|r| r.prop_href(NS_CALDAV, "calendar-home-set")).or(home_direct);
                let Some(home) = home else {
                    bail!(Tx::NoHomeSet.s());
                };
                let mut home = dav.path_of(&home)?;
                if !home.ends_with('/') {
                    home.push('/');
                }
                return Ok((principal, home, addresses));
            }
            Err(e) if is_unauthorized(&e) => return Err(e),
            Err(e) => {
                // Eine abgelehnte Weiterleitung ist aussagekräftiger als spätere 404-Fehler.
                if last_err.as_ref().is_none_or(|l| l.downcast_ref::<ForeignRedirect>().is_none()) {
                    last_err = Some(e);
                }
            }
        }
    }
    let hint = Tx::NoCaldav.s();
    match last_err {
        Some(e) if e.downcast_ref::<ForeignRedirect>().is_some() => Err(e),
        Some(e) => Err(anyhow!("{hint} ({e})")),
        None => bail!("{hint}"),
    }
}

/// Sucht alle Kalender eines Kontos: `/.well-known/caldav` → `current-user-principal` →
/// `calendar-home-set` → PROPFIND Depth 1. Bei 401 sofortiger Abbruch.
pub async fn discover(url: &str, username: &str, password: &str, settings: &Settings) -> Result<Discovery> {
    let dav = DavClient::new(url, username, password, http::http_allowed(settings, url))?;
    discover_with(&dav).await
}

async fn discover_with(dav: &DavClient) -> Result<Discovery> {
    let (principal, home, addresses) = find_home(dav).await?;
    let calendars = list_calendars(dav, &home).await?;
    Ok(Discovery { principal, home, addresses, calendars })
}

/// Nur die Mail-Adressen, klein geschrieben und ohne `mailto:`.
fn mail_addresses(addresses: &[String]) -> Vec<String> {
    addresses.iter().map(|a| a.trim().to_lowercase()).filter_map(|a| a.strip_prefix("mailto:").map(str::to_string)).filter(|a| a.contains('@')).collect()
}

// ------------------------------------------------------------------ Konto-Hilfen

/// Verbindet mit den Daten eines Kontos (Passwort aus dem Schlüsselbund, Art `password`).
pub async fn connect<S: SecretStore>(account: &Account, settings: &Settings, secrets: &S) -> Result<DavClient> {
    let url = account.config.get("url").and_then(Value::as_str).ok_or_else(|| anyhow!(Tx::AccountNoUrl.s()))?;
    let user = account.config.get("username").and_then(Value::as_str).unwrap_or_default();
    let pw = secrets
        .get(&account.id, "password")
        .await?
        .ok_or_else(|| anyhow!(tf!(AccountNoPw, account.name)))?;
    DavClient::new(url, user, &pw, http::http_allowed(settings, url))
}

fn save_state(store: &Store, account_id: &str, principal: &str, home: &str, addresses: &[String]) -> Result<()> {
    let mut a = store.account(account_id)?;
    let mut st = if a.state.is_object() { a.state.clone() } else { json!({}) };
    st["principal"] = json!(principal);
    st["home"] = json!(home);
    st["addresses"] = json!(mail_addresses(addresses));
    if a.state != st {
        a.state = st;
        store.update_account(&a)?;
    }
    Ok(())
}

/// Konten aus älteren Versionen kennen die eigenen Adressen noch nicht (nötig für abgelehnte
/// Einladungen) → einmal nachholen. Ein Fehler stört den Abgleich nicht.
async fn ensure_addresses(dav: &DavClient, store: &Store, account: &Account, home: &str) -> Result<()> {
    if account.state.get("addresses").is_some() {
        return Ok(());
    }
    let Some(principal) = account.state.get("principal").and_then(Value::as_str) else { return Ok(()) };
    let ms = dav.propfind(&dav.resolve(principal)?, "0", PROPFIND_HOME).await?;
    save_state(store, &account.id, principal, home, &addresses_from(&ms))
}

/// Kalenderliste des Kontos, mit zwischengespeichertem calendar-home-set (Konto-Zustand).
async fn remote_calendars(dav: &DavClient, store: &Store, account: &Account) -> Result<Listing> {
    if let Some(home) = account.state.get("home").and_then(Value::as_str) {
        match list_home(dav, home).await {
            Ok(v) => {
                if let Err(e) = ensure_addresses(dav, store, account, home).await {
                    if is_unauthorized(&e) {
                        return Err(e);
                    }
                    tracing::info!("Eigene Adressen nicht abrufbar: {e}");
                }
                return Ok(v);
            }
            Err(e) if is_unauthorized(&e) => return Err(e),
            Err(e) => tracing::info!("Kalenderordner nicht mehr gültig, suche neu: {e}"),
        }
    }
    let (principal, home, addresses) = find_home(dav).await?;
    let listing = list_home(dav, &home).await?;
    save_state(store, &account.id, &principal, &home, &addresses)?;
    Ok(listing)
}

async fn home_of(dav: &DavClient, store: &Store, account: &Account) -> Result<String> {
    if let Some(home) = account.state.get("home").and_then(Value::as_str) {
        return Ok(home.to_string());
    }
    let (principal, home, addresses) = find_home(dav).await?;
    save_state(store, &account.id, &principal, &home, &addresses)?;
    Ok(home)
}

// ------------------------------------------------------------------ Sync

/// Gleicht ein CalDAV-Konto vollständig ab (alle Kalender).
///
/// Fatale Fehler (401, Server nicht erreichbar, keine Kalender gefunden) kommen als `Err`;
/// 401 mit dem Hinweis, das Konto neu anzumelden. Fehler einzelner Kalender oder Einträge
/// landen in `SyncReport::errors`.
pub async fn sync_account<S: SecretStore>(store: &Store, account: &Account, settings: &Settings, secrets: &S) -> Result<SyncReport> {
    let dav = connect(account, settings, secrets).await?;
    let Listing { calendars: remote, complete } = remote_calendars(&dav, store, account).await?;
    let mut report = SyncReport::default();

    let locals = store.calendars_of(&account.id)?;
    let missing = locals.iter().filter(|l| !remote.iter().any(|r| r.href == l.remote_id));
    crate::remove_missing(store, missing, complete, &mut report)?;

    for rc in &remote {
        let existing = locals.iter().find(|l| l.remote_id == rc.href);
        let mut cal = existing.cloned().unwrap_or_else(|| {
            let mut c = Calendar::new(&account.id, &rc.href, &rc.name, &rc.color);
            c.sort = rc.order.unwrap_or(0);
            c
        });
        cal.name = rc.name.clone();
        cal.color = rc.color.clone();
        cal.supports_events = rc.supports_events;
        cal.supports_tasks = rc.supports_tasks;
        cal.readonly = rc.readonly;
        if !cal.extra.is_object() {
            cal.extra = json!({});
        }
        cal.extra["color_raw"] = json!(rc.color_raw);
        cal.extra["order"] = json!(rc.order);
        cal.extra["description"] = json!(rc.description);
        cal.extra["source"] = json!(rc.source);
        let cal = store.upsert_calendar(&cal)?;
        match sync_calendar(&dav, store, &cal, rc).await {
            Ok(r) => report.merge(r),
            Err(e) if is_unauthorized(&e) => return Err(e),
            Err(e) => report.errors.push(tf!(CalError, cal.name, format!("{:#}", e))),
        }
    }
    Ok(report)
}

fn item_label(it: &Item) -> String {
    let s = it.event().map(|e| e.summary).or_else(|| it.task().map(|t| t.summary)).unwrap_or_default();
    if s.is_empty() { Tx::Untitled.s().to_string() } else { s }
}

async fn sync_calendar(dav: &DavClient, store: &Store, cal: &Calendar, rc: &DiscoveredCalendar) -> Result<SyncReport> {
    let mut r = SyncReport::default();
    if cal.readonly {
        let n = store.dirty_items(&cal.id)?.len();
        if n > 0 {
            r.errors.push(tf!(CalReadonlyN, cal.name, n));
        }
    } else {
        push(dav, store, cal, &mut r).await?;
    }

    let stored = store.calendar(&cal.id)?;
    let unchanged = match (&stored.sync_token, &rc.sync_token) {
        (Some(a), Some(b)) => a == b,
        (_, None) => stored.ctag.is_some() && stored.ctag == rc.ctag,
        _ => false,
    };
    if unchanged {
        return Ok(r);
    }
    let coll = dav.resolve(&cal.remote_id)?;
    if let (Some(tok), Some(_)) = (&stored.sync_token, &rc.sync_token) {
        match pull_incremental(dav, store, cal, &coll, tok, &mut r).await {
            Ok(new_token) => {
                store.set_calendar_sync(&cal.id, new_token.as_deref().or(rc.sync_token.as_deref()), rc.ctag.as_deref())?;
                return Ok(r);
            }
            Err(e) if is_unauthorized(&e) => return Err(e),
            Err(e) => tracing::info!(calendar = cal.id, "sync-collection fehlgeschlagen, Vollabgleich: {e}"),
        }
    }
    pull_full(dav, store, cal, &coll, &mut r).await?;
    store.set_calendar_sync(&cal.id, rc.sync_token.as_deref(), rc.ctag.as_deref())?;
    Ok(r)
}

/// Inkrementeller Abgleich (RFC 6578). Liefert den neuen sync-token.
async fn pull_incremental(dav: &DavClient, store: &Store, cal: &Calendar, coll: &Url, token: &str, r: &mut SyncReport) -> Result<Option<String>> {
    let mut token = token.to_string();
    for _ in 0..MAX_SYNC_ROUNDS {
        let body = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<d:sync-collection xmlns:d="DAV:"><d:sync-token>{}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
            davxml::escape(&token)
        );
        let ms = dav.report(coll, "0", &body).await?;
        let mut truncated = false;
        let mut changed: Vec<(String, Option<String>)> = Vec::new();
        for resp in &ms.responses {
            let path = dav.path_of(&resp.href)?;
            if path.trim_end_matches('/') == coll.path().trim_end_matches('/') {
                truncated |= resp.status == Some(507);
                continue;
            }
            if resp.is_gone() {
                if let Some(it) = store.item_by_remote(&cal.id, &path)?
                    && store.purge_if_clean(&it.id)? {
                        r.deleted_local += 1;
                    }
            } else if !path.ends_with('/') {
                changed.push((path, resp.prop_text(NS_DAV, "getetag")));
            }
        }
        fetch_changed(dav, store, cal, changed, r).await?;
        let new = ms.sync_token.ok_or_else(|| anyhow!(Tx::NoSyncToken.s()))?;
        if !truncated || new == token {
            return Ok(Some(new));
        }
        token = new;
    }
    bail!(Tx::SyncEndless.s())
}

/// Vollabgleich: alle ETags holen, Abweichungen per multiget laden, Verschwundenes entfernen.
async fn pull_full(dav: &DavClient, store: &Store, cal: &Calendar, coll: &Url, r: &mut SyncReport) -> Result<()> {
    let ms = dav.propfind(coll, "1", PROPFIND_ETAGS).await?;
    let mut remote: HashMap<String, Option<String>> = HashMap::new();
    let mut complete = !ms.responses.is_empty();
    for resp in &ms.responses {
        let path = dav.path_of(&resp.href)?;
        if resp.status.is_some_and(|s| !(200..300).contains(&s)) && !resp.is_gone() {
            complete = false; // z. B. 507: Liste abgeschnitten
            continue;
        }
        if path.ends_with('/') || has_child(resp.prop(NS_DAV, "resourcetype"), NS_DAV, "collection") || resp.is_gone() {
            continue;
        }
        remote.insert(path, resp.prop_text(NS_DAV, "getetag"));
    }
    if complete {
        for it in store.items_of(&cal.id)? {
            if let Some(rid) = &it.remote_id
                && !remote.contains_key(rid) && store.purge_if_clean(&it.id)? {
                    r.deleted_local += 1;
                }
        }
    }
    fetch_changed(dav, store, cal, remote.into_iter().collect(), r).await?;
    if !complete {
        bail!(Tx::ListIncomplete.s());
    }
    Ok(())
}

/// Lädt alle Einträge, deren ETag vom lokalen abweicht, per calendar-multiget.
async fn fetch_changed(dav: &DavClient, store: &Store, cal: &Calendar, changed: Vec<(String, Option<String>)>, r: &mut SyncReport) -> Result<()> {
    let mut need: Vec<String> = Vec::new();
    for (path, etag) in changed {
        let local = store.item_by_remote(&cal.id, &path)?;
        match (&local, &etag) {
            (Some(l), Some(e)) if l.etag.as_deref() == Some(e.as_str()) => {}
            (Some(l), _) if l.dirty => {}
            _ => need.push(path),
        }
    }
    let coll = dav.resolve(&cal.remote_id)?;
    for block in need.chunks(MULTIGET_BLOCK) {
        let hrefs: String = block.iter().map(|h| format!("<d:href>{}</d:href>", davxml::escape(h))).collect();
        let body = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop>{hrefs}</c:calendar-multiget>"#
        );
        let ms = dav.report(&coll, "1", &body).await?;
        let mut seen: HashSet<String> = HashSet::new();
        for resp in &ms.responses {
            let path = dav.path_of(&resp.href)?;
            seen.insert(path.clone());
            let data = resp.prop_text(NS_CALDAV, "calendar-data");
            match data {
                Some(ics) => match store.upsert_remote(&cal.id, &path, resp.prop_text(NS_DAV, "getetag").as_deref(), &ics, Value::Null) {
                    Ok(true) => r.downloaded += 1,
                    Ok(false) => {}
                    Err(e) => r.errors.push(format!("{path}: {e:#}")),
                },
                None if resp.is_gone() || resp.propstats.iter().all(|(s, _)| *s == 404) => {
                    if let Some(it) = store.item_by_remote(&cal.id, &path)?
                        && store.purge_if_clean(&it.id)? {
                            r.deleted_local += 1;
                        }
                }
                None => r.errors.push(tf!(NoCalData, path)),
            }
        }
        for h in block {
            if !seen.contains(h) {
                r.errors.push(tf!(MissingInReply, h));
            }
        }
    }
    Ok(())
}

/// Sicherer Dateiname aus einer UID: nur `[A-Za-z0-9._@-]`, sonst eine neue UUID.
pub fn safe_name(uid: &str) -> String {
    let ok = !uid.is_empty()
        && uid.len() <= 200
        && !uid.starts_with('.')
        && uid.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@'));
    if ok { uid.to_string() } else { uuid::Uuid::new_v4().to_string() }
}

/// Lädt den Ausgangskorb hoch. Neue Konfliktkopien werden im selben Durchgang mit hochgeladen.
async fn push(dav: &DavClient, store: &Store, cal: &Calendar, r: &mut SyncReport) -> Result<()> {
    let mut tried: HashSet<String> = HashSet::new();
    for _round in 0..3 {
        let items: Vec<Item> = store.dirty_items(&cal.id)?.into_iter().filter(|i| !tried.contains(&i.id)).collect();
        if items.is_empty() {
            break;
        }
        for it in items {
            tried.insert(it.id.clone());
            if let Err(e) = push_item(dav, store, cal, &it, r).await {
                if is_unauthorized(&e) {
                    return Err(e);
                }
                r.errors.push(format!("{}: {e:#}", mk_core::i18n::zitat(&item_label(&it))));
            }
        }
    }
    Ok(())
}

async fn put(dav: &DavClient, url: &Url, ics: &str, precond: (&str, String)) -> Result<Response> {
    dav.req("PUT", url, None, Some((ICS_CT, ics.to_string())), &[precond]).await
}

/// Nach erfolgreichem PUT: ETag übernehmen (fehlt er, hat der Server die Daten verändert →
/// Serverfassung holen).
async fn finish_put(dav: &DavClient, store: &Store, it: &Item, url: &Url, resp: Response, r: &mut SyncReport) -> Result<()> {
    let path = url.path().to_string();
    match header_etag(&resp) {
        Some(etag) if !etag.starts_with("W/") => store.mark_synced(it, &path, Some(&etag), None, None)?,
        _ => match dav.get(url).await? {
            Some((ics, etag)) => store.mark_synced(it, &path, etag.as_deref(), Some(&ics), None)?,
            None => store.mark_synced(it, &path, None, None, None)?,
        },
    }
    r.uploaded += 1;
    Ok(())
}

/// Konflikt (412): Serverfassung übernehmen, lokale Fassung als Konfliktkopie behalten.
async fn resolve_conflict(dav: &DavClient, store: &Store, it: &Item, url: &Url, r: &mut SyncReport) -> Result<()> {
    let path = url.path().to_string();
    match dav.get(url).await? {
        Some((ics, etag)) => {
            // Lokal gelöscht, auf dem Server geändert → Serverfassung bleibt erhalten. Sonst wird die
            // lokale Fassung als Kopie bewahrt, ausser beide sind gleich.
            if store.adopt_server(&it.id, &path, etag.as_deref(), &ics, Value::Null)? || it.deleted {
                r.conflicts += 1;
            }
            Ok(())
        }
        None if it.deleted => store.mark_deleted_remote(&it.id),
        None => {
            // Auf dem Server inzwischen gelöscht → lokale Fassung neu anlegen.
            let resp = put(dav, url, &it.ics, ("If-None-Match", "*".into())).await?;
            if resp.status().is_success() {
                finish_put(dav, store, it, url, resp, r).await
            } else {
                Err(DavClient::fail(resp).await)
            }
        }
    }
}

async fn push_item(dav: &DavClient, store: &Store, cal: &Calendar, it: &Item, r: &mut SyncReport) -> Result<()> {
    if it.deleted {
        let Some(href) = &it.remote_id else {
            return store.mark_deleted_remote(&it.id);
        };
        let url = dav.resolve(href)?;
        let headers: Vec<(&str, String)> = it.etag.iter().map(|e| ("If-Match", quote_etag(e))).collect();
        let resp = dav.req("DELETE", &url, None, None, &headers).await?;
        return match resp.status().as_u16() {
            200..=299 | 404 | 410 => {
                store.mark_deleted_remote(&it.id)?;
                r.deleted_remote += 1;
                Ok(())
            }
            412 => resolve_conflict(dav, store, it, &url, r).await,
            _ => Err(DavClient::fail(resp).await),
        };
    }

    if let Some(href) = &it.remote_id {
        let url = dav.resolve(href)?;
        let precond = match &it.etag {
            Some(e) => ("If-Match", quote_etag(e)),
            // Ohne bekannten ETag nie blind überschreiben.
            None => ("If-None-Match", "*".to_string()),
        };
        let resp = put(dav, &url, &it.ics, precond).await?;
        return match resp.status().as_u16() {
            200..=299 => finish_put(dav, store, it, &url, resp, r).await,
            412 => resolve_conflict(dav, store, it, &url, r).await,
            404 | 410 => {
                let resp = put(dav, &url, &it.ics, ("If-None-Match", "*".into())).await?;
                if resp.status().is_success() { finish_put(dav, store, it, &url, resp, r).await } else { Err(DavClient::fail(resp).await) }
            }
            _ => Err(DavClient::fail(resp).await),
        };
    }

    // Neuer Eintrag
    let mut coll = cal.remote_id.clone();
    if !coll.ends_with('/') {
        coll.push('/');
    }
    let mut url = dav.resolve(&format!("{coll}{}.ics", safe_name(&it.uid)))?;
    for attempt in 0..2 {
        let resp = put(dav, &url, &it.ics, ("If-None-Match", "*".into())).await?;
        match resp.status().as_u16() {
            200..=299 => return finish_put(dav, store, it, &url, resp, r).await,
            412 if attempt == 0 => {
                // Gibt es schon. Gleiche UID → derselbe Eintrag (z. B. Antwort ging verloren).
                let same_uid = match dav.get(&url).await? {
                    Some((ics, _)) => mk_core::ical::parse_calendar(&ics).ok().and_then(|c| mk_core::model::detect(&c)).is_some_and(|(_, u)| u == it.uid),
                    None => false,
                };
                if same_uid {
                    return resolve_conflict(dav, store, it, &url, r).await;
                }
                url = dav.resolve(&format!("{coll}{}.ics", uuid::Uuid::new_v4()))?;
            }
            _ => return Err(DavClient::fail(resp).await),
        }
    }
    bail!(Tx::EntryNotCreated.s())
}

// ------------------------------------------------------------------ Kalender verwalten

fn comp_set(events: bool, tasks: bool) -> String {
    let mut s = String::from("<c:supported-calendar-component-set>");
    if events {
        s.push_str(r#"<c:comp name="VEVENT"/>"#);
    }
    if tasks {
        s.push_str(r#"<c:comp name="VTODO"/>"#);
    }
    s.push_str("</c:supported-calendar-component-set>");
    s
}

/// Farbe im Format schreiben, das der Server schon verwendet (`#RRGGBBAA` von Apple bleibt).
fn color_for_server(cal: &Calendar) -> String {
    let hex = colors::normalize(&cal.color).unwrap_or_else(|| colors::NEXTCLOUD_DEFAULT.to_string());
    match cal.extra.get("color_raw").and_then(Value::as_str) {
        Some(raw) if raw.len() == 9 && raw.starts_with('#') && raw.is_ascii() => {
            let up = raw.chars().any(|c| c.is_ascii_uppercase());
            let v = format!("{hex}{}", &raw[7..]);
            if up { v.to_ascii_uppercase() } else { v }
        }
        _ => hex,
    }
}

/// Legt beim Anbieter einen neuen Kalender an (MKCALENDAR) und übernimmt ihn in den Speicher.
/// `events`/`tasks` bestimmen `supported-calendar-component-set` (nur `tasks` = Aufgabenliste).
#[allow(clippy::too_many_arguments)]
pub async fn create_calendar<S: SecretStore>(
    store: &Store,
    account: &Account,
    settings: &Settings,
    secrets: &S,
    name: &str,
    color: &str,
    events: bool,
    tasks: bool,
) -> Result<Calendar> {
    if !events && !tasks {
        bail!(Tx::CalNeedsKind.s());
    }
    let dav = connect(account, settings, secrets).await?;
    let home = home_of(&dav, store, account).await?;
    let color = colors::normalize(color).unwrap_or_else(|| colors::NEXTCLOUD_DEFAULT.to_string());
    let href = format!("{}{}/", if home.ends_with('/') { home.clone() } else { format!("{home}/") }, uuid::Uuid::new_v4());
    let url = dav.resolve(&href)?;
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<c:mkcalendar xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:set><d:prop><d:displayname>{}</d:displayname><a:calendar-color>{}</a:calendar-color>{}</d:prop></d:set></c:mkcalendar>"#,
        davxml::escape(name),
        davxml::escape(&color),
        comp_set(events, tasks)
    );
    let resp = dav.req("MKCALENDAR", &url, None, Some((XML_CT, body)), &[]).await?;
    if !resp.status().is_success() {
        return Err(DavClient::fail(resp).await);
    }
    let mut cal = Calendar::new(&account.id, url.path(), name, &color);
    cal.supports_events = events;
    cal.supports_tasks = tasks;
    cal.extra = json!({ "color_raw": color });
    store.upsert_calendar(&cal)
}

/// Überträgt Name und Farbe eines Kalenders aus dem Speicher zum Server (PROPPATCH).
pub async fn update_calendar<S: SecretStore>(store: &Store, account: &Account, settings: &Settings, secrets: &S, cal: &Calendar) -> Result<()> {
    let _ = store;
    if cal.readonly {
        bail!(tf!(CalendarReadonlyNamed, cal.name));
    }
    let dav = connect(account, settings, secrets).await?;
    let url = dav.resolve(&cal.remote_id)?;
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<d:propertyupdate xmlns:d="DAV:" xmlns:a="http://apple.com/ns/ical/"><d:set><d:prop><d:displayname>{}</d:displayname><a:calendar-color>{}</a:calendar-color></d:prop></d:set></d:propertyupdate>"#,
        davxml::escape(&cal.name),
        davxml::escape(&color_for_server(cal))
    );
    let resp = dav.req("PROPPATCH", &url, None, Some((XML_CT, body)), &[]).await?;
    match resp.status().as_u16() {
        207 => {
            let ms = davxml::parse_multistatus(&http::body_limited(resp).await?)?;
            let bad: Vec<u16> = ms.responses.iter().flat_map(|r| r.propstats.iter().map(|(s, _)| *s)).filter(|s| !(200..300).contains(s)).collect();
            if let Some(s) = bad.first() {
                bail!(tf!(ServerRejected, s));
            }
            Ok(())
        }
        200..=299 => Ok(()),
        _ => Err(DavClient::fail(resp).await),
    }
}

/// Löscht einen Kalender auf dem Server (DELETE) und danach lokal.
pub async fn delete_calendar<S: SecretStore>(store: &Store, account: &Account, settings: &Settings, secrets: &S, cal: &Calendar) -> Result<()> {
    let dav = connect(account, settings, secrets).await?;
    let url = dav.resolve(&cal.remote_id)?;
    let resp = dav.req("DELETE", &url, None, None, &[]).await?;
    match resp.status().as_u16() {
        200..=299 | 404 | 410 => {
            store.delete_calendar(&cal.id)?;
            Ok(())
        }
        _ => Err(DavClient::fail(resp).await),
    }
}
