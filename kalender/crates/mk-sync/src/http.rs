// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gemeinsamer HTTP-Client: nur TLS mit Zertifikatsprüfung, Zeitlimits,
//! Größenlimits für Antworten und exponentielles Backoff.

use mk_core::i18n::{Tx, tf};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};

/// Maximale Größe einer Serverantwort (Schutz vor Speicher-Überlauf).
pub const MAX_BODY: usize = 32 * 1024 * 1024;

pub const USER_AGENT: &str = concat!("SuiCalendar/", env!("CARGO_PKG_VERSION"));

/// Installiert den TLS-Anbieter (aws-lc-rs, mit Post-Quanten-Schlüsseltausch X25519MLKEM768) einmalig.
pub fn init_tls() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// Erzeugt einen HTTP-Client, der **keinen** Weiterleitungen folgt. `allow_http` nur für
/// ausdrücklich erlaubte Server (siehe [`http_allowed`]).
///
/// Weiterleitungen prüft der Aufrufer selbst: CalDAV bleibt beim gleichen Server (automatisches
/// Folgen würde PROPFIND/REPORT in GET umwandeln oder zu fremden Servern führen), Abonnements
/// nutzen [`get_following`], Google leitet nicht weiter.
pub fn client(allow_http: bool) -> Result<Client> {
    Ok(builder(allow_http).build()?)
}

fn builder(allow_http: bool) -> reqwest::ClientBuilder {
    init_tls();
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::none())
        .https_only(!allow_http)
}

/// Darf mit dem Server dieser Adresse unverschlüsselt gesprochen werden? Nur, wenn genau er in
/// `sync.http_erlauben` steht – als `host` (jeder Port) oder `host:port`.
pub fn http_allowed(settings: &mk_core::settings::Settings, raw: &str) -> bool {
    let Ok(u) = url::Url::parse(raw.trim()) else { return false };
    let Some(host) = u.host_str() else { return false };
    let with_port = format!("{host}:{}", u.port_or_known_default().unwrap_or(0));
    settings.sync.http_erlauben.iter().any(|e| e.eq_ignore_ascii_case(host) || e.eq_ignore_ascii_case(&with_port))
}

const MAX_REDIRECTS: usize = 5;

/// GET für Abonnements mit geprüften Weiterleitungen (höchstens 5).
///
/// Auf demselben Server wird normal gefolgt. Zu einem anderen Server nur über https und nur, wenn
/// er im Internet liegt: Der Anbieter eines Abonnements könnte die App sonst Adressen im Heimnetz
/// oder auf diesem Rechner abrufen lassen. Die geprüfte IP-Adresse wird für die Verbindung
/// festgehalten, damit der Name nicht nachträglich auf eine andere zeigen kann. Weder Referer noch
/// Zugangsdaten gehen mit.
pub async fn get_following(start: &url::Url, allow_http: bool, headers: &[(&str, String)]) -> Result<Response> {
    let mut url = start.clone();
    let mut client = client(allow_http)?;
    for _ in 0..=MAX_REDIRECTS {
        let resp = send(|| headers.iter().fold(client.get(url.clone()), |b, (k, v)| b.header(*k, v.as_str()))).await?;
        if !matches!(resp.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            return Ok(resp);
        }
        let next = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .and_then(|l| url.join(l).ok())
            .ok_or_else(|| anyhow!(Tx::RedirNoTarget.s()))?;
        if !next.username().is_empty() || next.password().is_some() {
            bail!(Tx::RedirCreds.s());
        }
        if next.origin() != url.origin() {
            client = foreign_client(&next, start).await?;
        }
        url = next;
    }
    bail!(Tx::RedirTooMany.s())
}

