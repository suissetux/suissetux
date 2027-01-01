// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! PDF öffnen und in Seiten zerlegen. Besteht eine Seite nur aus einem Bild, das sie ganz füllt, wird dieses Bild
//! unverändert herausgeholt; sonst bleibt die Seite ein PDF und wird erst zum Anzeigen gezeichnet (mit poppler).
use crate::{ablage, bild::{Bild, Herkunft}, umwandlung::drehen}; use lopdf::{content::Content, Document, LoadOptions, Object, ObjectId}; use std::{path::Path, process::{Command, Stdio}};

#[derive(Debug, PartialEq)] pub enum Fehler { Passwort, Kaputt(String) }
impl std::fmt::Display for Fehler { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { match self { Fehler::Passwort => f.write_str(crate::texte::t("Passwort nötig")), Fehler::Kaputt(e) => f.write_str(e) } } }
const MAX_STROM: usize = 1 << 30;

/// Beginnt mit „%PDF“, auch nach einer Bytemarke oder etwas Vorlauf
pub fn ist_pdf(d: &[u8]) -> bool { let d = d.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(d); d.starts_with(b"%PDF") }

pub fn laden(d: &[u8], passwort: Option<&str>) -> Result<Document, Fehler> {
    let o = LoadOptions { max_decompressed_size: Some(MAX_STROM), ..Default::default() }; let k = |e: lopdf::Error| Fehler::Kaputt(e.to_string());
    let r = std::panic::catch_unwind(|| match Document::load_mem_with_options(d, o.clone()) {
        Ok(doc) if !doc.is_encrypted() => Ok(doc),
        _ if !contains(d, b"/Encrypt") => Document::load_mem_with_options(d, o.clone()).map_err(k),
        // Ohne Passwort zuerst das leere probieren: viele geschützte PDF lassen sich so öffnen
        _ => Document::load_mem_with_options(d, LoadOptions { password: Some(passwort.unwrap_or("").into()), ..o.clone() }).ok().filter(|d| !d.is_encrypted()).ok_or(Fehler::Passwort),
    }).unwrap_or_else(|_| Err(Fehler::Kaputt("PDF ist beschädigt".into())))?;
    if r.get_pages().is_empty() { return Err(Fehler::Kaputt("PDF ohne Seite".into())) } Ok(r)
}
fn contains(d: &[u8], s: &[u8]) -> bool { d.windows(s.len()).any(|w| w == s) }

/// Wert der Seite oder, vererbt, eines übergeordneten Knotens
pub fn erbe(d: &Document, seite: ObjectId, k: &[u8]) -> Option<Object> { let mut o = seite; for _ in 0..50 { let s = d.get_dictionary(o).ok()?; if let Ok(v) = s.get(k) { return Some(v.clone()) } o = s.get(b"Parent").ok()?.as_reference().ok()? } None }
pub fn geerbt(d: &Document, s: ObjectId) -> Vec<&'static [u8]> { [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"].into_iter().filter(|k| erbe(d, s, k).is_some()).collect() }
/// Sichtbarer Bereich in Punkt (x, y, Breite, Höhe) und Drehung
pub fn kasten(d: &Document, s: ObjectId) -> (f64, f64, f64, f64, i64) {
    let lies = |k: &[u8]| -> Option<[f64; 4]> { let o = erbe(d, s, k)?; let a = d.dereference(&o).ok()?.1.as_array().ok()?; let v: Vec<f64> = a.iter().filter_map(|x| d.dereference(x).ok()?.1.as_float_f64().ok()).collect(); (v.len() == 4).then(|| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])]) };
    let m = lies(b"MediaBox").unwrap_or([0., 0., 612., 792.]); let c = lies(b"CropBox").map_or(m, |c| [c[0].max(m[0]), c[1].max(m[1]), c[2].min(m[2]), c[3].min(m[3])]); let c = if c[2] > c[0] && c[3] > c[1] { c } else { m };
    let w = erbe(d, s, b"Rotate").and_then(|o| d.dereference(&o).ok()?.1.as_i64().ok()).unwrap_or(0).rem_euclid(360); (c[0], c[1], c[2] - c[0], c[3] - c[1], w / 90 * 90)
}

