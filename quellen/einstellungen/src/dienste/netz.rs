// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kabel, WLAN, Mobilfunk, VPN und Hotspot über NetworkManager. Die Rechte prüft der Dienst selbst (polkit).
//! Eine geänderte Verbindung, die danach nicht mehr zustande kommt, bekommt sofort ihre alten Angaben zurück.
use super::*;
use crate::netz::{self, Angaben, Art, Band, Einstellung, SCHUTZ, WLAN};
use kern::vpn::{Stand as VpnStand, Vpn};
use std::time::Instant;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, Structure};
const NM: &str = "org.freedesktop.NetworkManager"; const PFAD: &str = "/org/freedesktop/NetworkManager"; const EINST: &str = "/org/freedesktop/NetworkManager/Settings"; const EINSTDIENST: &str = "org.freedesktop.NetworkManager.Settings"; const VERB: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const GERAET: &str = "org.freedesktop.NetworkManager.Device"; const FUNK: &str = "org.freedesktop.NetworkManager.Device.Wireless"; const SENDER: &str = "org.freedesktop.NetworkManager.AccessPoint"; const AKTIV: &str = "org.freedesktop.NetworkManager.Connection.Active";
/// Das Gerät kann selbst Sender sein
const KANN_SENDEN: u32 = 0x40;

/// Alles, was NetworkManager weiss, mit einer einzigen Frage
struct Stand(HashMap<String, HashMap<String, Werte>>);
/// Verbindung, die steht oder gerade kommt: eigener Pfad und Gerät
#[derive(Clone, Debug, Default)] struct Lauf { pfad: String, geraet: String }
impl Stand {
    async fn lesen(c: &Connection) -> Result<Self, Fehler> {
        let v: HashMap<OwnedObjectPath, HashMap<String, Werte>> = tokio::time::timeout(Duration::from_secs(8), c.call_method(Some(NM), "/org/freedesktop", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())).await??.body().deserialize()?; Ok(Self(v.into_iter().map(|(p, o)| (p.to_string(), o)).collect()))
    }
    fn teil(&self, p: &str, was: &str) -> Option<&Werte> { self.0.get(p)?.get(was) }
    fn wert<T: TryFrom<OwnedValue>>(&self, k: &str) -> Option<T> { self.teil(PFAD, NM).and_then(|w| wert(w, k)) }
    fn liste(w: Option<&Werte>, k: &str) -> Vec<String> { w.and_then(|w| wert::<Vec<OwnedObjectPath>>(w, k)).unwrap_or_default().into_iter().map(|p| p.to_string()).collect() }
    /// (Pfad, Art, Zustand, Werte) in der Reihenfolge des Dienstes
    fn geraete(&self) -> Vec<(String, u32, u32, &Werte)> { Self::liste(self.teil(PFAD, NM), "Devices").into_iter().filter_map(|p| { let w = self.teil(&p, GERAET)?; Some((p, wert(w, "DeviceType").unwrap_or(0), wert(w, "State").unwrap_or(0), w)) }).collect() }
    /// Laufende Verbindungen nach dem Pfad ihrer Einstellung
    fn laeufe(&self) -> HashMap<String, Lauf> { Self::liste(self.teil(PFAD, NM), "ActiveConnections").into_iter().filter_map(|p| { let w = self.teil(&p, AKTIV)?; let stand: u32 = wert(w, "State").unwrap_or(0); (stand == 1 || stand == 2).then(|| Some((pfad_aus(w, "Connection")?, Lauf { geraet: Self::liste(Some(w), "Devices").into_iter().next().unwrap_or("/".into()), pfad: p })))? }).collect() }
}
fn pfad_aus(w: &Werte, k: &str) -> Option<String> { wert::<OwnedObjectPath>(w, k).map(|p| p.to_string()).filter(|p| p != "/") }
fn pfad(s: &str) -> Result<ObjectPath<'_>, Fehler> { Ok(ObjectPath::try_from(s)?) }
/// Aufruf mit Antwort, bei dem der Dienst nach dem Passwort fragen darf
async fn rufen<B: serde::Serialize + zbus::zvariant::DynamicType, R: for<'d> zbus::zvariant::DynamicDeserialize<'d>>(c: &Connection, p: &str, schnittstelle: &str, was: &str, b: &B) -> Result<R, Fehler> {
    zbus::Proxy::new(c, NM, p.to_owned(), schnittstelle.to_owned()).await?.call_with_flags::<_, _, R>(was.to_owned(), zbus::proxy::MethodFlags::AllowInteractiveAuth.into(), b).await?.ok_or_else(|| "keine Antwort".into())
}

fn ssid(w: &Werte) -> String { wert::<Vec<u8>>(w, "Ssid").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() }
/// (gesichert, Firmennetz, nur WPA3)
fn verfahren(flags: u32, wpa: u32, rsn: u32) -> (bool, bool, bool) { let k = wpa | rsn; (flags & 1 != 0 || k & 0x700 != 0 || k & 0x2000 != 0, k & 0x200 != 0 && k & 0x500 == 0, k & 0x400 != 0 && k & 0x100 == 0) }
fn ap_verfahren(w: &Werte) -> (bool, bool, bool) { let z = |k| wert::<u32>(w, k).unwrap_or(0); verfahren(z("Flags"), z("WpaFlags"), z("RsnFlags")) }
fn wlan_name(s: &Einstellung) -> Option<String> { s.get(WLAN).and_then(|w| wert::<Vec<u8>>(w, "ssid")).map(|b| String::from_utf8_lossy(&b).into_owned()) }
async fn holen(c: &Connection, p: &str) -> Result<Einstellung, Fehler> { Ok(c.call_method(Some(NM), p, Some(VERB), "GetSettings", &()).await?.body().deserialize()?) }
async fn verbindungen(c: &Connection) -> Result<Vec<(String, Einstellung)>, Fehler> {
    let v: Vec<OwnedObjectPath> = c.call_method(Some(NM), EINST, Some(EINSTDIENST), "ListConnections", &()).await?.body().deserialize()?; let mut aus = vec![]; for p in v { if let Ok(s) = holen(c, p.as_str()).await { aus.push((p.to_string(), s)) } } Ok(aus)
}

