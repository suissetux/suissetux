// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeichnet das erste Bild des Startbilds (Nachthimmel und Berge) in der Grösse des Bildschirms, genau wie suissetux.script.
//! GRUB zeigt es sofort, danach übernimmt Plymouth dasselbe Bild an derselben Stelle, und das Logo tritt darin hervor: keine schwarze Lücke, kein Sprung.
// SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io, path::Path};

/// Bild mit vier Kanälen je Punkt (RGBA)
pub struct Bild { pub b: usize, pub h: usize, pub p: Vec<u8> }
impl Bild {
    pub fn laden(d: &Path) -> io::Result<Bild> {
        let mut l = png::Decoder::new(io::BufReader::new(fs::File::open(d)?)); l.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut l = l.read_info().map_err(io::Error::other)?; let mut p = vec![0; l.output_buffer_size().ok_or_else(|| io::Error::other("Bild zu gross"))?];
        let i = l.next_frame(&mut p).map_err(io::Error::other)?;
        if i.color_type != png::ColorType::Rgba { return Err(io::Error::other("unerwartete Farbart")) }
        p.truncate(i.buffer_size()); Ok(Bild { b: i.width as usize, h: i.height as usize, p })
    }
    /// Verkleinern mit Flächenmittel, Vergrössern mit weichem Übergang; Farben mit der Deckkraft gewichtet, sonst entstehen dunkle Ränder
    pub fn skaliert(&self, b: usize, h: usize) -> Bild {
        let teile = |n: usize, z: usize| -> Vec<Vec<(usize, f32)>> { (0..z).map(|i| {
            let f = n as f32 / z as f32;
            if f >= 1.0 { let (a, e) = (i as f32 * f, (i + 1) as f32 * f); (a as usize..(e.ceil() as usize).min(n)).map(|k| (k, (e.min(k as f32 + 1.0) - a.max(k as f32)).max(0.0) / f)).collect() }
            else { let m = ((i as f32 + 0.5) * f - 0.5).clamp(0.0, n as f32 - 1.0); let k = m as usize; let r = m - k as f32; vec![(k, 1.0 - r), ((k + 1).min(n - 1), r)] }
        }).collect() };
        let (tx, ty) = (teile(self.b, b), teile(self.h, h)); let mut quer = vec![0f32; b * self.h * 4];
        for y in 0..self.h { for (x, t) in tx.iter().enumerate() { for &(k, g) in t { let q = &self.p[(y * self.b + k) * 4..][..4]; let a = q[3] as f32 * g; let z = &mut quer[(y * b + x) * 4..][..4]; for c in 0..3 { z[c] += q[c] as f32 * a } z[3] += a; } } }
        let mut p = vec![0u8; b * h * 4];
        for (y, t) in ty.iter().enumerate() { for x in 0..b {
            let mut s = [0f32; 4]; for &(k, g) in t { let q = &quer[(k * b + x) * 4..][..4]; for c in 0..4 { s[c] += q[c] * g } }
            if s[3] > 0.0 { let z = &mut p[(y * b + x) * 4..][..4]; for c in 0..3 { z[c] = (s[c] / s[3]).round() as u8 } z[3] = s[3].round() as u8; }
        } }
        Bild { b, h, p }
    }
    fn darauf(&mut self, o: &Bild, x0: i64, y0: i64) {
        for y in 0..o.h { for x in 0..o.b {
            let (zx, zy) = (x as i64 + x0, y as i64 + y0); if zx < 0 || zy < 0 || zx >= self.b as i64 || zy >= self.h as i64 { continue }
            let q = &o.p[(y * o.b + x) * 4..][..4]; let a = q[3] as u32; let z = &mut self.p[(zy as usize * self.b + zx as usize) * 4..][..4];
            for c in 0..3 { z[c] = ((q[c] as u32 * a + z[c] as u32 * (255 - a) + 127) / 255) as u8 } z[3] = 255;
        } }
    }
}
/// Gleiche Rechnung wie in suissetux.script
pub fn zeichnen(ordner: &Path, b: usize, h: usize) -> io::Result<Bild> {
    let (bf, hf) = (b as f64, h as f64); let s = (hf / 1080.0).min(bf / 1920.0).max(0.6); let (oben, unten) = ([0.051, 0.055, 0.122], [0.122, 0.114, 0.298]);
    let mut p = Vec::with_capacity(b * h * 4); for y in 0..h { let t = y as f64 / hf; let f: Vec<u8> = (0..3).map(|c| ((oben[c] * (1.0 - t) + unten[c] * t) * 255.0).round() as u8).collect(); for _ in 0..b { p.extend_from_slice(&[f[0], f[1], f[2], 255]) } }
    let mut z = Bild { b, h, p }; let d = (1242.0 * s) as usize; z.darauf(&Bild::laden(&ordner.join("schein.png"))?.skaliert(d, d), ((bf - d as f64) / 2.0) as i64, (360.0 * s - 1242.0 * s / 2.0) as i64);
    let kamm = 0.655; let m = (bf / 2560.0).max(hf * (1.0 - kamm) / 785.0); z.darauf(&Bild::laden(&ordner.join("berge.png"))?.skaliert((2560.0 * m) as usize, (800.0 * m) as usize), ((bf - 2560.0 * m) / 2.0) as i64, (hf * kamm - 9.0 * m) as i64);
    Ok(z)
}
/// Grösste Auflösung, in der GRUB das Menü zeigt. Ein grösseres Bild müsste es langsam entpacken und dann doch verkleinern
const GRUB: (usize, usize) = (1920, 1080);
/// Gezeichnet im Seitenverhältnis des Bildschirms, gespeichert höchstens so gross, wie GRUB es braucht; GRUB zieht es wieder auf den ganzen Schirm
pub fn fuer_grub(i: Bild) -> Bild { let (b, h) = (i.b.min(GRUB.0), i.h.min(GRUB.1)); if (b, h) == (i.b, i.h) { i } else { i.skaliert(b, h) } }
/// Für welchen Bildschirm die Datei gezeichnet ist: steht darin, denn die Grösse allein sagt es nicht
pub fn gezeichnet_fuer(png: &[u8]) -> Option<(usize, usize)> {
    let i = png::Decoder::new(io::Cursor::new(png)).read_info().ok()?; let i = i.info();
    let t = i.uncompressed_latin1_text.iter().find(|t| t.keyword == MERKMAL).and_then(|t| t.text.split_once('x')).and_then(|(b, h)| Some((b.parse().ok()?, h.parse().ok()?)));
    Some(t.unwrap_or((i.width as usize, i.height as usize)))
}
const MERKMAL: &str = "Bildschirm";
pub fn speichern(i: &Bild, (sb, sh): (usize, usize), ziel: &Path) -> io::Result<()> {
    let rgb: Vec<u8> = i.p.chunks_exact(4).flat_map(|q| [q[0], q[1], q[2]]).collect(); let neu = ziel.with_extension("neu");
    let mut k = png::Encoder::new(io::BufWriter::new(fs::File::create(&neu)?), i.b as u32, i.h as u32); k.set_color(png::ColorType::Rgb); k.set_depth(png::BitDepth::Eight); k.set_compression(png::Compression::Balanced);
    k.add_text_chunk(MERKMAL.into(), format!("{sb}x{sh}")).map_err(io::Error::other)?; let mut k = k.write_header().map_err(io::Error::other)?; k.write_image_data(&rgb).map_err(io::Error::other)?; k.finish().map_err(io::Error::other)?; fs::rename(neu, ziel)
}
/// Auflösung des eingebauten, sonst des ersten angeschlossenen Bildschirms
pub fn bildschirm(drm: &Path) -> (usize, usize) { angeschlossen(drm).unwrap_or((1920, 1080)) }
pub fn angeschlossen(drm: &Path) -> Option<(usize, usize)> {
    let mut a: Vec<_> = fs::read_dir(drm).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| fs::read_to_string(p.join("status")).is_ok_and(|s| s.trim() == "connected")).collect();
    a.sort_by_key(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); (!n.contains("eDP") && !n.contains("LVDS"), n) });
    a.iter().find_map(|p| { let m = fs::read_to_string(p.join("modes")).ok()?; let (b, h) = m.lines().next()?.split_once('x')?; Some((b.parse().ok()?, h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?)) })
        .filter(|&(b, h)| (640..=7680).contains(&b) && (480..=4320).contains(&h))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn groessen_und_lage() {
        let o = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../boot/bilder");
        for (b, h) in [(1920, 1080), (2560, 1600), (3440, 1440), (1024, 768), (1080, 1920)] {
            let i = zeichnen(&o, b, h).unwrap(); assert_eq!((i.b, i.h, i.p.len()), (b, h, b * h * 4));
            // oben Nachthimmel, zuunterst überall Berge (kein Streifen Himmel darunter), am Kamm deutlich heller als der Himmel
            let f = |x: usize, y: usize| { let q = &i.p[(y * b + x) * 4..][..3]; (q[0] as i32, q[1] as i32, q[2] as i32) }; assert!(f(5, 5).2 < 45, "{b}x{h}");
            let himmel = f(5, h * 6 / 10).2; for x in [5, b / 3, b / 2, b - 5] { let hell = (h * 65 / 100..h * 9 / 10).map(|y| f(x, y).2).max().unwrap(); assert!(hell > himmel + 40, "{b}x{h} {x}: {hell} {himmel}") }
            let rand: std::collections::HashSet<_> = (0..b).step_by(7).map(|x| f(x, h - 1)).collect(); assert!(rand.len() > 8, "{b}x{h}: unten fehlen die Berge");
        }
    }
    #[test] fn hoechstens_so_gross_wie_grub() {
        let o = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../boot/bilder"); let d = std::env::temp_dir().join(format!("start-{}.png", std::process::id()));
        for (s, g) in [((3440, 1440), (1920, 1080)), ((2560, 1600), (1920, 1080)), ((1366, 768), (1366, 768)), ((1080, 1920), (1080, 1080))] {
            let i = fuer_grub(zeichnen(&o, s.0, s.1).unwrap()); assert_eq!((i.b, i.h), g); speichern(&i, s, &d).unwrap(); let p = fs::read(&d).unwrap(); assert_eq!(gezeichnet_fuer(&p), Some(s)); assert!(i.p[i.p.len() - 4..] != [0, 0, 0, 0]);
        }
        fs::remove_file(&d).unwrap(); assert_eq!(gezeichnet_fuer(b"kein Bild"), None);
    }
    #[test] fn bildschirm_wahl() {
        let d = std::env::temp_dir().join(format!("drm-{}", std::process::id()));
        for (n, s, m) in [("card1-DP-1", "connected\n", "3840x2160\n1920x1080\n"), ("card1-eDP-1", "connected\n", "2560x1600\n"), ("card1-HDMI-A-1", "disconnected\n", "")] { let p = d.join(n); fs::create_dir_all(&p).unwrap(); fs::write(p.join("status"), s).unwrap(); fs::write(p.join("modes"), m).unwrap(); }
        assert_eq!(bildschirm(&d), (2560, 1600)); fs::remove_dir_all(d.join("card1-eDP-1")).unwrap(); assert_eq!(bildschirm(&d), (3840, 2160)); fs::remove_dir_all(&d).unwrap(); assert_eq!(bildschirm(&d), (1920, 1080));
    }
}
