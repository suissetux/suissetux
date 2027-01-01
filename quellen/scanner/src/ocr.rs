// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Texterkennung mit Tesseract, als eigener Prozess wie im Original (NAPS2.Sdk/Ocr). Ergebnis ist hOCR: Zeilen und Wörter
//! mit ihrer Lage. Je Seite und Einstellung wird nur einmal gerechnet, Speichern geht vor Hintergrundarbeit.
use crate::bild::Bild; use serde::{Deserialize, Serialize}; use std::{collections::HashMap, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Arc, Condvar, Mutex, OnceLock}, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Text { pub b: i32, pub h: i32, pub zeilen: Vec<Zeile> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Zeile { pub x: i32, pub y: i32, pub b: i32, pub h: i32, pub grund: i32, pub gross: f64, pub sprache: String, pub woerter: Vec<Wort> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wort { pub x: i32, pub y: i32, pub b: i32, pub h: i32, pub grund: i32, pub text: String, pub rtl: bool }

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Wahl { pub sprachen: Vec<String>, pub beste: bool, pub vorbereiten: bool, pub zeitlimit: u64 }
impl Default for Wahl { fn default() -> Self { Self { sprachen: vec![], beste: false, vorbereiten: false, zeitlimit: 600 } } }
/// Kürzel wie „deu“ oder „chi_sim“; nichts, was Tesseract als Pfad oder Option lesen könnte
pub fn kuerzel_gueltig(k: &str) -> bool { !k.is_empty() && k.len() <= 40 && k.starts_with(|c: char| c.is_ascii_alphabetic()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') }

fn programm() -> &'static str { static P: OnceLock<String> = OnceLock::new(); P.get_or_init(|| std::env::var("SUISCANNER_TESSERACT").unwrap_or_else(|_| "tesseract".into())) }
/// Ordner mit den genaueren (grösseren) Sprachdaten, falls jemand sie abgelegt hat; Debian liefert die schnellen
pub fn beste_ordner() -> Option<PathBuf> { ["/usr/share/tesseract-ocr/5/tessdata_best", "/usr/share/tessdata_best"].iter().map(PathBuf::from).chain([crate::ablage::daten().join("tessdata_best")]).find(|p| p.is_dir()) }
/// Installierte Sprachen; `None`, wenn Tesseract fehlt
pub fn sprachen(beste: bool) -> Option<Vec<String>> {
    let mut c = Command::new(programm()); c.arg("--list-langs"); if beste { c.arg("--tessdata-dir").arg(beste_ordner()?); }
    let a = c.stdin(Stdio::null()).output().ok()?; let t = [a.stdout, a.stderr].concat(); let t = String::from_utf8_lossy(&t);
    let mut v: Vec<String> = t.lines().skip(1).map(str::trim).filter(|l| kuerzel_gueltig(l) && !matches!(*l, "osd" | "equ" | "snum")).map(Into::into).collect(); v.sort(); v.dedup(); Some(v)
}

fn starten(bild: &Path, w: &Wahl, ab: &AtomicBool) -> Result<Text, String> {
    if w.sprachen.is_empty() || !w.sprachen.iter().all(|s| kuerzel_gueltig(s)) { return Err(crate::texte::t("Keine Sprache gewählt").into()) }
    let aus = bild.with_extension("aus"); let mut c = Command::new(programm()); c.arg(bild).arg(&aus).args(["-l", &w.sprachen.join("+")]);
    if w.beste { c.arg("--tessdata-dir").arg(beste_ordner().ok_or(crate::texte::t("Sprachdaten fehlen"))?); } c.args(["-c", "tessedit_create_hocr=1", "-c", "hocr_font_info=1"]);
    // Ein Faden je Seite: mehrere Seiten laufen dafür gleichzeitig
    c.env("OMP_THREAD_LIMIT", "1").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut k = c.spawn().map_err(|e| e.to_string())?; let ende = Instant::now() + Duration::from_secs(if w.zeitlimit == 0 { 86400 } else { w.zeitlimit });
    let gut = loop { if let Some(s) = k.try_wait().map_err(|e| e.to_string())? { break s.success() } if ab.load(Ordering::Relaxed) || Instant::now() > ende { let _ = k.kill(); let _ = k.wait(); break false } std::thread::sleep(Duration::from_millis(20)) };
    let d = ["hocr", "html"].iter().map(|e| { let mut p = aus.clone().into_os_string(); p.push("."); p.push(e); PathBuf::from(p) }).find(|p| p.exists()); let r = match &d { Some(p) if gut => String::from_utf8(crate::bild::datei_lesen(p, 64 << 20)?).map_err(|e| e.to_string()).and_then(|t| hocr(&t)), _ => Err(crate::texte::t("Texterkennung fehlgeschlagen").into()) };
    if let Some(p) = d { let _ = std::fs::remove_file(p); } r
}

fn feld<'a>(titel: &'a str, name: &str) -> Option<Vec<&'a str>> { titel.split(';').map(str::trim).find_map(|t| { let mut w = t.split_whitespace(); (w.next() == Some(name)).then(|| w.collect()) }) }
fn kasten(n: roxmltree::Node) -> Option<[i32; 4]> { let f = feld(n.attribute("title")?, "bbox")?; let v: Vec<i32> = f.iter().filter_map(|x| x.parse().ok()).collect(); (v.len() == 4).then(|| [v[0], v[1], v[2] - v[0], v[3] - v[1]]) }
pub fn hocr(t: &str) -> Result<Text, String> {
    let d = roxmltree::Document::parse_with_options(t, roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: 2_000_000, ..Default::default() }).map_err(|e| e.to_string())?; let art = |n: &roxmltree::Node, k: &[&str]| n.attribute("class").is_some_and(|c| k.contains(&c));
    let seite = d.descendants().find(|n| art(n, &["ocr_page"])).ok_or(crate::texte::t("Keine Seite"))?; let [_, _, b, h] = kasten(seite).ok_or(crate::texte::t("Keine Masse"))?; let mut r = Text { b, h, zeilen: vec![] };
    let erbe = |n: roxmltree::Node, a: &str| n.ancestors().find_map(|x| x.attribute(a).map(str::to_owned)).unwrap_or_default();
    for z in d.descendants().filter(|n| art(n, &["ocr_line", "ocr_header", "ocr_textfloat", "ocr_caption"])) {
        let Some([x, y, b, h]) = kasten(z) else { continue }; let titel = z.attribute("title").unwrap_or(""); let gl: Vec<f64> = feld(titel, "baseline").unwrap_or_default().iter().filter_map(|x| x.parse().ok()).collect(); let (m, v) = if gl.len() == 2 { (gl[0], gl[1]) } else { (0., 0.) };
        // Bei gedrehten Zeilen sagt die Grundlinie nichts über die Höhe
        let schraeg = feld(titel, "textangle").and_then(|w| w.first()?.parse::<f64>().ok()).is_some_and(|w| w != 0.); let grund = |mitte: f64| if schraeg { y + h } else { (v + m * (mitte - x as f64)).round_ties_even() as i32 + y + h };
        let gross = |n: roxmltree::Node| n.attribute("title").and_then(|t| feld(t, "x_fsize")?.first()?.parse::<f64>().ok());
        let woerter: Vec<Wort> = z.descendants().filter(|n| art(n, &["ocrx_word"])).filter_map(|w| { let [wx, wy, wb, wh] = kasten(w)?; let text: String = w.descendants().filter_map(|t| t.is_text().then(|| t.text()).flatten()).collect::<String>().trim().into(); if text.is_empty() { return None } Some(Wort { x: wx, y: wy, b: wb, h: wh, grund: grund(wx as f64 + wb as f64 / 2.), text, rtl: erbe(w, "dir") == "rtl" }) }).collect();
        if woerter.is_empty() { continue } let g = z.descendants().filter(|n| art(n, &["ocrx_word"])).find_map(gross).unwrap_or(0.); r.zeilen.push(Zeile { x, y, b, h, grund: grund(x as f64 + b as f64 / 2.), gross: g, sprache: erbe(z, "lang"), woerter });
    }
    Ok(r)
}

type Ergebnis = Option<Arc<Text>>;
#[derive(Default)] struct Lage { fertig: HashMap<u64, Ergebnis>, offen: HashMap<u64, i32>, laufend: usize, wartend: Vec<(i32, u64)> }
/// Warteschlange mit Zwischenspeicher. Vordergrund (Speichern) hat Vorrang vor dem Hintergrund (nach dem Scannen)
#[derive(Clone, Default)] pub struct Schlange(Arc<(Mutex<Lage>, Condvar)>);
pub const VORNE: i32 = 100; pub const HINTEN: i32 = 1;
fn arbeiter() -> usize { let n = std::thread::available_parallelism().map_or(4, |n| n.get()); match n { 0..=8 => n, 9..=16 => 8, 17..=32 => n / 2, _ => 16 } }
impl Schlange {
    pub fn schluessel(seite: &str, schritte: &[crate::umwandlung::Schritt], w: &Wahl) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (seite, serde_json::to_string(schritte).unwrap_or_default(), w).hash(&mut h); h.finish() }
    pub fn da(&self, k: u64) -> Option<Ergebnis> { self.0.0.lock().unwrap().fertig.get(&k).cloned() }
    /// Rechnet oder wartet auf das Ergebnis; blockiert, also nur auf einem Arbeitsfaden rufen
    pub fn erkennen(&self, k: u64, rang: i32, w: &Wahl, ab: &AtomicBool, bild: impl FnOnce() -> Result<Bild, String>) -> Ergebnis {
        let (m, c) = &*self.0; let mut l = m.lock().unwrap();
        loop {
            if let Some(e) = l.fertig.get(&k) { return e.clone() } if ab.load(Ordering::Relaxed) { l.wartend.retain(|x| x.1 != k || x.0 != rang); return None }
            if let Some(r) = l.offen.get_mut(&k) { *r = (*r).max(rang) } else {
                if !l.wartend.contains(&(rang, k)) { l.wartend.push((rang, k)) }
                let dran = l.wartend.iter().map(|x| x.0).max() == Some(rang); if l.laufend < arbeiter() && dran { l.wartend.retain(|x| x.1 != k); l.offen.insert(k, rang); l.laufend += 1; break }
            }
            l = c.wait_timeout(l, Duration::from_millis(100)).unwrap().0;
        }
        drop(l); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let mut i = bild()?; if w.vorbereiten { i = crate::umwandlung::Schritt::Korrektur(crate::umwandlung::Korrektur::Dokument).anwenden(i) } let d = crate::ablage::Zwischen::neu("ocr")?; let p = d.pfad().join("seite.png"); crate::ablage::schreiben(&p, &i.png()?)?; starten(&p, w, ab) })).unwrap_or_else(|_| Err("Fehler".into()));
        let mut l = m.lock().unwrap(); l.laufend -= 1; l.offen.remove(&k); if let Err(f) = &r { crate::protokoll::schritt(&format!("Texterkennung: {f}")) } let e = r.ok().map(Arc::new); /* Nur Gelungenes merken: Beim nächsten Speichern klappt es vielleicht */ if e.is_some() { l.fertig.insert(k, e.clone()); } c.notify_all(); e
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub const HOCR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en" lang="en"><head><title></title></head><body>
<div class='ocr_page' id='page_1' title='image "x.png"; bbox 0 0 827 1169; ppageno 0'><div class='ocr_carea' title="bbox 90 90 500 160"><p class='ocr_par' lang='deu' title="bbox 90 90 500 160">
<span class='ocr_line' title="bbox 100 100 400 130; baseline 0.01 -5; x_size 30"><span class='ocrx_word' title='bbox 100 102 200 128; x_wconf 95; x_fsize 9'>Grüezi</span> <span class='ocrx_word' title='bbox 220 102 400 128; x_wconf 96; x_fsize 9'><strong>Schweiz</strong></span></span>
<span class='ocr_line' title="bbox 100 140 300 160; baseline 0 -3"><span class='ocrx_word' dir='rtl' title='bbox 100 140 300 160; x_wconf 90'>אבג</span></span>
<span class='ocr_line' title="bbox 1 1 2 2; baseline 0 0"><span class='ocrx_word' title='bbox 1 1 2 2'> </span></span></p></div></div></body></html>"#;
    #[test] fn hocr_lesen() {
        let t = hocr(HOCR).unwrap(); assert_eq!((t.b, t.h, t.zeilen.len()), (827, 1169, 2)); let z = &t.zeilen[0]; assert_eq!((z.x, z.b, z.sprache.as_str(), z.gross), (100, 300, "deu", 9.)); assert_eq!(z.woerter[1].text, "Schweiz"); assert_eq!(z.woerter[0].grund, 126); assert_eq!(z.woerter[1].grund, 130 - 5 + 2); assert!(t.zeilen[1].woerter[0].rtl); assert!(hocr("<a/>").is_err());
    }
    #[test] fn fehlschlag_wird_nicht_gemerkt() { let (s, ab) = (Schlange::default(), AtomicBool::new(false)); let mut n = 0; for _ in 0..2 { assert!(s.erkennen(7, VORNE, &Wahl::default(), &ab, || { n += 1; Err("weg".into()) }).is_none()) } assert_eq!(n, 2) }
    #[test] fn kuerzel() { assert!(kuerzel_gueltig("deu") && kuerzel_gueltig("chi_sim_vert")); for k in ["", "-l", "../x", "a b", "script/Latin"] { assert!(!kuerzel_gueltig(k)) } }
}
