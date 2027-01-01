// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ring, Kurve und Balken
use crate::stil::{Farben, deck, klein};
use iced::advanced::{Layout, Widget, layout, mouse, renderer, widget::Tree};
use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke, path::Arc};
use iced::{Border, Color, Element, Length, Point, Radians, Rectangle, Shadow, Size, Theme, border::Radius};
type R = iced::Renderer;

/// Ring der Übersicht: 112 gross, Strich 11
struct Ring { anteil: Option<f32>, farbe: Color, grund: Color }
impl<M> canvas::Program<M> for Ring {
    type State = ();
    fn draw(&self, _: &(), r: &R, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut z = Frame::new(r, b.size()); let mitte = z.center(); let radius = b.width.min(b.height) * 47.0 / 112.0; let strich = |f| Stroke::default().with_color(f).with_width(b.width * 11.0 / 112.0).with_line_cap(LineCap::Round); z.stroke(&Path::circle(mitte, radius), strich(self.grund));
        if let Some(a) = self.anteil.map(|a| a.clamp(0.0, 1.0)).filter(|a| *a > 0.001) {
            let oben = -std::f32::consts::FRAC_PI_2; let p = if a >= 0.999 { Path::circle(mitte, radius) } else { Path::new(|p| p.arc(Arc { center: mitte, radius, start_angle: Radians(oben), end_angle: Radians(oben + a * std::f32::consts::TAU) })) }; z.stroke(&p, strich(self.farbe));
        }
        vec![z.into_geometry()]
    }
}
pub fn ring<'a, M: 'a>(anteil: Option<f32>, farbe: Color, f: Farben, groesse: f32) -> Element<'a, M> { Canvas::new(Ring { anteil, farbe, grund: f.sanft }).width(klein(groesse)).height(klein(groesse)).into() }

/// Verlauf der letzten 40 Sekunden. Wo Werte fehlen, bleibt eine Lücke.
struct Kurve { werte: Vec<Option<f32>>, max: f32, farbe: Color, flaeche: f32, strich: f32, linien: Option<Color>, /// Rundung unten, wenn die Kurve bis in die Ecken der Karte reicht
    ecke: f32 }
