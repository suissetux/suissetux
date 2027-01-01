// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Benutzerbilder: laden, quadratisch zuschneiden, rund zeigen. Gespeichert wird immer dasselbe Mass (`benutzer::KANTE`), ohne Angaben aus der Vorlage.
use crate::benutzer::{KANTE, PUNKTE};
use iced::widget::image::Handle;
use image::{DynamicImage, ImageDecoder, RgbImage, imageops::{self, FilterType}};
use std::{path::{Path, PathBuf}, sync::Arc, time::SystemTime};

/// Bilder zur Auswahl aus dem Paket suissetux-desktop
pub const ORDNER: &str = "/usr/share/suissetux/benutzerbilder";
/// Grösser wird keine Vorlage behalten; für 512 Punkte genügt es auch beim stärksten Vergrössern
const VORLAGE: u32 = 2048;

/// Fertiges Bild: rohe Bildpunkte (RGB), `KANTE` mal `KANTE`
#[derive(Clone, PartialEq)]
pub struct Gesicht(pub Arc<Vec<u8>>);
impl std::fmt::Debug for Gesicht { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Gesicht") } }
impl Gesicht {
    fn aus(b: RgbImage) -> Self { let v = b.into_raw(); debug_assert_eq!(v.len(), PUNKTE); Self(Arc::new(v)) }
    pub fn rund(&self, px: u32) -> Option<Handle> { Some(rund(&RgbImage::from_raw(KANTE, KANTE, self.0.to_vec())?, px)) }
}
/// Kreis mit weichem Rand, gleich im Bild: Ohne Grafikkarte kann iced Bilder nicht runden
pub fn rund(b: &RgbImage, px: u32) -> Handle {
    let k = b.width().min(b.height()); let klein = if (b.width(), b.height()) == (px, px) { b.clone() } else { imageops::resize(&*imageops::crop_imm(b, (b.width() - k) / 2, (b.height() - k) / 2, k, k), px, px, FilterType::Triangle) };
    let r = px as f32 / 2.0; let mut aus = Vec::with_capacity((px * px * 4) as usize);
    for (x, y, p) in klein.enumerate_pixels() { let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r); let a = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0); aus.extend([p.0[0], p.0[1], p.0[2], (a * 255.0) as u8]) }
    Handle::from_rgba(px, px, aus)
}
/// Datei öffnen, aufrecht drehen (Handyfotos) und Durchsichtiges auf hellen Grund legen
pub fn oeffnen(p: &Path) -> Option<RgbImage> {
    let mut d = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?; let lage = d.orientation().ok(); let mut b = DynamicImage::from_decoder(d).ok()?; if let Some(l) = lage { b.apply_orientation(l) }
    if b.width().max(b.height()) > VORLAGE { b = b.resize(VORLAGE, VORLAGE, FilterType::Triangle) }
    if !b.color().has_alpha() { return Some(b.into_rgb8()) } let b = b.into_rgba8(); const GRUND: [u32; 3] = [0xe6, 0xee, 0xf7];
    Some(RgbImage::from_fn(b.width(), b.height(), |x, y| { let p = b.get_pixel(x, y).0; let a = p[3] as u32; image::Rgb(std::array::from_fn(|i| ((p[i] as u32 * a + GRUND[i] * (255 - a)) / 255) as u8)) }))
}

