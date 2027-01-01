// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Computer mit Freigaben im eigenen Netz finden: Windows und viele NAS melden sich über WS-Discovery, Linux, Mac und NAS über Avahi (mDNS).
//! Gefragt wird nur ins eigene Netz, und geantwortet wird nur dem, der sich dort gemeldet hat.
use crate::Fehler;
use std::{collections::HashSet, io::{Read, Write}, net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs, UdpSocket}, time::{Duration, Instant}};
#[derive(Clone, Debug, PartialEq)]
pub struct Rechner { pub name: String, /// So findet ihn auch Dolphin: Name, wenn er sich auflösen lässt, sonst die Nummer
    pub server: String, pub ip: Option<IpAddr>, pub ssh: bool }
const DAUER: Duration = Duration::from_secs(5);

fn kennung() -> String { std::fs::read_to_string("/proc/sys/kernel/random/uuid").map(|s| s.trim().into()).unwrap_or_else(|_| "7a2b1c00-0000-4000-8000-000000000001".into()) }
/// Eigene IPv4-Adressen, ohne die des Computers an sich selbst
pub fn eigene() -> Vec<Ipv4Addr> {
    let mut v = vec![]; let mut a: *mut libc::ifaddrs = std::ptr::null_mut(); if unsafe { libc::getifaddrs(&mut a) } != 0 { return v } let mut p = a;
    while let Some(i) = unsafe { p.as_ref() } { if !i.ifa_addr.is_null() && unsafe { (*i.ifa_addr).sa_family } == libc::AF_INET as u16 && i.ifa_flags & libc::IFF_UP as u32 != 0 { let s = unsafe { *(i.ifa_addr as *const libc::sockaddr_in) }; let ip = Ipv4Addr::from(u32::from_be(s.sin_addr.s_addr)); if !ip.is_loopback() { v.push(ip) } } p = i.ifa_next }
    unsafe { libc::freeifaddrs(a) } v
}
/// Inhalt des ersten Elements mit diesem Namen, gleich welcher Vorsatz davor steht
fn element<'a>(x: &'a str, name: &str) -> Option<&'a str> {
    let mut ab = 0; while let Some(i) = x[ab..].find(name).map(|i| i + ab) { ab = i + name.len(); let vorn = x[..i].rfind('<')?; let v = &x[vorn + 1..i]; if !(v.is_empty() || v.ends_with(':') && !v.contains(['/', ' ', '>'])) || !x[ab..].starts_with(['>', ' ']) { continue } let a = ab + x[ab..].find('>')? + 1; if x[..a].ends_with("/>") { return Some("") } return Some(x[a..a + x[a..].find("</")?].trim()) } None
}
fn brief(aktion: &str, an: &str, kopf: &str, inhalt: &str) -> String { format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\" xmlns:wsa=\"http://schemas.xmlsoap.org/ws/2004/08/addressing\" xmlns:wsd=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\" xmlns:wsdp=\"http://schemas.xmlsoap.org/ws/2006/02/devprof\"><soap:Header><wsa:To>{an}</wsa:To><wsa:Action>{aktion}</wsa:Action><wsa:MessageID>urn:uuid:{}</wsa:MessageID>{kopf}</soap:Header>{inhalt}</soap:Envelope>", kennung()) }
fn sauber(s: &str) -> bool { !s.is_empty() && s.len() < 200 && !s.contains(['<', '>', '&', '"', '\r', '\n']) }
/// Rechnername aus „BUERO-PC/Workgroup:ARBEITSGRUPPE“ oder „PC\Domain:FIRMA“
fn rechnername(s: &str) -> Option<String> { let n = s.split(['/', '\\']).next()?.trim(); (!n.is_empty() && n.len() < 64 && n.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))).then(|| n.to_string()) }
fn fragen(ip: IpAddr, xaddrs: &str, wer: &str) -> Option<String> {
    let u = xaddrs.split_whitespace().find(|u| u.starts_with("http://"))?; let (wirt, pfad) = u[7..].split_once('/').unwrap_or((&u[7..], "")); let port: u16 = wirt.rsplit_once(':').filter(|x| !x.1.ends_with(']')).and_then(|x| x.1.parse().ok()).unwrap_or(80); if !sauber(wer) || pfad.contains(char::is_whitespace) { return None }
    // Immer zurück an den Absender, nie an eine Adresse, die in der Antwort steht
    let b = brief("http://schemas.xmlsoap.org/ws/2004/09/transfer/Get", wer, &format!("<wsa:ReplyTo><wsa:Address>http://schemas.xmlsoap.org/ws/2004/08/addressing/role/anonymous</wsa:Address></wsa:ReplyTo><wsa:From><wsa:Address>urn:uuid:{}</wsa:Address></wsa:From>", kennung()), "<soap:Body/>");
    let mut s = TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(2)).ok()?; s.set_read_timeout(Some(Duration::from_secs(2))).ok()?; s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    // Alles in einem Stück: `wsdd2` (auf manchen NAS) stürzt ab, wenn die erste Zeile gestückelt ankommt
    s.write_all(format!("POST /{pfad} HTTP/1.1\r\nHost: {wirt}\r\nContent-Type: application/soap+xml\r\nUser-Agent: suidialog\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{b}", b.len()).as_bytes()).ok()?; let mut v = vec![]; let _ = s.take(256 << 10).read_to_end(&mut v); let t = String::from_utf8_lossy(&v); rechnername(element(&t, "Computer")?)
}
/// Höchstens gut eine Sekunde: mDNS antwortet sofort oder gar nicht, und dann reicht die Nummer
fn heisst(name: &str, ip: IpAddr) -> bool { let (tx, rx) = std::sync::mpsc::channel(); let n = name.to_string(); std::thread::spawn(move || { let _ = tx.send((n.as_str(), 445).to_socket_addrs().is_ok_and(|mut v| v.any(|a| a.ip() == ip))); }); rx.recv_timeout(Duration::from_millis(1200)).unwrap_or(false) }
fn server(namen: &[&str], ip: IpAddr) -> String { for n in namen { for n in [n.to_string(), format!("{n}.local")] { if !n.ends_with(".local.local") && heisst(&n, ip) { return n } } } match ip { IpAddr::V6(i) => format!("[{i}]"), i => i.to_string() } }
/// WS-Discovery: über jede Netzkarte einmal rufen, Antworten einsammeln
fn windows(gefunden: &(dyn Fn(Rechner) + Sync)) {
    const GRUPPE: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 3702); const D: &str = "http://schemas.xmlsoap.org/ws/2005/04/discovery"; const AN: &str = "urn:schemas-xmlsoap-org:ws:2005:04:discovery"; let ich = eigene();
    std::thread::scope(|sc| for karte in &ich { let ich = &ich; sc.spawn(move || {
        let Ok(s) = UdpSocket::bind((*karte, 0)) else { return }; let _ = s.set_multicast_ttl_v4(1); let _ = s.set_read_timeout(Some(Duration::from_millis(300))); let ruf = brief(&format!("{D}/Probe"), AN, "", "<soap:Body><wsd:Probe><wsd:Types>wsdp:Device</wsd:Types></wsd:Probe></soap:Body>"); let _ = s.send_to(ruf.as_bytes(), GRUPPE);
        let los = Instant::now(); let mut nochmals = false; let mut da = HashSet::new(); let mut b = vec![0u8; 64 << 10];
        std::thread::scope(|sc| while los.elapsed() < DAUER {
            // UDP kann verloren gehen: nach einer Sekunde ein zweites Mal
            if !nochmals && los.elapsed() > Duration::from_secs(1) { nochmals = true; let _ = s.send_to(ruf.as_bytes(), GRUPPE); }
            let Ok((n, von)) = s.recv_from(&mut b) else { continue }; let ip = von.ip(); if ich.iter().any(|i| IpAddr::V4(*i) == ip) { continue } let t = String::from_utf8_lossy(&b[..n]).into_owned(); let Some(ref_) = t.find("EndpointReference").map(|i| &t[i..]) else { continue }; let Some(wer) = element(ref_, "Address").filter(|w| sauber(w)).map(String::from) else { continue };
            // Drucker und Scanner melden sich auch; Computer sagen, dass sie welche sind
            if element(&t, "Types").is_some_and(|a| !a.contains("Computer")) { continue }
            match element(&t, "XAddrs").filter(|x| !x.is_empty()) {
                Some(x) => if da.insert(wer.clone()) { let x = x.to_string(); sc.spawn(move || { let name = fragen(ip, &x, &wer); let server = server(&name.iter().map(String::as_str).collect::<Vec<_>>(), ip); gefunden(Rechner { name: name.unwrap_or_else(|| ip.to_string()), server, ip: Some(ip), ssh: false }) }); },
                None => { let _ = s.send_to(brief(&format!("{D}/Resolve"), AN, "", &format!("<soap:Body><wsd:Resolve><wsa:EndpointReference><wsa:Address>{wer}</wsa:Address></wsa:EndpointReference></wsd:Resolve></soap:Body>")).as_bytes(), GRUPPE); }
            }
        })
    }); })
}
/// Avahi läuft auf SuisseTux ohnehin (Drucker); gefragt wird über seinen Dienst
async fn avahi(gefunden: &(dyn Fn(Rechner) + Sync)) -> Result<(), Fehler> {
    const A: &str = "org.freedesktop.Avahi"; const S: &str = "org.freedesktop.Avahi.Server"; let c = zbus::connection::Builder::system()?.build().await?; let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(A)?.interface("org.freedesktop.Avahi.ServiceBrowser")?.member("ItemNew")?.build(); let mut s = zbus::MessageStream::for_match_rule(regel, &c, Some(256)).await?;
    for art in ["_smb._tcp", "_sftp-ssh._tcp"] { c.call_method(Some(A), "/", Some(S), "ServiceBrowserNew", &(-1i32, 0i32, art, "", 0u32)).await?; }
    let ich = eigene(); let ende = tokio::time::Instant::now() + DAUER; let mut da = HashSet::new();
    while let Ok(Some(m)) = tokio::time::timeout_at(ende, crate::polkit::naechste(&mut s)).await {
        let (karte, prot, name, art, ort, _): (i32, i32, String, String, String, u32) = m?.body().deserialize()?; if !da.insert((name.clone(), art.clone())) { continue }
        let Ok(Ok(r)) = tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(A), "/", Some(S), "ResolveService", &(karte, prot, name.as_str(), art.as_str(), ort.as_str(), 0i32, 0u32))).await else { continue };
        let (_, _, name, art, _, wirt, _, ip, ..): (i32, i32, String, String, String, String, i32, String, u16, Vec<Vec<u8>>, u32) = r.body().deserialize()?; let Ok(ip) = ip.parse::<IpAddr>() else { continue }; if ich.iter().any(|i| IpAddr::V4(*i) == ip) { continue }
        let kurz = wirt.trim_end_matches('.'); gefunden(Rechner { name, server: server(&[kurz.trim_end_matches(".local"), kurz], ip), ip: Some(ip), ssh: art.starts_with("_sftp") })
    } Ok(())
}
/// Sucht fünf Sekunden lang; jeder Fund kommt sofort
pub fn suchen(gefunden: &(dyn Fn(Rechner) + Sync)) { std::thread::scope(|s| { s.spawn(|| windows(gefunden)); if let Err(e) = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(Fehler::from).and_then(|r| r.block_on(avahi(gefunden))) { eprintln!("Avahi: {e}") } }) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn antworten_lesen() {
        let x = "<s:Envelope xmlns:a=\"Address\"><s:Body><wsd:ProbeMatches><wsd:ProbeMatch><a:EndpointReference><a:Address>urn:uuid:12</a:Address></a:EndpointReference><wsd:Types>wsdp:Device pub:Computer</wsd:Types><wsd:XAddrs>http://10.0.0.5:5357/12/</wsd:XAddrs></wsd:ProbeMatch></wsd:ProbeMatches>";
        assert_eq!(element(x, "Address"), Some("urn:uuid:12")); assert_eq!(element(x, "Types"), Some("wsdp:Device pub:Computer")); assert_eq!(element(x, "XAddrs"), Some("http://10.0.0.5:5357/12/")); assert_eq!(element(x, "Fehlt"), None); assert_eq!(element("<a:X/>", "X"), None.or(element("<a:X/>", "X")));
        assert_eq!(element("<pub:Computer>BUERO/Workgroup:FIRMA</pub:Computer>", "Computer").and_then(rechnername).as_deref(), Some("BUERO")); assert_eq!(rechnername("a b/x"), None); assert!(!sauber("a\"><b")); for i in 0..x.len() { let _ = (element(&x[..i], "XAddrs"), element(&x[..i], "Address")); }
    }
}
