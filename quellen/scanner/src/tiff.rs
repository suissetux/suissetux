// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! TIFF lesen (auch mehrere Seiten) und schreiben: Schwarzweiss mit CCITT G4, sonst LZW, oder unverdichtet.
//! Felder wie im Original (NAPS2.Images.Gtk/LibTiff): eine Ebene, Auflösung in Zoll, Deckkraft als Zusatzkanal.
use crate::bild::{Art, Bild, Herkunft, MAX_PUNKTE}; use serde::{Deserialize, Serialize}; use std::io::Cursor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdichtung { #[default] Automatisch, Lzw, Ccitt4, Keine }
impl Verdichtung { pub const ALLE: [Self; 4] = [Self::Automatisch, Self::Lzw, Self::Ccitt4, Self::Keine]; }

/// Alle Seiten auf einmal; für grosse Dateien `je_seite`
pub fn lesen(d: &[u8]) -> Result<Vec<Bild>, String> { let mut v = vec![]; je_seite(d, &mut |_, b| { v.push(b); Ok(true) })?; Ok(v) }
/// Anzahl Seiten, ohne die Bilder zu lesen
pub fn seiten(d: &[u8]) -> usize { let Ok(mut r) = tiff::decoder::Decoder::new(Cursor::new(d)) else { return 0 }; let mut n = 1; while n < MAX_SEITEN && r.more_images() && r.next_image().is_ok() { n += 1 } n }
const MAX_SEITEN: usize = 10_000;
/// Gibt jede Seite weiter, sobald sie gelesen ist: So liegt nie mehr als eine im Speicher. `je` liefert falsch, wenn es genug ist
pub fn je_seite(d: &[u8], je: &mut dyn FnMut(usize, Bild) -> Result<bool, String>) -> Result<(), String> {
    use tiff::{decoder::{Decoder, DecodingResult as E, Limits}, ColorType as F}; let mut grenze = Limits::default(); grenze.decoding_buffer_size = (MAX_PUNKTE * 4) as usize; grenze.intermediate_buffer_size = 1 << 30; grenze.ifd_value_size = 64 << 20;
    let mut r = Decoder::new(Cursor::new(d)).map_err(|e| e.to_string())?.with_limits(grenze); let mut n = 0;
    loop {
        let (b, h) = r.dimensions().map_err(|e| e.to_string())?; if b as u64 * h as u64 > MAX_PUNKTE || b == 0 || h == 0 { return Err(crate::texte::t("Bild zu gross").into()) } let (bu, hu) = (b as usize, h as usize); let f = r.colortype().map_err(|e| e.to_string())?;
        let bruch = |r: &mut Decoder<Cursor<&[u8]>>, t| match r.find_tag(t) { Ok(Some(tiff::decoder::ifd::Value::Rational(a, b))) if b > 0 => a as f32 / b as f32, _ => 0. }; let (mut x, mut y) = (bruch(&mut r, tiff::tags::Tag::XResolution), bruch(&mut r, tiff::tags::Tag::YResolution)); match r.find_tag_unsigned::<u32>(tiff::tags::Tag::ResolutionUnit) { Ok(Some(3)) => { x *= 2.54; y *= 2.54 } Ok(Some(1)) => (x, y) = (0., 0.), _ => {} }
        let px: Vec<u8> = match r.read_image().map_err(|e| e.to_string())? { E::U8(p) => p, E::U16(p) => p.iter().map(|x| (x >> 8) as u8).collect(), _ => return Err(crate::texte::t("Farbtiefe nicht unterstützt").into()) };
        let i = match f {
            F::Gray(1) => Bild::aus_bits(bu, hu, &px, false), F::Gray(n @ (2 | 4)) => { let zb = (bu * n as usize).div_ceil(8); let max = (1u16 << n) - 1; (px.len() >= zb * hu).then(|| (0..bu * hu).map(|i| { let (x, y) = (i % bu, i / bu); let bit = x * n as usize; ((px[y * zb + bit / 8] as u16 >> (8 - n as usize - bit % 8) & max) * 255 / max) as u8 }).collect()).and_then(|p| Bild::mit(bu, hu, 1, p)) }
            F::Gray(_) => Bild::mit(bu, hu, 1, px), F::RGB(_) => Bild::mit(bu, hu, 3, px), F::RGBA(_) => Bild::mit(bu, hu, 4, px), F::GrayA(_) => Bild::mit(bu, hu, 4, px.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()),
            F::CMYK(_) => Bild::mit(bu, hu, 3, px.chunks_exact(4).flat_map(|p| [0, 1, 2].map(|c| ((255 - p[c] as u32) * (255 - p[3] as u32) / 255) as u8)).collect()), F::YCbCr(_) => Bild::mit(bu, hu, 3, px.chunks_exact(3).flat_map(|p| { let (y, u, v) = (p[0] as f32, p[1] as f32 - 128., p[2] as f32 - 128.); [y + 1.402 * v, y - 0.344136 * u - 0.714136 * v, y + 1.772 * u].map(|c| c.round().clamp(0., 255.) as u8) }).collect()), _ => None,
        }.ok_or(crate::texte::t("Farbart nicht unterstützt"))?;
        n += 1; if !je(n - 1, Bild { dpi: (x, y), herkunft: Herkunft::Tiff, ..i })? || n >= MAX_SEITEN || !r.more_images() { break } r.next_image().map_err(|e| e.to_string())?;
    }
    Ok(())
}

struct Seite { b: usize, h: usize, kanaele: usize, bits: u16, art: u16, weiss_null: bool, dpi: (f32, f32), streifen: Vec<Vec<u8>>, zeilen: usize }
fn packen(i: &Bild, v: Verdichtung) -> Result<Seite, String> {
    let art = i.inhalt(); let sw = art == Art::Sw || v == Verdichtung::Ccitt4; let g4 = v == Verdichtung::Ccitt4 || v == Verdichtung::Automatisch && sw; let i = match art { _ if sw => i.clone().zu_farbe().zu_sw(0), Art::Grau => i.clone().zu_grau(), _ => i.clone() }; let neu = |bits, art, weiss_null, streifen, zeilen| Seite { b: i.b, h: i.h, kanaele: i.k, bits, art, weiss_null, dpi: i.dpi, streifen, zeilen };
    if g4 {
        let mut e = fax::encoder::Encoder::new(fax::VecWriter::new()); for y in 0..i.h { let Ok(()) = e.encode_line(i.zeile(y).iter().map(|p| if *p == 0 { fax::Color::Black } else { fax::Color::White }), i.b as u32); }
        let Ok(w) = e.finish(); return Ok(neu(1, 4, true, vec![w.finish()], i.h));
    }
    let (daten, zb) = if sw { (std::borrow::Cow::Owned(i.bits(false)), i.b.div_ceil(8)) } else { (std::borrow::Cow::Borrowed(&i.px), i.b * i.k) }; let zeilen = ((1 << 18) / zb).clamp(1, i.h); let teile = daten.chunks(zb * zeilen);
    use rayon::prelude::*; let bits = if sw { 1 } else { 8 }; if v == Verdichtung::Keine { return Ok(neu(bits, 1, false, teile.map(<[u8]>::to_vec).collect(), zeilen)) }
    let s: Result<Vec<_>, String> = teile.collect::<Vec<_>>().into_par_iter().map(|t| weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8).encode(t).map_err(|e| e.to_string())).collect(); Ok(neu(bits, 5, false, s?, zeilen))
}
pub fn schreiben(seiten: &[Bild], v: Verdichtung) -> Result<Vec<u8>, String> { let mut s = Schreiber::neu(seiten.len(), v); for i in seiten { s.seite(i)? } Ok(s.fertig()) }
/// Nimmt eine Seite nach der anderen; im Speicher bleibt nur, was verdichtet ist
pub struct Schreiber { a: Vec<u8>, zeiger: usize, nr: usize, n: usize, v: Verdichtung }
impl Schreiber {
    /// `n`: So viele Seiten werden es
    pub fn neu(n: usize, v: Verdichtung) -> Self { Self { a: b"II*\0\0\0\0\0".to_vec(), zeiger: 4, nr: 0, n, v } }
    pub fn fertig(self) -> Vec<u8> { self.a }
    pub fn seite(&mut self, i: &Bild) -> Result<(), String> {
        let (nr, n, v) = (self.nr, self.n, self.v); let mut zeiger = self.zeiger; let mut a = std::mem::take(&mut self.a);
        let s = packen(i, v)?; let gerade = |a: &mut Vec<u8>| if a.len() % 2 == 1 { a.push(0) }; let mut orte = vec![]; let mut laengen = vec![]; for t in &s.streifen { gerade(&mut a); orte.push(a.len() as u32); laengen.push(t.len() as u32); a.extend(t) } gerade(&mut a);
        // Lange Werte vor das Verzeichnis legen
        let lang = |a: &mut Vec<u8>, w: &[u32]| if w.len() == 1 { w[0] } else { let o = a.len() as u32; for x in w { a.extend(x.to_le_bytes()) } o }; let (o, l) = (lang(&mut a, &orte), lang(&mut a, &laengen));
        let bits = if s.kanaele > 1 { let o = a.len() as u32; for _ in 0..s.kanaele { a.extend(s.bits.to_le_bytes()) } o } else { s.bits as u32 }; gerade(&mut a); let bruch = |a: &mut Vec<u8>, d: f32| { let o = a.len() as u32; a.extend(((d * 1000.).round().max(0.) as u32).to_le_bytes()); a.extend(1000u32.to_le_bytes()); o }; let (x, y) = (bruch(&mut a, s.dpi.0), bruch(&mut a, s.dpi.1));
        let mut f: Vec<(u16, u16, u32, u32)> = vec![(254, 4, 1, if n > 1 { 2 } else { 0 }), (256, 4, 1, s.b as u32), (257, 4, 1, s.h as u32), (258, 3, s.kanaele as u32, bits), (259, 3, 1, s.art as u32), (262, 3, 1, if s.kanaele > 1 { 2 } else if s.weiss_null { 0 } else { 1 }), (273, 4, orte.len() as u32, o), (274, 3, 1, 1), (277, 3, 1, s.kanaele as u32), (278, 4, 1, s.zeilen as u32), (279, 4, laengen.len() as u32, l), (282, 5, 1, x), (283, 5, 1, y), (284, 3, 1, 1), (296, 3, 1, if s.dpi.0 > 0. { 2 } else { 1 }), (297, 3, 2, (nr as u32 & 0xffff) | (n as u32 & 0xffff) << 16)];
        if s.kanaele == 4 { f.push((338, 3, 1, 2)) } let hier = a.len() as u32; a[zeiger..zeiger + 4].copy_from_slice(&hier.to_le_bytes()); a.extend((f.len() as u16).to_le_bytes()); for (t, art, n, w) in f { a.extend(t.to_le_bytes()); a.extend(art.to_le_bytes()); a.extend(n.to_le_bytes()); a.extend(w.to_le_bytes()) } zeiger = a.len(); a.extend([0; 4]); if a.len() > u32::MAX as usize - (1 << 20) { return Err(crate::texte::t("Datei zu gross").into()) }
        (self.a, self.zeiger, self.nr) = (a, zeiger, nr + 1); Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::bild::tests::seite;
    #[test] fn hin_und_zurueck() {
        let f = seite(301, 407).dpi(300., 300.); let g = f.clone().zu_grau(); let s = f.clone().zu_sw(0); let mut d = f.clone(); d = Bild::mit(301, 407, 4, d.rgba()).unwrap(); d.px[3] = 9; d.dpi = (300., 300.);
        for v in [Verdichtung::Automatisch, Verdichtung::Lzw, Verdichtung::Keine] { let r = lesen(&schreiben(&[f.clone(), g.clone(), s.clone(), d.clone()], v).unwrap()).unwrap(); assert_eq!(r.len(), 4); assert!(r[0].px == f.px && r[1].px == g.px && r[2].px == s.px && r[3].px == d.px, "{v:?}"); assert!(r[2].sw && r[0].dpi == (300., 300.)) }
        let r = lesen(&schreiben(&[f.clone()], Verdichtung::Ccitt4).unwrap()).unwrap(); assert!(r[0].sw); assert_eq!(r[0].px, s.px); assert!(lesen(b"II*\0abc").is_err());
    }
    #[test] fn seite_um_seite() {
        let b: Vec<Bild> = (0..5).map(|i| seite(60 + i, 80)).collect(); let d = schreiben(&b, Verdichtung::Automatisch).unwrap(); assert_eq!(seiten(&d), 5); assert_eq!(seiten(b"II*\0abc"), 0); let mut da = vec![]; je_seite(&d, &mut |n, i| { da.push((n, i.b)); Ok(n < 2) }).unwrap(); assert_eq!(da, [(0, 60), (1, 61), (2, 62)]);
        // Eine beschädigte Seite kostet die davor nicht
        let mut da = 0; let r = je_seite(&d[..d.len() * 3 / 5], &mut |_, _| { da += 1; Ok(true) }); assert!(r.is_err() || da < 5); assert!(je_seite(&d, &mut |_, _| Err("voll".into())).is_err());
    }
    #[test] fn g4_mit_schwarzem_rand() { let mut i = Bild::neu(65, 40, 1); let mut z = 3u32; for p in &mut i.px { z = z.wrapping_mul(1103515245).wrapping_add(12345); *p = if (z >> 16) % 5 < 2 { 0 } else { 255 } } i.px[..200].fill(0); i.sw = true; assert_eq!(lesen(&schreiben(&[i.clone()], Verdichtung::Ccitt4).unwrap()).unwrap()[0].px, i.px) }
}
