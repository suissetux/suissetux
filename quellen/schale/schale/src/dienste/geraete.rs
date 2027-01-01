// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Merkt sofort, wenn ein USB-Gerät kommt oder geht, und meldet, was es ist: Sicherheitsschlüssel, Maus, Webcam, Drucker und so weiter.
//! Der Kern meldet es selbst, das geht ohne besondere Rechte und ohne dauerndes Nachsehen. Gelesen wird nur, was der Kern und udev schon wissen; das Gerät selbst wird nicht angesprochen.
//! Laufwerke meldet `laufwerk.rs`, weil erst dort Name und Ordner bekannt sind.
use super::Ev;
use crate::daten::{Ereignis, Nachricht};
use kern::{klaenge::Klang, t, tf};
use rustix::{net::{self, AddressFamily, RecvFlags, SocketFlags, SocketType, netlink, sockopt}, time::{ClockId, clock_gettime}};
use std::{collections::HashMap, path::Path, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Art { #[default] Unbekannt, Schluessel, Finger, Tastatur, Maus, Empfaenger, Spiel, Stift, Touchpad, Kopfhoerer, Lautsprecher, Mikrofon, Ton, Webcam, Kamera, Handy, Drucker, Netz, Wlan, Bluetooth, Kartenleser, Chipkarte, Scheiben, Seriell, Hub, Laufwerk }
impl Art {
    fn wort(self) -> &'static str { t(match self { Self::Unbekannt => "USB-Gerät", Self::Schluessel => "Sicherheitsschlüssel", Self::Finger => "Fingerabdruckleser", Self::Tastatur => "Tastatur", Self::Maus => "Maus", Self::Empfaenger => "Funkempfänger", Self::Spiel => "Gamecontroller", Self::Stift => "Grafiktablett", Self::Touchpad => "Touchpad", Self::Kopfhoerer => "Kopfhörer", Self::Lautsprecher => "Lautsprecher", Self::Mikrofon => "Mikrofon", Self::Ton => "Audiogerät", Self::Webcam => "Webcam", Self::Kamera => "Kamera", Self::Handy => "Handy", Self::Drucker => "USB-Drucker", Self::Netz => "Netzwerkadapter", Self::Wlan => "WLAN-Adapter", Self::Bluetooth => "Bluetooth-Adapter", Self::Kartenleser => "Kartenleser", Self::Chipkarte => "Chipkartenleser", Self::Scheiben => "CD/DVD-Laufwerk", Self::Seriell => "Serieller Anschluss", Self::Hub => "USB-Hub", Self::Laufwerk => "Laufwerk" }) }
    fn bild(self) -> &'static str { match self { Self::Unbekannt => ":usb-geraet", Self::Schluessel => ":usb-schluessel", Self::Finger => ":usb-finger", Self::Tastatur => ":bt-tastatur", Self::Maus | Self::Touchpad => ":bt-maus", Self::Empfaenger => ":usb-geraet", Self::Spiel => ":bt-spiel", Self::Stift => ":bt-stift", Self::Kopfhoerer => ":bt-headset", Self::Lautsprecher | Self::Ton => ":bt-lautsprecher", Self::Mikrofon => ":bt-mikrofon", Self::Webcam | Self::Kamera => ":bt-kamera", Self::Handy => ":bt-handy", Self::Drucker => ":bt-drucker", Self::Netz | Self::Wlan => ":usb-netz", Self::Bluetooth => ":bt-unbekannt", Self::Kartenleser | Self::Chipkarte => ":usb-leser", Self::Scheiben => "drive-optical", Self::Seriell => ":usb-seriell", Self::Hub => ":usb-hub", Self::Laufwerk => "drive-removable-media" } }
    /// Wohin ein Klick führt: Seite der Einstellungen oder Ort in Dolphin
    fn ziel(self, mtp: bool) -> Option<(String, &'static str)> { Some(match self { Self::Schluessel | Self::Finger => ("seite:sicherheit".into(), "Ansehen"), Self::Tastatur => ("seite:tastatur".into(), "Ansehen"), Self::Maus | Self::Touchpad => ("seite:maus".into(), "Ansehen"), Self::Kopfhoerer | Self::Lautsprecher | Self::Mikrofon | Self::Ton => ("seite:ton".into(), "Ansehen"), Self::Drucker => ("seite:drucker".into(), "Ansehen"), Self::Netz | Self::Wlan => ("seite:internet".into(), "Ansehen"), Self::Bluetooth => ("seite:bluetooth".into(), "Ansehen"), Self::Handy | Self::Kamera if mtp => ("ort:mtp:/".into(), "Öffnen"), _ => return None }) }
}
/// Was der Kern und udev über ein Gerät sagen
#[derive(Clone, Debug, Default)]
struct Merkmale { vid: u16, hersteller: String, produkt: String, klassen: Vec<(u8, u8, u8)>, /// HID-Beschreibung nennt FIDO
    fido: bool, /// Angaben wie „MOUSE“ aus ID_INPUT_MOUSE
    eingabe: Vec<String>, netz: bool, wlan: bool, seriell: bool, mtp: bool, /// Laufwerke dahinter: Name beim Kern, hat es einen Datenträger?
    platten: Vec<(String, bool)> }
fn erkennen(m: &Merkmale) -> Art {
    let hat = |k: u8| m.klassen.iter().any(|x| x.0 == k); let ein = |n: &str| m.eingabe.iter().any(|e| e == n); let name = m.produkt.to_lowercase(); let nennt = |w: &[&str]| w.iter().any(|w| name.contains(w)); let hid = m.klassen.iter().find(|k| k.0 == 3 && k.1 == 1).map(|k| k.2);
    // Yubico, Nitrokey und alle anderen mit FIDO
    if m.fido || m.vid == 0x1050 { return Art::Schluessel } if hat(7) { return Art::Drucker }
    if hat(8) { return if m.platten.iter().any(|p| p.0.starts_with("sr")) { Art::Scheiben } else if !m.platten.is_empty() && m.platten.iter().all(|p| !p.1) { Art::Kartenleser } else { Art::Laufwerk } }
    // Android nennt sich über MTP, das iPhone über seinen Hersteller; Fotokameras kennt man an den bekannten Marken
    if m.mtp || hat(6) { return if [0x04a9, 0x04b0, 0x054c, 0x04cb, 0x07b4, 0x33a2, 0x04da, 0x2672, 0x2ca3, 0x25fb, 0x1003, 0x1a98].contains(&m.vid) { Art::Kamera } else { Art::Handy } }
    if hat(0x0e) { return Art::Webcam } if m.klassen.iter().any(|k| *k == (0xe0, 1, 1)) { return Art::Bluetooth } if m.wlan { return Art::Wlan } if m.netz { return Art::Netz }
    if nennt(&["fingerprint", "finger print", "fingprint"]) { return Art::Finger } if ein("JOYSTICK") && !matches!(hid, Some(1 | 2)) { return Art::Spiel }
    if hat(1) { return if nennt(&["headset", "headphone", "earphone", "earbud", "kopfh"]) { Art::Kopfhoerer } else if nennt(&["microphone", "mikrofon", " mic", "podcast"]) { Art::Mikrofon } else if nennt(&["speaker", "soundbar", "lautsprecher"]) { Art::Lautsprecher } else { Art::Ton } }
    if ein("TABLET") { return Art::Stift } if hat(3) && nennt(&["receiver", "empf", "dongle", "unifying", "2.4g", "wireless adapter"]) { return Art::Empfaenger }
    match hid { Some(1) => return Art::Tastatur, Some(2) => return Art::Maus, _ => {} } if ein("TOUCHPAD") { return Art::Touchpad } if ein("MOUSE") { return Art::Maus } if ein("KEYBOARD") { return Art::Tastatur }
    if hat(0x0b) { return Art::Chipkarte } if m.seriell { return Art::Seriell } if hat(9) { return Art::Hub } Art::Unbekannt
}
/// Was das Gerät von sich sagt, lesbar und kurz: „Logitech G305“. Der Text stammt vom Gerät, darum ohne Steuerzeichen.
fn benannt(m: &Merkmale, art: Art) -> String {
    let rein = |s: &str| s.chars().filter(|c| !c.is_control()).collect::<String>().replace(['®', '™'], "").replace("(TM)", "").replace("(R)", "").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut h = rein(&m.hersteller); for e in [" Inc.", " Inc", " Corporation", " Corp.", " Corp", " Co., Ltd.", " Co., Ltd", " Co.,Ltd.", " Co.,Ltd", " Ltd.", " Ltd", " GmbH", " AG", " Technology", " Technologies", " Electronics", " Computer", ","] { while let Some(k) = h.strip_suffix(e) { h = k.trim_end().into() } }
    let mut p = rein(&m.produkt); if m.vid == 0x1050 { p = p.split(' ').filter(|w| !["FIDO", "CCID", "OTP", "U2F"].iter().any(|k| w.contains(k))).collect::<Vec<_>>().join(" ") }
    let egal = ["generic", "usb", "unknown", "linux", "vendor", "manufacturer"]; if h.chars().count() < 2 || egal.iter().any(|e| h.to_lowercase().starts_with(e)) { h.clear() }
    let n = if p.is_empty() { h } else if h.is_empty() || p.to_lowercase().contains(&h.split(' ').next().unwrap_or("").to_lowercase()) || m.vid == 0x1050 { p } else { format!("{h} {p}") };
    if n.is_empty() { art.wort().into() } else if n.chars().count() > 60 { format!("{}…", n.chars().take(59).collect::<String>().trim_end()) } else { n }
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Geraet { name: String, art: Art, vid: u16, mtp: bool }
impl Geraet { fn kennung(&self) -> String { if self.art == Art::Hub { "usb:hub".into() } else { format!("usb:{:04x}:{}", self.vid, self.name) } } }

fn udev(datei: &str) -> HashMap<String, String> { std::fs::read_to_string(format!("/run/udev/data/{datei}")).unwrap_or_default().lines().filter_map(|z| z.strip_prefix("E:")?.split_once('=')).map(|(k, w)| (k.into(), w.into())).collect() }
fn lies(p: &Path, n: &str) -> String { std::fs::read_to_string(p.join(n)).map(|t| t.trim().to_string()).unwrap_or_default() }
/// Ordner unter `p` bis in diese Tiefe, ohne Verknüpfungen und ohne die Geräte, die an einem Hub weiter hinten hängen
fn darunter(p: &Path, tiefe: u8, f: &mut dyn FnMut(&Path)) { if tiefe == 0 { return } for e in std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) { let q = e.path(); if q.join("idVendor").exists() { continue } f(&q); darunter(&q, tiefe - 1, f) } }
fn ansehen(p: &Path) -> Option<Geraet> {
    let hex = |s: String| u16::from_str_radix(&s, 16).unwrap_or(0); let klein = |s: String| u8::from_str_radix(&s, 16).unwrap_or(0); if !p.join("idVendor").exists() { return None } let u = udev(&format!("c{}", lies(p, "dev"))); let sonst = |s: String, k: &str| if s.is_empty() { u.get(k).cloned().unwrap_or_default() } else { s };
    let mut m = Merkmale { vid: hex(lies(p, "idVendor")), hersteller: sonst(lies(p, "manufacturer"), "ID_VENDOR_FROM_DATABASE"), produkt: sonst(lies(p, "product"), "ID_MODEL_FROM_DATABASE"), mtp: ["ID_MTP_DEVICE", "ID_MEDIA_PLAYER"].iter().any(|k| u.contains_key(*k)), ..Default::default() };
    darunter(p, 9, &mut |q| {
        if q.join("bInterfaceClass").exists() { m.klassen.push((klein(lies(q, "bInterfaceClass")), klein(lies(q, "bInterfaceSubClass")), klein(lies(q, "bInterfaceProtocol")))) }
        let n = q.file_name().unwrap_or_default().to_string_lossy().into_owned(); let eltern = q.parent().and_then(|e| e.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        // Seite 0xF1D0 in der HID-Beschreibung ist für FIDO reserviert
        if let Ok(d) = std::fs::read(q.join("report_descriptor")) { m.fido |= d.windows(3).any(|w| w == [0x06, 0xd0, 0xf1]) }
        match eltern.as_str() { "net" => { m.netz = true; m.wlan |= q.join("phy80211").exists() || q.join("wireless").exists() } "block" => m.platten.push((n.clone(), lies(q, "size").parse::<u64>().unwrap_or(0) > 0)), "tty" => m.seriell = true, _ => {} } if n.starts_with("ttyUSB") { m.seriell = true }
        if n.starts_with("event") && eltern.starts_with("input") { for k in udev(&format!("c{}", lies(q, "dev"))).keys().filter_map(|k| k.strip_prefix("ID_INPUT_")) { if !m.eingabe.iter().any(|e| e == k) { m.eingabe.push(k.into()) } } }
    });
    if m.klassen.is_empty() { m.klassen.push((klein(lies(p, "bDeviceClass")), 0, 0)) } let art = erkennen(&m); Some(Geraet { name: benannt(&m, art), art, vid: m.vid, mtp: m.mtp })
}
/// Aus allem, was in einem Zug kam oder ging, werden Meldungen: bis zwei Geräte einzeln, mehr (eine Dockingstation) zusammen
fn meldungen(v: &[Geraet], dazu: bool) -> Vec<Nachricht> {
    let mut g: Vec<&Geraet> = vec![]; for x in v.iter().filter(|x| x.art != Art::Laufwerk) { if !g.iter().any(|y| y.kennung() == x.kennung()) { g.push(x) } }
    // Ein Hub nennt sich nur, wenn er allein kommt
    if v.iter().any(|x| x.art != Art::Hub) { g.retain(|x| x.art != Art::Hub) } let klang = Some(if dazu { Klang::Eingesteckt } else { Klang::Entfernt });
    if g.len() > 2 { return vec![Nachricht { kennung: "usb:mehrere".into(), titel: tf(if dazu { "{} USB-Geräte angeschlossen" } else { "{} USB-Geräte entfernt" }, &g.len().to_string()), text: g.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "), symbol: Art::Hub.bild().into(), klang, aktionen: vec![] }] }
    g.into_iter().map(|x| Nachricht { kennung: x.kennung(), titel: x.name.clone(), text: tf(if dazu { "{} angeschlossen" } else { "{} entfernt" }, x.art.wort()), symbol: x.art.bild().into(), klang, aktionen: x.art.ziel(x.mtp).filter(|_| dazu).map(|(z, w)| vec![("default".into(), String::new()), (z, t(w).into())]).unwrap_or_default() }).collect()
}

/// Ort im Kern und `true` für gekommen, `false` für gegangen; nur ganze Geräte, keine einzelnen Schnittstellen und nicht die Anschlüsse des Computers selbst
fn lesen(m: &[u8]) -> Option<(bool, String)> {
    let mut felder = m.split(|b| *b == 0).filter_map(|z| std::str::from_utf8(z).ok()); let mut dazu = None; let (mut usb, mut ganz, mut ort) = (false, false, String::new());
    for z in &mut felder { match z.split_once('=') {
        Some(("ACTION", a)) => dazu = match a { "add" => Some(true), "remove" => Some(false), _ => return None }, Some(("SUBSYSTEM", s)) => usb = s == "usb", Some(("DEVTYPE", d)) => ganz = d == "usb_device",
        Some(("DEVPATH", p)) => { if p.contains("..") || p.rsplit('/').next().is_some_and(|n| n.strip_prefix("usb").is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))) { return None } ort = p.into() } _ => {} } }
    dazu.filter(|_| usb && ganz && ort.starts_with('/')).map(|d| (d, ort))
}
/// Zeit im Standby: die eine Uhr läuft dabei weiter, die andere nicht
fn geschlafen() -> i64 { clock_gettime(ClockId::Boottime).tv_sec - clock_gettime(ClockId::Monotonic).tv_sec }
/// Was gerade kam und ging und noch auf seine Nachricht wartet
#[derive(Default)]
struct Sammler { da: HashMap<String, Geraet>, kam: Vec<String>, ging: Vec<Geraet>, seit: Option<Instant>, zuletzt: Option<Instant> }
impl Sammler {
    fn merken(&mut self, dazu: bool, ort: String, jetzt: Instant) { if dazu { self.kam.push(ort) } else if self.kam.contains(&ort) { self.kam.retain(|k| *k != ort) } else if let Some(g) = self.da.remove(&ort) { self.ging.push(g) } self.seit.get_or_insert(jetzt); self.zuletzt = Some(jetzt); }
    /// Kurz warten, bis Ruhe ist: udev und die Treiber brauchen einen Augenblick, und an einer Dockingstation hängt vieles auf einmal
    fn faellig(&self, jetzt: Instant) -> bool { self.zuletzt.is_some_and(|z| jetzt.duration_since(z) > Duration::from_millis(900)) || self.seit.is_some_and(|s| jetzt.duration_since(s) > Duration::from_millis(3500)) }
    fn leeren(&mut self, ansehen: &dyn Fn(&str) -> Option<Geraet>) -> Vec<Nachricht> {
        (self.seit, self.zuletzt) = (None, None); let mut neu = vec![]; for o in std::mem::take(&mut self.kam) { if let Some(g) = ansehen(&o) { self.da.insert(o, g.clone()); neu.push(g) } } let mut weg = std::mem::take(&mut self.ging);
        // Handys melden sich beim Wechsel der Betriebsart ab und gleich wieder an; das ist kein Aus- und Einstecken
        weg.retain(|w| match neu.iter().position(|n| n == w) { Some(i) => { neu.remove(i); false } None => !neu.iter().any(|n| n.vid == w.vid && n.name == w.name) }); let mut m = meldungen(&weg, false); m.extend(meldungen(&neu, true)); m
    }
}
pub fn laufen(ev: Ev) {
    let auf = || -> rustix::io::Result<rustix::fd::OwnedFd> { let s = net::socket_with(AddressFamily::NETLINK, SocketType::DGRAM, SocketFlags::CLOEXEC, Some(netlink::KOBJECT_UEVENT))?; net::bind(&s, &netlink::SocketAddrNetlink::new(0, 1))?; Ok(s) };
    let s = match auf() { Ok(s) => s, Err(e) => return eprintln!("USB-Geräte: {e}") }; let mut puffer = vec![0u8; 16 * 1024]; let (mut schlaf, mut wach) = (geschlafen(), None::<Instant>); let ansehen_im_kern = |o: &str| ansehen(Path::new(&format!("/sys{o}")));
    // Was schon steckt, ist keine Neuigkeit, aber sein Name wird gebraucht, wenn es geht
    let mut m = Sammler::default(); for e in std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten() { if let Ok(p) = e.path().canonicalize() && !e.file_name().to_string_lossy().starts_with("usb") && let Some(g) = ansehen(&p) && let Ok(o) = p.strip_prefix("/sys") { m.da.insert(format!("/{}", o.display()), g); } }
    loop {
        let _ = sockopt::set_socket_timeout(&s, sockopt::Timeout::Recv, m.seit.map(|_| Duration::from_millis(250)));
        let n = match net::recv(&s, &mut puffer[..], RecvFlags::empty()) { Ok((n, _)) => n, Err(rustix::io::Errno::AGAIN) => 0, Err(rustix::io::Errno::INTR | rustix::io::Errno::NOBUFS) => continue, Err(e) => return eprintln!("USB-Geräte: {e}") };
        if let Some((dazu, ort)) = lesen(&puffer[..n.min(16 * 1024)]) {
            // Nach dem Standby melden sich alle Geräte neu, das ist kein Einstecken
            let g = geschlafen(); if g > schlaf + 1 { wach = Some(Instant::now()) } schlaf = g; let still = wach.is_some_and(|w| w.elapsed() < Duration::from_secs(10));
            if still { std::thread::sleep(Duration::from_millis(30)); if dazu { if let Some(g) = ansehen_im_kern(&ort) { m.da.insert(ort, g); } } else { /* Den Namen behalten: Meist ist es gleich wieder da */ } continue }
            m.merken(dazu, ort, Instant::now()); if ev.send(Ereignis::Geraet(dazu)).is_err() { return }
        }
        if m.faellig(Instant::now()) { for x in m.leeren(&ansehen_im_kern) { if ev.send(Ereignis::Gemeldet(x)).is_err() { return } } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn m(vid: u16, h: &str, p: &str, k: &[(u8, u8, u8)]) -> Merkmale { Merkmale { vid, hersteller: h.into(), produkt: p.into(), klassen: k.to_vec(), ..Default::default() } }
    #[test] fn nur_ganze_geraete() {
        let m = |a: &str, p: &str, s: &str, d: &str| [format!("{a}@{p}"), format!("ACTION={a}"), format!("DEVPATH={p}"), format!("SUBSYSTEM={s}"), format!("DEVTYPE={d}")].join("\0").into_bytes(); let stick = "/devices/pci0000:00/0000:00:02.1/usb9/9-4";
        assert_eq!(lesen(&m("add", stick, "usb", "usb_device")), Some((true, stick.into()))); assert_eq!(lesen(&m("remove", stick, "usb", "usb_device")), Some((false, stick.into()))); assert_eq!(lesen(&m("bind", stick, "usb", "usb_device")), None);
        assert_eq!(lesen(&m("add", &format!("{stick}/9-4:1.0"), "usb", "usb_interface")), None); assert_eq!(lesen(&m("add", "/devices/pci0000:00/usb9", "usb", "usb_device")), None); assert_eq!(lesen(&m("add", "/devices/x/block/sda", "block", "disk")), None); assert_eq!(lesen(b"kaputt"), None); assert_eq!(lesen(&m("add", "/devices/../../etc", "usb", "usb_device")), None);
    }
    #[test] fn arten() {
        let e = |mut x: Merkmale, ein: &[&str]| { x.eingabe = ein.iter().map(|s| s.to_string()).collect(); erkennen(&x) };
        // Diese Angaben stammen von echten Geräten
        for (x, ein, soll, name) in [
            (m(0x1050, "Yubico", "YubiKey OTP+FIDO+CCID", &[(3, 0, 0), (0x0b, 0, 0)]), &[][..], Art::Schluessel, "YubiKey"), (m(0x1050, "Yubico", "YubiKey OTP+FIDO+CCID", &[(3, 1, 1), (3, 0, 0), (0x0b, 0, 0)]), &["KEYBOARD", "KEY"], Art::Schluessel, "YubiKey"), (Merkmale { fido: true, ..m(0x18d1, "Google", "Titan Security Key", &[(3, 0, 0)]) }, &[], Art::Schluessel, "Google Titan Security Key"),
            (m(0x046d, "Logitech", "G305", &[(3, 1, 2), (3, 0, 0)]), &["MOUSE", "KEYBOARD", "KEY"], Art::Maus, "Logitech G305"), (m(0x046d, "Logitech", "USB Receiver", &[(3, 1, 1), (3, 1, 2), (3, 0, 0)]), &["MOUSE", "KEYBOARD"], Art::Empfaenger, "Logitech USB Receiver"), (m(0x3434, "Keychron", "Keychron K8 Pro", &[(3, 1, 1), (3, 0, 0)]), &["KEYBOARD", "MOUSE"], Art::Tastatur, "Keychron K8 Pro"),
            (m(0x045e, "Microsoft", "Microsoft® LifeCam Cinema(TM)", &[(0x0e, 1, 0), (0x0e, 2, 0), (1, 1, 0), (3, 0, 0)]), &["KEY"], Art::Webcam, "Microsoft LifeCam Cinema"), (m(0x0b05, "Generic", "USB Audio", &[(1, 1, 0x20), (1, 2, 0x20), (3, 0, 0)]), &[], Art::Ton, "USB Audio"), (m(0x2541, "Chipsailing", "CS9711Fingprint", &[(0xff, 0x11, 0x22)]), &[], Art::Finger, "Chipsailing CS9711Fingprint"),
            (m(0x8087, "", "", &[(0xe0, 1, 1)]), &[], Art::Bluetooth, "Bluetooth-Adapter"), (m(0x045e, "Microsoft", "Controller", &[(0xff, 0x47, 0xd0)]), &["JOYSTICK"], Art::Spiel, "Microsoft Controller"), (m(0x054c, "Sony Interactive Entertainment", "DualSense Wireless Controller", &[(1, 1, 0), (1, 2, 0), (3, 0, 0)]), &["JOYSTICK", "TOUCHPAD"], Art::Spiel, "Sony Interactive Entertainment DualSense Wireless Controller"),
            (m(0x04f9, "Brother", "MFC-L2960DW series", &[(7, 1, 2), (0xff, 0xff, 0xff), (8, 6, 0x50)]), &[], Art::Drucker, "Brother MFC-L2960DW series"), (Merkmale { mtp: true, ..m(0x18d1, "Google", "Pixel 9", &[(6, 1, 1)]) }, &[], Art::Handy, "Google Pixel 9"), (m(0x04a9, "Canon Inc.", "Canon EOS R6", &[(6, 1, 1)]), &[], Art::Kamera, "Canon EOS R6"),
            (Merkmale { netz: true, ..m(0x0bda, "Realtek", "USB 10/100/1000 LAN", &[(0xff, 0xff, 0)]) }, &[], Art::Netz, "Realtek USB 10/100/1000 LAN"), (Merkmale { netz: true, wlan: true, ..m(0x0e8d, "MediaTek Inc.", "Wireless_Device", &[(0xff, 0xff, 0xff)]) }, &[], Art::Wlan, "MediaTek Wireless_Device"), (Merkmale { seriell: true, ..m(0x1a86, "", "USB Serial", &[(0xff, 1, 2)]) }, &[], Art::Seriell, "USB Serial"),
            (Merkmale { platten: vec![("sda".into(), true)], ..m(0x04e8, "Samsung", "PSSD T5 EVO", &[(8, 6, 0x50), (8, 6, 0x62)]) }, &[], Art::Laufwerk, "Samsung PSSD T5 EVO"), (Merkmale { platten: vec![("sdb".into(), false), ("sdc".into(), false)], ..m(0x058f, "Generic", "Mass Storage Device", &[(8, 6, 0x50)]) }, &[], Art::Kartenleser, "Mass Storage Device"), (Merkmale { platten: vec![("sr0".into(), false)], ..m(0x13fd, "LITE-ON", "eBAU108", &[(8, 2, 0x50)]) }, &[], Art::Scheiben, "LITE-ON eBAU108"),
            (m(0x174c, "ASUS TEK.", "ASM107x", &[(9, 0, 0)]), &[], Art::Hub, "ASUS TEK. ASM107x"), (m(0x1234, "", "", &[(0xff, 0, 0)]), &[], Art::Unbekannt, "USB-Gerät"), (m(0x056a, "Wacom Co.,Ltd.", "Intuos S", &[(3, 0, 0)]), &["TABLET"], Art::Stift, "Wacom Intuos S") ] { let art = e(x.clone(), ein); assert_eq!(art, soll, "{}", x.produkt); assert_eq!(benannt(&x, art), name); assert!(!art.bild().is_empty() && !art.wort().is_empty()) }
        assert!(benannt(&m(1, "", &"x".repeat(200), &[]), Art::Unbekannt).chars().count() <= 60); assert_eq!(benannt(&m(1, "", "a\u{7}\nb", &[]), Art::Unbekannt), "ab");
    }
    fn g(n: &str, art: Art) -> Geraet { Geraet { name: n.into(), art, vid: 1, mtp: false } }
    #[test] fn in_worten() {
        let v = meldungen(&[g("YubiKey", Art::Schluessel)], true); assert_eq!((v[0].titel.as_str(), v[0].text.as_str(), v[0].symbol.as_str(), v[0].aktionen[1].0.as_str()), ("YubiKey", "Sicherheitsschlüssel angeschlossen", ":usb-schluessel", "seite:sicherheit"));
        let v = meldungen(&[g("YubiKey", Art::Schluessel)], false); assert_eq!(v[0].text, "Sicherheitsschlüssel entfernt"); assert!(v[0].aktionen.is_empty()); assert!(meldungen(&[g("T5", Art::Laufwerk)], true).is_empty());
        // Hub allein, Hub mit Geräten, Dockingstation, Hub mit Laufwerk
        assert_eq!(meldungen(&[g("A", Art::Hub), g("B", Art::Hub)], true).len(), 1); assert_eq!(meldungen(&[g("A", Art::Hub), g("M", Art::Maus)], true)[0].titel, "M"); let v = meldungen(&[g("H", Art::Hub), g("M", Art::Maus), g("T", Art::Tastatur), g("L", Art::Netz)], true); assert_eq!((v.len(), v[0].titel.as_str(), v[0].text.as_str()), (1, "3 USB-Geräte angeschlossen", "M, T, L")); assert!(meldungen(&[g("H", Art::Hub), g("T5", Art::Laufwerk)], true).is_empty());
    }
    #[test] fn sammeln() {
        let t0 = Instant::now(); let mut s = Sammler::default(); let nach = |o: &str| Some(if o == "/a" { g("YubiKey", Art::Schluessel) } else { g("Handy", Art::Handy) });
        s.merken(true, "/a".into(), t0); assert!(!s.faellig(t0 + Duration::from_millis(500)) && s.faellig(t0 + Duration::from_millis(950))); assert_eq!(s.leeren(&nach).len(), 1); assert!(!s.faellig(t0 + Duration::from_secs(9)));
        s.merken(false, "/a".into(), t0); assert_eq!(s.leeren(&nach)[0].text, "Sicherheitsschlüssel entfernt"); s.merken(false, "/fremd".into(), t0); assert!(s.leeren(&nach).is_empty());
        // Betriebsart gewechselt; Wackelkontakt, der schon wieder weg ist
        s.merken(true, "/b".into(), t0); s.leeren(&nach); s.merken(false, "/b".into(), t0); s.merken(true, "/b2".into(), t0); assert!(s.leeren(&nach).is_empty()); s.merken(true, "/c".into(), t0); s.merken(false, "/c".into(), t0); assert!(s.leeren(&nach).is_empty());
    }
}
