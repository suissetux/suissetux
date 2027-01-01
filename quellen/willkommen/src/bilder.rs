// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bewegte Bilder: die Begrüssung über den SuisseTux-Bergen, die Zeitreise der Sicherungen und das Konfetti
use crate::{stil::{Farben, deck, halbfett, misch, mittel, rgb}, texte::t};
use iced::{Color, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, alignment::Vertical, mouse, widget::{canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke, Text}, image, text::{Alignment, LineHeight, Shaping}}};
use std::{f32::consts::{PI, TAU}, sync::LazyLock};

pub fn sanft(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
/// Schnell los, weich ausklingen
pub fn ausklang(x: f32) -> f32 { 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3) }
/// Leicht über das Ziel hinaus und zurück
pub fn feder(x: f32) -> f32 { let x = x.clamp(0.0, 1.0) - 1.0; 1.0 + 2.7 * x * x * x + 1.7 * x * x }
/// 0 bis 1 zwischen den Zeiten `a` und `b`
pub fn von(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
/// Immer gleiche Zufallszahl von 0 bis 1
pub fn zufall(n: u32) -> f32 { let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995; x ^= x >> 15; x = x.wrapping_mul(0x85eb_ca6b); x ^= x >> 13; (x % 10_000) as f32 / 10_000.0 }
fn p(x: f32, y: f32) -> Point { Point::new(x, y) }
pub fn vieleck(v: &[Point]) -> Path { Path::new(|b| { let mut i = v.iter(); if let Some(a) = i.next() { b.move_to(*a) } for a in i { b.line_to(*a) } b.close() }) }
pub fn rund(x: f32, y: f32, b: f32, h: f32, r: f32) -> Path { Path::rounded_rectangle(p(x, y), Size::new(b.max(0.0), h.max(0.0)), r.min(b / 2.0).min(h / 2.0).max(0.0).into()) }
pub fn strich(c: Color, b: f32) -> Stroke<'static> { Stroke { line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default().with_color(c).with_width(b) } }
pub fn schreiben(f: &mut Frame, s: &str, x: f32, y: f32, px: f32, font: Font, c: Color, an: Alignment) { f.fill_text(Text { content: s.into(), position: p(x, y), color: c, size: Pixels(px), line_height: LineHeight::Relative(1.25), font, align_x: an, align_y: Vertical::Center, shaping: Shaping::Advanced, max_width: f32::INFINITY }) }

/// Begrüssung: über den SuisseTux-Bergen geht das Logo auf. Himmel und Berge sind zwei Bilder, das Logo liegt dazwischen.
/// `t`: Sekunden seit dem Öffnen, `maus`: -1 bis 1 von links nach rechts
#[derive(Clone, Copy)] pub struct Panorama { pub t: f32, pub maus: f32, pub dunkel: bool, pub ruhig: bool }
fn bild(d: &'static [u8]) -> image::Handle { image::Handle::from_bytes(d) }
static HIMMEL: LazyLock<[image::Handle; 2]> = LazyLock::new(|| [bild(include_bytes!("../bilder/himmel-hell.webp")), bild(include_bytes!("../bilder/himmel-dunkel.webp"))]);
static BERGE: LazyLock<[[image::Handle; 2]; 2]> = LazyLock::new(|| [[bild(include_bytes!("../bilder/berge-hell.webp")), bild(include_bytes!("../bilder/berge-dunkel.webp"))], [bild(include_bytes!("../bilder/berge-hell-gross.webp")), bild(include_bytes!("../bilder/berge-dunkel-gross.webp"))]]);
/// Seitenverhältnis der Bilder: der Himmel ist 16 zu 9, bei den Bergen fehlen oben 26 Hundertstel
const FORM: f32 = 9.0 / 16.0; const OBEN: f32 = 0.26; const GIPFEL: f32 = 0.28;
impl Panorama {
    /// Mitte und Durchmesser des Logos in einem Bild von `b` × `h`. Es steht immer frei im Himmel, nie vor den Bergen
    pub fn logo(&self, b: f32, h: f32) -> (Point, f32) {
        let g = h * 0.45; let auf = if self.ruhig { 1.0 } else { ausklang(von(self.t, 0.15, 1.5)) }; let atem = if self.ruhig { 0.0 } else { (self.t * 1.3).sin() * h * 0.004 };
        (p(b * 0.78 - if self.ruhig { 0.0 } else { self.maus * 3.0 }, h * 0.07 + g / 2.0 + (1.0 - auf) * h * 0.55 + atem), g)
    }
    pub fn himmel<'a, M: 'a>(self, h: f32) -> iced::Element<'a, M> { canvas::Canvas::new(Ebene { p: self, berge: false }).width(iced::Fill).height(h).into() }
    pub fn berge<'a, M: 'a>(self, h: f32) -> iced::Element<'a, M> { canvas::Canvas::new(Ebene { p: self, berge: true }).width(iced::Fill).height(h).into() }
}
struct Ebene { p: Panorama, berge: bool }
impl<M> canvas::Program<M> for Ebene {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, g: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, g.size()); let (b, h) = (g.width, g.height); let d = usize::from(self.p.dunkel);
        if self.berge {
            // Etwas breiter als das Fenster, damit sie der Maus leicht folgen können
            let w = b * 1.03; let x = (b - w) / 2.0 - if self.p.ruhig { 0.0 } else { self.p.maus * b * 0.012 }; let y = h * 0.42 - w * FORM * (GIPFEL - OBEN); let flaeche = Rectangle::new(p(x, y), Size::new(w, w * FORM * (1.0 - OBEN)));
            f.draw_image(flaeche, canvas::Image::new(BERGE[usize::from(b > 1050.0)][d].clone()).filter_method(image::FilterMethod::Linear));
        } else {
            // Der helle Schein liegt hinter dem Logo
            let hoch = (b * FORM).max(h); let y = (h * 0.30 - hoch * 0.198).min(0.0).max(h - hoch); f.fill_rectangle(Point::ORIGIN, g.size(), if self.p.dunkel { rgb(0x0f1024) } else { rgb(0xe9ecfc) });
            f.draw_image(Rectangle::new(p(0.0, y), Size::new(b, hoch)), canvas::Image::new(HIMMEL[d].clone()).filter_method(image::FilterMethod::Linear));
        }
        vec![f.into_geometry()]
    }
}
/// Das Logo ganz klein und einfach, für die gezeichnete Taskleiste
pub fn kleines_logo(f: &mut Frame, m: Point, r: f32, dunkel: bool) {
    const PINGUIN: [(f32, f32); 31] = [(-0.57, 0.57), (-0.46, 0.13), (-0.37, -0.11), (-0.31, -0.64), (-0.07, -0.77), (0.22, -0.64), (0.27, -0.52), (0.57, -0.37), (0.29, -0.32), (0.31, -0.23), (0.50, 0.18), (0.60, 0.54), (0.61, 0.64), (0.56, 0.68), (0.51, 0.71), (0.45, 0.74), (0.40, 0.76), (0.34, 0.78), (0.26, 0.81), (0.17, 0.82), (0.08, 0.83), (-0.01, 0.83), (-0.10, 0.82), (-0.18, 0.80), (-0.27, 0.78), (-0.31, 0.74), (-0.36, 0.72), (-0.41, 0.69), (-0.49, 0.64), (-0.53, 0.61), (-0.57, 0.57)];
    let ende = if dunkel { 0xf2f5ff } else { 0x18243f }; let stufen = [(30.0f32, 0xff8f6b), (70.0, 0xf3cc49), (109.5, 0x50d08f), (149.5, 0x3fb1f5), (189.0, 0x7b6bf3), (229.0, ende)];
    let farbe = |w: f32| stufen.windows(2).find(|s| w <= s[1].0).map_or(rgb(ende), |s| misch(rgb(s[0].1), rgb(s[1].1), ((w - s[0].0) / (s[1].0 - s[0].0)).clamp(0.0, 1.0)));
    f.fill(&vieleck(&PINGUIN.map(|(x, y)| p(m.x + x * r, m.y + y * r))), rgb(if dunkel { 0x8c99d6 } else { 0xb4c0dc })); let punkt = |w: f32| { let a = w.to_radians(); p(m.x + r * 0.94 * a.sin(), m.y - r * 0.94 * a.cos()) };
    for i in 0..36 { let w = i as f32 * 10.0; f.stroke(&Path::line(punkt(w), punkt(w + 11.0)), Stroke { line_cap: LineCap::Round, ..Stroke::default().with_color(farbe(w + 5.0)).with_width(r * (0.10 + 0.08 * (w / 180.0).min(1.0))) }) }
}

