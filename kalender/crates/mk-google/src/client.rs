// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Angemeldeter Zugriff auf die Google-APIs: Access-Token (nur im Speicher), automatische
//! Erneuerung, einmaliger neuer Versuch bei 401, Backoff bei Ratenlimits.

use mk_core::i18n::Tx;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use mk_sync::http::{self, HttpError};
use mk_sync::secrets::SecretStore;
use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::Endpoints;
use crate::oauth;

/// Access-Tokens je Konto – ausschließlich im Arbeitsspeicher.
static ACCESS: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn cache_access_token(account_id: &str, token: &str, expires_in: u64) {
    let until = Instant::now() + Duration::from_secs(expires_in.max(60));
    ACCESS.lock().unwrap_or_else(|e| e.into_inner()).insert(account_id.to_string(), (token.to_string(), until));
}

pub(crate) fn forget_access_token(account_id: &str) {
    ACCESS.lock().unwrap_or_else(|e| e.into_inner()).remove(account_id);
}

fn cached_access_token(account_id: &str) -> Option<String> {
    let map = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
    let (tok, until) = map.get(account_id)?;
    // Eine Minute Sicherheitsabstand vor dem Ablauf.
    (*until > Instant::now() + Duration::from_secs(60)).then(|| tok.clone())
}

/// Die gespeicherte Anmeldung gilt nicht mehr; der Nutzer muss sich neu anmelden.
#[derive(Debug, thiserror::Error)]
#[error("{}", Tx::GRelogin.s())]
pub struct Neuanmeldung;

/// Antwort einer API-Anfrage (Text bereits mit Größenlimit gelesen).
#[derive(Debug)]
pub struct ApiResp {
    pub status: StatusCode,
    pub body: String,
}

impl ApiResp {
    pub fn ok(&self) -> bool {
        self.status.is_success()
    }
    pub fn json(&self) -> Result<Value> {
        if self.body.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&self.body).map_err(|_| anyhow!(Tx::GBadData.s()))
    }
    /// Fehler mit verständlicher Meldung (ohne Tokens; der Text stammt vom Server und ist gekürzt).
    pub fn error(&self) -> anyhow::Error {
        let msg = serde_json::from_str::<Value>(&self.body)
            .ok()
            .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        anyhow::Error::new(http::classify(self.status, &msg))
    }
}

/// Client für ein Google-Konto.
pub struct GoogleClient<'a, S: SecretStore> {
    pub(crate) http: reqwest::Client,
    pub(crate) ep: Endpoints,
    account_id: String,
    client_id: String,
    secrets: &'a S,
}

impl<'a, S: SecretStore> GoogleClient<'a, S> {
    pub fn new(ep: &Endpoints, account_id: &str, client_id: &str, secrets: &'a S) -> Result<Self> {
        let allow_http = ep.allow_http()?;
        Ok(GoogleClient {
            http: http::client(allow_http)?,
            ep: ep.clone(),
            account_id: account_id.to_string(),
            client_id: client_id.to_string(),
            secrets,
        })
    }

    async fn access_token(&self, force: bool) -> Result<String> {
        if !force && let Some(t) = cached_access_token(&self.account_id) {
            return Ok(t);
        }
        let refresh = self.secrets.get(&self.account_id, "refresh_token").await?.ok_or_else(|| anyhow::Error::new(Neuanmeldung))?;
        let secret = self.secrets.get(&self.account_id, "client_secret").await?.unwrap_or_default();
        let tokens = oauth::refresh_with(&self.http, &self.ep, &self.client_id, &secret, &refresh).await?;
        cache_access_token(&self.account_id, &tokens.access_token, tokens.expires_in);
        // Google kann das Refresh-Token austauschen (Rotation) – dann das neue sichern.
        if let Some(new) = tokens.refresh_token.as_deref()
            && new != refresh
        {
            self.secrets.set(&self.account_id, "refresh_token", "SuiCalendar: Google-Zugang", new).await?;
        }
        Ok(tokens.access_token)
    }

