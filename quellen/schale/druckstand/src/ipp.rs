// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Das Nötigste von IPP (RFC 8010) über den örtlichen Anschluss von CUPS. Nur lesen: Ändern überlassen wir den Programmen von CUPS.
use crate::Fehler;
use std::{collections::HashMap, net::SocketAddr, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpStream, UnixStream}};
const ANSCHLUSS: &str = "/run/cups/cups.sock";
/// Mehr nimmt niemand entgegen; die grössten PPD haben wenige Megabyte
const GRENZE: u64 = 32 << 20;
pub const DRUCKER: u16 = 0x4002; pub const VORGABE: u16 = 0x4001; pub const AUFTRAEGE: u16 = 0x000a;

#[derive(Clone, Debug, PartialEq)]
pub enum Wert { Zahl(i32), Ja(bool), Text(String), Anderes }
/// Ein Drucker oder ein Auftrag: Name der Angabe und ihre Werte
#[derive(Clone, Debug, Default)]
pub struct Gruppe(pub HashMap<String, Vec<Wert>>);
impl Gruppe {
    pub fn text(&self, k: &str) -> String { self.texte(k).into_iter().next().unwrap_or_default() }
    pub fn texte(&self, k: &str) -> Vec<String> { self.0.get(k).into_iter().flatten().filter_map(|w| if let Wert::Text(t) = w { Some(t.trim().to_string()) } else { None }).collect() }
    pub fn zahlen(&self, k: &str) -> Vec<i32> { self.0.get(k).into_iter().flatten().filter_map(|w| if let Wert::Zahl(n) = w { Some(*n) } else { None }).collect() }
    pub fn zahl(&self, k: &str) -> Option<i32> { self.zahlen(k).first().copied() }
    pub fn ja(&self, k: &str) -> Option<bool> { match self.0.get(k)?.first()? { Wert::Ja(b) => Some(*b), _ => None } }
}

fn angabe(aus: &mut Vec<u8>, art: u8, name: &str, wert: &[u8]) { aus.push(art); aus.extend((name.len() as u16).to_be_bytes()); aus.extend(name.as_bytes()); aus.extend((wert.len() as u16).to_be_bytes()); aus.extend(wert) }
/// Anfrage mit den üblichen Angaben am Anfang; `mehr` sind (Art, Name, Wert), `felder` die gewünschten Angaben
pub fn anfrage(was: u16, mehr: &[(u8, &str, &str)], felder: &[&str]) -> Vec<u8> {
    let mut a = vec![2, 0]; a.extend(was.to_be_bytes()); a.extend(1u32.to_be_bytes()); a.push(1);
    angabe(&mut a, 0x47, "attributes-charset", b"utf-8"); angabe(&mut a, 0x48, "attributes-natural-language", b"en");
    for (art, n, w) in mehr { angabe(&mut a, *art, n, w.as_bytes()) }
    for (i, f) in felder.iter().enumerate() { angabe(&mut a, 0x44, if i == 0 { "requested-attributes" } else { "" }, f.as_bytes()) }
    a.push(3); a
}
/// Antwort in Gruppen der Art `art` (4 = Drucker, 2 = Aufträge). Verschachtelte Angaben überspringen wir.
pub fn antwort(b: &[u8], art: u8) -> Option<Vec<Gruppe>> {
    let status = u16::from_be_bytes([*b.get(2)?, *b.get(3)?]);
    // „Nicht gefunden“ heisst bei CUPS: Es gibt keine Drucker
    if status == 0x0406 { return Some(vec![]) } if status >= 0x0100 { return None }
    let mut i = 8; let mut v: Vec<Gruppe> = vec![]; let mut hier = false; let mut name = String::new(); let mut tief = 0u32;
    while let Some(&m) = b.get(i) {
        i += 1; if m == 3 { return Some(v) } if m < 0x10 { hier = m == art; if hier { v.push(Gruppe::default()) } name.clear(); tief = 0; continue }
        let mut stueck = || -> Option<&[u8]> { let n = u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize; let s = b.get(i + 2..i + 2 + n)?; i += 2 + n; Some(s) };
        let (n, w) = (stueck()?, stueck()?);
        match m { 0x34 => { if tief == 0 && !n.is_empty() { name = String::from_utf8_lossy(n).into() } tief += 1; continue } 0x37 => { tief = tief.saturating_sub(1); continue } _ if tief > 0 => continue, _ => {} }
        if !n.is_empty() { name = String::from_utf8_lossy(n).into() } if !hier { continue }
        let wert = match m {
            0x21 | 0x23 => <[u8; 4]>::try_from(w).map_or(Wert::Anderes, |b| Wert::Zahl(i32::from_be_bytes(b))), 0x22 => Wert::Ja(w.first() == Some(&1)),
            // Text mit Sprache: beide Teile haben ihre Länge davor
            0x35 | 0x36 => (|| { let l = u16::from_be_bytes([*w.first()?, *w.get(1)?]) as usize; Some(Wert::Text(String::from_utf8_lossy(w.get(4 + l..)?).into())) })().unwrap_or(Wert::Anderes),
            // 0x30: Bytes, bei Druckern immer lesbarer Text („printer-supply“)
            0x30 | 0x41 | 0x42 | 0x44..=0x49 => Wert::Text(String::from_utf8_lossy(w).into()), _ => Wert::Anderes };
        if let Some(g) = v.last_mut() { g.0.entry(name.clone()).or_default().push(wert) }
    }
    None
}

