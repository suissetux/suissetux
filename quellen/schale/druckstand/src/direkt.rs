// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand und Tonerstand vom Drucker selbst. CUPS kennt beides nur vom letzten Ausdruck; vorher steht dort gar nichts.
//! Gefragt wird selten, damit der Drucker schlafen kann: beim Auftauchen, nach jedem Ausdruck und sonst alle paar Stunden; öfter nur mit offener Karte, laufendem Auftrag oder bei einer Störung.
use crate::{Drucker, Stoff, Tinte, erreichbar::auskunft, grund, ipp::{self, Gruppe}, tinte};
use std::{collections::HashMap, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
#[derive(Clone, Default)]
struct Merk { tinte: Vec<Tinte>, grund: Option<&'static str>, da: bool, seit: Option<Instant>, laeuft: bool, arbeit: bool }
fn merk<R>(a: &str, f: impl FnOnce(&mut Merk) -> R) -> R { static M: OnceLock<Mutex<HashMap<String, Merk>>> = OnceLock::new(); f(M.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).entry(a.into()).or_default()) }
async fn fragen(adresse: &str) -> Option<(Vec<Tinte>, Option<&'static str>)> {
    let g = ipp::direkt(auskunft(adresse).await?, &["marker-names", "marker-colors", "marker-levels", "marker-types", "printer-supply", "printer-supply-description", "printer-state-reasons"]).await.ok()?.into_iter().next()?; let mut t = tinte(&g); if t.is_empty() { t = vorrat(&g) } Some((t, grund(&g.texte("printer-state-reasons"))))
}
/// Neuere Drucker nennen den Vorrat nur so: „type=toner;maxcapacity=100;level=60;class=supplyThatIsConsumed;colorantname=black;“
fn vorrat(g: &Gruppe) -> Vec<Tinte> {
    let (namen, vorrat) = (g.texte("printer-supply-description"), g.texte("printer-supply"));
    crate::begrenzt(vorrat.iter().enumerate().filter_map(|(i, s)| {
        let w = |k: &str| s.split(';').find_map(|t| t.trim().split_once('=').filter(|x| x.0.eq_ignore_ascii_case(k))).map(|x| x.1.trim()); let z = |k: &str| w(k).and_then(|x| x.parse::<i64>().ok()); let art = w("type")?.to_ascii_lowercase();
        if art.starts_with("waste") || w("class").is_some_and(|c| c.eq_ignore_ascii_case("receptacleThatIsFilled")) { return None } let (stand, voll) = (z("level").filter(|l| *l >= 0)?, z("maxcapacity").filter(|m| *m > 0).unwrap_or(100)); let farbe = w("colorantname").unwrap_or("").to_ascii_lowercase();
        let ton = match farbe.as_str() { "black" => Some([0, 0, 0]), "cyan" => Some([0, 174, 239]), "magenta" => Some([236, 0, 140]), "yellow" => Some([255, 221, 0]), _ => None };
        // Mancher Drucker nennt den Resttintenbehälter nur in den Namen. Dann passt die Reihenfolge nicht mehr, und es gilt die Nummer.
        let platz = if namen.len() == vorrat.len() { Some(i) } else { z("index").and_then(|n| usize::try_from(n - 1).ok()) };
        Some(Tinte { name: if ton.is_some() { farbe } else { platz.and_then(|i| namen.get(i)).filter(|n| !n.is_empty()).cloned().unwrap_or(farbe) }, farbe: ton, stand: (stand.saturating_mul(100) / voll).clamp(0, 100) as u8, stoff: if art.starts_with("toner") { Stoff::Toner } else if art.starts_with("ink") { Stoff::Tinte } else { Stoff::Anderes } })
    }))
}
/// Trägt ein, was der Drucker zuletzt selbst gesagt hat, und fragt im Hintergrund nach, wenn es älter als `alter` ist
pub fn ergaenzen(v: &mut [Drucker], alter: Duration) {
    for d in v.iter_mut() {
        // Wer weg war, wird beim Auftauchen neu gefragt
        if d.weg { merk(&d.adresse, |m| { m.seit = None; m.grund = None }); continue }
        let (m, neu) = merk(&d.adresse, |m| { let arbeit = !d.auftraege.is_empty(); if m.arbeit && !arbeit { /* Eben fertig gedruckt: jetzt stimmt der alte Stand nicht mehr */ m.seit = None } m.arbeit = arbeit; let alter = if m.grund.is_some() || arbeit { alter.min(Duration::from_secs(20)) } else { alter }; let neu = !m.laeuft && m.seit.is_none_or(|s| s.elapsed() >= alter); m.laeuft |= neu; (m.clone(), neu) });
        if neu { let a = d.adresse.clone(); tokio::spawn(async move { let e = fragen(&a).await; merk(&a, |m| { m.laeuft = false; m.seit = Some(Instant::now()); m.da = e.is_some(); if let Some((t, g)) = e { m.tinte = t; m.grund = g } else { m.grund = None } }) }); }
        if m.da { if !m.tinte.is_empty() { d.tinte = m.tinte } if d.grund.is_none() { d.grund = m.grund } }
    }
}
#[cfg(test)]
mod tests {
    use super::*; use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[test] fn vorrat_lesen() {
        let t = |s: &str| ipp::Wert::Text(s.into()); let g = Gruppe([("printer-supply".to_string(), vec![t("index=1;class=receptacleThatIsFilled;type=wasteToner;maxcapacity=100;level=25;"), t("index=2;class=supplyThatIsConsumed;type=toner;unit=percent;maxcapacity=200;level=36;colorantname=black;"), t("type=ink;level=-3;colorantname=cyan;"), t("quatsch")]), ("printer-supply-description".to_string(), vec![t("Rest"), t("Black Toner")])].into());
        assert_eq!(vorrat(&g), [Tinte { name: "black".into(), farbe: Some([0, 0, 0]), stand: 18, stoff: Stoff::Toner }]);
        // Der Behälter für Reste steht nur bei den Namen
        let g = Gruppe([("printer-supply".to_string(), vec![t("index=2;class=supplyThatIsConsumed;type=ink;level=9;colorantname=photoGray;"), t("index=3;class=supplyThatIsConsumed;type=ink;level=70;colorantname=cyan;")]), ("printer-supply-description".to_string(), vec![t("Ink Waste Tank"), t("Photo Gray Ink"), t("Cyan Ink")])].into());
        let v = vorrat(&g); assert_eq!(v.iter().map(|i| (i.name.as_str(), i.farbname(), i.stand)).collect::<Vec<_>>(), [("Photo Gray Ink", None, 9), ("cyan", Some("Cyan"), 70)]);
    }
    #[tokio::test] async fn fragt_den_drucker_selbst() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let a = format!("ipp://127.0.0.1:{}/ipp/print", l.local_addr().unwrap().port());
        tokio::spawn(async move { while let Ok((mut s, _)) = l.accept().await { let mut b = [0u8; 2048]; let n = s.read(&mut b).await.unwrap(); assert!(b[..n].starts_with(b"POST /ipp/print HTTP/1.1")); let mut r = vec![2, 0, 0, 0, 0, 0, 0, 1, 4]; let mut w = |art: u8, n: &str, w: &[u8]| { r.push(art); r.extend((n.len() as u16).to_be_bytes()); r.extend(n.as_bytes()); r.extend((w.len() as u16).to_be_bytes()); r.extend(w) };
            w(0x42, "marker-names", b"BK"); w(0x42, "marker-colors", b"#000000"); w(0x21, "marker-levels", &18i32.to_be_bytes()); w(0x44, "marker-types", b"toner"); w(0x44, "printer-state-reasons", b"media-empty-error"); r.push(3); s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", r.len()).as_bytes()).await.unwrap(); s.write_all(&r).await.unwrap(); tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(60)).await; drop(s) }); } });
        let mut v = vec![Drucker { adresse: a, ..Default::default() }]; ergaenzen(&mut v, Duration::from_secs(600)); assert!(v[0].tinte.is_empty());
        for _ in 0..200 { tokio::time::sleep(Duration::from_millis(10)).await; ergaenzen(&mut v, Duration::from_secs(600)); if !v[0].tinte.is_empty() { break } } assert_eq!((v[0].tinte[0].stand, v[0].tinte[0].farbname(), v[0].grund), (18, Some("Schwarz"), Some("Kein Papier")));
        // Nach einem Ausdruck wird gleich neu gefragt, auch wenn der Stand noch frisch ist
        let k = v[0].adresse.clone(); merk(&k, |m| { m.grund = None; m.tinte.clear() }); v[0].tinte.clear(); v[0].auftraege = vec![crate::Auftrag { nr: 1, titel: "x".into(), laeuft: true }]; ergaenzen(&mut v, Duration::from_secs(600)); assert!(!merk(&k, |m| m.laeuft)); v[0].auftraege.clear(); ergaenzen(&mut v, Duration::from_secs(600)); assert!(merk(&k, |m| m.laeuft));
    }
}