/// Vorlage mit dem Ausschnitt, den der Mensch wählt: Mitte (0 bis 1) und Vergrösserung
#[derive(Clone)]
pub struct Quelle { bild: Arc<RgbImage>, x: f32, y: f32, pub zoom: f32 }
impl std::fmt::Debug for Quelle { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Quelle {:.3} {:.3} {:.2}", self.x, self.y, self.zoom) } }
impl Quelle {
    pub const ZOOM: (f32, f32) = (1.0, 4.0);
    pub fn neu(bild: Arc<RgbImage>) -> Option<Self> { (bild.width().min(bild.height()) >= 32).then_some(Self { bild, x: 0.5, y: 0.5, zoom: 1.0 }) }
    fn kante(&self) -> f32 { self.bild.width().min(self.bild.height()) as f32 / self.zoom.clamp(Self::ZOOM.0, Self::ZOOM.1) }
    fn halten(&mut self) { let k = self.kante() / 2.0; let r = |w: f32, ganz: f32| w.clamp(k / ganz, 1.0 - k / ganz); (self.x, self.y) = (r(self.x, self.bild.width() as f32), r(self.y, self.bild.height() as f32)) }
    pub fn zoomen(&mut self, z: f32) { self.zoom = z.clamp(Self::ZOOM.0, Self::ZOOM.1); self.halten() }
    /// In Teilen des sichtbaren Ausschnitts: Das Bild folgt dem Zeiger
    pub fn schieben(&mut self, dx: f32, dy: f32) { let k = self.kante(); self.x -= dx * k / self.bild.width() as f32; self.y -= dy * k / self.bild.height() as f32; self.halten() }
    fn schnitt(&self, px: u32, art: FilterType) -> RgbImage {
        let (b, h, k) = (self.bild.width() as f32, self.bild.height() as f32, self.kante()); let kk = (k.round() as u32).clamp(1, self.bild.width().min(self.bild.height()));
        let l = |m: f32, ganz: f32| ((m * ganz - k / 2.0).round().max(0.0) as u32).min(ganz as u32 - kk); imageops::resize(&*imageops::crop_imm(&*self.bild, l(self.x, b), l(self.y, h), kk, kk), px, px, art)
    }
    pub fn probe(&self, px: u32) -> Handle { rund(&self.schnitt(px, FilterType::Triangle), px) }
    pub fn fertig(&self) -> Gesicht { Gesicht::aus(self.schnitt(KANTE, FilterType::CatmullRom)) }
}
/// Bild zur Auswahl: ganz, denn es ist schon quadratisch
pub fn vorlage(p: &Path) -> Option<Gesicht> { Quelle::neu(Arc::new(oeffnen(p)?)).map(|q| q.fertig()) }
/// Alle Bilder zur Auswahl, geordnet nach Dateinamen
pub fn vorlagen(ordner: &Path) -> Vec<(PathBuf, Handle)> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(ordner).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect(); v.sort();
    let teil = v.len().div_ceil(4).max(1); std::thread::scope(|s| v.chunks(teil).map(|t| s.spawn(|| t.iter().filter_map(|p| Some((p.clone(), rund(&oeffnen(p)?, 192)))).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|f| f.join().unwrap_or_default()).collect())
}
/// Merkmal für ein Bild samt Änderungszeit: Ein neues Bild unter gleichem Namen erscheint sofort
pub fn schluessel(p: &Path) -> Option<String> { let m = std::fs::metadata(p).ok().filter(|m| m.is_file() && m.len() < 20_000_000)?; let z = m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?; Some(format!("gesicht {} {}", z.as_millis(), p.display())) }
pub fn aus_schluessel(s: &str) -> Option<Handle> { let p = s.strip_prefix("gesicht ")?.split_once(' ')?.1; Some(rund(&oeffnen(Path::new(p))?, 192)) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Links rot, rechts blau
    fn quer() -> Quelle { Quelle::neu(Arc::new(RgbImage::from_fn(400, 200, |x, _| if x < 200 { image::Rgb([250, 0, 0]) } else { image::Rgb([0, 0, 250]) }))).unwrap() }
    fn farbe(q: &Quelle, x: u32) -> [u8; 3] { q.schnitt(64, FilterType::Triangle).get_pixel(x, 32).0 }
    #[test] fn ausschnitt() {
        let mut q = quer(); assert_eq!((farbe(&q, 4), farbe(&q, 60)), ([250, 0, 0], [0, 0, 250])); q.schieben(5.0, 3.0); assert_eq!(farbe(&q, 60), [250, 0, 0], "nach rechts ziehen zeigt die linke Seite"); q.schieben(-9.0, 0.0); assert_eq!(farbe(&q, 4), [0, 0, 250]);
        q.zoomen(99.0); assert_eq!(q.zoom, 4.0); q.schieben(-99.0, -99.0); assert_eq!(q.fertig().0.len(), PUNKTE); q.zoomen(0.0); assert_eq!(q.zoom, 1.0); assert_eq!(farbe(&q, 4), [0, 0, 250]);
        assert!(Quelle::neu(Arc::new(RgbImage::new(31, 500))).is_none()); assert_eq!(quer().fertig(), quer().fertig());
    }
    #[test] fn kreis() {
        let Handle::Rgba { width, height, pixels, .. } = rund(&RgbImage::from_pixel(90, 60, image::Rgb([9, 9, 9])), 40) else { panic!() }; assert_eq!((width, height, pixels.len()), (40, 40, 6400)); let a = |x: usize, y: usize| pixels[(y * 40 + x) * 4 + 3];
        assert_eq!((a(0, 0), a(20, 20), a(39, 39), a(20, 1)), (0, 255, 0, 255));
    }
    #[test] fn dateien() {
        let o = std::env::temp_dir().join(format!("sui-gesicht-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let p = o.join("a.png");
        image::RgbaImage::from_pixel(50, 80, image::Rgba([0, 0, 0, 0])).save(&p).unwrap(); assert_eq!(oeffnen(&p).unwrap().get_pixel(0, 0).0, [0xe6, 0xee, 0xf7]); assert_eq!(vorlage(&p).unwrap().0.len(), PUNKTE);
        std::fs::write(o.join("b.png"), b"kein Bild").unwrap(); std::fs::write(o.join("c.txt"), b"x").unwrap(); assert_eq!(vorlagen(&o).len(), 1); let s = schluessel(&p).unwrap(); assert!(aus_schluessel(&s).is_some() && schluessel(&o).is_none() && aus_schluessel("x").is_none()); std::fs::remove_dir_all(&o).unwrap();
    }
}