/// Zeitreise: Stände reihen sich auf, ein Update geht schief, der PC kehrt zurück. Dauer einer Runde in Sekunden
pub const REISE: f32 = 9.0;
pub struct Zeitreise { pub t: f32, pub f: Farben, pub ruhig: bool }
impl<M> canvas::Program<M> for Zeitreise {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, g: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, g.size()); let (b, h) = (g.width, g.height); let c = self.f; let z = if self.ruhig { 7.6 } else { self.t % REISE }; let y = h * 0.56; let (x0, x1) = (b * 0.09, b * 0.91); let stelle = |i: f32| x0 + (x1 - x0) * i / 4.0;
        let gut = if c.dunkel { rgb(0x46c28e) } else { rgb(0x1a9a6c) }; let schlecht = if c.dunkel { rgb(0xff8a80) } else { rgb(0xd23f37) }; f.stroke(&Path::line(p(x0, y), p(x1, y)), strich(c.linie, 6.0));
        let lauf = 3.0 * sanft(von(z, 0.2, 2.6)) + sanft(von(z, 3.2, 3.9)); f.stroke(&Path::line(p(x0, y), p(stelle(lauf.min(3.0)), y)), strich(gut, 6.0)); if lauf > 3.0 { f.stroke(&Path::line(p(stelle(3.0), y), p(stelle(lauf), y)), strich(deck(schlecht, 1.0 - 0.6 * von(z, 6.6, 7.2)), 6.0)) }
        for i in 0..4 { let k = feder(von(lauf, i as f32 - 0.12, i as f32 + 0.35).max(if i == 0 { von(z, 0.0, 0.3) } else { 0.0 })); if k <= 0.0 { continue } let q = p(stelle(i as f32), y); let hell = i == 3 && z > 6.4; let puls = if hell { 1.0 + 0.10 * ((z - 6.4) * 5.0).sin() * (1.0 - von(z, 6.4, 8.6)) } else { 1.0 }; if hell { f.fill(&Path::circle(q, 30.0 * puls), deck(gut, 0.22)) } f.fill(&Path::circle(q, 19.0 * k * puls), gut); haken(&mut f, q, 8.5 * k, rgb(0xffffff)) }
        let boese = feder(von(z, 3.8, 4.2)); if boese > 0.0 { let da = 1.0 - 0.65 * von(z, 6.6, 7.2); let wackeln = (z * 26.0).sin() * 3.0 * (1.0 - von(z, 4.2, 4.9)); let q = p(stelle(4.0) + wackeln, y); f.fill(&Path::circle(q, 19.0 * boese), deck(schlecht, da)); for s in [-1.0, 1.0] { f.stroke(&Path::line(p(q.x - 6.0, q.y - 6.0 * s), p(q.x + 6.0, q.y + 6.0 * s)), strich(deck(rgb(0xffffff), da), 3.2)) } schreiben(&mut f, t("Update"), stelle(4.0), y + 36.0, 13.0, mittel(), deck(schlecht, da), Alignment::Center) }
        if z > 0.6 { schreiben(&mut f, t("Heute"), stelle(3.0), y + 36.0, 13.0, mittel(), deck(c.matt, von(lauf, 2.8, 3.0)), Alignment::Center) }
        // Bogen zurück
        let zur = sanft(von(z, 5.2, 6.3)); if zur > 0.0 { let (a, e) = (stelle(4.0), stelle(3.0)); let punkt = |k: f32| p(a + (e - a) * k, y - 26.0 - (k * PI).sin() * h * 0.20); let w = Path::new(|q| { q.move_to(punkt(0.0)); for i in 1..=24 { q.line_to(punkt(zur * i as f32 / 24.0)) } }); f.stroke(&w, strich(c.akzent, 4.0)); let s = punkt(zur); let vor = punkt((zur - 0.05).max(0.0)); let w = (s.y - vor.y).atan2(s.x - vor.x); for d in [2.5f32, -2.5] { f.stroke(&Path::line(s, p(s.x + 11.0 * (w + d).cos(), s.y + 11.0 * (w + d).sin())), strich(c.akzent, 4.0)) }
          schreiben(&mut f, t("Zurück zum letzten guten Stand"), b - 18.0, h * 0.13, 14.5, halbfett(), deck(c.text, von(zur, 0.3, 0.9)), Alignment::Right) }
        vec![f.into_geometry()]
    }
}
pub fn haken(f: &mut Frame, q: Point, g: f32, c: Color) { if g > 0.5 { f.stroke(&Path::new(|b| { b.move_to(p(q.x - g, q.y + g * 0.05)); b.line_to(p(q.x - g * 0.28, q.y + g * 0.72)); b.line_to(p(q.x + g, q.y - g * 0.68)) }), strich(c, g * 0.38)) } }

