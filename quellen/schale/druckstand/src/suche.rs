// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Drucker finden, die noch nicht eingerichtet sind. Nur suchen; einrichten tun die Einstellungen.
use crate::{Fehler, erreichbar::{orte_von, schlicht}, ipp};
use std::{collections::HashSet, net::IpAddr, time::Duration};

/// Gefundener, noch nicht eingerichteter Drucker; `kennung` nennt das Gerät selbst (IEEE 1284)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Druckfund { pub name: String, pub modell: String, pub adresse: String, pub kennung: String, pub treiberlos: bool, pub usb: bool }
/// So heisst der Aufruf `suieinstellungen druckerneu:…`, mit dem ein Klick auf die Mitteilung den Drucker einrichtet
pub const AUFRUF: &str = "druckerneu:";
impl Druckfund {
    /// Der ganze Fund in einem Wort, damit die Einstellungen nicht nochmals suchen müssen
    pub fn aufruf(&self) -> String { let s = |t: &str| t.replace(|c: char| c.is_control(), " "); format!("{AUFRUF}{}\t{}\t{}\t{}", s(&self.adresse), s(&self.name), s(&self.modell), s(&self.kennung)) }
    /// Nur Adressen, unter denen wirklich ein Drucker stehen kann
    pub fn aus_aufruf(wort: &str) -> Option<Self> {
        let mut t = wort.strip_prefix(AUFRUF)?.split('\t').map(|t| t.trim().to_string()); let adresse = t.next()?; if adresse.len() > 1000 || !ARTEN.iter().any(|a| adresse.starts_with(a)) || adresse.chars().any(|c| c.is_whitespace() || c.is_control()) { return None }
        let mut f = Druckfund { name: t.next().unwrap_or_default(), modell: t.next().unwrap_or_default(), kennung: t.next().unwrap_or_default(), ..Default::default() }; if f.name.is_empty() { f.name = dienstname(&adresse)? }
        (f.treiberlos, f.usb) = (treiberlos(&adresse), am_kabel(&adresse, &f.name)); f.adresse = adresse; Some(f)
    }
    /// Woran man denselben Drucker wiedererkennt, auch wenn er sich auf einem anderen Weg meldet
    pub fn merkname(&self) -> String { klein(if self.name.is_empty() { &self.modell } else { &self.name }) }
}
const ARTEN: [&str; 7] = ["dnssd://", "ipps://", "ipp://", "usb://", "hp:/", "socket://", "lpd://"];
fn am_kabel(adresse: &str, name: &str) -> bool { adresse.starts_with("usb://") || adresse.starts_with("hp:/usb") || adresse.contains("%28USB%29") || name.ends_with("(USB)") }

