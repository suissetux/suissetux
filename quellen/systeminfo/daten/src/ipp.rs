// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Drucker über den örtlichen Anschluss von CUPS (IPP, RFC 8010). Es wird nur gelesen und nie eine Netzadresse gezeigt.
use std::{io::{Read, Write}, os::unix::net::UnixStream, path::Path, time::Duration};
const ANSCHLUSS: &str = "/run/cups/cups.sock";
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drucker { pub name: String, /// 3 bereit, 4 druckt, 5 angehalten
    pub stand: i32, pub usb: bool }
fn angabe(aus: &mut Vec<u8>, art: u8, name: &str, wert: &[u8]) { aus.push(art); aus.extend((name.len() as u16).to_be_bytes()); aus.extend(name.as_bytes()); aus.extend((wert.len() as u16).to_be_bytes()); aus.extend(wert) }
fn anfrage() -> Vec<u8> {
    let mut a = vec![2, 0, 0x40, 0x02, 0, 0, 0, 1, 1]; angabe(&mut a, 0x47, "attributes-charset", b"utf-8"); angabe(&mut a, 0x48, "attributes-natural-language", b"en");
    for (i, f) in ["printer-name", "printer-info", "printer-state", "device-uri"].iter().enumerate() { angabe(&mut a, 0x44, if i == 0 { "requested-attributes" } else { "" }, f.as_bytes()) } a.push(3); a
}
fn antwort(b: &[u8]) -> Option<Vec<Drucker>> {
    if u16::from_be_bytes([*b.get(2)?, *b.get(3)?]) >= 0x0100 { return Some(vec![]) } let mut i = 8; let mut v: Vec<Drucker> = vec![]; let mut hier = false; let mut tief = 0u32;
    while let Some(&m) = b.get(i) {
        i += 1; if m == 3 { v.retain(|d| !d.name.is_empty()); return Some(v) }
        if m < 0x10 { hier = m == 4; tief = 0; if hier { v.push(Drucker::default()) } continue }
        let mut stueck = || -> Option<&[u8]> { let n = u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize; let s = b.get(i + 2..i + 2 + n)?; i += 2 + n; Some(s) }; let (n, w) = (stueck()?, stueck()?);
        match m { 0x34 => { tief += 1; continue } 0x37 => { tief = tief.saturating_sub(1); continue } _ if tief > 0 || !hier => continue, _ => {} }
        let Some(d) = v.last_mut() else { continue }; let text = || crate::text::sauber(&String::from_utf8_lossy(w), 60);
        match n { b"printer-info" => { let t = text(); if !t.is_empty() { d.name = t } } b"printer-name" if d.name.is_empty() => d.name = text().replace('_', " "), b"printer-state" => d.stand = <[u8; 4]>::try_from(w).map_or(0, i32::from_be_bytes), b"device-uri" => d.usb = w.starts_with(b"usb:") || w.starts_with(b"ippusb:") || w.starts_with(b"hp:/usb") || w.windows(9).any(|w| w == b"localhost"), _ => {} }
    } None
}
fn inhalt(b: &[u8]) -> Option<Vec<u8>> {
    let e = b.windows(4).position(|w| w == b"\r\n\r\n")?; let kopf = String::from_utf8_lossy(&b[..e]).to_ascii_lowercase(); let rest = &b[e + 4..]; if kopf.split_whitespace().nth(1)? != "200" { return None }
    if !kopf.lines().any(|z| z.starts_with("transfer-encoding:") && z.contains("chunked")) { return Some(rest.to_vec()) }
    let (mut r, mut aus) = (rest, vec![]); loop { let z = r.windows(2).position(|w| w == b"\r\n")?; let n = usize::from_str_radix(std::str::from_utf8(&r[..z]).ok()?.split(';').next()?.trim(), 16).ok()?; if n == 0 { return Some(aus) } let von = z + 2; let bis = von.checked_add(n)?; aus.extend(r.get(von..bis)?); r = r.get(bis + 2..)? }
}
/// Ohne CUPS oder ohne Drucker leer
pub fn drucker() -> Vec<Drucker> {
    if !Path::new(ANSCHLUSS).exists() { return vec![] }
    (|| { let mut s = UnixStream::connect(ANSCHLUSS).ok()?; s.set_read_timeout(Some(Duration::from_secs(4))).ok()?; s.set_write_timeout(Some(Duration::from_secs(4))).ok()?; let a = anfrage(); write!(s, "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", a.len()).ok()?; s.write_all(&a).ok()?; let mut b = vec![]; s.take(4 << 20).read_to_end(&mut b).ok()?; antwort(&inhalt(&b)?) })().unwrap_or_default()
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn antworten() {
        let mut b = vec![2, 0, 0, 0, 0, 0, 0, 1, 1]; angabe(&mut b, 0x47, "attributes-charset", b"utf-8"); b.push(4); angabe(&mut b, 0x42, "printer-name", b"Buero_1"); angabe(&mut b, 0x23, "printer-state", &3i32.to_be_bytes()); angabe(&mut b, 0x45, "device-uri", b"usb://Muster/Drucker"); angabe(&mut b, 0x34, "media-col-default", b""); angabe(&mut b, 0x41, "printer-info", b"falsch"); angabe(&mut b, 0x37, "", b""); b.push(4); angabe(&mut b, 0x41, "printer-info", b"Zweiter"); angabe(&mut b, 0x23, "printer-state", &5i32.to_be_bytes()); b.push(3);
        assert_eq!(antwort(&b).unwrap(), [Drucker { name: "Buero 1".into(), stand: 3, usb: true }, Drucker { name: "Zweiter".into(), stand: 5, usb: false }]);
        for i in 0..b.len() { antwort(&b[..i]); let mut k = b.clone(); k[i] = 0xff; antwort(&k); } assert_eq!(inhalt(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n").unwrap(), b"abc"); assert!(inhalt(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nabc").is_none()); assert!(inhalt(b"HTTP/1.1 401 x\r\n\r\n").is_none());
    }
}
