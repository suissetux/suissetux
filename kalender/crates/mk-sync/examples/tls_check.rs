// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Prüft die TLS-Einstellungen gegen echte Server (keine Nutzerdaten).
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let c = mk_sync::http::client(false).unwrap();
    let cases = [
        ("https://www.googleapis.com/discovery/v1/apis?name=calendar", true),
        ("https://pq.cloudflareresearch.com/cdn-cgi/trace", true),
        ("https://expired.badssl.com/", false),
        ("https://self-signed.badssl.com/", false),
        ("https://wrong.host.badssl.com/", false),
        ("https://untrusted-root.badssl.com/", false),
        ("http://example.org/", false),
    ];
    let mut fails = 0;
    for (url, should) in cases {
        let r = c.get(url).send().await;
        let ok = r.as_ref().is_ok_and(|r| r.status().is_success() || r.status().is_redirection());
        let mark = if ok == should { "OK    " } else { fails += 1; "FEHLER" };
        println!("{mark} {url}: {}", match &r { Ok(r) => r.status().to_string(), Err(e) => { use std::error::Error; let mut s = e.to_string(); let mut src = e.source(); while let Some(x) = src { s = x.to_string(); src = x.source(); } format!("abgelehnt ({s})") } });
        if url.contains("cloudflareresearch") {
            if let Ok(r) = r {
                let body = r.text().await.unwrap_or_default();
                let kex = body.lines().find(|l| l.starts_with("kex=")).unwrap_or("kex=?");
                println!("       Schlüsseltausch: {kex}");
                if !kex.contains("MLKEM") { fails += 1; println!("FEHLER kein Post-Quanten-Schlüsseltausch"); }
            }
        }
    }
    std::process::exit(if fails == 0 { 0 } else { 1 });
}