/// Adressen mit Netzlänge, Gateways und DNS-Server eines Geräts
fn adressen(s: &Stand, g: &Werte, n: &mut Netzgeraet) {
    for (k, i, v6) in [("Ip4Config", "org.freedesktop.NetworkManager.IP4Config", false), ("Ip6Config", "org.freedesktop.NetworkManager.IP6Config", true)] {
        let Some(w) = pfad_aus(g, k).and_then(|p| s.teil(&p, i)) else { continue }; let mut a: Vec<String> = wert::<Vec<Werte>>(w, "AddressData").unwrap_or_default().iter().filter_map(|a| Some(format!("{}/{}", wert::<String>(a, "address")?, wert::<u32>(a, "prefix")?))).collect();
        // Die Adresse, die nur im eigenen Netz gilt, zuletzt
        a.sort_by_key(|a| a.starts_with("fe80")); if v6 { n.v6 = a } else { n.v4 = a } n.gateway.extend(wert::<String>(w, "Gateway").filter(|g| !g.is_empty()));
        if v6 { n.dns.extend(wert::<Vec<Vec<u8>>>(w, "Nameservers").unwrap_or_default().into_iter().filter_map(|b| <[u8; 16]>::try_from(b).ok()).map(|b| std::net::Ipv6Addr::from(b).to_string())) } else { n.dns.extend(wert::<Vec<Werte>>(w, "NameserverData").unwrap_or_default().iter().filter_map(|d| wert::<String>(d, "address"))) }
    }
}
fn zaehler(schnitt: &str) -> Option<(u64, u64)> { if schnitt.is_empty() || schnitt.contains('/') { return None } let l = |n: &str| std::fs::read_to_string(format!("/sys/class/net/{schnitt}/statistics/{n}")).ok()?.trim().parse().ok(); Some((l("rx_bytes")?, l("tx_bytes")?)) }
fn geraet(s: &Stand, p: &str, art: u32, zustand: u32, g: &Werte) -> Netzgeraet {
    let mut n = Netzgeraet { pfad: p.into(), name: wert(g, "Interface").unwrap_or_default(), mac: wert(g, "HwAddress").unwrap_or_default(), ..Default::default() }; let kabel = s.teil(p, "org.freedesktop.NetworkManager.Device.Wired");
    n.stand = match zustand { 100 => Netzstand::Verbunden, 40..100 => Netzstand::Verbindet, 30 | 110 | 120 => Netzstand::Getrennt, 20 if kabel.is_some_and(|w| wert(w, "Carrier") == Some(false)) => Netzstand::KeinKabel, _ => Netzstand::Aus };
    n.verb = pfad_aus(g, "ActiveConnection").and_then(|a| s.teil(&a, AKTIV)).and_then(|a| pfad_aus(a, "Connection")).unwrap_or_default();
    if n.stand == Netzstand::Verbunden { adressen(s, g, &mut n); n.daten = zaehler(&wert::<String>(g, "IpInterface").filter(|i| !i.is_empty()).unwrap_or_else(|| n.name.clone())); n.tempo = kabel.and_then(|w| wert(w, "Speed")).unwrap_or(0) }
    if art == 2 && n.stand == Netzstand::Verbunden && let Some(f) = s.teil(p, FUNK) { n.tempo = wert::<u32>(f, "Bitrate").unwrap_or(0) / 1000; if let Some(a) = pfad_aus(f, "ActiveAccessPoint").and_then(|a| s.teil(&a, SENDER)) { (n.ssid, n.signal, n.mhz, n.bssid) = (ssid(a), wert(a, "Strength").unwrap_or(0), wert(a, "Frequency").unwrap_or(0), wert(a, "HwAddress").unwrap_or_default()) } }
    n
}
/// Anbieter und Signal kennt nur der ModemManager
async fn modem(c: &Connection, n: &mut Netzgeraet, g: &Werte) {
    let Some(p) = wert::<String>(g, "Udi").filter(|u| u.starts_with("/org/freedesktop/ModemManager1/")) else { return }; const MM: &str = "org.freedesktop.ModemManager1";
    if let Ok(w) = alle_werte(c, MM, &p, "org.freedesktop.ModemManager1.Modem").await { n.pin = wert::<i32>(&w, "State") == Some(2); if let Some(u32_signal) = wert::<Structure>(&w, "SignalQuality").and_then(|s| u32::try_from(s.fields().first()?).ok()) { n.signal = u32_signal.min(100) as u8 } }
    if let Ok(w) = alle_werte(c, MM, &p, "org.freedesktop.ModemManager1.Modem.Modem3gpp").await { n.anbieter = wert(&w, "OperatorName").unwrap_or_default() }
}
/// Name dieses PCs, so wie ihn der Benutzer geschrieben hat
fn rechner() -> String { let l = |p: &str| std::fs::read_to_string(p).unwrap_or_default(); l("/etc/machine-info").lines().find_map(|z| z.strip_prefix("PRETTY_HOSTNAME=")).map(|n| n.trim_matches('"').to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| l("/proc/sys/kernel/hostname").trim().into()) }