type Matrix = [f64; 6];
fn mal(a: Matrix, b: Matrix) -> Matrix { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]] }
/// Das eine Bild, das die ganze Seite füllt. `text` = unsichtbarer Text stört nicht
fn einzelbild(d: &Document, s: ObjectId, text: bool) -> Option<ObjectId> {
    let seite = d.get_dictionary(s).ok()?; if seite.get(b"Annots").ok().and_then(|a| d.dereference(a).ok()).and_then(|a| a.1.as_array().ok()).is_some_and(|a| !a.is_empty()) { return None }
    let (x, y, b, h, _) = kasten(d, s); let c = Content::decode(&d.get_page_content_with_limit(s, 64 << 20).ok()?).ok()?; if c.operations.len() > 200_000 { return None } let mittel = erbe(d, s, b"Resources")?; let mittel = d.dereference(&mittel).ok()?.1.as_dict().ok()?; let xo = d.get_dict_in_dict(mittel, b"XObject").ok();
    let mut m: Matrix = [1., 0., 0., 1., 0., 0.]; let mut stapel = vec![]; let mut fund = None; let mut art = 0; let mut arten = vec![];
    for o in &c.operations {
        match o.operator.as_str() {
            "q" => { stapel.push(m); arten.push(art) } "Q" => { m = stapel.pop()?; art = arten.pop()? }
            "cm" => { let v: Vec<f64> = o.operands.iter().filter_map(|x| x.as_float_f64().ok()).collect(); m = mal(v.try_into().ok()?, m) }
            "Tr" => art = o.operands.first()?.as_i64().ok()?,
            "Tj" | "TJ" | "'" | "\"" => if !text || (fund.is_some() && art != 3) { return None },
            "Do" => {
                let id = xo?.get(o.operands.first()?.as_name().ok()?).ok()?.as_reference().ok()?; let i = d.get_object(id).ok()?.as_stream().ok()?; if i.dict.get(b"Subtype").ok()?.as_name().ok()? != b"Image" || fund.is_some() { return None }
                if [m[0] - b, m[1], m[2], m[3] - h, m[4] - x, m[5] - y].iter().any(|v| v.abs() > 0.5) { return None } fund = Some(id)
            }
            // Zeichnet etwas anderes als das Bild
            "f" | "F" | "f*" | "S" | "s" | "B" | "B*" | "b" | "b*" | "sh" | "BI" | "W" | "W*" => return None, _ => {}
        }
    }
    fund
}

pub enum Quelle { Jpeg(Vec<u8>), Bild(Bild) }
/// Bilddaten herausholen; `None`, wenn das nicht ohne Umrechnen geht (dann wird die Seite gezeichnet)
fn heraus(d: &Document, id: ObjectId) -> Option<Quelle> {
    let s = d.get_object(id).ok()?.as_stream().ok()?; let hol = |k: &[u8]| s.dict.get(k).ok().and_then(|o| d.dereference(o).ok()).map(|o| o.1); if [&b"SMask"[..], b"Mask", b"ImageMask", b"Decode"].iter().any(|k| hol(k).is_some()) { return None }
    let farbe = hol(b"ColorSpace")?.as_name().ok()?; let kanaele = match farbe { b"DeviceRGB" => 3, b"DeviceGray" => 1, _ => return None }; let f = s.filters().ok()?; let (b, h) = (hol(b"Width")?.as_i64().ok()? as usize, hol(b"Height")?.as_i64().ok()? as usize); if b == 0 || h == 0 || (b as u64).checked_mul(h as u64)? > crate::bild::MAX_PUNKTE { return None }
    if f == [&b"DCTDecode"[..]] { let (jb, jh, k, _) = super::jpeg_kopf(&s.content)?; return (k == kanaele && jb == b && jh == h).then(|| Quelle::Jpeg(s.content.clone())) }
    if f == [&b"FlateDecode"[..]] { let p = s.decompressed_content_with_limit(MAX_STROM).ok()?; let mut i = match (hol(b"BitsPerComponent")?.as_i64().ok()?, kanaele) { (1, 1) => Bild::aus_bits(b, h, &p, false)?, (8, k) => Bild::mit(b, h, k, p.get(..b.checked_mul(h)?.checked_mul(k)?)?.to_vec())?, _ => return None }; i.herkunft = Herkunft::Png; return Some(Quelle::Bild(i)) }
    None
}
/// Auflösung, mit der das Bild auf der Seite liegt
fn aufloesung(d: &Document, s: ObjectId, id: ObjectId) -> Option<(f32, f32)> { let (_, _, b, h, _) = kasten(d, s); let i = d.get_object(id).ok()?.as_stream().ok()?; let w = |k: &[u8]| i.dict.get(k).ok()?.as_i64().ok(); Some(((w(b"Width")? as f64 * 72. / b).round() as f32, (w(b"Height")? as f64 * 72. / h).round() as f32)) }

