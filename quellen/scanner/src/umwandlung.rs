// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Umkehrbare Bearbeitungsschritte. Das Bild selbst bleibt unverändert auf der Platte, die Schritte werden beim Anzeigen
//! und Speichern angewendet (NAPS2.Images/Transforms, TransformState).
use crate::{bild::{rund, Art, Bild, Herkunft}, korrektur}; use rayon::prelude::*; use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Korrektur { Dokument, Foto }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Schritt {
    Schwarzweiss(i32), Grau, Farbe, Helligkeit(i32), Kontrast(i32), Farbton(i32), Saettigung(i32), Schaerfe(i32), Korrektur(Korrektur),
    /// Rand links, rechts, oben, unten und die Masse, auf die er sich bezieht
    Zuschnitt { l: i64, r: i64, o: i64, u: i64, b: i64, h: i64 },
    Drehung(f64), Faktor(f64), Aufloesung(f32), Format(Herkunft),
}
use Schritt::*;

fn winkel(w: f64) -> f64 { let m = w % 360.; if m < 0. { m + 360. } else { m } }

impl Schritt {
    pub fn leer(&self) -> bool {
        match self { Helligkeit(0) | Kontrast(0) | Farbton(0) | Saettigung(0) | Schaerfe(0) => true, Zuschnitt { l: 0, r: 0, o: 0, u: 0, .. } => true, Drehung(w) => { let w = winkel(*w); w.abs() < 0.001 || (360. - w) < 0.001 } Faktor(f) => *f == 1., _ => false }
    }
    /// Zwei gleichartige Schritte hintereinander zu einem vereinen
    fn vereint(&self, davor: &Schritt) -> Option<Schritt> {
        match (self, davor) {
            (Drehung(a), Drehung(b)) => Some(Drehung(winkel(a + b))), (Farbton(a), Farbton(b)) => Some(Farbton((a + b + 3000) % 2000 - 1000)), (Korrektur(a), Korrektur(b)) if a == b => Some(self.clone()), (Aufloesung(_), Aufloesung(_)) | (Format(_), Format(_)) => Some(self.clone()),
            (Zuschnitt { l, r, o, u, b, h }, Zuschnitt { l: l2, r: r2, o: o2, u: u2, b: b2, h: h2 }) if *b > 0 && *h > 0 => { let (x, y) = ((b2 - l2 - r2) as f64 / *b as f64, (h2 - o2 - u2) as f64 / *h as f64); Some(Zuschnitt { l: rund(*l as f64 * x) + l2, r: rund(*r as f64 * x) + r2, o: rund(*o as f64 * y) + o2, u: rund(*u as f64 * y) + u2, b: *b2, h: *h2 }) }
            _ => None,
        }
    }
    pub fn anwenden(&self, i: Bild) -> Bild {
        match self {
            Schwarzweiss(t) => i.zu_sw(*t), Grau => if i.sw { i } else { i.zu_grau() }, Farbe => if i.k >= 3 { i } else { i.zu_farbe() },
            Helligkeit(v) => { let a = *v as f32 / 1000. * 255.; let mut i = if i.sw { i.zu_farbe() } else { i }; tabelle(&mut i, |p| (p as f32 + a) as i32); i }
            Kontrast(v) => { if i.sw { return i } let f = 2.718281f64.powf((*v as f32 / 1000. * 2.) as f64) as f32; let o = (1. - f) / 2. * 255.; let mut i = i; tabelle(&mut i, |p| (p as f32 * f + o) as i32); i }
            Farbton(v) => { let mut i = i; if i.k >= 3 { let a = *v as f32 / 1000. * -3.; let a = if a < 0. { a + 6. } else { a }; let k = i.k; i.px.par_chunks_mut(k).for_each(|p| farbton(p, a)) } i }
            Saettigung(v) => { let mut i = i; if i.k >= 3 { let a = *v as f32 / 1000. + 1.; let k = i.k; i.px.par_chunks_mut(k).for_each(|p| saettigung(p, a)) } i }
            Schaerfe(v) => if i.k >= 3 { schaerfe(&i, *v as f32 / 1000.) } else { i },
            Korrektur(m) => if i.inhalt() == Art::Sw { i } else { korrektur::korrektur(i, *m) },
            Zuschnitt { l, r, o, u, b, h } => zuschnitt(&i, *l, *r, *o, *u, *b, *h),
            Drehung(w) => drehen(&i, *w), Faktor(f) => i.faktor(*f), Aufloesung(d) => i.dpi(*d, *d), Format(f) => { let mut i = i; i.herkunft = *f; i }
        }
    }
}

