// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Erkennen auf dem gescannten Bild: leere Seiten, schiefe Seiten, Seitenrand und Trennblätter mit Strichcode.
//! Nachgebildet nach BlankDetectionImageOp, Deskewer, EdgeDetectionImageOp und BarcodeDetector aus NAPS2.
use crate::{bild::{rund, Bild}, umwandlung::Schritt}; use rayon::prelude::*;

/// Leere Seite? Schwelle und Abdeckung 0..100 wie im Original; der äusserste Hundertstel zählt nicht
pub fn leer(i: &Bild, weiss: i32, abdeckung: i32) -> bool {
    let w = rund(1. + weiss as f64 / 100. * 254.) as i32; let a = abdeckung as f64 / 100. * 0.01; let (b, h) = (i.b as f64, i.h as f64); let (x0, y0, x1, y1) = ((b * 0.01) as usize, (h * 0.01) as usize, (b * 0.99) as usize, (h * 0.99) as usize);
    let n: u64 = (0..i.h).into_par_iter().filter(|y| *y >= y0 && *y <= y1).map(|y| i.zeile(y).chunks_exact(i.k).enumerate().filter(|(x, p)| *x >= x0 && *x <= x1 && if i.sw { p[0] == 0 } else if i.k == 1 { (p[0] as i32) < w } else { p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114 < w * 1000 }).count() as u64).sum();
    n as f64 / (b * h) < a
}

const STUFEN: usize = 201;
/// Schieflage in Grad über Hough-Linien an den Unterkanten der Schrift; 0, wenn keine einheitliche gefunden wird
pub fn schieflage(i: &Bild) -> f64 {
    let (b, h) = (i.b, i.h); if b < 4 || h < 4 { return 0. } let rand = rund(h as f64 * 0.01) as usize; let schritt = 40. / (STUFEN - 1) as f64; let sc: Vec<(f32, f32)> = (0..STUFEN).map(|n| { let w = (-20. + schritt * n as f64).to_radians(); (w.sin() as f32, w.cos() as f32) }).collect();
    let schwarz: Vec<bool> = if i.k == 1 { i.px.par_iter().map(|&p| if i.sw { p == 0 } else { p < 140 }).collect() } else { i.px.par_chunks(i.k).map(|p| p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114 < 140_000).collect() };
    let kanten: Vec<(i32, i32)> = (1 + rand..(h - 1).saturating_sub(rand)).into_par_iter().flat_map_iter(|y| { let s = &schwarz; (1..b - 1).filter(move |x| s[y * b + x] && !s[(y + 1) * b + x]).map(move |x| (x as i32, y as i32)) }).collect();
    if kanten.is_empty() { return 0. } let n = 2 * (b + h);
    // Je Winkel eine eigene Reihe, damit alle Kerne gleichzeitig zählen; die Reihenfolge der besten Linien ist danach dieselbe
    let punkte: Vec<Vec<i32>> = sc.par_iter().map(|(s, c)| { let mut z = vec![0i32; n]; for &(x, y) in &kanten { let d = (y as f32 * c - x as f32 * s + b as f32) as i32; if let Some(p) = z.get_mut(d as usize) { *p += 1 } } z }).collect();
    let mut beste: Vec<(usize, i32)> = vec![(0, 0); 100];
    for d in 0..n { for (w, p) in punkte.iter().enumerate() { let z = p[d]; if z > beste[99].1 { beste[99] = (w, z); let mut j = 98i32; while j >= 0 && z > beste[j as usize].1 { beste.swap(j as usize, j as usize + 1); j -= 1 } } } }
    let schwelle = (beste[9].1 as f64 * 0.5) as i32; let mut w: Vec<f64> = beste.iter().filter(|x| x.1 >= schwelle).map(|x| -20. + schritt * x.0 as f64).collect(); w.sort_by(f64::total_cmp);
    let gruppe = |i: usize| w[i..].iter().take_while(|x| **x < w[i] + 2.01).count(); let (mut a, mut g) = (0, 0); for i in 0..w.len() { let n = gruppe(i); if n > g { g = n; a = i } }
    if g < w.len() / 2 || g == 0 { return 0. } w[a..a + g].iter().sum::<f64>() / g as f64
}
pub fn geraderichten(i: &Bild) -> Schritt { Schritt::Drehung(-schieflage(i)) }