fn v4(s: &Stand, w: &Werte) -> Vec<String> { pfad_aus(w, "Ip4Config").and_then(|p| wert::<Vec<Werte>>(s.teil(&p, "org.freedesktop.NetworkManager.IP4Config")?, "AddressData")).unwrap_or_default().iter().filter_map(|a| wert(a, "address")).collect() }
/// Laufende VPN anderer Programme: eine Verbindung, die nirgends gespeichert ist, oder ein Tunnel ganz ohne NetworkManager
fn fremdvpn(s: &Stand) -> Vec<Fremdvpn> {
    let (mut v, mut belegt, mut eigene) = (vec![], vec![], vec![]); let geraete = s.geraete(); let schnitt = |w: &Werte| wert::<String>(w, "Interface").unwrap_or_default();
    for lauf in Stand::liste(s.teil(PFAD, NM), "ActiveConnections") {
        let Some(a) = s.teil(&lauf, AKTIV) else { continue }; let art = wert::<String>(a, "Type").unwrap_or_default(); if !matches!(art.as_str(), "vpn" | "wireguard") || wert::<u32>(a, "StateFlags").unwrap_or(0) & 0x80 != 0 { continue }
        let stand = match wert::<u32>(a, "State") { Some(1) => VpnStand::Verbindet, Some(2) => VpnStand::An, _ => continue }; let Some(verbindung) = pfad_aus(a, "Connection") else { continue }; let mut n = String::new();
        // WireGuard ist selbst das Gerät; bei den übrigen steht hier das Kabel oder WLAN darunter, den Tunnel erkennt man an der Adresse
        if art == "wireguard" { let g = Stand::liste(Some(a), "Devices").into_iter().next(); n = geraete.iter().find(|x| Some(&x.0) == g.as_ref()).map(|x| schnitt(x.3)).unwrap_or_default(); belegt.push(n.clone()) } else { eigene.extend(v4(s, a)) }
        if s.teil(&verbindung, VERB).and_then(|w| wert::<u32>(w, "Flags")).unwrap_or(0) & 1 != 0 { v.push(Vpn { name: wert(a, "Id").unwrap_or_default(), stand, schnitt: n, verbindung, lauf }) }
    }
    belegt.extend(geraete.iter().filter(|g| v4(s, g.3).iter().any(|a| eigene.contains(a))).map(|g| schnitt(g.3))); kern::vpn::dazu(&mut v, kern::vpn::schnittstellen(), &belegt); if v.is_empty() { return vec![] }
    let apps = kern::apps::alle(); v.into_iter().map(|vpn| Fremdvpn { app: vpn.anbieter().and_then(|a| a.app(&apps)).map(|a| (a.id.clone(), a.name.clone())), vpn }).collect()
}