async fn foreign_client(next: &url::Url, start: &url::Url) -> Result<Client> {
    if next.scheme() != "https" {
        bail!(Tx::RedirPlain.s());
    }
    // Umstieg desselben Servers auf https: den hat der Nutzer selbst eingetragen.
    if next.host_str() == start.host_str() && next.port().is_none() {
        return client(false);
    }
    let port = next.port_or_known_default().unwrap_or(443);
    let private = |host: &str| anyhow!(tf!(RedirPrivate, host));
    match next.host() {
        Some(url::Host::Ipv4(ip)) if is_public(ip.into()) => client(false),
        Some(url::Host::Ipv6(ip)) if is_public(ip.into()) => client(false),
        Some(url::Host::Domain(d)) => {
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((d, port)).await.map_err(|_| anyhow!(tf!(RedirHost, d)))?.collect();
            if addrs.is_empty() || !addrs.iter().all(|a| is_public(a.ip())) {
                return Err(private(d));
            }
            Ok(builder(false).resolve_to_addrs(d, &addrs).build()?)
        }
        _ => Err(private(next.host_str().unwrap_or("?"))),
    }
}

/// Liegt die Adresse im öffentlichen Internet (nicht: dieser Rechner, Heimnetz, Sonderbereiche)?
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_documentation()
                || a == 0
                || a >= 224 // Multicast, reserviert, Broadcast
                || (a == 100 && (64..128).contains(&b)) // Anbieter-NAT
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            let v4_at = |i: usize| IpAddr::V4(Ipv4Addr::from((u32::from(s[i]) << 16) | u32::from(s[i + 1])));
            match s {
                [0, 0, 0, 0, 0, 0xffff, ..] | [0x64, 0xff9b, 0, 0, 0, 0, ..] => is_public(v4_at(6)), // eingebettetes IPv4
                [0x2002, ..] => is_public(v4_at(1)),                                                  // 6to4
                [0x2001, 0xdb8, ..] => false,
                _ => s[0] & 0xe000 == 0x2000, // nur global zugeteilte Adressen (2000::/3)
            }
        }
    }
}

/// Prüft eine URL vor der Verwendung: nur https (http nur, wenn erlaubt), keine Zugangsdaten in der URL.
pub fn check_url(raw: &str, allow_http: bool) -> Result<url::Url> {
    let raw_t = raw.trim();
    let lower = raw_t.to_ascii_lowercase();
    let fixed = if lower.starts_with("webcals://") {
        format!("https://{}", &raw_t[10..])
    } else if lower.starts_with("webcal://") {
        format!("https://{}", &raw_t[9..])
    } else {
        raw_t.to_string()
    };
    let u = url::Url::parse(&fixed).map_err(|_| anyhow!(tf!(UrlInvalid, raw)))?;
    match u.scheme() {
        "https" => {}
        "http" if allow_http => {}
        "http" => bail!(Tx::UrlPlain.s()),
        s => bail!(tf!(UrlScheme, s)),
    }
    if !u.username().is_empty() || u.password().is_some() {
        bail!(Tx::UrlCreds.s());
    }
    if u.host_str().is_none() {
        bail!(Tx::UrlNoHost.s());
    }
    Ok(u)
}

/// Liest den Antworttext mit Größenlimit.
pub async fn body_limited(mut resp: Response) -> Result<String> {
    if let Some(len) = resp.content_length()
        && len as usize > MAX_BODY {
            bail!(tf!(ReplyTooBigN, len));
        }
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if buf.len() + chunk.len() > MAX_BODY {
            bail!(Tx::ReplyTooBig.s());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Fehlerarten, die der Sync unterschiedlich behandelt.
#[derive(Debug)]
pub enum HttpError {
    Unauthorized,
    Forbidden,
    NotFound,
    PreconditionFailed,
    Gone,
    Status(u16, String),
}

impl std::error::Error for HttpError {}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str(Tx::Http401.s()),
            Self::Forbidden => f.write_str(Tx::Http403.s()),
            Self::NotFound => f.write_str(Tx::Http404.s()),
            Self::PreconditionFailed => f.write_str(Tx::Http412.s()),
            Self::Gone => f.write_str(Tx::Http410.s()),
            Self::Status(n, _) => f.write_str(&tf!(HttpOther, n)),
        }
    }
}