/// Rand (links, oben, rechts, unten), der zur Seite nicht gehört
pub fn rand(i: &Bild) -> (usize, usize, usize, usize) { Rand::neu(i).map(|r| r.finden()).unwrap_or_default() }
pub fn auto_zuschnitt(i: &Bild) -> Schritt { let (l, o, r, u) = rand(i); Schritt::Zuschnitt { l: l as i64, r: r as i64, o: o as i64, u: u as i64, b: i.b as i64, h: i.h as i64 } }

const R_AUSSEN: f64 = 0.005; const R_BAND: f64 = 0.01; const STREIFEN: usize = 8; const INHALT: i32 = 40; const DUNKEL: i32 = 128; const MIN_INHALT: f64 = 0.05; const MIN_TINTE: f64 = 0.01; const MIN_VOLL: f64 = 0.5; const ANHALTEND: f64 = 0.02; const SPANNE: usize = 2; const KLEMME: i32 = 4; const MIN_KANTE: f64 = 0.45; const KANTENBREITE: usize = 5; const EINIG: f64 = 0.01; const MIN_SEITE: f64 = 0.1;

struct Rand<'a> { i: &'a Bild, b: usize, h: usize, pl: usize, po: usize, pr: usize, pu: usize, fuell: Option<[Vec<usize>; 4]> }
fn aussen(n: usize) -> usize { rund(n as f64 * R_AUSSEN).max(1) as usize }