/// Schritt anhängen und dabei mit dem letzten zusammenfassen
pub fn hinzu(liste: &mut Vec<Schritt>, s: Schritt) {
    if s.leer() { return }
    if let Some(n) = liste.last().and_then(|l| s.vereint(l)) { liste.pop(); if !n.leer() { liste.push(n) } } else { liste.push(match s { Drehung(w) => Drehung(winkel(w)), s => s }) }
}
pub fn alle(mut i: Bild, schritte: &[Schritt]) -> Bild { for s in schritte { i = s.anwenden(i) } i }

fn tabelle(i: &mut Bild, f: impl Fn(u8) -> i32) {
    let t: Vec<u8> = (0..=255u8).map(|p| f(p).clamp(0, 255) as u8).collect(); let k = i.k;
    if k == 4 { i.px.par_chunks_mut(4).for_each(|p| for c in &mut p[..3] { *c = t[*c as usize] }) } else { i.px.par_chunks_mut(1 << 16).for_each(|z| for c in z { *c = t[*c as usize] }) }
}
fn farbton(p: &mut [u8], a: f32) {
    let (r, g, b) = (p[0], p[1], p[2]); let (max, min) = (r.max(g).max(b), r.min(g).min(b)); if max == min { return } let d = (max - min) as f32; let f = |x: u8, y: u8| (x as f32 - y as f32) / d;
    let h = if r == max { f(g, b) } else if g == max { 2. + f(b, r) } else { 4. + f(r, g) }; let h = (h + a + 6.) % 6.; let s = 1. - min as f32 / max as f32; let w = max as f32; let hi = h as i32; let f = h - hi as f32;
    let (v, x, q, t) = (max, (w * (1. - s)) as u8, (w * (1. - f * s)) as u8, (w * (1. - (1. - f) * s)) as u8);
    let n = match hi { 0 => [v, t, x], 1 => [q, v, x], 2 => [x, v, t], 3 => [x, q, v], 4 => [t, x, v], _ => [v, x, q] }; p[..3].copy_from_slice(&n);
}
fn saettigung(p: &mut [u8], a: f32) {
    let (r, g, b) = (p[0] as f32 / 255., p[1] as f32 / 255., p[2] as f32 / 255.); let (max, min) = (r.max(g).max(b), r.min(g).min(b)); if max == min { return } let d = max - min;
    let h = if r == max { let h = (g - b) / d; if h < 0. { h + 6. } else { h } } else if g == max { 2. + (b - r) / d } else { 4. + (r - g) / d };
    let l = (max + min) / 2.; let q = 1. - (2. * l - 1.).abs(); let s = (d / q * a).min(1.); let c = q * s; let x = c * (1. - (h % 2. - 1.).abs()); let m = l - c / 2.;
    let n = match h as i32 { 0 => [c, x, 0.], 1 => [x, c, 0.], 2 => [0., c, x], 3 => [0., x, c], 4 => [x, 0., c], _ => [c, 0., x] };
    for (p, n) in p.iter_mut().zip(n) { *p = (((n + m) * 255.) as f64).round_ties_even().clamp(0., 255.) as u8 }
}
fn schaerfe(i: &Bild, s: f32) -> Bild {
    let mut z = i.clone(); let (b, h, k) = (i.b, i.h, i.k); let (grund, f) = (1. - s as f64, s as f64 / 16.);
    z.px.par_chunks_mut(b * k).enumerate().for_each(|(y, zeile)| {
        if y <= 2 || y + 2 >= h { return }
        for x in 3..b.saturating_sub(2) { for c in 0..k.min(3) {
            let p = |dx: usize, dy: usize| i.px[((y + dy - 2) * b + x + dx - 2) * k + c] as i32; let mut aussen = 0; for d in 0..5 { aussen += p(d, 0) + p(d, 4) } for d in 1..4 { aussen += p(0, d) + p(4, d) }
            let mitte = p(2, 2); let mut ring = -mitte; for dy in 1..4 { for dx in 1..4 { ring += p(dx, dy) } }
            zeile[x * k + c] = ((f * (16 * mitte + 2 * ring - aussen) as f64 + grund * mitte as f64) as i32).clamp(0, 255) as u8;
        } }
    });
    z
}
fn zuschnitt(i: &Bild, l: i64, r: i64, o: i64, u: i64, b: i64, h: i64) -> Bild {
    let (ib, ih) = (i.b as i64, i.h as i64); let fx = ib as f64 / if b > 0 { b } else { ib } as f64; let fy = ih as f64 / if h > 0 { h } else { ih } as f64;
    let x = rund(l as f64 * fx).clamp(0, ib - 1); let y = rund(o as f64 * fy).clamp(0, ih - 1); let nb = (ib - rund((l + r) as f64 * fx)).clamp(1, ib - x) as usize; let nh = (ih - rund((o + u) as f64 * fy)).clamp(1, ih - y) as usize;
    ausschnitt(i, x as usize, y as usize, nb, nh)
}
pub fn ausschnitt(i: &Bild, x: usize, y: usize, b: usize, h: usize) -> Bild {
    let mut z = i.wie(b, h); let k = i.k; z.px.par_chunks_mut(b * k).enumerate().for_each(|(n, d)| { let q = i.zeile(y + n); d.copy_from_slice(&q[x * k..(x + b) * k]) }); z
}
/// Drehen im Uhrzeigersinn auf weissem Grund. Vielfache von 90° sind verlustfrei, sonst wird linear gemischt
pub fn drehen(i: &Bild, w: f64) -> Bild {
    let w = winkel(w); let (b, h, k) = (i.b, i.h, i.k); let nah = |z: f64| (w - z).abs() < 1e-6;
    let quer = (w > 45. && w < 135.) || (w > 225. && w < 315.); let (nb, nh) = if quer { (h, b) } else { (b, h) };
    let mut z = i.wie(nb, nh); if quer { z.dpi = (i.dpi.1, i.dpi.0) }
    if nah(0.) || nah(360.) { return i.clone() }
    if nah(90.) || nah(180.) || nah(270.) {
        z.px.par_chunks_mut(nb * k).enumerate().for_each(|(y, zeile)| for (x, d) in zeile.chunks_exact_mut(k).enumerate() { let (qx, qy) = if nah(90.) { (y, h - 1 - x) } else if nah(180.) { (b - 1 - x, h - 1 - y) } else { (b - 1 - y, x) }; d.copy_from_slice(i.punkt(qx, qy)) });
        return z;
    }
    let (s, c) = (w.to_radians().sin(), w.to_radians().cos()); let (mx, my, qx, qy) = (nb as f64 / 2., nh as f64 / 2., b as f64 / 2., h as f64 / 2.);
    z.px.par_chunks_mut(nb * k).enumerate().for_each(|(y, zeile)| for (x, d) in zeile.chunks_exact_mut(k).enumerate() {
        let (dx, dy) = (x as f64 + 0.5 - mx, y as f64 + 0.5 - my); let (sx, sy) = (c * dx + s * dy + qx - 0.5, -s * dx + c * dy + qy - 0.5);
        if sx <= -1. || sy <= -1. || sx >= b as f64 || sy >= h as f64 { continue }
        let (x0, y0) = (sx.floor(), sy.floor()); let (fx, fy) = ((sx - x0) as f32, (sy - y0) as f32); let hol = |x: i64, y: i64, c: usize| if x < 0 || y < 0 || x >= b as i64 || y >= h as i64 { 255. } else { i.px[(y as usize * b + x as usize) * k + c] as f32 };
        for (n, d) in d.iter_mut().enumerate() { let (x0, y0) = (x0 as i64, y0 as i64); let a = hol(x0, y0, n) * (1. - fx) + hol(x0 + 1, y0, n) * fx; let e = hol(x0, y0 + 1, n) * (1. - fx) + hol(x0 + 1, y0 + 1, n) * fx; *d = (a * (1. - fy) + e * fy + 0.5) as u8 }
    });
    if i.sw { z.sw = false; z = z.zu_sw(0) }
    z
}
/// Zwei Seiten zu einer zusammenfügen; `versatz` 0..1 richtet die kleinere aus (0 = links/oben, 0.5 = Mitte, 1 = rechts/unten)
pub fn zusammen(a: &Bild, c: &Bild, nebeneinander: bool, versatz: f64) -> Bild {
    let art = a.art().max(c.art()); let bringen = |i: &Bild| match art { Art::Sw | Art::Grau => i.clone(), Art::Farbe => i.clone().zu_farbe(), Art::Deckkraft => { let mut f = i.clone(); if f.k != 4 { f = Bild::mit(i.b, i.h, 4, i.rgba()).unwrap() } f } };
    let (p, q) = (bringen(a), bringen(c)); let (b, h) = if nebeneinander { (a.b + c.b, a.h.max(c.h)) } else { (a.b.max(c.b), a.h + c.h) };
    let mut z = Bild::neu(b, h, p.k); z.sw = art == Art::Sw; z.dpi = (a.dpi.0.max(c.dpi.0), a.dpi.1.max(c.dpi.1)); let v = |m: usize, n: usize| if m > n { 0 } else { (versatz * (n - m) as f64) as usize };
    let mut legen = |i: &Bild, x: usize, y: usize| for n in 0..i.h { let o = ((y + n) * b + x) * i.k; z.px[o..o + i.b * i.k].copy_from_slice(i.zeile(n)) };
    if nebeneinander { legen(&p, 0, v(a.h, c.h)); legen(&q, a.b, v(c.h, a.h)) } else { legen(&p, v(a.b, c.b), 0); legen(&q, v(c.b, a.b), a.h) }
    z
}