pub fn classify(status: StatusCode, body: &str) -> HttpError {
    match status.as_u16() {
        401 => HttpError::Unauthorized,
        403 => HttpError::Forbidden,
        404 => HttpError::NotFound,
        410 => HttpError::Gone,
        412 => HttpError::PreconditionFailed,
        s => HttpError::Status(s, body.chars().take(300).collect()),
    }
}

fn retryable(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// Sendet eine Anfrage mit Wiederholung bei 429/5xx/Netzfehlern (exponentielles Backoff, max. 4 Versuche).
/// 401 wird nie wiederholt (Brute-Force-Schutz von Nextcloud).
pub async fn send(make: impl Fn() -> RequestBuilder) -> Result<Response> {
    let mut delay = Duration::from_millis(500);
    for attempt in 0..4 {
        match make().send().await {
            Ok(r) if retryable(r.status()) && attempt < 3 => {
                let wait = r
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(|s| Duration::from_secs(s.min(60)))
                    .unwrap_or(delay);
                tokio::time::sleep(wait).await;
            }
            Ok(r) => return Ok(r),
            Err(e) if attempt < 3 && (e.is_connect() || e.is_timeout()) => {
                tokio::time::sleep(delay).await;
            }
            Err(e) => return Err(anyhow!(tf!(NetError, e.without_url()))),
        }
        delay *= 3;
    }
    Err(anyhow!(Tx::ServerUnreachable.s()))
}

/// Hilfsfunktion für eigene HTTP-Methoden (PROPFIND, REPORT, …).
pub fn method(name: &str) -> Method {
    Method::from_bytes(name.as_bytes()).expect("gültige Methode")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls() {
        assert!(check_url("https://cloud.example.org/remote.php/dav", false).is_ok());
        assert_eq!(check_url("webcal://example.org/x.ics", false).unwrap().scheme(), "https");
        assert!(check_url("http://example.org", false).is_err());
        assert!(check_url("http://192.168.1.2", true).is_ok());
        assert!(check_url("https://user:pw@example.org", false).is_err());
        assert!(check_url("file:///etc/passwd", true).is_err());
        assert!(check_url("kein url", false).is_err());
    }

    #[test]
    fn http_nur_fuer_eingetragene_server() {
        let mut s = mk_core::settings::Settings::default();
        assert!(!http_allowed(&s, "http://nas.local/dav"));
        s.sync.http_erlauben = vec!["nas.local".into(), "192.168.1.5:8080".into(), "[fd00::1]".into()];
        for ja in ["http://nas.local/dav", "http://NAS.local:81/", "http://192.168.1.5:8080/x", "http://[fd00::1]/"] {
            assert!(http_allowed(&s, ja), "{ja}");
        }
        for nein in ["http://192.168.1.5/x", "http://nas.local.example.org/", "http://andere.local/", "http://nas.local@example.org/", "nas.local", ""] {
            assert!(!http_allowed(&s, nein), "{nein}");
        }
    }

    #[test]
    fn oeffentliche_adressen() {
        for ja in ["1.1.1.1", "100.63.0.1", "172.32.0.1", "2a00:1450::1", "2606:4700::1111", "::ffff:8.8.8.8"] {
            assert!(is_public(ja.parse().unwrap()), "{ja}");
        }
        for nein in [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "255.255.255.255", "224.0.0.1", "::1", "::", "fe80::1", "fd00::1",
            "ff02::1", "::ffff:127.0.0.1", "::127.0.0.1", "64:ff9b::a00:1", "2002:7f00:1::", "2001:db8::1",
        ] {
            assert!(!is_public(nein.parse().unwrap()), "{nein}");
        }
    }
}