impl<'a> Rand<'a> {
    fn neu(i: &'a Bild) -> Option<Self> {
        if i.b < 40 || i.h < 40 { return None }
        let mut r = Self { i, b: i.b, h: i.h, pl: 0, po: 0, pr: 0, pu: 0, fuell: None }; r.polster(); r.b = i.b - r.pl - r.pr; r.h = i.h - r.po - r.pu; r.drehecken(); Some(r)
    }
    /// Helligkeit im gescannten Bereich; −1 in den weissen Ecken, die beim Geraderichten entstehen
    #[inline] fn l(&self, x: usize, y: usize) -> i32 {
        if let Some([l, r, o, u]) = &self.fuell { if x < l[y] || x >= self.b - r[y].min(self.b) || y < o[x] || y >= self.h - u[x].min(self.h) { return -1 } }
        self.i.hell(x + self.pl, y + self.po)
    }
    /// Einfarbiges Polster, das der Scanner um die gescannte Fläche legt
    fn polster(&mut self) {
        let (w, h) = (self.i.b, self.i.h); let i = self.i; let (ax, ay) = (aussen(w), aussen(h));
        let linie = |seite: usize, n: usize| -> Vec<i32> { match seite { 0 => (0..w).map(|x| i.hell(x, n)).collect(), 1 => (0..w).map(|x| i.hell(x, h - 1 - n)).collect(), 2 => (0..h).map(|y| i.hell(n, y)).collect(), _ => (0..h).map(|y| i.hell(w - 1 - n, y)).collect() } };
        let anteil = |l: &[i32], a: usize, e: usize, f: i32, t: i32| l[a..e].iter().filter(|v| (**v - f).abs() <= t).count() as f64 / (e - a) as f64;
        let tiefe = |seite: usize| -> (i64, i32) {
            let (n, ig, lg, li) = if seite < 2 { (h, ay, w, ax) } else { (w, ax, h, ay) }; let max = n - (n as f64 * MIN_SEITE).ceil() as usize; let f = linie(seite, ig)[lg / 2]; let a = |d: usize, t: i32| anteil(&linie(seite, d), li, lg - li, f, t);
            let mut d = ig; while d < max && a(d, 2) == 1. { d += 1 } if d == ig { return (0, f) } let ende = (d + 16).min(max); while d < ende && a(d, 10) >= 0.95 { d += 1 } (if d < max { d as i64 } else { -1 }, f)
        };
        let o = tiefe(0); if o.0 == -1 { return } let (u, l, r) = (tiefe(1), tiefe(2), tiefe(3));
        let neben = |seite: usize, d: i64, n: usize, a: i64, e: i64, f: i32| d > 0 && d as usize + SPANNE < n && a < e && anteil(&linie(seite, d as usize + SPANNE), a as usize, e as usize, f, 2) <= 0.1;
        let (x1, x2) = (l.0.max(ax as i64), w as i64 - r.0.max(ax as i64)); let (y1, y2) = (o.0.max(ay as i64), h as i64 - u.0.max(ay as i64)); let wahl = |ja: bool, d: i64| if ja { d as usize } else { 0 };
        let (po, pu, pl, pr) = (wahl(neben(0, o.0, h, x1, x2, o.1), o.0), wahl(neben(1, u.0, h, x1, x2, u.1), u.0), wahl(neben(2, l.0, w, y1, y2, l.1), l.0), wahl(neben(3, r.0, w, y1, y2, r.1), r.0));
        if (w as f64 - (pl + pr) as f64) < w as f64 * MIN_SEITE || (h as f64 - (po + pu) as f64) < h as f64 * MIN_SEITE { return } (self.po, self.pu, self.pl, self.pr) = (po, pu, pl, pr);
    }
    fn drehecken(&mut self) {
        let (b, h) = (self.b, self.h); let l = |x: usize, y: usize| self.i.hell(x + self.pl, y + self.po) == 255;
        let li: Vec<usize> = (0..h).into_par_iter().map(|y| (0..b).take_while(|x| l(*x, y)).count()).collect(); let re: Vec<usize> = (0..h).into_par_iter().map(|y| (0..b).take_while(|x| l(b - 1 - x, y)).count()).collect();
        if !dreieck(&li) || !dreieck(&re) { return }
        let ob: Vec<usize> = (0..b).into_par_iter().map(|x| (0..h).take_while(|y| l(x, *y)).count()).collect(); let un: Vec<usize> = (0..b).into_par_iter().map(|x| (0..h).take_while(|y| l(x, h - 1 - y)).count()).collect();
        if dreieck(&ob) && dreieck(&un) { self.fuell = Some([li, re, ob, un]) }
    }
    fn finden(self) -> (usize, usize, usize, usize) {
        let (b, h) = (self.b, self.h); let (gl, gr, go, gu) = self.grund(); let (ax, ay) = (aussen(b), aussen(h));
        // Zeilenweise zählen; Spaltenwerte werden über alle Teile zusammengezählt, Zeilenwerte gehören je zu einer Zeile
        struct Z { cl: Vec<i32>, cr: Vec<i32>, sg: Vec<i32>, zeilen: Vec<(usize, [i32; STREIFEN], [i32; STREIFEN], [i32; STREIFEN])> }
        let neu = || Z { cl: vec![0; STREIFEN * b], cr: vec![0; STREIFEN * b], sg: vec![0; STREIFEN * b], zeilen: vec![] };
        let z = (0..h).into_par_iter().fold(neu, |mut z, y| {
            let hol = |y: usize| (0..b).map(|x| self.l(x, y)).collect::<Vec<i32>>(); let (cur, vor, nach) = (hol(y), (y >= SPANNE).then(|| hol(y - SPANNE)), (y + SPANNE < h).then(|| hol(y + SPANNE)));
            let sy = y * STREIFEN / h; let zaehl = y >= ay && y < h - ay; let ab = sy * b; let (mut co, mut cu, mut zg) = ([0; STREIFEN], [0; STREIFEN], [0; STREIFEN]);
            for x in 0..b {
                let v = cur[x]; let sx = x * STREIFEN / b;
                if zaehl && x >= ax && x < b - ax && v >= 0 { if (v - gl[sy]).abs() > INHALT { z.cl[ab + x] += 1 } if (v - gr[sy]).abs() > INHALT { z.cr[ab + x] += 1 } if (v - go[sx]).abs() > INHALT { co[sx] += 1 } if (v - gu[sx]).abs() > INHALT { cu[sx] += 1 } }
                if x >= SPANNE && x < b - SPANNE && cur[x + SPANNE] >= 0 && cur[x - SPANNE] >= 0 { z.sg[ab + x] += (cur[x + SPANNE] - cur[x - SPANNE]).clamp(-KLEMME, KLEMME) }
                if let (Some(p), Some(n)) = (&vor, &nach) { if p[x] >= 0 && n[x] >= 0 { zg[sx] += (n[x] - p[x]).clamp(-KLEMME, KLEMME) } }
            }
            z.zeilen.push((y, co, cu, zg)); z
        }).reduce(neu, |mut a, b| { for (x, y) in a.cl.iter_mut().zip(b.cl) { *x += y } for (x, y) in a.cr.iter_mut().zip(b.cr) { *x += y } for (x, y) in a.sg.iter_mut().zip(b.sg) { *x += y } a.zeilen.extend(b.zeilen); a });
        let (mut co, mut cu, mut zg) = (vec![0; STREIFEN * h], vec![0; STREIFEN * h], vec![0; STREIFEN * h]); for (y, o, u, g) in z.zeilen { for s in 0..STREIFEN { co[s * h + y] = o[s]; cu[s * h + y] = u[s]; zg[s * h + y] = g[s] } }
        let (mut l, mut r, mut o, mut u) = (seite(&z.cl, &z.sg, &gl, b, h, false), seite(&z.cr, &z.sg, &gr, b, h, true), seite(&co, &zg, &go, h, b, false), seite(&cu, &zg, &gu, h, b, true));
        if ((b as i64 - (l + r) as i64) as f64) < b as f64 * MIN_SEITE || ((h as i64 - (o + u) as i64) as f64) < h as f64 * MIN_SEITE { (l, r, o, u) = (0, 0, 0, 0) }
        (l + self.pl, o + self.po, r + self.pr, u + self.pu)
    }
    fn grund(&self) -> ([i32; STREIFEN], [i32; STREIFEN], [i32; STREIFEN], [i32; STREIFEN]) {
        let (b, h) = (self.b, self.h); let bb = (rund(b as f64 * R_BAND) as usize).max(2); let bh = (rund(h as f64 * R_BAND) as usize).max(2); let mut z = vec![[[0u32; 256]; STREIFEN]; 4];
        for y in 0..h { let s = y * STREIFEN / h; for x in 0..bb { let v = self.l(x, y); if v >= 0 { z[0][s][v as usize] += 1 } let v = self.l(b - 1 - x, y); if v >= 0 { z[1][s][v as usize] += 1 } } if y < bh || y >= h - bh { let t = if y < bh { 2 } else { 3 }; for x in 0..b { let v = self.l(x, y); if v >= 0 { z[t][x * STREIFEN / b][v as usize] += 1 } } } }
        let m = |z: &[[u32; 256]; STREIFEN]| { let mut m = [-1i32; STREIFEN]; for s in 0..STREIFEN { let t: u32 = z[s].iter().sum(); let mut c = 0; if t > 0 { for (i, n) in z[s].iter().enumerate() { c += n; if c * 2 >= t { m[s] = i as i32; break } } } } let mut b: Vec<i32> = m.iter().copied().filter(|m| *m != -1).collect(); b.sort(); for x in &mut m { if *x == -1 { *x = b.get(b.len() / 2).copied().unwrap_or(255) } } m };
        (m(&z[0]), m(&z[1]), m(&z[2]), m(&z[3]))
    }
}
/// Die Tiefe nimmt gleichmässig ab: so sehen die weissen Ecken nach dem Geraderichten aus
fn dreieck(t: &[usize]) -> bool {
    let n = t.len(); let (a, b) = (n / 10, n - 1 - n / 10); let mut t: Vec<i64> = t.iter().map(|x| *x as i64).collect(); if t[a] < t[b] { t.reverse() }
    let Some(null) = (a..b).find(|i| t[*i] == 0) else { return false }; if t[a] <= 2 { return false } let s = t[a] as f64 / (null - a) as f64; (a..=b).all(|i| (t[i] as f64 - (t[a] as f64 - s * (i - a) as f64).max(0.)).abs() <= 2.)
}
/// Eine Seite des Bildes: die Streifen stimmen ab, wo die Seite beginnt
fn seite(inhalt: &[i32], verlauf: &[i32], grund: &[i32; STREIFEN], n: usize, laenge: usize, rueck: bool) -> usize {
    let start = aussen(n) + SPANNE; let ende = n.saturating_sub(((n as f64 * MIN_SEITE).ceil() as usize).max(start)); let anhaltend = (rund(n as f64 * ANHALTEND) as usize).max(KANTENBREITE); let einig = (rund(n as f64 * EINIG) as usize).max(3); let (mut kanten, mut inhalte) = (vec![], vec![]);
    for s in 0..STREIFEN {
        let lg = ((s + 1) * laenge / STREIFEN - s * laenge / STREIFEN) as f64; let min = lg * KLEMME as f64 * MIN_KANTE; let p = |i: usize| s * n + if rueck { n - 1 - i } else { i };
        let hat = |i: usize, a: f64| i < n && inhalt[p(i)] as f64 >= lg * a; let ist_inhalt = |i| hat(i, MIN_INHALT); let tinte = |i| hat(i, MIN_TINTE); let voll = |i| hat(i, MIN_VOLL); let kante = |i: usize| i < n && verlauf[p(i)].abs() as f64 >= min;
        let dunkel = grund[s] < DUNKEL; let mut ueber = start + KANTENBREITE - 1; let mut i = start;
        while i < ende {
            if !ist_inhalt(i) && (dunkel || !kante(i)) { i += 1; continue }
            let hat_kante = (i..i + KANTENBREITE).any(kante); let mut e = i; while e < ende && (e + 1..e + 2 + SPANNE).any(kante) { e += 1 }
            if i <= ueber && kante(i) && !ist_inhalt(i) { ueber = e + einig; i = e + 1; continue }
            let leer = !(i..e + SPANNE + 1).any(tinte); let ab = (i..e + einig).find(|i| voll(*i)); let absetzend = ab.is_some_and(|a| (a..a + anhaltend).all(voll));
            if hat_kante && (absetzend || leer && !dunkel) { kanten.push(if absetzend { ab.unwrap() } else { (e + 1).saturating_sub(SPANNE) }) } else { inhalte.push(if kante(i) { i + SPANNE } else { i }) }
            break;
        }
    }
    kanten.sort();
    for i in 0..kanten.len().saturating_sub(1) { if kanten[i + 1] - kanten[i] > einig { continue } let k = kanten[i]; return if inhalte.iter().filter(|x| x.abs_diff(k) > einig).count() >= kanten.iter().filter(|x| **x <= k + einig).count() { 0 } else { k } }
    0
}

