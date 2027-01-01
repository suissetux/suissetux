// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Bilder im Speicher: Grau (1 Byte), Farbe (3 Byte) oder Farbe mit Deckkraft (4 Byte) je Bildpunkt, dazu Auflösung,
//! Herkunft und ob das Bild nur Schwarz und Weiss kennt. Nachgebildet nach NAPS2.Images (IMemoryImage, Bitwise/*).
use rayon::prelude::*; use serde::{Deserialize, Serialize}; use std::io::{Cursor, Read}; use std::path::Path;

/// Grösster Bildinhalt, der geöffnet wird: 400 Millionen Bildpunkte (A3 bei 1200 dpi hat rund 280 Millionen)
pub const MAX_PUNKTE: u64 = 400_000_000;
/// Grösste Bilddatei: 1 GiB
pub const MAX_DATEI: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Herkunft { #[default] Unbekannt, Jpeg, Png, Bmp, Tiff }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art { Sw, Grau, Farbe, Deckkraft }

#[derive(Clone, Debug, PartialEq)]
pub struct Bild { pub b: usize, pub h: usize, pub k: usize, pub px: Vec<u8>, pub dpi: (f32, f32), pub herkunft: Herkunft, pub sw: bool }

#[inline] pub fn luma(r: u8, g: u8, b: u8) -> i32 { (r as i32 * 299 + g as i32 * 587 + b as i32 * 114) / 1000 }
/// Runden wie im Original (Math.Round: zur geraden Zahl)
#[inline] pub fn rund(x: f64) -> i64 { x.round_ties_even() as i64 }

impl Bild {
    pub fn neu(b: usize, h: usize, k: usize) -> Self { Self { b, h, k, px: vec![255; b * h * k], dpi: (0., 0.), herkunft: Herkunft::Unbekannt, sw: false } }
    pub fn mit(b: usize, h: usize, k: usize, px: Vec<u8>) -> Option<Self> { (b > 0 && h > 0 && matches!(k, 1 | 3 | 4) && px.len() == b.checked_mul(h)?.checked_mul(k)?).then_some(Self { b, h, k, px, dpi: (0., 0.), herkunft: Herkunft::Unbekannt, sw: false }) }
    /// Leeres (weisses) Bild mit denselben Angaben, aber anderer Grösse
    pub fn wie(&self, b: usize, h: usize) -> Self { Self { b, h, k: self.k, px: vec![255; b * h * self.k], dpi: self.dpi, herkunft: self.herkunft, sw: self.sw } }
    pub fn dpi(mut self, x: f32, y: f32) -> Self { self.dpi = (x, y); self }
    #[inline] pub fn punkt(&self, x: usize, y: usize) -> &[u8] { let i = (y * self.b + x) * self.k; &self.px[i..i + self.k] }
    #[inline] pub fn hell(&self, x: usize, y: usize) -> i32 { let p = self.punkt(x, y); if self.k == 1 { p[0] as i32 } else { luma(p[0], p[1], p[2]) } }
    pub fn zeile(&self, y: usize) -> &[u8] { let n = self.b * self.k; &self.px[y * n..(y + 1) * n] }
    /// Speicherart
    pub fn art(&self) -> Art { if self.sw { Art::Sw } else { match self.k { 1 => Art::Grau, 3 => Art::Farbe, _ => Art::Deckkraft } } }
    /// Was das Bild wirklich braucht (LogicalPixelFormatOp): ein graues Farbbild ist Grau, ein Grau aus 0 und 255 Schwarzweiss
    pub fn inhalt(&self) -> Art {
        if self.sw { return Art::Sw }
        let k = self.k;
        self.px.par_chunks(self.b * k).map(|z| {
            let mut a = Art::Sw;
            for p in z.chunks_exact(k) {
                if k == 1 { if p[0] != 0 && p[0] != 255 { return Art::Grau } continue }
                if k == 4 && p[3] != 255 { return Art::Deckkraft }
                if p[0] != p[1] || p[1] != p[2] { if k == 3 { return Art::Farbe } a = Art::Farbe }
                else if a == Art::Sw && p[0] != 0 && p[0] != 255 { a = Art::Grau }
            }
            a
        }).max().unwrap_or(Art::Sw)
    }
    pub fn zu_grau(self) -> Self {
        if self.k == 1 { return Self { sw: false, ..self } }
        let (k, b) = (self.k, self.b); let mut n = vec![0; b * self.h];
        n.par_chunks_mut(b).zip(self.px.par_chunks(b * k)).for_each(|(z, q)| for (d, p) in z.iter_mut().zip(q.chunks_exact(k)) { *d = luma(p[0], p[1], p[2]) as u8 });
        Self { k: 1, px: n, sw: false, ..self }
    }
    /// Schwarzweiss mit Schwelle −1000..1000 (0 = Mitte)
    pub fn zu_sw(self, schwelle: i32) -> Self {
        if self.sw { return self }
        let grenze = (schwelle + 1000) * 255 / 2; let (k, b) = (self.k, self.b); let mut n = vec![0; b * self.h];
        n.par_chunks_mut(b).zip(self.px.par_chunks(b * k)).for_each(|(z, q)| for (d, p) in z.iter_mut().zip(q.chunks_exact(k)) {
            let l = if k == 1 { p[0] as i32 * 1000 } else { p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114 };
            *d = if l >= grenze { 255 } else { 0 };
        });
        Self { k: 1, px: n, sw: true, ..self }
    }
    pub fn zu_farbe(self) -> Self {
        match self.k {
            3 => self,
            1 => { let n = self.px.par_iter().flat_map_iter(|&p| [p, p, p]).collect(); Self { k: 3, px: n, sw: false, ..self } }
            _ => { let n = self.px.par_chunks(4).flat_map_iter(|p| { let a = p[3] as u32; [0, 1, 2].map(|i| ((p[i] as u32 * a + 255 * (255 - a) + 127) / 255) as u8) }).collect(); Self { k: 3, px: n, ..self } }
        }
    }
    /// Für die Anzeige
    pub fn rgba(&self) -> Vec<u8> {
        match self.k { 4 => self.px.clone(), 3 => self.px.par_chunks(3).flat_map_iter(|p| [p[0], p[1], p[2], 255]).collect(), _ => self.px.par_iter().flat_map_iter(|&p| [p, p, p, 255]).collect() }
    }
    /// Auf eine neue Grösse rechnen: verkleinern über die Fläche, vergrössern linear. Die Auflösung geht mit
    pub fn groesse(&self, b: usize, h: usize) -> Self {
        let (b, h) = begrenzt(b.max(1), h.max(1)); let k = self.k;
        let mut z = Self { b, h, k, px: vec![0; b * h * k], dpi: (self.dpi.0 * b as f32 / self.b as f32, self.dpi.1 * h as f32 / self.h as f32), herkunft: self.herkunft, sw: false };
        if (b, h) == (self.b, self.h) { z.px.copy_from_slice(&self.px); return z }
        let gx = gewichte(self.b, b); let gy = gewichte(self.h, h);
        z.px.par_chunks_mut(b * k).enumerate().for_each(|(y, ziel)| {
            let mut summe = vec![0f32; self.b * k]; let (a, g) = &gy[y];
            for (i, w) in g.iter().enumerate() { for (s, &p) in summe.iter_mut().zip(self.zeile(a + i)) { *s += p as f32 * w } }
            for (x, d) in ziel.chunks_exact_mut(k).enumerate() {
                let (a, g) = &gx[x];
                for (c, d) in d.iter_mut().enumerate() { *d = (g.iter().enumerate().map(|(i, w)| summe[(a + i) * k + c] * w).sum::<f32>() + 0.5).clamp(0., 255.) as u8 }
            }
        });
        z
    }
    pub fn faktor(&self, f: f64) -> Self { self.groesse(rund(self.b as f64 * f).max(1) as usize, rund(self.h as f64 * f).max(1) as usize) }
    /// Masse einer Miniatur, deren längere Seite `g` Punkte hat
    pub fn miniatur_masse(b: usize, h: usize, g: usize) -> (usize, usize) { if b > h { (g, ((h as f64 * (g as f64 / b as f64)) as usize).max(1)) } else { (((b as f64 * (g as f64 / h as f64)) as usize).max(1), g) } }
    pub fn miniatur(&self, g: usize) -> Self { let (b, h) = Self::miniatur_masse(self.b, self.h, g); self.groesse(b, h) }

    // Lesen und schreiben
    pub fn lesen(d: &[u8]) -> Result<Self, String> {
        let r = image::ImageReader::new(Cursor::new(d)).with_guessed_format().map_err(|e| e.to_string())?; let f = r.format().ok_or(crate::texte::t("Unbekanntes Bildformat"))?;
        let mut r = r; let mut l = image::Limits::default(); l.max_alloc = Some(MAX_PUNKTE * 4); r.limits(l);
        let (b, h) = image::ImageReader::new(Cursor::new(d)).with_guessed_format().map_err(|e| e.to_string())?.into_dimensions().map_err(|e| e.to_string())?;
        if b as u64 * h as u64 > MAX_PUNKTE || b == 0 || h == 0 { return Err(crate::texte::t("Bild zu gross").into()) }
        let i = r.decode().map_err(|e| e.to_string())?; let sw = f == image::ImageFormat::Png && d.len() > 25 && d[24] == 1 && d[25] == 0;
        let mut z = Self::aus(i); z.dpi = aufloesung(d); z.sw = sw && z.k == 1;
        z.herkunft = match f { image::ImageFormat::Jpeg => Herkunft::Jpeg, image::ImageFormat::Png => Herkunft::Png, image::ImageFormat::Bmp => Herkunft::Bmp, image::ImageFormat::Tiff => Herkunft::Tiff, _ => Herkunft::Unbekannt };
        Ok(z)
    }
    pub fn aus(i: image::DynamicImage) -> Self {
        use image::DynamicImage::*; let (b, h) = (i.width() as usize, i.height() as usize);
        let (k, px) = match i { ImageLuma8(p) => (1, p.into_raw()), ImageLuma16(_) => (1, i.into_luma8().into_raw()), ImageRgb8(p) => (3, p.into_raw()), i if i.color().has_alpha() => (4, i.into_rgba8().into_raw()), i => (3, i.into_rgb8().into_raw()) };
        let mut z = Self { b, h, k, px, dpi: (0., 0.), herkunft: Herkunft::Unbekannt, sw: false };
        if k == 4 && z.px.par_chunks(4).all(|p| p[3] == 255) { z = z.zu_farbe() }
        z
    }
    pub fn datei(p: &Path) -> Result<Self, String> { Self::lesen(&datei_lesen(p, MAX_DATEI)?) }
    pub fn jpeg(&self, guete: u8) -> Result<Vec<u8>, String> {
        let mut v = vec![]; let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, guete.clamp(1, 100)); let d = self.dpi.0.round().clamp(0., 65535.) as u16; let dy = self.dpi.1.round().clamp(0., 65535.) as u16;
        if d > 0 && dy > 0 { e.set_pixel_density(image::codecs::jpeg::PixelDensity { density: (d, dy), unit: image::codecs::jpeg::PixelDensityUnit::Inches }) }
        if self.k == 1 { e.encode(&self.px, self.b as u32, self.h as u32, image::ExtendedColorType::L8) } else { let f = if self.k == 3 { std::borrow::Cow::Borrowed(self) } else { std::borrow::Cow::Owned(self.clone().zu_farbe()) }; e.encode(&f.px, self.b as u32, self.h as u32, image::ExtendedColorType::Rgb8) }.map_err(|e| e.to_string())?;
        Ok(v)
    }
    /// PNG, bei Schwarzweiss mit einem Bit je Punkt
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut v = vec![]; let mut e = png::Encoder::new(&mut v, self.b as u32, self.h as u32);
        e.set_compression(png::Compression::Fast);
        if self.dpi.0 > 0. && self.dpi.1 > 0. { let m = |d: f32| (d as f64 / 0.0254).round() as u32; e.set_pixel_dims(Some(png::PixelDimensions { xppu: m(self.dpi.0), yppu: m(self.dpi.1), unit: png::Unit::Meter })) }
        let (farbe, tiefe) = if self.sw { (png::ColorType::Grayscale, png::BitDepth::One) } else { (match self.k { 1 => png::ColorType::Grayscale, 3 => png::ColorType::Rgb, _ => png::ColorType::Rgba }, png::BitDepth::Eight) };
        e.set_color(farbe); e.set_depth(tiefe); let mut w = e.write_header().map_err(|e| e.to_string())?;
        if self.sw { w.write_image_data(&self.bits(false)) } else { w.write_image_data(&self.px) }.map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?; Ok(v)
    }
    pub fn bmp(&self) -> Result<Vec<u8>, String> {
        let f = self.clone().zu_farbe(); let breit = (f.b * 3).div_ceil(4) * 4; let n = breit * f.h; let mut v = Vec::with_capacity(54 + n); let m = |d: f32| ((d as f64 / 0.0254).round() as i32).to_le_bytes();
        v.extend(b"BM"); v.extend((54 + n as u32).to_le_bytes()); v.extend([0; 4]); v.extend(54u32.to_le_bytes()); v.extend(40u32.to_le_bytes()); v.extend((f.b as i32).to_le_bytes()); v.extend((f.h as i32).to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(24u16.to_le_bytes()); v.extend([0; 4]); v.extend((n as u32).to_le_bytes()); v.extend(m(self.dpi.0)); v.extend(m(self.dpi.1)); v.extend([0; 8]);
        for y in (0..f.h).rev() { for p in f.zeile(y).chunks_exact(3) { v.extend([p[2], p[1], p[0]]) } v.resize(v.len() + breit - f.b * 3, 0) }
        Ok(v)
    }
    /// Zeilenweise gepackte Bits, höchstes Bit links. `schwarz_eins`: 1 bedeutet Schwarz
    pub fn bits(&self, schwarz_eins: bool) -> Vec<u8> {
        let zb = self.b.div_ceil(8); let mut v = vec![0u8; zb * self.h]; let k = self.k; let um = if schwarz_eins { 0xff } else { 0 };
        v.par_chunks_mut(zb).enumerate().for_each(|(y, z)| { for (x, p) in self.zeile(y).chunks_exact(k).enumerate() { if (p[0] >= 128) != schwarz_eins { z[x / 8] |= 0x80 >> (x % 8) } } let _ = um; });
        v
    }
    pub fn aus_bits(b: usize, h: usize, d: &[u8], schwarz_eins: bool) -> Option<Self> {
        let zb = b.div_ceil(8); if d.len() < zb * h || b == 0 || h == 0 { return None } let mut px = vec![0u8; b * h];
        px.par_chunks_mut(b).enumerate().for_each(|(y, z)| for (x, p) in z.iter_mut().enumerate() { let e = d[y * zb + x / 8] & (0x80 >> (x % 8)) != 0; *p = if e != schwarz_eins { 255 } else { 0 } });
        Some(Self { b, h, k: 1, px, dpi: (0., 0.), herkunft: Herkunft::Unbekannt, sw: true })
    }
}

