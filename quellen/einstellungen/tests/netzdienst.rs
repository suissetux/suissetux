// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Den Netzteil gegen einen nachgestellten NetworkManager auf einem eigenen D-Bus prüfen. Der NetworkManager dieses Rechners wird nie gefragt.
//! Nicht dabei, weil es über den D-Bus hinaus wirkt: `flug(false)` (gibt Bluetooth im Kern frei) und `proxy::setzen` (gsettings).
use iced::futures::StreamExt;
use std::{collections::{BTreeMap, HashMap}, path::PathBuf, sync::{Arc, Mutex}, time::Duration};
use suieinstellungen::{daten::*, dienste::{self, OwnedValue, Value, Werte, netz as d, wert}, netz::{Angaben, Art, Band, Einstellung, SCHUTZ, Schutz, WLAN, Weg}};
use zbus::{Connection, message::Type, zvariant::OwnedObjectPath};

const NM: &str = "org.freedesktop.NetworkManager"; const PFAD: &str = "/org/freedesktop/NetworkManager"; const KABEL: &str = "/org/freedesktop/NetworkManager/Devices/1"; const FUNK: &str = "/org/freedesktop/NetworkManager/Devices/2"; const EINST: &str = "/org/freedesktop/NetworkManager/Settings"; const AP: &str = "/org/freedesktop/NetworkManager/AccessPoint/1";
type Baum = HashMap<OwnedObjectPath, HashMap<String, Werte>>;
fn w<'a>(v: impl Into<Value<'a>>) -> OwnedValue { v.into().try_to_owned().unwrap() }
fn p(s: &str) -> OwnedObjectPath { s.to_string().try_into().unwrap() }
fn g<const N: usize>(v: [(&str, OwnedValue); N]) -> Werte { v.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
fn klon(e: &Einstellung) -> Einstellung { e.iter().map(|(k, w)| (k.clone(), w.iter().map(|(k, v)| (k.clone(), v.try_clone().unwrap())).collect())).collect() }

#[derive(Default)] struct Geraet { zustand: u32, grund: u32, /// Laufende Verbindung: (eigener Pfad, Einstellung)
    lauf: Option<(String, String)> }
#[derive(Default)] struct Lage { an: bool, funk_an: bool, mobil_an: bool, nr: u32, /// Einstellung ohne und nur mit Geheimem
    verb: BTreeMap<String, (Einstellung, Einstellung)>, kabel: Geraet, funk: Geraet, rufe: Vec<String>, /// So antwortet der Dienst, wenn der Benutzer die Passwortfrage abbricht
    gesperrt: bool }