/// Code 39: Muster aus neun Balken und Lücken, 1 = breit
const ZEICHEN: [(char, u16); 44] = [('0', 0x034), ('1', 0x121), ('2', 0x061), ('3', 0x160), ('4', 0x031), ('5', 0x130), ('6', 0x070), ('7', 0x025), ('8', 0x124), ('9', 0x064), ('A', 0x109), ('B', 0x049), ('C', 0x148), ('D', 0x019), ('E', 0x118), ('F', 0x058), ('G', 0x00D), ('H', 0x10C), ('I', 0x04C), ('J', 0x01C), ('K', 0x103), ('L', 0x043), ('M', 0x142), ('N', 0x013), ('O', 0x112), ('P', 0x052), ('Q', 0x007), ('R', 0x106), ('S', 0x046), ('T', 0x016), ('U', 0x181), ('V', 0x0C1), ('W', 0x1C0), ('X', 0x091), ('Y', 0x190), ('Z', 0x0D0), ('-', 0x085), ('.', 0x184), (' ', 0x0C4), ('$', 0x0A8), ('/', 0x0A2), ('+', 0x08A), ('%', 0x02A), ('*', 0x094)];
/// Alle Code-39-Texte in einer Folge aus Hell und Dunkel
fn code39(z: &[bool]) -> Option<String> {
    let mut l: Vec<(bool, usize)> = vec![]; for &d in z { match l.last_mut() { Some(x) if x.0 == d => x.1 += 1, _ => l.push((d, 1)) } }
    let lies = |i: usize| -> Option<char> {
        let t = l.get(i..i + 9)?; if !t[0].0 { return None } let mut w: Vec<usize> = t.iter().map(|x| x.1).collect(); w.sort(); let (schmal, breit) = (w[..6].iter().sum::<usize>() as f64 / 6., w[6..].iter().sum::<usize>() as f64 / 3.); if breit < schmal * 1.5 || w[8] as f64 > schmal * 5. { return None } let g = (w[5] + w[6]) as f64 / 2.; if w[5] == w[6] { return None }
        let m = t.iter().fold(0u16, |m, x| m << 1 | (x.1 as f64 > g) as u16); ZEICHEN.iter().find(|z| z.1 == m).map(|z| z.0)
    };
    for i in 0..l.len().saturating_sub(20) { if lies(i) != Some('*') { continue } let mut t = String::new(); let mut j = i + 10; while let Some(c) = lies(j) { if c == '*' { if !t.is_empty() { return Some(t) } break } t.push(c); j += 10; if t.len() > 80 { break } } }
    None
}
/// Text eines Strichcodes auf der Seite: waagrecht, senkrecht und auf dem Kopf
pub fn strichcode(i: &Bild) -> Option<String> {
    let g = if i.b.max(i.h) > 3600 { std::borrow::Cow::Owned(i.miniatur(3600)) } else { std::borrow::Cow::Borrowed(i) }; let g = &*g;
    let suche = |n: usize, len: usize, hol: &(dyn Fn(usize, usize) -> i32 + Sync)| (0..n / 6).into_par_iter().find_map_any(|q| { let z: Vec<i32> = (0..len).map(|x| hol(q * 6, x)).collect(); let (min, max) = (*z.iter().min()?, *z.iter().max()?); if max - min < 60 { return None } let s = (min + max) / 2; let mut d: Vec<bool> = z.iter().map(|v| *v < s).collect(); code39(&d).or_else(|| { d.reverse(); code39(&d) }) });
    suche(g.h, g.b, &|y, x| g.hell(x, y)).or_else(|| suche(g.b, g.h, &|x, y| g.hell(x, y)))
}
/// Trennblatt „Patch T“
pub fn trennblatt(i: &Bild) -> bool { strichcode(i).as_deref() == Some("PATCHT") }
/// Strichcode-Balken für ein Trennblatt zum Drucken: (ab, breit) in Einheiten der schmalen Linie und die Gesamtlänge
pub fn balken(t: &str) -> (Vec<(u32, u32)>, u32) { let mut v = vec![]; let mut x = 0; for c in std::iter::once('*').chain(t.chars()).chain(std::iter::once('*')) { let Some(m) = ZEICHEN.iter().find(|z| z.0 == c).map(|z| z.1) else { continue }; for n in 0..9 { let w = if m >> (8 - n) & 1 == 1 { 3 } else { 1 }; if n % 2 == 0 { v.push((x, w)) } x += w } x += 1 } (v, x - 1) }
/// Trennblatt als PDF zum Drucken (A4, der Strichcode steht zweimal darauf)
pub fn trennblatt_pdf() -> Result<Vec<u8>, String> {
    use lopdf::{dictionary, Document, Object, Stream, StringFormat, content::{Content, Operation}}; let (l, n) = balken("PATCHT"); let f = 460. / n as f32; let mut o = vec![]; let mut op = |n: &str, v: Vec<Object>| o.push(Operation::new(n, v)); for y in [470f32, 150.] { for (a, w) in &l { op("re", vec![(67.5 + *a as f32 * f).into(), y.into(), (*w as f32 * f).into(), 170f32.into()]) } op("f", vec![]) }
    // WinAnsi reicht für unsere vier Sprachen
    let win = |t: &str| t.chars().map(|c| u8::try_from(c as u32).unwrap_or(b'?')).collect::<Vec<u8>>(); for (y, g, t) in [(740f32, 26, "PATCH T"), (705., 13, crate::texte::t("Trennblatt: Hier beginnt ein neues Dokument."))] { op("BT", vec![]); op("Tf", vec!["F".into(), g.into()]); op("Td", vec![67.5f32.into(), y.into()]); op("Tj", vec![Object::String(win(t), StringFormat::Literal)]); op("ET", vec![]) }
    let mut d = Document::with_version("1.4"); let seiten = d.new_object_id(); let schrift = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" }); let inhalt = d.add_object(Stream::new(dictionary! {}, Content { operations: o }.encode().map_err(|e| e.to_string())?)); let blatt = d.add_object(dictionary! { "Type" => "Page", "Parent" => seiten, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Contents" => inhalt, "Resources" => dictionary! { "Font" => dictionary! { "F" => schrift } } });
    d.objects.insert(seiten, dictionary! { "Type" => "Pages", "Kids" => vec![blatt.into()], "Count" => 1 }.into()); let k = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => seiten }); d.trailer.set("Root", k); let mut v = vec![]; d.save_to(&mut v).map_err(|e| e.to_string())?; Ok(v)
}

