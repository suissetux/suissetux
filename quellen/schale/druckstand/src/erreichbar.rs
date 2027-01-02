// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ist der Drucker eingeschaltet und verbunden?
use std::{collections::HashMap, net::{IpAddr, SocketAddr}, path::Path, sync::{Mutex, OnceLock}, time::{Duration, Instant}};

/// Wo der Drucker zu finden ist
#[derive(Clone, Debug, PartialEq)]
pub enum Weg { Usb { modell: String, nummer: String }, /// Name, Art und Bereich, wie er sich im Netz ankündigt
    Dienst { name: String, art: String }, Netz { server: String, tor: u16 }, /// Ausgabe in eine Datei und anderes ohne Gerät
    Unbekannt }
fn klar(s: &str) -> String {
    let b = s.as_bytes(); let (mut v, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() { if b[i] == b'%' && let Some(n) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into_owned()
}
fn wert(frage: &str, k: &str) -> String { frage.split('&').find_map(|t| t.split_once('=').filter(|x| x.0 == k)).map(|x| klar(x.1)).unwrap_or_default() }
fn dienst(server: &str) -> Option<Weg> { let s = server.rsplit_once(':').filter(|(_, t)| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).map_or(server, |x| x.0); let s = klar(s.trim_end_matches('.')); let i = s.find("._")?; let (name, art) = s.split_at(i); let art = art[1..].trim_end_matches(".local"); (art.ends_with("._tcp") || art.ends_with("._udp")).then(|| Weg::Dienst { name: name.into(), art: art.into() }) }
pub fn weg(adresse: &str) -> Weg {
    let Some((schema, rest)) = adresse.split_once(':') else { return Weg::Unbekannt }; let schema = schema.to_ascii_lowercase(); let (pfad, frage) = rest.split_once('?').unwrap_or((rest, "")); let netz = |server: &str, tor| if server.is_empty() { Weg::Unbekannt } else { Weg::Netz { server: server.into(), tor } };
    // Treiber von HP: „hp:/usb/Modell?serial=…“, „hp:/net/Modell?ip=…“
    if schema == "hp" || schema == "hpfax" { let modell = klar(pfad.rsplit('/').next().unwrap_or("")); if pfad.starts_with("/usb/") { return Weg::Usb { modell, nummer: wert(frage, "serial") } } let s = [wert(frage, "ip"), wert(frage, "hostname")].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| { let z = wert(frage, "zc"); if z.is_empty() { z } else { format!("{z}.local") } }); return netz(&s, 9100) }
    let Some(r) = pfad.strip_prefix("//") else { return Weg::Unbekannt }; let (server, rest) = r.split_once('/').unwrap_or((r, "")); let server = server.rsplit('@').next().unwrap_or(server);
    let tor = match schema.as_str() { "usb" => return Weg::Usb { modell: klar(rest), nummer: wert(frage, "serial") }, "dnssd" => return dienst(server).unwrap_or(Weg::Unbekannt), "ipp" | "ipps" => 631, "http" => 80, "https" => 443, "socket" => 9100, "lpd" => 515, "smb" => 445, _ => return Weg::Unbekannt };
    if let Some(d) = dienst(server) { return d } if let Some(s) = server.strip_prefix('[') { let (s, t) = s.split_once(']').unwrap_or((s, "")); return netz(&klar(s), t.trim_start_matches(':').parse().unwrap_or(tor)) }
    let (s, t) = server.rsplit_once(':').map_or((server, tor), |(s, t)| (s, t.parse().unwrap_or(tor))); netz(&klar(s), t)
}
/// `Some(false)`: nicht verbunden. `None`: lässt sich nicht feststellen, dann gilt er als vorhanden
pub async fn erreichbar(adresse: &str) -> Option<bool> {
    match weg(adresse) {
        Weg::Unbekannt => None, Weg::Usb { modell, nummer } => am_usb(Path::new("/sys/bus/usb/devices"), &modell, &nummer),
        w => { let mut l = tokio::task::JoinSet::new(); for a in orte(&w).await { l.spawn(antwortet(a, false)); } while let Some(r) = l.join_next().await { if r.is_ok_and(|r| r != Antwort::Keine) { return Some(true) } } Some(false) }
    }
}
/// Höchstens drei Adressen zu einem Rechnernamen. Eine Suche läuft auch nach der Frist zu Ende; darum sind es nie mehr als vier zugleich, sonst blieben für alles andere keine Hintergrundfäden.
/// Namen auf „.local“ beantwortet Avahi über den Bus. Das lässt sich jederzeit abbrechen; die Suche des Systems hält dagegen ihren Faden fünf Sekunden fest, wenn niemand antwortet, und ein Programm, das sich schliessen will, müsste darauf warten.
async fn namen(server: &str, tor: u16, frist: Duration) -> Vec<SocketAddr> {
    if let Ok(a) = server.parse::<IpAddr>() { return vec![SocketAddr::new(a, tor)] }
    if server.trim_end_matches('.').to_ascii_lowercase().ends_with(".local") && let Some(v) = tokio::time::timeout(frist, avahi(server.trim_end_matches('.'))).await.unwrap_or(Some(vec![])) { return v.into_iter().map(|a| SocketAddr::new(a, tor)).collect() }
    static PLATZ: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4); let s = server.to_string();
    tokio::time::timeout(frist, async { let platz = PLATZ.acquire().await.ok()?; tokio::spawn(async move { let _platz = platz; tokio::net::lookup_host((s.as_str(), tor)).await.map(|v| v.take(3).collect::<Vec<_>>()).ok() }).await.ok().flatten() }).await.ok().flatten().unwrap_or_default()
}
/// `None`: Avahi läuft nicht, dann bleibt nur die Suche des Systems. Die Antwort auf IPv4 genügt; IPv6 zählt nur, wenn es keine gibt
async fn avahi(name: &str) -> Option<Vec<IpAddr>> {
    type Antwort = (i32, i32, String, i32, String, u32); let c = zbus::Connection::system().await.ok()?;
    let frage = async |art: i32| match c.call_method(Some("org.freedesktop.Avahi"), "/", Some("org.freedesktop.Avahi.Server"), "ResolveHostName", &(-1i32, art, name, art, 0u32)).await {
        Ok(a) => Some(a.body().deserialize::<Antwort>().ok().and_then(|a| a.4.parse::<IpAddr>().ok())), Err(zbus::Error::MethodError(n, ..)) if n.as_str().starts_with("org.freedesktop.Avahi.") => Some(None), Err(_) => None };
    let (v4, v6) = (frage(0), frage(1)); tokio::pin!(v4, v6);
    // Die meisten antworten nur auf eines von beiden: Der Erste mit einer Adresse gewinnt
    let (erste, rest) = tokio::select! { a = &mut v4 => (a?, 6), a = &mut v6 => (a?, 4) }; if let Some(a) = erste && (rest == 6 || !a.is_ipv6()) { return Some(vec![a]) }
    let zweite = if rest == 6 { v6.await? } else { tokio::time::timeout(Duration::from_millis(600), v4).await.ok().flatten().flatten() }; Some([zweite, erste].into_iter().flatten().collect())
}
/// Adressen eines Netzdruckers. Kündigt er sich nicht mehr an, kommt nach zwei Sekunden eine leere Liste
async fn orte(w: &Weg) -> Vec<SocketAddr> {
    match w {
        Weg::Dienst { name, art } => { let (v4, v6) = tokio::join!(angekuendigt(name, art, 0), angekuendigt(name, art, 1)); [v4, v6].into_iter().flatten().map(|(a, t)| SocketAddr::new(a, t)).collect() }
        Weg::Netz { server, tor } => namen(server, *tor, Duration::from_secs(2)).await, _ => vec![],
    }
}