pub enum Seite { Bild { quelle: Quelle, dpi: (f32, f32), drehung: i64 }, Pdf(Vec<u8>) }
pub struct Gelesen { pub seite: Seite, pub zoll: (f64, f64) }
/// Eine Seite (ab 0) aus einem offenen PDF
pub fn seite(d: &Document, nr: usize) -> Result<Gelesen, String> {
    let id = d.page_iter().nth(nr).ok_or(crate::texte::t("Seite fehlt"))?; let (_, _, b, h, w) = kasten(d, id); let zoll = if w % 180 == 0 { (b / 72., h / 72.) } else { (h / 72., b / 72.) };
    if let Some(i) = einzelbild(d, id, false) { if let (Some(quelle), Some(dpi)) = (heraus(d, i), aufloesung(d, id, i)) { return Ok(Gelesen { seite: Seite::Bild { quelle, dpi, drehung: w }, zoll }) } }
    Ok(Gelesen { seite: Seite::Pdf(allein(d, id)?), zoll })
}
/// Eine Seite als eigenes PDF, ohne Verschlüsselung und nur mit dem, was sie braucht
fn allein(d: &Document, id: ObjectId) -> Result<Vec<u8>, String> {
    let mut n = Document::with_version(d.version.clone()); n.max_id = d.max_id; let baum = n.new_object_id(); let mut s = d.get_dictionary(id).map_err(|e| e.to_string())?.clone(); for k in geerbt(d, id) { if !s.has(k) { if let Some(v) = erbe(d, id, k) { s.set(k, v) } } } s.set("Parent", baum); for k in [&b"B"[..], b"StructParents"] { s.remove(k); }
    let mut offen = super::verweise(&Object::Dictionary(s.clone())); while let Some(o) = offen.pop() { if o == id || n.objects.contains_key(&o) { continue } if let Ok(v) = d.get_object(o) { offen.extend(super::verweise(v)); n.objects.insert(o, v.clone()); } }
    n.objects.insert(id, s.into()); n.objects.insert(baum, lopdf::dictionary! { "Type" => "Pages", "Kids" => vec![id.into()], "Count" => 1 }.into()); let mut k = lopdf::dictionary! { "Type" => "Catalog", "Pages" => baum }; if let Ok(o) = d.catalog().and_then(|c| c.get(b"OCProperties")) { if let Ok((_, o)) = d.dereference(o) { let mut offen = super::verweise(o); while let Some(x) = offen.pop() { if n.objects.contains_key(&x) { continue } if let Ok(v) = d.get_object(x) { offen.extend(super::verweise(v)); n.objects.insert(x, v.clone()); } } k.set("OCProperties", o.clone()) } }
    let k = n.add_object(k); n.trailer.set("Root", k); let mut v = vec![]; n.save_to(&mut v).map_err(|e| e.to_string())?; Ok(v)
}

