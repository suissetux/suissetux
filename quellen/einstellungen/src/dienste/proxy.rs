// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Proxy: einmal eingestellt, gilt er für KDE-Programme (`kioslaverc`) und für alles, was sich an GNOME hält (Firefox, Thunderbird, GTK, Portal)
use super::*;
const DATEI: &str = "kioslaverc"; const GRUPPE: &str = "Proxy Settings"; const G: &str = "org.gnome.system.proxy";
/// Der eigene PC geht nie über den Proxy
const EIGEN: [&str; 3] = ["localhost", "127.0.0.0/8", "::1"];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Art { #[default] Kein, /// Adresse einer PAC-Datei
    Pac, Hand, /// Von einem anderen Programm so eingestellt (WPAD oder Umgebungsvariablen)
    Anders }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proxy { pub art: Art, pub pac: String, /// Rechner und Port für Webseiten; `https` und `socks` leer: nicht benutzt
    pub http: (String, String), pub https: (String, String), pub socks: (String, String), pub ausser: String }
/// `http://proxy.firma.ch 8080` oder `proxy.firma.ch:8080` → Rechner und Port
fn zerlegen(s: &str) -> (String, String) {
    let s = s.trim(); let s = s.split_once("://").map_or(s, |x| x.1).trim_end_matches('/'); if s.is_empty() { return Default::default() }
    match s.rsplit_once([' ', ':']) { Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && (!h.contains(':') || h.ends_with(']')) => (h.trim().into(), p.into()), _ => (s.into(), String::new()) }
}
fn ausnahmen(s: &str) -> Vec<String> { s.split([',', ';', ' ', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect() }
fn aus(l: impl Fn(&str) -> Option<String>) -> Proxy {
    let w = |k| zerlegen(&l(k).unwrap_or_default());
    Proxy { art: match l("ProxyType").as_deref().map(str::trim) { None | Some("" | "0") => Art::Kein, Some("1") => Art::Hand, Some("2") => Art::Pac, _ => Art::Anders }, pac: l("Proxy Config Script").unwrap_or_default().trim().into(), http: w("httpProxy"), https: w("httpsProxy"), socks: w("socksProxy"), ausser: ausnahmen(&l("NoProxyFor").unwrap_or_default()).into_iter().filter(|a| !EIGEN.contains(&a.as_str())).collect::<Vec<_>>().join(", ") }
}
pub fn lesen() -> Proxy { aus(|k| kde_lesen(DATEI, GRUPPE, k)) }
/// Rechnername oder Adresse, ohne `http://` davor und ohne Port dahinter
fn rechner(s: &str) -> bool { s.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok() || s.len() < 254 && s.split('.').all(|x| !x.is_empty() && x.len() < 64 && !x.starts_with('-') && x.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')) }
/// Eingaben prüfen und in Ordnung bringen
pub fn pruefen(p: &Proxy) -> Result<Proxy, &'static str> {
    let mut p = p.clone(); p.pac = p.pac.trim().into();
    match p.art { Art::Pac => { if p.pac.starts_with('/') { p.pac.insert_str(0, "file://") }
    if !["http://", "https://", "file:///"].iter().any(|a| p.pac.strip_prefix(a).is_some_and(|r| !r.is_empty())) || p.pac.contains(char::is_whitespace) { return Err("Adresse bitte so eingeben: http://proxy.firma.ch/proxy.pac") } }
        Art::Hand => { for x in [&mut p.http, &mut p.https, &mut p.socks] { let ganz = if x.1.trim().is_empty() { x.0.trim().to_string() } else { let (h, _) = zerlegen(&x.0); format!("{h} {}", x.1.trim()) }; *x = zerlegen(&ganz); if x.0.is_empty() { *x = Default::default(); continue }
                if !rechner(&x.0) { return Err("Proxy bitte so eingeben: proxy.firma.ch") }
                if !x.1.parse::<u16>().is_ok_and(|n| n > 0) { return Err("Bitte den Port des Proxys eingeben, zum Beispiel 8080") } }
            if [&p.http, &p.https, &p.socks].iter().all(|x| x.0.is_empty()) { return Err("Bitte mindestens einen Proxy eingeben") } }
        _ => {} }
    p.ausser = ausnahmen(&p.ausser).join(", "); if p.ausser.contains(['\'', '"', '[', ']', '\\']) { return Err("Ausnahmen bitte so eingeben: intranet.firma.ch, 192.168.0.0/16") } Ok(p)
}
/// Zeilen für `kioslaverc`
fn fuer_kde(p: &Proxy) -> Vec<(&'static str, String)> {
    let z = |s: &str, x: &(String, String)| if x.0.is_empty() { String::new() } else { format!("{s}://{} {}", x.0, x.1) }; let ohne = |v: Vec<String>| v.join(",");
    let mut v = vec![("ProxyType", match p.art { Art::Kein | Art::Anders => "0", Art::Hand => "1", Art::Pac => "2" }.to_string())];
    match p.art { Art::Pac => v.push(("Proxy Config Script", p.pac.clone())), Art::Hand => v.extend([("httpProxy", z("http", &p.http)), ("httpsProxy", z("http", &p.https)), ("ftpProxy", z("http", &p.http)), ("socksProxy", z("socks", &p.socks)), ("NoProxyFor", ohne(EIGEN.map(str::to_string).into_iter().chain(ausnahmen(&p.ausser)).collect())), ("ReversedException", "false".into())]), _ => {} } v
}
/// Aufrufe für GNOME: (Schema, Schlüssel, Wert)
fn fuer_gnome(p: &Proxy) -> Vec<(String, &'static str, String)> {
    let z = |s: &str| format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")); let mut v = vec![]; match p.art { Art::Pac => v.push((G.to_string(), "autoconfig-url", z(&p.pac))), Art::Hand => { for (n, x) in [("http", &p.http), ("https", &p.https), ("socks", &p.socks)] { v.push((format!("{G}.{n}"), "host", z(&x.0))); v.push((format!("{G}.{n}"), "port", if x.0.is_empty() { "0".into() } else { x.1.clone() })) }
        v.push((G.to_string(), "ignore-hosts", format!("[{}]", EIGEN.map(str::to_string).into_iter().chain(ausnahmen(&p.ausser)).map(|a| format!("'{a}'")).collect::<Vec<_>>().join(", ")))) } _ => {} }
    // Die Art zuletzt: So gilt nie ein halb geschriebener Stand
    v.push((G.to_string(), "mode", match p.art { Art::Pac => "auto", Art::Hand => "manual", _ => "none" }.into())); v
}
pub async fn setzen(p: &Proxy) -> Result<(), Fehler> {
    let v = fuer_kde(p); kde(DATEI, &v.iter().map(|(k, w)| (GRUPPE, *k, w.as_str())).collect::<Vec<_>>()).await?;
    // Laufende KDE-Programme lesen erst nach diesem Ruf neu
    let _ = sitzung().await?.emit_signal(None::<&str>, "/KIO/Scheduler", "org.kde.KIO.Scheduler", "reparseSlaveConfiguration", &("",)).await;
    for (s, k, w) in fuer_gnome(p) { laufen(&["gsettings", "set", &s, k, &w]).await?; } Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hand(h: (&str, &str), s: (&str, &str), a: &str) -> Proxy { Proxy { art: Art::Hand, http: (h.0.into(), h.1.into()), https: (h.0.into(), h.1.into()), socks: (s.0.into(), s.1.into()), ausser: a.into(), ..Default::default() } }
    #[test] fn hin_und_zurueck() {
        for p in [hand(("proxy.firma.ch", "8080"), ("", ""), "intranet.firma.ch, 192.168.0.0/16"), hand(("10.0.0.1", "3128"), ("10.0.0.2", "1080"), ""), Proxy::default(), Proxy { art: Art::Pac, pac: "http://proxy.firma.ch/proxy.pac".into(), ..Default::default() }] {
            let p = pruefen(&p).unwrap(); let v = fuer_kde(&p); let q = aus(|k| v.iter().find(|x| x.0 == k).map(|x| x.1.clone())); assert_eq!(p, q); }
        assert_eq!(fuer_kde(&hand(("p", "1"), ("", ""), ""))[1].1, "http://p 1"); assert_eq!(aus(|_| None), Proxy::default()); assert_eq!(aus(|k| (k == "ProxyType").then(|| "3".into())).art, Art::Anders);
    }
    #[test] fn eingaben() {
        let p = pruefen(&hand(("http://proxy.firma.ch:8080/", ""), ("", ""), " a.ch ; b.ch")).unwrap(); assert_eq!((p.http.0.as_str(), p.http.1.as_str(), p.ausser.as_str()), ("proxy.firma.ch", "8080", "a.ch, b.ch")); assert_eq!(pruefen(&hand(("http://proxy.firma.ch:8080", "3128"), ("", ""), "")).unwrap().http.1, "3128");
        for q in [hand(("", ""), ("", ""), ""), hand(("proxy", ""), ("", ""), ""), hand(("pro xy", "80"), ("", ""), ""), hand(("proxy", "99999"), ("", ""), ""), hand(("proxy", "80"), ("", ""), "a'b")] { assert!(pruefen(&q).is_err(), "{q:?}") }
        for (u, gut) in [("http://x/p.pac", true), ("/home/a/p.pac", true), ("", false), ("x.pac", false), ("http://", false)] { assert_eq!(pruefen(&Proxy { art: Art::Pac, pac: u.into(), ..Default::default() }).is_ok(), gut, "{u}") }
    }
    #[test] fn gnome_bekommt_dasselbe() { let v = fuer_gnome(&hand(("p.ch", "80"), ("", ""), "x.ch")); assert_eq!(v.last().unwrap().2, "manual"); assert!(v.iter().any(|x| x.0 == "org.gnome.system.proxy.http" && x.1 == "port" && x.2 == "80") && v.iter().any(|x| x.2 == "['localhost', '127.0.0.0/8', '::1', 'x.ch']")); assert_eq!(fuer_gnome(&Proxy::default()), [(G.to_string(), "mode", "none".to_string())]) }
}