impl Kurve {
    fn y(&self, v: f32, h: f32) -> f32 { h * (58.0 - 54.0 * (v / self.max.max(0.001)).clamp(0.0, 1.0)) / 60.0 }
    /// Unterer Rand der Karte an der Stelle `x`
    fn boden(&self, x: f32, g: Size) -> f32 { let e = self.ecke; let d = if x < e { e - x } else if x > g.width - e { x - g.width + e } else { return g.height }; g.height - e + (e * e - d * d).max(0.0).sqrt() }
    /// Zusammenhängende Stücke als Punkte, in den Ecken mit Zwischenpunkten
    fn stuecke(&self, g: Size) -> Vec<Vec<Point>> {
        let n = self.werte.len().max(2) - 1; let x = |i: usize| g.width * i as f32 / n as f32; let mut alle = vec![]; let mut stueck: Vec<Point> = vec![];
        for (i, w) in self.werte.iter().enumerate() {
            let Some(w) = w.filter(|w| w.is_finite()) else { if !stueck.is_empty() { alle.push(std::mem::take(&mut stueck)) } continue }; let p = Point::new(x(i), self.y(w, g.height));
            if let Some(a) = stueck.last().copied() && self.ecke > 0.0 && (a.x < self.ecke || p.x > g.width - self.ecke) { for k in 1..8 { let t = k as f32 / 8.0; stueck.push(Point::new(a.x + (p.x - a.x) * t, a.y + (p.y - a.y) * t)) } } stueck.push(p)
        }
        if !stueck.is_empty() { alle.push(stueck) } alle.retain(|s| s.len() > 1); alle
    }
}
impl<M> canvas::Program<M> for Kurve {
    type State = ();
    fn draw(&self, _: &(), r: &R, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let g = b.size(); let mut z = Frame::new(r, g); if let Some(c) = self.linien { for i in 1..4 { z.fill_rectangle(Point::new(0.0, (g.height * i as f32 / 4.0).round()), Size::new(g.width, 1.0), c) } }
        for s in self.stuecke(g) {
            let flaeche = Path::new(|p| { p.move_to(Point::new(s[0].x, self.boden(s[0].x, g))); for q in &s { p.line_to(Point::new(q.x, q.y.min(self.boden(q.x, g)))) } for q in s.iter().rev() { p.line_to(Point::new(q.x, self.boden(q.x, g))) } p.close() }); z.fill(&flaeche, deck(self.farbe, self.flaeche));
            let linie = Path::new(|p| { let mut an = false; for q in &s { if q.y < self.boden(q.x, g) - self.strich / 2.0 { if an { p.line_to(*q) } else { p.move_to(*q); an = true } } } }); z.stroke(&linie, Stroke::default().with_color(self.farbe).with_width(self.strich).with_line_join(LineJoin::Round));
        }
        vec![z.into_geometry()]
    }
}
/// Kleine Kurve am unteren Rand einer Karte
pub fn kurve_klein<'a, M: 'a>(werte: &[Option<f32>], max: f32, farbe: Color) -> Element<'a, M> { Canvas::new(Kurve { werte: werte.into(), max, farbe, flaeche: 0.18, strich: 2.0, linien: None, ecke: 11.0 }).width(Length::Fill).height(klein(32.0)).into() }
/// Grosse Kurve mit Hilfslinien
pub fn kurve_gross<'a, M: 'a>(werte: &[Option<f32>], max: f32, farbe: Color, f: Farben) -> Element<'a, M> { Canvas::new(Kurve { werte: werte.into(), max, farbe, flaeche: 0.2, strich: 2.5, linien: Some(f.linie), ecke: 0.0 }).width(Length::Fill).height(klein(150.0)).into() }

