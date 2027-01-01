// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bild der Bildschirme: zeigt Lage und Grösse, bei mehreren mit der Maus verschiebbar
use crate::{app::Message, daten::Schirm, stil::{self, Farben, halbfett}, t};
use iced::{Color, Element, Event, Fill, Point, Rectangle, Size, Theme, alignment, mouse, widget::canvas::{self, Action, Canvas, Frame, Path, Stroke, Text}};
struct Bild<'a> { f: Farben, v: &'a [Schirm], aktiv: usize }
#[derive(Default)] pub struct Zug { nr: Option<usize>, von: Point, um: iced::Vector }
pub fn bild<'a>(f: Farben, v: &'a [Schirm], aktiv: usize, h: f32) -> Element<'a, Message> { Canvas::new(Bild { f, v, aktiv }).width(Fill).height(h).into() }
impl Bild<'_> {
    /// (Massstab, Verschiebung) damit alle Bildschirme Platz haben
    fn mass(&self, g: Size) -> (f32, f32, f32) {
        let an = || self.v.iter().filter(|s| s.an); let b = an().map(|s| s.x + s.flaeche().0).max().unwrap_or(1920) as f32; let h = an().map(|s| s.y + s.flaeche().1).max().unwrap_or(1080) as f32;
        // Bei mehreren bleibt rundum Platz zum Ziehen
        let luft = if self.v.len() > 1 { 0.72 } else { 0.86 }; let m = (g.width * luft / b).min(g.height * luft / h); (m, (g.width - b * m) / 2.0, (g.height - h * m) / 2.0)
    }
    fn kasten(&self, i: usize, g: Size) -> Rectangle { let (m, dx, dy) = self.mass(g); let s = &self.v[i]; let (b, h) = s.flaeche(); Rectangle::new(Point::new(dx + s.x as f32 * m, dy + s.y as f32 * m), Size::new(b as f32 * m, h as f32 * m)) }
    fn unter(&self, p: Point, g: Size) -> Option<usize> { (0..self.v.len()).rev().filter(|i| self.v[*i].an && self.v[*i].spiegelt == 0).find(|i| self.kasten(*i, g).contains(p)) }
}
impl canvas::Program<Message> for Bild<'_> {
    type State = Zug;
    fn update(&self, z: &mut Zug, e: &Event, b: Rectangle, c: mouse::Cursor) -> Option<Action<Message>> {
        match e {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => { let p = c.position_in(b)?; let i = self.unter(p, b.size())?; (z.nr, z.von, z.um) = (Some(i), p, iced::Vector::ZERO); Some(Action::publish(Message::Schirm(i)).and_capture()) }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if z.nr.is_some() && self.v.len() > 1 => { let p = c.position()?; z.um = Point::new(p.x - b.x, p.y - b.y) - z.von; Some(Action::request_redraw().and_capture()) }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => { let i = z.nr.take()?; let um = std::mem::take(&mut z.um); if i >= self.v.len() || um.x.abs() + um.y.abs() < 6.0 { return Some(Action::request_redraw()) } let m = self.mass(b.size()).0; let s = &self.v[i]; Some(Action::publish(Message::Gezogen(i, s.x + (um.x / m) as i32, s.y + (um.y / m) as i32)).and_capture()) }
            _ => None,
        }
    }
    fn draw(&self, z: &Zug, r: &iced::Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let f = self.f; let mut bild = Frame::new(r, b.size()); bild.fill(&Path::rounded_rectangle(Point::ORIGIN, b.size(), 12.0.into()), f.flaeche);
        let mut folge: Vec<usize> = (0..self.v.len()).filter(|i| self.v[*i].an && self.v[*i].spiegelt == 0).collect(); folge.sort_by_key(|i| z.nr == Some(*i));
        for i in folge {
            let mut k = self.kasten(i, b.size()); if z.nr == Some(i) { k.x += z.um.x; k.y += z.um.y } let k = k.shrink(2.0); let s = &self.v[i]; let an = i == self.aktiv; let p = |x: f32, y: f32| Point::new(k.x + k.width * x, k.y + k.height * y); let form = Path::rounded_rectangle(k.position(), k.size(), 8.0.into());
            // Die Schrift steht über den Bergen: Die Farben werden so weit heller oder dunkler, bis sie gut lesbar ist
            let hex = |c: Color| { let c = c.into_rgba8(); u32::from_be_bytes([0, c[0], c[1], c[2]]) }; let [fern, nah, vorn] = f.berge.map(|c| { use kern::designs::{kontrast, misch}; let v = (0..=10).map(|i| misch(hex(c), hex(f.grund), i as f32 / 10.0)).find(|v| kontrast(*v, hex(f.text)) >= 7.0).unwrap_or(hex(f.grund)); Color { a: c.a, ..Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8) } });
            bild.fill(&form, fern);
            // Berge bis knapp an den Rand, damit die runden Ecken frei bleiben
            for (c, l, o, u) in [(nah, 1, 0.14, 1.1), (vorn, 3, 0.20, 1.06)] {
                let ((x, y), v) = kern::designs::landschaft::kurven(kern::designs::landschaft::KETTEN[l]); let q = |x: f32, y: f32| p(x / 1440.0, (o + y / 560.0 * (u - o)).min(0.93));
                bild.fill(&Path::new(|w| { w.move_to(p(0.0, 0.93)); w.line_to(q(x, y)); for k in &v { w.bezier_curve_to(q(k[0], k[1]), q(k[2], k[3]), q(k[4], k[5])) } w.line_to(p(1.0, 0.93)); w.line_to(p(1.0 - 8.0 / k.width, 1.0)); w.line_to(p(8.0 / k.width, 1.0)); w.close() }), c)
            }
            bild.stroke(&form, Stroke::default().with_width(if an { 3.0 } else { 1.5 }).with_color(if an { f.akzent } else { f.aus }));
            let mut wort = |t: String, y: f32, px: f32, font, c: Color| bild.fill_text(Text { content: t, position: Point::new(k.center_x(), k.y + k.height / 2.0 + y), color: c, size: px.into(), font, align_x: alignment::Horizontal::Center.into(), align_y: alignment::Vertical::Center, max_width: k.width - 12.0, ..Default::default() });
            let klein = k.height < 90.0 || k.width < 130.0; let hz = s.jetzt().map(|m| format!("{} × {}, {} Hz", m.b, m.h, m.hz.round())).unwrap_or_default();
            if self.v.len() > 1 { wort((i + 1).to_string(), if klein { 0.0 } else { -30.0 }, 26.0, halbfett(), f.text) } if !klein { let y = if self.v.len() > 1 { 0.0 } else { -9.0 }; wort(s.name.clone(), y, 15.0, halbfett(), f.text); wort(hz, y + 20.0, 12.5, stil::schrift(), f.text) }
        }
        if self.v.iter().any(|s| s.an && s.spiegelt != 0) { bild.fill_text(Text { content: t("Alle zeigen das gleiche Bild").into(), position: Point::new(b.width / 2.0, b.height - 10.0), color: f.matt, size: 12.5.into(), font: stil::schrift(), align_x: alignment::Horizontal::Center.into(), align_y: alignment::Vertical::Center, ..Default::default() }) }
        vec![bild.into_geometry()]
    }
    fn mouse_interaction(&self, z: &Zug, b: Rectangle, c: mouse::Cursor) -> mouse::Interaction { if self.v.len() < 2 { return mouse::Interaction::None } if z.nr.is_some() { mouse::Interaction::Grabbing } else if c.position_in(b).and_then(|p| self.unter(p, b.size())).is_some() { mouse::Interaction::Grab } else { mouse::Interaction::None } }
}
