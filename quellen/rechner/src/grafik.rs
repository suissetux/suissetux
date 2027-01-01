// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeichenfläche der Grafik: Gitter, Achsen, Kurven, besondere Punkte und das Ablesen unter dem Mauszeiger
use crate::{format::Region, funktion::{Art, Funktion, Punkt}, stil::{self, Farben, deck, misch}, teile::breite, texte::t};
use iced::{Color, Event, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse, widget::canvas::{self, Action, Cache, Frame, Geometry, LineDash, Path, Stroke, Text}};

/// Ausschnitt: Mitte und Weg je Bildpunkt, in beide Richtungen gleich
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sicht { pub x: f64, pub y: f64, pub je: f64 }
impl Default for Sicht { fn default() -> Self { Self { x: 0.0, y: 0.0, je: 1.0 / 23.0 } } }
impl Sicht {
    fn zu(&self, g: Size, x: f64, y: f64) -> Point { Point::new((g.width as f64 / 2.0 + (x - self.x) / self.je) as f32, (g.height as f64 / 2.0 - (y - self.y) / self.je).clamp(-20_000.0, 20_000.0) as f32) }
    fn von(&self, g: Size, p: Point) -> (f64, f64) { (self.x + (p.x as f64 - g.width as f64 / 2.0) * self.je, self.y - (p.y as f64 - g.height as f64 / 2.0) * self.je) }
    pub fn bereich(&self, breite: f32) -> (f64, f64) { let h = breite as f64 / 2.0 * self.je; (self.x - h, self.x + h) }
    /// `k` < 1: näher heran; der Punkt unter der Maus bleibt, wo er ist
    pub fn zoomen(&self, g: Size, p: Option<Point>, k: f64) -> Self { let je = (self.je * k).clamp(1e-9, 1e9); let (x, y) = p.map_or((self.x, self.y), |p| self.von(g, p)); let k = je / self.je; Self { x: x + (self.x - x) * k, y: y + (self.y - y) * k, je } }
    pub fn schieben(&self, dx: f32, dy: f32) -> Self { let g = |v: f64| v.clamp(-1e12, 1e12); Self { x: g(self.x - dx as f64 * self.je), y: g(self.y + dy as f64 * self.je), je: self.je } }
}
/// Abstand der Gitterlinien: 1, 2 oder 5 mal eine Zehnerpotenz, etwa 80 Punkte
fn schritt(je: f64) -> (f64, i32) { let roh = je * 80.0; let e = roh.log10().floor(); let z = 10f64.powf(e); let m = roh / z; let (m, n) = if m < 1.5 { (1.0, 5) } else if m < 3.5 { (2.0, 4) } else if m < 7.5 { (5.0, 5) } else { (10.0, 5) }; (m * z, n) }
/// Kurze Zahl für Achsen und Ablesen: `n` gültige Ziffern
pub fn kurz(v: f64, n: usize, r: &Region) -> String { if v == 0.0 { return "0".into() } if !v.is_finite() { return "–".into() } crate::zahl::Zahl::lesen(&format!("{v:.*e}", n.saturating_sub(1))).map_or_else(|| "0".into(), |z| r.zeigen(&crate::zahl::text(&z, 32, v.abs() >= 1e7 || v.abs() < 1e-5))) }
pub fn artname(a: Art) -> &'static str { t(match a { Art::Null => "Nullstelle", Art::Schnitt => "Schnittpunkt", Art::Hoch => "Hochpunkt", Art::Tief => "Tiefpunkt" }) }

