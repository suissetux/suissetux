// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! OAuth 2.0 für Desktop-Apps (RFC 8252) mit PKCE (RFC 7636, S256) und `state` gegen CSRF.
//!
//! Ablauf: [`start`] öffnet einen Loopback-Listener NUR auf 127.0.0.1 (zufälliger Port) und
//! liefert die Anmelde-URL für den Systembrowser. [`AuthSession::wait`] nimmt genau eine gültige
//! Weiterleitung an, prüft `state` (und `iss`, falls vorhanden) und tauscht den Code gegen Tokens.
//!
//! Sicherheit: Tokens, Codes und Verifier werden nie protokolliert; `Debug` ist maskiert.

use mk_core::i18n::{Tx, tf};
use std::fmt;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::Endpoints;

/// Minimale Berechtigungen (kein Voll-Scope `…/auth/calendar`).
pub const SCOPES: [&str; 5] = [
    "https://www.googleapis.com/auth/calendar.events",
    // Nur Kalender, die SuiCalendar selbst anlegt (kein Vollzugriff auf alle Kalender).
    "https://www.googleapis.com/auth/calendar.app.created",
    "https://www.googleapis.com/auth/calendar.calendarlist",
    "https://www.googleapis.com/auth/tasks",
    "https://www.googleapis.com/auth/calendar.settings.readonly",
];

/// Antwort des Token-Endpunkts.
#[derive(Clone)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Gültigkeit des Access-Tokens in Sekunden
    pub expires_in: u64,
    pub scope: Option<String>,
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tokens")
            .field("access_token", &"***")
            .field("refresh_token", &self.refresh_token.as_ref().map(|_| "***"))
            .field("expires_in", &self.expires_in)
            .field("scope", &self.scope)
            .finish()
    }
}

/// Laufende Anmeldung (Listener + PKCE-Daten).
pub struct AuthSession {
    /// Im Systembrowser zu öffnende Anmelde-URL
    pub auth_url: String,
    pub redirect_uri: String,
    listener: TcpListener,
    state: String,
    verifier: String,
    client_id: String,
    client_secret: String,
    ep: Endpoints,
}

impl fmt::Debug for AuthSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthSession").field("redirect_uri", &self.redirect_uri).finish_non_exhaustive()
    }
}

fn random_b64(bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|_| anyhow!(Tx::NoRandom.s()))?;
    Ok(URL_SAFE_NO_PAD.encode(&buf))
}

/// PKCE: BASE64URL(SHA256(verifier))
pub fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn check_client_id(id: &str) -> Result<()> {
    if id.is_empty() || id.len() > 256 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        bail!(Tx::GClientBad.s());
    }
    Ok(())
}

/// Startet die Anmeldung mit den echten Google-Adressen.
pub async fn start(client_id: &str, client_secret: &str) -> Result<AuthSession> {
    start_with(&Endpoints::default(), client_id, client_secret, None).await
}

/// Startet die Anmeldung mit frei wählbaren Adressen (Tests) und optionalem `login_hint`.
pub async fn start_with(ep: &Endpoints, client_id: &str, client_secret: &str, login_hint: Option<&str>) -> Result<AuthSession> {
    let client_id = client_id.trim();
    check_client_id(client_id)?;
    ep.allow_http()?;
    // Nur IPv4-Loopback, nie 0.0.0.0; Port vergibt das System zufällig.
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| anyhow!(tf!(GListenFail, e)))?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let verifier = random_b64(48)?; // 64 Zeichen (erlaubt: 43–128)
    let state = random_b64(24)?;
    let mut u = url::Url::parse(&ep.auth_url).map_err(|_| anyhow!(Tx::GAuthUrlBad.s()))?;
    {
        let mut q = u.query_pairs_mut();
        q.append_pair("client_id", client_id)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", &SCOPES.join(" "))
            .append_pair("code_challenge", &code_challenge(&verifier))
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if let Some(h) = login_hint.filter(|h| !h.is_empty()) {
            q.append_pair("login_hint", h);
        }
    }
    Ok(AuthSession {
        auth_url: u.to_string(),
        redirect_uri,
        listener,
        state,
        verifier,
        client_id: client_id.to_string(),
        client_secret: client_secret.trim().to_string(),
        ep: ep.clone(),
    })
}

