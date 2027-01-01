// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Dokumentkorrektur: Weiss- und Schwarzpunkt finden, Papier weiss ziehen, Rauschen glätten. Nachgebildet nach
//! WhiteBlackPointOp, GammaTables und BilateralFilterOp aus NAPS2.Images/Bitwise.
use crate::{bild::{luma, Bild}, umwandlung::Korrektur}; use rayon::prelude::*;

const ANTEIL: f64 = 0.2; const MAX_TON: i32 = 16; const BUNT_AB: i32 = 16; const BUNT_BIS: i32 = 48; const MAX_LUM: usize = 255 * 16;

struct Gipfel { wert: usize, links: usize, rechts: usize, hoehe: f64, fuss_l: f64, fuss_r: f64, masse: f64 }

fn gipfel(z: &[i64; 256], summe: i64) -> Vec<Gipfel> {
    let d: Vec<f64> = z.iter().map(|&x| x as f64 / summe as f64).collect(); let r = |i: i32| if (0..256).contains(&i) { d[i as usize] } else { 0. };
    (0..256i32).filter(|&i| [-2, -1, 1, 2].iter().all(|n| r(i) > r(i + n))).map(|i| {
        let i = i as usize; let mut g = Gipfel { wert: i, links: i, rechts: i, hoehe: d[i], fuss_l: d[i], fuss_r: d[i], masse: d[i] };
        for j in (0..i).rev() { if d[j] < g.fuss_l || j > 0 && d[j - 1] < g.fuss_l { g.fuss_l = g.fuss_l.min(d[j]); g.links = j; g.masse += d[j] } else { break } }
        for j in i + 1..256 { if d[j] < g.fuss_r || j < 255 && d[j + 1] < g.fuss_r { g.fuss_r = g.fuss_r.min(d[j]); g.rechts = j; g.masse += d[j] } else { break } }
        g
    }).collect()
}
fn staerke(h: f64) -> f64 { (1e4 * h + 1.).log10() }
fn schwarzwert(g: &Gipfel) -> f64 { (1. - g.wert as f64 / 255.).powi(3) * (staerke(g.hoehe) - staerke(g.fuss_l.min(g.fuss_r))) }
fn weisswert(g: &Gipfel) -> f64 { (g.wert as f64 / 255.).powi(3) * if g.masse > 0.1 { (100. * g.masse).log10() } else { 10. * g.masse } }
/// Erster unter den grössten, wie OrderByDescending(..).First()
fn bester(g: &[Gipfel], f: fn(&Gipfel) -> f64) -> Option<&Gipfel> { g.iter().fold(None, |b: Option<&Gipfel>, x| if b.is_none_or(|b| f(x) > f(b)) { Some(x) } else { b }) }

fn kurve(schwarz: usize, weiss: usize, ziel: i32) -> [u8; 256] {
    let il: Vec<i32> = (0..256).map(|x| ((x as f64 / 255.).powf(1. / 2.2) * MAX_LUM as f64).round_ties_even() as i32).collect(); let li: Vec<u8> = (0..=MAX_LUM).map(|x| ((x as f64 / MAX_LUM as f64).powf(2.2) * 255.).round_ties_even() as u8).collect();
    let (s, w, z) = (il[schwarz], il[weiss], il[ziel as usize]);
    std::array::from_fn(|i| if i < weiss { li[((il[i.max(schwarz)] - s) * z / (w - s)) as usize] } else if weiss == 255 { ziel as u8 } else { (ziel + (i - weiss) as i32 * (255 - ziel) / (255 - weiss as i32)) as u8 })
}

enum Plan { Hell { t: [u8; 256], bunt: [i32; 256] }, Getoent([[u8; 256]; 3]), Foto(i32, i32) }

