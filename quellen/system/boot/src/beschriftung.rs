// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Beschriftungen des Bootmenüs, die erst auf dem PC bekannt sind (Datum eines Standes, Name eines anderen Systems), als Bild in Figtree.
//! Mit Secure Boot lädt GRUB nur seine eingebaute Schrift; die festen Beschriftungen liegen als fertige Bilder bei (quellen/grafik/boot.py).
//! Masse wie dort: 944 × 40, links ein Zeichen ab 12, Text ab 66 in Grösse 26, Grundlinie 29, rechts eine kleinere Angabe.
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use std::{fs, io, path::Path};

const B: usize = 944; const H: usize = 40; const LINKS: f32 = 66.0; const EINZUG: usize = 12; const RAND: f32 = 2.0; const ABSTAND: f32 = 24.0; const GRUND: f32 = 29.0; const GROSS: f32 = 26.0; const KLEIN: f32 = 21.0; const BLASS: [u8; 3] = [0xAE, 0xB9, 0xDF];
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Zeichen { #[default] Start, Uhr, Staende, Laufwerk }
impl Zeichen { fn bild(self) -> &'static [u8] { match self { Self::Start => include_bytes!("../zeichen/start.png"), Self::Uhr => include_bytes!("../zeichen/uhr.png"), Self::Staende => include_bytes!("../zeichen/staende.png"), Self::Laufwerk => include_bytes!("../zeichen/laufwerk.png") } } }
/// Eine Zeile des Menüs: `fett` steht halbfett vor `text`, `rechts` klein und blass am rechten Rand
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Zeile { pub zeichen: Zeichen, pub fett: String, pub text: String, pub rechts: String }
impl Zeile { pub fn neu(zeichen: Zeichen, text: &str) -> Self { Self { zeichen, text: text.into(), ..Default::default() } } }
pub struct Schriften { normal: FontVec, fett: FontVec }
impl Schriften { pub fn laden(o: &Path) -> Option<Self> { let l = |n: &str| FontVec::try_from_vec(fs::read(o.join(n)).ok()?).ok(); Some(Self { normal: l("Figtree-Regular.ttf")?, fett: l("Figtree-SemiBold.ttf")? }) } }

fn breite(f: &FontVec, gross: f32, t: &str) -> f32 { let s = f.as_scaled(massstab(f, gross)); let mut x = 0.0; let mut vor = None; for c in t.chars() { let g = f.glyph_id(c); if let Some(v) = vor { x += s.kern(v, g) } x += s.h_advance(g); vor = Some(g) } x }
/// ab_glyph misst die Höhe der ganzen Zeile, gemeint ist hier die Schriftgrösse
fn massstab(f: &FontVec, gross: f32) -> PxScale { PxScale::from(gross * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0)) }
fn platz(s: &Schriften, z: &Zeile) -> f32 { B as f32 - LINKS - RAND - if z.rechts.is_empty() { 0.0 } else { breite(&s.normal, KLEIN, &z.rechts) + ABSTAND } }
/// Hat der ganze Text Platz, ohne „…“?
#[cfg(test)]
pub fn passt(s: &Schriften, z: &Zeile) -> bool { breite(&s.fett, GROSS, &z.fett) + breite(&s.normal, GROSS, &z.text) <= platz(s, z) }
/// Nur Zeichen, die es in der Schrift gibt: Den Namen eines fremden Systems gibt jemand anderes vor, und neben einem Bild zeigt GRUB seinen eigenen Text nicht. Bleibt nichts übrig, gilt `ersatz`
pub fn lesbar(s: &Schriften, text: &str, ersatz: &str) -> String { let t: String = text.chars().filter(|c| !c.is_control() && s.normal.glyph_id(*c).0 != 0).collect(); let t = t.split_whitespace().collect::<Vec<_>>().join(" "); if t.chars().any(char::is_alphanumeric) { t } else { ersatz.into() } }
/// `None`, wenn ein Zeichen in der Schrift fehlt
pub fn zeichnen(s: &Schriften, z: &Zeile) -> Option<Vec<u8>> {
    if z.fett.chars().any(|c| s.fett.glyph_id(c).0 == 0) || z.text.chars().chain(z.rechts.chars()).any(|c| s.normal.glyph_id(c).0 == 0) || z.fett.is_empty() && z.text.trim().is_empty() { return None }
    let platz = platz(s, z); let mut text = z.text.clone(); let vorn = breite(&s.fett, GROSS, &z.fett); let normal = |t: &str| breite(&s.normal, GROSS, t);
    if vorn + normal(&text) > platz { while !text.is_empty() && vorn + normal(&text) + normal("…") > platz { text.pop(); } text = text.trim_end().to_owned() + "…" }
    let mut bild = vec![0u8; B * H * 4]; let mut malen = |f: &FontVec, gross: f32, mut x: f32, t: &str, farbe: [u8; 3]| -> f32 {
        let m = massstab(f, gross); let sf = f.as_scaled(m); let mut vor = None;
        for c in t.chars() {
            let g = f.glyph_id(c); if let Some(v) = vor { x += sf.kern(v, g) }
            if let Some(o) = f.outline_glyph(g.with_scale_and_position(m, ab_glyph::point(x, GRUND))) { let r = o.px_bounds(); o.draw(|a, b, d| { let (p, q) = (r.min.x as i32 + a as i32, r.min.y as i32 + b as i32); if (0..B as i32).contains(&p) && (0..H as i32).contains(&q) { let i = (q as usize * B + p as usize) * 4; bild[i..i + 3].copy_from_slice(&farbe); bild[i + 3] = bild[i + 3].saturating_add((d * 255.0).round() as u8) } }) }
            x += sf.h_advance(g); vor = Some(g);
        } x
    };
    let x = malen(&s.fett, GROSS, LINKS, &z.fett, [255; 3]); malen(&s.normal, GROSS, x, &text, [255; 3]); if !z.rechts.is_empty() { malen(&s.normal, KLEIN, B as f32 - RAND - breite(&s.normal, KLEIN, &z.rechts), &z.rechts, BLASS); }
    let mut l = png::Decoder::new(io::Cursor::new(z.zeichen.bild())).read_info().ok()?; let mut d = vec![0; l.output_buffer_size()?]; let i = l.next_frame(&mut d).ok()?; if i.color_type != png::ColorType::Rgba || i.bit_depth != png::BitDepth::Eight { return None } let (zb, zh) = (i.width as usize, i.height as usize); let y0 = (H - zh) / 2;
    for y in 0..zh { bild[((y + y0) * B + EINZUG) * 4..][..zb * 4].copy_from_slice(&d[y * zb * 4..][..zb * 4]) }
    Some(bild)
}
/// Name der Klasse, unter der GRUB das Bild findet: hängt nur vom Inhalt ab, damit gleiche Zeilen gleiche Dateien behalten. Die 2 steht für dieses Aussehen: Bilder der früheren Fassung gelten nicht mehr
pub fn klasse(z: &Zeile) -> String { let mut h = 0xcbf2_9ce4_8422_2325u64; for b in [2, z.zeichen as u8].into_iter().chain(z.fett.bytes()).chain([0]).chain(z.text.bytes()).chain([0]).chain(z.rechts.bytes()) { h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3) } format!("sx-x-{h:016x}") }
pub fn speichern(p: &Path, bild: &[u8]) -> io::Result<()> {
    let neu = p.with_extension("neu"); let mut e = png::Encoder::new(io::BufWriter::new(fs::File::create(&neu)?), B as u32, H as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(io::Error::other)?; w.write_image_data(bild).map_err(io::Error::other)?; w.finish().map_err(io::Error::other)?; fs::rename(neu, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s() -> Schriften { Schriften::laden(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schrift")).unwrap() }
    /// Mit BILD_NACH schreibt der Test die Bilder zum Ansehen
    #[test] fn wie_die_fertigen() {
        let s = s(); let b = zeichnen(&s, &Zeile { fett: "SuisseTux".into(), ..Zeile::neu(Zeichen::Uhr, " mit älterem Kernel") }).unwrap(); if let Some(o) = std::env::var_os("BILD_NACH") { let o = Path::new(&o); speichern(&o.join("eigen.png"), &b).unwrap(); speichern(&o.join("stand.png"), &zeichnen(&s, &Zeile::neu(Zeichen::Uhr, "Geprüfter Stand, 30.12.2026, 14:05")).unwrap()).unwrap(); speichern(&o.join("windows.png"), &zeichnen(&s, &Zeile::neu(Zeichen::Laufwerk, "Windows 11")).unwrap()).unwrap() }
        let mut r = png::Decoder::new(io::BufReader::new(fs::File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../boot/menue/de/sx-alt.png")).unwrap())).read_info().unwrap(); let mut d = vec![0; r.output_buffer_size().unwrap()]; let i = r.next_frame(&mut d).unwrap(); assert_eq!((i.width, i.height), (B as u32, H as u32)); let k = i.color_type.samples();
        let rand = |d: &[u8], k: usize| (0..B).rev().find(|x| (0..H).any(|y| d[(y * B + x) * k + k - 1] > 100)).unwrap() as i32; let hoch = |d: &[u8], k: usize| (0..H).find(|y| (0..B).any(|x| d[(y * B + x) * k + k - 1] > 100)).unwrap() as i32;
        assert!((rand(&b, 4) - rand(&d, k)).abs() <= 3, "{} {}", rand(&b, 4), rand(&d, k)); assert!((hoch(&b, 4) - hoch(&d, k)).abs() <= 1);
    }
    #[test] fn grenzen() {
        let s = s(); let z = |t: &str| Zeile::neu(Zeichen::Laufwerk, t); assert!(zeichnen(&s, &z("漢字")).is_none() && zeichnen(&s, &z(" ")).is_none()); let lang = zeichnen(&s, &z(&"Wort ".repeat(60))).unwrap(); assert!((0..H).all(|y| lang[(y * B + B - 1) * 4 + 3] == 0));
        assert_eq!(klasse(&z("a")), klasse(&z("a"))); let fett = Zeile { fett: "a".into(), text: String::new(), ..z("") }; let rechts = Zeile { rechts: "a".into(), ..z("") }; assert!(klasse(&fett) != klasse(&z("a")) && klasse(&rechts) != klasse(&z("a")) && klasse(&Zeile::neu(Zeichen::Uhr, "a")) != klasse(&z("a")));
        // Langer Text läuft nie in die Angabe rechts
        let b = zeichnen(&s, &Zeile { rechts: "seit 01.01.2027, 09:07".into(), ..z(&"Wort ".repeat(60)) }).unwrap(); let ab = B - RAND as usize - breite(&s.normal, KLEIN, "seit 01.01.2027, 09:07").ceil() as usize; assert!((0..H).all(|y| (ab - 16..ab - 2).all(|x| b[(y * B + x) * 4 + 3] == 0)));
        for (a, b) in [("漢字", "Linux"), ("漢字 Linux", "Linux"), ("Fedora\u{7} 44", "Fedora 44"), ("  ", "Linux")] { let l = lesbar(&s, a, "Linux"); assert_eq!(l, b); assert!(zeichnen(&s, &z(&l)).is_some()) }
    }
}