fn page(title: &str, text: &str) -> String {
    let lang = Tx::PageLang.s();
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{font-family:sans-serif;font-size:1.25rem;max-width:36rem;margin:4rem auto;padding:0 1rem;line-height:1.5}}</style>\
         </head><body><h1>{title}</h1><p>{text}</p></body></html>"
    )
}

async fn respond(sock: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    );
    let _ = sock.write_all(head.as_bytes()).await;
    let _ = sock.write_all(body.as_bytes()).await;
    let _ = sock.shutdown().await;
}

/// Liest die Kopfzeilen einer HTTP-Anfrage (max. 16 KB, max. 10 s).
async fn read_head(sock: &mut TcpStream) -> Option<String> {
    let fut = async {
        let mut buf = Vec::with_capacity(2048);
        let mut chunk = [0u8; 2048];
        loop {
            let n = sock.read(&mut chunk).await.ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            if buf.len() > 16 * 1024 {
                return None;
            }
        }
        String::from_utf8(buf).ok()
    };
    tokio::time::timeout(Duration::from_secs(10), fut).await.ok().flatten()
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl AuthSession {
    /// Wartet auf die Weiterleitung von Google und tauscht den Code gegen Tokens.
    pub async fn wait(self, timeout: Duration) -> Result<Tokens> {
        let code = tokio::time::timeout(timeout, self.accept_code())
            .await
            .map_err(|_| anyhow!(Tx::GTimeout.s()))??;
        drop(self.listener);
        let http = mk_sync::http::client(self.ep.allow_http()?)?;
        let form = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("code", code.as_str()),
            ("code_verifier", self.verifier.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", self.redirect_uri.as_str()),
        ];
        let form: Vec<(&str, &str)> = form.into_iter().filter(|(k, v)| *k != "client_secret" || !v.is_empty()).collect();
        token_request(&http, &self.ep.token_url, &form).await
    }

    async fn accept_code(&self) -> Result<String> {
        loop {
            let (mut sock, peer) = self.listener.accept().await?;
            if !peer.ip().is_loopback() {
                continue;
            }
            let Some(head) = read_head(&mut sock).await else {
                respond(&mut sock, "400 Bad Request", &page(Tx::Error.s(), Tx::BadRequest.s())).await;
                continue;
            };
            let first = head.lines().next().unwrap_or_default();
            let mut parts = first.split_whitespace();
            let (Some("GET"), Some(target)) = (parts.next(), parts.next()) else {
                respond(&mut sock, "405 Method Not Allowed", &page(Tx::Error.s(), Tx::BadRequest.s())).await;
                continue;
            };
            let Ok(u) = url::Url::parse(&format!("http://127.0.0.1{target}")) else {
                respond(&mut sock, "400 Bad Request", &page(Tx::Error.s(), Tx::BadRequest.s())).await;
                continue;
            };
            let get = |k: &str| u.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
            let (code, state, error) = (get("code"), get("state"), get("error"));
            if u.path() != "/" || (code.is_none() && error.is_none()) {
                // z. B. /favicon.ico – ignorieren und weiter warten.
                respond(&mut sock, "404 Not Found", &page(Tx::NotFound.s(), "")).await;
                continue;
            }
            if !state.as_deref().is_some_and(|s| ct_eq(s, &self.state)) {
                respond(&mut sock, "400 Bad Request", &page(Tx::SignInFailed.s(), Tx::PageStateText.s())).await;
                bail!(Tx::GStateBad.s());
            }
            if let Some(iss) = get("iss")
                && iss != self.ep.issuer
            {
                respond(&mut sock, "400 Bad Request", &page(Tx::SignInFailed.s(), Tx::PageIssuer.s())).await;
                bail!(Tx::GIssuerBad.s());
            }
            if let Some(err) = error {
                respond(&mut sock, "200 OK", &page(Tx::PageCancelled.s(), Tx::PageCancelledText.s())).await;
                let err: String = err.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect();
                if err == "access_denied" {
                    bail!(Tx::GCancelled.s());
                }
                bail!(tf!(GRejected, err));
            }
            let code = code.unwrap_or_default();
            if code.is_empty() || code.len() > 2048 {
                respond(&mut sock, "400 Bad Request", &page(Tx::Error.s(), Tx::BadReply.s())).await;
                bail!(Tx::GBadReply.s());
            }
            respond(&mut sock, "200 OK", &page(Tx::PageOk.s(), Tx::PageOkText.s())).await;
            return Ok(code);
        }
    }
}

async fn token_request(http: &reqwest::Client, url: &str, form: &[(&str, &str)]) -> Result<Tokens> {
    let url = url.to_string();
    let resp = mk_sync::http::send(|| http.post(&url).form(form)).await?;
    let status = resp.status();
    let text = mk_sync::http::body_limited(resp).await?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        // Nur den Fehlercode ausgeben, nie den Rest der Antwort.
        let err = v.get("error").and_then(Value::as_str).unwrap_or("unbekannt");
        if err == "invalid_grant" {
            return Err(crate::client::Neuanmeldung.into());
        }
        let err: String = err.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect();
        bail!(tf!(GRejectedHttp, err, status.as_u16()));
    }
    let access = v.get("access_token").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!(Tx::GNoAccess.s()))?;
    Ok(Tokens {
        access_token: access.to_string(),
        refresh_token: v.get("refresh_token").and_then(Value::as_str).map(str::to_string),
        expires_in: v.get("expires_in").and_then(Value::as_u64).unwrap_or(3600),
        scope: v.get("scope").and_then(Value::as_str).map(str::to_string),
    })
}