#[cfg(test)]
pub mod tests {
    use super::*; use crate::{bild::tests::seite, umwandlung::drehen};
    pub fn trennseite(b: usize, h: usize) -> Bild { let mut i = Bild::neu(b, h, 1).dpi(100., 100.); let (l, n) = balken("PATCHT"); let f = b * 8 / 10 / n as usize; for y in h / 3..h / 2 { for (a, w) in &l { let x = b / 10 + *a as usize * f; i.px[y * b + x..y * b + x + *w as usize * f].fill(10) } } i }
    #[test] fn trennblatt_gedruckt() { let o = crate::ablage::Zwischen::neu("trenntest").unwrap(); let p = o.pfad().join("t.pdf"); std::fs::write(&p, trennblatt_pdf().unwrap()).unwrap(); let b = crate::pdf::lesen::zeichnen(&p).unwrap(); assert!(trennblatt(&b)); assert!(trennblatt(&drehen(&b, 90.))) }
    #[test] fn leere_seiten() { let w = Bild::neu(500, 700, 3); assert!(leer(&w, 70, 15)); assert!(!leer(&seite(500, 700), 70, 15)); let mut p = w.clone(); for x in 100..150 { p.px[(300 * 500 + x) * 3..(300 * 500 + x) * 3 + 3].fill(0) } assert!(leer(&p, 70, 15)); assert!(!leer(&p, 70, 1)); assert!(leer(&w.zu_sw(0), 70, 15)); }
    #[test] fn schieflage_wird_gefunden() { for w in [-7., -2., 0., 3.4, 11.] { let s = drehen(&seite(800, 1100), w); let g = schieflage(&s); assert!((g - w).abs() < 0.25, "{w} gegen {g}"); let Schritt::Drehung(z) = geraderichten(&s) else { panic!() }; assert_eq!(z, -g) } assert_eq!(schieflage(&Bild::neu(300, 300, 1)), 0.) }
    #[test] fn dunkler_grund_wird_abgeschnitten() {
        let s = seite(400, 500); let mut g = Bild::neu(800, 900, 3); g.px.fill(30); for y in 0..500 { let i = ((y + 150) * 800 + 200) * 3; g.px[i..i + 1200].copy_from_slice(s.zeile(y)) }
        let (l, o, r, u) = rand(&g); for (a, b) in [(l, 200), (o, 150), (r, 200), (u, 250)] { assert!(a.abs_diff(b) <= 3, "{:?}", (l, o, r, u)) } assert_eq!(rand(&seite(800, 1100)), (0, 0, 0, 0)); assert_eq!(rand(&Bild::neu(300, 300, 3)), (0, 0, 0, 0));
    }
    #[test] fn schwacher_schatten_auf_weiss() {
        let mut z = 5u32; let mut g = Bild::neu(800, 1000, 1); for p in &mut g.px { z = z.wrapping_mul(1103515245).wrapping_add(12345); *p = 238 + (z >> 16) as u8 % 5 }
        for y in 0..700 { for x in 0..500 { let p = y * 800 + x; g.px[p] = g.px[p].saturating_add(5) } for d in 0..2 { g.px[y * 800 + 500 + d] -= 12 } } for x in 0..502 { for d in 0..2 { g.px[(700 + d) * 800 + x] -= 12 } }
        for y in (40..640).step_by(24) { for q in y..y + 8 { for x in 60..440 { if x % 11 < 7 { g.px[q * 800 + x] = 40 } } } }
        let (l, o, r, u) = rand(&g); assert_eq!((l, o), (0, 0)); assert!(r.abs_diff(300) <= 5 && u.abs_diff(300) <= 5, "{:?}", (l, o, r, u));
    }
    #[test] fn strichcodes() {
        let t = trennseite(850, 1100); assert_eq!(strichcode(&t).as_deref(), Some("PATCHT")); assert!(trennblatt(&t)); for w in [90., 180., 270.] { assert!(trennblatt(&drehen(&t, w)), "{w}") } assert!(trennblatt(&t.groesse(2200, 2850))); assert!(!trennblatt(&seite(800, 1100))); assert!(trennblatt(&drehen(&t, 1.)));
    }
}