/// Inhalt einer HTTP-Antwort, auch in Stücken; nur bei Erfolg
fn inhalt(b: &[u8]) -> Option<Vec<u8>> {
    let mut b = b; for _ in 0..ZWISCHEN {
        let e = b.windows(4).position(|w| w == b"\r\n\r\n")?; let kopf = String::from_utf8_lossy(&b[..e]).to_ascii_lowercase(); let rest = &b[e + 4..]; let code: u16 = kopf.split_whitespace().nth(1)?.parse().ok()?;
        if code == 100 { b = rest; continue } if code != 200 { return None }
        if !kopf.lines().any(|z| z.starts_with("transfer-encoding:") && z.contains("chunked")) { return Some(rest.to_vec()) }
        let (mut r, mut aus) = (rest, vec![]);
        return loop { let z = r.windows(2).position(|w| w == b"\r\n")?; let n = usize::from_str_radix(std::str::from_utf8(&r[..z]).ok()?.split(';').next()?.trim(), 16).ok()?; if n == 0 { break Some(aus) } let von = z + 2; let bis = von.checked_add(n)?; aus.extend(r.get(von..bis)?); r = r.get(bis + 2..)? };
    } None
}
/// So viele Zwischenantworten („100 Continue“) werden übersprungen
const ZWISCHEN: usize = 5;
/// Ein Kopf ist nie grösser; ohne Ende hört das Warten auf
const KOPF: usize = 32 << 10;
/// Viele Drucker lassen die Verbindung trotz „close“ offen; darum zählt, ob alles da ist
fn vollstaendig(b: &[u8]) -> bool {
    let mut b = b; let mut n = 0; let (e, kopf) = loop {
        let Some(e) = b[..b.len().min(KOPF)].windows(4).position(|w| w == b"\r\n\r\n") else { return b.len() >= KOPF }; let kopf = String::from_utf8_lossy(&b[..e]).to_ascii_lowercase();
        if kopf.split_whitespace().nth(1) != Some("100") { break (e, kopf) } n += 1; if n >= ZWISCHEN { return true } b = &b[e + 4..];
    };
    match kopf.lines().find_map(|z| z.strip_prefix("content-length:")).and_then(|n| n.trim().parse::<usize>().ok()) { Some(n) => b.len() - e - 4 >= n, None => b.ends_with(b"\r\n0\r\n\r\n") }
}
async fn holen(kopf: String, rumpf: &[u8]) -> Result<Vec<u8>, Fehler> {
    let lauf = async { let mut s = UnixStream::connect(ANSCHLUSS).await?; s.write_all(kopf.as_bytes()).await?; s.write_all(rumpf).await?; let mut a = vec![]; s.take(GRENZE).read_to_end(&mut a).await?; Ok::<_, std::io::Error>(a) };
    inhalt(&tokio::time::timeout(Duration::from_secs(8), lauf).await??).ok_or_else(|| "CUPS: unerwartete Antwort".into())
}
pub async fn fragen(was: u16, mehr: &[(u8, &str, &str)], felder: &[&str], art: u8) -> Result<Vec<Gruppe>, Fehler> {
    let a = anfrage(was, mehr, felder);
    antwort(&holen(format!("POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", a.len()), &a).await?, art).ok_or_else(|| "CUPS: Anfrage abgelehnt".into())
}
/// Einen Drucker im Netz selbst fragen. Es geht nur die Frage hinaus, keine Angaben über diesen PC.
pub async fn direkt(ziel: SocketAddr, felder: &[&str]) -> Result<Vec<Gruppe>, Fehler> {
    let a = anfrage(0x000b, &[(0x45, "printer-uri", &format!("ipp://{ziel}/ipp/print"))], felder); let kopf = format!("POST /ipp/print HTTP/1.1\r\nHost: {ziel}\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", a.len());
    let lauf = async { let mut s = TcpStream::connect(ziel).await?; s.write_all(kopf.as_bytes()).await?; s.write_all(&a).await?; let mut b = vec![]; let mut s = s.take(1 << 20); while !vollstaendig(&b) && s.read_buf(&mut b).await? > 0 {} Ok::<_, std::io::Error>(b) };
    antwort(&inhalt(&tokio::time::timeout(Duration::from_secs(5), lauf).await??).ok_or("Drucker: unerwartete Antwort")?, 4).ok_or_else(|| "Drucker: Anfrage abgelehnt".into())
}
/// Beschreibung des Druckers mit allen Möglichkeiten
pub async fn ppd(kennung: &str) -> Result<String, Fehler> {
    let n: String = kennung.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Ok(String::from_utf8_lossy(&holen(format!("GET /printers/{n}.ppd HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"), &[]).await?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Ein böswilliges Gerät im Netz darf den Desktop weder abstürzen noch hängen lassen
    #[test] fn boese_antwort() {
        let viele = b"x 100\r\n\r\n".repeat(116_000); assert!(vollstaendig(&viele) && inhalt(&viele).is_none()); let ohne_ende = vec![b'a'; 1 << 20]; assert!(vollstaendig(&ohne_ende) && inhalt(&ohne_ende).is_none());
        let gut = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"; assert!(vollstaendig(gut) && !vollstaendig(&gut[..gut.len() - 1])); assert_eq!(inhalt(gut).unwrap(), b"ok"); assert!(!vollstaendig(b"HTTP/1.1 100 Continue\r\n\r\n") && !vollstaendig(b""));
    }
    #[test] fn anfrage_hat_die_richtige_form() { let a = anfrage(DRUCKER, &[], &["printer-name", "printer-info"]); assert_eq!(&a[..9], &[2, 0, 0x40, 2, 0, 0, 0, 1, 1]); assert_eq!(a.last(), Some(&3)); assert!(a.windows(20).any(|w| w == b"requested-attributes")) }
    #[test] fn antwort_lesen() {
        let mut b = vec![2, 0, 0, 0, 0, 0, 0, 1, 1]; angabe(&mut b, 0x47, "attributes-charset", b"utf-8"); b.push(4); angabe(&mut b, 0x42, "printer-name", b"Buero"); angabe(&mut b, 0x23, "printer-state", &3i32.to_be_bytes()); angabe(&mut b, 0x44, "printer-state-reasons", b"media-empty"); angabe(&mut b, 0x44, "", b"toner-low");
        // Verschachteltes dazwischen darf nichts verschieben
        angabe(&mut b, 0x34, "media-col-default", b""); angabe(&mut b, 0x4a, "", b"media-size"); angabe(&mut b, 0x21, "", &5i32.to_be_bytes()); angabe(&mut b, 0x37, "", b""); angabe(&mut b, 0x22, "printer-is-accepting-jobs", &[1]); b.push(4); angabe(&mut b, 0x42, "printer-name", b"Zwei"); b.push(3);
        let v = antwort(&b, 4).unwrap(); assert_eq!(v.len(), 2); assert_eq!(v[0].text("printer-name"), "Buero"); assert_eq!(v[0].zahl("printer-state"), Some(3)); assert_eq!(v[0].texte("printer-state-reasons"), ["media-empty", "toner-low"]); assert_eq!(v[0].ja("printer-is-accepting-jobs"), Some(true)); assert_eq!(v[1].text("printer-name"), "Zwei");
        assert!(antwort(&b[..b.len() - 4], 4).is_none()); assert!(antwort(&[], 4).is_none()); assert_eq!(antwort(&[2, 0, 4, 6, 0, 0, 0, 1, 3], 4).unwrap().len(), 0);
        for i in 0..b.len() { let _ = antwort(&b[..i], 4); let mut k = b.clone(); k[i] = 0xff; let _ = antwort(&k, 4); }
    }
    #[test] fn ende_erkennen() { for (b, da) in [(&b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"[..], true), (b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok", false), (b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n", true), (b"HTTP/1.1 100 Continue\r\n\r\n", false), (b"", false)] { assert_eq!(vollstaendig(b), da) } }
    #[test] fn http_in_stuecken() {
        assert_eq!(inhalt(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n").unwrap(), b"abcde"); assert_eq!(inhalt(b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").unwrap(), b"ok");
        assert!(inhalt(b"HTTP/1.1 401 Unauthorized\r\n\r\n").is_none()); assert!(inhalt(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nabc").is_none()); assert!(inhalt(b"quatsch").is_none());
    }
}
