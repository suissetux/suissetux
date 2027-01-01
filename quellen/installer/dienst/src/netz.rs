// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Netzwerk über NetworkManager. WLAN-Passwörter stehen nie in Befehlszeilen.
use crate::lauf::{oder_leer, still};
use crate::{Erg, fehler};
use protokoll::*;
use std::fs::{read_dir, read_to_string};
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::fs::OpenOptionsExt;
use std::sync::mpsc::channel;
use std::time::Duration;

pub const WLAN_DATEI: &str = "/run/NetworkManager/system-connections/suissetux-wlan.nmconnection";
/// Einer davon muss antworten: der schnelle Spiegel in der Schweiz oder der Hauptserver von Debian
const PRUEFSERVER: [&str; 2] = ["mirror.init7.net", "deb.debian.org"];

/// Verbindung zum Paketserver mit Zeitgrenze, auch für die Namensauflösung
pub fn online() -> bool {
    let (s, r) = channel();
    for h in PRUEFSERVER { let s = s.clone(); std::thread::spawn(move || { let _ = s.send((h, 80).to_socket_addrs().is_ok_and(|mut a| a.any(|x| TcpStream::connect_timeout(&x, Duration::from_millis(2500)).is_ok()))); }); }
    let ende = std::time::Instant::now() + Duration::from_secs(4);
    PRUEFSERVER.iter().any(|_| r.recv_timeout(ende.saturating_duration_since(std::time::Instant::now())).unwrap_or(false))
}
fn geraete() -> (bool, bool) {
    let (mut kabel, mut wlan) = (false, false);
    for e in read_dir("/sys/class/net").into_iter().flatten().flatten() {
        let p = e.path(); if !p.join("device").exists() { continue }
        if p.join("wireless").exists() { wlan = true } else if read_to_string(p.join("carrier")).is_ok_and(|c| c.trim() == "1") { kabel = true }
    }
    (kabel, wlan)
}
pub fn stand() -> NetzStand {
    let (kabel, wlan_geraet) = geraete();
    let wlans = if wlan_geraet { liste(&oder_leer(&["nmcli", "-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list"])) } else { vec![] };
    let verbindung = wlans.iter().find(|w| w.verbunden).map(|w| w.ssid.clone()).unwrap_or_default();
    NetzStand { online: online(), kabel, verbindung, wlan_geraet, wlans }
}
/// `nmcli -t` trennt mit Doppelpunkt und schützt Doppelpunkte im Text mit einem umgekehrten Schrägstrich
fn felder(z: &str) -> Vec<String> {
    let mut f = vec![String::new()]; let mut c = z.chars();
    while let Some(x) = c.next() { match x { '\\' => if let (Some(n), Some(l)) = (c.next(), f.last_mut()) { l.push(n) }, ':' => f.push(String::new()), _ => if let Some(l) = f.last_mut() { l.push(x) } } }
    f
}
fn liste(roh: &str) -> Vec<Wlan> {
    let mut v: Vec<Wlan> = vec![];
    for z in roh.lines() {
        let f = felder(z); let [da, st, si, ssid] = &f[..] else { continue };
        if ssid.is_empty() { continue }
        let w = Wlan { ssid: ssid.clone(), staerke: st.parse().unwrap_or(0), gesichert: !si.is_empty() && si != "--", verbunden: da == "*", firma: si.contains("802.1X") };
        match v.iter_mut().find(|x| x.ssid == w.ssid) { Some(x) => { x.staerke = x.staerke.max(w.staerke); x.verbunden |= w.verbunden; x.firma &= w.firma } None => v.push(w) }
    }
    v.sort_by_key(|w| (w.firma, !w.verbunden, std::cmp::Reverse(w.staerke))); v.truncate(30); v
}
/// Netzname als Name der Verbindung, im Format der Datei geschützt. NetworkManager darf sie nicht selbst umbenennen, sonst verschiebt er die Datei.
fn kennung(ssid: &str) -> String { if ssid.chars().any(char::is_control) || ssid.trim().is_empty() { "WLAN".into() } else { ssid.replace('\\', "\\\\").replace(' ', "\\s") } }
fn keyfile(uuid: &str, ssid: &str, passwort: &Geheim, sae: bool) -> zeroize::Zeroizing<String> {
    let bytes: String = ssid.bytes().map(|b| format!("{b};")).collect();
    let mut t = zeroize::Zeroizing::new(format!("[connection]\nid={}\nuuid={uuid}\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={bytes}\n\n", kennung(ssid)));
    if !passwort.leer() { t.push_str(if sae { "[wifi-security]\nkey-mgmt=sae\npsk=" } else { "[wifi-security]\nkey-mgmt=wpa-psk\npsk=" }); for c in passwort.lesen().chars() { match c { '\\' => t.push_str("\\\\"), ' ' => t.push_str("\\s"), c => t.push(c) } } t.push('\n'); }
    t.push_str("\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n"); t
}
pub fn verbinden(ssid: &str, passwort: &Geheim) -> Erg<()> {
    let n = passwort.lesen().len();
    if ssid.is_empty() || ssid.len() > 32 { return fehler(Kennung::Eingabe, "Netzname ungültig") }
    if !passwort.leer() && (!(8..=63).contains(&n) || !passwort.lesen().bytes().all(|b| b.is_ascii_graphic() || b == b' ')) { return fehler(Kennung::WlanPasswort, "WLAN-Passwörter haben 8 bis 63 einfache Zeichen") }
    let sicher = oder_leer(&["nmcli", "-t", "-f", "SSID,SECURITY", "device", "wifi", "list"]);
    let sae = sicher.lines().map(felder).any(|f| f.len() == 2 && f[0] == ssid && f[1].contains("WPA3") && !f[1].contains("WPA2"));
    let uuid = read_to_string("/proc/sys/kernel/random/uuid")?.trim().to_owned();
    // Früher gewähltes Netz vergessen: nur das letzte kommt ins neue System
    if let Some(alt) = read_to_string(WLAN_DATEI).ok().as_deref().and_then(|t| t.lines().find_map(|z| z.strip_prefix("uuid="))) { let _ = still(&["nmcli", "connection", "delete", "uuid", alt]); }
    let _ = std::fs::remove_file(WLAN_DATEI);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(WLAN_DATEI)?.write_all(keyfile(&uuid, ssid, passwort, sae).as_bytes())?;
    still(&["nmcli", "connection", "load", WLAN_DATEI])?;
    if let Err(e) = still(&["nmcli", "--wait", "35", "connection", "up", "uuid", &uuid]) {
        let _ = still(&["nmcli", "connection", "delete", "uuid", &uuid]);
        let falsch = ["ecrets were required", "802-11-wireless-security", "password"].iter().any(|t| e.text.contains(t));
        return fehler(if falsch { Kennung::WlanPasswort } else { Kennung::KeinNetz }, e.text)
    }
    for _ in 0..5 { if online() { return Ok(()) } std::thread::sleep(Duration::from_secs(1)); }
    fehler(Kennung::KeinNetz, "Verbunden, aber ohne Internet")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wlan_liste() {
        let l = liste(" :40:WPA2:Berg\\:Hütte\n*:70:WPA2 WPA3:Haus\n :90:WPA2:Berg\\:Hütte\n :50::Offen\n :60:WPA2 802.1X:Firma\n :10:WPA2:\n");
        assert_eq!(l.iter().map(|w| (w.ssid.as_str(), w.staerke, w.gesichert, w.verbunden)).collect::<Vec<_>>(), [("Haus", 70, true, true), ("Berg:Hütte", 90, true, false), ("Offen", 50, false, false), ("Firma", 60, true, false)]); assert_eq!(l.iter().map(|w| w.firma).collect::<Vec<_>>(), [false, false, false, true]);
    }
    #[test] fn datei_ohne_einschleusung() {
        let t = keyfile("u", "a\n[x]\ny=1", &Geheim::neu("ab\\cd ef;gh"), false);
        assert!(!t.contains("[x]") && t.contains("psk=ab\\\\cd\\sef;gh\n") && t.contains("ssid=97;10;91;"));
    }
}