/// Konfetti, wenn alle Schritte erledigt sind
pub const KONFETTI: f32 = 4.0;
pub struct Konfetti { pub t: f32 }
impl<M> canvas::Program<M> for Konfetti {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, g: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, g.size()); let bunt = [rgb(0xff5b57), rgb(0xffbe3d), rgb(0x2fbf8a), rgb(0x3f8cf5), rgb(0xa866ea), rgb(0x22b8c4)];
        for i in 0..130u32 { let z = self.t - zufall(i + 900) * 0.5; if z < 0.0 { continue } let x = g.width * (0.5 + (zufall(i) - 0.5) * 0.25) + (zufall(i + 100) - 0.5) * g.width * 0.95 * ausklang(z / 1.6); let y = g.height * 0.46 - (260.0 + 330.0 * zufall(i + 200)) * z + 330.0 * z * z; if y > g.height + 20.0 { continue } let a = 1.0 - von(self.t, KONFETTI - 0.9, KONFETTI); let w = z * (3.0 + 6.0 * zufall(i + 300)) + i as f32; let (u, v) = (5.0 + 4.0 * zufall(i + 400), 4.0 + 5.0 * (w * 1.3).cos().abs()); let d = |dx: f32, dy: f32| p(x + dx * w.cos() - dy * w.sin(), y + dx * w.sin() + dy * w.cos()); f.fill(&vieleck(&[d(-u, -v), d(u, -v), d(u, v), d(-u, v)]), deck(bunt[i as usize % 6], a)) }
        vec![f.into_geometry()]
    }
}
/// Ring mit dem Anteil der erledigten Schritte
pub struct Ring { pub anteil: f32, pub f: Farben, pub farbe: Color }
impl<M> canvas::Program<M> for Ring {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, g: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, g.size()); let m = f.center(); let q = g.width.min(g.height) / 2.0 - 4.0; f.stroke(&Path::circle(m, q), strich(self.f.linie, 6.0)); if self.anteil > 0.005 { let w = Path::new(|b| { let n = 60; for i in 0..=n { let a = -PI / 2.0 + TAU * self.anteil.min(1.0) * i as f32 / n as f32; let s = p(m.x + q * a.cos(), m.y + q * a.sin()); if i == 0 { b.move_to(s) } else { b.line_to(s) } } }); f.stroke(&w, strich(self.farbe, 6.0)) } if self.anteil > 0.995 { haken(&mut f, m, q * 0.42, self.farbe) } vec![f.into_geometry()]
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn uebergaenge() { for g in [sanft, ausklang, feder] { assert!(g(0.0).abs() < 1e-5 && (g(1.0) - 1.0).abs() < 1e-5 && g(7.0) == g(1.0)) } assert_eq!(von(2.0, 1.0, 3.0), 0.5); assert!((0..500).all(|i| (0.0..1.0).contains(&zufall(i)))); }
}
