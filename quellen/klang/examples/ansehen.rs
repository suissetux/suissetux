// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeigt Klänge als Bild und Zahlen: `cargo run --release --example ansehen <ordner>` schreibt je Klang ein Spektrogramm (PGM, 0 bis 6 kHz, logarithmisch) und nennt Lautheit und Hüllkurve.
use std::f32::consts::TAU;
fn main() {
    let ziel = std::env::args().nth(1).expect("Ordner");
    for n in klang::NAMEN {
        let b = klang::klang(n).unwrap(); let mono: Vec<f32> = b.l.iter().zip(&b.r).map(|(a, b)| (a + b) / 2.0).collect(); let r = klang::RATE as f32;
        // Lautheit grob nach ITU-R BS.1770 (nur Hochpass-Anteil vereinfacht), lautester Abschnitt von 400 ms
        let f = (0.4 * r) as usize; let laut = b.l.chunks(f / 4).zip(b.r.chunks(f / 4)).map(|(x, y)| x.iter().chain(y).map(|v| v * v).sum::<f32>()).collect::<Vec<_>>().windows(4.min(b.l.len() / (f / 4)).max(1)).map(|w| w.iter().sum::<f32>() / f as f32).fold(0.0, f32::max);
        let stereo = { let (mut p, mut a, mut c) = (0.0, 0.0, 0.0); for (x, y) in b.l.iter().zip(&b.r) { p += x * y; a += x * x; c += y * y } p / (a * c).sqrt() };
        let huelle: String = mono.chunks(mono.len() / 48 + 1).map(|c| { let m = c.iter().fold(0.0f32, |a, x| a.max(x.abs())); b" .:-=+*#%@"[((20.0 * m.max(1e-5).log10() + 54.0) / 6.0).clamp(0.0, 9.0) as usize] as char }).collect();
        println!("{n:12} {:5.2}s  max {:6.1} LUFS  Breite {stereo:.2}  |{huelle}|", b.sekunden(), 10.0 * laut.max(1e-9).log10() - 0.7);
        let (w, h, fenster) = (420usize, 200usize, 4096usize); let mut bild = vec![0u8; w * h];
        for x in 0..w { let mitte = x * mono.len() / w; for y in 0..h {
            let hz = 60.0 * (100.0f32).powf(1.0 - y as f32 / h as f32); let (mut re, mut im) = (0.0, 0.0); let breite = ((r / hz * 14.0) as usize).min(fenster);
            for k in (0..breite).step_by(if hz < 1500.0 { 4 } else { 1 }) { let i = mitte + k; if i < breite / 2 || i - breite / 2 >= mono.len() { continue } let g = 0.5 - 0.5 * (TAU * k as f32 / breite as f32).cos(); let p = TAU * hz * k as f32 / r; let s = mono[i - breite / 2] * g; re += s * p.cos(); im += s * p.sin() }
            let a = (re * re + im * im).sqrt() / (breite as f32 / if hz < 1500.0 { 16.0 } else { 4.0 }); bild[y * w + x] = ((20.0 * a.max(1e-6).log10() + 78.0) * 3.4).clamp(0.0, 255.0) as u8 } }
        std::fs::write(format!("{ziel}/{n}.pgm"), [format!("P5 {w} {h} 255\n").into_bytes(), bild].concat()).unwrap();
    }
}