fn plan(i: &Bild, art: Korrektur) -> Option<Plan> {
    let k = i.k; let (z, su) = i.px.par_chunks(i.b * k).fold(|| ([0i64; 256], [[0i64; 256]; 3]), |(mut z, mut s), zeile| { for p in zeile.chunks_exact(k) { let (r, g, b) = if k == 1 { (p[0], p[0], p[0]) } else { (p[0], p[1], p[2]) }; let l = if k == 1 { p[0] as usize } else { luma(r, g, b) as usize }; z[l] += 1; s[0][l] += r as i64; s[1][l] += g as i64; s[2][l] += b as i64 } (z, s) })
        .reduce(|| ([0; 256], [[0; 256]; 3]), |(mut a, mut s), (b, t)| { for i in 0..256 { a[i] += b[i]; for c in 0..3 { s[c][i] += t[c][i] } } (a, s) });
    let g = gipfel(&z, (i.b * i.h) as i64); let (wg, sg) = (bester(&g, weisswert)?, bester(&g, schwarzwert)?); if wg.wert <= sg.wert { return None }
    let mut weiss = wg.rechts; let summe: i64 = z[wg.links..].iter().sum(); let mut l = 0; for i in wg.links..wg.rechts { l += z[i]; if l as f64 >= ANTEIL * summe as f64 { weiss = i; break } }
    let mut schwarz = sg.links; let summe: i64 = z[..=sg.rechts].iter().sum(); let mut l = 0; for i in (sg.links + 1..=sg.rechts).rev() { l += z[i]; if l as f64 >= ANTEIL * summe as f64 { schwarz = i; break } }
    if weiss <= schwarz { return None } if art == Korrektur::Foto { return Some(Plan::Foto(schwarz as i32, weiss as i32)) }
    let n: i64 = z[wg.links..].iter().sum(); let papier: [i32; 3] = std::array::from_fn(|c| if n == 0 { 255 } else { (su[c][wg.links..].iter().sum::<i64>() / n) as i32 });
    if papier.iter().max().unwrap() - papier.iter().min().unwrap() > MAX_TON {
        let hell = luma(papier[0] as u8, papier[1] as u8, papier[2] as u8).max(1); let w = papier.map(|p| (p * weiss as i32 / hell).min(255)); if w.iter().any(|&w| w <= schwarz as i32) { return None }
        return Some(Plan::Getoent(w.map(|w| kurve(schwarz, w as usize, w))));
    }
    let t = kurve(schwarz, weiss, 255); let bunt = std::array::from_fn(|l| { let (l, n) = (l as i32, t[l] as i32); if n < l { n * 256 / l } else if n > l { (255 - n) * 256 / (255 - l) } else { 256 } }); Some(Plan::Hell { t, bunt })
}

pub fn korrektur(mut i: Bild, art: Korrektur) -> Bild {
    if let Some(p) = plan(&i, art) {
        let k = i.k; let b = i.b;
        i.px.par_chunks_mut(b * k).for_each(|zeile| for q in zeile.chunks_exact_mut(k) {
            let (r, g, b) = if k == 1 { (q[0] as i32, q[0] as i32, q[0] as i32) } else { (q[0] as i32, q[1] as i32, q[2] as i32) }; let c = [r, g, b]; let (max, min) = (r.max(g).max(b), r.min(g).min(b));
            let n: [i32; 3] = match &p {
                Plan::Hell { t, bunt } if max - min < BUNT_BIS => { let l = (r * 299 + g * 587 + b * 114) / 1000; let (nl, s) = (t[l as usize] as i32, bunt[l as usize]); let w = (max - min - BUNT_AB).max(0) * 256 / (BUNT_BIS - BUNT_AB); c.map(|c| { let h = (nl + (((c - l) * s) >> 8)).clamp(0, 255); (h * (256 - w) + t[c as usize] as i32 * w) >> 8 }) }
                Plan::Hell { t, .. } => c.map(|c| t[c as usize] as i32), Plan::Getoent(t) => [t[0][r as usize] as i32, t[1][g as usize] as i32, t[2][b as usize] as i32],
                Plan::Foto(s, w) => { let (s, w) = (min.min(*s), max.max(*w)); c.map(|c| (c - s) * 255 / (w - s)) }
            };
            if k == 1 { q[0] = n[0] as u8 } else { for c in 0..3 { q[c] = n[c] as u8 } }
        });
    }
    if art == Korrektur::Dokument { glaetten(&i) } else { i }
}