/// Adressen im Netz zu einer Druckeradresse; am Kabel keine
pub(crate) async fn orte_von(adresse: &str) -> Vec<IpAddr> { orte(&weg(adresse)).await.into_iter().map(|a| a.ip()).collect() }

/// Wo der Drucker selbst Auskunft gibt. Fast jeder tut das auf Anschluss 631, auch wenn auf einem anderen Weg gedruckt wird.
pub(crate) async fn auskunft(adresse: &str) -> Option<SocketAddr> {
    match weg(adresse) {
        Weg::Dienst { name, art } => { let (a, t) = match angekuendigt(&name, &art, 0).await { Some(x) => x, None => angekuendigt(&name, &art, 1).await? }; Some(SocketAddr::new(a, if art == "_ipp._tcp" { t } else { 631 })) }
        Weg::Netz { server, tor } => { let tor = if adresse.starts_with("ipp:") { tor } else if adresse.starts_with("smb:") { return None } else { 631 }; namen(&server, tor, Duration::from_secs(4)).await.into_iter().next() }
        _ => None,
    }
}

// ------------------------------------------------------------------ USB
pub(crate) fn schlicht(s: &str) -> String { s.to_lowercase().replace("series", "").chars().filter(|c| c.is_alphanumeric()).collect() }
/// Gleiche Seriennummer oder, wenn der Drucker am USB eine andere nennt als im Treiber, gleiches Modell
fn am_usb(ordner: &Path, modell: &str, nummer: &str) -> Option<bool> {
    let lies = |p: &Path, n: &str| std::fs::read_to_string(p.join(n)).map(|t| t.trim().to_string()).unwrap_or_default(); let m = schlicht(modell); let geraete: Vec<_> = std::fs::read_dir(ordner).ok()?.flatten().map(|e| e.path()).collect();
    Some(geraete.iter().filter(|p| p.join("idVendor").exists()).any(|p| {
        if !nummer.is_empty() && lies(p, "serial").eq_ignore_ascii_case(nummer) { return true }
        let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned() + ":"; let druckt = geraete.iter().any(|q| q.file_name().is_some_and(|x| x.to_string_lossy().starts_with(&n)) && lies(q, "bInterfaceClass") == "07");
        let g = schlicht(&lies(p, "product")); druckt && !m.is_empty() && g.len() > 2 && (g.contains(&m) || m.contains(&g))
    }))
}