/// Jede Seite als Bild, sobald sie gelesen ist (für Netzwerkscanner, die PDF liefern). Eine unlesbare nimmt die übrigen nicht mit: Ihr Fehler kommt erst am Schluss
pub fn je_seite(d: &[u8], je: &mut dyn FnMut(Bild)) -> Result<(), String> {
    let q = laden(d, None).map_err(|e| e.to_string())?; let n = q.get_pages().len(); if n > 5000 { return Err("zu viele Seiten".into()) } let lesen = |i| -> Result<Bild, String> { match seite(&q, i)?.seite { Seite::Bild { quelle, dpi, drehung } => { let mut b = match quelle { Quelle::Jpeg(j) => Bild::lesen(&j)?, Quelle::Bild(b) => b }; b.dpi = dpi; Ok(if drehung == 0 { b } else { drehen(&b, drehung as f64) }) } Seite::Pdf(p) => { let z = ablage::Zwischen::neu("pdf")?; let f = z.pfad().join("s.pdf"); std::fs::write(&f, p).map_err(|e| e.to_string())?; zeichnen(&f) } } };
    let mut r = Ok(()); for i in 0..n { match lesen(i) { Ok(b) => je(b), Err(e) => r = r.and(Err(e)) } } r
}
/// Text der Seite vorhanden? Dann braucht sie keine Texterkennung
pub fn hat_text(p: &Path) -> bool { Command::new("pdftotext").args(["-q", "--"]).arg(p).arg("-").stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.stdout.iter().any(|b| !b.is_ascii_whitespace() && *b != 0x0c)) }
/// JBIG2 und CCITT punktgenau herausholen
fn werkzeugbild(d: &Document, id: ObjectId, p: &Path, z: &Path) -> Option<Bild> {
    let s = d.get_object(id).ok()?.as_stream().ok()?; let zahl = |k: &[u8]| s.dict.get(k).ok()?.as_i64().ok(); if !matches!(s.filters().ok()?.last()?, &b"JBIG2Decode" | &b"CCITTFaxDecode") || [&b"SMask"[..], b"Mask", b"ImageMask", b"Decode"].iter().any(|k| s.dict.has(k)) { return None }
    let gut = Command::new("pdfimages").args(["-q", "-png", "--"]).arg(p).arg(z).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?.success(); let datei = |n| z.with_file_name(format!("s-{n:03}.png")); if !gut || datei(1).exists() { return None }
    let b = Bild::datei(&datei(0)).ok()?; (b.b as i64 == zahl(b"Width")? && b.h as i64 == zahl(b"Height")?).then(|| b.zu_farbe().zu_sw(0))
}
/// Eine Einzelseite zeichnen: ist es doch ein Bild (etwa CCITT oder mit erkanntem Text), in dessen echter Grösse, sonst mit
/// 300 dpi, höchstens 10000 Punkte je Kante
pub fn zeichnen(p: &Path) -> Result<Bild, String> {
    let d = laden(&crate::bild::datei_lesen(p, crate::bild::MAX_DATEI)?, None).map_err(|e| e.to_string())?; let id = d.page_iter().next().ok_or(crate::texte::t("PDF ohne Seite"))?; let (_, _, b, h, w) = kasten(&d, id);     let zwischen = ablage::Zwischen::neu("pdf")?; let z = zwischen.pfad().join("s"); let mut dpi = 300.;
    if let (Some(i), Some(a)) = (einzelbild(&d, id, true), einzelbild(&d, id, true).and_then(|i| aufloesung(&d, id, i))) {
        let fertig = |mut b: Bild| { b.dpi = a; if w == 0 { b } else { drehen(&b, w as f64) } }; match heraus(&d, i) { Some(Quelle::Jpeg(j)) => return Ok(fertig(Bild::lesen(&j)?)), Some(Quelle::Bild(b)) => return Ok(fertig(b)), None => {} }
        if let Some(b) = werkzeugbild(&d, i, p, &z) { return Ok(fertig(b)) } dpi = (a.0.max(a.1) as f64).clamp(36., 2400.)
    }
    let dpi = dpi.min(10_000. * 72. / b.max(h)); let mut c = Command::new("pdftoppm"); c.args(["-q", "-png", "-singlefile", "-cropbox", "-r", &format!("{dpi:.3}")]);
    let s = c.arg("--").arg(p).arg(&z).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e| format!("pdftoppm: {e}"))?; if !s.success() { return Err(crate::texte::t("PDF-Seite lässt sich nicht zeichnen").into()) }
    let mut i = Bild::datei(&z.with_extension("png"))?; i.dpi = (dpi.round() as f32, dpi.round() as f32); i.herkunft = Herkunft::Unbekannt; Ok(i)
}