    /// Führt eine API-Anfrage aus. 401 → Token einmal erneuern und wiederholen, danach Fehler
    /// „neu anmelden“. 403 wegen Ratenlimit → Backoff. Andere Statuscodes gibt der Aufrufer aus.
    pub async fn call(
        &self,
        method: Method,
        url: &url::Url,
        query: &[(&str, String)],
        body: Option<&Value>,
        if_match: Option<&str>,
    ) -> Result<ApiResp> {
        for auth_try in 0..2 {
            let token = self.access_token(auth_try > 0).await?;
            let mut delay = Duration::from_millis(500);
            let mut rate_try = 0;
            loop {
                let resp = http::send(|| {
                    let mut rb = self.http.request(method.clone(), url.clone()).bearer_auth(&token).query(query);
                    if let Some(b) = body {
                        rb = rb.json(b);
                    }
                    if let Some(e) = if_match {
                        rb = rb.header("If-Match", e);
                    }
                    rb
                })
                .await?;
                let status = resp.status();
                let text = http::body_limited(resp).await?;
                if status == StatusCode::UNAUTHORIZED {
                    forget_access_token(&self.account_id);
                    break;
                }
                if status == StatusCode::FORBIDDEN && rate_try < 3 && (text.contains("rateLimitExceeded") || text.contains("userRateLimitExceeded")) {
                    rate_try += 1;
                    tokio::time::sleep(delay).await;
                    delay *= 3;
                    continue;
                }
                return Ok(ApiResp { status, body: text });
            }
        }
        tracing::warn!("Google lehnt die Anmeldung ab (401)");
        Err(anyhow::Error::new(HttpError::Unauthorized).context(Neuanmeldung))
    }

    /// GET mit JSON-Antwort; Nicht-Erfolg wird zum Fehler.
    pub async fn get_json(&self, url: &url::Url, query: &[(&str, String)]) -> Result<Value> {
        let r = self.call(Method::GET, url, query, None, None).await?;
        if !r.ok() {
            return Err(r.error());
        }
        r.json()
    }

    /// Alle Seiten einer Liste abrufen (`items`, `nextPageToken`). Liefert die Einträge und die
    /// Antwort der letzten Seite (für `nextSyncToken`).
    pub async fn list_all(&self, url: &url::Url, query: &[(&str, String)]) -> Result<(Vec<Value>, Value)> {
        let mut items = Vec::new();
        let mut page: Option<String> = None;
        for _ in 0..10_000 {
            let mut q: Vec<(&str, String)> = query.to_vec();
            if let Some(p) = &page {
                q.push(("pageToken", p.clone()));
            }
            let r = self.call(Method::GET, url, &q, None, None).await?;
            if !r.ok() {
                return Err(r.error());
            }
            let v = r.json()?;
            if let Some(arr) = v.get("items").and_then(Value::as_array) {
                items.extend(arr.iter().cloned());
            }
            match v.get("nextPageToken").and_then(Value::as_str) {
                Some(p) if !p.is_empty() => page = Some(p.to_string()),
                _ => return Ok((items, v)),
            }
        }
        bail!(Tx::GTooManyPages.s())
    }
}

/// Baut eine URL aus Basis und Pfadsegmenten (Segmente werden korrekt maskiert, z. B. `@` und `#`).
pub fn api_url(base: &str, segments: &[&str]) -> Result<url::Url> {
    let mut u = url::Url::parse(base.trim_end_matches('/')).map_err(|_| anyhow!(Tx::GUrlBad.s()))?;
    {
        let mut segs = u.path_segments_mut().map_err(|_| anyhow!(Tx::GUrlBad.s()))?;
        segs.pop_if_empty();
        for s in segments {
            segs.push(s);
        }
    }
    Ok(u)
}

/// Ist der Fehler ein „bitte neu anmelden“?
pub fn is_unauthorized(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Neuanmeldung>().is_some() || e.chain().any(|c| c.is::<Neuanmeldung>() || matches!(c.downcast_ref::<HttpError>(), Some(HttpError::Unauthorized)))
}