/// Erneuert das Access-Token mit dem Refresh-Token.
pub async fn refresh(ep: &Endpoints, client_id: &str, client_secret: &str, refresh_token: &str) -> Result<Tokens> {
    let http = mk_sync::http::client(ep.allow_http()?)?;
    refresh_with(&http, ep, client_id, client_secret, refresh_token).await
}

pub(crate) async fn refresh_with(http: &reqwest::Client, ep: &Endpoints, client_id: &str, client_secret: &str, refresh_token: &str) -> Result<Tokens> {
    let mut form = vec![("client_id", client_id), ("grant_type", "refresh_token"), ("refresh_token", refresh_token)];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret));
    }
    token_request(http, &ep.token_url, &form).await
}

/// Widerruft ein Token bei Google (Refresh-Token widerruft den gesamten Zugang der App).
/// Ein bereits ungültiges Token gilt als erfolgreich widerrufen.
pub async fn revoke(ep: &Endpoints, token: &str) -> Result<()> {
    let http = mk_sync::http::client(ep.allow_http()?)?;
    let url = ep.revoke_url.clone();
    let resp = mk_sync::http::send(|| http.post(&url).form(&[("token", token)])).await?;
    let status = resp.status();
    let text = mk_sync::http::body_limited(resp).await.unwrap_or_default();
    if status.is_success() || (status.as_u16() == 400 && text.contains("invalid_token")) {
        return Ok(());
    }
    bail!(tf!(GRevokeFail, status.as_u16()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_rfc7636_example() {
        // Beispiel aus RFC 7636, Anhang B
        assert_eq!(code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn tokens_debug_masked() {
        let t = Tokens { access_token: "geheim1".into(), refresh_token: Some("geheim2".into()), expires_in: 10, scope: None };
        let s = format!("{t:?}");
        assert!(!s.contains("geheim"));
    }
}