pub async fn lesen() -> Result<Netz, Fehler> {
    let c = systembus().await?; let mut n = Netz { proxy: proxy::lesen(), rechner: rechner(), ..Default::default() }; let s = match Stand::lesen(c).await { Ok(s) => s, Err(_) if !gibt_es(c, NM).await => return Ok(n), Err(e) => return Err(e) }; let ja = |k: &str| s.wert(k).unwrap_or(false);
    (n.da, n.an, n.internet, n.wlan_an, n.mobil_an, n.wlan_gesperrt) = (true, ja("NetworkingEnabled"), s.wert("Connectivity").unwrap_or(0), ja("WirelessEnabled"), ja("WwanEnabled"), !s.wert("WirelessHardwareEnabled").unwrap_or(true)); let laeufe = s.laeufe(); let mut aps: HashMap<String, Wlan> = HashMap::new();
    for p in Stand::liste(s.teil(EINST, EINSTDIENST), "Connections") {
        // Was ein anderes Programm nur vorübergehend angelegt hat, lässt sich nicht einstellen
        let flags = s.teil(&p, VERB).and_then(|w| wert::<u32>(w, "Flags")).unwrap_or(0); if flags & 8 != 0 { continue } let Ok(e) = holen(c, &p).await else { continue }; let Some(k) = e.get("connection") else { continue }; let Some(art) = Art::aus(&wert::<String>(k, "type").unwrap_or_default()) else { continue };
        // 1 = nirgends gespeichert: So legen die Apps der VPN-Anbieter ihre Verbindung an
        if flags & 1 != 0 && matches!(art, Art::WireGuard | Art::Vpn) { continue }
        let (name, lauf) = (wert(k, "id").unwrap_or_default(), laeufe.contains_key(&p)); let v = Verbindung { name, art, an: lauf, auto: wert(k, "autoconnect").unwrap_or(true), ssid: wlan_name(&e).unwrap_or_default(), zuletzt: wert(k, "timestamp").unwrap_or(0), pfad: p };
        if netz::ist_hotspot(&e) { if n.hotspot.is_none() || lauf { n.hotspot = Some(Hotspot { pfad: v.pfad, name: v.ssid, an: lauf }) } } else { n.verbindungen.push(v) }
    }
    n.fremdvpn = fremdvpn(&s); let sendet = |g: &Netzgeraet| n.hotspot.as_ref().is_some_and(|h| h.an && h.pfad == g.verb); let (mut kabel, mut wlan, mut mobil) = (vec![], vec![], vec![]);
    for (p, art, zustand, w) in s.geraete() {
        if zustand == 10 && n.an { continue }
        match art {
            1 => kabel.push(geraet(&s, &p, art, zustand, w)), 8 => { let mut g = geraet(&s, &p, art, zustand, w); modem(c, &mut g, w).await; mobil.push(g) }
            2 => { let mut g = geraet(&s, &p, art, zustand, w); let f = s.teil(&p, FUNK); n.kann_hotspot |= f.and_then(|f| wert::<u32>(f, "WirelessCapabilities")).unwrap_or(0) & KANN_SENDEN != 0; let selbst = sendet(&g);
                for a in Stand::liste(f, "AccessPoints") { let Some(x) = s.teil(&a, SENDER) else { continue }; let name = ssid(x); if name.is_empty() || selbst && name == g.ssid { continue } let (st, v, hier) = (wert::<u8>(x, "Strength").unwrap_or(0) / 10 * 10, ap_verfahren(x), g.stand == Netzstand::Verbunden && name == g.ssid);
                    aps.entry(name.clone()).and_modify(|x| x.staerke = x.staerke.max(st)).or_insert(Wlan { name, staerke: st, gesichert: v.0, firma: v.1, aktiv: hier, bekannt: false }); }
                if selbst { (g.stand, g.ssid) = (Netzstand::Getrennt, String::new()) } wlan.push(g) }
            _ => {} }
    }
    (n.kabel, n.wlan, n.mobil) = (kabel, wlan, mobil); for v in n.verbindungen.iter().filter(|v| v.art == Art::Wlan) { if let Some(a) = aps.get_mut(&v.ssid) { a.bekannt = true } }
    n.verbindungen.sort_by_cached_key(|v| (v.name.to_lowercase(), v.pfad.clone())); n.netze = aps.into_values().collect(); /* Stärke nur in groben Stufen, sonst springen die Zeilen dauernd */ n.netze.sort_by(|a, b| b.aktiv.cmp(&a.aktiv).then(b.bekannt.cmp(&a.bekannt)).then((b.staerke / 34).cmp(&(a.staerke / 34))).then_with(|| a.name.cmp(&b.name)));
    // Flugmodus heisst: Alles, was funkt, ist aus. Mit nur einer Art Funk wäre es derselbe Schalter ein zweites Mal
    let blau = bluetooth::stand(c).await; let funk: Vec<bool> = [(!n.wlan.is_empty()).then_some(n.wlan_an), (!n.mobil.is_empty()).then_some(n.mobil_an), blau].into_iter().flatten().collect(); n.flug = (funk.len() > 1 && (!n.wlan.is_empty() || !n.mobil.is_empty())).then(|| !funk.contains(&true)); Ok(n)
}

