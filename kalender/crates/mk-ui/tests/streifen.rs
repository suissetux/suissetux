// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Der Zeichner ohne Grafikkarte teilt grosse Flächen in Streifen. Das Bild muss gleich sein wie am Stück gezeichnet, auch wenn Zeilen auf halben Bildpunkten beginnen.
use iced_tiny_skia::{Renderer, core::{Color, Font, Pixels, Point, Rectangle, Renderer as _, Size, alignment, text::{Alignment, LineHeight, Renderer as _, Shaping, Text, Wrapping}}, graphics::Viewport};

const B: u32 = 420;
const H: u32 = 800;

fn malen(r: &mut Renderer, skala: f32, teile: &[Rectangle]) -> Vec<u8> {
    let mut d = vec![0; (B * H * 4) as usize]; let v = Viewport::with_physical_size(Size::new(B, H), skala);
    for t in teile { r.draw(&mut tiny_skia::PixmapMut::from_bytes(&mut d, B, H).unwrap(), &v, &[*t * (1.0 / skala)], Color::WHITE); } d
}
#[test] fn text_an_der_streifengrenze() {
    for skala in [1.0, 1.25, 2.0] {
        let mut r = Renderer::new(Font::DEFAULT, Pixels(16.0)); let ganz = Rectangle::new(Point::ORIGIN, Size::new(B as f32, H as f32)); r.reset(ganz * (1.0 / skala));
        for i in 0..40 {
            let text = Text { content: "Höher wirkt flüssiger, Bildschirm (HDR)".into(), bounds: Size::new(400.0, 40.0), size: Pixels(13.0), line_height: LineHeight::default(), font: Font::DEFAULT, align_x: Alignment::Left, align_y: alignment::Vertical::Top, shaping: Shaping::Advanced, wrapping: Wrapping::None };
            r.fill_text(text, Point::new(8.3, i as f32 * 20.0 + (i % 8) as f32 * 0.125), Color::BLACK, ganz);
        }
        // Unter 60'000 Punkten zeichnet ein einziger Faden von ganz oben bis ganz unten: Spalten von 60 Punkten, zusammen das ganze Bild
        let spalten: Vec<Rectangle> = (0..B / 60).map(|i| Rectangle::new(Point::new((i * 60) as f32, 0.0), Size::new(60.0, H as f32))).collect();
        let mut hoch = vec![0; (B * H * 4) as usize]; let zeile = (B * 4) as usize;
        for (i, t) in spalten.iter().enumerate() { let d = malen(&mut r, skala, &[*t]); for y in 0..H as usize { let (a, e) = (y * zeile + i * 240, y * zeile + (i + 1) * 240); hoch[a..e].copy_from_slice(&d[a..e]); } }
        let streifen = malen(&mut r, skala, &[ganz]); assert!(streifen.iter().any(|b| *b < 100), "nichts gezeichnet"); if let Ok(o) = std::env::var("STREIFEN_BILD") { std::fs::write(format!("{o}/st-{skala}.raw"), &streifen).unwrap(); }
        let falsch = streifen.chunks(zeile).zip(hoch.chunks(zeile)).enumerate().filter(|(_, (a, b))| a != b).map(|(y, _)| y).collect::<Vec<_>>(); assert!(falsch.is_empty(), "Skalierung {skala}: Zeilen {falsch:?}");
    }
}