/// Gestrichelter Rahmen eines leeren Steckplatzes
struct Rahmen(Color);
impl<M> canvas::Program<M> for Rahmen { type State = (); fn draw(&self, _: &(), r: &R, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> { let mut z = Frame::new(r, b.size()); z.stroke(&Path::rounded_rectangle(Point::new(1.0, 1.0), Size::new((b.width - 2.0).max(0.0), (b.height - 2.0).max(0.0)), 9.0.into()), Stroke { line_dash: canvas::LineDash { segments: &[6.0, 5.0], offset: 0 }, ..Stroke::default().with_color(self.0).with_width(2.0) }); vec![z.into_geometry()] } }
pub fn gestrichelt<'a, M: 'a>(f: Farben) -> Element<'a, M> { Canvas::new(Rahmen(f.linie)).width(Length::Fill).height(Length::Fill).into() }

/// Waagrechter Balken aus Abschnitten; `rund` rundet jeden Abschnitt ganz, sonst nur den Anfang
pub struct Balken { teile: Vec<(f32, Color)>, hoehe: f32, luecke: f32, grund: Color, rund: bool }
pub fn balken(teile: Vec<(f32, Color)>, hoehe: f32, luecke: f32, grund: Color, rund: bool) -> Balken { Balken { teile, hoehe: klein(hoehe), luecke, grund, rund } }
/// Anfang und Breite der Abschnitte. Auch der kleinste bleibt sichtbar, zusammen passen sie immer.
pub fn abschnitte(teile: &[f32], breite: f32, luecke: f32) -> Vec<(f32, f32)> {
    let mut b: Vec<f32> = teile.iter().map(|a| if *a > 0.0 { (a.min(1.0) * breite).max(3.0) } else { 0.0 }).collect(); let n = b.iter().filter(|b| **b > 0.0).count(); let platz = breite - luecke * n.saturating_sub(1) as f32; let summe: f32 = b.iter().sum(); if summe > platz && summe > 0.0 { for x in &mut b { *x *= platz / summe } }
    let mut x = 0.0; b.into_iter().map(|b| { let a = x; if b > 0.0 { x += b + luecke } (a, b) }).collect()
}
impl<M> Widget<M, Theme, R> for Balken {
    fn size(&self) -> Size<Length> { Size::new(Length::Fill, Length::Fixed(self.hoehe)) }
    fn layout(&mut self, _: &mut Tree, _: &R, l: &layout::Limits) -> layout::Node { layout::atomic(l, Length::Fill, self.hoehe) }
    fn draw(&self, _: &Tree, r: &mut R, _: &Theme, _: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        use iced::advanced::Renderer as _; let b = l.bounds(); let ecke = b.height / 2.0; let mut q = |b: Rectangle, radius: Radius, c: Color| r.fill_quad(renderer::Quad { bounds: b, border: Border { color: Color::TRANSPARENT, width: 0.0, radius }, shadow: Shadow::default(), snap: true }, c); q(b, ecke.into(), self.grund);
        let v: Vec<f32> = self.teile.iter().map(|t| t.0).collect();
        for ((x, w), (_, c)) in abschnitte(&v, b.width, self.luecke).into_iter().zip(&self.teile) {
            if w <= 0.0 { continue } let bis = x + w; let rechts = if self.rund { ecke.min(w / 2.0) } else { (ecke - (b.width - bis)).clamp(0.0, w) };
            if self.rund { q(Rectangle::new(Point::new(b.x + x, b.y), Size::new(w, b.height)), rechts.into(), *c); continue }
            // Ganz im runden Anfang liegt nur ein schmaler Streifen: so hoch, wie die Rundung dort ist
            let tief = |x: f32| ecke - (ecke * ecke - (ecke - x).max(0.0).powi(2)).max(0.0).sqrt(); let (oben, links) = if bis < ecke { (tief(x + w / 2.0), 0.0) } else if x > 0.0 && x < ecke { (tief(x).min(ecke / 2.0), 0.0) } else if x == 0.0 { (0.0, ecke.min(w)) } else { (0.0, 0.0) };
            q(Rectangle::new(Point::new(b.x + x, b.y + oben), Size::new(w, b.height - 2.0 * oben)), Radius { top_left: links, bottom_left: links, top_right: rechts, bottom_right: rechts }, *c);
        }
    }
}
impl<'a, M: 'a> From<Balken> for Element<'a, M> { fn from(b: Balken) -> Self { Element::new(b) } }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn balken_passt_immer() {
        assert_eq!(abschnitte(&[0.5], 100.0, 2.0), [(0.0, 50.0)]); let v = abschnitte(&[0.000003, 0.001, 0.36], 280.0, 2.0); assert_eq!((v[0], v[1], v[2].0), ((0.0, 3.0), (5.0, 3.0), 10.0));
        for t in [vec![0.4, 0.4, 0.3], vec![1.0, 0.00001], vec![2.0], vec![0.0, 0.0]] { let v = abschnitte(&t, 120.0, 2.0); let ende = v.iter().filter(|v| v.1 > 0.0).map(|v| v.0 + v.1).fold(0.0, f32::max); assert!(ende <= 120.01, "{t:?}: {ende}") }
    }
    #[test] fn luecken_in_der_kurve() { let k = Kurve { werte: vec![None, None, Some(1.0), Some(2.0), None, Some(3.0), Some(1e9), Some(f32::NAN), Some(1.0)], max: 4.0, farbe: Color::BLACK, flaeche: 0.2, strich: 2.0, linien: None, ecke: 0.0 }; let s = k.stuecke(Size::new(80.0, 60.0)); assert_eq!(s.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2]); assert_eq!((s[0][0].x, s[1][1].y), (20.0, 4.0)) }
}
