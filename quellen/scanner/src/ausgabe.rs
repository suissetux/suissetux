// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Speichern als PDF oder Bilder, automatisches Speichern (SavePdfOperation, SaveImagesOperation, PdfExporter, AutoSaver, SaveSeparatorHelper aus NAPS2)
use crate::{ablage, bild::{Bild, Herkunft}, konfig, namen::{Lauf, Modus, Namen, text}, ocr::{Schlange, Wahl, VORNE}, pdf::{self, Angaben, Blatt, Inhalt, Norm, Schutz}, profil::{Selbst, Trennung}, speicher::{inhalt, Art_, Seite}, texte::{t, tf}, tiff::{self, Verdichtung}}; use rayon::prelude::*; use std::{path::{Path, PathBuf}, sync::atomic::{AtomicBool, AtomicUsize, Ordering}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Ueberschreiben { Ja, Auslassen, Abbrechen }
/// Womit ein Vorgang nachfragt und Stand meldet: Fenster oder Befehlszeile
pub trait Gegenueber: Sync {
    fn stand(&self, _was: &str, _n: usize, _von: usize) {} fn ueberschreiben(&self, _p: &Path, _mehrere: bool) -> Ueberschreiben { Ueberschreiben::Abbrechen } /** Nochmals versuchen? */ fn nochmal(&self, _fehler: &str) -> bool { false }
    fn passwort(&self, _datei: &str, _versuch: usize) -> Option<String> { None } fn ziel(&self, _vorgabe: &Path) -> Option<PathBuf> { None } /** Bereit für den nächsten Scan? */ fn weiter(&self, _nr: usize) -> bool { false } /** gespeichert: erste Datei, Anzahl Seiten */ fn fertig(&self, _p: &Path, _seiten: usize) {} /** Anzahl Seiten, deren Texterkennung nicht ging */ fn ohne_text(&self, _seiten: usize) {}
}
pub struct Still; impl Gegenueber for Still {}
#[derive(Clone, Debug, Default)] pub struct Pdfwahl { pub angaben: Angaben, pub schutz: Schutz, pub norm: Norm, pub jbig2: bool, pub einzeln: bool, pub ocr: Option<Wahl> }
impl Pdfwahl { pub fn aus(k: &konfig::Konfig) -> Self { Self { angaben: k.pdf.angaben.clone(), schutz: k.pdf.schutz.clone(), norm: k.pdf.norm, jbig2: k.pdf.jbig2, einzeln: k.pdf.einzeln, ocr: k.ocr.wahl() } } }
#[derive(Clone, Copy, Debug)] pub struct Bildwahl { pub guete: u8, pub tiff_einzeln: bool, pub verdichtung: Verdichtung }
impl Bildwahl { pub fn aus(k: &konfig::Konfig) -> Self { Self { guete: k.bilder.guete.min(100), tiff_einzeln: k.bilder.tiff_einzeln, verdichtung: k.bilder.verdichtung } } }
/// Gemeinsames aller Vorgänge
pub struct Um<'a> { pub namen: &'a Namen, pub schlange: &'a Schlange, pub ab: &'a AtomicBool, pub gegen: &'a dyn Gegenueber }
impl Um<'_> { fn ab(&self) -> bool { self.ab.load(Ordering::Relaxed) } }

pub fn ohne_text(n: usize) -> String { tf("Seiten ohne Text, weil die Texterkennung nicht ging: {n}", &[("{n}", &n.to_string())]) }
fn pdf_blatt(s: &Seite, w: &Pdfwahl, u: &Um, ohne: &AtomicUsize) -> Result<Blatt, String> {
    let ocr = |b: &dyn Fn() -> Result<Bild, String>| w.ocr.as_ref().and_then(|o| { let t = u.schlange.erkennen(Schlange::schluessel(&s.datei.pfad.to_string_lossy(), &s.schritte, o), VORNE, o, u.ab, b); if t.is_none() && !u.ab() { ohne.fetch_add(1, Ordering::Relaxed); } t });
    if s.schritte.is_empty() { match s.datei.art {
        Art_::Pdf => { let text = if w.ocr.is_some() && !crate::pdf::lesen::hat_text(&s.datei.pfad) { ocr(&|| s.roh()) } else { None }; return Ok(Blatt { inhalt: Inhalt::Pdf(inhalt(s)?), masse: None, text }) }
        Art_::Jpeg => if let Ok(k) = pdf::jpeg_direkt(inhalt(s)?) { return Ok(Blatt { inhalt: Inhalt::Bild(k), masse: None, text: ocr(&|| s.roh()) }) }, Art_::Png => {}
    } }
    let b = s.bild()?; let text = ocr(&|| Ok(b.clone())); let verlustfrei = s.verlustfrei || b.herkunft == Herkunft::Png && s.datei.art == Art_::Png && s.schritte.is_empty(); Ok(Blatt { inhalt: Inhalt::Bild(pdf::kodieren(b, s.guete, verlustfrei, w.jbig2)?), masse: None, text })
}
/// Seiten zu einem PDF; `None` heisst abgebrochen
pub fn pdf_daten(seiten: &[Seite], w: &Pdfwahl, l: &Lauf, u: &Um, stand: &(dyn Fn(usize) + Sync)) -> Result<Option<Vec<u8>>, String> { Ok(pdf_bauen(seiten, w, l, u, stand)?.map(|(d, ohne)| { if ohne > 0 { u.gegen.ohne_text(ohne) } d })) }
/// Dazu, auf wie vielen Seiten die Texterkennung nicht ging
fn pdf_bauen(seiten: &[Seite], w: &Pdfwahl, l: &Lauf, u: &Um, stand: &(dyn Fn(usize) + Sync)) -> Result<Option<(Vec<u8>, usize)>, String> {
    // PDF/A verbietet Verschlüsselung: Mit Passwort entsteht ein gewöhnliches PDF, wie es der Dialog sagt
    let mut p = pdf::Schreiber::neu(if w.schutz.an { pdf::Norm::Normal } else { w.norm }); let fertig = AtomicUsize::new(0); let ohne = AtomicUsize::new(0);
    // In Gruppen, damit nie viele grosse Bilder zugleich im Speicher liegen
    for g in seiten.chunks(8) { let v: Vec<Result<Blatt, String>> = g.par_iter().map(|s| { if u.ab() { return Err(String::new()) } let b = pdf_blatt(s, w, u, &ohne); stand(fertig.fetch_add(1, Ordering::Relaxed) + 1); b }).collect(); if u.ab() { return Ok(None) } for b in v { p.seite(b?)? } }
    let a = &w.angaben; p.fertig(&Angaben { titel: text(&a.titel, l), autor: text(&a.autor, l), thema: text(&a.thema, l), stichworte: text(&a.stichworte, l) }, &w.schutz).map(|d| Some((d, ohne.into_inner())))
}
fn name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn schreiben(p: &Path, d: &[u8]) -> Result<(), String> { if let Some(o) = p.parent() { std::fs::create_dir_all(o).map_err(|e| meldung(&e))? } ablage::dokument(p, d).map_err(|e| meldung(&e)) }
fn meldung(e: &std::io::Error) -> String { match e.kind() { std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => t("Sie dürfen an diesem Ort nicht speichern.").into(), std::io::ErrorKind::StorageFull => t("Auf dem Datenträger ist kein Platz mehr.").into(), _ => e.to_string() } }
/// Mit „Nochmals versuchen“ bei Fehlern
fn versuchen(u: &Um, mut f: impl FnMut() -> Result<bool, String>) -> Result<bool, String> { loop { match f() { Err(e) if !e.is_empty() => if !u.gegen.nochmal(&e) { return Err(e) }, Err(_) => return Ok(false), r => return r } } }
fn muster(ziel: &str, l: &Lauf, namen: &Namen, endung: &str) -> String { if namen.pfad(ziel, l).is_dir() { format!("{}/$(n).{endung}", ziel.trim_end_matches('/')) } else { ziel.into() } }

/// Speichert und liefert die geschriebenen Dateien; leer heisst abgebrochen
pub fn pdf(seiten: &[Seite], ziel: &str, w: &Pdfwahl, l: Lauf, u: &Um) -> Result<Vec<PathBuf>, String> {
    if seiten.is_empty() { return Ok(vec![]) } let ziel = muster(ziel, &l, u.namen, "pdf"); let gruppen: Vec<&[Seite]> = if w.einzeln { seiten.chunks(1).collect() } else { vec![seiten] }; let l = Lauf { zahl: Some(l.zahl.unwrap_or(1).max(gruppen.len())), ..l }; let namen: Vec<_> = (0..gruppen.len()).map(|i| u.namen.vergeben(&ziel, &Lauf { index: Some(l.index.unwrap_or(0) + i), ..l })).collect();
    let eins = gruppen.len() == 1; if eins && l.modus == Modus::Fragen && namen[0].pfad.is_file() && u.gegen.ueberschreiben(&namen[0].pfad, false) != Ueberschreiben::Ja { return Ok(vec![]) } let mut fertig = vec![]; let mut ohne = 0;
    for (i, (g, n)) in gruppen.iter().zip(&namen).enumerate() { let kurz = name(&n.pfad); u.gegen.stand(&kurz, if eins { 0 } else { i }, if eins { seiten.len() } else { gruppen.len() }); if !versuchen(u, || { let Some((d, leer)) = pdf_bauen(g, w, &l, u, &|n| if eins { u.gegen.stand(&kurz, n, seiten.len()) })? else { return Ok(false) }; schreiben(&n.pfad, &d)?; ohne += leer; Ok(true) })? { return Ok(vec![]) } fertig.push(n.pfad.clone()) } if ohne > 0 { u.gegen.ohne_text(ohne) } Ok(fertig)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum Format { Jpeg, Png, Tiff, Bmp }
fn format(p: &Path) -> Option<Format> { Some(match p.extension()?.to_str()?.to_lowercase().as_str() { "jpg" | "jpeg" | "jpe" | "jfif" => Format::Jpeg, "png" => Format::Png, "tif" | "tiff" => Format::Tiff, "bmp" | "dib" => Format::Bmp, _ => return None }) }
/// Anzahl Dateien, die entstehen
pub fn dateien(ziel: &Path, seiten: usize, w: &Bildwahl) -> usize { if format(ziel) == Some(Format::Tiff) && !w.tiff_einzeln { 1 } else { seiten } }
pub fn bilder(seiten: &[Seite], ziel: &str, w: &Bildwahl, l: Lauf, u: &Um) -> Result<Vec<PathBuf>, String> {
    if seiten.is_empty() { return Ok(vec![]) } let ziel = muster(ziel, &l, u.namen, "jpg"); let erst = u.namen.pfad(&ziel, &l); let f = format(&erst).ok_or_else(|| t("Diese Dateiendung ist kein bekanntes Bildformat.").to_owned())?; let n = dateien(&erst, seiten.len(), w); let l = Lauf { zahl: Some(l.zahl.unwrap_or(1).max(n)), ..l }; let namen: Vec<_> = (0..n).map(|i| u.namen.vergeben(&ziel, &Lauf { index: Some(l.index.unwrap_or(0) + i), ..l })).collect();
    if f == Format::Tiff && !w.tiff_einzeln { let p = &namen[0].pfad; if l.modus == Modus::Fragen && p.is_file() && u.gegen.ueberschreiben(p, false) != Ueberschreiben::Ja { return Ok(vec![]) } let kurz = name(p); return Ok(if versuchen(u, || { let k = AtomicUsize::new(0); let mut v = tiff::Schreiber::neu(seiten.len(), w.verdichtung); for g in seiten.chunks(8) { let r: Result<Vec<Bild>, String> = g.par_iter().map(|s| { if u.ab() { return Err(String::new()) } let b = s.bild(); u.gegen.stand(&kurz, k.fetch_add(1, Ordering::Relaxed) + 1, seiten.len()); b }).collect(); for b in r? { v.seite(&b)? } } schreiben(p, &v.fertig())?; Ok(true) })? { vec![p.clone()] } else { vec![] }) }
    let mut fertig = vec![]; for (i, (s, n)) in seiten.iter().zip(&namen).enumerate() {
        if u.ab() { return Ok(vec![]) } let p = &n.pfad; u.gegen.stand(&name(p), i, seiten.len()); if l.modus == Modus::Fragen && p.is_file() { match u.gegen.ueberschreiben(p, seiten.len() > 1) { Ueberschreiben::Auslassen => continue, Ueberschreiben::Abbrechen => return Ok(vec![]), Ueberschreiben::Ja => {} } }
        // Unbearbeitete JPEG werden nur neu berechnet, wenn sie kleiner werden sollen
        if !versuchen(u, || { let d = if f == Format::Jpeg && s.datei.art == Art_::Jpeg && s.schritte.is_empty() && w.guete >= s.guete { inhalt(s)? } else { let b = s.bild()?; match f { Format::Jpeg => b.jpeg(w.guete)?, Format::Png => b.png()?, Format::Bmp => b.bmp()?, Format::Tiff => tiff::schreiben(&[b], w.verdichtung)? } }; schreiben(p, &d)?; Ok(true) })? { return Ok(vec![]) } fertig.push(p.clone())
    } u.gegen.stand("", seiten.len(), seiten.len()); Ok(fertig)
}
/// Lässt sich in dieses Format speichern? Bei „Rechnung 12.2026“ ist „2026“ keine Endung
pub fn bekannt(p: &Path) -> bool { ist_pdf(p) || format(p).is_some() }
/// Hängt die Endung an, wenn keine bekannte da ist; bei einem Ordner entstehen darin nummerierte Dateien
pub fn mit_endung(ziel: &str, endung: &str) -> String { if Path::new(&crate::namen::umgebung(ziel)).is_dir() { format!("{}/$(n).{endung}", ziel.trim_end_matches('/')) } else if bekannt(Path::new(ziel)) { ziel.into() } else { format!("{}.{endung}", ziel.trim_end_matches('.')) } }
pub fn ist_pdf(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) }

/// Aufteilung mehrerer Scans auf Dateien; `None` = alles zusammen
pub fn trennen(scans: Vec<Vec<Seite>>, art: Option<Trennung>, je: usize) -> Vec<Vec<Seite>> { let v: Vec<Vec<Seite>> = match art { Some(Trennung::JeScan) => scans, Some(Trennung::JeSeite) => scans.iter().flat_map(|s| s.chunks(je.max(1)).map(|c| c.to_vec()).collect::<Vec<_>>()).collect(), Some(Trennung::Trennblatt) => { let mut v = vec![vec![]]; for s in scans.into_iter().flatten() { if s.trennblatt { v.push(vec![]) } else { v.last_mut().unwrap().push(s) } } v } None => vec![scans.into_iter().flatten().collect()] }; v.into_iter().filter(|s| !s.is_empty()).collect() }
/// Automatisch speichern; wahr, wenn alles gespeichert ist
pub fn selbst(seiten: &[Seite], s: &Selbst, pw: &Pdfwahl, bw: &Bildwahl, u: &Um) -> Result<bool, String> {
    let teile = trennen(vec![seiten.to_vec()], Some(s.trennung), 1); let mut l = Lauf { offen: true, zahl: Some(teile.len()), ..Lauf::neu(Modus::Nie) }; let mut gut = !teile.is_empty(); let mut erste = None; let mut anzahl = 0;
    for (i, teil) in teile.iter().enumerate() {
        l.index = Some(i); let (ziel, lauf) = if s.fragen { let v = u.namen.pfad(&s.pfad, &Lauf { zeit: l.zeit, ..Lauf::neu(Modus::Fragen) }); match u.gegen.ziel(&v) { Some(p) => { let p = p.display().to_string(); let z = mit_endung(&p, "pdf"); let m = if z == p { Modus::Bestaetigt } else { Modus::Fragen }; (z, Lauf { zeit: l.zeit, ..Lauf::neu(m) }) } None => { gut = false; continue } } } else { (s.pfad.clone(), l) };
        // Mehrere Teile behalten ihre Nummer auch dann, wenn ein Teil nur aus einer Seite besteht
        let p = if ist_pdf(&u.namen.pfad(&ziel, &lauf)) { pdf(teil, &ziel, pw, lauf, u)? } else { bilder(teil, &ziel, bw, lauf, u)? }; match p.first() { Some(p) => { anzahl += teil.len(); erste.get_or_insert(p.clone()); } None => gut = false }
    } if let Some(p) = erste { u.gegen.fertig(&p, anzahl) } Ok(gut)
}
#[cfg(test)]
mod tests {
    use super::*; use crate::{ablage::Zwischen, bild::tests::seite, speicher::{Sitzung, tests::SPERRE_}}; use std::sync::Mutex;
    struct Merker(Mutex<Vec<String>>, Ueberschreiben); impl Gegenueber for Merker { fn stand(&self, w: &str, n: usize, v: usize) { self.0.lock().unwrap().push(format!("{w} {n}/{v}")) } fn ueberschreiben(&self, p: &Path, _: bool) -> Ueberschreiben { self.0.lock().unwrap().push(format!("? {}", name(p))); self.1 } fn fertig(&self, p: &Path, n: usize) { self.0.lock().unwrap().push(format!("fertig {} {n}", name(p))) } }
    #[test] fn endungen() {
        for (n, gut) in [("a.pdf", true), ("a.PDF", true), ("a.jpg", true), ("$(YYYY).tif", true), ("Rechnung 12.2026", false), ("a", false), ("a.$(n)", false), ("a.docx", false)] { assert_eq!(bekannt(Path::new(n)), gut, "{n}") }
        assert_eq!(["/x/a.pdf", "/x/Rechnung 12.2026", "/x/a", "/x/a.", "/tmp/"].map(|n| mit_endung(n, "jpg")), ["/x/a.pdf", "/x/Rechnung 12.2026.jpg", "/x/a.jpg", "/x/a.jpg", "/tmp/$(n).jpg"]);
    }
    #[test] fn speichern() {
        let _e = SPERRE_.lock().unwrap(); let z = Zwischen::neu("test").unwrap(); let si = Sitzung::neu().unwrap(); let b = seite(200, 280).dpi(100., 100.); let j = b.jpeg(75).unwrap(); let mut s = vec![si.ablegen(&b, 75, true).unwrap(), si.jpeg(&j).unwrap(), si.ablegen(&b.clone().zu_sw(0), 75, false).unwrap()]; crate::umwandlung::hinzu(&mut s[0].schritte, crate::umwandlung::Schritt::Drehung(90.));
        let (namen, schlange, ab) = (Namen::default(), Schlange::default(), AtomicBool::new(false)); let g = Merker(Mutex::default(), Ueberschreiben::Ja); let u = Um { namen: &namen, schlange: &schlange, ab: &ab, gegen: &g }; let ziel = |n: &str| z.pfad().join(n).display().to_string(); let da = || { let mut v: Vec<_> = std::fs::read_dir(z.pfad()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }; let pw = Pdfwahl { jbig2: true, angaben: Angaben { titel: "T $(YYYY)".into(), ..Default::default() }, ..Default::default() }; let bw = Bildwahl { guete: 75, tiff_einzeln: false, verdichtung: Verdichtung::Automatisch }; let l = Lauf::neu(Modus::Bestaetigt);
        assert_eq!(pdf(&s, &ziel("a.pdf"), &pw, l, &u).unwrap().len(), 1); assert!(g.0.lock().unwrap().iter().any(|x| x == "a.pdf 3/3")); let d = std::fs::read(ziel("a.pdf")).unwrap(); let q = pdf::lesen::laden(&d, None).unwrap(); assert_eq!(q.get_pages().len(), 3); let pdf::lesen::Seite::Bild { quelle: pdf::lesen::Quelle::Jpeg(x), .. } = pdf::lesen::seite(&q, 1).unwrap().seite else { panic!() }; assert_eq!(x, j); assert!((pdf::lesen::seite(&q, 0).unwrap().zoll.0 - 2.8).abs() < 0.01);
        pdf(&s, &ziel("e.pdf"), &Pdfwahl { einzeln: true, ..pw.clone() }, l, &u).unwrap(); bilder(&s, &ziel("b.jpg"), &bw, l, &u).unwrap(); bilder(&s, &ziel("c.tif"), &bw, l, &u).unwrap(); bilder(&s[..1], &ziel("d$(nn).png"), &bw, l, &u).unwrap(); assert_eq!(da(), ["a.pdf", "b.1.jpg", "b.2.jpg", "b.3.jpg", "c.tif", "d01.png", "e.1.pdf", "e.2.pdf", "e.3.pdf"]); assert_eq!(std::fs::read(ziel("b.2.jpg")).unwrap(), j); assert_eq!(tiff::lesen(&std::fs::read(ziel("c.tif")).unwrap()).unwrap().len(), 3); assert!(bilder(&s, &ziel("x.docx"), &bw, l, &u).is_err());
        let fragen = Lauf::neu(Modus::Fragen); let nein = Merker(Mutex::default(), Ueberschreiben::Auslassen); let un = Um { gegen: &nein, ..u }; assert!(pdf(&s, &ziel("a.pdf"), &pw, fragen, &un).unwrap().is_empty()); assert_eq!(bilder(&s, &ziel("b.jpg"), &bw, fragen, &un).unwrap().len(), 3, "weitergezählt"); assert!(bilder(&s[..1], &ziel("c.tif"), &bw, fragen, &un).unwrap().is_empty());
        let o = z.pfad().join("auto"); let ziel = o.join("s.pdf").display().to_string(); let sel = Selbst { pfad: ziel, trennung: Trennung::Trennblatt, ..Default::default() }; s[1].trennblatt = true; assert!(selbst(&s, &sel, &pw, &bw, &u).unwrap()); let v = |o: &Path| { let mut v: Vec<_> = std::fs::read_dir(o).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }; assert_eq!(v(&o), ["s.1.pdf", "s.2.pdf"]); selbst(&s, &Selbst { trennung: Trennung::JeScan, ..sel }, &pw, &bw, &u).unwrap(); assert_eq!(v(&o).len(), 3); assert!(g.0.lock().unwrap().iter().any(|x| x == "fertig s.3.pdf 3"), "{:?}", g.0);
        ab.store(true, Ordering::Relaxed); assert!(pdf(&s, "/x/y.pdf", &pw, l, &u).unwrap().is_empty()); si.schliessen(false)
    }
}
