// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeichenschritte als Liste. Eine Fläche wird so nicht mehr bei jeder Kleinigkeit ganz neu gemalt: Zwei Listen werden verglichen,
//! und nur Kacheln, in denen sich etwas geändert hat, entstehen neu – auf mehreren Kernen gleichzeitig.
use crate::{Farbe, Rechteck, farbig, rundpfad, schrift::Fertig};
use std::{hash::{DefaultHasher, Hash, Hasher}, sync::{Arc, atomic::{AtomicUsize, Ordering}}};
use tiny_skia::*;

/// Bereich in ganzen Bildpunkten, Ende ausgeschlossen
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Feld { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }
impl Feld {
    pub const ALLES: Feld = Feld { x0: i32::MIN / 4, y0: i32::MIN / 4, x1: i32::MAX / 4, y1: i32::MAX / 4 };
    pub const fn neu(x0: i32, y0: i32, x1: i32, y1: i32) -> Self { Self { x0, y0, x1, y1 } }
    pub fn um(r: Rechteck) -> Self { let g = |v: f32| v.clamp(-1e6, 1e6); Self::neu(g(r.x).floor() as i32, g(r.y).floor() as i32, g(r.x + r.b).ceil() as i32, g(r.y + r.h).ceil() as i32) }
    pub fn weiter(self, n: i32) -> Self { Self::neu(self.x0 - n, self.y0 - n, self.x1 + n, self.y1 + n) }
    pub fn schnitt(self, o: Self) -> Self { Self::neu(self.x0.max(o.x0), self.y0.max(o.y0), self.x1.min(o.x1), self.y1.min(o.y1)) }
    pub fn huelle(self, o: Self) -> Self { if self.leer() { o } else if o.leer() { self } else { Self::neu(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1)) } }
    pub fn leer(self) -> bool { self.x1 <= self.x0 || self.y1 <= self.y0 }
    pub fn b(self) -> i32 { self.x1 - self.x0 }
    pub fn h(self) -> i32 { self.y1 - self.y0 }
    pub fn punkte(self) -> i64 { if self.leer() { 0 } else { self.b() as i64 * self.h() as i64 } }
    fn umfasst(self, o: Self) -> bool { self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1 }
}
#[derive(Clone)]
pub(crate) enum Art {
    Fuellen(Farbe), Rund { q: Rechteck, r: f32, f: Farbe }, Verlauf { q: Rechteck, r: f32, oben: Farbe, unten: Farbe }, Rahmen { q: Rechteck, r: f32, d: f32, f: Farbe }, /// Scheibe: ersetzt, was darunter liegt (sonst schiene der Schatten durch); Lichtkante von oben links nach unten rechts
    Glas { q: Rechteck, r: f32, f: Farbe }, Kante { q: Rechteck, r: f32, d: f32, f: [Farbe; 3] }, Kreis { x: f32, y: f32, r: f32, f: Farbe },
    Bild { b: Arc<Pixmap>, x: i32, y: i32, deck: f32 }, Skaliert { b: Arc<Pixmap>, m: f32, x: f32, y: f32, deck: f32 }, Foto { b: Arc<Pixmap>, q: Rechteck, r: f32 },
    Text { t: Arc<Fertig>, x: i32, y: i32, f: Farbe }, Ebene { plan: Vec<Schritt>, deck: f32, skala: f32, x: f32, y: f32 },
}
/// Ein Zeichenschritt mit seinem Platz (`voll` ohne, `sicht` mit Beschnitt)
#[derive(Clone)]
pub struct Schritt { pub(crate) art: Art, voll: Feld, sicht: Feld, marke: u64 }
fn zahlen(h: &mut DefaultHasher, v: &[f32]) { for z in v { z.to_bits().hash(h) } }
fn farbe(h: &mut DefaultHasher, f: &Farbe) { (f.r, f.g, f.b, f.a.to_bits()).hash(h) }
fn eck(h: &mut DefaultHasher, q: &Rechteck) { zahlen(h, &[q.x, q.y, q.b, q.h]) }
impl Schritt {
    pub(crate) fn neu(art: Art, schnitt: Feld) -> Option<Self> {
        let voll = match &art {
            Art::Fuellen(_) => Feld::ALLES, Art::Rund { q, .. } | Art::Verlauf { q, .. } | Art::Rahmen { q, .. } | Art::Glas { q, .. } | Art::Kante { q, .. } | Art::Foto { q, .. } => Feld::um(*q),
            Art::Kreis { x, y, r, .. } => Feld::um(Rechteck::neu(x - r, y - r, 2.0 * r, 2.0 * r)).weiter(1),
            Art::Bild { b, x, y, .. } => Feld::neu(*x, *y, x + b.width() as i32, y + b.height() as i32),
            Art::Skaliert { b, m, x, y, .. } => Feld::um(Rechteck::neu(*x, *y, b.width() as f32 * m, b.height() as f32 * m)).weiter(1),
            Art::Text { t, x, y, .. } => Feld::neu(t.feld.x0 + x, t.feld.y0 + y, t.feld.x1 + x, t.feld.y1 + y),
            Art::Ebene { plan, skala, x, y, .. } => { let v = plan.iter().fold(Feld::neu(0, 0, 0, 0), |a, p| a.huelle(p.sicht)); if v.leer() { return None } let k = |w: i32, m: f32| m + (w as f32 - m) * skala; Feld::um(Rechteck::neu(k(v.x0, *x), k(v.y0, *y), v.b() as f32 * skala, v.h() as f32 * skala)).weiter(1) }
        };
        let sicht = voll.schnitt(schnitt); if sicht.leer() { return None }
        let mut h = DefaultHasher::new(); std::mem::discriminant(&art).hash(&mut h); sicht.hash(&mut h);
        match &art {
            Art::Fuellen(f) => farbe(&mut h, f), Art::Rund { q, r, f } | Art::Glas { q, r, f } => { eck(&mut h, q); zahlen(&mut h, &[*r]); farbe(&mut h, f) } Art::Kante { q, r, d, f } => { eck(&mut h, q); zahlen(&mut h, &[*r, *d]); for f in f { farbe(&mut h, f) } } Art::Verlauf { q, r, oben, unten } => { eck(&mut h, q); zahlen(&mut h, &[*r]); farbe(&mut h, oben); farbe(&mut h, unten) }
            Art::Rahmen { q, r, d, f } => { eck(&mut h, q); zahlen(&mut h, &[*r, *d]); farbe(&mut h, f) } Art::Kreis { x, y, r, f } => { zahlen(&mut h, &[*x, *y, *r]); farbe(&mut h, f) }
            // Die Liste hält das Bild fest, darum kann seine Adresse nicht neu vergeben werden, solange man vergleicht
            Art::Bild { b, x, y, deck } => { (Arc::as_ptr(b) as usize, x, y).hash(&mut h); zahlen(&mut h, &[*deck]) } Art::Skaliert { b, m, x, y, deck } => { (Arc::as_ptr(b) as usize).hash(&mut h); zahlen(&mut h, &[*m, *x, *y, *deck]) } Art::Foto { b, q, r } => { (Arc::as_ptr(b) as usize).hash(&mut h); eck(&mut h, q); zahlen(&mut h, &[*r]) }
            Art::Text { t, x, y, f } => { (Arc::as_ptr(t) as usize, x, y).hash(&mut h); farbe(&mut h, f) } Art::Ebene { plan, deck, skala, x, y } => { zahlen(&mut h, &[*deck, *skala, *x, *y]); for p in plan { p.marke.hash(&mut h) } }
        }
        Some(Self { art, voll, sicht, marke: h.finish() })
    }
    /// Deckt dieser Schritt die Kachel ganz und undurchsichtig zu? Dann ist alles darunter unnötig (vor allem die teuren Schatten).
    fn deckt(&self, k: Feld) -> bool {
        self.sicht.umfasst(k) && match &self.art { Art::Fuellen(f) => f.a >= 1.0, Art::Rund { q, r, .. } | Art::Glas { q, r, .. } => (match &self.art { Art::Rund { f, .. } => f.a >= 1.0, _ => true }) && { let i = r.ceil() as i32; let v = Feld::neu(q.x.ceil() as i32, q.y.ceil() as i32, (q.x + q.b).floor() as i32, (q.y + q.h).floor() as i32); Feld { x0: v.x0 + i, x1: v.x1 - i, ..v }.umfasst(k) || Feld { y0: v.y0 + i, y1: v.y1 - i, ..v }.umfasst(k) }, _ => false }
    }
    /// Auf eine Kachel malen, deren linke obere Ecke bei `k` liegt
    pub(crate) fn malen(&self, pm: &mut PixmapMut, k: Feld) {
        let kachel = Feld { x1: k.x0 + pm.width() as i32, y1: k.y0 + pm.height() as i32, ..k }; let r = self.sicht.schnitt(kachel); if r.leer() { return }
        if self.voll.schnitt(kachel) == r { return self.direkt(pm, k.x0, k.y0) }
        // Am Rand eines Ausschnitts: zuerst auf ein eigenes kleines Bild
        let Some(mut p) = Pixmap::new(r.b() as u32, r.h() as u32) else { return }; self.direkt(&mut p.as_mut(), r.x0, r.y0); pm.draw_pixmap(r.x0 - k.x0, r.y0 - k.y0, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    fn direkt(&self, pm: &mut PixmapMut, x0: i32, y0: i32) {
        let (dx, dy) = (-x0 as f32, -y0 as f32); let weg = Transform::from_translate(dx, dy);
        match &self.art {
            Art::Fuellen(f) => pm.fill(f.skia()),
            // Schmale Kanten und grosse Flächen gehen ohne Pfad schneller
            Art::Rund { q, r, f } => if let Some(p) = rundpfad(Rechteck { x: q.x + dx, y: q.y + dy, ..*q }, *r) { pm.fill_path(&p, &farbig(*f), FillRule::Winding, Transform::identity(), None); },
            Art::Glas { q, r, f } => if let Some(p) = rundpfad(Rechteck { x: q.x + dx, y: q.y + dy, ..*q }, *r) { pm.fill_path(&p, &Paint { blend_mode: BlendMode::Source, ..farbig(*f) }, FillRule::Winding, Transform::identity(), None); },
            Art::Kante { q, r, d, f } => { let q = Rechteck { x: q.x + dx, y: q.y + dy, ..*q }; let (a, b) = (Point::from_xy(q.x, q.y), Point::from_xy(q.x + q.b, q.y + q.h)); if let (Some(p), Some(v)) = (rundpfad(q.innen(d / 2.0), (r - d / 2.0).max(0.0)), LinearGradient::new(a, b, vec![GradientStop::new(0.0, f[0].skia()), GradientStop::new(0.45, f[1].skia()), GradientStop::new(1.0, f[2].skia())], SpreadMode::Pad, Transform::identity())) { pm.stroke_path(&p, &Paint { shader: v, anti_alias: true, ..Default::default() }, &Stroke { width: *d, ..Default::default() }, Transform::identity(), None); } }
            Art::Verlauf { q, r, oben, unten } => { let q = Rechteck { x: q.x + dx, y: q.y + dy, ..*q }; if let (Some(p), Some(v)) = (rundpfad(q, *r), LinearGradient::new(Point::from_xy(0.0, q.y), Point::from_xy(0.0, q.y + q.h), vec![GradientStop::new(0.0, oben.skia()), GradientStop::new(1.0, unten.skia())], SpreadMode::Pad, Transform::identity())) { pm.fill_path(&p, &Paint { shader: v, anti_alias: true, ..Default::default() }, FillRule::Winding, Transform::identity(), None); } }
            Art::Rahmen { q, r, d, f } => if let Some(p) = rundpfad(Rechteck { x: q.x + dx, y: q.y + dy, ..*q }.innen(d / 2.0), (r - d / 2.0).max(0.0)) { pm.stroke_path(&p, &farbig(*f), &Stroke { width: *d, ..Default::default() }, Transform::identity(), None); },
            Art::Kreis { x, y, r, f } => if let Some(p) = PathBuilder::from_circle(x + dx, y + dy, *r) { pm.fill_path(&p, &farbig(*f), FillRule::Winding, Transform::identity(), None); },
            Art::Bild { b, x, y, deck } => pm.draw_pixmap(x - x0, y - y0, (**b).as_ref(), &PixmapPaint { opacity: *deck, ..Default::default() }, Transform::identity(), None),
            Art::Skaliert { b, m, x, y, deck } => pm.draw_pixmap(0, 0, (**b).as_ref(), &PixmapPaint { opacity: *deck, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear }, Transform::from_row(*m, 0.0, 0.0, *m, x + dx, y + dy), None),
            Art::Foto { b, q, r } => { let m = (q.b / b.width() as f32).max(q.h / b.height() as f32); let t = Transform::from_row(m, 0.0, 0.0, m, q.x + (q.b - b.width() as f32 * m) / 2.0, q.y + (q.h - b.height() as f32 * m) / 2.0).post_concat(weg);
                if let Some(p) = rundpfad(Rechteck { x: q.x + dx, y: q.y + dy, ..*q }, *r) { pm.fill_path(&p, &Paint { shader: Pattern::new((**b).as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, t), anti_alias: true, ..Default::default() }, FillRule::Winding, Transform::identity(), None); } }
            Art::Text { t, x, y, f } => t.malen(pm, x - x0, y - y0, *f),
            Art::Ebene { plan, deck, skala, x, y } => {
                // Nur so viel vom Inhalt, wie diese Kachel zeigt
                let zu = |w: f32, m: f32| m + (w - m) / skala; let k = Feld::neu(zu(x0 as f32, *x).floor() as i32 - 2, zu(y0 as f32, *y).floor() as i32 - 2, zu((x0 + pm.width() as i32) as f32, *x).ceil() as i32 + 2, zu((y0 + pm.height() as i32) as f32, *y).ceil() as i32 + 2);
                let k = plan.iter().fold(Feld::neu(0, 0, 0, 0), |a, p| a.huelle(p.sicht)).schnitt(k); if k.leer() { return } let Some(mut e) = Pixmap::new(k.b() as u32, k.h() as u32) else { return }; for p in plan { p.malen(&mut e.as_mut(), k) }
                pm.draw_pixmap(0, 0, e.as_ref(), &PixmapPaint { opacity: *deck, quality: if *skala == 1.0 { FilterQuality::Nearest } else { FilterQuality::Bilinear }, ..Default::default() }, Transform::from_row(*skala, 0.0, 0.0, *skala, x + (k.x0 as f32 - x) * skala + dx, y + (k.y0 as f32 - y) * skala + dy), None)
            }
        }
    }
}
/// Wo Glas liegt (in Bildpunkten, mit Radius): dort soll KWin weichzeichnen
pub fn glasflaechen(plan: &[Schritt]) -> Vec<(Rechteck, f32)> { plan.iter().filter_map(|s| match &s.art { Art::Glas { q, r, f } if f.a < 1.0 => Some((*q, *r)), _ => None }).collect() }
/// Ein rundes Rechteck als ganze Rechtecke (x, y, Breite, Höhe): So beschreibt Wayland einen Bereich. Die Treppe weicht höchstens einen halben Punkt von der Rundung ab.
pub fn treppe(q: Rechteck, r: f32) -> Vec<(i32, i32, i32, i32)> {
    let (x0, y0, x1, y1) = (q.x.round() as i32, q.y.round() as i32, (q.x + q.b).round() as i32, (q.y + q.h).round() as i32); let (b, h) = (x1 - x0, y1 - y0); if b <= 0 || h <= 0 { return vec![] }
    let r = r.min(b as f32 / 2.0).min(h as f32 / 2.0).max(0.0); let n = r.ceil() as i32; let ein = |i: i32| { let v = r - i as f32 - 0.5; if v <= 0.0 { 0 } else { (r - (r * r - v * v).max(0.0).sqrt()).round() as i32 } };
    let zeile = |i: i32| if i < n || h - 1 - i < n { ein(i.min(h - 1 - i)) } else { 0 }; let mut v = vec![]; let mut i = 0;
    while i < h { let e = zeile(i); let mut j = i + 1; while j < h && zeile(j) == e { j += 1 } if b > 2 * e { v.push((x0 + e, y0 + i, b - 2 * e, j - i)) } i = j } v
}
/// Was muss neu gemalt werden, damit aus `alt` das Bild `neu` wird?
pub fn unterschied(alt: &[Schritt], neu: &[Schritt], ganz: Feld) -> Vec<Feld> {
    let a = alt.iter().zip(neu).take_while(|(a, b)| a.marke == b.marke).count(); let e = alt[a..].iter().rev().zip(neu[a..].iter().rev()).take_while(|(a, b)| a.marke == b.marke).count();
    let (ma, mn) = (&alt[a..alt.len() - e], &neu[a..neu.len() - e]); let mut zahl: std::collections::HashMap<u64, i32> = Default::default(); for s in ma { *zahl.entry(s.marke).or_default() += 1 } for s in mn { *zahl.entry(s.marke).or_default() -= 1 }
    let mut v = vec![]; let bleibt = |l: &[Schritt], v: &mut Vec<Feld>| { let mut r = vec![]; for s in l { if zahl[&s.marke] == 0 { r.push(s.marke) } else { v.push(s.sicht.schnitt(ganz)) } } r };
    // Gleiche Schritte in anderer Reihenfolge: selten, dann alles neu
    if bleibt(ma, &mut v) != bleibt(mn, &mut v) { return vec![ganz] } zusammen(v)
}
/// Überlappende und nahe Felder vereinen, höchstens ein Dutzend
pub fn zusammen(mut v: Vec<Feld>) -> Vec<Feld> {
    v.retain(|f| !f.leer()); let mut luft = 0i64;
    loop { let mut i = 0; while i < v.len() { let mut j = i + 1; while j < v.len() { let h = v[i].huelle(v[j]); if h.punkte() <= v[i].punkte() + v[j].punkte() + luft { v[i] = h; v.swap_remove(j); j = i + 1 } else { j += 1 } } i += 1 } if v.len() <= 12 { return v } luft = (luft * 4).max(4096) }
}
struct Ziel(*mut u8);
// Jede Kachel schreibt nur in ihren eigenen Bereich
unsafe impl Sync for Ziel {}
const KACHEL: i32 = 256;
/// Malt die Felder in einen Bildspeicher (BGRA, `breite` Punkte je Zeile, `oben` Zeilen Versatz). Kacheln überlappen sich nie.
pub fn ausfuehren(plan: &[Schritt], felder: &[Feld], ziel: &mut [u8], breite: i32, oben: i32) {
    let hoehe = ziel.len() as i32 / 4 / breite - oben; let ganz = Feld::neu(0, 0, breite, hoehe); let mut kacheln: Vec<Feld> = vec![];
    // Auf ein festes Raster gelegt, damit sich auch überlappende Felder keine Kachel teilen
    if felder.iter().map(|f| f.punkte()).sum::<i64>() < 200_000 && !(0..felder.len()).any(|i| felder[..i].iter().any(|g| !g.schnitt(felder[i]).leer())) { for f in felder { let f = f.schnitt(ganz); let mut y = f.y0; while y < f.y1 { let u = (y + KACHEL).min(f.y1); let mut x = f.x0; while x < f.x1 { let r = (x + KACHEL).min(f.x1); kacheln.push(Feld::neu(x, y, r, u)); x = r } y = u } } }
    else { let mut y = 0; while y < hoehe { let mut x = 0; while x < breite { let k = Feld::neu(x, y, x + KACHEL, y + KACHEL).schnitt(ganz); let h = felder.iter().fold(Feld::neu(0, 0, 0, 0), |a, f| a.huelle(f.schnitt(k))); if !h.leer() { kacheln.push(h) } x += KACHEL } y += KACHEL } }
    let z = Ziel(ziel.as_mut_ptr()); let z = &z; let naechste = AtomicUsize::new(0);
    let arbeit = || { while let Some(k) = kacheln.get(naechste.fetch_add(1, Ordering::Relaxed)).copied() {
        let Some(mut p) = Pixmap::new(k.b() as u32, k.h() as u32) else { continue }; let ab = plan.iter().rposition(|s| s.deckt(k)).unwrap_or(0); for s in &plan[ab..] { s.malen(&mut p.as_mut(), k) }
        for (i, q) in p.data().chunks_exact(k.b() as usize * 4).enumerate() {
            // Sicher: Zeile und Spalten liegen nach dem Beschnitt mit `ganz` im Speicher, keine zwei Kacheln teilen sich einen Punkt
            let d = unsafe { std::slice::from_raw_parts_mut(z.0.add((((k.y0 + oben) as usize + i) * breite as usize + k.x0 as usize) * 4), q.len()) };
            for (z, q) in d.chunks_exact_mut(4).zip(q.chunks_exact(4)) { let v = u32::from_ne_bytes([q[2], q[1], q[0], q[3]]); z.copy_from_slice(&v.to_ne_bytes()) }
        }
    } };
    let n = if kacheln.len() < 4 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).div_ceil(2).min(8).min(kacheln.len()) }; if n == 1 { return arbeit() }
    std::thread::scope(|s| { for _ in 1..n { s.spawn(arbeit); } arbeit() })
}
