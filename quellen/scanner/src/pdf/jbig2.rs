// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! JBIG2 für Schwarzweissseiten: verlustfreie „Generic Region“ (T.88, Vorlage 0) mit MQ-Rechenkodierer.
use crate::bild::Bild;

// Tabelle E.1: Qe, nächster Zustand bei MPS, bei LPS, Wechsel
const Q: [(u16, u8, u8, bool); 47] = [
    (0x5601, 1, 1, true), (0x3401, 2, 6, false), (0x1801, 3, 9, false), (0x0AC1, 4, 12, false), (0x0521, 5, 29, false), (0x0221, 38, 33, false), (0x5601, 7, 6, true), (0x5401, 8, 14, false), (0x4801, 9, 14, false), (0x3801, 10, 14, false), (0x3001, 11, 17, false), (0x2401, 12, 18, false),
    (0x1C01, 13, 20, false), (0x1601, 29, 21, false), (0x5601, 15, 14, true), (0x5401, 16, 14, false), (0x5101, 17, 15, false), (0x4801, 18, 16, false), (0x3801, 19, 17, false), (0x3401, 20, 18, false), (0x3001, 21, 19, false), (0x2801, 22, 19, false), (0x2401, 23, 20, false), (0x2201, 24, 21, false),
    (0x1C01, 25, 22, false), (0x1801, 26, 23, false), (0x1601, 27, 24, false), (0x1401, 28, 25, false), (0x1201, 29, 26, false), (0x1101, 30, 27, false), (0x0AC1, 31, 28, false), (0x09C1, 32, 29, false), (0x08A1, 33, 30, false), (0x0521, 34, 31, false), (0x0441, 35, 32, false), (0x02A1, 36, 33, false),
    (0x0221, 37, 34, false), (0x0141, 38, 35, false), (0x0111, 39, 36, false), (0x0085, 40, 37, false), (0x0049, 41, 38, false), (0x0025, 42, 39, false), (0x0015, 43, 40, false), (0x0009, 44, 41, false), (0x0005, 45, 42, false), (0x0001, 45, 43, false), (0x5601, 46, 46, false),
];

/// `v[0]` ist ein Hilfsbyte vor dem Anfang
struct Mq { a: u32, c: u32, ct: u32, v: Vec<u8> }
impl Mq {
    fn neu() -> Self { Self { a: 0x8000, c: 0, ct: 12, v: vec![0] } }
    fn byte(&mut self) {
        let l = self.v.len() - 1;
        if self.v[l] == 0xff { self.v.push((self.c >> 20) as u8); self.c &= 0xfffff; self.ct = 7; return }
        if self.c >= 0x800_0000 { self.v[l] += 1; if self.v[l] == 0xff { self.c &= 0x7ff_ffff; self.v.push((self.c >> 20) as u8); self.c &= 0xfffff; self.ct = 7; return } }
        self.v.push((self.c >> 19) as u8); self.c &= 0x7ffff; self.ct = 8;
    }
    fn nach(&mut self) { loop { self.a <<= 1; self.c <<= 1; self.ct -= 1; if self.ct == 0 { self.byte() } if self.a & 0x8000 != 0 { break } } }
    #[inline] fn bit(&mut self, z: &mut (u8, u8), d: u8) {
        let (qe, m, l, w) = Q[z.0 as usize]; let qe = qe as u32; self.a -= qe;
        if d == z.1 { if self.a & 0x8000 == 0 { if self.a < qe { self.a = qe } else { self.c += qe } z.0 = m; self.nach() } else { self.c += qe } }
        else { if self.a < qe { self.c += qe } else { self.a = qe } if w { z.1 = 1 - z.1 } z.0 = l; self.nach() }
    }
    fn fertig(mut self) -> Vec<u8> {
        let t = self.c + self.a; self.c |= 0xffff; if self.c >= t { self.c -= 0x8000 }
        self.c <<= self.ct; self.byte(); self.c <<= self.ct; self.byte(); if *self.v.last().unwrap() != 0xff { self.v.push(0xff) } self.v.push(0xac); self.v.remove(0); self.v
    }
}

/// Segmente für `/JBIG2Decode` (ohne Dateikopf, wie es PDF verlangt)
pub fn kodieren(i: &Bild) -> Vec<u8> {
    let (b, h) = (i.b, i.h); let mut mq = Mq::neu(); let mut z = vec![(0u8, 0u8); 1 << 16];
    // Schwarz = 1, mit Rand links und rechts, damit die Nachbarn nie ausserhalb liegen
    let zeile = |y: usize| -> Vec<u8> { let mut v = vec![0u8; b + 8]; for (d, p) in v[4..].iter_mut().zip(i.zeile(y).chunks_exact(i.k)) { *d = (p[0] < 128) as u8 } v }; let leer = vec![0u8; b + 8]; let (mut o2, mut o1) = (leer.clone(), leer);
    for y in 0..h {
        let r = zeile(y); let (mut k2, mut k1, mut k0) = (0u32, 0u32, 0u32);
        for n in 0..2 { k2 = k2 << 1 | o2[4 + n] as u32 } for n in 0..3 { k1 = k1 << 1 | o1[4 + n] as u32 }
        for x in 0..b { k2 = (k2 << 1 | o2[x + 6] as u32) & 0x1f; k1 = (k1 << 1 | o1[x + 7] as u32) & 0x7f; let d = r[x + 4]; mq.bit(&mut z[(k2 << 11 | k1 << 4 | k0) as usize], d); k0 = (k0 << 1 | d as u32) & 0xf }
        o2 = std::mem::replace(&mut o1, r);
    }
    let daten = mq.fertig(); let u4 = |n: usize| (n as u32).to_be_bytes(); let mut v = vec![];
    let mut segment = |nr: usize, art: u8, d: &[u8]| { v.extend(u4(nr)); v.extend([art, 0, 1]); v.extend(u4(d.len())); v.extend(d) };
    segment(0, 48, &[&u4(b)[..], &u4(h), &[0; 8], &[1, 0, 0]].concat());
    segment(1, 39, &[&u4(b)[..], &u4(h), &[0; 8], &[0, 0, 3, 0xff, 0xfd, 0xff, 2, 0xfe, 0xfe, 0xfe], &daten].concat());
    v
}