// ---------------------------------------------------------------------- Ein, aus, verbinden, trennen
/// Was am Gerät als Grund steht, in Worten
const GRUENDE: [(&[u32], &str); 8] = [(&[5, 6, 15, 16, 17], "Das Netz hat keine Adresse vergeben. Läuft der Router?"), (&[7, 8, 9, 10, 11], ABGELEHNT), (&[18, 19], "Der Hotspot liess sich nicht starten"), (&[29, 30, 31, 32, 33], "Der Mobilfunkanbieter hat abgelehnt. Stimmt der Zugangspunkt (APN)?"), (&[34, 46, 47, 48, 59], "Die SIM-Karte braucht die richtige PIN"), (&[40], "Kein Kabel eingesteckt"), (&[45], "Keine SIM-Karte eingelegt"), (&[53], "Dieses Netz ist gerade nicht in Reichweite")];
pub const ABGELEHNT: &str = "Die Anmeldung wurde abgelehnt. Stimmt das Passwort?"; const DOPPELT: &str = "Diese Adresse benutzt schon ein anderes Gerät"; const NICHTS: &str = "Die Verbindung kam nicht zustande"; const STUMM: &str = "Das Netz antwortet nicht"; pub const NUR_DORT: &str = "Trennen geht nur in dem Programm, das es verbunden hat";
pub fn texte() -> impl Iterator<Item = &'static str> { GRUENDE.iter().map(|g| g.1).chain([DOPPELT, NICHTS, STUMM, NUR_DORT]) }
fn grund(n: u32) -> Fehler { Hinweis(if n == 64 { DOPPELT } else { GRUENDE.iter().find(|g| g.0.contains(&n)).map_or(NICHTS, |g| g.1) }).into() }
async fn zustand(c: &Connection, g: &str) -> Option<(u32, u32, Werte)> { let w = alle_werte(c, NM, g, GERAET).await.ok()?; let r = wert::<Structure>(&w, "StateReason").and_then(|s| u32::try_from(s.fields().get(1)?).ok()).unwrap_or(0); Some((wert(&w, "State")?, r, w)) }
/// Wartet, bis die Verbindung steht. Warum sie scheitert, steht nur kurz am Gerät, darum gilt der letzte gesehene Grund
async fn abwarten(c: &Connection, lauf: &str, geraet: &str, frist: u64) -> Result<(), Fehler> {
    let beginn = Instant::now(); let mut warum = 0;
    while beginn.elapsed() < Duration::from_secs(frist) {
        let z = alle_werte(c, NM, lauf, AKTIV).await.ok().and_then(|w| wert::<u32>(&w, "State")); if geraet.len() > 1 && z != Some(2) && let Some((s, r, _)) = zustand(c, geraet).await && (s == 120 || s == 110 || warum == 0 && s == 30) && !matches!(r, 0 | 39 | 60) { warum = r }
        match z { Some(2) => return Ok(()), Some(0 | 1) => {} _ => return Err(grund(warum)) } tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err(Hinweis(STUMM).into())
}
async fn aktivieren(c: &Connection, verb: &str, geraet: &str) -> Result<String, Fehler> { let p: OwnedObjectPath = rufen(c, PFAD, NM, "ActivateConnection", &(pfad(verb)?, pfad(geraet)?, pfad("/")?)).await?; Ok(p.to_string()) }
async fn anlegen_und_verbinden(c: &Connection, s: &Einstellung, geraet: &str, sender: &str) -> Result<(String, String), Fehler> { let (p, a): (OwnedObjectPath, OwnedObjectPath) = rufen(c, PFAD, NM, "AddAndActivateConnection", &(s, pfad(geraet)?, pfad(sender)?)).await?; Ok((p.to_string(), a.to_string())) }
/// Hauptschalter. Bleibt auch nach einem Neustart so
pub async fn netz_an(an: bool) -> Result<(), Fehler> { match bitten(systembus().await?, NM, PFAD, NM, "Enable", &(an,)).await { Err(e) if e.to_string().contains("AlreadyEnabledOrDisabled") => Ok(()), r => r } }
pub async fn wlan_an(an: bool) -> Result<(), Fehler> { setzen(systembus().await?, NM, PFAD, NM, "WirelessEnabled", an.into()).await }
pub async fn mobil_an(an: bool) -> Result<(), Fehler> {
    let c = systembus().await?; setzen(c, NM, PFAD, NM, "WwanEnabled", an.into()).await?; if !an { return Ok(()) }
    // Das Modem braucht nach dem Einschalten einen Moment; ohne gespeicherte Verbindung wird eine mit den Angaben des Anbieters angelegt
    for _ in 0..40 { tokio::time::sleep(Duration::from_millis(500)).await; let Some(g) = Stand::lesen(c).await?.geraete().into_iter().find(|g| g.1 == 8).map(|g| (g.0, g.2)) else { return Ok(()) }; match g.1 { 30 => return geraet_an(&g.0, true).await, 40.. => return Ok(()), _ => {} } } Ok(())
}
/// Wie in den Schnelleinstellungen: WLAN, Mobilfunk und Bluetooth zusammen
pub async fn flug(an: bool) -> Result<(), Fehler> { let c = systembus().await?; setzen(c, NM, PFAD, NM, "WirelessEnabled", (!an).into()).await?; let _ = setzen(c, NM, PFAD, NM, "WwanEnabled", (!an).into()).await; let _ = bluetooth::an(!an).await; Ok(()) }
/// Getrennt bleibt ein Gerät, bis man es wieder verbindet, das Kabel neu einsteckt oder neu startet
pub async fn geraet_an(p: &str, an: bool) -> Result<(), Fehler> {
    let c = systembus().await?; if !an { return match bitten(c, NM, p, GERAET, "Disconnect", &()).await { Err(e) if e.to_string().contains("NotActive") => Ok(()), r => r } }
    let lauf = match aktivieren(c, "/", p).await { Ok(a) => a,
        // Keine gespeicherte Verbindung passt mehr: mit den üblichen Angaben eine neue anlegen, damit es immer einen Weg zurück gibt
        Err(e) if e.to_string().contains("UnknownConnection") => { let art = zustand(c, p).await.and_then(|z| wert::<u32>(&z.2, "DeviceType")).unwrap_or(0); let s = match art { 8 => netz::neue(&Angaben { name: crate::t("Mobilfunk").into(), ..Angaben::neu(Art::Mobil) }, ""), _ => Einstellung::new() }; anlegen_und_verbinden(c, &s, p, "/").await?.1 }
        Err(e) => return Err(e) }; abwarten(c, &lauf, p, 45).await
}
/// Gespeicherte Verbindung benutzen
pub async fn verb_an(p: &str) -> Result<(), Fehler> { let c = systembus().await?; let lauf = aktivieren(c, p, "/").await?; let g = alle_werte(c, NM, &lauf, AKTIV).await.map(|w| Stand::liste(Some(&w), "Devices")).unwrap_or_default().into_iter().next().unwrap_or("/".into()); abwarten(c, &lauf, &g, 45).await }
/// WLAN-Gerät, das nicht gerade selbst sendet, wenn es eines gibt
async fn wlan(c: &Connection) -> Result<String, Fehler> { Stand::lesen(c).await?.geraete().into_iter().find(|g| g.1 == 2).map(|g| g.0).ok_or_else(|| "kein WLAN-Gerät".into()) }
/// Zu häufiges Suchen lehnt NetworkManager ab; das ist kein Fehler
pub async fn suchen() -> Result<(), Fehler> { let c = systembus().await?; if let Ok(g) = wlan(c).await { let _ = c.call_method(Some(NM), g.as_str(), Some(FUNK), "RequestScan", &(HashMap::<&str, Value>::new(),)).await; } Ok(()) }
pub async fn trennen() -> Result<(), Fehler> { let c = systembus().await?; let g = wlan(c).await?; geraet_an(&g, false).await }
pub async fn weg(p: &str) -> Result<(), Fehler> { bitten(systembus().await?, NM, p, VERB, "Delete", &()).await }
pub async fn vergessen(name: &str) -> Result<(), Fehler> { let c = systembus().await?; for (p, s) in verbindungen(c).await? { if wlan_name(&s).as_deref() == Some(name) && !netz::ist_hotspot(&s) { weg(&p).await? } } Ok(()) }
/// Sichtbarer Sender dieses Netzes: (Pfad, nur WPA3)
async fn sender(c: &Connection, geraet: &str, name: &str) -> Option<(String, bool)> { let s = Stand::lesen(c).await.ok()?; Stand::liste(s.teil(geraet, FUNK), "AccessPoints").into_iter().find_map(|p| { let a = s.teil(&p, SENDER)?; (ssid(a) == name).then(|| (p.clone(), ap_verfahren(a).2)) }) }
pub async fn verbinden(name: &str, wort: Option<String>) -> Result<(), Fehler> {
    let c = systembus().await?; let g = wlan(c).await?; let alt = verbindungen(c).await?.into_iter().filter(|b| wlan_name(&b.1).as_deref() == Some(name) && !netz::ist_hotspot(&b.1)).max_by_key(|b| b.1.get("connection").and_then(|k| wert::<u64>(k, "timestamp")).unwrap_or(0)).map(|b| b.0);
    if let (Some(p), None) = (&alt, &wort) { let lauf = aktivieren(c, p, &g).await?; return abwarten(c, &lauf, &g, 45).await }
    // Ein neues Passwort ersetzt die alte Verbindung erst, wenn die neue steht
    let (ap, sae) = sender(c, &g, name).await.ok_or(Hinweis("Dieses Netz ist gerade nicht in Reichweite"))?; let mut a = Angaben::neu(Art::Wlan); a.ssid = name.into(); if let Some(w) = wort { (a.schutz, a.wort) = (if sae { netz::Schutz::Wpa3 } else { netz::Schutz::Wpa }, Geheim(w)) }
    let (neu, lauf) = anlegen_und_verbinden(c, &netz::neue(&a, &sicherheit::benutzer()), &g, &ap).await?; match abwarten(c, &lauf, &g, 45).await { Ok(()) => { if let Some(p) = &alt { let _ = weg(p).await; } Ok(()) } Err(e) => { let _ = weg(&neu).await; Err(e) } }
}
pub async fn vpn_neu(pfad: &str) -> Result<(), Fehler> {
    if std::fs::metadata(pfad)?.len() > 65536 { return Err("Datei zu gross".into()) } let d = wireguard::lesen(&std::fs::read_to_string(pfad)?)?; let name = std::path::Path::new(pfad).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("VPN".into());
    let s = wireguard::verbindung(&d, &name, &sicherheit::benutzer())?; bitten(systembus().await?, NM, EINST, EINSTDIENST, "AddConnection", &(s,)).await
}
pub async fn vpn_an(p: &str, an: bool) -> Result<(), Fehler> {
    let c = systembus().await?; if an { let lauf = aktivieren(c, p, "/").await?; return abwarten(c, &lauf, "/", 20).await.map_err(|_| "VPN kam nicht zustande".into()) }
    if let Some(l) = Stand::lesen(c).await?.laeufe().get(p) { bitten(c, NM, PFAD, NM, "DeactivateConnection", &(pfad(&l.pfad)?,)).await? } Ok(())
}
/// Trennt über den NetworkManager, sonst mit dem Programm des Anbieters
pub async fn fremdvpn_aus(v: &Vpn) -> Result<(), Fehler> {
    if !v.lauf.is_empty() { return bitten(systembus().await?, NM, PFAD, NM, "DeactivateConnection", &(pfad(&v.lauf)?,)).await }
    let (p, rest) = v.anbieter().and_then(|a| a.trennbefehl()).ok_or(Hinweis(NUR_DORT))?; let stumm = std::process::Stdio::null; let k = tokio::process::Command::new(p).args(rest).stdin(stumm()).stdout(stumm()).stderr(stumm()).kill_on_drop(true).status();
    if tokio::time::timeout(Duration::from_secs(20), k).await??.success() { Ok(()) } else { Err("Programm des Anbieters meldet einen Fehler".into()) }
}
/// Seite, auf der Hotels und Bahnen zuerst eine Zustimmung wollen
pub async fn anmeldeseite() -> Result<(), Fehler> { let w = alle_werte(systembus().await?, NM, PFAD, NM).await?; let u = wert::<String>(&w, "ConnectivityCheckUri").filter(|u| u.starts_with("http://") || u.starts_with("https://")).ok_or("keine Prüfadresse")?; system::starten("xdg-open", &["xdg-open", &u]).await }

// ---------------------------------------------------------------------- Verbindungen einstellen
/// Alles Geheime einer Verbindung. Nichts gespeichert ist kein Fehler
async fn geheimnisse(c: &Connection, p: &str, s: &Einstellung) -> Result<Einstellung, Fehler> {
    let mut aus = Einstellung::new();
    for g in netz::GEHEIM { if s.contains_key(g) { match rufen::<_, Einstellung>(c, p, VERB, "GetSecrets", &(g,)).await { Ok(x) => for (k, w) in x { aus.entry(k).or_default().extend(w) }, Err(e) if ["NoSecrets", "SettingNotFound"].iter().any(|t| e.to_string().contains(t)) => {} Err(e) => return Err(e) } } } Ok(aus)
}
pub async fn angaben(p: &str) -> Result<Angaben, Fehler> { Angaben::lesen(&holen(systembus().await?, p).await?).ok_or_else(|| "unbekannte Art".into()) }
/// Verbindung vor der letzten Änderung, samt Passwörtern; bleibt im Speicher und verschwindet mit dem Fenster
static ZURUECK: Mutex<Option<(String, Einstellung)>> = Mutex::new(None);
fn merken(z: Option<(String, Einstellung)>) { *ZURUECK.lock().unwrap_or_else(|e| e.into_inner()) = z }
fn abgelehnt(e: Fehler) -> Fehler { if abgebrochen(&e) { return e } eprintln!("Verbindung ändern: {e}"); Hinweis("Der Netzwerkdienst nimmt diese Angaben nicht an. Es bleibt, wie es war").into() }
/// Geänderte Verbindung sofort benutzen: wenn es geht, ohne Unterbruch. Mit `geheimes` immer neu verbinden: `Reapply` beachtet Passwörter nicht, ein falsches fiele erst beim nächsten Mal auf
async fn uebernehmen(c: &Connection, p: &str, geraet: &str, geheimes: bool) -> Result<(), Fehler> {
    if !geheimes && geraet.len() > 1 && bitten(c, NM, geraet, GERAET, "Reapply", &(Einstellung::new(), 0u64, 0u32)).await.is_ok() {
        let beginn = Instant::now(); while beginn.elapsed() < Duration::from_secs(45) { tokio::time::sleep(Duration::from_millis(400)).await; let Some((s, r, w)) = zustand(c, geraet).await else { return Err(Hinweis(NICHTS).into()) }; if !(40..=100).contains(&s) { return Err(grund(r)) }
            if s == 100 { let da = async |k: &str, i: &str| match pfad_aus(&w, k) { Some(p) => alle_werte(c, NM, &p, i).await.ok().and_then(|w| wert::<Vec<Werte>>(&w, "AddressData")).is_some_and(|v| v.iter().any(|a| wert::<String>(a, "address").is_some_and(|a| !a.starts_with("fe80")))), None => false }; if da("Ip4Config", "org.freedesktop.NetworkManager.IP4Config").await || da("Ip6Config", "org.freedesktop.NetworkManager.IP6Config").await || nur_lokal(c, p).await { return Ok(()) } } } return Err(Hinweis(STUMM).into())
    }
    let lauf = aktivieren(c, p, geraet).await?; abwarten(c, &lauf, geraet, 45).await
}
/// Ohne Adresse von aussen ist es nur richtig, wenn es so eingestellt ist
async fn nur_lokal(c: &Connection, p: &str) -> bool { holen(c, p).await.ok().and_then(|s| Angaben::lesen(&s)).is_some_and(|a| [a.v4.weg, a.v6.weg].iter().all(|w| matches!(w, netz::Weg::Aus | netz::Weg::Lokal))) }
/// Name der Verbindung, wenn man die Änderung zurücknehmen kann
pub async fn sichern(a: &Netzauftrag) -> Result<Option<String>, Fehler> {
    let c = systembus().await?; let ich = sicherheit::benutzer(); let Some(p) = &a.pfad else { return neu(c, &netz::neue(&a.neu, &ich), &a.neu).await };
    let mut alt = holen(c, p).await?; match geheimnisse(c, p, &alt).await { Ok(g) => netz::dazu(&mut alt, &g),
        // Ohne die gespeicherten Passwörter darf auch kein neues mit, sonst gälten die übrigen als gelöscht. Ganz ohne behält der Dienst alle
        Err(e) if a.neu.geheimes() => return Err(e), Err(e) => eprintln!("Passwörter der Verbindung: {e}") }
    netz::aufraeumen(&mut alt); let mut s = alt.clone(); netz::einsetzen(&mut s, &a.neu, &a.vor, &ich); bitten(c, NM, p, VERB, "Update", &(&s,)).await.map_err(abgelehnt)?;
    let Some(l) = Stand::lesen(c).await?.laeufe().remove(p) else { merken(Some((p.clone(), alt))); return Ok(Some(a.neu.name.clone())) };
    if let Err(e) = uebernehmen(c, p, &l.geraet, a.neu.geheimes()).await { eprintln!("Neue Angaben: {e}"); bitten(c, NM, p, VERB, "Update", &(&alt,)).await?; let _ = aktivieren(c, p, &l.geraet).await; return Err(Hinweis("Damit kam keine Verbindung zustande. Die alten Angaben gelten wieder").into()) }
    merken(Some((p.clone(), alt))); Ok(Some(a.neu.name.clone()))
}
async fn neu(c: &Connection, s: &Einstellung, a: &Angaben) -> Result<Option<String>, Fehler> {
    if a.art != Art::Wlan { bitten(c, NM, EINST, EINSTDIENST, "AddConnection", &(s,)).await.map_err(abgelehnt)?; return Ok(None) }
    let g = wlan(c).await?; let ap = sender(c, &g, &a.ssid).await.map_or("/".into(), |s| s.0); let (p, lauf) = anlegen_und_verbinden(c, s, &g, &ap).await.map_err(abgelehnt)?; if let Err(e) = abwarten(c, &lauf, &g, 60).await { let _ = weg(&p).await; return Err(e) } Ok(None)
}
/// Letzte Änderung zurücknehmen
pub async fn zurueck() -> Result<(), Fehler> {
    let z = ZURUECK.lock().unwrap_or_else(|e| e.into_inner()).take(); let Some((p, alt)) = z else { return Ok(()) }; let c = systembus().await?; if let Err(e) = bitten(c, NM, &p, VERB, "Update", &(&alt,)).await { merken(Some((p, alt))); return Err(e) }
    if let Some(l) = Stand::lesen(c).await?.laeufe().get(&p) { uebernehmen(c, &p, &l.geraet, false).await? } Ok(())
}
/// Gespeichertes Passwort eines WLANs: (Passwort, Netz ist versteckt)
pub async fn wort(p: &str) -> Result<(Geheim, bool), Fehler> {
    let c = systembus().await?; let s = holen(c, p).await?; let g = geheimnisse(c, p, &s).await?; let w = g.get(SCHUTZ).and_then(|w| ["psk", "wep-key0"].iter().find_map(|k| wert::<String>(w, k))).filter(|w| !w.is_empty()); let offen = !s.contains_key(SCHUTZ);
    if w.is_none() && !offen { return Err(Hinweis("Zu diesem Netz ist kein Passwort gespeichert").into()) } Ok((Geheim(w.unwrap_or_default()), s.get(WLAN).and_then(|w| wert(w, "hidden")).unwrap_or(false)))
}
async fn hotspot_da(c: &Connection) -> Result<Option<(String, Einstellung)>, Fehler> { Ok(verbindungen(c).await?.into_iter().find(|v| netz::ist_hotspot(&v.1))) }
/// Angaben für den Dialog: die gespeicherten, sonst ein Vorschlag
pub async fn hotspot_lesen() -> Result<(String, Geheim, Band), Fehler> {
    let c = systembus().await?; let Some((p, s)) = hotspot_da(c).await? else { let mut n = rechner(); while n.len() > 32 { n.pop(); } return Ok((n, Geheim(netz::zufallswort()), Band::Beide)) };
    let a = Angaben::lesen(&s).unwrap_or_default(); let w = geheimnisse(c, &p, &s).await.ok().and_then(|g| g.get(SCHUTZ).and_then(|w| wert::<String>(w, "psk"))).unwrap_or_default(); Ok((a.ssid, Geheim(w), a.band))
}
pub async fn hotspot_sichern(name: &str, wort: &str, band: Band) -> Result<(), Fehler> {
    let c = systembus().await?; let ich = sicherheit::benutzer(); let mut s = Einstellung::new();
    match hotspot_da(c).await? { Some((p, alt)) => { s = alt; netz::hotspot(&mut s, name, wort, band, &ich); bitten(c, NM, &p, VERB, "Update", &(&s,)).await.map_err(abgelehnt)? } None => { netz::hotspot(&mut s, name, wort, band, &ich); bitten(c, NM, EINST, EINSTDIENST, "AddConnection", &(&s,)).await.map_err(abgelehnt)? } } hotspot_an(true).await
}
/// Nach dem Ausschalten verbindet sich das WLAN wieder von selbst mit einem bekannten Netz
pub async fn hotspot_an(an: bool) -> Result<(), Fehler> {
    let c = systembus().await?; let Some((p, _)) = hotspot_da(c).await? else { return Err("kein Hotspot".into()) }; let s = Stand::lesen(c).await?;
    if !an { if let Some(l) = s.laeufe().get(&p) { bitten(c, NM, PFAD, NM, "DeactivateConnection", &(pfad(&l.pfad)?,)).await? } return Ok(()) }
    if !s.wert("WirelessEnabled").unwrap_or(false) { wlan_an(true).await?; tokio::time::sleep(Duration::from_secs(2)).await }
    let kann = |g: &str| s.teil(g, FUNK).and_then(|f| wert::<u32>(f, "WirelessCapabilities")).unwrap_or(0) & KANN_SENDEN != 0; let g = s.geraete().into_iter().filter(|g| g.1 == 2 && kann(&g.0)).max_by_key(|g| g.2 != 100).map(|g| g.0).ok_or(Hinweis("Der Hotspot liess sich nicht starten"))?;
    let lauf = aktivieren(c, &p, &g).await?; abwarten(c, &lauf, &g, 30).await.map_err(|_| Hinweis("Der Hotspot liess sich nicht starten").into())
}
/// Zertifikat oder Schlüssel für die Anmeldung in einem Firmennetz
pub async fn datei(d: crate::netzseite::Datei) -> Result<Option<String>, Fehler> { portal::datei("Datei auswählen", "Zertifikate", if d == crate::netzseite::Datei::Schluessel { &["*.key", "*.pem", "*.p12", "*.pfx", "*.der"] } else { &["*.pem", "*.crt", "*.cer", "*.der", "*.p12", "*.pfx"] }, "DOCUMENTS").await }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn schutz() { assert_eq!(verfahren(0, 0, 0), (false, false, false)); assert_eq!(verfahren(1, 0, 0x188), (true, false, false)); assert_eq!(verfahren(1, 0, 0x488), (true, false, true)); assert_eq!(verfahren(1, 0, 0x288), (true, true, false)); }
    #[test] fn gruende() { assert_eq!(grund(7).to_string(), ABGELEHNT); assert_eq!(grund(64).to_string(), DOPPELT); assert_eq!(grund(999).to_string(), NICHTS); assert_eq!(texte().count(), 12); }
}
