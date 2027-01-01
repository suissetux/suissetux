// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbole auf dem Desktop zeichnen, dazu das Feld zum Umbenennen und das Bild beim Ziehen
use crate::{ansicht::RAND, baukasten::{Farben, Maler}, zustand::Zustand};
use kern::schreibtisch::{Art, Eintrag};
use malen::{Farbe, Leinwand, Pixmap, Rechteck, Stil};

pub const NAME: (f32, f32) = (240.0, 40.0);
const WEISS: Farbe = Farbe { r: 255, g: 255, b: 255, a: 1.0 }; const DUNKEL: Farbe = Farbe { r: 26, g: 27, b: 33, a: 1.0 };
/// Helligkeit des Hintergrunds unter der Beschriftung, damit die Schrift auf jedem Bild lesbar bleibt
fn hell(b: &Pixmap, r: Rechteck, s: f32) -> bool {
    let (w, h) = (b.width() as i32, b.height() as i32); let (mut summe, mut n) = (0u32, 0u32);
    for i in 0..8 { for j in 0..4 { let x = ((r.x + r.b * (i as f32 + 0.5) / 8.0) * s) as i32; let y = ((r.y + r.h * (j as f32 + 0.5) / 4.0) * s) as i32; if let Some(p) = b.pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32) { summe += (p.red() as u32 * 54 + p.green() as u32 * 183 + p.blue() as u32 * 19) / 256; n += 1 } } } summe >= n * 140
}
fn symbol(l: &mut Leinwand, z: &Zustand, e: &Eintrag, x: f32, y: f32, g: f32, deck: f32) {
    if let Some(v) = z.bilder.get(&format!("tisch:{}", e.id)) { let (b, h) = (v.width() as f32, v.height() as f32); let m = g / b.max(h); let r = Rechteck::neu(x + (g - b * m) / 2.0, y + (g - h * m) / 2.0, b * m, h * m); l.ebene(deck, 1.0, (0.0, 0.0), |l| { l.schatten(r, 4.0, 1.0, 4.0, DUNKEL.deck(0.28)); l.foto(v, r, 4.0) }) }
    else { let n = if e.art == Art::Papierkorb && z.tisch.voll { "user-trash-full" } else { &e.symbol }; if !l.symbol_deck(n, x, y, g, deck) { l.symbol_deck(if e.art == Art::Ordner { ":files" } else { ":note" }, x, y, g, deck); } }
    if e.verknuepft { l.kreis(x + 9.0, y + g - 8.0, 9.0, WEISS); l.strich("M9 6h9v9M18 6L7 17", x + 3.0, y + g - 14.0, 12.0, 2.6, DUNKEL) }
}
/// Zeichnet alle Einträge, die den Streifen `y0`..`y1` berühren; `bild` ist der Hintergrund
pub fn zeichnen(l: &mut Leinwand, f: Farben, z: &Zustand, bild: &Pixmap, y0: f32, y1: f32) {
    let t = &z.tisch; if t.blass { return } let r = &t.raster; let s = l.s;
    for (e, p) in t.eintraege.iter().zip(&t.plaetze) {
        let (x, y) = r.ecke(*p); if y > y1 || y + r.h < y0 { continue } let gewaehlt = t.wahl.contains(&e.id); let k = Rechteck::neu(x + 2.0, y + 2.0, r.b - 4.0, r.h - 4.0);
        if t.ziel.as_deref() == Some(&e.id) { l.rund(k, 8.0, f.akzent.deck(0.28)); l.rahmen(k, 8.0, 2.0, f.akzent) } else if gewaehlt { l.rund(k, 8.0, f.akzent.deck(0.24)); l.rahmen(k, 8.0, 1.0, f.akzent.deck(0.55)) } else if t.maus.as_deref() == Some(&e.id) { l.rund(k, 8.0, f.akzent.deck(0.11)) }
        let deck = if t.schnitt.contains(&e.pfad) || t.zieht && gewaehlt { 0.45 } else { 1.0 }; symbol(l, z, e, x + (r.b - r.bild) / 2.0, y + 9.0, r.bild, deck);
        let feld = Rechteck::neu(x + 6.0, y + r.bild + 14.0, r.b - 12.0, 34.0 * r.schrift); let (schrift, grund) = if hell(bild, feld, s) { (DUNKEL, None) } else { (WEISS, Some(Farbe { r: 0, g: 0, b: 0, a: 0.55 })) };
        let st = Stil { zeilenhoehe: 1.28, ..Stil::neu(13.0 * r.schrift, 500, schrift).mitte() }; let n = if e.art == Art::Datei && e.endung() == "desktop" { e.name.trim_end_matches(".desktop") } else { &e.name };
        if let Some(c) = grund { for (dx, dy) in [(0.0, 1.0), (0.8, 0.4), (-0.8, 0.4)] { l.absatz(n, feld.x + feld.b / 2.0 + dx, feld.y + dy, feld.b, 2, &Stil { farbe: c.deck(0.6), ..st }); } } l.absatz(n, feld.x + feld.b / 2.0, feld.y, feld.b, 2, &st);
    }
    // Eine App aus dem Startmenü schwebt über dem Platz, an dem sie landet
    if let Some(q) = &z.start.zug && let crate::zustand::Ziel::Tisch(p) = q.ziel { let (x, y) = r.ecke(p); if y <= y1 && y + r.h >= y0 { let k = Rechteck::neu(x + 2.0, y + 2.0, r.b - 4.0, r.h - 4.0); l.rund(k, 8.0, f.akzent.deck(0.24)); l.rahmen(k, 8.0, 2.0, f.akzent); l.symbol_deck(&q.symbol, x + (r.b - r.bild) / 2.0, y + 9.0, r.bild, 0.8); } }
    if let Some(b) = t.band { let r = b; l.rund(r, 3.0, f.akzent.deck(0.16)); l.rahmen(r, 3.0, 1.0, f.akzent.deck(0.8)) }
}
/// Feld zum Umbenennen, genau über der Beschriftung
pub fn name(m: &mut Maler, z: &Zustand) { let r = Rechteck::neu(RAND, RAND, NAME.0, NAME.1); m.karten.push(r); m.l.schatten(r, 8.0, 3.0, 14.0, DUNKEL.deck(0.3)); m.feld(r, &z.tisch.feld, "", ""); if z.tisch.fehler { m.l.rahmen(r, 8.0, 2.0, m.f.rot) } }
/// Bild unter der Maus beim Ziehen: bis zu drei Symbole und die Anzahl
pub fn ziehbild(l: &mut Leinwand, z: &Zustand, f: Farben) {
    l.leeren(); let v: Vec<&Eintrag> = z.tisch.eintraege.iter().filter(|e| z.tisch.wahl.contains(&e.id)).collect(); for (i, e) in v.iter().take(3).enumerate().rev() { symbol(l, z, e, 4.0 + i as f32 * 7.0, 4.0 + i as f32 * 5.0, 52.0, 0.92 - 0.2 * i as f32) }
    if v.len() > 1 { let t = v.len().to_string(); let st = Stil::neu(12.0, 600, f.auf).mitte(); let b = (l.mittel.textbreite(&t, &st) + 12.0).max(20.0); l.rund(Rechteck::neu(74.0 - b, 0.0, b, 20.0), 10.0, f.akzent); l.text(&t, 74.0 - b / 2.0, 10.0, &st); }
}
