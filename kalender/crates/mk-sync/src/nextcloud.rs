// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nextcloud: Anmeldung per Login Flow v2 (App-Passwort, funktioniert mit 2FA/SSO) und
//! Widerruf des App-Passworts beim Entfernen des Kontos.
//!
//! Das Hauptpasswort des Nutzers berührt die App nie. Poll-Token und App-Passwort werden
//! weder protokolliert noch in Fehlermeldungen ausgegeben.

use mk_core::i18n::{Tx, tf};
use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use mk_core::settings::Settings;
use reqwest::StatusCode;
use serde::Deserialize;
use url::Url;

use crate::http;

/// Gültigkeit eines Login-Vorgangs laut Nextcloud.
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// Ein laufender Login-Vorgang (Login Flow v2).
pub struct LoginFlow {
    /// Im Browser zu öffnende Anmeldeseite.
    pub login_url: String,
    server: Url,
    endpoint: Url,
    token: String,
    started: Instant,
    allow_http: bool,
}

impl fmt::Debug for LoginFlow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginFlow").field("server", &self.server.as_str()).field("token", &"***").finish()
    }
}

#[derive(Deserialize)]
struct StartResp {
    poll: PollInfo,
    login: String,
}

#[derive(Deserialize)]
struct PollInfo {
    token: String,
    endpoint: String,
}

#[derive(Deserialize)]
struct PollResp {
    server: String,
    #[serde(rename = "loginName")]
    login_name: String,
    #[serde(rename = "appPassword")]
    app_password: String,
}

