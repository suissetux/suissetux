// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Netzwerkverbindungen ohne D-Bus: Einstellungen von NetworkManager lesen, Eingaben prüfen und nur Geändertes zurückschreiben.
//! Was hier niemand anfasst, bleibt in der Verbindung genau so stehen, auch wenn es ein anderes Programm hineingeschrieben hat.
use crate::{daten::Geheim, dienste::{Werte, wert}};
use std::{collections::HashMap, net::IpAddr};
use zbus::zvariant::{OwnedValue, Value};
pub type Einstellung = HashMap<String, Werte>;
pub const KABEL: &str = "802-3-ethernet"; pub const WLAN: &str = "802-11-wireless"; pub const SCHUTZ: &str = "802-11-wireless-security"; pub const FIRMA: &str = "802-1x";
/// Gruppen, in denen Geheimnisse stehen können
pub const GEHEIM: [&str; 7] = [SCHUTZ, FIRMA, "wireguard", "vpn", "gsm", "cdma", "pppoe"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Art { #[default] Kabel, Wlan, Mobil, WireGuard, Vpn }
impl Art {
    /// Brücken, virtuelle Karten und Ähnliches gehören anderen Programmen und erscheinen nicht
    pub fn aus(typ: &str) -> Option<Art> { Some(match typ { KABEL => Art::Kabel, WLAN => Art::Wlan, "gsm" | "cdma" => Art::Mobil, "wireguard" => Art::WireGuard, "vpn" => Art::Vpn, _ => return None }) }
    pub fn typ(self) -> &'static str { match self { Art::Kabel => KABEL, Art::Wlan => WLAN, Art::Mobil => "gsm", Art::WireGuard => "wireguard", Art::Vpn => "vpn" } }
}
/// Woher die Adresse kommt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weg { #[default] Auto, /// Automatisch, aber eigene DNS-Server
    NurAdresse, Hand, Lokal, Geteilt, Aus }
impl Weg { pub const ALLE: [Weg; 6] = [Weg::Auto, Weg::NurAdresse, Weg::Hand, Weg::Lokal, Weg::Geteilt, Weg::Aus]; }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Schutz { #[default] Offen, /// WPA2 und WPA3 mit Passwort
    Wpa, Wpa3, Firma, /// WEP und anderes Altes: bleibt, wie es ist
    Anderer }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Eap { #[default] Peap, Ttls, Tls, Pwd, Andere }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Innen { #[default] Mschapv2, Gtc, Md5, Pap, Mschap, Chap }
impl Eap { /// Fachname, in jeder Sprache gleich
    pub fn name(self) -> &'static str { match self { Self::Peap => "PEAP", Self::Ttls => "TTLS", Self::Tls => "TLS", Self::Pwd => "PWD", Self::Andere => "" } } }
impl Innen {
    pub fn name(self) -> &'static str { match self { Self::Mschapv2 => "MSCHAPv2", Self::Gtc => "GTC", Self::Md5 => "MD5", Self::Pap => "PAP", Self::Mschap => "MSCHAP", Self::Chap => "CHAP" } }
    pub fn wort(self) -> &'static str { match self { Self::Mschapv2 => "mschapv2", Self::Gtc => "gtc", Self::Md5 => "md5", Self::Pap => "pap", Self::Mschap => "mschap", Self::Chap => "chap" } }
    pub fn fuer(e: Eap) -> &'static [Innen] { if e == Eap::Ttls { &[Self::Mschapv2, Self::Pap, Self::Mschap, Self::Chap, Self::Gtc, Self::Md5] } else { &[Self::Mschapv2, Self::Gtc, Self::Md5] } }
}
/// Womit das Zertifikat des Anmeldeservers geprüft wird
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pruefung { #[default] System, Datei, Keine }
/// Kennung der Netzwerkkarte
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mac { #[default] Standard, Echt, /// Je Netz eine eigene, die gleich bleibt
    Fest, /// Bei jedem Verbinden neu
    Zufall, Eigen }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Band { #[default] Beide, Lang, Kurz }

#[derive(Clone, Debug, PartialEq)]
pub struct Ip { pub weg: Weg, pub adressen: String, pub gateway: String, pub dns: String, pub suche: String, pub routen: String, /// Routen des Routers übernehmen
    pub auto_routen: bool, /// Nur für Ziele in diesem Netz, nie fürs Internet
    pub nur_hier: bool, /// Ohne diese Adresse gilt die Verbindung als gescheitert
    pub noetig: bool, /// DHCP-Kennung, nur IPv4
    pub kennung: String, pub rechnername: bool, /// Wechselnde Adressen, nur IPv6
    pub privat: i32 }
impl Default for Ip { fn default() -> Self { Self { weg: Weg::Auto, adressen: String::new(), gateway: String::new(), dns: String::new(), suche: String::new(), routen: String::new(), auto_routen: true, nur_hier: false, noetig: false, kennung: String::new(), rechnername: true, privat: -1 } } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Firma { pub eap: Eap, pub konto: String, pub anonym: String, pub wort: Geheim, pub innen: Innen, pub pruefung: Pruefung, pub ca: String, /// Name des Anmeldeservers
    pub domaene: String, pub zertifikat: String, pub schluessel: String, pub schluesselwort: Geheim }
/// Gegenstelle eines WireGuard-Tunnels, wenn es genau eine gibt
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gegen { pub ziel: String, pub netze: String, pub wach: String }
/// Alles, was man an einer Verbindung einstellen kann. Geheimes ist beim Lesen leer; leer heisst: unverändert
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Angaben {
    pub art: Art, pub name: String, pub auto: bool, pub rang: i32, pub alle: bool, /// 0 = automatisch, 1 = ja, 2 = nein
    pub getaktet: i32, /// DNS über TLS: -1 = Standard, 0 = aus, 1 = wenn möglich, 2 = immer
    pub dot: i32, /// Nur an diesem Gerät, leer = an jedem
    pub geraet: String, pub v4: Ip, pub v6: Ip, pub mac: Mac, pub mac_eigen: String, pub mtu: String, /// Wert von NetworkManager, 1 = Standard
    pub wecken: u32, /// Mbit/s, 0 = automatisch
    pub tempo: u32, pub ssid: String, pub versteckt: bool, pub band: Band, pub bssid: String, /// 0 = Standard, 2 = aus, 3 = an
    pub sparen: u32, pub schutz: Schutz, pub wort: Geheim, pub firma: Firma, pub apn: String, pub konto: String, pub mobilwort: Geheim, pub pin: Geheim, pub heim: bool, pub gegen: Option<Gegen>, pub port: String,
}
pub const MAGISCH: u32 = 0x40;
/// Wo ein Fehler steht, damit der Dialog dorthin springt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blatt { #[default] Allgemein, Zugang, V4, V6, Geraet }
impl Angaben {
    pub fn leer(art: Art) -> Self { Self { art, auto: true, alle: true, dot: -1, wecken: 1, ..Default::default() } }
    /// Neue Verbindung: Ein WLAN gehört dem Benutzer, das braucht keine Verwalterrechte; ein Kabel dem ganzen PC
    pub fn neu(art: Art) -> Self { Self { alle: art != Art::Wlan, ..Self::leer(art) } }
    /// Es kommt ein neues Geheimnis dazu
    pub fn geheimes(&self) -> bool { [&self.wort, &self.firma.wort, &self.firma.schluesselwort, &self.mobilwort, &self.pin].iter().any(|g| !g.0.is_empty()) }
    pub fn lesen(s: &Einstellung) -> Option<Self> {
        let g = |n: &str| s.get(n); let txt = |n: &str, k: &str| g(n).and_then(|w| wert::<String>(w, k)).unwrap_or_default(); let ja = |n: &str, k: &str, sonst: bool| g(n).and_then(|w| wert(w, k)).unwrap_or(sonst); let zahl = |n: &str, k: &str, sonst: i32| g(n).and_then(|w| wert(w, k)).unwrap_or(sonst); let gross = |n: &str, k: &str, sonst: u32| g(n).and_then(|w| wert(w, k)).unwrap_or(sonst); let bytes = |n: &str, k: &str| g(n).and_then(|w| wert::<Vec<u8>>(w, k)).unwrap_or_default();
        let art = Art::aus(&txt("connection", "type"))?; let h = art.typ(); let (mac, mac_eigen) = mac_lesen(&txt(h, "assigned-mac-address"), &bytes(h, "cloned-mac-address")); let mtu = gross(h, "mtu", 0);
        let gegen = g("wireguard").and_then(|w| wert::<Vec<Werte>>(w, "peers")).filter(|v| v.len() == 1).map(|v| Gegen { ziel: wert(&v[0], "endpoint").unwrap_or_default(), netze: wert::<Vec<String>>(&v[0], "allowed-ips").unwrap_or_default().join(", "), wach: wert::<u32>(&v[0], "persistent-keepalive").filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default() });
        Some(Self {
            art, name: txt("connection", "id"), auto: ja("connection", "autoconnect", true), rang: zahl("connection", "autoconnect-priority", 0), alle: g("connection").and_then(|w| wert::<Vec<String>>(w, "permissions")).unwrap_or_default().is_empty(), getaktet: match zahl("connection", "metered", 0) { 1 => 1, 2 => 2, _ => 0 }, dot: zahl("connection", "dns-over-tls", -1), geraet: txt("connection", "interface-name"),
            v4: ip_lesen(g("ipv4"), false), v6: ip_lesen(g("ipv6"), true), mac, mac_eigen, mtu: if mtu > 0 { mtu.to_string() } else { String::new() }, wecken: gross(KABEL, "wake-on-lan", 1), tempo: if ja(KABEL, "auto-negotiate", false) || !txt(KABEL, "duplex").is_empty() { gross(KABEL, "speed", 0) } else { 0 },
            ssid: String::from_utf8_lossy(&bytes(WLAN, "ssid")).into_owned(), versteckt: ja(WLAN, "hidden", false), band: match txt(WLAN, "band").as_str() { "bg" => Band::Lang, "a" => Band::Kurz, _ => Band::Beide }, bssid: mac_text(&bytes(WLAN, "bssid")), sparen: gross(WLAN, "powersave", 0),
            schutz: match (art, txt(SCHUTZ, "key-mgmt").as_str()) { (Art::Kabel, _) => if s.contains_key(FIRMA) { Schutz::Firma } else { Schutz::Offen }, (_, "") => Schutz::Offen, (_, "wpa-psk") => Schutz::Wpa, (_, "sae") => Schutz::Wpa3, (_, "wpa-eap" | "wpa-eap-suite-b-192") => Schutz::Firma, _ => Schutz::Anderer },
            firma: Firma { eap: match g(FIRMA).and_then(|w| wert::<Vec<String>>(w, "eap")).unwrap_or_default().first().map(String::as_str) { None | Some("peap") => Eap::Peap, Some("ttls") => Eap::Ttls, Some("tls") => Eap::Tls, Some("pwd") => Eap::Pwd, _ => Eap::Andere }, konto: txt(FIRMA, "identity"), anonym: txt(FIRMA, "anonymous-identity"), wort: Geheim::default(),
                innen: { let a = txt(FIRMA, "phase2-auth"); let a = if a.is_empty() { txt(FIRMA, "phase2-autheap") } else { a }; [Innen::Mschapv2, Innen::Gtc, Innen::Md5, Innen::Pap, Innen::Mschap, Innen::Chap].into_iter().find(|i| i.wort() == a).unwrap_or_default() },
                pruefung: if ja(FIRMA, "system-ca-certs", false) { Pruefung::System } else if !bytes(FIRMA, "ca-cert").is_empty() || !txt(FIRMA, "ca-path").is_empty() { Pruefung::Datei } else if s.contains_key(FIRMA) { Pruefung::Keine } else { Pruefung::System }, ca: datei_lesen(&bytes(FIRMA, "ca-cert")), domaene: txt(FIRMA, "domain-suffix-match"), zertifikat: datei_lesen(&bytes(FIRMA, "client-cert")), schluessel: datei_lesen(&bytes(FIRMA, "private-key")), schluesselwort: Geheim::default() },
            wort: Geheim::default(), apn: txt("gsm", "apn"), konto: txt("gsm", "username"), mobilwort: Geheim::default(), pin: Geheim::default(), heim: ja("gsm", "home-only", false), gegen, port: match gross("wireguard", "listen-port", 0) { 0 => String::new(), n => n.to_string() },
        })
    }
}
fn ip_lesen(w: Option<&Werte>, v6: bool) -> Ip {
    let Some(w) = w else { return Ip::default() }; let ja = |k: &str, sonst: bool| wert(w, k).unwrap_or(sonst); let liste = |k: &str| wert::<Vec<String>>(w, k).unwrap_or_default().join(", ");
    let dicts = |k: &str| wert::<Vec<Werte>>(w, k).unwrap_or_default(); let p = |d: &Werte| wert::<u32>(d, "prefix").unwrap_or(if v6 { 128 } else { 32 });
    Ip { weg: match wert::<String>(w, "method").unwrap_or_default().as_str() { "manual" => Weg::Hand, "link-local" => Weg::Lokal, "shared" => Weg::Geteilt, "disabled" | "ignore" => Weg::Aus, _ if ja("ignore-auto-dns", false) => Weg::NurAdresse, _ => Weg::Auto },
        adressen: dicts("address-data").iter().filter_map(|d| Some(format!("{}/{}", wert::<String>(d, "address")?, p(d)))).collect::<Vec<_>>().join(", "), gateway: wert(w, "gateway").unwrap_or_default(), dns: liste("dns-data"), suche: liste("dns-search"),
        routen: dicts("route-data").iter().filter_map(|d| Some(route_text(&wert::<String>(d, "dest")?, p(d), &wert::<String>(d, "next-hop").unwrap_or_default(), wert(d, "metric")))).collect::<Vec<_>>().join(", "),
        auto_routen: !ja("ignore-auto-routes", false), nur_hier: ja("never-default", false), noetig: !ja("may-fail", true), kennung: wert(w, "dhcp-client-id").unwrap_or_default(), rechnername: wert::<i32>(w, "dhcp-send-hostname-v2").filter(|n| *n >= 0).map_or(ja("dhcp-send-hostname", true), |n| n != 0), privat: wert(w, "ip6-privacy").unwrap_or(-1) }
}
fn route_text(ziel: &str, p: u32, gw: &str, metrik: Option<u32>) -> String { let mut s = format!("{ziel}/{p}"); if !gw.is_empty() { s += &format!(" {gw}") }
if let Some(m) = metrik.filter(|m| *m > 0) { s += &format!(" {m}") } s }
pub fn mac_text(b: &[u8]) -> String { if b.len() == 6 { b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":") } else { String::new() } }
/// `aa-bb-…` und `aabb…` gehen auch
pub fn mac_bytes(s: &str) -> Option<Vec<u8>> { let h: String = s.chars().filter(|c| !matches!(c, ':' | '-' | ' ' | '.')).collect(); (h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| (0..6).filter_map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()).collect()) }
fn mac_lesen(s: &str, alt: &[u8]) -> (Mac, String) { match s { "" if alt.len() == 6 => (Mac::Eigen, mac_text(alt)), "" | "preserve" => (Mac::Standard, String::new()), "permanent" => (Mac::Echt, String::new()), "stable" | "stable-ssid" => (Mac::Fest, String::new()), "random" => (Mac::Zufall, String::new()), x => (Mac::Eigen, x.to_uppercase()) } }
/// Zertifikate stehen als `file:///pfad` mit einem Nullbyte am Ende da
fn datei_lesen(b: &[u8]) -> String { let b = b.strip_suffix(&[0]).unwrap_or(b); std::str::from_utf8(b).ok().and_then(|s| s.strip_prefix("file://")).unwrap_or_default().into() }
fn datei_bytes(p: &str) -> Vec<u8> { [b"file://", p.as_bytes(), &[0]].concat() }

// ---------------------------------------------------------------------- Eingaben verstehen
fn teile(s: &str) -> impl Iterator<Item = &str> { s.split([',', ';', '\n']).map(str::trim).filter(|x| !x.is_empty()) }
/// `255.255.255.0` → 24
fn maske(s: &str) -> Option<u32> { let n = u32::from(s.parse::<std::net::Ipv4Addr>().ok()?); (n.leading_ones() + n.trailing_zeros() == 32 || n == 0).then(|| n.leading_ones()) }
fn laenge(s: &str, v6: bool) -> Option<u32> { let n = match s.parse::<u32>() { Ok(n) => n, _ if !v6 => maske(s)?, _ => return None }; (n <= if v6 { 128 } else { 32 }).then_some(n) }
/// `192.168.1.20/24`, auch mit ausgeschriebener Netzmaske
pub fn adresse(s: &str, v6: bool) -> Option<(IpAddr, u32)> { let (a, p) = s.split_once('/').or_else(|| s.split_once(char::is_whitespace))?; let a: IpAddr = a.trim().parse().ok()?; (a.is_ipv6() == v6).then_some(())?; Some((a, laenge(p.trim(), v6)?)) }
#[derive(Clone, Debug, PartialEq)]
pub struct Route { pub ziel: IpAddr, pub laenge: u32, pub gateway: Option<IpAddr>, pub metrik: Option<u32> }
/// `10.0.0.0/8 192.168.1.1 100`: Ziel, dann freiwillig Gateway und Metrik
pub fn route(s: &str, v6: bool) -> Option<Route> {
    let mut w = s.split_whitespace(); let (ziel, laenge) = adresse(w.next()?, v6)?; let mut r = Route { ziel: netz(ziel, laenge), laenge, gateway: None, metrik: None };
    for x in w { if let Ok(g) = x.parse::<IpAddr>() { if g.is_ipv6() != v6 || r.gateway.is_some() { return None } r.gateway = Some(g) } else if r.metrik.is_none() { r.metrik = Some(x.parse().ok()?) } else { return None } } Some(r)
}
/// Anfang des Netzes, in dem die Adresse liegt
fn netz(a: IpAddr, p: u32) -> IpAddr { match a { IpAddr::V4(a) => IpAddr::V4((u32::from(a) & u32::MAX.checked_shl(32 - p).unwrap_or(0)).into()), IpAddr::V6(a) => IpAddr::V6((u128::from(a) & u128::MAX.checked_shl(128 - p).unwrap_or(0)).into()) } }
/// Eintrag in der Liste der DNS-Server: Adresse, wenn gewünscht mit Namen für TLS (`1.1.1.1#one.one.one.one`)
fn dns(s: &str, v6: bool) -> Option<bool> { if s.contains("://") { return Some(true) } let a: IpAddr = s.split('#').next()?.parse().ok()?; Some(a.is_ipv6() == v6) }
fn dnsliste(s: &str) -> Vec<String> { s.split([',', ';', '\n', ' ', '\t']).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect() }
fn domaene(s: &str) -> bool { let s = s.trim_start_matches('~').trim_matches('.'); s.is_empty() || s.len() < 254 && s.split('.').all(|x| !x.is_empty() && x.len() < 64 && x.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')) }
/// Ziel eines Tunnels: `vpn.beispiel.ch:51820` oder `[2001:db8::1]:51820`
fn ziel(s: &str) -> bool { s.rsplit_once(':').is_some_and(|(h, p)| p.parse::<u16>().is_ok_and(|p| p > 0) && if let Some(i) = h.strip_prefix('[').and_then(|h| h.strip_suffix(']')) { i.parse::<std::net::Ipv6Addr>().is_ok() } else { !h.is_empty() && !h.contains(':') && domaene(h) }) }

type Fehlt = (Blatt, &'static str);
/// Stimmt alles? Sonst, wo es fehlt und was. `vor`: wie es war; bei einer neuen Verbindung nichts
pub fn pruefen(a: &Angaben, vor: Option<&Angaben>) -> Result<(), Fehlt> {
    let z = |s| Err((Blatt::Zugang, s)); let g = |s| Err((Blatt::Geraet, s));
    if a.name.trim().is_empty() && !(a.art == Art::Wlan && vor.is_none()) { return Err((Blatt::Allgemein, "Bitte einen Namen eingeben")) }
    if a.art == Art::Wlan {
        if a.ssid.is_empty() || a.ssid.len() > 32 { return z("Der Name des Netzes hat 1 bis 32 Zeichen") } let neu = vor.is_none_or(|v| v.schutz != a.schutz); let w = &a.wort.0;
        match a.schutz { Schutz::Wpa if (neu || !w.is_empty()) && !crate::app::wlan_wort_gut(w) => return z("Das Passwort des Netzes hat 8 bis 63 Zeichen"), Schutz::Wpa3 if neu && w.is_empty() => return z("Bitte das Passwort des Netzes eingeben"), _ => {} }
    }
    if a.schutz == Schutz::Firma { firma_pruefen(&a.firma, vor.filter(|v| v.schutz == Schutz::Firma).map(|v| &v.firma)).map_err(|s| (Blatt::Zugang, s))? }
    if let Some(x) = &a.gegen {
        if !x.ziel.trim().is_empty() && !ziel(x.ziel.trim()) { return z("Gegenstelle bitte so eingeben: vpn.beispiel.ch:51820") }
        if teile(&x.netze).any(|n| adresse(n, n.contains(':')).is_none()) { return z("Netze bitte so eingeben: 10.0.0.0/8, 192.168.1.0/24") }
        if !x.wach.trim().is_empty() && x.wach.trim().parse::<u16>().is_err() { return z("Sekunden bitte als Zahl eingeben, zum Beispiel 25") }
        if !a.port.trim().is_empty() && !a.port.trim().parse::<u16>().is_ok_and(|p| p > 0) { return z("Der Port ist eine Zahl von 1 bis 65535") }
    }
    if a.art == Art::Mobil && !a.apn.trim().bytes().all(|b| b.is_ascii_alphanumeric() || b".-_/".contains(&b)) { return z("Der Zugangspunkt (APN) hat keine Leerzeichen oder Sonderzeichen") }
    if a.v4.weg == Weg::Aus && a.v6.weg == Weg::Aus { return Err((Blatt::V4, "IPv4 und IPv6 können nicht beide ausgeschaltet sein")) }
    ip_pruefen(&a.v4, false).map_err(|s| (Blatt::V4, s))?; ip_pruefen(&a.v6, true).map_err(|s| (Blatt::V6, s))?;
    if a.mac == Mac::Eigen && !mac_bytes(&a.mac_eigen).is_some_and(|b| b[0] & 1 == 0 && b.iter().any(|b| *b != 0)) { return g("Kennung (MAC) bitte so eingeben: 02:12:34:56:78:9A") }
    if !a.bssid.trim().is_empty() && mac_bytes(&a.bssid).is_none() { return g("Sender (BSSID) bitte so eingeben: 02:12:34:56:78:9A") }
    if !a.mtu.trim().is_empty() && !a.mtu.trim().parse::<u32>().is_ok_and(|n| n == 0 || (if a.v6.weg == Weg::Aus { 576 } else { 1280 }..=65535).contains(&n)) { return g("Die Paketgrösse (MTU) liegt zwischen 1280 und 65535") } Ok(())
}
fn firma_pruefen(f: &Firma, vor: Option<&Firma>) -> Result<(), &'static str> {
    if f.eap == Eap::Andere { return Ok(()) }
    if f.konto.trim().is_empty() { return Err("Bitte den Benutzernamen eingeben") } let neu = vor.is_none_or(|v| (v.eap == Eap::Tls) != (f.eap == Eap::Tls) || v.eap == Eap::Andere);
    if f.eap == Eap::Tls { if f.schluessel.is_empty() { return Err("Bitte den privaten Schlüssel auswählen") }
    if f.zertifikat.is_empty() && !p12(&f.schluessel) { return Err("Bitte das eigene Zertifikat auswählen") }
    if neu && f.schluesselwort.0.is_empty() { return Err("Bitte das Passwort des privaten Schlüssels eingeben") } } else if neu && f.wort.0.is_empty() { return Err("Bitte das Passwort eingeben") }
    if f.eap != Eap::Pwd && f.pruefung == Pruefung::Datei && f.ca.is_empty() && vor.is_none_or(|v| v.pruefung != Pruefung::Datei) { return Err("Bitte die Zertifikatsdatei des Servers auswählen") }
    if !f.domaene.split(';').all(|d| domaene(d.trim())) { return Err("Der Servername sieht so aus: radius.firma.ch") } Ok(())
}
fn p12(p: &str) -> bool { let p = p.to_lowercase(); p.ends_with(".p12") || p.ends_with(".pfx") }
fn ip_pruefen(i: &Ip, v6: bool) -> Result<(), &'static str> {
    if matches!(i.weg, Weg::Hand | Weg::Geteilt) {
        let mut v = vec![]; for a in teile(&i.adressen) { let Some((a, p)) = adresse(a, v6) else { return Err(if v6 { "Adresse bitte so eingeben: 2001:db8::20/64" } else { "Adresse bitte mit Netzmaske eingeben: 192.168.1.20/24" }) };
            if a.is_unspecified() || a.is_loopback() || a.is_multicast() || p == 0 { return Err("Diese Adresse ist für ein Gerät nicht möglich") }
            if let IpAddr::V4(x) = a && p < 31 { let n = u32::from(x); let rest = u32::MAX >> p; if n & rest == 0 || n & rest == rest { return Err("Das ist die Adresse des ganzen Netzes, nicht die eines Geräts") } } v.push((a, p)) }
        if v.is_empty() && i.weg == Weg::Hand { return Err("Bitte eine Adresse eingeben") }
        if i.weg == Weg::Hand && !i.gateway.trim().is_empty() { let Ok(g) = i.gateway.trim().parse::<IpAddr>() else { return Err(if v6 { "Gateway bitte so eingeben: fe80::1" } else { "Gateway bitte so eingeben: 192.168.1.1" }) };
            if g.is_ipv6() != v6 { return Err(if v6 { "Gateway bitte so eingeben: fe80::1" } else { "Gateway bitte so eingeben: 192.168.1.1" }) }
            if v.iter().any(|a| a.0 == g) { return Err("Adresse und Gateway müssen verschieden sein") }
            let nah = matches!(g, IpAddr::V6(x) if x.segments()[0] & 0xffc0 == 0xfe80); if !nah && !v.iter().any(|(a, p)| *p >= if v6 { 127 } else { 31 } || netz(*a, *p) == netz(g, *p)) { return Err("Das Gateway liegt nicht im selben Netz wie die Adresse") } }
    }
    if matches!(i.weg, Weg::Auto | Weg::NurAdresse | Weg::Hand) {
        for d in dnsliste(&i.dns) { match dns(&d, v6) { Some(true) => {} Some(false) => return Err(if v6 { "Dieser DNS-Server gehört auf die Seite IPv4" } else { "Dieser DNS-Server gehört auf die Seite IPv6" }), None => return Err(if v6 { "DNS-Server bitte so eingeben: 2606:4700:4700::1111" } else { "DNS-Server bitte so eingeben: 1.1.1.1, 9.9.9.9" }) } }
        if i.weg == Weg::NurAdresse && i.dns.trim().is_empty() { return Err("Bitte mindestens einen DNS-Server eingeben") }
        if teile(&i.suche).flat_map(str::split_whitespace).any(|d| !domaene(d)) { return Err("Suchdomänen bitte so eingeben: firma.ch, home.arpa") }
        if teile(&i.routen).any(|r| route(r, v6).is_none()) { return Err(if v6 { "Routen bitte so eingeben: 2001:db8:1::/48 fe80::1" } else { "Routen bitte so eingeben: 10.0.0.0/8 192.168.1.1" }) }
    }
    Ok(())
}

// ---------------------------------------------------------------------- Zurückschreiben
fn setze(s: &mut Einstellung, g: &str, k: &str, v: impl Into<Value<'static>>) { if let Ok(v) = OwnedValue::try_from(v.into()) { s.entry(g.into()).or_default().insert(k.into(), v); } }
fn weg(s: &mut Einstellung, g: &str, k: &[&str]) { if let Some(w) = s.get_mut(g) { for k in k { w.remove(*k); } } }
fn setze_text(s: &mut Einstellung, g: &str, k: &str, v: &str) { let v = v.trim(); if v.is_empty() { weg(s, g, &[k]) } else { setze(s, g, k, v.to_string()) } }
fn geheim(s: &mut Einstellung, g: &str, k: &str, v: &Geheim) { if !v.0.is_empty() { setze(s, g, k, v.0.clone()); /* Das System bewahrt es auf, sonst fragte nach jedem Start jemand danach */ setze(s, g, &format!("{k}-flags"), 0u32) } }
/// NetworkManager liefert alte und neue Formen derselben Angabe, und beim Schreiben gälte die alte. Nur die neue bleibt
pub fn aufraeumen(s: &mut Einstellung) {
    for g in ["ipv4", "ipv6"] { if let Some(w) = s.get_mut(g) { for (alt, neu) in [("addresses", "address-data"), ("routes", "route-data"), ("dns", "dns-data")] { if w.contains_key(neu) || w.get(alt).is_some_and(leere_liste) { w.remove(alt); } } } }
    for g in [KABEL, WLAN] { if let Some(w) = s.get_mut(g) && w.contains_key("assigned-mac-address") { w.remove("cloned-mac-address"); } } weg(s, WLAN, &["seen-bssids"]);
}
fn leere_liste(v: &OwnedValue) -> bool { matches!(&**v, Value::Array(a) if a.is_empty()) }
/// Gespeicherte Geheimnisse dazulegen: Kommt beim Schreiben eines mit, gälten die fehlenden als gelöscht
pub fn dazu(s: &mut Einstellung, geheimes: &Einstellung) {
    for (g, w) in geheimes { let Some(ziel) = s.get_mut(g) else { continue };
        for (k, v) in w {
            if g == "wireguard" && k == "peers" { let (Some(mut alt), Some(neu)) = (wert::<Vec<Werte>>(ziel, k), wert::<Vec<Werte>>(w, k)) else { continue };
                for a in &mut alt { let ich: Option<String> = wert(a, "public-key"); if let Some(n) = neu.iter().find(|n| ich.is_some() && wert::<String>(n, "public-key") == ich) { for (k, v) in n { if !a.contains_key(k) { a.insert(k.clone(), v.clone()); } } } } if let Ok(v) = OwnedValue::try_from(Value::from(alt)) { ziel.insert(k.clone(), v); } continue }
            if !ziel.contains_key(k) { ziel.insert(k.clone(), v.clone()); }
        }
    }
}
/// Schreibt in `s`, was sich von `vor` zu `neu` geändert hat, und sonst nichts
pub fn einsetzen(s: &mut Einstellung, neu: &Angaben, vor: &Angaben, benutzer: &str) {
    aufraeumen(s); let (n, v) = (neu, vor); let c = "connection";
    if n.name != v.name { setze_text(s, c, "id", &n.name) }
    if n.auto != v.auto { setze(s, c, "autoconnect", n.auto) }
    if n.rang != v.rang { setze(s, c, "autoconnect-priority", n.rang) }
    if n.getaktet != v.getaktet { setze(s, c, "metered", n.getaktet) }
    if n.dot != v.dot { setze(s, c, "dns-over-tls", n.dot) }
    if n.alle != v.alle { setze(s, c, "permissions", if n.alle { vec![] } else { vec![format!("user:{benutzer}:")] }) }
    if n.geraet != v.geraet { setze_text(s, c, "interface-name", &n.geraet) }
    ip_einsetzen(s, "ipv4", &n.v4, &v.v4); ip_einsetzen(s, "ipv6", &n.v6, &v.v6);
    let h = n.art.typ(); if (n.mac, &n.mac_eigen) != (v.mac, &v.mac_eigen) { weg(s, h, &["cloned-mac-address", "assigned-mac-address"]); match n.mac { Mac::Standard => {} Mac::Echt => setze(s, h, "assigned-mac-address", "permanent"), Mac::Fest => setze(s, h, "assigned-mac-address", "stable"), Mac::Zufall => setze(s, h, "assigned-mac-address", "random"), Mac::Eigen => setze(s, h, "assigned-mac-address", mac_text(&mac_bytes(&n.mac_eigen).unwrap_or_default())) } }
    if n.mtu.trim() != v.mtu.trim() { match n.mtu.trim().parse::<u32>().unwrap_or(0) { 0 => weg(s, h, &["mtu"]), m => setze(s, h, "mtu", m) } }
    if n.wecken != v.wecken { setze(s, KABEL, "wake-on-lan", n.wecken) }
    if n.tempo != v.tempo { weg(s, KABEL, &["speed", "duplex", "auto-negotiate"]); if n.tempo > 0 { setze(s, KABEL, "speed", n.tempo); setze(s, KABEL, "duplex", "full"); setze(s, KABEL, "auto-negotiate", true) } }
    if n.art == Art::Wlan {
        if n.ssid != v.ssid { setze(s, WLAN, "ssid", n.ssid.clone().into_bytes()) }
        if n.versteckt != v.versteckt { setze(s, WLAN, "hidden", n.versteckt) }
        if n.sparen != v.sparen { setze(s, WLAN, "powersave", n.sparen) }
        if n.band != v.band { weg(s, WLAN, &["band", "channel"]); match n.band { Band::Beide => {} Band::Lang => setze(s, WLAN, "band", "bg"), Band::Kurz => setze(s, WLAN, "band", "a") } }
        if n.bssid.trim() != v.bssid.trim() { match mac_bytes(&n.bssid) { Some(b) => setze(s, WLAN, "bssid", b), None => weg(s, WLAN, &["bssid"]) } }
    }
    if n.schutz != v.schutz {
        s.remove(FIRMA); if n.art == Art::Wlan { s.remove(SCHUTZ); weg(s, WLAN, &["security"]); match n.schutz { Schutz::Offen | Schutz::Anderer => {} Schutz::Wpa => setze(s, SCHUTZ, "key-mgmt", "wpa-psk"), Schutz::Wpa3 => setze(s, SCHUTZ, "key-mgmt", "sae"), Schutz::Firma => setze(s, SCHUTZ, "key-mgmt", "wpa-eap") } }
    }
    if matches!(n.schutz, Schutz::Wpa | Schutz::Wpa3) { geheim(s, SCHUTZ, "psk", &n.wort) }
    if n.schutz == Schutz::Firma && (v.schutz != Schutz::Firma || n.firma != v.firma) { firma_einsetzen(s, &n.firma, v.firma.eap) }
    if n.art == Art::Mobil { let g = "gsm"; if n.apn.trim() != v.apn.trim() { setze_text(s, g, "apn", &n.apn); if !n.apn.trim().is_empty() { weg(s, g, &["auto-config"]) } else { setze(s, g, "auto-config", true) } }
    if n.konto != v.konto { setze_text(s, g, "username", &n.konto) }
    if n.heim != v.heim { setze(s, g, "home-only", n.heim) } geheim(s, g, "password", &n.mobilwort); geheim(s, g, "pin", &n.pin) }
    if n.port.trim() != v.port.trim() { match n.port.trim().parse::<u32>() { Ok(p) if p > 0 => setze(s, "wireguard", "listen-port", p), _ => weg(s, "wireguard", &["listen-port"]) } }
    if let (Some(x), true) = (&n.gegen, n.gegen != v.gegen) && let Some(w) = s.get("wireguard") && let Some(mut p) = wert::<Vec<Werte>>(w, "peers") && let [e] = p.as_mut_slice() {
        let mut m = Einstellung::from([("g".to_string(), std::mem::take(e))]); setze_text(&mut m, "g", "endpoint", &x.ziel); setze(&mut m, "g", "allowed-ips", teile(&x.netze).map(str::to_string).collect::<Vec<_>>()); match x.wach.trim().parse::<u32>() { Ok(n) if n > 0 => setze(&mut m, "g", "persistent-keepalive", n), _ => weg(&mut m, "g", &["persistent-keepalive"]) }
        *e = m.remove("g").unwrap_or_default(); setze(s, "wireguard", "peers", p)
    }
}
fn ip_einsetzen(s: &mut Einstellung, g: &str, n: &Ip, v: &Ip) {
    if n == v { return } let v6 = g == "ipv6";
    if n.weg != v.weg { setze(s, g, "method", match n.weg { Weg::Auto | Weg::NurAdresse => "auto", Weg::Hand => "manual", Weg::Lokal => "link-local", Weg::Geteilt => "shared", Weg::Aus => "disabled" }); if n.weg == Weg::NurAdresse { setze(s, g, "ignore-auto-dns", true) } else { weg(s, g, &["ignore-auto-dns"]) } }
    // Was zur gewählten Art nicht passt, lehnt der Dienst ab: Es geht darum mit weg
    let hand = matches!(n.weg, Weg::Hand | Weg::Geteilt); let frei = matches!(n.weg, Weg::Auto | Weg::NurAdresse | Weg::Hand);
    if n.adressen != v.adressen || n.weg != v.weg { weg(s, g, &["addresses"]); let a: Vec<Werte> = if hand { teile(&n.adressen).filter_map(|a| adresse(a, v6)).map(|(a, p)| woerterbuch(vec![("address", a.to_string().into()), ("prefix", p.into())])).collect() } else { vec![] }; if a.is_empty() { weg(s, g, &["address-data"]) } else { setze(s, g, "address-data", a) } }
    if n.gateway != v.gateway || n.weg != v.weg { setze_text(s, g, "gateway", if n.weg == Weg::Hand { &n.gateway } else { "" }) }
    if n.dns != v.dns || n.weg != v.weg { weg(s, g, &["dns"]); let d = if frei { dnsliste(&n.dns) } else { vec![] }; if d.is_empty() { weg(s, g, &["dns-data"]) } else { setze(s, g, "dns-data", d) } }
    if n.suche != v.suche || n.weg != v.weg { let d: Vec<String> = if frei { teile(&n.suche).flat_map(str::split_whitespace).map(str::to_string).collect() } else { vec![] }; if d.is_empty() { weg(s, g, &["dns-search"]) } else { setze(s, g, "dns-search", d) } }
    if n.routen != v.routen || n.weg != v.weg {
        // Eine unveränderte Route behält auch, was hier nicht zu sehen ist (Tabelle, Quelladresse …)
        let alt = s.get(g).and_then(|w| wert::<Vec<Werte>>(w, "route-data")).unwrap_or_default(); weg(s, g, &["routes", "route-data"]);
        let r: Vec<Werte> = if frei { teile(&n.routen).filter_map(|r| route(r, v6)).map(|r| { let mut m = alt.iter().find(|a| wert::<String>(a, "dest") == Some(r.ziel.to_string()) && wert::<u32>(a, "prefix") == Some(r.laenge)).map(|a| a.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Werte>()).unwrap_or_default(); m.remove("next-hop"); m.remove("metric");
            m.extend(woerterbuch(vec![("dest", r.ziel.to_string().into()), ("prefix", r.laenge.into())])); if let Some(x) = r.gateway { m.extend(woerterbuch(vec![("next-hop", x.to_string().into())])) }
            if let Some(x) = r.metrik { m.extend(woerterbuch(vec![("metric", x.into())])) } m }).collect() } else { vec![] }; if !r.is_empty() { setze(s, g, "route-data", r) }
    }
    if n.auto_routen != v.auto_routen { setze(s, g, "ignore-auto-routes", !n.auto_routen) }
    if n.nur_hier != v.nur_hier { setze(s, g, "never-default", n.nur_hier) }
    if n.noetig != v.noetig { setze(s, g, "may-fail", !n.noetig) }
    if n.kennung != v.kennung { setze_text(s, g, "dhcp-client-id", &n.kennung) }
    if n.rechnername != v.rechnername { weg(s, g, &["dhcp-send-hostname-v2"]); setze(s, g, "dhcp-send-hostname", n.rechnername) }
    if v6 && n.privat != v.privat { setze(s, g, "ip6-privacy", n.privat) }
    // Nur eigene Ziele und zugleich ein Gateway schliessen sich aus
    if n.nur_hier { weg(s, g, &["gateway"]) }
}
fn woerterbuch(v: Vec<(&str, Value<'static>)>) -> Werte { v.into_iter().filter_map(|(k, v)| Some((k.to_string(), OwnedValue::try_from(v).ok()?))).collect() }
fn firma_einsetzen(s: &mut Einstellung, f: &Firma, vorher: Eap) {
    let g = FIRMA; if f.eap == Eap::Andere { return } setze_text(s, g, "identity", &f.konto); setze(s, g, "eap", vec![match f.eap { Eap::Ttls => "ttls", Eap::Tls => "tls", Eap::Pwd => "pwd", _ => "peap" }.to_string()]); if vorher != f.eap { weg(s, g, &["phase1-peapver", "phase1-peaplabel", "phase1-fast-provisioning", "pac-file"]) }
    if f.eap == Eap::Tls { weg(s, g, &["password", "password-flags", "password-raw", "password-raw-flags", "phase2-auth", "phase2-autheap"]); let zert = if f.zertifikat.is_empty() || p12(&f.schluessel) { &f.schluessel } else { &f.zertifikat };
        // Ein Zertifikat, das nicht als Datei dasteht, hat ein anderes Programm hineingelegt
        if !f.schluessel.is_empty() { setze(s, g, "private-key", datei_bytes(&f.schluessel)); setze(s, g, "client-cert", datei_bytes(zert)) } geheim(s, g, "private-key-password", &f.schluesselwort) }
    else { weg(s, g, &["client-cert", "client-cert-password", "client-cert-password-flags", "private-key", "private-key-password", "private-key-password-flags", "phase2-auth", "phase2-autheap"]); geheim(s, g, "password", &f.wort); if !f.wort.0.is_empty() { weg(s, g, &["password-raw", "password-raw-flags"]) }
        if f.eap != Eap::Pwd { setze(s, g, if f.eap == Eap::Ttls && matches!(f.innen, Innen::Gtc | Innen::Md5) { "phase2-autheap" } else { "phase2-auth" }, f.innen.wort()) } }
    if matches!(f.eap, Eap::Peap | Eap::Ttls) { setze_text(s, g, "anonymous-identity", &f.anonym) } else { weg(s, g, &["anonymous-identity"]) }
    match f.pruefung { _ if f.eap == Eap::Pwd => weg(s, g, &["ca-cert", "ca-path", "system-ca-certs", "domain-suffix-match"]), Pruefung::System => { weg(s, g, &["ca-cert", "ca-path"]); setze(s, g, "system-ca-certs", true) } Pruefung::Datei => { weg(s, g, &["system-ca-certs"]); if !f.ca.is_empty() { setze(s, g, "ca-cert", datei_bytes(&f.ca)) } } Pruefung::Keine => weg(s, g, &["ca-cert", "ca-path", "system-ca-certs"]) }
    if f.eap != Eap::Pwd { setze_text(s, g, "domain-suffix-match", if f.pruefung == Pruefung::Keine { "" } else { &f.domaene }) }
}
/// Ganz neue Verbindung
pub fn neue(a: &Angaben, benutzer: &str) -> Einstellung {
    let mut a = a.clone(); if a.name.trim().is_empty() { a.name = a.ssid.clone() } let mut s = Einstellung::new(); setze(&mut s, "connection", "type", a.art.typ()); s.insert(a.art.typ().into(), Werte::new());
    if a.art == Art::Wlan { setze(&mut s, WLAN, "mode", "infrastructure") }
    if a.art == Art::Mobil { setze(&mut s, "gsm", "auto-config", true) } for g in ["ipv4", "ipv6"] { setze(&mut s, g, "method", "auto") } einsetzen(&mut s, &a, &Angaben::leer(a.art), benutzer); s
}
/// Das WLAN dieses PCs für andere Geräte
pub fn hotspot(s: &mut Einstellung, name: &str, wort: &str, band: Band, benutzer: &str) {
    if s.is_empty() { setze(s, "connection", "type", WLAN); setze(s, "connection", "id", "Hotspot"); setze(s, "connection", "autoconnect", false); setze(s, "connection", "permissions", vec![format!("user:{benutzer}:")]); setze(s, "ipv4", "method", "shared"); setze(s, "ipv6", "method", "ignore") }
    aufraeumen(s); setze(s, WLAN, "mode", "ap"); setze(s, WLAN, "ssid", name.as_bytes().to_vec()); weg(s, WLAN, &["band", "channel"]); match band { Band::Beide => {} Band::Lang => setze(s, WLAN, "band", "bg"), Band::Kurz => setze(s, WLAN, "band", "a") }
    s.remove(SCHUTZ); setze(s, SCHUTZ, "key-mgmt", "wpa-psk"); setze(s, SCHUTZ, "proto", vec!["rsn".to_string()]); setze(s, SCHUTZ, "pairwise", vec!["ccmp".to_string()]); setze(s, SCHUTZ, "group", vec!["ccmp".to_string()]); setze(s, SCHUTZ, "psk", wort.to_string()); setze(s, SCHUTZ, "psk-flags", 0u32);
}
pub fn ist_hotspot(s: &Einstellung) -> bool { s.get(WLAN).and_then(|w| wert::<String>(w, "mode")).as_deref() == Some("ap") }

// ---------------------------------------------------------------------- Anzeigen
/// Kanal und Band aus der Frequenz in MHz
pub fn kanal(mhz: u32) -> Option<(&'static str, u32)> { Some(match mhz { 2484 => ("2,4 GHz", 14), 2412..=2472 => ("2,4 GHz", (mhz - 2407) / 5), 5955..=7115 => ("6 GHz", (mhz - 5950) / 5), 4900..=5895 => ("5 GHz", (mhz - 5000) / 5), _ => return None }) }
/// Text für das Bild, mit dem ein Handy ins WLAN kommt
pub fn teiltext(name: &str, wort: &str, versteckt: bool) -> String { let e = |s: &str| s.chars().flat_map(|c| if matches!(c, '\\' | ';' | ',' | ':' | '"') { vec!['\\', c] } else { vec![c] }).collect::<String>(); format!("WIFI:T:{};S:{};P:{};{};", if wort.is_empty() { "nopass" } else { "WPA" }, e(name), e(wort), if versteckt { "H:true;" } else { "" }) }
/// Zehn Zeichen ohne solche, die man verwechselt (0/O, 1/l)
pub fn zufallswort() -> String { const Z: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789"; let mut b = [0u8; 10]; if std::io::Read::read_exact(&mut match std::fs::File::open("/dev/urandom") { Ok(f) => f, Err(_) => return String::new() }, &mut b).is_err() { return String::new() } b.iter().map(|b| Z[(b % 32) as usize] as char).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[(&str, &[(&str, Value<'static>)])]) -> Einstellung { v.iter().map(|(g, w)| (g.to_string(), woerterbuch(w.iter().map(|(k, v)| (*k, v.try_clone().unwrap())).collect()))).collect() }
    fn adr(a: &str, p: u32) -> Vec<Werte> { vec![woerterbuch(vec![("address", a.to_string().into()), ("prefix", p.into())])] }
    fn txt(e: &Einstellung, g: &str, k: &str) -> Option<String> { e.get(g).and_then(|w| wert(w, k)) }
    fn kabel() -> Einstellung { s(&[("connection", &[("id", "Büro".into()), ("uuid", "u-1".into()), ("type", KABEL.into()), ("timestamp", 5u64.into())]), (KABEL, &[("mac-address", vec![2u8, 0, 0, 0, 0, 1].into())]), ("ipv4", &[("method", "auto".into()), ("addresses", Vec::<Vec<u32>>::new().into()), ("dns", Vec::<u32>::new().into())]), ("ipv6", &[("method", "auto".into())])]) }
    fn aendern(e: &mut Einstellung, f: impl Fn(&mut Angaben)) -> Angaben { let vor = Angaben::lesen(e).unwrap(); let mut neu = vor.clone(); f(&mut neu); pruefen(&neu, Some(&vor)).unwrap(); einsetzen(e, &neu, &vor, "anna"); let mut soll = neu.clone(); soll.wort = Geheim::default(); soll.firma.wort = Geheim::default(); soll.firma.schluesselwort = Geheim::default(); let ist = Angaben::lesen(e).unwrap(); assert_eq!(ist, soll); ist }
    #[test] fn ohne_aenderung_bleibt_alles() { let mut e = kabel(); let vor = Angaben::lesen(&e).unwrap(); let alt = format!("{:?}", { let mut x = e.clone(); aufraeumen(&mut x); let mut v: Vec<_> = x["connection"].keys().cloned().collect(); v.sort(); v }); einsetzen(&mut e, &vor, &vor, "anna"); let mut v: Vec<_> = e["connection"].keys().cloned().collect(); v.sort(); assert_eq!(format!("{v:?}"), alt); assert!(e[KABEL].contains_key("mac-address") && !e["ipv4"].contains_key("addresses")) }
    #[test] fn von_hand_und_zurueck() {
        let mut e = kabel(); aendern(&mut e, |a| { a.v4 = Ip { weg: Weg::Hand, adressen: "192.168.1.20/24, 10.0.0.5/8".into(), gateway: "192.168.1.1".into(), dns: "1.1.1.1, 9.9.9.9".into(), suche: "firma.ch".into(), routen: "10.9.0.0/16 192.168.1.2 50".into(), ..Default::default() }; a.dot = 1; a.mtu = "1400".into(); a.mac = Mac::Zufall; a.wecken = MAGISCH; a.tempo = 1000; a.rang = 10; a.auto = false; a.getaktet = 1; });
        assert_eq!(txt(&e, "ipv4", "method").as_deref(), Some("manual")); assert_eq!(wert::<Vec<Werte>>(&e["ipv4"], "address-data").unwrap().len(), 2); assert_eq!(wert::<Vec<String>>(&e["ipv4"], "dns-data").unwrap(), ["1.1.1.1", "9.9.9.9"]); assert_eq!(wert::<i32>(&e["connection"], "dns-over-tls"), Some(1)); assert_eq!(wert::<u32>(&e[KABEL], "wake-on-lan"), Some(64)); assert_eq!(txt(&e, KABEL, "assigned-mac-address").as_deref(), Some("random"));
        let r = &wert::<Vec<Werte>>(&e["ipv4"], "route-data").unwrap()[0]; assert_eq!((wert::<String>(r, "dest").unwrap().as_str(), wert::<u32>(r, "metric")), ("10.9.0.0", Some(50))); assert_eq!(txt(&e, "connection", "uuid").as_deref(), Some("u-1"));
        // Zurück auf automatisch: Adressen und Gateway müssen weg, sonst lehnt der Dienst ab
        let vor = Angaben::lesen(&e).unwrap(); let mut neu = vor.clone(); neu.v4.weg = Weg::Auto; einsetzen(&mut e, &neu, &vor, "anna"); for k in ["address-data", "gateway", "ignore-auto-dns"] { assert!(!e["ipv4"].contains_key(k), "{k}") } assert!(e["ipv4"].contains_key("dns-data"));
        for w in [Weg::Lokal, Weg::Aus, Weg::Geteilt] { let vor = Angaben::lesen(&e).unwrap(); let mut neu = vor.clone(); neu.v4.weg = w; pruefen(&neu, Some(&vor)).unwrap(); einsetzen(&mut e, &neu, &vor, "anna"); for k in ["dns-data", "dns-search", "route-data", "gateway"] { assert!(!e["ipv4"].contains_key(k), "{w:?} {k}") } }
    }
    #[test] fn fremde_angaben_an_routen_bleiben() { let mut e = kabel(); setze(&mut e, "ipv4", "route-data", vec![woerterbuch(vec![("dest", "10.0.0.0".into()), ("prefix", 8u32.into()), ("next-hop", "192.168.1.9".into()), ("table", 77u32.into())])]); aendern(&mut e, |a| a.v4.routen = "10.0.0.0/8 192.168.1.8, 10.8.0.0/16".into()); let r = wert::<Vec<Werte>>(&e["ipv4"], "route-data").unwrap(); assert_eq!((r.len(), wert::<u32>(&r[0], "table"), wert::<String>(&r[0], "next-hop").as_deref()), (2, Some(77), Some("192.168.1.8"))) }
    #[test] fn alte_formen_gehen_vor_und_fallen_weg() { let mut e = kabel(); setze(&mut e, "ipv4", "addresses", vec![vec![1u32, 24, 0]]); setze(&mut e, "ipv4", "address-data", adr("192.168.1.9", 24)); setze(&mut e, KABEL, "cloned-mac-address", vec![2u8, 0, 0, 0, 0, 9]); aufraeumen(&mut e); assert!(!e["ipv4"].contains_key("addresses") && e["ipv4"].contains_key("address-data")); assert_eq!(Angaben::lesen(&e).unwrap().mac, Mac::Eigen); aendern(&mut e, |a| (a.mac, a.mac_eigen) = (Mac::Standard, String::new())); assert!(!e[KABEL].contains_key("cloned-mac-address")) }
    #[test] fn wlan_behaelt_und_wechselt_den_schutz() {
        let mut e = s(&[("connection", &[("id", "Bergblick".into()), ("type", WLAN.into()), ("permissions", vec!["user:anna:".to_string()].into())]), (WLAN, &[("ssid", b"Bergblick".to_vec().into()), ("mode", "infrastructure".into()), ("security", SCHUTZ.into())]), (SCHUTZ, &[("key-mgmt", "wpa-psk".into())]), ("ipv4", &[("method", "auto".into())]), ("ipv6", &[("method", "auto".into())])]);
        dazu(&mut e, &s(&[(SCHUTZ, &[("psk", "geheim-1234".into())]), ("802-1x", &[("password", "x".into())])])); assert_eq!(txt(&e, SCHUTZ, "psk").as_deref(), Some("geheim-1234")); assert!(!e.contains_key(FIRMA));
        aendern(&mut e, |a| { a.name = "Zuhause".into(); a.band = Band::Kurz; a.bssid = "02:aa:bb:cc:dd:ee".to_uppercase(); a.alle = true }); assert_eq!(txt(&e, SCHUTZ, "psk").as_deref(), Some("geheim-1234"), "ein unberührtes Passwort geht nie verloren"); assert_eq!(wert::<Vec<String>>(&e["connection"], "permissions"), Some(vec![]));
        aendern(&mut e, |a| a.wort = Geheim("neues-Wort".into())); assert_eq!(txt(&e, SCHUTZ, "psk").as_deref(), Some("neues-Wort"));
        let vor = Angaben::lesen(&e).unwrap(); let mut neu = vor.clone(); neu.schutz = Schutz::Wpa3; assert_eq!(pruefen(&neu, Some(&vor)).unwrap_err().0, Blatt::Zugang);
        aendern(&mut e, |a| { a.schutz = Schutz::Firma; a.firma = Firma { konto: "anna@firma.ch".into(), wort: Geheim("w".into()), pruefung: Pruefung::Datei, ca: "/home/anna/ca.pem".into(), domaene: "radius.firma.ch".into(), ..Default::default() } }); assert!(!e[SCHUTZ].contains_key("psk")); assert_eq!(txt(&e, FIRMA, "phase2-auth").as_deref(), Some("mschapv2")); assert_eq!(wert::<Vec<u8>>(&e[FIRMA], "ca-cert").unwrap(), b"file:///home/anna/ca.pem\0"); assert_eq!(txt(&e, FIRMA, "password").as_deref(), Some("w"));
        // Von PEAP zu TTLS bleibt das Passwort, zu TLS nicht
        aendern(&mut e, |a| (a.firma.eap, a.firma.innen) = (Eap::Ttls, Innen::Gtc)); assert_eq!((txt(&e, FIRMA, "password").as_deref(), txt(&e, FIRMA, "phase2-autheap").as_deref(), txt(&e, FIRMA, "phase2-auth")), (Some("w"), Some("gtc"), None));
        let vor = Angaben::lesen(&e).unwrap(); let mut neu = vor.clone(); neu.firma = Firma { eap: Eap::Tls, schluessel: "/home/anna/ich.p12".into(), schluesselwort: Geheim("p".into()), ..neu.firma }; pruefen(&neu, Some(&vor)).unwrap(); einsetzen(&mut e, &neu, &vor, "anna"); assert_eq!(wert::<Vec<u8>>(&e[FIRMA], "client-cert"), wert::<Vec<u8>>(&e[FIRMA], "private-key")); assert!(!e[FIRMA].contains_key("password"));
        aendern(&mut e, |a| (a.schutz, a.firma) = (Schutz::Offen, Firma::default())); assert!(!e.contains_key(SCHUTZ) && !e.contains_key(FIRMA) && !e[WLAN].contains_key("security"));
    }
    #[test] fn wireguard_behaelt_seine_schluessel() {
        let g = |z: &str| woerterbuch(vec![("public-key", "A=".into()), ("endpoint", z.to_string().into()), ("allowed-ips", vec!["0.0.0.0/0".to_string()].into())]); let mut e = s(&[("connection", &[("id", "vpn".into()), ("type", "wireguard".into())]), ("wireguard", &[("peers", vec![g("vpn.test:51820")].into())]), ("ipv4", &[("method", "manual".into()), ("address-data", adr("10.8.0.2", 24).into())])]);
        let geheim = s(&[("wireguard", &[("private-key", "P=".into()), ("peers", vec![woerterbuch(vec![("public-key", "A=".into()), ("preshared-key", "S=".into())])].into())])]); dazu(&mut e, &geheim); aendern(&mut e, |a| a.gegen = Some(Gegen { ziel: "[2001:db8::1]:51820".into(), netze: "10.0.0.0/8, ::/0".into(), wach: "25".into() }));
        let p = &wert::<Vec<Werte>>(&e["wireguard"], "peers").unwrap()[0]; assert_eq!((wert::<String>(p, "preshared-key").as_deref(), wert::<u32>(p, "persistent-keepalive"), txt(&e, "wireguard", "private-key").as_deref()), (Some("S="), Some(25), Some("P=")));
    }
    #[test] fn eingaben_mit_fehlern() {
        let pr = |f: &dyn Fn(&mut Angaben)| { let mut a = Angaben::neu(Art::Kabel); a.name = "x".into(); f(&mut a); pruefen(&a, None).err() }; let hand = |a: &str, g: &str| { let (a, g) = (a.to_string(), g.to_string()); pr(&move |x| x.v4 = Ip { weg: Weg::Hand, adressen: a.clone(), gateway: g.clone(), ..Default::default() }).map(|f| f.1) };
        assert_eq!(hand("192.168.1.20/24", "192.168.1.1"), None); assert_eq!(hand("192.168.1.20/255.255.255.0", ""), None); assert_eq!(hand("192.168.1.20 255.255.255.0", ""), None); assert_eq!(hand("5.9.1.2/32", "10.0.0.1"), None);
        for (a, g) in [("", ""), ("192.168.1.20", ""), ("192.168.1.300/24", ""), ("192.168.1.0/24", ""), ("192.168.1.255/24", ""), ("127.0.0.1/8", ""), ("192.168.1.20/33", ""), ("192.168.1.20/255.0.255.0", ""), ("192.168.1.20/24", "192.168.2.1"), ("192.168.1.20/24", "192.168.1.20"), ("192.168.1.20/24", "router"), ("192.168.1.20/24", "fe80::1"), ("fd00::1/64", "")] { assert!(hand(a, g).is_some(), "{a} {g}") }
        assert!(pr(&|a| a.name = " ".into()).is_some()); assert_eq!(pr(&|a| (a.v4.weg, a.v6.weg) = (Weg::Aus, Weg::Aus)).unwrap().0, Blatt::V4); assert_eq!(pr(&|a| a.v6 = Ip { weg: Weg::Hand, adressen: "fd00::5/64".into(), gateway: "fe80::1".into(), ..Default::default() }), None);
        for (d, gut) in [("1.1.1.1 9.9.9.9", true), ("1.1.1.1#one.one.one.one", true), ("2606:4700:4700::1111", false), ("dns", false)] { assert_eq!(pr(&|a| a.v4.dns = d.into()).is_none(), gut, "{d}") } assert!(pr(&|a| a.v4.weg = Weg::NurAdresse).is_some());
        for (r, gut) in [("10.0.0.0/8 192.168.1.1 100", true), ("10.0.0.0/8", true), ("10.0.0.0", false), ("10.0.0.0/8 x", false), ("10.0.0.0/8 1.1.1.1 2 3", false)] { assert_eq!(pr(&|a| a.v4.routen = r.into()).is_none(), gut, "{r}") } for (m, gut) in [("", true), ("1500", true), ("9000", true), ("100", false), ("x", false)] { assert_eq!(pr(&|a| a.mtu = m.into()).is_none(), gut, "{m}") }
        for (m, gut) in [("02:12:34:56:78:9a", true), ("02-12-34-56-78-9a", true), ("01:12:34:56:78:9a", false), ("00:00:00:00:00:00", false), ("02:12", false), ("äö:12:34:56:78", false)] { assert_eq!(pr(&|a| (a.mac, a.mac_eigen) = (Mac::Eigen, m.into())).is_none(), gut, "{m}") } for (d, gut) in [("firma.ch, home.arpa", true), ("~.", true), ("a..b", false), ("fir ma!", false)] { assert_eq!(pr(&|a| a.v4.suche = d.into()).is_none(), gut, "{d}") }
        let w = |f: &dyn Fn(&mut Angaben)| { let mut a = Angaben::neu(Art::Wlan); (a.ssid, a.schutz, a.wort) = ("Netz".into(), Schutz::Wpa, Geheim("12345678".into())); f(&mut a); pruefen(&a, None).err() }; assert_eq!(w(&|_| ()), None); assert!(w(&|a| a.ssid = String::new()).is_some() && w(&|a| a.ssid = "ä".repeat(17)).is_some() && w(&|a| a.wort = Geheim("kurz".into())).is_some() && w(&|a| a.schutz = Schutz::Firma).is_some()); assert_eq!(w(&|a| (a.schutz, a.wort) = (Schutz::Offen, Geheim::default())), None);
        assert!(ziel("vpn.test:51820") && ziel("[fd00::1]:1") && !ziel("vpn.test") && !ziel("fd00::1:51820") && !ziel("a b:1") && !ziel("x:0"));
    }
    #[test] fn neue_verbindungen() {
        let mut a = Angaben::neu(Art::Wlan); (a.ssid, a.versteckt, a.schutz, a.wort) = ("Keller".into(), true, Schutz::Wpa3, Geheim("wort".into())); let e = neue(&a, "anna"); assert_eq!((txt(&e, "connection", "id").as_deref(), txt(&e, SCHUTZ, "key-mgmt").as_deref(), wert::<bool>(&e[WLAN], "hidden")), (Some("Keller"), Some("sae"), Some(true))); assert_eq!(wert::<Vec<String>>(&e["connection"], "permissions").unwrap(), ["user:anna:"]); assert_eq!(wert::<Vec<u8>>(&e[WLAN], "ssid").unwrap(), b"Keller");
        let mut a = Angaben::neu(Art::Kabel); a.name = "Labor".into(); let e = neue(&a, "anna"); assert!(!e["connection"].contains_key("permissions") && e.contains_key(KABEL)); let mut h = Einstellung::new(); hotspot(&mut h, "PC", "12345678", Band::Lang, "anna"); assert!(ist_hotspot(&h) && !ist_hotspot(&e)); assert_eq!(txt(&h, "ipv4", "method").as_deref(), Some("shared")); hotspot(&mut h, "PC 2", "87654321", Band::Beide, "anna"); assert!(!h[WLAN].contains_key("band") && txt(&h, SCHUTZ, "psk").as_deref() == Some("87654321"));
    }
    #[test] fn anzeigen() {
        assert_eq!((kanal(2437), kanal(5180), kanal(5955), kanal(0)), (Some(("2,4 GHz", 6)), Some(("5 GHz", 36)), Some(("6 GHz", 1)), None)); assert_eq!(teiltext("Berg;blick", "a:b\\c", true), "WIFI:T:WPA;S:Berg\\;blick;P:a\\:b\\\\c;H:true;;"); assert_eq!(teiltext("Gast", "", false), "WIFI:T:nopass;S:Gast;P:;;"); let w = zufallswort(); assert!(w.len() == 10 && w != zufallswort());
        let a = Angaben { wort: Geheim("sehr-geheim".into()), pin: Geheim("1234".into()), ..Angaben::neu(Art::Wlan) }; let t = format!("{a:?}"); assert!(!t.contains("sehr-geheim") && !t.contains("1234") && a.geheimes());
    }
}
