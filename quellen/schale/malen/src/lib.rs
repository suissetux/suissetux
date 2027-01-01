// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeichnen auf dem Prozessor mit tiny-skia. Damit sieht der Desktop auf jeder Grafikkarte und auch ganz ohne gleich aus.
pub mod plan;
mod schrift;
mod symbole; pub use symbole::fensterbild;
pub use schrift::{Ausrichtung, Stil};
pub use symbole::eingebaut;
use plan::{Art, Feld, Schritt};
use std::{collections::HashMap, sync::Arc};
pub use tiny_skia::{Pixmap, PixmapMut};
use tiny_skia::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rechteck { pub x: f32, pub y: f32, pub b: f32, pub h: f32 }
impl Rechteck {
    pub const fn neu(x: f32, y: f32, b: f32, h: f32) -> Self { Self { x, y, b, h } }
    pub fn enthaelt(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.b && y < self.y + self.h }
    pub fn innen(&self, r: f32) -> Self { Self::neu(self.x + r, self.y + r, self.b - 2.0 * r, self.h - 2.0 * r) }
    pub fn mitte(&self) -> (f32, f32) { (self.x + self.b / 2.0, self.y + self.h / 2.0) }
    pub fn schnitt(&self, o: &Self) -> Self {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Self::neu(x, y, (self.x + self.b).min(o.x + o.b) - x, (self.y + self.h).min(o.y + o.h) - y)
    }
    pub fn leer(&self) -> bool { self.b <= 0.0 || self.h <= 0.0 }
}
/// Farbe mit Deckkraft 0…1
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farbe { pub r: u8, pub g: u8, pub b: u8, pub a: f32 }
impl Farbe {
    pub const fn hex(h: u32) -> Self { Self { r: (h >> 16) as u8, g: (h >> 8) as u8, b: h as u8, a: 1.0 } }
    pub fn deck(self, a: f32) -> Self { Self { a: self.a * a.clamp(0.0, 1.0), ..self } }
    /// Mischung: 0 = self, 1 = `z`
    pub fn misch(self, z: Farbe, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0); let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self { r: m(self.r, z.r), g: m(self.g, z.g), b: m(self.b, z.b), a: self.a + (z.a - self.a) * t }
    }
    fn skia(self) -> Color { Color::from_rgba8(self.r, self.g, self.b, (self.a * 255.0).round() as u8) }
    fn css(self) -> String { format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b) }
}
type Bild = Option<Arc<Pixmap>>;
/// Gemeinsame Mittel aller Flächen: Schriften, Symbole, Schatten
pub struct Mittel {
    pub(crate) schrift: schrift::Schrift,
    bilder: HashMap<(String, u32, u32), Bild>,
    schatten: HashMap<[u32; 4], Arc<Pixmap>>,
    themen: symbole::Themen,
    /// Hell oder dunkel und der Symbolsatz, für die `bilder` gilt
    dunkel: bool, wahl: ::symbole::Wahl,
    /// Ein Symbol war nicht zu finden, etwa weil eine App gerade erst installiert wird
    pub fehlte: bool,
    /// Ein Passwort steht lesbar auf dem Bildschirm; `aufraeumen` vergisst danach alles Gesetzte
    pub geheim: bool,
}
impl Default for Mittel { fn default() -> Self { Self::neu() } }
impl Mittel {
    pub fn neu() -> Self { Self { schrift: schrift::Schrift::neu(), bilder: HashMap::new(), schatten: HashMap::new(), themen: symbole::Themen::neu(false), dunkel: false, wahl: ::symbole::wahl(), fehlte: false, geheim: false } }
    /// Nach dem Wechsel hell/dunkel oder nach neu installierten Apps
    pub fn symbole_neu(&mut self, dunkel: bool) { self.bilder.clear(); self.dunkel = dunkel; self.wahl = ::symbole::wahl(); self.themen = symbole::Themen::neu(dunkel) }
    /// Nur die vergebens gesuchten Symbole nochmals suchen, auch in inzwischen neuen Ordnern
    pub fn fehlende_neu(&mut self, dunkel: bool) { self.bilder.retain(|_, b| b.is_some()); self.dunkel = dunkel; self.themen = symbole::Themen::neu(dunkel); self.fehlte = false }
    /// Hält den Speicher klein, wenn sich viel angesammelt hat
    pub fn aufraeumen(&mut self) { if self.bilder.len() > 900 { self.bilder.clear() } if self.schatten.len() > 12 { self.schatten.clear() } if std::mem::take(&mut self.geheim) { self.schrift.vergessen() } self.schrift.aufraeumen() }
    /// Schriftart des Bereichs, der gerade gezeichnet wird
    pub fn schriftart(&mut self, art: &str) { self.schrift.waehlen(art) }
    pub fn textbreite(&mut self, text: &str, stil: &Stil) -> f32 { self.schrift.satz(text, stil, 1.0).breite }
    pub fn umbruch(&mut self, text: &str, stil: &Stil, breite: f32, zeilen: usize) -> Vec<String> { self.schrift.umbruch(text, stil, breite, zeilen) }
    pub fn absatzhoehe(&mut self, text: &str, stil: &Stil, breite: f32, zeilen: usize) -> f32 { self.schrift.umbruch(text, stil, breite, zeilen).len() as f32 * stil.zeile() }
    fn symbol(&mut self, name: &str, px: u32, farbe: Option<Farbe>) -> Bild {
        // Anderer Symbolsatz oder andere Ordnerfarbe: gilt sofort überall
        if self.wahl != ::symbole::wahl() { self.symbole_neu(self.dunkel) }
        let f = farbe.map(|f| u32::from_be_bytes([1, f.r, f.g, f.b])).unwrap_or(0);
        if let Some(b) = self.bilder.get(&(name.to_string(), px, f)) { return b.clone() }
        let b = self.themen.laden(name, px, farbe.map(|f| f.css())).map(Arc::new);
        self.fehlte |= b.is_none(); self.bilder.insert((name.to_string(), px, f), b.clone());
        b
    }
    /// Bild fürs Vergrössern beim Überfahren schon bereitlegen (`groesse` in Bildpunkten)
    pub fn vorladen(&mut self, name: &str, groesse: f32) { self.symbol(name, (groesse * 1.2).round().max(1.0) as u32, None); }
    /// Prüft, ob es das Symbol gibt
    pub fn gibt_es(&mut self, name: &str) -> bool { !name.is_empty() && self.symbol(name, 32, None).is_some() }
    /// Weicher Schatten eines abgerundeten Rechtecks, in Viertelauflösung gerechnet
    fn schattenbild(&mut self, b: u32, h: u32, radius: u32, weich: u32) -> Arc<Pixmap> {
        self.schatten.entry([b, h, radius, weich]).or_insert_with(|| {
            let mut p = Pixmap::new((b + 4 * weich).max(1), (h + 4 * weich).max(1)).unwrap();
            let pfad = rundpfad(Rechteck::neu(2.0 * weich as f32, 2.0 * weich as f32, b as f32, h as f32), radius as f32);
            if let Some(pfad) = pfad { p.fill_path(&pfad, &farbig(Farbe::hex(0)), FillRule::Winding, Transform::identity(), None); }
            let (w, hh) = (p.width() as usize, p.height() as usize);
            let mut a: Vec<f32> = p.data().iter().skip(3).step_by(4).map(|v| *v as f32).collect();
            let r = (weich as usize / 2).max(1);
            for _ in 0..3 { weichzeichnen(&mut a, w, hh, r) }
            for (z, v) in p.data_mut().chunks_exact_mut(4).zip(&a) { z[3] = v.round() as u8 }
            Arc::new(p)
        }).clone()
    }
}
/// Ein Durchgang Kastenfilter waagrecht und senkrecht
fn weichzeichnen(a: &mut Vec<f32>, b: usize, h: usize, r: usize) {
    let n = (2 * r + 1) as f32;
    let mut aus = vec![0.0; a.len()];
    for y in 0..h {
        let z = &a[y * b..(y + 1) * b]; let mut s: f32 = z.iter().take(r).sum();
        for x in 0..b { if x + r < b { s += z[x + r] } if x > r { s -= z[x - r - 1] } aus[y * b + x] = s / n }
    }
    let mut s: Vec<f32> = (0..b).map(|x| (0..r.min(h)).map(|y| aus[y * b + x]).sum()).collect();
    for y in 0..h { for x in 0..b {
        if y + r < h { s[x] += aus[(y + r) * b + x] } if y > r { s[x] -= aus[(y - r - 1) * b + x] }
        a[y * b + x] = s[x] / n;
    } }
}
fn farbig(f: Farbe) -> Paint<'static> { let mut p = Paint::default(); p.set_color(f.skia()); p.anti_alias = true; p }
fn rundpfad(r: Rechteck, radius: f32) -> Option<Path> {
    if r.leer() { return None }
    let q = radius.min(r.b / 2.0).min(r.h / 2.0);
    if q <= 0.01 { return Some(PathBuilder::from_rect(Rect::from_xywh(r.x, r.y, r.b, r.h)?)) }
    let k = q * 0.447_715_3; let (x, y, u, v) = (r.x, r.y, r.x + r.b, r.y + r.h);
    let mut p = PathBuilder::new();
    p.move_to(x + q, y); p.line_to(u - q, y); p.cubic_to(u - k, y, u, y + k, u, y + q);
    p.line_to(u, v - q); p.cubic_to(u, v - k, u - k, v, u - q, v);
    p.line_to(x + q, v); p.cubic_to(x + k, v, x, v - k, x, v - q);
    p.line_to(x, y + q); p.cubic_to(x, y + k, x + k, y, x + q, y); p.close();
    p.finish()
}
/// Wohin gezeichnet wird: gleich auf ein Bild oder als Liste von Schritten
pub enum Ziel<'a> { Bild(PixmapMut<'a>), Plan(Vec<Schritt>) }
/// Zeichenfläche. Alle Masse sind logische Pixel, `s` ist die Skalierung, `o` der Versatz.
pub struct Leinwand<'a> { pub ziel: Ziel<'a>, pub s: f32, pub mittel: &'a mut Mittel, pub o: (f32, f32), schnitt: Feld }
impl<'a> Leinwand<'a> {
    pub fn bild_neu(pm: PixmapMut<'a>, s: f32, mittel: &'a mut Mittel, o: (f32, f32)) -> Self { Self { ziel: Ziel::Bild(pm), s, mittel, o, schnitt: Feld::ALLES } }
    pub fn plan_neu(s: f32, mittel: &'a mut Mittel) -> Self { Self { ziel: Ziel::Plan(vec![]), s, mittel, o: (0.0, 0.0), schnitt: Feld::ALLES } }
    pub fn plan(self) -> Vec<Schritt> { match self.ziel { Ziel::Plan(v) => v, Ziel::Bild(_) => vec![] } }
    /// Das Bild selbst, wenn unmittelbar gezeichnet wird
    pub fn pm(&mut self) -> Option<&mut PixmapMut<'a>> { match &mut self.ziel { Ziel::Bild(p) => Some(p), Ziel::Plan(_) => None } }
    pub(crate) fn text_tun(&mut self, art: Art) { self.tun(art) }
    fn tun(&mut self, art: Art) { if let Some(s) = Schritt::neu(art, self.schnitt) { match &mut self.ziel { Ziel::Plan(v) => v.push(s), Ziel::Bild(p) => s.malen(p, Feld::neu(0, 0, 0, 0)) } } }
    fn px(&self, r: Rechteck) -> Rechteck {
        // Kanten auf ganze Bildpunkte legen, damit Linien auch bei 125 % scharf sind
        let f = |v: f32| (v * self.s).round();
        let (ox, oy) = self.o; let (x, y) = (f(r.x + ox), f(r.y + oy));
        Rechteck::neu(x, y, f(r.x + ox + r.b) - x, f(r.y + oy + r.h) - y)
    }
    pub fn leeren(&mut self) { match &mut self.ziel { Ziel::Bild(p) => p.fill(Color::TRANSPARENT), Ziel::Plan(v) => v.clear() } }
    pub fn fuellen(&mut self, f: Farbe) { self.tun(Art::Fuellen(f)) }
    pub fn rund(&mut self, r: Rechteck, radius: f32, f: Farbe) { let q = self.px(r); if f.a > 0.0 && !q.leer() { self.tun(Art::Rund { q, r: radius * self.s, f }) } }
    /// Glasscheibe: ersetzt das Bild darunter, damit nur scheint, was hinter der Fläche liegt
    pub fn glas(&mut self, r: Rechteck, radius: f32, f: Farbe) { let q = self.px(r); if !q.leer() { self.tun(Art::Glas { q, r: radius * self.s, f }) } }
    /// Lichtkante innen am Rand: oben links, Mitte, unten rechts
    pub fn kante(&mut self, r: Rechteck, radius: f32, dicke: f32, f: [Farbe; 3]) { let q = self.px(r); if !q.leer() { self.tun(Art::Kante { q, r: radius * self.s, d: (dicke * self.s).round().max(1.0), f }) } }
    pub fn verlauf(&mut self, r: Rechteck, radius: f32, oben: Farbe, unten: Farbe) { let q = self.px(r); if !q.leer() { self.tun(Art::Verlauf { q, r: radius * self.s, oben, unten }) } }
    /// Rahmen innen am Rand
    pub fn rahmen(&mut self, r: Rechteck, radius: f32, dicke: f32, f: Farbe) { let q = self.px(r); if f.a > 0.0 && !q.leer() { self.tun(Art::Rahmen { q, r: radius * self.s, d: (dicke * self.s).round().max(1.0), f }) } }
    pub fn kreis(&mut self, x: f32, y: f32, radius: f32, f: Farbe) { if f.a > 0.0 && radius > 0.0 { self.tun(Art::Kreis { x: (x + self.o.0) * self.s, y: (y + self.o.1) * self.s, r: radius * self.s, f }) } }
    /// Weicher Schatten wie CSS `box-shadow: 0 dy weich farbe`
    pub fn schatten(&mut self, r: Rechteck, radius: f32, dy: f32, weich: f32, f: Farbe) {
        const T: f32 = 4.0;
        let q = self.px(r); let w = (weich * self.s / 2.0 / T).round().max(1.0);
        let b = self.mittel.schattenbild((q.b / T).round() as u32, (q.h / T).round() as u32, (radius * self.s / T).round() as u32, w as u32);
        // Das Schattenbild ist schwarz; andere Farben wären hier nicht nötig
        self.tun(Art::Skaliert { b, m: T, x: q.x - 2.0 * w * T, y: q.y - 2.0 * w * T + dy * self.s, deck: f.a })
    }
    /// Symbol aus Thema, Datei oder eingebaut (`:name`)
    pub fn symbol(&mut self, name: &str, x: f32, y: f32, groesse: f32) -> bool { self.symbol_deck(name, x, y, groesse, 1.0) }
    pub fn symbol_deck(&mut self, name: &str, x: f32, y: f32, groesse: f32, deck: f32) -> bool {
        let n = (groesse * self.s).round().max(1.0) as u32;
        let Some(b) = self.mittel.symbol(name, n, None) else { return false };
        self.bild(b, x, y, groesse, deck); true
    }
    /// Symbol um seine Mitte vergrössert; in der Bewegung wird ein Bild skaliert statt jede Zwischengrösse neu gezeichnet
    pub fn symbol_zoom(&mut self, name: &str, x: f32, y: f32, groesse: f32, faktor: f32, deck: f32) -> bool {
        if (faktor - 1.0).abs() < 0.004 { return self.symbol_deck(name, x, y, groesse, deck) }
        let n = (groesse * self.s * 1.2).round().max(1.0) as u32; let Some(b) = self.mittel.symbol(name, n, None) else { return false };
        let m = groesse * self.s * faktor / n as f32; let (mx, my) = ((x + self.o.0 + groesse / 2.0) * self.s, (y + self.o.1 + groesse / 2.0) * self.s);
        let (x, y) = (mx - b.width() as f32 * m / 2.0, my - b.height() as f32 * m / 2.0); self.tun(Art::Skaliert { b, m, x, y, deck }); true
    }
    /// Ebene, die durchscheinend und um `mitte` verkleinert aufgelegt wird (Aufgehen von Ordnern und Nachfragen)
    pub fn ebene(&mut self, deck: f32, skala: f32, mitte: (f32, f32), f: impl FnOnce(&mut Leinwand)) {
        if deck <= 0.0 { return } if deck >= 1.0 && skala == 1.0 { return f(self) }
        let alt = std::mem::replace(&mut self.ziel, Ziel::Plan(vec![])); f(self); let Ziel::Plan(plan) = std::mem::replace(&mut self.ziel, alt) else { return };
        self.tun(Art::Ebene { plan, deck, skala, x: (mitte.0 + self.o.0) * self.s, y: (mitte.1 + self.o.1) * self.s })
    }
    /// Strichsymbol im 24er-Raster, `d` ist der Pfad
    pub fn strich(&mut self, d: &str, x: f32, y: f32, groesse: f32, dicke: f32, f: Farbe) {
        let n = (groesse * self.s).round().max(1.0) as u32;
        let schluessel = format!("strich:{dicke}:{d}");
        if let Some(b) = self.mittel.symbol(&schluessel, n, Some(f)) { self.bild(b, x, y, groesse, f.a) }
    }
    fn bild(&mut self, b: Arc<Pixmap>, x: f32, y: f32, groesse: f32, deck: f32) {
        // Unverzerrt und mittig, auf ganze Bildpunkte gelegt
        let g = groesse * self.s; if deck <= 0.0 { return }
        let (x, y) = (x + self.o.0, y + self.o.1);
        let px = (x * self.s + (g - b.width() as f32) / 2.0).round() as i32; let py = (y * self.s + (g - b.height() as f32) / 2.0).round() as i32;
        self.tun(Art::Bild { b, x: px, y: py, deck })
    }
    /// Beliebiges Bild (RGBA, vormultipliziert) in ein Rechteck einpassen, Ecken gerundet
    pub fn foto(&mut self, b: &Arc<Pixmap>, r: Rechteck, radius: f32) { let q = self.px(r); if !q.leer() { self.tun(Art::Foto { b: b.clone(), q, r: radius * self.s }) } }
    /// Text; `y` ist die Mitte der Zeile. Gibt die Breite zurück.
    pub fn text(&mut self, text: &str, x: f32, y: f32, stil: &Stil) -> f32 { schrift::zeichnen(self, text, x, y, stil) }
    /// Mehrzeiliger Text ab Oberkante `y`; gibt die Höhe zurück
    pub fn absatz(&mut self, text: &str, x: f32, y: f32, breite: f32, zeilen: usize, stil: &Stil) -> f32 {
        let z = self.mittel.schrift.umbruch(text, stil, breite, zeilen); let h = stil.zeile();
        for (i, t) in z.iter().enumerate() { self.text(t, x, y + h * (i as f32 + 0.5), &Stil { breite, ..*stil }); }
        z.len() as f32 * h
    }
    /// Zeichnet `f` nur innerhalb von `r`; der Inhalt ist um `rollen` nach oben geschoben. Koordinaten bleiben dieselben.
    pub fn ausschnitt(&mut self, r: Rechteck, rollen: f32, f: impl FnOnce(&mut Leinwand)) {
        let q = self.px(r); if q.b < 1.0 || q.h < 1.0 { return }
        let (o, s) = (self.o, self.schnitt); self.o.1 -= (rollen * self.s).round() / self.s; self.schnitt = s.schnitt(Feld::um(q)); f(self); (self.o, self.schnitt) = (o, s)
    }
}
/// Liest ein SVG. Symbole fremder Apps dürfen keine anderen Dateien nachladen (`<image href="/dev/zero">` füllte sonst den Speicher); eingebettete Bilder gehen weiter
pub(crate) fn svg_baum(v: &[u8]) -> Option<resvg::usvg::Tree> {
    use resvg::usvg::{ImageHrefResolver as Bilder, Options, Resolvers, Tree};
    Tree::from_data(v, &Options::default(), &Resolvers { image_href: Bilder { resolve_data: Bilder::default_data_resolver(), resolve_string: Box::new(|_, _, _| None) } }).ok()
}
/// SVG in ein Rechteck von `b`×`h` Bildpunkten zeichnen (verzerrt, für den Hintergrund)
pub fn svg_flaeche(pm: &mut PixmapMut, svg: &str, x: f32, y: f32, b: f32, h: f32) {
    if let Some(t) = svg_baum(svg.as_bytes()) { resvg::render(&t, Transform::from_row(b / t.size().width(), 0.0, 0.0, h / t.size().height(), x, y), pm) }
}
/// Bilddatei laden und auf `b`×`h` füllend zuschneiden
pub fn bilddatei(pfad: &std::path::Path, b: u32, h: u32) -> Option<Pixmap> {
    let i = image::ImageReader::open(pfad).ok()?.with_guessed_format().ok()?.decode().ok()?;
    fuellend(i, b, h)
}
/// Der Hintergrund wird beim Start und beim Wechsel hell/dunkel gebraucht, da zählt jede Millisekunde: bei 5120x2160 rund 30 statt 270
fn fuellend(i: image::DynamicImage, b: u32, h: u32) -> Option<Pixmap> {
    use fast_image_resize as fir;
    let durchsichtig = i.color().has_alpha(); let gleich = i.width() == b && i.height() == h;
    if durchsichtig {
        let i = i.into_rgba8(); let (w, hoch) = i.dimensions(); let p = rgba(i.into_raw(), w, hoch)?; if gleich { return Some(p) }
        let quelle = fir::images::ImageRef::new(w, hoch, p.data(), fir::PixelType::U8x4).ok()?; let mut ziel = fir::images::Image::new(b, h, fir::PixelType::U8x4);
        fir::Resizer::new().resize(&quelle, &mut ziel, &fir::ResizeOptions::new().resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Bilinear)).fit_into_destination(None).use_alpha(false)).ok()?; return Pixmap::from_vec(ziel.into_vec(), IntSize::from_wh(b, h)?)
    }
    let i = i.into_rgb8(); let (w, hoch) = i.dimensions();
    let rgb = if gleich { i.into_raw() } else {
        let quelle = fir::images::ImageRef::new(w, hoch, i.as_raw(), fir::PixelType::U8x3).ok()?; let mut ziel = fir::images::Image::new(b, h, fir::PixelType::U8x3);
        fir::Resizer::new().resize(&quelle, &mut ziel, &fir::ResizeOptions::new().resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Bilinear)).fit_into_destination(None)).ok()?; ziel.into_vec()
    };
    let mut v = vec![255u8; b as usize * h as usize * 4]; for (z, q) in v.chunks_exact_mut(4).zip(rgb.chunks_exact(3)) { z[0] = q[0]; z[1] = q[1]; z[2] = q[2] } Pixmap::from_vec(v, IntSize::from_wh(b, h)?)
}
/// Kleines Bild aus Daten im Speicher: Breite und Höhe des Originals, dann des kleinen Bildes samt RGBA. Schmale Bilder werden nicht vergrössert.
pub fn kleinbild(daten: &[u8], px: u32) -> Option<((u32, u32), (u32, u32), Vec<u8>)> {
    let mut l = image::ImageReader::new(std::io::Cursor::new(daten)).with_guessed_format().ok()?; let mut g = image::Limits::default(); g.max_alloc = Some(400 << 20); g.max_image_width = Some(20_000); g.max_image_height = Some(20_000); l.limits(g);
    let i = l.decode().ok()?; let g = (i.width(), i.height()); let i = if g.0 <= px && g.1 <= px { i } else { i.thumbnail(px, px) }.to_rgba8(); Some((g, (i.width(), i.height()), i.into_raw()))
}
/// Kleines Bild einer Datei, längste Seite `px`, nach den Drehangaben der Kamera ausgerichtet
pub fn vorschau(pfad: &std::path::Path, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    use image::ImageDecoder; let mut l = image::ImageReader::open(pfad).ok()?.with_guessed_format().ok()?; let mut g = image::Limits::default(); g.max_alloc = Some(400 << 20); g.max_image_width = Some(20_000); g.max_image_height = Some(20_000); l.limits(g);
    let mut d = l.into_decoder().ok()?; let o = d.orientation().ok(); let mut i = image::DynamicImage::from_decoder(d).ok()?.thumbnail(px, px); if let Some(o) = o { i.apply_orientation(o) } let i = i.to_rgba8(); Some((i.width(), i.height(), i.into_raw()))
}
/// Rohe RGBA-Werte (nicht vormultipliziert) übernehmen
pub fn rgba(mut v: Vec<u8>, b: u32, h: u32) -> Option<Pixmap> {
    for z in v.chunks_exact_mut(4) { let a = z[3] as u16; if a < 255 { for k in &mut z[..3] { *k = ((*k as u16 * a + 127) / 255) as u8 } } }
    Pixmap::from_vec(v, IntSize::from_wh(b, h)?)
}
/// RGBA nach BGRA (wl_shm ARGB8888)
pub fn nach_bgra(d: &mut [u8]) { for z in d.chunks_exact_mut(4) { z.swap(0, 2) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zeichnet_ohne_absturz() {
        let mut m = Mittel::neu(); let mut p = Pixmap::new(200, 100).unwrap();
        let mut l = Leinwand::bild_neu(p.as_mut(), 1.25, &mut m, (0.0, 0.0));
        l.schatten(Rechteck::neu(20.0, 10.0, 100.0, 50.0), 12.0, 4.0, 20.0, Farbe::hex(0).deck(0.3));
        l.rund(Rechteck::neu(20.0, 10.0, 100.0, 50.0), 12.0, Farbe::hex(0xFFFFFF));
        assert!(l.symbol(":files", 30.0, 20.0, 24.0)); assert!(!l.symbol("gibt-es-nicht", 0.0, 0.0, 24.0));
        l.symbol_zoom(":files", 30.0, 20.0, 24.0, 1.1, 1.0); l.ebene(0.5, 0.95, (50.0, 50.0), |l| l.rund(Rechteck::neu(0.0, 0.0, 9.0, 9.0), 2.0, Farbe::hex(1)));
        l.strich("M4 7h9", 0.0, 0.0, 24.0, 2.0, Farbe::hex(0xFF0000));
        assert_eq!(p.pixel(80, 45).unwrap().alpha(), 255);
    }
    #[test] fn alle_eingebauten_gueltig() { let mut m = Mittel::neu(); for n in eingebaut() { assert!(m.symbol(&format!(":{n}"), 48, None).is_some(), "{n}") } }
    /// Eine Seite mit allem, was vorkommt; `n` ändert etwas Kleines
    fn seite(l: &mut Leinwand, n: i32) {
        l.schatten(Rechteck::neu(40.0, 30.0, 420.0, 330.0), 12.0, 14.0, 44.0, Farbe::hex(0).deck(0.22)); l.rund(Rechteck::neu(40.0, 30.0, 420.0, 330.0), 12.0, Farbe::hex(0xFFFFFF)); l.rahmen(Rechteck::neu(40.0, 30.0, 420.0, 330.0), 12.0, 1.0, Farbe::hex(0xE1E3E8));
        l.verlauf(Rechteck::neu(60.0, 40.0, 90.0, 30.0), 8.0, Farbe::hex(0xFF0000), Farbe::hex(0xFF)); l.kreis(200.0, 60.0, 11.0, Farbe::hex(0x0B5FCC).deck(0.5));
        l.ausschnitt(Rechteck::neu(60.0, 80.0, 300.0, 200.0), 33.0 + n as f32, |l| for i in 0..12 { l.text(&format!("Zeile {i} äöü"), 70.0, 90.0 + i as f32 * 24.0, &Stil::neu(14.0, 400, Farbe::hex(0x1B1B1F)).breit(200.0)); l.symbol(":files", 250.0, 80.0 + i as f32 * 24.0, 20.0); });
        l.ebene(0.6, 0.94, (250.0, 200.0), |l| { l.rund(Rechteck::neu(300.0, 100.0, 120.0, 80.0), 10.0, Farbe::hex(0x37465C)); l.text("Ordner", 310.0, 130.0, &Stil::neu(16.0, 600, Farbe::hex(0xFFFFFF))); }); l.symbol_zoom(":files", 380.0, 300.0, 32.0, 1.0 + 0.02 * n as f32, 1.0);
    }
    fn roh(p: &Pixmap) -> Vec<u8> { let mut v = p.data().to_vec(); nach_bgra(&mut v); v }
    /// Kacheln und Teilbilder müssen dasselbe ergeben wie das ganze Bild auf einmal
    #[test] fn plan_wie_direkt() {
        let mut m = Mittel::neu(); let (b, h) = (900, 700); let s = 1.75;
        let mut ganz = |n: i32| { let mut p = Pixmap::new(b, h).unwrap(); seite(&mut Leinwand::bild_neu(p.as_mut(), s, &mut m, (0.0, 0.0)), n); let mut l = Leinwand::plan_neu(s, &mut m); seite(&mut l, n); (roh(&p), l.plan()) }; let (r0, p0) = ganz(0); let (r1, p1) = ganz(1); let (_, p0b) = ganz(0);
        let feld = Feld::neu(0, 0, b as i32, h as i32); 
        // Läuft eine Kachelgrenze durch eine Rundung, weichen dort einzelne Randpunkte leicht ab
        let gleich = |a: &[u8], b: &[u8]| { let v: Vec<u8> = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).filter(|d| *d > 2).collect(); assert!(v.len() < 200 && v.iter().all(|d| *d < 64), "{} Punkte, {:?}", v.len(), v.iter().max()) }; let mut z = vec![0u8; (b * (h + 5) * 4) as usize]; plan::ausfuehren(&p0, &[feld], &mut z, b as i32, 5); let v = (5 * b * 4) as usize;
        gleich(&z[v..], &r0); assert!(z[..v].iter().all(|x| *x == 0)); assert!(plan::unterschied(&p0, &p0b, feld).is_empty());
        let u = plan::unterschied(&p0, &p1, feld); assert!(!u.is_empty() && u.iter().map(|f| f.punkte()).sum::<i64>() < feld.punkte() / 2); plan::ausfuehren(&p1, &u, &mut z, b as i32, 5); gleich(&z[v..], &r1);
    }
    /// Unter dem Glas darf vom Schatten nichts übrig sein, sonst wäre es innen dunkel; Kacheln und ganzes Bild sind gleich
    #[test] fn glas_ersetzt_was_darunter_liegt() {
        let mut m = Mittel::neu(); let (b, h) = (700u32, 600u32); let k = Rechteck::neu(60.0, 50.0, 400.0, 300.0); let f = Farbe::hex(0xF6FAFF).deck(0.7);
        let mut seite = |plan: bool| { let mut p = Pixmap::new(b, h).unwrap(); let malen = |l: &mut Leinwand| { l.schatten(k, 16.0, 14.0, 44.0, Farbe::hex(0).deck(0.3)); l.glas(k, 16.0, f); l.kante(k, 16.0, 1.0, [Farbe::hex(0xFFFFFF).deck(0.9), Farbe::hex(0xFFFFFF).deck(0.3), Farbe::hex(0xFFFFFF).deck(0.6)]) };
            if plan { let mut l = Leinwand::plan_neu(1.25, &mut m); malen(&mut l); let s = l.plan(); let g = plan::glasflaechen(&s); assert_eq!(g, [(Rechteck::neu(75.0, 63.0, 500.0, 375.0), 20.0)]); let mut z = vec![0u8; (b * h * 4) as usize]; plan::ausfuehren(&s, &[Feld::neu(0, 0, b as i32, h as i32)], &mut z, b as i32, 0); z } else { malen(&mut Leinwand::bild_neu(p.as_mut(), 1.25, &mut m, (0.0, 0.0))); roh(&p) } };
        let (a, z) = (seite(false), seite(true)); let punkt = |v: &[u8], x: usize, y: usize| { let i = (y * b as usize + x) * 4; [v[i + 2], v[i + 1], v[i], v[i + 3]] }; let innen = punkt(&a, 300, 250); assert_eq!(innen, punkt(&z, 300, 250)); assert!((innen[3] as i32 - 179).abs() <= 1 && (innen[0] as i32 - 172).abs() <= 1, "{innen:?}"); assert!(punkt(&z, 300, 450)[3] > 20, "Schatten ausserhalb fehlt");
        assert!(a.iter().zip(&z).filter(|(a, b)| a.abs_diff(**b) > 3).count() < 200);
    }
    #[test] fn treppe_folgt_der_rundung() {
        for (q, r) in [(Rechteck::neu(10.0, 20.0, 200.0, 100.0), 16.0), (Rechteck::neu(0.0, 0.0, 7.0, 7.0), 9.0), (Rechteck::neu(3.4, 2.6, 41.0, 23.0), 12.0), (Rechteck::neu(0.0, 0.0, 5120.0, 56.0), 0.0), (Rechteck::neu(0.0, 0.0, 30.0, 11.0), 5.5)] {
            let v = plan::treppe(q, r); assert!(v.len() <= 2 * r.ceil() as usize + 1); let (x0, y0, x1, y1) = (q.x.round() as i32, q.y.round() as i32, (q.x + q.b).round() as i32, (q.y + q.h).round() as i32); let rr = r.min((x1 - x0) as f32 / 2.0).min((y1 - y0) as f32 / 2.0);
            for y in y0 - 1..=y1 { for x in (x0 - 1..x0 + 40).chain(x1 - 40..=x1) {
                let n = v.iter().filter(|r| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3).count(); assert!(n <= 1, "doppelt");
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5); let dx = (x0 as f32 + rr - px).max(px - (x1 as f32 - rr)).max(0.0); let dy = (y0 as f32 + rr - py).max(py - (y1 as f32 - rr)).max(0.0); let d = dx.hypot(dy) - rr; let drin = x >= x0 && y >= y0 && x < x1 && y < y1;
                if d < -1.0 && drin { assert_eq!(n, 1, "Loch bei {x},{y} in {q:?}") } if d > 1.0 || !drin { assert_eq!(n, 0, "zu gross bei {x},{y} in {q:?}") }
            } }
        }
        assert_eq!(plan::treppe(Rechteck::neu(0.0, 0.0, 300.0, 56.0), 0.0), [(0, 0, 300, 56)]); assert!(plan::treppe(Rechteck::neu(0.0, 0.0, 0.0, 5.0), 3.0).is_empty());
    }
    #[test] fn farbe_und_rechteck() {
        assert_eq!(Farbe::hex(0).misch(Farbe::hex(0xFFFFFF), 0.5).r, 128);
        let r = Rechteck::neu(0.0, 0.0, 10.0, 10.0); assert!(r.enthaelt(0.0, 9.9) && !r.enthaelt(10.0, 5.0)); assert!(r.schnitt(&Rechteck::neu(20.0, 0.0, 5.0, 5.0)).leer());
    }
    #[test] fn deckkraft_vormultipliziert() { let p = rgba(vec![200, 100, 0, 128], 1, 1).unwrap(); assert_eq!(p.data(), [100, 50, 0, 128]); }
    #[test] fn masse_null_oder_negativ() { let mut m = Mittel::neu(); let mut p = Pixmap::new(10, 10).unwrap(); let mut l = Leinwand::bild_neu(p.as_mut(), 1.0, &mut m, (0.0, 0.0)); l.rund(Rechteck::neu(5.0, 5.0, -3.0, 2.0), 4.0, Farbe::hex(1)); l.ausschnitt(Rechteck::neu(0.0, 0.0, 0.0, 5.0), 0.0, |_| {}); l.schatten(Rechteck::neu(0.0, 0.0, 1.0, 1.0), 1.0, 0.0, 1.0, Farbe::hex(0)); }
}
