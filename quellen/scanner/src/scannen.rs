// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Scannen mit Nachbearbeitung (ScanController und RemotePostProcessor aus NAPS2)
use crate::{bild::Bild, erkennen, escl::{self, Regel}, profil::*, sane, umwandlung::{Schritt, alle, hinzu, ausschnitt}}; use std::sync::{atomic::AtomicBool, Arc};

/// Eine fertige Seite: das Bild, wie es gespeichert wird, und die umkehrbaren Schritte dazu
#[derive(Debug)] pub struct Blatt { pub bild: Bild, pub schritte: Vec<Schritt>, pub trennblatt: bool }
#[derive(Debug)] pub enum Meldung { /** Seite beginnt, ab 1 */ Seite(usize), Anteil(f32), Blatt(Box<Blatt>), /** leere Seite ausgelassen */ Leer, Geraet(Geraet) }

pub fn geraete(t: Treiber, r: Regel, ab: &AtomicBool, fund: impl FnMut(Geraet)) -> Result<(), Fehler> { match t { Treiber::Sane => sane::geraete(ab, fund), Treiber::Escl => { escl::geraete(ab, r, fund); Ok(()) } } }
pub fn faehig(g: &Geraet, r: Regel, ab: &Arc<AtomicBool>) -> Result<Faehig, Fehler> { match g.treiber { Treiber::Sane => sane::faehig(g, ab), Treiber::Escl => escl::faehig(g, r, ab) } }

/// `trennblaetter`: nach „PATCHT“ suchen; `zusatz`: Umwandlung nur für diesen Lauf
pub fn scannen(p: &Profil, trennblaetter: bool, r: Regel, ab: &Arc<AtomicBool>, melden: &mut dyn FnMut(Meldung)) -> Result<(), Fehler> {
    let g = p.geraet.as_ref().ok_or(Fehler::KeinGeraet)?; crate::protokoll::schritt(&format!("Scan {:?} {} {:?} {:?} {} dpi {:?}", g.treiber, g.id, p.quelle, p.tiefe, p.dpi, p.papier.masse())); let mut nr = 0; let trenn = trennblaetter || p.selbst_an && p.selbst.trennung == Trennung::Trennblatt;
    let mut m = |e: Ereignis| match e { Ereignis::Seite => melden(Meldung::Seite(nr + 1)), Ereignis::Anteil(x) => melden(Meldung::Anteil(x)), Ereignis::Geraet(g) => melden(Meldung::Geraet(g)), Ereignis::Bild(b) => { nr += 1; melden(match nachbearbeiten(b, p, nr, trenn) { Some(b) => Meldung::Blatt(Box::new(b)), None => Meldung::Leer }) } };
    match g.treiber { Treiber::Sane => sane::scannen(sane::Scan { geraet: g.id.clone(), name: g.name.clone(), quelle: p.quelle, tiefe: p.tiefe, dpi: p.dpi, mm: p.papier.masse().mm(), lage: p.lage, extra: p.extra.clone() }, ab, &mut m), Treiber::Escl => escl::scannen(p, r, ab, &mut m) }
}

pub fn nachbearbeiten(mut b: Bild, p: &Profil, nr: usize, trenn: bool) -> Option<Blatt> {
    if p.tiefe == Tiefe::Sw && !b.sw { b = b.zu_sw(-p.helligkeit) }
    if (p.strecken || p.beschneiden) && b.dpi.0 > 0. && b.dpi.1 > 0. {
        let (x, y) = (b.b as f64 / b.dpi.0 as f64, b.h as f64 / b.dpi.1 as f64); let (mut pb, mut ph) = p.papier.masse().zoll(); if (pb > ph) != (x > y) { std::mem::swap(&mut pb, &mut ph) }
        if p.beschneiden { let weg = |ist: f64, soll: f64, d: f32| ((ist - soll) * d as f64).max(0.) as usize; let (nb, nh) = (b.b - weg(x, pb, b.dpi.0).min(b.b - 1), b.h - weg(y, ph, b.dpi.1).min(b.h - 1)); if (nb, nh) != (b.b, b.h) { b = ausschnitt(&b, 0, 0, nb, nh) } } else { b.dpi = ((b.b as f64 / pb) as f32, (b.h as f64 / ph) as f32) }
    }
    if p.skala > 1 { b = b.faktor(1. / p.skala as f64) } if p.leere_weg && erkennen::leer(&b, p.leer_weiss, p.leer_deckung) { return None }
    let mut s = vec![]; hinzu(&mut s, Schritt::Helligkeit(p.helligkeit)); hinzu(&mut s, Schritt::Kontrast(p.kontrast)); if p.quelle == Quelle::Beidseitig && p.rueck_drehen && nr.is_multiple_of(2) { hinzu(&mut s, Schritt::Drehung(180.)) } if p.drehen != 0 { hinzu(&mut s, Schritt::Drehung(p.drehen as f64)) } if p.gerade { hinzu(&mut s, erkennen::geraderichten(&b)) }
    if p.zuschneiden { let z = erkennen::auto_zuschnitt(&alle(b.clone(), &s)); hinzu(&mut s, z) } if p.korrektur { hinzu(&mut s, Schritt::Korrektur(crate::umwandlung::Korrektur::Dokument)) } let trennblatt = trenn && erkennen::trennblatt(&alle(b.clone(), &s)); Some(Blatt { bild: b, schritte: s, trennblatt })
}

#[cfg(test)]
mod tests {
    use super::*; use crate::bild::tests::seite;
    #[test] fn nachbearbeitung() {
        let b = seite(850, 1100).dpi(100., 100.); let p = Profil { papier: Papier::A5, beschneiden: true, helligkeit: 100, drehen: 90, ..Default::default() }; let r = nachbearbeiten(b.clone(), &p, 1, false).unwrap(); assert_eq!((r.bild.b, r.bild.h), (583, 827)); assert_eq!(r.schritte.len(), 2);
        let r = nachbearbeiten(b.clone(), &Profil { papier: Papier::A5, strecken: true, skala: 2, ..Default::default() }, 1, false).unwrap(); assert_eq!((r.bild.b, r.bild.h), (425, 550)); assert!(r.schritte.is_empty()); assert!((r.bild.b as f32 / r.bild.dpi.0 - 5.8268).abs() < 0.02, "{:?}", r.bild.dpi);
        let weiss = Bild { px: vec![255; 300 * 400 * 3], ..Bild::neu(300, 400, 3) }; let p = Profil { leere_weg: true, tiefe: Tiefe::Sw, quelle: Quelle::Beidseitig, rueck_drehen: true, ..Default::default() }; assert!(nachbearbeiten(weiss, &p, 1, false).is_none()); let r = nachbearbeiten(b.clone(), &p, 2, false).unwrap(); assert!(r.bild.sw); assert_eq!(r.schritte, [Schritt::Drehung(180.)]); assert!(nachbearbeiten(b, &p, 3, false).unwrap().schritte.is_empty());
        assert!(nachbearbeiten(erkennen::tests::trennseite(1000, 1400), &Profil::default(), 1, true).unwrap().trennblatt);
    }
}
