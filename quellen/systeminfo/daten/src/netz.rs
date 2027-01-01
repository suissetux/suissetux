// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Netzwerk: Zähler aus /sys, Adressen und Fassungen vom NetworkManager, Funkgeräte von BlueZ
use crate::{bus, format, kennungen::{self, Namen}, modell::{Adapterkarte, Fakt, Kopf, Ton, fakt}, text::{hersteller, marke, sauber}, texte::{t, tf}, wurzel::Wurzel};
use std::{collections::BTreeSet, net::Ipv4Addr, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sorte { #[default] Kabel, Wlan, Mobil }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adapter { pub geraet: String, pub sorte: Sorte, pub name: String, pub marke: Option<String>, pub treiber: String, pub im_kernel: bool, pub fassung: String, pub firmware: String, pub mbit: Option<f64>, pub verbunden: bool, pub aus: bool, /// Aus dem NetworkManager
    pub v4: Option<String>, pub gateway: Option<String>, pub dns: Vec<String>, pub v6: bool, pub signal: Option<u8>, pub band: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Funk { pub da: bool, pub an: bool, pub fassung: String, pub treiber: String, pub geraete: Vec<Funkgeraet> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Funkgeraet { pub name: String, pub art: String, pub akku: Option<u8> }

/// Echte Netzwerkkarten; Brücken, Tunnel und Container haben kein Gerät dahinter
pub fn echte(w: &Wurzel) -> Vec<String> { w.ordner("/sys/class/net").into_iter().filter(|n| w.gibt(&format!("/sys/class/net/{n}/device"))).collect() }
/// Adapter der Standardroute, sonst der erste mit Verbindung, sonst der erste
pub fn wichtigster(w: &Wurzel) -> Option<String> {
    let e = echte(w); let route = w.datei("/proc/net/route").unwrap_or_default(); let mut v: Vec<(u32, String)> = route.lines().skip(1).filter_map(|z| { let s: Vec<&str> = z.split_whitespace().collect(); (*s.get(1)? == "00000000" && *s.get(7)? == "00000000" && e.iter().any(|x| x == s[0])).then(|| Some((s.get(6)?.parse().ok()?, s[0].to_string())))? }).collect(); v.sort();
    v.into_iter().next().map(|x| x.1).or_else(|| e.iter().find(|n| w.text(&format!("/sys/class/net/{n}/carrier")).as_deref() == Some("1")).cloned()).or_else(|| e.first().cloned())
}
fn kennung(w: &Wurzel, o: &str) -> Option<(bool, u16, u16)> {
    if let (Some(h), Some(g)) = (w.hex(&format!("{o}/vendor")), w.hex(&format!("{o}/device"))) { return Some((false, h as u16, g as u16)) }
    // USB: Die Kennung steht am Gerät, die Netzwerkkarte an einer seiner Schnittstellen
    let z = w.ziel(o)?; let u = z.rsplit_once('/')?.0.to_string(); Some((true, w.hex(&format!("{u}/idVendor"))? as u16, w.hex(&format!("{u}/idProduct"))? as u16))
}
pub fn adapter(w: &Wurzel, kernel: &str) -> Vec<Adapter> {
    let e = echte(w); let k: Vec<_> = e.iter().map(|n| kennung(w, &format!("/sys/class/net/{n}/device"))).collect(); let teil = |usb: bool| k.iter().flatten().filter(|x| x.0 == usb).map(|x| (x.1, x.2)).collect::<Vec<_>>();
    let (pci, usb): (Namen, Namen) = (kennungen::lesen(w, kennungen::PCI, &teil(false)), kennungen::lesen(w, kennungen::USB, &teil(true)));
    e.into_iter().zip(k).map(|(n, k)| {
        let o = format!("/sys/class/net/{n}"); let namen = k.map(|k| if k.0 { &usb } else { &pci }); let h = k.and_then(|k| namen?.hersteller(k.1)).unwrap_or(""); let g = k.and_then(|k| namen?.geraet((k.1, k.2))).unwrap_or("");
        let sorte = if w.gibt(&format!("{o}/wireless")) || w.gibt(&format!("{o}/phy80211")) { Sorte::Wlan } else if n.starts_with("wwan") || n.starts_with("wwp") { Sorte::Mobil } else { Sorte::Kabel };
        let treiber = w.verweis(&format!("{o}/device/driver")).unwrap_or_default(); let eigene = w.text(&format!("/sys/module/{}/version", treiber.replace('-', "_"))); let an = w.text(&format!("{o}/carrier")).as_deref() == Some("1") && w.text(&format!("{o}/operstate")).as_deref() != Some("down");
        let kurz = hersteller(h); let modell = kurzmodell(g); let name = match (kurz.is_empty(), modell.is_empty()) { (false, false) if !modell.to_lowercase().starts_with(&kurz.to_lowercase()) => format!("{kurz} {modell}"), (_, false) => modell, (false, true) => kurz, _ => match sorte { Sorte::Wlan => t("WLAN"), Sorte::Mobil => t("Mobilfunk"), Sorte::Kabel => t("Kabelnetzwerk") }.into() };
        Adapter { sorte, marke: marke(h), name, im_kernel: eigene.is_none(), fassung: eigene.unwrap_or_else(|| kernel.into()), treiber, mbit: w.zahl::<f64>(&format!("{o}/speed")).filter(|s| *s > 0.0 && *s < 1e7), verbunden: an, geraet: n, ..Default::default() }
    }).collect()
}
/// „Ethernet Controller I226-V“ wird „I226-V“: Die Gattung steht schon in der Überschrift
fn kurzmodell(s: &str) -> String { let mut s = s.split(" [").next().unwrap_or(s).to_string(); for w in ["Ethernet Controller ", "Ethernet Connection ", "Ethernet Adapter ", "Wireless Network Adapter", "PCI Express ", "PCIe ", "Gigabit Ethernet Controller", "Ethernet Controller", "Wireless LAN Controller", "Network Adapter"] { s = s.replace(w, "") } sauber(&s, 40) }

const NM: &str = "org.freedesktop.NetworkManager";
/// Was nur der NetworkManager weiss. Fehlt er, bleibt es bei den Angaben des Kernels.
pub fn ergaenzen(b: &bus::Bus, v: &mut [Adapter]) {
    let Some(alle) = b.objekte(NM, "/org/freedesktop") else { return }; let e = |o: &str, s: &str| alle.get(o)?.get(&format!("{NM}.{s}"));
    for ort in alle.keys() {
        let Some(d) = e(ort, "Device") else { continue }; let Some(a) = v.iter_mut().find(|a| Some(a.geraet.as_str()) == bus::text(d, "Interface").as_deref()) else { continue };
        let f = bus::text(d, "FirmwareVersion").unwrap_or_default(); if f != "N/A" { a.firmware = sauber(&f, 40) }
        if let Some(x) = bus::text(d, "DriverVersion").filter(|x| !x.is_empty() && *x != a.fassung) && a.im_kernel && !x.starts_with(|c: char| c.is_ascii_digit()) { a.fassung = sauber(&x, 40) }
        let stand = bus::zahl(d, "State").unwrap_or(0); a.verbunden = stand == 100; a.aus = stand <= 20;
        if let Some(c) = bus::pfad(d, "Ip4Config").and_then(|p| e(&p, "IP4Config")) { a.gateway = bus::text(c, "Gateway").filter(|g| !g.is_empty()); a.v4 = bus::tabellen(c, "AddressData").first().and_then(|m| bus::text(m, "address")); a.dns = bus::tabellen(c, "NameserverData").iter().filter_map(|m| bus::text(m, "address")).take(3).collect() }
        if let Some(c) = bus::pfad(d, "Ip6Config").and_then(|p| e(&p, "IP6Config")) { a.v6 = bus::tabellen(c, "AddressData").iter().filter_map(|m| bus::text(m, "address")).any(|x| !x.starts_with("fe80")) }
        if a.sorte == Sorte::Wlan && let Some(p) = e(ort, "Device.Wireless") {
            if a.verbunden { a.mbit = bus::zahl(p, "Bitrate").filter(|b| *b > 0).map(|b| b as f64 / 1000.0) }
            if let Some(ap) = bus::pfad(p, "ActiveAccessPoint").and_then(|p| e(&p, "AccessPoint")) { a.signal = bus::zahl(ap, "Strength").map(|s| s.min(100) as u8); a.band = match bus::zahl(ap, "Frequency").unwrap_or(0) { 2400..=2500 => "2,4 GHz", 4900..=5924 => "5 GHz", 5925..=7200 => "6 GHz", _ => "" }.into() }
        }
    }
    if let Some(m) = alle.get("/org/freedesktop/NetworkManager").and_then(|o| o.get(NM)) && bus::ja(m, "WirelessEnabled") == Some(false) { for a in v.iter_mut().filter(|a| a.sorte == Sorte::Wlan) { a.aus = true } }
}
pub fn funk(w: &Wurzel, b: Option<&bus::Bus>) -> Funk {
    let mut f = Funk { da: !w.ordner("/sys/class/bluetooth").is_empty(), ..Default::default() }; if !f.da { return f } f.treiber = w.ordner("/sys/class/bluetooth").first().and_then(|n| w.verweis(&format!("/sys/class/bluetooth/{n}/device/driver"))).unwrap_or_default();
    // Nur fragen, wenn BlueZ läuft: Die App startet keine Dienste dafür
    let Some(alle) = b.filter(|b| b.laeuft("org.bluez")).and_then(|b| b.objekte("org.bluez", "/")) else { return f };
    for o in alle.values() {
        if let Some(a) = o.get("org.bluez.Adapter1") { f.an |= bus::ja(a, "Powered") == Some(true); if let Some(v) = bus::zahl(a, "Version") { f.fassung = match v { 6 => "4.0", 7 => "4.1", 8 => "4.2", 9 => "5.0", 10 => "5.1", 11 => "5.2", 12 => "5.3", 13 => "5.4", 14 => "6.0", 15 => "6.1", _ => "" }.into() } }
        if let Some(d) = o.get("org.bluez.Device1") && bus::ja(d, "Connected") == Some(true) { f.geraete.push(Funkgeraet { name: sauber(&bus::text(d, "Alias").unwrap_or_default(), 60), art: bus::text(d, "Icon").unwrap_or_default(), akku: o.get("org.bluez.Battery1").and_then(|b| bus::zahl(b, "Percentage")).map(|p| p.min(100) as u8) }) }
    }
    f.geraete.sort_by(|a, b| a.name.cmp(&b.name)); f
}

impl Funk {
    pub fn name(&self) -> String { if self.fassung.is_empty() { "Bluetooth".into() } else { format!("Bluetooth {}", self.fassung) } }
    pub fn stand(&self) -> (String, Ton) { if !self.an { (t("Ausgeschaltet").into(), Ton::Matt) } else { match self.geraete.len() { 0 => (t("Eingeschaltet, kein Gerät verbunden").into(), Ton::Matt), 1 => (t("1 Gerät verbunden").into(), Ton::Gut), n => (tf("{n} Geräte verbunden", &[("{n}", &n.to_string())]), Ton::Gut) } } }
    pub fn karte(&self, kernel: &str) -> Adapterkarte { let (stand, ton) = self.stand(); let mut werte = vec![]; if !self.treiber.is_empty() { werte.push(fakt(t("Treiber"), &*self.treiber)); werte.push(fakt(t("Version"), tf("{v} (Kernel)", &[("{v}", kernel)]))) } werte.push(fakt(t("Dienst"), "BlueZ")); Adapterkarte { art: "bt", name: self.name(), marke: None, stand, ton, werte } }
}
impl Adapter {
    pub fn karte(&self) -> Adapterkarte { let (stand, ton) = self.stand(); Adapterkarte { art: self.art(), name: self.name.clone(), marke: self.marke.clone(), stand, ton, werte: self.werte() } }
    pub fn art(&self) -> &'static str { if self.sorte == Sorte::Kabel { "lan" } else { "wifi" } }
    pub fn gattung(&self) -> &'static str { match self.sorte { Sorte::Kabel => t("Kabelnetzwerk"), Sorte::Wlan => t("WLAN"), Sorte::Mobil => t("Mobilfunk") } }
    pub fn stand(&self) -> (String, Ton) {
        if self.verbunden { (match self.mbit { Some(m) => format!("{}, {}", t("Verbunden"), format::leitung(m)), None => t("Verbunden").into() }, Ton::Gut) } else if self.aus && self.sorte != Sorte::Kabel { (t("Ausgeschaltet").into(), Ton::Matt) } else { (t("Nicht verbunden").into(), Ton::Matt) }
    }
    fn fassungstext(&self) -> String { if self.im_kernel { tf("{v} (Kernel)", &[("{v}", &self.fassung)]) } else { self.fassung.clone() } }
    pub fn werte(&self) -> Vec<Fakt> { let mut v = vec![]; if !self.treiber.is_empty() { v.push(fakt(t("Treiber"), &*self.treiber)); v.push(fakt(t("Version"), self.fassungstext())) }
    if !self.firmware.is_empty() { v.push(fakt(t("Firmware"), &*self.firmware)) }
    if self.sorte == Sorte::Wlan { v.push(fakt(t("Signal"), self.signal.map_or("–".into(), |s| if self.band.is_empty() { format!("{s} %") } else { format!("{s} %, {}", self.band) }))) } v }
    pub fn kopf(&self) -> Kopf { let mut u = vec![self.name.clone()]; if let Some(m) = self.mbit.filter(|_| self.verbunden) { u.push(format::leitung(m)) } u.push(if self.verbunden { t("verbunden") } else { t("nicht verbunden") }.into()); Kopf { art: self.art(), titel: self.gattung().into(), unter: u.join(", "), marke: self.marke.clone() } }
    pub fn fakten(&self, l: &Messung, antwort: Option<&Antwort>) -> Vec<Fakt> {
        let p = |a: &str, b: Option<String>| Fakt { a: a.into(), b: b.unwrap_or_else(|| "–".into()), privat: true }; let menge = |b: Option<u64>| b.map_or_else(|| t("Nicht messbar").into(), format::platz);
        let mut v = vec![p(t("IPv4-Adresse"), self.v4.clone()), p(t("Gateway"), self.gateway.clone()), p(t("DNS-Server"), Some(self.dns.join(", ")).filter(|s| !s.is_empty())), fakt("IPv6", if self.v6 { t("Aktiv") } else { t("Nicht aktiv") }), fakt(t("Empfangen seit dem Start"), menge(l.empfangen)), fakt(t("Gesendet seit dem Start"), menge(l.gesendet))];
        let (z, w) = match antwort { Some(a) => (a.ms.map_or_else(|| t("Keine Antwort").to_string(), |m| if m < 1.0 { t("unter 1 ms").into() } else { format!("{} ms", format::zahl(m as f64, 0)) }), format!("{} %", a.verlust)), None => (t("Noch nicht gemessen").into(), t("Noch nicht gemessen").into()) }; v.push(fakt(t("Antwortzeit"), z)); v.push(fakt(t("Paketverluste"), w)); v
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Messung { pub geraet: String, /// Bits je Sekunde
    pub ab: Option<f64>, pub auf: Option<f64>, pub empfangen: Option<u64>, pub gesendet: Option<u64>, pub mbit: Option<f64> }
impl Messung { pub fn last(&self) -> Option<f32> { let m = self.mbit.filter(|m| *m > 0.0)?; Some((self.ab?.max(self.auf?) / (m * 1e6) * 100.0).clamp(0.0, 100.0) as f32) } }
#[derive(Default)]
pub struct Messer { alt: Option<(String, Instant, u64, u64)> }
impl Messer {
    pub fn messen(&mut self, w: &Wurzel) -> Messung { self.messen_um(w, Instant::now()) }
    pub fn messen_um(&mut self, w: &Wurzel, jetzt: Instant) -> Messung {
        let Some(n) = wichtigster(w) else { self.alt = None; return Messung::default() }; let z = |d: &str| w.zahl::<u64>(&format!("/sys/class/net/{n}/statistics/{d}")); let (Some(r), Some(s)) = (z("rx_bytes"), z("tx_bytes")) else { return Messung { geraet: n, ..Default::default() } };
        let mut m = Messung { mbit: w.zahl::<f64>(&format!("/sys/class/net/{n}/speed")).filter(|x| *x > 0.0 && *x < 1e7), empfangen: Some(r), gesendet: Some(s), geraet: n.clone(), ..Default::default() };
        // Nach einem Wechsel oder wenn der Zähler neu beginnt, gibt es erst beim nächsten Mal einen Wert
        if let Some((a, seit, ar, a_s)) = &self.alt && *a == n && r >= *ar && s >= *a_s { let dt = jetzt.duration_since(*seit).as_secs_f64(); if dt > 0.05 { m.ab = Some((r - ar) as f64 * 8.0 / dt); m.auf = Some((s - a_s) as f64 * 8.0 / dt) } } self.alt = Some((n, jetzt, r, s)); m
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Antwort { pub ms: Option<f32>, pub verlust: u8 }
fn pruefsumme(b: &[u8]) -> u16 { let mut s: u32 = b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]) as u32).sum(); while s >> 16 != 0 { s = (s & 0xffff) + (s >> 16) } !(s as u16) }
/// Nur Adressen im eigenen Netz; für alles andere gibt es auch keinen Knopf
fn messbar(g: &str) -> Option<Ipv4Addr> { g.parse().ok().filter(|ip: &Ipv4Addr| ip.is_private() || ip.is_link_local()) }
impl Adapter {
    /// Woran eine gemessene Antwortzeit hängt: Wechselt das Netz, gilt sie nicht mehr. Wird nur verglichen und nie gezeigt.
    pub fn messziel(&self) -> Option<[String; 3]> { let g = self.gateway.as_deref().filter(|g| messbar(g).is_some())?; Some([self.geraet.clone(), g.to_string(), self.v4.clone().unwrap_or_default()]) }
}
/// Fünf kleine Anfragen an das eigene Gateway, nur auf Knopfdruck. Andere Ziele nimmt die Funktion nicht an.
pub fn antwortzeit(gateway: &str) -> Option<Antwort> {
    use socket2::{Domain, Protocol, Socket, Type}; use std::io::Read; let ip = messbar(gateway)?;
    let mut s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)).ok()?; s.set_read_timeout(Some(Duration::from_millis(800))).ok()?; s.connect(&std::net::SocketAddrV4::new(ip, 0).into()).ok()?; let (mut zeiten, zahl) = (vec![], 5u16);
    for i in 0..zahl {
        let mut p = vec![8, 0, 0, 0, 0, 0]; p.extend(i.to_be_bytes()); p.extend([0x53; 32]); let c = pruefsumme(&p); p[2..4].copy_from_slice(&c.to_be_bytes()); let ab = Instant::now(); if s.send(&p).is_err() { continue } let mut b = [0u8; 256];
        while ab.elapsed() < Duration::from_millis(800) { match s.read(&mut b) { Ok(n) if n >= 8 && b[0] == 0 && b[6..8] == i.to_be_bytes() => { zeiten.push(ab.elapsed().as_secs_f32() * 1000.0); break } Ok(_) => {} Err(_) => break } } std::thread::sleep(Duration::from_millis(150));
    }
    let n = zeiten.len() as f32; Some(Antwort { ms: (n > 0.0).then(|| zeiten.iter().sum::<f32>() / n), verlust: ((zahl - zeiten.len() as u16) * 100 / zahl) as u8 })
}
/// Netzlaufwerke: nur was schon eingehängt ist. Das Heimnetz wird nicht durchsucht.
pub fn ablagen(w: &Wurzel) -> Vec<(String, &'static str)> {
    let mut g = BTreeSet::new(); crate::laufwerke::mounts(w).into_iter().filter_map(|m| { let a = match m.art.as_str() { "nfs" | "nfs4" => "NFS", "cifs" | "smb3" => "SMB", "fuse.sshfs" => "SFTP", "davfs" | "fuse.davfs2" => "WebDAV", _ => return None }; let n = sauber(m.ort.rsplit('/').next().unwrap_or(""), 40); g.insert(m.quelle).then_some((n, a)) }).collect()
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn namen() { assert_eq!([kurzmodell("Ethernet Controller I226-V"), kurzmodell("MT7922 802.11ax PCI Express Wireless Network Adapter"), kurzmodell("RTL8125 2.5GbE Controller [x]")], ["I226-V", "MT7922 802.11ax", "RTL8125 2.5GbE Controller"]) }
    #[test] fn ping_nur_ins_eigene_netz() { assert!(antwortzeit("8.8.8.8").is_none() && antwortzeit("; rm").is_none() && antwortzeit("").is_none()); assert_eq!(pruefsumme(&[8, 0, 0, 0, 0, 0, 0, 1]), !0x0801) }
}
