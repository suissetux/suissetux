// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Dateien übernehmen: PDF, Bilder, ZIP/CBZ, auch nur einzelne Seiten daraus (FileImporter, PdfImporter, ImageImporter, Slice aus NAPS2)
use crate::{ausgabe::Gegenueber, bild::{datei_lesen, Bild, Herkunft, MAX_DATEI}, erkennen, pdf::lesen as pdf, speicher::{Seite, Sitzung}, tiff}; use std::{io::Read, path::Path, sync::atomic::{AtomicBool, Ordering}};

/// Auswahl von Seiten wie `[0]`, `[1:3]`, `[::-1]`
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Ausschnitt { eins: Option<Option<i64>>, von: Option<i64>, bis: Option<i64>, schritt: Option<i64> }
impl Ausschnitt {
    pub fn lesen(t: &str) -> (Self, String) { let Some((vor, r)) = t.rsplit_once('[') else { return (Self::default(), t.into()) }; let Some((mitte, nach)) = r.split_once(']') else { return (Self::default(), t.into()) }; if !nach.trim().is_empty() { return (Self::default(), t.into()) } let p: Vec<Option<i64>> = mitte.split(':').map(|z| z.trim().parse().ok()).collect(); (if p.len() == 1 { Self { eins: Some(p[0]), ..Default::default() } } else { Self { eins: None, von: p[0], bis: p[1], schritt: p.get(2).copied().flatten() } }, format!("{vor}{nach}")) }
    pub fn stellen(&self, n: usize) -> Vec<usize> {
        let n = n as i64; let ab = |i: i64| if i < 0 { n + i } else { i }; if let Some(e) = self.eins { return e.map(ab).filter(|i| (0..n).contains(i)).map(|i| i as usize).into_iter().collect() } let s = match self.schritt { Some(0) | None => 1, Some(s) => s };
        let mut v = vec![]; if s < 0 { let mut i = self.von.map_or(n - 1, ab).min(n - 1); let e = self.bis.map_or(-1, ab).max(-1); while i > e { v.push(i as usize); i += s } } else { let mut i = self.von.map_or(0, ab).max(0); let e = self.bis.map_or(n, ab).min(n); while i < e { v.push(i as usize); i += s } } v
    }
}
pub struct Wie<'a> { pub sitzung: &'a Sitzung, pub ab: &'a AtomicBool, pub ausschnitt: Ausschnitt, pub trennblaetter: bool, pub gegen: &'a dyn Gegenueber }
/// `je` bekommt jede Seite, sobald sie da ist
pub fn datei(p: &Path, w: &Wie, je: &mut dyn FnMut(Seite)) -> Result<(), String> { let d = datei_lesen(p, MAX_DATEI)?; let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let einzel = !name.to_lowercase().ends_with(".zip") && !name.to_lowercase().ends_with(".cbz"); let voll = std::path::absolute(p).ok(); inhalt(d, &name, w, 0, einzel, &mut |mut s| { if einzel { s.ursprung = voll.clone() } je(s) }) }
const ENDUNGEN: [&str; 11] = ["jpg", "jpeg", "jpe", "png", "bmp", "gif", "tif", "tiff", "webp", "jfif", "dib"];
pub fn lesbar(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).is_some_and(|e| ENDUNGEN.contains(&e.as_str()) || matches!(e.as_str(), "pdf" | "zip" | "cbz")) }
fn inhalt(d: Vec<u8>, name: &str, w: &Wie, tiefe: usize, melden: bool, je: &mut dyn FnMut(Seite)) -> Result<(), String> {
    let e = name.rsplit('.').next().unwrap_or("").to_lowercase(); if e == "pdf" || pdf::ist_pdf(&d) { return aus_pdf(d, name, w, melden, je) } if matches!(e.as_str(), "zip" | "cbz") || !ENDUNGEN.contains(&e.as_str()) && d.starts_with(b"PK\x03\x04") { return aus_zip(d, w, tiefe, je) }
    let bekannt = ENDUNGEN.contains(&e.as_str()) || image::guess_format(&d).is_ok(); if !bekannt && tiefe > 0 { return Ok(()) }
    if d.starts_with(b"II*\0") || d.starts_with(b"MM\0*") { let n = tiff::seiten(&d); return tiff::je_seite(&d, &mut |i, b| { if w.ab.load(Ordering::Relaxed) { return Ok(false) } je(fertig(w.sitzung.ablegen(&b, 75, false)?, &b, w)); if melden { w.gegen.stand(name, i + 1, n.max(i + 1)) } Ok(true) }) }
    let b = Bild::lesen(&d)?; let s = if b.herkunft == Herkunft::Jpeg { w.sitzung.jpeg(&d)? } else { w.sitzung.ablegen(&b, 75, matches!(b.herkunft, Herkunft::Png | Herkunft::Bmp))? }; je(fertig(s, &b, w)); Ok(())
}
fn fertig(mut s: Seite, b: &Bild, w: &Wie) -> Seite { s.trennblatt = w.trennblaetter && erkennen::trennblatt(b); s }
fn aus_pdf(d: Vec<u8>, name: &str, w: &Wie, melden: bool, je: &mut dyn FnMut(Seite)) -> Result<(), String> {
    let mut pw: Option<String> = None; let mut n = 0; let q = loop { match pdf::laden(&d, pw.as_deref()) { Ok(q) => break q, Err(pdf::Fehler::Passwort) if n < 5 => { pw = w.gegen.passwort(name, n); n += 1; if pw.is_none() { return Ok(()) } } Err(e) => return Err(e.to_string()) } }; drop(d);
    let stellen = w.ausschnitt.stellen(q.get_pages().len()); let n = stellen.len(); if melden { w.gegen.stand(name, 0, n) }
    for (i, nr) in stellen.into_iter().enumerate() {
        if w.ab.load(Ordering::Relaxed) { return Ok(()) } let s = pdf::seite(&q, nr)?; let mut seite = match s.seite {
            pdf::Seite::Bild { quelle: pdf::Quelle::Jpeg(j), dpi, drehung } if Bild::lesen(&j).is_ok_and(|b| drehung == 0 && (b.dpi.0 - dpi.0).abs() < 1. && (b.dpi.1 - dpi.1).abs() < 1.) => w.sitzung.jpeg(&j)?,
            pdf::Seite::Bild { quelle, dpi, drehung } => { let jpeg = matches!(quelle, pdf::Quelle::Jpeg(_)); let mut b = match &quelle { pdf::Quelle::Jpeg(j) => Bild::lesen(j)?, pdf::Quelle::Bild(b) => b.clone() }; b.dpi = dpi; let mut s = match quelle { pdf::Quelle::Jpeg(j) => w.sitzung.jpeg(&crate::pdf::jpeg_mit_dpi(j, dpi))?, _ => w.sitzung.ablegen(&b, 75, !jpeg)? }; if drehung != 0 { crate::umwandlung::hinzu(&mut s.schritte, crate::umwandlung::Schritt::Drehung(drehung as f64)) } s }
            pdf::Seite::Pdf(p) => w.sitzung.pdf(&p)?,
        }; if w.trennblaetter { seite.trennblatt = seite.roh().is_ok_and(|b| erkennen::trennblatt(&b)) } je(seite); if melden { w.gegen.stand(name, i + 1, n) }
    } Ok(())
}
fn aus_zip(d: Vec<u8>, w: &Wie, tiefe: usize, je: &mut dyn FnMut(Seite)) -> Result<(), String> {
    const EINTRAG: u64 = 512 << 20; if tiefe > 2 { return Ok(()) } let mut z = zip::ZipArchive::new(std::io::Cursor::new(d)).map_err(|e| e.to_string())?; if z.len() > 20_000 { return Err("zu viele Einträge im Archiv".into()) } let mut summe = 0u64;
    for i in 0..z.len() { if w.ab.load(Ordering::Relaxed) { return Ok(()) } let mut e = z.by_index(i).map_err(|e| e.to_string())?; if !e.is_file() || e.size() == 0 { continue } let name = e.name().map(|n| n.rsplit('/').next().unwrap_or("").to_owned()).unwrap_or_default(); let mut d = vec![]; e.by_ref().take(EINTRAG + 1).read_to_end(&mut d).map_err(|e| e.to_string())?; summe += d.len() as u64; if d.len() as u64 > EINTRAG || summe > 8 << 30 { return Err(crate::texte::t("Archiv zu gross").into()) } drop(e); inhalt(d, &name, w, tiefe + 1, false, je)? } Ok(())
}
/// Natürliche Reihenfolge: „Seite 2“ vor „Seite 10“
pub fn sortieren(v: &mut [std::path::PathBuf]) { v.sort_by_cached_key(|p| { let mut k = vec![]; let mut z = String::new(); let mut t = String::new(); for c in p.file_name().unwrap_or_default().to_string_lossy().to_lowercase().chars().chain([' ']) { if c.is_ascii_digit() { if !t.is_empty() { k.push((1, 0u128, std::mem::take(&mut t))) } z.push(c) } else { if !z.is_empty() { k.push((0, z.parse().unwrap_or(u128::MAX), String::new())); z.clear() } t.push(c) } } k.push((1, 0, t)); k }) }