/// Grösser als `MAX_PUNKTE` wird kein Bild, auch nicht beim Vergrössern; die Form bleibt
pub fn begrenzt(b: usize, h: usize) -> (usize, usize) { let p = b as f64 * h as f64; if p <= MAX_PUNKTE as f64 { return (b, h) } let f = (MAX_PUNKTE as f64 / p).sqrt(); (((b as f64 * f) as usize).max(1), ((h as f64 * f) as usize).max(1)) }
/// Je Zielpunkt: erster Quellpunkt und Gewichte
fn gewichte(q: usize, z: usize) -> Vec<(usize, Vec<f32>)> {
    let f = q as f64 / z as f64;
    (0..z).map(|i| {
        if f <= 1. { let m = ((i as f64 + 0.5) * f - 0.5).clamp(0., q as f64 - 1.); let a = m.floor() as usize; let r = (m - a as f64) as f32; return if a + 1 < q { (a, vec![1. - r, r]) } else { (a, vec![1.]) } }
        let (v, e) = (i as f64 * f, ((i + 1) as f64 * f).min(q as f64)); let a = v.floor() as usize; let b = (e.ceil() as usize).min(q).max(a + 1);
        let mut g: Vec<f32> = (a..b).map(|p| ((p as f64 + 1.).min(e) - (p as f64).max(v)).max(0.) as f32).collect(); let s: f32 = g.iter().sum(); g.iter_mut().for_each(|w| *w /= s); (a, g)
    }).collect()
}