const G: usize = 15; const S: usize = G / 2; const WEIT: i32 = 32;
/// Glätten, ohne Kanten zu verwischen: 15 × 15 Nachbarn, gewichtet nach Abstand und Farbähnlichkeit
fn glaetten(i: &Bild) -> Bild {
    let mut z = i.clone(); let (b, h, k) = (i.b, i.h, i.k); if b <= G || h <= G { return z }
    let filter: Vec<i32> = (0..G * G).map(|n| { let (x, y) = ((n % G) as i32 - S as i32, (n / G) as i32 - S as i32); ((1. - ((x * x + y * y) as f64).sqrt() / ((2 * S * S) as f64).sqrt()) * 256.) as i32 }).collect();
    let n = k.min(3); let summen: Vec<i32> = i.px.par_chunks(k).map(|p| if k == 1 { p[0] as i32 } else { p[0] as i32 + p[1] as i32 + p[2] as i32 }).collect(); let voll = if k == 1 { 255 } else { 765 };
    z.px.par_chunks_mut(b * k).enumerate().for_each(|(y, zeile)| {
        if y <= S || y + S >= h { return } let mitte = &summen[y * b..(y + 1) * b]; let breite = b - S - (S + 1);
        // Summen je Zeile und Kanal aufaddieren: so rechnet der Übersetzer viele Punkte gleichzeitig
        let mut gewicht = vec![0i32; breite]; let mut w = vec![0i32; breite]; let mut farbe = vec![vec![0i32; breite]; n];
        if mitte[S + 1..b - S].iter().all(|&m| m == voll) { return }
        let ebene: Vec<Vec<i32>> = (0..n).map(|c| (y - S..=y + S).flat_map(|q| i.zeile(q).chunks_exact(k).map(move |p| p[c] as i32)).collect()).collect();
        for fy in 0..G { let reihe = &summen[(y - S + fy) * b..(y - S + fy + 1) * b]; for fx in 0..G {
            let f = filter[fy * G + fx]; let q = &reihe[fx + 1..fx + 1 + breite]; let m = &mitte[S + 1..S + 1 + breite];
            if k == 1 { for ((w, q), m) in w.iter_mut().zip(q).zip(m) { *w = (WEIT - (m - q).abs()).max(0) * f } } else { for ((w, q), m) in w.iter_mut().zip(q).zip(m) { *w = (WEIT - (((m - q).abs() * 21846) >> 16)).max(0) * f } }
            for (g, w) in gewicht.iter_mut().zip(&w) { *g += w }
            for c in 0..n { let e = &ebene[c][fy * b + fx + 1..fy * b + fx + 1 + breite]; for ((s, e), w) in farbe[c].iter_mut().zip(e).zip(&w) { *s += e * w } }
        } }
        for x in 0..breite { let j = x + S + 1; if if k == 1 { mitte[j] == 255 && mitte[j - 1] == 255 && mitte[j + 1] == 255 } else { mitte[j] == voll } { continue } for c in 0..n { zeile[j * k + c] = (farbe[c][x] / gewicht[x]) as u8 } }
    });
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    fn papier(ton: [u8; 3]) -> Bild { let mut i = Bild::neu(200, 200, 3); let mut z = 7u32; for y in 0..200 { for x in 0..200 { z = z.wrapping_mul(1103515245).wrapping_add(12345); let r = (z >> 16) as i32 % 7 - 3; let p = (y * 200 + x) * 3; let schrift = y % 25 < 6 && x > 20 && x < 180 && x % 9 < 5; for c in 0..3 { i.px[p + c] = (if schrift { 45 } else { ton[c] as i32 } + r).clamp(0, 255) as u8 } } } i }
    #[test] fn papier_wird_weiss_schrift_schwarz() {
        let k = korrektur(papier([222, 224, 220]), Korrektur::Dokument); assert_eq!(k.punkt(100, 15 + 100), [255; 3]); assert!(k.punkt(101, 102)[0] < 25, "{:?}", k.punkt(101, 102));
    }
    #[test] fn getoentes_papier_behaelt_seine_farbe() {
        let k = korrektur(papier([240, 215, 150]), Korrektur::Dokument); let p = k.punkt(100, 115); assert!(p[0] > p[2] + 50, "{p:?}");
    }
    /// Dieselbe Rechnung wie BilateralFilterOp.PerformRgba, Punkt für Punkt
    #[test] fn glaetten_wie_im_original() {
        let i = papier([230, 228, 225]); let z = glaetten(&i); let (x, y) = (60usize, 77usize); let c = i.punkt(x, y); let mut t = [0i32; 3]; let mut w = 0;
        for fy in 0..15usize { for fx in 0..15usize { let q = i.punkt(x + fx - 7, y + fy - 7); let d = c.iter().map(|&v| v as i32).sum::<i32>() - q.iter().map(|&v| v as i32).sum::<i32>(); let (dx, dy) = (fx as f64 - 7., fy as f64 - 7.); let f = ((1. - (dx * dx + dy * dy).sqrt() / 98f64.sqrt()) * 256.) as i32; let g = f * (32 - d.abs() / 3).max(0); w += g; for n in 0..3 { t[n] += q[n] as i32 * g } } }
        assert_eq!(z.punkt(x, y), t.map(|t| (t / w) as u8)); assert_eq!(z.punkt(3, 3), i.punkt(3, 3));
        let g = i.zu_grau(); let z = glaetten(&g); assert_eq!(z.k, 1); assert_eq!(z.b, 200);
    }
    #[test] fn foto_und_leer() { let k = korrektur(papier([222, 224, 220]), Korrektur::Foto); assert!(k.punkt(100, 115)[0] > 240); let w = Bild::neu(50, 50, 3); assert_eq!(korrektur(w.clone(), Korrektur::Dokument), w); }
}