const GEHEIM: [&str; 4] = ["psk", "wep-key0", "password", "private-key"];
impl Lage {
    fn trennen(e: Einstellung) -> (Einstellung, Einstellung) { let (mut offen, mut zu) = (Einstellung::new(), Einstellung::new()); for (k, w) in e { let o = offen.entry(k.clone()).or_default(); for (n, v) in w { if GEHEIM.contains(&n.as_str()) { zu.entry(k.clone()).or_default().insert(n, v); } else { o.insert(n, v); } } } (offen, zu) }
    fn neu(&mut self, e: Einstellung) -> String { self.nr += 1; let p = format!("{EINST}/{}", self.nr); self.verb.insert(p.clone(), Self::trennen(e)); p }
    fn art(&self, v: &str) -> String { self.verb.get(v).and_then(|v| wert(v.0.get("connection")?, "type")).unwrap_or_default() }
    fn geraet(&mut self, p: &str) -> &mut Geraet { if p == FUNK { &mut self.funk } else { &mut self.kabel } }
    /// Was in Wirklichkeit der Router oder der Sender ablehnt
    fn fehlt(&self, v: &str) -> u32 { let Some((o, z)) = self.verb.get(v) else { return 38 }; let adr = o.get("ipv4").and_then(|w| wert::<Vec<Werte>>(w, "address-data")).unwrap_or_default().iter().any(|a| wert::<String>(a, "address").as_deref() == Some("192.168.1.66")); let falsch = z.get(SCHUTZ).and_then(|w| wert::<String>(w, "psk")).as_deref() == Some("falsches-wort"); if adr { 5 } else if falsch { 8 } else { 0 } }
    fn baum(&self) -> Baum {
        let laeufe: Vec<_> = [(KABEL, &self.kabel), (FUNK, &self.funk)].into_iter().filter_map(|(d, x)| x.lauf.as_ref().map(|l| (d, x, l))).collect(); let objekte = |v: Vec<&str>| w(v.into_iter().map(p).collect::<Vec<_>>()); let mut b = Baum::new(); let mut dazu = |pf: &str, i: &str, x: Werte| { b.entry(p(pf)).or_default().insert(i.into(), x); };
        dazu(PFAD, NM, g([("NetworkingEnabled", w(self.an)), ("Connectivity", w(4u32)), ("WirelessEnabled", w(self.funk_an)), ("WwanEnabled", w(self.mobil_an)), ("WirelessHardwareEnabled", w(true)), ("Devices", objekte(vec![KABEL, FUNK])), ("ActiveConnections", objekte(laeufe.iter().map(|l| l.2.0.as_str()).collect()))]));
        dazu(EINST, "org.freedesktop.NetworkManager.Settings", g([("Connections", objekte(self.verb.keys().map(String::as_str).collect()))])); for v in self.verb.keys() { dazu(v, "org.freedesktop.NetworkManager.Settings.Connection", g([("Flags", w(0u32))])) }
        for (pf, art, name, x) in [(KABEL, 1u32, "sui0", &self.kabel), (FUNK, 2, "suiw0", &self.funk)] { let zu = |i: &str| w(p(if x.zustand == 100 { i } else { "/" }));
            dazu(pf, "org.freedesktop.NetworkManager.Device", g([("DeviceType", w(art)), ("Interface", w(name)), ("IpInterface", w("")), ("HwAddress", w("02:00:00:00:00:01")), ("Udi", w("")), ("State", w(x.zustand)), ("StateReason", w((x.zustand, x.grund))), ("ActiveConnection", w(p(x.lauf.as_ref().map_or("/", |l| &l.0)))), ("Ip4Config", zu(&format!("{PFAD}/IP4Config/{art}"))), ("Ip6Config", w(p("/")))])); }
        dazu(KABEL, "org.freedesktop.NetworkManager.Device.Wired", g([("Carrier", w(true)), ("Speed", w(2500u32))])); dazu(FUNK, "org.freedesktop.NetworkManager.Device.Wireless", g([("AccessPoints", objekte(vec![AP])), ("ActiveAccessPoint", w(p(if self.funk.zustand == 100 { AP } else { "/" }))), ("Bitrate", w(866_000u32)), ("WirelessCapabilities", w(0x40u32))]));
        dazu(AP, "org.freedesktop.NetworkManager.AccessPoint", g([("Ssid", w(b"Bergblick".to_vec())), ("Strength", w(77u8)), ("Flags", w(1u32)), ("WpaFlags", w(0u32)), ("RsnFlags", w(0x188u32)), ("Frequency", w(5180u32)), ("HwAddress", w("02:00:00:00:00:02"))]));
        for (d, x, (l, v)) in laeufe { dazu(l, "org.freedesktop.NetworkManager.Connection.Active", g([("Connection", w(p(v))), ("State", w(if x.zustand == 100 { 2u32 } else { 1 })), ("Devices", objekte(vec![d]))])) }
        for (n, x) in [(1, &self.kabel), (2, &self.funk)] { if x.zustand == 100 { let hand = x.lauf.as_ref().and_then(|l| self.verb.get(&l.1)).and_then(|v| v.0.get("ipv4")).and_then(|w| wert::<Vec<Werte>>(w, "address-data")).and_then(|v| wert::<String>(v.first()?, "address")).unwrap_or("192.168.1.20".into()); dazu(&format!("{PFAD}/IP4Config/{n}"), "org.freedesktop.NetworkManager.IP4Config", g([("AddressData", w(vec![HashMap::from([("address", Value::from(hand)), ("prefix", Value::from(24u32))])])), ("Gateway", w("192.168.1.1")), ("NameserverData", w(vec![HashMap::from([("address", Value::from("192.168.1.1"))])]))])) } }
        b
    }
}
#[derive(Clone)] struct Dienst { c: Connection, l: Arc<Mutex<Lage>> }
type Antwort = Result<(), (&'static str, &'static str)>;
impl Dienst {
    fn l<R>(&self, f: impl FnOnce(&mut Lage) -> R) -> R { f(&mut self.l.lock().unwrap()) }
    async fn signal(&self) { let _ = self.c.emit_signal(None::<&str>, PFAD, "org.freedesktop.DBus.Properties", "PropertiesChanged", &(NM, HashMap::<&str, Value>::new(), Vec::<&str>::new())).await; }
    /// Verbindung aufbauen wie der echte Dienst: erst nach einer Weile steht sie oder scheitert mit einem Grund
    fn los(&self, v: String, geraet: String) -> String {
        let a = self.l(|l| { l.nr += 1; let a = format!("{PFAD}/ActiveConnection/{}", l.nr); *l.geraet(&geraet) = Geraet { zustand: 70, grund: 0, lauf: Some((a.clone(), v.clone())) }; a }); let (ich, a2) = (self.clone(), a.clone());
        tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(400)).await; ich.l(|l| { let f = l.fehlt(&v); let g = l.geraet(&geraet); if g.lauf.as_ref().is_some_and(|x| x.0 == a2) { if f == 0 { g.zustand = 100 } else { *g = Geraet { zustand: 120, grund: f, lauf: None } } } }); ich.signal().await }); a
    }
    async fn antworten(&self, m: &zbus::Message) -> zbus::Result<()> {
        let k = m.header(); let (pfad, i, was) = (k.path().map(|p| p.to_string()).unwrap_or_default(), k.interface().map(|i| i.to_string()).unwrap_or_default(), k.member().map(|m| m.to_string()).unwrap_or_default()); let b = m.body(); let kurz = i.rsplit('.').next().unwrap_or("");
        let schreibt = !matches!(was.as_str(), "GetManagedObjects" | "GetAll" | "GetSettings" | "ListConnections"); if schreibt { self.l(|l| l.rufe.push(was.clone())); assert!(k.primary().flags().contains(zbus::message::Flags::AllowInteractiveAuth) || was == "RequestScan", "{was} ohne Passwortfrage") }
        if schreibt && self.l(|l| l.gesperrt) { return self.c.reply_error(&k, "org.freedesktop.NetworkManager.PermissionDenied", &"Not authorized").await }
        let leer: Antwort = match (kurz, was.as_str()) {
            ("ObjectManager", "GetManagedObjects") => return self.c.reply(&k, &self.l(|l| l.baum())).await,
            ("Properties", "GetAll") => { let x: String = b.deserialize()?; match self.l(|l| l.baum()).remove(&p(&pfad)).and_then(|mut o| o.remove(&x)) { Some(v) => return self.c.reply(&k, &v).await, None => Err(("org.freedesktop.DBus.Error.UnknownMethod", "weg")) } }
            ("Properties", "Set") => { let (_, n, v): (String, String, OwnedValue) = b.deserialize()?; let v = bool::try_from(v).unwrap(); self.l(|l| match n.as_str() { "WirelessEnabled" => { l.funk_an = v; l.funk = Geraet { zustand: if v { 30 } else { 20 }, ..Default::default() } } "WwanEnabled" => l.mobil_an = v, n => panic!("{n}") }); Ok(()) }
            ("NetworkManager", "Enable") => { let v: bool = b.deserialize()?; if self.l(|l| std::mem::replace(&mut l.an, v)) == v { Err(("org.freedesktop.NetworkManager.AlreadyEnabledOrDisabled", "schon so")) } else { Ok(()) } }
            ("NetworkManager", "ActivateConnection") => { let (v, g, _): (OwnedObjectPath, OwnedObjectPath, OwnedObjectPath) = b.deserialize()?; let art = if g.as_str() == FUNK { WLAN } else { "802-3-ethernet" }; let v = if v.as_str() == "/" { self.l(|l| l.verb.keys().find(|k| l.art(k) == art).cloned()) } else { Some(v.to_string()) }; match v { None => Err(("org.freedesktop.NetworkManager.UnknownConnection", "keine passt")), Some(v) => { let g = if g.as_str() != "/" { g.to_string() } else if self.l(|l| l.art(&v)) == WLAN { FUNK.into() } else { KABEL.into() }; let a = self.los(v, g); return self.c.reply(&k, &p(&a)).await } } }
            ("NetworkManager", "AddAndActivateConnection") => { let (mut e, g, _): (Einstellung, OwnedObjectPath, OwnedObjectPath) = b.deserialize()?; if e.is_empty() { e.insert("connection".into(), self::g([("type", w("802-3-ethernet")), ("id", w("Neu"))])); } let v = self.l(|l| l.neu(e)); let a = self.los(v.clone(), g.to_string()); return self.c.reply(&k, &(p(&v), p(&a))).await }
            ("NetworkManager", "DeactivateConnection") => { let a: OwnedObjectPath = b.deserialize()?; self.l(|l| for g in [KABEL, FUNK] { let g = l.geraet(g); if g.lauf.as_ref().is_some_and(|x| x.0 == a.as_str()) { *g = Geraet { zustand: 30, grund: 39, lauf: None } } }); Ok(()) }
            ("Device", "Disconnect") => { if self.l(|l| { let g = l.geraet(&pfad); let war = g.lauf.is_some(); *g = Geraet { zustand: 30, grund: 39, lauf: None }; war }) { Ok(()) } else { Err(("org.freedesktop.NetworkManager.Device.NotActive", "schon getrennt")) } }
            // Wie der echte Dienst: Passwörter vergleicht er dabei nicht, ein falsches fällt nicht auf
            ("Device", "Reapply") => { let v = self.l(|l| l.geraet(&pfad).lauf.clone()); let ich = self.clone(); let da = pfad.clone(); tokio::spawn(async move { ich.l(|l| l.geraet(&da).zustand = 70); tokio::time::sleep(Duration::from_millis(500)).await; ich.l(|l| { let f = match l.fehlt(&v.unwrap().1) { 8 => 0, f => f }; let g = l.geraet(&da); if f == 0 { g.zustand = 100 } else { *g = Geraet { zustand: 120, grund: f, lauf: None } } }) }); Ok(()) }
            ("Wireless", "RequestScan") => Err(("org.freedesktop.NetworkManager.Device.NotAllowed", "zu früh")),
            ("Settings", "ListConnections") => return self.c.reply(&k, &self.l(|l| l.verb.keys().map(|k| p(k)).collect::<Vec<_>>())).await,
            ("Settings", "AddConnection") => { let e: Einstellung = b.deserialize()?; let v = self.l(|l| l.neu(e)); return self.c.reply(&k, &p(&v)).await }
            ("Connection", "GetSettings") => match self.l(|l| l.verb.get(&pfad).map(|v| klon(&v.0))) { Some(e) => return self.c.reply(&k, &e).await, None => Err(("org.freedesktop.DBus.Error.UnknownMethod", "weg")) },
            ("Connection", "GetSecrets") => { let n: String = b.deserialize()?; match self.l(|l| l.verb[&pfad].1.get(&n).map(|_| klon(&l.verb[&pfad].1))) { Some(mut e) => { e.retain(|k, _| *k == n); return self.c.reply(&k, &e).await } None => Err(("org.freedesktop.NetworkManager.AgentManager.NoSecrets", "nichts da")) } }
            // Wie der echte Dienst: Kommt gar kein Geheimnis mit, bleiben die alten; sonst gelten nur die neuen
            ("Connection", "Update") => { let e: Einstellung = b.deserialize()?; if e.get("connection").and_then(|c| wert::<String>(c, "id")).as_deref() == Some("abgelehnt") { Err(("org.freedesktop.NetworkManager.Settings.Connection.InvalidProperty", "falsch")) } else { self.l(|l| { let (o, z) = Lage::trennen(e); let v = l.verb.get_mut(&pfad).unwrap(); v.0 = o; if !z.is_empty() { v.1 = z } }); Ok(()) } }
            ("Connection", "Delete") => { self.l(|l| { l.verb.remove(&pfad); for g in [KABEL, FUNK] { let g = l.geraet(g); if g.lauf.as_ref().is_some_and(|x| x.1 == pfad) { *g = Geraet { zustand: 30, grund: 38, lauf: None } } } }); Ok(()) }
            x => { eprintln!("nachgestellt fehlt: {x:?}"); Err(("org.freedesktop.DBus.Error.UnknownMethod", "gibt es nicht")) } };
        match leer { Ok(()) => { self.c.reply(&k, &()).await?; self.signal().await; Ok(()) } Err((n, t)) => self.c.reply_error(&k, n, &t).await }
    }
}
/// Eigener D-Bus ohne Dienste des Rechners; er endet mit dem Test
struct Bus(std::process::Child, PathBuf);
impl Drop for Bus { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); let _ = std::fs::remove_dir_all(&self.1); } }
fn bus() -> Bus {
    let o = std::env::temp_dir().join(format!("sui-netzdienst-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let dose = o.join("bus");
    std::fs::write(o.join("bus.conf"), format!(r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd"><busconfig><type>session</type><listen>unix:path={}</listen><auth>EXTERNAL</auth><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>"#, dose.display())).unwrap();
    let k = std::process::Command::new("dbus-daemon").arg(format!("--config-file={}", o.join("bus.conf").display())).arg("--nofork").arg("--nopidfile").spawn().expect("dbus-daemon"); for _ in 0..100 { if dose.exists() { break } std::thread::sleep(Duration::from_millis(30)) } assert!(dose.exists());
    let a = format!("unix:path={}", dose.display()); unsafe { std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", &a); std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &a); std::env::set_var("XDG_CONFIG_HOME", o.join("config")) } Bus(k, o)
}
fn auftrag(pfad: &str, vor: &Angaben, neu: Angaben) -> Netzauftrag { Netzauftrag { pfad: Some(pfad.into()), vor: vor.clone(), neu } }
async fn stand() -> Netz { d::lesen().await.unwrap() }

#[test] fn netzdienst() {
    // Vor jedem anderen Faden: Ab hier gibt es für dieses Programm nur noch den eigenen Bus
    let _bus = bus(); tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build().unwrap().block_on(async {
    let c = Connection::system().await.unwrap(); let dienst = Dienst { c: c.clone(), l: Arc::new(Mutex::new(Lage { an: true, funk_an: true, mobil_an: true, kabel: Geraet { zustand: 30, ..Default::default() }, funk: Geraet { zustand: 30, ..Default::default() }, ..Default::default() })) };
    // Ohne Dienst sagt die Seite genau das und scheitert nicht
    let n = stand().await; assert!(!n.da && !n.rechner.is_empty());
    let (hause, berg) = dienst.l(|l| (l.neu(Einstellung::from([("connection".into(), g([("id", w("Zu Hause")), ("type", w("802-3-ethernet")), ("uuid", w("00000000-0000-4000-8000-000000000001"))])), ("802-3-ethernet".into(), g([("eigenes", w("bleibt"))])), ("ipv4".into(), g([("method", w("auto"))])), ("ipv6".into(), g([("method", w("auto"))]))])),
        l.neu(Einstellung::from([("connection".into(), g([("id", w("Bergblick")), ("type", w(WLAN)), ("uuid", w("00000000-0000-4000-8000-000000000002"))])), (WLAN.into(), g([("ssid", w(b"Bergblick".to_vec())), ("mode", w("infrastructure"))])), (SCHUTZ.into(), g([("key-mgmt", w("wpa-psk")), ("psk", w("beispiel-wort"))])), ("ipv4".into(), g([("method", w("auto"))])), ("ipv6".into(), g([("method", w("auto"))]))]))));
    let mut strom = zbus::MessageStream::from(&c); let d2 = dienst.clone(); tokio::spawn(async move { while let Some(Ok(m)) = strom.next().await { if m.message_type() == Type::MethodCall { let d = d2.clone(); tokio::spawn(async move { d.antworten(&m).await.unwrap() }); } } }); c.request_name(NM).await.unwrap();

    // Lesen, trennen, wieder verbinden
    let n = stand().await; assert!(n.da && n.an && n.kann_hotspot && n.hotspot.is_none() && n.internet == 4); assert_eq!((n.kabel.len(), n.wlan.len(), n.verbindungen.len(), n.netze.len()), (1, 1, 2, 1)); assert!(n.netze[0].bekannt && n.netze[0].gesichert && !n.netze[0].aktiv); assert_eq!(n.flug, None, "ohne Bluetooth und Mobilfunk wäre es derselbe Schalter wie WLAN");
    let mut sicht = dienste::beobachten(&Seite::Internet); let erstes = tokio::time::timeout(Duration::from_secs(5), sicht.next()).await.unwrap(); assert!(matches!(erstes, Some(Ereignis::Teil(Teil::Netz(n))) if n.kabel[0].stand == Netzstand::Getrennt));
    d::geraet_an(KABEL, true).await.unwrap(); let k = stand().await.kabel.remove(0); assert_eq!((k.stand, k.v4.as_slice(), k.tempo, k.verb.as_str()), (Netzstand::Verbunden, &["192.168.1.20/24".to_string()][..], 2500, hause.as_str()));
    // Schaltet die Schnelleinstellung das Kabel, zeigt es die offene Seite sofort und nicht erst beim nächsten Takt (10 s)
    let warten = async |s: &mut iced::futures::stream::BoxStream<'static, Ereignis>, z| tokio::time::timeout(Duration::from_secs(3), async { loop { if let Some(Ereignis::Teil(Teil::Netz(n))) = s.next().await && n.kabel[0].stand == z { return } } }).await; warten(&mut sicht, Netzstand::Verbunden).await.expect("Signal kam nicht an");
    d::geraet_an(KABEL, false).await.unwrap(); warten(&mut sicht, Netzstand::Getrennt).await.expect("Signal kam nicht an"); d::geraet_an(KABEL, false).await.expect("schon getrennt ist recht"); d::netz_an(true).await.expect("schon an ist recht"); d::netz_an(false).await.unwrap(); assert!(!stand().await.an); d::netz_an(true).await.unwrap(); d::geraet_an(KABEL, true).await.unwrap(); drop(sicht);

    // Bearbeiten: gilt sofort und lässt sich zurücknehmen; Unbekanntes bleibt stehen
    let vor = d::angaben(&hause).await.unwrap(); let hand = |adresse: &str| { let mut a = vor.clone(); a.v4.weg = Weg::Hand; a.v4.adressen = format!("{adresse}/24"); a.v4.gateway = "192.168.1.1".into(); a };
    assert_eq!(d::sichern(&auftrag(&hause, &vor, hand("192.168.1.50"))).await.unwrap().as_deref(), Some("Zu Hause")); assert_eq!(stand().await.kabel[0].v4, ["192.168.1.50/24"]); dienst.l(|l| assert_eq!(wert::<String>(&l.verb[&hause].0["802-3-ethernet"], "eigenes").as_deref(), Some("bleibt")));
    d::zurueck().await.unwrap(); assert_eq!(stand().await.kabel[0].v4, ["192.168.1.20/24"]); assert_eq!(d::angaben(&hause).await.unwrap(), vor);
    // Klappt es damit nicht, gelten die alten Angaben wieder und das Netz läuft weiter
    let e = d::sichern(&auftrag(&hause, &vor, hand("192.168.1.66"))).await.unwrap_err().to_string(); assert_eq!(e, "Damit kam keine Verbindung zustande. Die alten Angaben gelten wieder"); assert_eq!(d::angaben(&hause).await.unwrap(), vor); tokio::time::sleep(Duration::from_millis(700)).await; assert_eq!(stand().await.kabel[0].v4, ["192.168.1.20/24"]);
    let mut a = vor.clone(); a.name = "abgelehnt".into(); assert!(d::sichern(&auftrag(&hause, &vor, a)).await.unwrap_err().to_string().starts_with("Der Netzwerkdienst nimmt diese Angaben nicht an")); assert_eq!(d::angaben(&hause).await.unwrap(), vor);
    // Passwortfrage abgebrochen: kein Fehler, nichts geändert
    dienst.l(|l| l.gesperrt = true); let e = d::sichern(&auftrag(&hause, &vor, hand("192.168.1.50"))).await.unwrap_err(); assert!(dienste::abgebrochen(&e)); dienst.l(|l| l.gesperrt = false); assert_eq!(d::angaben(&hause).await.unwrap(), vor);

    // WLAN: Geheimnisse überstehen jede Änderung, die sie nicht betrifft
    let psk = |p: &str| dienst.l(|l| l.verb[p].1.get(SCHUTZ).and_then(|w| wert::<String>(w, "psk"))); d::verb_an(&berg).await.unwrap(); let n = stand().await; assert_eq!((n.wlan[0].ssid.as_str(), n.wlan[0].tempo, n.wlan[0].mhz), ("Bergblick", 866, 5180)); let vor = d::angaben(&berg).await.unwrap(); assert_eq!((vor.schutz, vor.wort.0.as_str()), (Schutz::Wpa, "")); let mut a = vor.clone(); a.auto = false; a.rang = 5; d::sichern(&auftrag(&berg, &vor, a)).await.unwrap(); assert_eq!(psk(&berg).as_deref(), Some("beispiel-wort")); assert!(!d::angaben(&berg).await.unwrap().auto);
    let (wort, versteckt) = d::wort(&berg).await.unwrap(); assert!(wort.0 == "beispiel-wort" && !versteckt);
    // Neues Passwort für ein Netz, das gerade läuft: Ein falsches fällt sofort auf und das alte gilt wieder, ein richtiges bleibt und lässt sich zurücknehmen
    let vor = d::angaben(&berg).await.unwrap(); let mit = |w: &str| Angaben { wort: Geheim(w.into()), ..vor.clone() }; assert_eq!(d::sichern(&auftrag(&berg, &vor, mit("falsches-wort"))).await.unwrap_err().to_string(), "Damit kam keine Verbindung zustande. Die alten Angaben gelten wieder"); assert_eq!(psk(&berg).as_deref(), Some("beispiel-wort")); tokio::time::sleep(Duration::from_millis(700)).await; assert_eq!(stand().await.wlan[0].stand, Netzstand::Verbunden);
    assert_eq!(d::sichern(&auftrag(&berg, &vor, mit("besseres-wort"))).await.unwrap().as_deref(), Some("Bergblick")); assert_eq!(psk(&berg).as_deref(), Some("besseres-wort")); d::zurueck().await.unwrap(); assert_eq!(psk(&berg).as_deref(), Some("beispiel-wort"));
    // Falsches Passwort: verständlicher Grund, die alte Verbindung bleibt, kein Rest der neuen
    let z = stand().await.verbindungen.len(); assert_eq!(d::verbinden("Bergblick", Some("falsches-wort".into())).await.unwrap_err().to_string(), d::ABGELEHNT); assert_eq!(stand().await.verbindungen.len(), z); assert_eq!(psk(&berg).as_deref(), Some("beispiel-wort")); d::verbinden("Bergblick", Some("neues-wort".into())).await.unwrap(); let n = stand().await; assert_eq!(n.verbindungen.len(), z); let berg = n.verbindungen.iter().find(|v| v.ssid == "Bergblick").unwrap().pfad.clone(); assert_eq!(psk(&berg).as_deref(), Some("neues-wort"));
    assert_eq!(d::verbinden("Weit weg", None).await.unwrap_err().to_string(), "Dieses Netz ist gerade nicht in Reichweite"); d::suchen().await.expect("zu häufiges Suchen ist kein Fehler");

    // Hotspot: anlegen, benutzen, ausschalten; er steht nie in der Liste der gespeicherten Netze
    let (_, vorschlag, _) = d::hotspot_lesen().await.unwrap(); assert!(vorschlag.0.len() >= 8); d::hotspot_sichern("Annas PC", "lang-genug", Band::Lang).await.unwrap(); let n = stand().await; let h = n.hotspot.clone().unwrap(); assert!(h.an && h.name == "Annas PC" && n.verbindungen.len() == z && n.wlan[0].stand == Netzstand::Getrennt); let (name, wort, band) = d::hotspot_lesen().await.unwrap(); assert_eq!((name.as_str(), wort.0.as_str(), band), ("Annas PC", "lang-genug", Band::Lang)); d::hotspot_an(false).await.unwrap(); assert!(!stand().await.hotspot.unwrap().an);

    // Neue Kabelverbindung, vergessen, Funk aus und ein
    assert_eq!(d::sichern(&Netzauftrag { pfad: None, vor: Angaben::neu(Art::Kabel), neu: Angaben { name: "Labor".into(), ..Angaben::neu(Art::Kabel) } }).await.unwrap(), None); assert!(stand().await.verbindungen.iter().any(|v| v.name == "Labor" && !v.an)); d::vergessen("Bergblick").await.unwrap(); assert!(!stand().await.verbindungen.iter().any(|v| v.ssid == "Bergblick") && dienst.l(|l| l.verb.len()) == 3); d::flug(true).await.unwrap(); let n = stand().await; assert!(!n.wlan_an && !n.mobil_an && n.kabel[0].stand == Netzstand::Verbunden, "der Flugmodus lässt das Kabel in Ruhe"); d::wlan_an(true).await.unwrap(); assert!(stand().await.wlan_an);
    // Alle Kabelverbindungen gelöscht: Verbinden legt wieder eine an, niemand bleibt ohne Netz
    for v in stand().await.verbindungen { d::weg(&v.pfad).await.unwrap() } assert_eq!(stand().await.kabel[0].stand, Netzstand::Getrennt); d::geraet_an(KABEL, true).await.unwrap(); assert_eq!(stand().await.kabel[0].stand, Netzstand::Verbunden); let r = dienst.l(|l| l.rufe.clone()); assert!(["Disconnect", "Reapply", "GetSecrets", "Update"].iter().all(|w| r.iter().any(|x| x == w)));
    }) }