pub fn datei_lesen(p: &Path, max: u64) -> Result<Vec<u8>, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?; let m = f.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() { return Err(crate::texte::t("Keine gewöhnliche Datei").into()) } if m.len() > max { return Err(crate::texte::t("Datei zu gross").into()) }
    let mut v = Vec::with_capacity(m.len() as usize); f.take(max + 1).read_to_end(&mut v).map_err(|e| e.to_string())?; if v.len() as u64 > max { return Err(crate::texte::t("Datei zu gross").into()) } Ok(v)
}

/// Auflösung aus den Kopfdaten von JPEG (JFIF, sonst Exif), PNG, BMP oder TIFF; (0, 0), wenn keine angegeben ist
pub fn aufloesung(d: &[u8]) -> (f32, f32) {
    let be = |i: usize| d.get(i..i + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())); let nah = |x: f32| if (x - x.round()).abs() < 0.02 { x.round() } else { x };
    if d.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i + 4 <= d.len() && d[i] == 0xff {
            let m = d[i + 1]; if m == 0xff { i += 1; continue } if m == 0xda || m == 0xd9 { break } let n = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize; let s = d.get(i + 4..i + 2 + n.max(2)).unwrap_or(&[]);
            if m == 0xe0 && s.len() >= 12 && s.starts_with(b"JFIF\0") { let (x, y) = (u16::from_be_bytes([s[8], s[9]]) as f32, u16::from_be_bytes([s[10], s[11]]) as f32); match s[7] { 1 if x > 0. && y > 0. => return (x, y), 2 if x > 0. && y > 0. => return (nah(x * 2.54), nah(y * 2.54)), _ => {} } }
            if m == 0xe1 && s.starts_with(b"Exif\0\0") { let a = tiff_aufloesung(&s[6..]); if a.0 > 0. { return a } }
            i += 2 + n.max(2);
        }
        return (0., 0.);
    }
    if d.starts_with(b"\x89PNG") {
        let mut i = 8; while let Some(n) = be(i) { if d.get(i + 4..i + 8) == Some(b"pHYs") { if let (Some(x), Some(y), Some(1)) = (be(i + 8), be(i + 12), d.get(i + 16)) { return (nah(x as f32 * 0.0254), nah(y as f32 * 0.0254)) } } if d.get(i + 4..i + 8) == Some(b"IDAT") { break } i = i.saturating_add(12 + n as usize) }
        return (0., 0.);
    }
    if d.starts_with(b"BM") && d.len() > 46 { let l = |i: usize| i32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as f32; return (nah(l(38) * 0.0254), nah(l(42) * 0.0254)) }
    if d.starts_with(b"II") || d.starts_with(b"MM") { return tiff_aufloesung(d) }
    (0., 0.)
}
fn tiff_aufloesung(d: &[u8]) -> (f32, f32) {
    let k = d.starts_with(b"II"); let u2 = |i: usize| d.get(i..i + 2).map(|b| { let b = b.try_into().unwrap(); if k { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) } }); let u4 = |i: usize| d.get(i..i + 4).map(|b| { let b = b.try_into().unwrap(); if k { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } });
    let Some(a) = u4(4).map(|a| a as usize) else { return (0., 0.) }; let Some(n) = u2(a) else { return (0., 0.) }; let (mut x, mut y, mut e) = (0., 0., 2);
    for i in 0..n as usize { let p = a + 2 + i * 12; let bruch = || { let o = u4(p + 8)? as usize; let (z, n) = (u4(o)?, u4(o + 4)?); (n > 0).then(|| z as f32 / n as f32) }; match u2(p) { Some(282) => x = bruch().unwrap_or(0.), Some(283) => y = bruch().unwrap_or(0.), Some(296) => e = u2(p + 8).unwrap_or(2), None => break, _ => {} } }
    if e == 3 { (x * 2.54, y * 2.54) } else if e == 1 { (0., 0.) } else { (x, y) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Prüfseite: weiss mit schwarzen „Zeilen“ und einem farbigen Feld
    pub fn seite(b: usize, h: usize) -> Bild {
        let mut s = Bild::neu(b, h, 3).dpi(100., 100.);
        for y in 0..h { for x in 0..b { let i = (y * b + x) * 3; if y > h / 10 && y < h * 9 / 10 && x > b / 10 && x < b * 9 / 10 && y % 20 < 8 && (x / 3) % 4 != 0 { s.px[i..i + 3].fill(20) } if y > h / 2 && y < h * 6 / 10 && x > b / 4 && x < b / 2 { s.px[i..i + 3].copy_from_slice(&[200, 60, 40]) } } }
        s
    }
    #[test] fn arten() {
        let s = seite(200, 280); assert_eq!(s.inhalt(), Art::Farbe); assert_eq!(s.clone().zu_grau().inhalt(), Art::Grau); assert_eq!(s.clone().zu_sw(0).inhalt(), Art::Sw); let g = s.zu_sw(0).zu_farbe(); assert_eq!((g.k, g.inhalt()), (3, Art::Sw));
    }
    #[test] fn lesen_und_schreiben() {
        let s = seite(203, 111).dpi(300., 200.);
        for d in [s.png().unwrap(), s.bmp().unwrap()] { let r = Bild::lesen(&d).unwrap(); assert_eq!(r.px, s.px); assert_eq!(r.dpi, (300., 200.)) }
        let r = Bild::lesen(&s.jpeg(90).unwrap()).unwrap(); assert_eq!((r.b, r.h, r.k, r.dpi, r.herkunft), (203, 111, 3, (300., 200.), Herkunft::Jpeg));
        let sw = s.clone().zu_sw(0); let r = Bild::lesen(&sw.png().unwrap()).unwrap(); assert!(r.sw); assert_eq!(r.px, sw.px);
        assert_eq!(Bild::aus_bits(203, 111, &sw.bits(false), false).unwrap().px, sw.px); assert_eq!(Bild::aus_bits(203, 111, &sw.bits(true), true).unwrap().px, sw.px);
        assert!(Bild::lesen(b"nichts").is_err());
    }
    #[test] fn groessen() {
        let s = seite(400, 200).dpi(300., 300.); let k = s.miniatur(100); assert_eq!((k.b, k.h, k.dpi.0), (100, 50, 75.)); let g = s.groesse(800, 400); assert_eq!(g.dpi.0, 600.); assert_eq!(s.groesse(400, 200).px, s.px);
        let w = Bild::neu(333, 77, 1).groesse(50, 11); assert!(w.px.iter().all(|&p| p == 255));
    }
}
