// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! WireGuard-Datei (`wg-quick`) in eine Verbindung für NetworkManager übersetzen
use super::{Fehler, Value};
use std::collections::HashMap;
type Gruppe = HashMap<&'static str, Value<'static>>;
#[derive(Debug, Default, PartialEq)]
pub struct Gegenstelle { pub schluessel: String, pub geteilt: Option<String>, pub ziel: Option<String>, pub netze: Vec<String>, pub wach: Option<u32> }
#[derive(Debug, Default, PartialEq)]
pub struct Datei { pub privat: String, pub adressen: Vec<(String, u32)>, pub dns: Vec<String>, pub suche: Vec<String>, pub port: Option<u32>, pub mtu: Option<u32>, pub gegen: Vec<Gegenstelle> }

fn schluessel_gut(s: &str) -> bool { s.len() == 44 && s.ends_with('=') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)) }
fn netz(s: &str) -> Option<(String, u32)> {
    let (a, p) = s.split_once('/').map(|(a, p)| (a, p.parse::<u32>().ok())).unwrap_or((s, Some(if s.contains(':') { 128 } else { 32 }))); let ip: std::net::IpAddr = a.parse().ok()?; let p = p?; (p <= if ip.is_ipv6() { 128 } else { 32 }).then(|| (a.to_string(), p))
}
pub fn lesen(t: &str) -> Result<Datei, &'static str> {
    let mut d = Datei::default(); let mut in_gegen = None;
    for z in t.lines() {
        let z = z.split('#').next().unwrap_or("").trim(); if z.is_empty() { continue }
        if z.starts_with('[') { in_gegen = match z.to_ascii_lowercase().as_str() { "[interface]" => Some(false), "[peer]" => { d.gegen.push(Default::default()); Some(true) } _ => return Err("unbekannter Abschnitt") }; continue }
        let (k, w) = z.split_once('=').ok_or("Zeile ohne Wert")?; let (k, w) = (k.trim().to_ascii_lowercase(), w.trim().to_string()); let liste = || w.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
        match (in_gegen, k.as_str()) {
            (Some(false), "privatekey") => d.privat = w, (Some(false), "listenport") => d.port = w.parse().ok(), (Some(false), "mtu") => d.mtu = w.parse().ok(),
            (Some(false), "address") => for a in liste() { d.adressen.push(netz(&a).ok_or("ungültige Adresse")?) },
            (Some(false), "dns") => for a in liste() { if a.parse::<std::net::IpAddr>().is_ok() { d.dns.push(a) } else { d.suche.push(a) } },
            // Befehle aus fremden Dateien führen wir nie aus
            (Some(false), _) => {}
            (Some(true), k) => { let g = d.gegen.last_mut().ok_or("kein Abschnitt")?; match k { "publickey" => g.schluessel = w, "presharedkey" => g.geteilt = Some(w), "endpoint" => g.ziel = Some(w), "persistentkeepalive" => g.wach = w.parse().ok(), "allowedips" => for a in liste() { let (a, p) = netz(&a).ok_or("ungültiges Netz")?; g.netze.push(format!("{a}/{p}")) }, _ => {} } }
            (None, _) => return Err("kein Abschnitt"),
        }
    }
    if !schluessel_gut(&d.privat) || d.gegen.is_empty() || d.gegen.iter().any(|g| !schluessel_gut(&g.schluessel)) { return Err("Schlüssel fehlt") } if d.adressen.is_empty() { return Err("Adresse fehlt") } Ok(d)
}
/// Gerätename: höchstens 15 Zeichen, nur Buchstaben, Ziffern, `-` und `_`
pub fn geraet(name: &str) -> String { let n: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).take(15).collect(); if n.is_empty() || n.starts_with('-') { "vpn0".into() } else { n } }
pub fn verbindung(d: &Datei, name: &str, benutzer: &str) -> Result<HashMap<&'static str, Gruppe>, Fehler> {
    let mut s: HashMap<&'static str, Gruppe> = HashMap::new();
    s.insert("connection", HashMap::from([("id", Value::from(name.to_string())), ("type", "wireguard".into()), ("interface-name", geraet(name).into()), ("autoconnect", false.into()), ("permissions", vec![format!("user:{benutzer}:")].into())]));
    let gegen: Vec<HashMap<&'static str, Value>> = d.gegen.iter().map(|g| { let mut m: HashMap<&'static str, Value> = HashMap::from([("public-key", g.schluessel.clone().into()), ("allowed-ips", g.netze.clone().into())]);
        if let Some(x) = &g.geteilt { m.insert("preshared-key", x.clone().into()); m.insert("preshared-key-flags", 0u32.into()); } if let Some(x) = &g.ziel { m.insert("endpoint", x.clone().into()); } if let Some(x) = g.wach { m.insert("persistent-keepalive", x.into()); } m }).collect();
    let mut w: Gruppe = HashMap::from([("private-key", d.privat.clone().into()), ("private-key-flags", 0u32.into()), ("peers", gegen.into())]); if let Some(p) = d.port { w.insert("listen-port", p.into()); } if let Some(m) = d.mtu { w.insert("mtu", m.into()); } s.insert("wireguard", w);
    let ganz = |v6: bool| d.gegen.iter().any(|g| g.netze.iter().any(|n| n == if v6 { "::/0" } else { "0.0.0.0/0" }));
    for (g, v6) in [("ipv4", false), ("ipv6", true)] {
        let a: Vec<HashMap<&'static str, Value>> = d.adressen.iter().filter(|a| a.0.contains(':') == v6).map(|(a, p)| HashMap::from([("address", Value::from(a.clone())), ("prefix", (*p).into())])).collect(); let dns: Vec<String> = d.dns.iter().filter(|a| a.contains(':') == v6).cloned().collect();
        let mut m: Gruppe = HashMap::from([("method", Value::from(if a.is_empty() { "disabled" } else { "manual" }))]); if !a.is_empty() { m.insert("address-data", a.into()); }
        // Geht aller Verkehr durchs VPN, dann auch die Namensauflösung
        if !dns.is_empty() { m.insert("dns-data", dns.into()); let mut such = d.suche.clone(); if ganz(v6) { such.insert(0, "~".into()); m.insert("dns-priority", (-50i32).into()); } if !such.is_empty() { m.insert("dns-search", such.into()); } }
        s.insert(g, m);
    }
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    const K: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    #[test] fn datei() {
        let t = format!("[Interface]\nPrivateKey = {K}\nAddress = 10.8.0.2/24, fd00::2\nDNS = 10.8.0.1, firma.test\nPostUp = rm -rf /\n\n[Peer] # Büro\nPublicKey={K}\nEndpoint = vpn.test:51820\nAllowedIPs = 0.0.0.0/0, ::/0\nPersistentKeepalive = 25\n");
        let d = lesen(&t).unwrap(); assert_eq!(d.adressen, [("10.8.0.2".into(), 24), ("fd00::2".into(), 128)]); assert_eq!((d.dns.len(), d.suche.len(), d.gegen[0].wach), (1, 1, Some(25)));
        let v = verbindung(&d, "Büro VPN", "a").unwrap(); assert_eq!(v["connection"]["interface-name"], Value::from("BroVPN")); assert_eq!(v["ipv4"]["dns-priority"], Value::from(-50i32)); assert!(!format!("{v:?}").contains("rm -rf"));
    }
    #[test] fn unsinn_wird_abgelehnt() { for t in ["", "hallo", "[Interface]\nPrivateKey=x\n", "[Quatsch]\n", &format!("[Interface]\nPrivateKey={K}\nAddress=300.1.1.1\n[Peer]\nPublicKey={K}")] { assert!(lesen(t).is_err(), "{t}") } }
    #[test] fn geraetename() { assert_eq!(geraet("Ein sehr langer Name für VPN"), "EinsehrlangerNa"); assert_eq!(geraet("äöü"), "vpn0"); }
}