fn same_host(a: &Url, b: &Url) -> bool {
    a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// Server-Adresse vereinheitlichen: Schema ergänzen, Pfad ohne `/` am Ende, ohne
/// `index.php` oder `remote.php/…`.
fn normalize_server(server: &str, allow_http: bool) -> Result<Url> {
    let s = server.trim();
    let s = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let mut u = http::check_url(&s, allow_http)?;
    let mut path = u.path().to_string();
    for cut in ["/remote.php", "/index.php"] {
        if let Some(i) = path.find(cut) {
            path.truncate(i);
        }
    }
    let path = path.trim_end_matches('/').to_string();
    u.set_path(&path);
    u.set_query(None);
    u.set_fragment(None);
    Ok(u)
}

fn join(base: &Url, rel: &str) -> String {
    format!("{}{}", base.as_str().trim_end_matches('/'), rel)
}

/// CalDAV-Adresse eines Nextcloud-Servers: `<server>/remote.php/dav`.
pub fn caldav_url(server: &str) -> String {
    format!("{}/remote.php/dav", server.trim().trim_end_matches('/'))
}

/// Startet den Login Flow v2: `POST <server>/index.php/login/v2`.
/// Die zurückgegebene `login_url` muss im Standardbrowser geöffnet werden.
pub async fn start_login(server: &str, settings: &Settings) -> Result<LoginFlow> {
    let allow_http = http::http_allowed(settings, server);
    let server = normalize_server(server, allow_http)?;
    let client = http::client(allow_http)?;
    let url = join(&server, "/index.php/login/v2");
    let resp = http::send(|| client.post(&url)).await?;
    if resp.status() != StatusCode::OK {
        let st = resp.status();
        let body = http::body_limited(resp).await.unwrap_or_default();
        return Err(anyhow!(tf!(NcStartFail, http::classify(st, &body))));
    }
    let body = http::body_limited(resp).await?;
    let sr: StartResp = serde_json::from_str(&body).map_err(|_| anyhow!(Tx::NcNotNextcloud.s()))?;
    let login = http::check_url(&sr.login, allow_http)?;
    let endpoint = http::check_url(&sr.poll.endpoint, allow_http)?;
    if !same_host(&login, &server) || !same_host(&endpoint, &server) || endpoint.scheme() != server.scheme() {
        bail!(Tx::NcForeign.s());
    }
    if sr.poll.token.is_empty() {
        bail!(Tx::NcNoToken.s());
    }
    Ok(LoginFlow { login_url: login.to_string(), server, endpoint, token: sr.poll.token, started: Instant::now(), allow_http })
}

impl LoginFlow {
    pub fn expired(&self) -> bool {
        self.started.elapsed() > LOGIN_TIMEOUT
    }

    /// Fragt einmal nach, ob der Nutzer den Zugriff erteilt hat.
    ///
    /// `Ok(None)`: noch nicht bestätigt (HTTP 404) – später erneut fragen.
    /// `Ok(Some((server, loginName, appPassword)))`: fertig; das App-Passwort wird nur
    /// einmal geliefert und muss sofort in den Schlüsselbund.
    pub async fn poll(&self) -> Result<Option<(String, String, String)>> {
        if self.expired() {
            bail!(Tx::NcExpired.s());
        }
        let client = http::client(self.allow_http)?;
        let endpoint = self.endpoint.clone();
        let token = self.token.clone();
        let resp = http::send(|| client.post(endpoint.clone()).form(&[("token", token.as_str())])).await?;
        match resp.status().as_u16() {
            404 => Ok(None),
            200 => {
                let body = http::body_limited(resp).await?;
                let pr: PollResp = serde_json::from_str(&body).map_err(|_| anyhow!(Tx::NcUnexpected.s()))?;
                let srv = http::check_url(&pr.server, self.allow_http)?;
                if !same_host(&srv, &self.server) {
                    bail!(Tx::NcOtherServer.s());
                }
                if pr.login_name.is_empty() || pr.app_password.is_empty() {
                    bail!(Tx::NcNoCreds.s());
                }
                Ok(Some((pr.server.trim_end_matches('/').to_string(), pr.login_name, pr.app_password)))
            }
            s => {
                let body = http::body_limited(resp).await.unwrap_or_default();
                Err(anyhow!(tf!(NcFailed, http::classify(StatusCode::from_u16(s).unwrap_or(StatusCode::BAD_REQUEST), &body))))
            }
        }
    }

    /// Fragt im Abstand `interval` nach, bis die Anmeldung fertig ist oder abläuft.
    pub async fn wait(&self, interval: Duration) -> Result<(String, String, String)> {
        loop {
            if let Some(r) = self.poll().await? {
                return Ok(r);
            }
            tokio::time::sleep(interval).await;
        }
    }
}

/// Widerruft ein App-Passwort (`DELETE /ocs/v2.php/core/apppassword`, Header
/// `OCS-APIREQUEST: true`). Der Aufrufer löscht die lokalen Daten auch bei einem Fehler.
pub async fn revoke_app_password(server: &str, login_name: &str, app_password: &str, settings: &Settings) -> Result<()> {
    let allow_http = http::http_allowed(settings, server);
    let server = normalize_server(server, allow_http)?;
    let client = http::client(allow_http)?;
    let url = join(&server, "/ocs/v2.php/core/apppassword");
    let resp = http::send(|| client.delete(&url).basic_auth(login_name, Some(app_password)).header("OCS-APIREQUEST", "true")).await?;
    match resp.status().as_u16() {
        200..=299 => Ok(()),
        // Schon ungültig: Ziel erreicht.
        401 => Ok(()),
        s => {
            let body = http::body_limited(resp).await.unwrap_or_default();
            Err(anyhow!(tf!(NcRevokeFail, http::classify(StatusCode::from_u16(s).unwrap_or(StatusCode::BAD_REQUEST), &body))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(caldav_url("https://cloud.example.org/"), "https://cloud.example.org/remote.php/dav");
        assert_eq!(normalize_server("cloud.example.org", false).unwrap().as_str(), "https://cloud.example.org/");
        assert_eq!(normalize_server("https://x.org/nc/index.php/apps/calendar", false).unwrap().as_str(), "https://x.org/nc");
        assert_eq!(normalize_server("https://x.org/nc/remote.php/dav/", false).unwrap().as_str(), "https://x.org/nc");
        assert!(normalize_server("http://x.org", false).is_err());
    }
}