pub struct Flaeche<'a, M> { pub f: Farben, pub sicht: Sicht, pub kurven: Vec<(usize, &'a Funktion)>, pub punkte: &'a [Punkt], pub gewaehlt: Option<Punkt>, pub region: Region, pub cache: &'a Cache, pub neu: fn(Sicht, Size) -> M }
#[derive(Default)]
pub struct Lage { zieht: Option<Point>, groesse: Size }
impl<M> canvas::Program<M> for Flaeche<'_, M> {
    type State = Lage;
    fn update(&self, l: &mut Lage, e: &Event, b: Rectangle, c: mouse::Cursor) -> Option<Action<M>> {
        let g = b.size(); if l.groesse != g { l.groesse = g; return Some(Action::publish((self.neu)(self.sicht, g))) } let p = c.position_in(b);
        match e {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => { l.zieht = Some(p?); Some(Action::request_redraw().and_capture()) }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if l.zieht.is_some() => { l.zieht = None; Some(Action::request_redraw()) }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => { if let Some(alt) = l.zieht { let n = c.position()? - iced::Vector::new(b.x, b.y); if n == alt { return None } l.zieht = Some(n); return Some(Action::publish((self.neu)(self.sicht.schieben(n.x - alt.x, n.y - alt.y), g)).and_capture()) } Some(Action::request_redraw()) }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => { let p = p?; let y = match delta { mouse::ScrollDelta::Lines { y, .. } => *y as f64, mouse::ScrollDelta::Pixels { y, .. } => *y as f64 / 60.0 }; if y == 0.0 { return None } Some(Action::publish((self.neu)(self.sicht.zoomen(g, Some(p), 0.85f64.powf(y.clamp(-6.0, 6.0))), g)).and_capture()) }
            _ => None,
        }
    }
    fn draw(&self, l: &Lage, r: &Renderer, _: &Theme, b: Rectangle, c: mouse::Cursor) -> Vec<Geometry> {
        let g = b.size(); let fest = self.cache.draw(r, g, |z| { self.gitter(z, g); for (i, k) in &self.kurven { z.stroke(&self.kurve(k, g), Stroke::default().with_width(2.4).with_color(self.f.kurven[i % 6]).with_line_join(canvas::LineJoin::Round)) } for p in self.punkte { self.punkt(z, g, p, 3.4) } });
        let mut z = Frame::new(r, g); if let Some(p) = self.gewaehlt.filter(|_| c.position_in(b).is_none()) { self.ablesen(&mut z, g, &p, Some(p.art)) } else if l.zieht.is_none() && let Some(m) = c.position_in(b) { self.unter_maus(&mut z, g, m) } vec![fest, z.into_geometry()]
    }
    fn mouse_interaction(&self, l: &Lage, b: Rectangle, c: mouse::Cursor) -> mouse::Interaction { if l.zieht.is_some() { mouse::Interaction::Grabbing } else if c.is_over(b) { mouse::Interaction::Crosshair } else { mouse::Interaction::None } }
}
/// Linienzug, der Punkte auf fast gerader Strecke weglässt: Bei 5120 Punkten Breite hat eine Kurve sonst über 10000 Stücke
struct Zug<'a> { p: &'a mut canvas::path::Builder, von: Point, v: Vec<Point> }
impl Zug<'_> {
    fn neu(&mut self, q: Point) { self.fertig(); self.p.move_to(q); self.von = q }
    fn zu(&mut self, q: Point) {
        let (dx, dy) = (q.x - self.von.x, q.y - self.von.y); let l = dx.hypot(dy); if self.v.len() >= 48 || self.v.iter().any(|m| ((m.x - self.von.x) * dy - (m.y - self.von.y) * dx).abs() > 0.06 * l) { self.fertig() } self.v.push(q)
    }
    fn fertig(&mut self) { if let Some(q) = self.v.pop() { self.p.line_to(q); self.von = q; self.v.clear() } }
}
impl<M> Flaeche<'_, M> {
    fn schreiben(z: &mut Frame, s: String, p: Point, px: f32, c: Color, font: Font) { z.fill_text(Text { content: s, position: p, color: c, size: Pixels(px), font, ..Text::default() }) }
    fn gitter(&self, z: &mut Frame, g: Size) {
        let f = &self.f; z.fill_rectangle(Point::ORIGIN, g, f.karte); let (s, n) = schritt(self.sicht.je); let fein = s / n as f64; let (x0, y1) = self.sicht.von(g, Point::ORIGIN); let (x1, y0) = self.sicht.von(g, Point::new(g.width, g.height)); let duenn = Stroke::default().with_width(1.0);
        let linien = |a: f64, b: f64, s: f64| { let i = (a / s).ceil() as i64; (i..=(b / s).floor() as i64).take(2000).map(move |i| (i, i as f64 * s)) }; let halb = |v: f32| v.floor() + 0.5;
        for (s, c, haupt) in [(fein, misch(f.karte, f.linie, 0.5), false), (s, misch(f.linie, f.matt, 0.12), true)] {
            let p = Path::new(|p| { for (i, x) in linien(x0, x1, s) { if !haupt && i % n as i64 == 0 { continue } let q = halb(self.sicht.zu(g, x, 0.0).x); p.move_to(Point::new(q, 0.0)); p.line_to(Point::new(q, g.height)) } for (i, y) in linien(y0, y1, s) { if !haupt && i % n as i64 == 0 { continue } let q = halb(self.sicht.zu(g, 0.0, y).y); p.move_to(Point::new(0.0, q)); p.line_to(Point::new(g.width, q)) } }); z.stroke(&p, duenn.with_color(c));
        }
        let o = self.sicht.zu(g, 0.0, 0.0); let achse = duenn.with_width(1.6).with_color(misch(f.matt, f.text, 0.3)); if (0.0..=g.height).contains(&o.y) { z.stroke(&Path::line(Point::new(0.0, halb(o.y)), Point::new(g.width, halb(o.y))), achse) } if (0.0..=g.width).contains(&o.x) { z.stroke(&Path::line(Point::new(halb(o.x), 0.0), Point::new(halb(o.x), g.height)), achse) }
        // Zahlen an den Achsen; liegt die Achse ausserhalb, stehen sie am Rand
        let font = stil::schrift(); let px = 11.5; let ziffern = |v: f64| ((v.abs().max(s) / s).log10().floor() as usize + 2).min(12); let ay = (o.y + 4.0).clamp(4.0, (g.height - 19.0).max(4.0));
        for (i, x) in linien(x0, x1, s) { if i == 0 { continue } let t = kurz(x, ziffern(x), &self.region); let b = breite(&t, px, font); let q = self.sicht.zu(g, x, 0.0).x - b / 2.0; if q < 2.0 || q + b > g.width - 2.0 { continue } self.unterlegt(z, Rectangle::new(Point::new(q - 2.0, ay), Size::new(b + 4.0, 15.0))); Self::schreiben(z, t, Point::new(q, ay), px, f.matt, font) }
        for (i, y) in linien(y0, y1, s) { let t = kurz(y, ziffern(y), &self.region); let b = breite(&t, px, font); let q = (o.x - b - 6.0).clamp(4.0, (g.width - b - 6.0).max(4.0)); let yy = self.sicht.zu(g, 0.0, y).y + if i == 0 { 4.0 } else { -7.5 }; if yy < 2.0 || yy > g.height - 16.0 || i == 0 && !(0.0..=g.width).contains(&o.x) { continue } self.unterlegt(z, Rectangle::new(Point::new(q - 2.0, yy), Size::new(b + 4.0, 15.0))); Self::schreiben(z, t, Point::new(q, yy), px, f.matt, font) }
    }
    fn unterlegt(&self, z: &mut Frame, r: Rectangle) { z.fill_rectangle(r.position(), r.size(), deck(self.f.karte, 0.82)) }
    fn kurve(&self, k: &Funktion, g: Size) -> Path {
        let h = g.height as f64; let py = |q: f64| { let (x, _) = self.sicht.von(g, Point::new(0.0, 0.0)); let y = k.wert(x + q * self.sicht.je); h / 2.0 - (y - self.sicht.y) / self.sicht.je }; let grenze = |y: f64| y.clamp(-2.0 * h, 3.0 * h) as f32; let n = (g.width * 2.0) as usize;
        Path::new(|p| { let mut p = Zug { p, von: Point::ORIGIN, v: vec![] }; let mut offen = false; let mut alt = f64::NAN; for i in 0..=n {
            let q = i as f64 / 2.0; let y = py(q);
            if !y.is_finite() { // Am Rand des Definitionsbereichs bis ganz an die Kante zeichnen
                if offen { let (mut a, mut b) = (q - 0.5, q); for _ in 0..12 { let m = (a + b) / 2.0; if py(m).is_finite() { a = m } else { b = m } } p.zu(Point::new(a as f32, grenze(py(a)))) } offen = false; alt = y; continue }
            if !offen { if alt.is_nan() && i > 0 { let (mut a, mut b) = (q - 0.5, q); for _ in 0..12 { let m = (a + b) / 2.0; if py(m).is_finite() { b = m } else { a = m } } p.neu(Point::new(b as f32, grenze(py(b)))); p.zu(Point::new(q as f32, grenze(y))) } else { p.neu(Point::new(q as f32, grenze(y))) } }
            else if (y - alt).abs() > 6.0 && sprung(&py, q - 0.5, alt, q, y) { p.neu(Point::new(q as f32, grenze(y))) } else if !(y < -2.0 * h && alt < -2.0 * h || y > 3.0 * h && alt > 3.0 * h) { p.zu(Point::new(q as f32, grenze(y))) } else { p.neu(Point::new(q as f32, grenze(y))) }
            offen = true; alt = y;
        } p.fertig() })
    }
    fn punkt(&self, z: &mut Frame, g: Size, p: &Punkt, r: f32) { let o = self.sicht.zu(g, p.x, p.y); if o.y < -10.0 || o.y > g.height + 10.0 { return } z.fill(&Path::circle(o, r + 1.8), self.f.karte); z.fill(&Path::circle(o, r), if p.art == Art::Schnitt { self.f.text } else { self.f.kurven[p.f % 6] }) }
    fn unter_maus(&self, z: &mut Frame, g: Size, m: Point) {
        if let Some(p) = self.punkte.iter().map(|p| (self.sicht.zu(g, p.x, p.y).distance(m), p)).filter(|(d, _)| *d < 14.0).min_by(|a, b| a.0.total_cmp(&b.0)) { return self.ablesen(z, g, p.1, Some(p.1.art)) }
        let (x, _) = self.sicht.von(g, m); let nah = self.kurven.iter().map(|(i, k)| { let y = k.wert(x); ((self.sicht.zu(g, x, y).y - m.y).abs(), *i, y) }).filter(|(d, _, y)| y.is_finite() && *d < 46.0).min_by(|a, b| a.0.total_cmp(&b.0)); if let Some((_, f, y)) = nah { self.ablesen(z, g, &Punkt { x, y, art: Art::Null, f }, None) }
    }
    fn ablesen(&self, z: &mut Frame, g: Size, p: &Punkt, art: Option<Art>) {
        let f = &self.f; let o = self.sicht.zu(g, p.x, p.y); let c = if art == Some(Art::Schnitt) { f.text } else { f.kurven[p.f % 6] }; let fein = Stroke { line_dash: LineDash { segments: &[4.0, 4.0], offset: 0 }, ..Stroke::default().with_width(1.0).with_color(deck(f.matt, 0.7)) }; let achse = self.sicht.zu(g, 0.0, 0.0);
        z.stroke(&Path::line(o, Point::new(o.x, achse.y.clamp(0.0, g.height))), fein); z.stroke(&Path::line(o, Point::new(achse.x.clamp(0.0, g.width), o.y)), fein); z.fill(&Path::circle(o, 7.0), f.karte); z.fill(&Path::circle(o, 5.0), c);
        // So viele Stellen, wie der Ausschnitt hergibt; besondere Punkte genauer
        let n = |v: f64| if art.is_some() { 7 } else { ((v.abs().max(self.sicht.je) / self.sicht.je).log10().ceil() as usize + 1).clamp(2, 8) }; let zeilen: Vec<(String, Font, Color)> = art.map(|a| (artname(a).to_owned(), stil::halbfett(), f.text)).into_iter().chain([(format!("x = {}", kurz(p.x, n(p.x), &self.region)), stil::mittel(), f.text), (format!("y = {}", kurz(p.y, n(p.y), &self.region)), stil::mittel(), f.text)]).collect();
        let px = 13.0; let b = zeilen.iter().map(|z| breite(&z.0, px, z.1)).fold(0.0, f32::max) + 22.0; let h = zeilen.len() as f32 * 18.0 + 13.0; let x = if o.x + 14.0 + b > g.width - 4.0 { (o.x - 14.0 - b).max(4.0) } else { o.x + 14.0 }; let y = if o.y - h - 10.0 < 4.0 { (o.y + 12.0).min(g.height - h - 4.0) } else { o.y - h - 10.0 };
        let kasten = Path::rounded_rectangle(Point::new(x, y), Size::new(b, h), 8.0.into()); z.fill(&kasten, f.karte); z.stroke(&kasten, Stroke::default().with_width(1.2).with_color(misch(f.linie, c, 0.55))); for (i, (s, font, farbe)) in zeilen.into_iter().enumerate() { Self::schreiben(z, s, Point::new(x + 11.0, y + 6.0 + i as f32 * 18.0), px, farbe, font) }
    }
}
/// Polstelle oder Stufe statt steiler Kurve? Beim Halbieren bleibt der Sprung gleich gross.
fn sprung(y: &dyn Fn(f64) -> f64, mut a: f64, mut ya: f64, mut b: f64, mut yb: f64) -> bool { let anfang = (yb - ya).abs(); for _ in 0..14 { let m = (a + b) / 2.0; let ym = y(m); if !ym.is_finite() { return true } if (ym - ya).abs() > (yb - ym).abs() { (b, yb) = (m, ym) } else { (a, ya) = (m, ym) } } (yb - ya).abs() > anfang * 0.3 }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn sicht_und_gitter() {
        let g = Size::new(400.0, 300.0); let s = Sicht::default(); assert_eq!(s.zu(g, 0.0, 0.0), Point::new(200.0, 150.0)); let p = Point::new(320.0, 40.0); let vor = s.von(g, p); let z = s.zoomen(g, Some(p), 0.5); let nach = z.von(g, p); assert!((vor.0 - nach.0).abs() < 1e-9 && (vor.1 - nach.1).abs() < 1e-9); assert!((z.je * 2.0 - s.je).abs() < 1e-12); let v = s.schieben(23.0, 0.0); assert!((v.x + 1.0).abs() < 1e-6);
        for je in [1e-7, 0.001, 0.04, 0.3, 1.0, 77.0, 1e6] { let (w, _) = schritt(je); let px = w / je; assert!((40.0..=125.0).contains(&px), "{je}: {px}") } let r = Region { komma: '.', gruppe: '’' }; assert_eq!([kurz(0.5, 3, &r), kurz(-2.0, 3, &r), kurz(1500.0, 3, &r), kurz(1.0 / 3.0, 5, &r), kurz(0.0, 3, &r)], ["0.5", "−2", "1’500", "0.33333", "0"]);
    }
    #[test] fn spruenge() { let eins = |x: f64| 1.0 / x; assert!(sprung(&eins, -0.5, -2.0, 0.51, 1.0 / 0.51)); let steil = |x: f64| 1000.0 * x; assert!(!sprung(&steil, 0.0, 0.0, 0.5, 500.0)); assert!(sprung(&|x: f64| x.floor() * 100.0, 0.7, 0.0, 1.2, 100.0)); }
}