// ------------------------------------------------------------------ Netz
/// Adresse eines Druckers, der sich im Netz selbst ankündigt (Avahi); `art_ip`: 0 = IPv4, 1 = IPv6
async fn angekuendigt(name: &str, art: &str, art_ip: i32) -> Option<(IpAddr, u16)> {
    type Antwort = (i32, i32, String, String, String, String, i32, String, u16, Vec<Vec<u8>>, u32);
    let lauf = async { let c = zbus::Connection::system().await.ok()?; let a = c.call_method(Some("org.freedesktop.Avahi"), "/", Some("org.freedesktop.Avahi.Server"), "ResolveService", &(-1i32, art_ip, name, art, "local", art_ip, 0u32)).await.ok()?; let a: Antwort = a.body().deserialize().ok()?; Some((a.7.parse().ok()?, a.8)) };
    tokio::time::timeout(Duration::from_secs(2), lauf).await.ok()?
}
/// „Abgelehnt“ heisst: Das Gerät ist da, nimmt aber gerade nichts an. Auf diesem PC selbst (Drucker am USB über `ipp-usb`) heisst es, dass er fehlt.
async fn anschluss(a: SocketAddr, frist: Duration) -> bool { match tokio::time::timeout(frist, tokio::net::TcpStream::connect(a)).await { Ok(Ok(_)) => true, Ok(Err(e)) => e.kind() == std::io::ErrorKind::ConnectionRefused && !a.ip().is_loopback(), Err(_) => false } }
async fn pingen(a: IpAddr) -> bool { !a.is_loopback() && tokio::task::spawn_blocking(move || ping(a)).await.unwrap_or(false) }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Antwort { Keine, Ping, /** Nur der Anschluss selbst antwortet */ Anschluss }
/// Zuerst ein Ping: Darauf antwortet auch ein schlafender Drucker, ohne aufzuwachen. Erst wenn nichts kommt, zusätzlich der Anschluss selbst.
/// Wer gar nicht antwortet, steht nach gut zwei Sekunden fest. `stumm`: Von diesem ist bekannt, dass er auf Pings nie antwortet.
async fn antwortet(a: SocketAddr, stumm: bool) -> Antwort {
    if a.ip().is_loopback() { return if anschluss(a, Duration::from_millis(1000)).await { Antwort::Anschluss } else { Antwort::Keine } } if !stumm && pingen(a.ip()).await { return Antwort::Ping }
    let p = async { pingen(a.ip()).await || pingen(a.ip()).await }; let n = async { anschluss(a, Duration::from_millis(1000)).await || stumm && anschluss(a, Duration::from_millis(1000)).await }; tokio::pin!(p, n);
    tokio::select! { r = &mut p => if r { Antwort::Ping } else if n.await { Antwort::Anschluss } else { Antwort::Keine }, r = &mut n => if r { /* Vielleicht kommt der Ping noch: dann braucht es den Anschluss künftig nicht */ if stumm && p.await { Antwort::Ping } else { Antwort::Anschluss } } else if p.await { Antwort::Ping } else { Antwort::Keine } }
}
/// Ohne besondere Rechte möglich, siehe `net.ipv4.ping_group_range`. Dieser PC selbst antwortet immer, darum sagt ein Ping dort nichts.
fn ping(a: IpAddr) -> bool {
    use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, ipproto, recv, sendto, socket_with, sockopt}; if a.is_loopback() { return false }
    let (familie, art, was) = if a.is_ipv4() { (AddressFamily::INET, ipproto::ICMP, 8u8) } else { (AddressFamily::INET6, ipproto::ICMPV6, 128) }; let Ok(s) = socket_with(familie, SocketType::DGRAM, SocketFlags::CLOEXEC, Some(art)) else { return false };
    let _ = sockopt::set_socket_timeout(&s, sockopt::Timeout::Recv, Some(PING));
    {
        let nr = 1u8; let mut p = [was, 0, 0, 0, 0, 0, 0, nr, b'S', b'u', b'i', b's', b's', b'e', b'T', b'x']; let sum = p.chunks(2).fold(0u32, |s, c| s + u16::from_be_bytes([c[0], c[1]]) as u32); let sum = !(((sum & 0xffff) + (sum >> 16)) as u16); p[2..4].copy_from_slice(&sum.to_be_bytes());
        if sendto(&s, &p, SendFlags::empty(), &SocketAddr::new(a, 0)).is_err() { return false } let mut b = [0u8; 64]; if recv(&s, &mut b, RecvFlags::empty()).is_ok_and(|(n, _)| n >= 8 && (b[0] == 0 || b[0] == 129)) { return true }
    } false
}
/// So lange darf die Antwort auf einen Ping dauern; auch ein Drucker im WLAN schafft das fast immer
const PING: Duration = Duration::from_millis(700);
// ------------------------------------------------------------------ Wache
/// Behält jeden Drucker im Auge, nach dem jemand fragt, und meldet sich, sobald er kommt oder geht. Ausschalten fällt so in weniger als fünf Sekunden auf.
/// Fragt eine Weile niemand mehr, hört sie auf.
pub struct Wache { v: Mutex<HashMap<String, Merk>>, neu: tokio::sync::watch::Sender<u64> }
#[derive(Clone, Copy, Default)]
struct Merk { da: Option<bool>, gefragt: Option<Instant>, laeuft: bool }
impl Default for Wache { fn default() -> Self { Self { v: Mutex::default(), neu: tokio::sync::watch::channel(0).0 } } }
pub fn wache() -> &'static Wache { static W: OnceLock<Wache> = OnceLock::new(); W.get_or_init(Wache::default) }
/// Zwischen zwei Blicken; mit der Zeit für den Beweis (gut zwei Sekunden) bleibt es unter fünf
const TAKT: Duration = Duration::from_millis(1500);
/// Drucker, die nie auf einen Ping antworten: Dort wird der Anschluss selbst geprüft, darum etwas seltener
const TAKT_STUMM: Duration = Duration::from_millis(2200);
const VERGESSEN: Duration = Duration::from_secs(90);
impl Wache {
    fn merk<R>(&self, a: &str, f: impl FnOnce(&mut Merk) -> R) -> R { f(self.v.lock().unwrap_or_else(|e| e.into_inner()).entry(a.into()).or_default()) }
    fn setzen(&self, a: &str, da: Option<bool>) { if self.merk(a, |m| std::mem::replace(&mut m.da, da) != da) { self.neu.send_modify(|n| *n += 1) } }
    /// Meldet sich bei jeder Änderung
    pub fn aenderungen(&self) -> tokio::sync::watch::Receiver<u64> { self.neu.subscribe() }
    /// Was gerade gilt. Beim allerersten Mal wartet der Aufruf kurz auf das Ergebnis.
    pub async fn stand(&'static self, adresse: &str) -> Option<bool> { self.stand_in(adresse, Duration::from_millis(1600)).await }
    /// Dasselbe mit eigener Frist. `None` heisst dann auch: noch nicht bekannt, `aenderungen` meldet es
    pub async fn stand_in(&'static self, adresse: &str, frist: Duration) -> Option<bool> {
        let w = weg(adresse); if w == Weg::Unbekannt { return None } if matches!(w, Weg::Usb { .. }) { let da = erreichbar(adresse).await; self.setzen(adresse, da) }
        let los = self.merk(adresse, |m| { m.gefragt = Some(Instant::now()); !std::mem::replace(&mut m.laeuft, true) }); let mut neu = self.aenderungen(); if los { tokio::spawn(self.wachen(adresse.to_string(), w)); }
        let _ = tokio::time::timeout(frist, async { while self.merk(adresse, |m| m.da).is_none() { if neu.changed().await.is_err() { return } } }).await; self.merk(adresse, |m| m.da)
    }
    async fn wachen(&'static self, a: String, w: Weg) {
        let mut ziel: Option<SocketAddr> = None; let mut stumm = false;
        loop {
            if self.merk(&a, |m| { let alt = m.gefragt.is_none_or(|s| s.elapsed() > VERGESSEN); if alt { *m = Merk::default() } alt }) { return }
            if matches!(w, Weg::Usb { .. }) { let da = erreichbar(&a).await; self.setzen(&a, da) } else {
                if let Some(z) = ziel { match antwortet(z, stumm).await { Antwort::Keine => { ziel = None; self.setzen(&a, Some(false)) } r => { stumm = r == Antwort::Anschluss; self.setzen(&a, Some(true)) } } }
                // Noch keine Adresse, oder dort ist niemand mehr: neu suchen, denn sie kann gewechselt haben
                if ziel.is_none() { for z in orte(&w).await { let r = antwortet(z, false).await; if r != Antwort::Keine { ziel = Some(z); stumm = r == Antwort::Anschluss; break } } self.setzen(&a, Some(ziel.is_some())) }
            }
            tokio::time::sleep(if stumm && ziel.is_some_and(|z| !z.ip().is_loopback()) { TAKT_STUMM } else { TAKT }).await;
        }
    }
}
/// Trägt bei jedem Drucker ein, ob er gerade fehlt
pub async fn eintragen(v: &mut [crate::Drucker]) { eintragen_in(v, Duration::from_millis(1600)).await }
/// Für ein Fenster, das sofort etwas zeigen soll: Was bis dahin nicht feststeht, gilt als `offen`
pub async fn eintragen_in(v: &mut [crate::Drucker], frist: Duration) {
    let mut l = tokio::task::JoinSet::new(); for (i, d) in v.iter().enumerate() { let a = d.adresse.clone(); l.spawn(async move { (i, wache().stand_in(&a, frist).await, weg(&a) == Weg::Unbekannt) }); }
    while let Some(r) = l.join_next().await { if let Ok((i, s, fremd)) = r { v[i].weg = s == Some(false); v[i].offen = s.is_none() && !fremd } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test] async fn wache_meldet_kommen_und_gehen() {
        // Wie ein Drucker am USB über `ipp-usb`: ein Anschluss auf diesem PC
        let w: &'static Wache = Box::leak(Box::default()); let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let t = l.local_addr().unwrap(); let a = format!("ipp://{t}/ipp/print"); let mut n = w.aenderungen();
        assert_eq!(w.stand(&a).await, Some(true)); n.borrow_and_update(); drop(l); let s = Instant::now(); tokio::time::timeout(Duration::from_secs(5), n.changed()).await.unwrap().unwrap(); assert!(s.elapsed() < Duration::from_secs(4)); assert_eq!(w.stand(&a).await, Some(false));
        let l = tokio::net::TcpListener::bind(t).await.unwrap(); tokio::time::timeout(Duration::from_secs(5), n.changed()).await.unwrap().unwrap(); assert_eq!(w.stand(&a).await, Some(true)); drop(l); assert_eq!(w.stand("cups-pdf:/").await, None);
    }
    /// Ein Name, den niemand kennt: Die Seite wartet nicht darauf, und beim Beenden bleibt kein Faden hängen
    #[test] fn unbekannter_name_haelt_nichts_auf() {
        let l = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap(); let s = Instant::now();
        l.block_on(async { let mut v = vec![crate::Drucker { adresse: "ipp://gibt-es-nicht-7.local:631/ipp/print".into(), ..Default::default() }]; eintragen_in(&mut v, Duration::from_millis(150)).await });
        assert!(s.elapsed() < Duration::from_millis(600), "{:?}", s.elapsed()); assert_eq!(l.block_on(namen("192.0.2.9", 631, Duration::from_secs(2))), ["192.0.2.9:631".parse().unwrap()]); l.shutdown_background();
    }
    #[tokio::test] async fn niemand_antwortet() {
        for stumm in [false, true] {
            assert_eq!(antwortet("[fe80::77]:631".parse().unwrap(), stumm).await, Antwort::Keine);
            // 192.0.2.0/24 ist für Beispiele reserviert. Mancher Router lehnt dafür ab, darum zählt hier nur die Zeit
            let s = Instant::now(); let _ = antwortet("192.0.2.77:631".parse().unwrap(), stumm).await; assert!(s.elapsed() < Duration::from_millis(2600));
        }
        assert!(TAKT + Duration::from_millis(2300) < Duration::from_secs(4) && TAKT_STUMM + Duration::from_millis(2200) < Duration::from_millis(4500), "unter fünf Sekunden, samt Anzeige");
    }
    #[test] fn adressen_verstehen() {
        let n = |s: &str, tor| Weg::Netz { server: s.into(), tor }; let d = |a: &str, b: &str| Weg::Dienst { name: a.into(), art: b.into() };
        assert_eq!(weg("usb://Brother/MFC-L2960DW%20series?serial=E1&interface=1"), Weg::Usb { modell: "MFC-L2960DW series".into(), nummer: "E1".into() });
        assert_eq!(weg("dnssd://Brother%20MFC-L2960DW%20series._ipp._tcp.local/?uuid=1"), d("Brother MFC-L2960DW series", "_ipp._tcp")); assert_eq!(weg("ipps://HP%20Laser%20%5BA1%5D._ipps._tcp.local:443/ipp/print"), d("HP Laser [A1]", "_ipps._tcp"));
        assert_eq!([weg("socket://192.168.1.50"), weg("lpd://BRN1.local/BINARY_P1"), weg("ipp://192.168.1.50:8631/ipp/print"), weg("ipp://[fe80::1]/ipp"), weg("smb://nutzer:x@server/laser")], [n("192.168.1.50", 9100), n("BRN1.local", 515), n("192.168.1.50", 8631), n("fe80::1", 631), n("server", 445)]);
        assert_eq!(weg("hp:/usb/HP_LaserJet?serial=X9"), Weg::Usb { modell: "HP_LaserJet".into(), nummer: "X9".into() }); assert_eq!([weg("hp:/net/HP?ip=10.0.0.4"), weg("hp:/net/HP?zc=HP123")], [n("10.0.0.4", 9100), n("HP123.local", 9100)]);
        for a in ["cups-pdf:/", "file:///dev/null", "implicitclass://x/", "", "quatsch", "ipp://", "%"] { assert_eq!(weg(a), Weg::Unbekannt, "{a}") }
    }
    #[test] fn usb_drucker_finden() {
        let o = std::env::temp_dir().join(format!("druck-usb-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let w = |d: &str, n: &str, t: &str| { std::fs::create_dir_all(o.join(d)).unwrap(); std::fs::write(o.join(d).join(n), format!("{t}\n")).unwrap() };
        w("1-1", "idVendor", "046d"); w("1-1", "product", "Maus"); w("1-1:1.0", "bInterfaceClass", "03"); assert_eq!(am_usb(&o, "MFC-L2960DW series", "E1"), Some(false));
        w("1-2", "idVendor", "04f9"); w("1-2", "product", "MFC-L2960DW"); w("1-2", "serial", "ANDERS"); assert_eq!(am_usb(&o, "MFC-L2960DW series", "E1"), Some(false)); w("1-2:1.0", "bInterfaceClass", "07"); assert_eq!(am_usb(&o, "MFC-L2960DW series", "E1"), Some(true)); assert_eq!(am_usb(&o, "Laser 1", "anders"), Some(true)); assert_eq!(am_usb(&o, "Laser 1", ""), Some(false)); std::fs::remove_dir_all(&o).unwrap(); assert_eq!(am_usb(&o, "x", ""), None);
    }
    #[tokio::test] async fn netz_pruefen() {
        // Am eigenen PC zählt nur, ob jemand den Anschluss bedient
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let t = l.local_addr().unwrap().port(); let a = format!("ipp://127.0.0.1:{t}/ipp/print"); assert_eq!(erreichbar(&a).await, Some(true)); drop(l); assert_eq!(erreichbar(&a).await, Some(false)); assert_eq!(erreichbar("cups-pdf:/").await, None);
    }
}
