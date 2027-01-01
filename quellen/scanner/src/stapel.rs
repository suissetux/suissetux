// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Ein Scan mit Ablegen und automatischem Speichern (ScanPerformer), und mehrere hintereinander (BatchScanPerformer aus NAPS2)
use crate::{ausgabe::{self, Bildwahl, Pdfwahl, Um}, konfig::{Konfig, Stapelart, Stapelziel}, namen::{Lauf, Modus}, profil::{Fehler, Geraet, Profil, Trennung}, scannen::{self, Meldung}, speicher::{Seite, Sitzung}}; use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};
#[derive(Debug)] pub enum Vorgang { Seite(usize), Anteil(f32), Neu(Seite), /** diese Seiten sind schon gespeichert */ Gespeichert(Vec<Seite>), Geraet(Geraet) }
#[derive(Clone, Copy, Default)] pub struct Wie { pub selbst: bool, pub trennblaetter: bool }

/// Liefert die Anzahl Seiten und den Fehler, mit dem der Scan endete
pub fn scannen(p: &Profil, w: Wie, k: &Konfig, si: &Sitzung, ab: &Arc<AtomicBool>, u: &Um, melden: &mut dyn FnMut(Vorgang)) -> (usize, Option<Fehler>) {
    let selbst = w.selbst && p.selbst_an && !p.selbst.pfad.is_empty(); let halten = selbst && p.selbst.leeren; let mut v = vec![]; let mut schlecht = None; let mut selber = false; let mut n = 0;
    let r = scannen::scannen(p, w.trennblaetter, k.escl, ab, &mut |m| match m { Meldung::Seite(s) => melden(Vorgang::Seite(s)), Meldung::Anteil(x) => melden(Vorgang::Anteil(x)), Meldung::Geraet(g) => melden(Vorgang::Geraet(g)), Meldung::Leer => {}, Meldung::Blatt(b) => match si.blatt(*b, p.guete, p.max_guete) { Ok(s) => { n += 1; if selbst { v.push(s.clone()) } if !halten { melden(Vorgang::Neu(s)) } } Err(e) => { schlecht = Some(e); selber |= !ab.swap(true, Ordering::Relaxed) } } });
    // Nur angehalten, nicht abgebrochen: Sonst bliebe der Fehler stumm und die guten Seiten blieben ungespeichert
    if selber { ab.store(false, Ordering::Relaxed) } let mut fehler = r.err().or(schlecht.map(Fehler::Anders));
    if selbst && !v.is_empty() { let gut = ausgabe::selbst(&v, &p.selbst, &Pdfwahl::aus(k), &Bildwahl::aus(k), &Um { ab: &AtomicBool::new(false), ..*u }); match gut { Ok(true) => if !halten { melden(Vorgang::Gespeichert(v)) }, r => { if halten { for s in v { melden(Vorgang::Neu(s)) } } if let Err(e) = r { fehler.get_or_insert(Fehler::Anders(e)); } } } } (n, fehler)
}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Stand { /** auf Scan n */ Warten(usize), Seite(usize), /** Seite, Scan */ SeiteVon(usize, usize), Speichern }
/// Fehler beim Scannen beendet den Stapel, das schon Gescannte wird trotzdem ausgegeben. Was sich nicht speichern liess oder beim Abbrechen noch offen war, kommt in die Liste: Kein gescanntes Blatt geht verloren
pub fn stapel(p: &Profil, k: &Konfig, si: &Sitzung, ab: &Arc<AtomicBool>, u: &Um, stand: &dyn Fn(Stand), laden: &mut dyn FnMut(Seite)) -> Result<(), Fehler> {
    let s = &k.stapel; let teile = s.ziel == Stapelziel::MehrereDateien; let w = Wie { selbst: s.ziel == Stapelziel::Laden, trennblaetter: teile && s.trennung == Trennung::Trennblatt }; let mut scans: Vec<Vec<Seite>> = vec![]; let mut fehler = None; let weg = || ab.load(Ordering::Relaxed);
    let zahl = match s.art { Stapelart::Einmal => 1, Stapelart::MitPause => s.zahl.max(1), Stapelart::MitFrage => usize::MAX };
    for i in 0..zahl {
        if s.art != Stapelart::Einmal { stand(Stand::Warten(i + 1)) } if i > 0 { match s.art { Stapelart::MitPause => { let bis = Instant::now() + Duration::from_secs_f64(s.pause.clamp(0., 86_400.)); while Instant::now() < bis && !weg() { std::thread::sleep(Duration::from_millis(50)) } } _ => if !u.gegen.weiter(i + 1) { break } } } if weg() { break }
        let mut v = vec![]; let mut n = 1; let zeigen = |n| stand(if s.art == Stapelart::Einmal { Stand::Seite(n) } else { Stand::SeiteVon(n, i + 1) }); zeigen(1); let (gescannt, f) = scannen(p, w, k, si, ab, u, &mut |x| if let Vorgang::Neu(s) = x { v.push(s); n += 1; zeigen(n) }); scans.push(v); if f.is_some() { fehler = f; break } if gescannt == 0 { break }
    }
    if weg() { scans.into_iter().flatten().for_each(laden); return Ok(()) } if scans.iter().any(|s| !s.is_empty()) { stand(Stand::Speichern) }
    let r = match s.ziel { Stapelziel::Laden => { scans.into_iter().flatten().for_each(laden); Ok(()) } Stapelziel::EineDatei => sichern(ausgabe::trennen(scans, None, 1), k, u, laden), Stapelziel::MehrereDateien => sichern(ausgabe::trennen(scans, Some(s.trennung), 1), k, u, laden) }; match fehler { Some(f) => Err(f), None => r.map_err(Fehler::Anders) }
}
fn sichern(teile: Vec<Vec<Seite>>, k: &Konfig, u: &Um, laden: &mut dyn FnMut(Seite)) -> Result<(), String> {
    let l = Lauf { zahl: Some(teile.len()), ..Lauf::neu(Modus::Nie) }; let ziel = &k.stapel.pfad; let pdf = ausgabe::ist_pdf(&PathBuf::from(ziel)); let mut anzahl = 0; let mut erste = None; let mut fehler = None;
    for (i, t) in teile.into_iter().enumerate() {
        if fehler.is_some() { t.into_iter().for_each(&mut *laden); continue } let l = Lauf { index: Some(i), ..l };
        let p = if pdf { ausgabe::pdf(&t, ziel, &Pdfwahl { einzeln: false, ..Pdfwahl::aus(k) }, l, u) } else { ausgabe::bilder(&t, ziel, &Bildwahl::aus(k), l, u) };
        // Eine leere Antwort heisst abgebrochen
        match p { Ok(p) if !p.is_empty() => { anzahl += t.len(); erste = erste.or(p.into_iter().next()) } r => { fehler = Some(r.err().unwrap_or_default()); t.into_iter().for_each(&mut *laden) } }
    }
    if let Some(p) = erste { u.gegen.fertig(&p, anzahl) } match fehler { Some(f) if !f.is_empty() => Err(f), _ => Ok(()) }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::{ablage::Zwischen, ausgabe::{Gegenueber, Still}, bild::tests::seite, namen::Namen, ocr::Schlange, speicher::tests::SPERRE_};
    /// Nichts Gescanntes geht verloren, wenn das Speichern scheitert
    #[test] fn nicht_gespeichertes_kommt_zurueck() {
        let _e = SPERRE_.lock().unwrap(); let z = Zwischen::neu("test").unwrap(); let si = Sitzung::neu().unwrap(); let s = |i: usize| si.ablegen(&seite(100 + i, 140).dpi(100., 100.), 75, true).unwrap(); let teile = || vec![vec![s(0), s(1)], vec![s(2)]]; let (namen, schlange, ab) = (Namen::default(), Schlange::default(), AtomicBool::new(false)); struct G; impl Gegenueber for G {} let u = Um { namen: &namen, schlange: &schlange, ab: &ab, gegen: &G }; let mut k = Konfig::default(); let mut da = vec![];
        k.stapel.pfad = z.pfad().join("gut.pdf").display().to_string(); sichern(teile(), &k, &u, &mut |s| da.push(s)).unwrap(); assert!(da.is_empty()); assert_eq!(std::fs::read_dir(z.pfad()).unwrap().count(), 2);
        // Eine Datei steht dort, wo ein Ordner sein müsste
        std::fs::write(z.pfad().join("x"), "").unwrap(); k.stapel.pfad = z.pfad().join("x/a.pdf").display().to_string(); assert!(sichern(teile(), &k, &Um { gegen: &Still, ..u }, &mut |s| da.push(s)).is_err()); assert_eq!(da.len(), 3); da.clear();
        // Abgebrochen
        ab.store(true, Ordering::Relaxed); k.stapel.pfad = z.pfad().join("ab.pdf").display().to_string(); sichern(teile(), &k, &u, &mut |s| da.push(s)).unwrap(); assert_eq!(da.len(), 3); da.clear(); si.schliessen(false)
    }
}