/// Name eines Geräts aus seiner Adresse: `dnssd://HP%20Laser._ipp._tcp.local/…` → „HP Laser“
fn entziffern(s: &str) -> String { let b = s.as_bytes(); let mut v = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' && let Some(n) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into_owned() }
fn dienstname(uri: &str) -> Option<String> { let r = uri.split_once("://")?.1; let i = r.find("._")?; Some(entziffern(&r[..i])) }
/// Druckt ohne Treiber: Der Drucker sagt selbst, was er kann
pub fn treiberlos(uri: &str) -> bool { uri.starts_with("ipp://") || uri.starts_with("ipps://") || uri.starts_with("dnssd://") && (uri.contains("._ipp._") || uri.contains("._ipps._")) }
fn klein(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }
/// Ausgabe von `lpinfo -l -v`. Derselbe Drucker meldet sich oft mehrmals; der beste Weg bleibt.
pub fn funde_aus(t: &str, da: &[String]) -> Vec<Druckfund> {
    let mut v: Vec<Druckfund> = vec![]; let mut f = Druckfund::default(); let mut alle = vec![];
    for z in t.lines().chain(["Device: uri = "]) { let (k, w) = z.split_once(" = ").map_or((z.trim().trim_end_matches(" ="), ""), |(k, w)| (k.trim(), w.trim())); match k { "Device: uri" => { alle.push(std::mem::replace(&mut f, Druckfund { adresse: w.into(), ..Default::default() })) } "info" => f.name = w.into(), "make-and-model" => f.modell = if w == "Unknown" { String::new() } else { w.into() }, "device-id" => f.kennung = w.into(), _ => {} } }
    let rang = |u: &str| if u.starts_with("dnssd://") && treiberlos(u) { 0 } else if u.starts_with("ipps://") { 1 } else if u.starts_with("ipp://") { 2 } else if u.starts_with("usb://") { 3 } else if u.starts_with("hp:/") { 4 } else if u.starts_with("dnssd://") { 5 } else if u.starts_with("socket://") { 6 } else { 7 };
    // Nur echte Geräte: Blosse Arten von Anschlüssen haben keine Adresse, und Fax oder serielle Buchsen sind keine Drucker
    alle.retain(|f| ARTEN.iter().any(|a| f.adresse.starts_with(a)) && !f.adresse.contains("._fax-ipp") && !f.name.to_lowercase().contains("fax")); alle.sort_by_key(|f| rang(&f.adresse));
    for mut f in alle { let name = dienstname(&f.adresse).or_else(|| Some(f.modell.clone()).filter(|m| !m.is_empty())).unwrap_or_else(|| f.name.clone()); f.name = name.trim().into(); f.treiberlos = treiberlos(&f.adresse); f.usb = am_kabel(&f.adresse, &f.name); if f.name.is_empty() { continue }
        let gleich = |a: &str, b: &str| { let (a, b) = (klein(a), klein(b)); !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a)) };
        if da.iter().any(|u| *u == f.adresse || dienstname(u).is_some_and(|n| Some(n) == dienstname(&f.adresse))) { continue }
        if v.iter().any(|g| gleich(&g.name, &f.name) || !f.modell.is_empty() && gleich(&g.modell, &f.modell) && !(g.treiberlos && f.treiberlos)) { continue } v.push(f) }
    v
}
/// Ist dieses Modell schon eingerichtet? „Brother MFC-L2960DW series, driverless“ und „Brother MFC-L2960DW“ sind dasselbe
fn bekanntes_modell(f: &Druckfund, da: &[String]) -> bool { let m = [&f.modell, &f.name].map(|m| schlicht(m)); da.iter().map(|d| schlicht(d)).any(|d| d.len() > 4 && m.iter().any(|m| m.len() > 4 && (d.contains(m.as_str()) || m.contains(&d)))) }
/// Drucker, die man anbieten darf. Strenger als die Liste in den Einstellungen: Auch wer über eine andere Adresse, am Kabel oder unter anderem Namen schon eingerichtet ist, wird nicht nochmals angeboten.
/// Wer keine Drucker einrichten darf, bekommt einen Fehler und damit kein Angebot.
pub async fn neue() -> Result<Vec<Druckfund>, Fehler> {
    let a = tokio::time::timeout(Duration::from_secs(25), tokio::process::Command::new("lpinfo").args(["--timeout", "8", "-l", "-v"]).env("LC_ALL", "C.UTF-8").env_remove("LANGUAGE").env_remove("CUPS_SERVER").stdin(std::process::Stdio::null()).kill_on_drop(true).output()).await??;
    if !a.status.success() { return Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
    let da = ipp::fragen(ipp::DRUCKER, &[], &["device-uri", "printer-make-and-model", "printer-info"], 4).await?; let wege: Vec<String> = da.iter().map(|g| g.text("device-uri")).collect();
    let mut v = funde_aus(&String::from_utf8_lossy(&a.stdout), &wege); let namen: Vec<String> = da.iter().flat_map(|g| [g.text("printer-make-and-model"), g.text("printer-info")]).collect(); v.retain(|f| !bekanntes_modell(f, &namen));
    if v.is_empty() || wege.is_empty() { return Ok(v) }
    let mut belegt: HashSet<IpAddr> = HashSet::new(); for w in &wege { belegt.extend(orte_von(w).await) } let mut r = vec![]; for f in v { if !orte_von(&f.adresse).await.iter().any(|a| !a.is_loopback() && belegt.contains(a)) { r.push(f) } } Ok(r)
}
/// Meldet sich bei jedem Drucker, der sich im Netz neu ankündigt: eingeschaltet, angeschlossen oder in ein anderes Netz gekommen
pub async fn ankuendigungen(melden: tokio::sync::mpsc::Sender<()>) -> Result<(), Fehler> {
    use futures_lite::StreamExt; const AVAHI: &str = "org.freedesktop.Avahi";
    let c = zbus::Connection::system().await?; let mut s = zbus::MessageStream::for_match_rule("type='signal',sender='org.freedesktop.Avahi',interface='org.freedesktop.Avahi.ServiceBrowser',member='ItemNew'", &c, Some(256)).await?;
    for art in ["_ipp._tcp", "_ipps._tcp", "_pdl-datastream._tcp", "_printer._tcp"] { c.call_method(Some(AVAHI), "/", Some("org.freedesktop.Avahi.Server"), "ServiceBrowserNew", &(-1i32, -1i32, art, "", 0u32)).await?; }
    // Ist schon eine gemeldet, genügt das
    while s.next().await.is_some() { if let Err(tokio::sync::mpsc::error::TrySendError::Closed(())) = melden.try_send(()) { return Ok(()) } } Err("Avahi".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn g(u: &str, i: &str, m: &str) -> String { format!("Device: uri = {u}\n        class = network\n        info = {i}\n        make-and-model = {m}\n        device-id = \n        location = \n") }
    #[test] fn gefundene_drucker() {
        let t = [g("socket", "AppSocket/HP JetDirect", "Unknown"), g("socket://192.168.1.9", "HP LaserJet M404", "HP LaserJet M404"), g("dnssd://HP%20LaserJet%20M404%20%5B1A%5D._pdl-datastream._tcp.local/", "HP LaserJet M404 [1A]", "HP LaserJet M404"), g("dnssd://HP%20LaserJet%20M404%20%5B1A%5D._ipps._tcp.local/?uuid=1", "HP LaserJet M404 [1A]", "HP LaserJet M404"), g("usb://Brother/HL-L2350DW?serial=E7", "Brother HL-L2350DW", "Brother HL-L2350DW"), g("serial:/dev/ttyS0?baud=1", "Serial Port #1", "Unknown"), g("hp:/net/HP_Fax?ip=1", "HP Fax", "HP Fax")].concat();
        let v = funde_aus(&t, &[]); assert_eq!(v.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["HP LaserJet M404 [1A]", "Brother HL-L2350DW"]); assert!(v[0].treiberlos && !v[0].usb && v[1].usb && !v[1].treiberlos); assert!(v[0].adresse.contains("_ipps"));
        // Schon eingerichtet, auch wenn der Weg ein anderer ist
        assert_eq!(funde_aus(&t, &["ipps://HP%20LaserJet%20M404%20%5B1A%5D._ipps._tcp.local/".into()]).iter().filter(|f| f.name.contains("[1A]")).count(), 0);
        // Mit Adresse oder am Kabel eingerichtet: nicht nochmals anbieten
        let da = |s: &str| bekanntes_modell(&v[0], &[s.into()]); assert!(da("HP LaserJet M404 series, driverless, 2.1") && da("HP LaserJet M404") && !da("HP") && !da("") && !da("HP LaserJet M507") && !da("Canon TS5300 series"));
    }
    #[test] fn ein_klick_nimmt_alles_mit() {
        let f = funde_aus(&g("dnssd://Canon%20TS5350._ipp._tcp.local/?uuid=7", "Canon TS5350", "Canon TS5300 series"), &[]).remove(0); assert_eq!(Druckfund::aus_aufruf(&f.aufruf()), Some(f.clone())); assert_eq!(f.merkname(), "canonts5350");
        let u = Druckfund { name: "HL\nx".into(), adresse: "usb://Brother/HL?serial=1".into(), usb: true, ..Default::default() }; assert_eq!(Druckfund::aus_aufruf(&u.aufruf()).unwrap().name, "HL x");
        assert_eq!(Druckfund::aus_aufruf("druckerneu:dnssd://HP._ipp._tcp.local/").unwrap().name, "HP"); for a in ["druckerneu:", "druckerneu:file:///etc/passwd\tx", "druckerneu:-h\tx", "druckerneu:ipp://a b\tx", "druckerneu:socket://1.2.3.4", "drucker:x"] { assert_eq!(Druckfund::aus_aufruf(a), None, "{a}") }
    }
}