#[cfg(test)]
mod tests {
    use super::*; use crate::bild::tests::seite;
    #[test] fn zusammenfassen() {
        let mut l = vec![]; hinzu(&mut l, Helligkeit(0)); assert!(l.is_empty()); hinzu(&mut l, Drehung(90.)); hinzu(&mut l, Drehung(90.)); assert_eq!(l, [Drehung(180.)]); hinzu(&mut l, Drehung(-180.)); assert!(l.is_empty());
        hinzu(&mut l, Zuschnitt { l: 10, r: 10, o: 0, u: 0, b: 100, h: 100 }); hinzu(&mut l, Zuschnitt { l: 8, r: 0, o: 0, u: 50, b: 80, h: 100 }); assert_eq!(l, [Zuschnitt { l: 18, r: 10, o: 0, u: 50, b: 100, h: 100 }]);
        l.clear(); hinzu(&mut l, Farbton(800)); hinzu(&mut l, Farbton(400)); assert_eq!(l, [Farbton(-800)]); hinzu(&mut l, Korrektur(super::Korrektur::Dokument)); hinzu(&mut l, Korrektur(super::Korrektur::Dokument)); assert_eq!(l.len(), 2);
    }
    #[test] fn drehen_ist_umkehrbar() {
        let s = seite(120, 80).dpi(300., 200.); let r = drehen(&s, 90.); assert_eq!((r.b, r.h, r.dpi), (80, 120, (200., 300.))); assert_eq!(r.punkt(79, 0), s.punkt(0, 0)); assert_eq!(drehen(&r, 270.).px, s.px); assert_eq!(drehen(&drehen(&s, 180.), 180.).px, s.px);
        let w = drehen(&s, 5.); assert_eq!((w.b, w.h), (120, 80)); assert_eq!(w.punkt(0, 79), [255, 255, 255]); assert!(drehen(&s.zu_sw(0), 3.).sw);
    }
    #[test] fn farben() {
        let p = |s: Schritt, f: [u8; 3]| s.anwenden(Bild::mit(1, 1, 3, f.to_vec()).unwrap()).px;
        assert_eq!(p(Helligkeit(100), [100, 250, 0]), [125, 255, 25]); assert_eq!(p(Helligkeit(-1000), [100, 250, 0]), [0, 0, 0]); assert_eq!(p(Kontrast(500), [0, 127, 255])[0], 0); assert_eq!(p(Kontrast(500), [0, 127, 255])[2], 255);
        assert_eq!(p(Farbton(1000), [200, 100, 100]), [100, 200, 200]); assert_eq!(p(Farbton(0), [9, 8, 7]), [9, 8, 7]); assert_eq!(p(Saettigung(-1000), [200, 100, 100]), [150, 150, 150]); assert_eq!(p(Saettigung(0), [200, 100, 100]), [200, 100, 100]);
        assert_eq!(p(Grau, [255, 0, 0]), [76]); assert_eq!(p(Schwarzweiss(0), [127, 127, 127]), [0]); assert_eq!(p(Schwarzweiss(0), [128, 128, 128]), [255]);
        let g = Bild::neu(4, 4, 1); assert_eq!(Farbton(300).anwenden(g.clone()), g);
    }
    #[test] fn schneiden_und_fuegen() {
        let s = seite(200, 100).dpi(100., 100.); let z = Zuschnitt { l: 20, r: 40, o: 10, u: 0, b: 400, h: 200 }.anwenden(s.clone()); assert_eq!((z.b, z.h), (170, 95)); assert_eq!(z.punkt(0, 0), s.punkt(10, 5));
        let q = seite(100, 50); let u = zusammen(&s, &q, false, 0.5); assert_eq!((u.b, u.h), (200, 150)); assert_eq!(u.punkt(0, 120), [255; 3]); let n = zusammen(&s.clone().zu_sw(0), &q, true, 1.); assert_eq!((n.b, n.h, n.k), (300, 100, 3)); assert_eq!(n.punkt(200, 50), q.punkt(0, 0));
        assert_eq!(Schaerfe(0).anwenden(s.clone()).px.len(), s.px.len()); assert_eq!(schaerfe(&s, 0.).px, s.px);
    }
}
