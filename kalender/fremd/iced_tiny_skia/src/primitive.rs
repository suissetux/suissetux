use crate::core::Rectangle;

#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// A path filled with some paint.
    Fill {
        /// The path to fill.
        path: tiny_skia::Path,
        /// The paint to use.
        paint: tiny_skia::Paint<'static>,
        /// The fill rule to follow.
        rule: tiny_skia::FillRule,
    },
    /// A path stroked with some paint.
    Stroke {
        /// The path to stroke.
        path: tiny_skia::Path,
        /// The paint to use.
        paint: tiny_skia::Paint<'static>,
        /// The stroke settings.
        stroke: tiny_skia::Stroke,
    },
}

impl Primitive {
    /// Returns the visible bounds of the [`Primitive`].
    pub fn visible_bounds(&self) -> Rectangle {
        let bounds = match self {
            Primitive::Fill { path, .. } => path.bounds(),
            Primitive::Stroke { path, .. } => path.bounds(),
        };
        let rand = match self {
            Primitive::Fill { .. } => 0.0,
            Primitive::Stroke { stroke, .. } => strichrand(stroke),
        };

        Rectangle {
            x: bounds.x(),
            y: bounds.y(),
            width: bounds.width(),
            height: bounds.height(),
        }
        .expand(rand)
    }
}

/// SuisseTux: So weit reicht ein Strich über seinen Pfad hinaus. Ohne das bleiben beim Auffrischen Reste seines Randes stehen,
/// und waagrechte oder senkrechte Linien gelten als leer.
fn strichrand(stroke: &tiny_skia::Stroke) -> f32 {
    let spitze = match stroke.line_join {
        tiny_skia::LineJoin::Miter | tiny_skia::LineJoin::MiterClip => stroke.miter_limit.max(1.0),
        _ => 1.0,
    };
    let ende = if stroke.line_cap == tiny_skia::LineCap::Square { std::f32::consts::SQRT_2 } else { 1.0 };

    // Haarlinien werden einen Bildpunkt breit gemalt, dazu kommt die Kantenglättung
    stroke.width.max(1.0) / 2.0 * spitze.max(ende) + 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strich(path: tiny_skia::Path, stroke: tiny_skia::Stroke) -> Rectangle {
        Primitive::Stroke { path, paint: tiny_skia::Paint::default(), stroke }.visible_bounds()
    }

    /// Jeder gemalte Bildpunkt liegt im gemeldeten Bereich
    #[test]
    fn strich_liegt_ganz_im_bereich() {
        use tiny_skia::{LineCap, LineJoin, PathBuilder, Pixmap, Stroke, Transform};
        let ecke = || { let mut p = PathBuilder::new(); p.move_to(60.0, 140.0); p.line_to(100.0, 60.0); p.line_to(140.0, 140.0); p.finish().unwrap() };
        let gerade = || { let mut p = PathBuilder::new(); p.move_to(60.0, 100.0); p.line_to(140.0, 100.0); p.finish().unwrap() };
        for path in [PathBuilder::from_circle(100.0, 100.0, 47.0).unwrap(), ecke(), gerade()] {
            for line_join in [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel] {
                for line_cap in [LineCap::Butt, LineCap::Round, LineCap::Square] {
                    for width in [0.5, 2.0, 11.0] {
                        let stroke = Stroke { width, line_join, line_cap, ..Stroke::default() };
                        let mut bild = Pixmap::new(200, 200).unwrap();
                        let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
                        paint.set_color_rgba8(0, 0, 0, 255);
                        bild.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                        let b = strich(path.clone(), stroke);
                        assert!(b.height > 1.0 && b.width > 1.0);
                        for (i, _) in bild.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 0) {
                            let (x, y) = ((i % 200) as f32, (i / 200) as f32);
                            assert!(x >= b.x.floor() && y >= b.y.floor() && x < (b.x + b.width).ceil() && y < (b.y + b.height).ceil(), "{x},{y} ausserhalb {b:?}");
                        }
                    }
                }
            }
        }
    }
}
