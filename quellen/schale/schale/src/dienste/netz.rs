// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Netzwerk über NetworkManager
use super::*;
use crate::daten::{Netz, Wlan};
use std::{sync::{Arc, Mutex}, time::Instant};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, Value};
const NM: &str = "org.freedesktop.NetworkManager"; const PFAD: &str = "/org/freedesktop/NetworkManager"; const EINST: &str = "/org/freedesktop/NetworkManager/Settings"; const VERB: &str = "org.freedesktop.NetworkManager.Settings.Connection"; const AKTIV: &str = "org.freedesktop.NetworkManager.Connection.Active";
use kern::vpn::{Stand as VpnStand, Vpn};
/// Gespeicherte VPN (Pfad, Name) mit der Liste aller Verbindungen, zu der sie gehören
type Gemerkt = Arc<Mutex<Option<(Instant, Vec<String>, Vec<(String, String)>)>>>;

pub async fn laufen(c: &Connection, ev: Ev, mut rx: mpsc::UnboundedReceiver<Befehl>) -> Result<(), Fehler> {
    let (atx, arx) = mpsc::unbounded_channel(); let liste: Arc<Mutex<Option<Instant>>> = Default::default(); let alt: Arc<Mutex<Option<Netz>>> = Default::default(); let gemerkt: Gemerkt = Default::default();
    let (c2, e2, l2) = (c.clone(), ev.clone(), liste.clone());
    tokio::spawn(async move { while let Some(b) = rx.recv().await {
        if matches!(b, Befehl::WlanSuchen) { *l2.lock().unwrap() = Some(Instant::now()) }
        // Ein VPN darf sich Zeit lassen, ohne WLAN und Kabel aufzuhalten
        if let Befehl::Vpn(v, an) = b { let (c, e, a) = (c2.clone(), e2.clone(), atx.clone()); tokio::spawn(async move { if let Err(f) = vpn_schalten(&c, &v, an).await { eprintln!("VPN: {f}"); let _ = e.send(Ereignis::VpnFehler(v.name)); } let _ = a.send(()); }); continue }
        if let Err(f) = tun(&c2, b).await { eprintln!("Netz: {f}"); let _ = e2.send(Ereignis::NetzFehler(kern::t("Das hat nicht geklappt").into())); }
        let _ = atx.send(());
    } });
    beobachten(c, &["type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path_namespace='/org/freedesktop/NetworkManager'", "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.NetworkManager'"], Some(arx), || {
        let (c, ev, alt, gemerkt, voll) = (c.clone(), ev.clone(), alt.clone(), gemerkt.clone(), liste.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(120)));
        async move { let n = lesen(&c, voll, &gemerkt).await.unwrap_or_else(|_| { let mut n = Netz::default(); kern::vpn::dazu(&mut n.vpn, kern::vpn::schnittstellen(), &[]); n }); let mut a = alt.lock().unwrap(); if a.as_ref() != Some(&n) { *a = Some(n.clone()); let _ = ev.send(Ereignis::Netz(n)); } }
    }).await
}
async fn geraete(c: &Connection) -> Result<Vec<(String, u32, u32)>, Fehler> {
    let g: Vec<OwnedObjectPath> = c.call_method(Some(NM), PFAD, Some(NM), "GetDevices", &()).await?.body().deserialize()?; let mut v = vec![];
    for p in g { if let Ok(w) = alle_werte(c, NM, p.as_str(), "org.freedesktop.NetworkManager.Device").await { v.push((p.to_string(), wert(&w, "DeviceType").unwrap_or(0), wert(&w, "State").unwrap_or(0))) } } Ok(v)
}
fn name(w: &Werte) -> String { wert::<Vec<u8>>(w, "Ssid").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() }
/// Schlüsselverfahren aus WPA- und RSN-Angaben: (gesichert, Firmennetz, nur WPA3)
fn verfahren(flags: u32, wpa: u32, rsn: u32) -> (bool, bool, bool) { let k = wpa | rsn; (flags & 1 != 0 || k & 0x700 != 0 || k & 0x2000 != 0, k & 0x200 != 0 && k & 0x500 == 0, k & 0x400 != 0 && k & 0x100 == 0) }
fn ap_verfahren(w: &Werte) -> (bool, bool, bool) { let z = |k| wert::<u32>(w, k).unwrap_or(0); verfahren(z("Flags"), z("WpaFlags"), z("RsnFlags")) }
async fn lesen(c: &Connection, voll: bool, gemerkt: &Gemerkt) -> Result<Netz, Fehler> {
    let w = alle_werte(c, NM, PFAD, NM).await?;
    let aus = !wert(&w, "NetworkingEnabled").unwrap_or(true); let mut n = Netz { da: true, aus, wlan_an: !aus && wert(&w, "WirelessEnabled").unwrap_or(false), vpn: vpn(c, &w, gemerkt).await, ..Default::default() }; let mut aps: HashMap<String, Wlan> = HashMap::new();
    for (p, art, zustand) in geraete(c).await? {
        // 10 = nicht unter der Obhut von NetworkManager, etwa Anschlüsse virtueller Maschinen; 20 = kein Kabel
        if art == 1 && zustand >= 20 { n.kabel_geraet = true; n.kabel_steckt |= zustand >= 30; n.kabel |= zustand == 100; n.kabel_verbindet |= (40..100).contains(&zustand) }
        if art != 2 { continue }
        n.wlan_geraet = true; n.verbindet |= (40..100).contains(&zustand);
        let g = alle_werte(c, NM, &p, "org.freedesktop.NetworkManager.Device.Wireless").await?;
        let aktiv = wert::<OwnedObjectPath>(&g, "ActiveAccessPoint").map(|p| p.to_string()).unwrap_or_default();
        if aktiv.len() > 1 && let Ok(a) = alle_werte(c, NM, &aktiv, "org.freedesktop.NetworkManager.AccessPoint").await { let s = wert::<u8>(&a, "Strength").unwrap_or(0) / 10 * 10; let nm = name(&a); if zustand == 100 { n.wlan = Some((nm.clone(), s)) } let v = ap_verfahren(&a); aps.insert(nm.clone(), Wlan { name: nm, staerke: s, gesichert: v.0, firma: v.1, bekannt: true, aktiv: true }); }
        if !voll { continue }
        for a in wert::<Vec<OwnedObjectPath>>(&g, "AccessPoints").unwrap_or_default() {
            let Ok(a) = alle_werte(c, NM, a.as_str(), "org.freedesktop.NetworkManager.AccessPoint").await else { continue }; let nm = name(&a); if nm.is_empty() { continue }
            let (s, v) = (wert::<u8>(&a, "Strength").unwrap_or(0) / 10 * 10, ap_verfahren(&a));
            aps.entry(nm.clone()).and_modify(|x| x.staerke = x.staerke.max(s)).or_insert(Wlan { name: nm, staerke: s, gesichert: v.0, firma: v.1, ..Default::default() });
        }
    }
    if voll { for (_, nm) in bekannte(c).await.unwrap_or_default() { if let Some(a) = aps.get_mut(&nm) { a.bekannt = true } } }
    n.netze = aps.into_values().collect(); n.netze.sort_by(|a, b| b.aktiv.cmp(&a.aktiv).then(b.bekannt.cmp(&a.bekannt)).then(b.staerke.cmp(&a.staerke)).then_with(|| a.name.cmp(&b.name))); Ok(n)
}
fn pfade(w: &Werte, k: &str) -> Vec<String> { wert::<Vec<OwnedObjectPath>>(w, k).unwrap_or_default().into_iter().map(|p| p.to_string()).collect() }
fn pfad(w: &Werte, k: &str) -> Option<String> { wert::<OwnedObjectPath>(w, k).map(|p| p.to_string()).filter(|p| p.len() > 1) }
fn ist_vpn(art: &str) -> bool { matches!(art, "vpn" | "wireguard") }
/// Eingerichtete VPN. Neu gelesen wird nur, wenn sich die Liste der Verbindungen geändert hat oder nach einer Minute (umbenannt)
async fn vpn_gespeichert(c: &Connection, gemerkt: &Gemerkt) -> Vec<(String, String)> {
    let liste = alle_werte(c, NM, EINST, "org.freedesktop.NetworkManager.Settings").await.map(|w| pfade(&w, "Connections")).unwrap_or_default();
    if let Some((t, l, v)) = &*gemerkt.lock().unwrap() && *l == liste && t.elapsed() < Duration::from_secs(60) { return v.clone() } let mut v = vec![];
    for p in &liste {
        let Ok(m) = c.call_method(Some(NM), p.as_str(), Some(VERB), "GetSettings", &()).await else { continue }; let b = m.body(); let Ok(s) = b.deserialize::<HashMap<String, Werte>>() else { continue }; let Some(k) = s.get("connection").filter(|k| wert::<String>(k, "type").is_some_and(|t| ist_vpn(&t))) else { continue };
        // 8: gehört einem anderen Programm, NetworkManager schaut nur zu
        if alle_werte(c, NM, p, VERB).await.ok().and_then(|w| wert::<u32>(&w, "Flags")).unwrap_or(0) & 8 == 0 { v.push((p.clone(), wert::<String>(k, "id").unwrap_or_default())) }
    }
    *gemerkt.lock().unwrap() = Some((Instant::now(), liste, v.clone())); v
}
async fn adressen(c: &Connection, w: &Werte) -> Vec<String> { let Some(p) = pfad(w, "Ip4Config") else { return vec![] }; alle_werte(c, NM, &p, "org.freedesktop.NetworkManager.IP4Config").await.ok().and_then(|w| wert::<Vec<Werte>>(&w, "AddressData")).unwrap_or_default().iter().filter_map(|a| wert(a, "address")).collect() }
/// Eigene VPN aus dem NetworkManager, dazu alle Tunnel, die ein anderes Programm aufgebaut hat
async fn vpn(c: &Connection, w: &Werte, gemerkt: &Gemerkt) -> Vec<Vpn> {
    let mut v: Vec<Vpn> = vpn_gespeichert(c, gemerkt).await.into_iter().map(|(verbindung, name)| Vpn { verbindung, name, ..Default::default() }).collect(); let (mut belegt, mut eigene) = (vec![], vec![]);
    for lauf in pfade(w, "ActiveConnections") {
        let Ok(a) = alle_werte(c, NM, &lauf, AKTIV).await else { continue }; let art = wert::<String>(&a, "Type").unwrap_or_default(); if !ist_vpn(&art) || wert::<u32>(&a, "StateFlags").unwrap_or(0) & 0x80 != 0 { continue }
        let stand = match wert::<u32>(&a, "State") { Some(1) => VpnStand::Verbindet, Some(2) => VpnStand::An, _ => continue }; let Some(verbindung) = pfad(&a, "Connection") else { continue }; let mut schnitt = String::new();
        // WireGuard ist selbst das Gerät; bei den übrigen steht hier das Kabel oder WLAN darunter, den Tunnel erkennt man an der Adresse
        if art == "wireguard" { if let Some(g) = pfade(&a, "Devices").first() && let Ok(g) = alle_werte(c, NM, g, "org.freedesktop.NetworkManager.Device").await { schnitt = wert(&g, "Interface").unwrap_or_default(); belegt.push(schnitt.clone()) } } else { eigene.extend(adressen(c, &a).await) }
        match v.iter_mut().find(|x| x.verbindung == verbindung) { Some(x) => (x.stand, x.lauf, x.schnitt) = (stand, lauf, schnitt), None => v.push(Vpn { name: wert(&a, "Id").unwrap_or_default(), stand, schnitt, verbindung, lauf }) }
    }
    let schnitte = kern::vpn::schnittstellen(); if !eigene.is_empty() { for s in schnitte.iter().filter(|s| !belegt.contains(s)).cloned().collect::<Vec<_>>() {
        let Ok(m) = c.call_method(Some(NM), PFAD, Some(NM), "GetDeviceByIpIface", &(s.as_str(),)).await else { continue }; let Ok(p) = m.body().deserialize::<OwnedObjectPath>() else { continue };
        if let Ok(g) = alle_werte(c, NM, p.as_str(), "org.freedesktop.NetworkManager.Device").await && adressen(c, &g).await.iter().any(|a| eigene.contains(a)) { belegt.push(s) }
    } }
    kern::vpn::dazu(&mut v, schnitte, &belegt); v
}
async fn vpn_schalten(c: &Connection, v: &Vpn, an: bool) -> Result<(), Fehler> {
    if an {
        if v.verbindung.is_empty() { return Err("nicht gespeichert".into()) } let keins = ObjectPath::try_from("/")?; let lauf: OwnedObjectPath = c.call_method(Some(NM), PFAD, Some(NM), "ActivateConnection", &(ObjectPath::try_from(v.verbindung.as_str())?, &keins, &keins)).await?.body().deserialize()?; let beginn = Instant::now();
        while beginn.elapsed() < Duration::from_secs(45) { match alle_werte(c, NM, lauf.as_str(), AKTIV).await.ok().and_then(|w| wert::<u32>(&w, "State")) { Some(2) => return Ok(()), Some(0 | 1) => tokio::time::sleep(Duration::from_millis(300)).await, _ => break } } return Err("VPN kam nicht zustande".into())
    }
    if !v.lauf.is_empty() { c.call_method(Some(NM), PFAD, Some(NM), "DeactivateConnection", &(ObjectPath::try_from(v.lauf.as_str())?,)).await?; return Ok(()) }
    let (p, rest) = v.anbieter().and_then(|a| a.trennbefehl()).ok_or("nur im Programm des Anbieters zu trennen")?; let k = tokio::process::Command::new(p).args(rest).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).status();
    if tokio::time::timeout(Duration::from_secs(20), k).await??.success() { Ok(()) } else { Err("Programm des Anbieters meldet einen Fehler".into()) }
}
async fn bekannte(c: &Connection) -> Result<Vec<(OwnedObjectPath, String)>, Fehler> {
    let v: Vec<OwnedObjectPath> = c.call_method(Some(NM), "/org/freedesktop/NetworkManager/Settings", Some("org.freedesktop.NetworkManager.Settings"), "ListConnections", &()).await?.body().deserialize()?; let mut aus = vec![];
    for p in v { if let Ok(m) = c.call_method(Some(NM), p.as_str(), Some("org.freedesktop.NetworkManager.Settings.Connection"), "GetSettings", &()).await { let b = m.body(); let Ok(s) = b.deserialize::<HashMap<String, Werte>>() else { continue }; if let Some(b) = s.get("802-11-wireless").and_then(|w| wert::<Vec<u8>>(w, "ssid")) { aus.push((p, String::from_utf8_lossy(&b).into_owned())) } } } Ok(aus)
}
async fn tun(c: &Connection, b: Befehl) -> Result<(), Fehler> {
    let wlan = async || -> Result<String, Fehler> { geraete(c).await?.into_iter().find(|g| g.1 == 2).map(|g| g.0).ok_or_else(|| "kein WLAN-Gerät".into()) };
    // Ganz ausgeschaltet (Einstellungen → Internet): Wer eine Verbindung einschaltet, will das Netzwerk wieder; das Kabel verbindet dann von selbst
    if matches!(b, Befehl::WlanAn(true) | Befehl::KabelAn(true) | Befehl::Flugmodus(false)) && alle_werte(c, NM, PFAD, NM).await.ok().and_then(|w| wert(&w, "NetworkingEnabled")) == Some(false) { c.call_method(Some(NM), PFAD, Some(NM), "Enable", &(true,)).await?; if matches!(b, Befehl::KabelAn(_)) { return Ok(()) } }
    match b {
        Befehl::WlanAn(an) => setzen(c, NM, PFAD, NM, "WirelessEnabled", an.into()).await?,
        Befehl::Flugmodus(an) => { setzen(c, NM, PFAD, NM, "WirelessEnabled", (!an).into()).await?; let _ = setzen(c, NM, PFAD, NM, "WwanEnabled", (!an).into()).await; }
        // Zu häufiges Suchen lehnt NetworkManager ab; das ist kein Fehler
        Befehl::WlanSuchen => { let g = wlan().await?; let _ = c.call_method(Some(NM), g.as_str(), Some("org.freedesktop.NetworkManager.Device.Wireless"), "RequestScan", &(HashMap::<&str, Value>::new(),)).await; }
        Befehl::KabelAn(an) => kabel(c, an).await?,
        Befehl::WlanTrennen => { let g = wlan().await?; c.call_method(Some(NM), g.as_str(), Some("org.freedesktop.NetworkManager.Device"), "Disconnect", &()).await?; }
        Befehl::WlanVerbinden(name, wort) => verbinden(c, &wlan().await?, &name, wort).await?,
        _ => {}
    }
    Ok(())
}
/// Alle Netzwerkkabel verbinden oder trennen. Getrennt bleibt es, bis man es wieder einschaltet, das Kabel neu einsteckt oder den PC neu startet; aussperren kann man sich so nicht.
async fn kabel(c: &Connection, an: bool) -> Result<(), Fehler> {
    let mut r = Ok(()); let keins = ObjectPath::try_from("/")?;
    for (g, _, z) in geraete(c).await?.into_iter().filter(|g| g.1 == 1) {
        let e = match (an, z) {
            (false, 40..=100) => c.call_method(Some(NM), g.as_str(), Some("org.freedesktop.NetworkManager.Device"), "Disconnect", &()).await,
            // NetworkManager nimmt die passende gespeicherte Verbindung; gibt es noch keine, legt er eine an
            (true, 30 | 120) => { let p = ObjectPath::try_from(g.as_str())?; match c.call_method(Some(NM), PFAD, Some(NM), "ActivateConnection", &(&keins, &p, &keins)).await { Ok(m) => Ok(m), Err(_) => c.call_method(Some(NM), PFAD, Some(NM), "AddAndActivateConnection", &(HashMap::<&str, HashMap<&str, Value>>::new(), &p, &keins)).await } }
            _ => continue };
        if let Err(e) = e { r = Err(e.into()) }
    } r
}
async fn verbinden(c: &Connection, geraet: &str, ssid: &str, mut wort: Option<String>) -> Result<(), Fehler> {
    let g = ObjectPath::try_from(geraet)?; let alt = bekannte(c).await?.into_iter().find(|b| b.1 == ssid);
    let mut neu = None;
    match (&alt, &wort) {
        (Some((p, _)), None) => { c.call_method(Some(NM), PFAD, Some(NM), "ActivateConnection", &(p, &g, ObjectPath::try_from("/")?)).await?; }
        _ => {
            // Neues Passwort ersetzt die alte Verbindung erst, wenn die neue steht
            let w = alle_werte(c, NM, geraet, "org.freedesktop.NetworkManager.Device.Wireless").await?; let mut ap = None;
            for p in wert::<Vec<OwnedObjectPath>>(&w, "AccessPoints").unwrap_or_default() { if let Ok(a) = alle_werte(c, NM, p.as_str(), "org.freedesktop.NetworkManager.AccessPoint").await && self::name(&a) == ssid { ap = Some((p, ap_verfahren(&a).2)); break } }
            let (ap, sae) = ap.ok_or("Netz nicht mehr da")?; let mut s: HashMap<&str, HashMap<&str, Value>> = HashMap::new(); let ich = std::env::var("USER").unwrap_or_default();
            // Nur für diesen Benutzer: braucht keine Verwalterrechte
            s.insert("connection", HashMap::from([("permissions", Value::from(vec![format!("user:{ich}:")]))]));
            if let Some(w) = &wort { s.insert("802-11-wireless-security", HashMap::from([("key-mgmt", Value::from(if sae { "sae" } else { "wpa-psk" })), ("psk", Value::from(w.as_str()))])); }
            let (p, _): (OwnedObjectPath, OwnedObjectPath) = c.call_method(Some(NM), PFAD, Some(NM), "AddAndActivateConnection", &(s, &g, ap)).await?.body().deserialize()?; neu = Some(p); if let Some(w) = &mut wort { crate::baukasten::wischen(w) }
        }
    }
    let beginn = Instant::now(); let mut angefangen = false; let loeschen = async |p: &OwnedObjectPath| { let _ = c.call_method(Some(NM), p.as_str(), Some("org.freedesktop.NetworkManager.Settings.Connection"), "Delete", &()).await; };
    while beginn.elapsed() < Duration::from_secs(40) {
        tokio::time::sleep(Duration::from_millis(400)).await; let z: u32 = alle_werte(c, NM, geraet, "org.freedesktop.NetworkManager.Device").await.ok().and_then(|w| wert(&w, "State")).unwrap_or(0);
        match z { 100 if angefangen || beginn.elapsed() > Duration::from_secs(2) => { if let (Some(_), Some((p, _))) = (&neu, &alt) { loeschen(p).await } return Ok(()) } 40..100 => angefangen = true, 120 => break, 30 if angefangen => break, _ => {} }
    }
    if let Some(p) = &neu { loeschen(p).await } Err("Verbindung kam nicht zustande".into())
}
#[cfg(test)]
mod tests { #[test] fn schutz() { use super::verfahren; assert_eq!(verfahren(0, 0, 0), (false, false, false)); assert_eq!(verfahren(1, 0, 0x188), (true, false, false)); assert_eq!(verfahren(1, 0, 0x488), (true, false, true)); assert_eq!(verfahren(1, 0, 0x588), (true, false, false)); assert_eq!(verfahren(1, 0, 0x288), (true, true, false)); assert_eq!(verfahren(0, 0, 0x888), (false, false, false)); } }