#[cfg(test)]
mod tests {
    use super::*; use crate::{ablage::Zwischen, ausgabe::Still, speicher::{Art_, tests::SPERRE_}, bild::tests::seite}; use std::io::Write;
    #[test] fn ausschnitte() { let s = |t: &str, n| Ausschnitt::lesen(t).0.stellen(n); assert_eq!(s("a.pdf", 3), [0, 1, 2]); assert_eq!(s("a[0]", 3), [0]); assert_eq!(s("a[-1]", 3), [2]); assert!(s("a[9]", 3).is_empty()); assert_eq!(s("a[1:]", 4), [1, 2, 3]); assert_eq!(s("a[:-1]", 4), [0, 1, 2]); assert_eq!(s("a[::2]", 5), [0, 2, 4]); assert_eq!(s("a[::-1]", 3), [2, 1, 0]); assert_eq!(Ausschnitt::lesen("x [y].pdf[1:2]").1, "x [y].pdf"); assert_eq!(Ausschnitt::lesen("x [y].pdf").1, "x [y].pdf"); }
    #[test] fn dateien() {
        let _e = SPERRE_.lock().unwrap(); let z = Zwischen::neu("test").unwrap(); let sitzung = Sitzung::neu().unwrap(); let ab = AtomicBool::new(false); let b = seite(200, 280).dpi(100., 100.); let p = |n: &str| z.pfad().join(n); let j = b.jpeg(80).unwrap(); std::fs::write(p("a.jpg"), &j).unwrap(); std::fs::write(p("b.tif"), tiff::schreiben(&[b.clone(), b.clone().zu_sw(0)], tiff::Verdichtung::Automatisch).unwrap()).unwrap();
        let mut d = crate::pdf::Schreiber::neu(Default::default()); for i in [b.clone(), b.clone().zu_grau()] { d.seite(crate::pdf::Blatt { inhalt: crate::pdf::Inhalt::Bild(crate::pdf::kodieren(i, 75, true, false).unwrap()), masse: None, text: None }).unwrap() } let schutz = crate::pdf::Schutz { an: true, oeffnen: "geheim".into(), ..Default::default() }; std::fs::write(p("c"), d.fertig(&Default::default(), &schutz).unwrap()).unwrap();
        let mut a = zip::ZipWriter::new(std::fs::File::create(p("d.zip")).unwrap()); for (n, d) in [("x/1.jpg", &j[..]), ("liesmich.txt", b"nichts"), ("2.png", &b.png().unwrap())] { a.start_file(n, zip::write::SimpleFileOptions::default()).unwrap(); a.write_all(d).unwrap() } a.finish().unwrap();
        struct Pw; impl Gegenueber for Pw { fn passwort(&self, _: &str, n: usize) -> Option<String> { Some(if n == 0 { "falsch" } else { "geheim" }.into()) } } let lauf = |n: &str, t: &str, g: &dyn Gegenueber| { let mut v = vec![]; datei(&p(n), &Wie { sitzung: &sitzung, ab: &ab, ausschnitt: Ausschnitt::lesen(t).0, trennblaetter: false, gegen: g }, &mut |s| v.push(s)).map(|_| v) };
        let v = lauf("a.jpg", "", &Still).unwrap(); assert_eq!(std::fs::read(&v[0].datei.pfad).unwrap(), j); assert!(v[0].ursprung.as_ref().unwrap().ends_with("a.jpg")); assert_eq!(lauf("b.tif", "", &Still).unwrap().len(), 2); assert_eq!(lauf("c", "", &Still).unwrap().len(), 0); let v = lauf("c", "", &Pw).unwrap(); assert_eq!(v.len(), 2); assert_eq!(v[0].bild().unwrap().px, b.px); assert_eq!(v[0].bild().unwrap().dpi, (100., 100.)); assert_eq!(lauf("c", "[1]", &Pw).unwrap().len(), 1); let v = lauf("d.zip", "", &Still).unwrap(); assert_eq!(v.iter().map(|s| s.datei.art).collect::<Vec<_>>(), [Art_::Jpeg, Art_::Png]); std::fs::write(p("e.jpg"), b"kaputt").unwrap(); assert!(lauf("e.jpg", "", &Still).is_err());
        let mut v: Vec<_> = ["Seite 10.png", "Seite 2.png", "b.png", "Seite 1.png", "1.png"].iter().map(std::path::PathBuf::from).collect(); sortieren(&mut v); assert_eq!(v.iter().map(|p| p.to_str().unwrap()).collect::<Vec<_>>(), ["1.png", "b.png", "Seite 1.png", "Seite 2.png", "Seite 10.png"]); sitzung.schliessen(false)
    }
}
