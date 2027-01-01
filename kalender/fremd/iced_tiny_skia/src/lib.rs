#![allow(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
pub mod window;

mod engine;
mod layer;
mod primitive;
mod settings;
mod text;

#[cfg(feature = "image")]
mod raster;

#[cfg(feature = "svg")]
mod vector;

#[cfg(feature = "geometry")]
pub mod geometry;

pub use iced_graphics as graphics;
pub use iced_graphics::core;

pub use layer::Layer;
pub use primitive::Primitive;
pub use settings::Settings;

#[cfg(feature = "geometry")]
pub use geometry::Geometry;

use crate::core::renderer;
use crate::core::{
    Background, Color, Font, Pixels, Point, Rectangle, Size, Transformation,
};
use crate::engine::Engine;
use crate::graphics::Viewport;
use crate::graphics::compositor;
use crate::graphics::text::{Editor, Paragraph};

/// A [`tiny-skia`] graphics renderer for [`iced`].
///
/// [`tiny-skia`]: https://github.com/RazrFalcon/tiny-skia
/// [`iced`]: https://github.com/iced-rs/iced
#[derive(Debug)]
pub struct Renderer {
    default_font: Font,
    default_text_size: Pixels,
    layers: layer::Stack,
    /// Je Faden einer; der erste beantwortet auch Fragen nach Bildgrössen
    engines: Vec<(Engine, engine::Maske)>,
}

impl Renderer {
    pub fn new(default_font: Font, default_text_size: Pixels) -> Self {
        Self {
            default_font,
            default_text_size,
            layers: layer::Stack::new(),
            engines: vec![(Engine::new(), engine::Maske::new(1, 1))],
        }
    }

    pub fn layers(&mut self) -> &[Layer] {
        self.layers.flush();
        self.layers.as_slice()
    }

    /// SuisseTux: Der Bereich wird in waagrechte Streifen geteilt, die gleichzeitig entstehen. Jeder Faden hat
    /// eigene Zwischenspeicher und bekommt bei gleichem Bereich immer denselben Streifen.
    pub fn draw(
        &mut self,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        viewport: &Viewport,
        damage: &[Rectangle],
        background_color: Color,
    ) {
        let scale_factor = viewport.scale_factor();
        let (width, height) = (pixels.width(), pixels.height());

        self.layers.flush();

        // Auf ganze Bildpunkte, damit an den Rändern nichts doppelt oder halb gezeichnet wird
        let damage: Vec<Rectangle> = damage
            .iter()
            .filter_map(|r| {
                let r = *r * scale_factor;
                let (x, y) = (r.x.floor().max(0.0), r.y.floor().max(0.0));
                let b = (r.x + r.width).ceil().min(width as f32) - x;
                let h = (r.y + r.height).ceil().min(height as f32) - y;
                (b >= 1.0 && h >= 1.0).then(|| Rectangle::new(Point::new(x, y), Size::new(b, h)))
            })
            .collect();
        let Some(oben) = damage.iter().map(|r| r.y as u32).min() else {
            return;
        };
        let unten = damage.iter().map(|r| (r.y + r.height) as u32).max().unwrap_or(oben);
        let punkte: f32 = damage.iter().map(|r| r.width * r.height).sum();

        let kerne = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let teile = if punkte < 60_000.0 { 1 } else { kerne.min(((unten - oben) / 48).max(1) as usize) };
        let hoehe = (unten - oben).div_ceil(teile as u32);
        while self.engines.len() < teile {
            self.engines.push((Engine::new(), engine::Maske::new(1, 1)));
        }

        let layers = self.layers.as_slice();
        let zeile = width as usize * 4;
        let daten = &mut pixels.data_mut()[oben as usize * zeile..unten as usize * zeile];
        let damage = &damage;

        std::thread::scope(|s| {
            let mut stuecke: Vec<_> = daten
                .chunks_mut(hoehe as usize * zeile)
                .zip(&mut self.engines)
                .enumerate()
                .map(|(i, (daten, (engine, maske)))| {
                    move || {
                        let hier = (daten.len() / zeile) as u32;
                        if !maske.passt(width, hier) {
                            *maske = engine::Maske::new(width, hier);
                        }
                        let mut pixels = tiny_skia::PixmapMut::from_bytes(daten, width, hier)
                            .expect("Create strip");
                        let y = (oben + i as u32 * hoehe) as f32;
                        streifen(layers, engine, &mut pixels, maske, scale_factor, y, damage, background_color);
                        engine.trim();
                    }
                })
                .collect();
            let letztes = stuecke.pop();
            for f in stuecke {
                let _ = s.spawn(f);
            }
            if let Some(mut f) = letztes {
                f();
            }
        });
    }
}

/// Zeichnet den Streifen, der `versatz` Bildpunkte unter dem oberen Rand beginnt
fn streifen(
    layers: &[Layer],
    engine: &mut Engine,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: &mut engine::Maske,
    scale_factor: f32,
    versatz: f32,
    damage: &[Rectangle],
    background_color: Color,
) {
    let lage = Transformation::translate(0.0, -versatz) * Transformation::scale(scale_factor);
    let flaeche = Rectangle::with_size(Size::new(pixels.width() as f32, pixels.height() as f32));

    for damage_bounds in damage {
        let Some(damage_bounds) = Rectangle {
            y: damage_bounds.y - versatz,
            ..*damage_bounds
        }
        .intersection(&flaeche) else {
            continue;
        };

        pixels.fill_rect(
            tiny_skia::Rect::from_xywh(
                damage_bounds.x,
                damage_bounds.y,
                damage_bounds.width,
                damage_bounds.height,
            )
            .expect("Create damage rectangle"),
            &tiny_skia::Paint {
                shader: tiny_skia::Shader::SolidColor(engine::into_color(background_color)),
                anti_alias: false,
                blend_mode: tiny_skia::BlendMode::Source,
                ..Default::default()
            },
            tiny_skia::Transform::identity(),
            None,
        );

        for layer in layers {
            let Some(layer_bounds) = damage_bounds.intersection(&(layer.bounds * lage)) else {
                continue;
            };

            clip_mask.setzen(layer_bounds);

            for (quad, background) in &layer.quads {
                engine.draw_quad(quad, background, lage, pixels, clip_mask, layer_bounds);
            }

            for group in &layer.primitives {
                let Some(group_bounds) = (group.clip_bounds() * lage).intersection(&layer_bounds) else {
                    continue;
                };

                clip_mask.setzen(group_bounds);

                for primitive in group.as_slice() {
                    engine.draw_primitive(
                        primitive,
                        lage * group.transformation(),
                        pixels,
                        clip_mask,
                        group_bounds,
                    );
                }

                clip_mask.setzen(layer_bounds);
            }

            for image in &layer.images {
                engine.draw_image(image, lage, pixels, clip_mask, layer_bounds);
            }

            for group in &layer.text {
                for text in group.as_slice() {
                    clip_mask.setzen(layer_bounds);
                    engine.draw_text(
                        text,
                        lage * group.transformation(),
                        pixels,
                        clip_mask,
                        layer_bounds,
                    );
                }
            }
        }
    }
}

impl core::Renderer for Renderer {
    fn start_layer(&mut self, bounds: Rectangle) {
        self.layers.push_clip(bounds);
    }

    fn end_layer(&mut self) {
        self.layers.pop_clip();
    }

    fn start_transformation(&mut self, transformation: Transformation) {
        self.layers.push_transformation(transformation);
    }

    fn end_transformation(&mut self) {
        self.layers.pop_transformation();
    }

    fn fill_quad(
        &mut self,
        quad: renderer::Quad,
        background: impl Into<Background>,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_quad(quad, background.into(), transformation);
    }

    fn reset(&mut self, new_bounds: Rectangle) {
        self.layers.reset(new_bounds);
    }

    fn allocate_image(
        &mut self,
        _handle: &core::image::Handle,
        callback: impl FnOnce(Result<core::image::Allocation, core::image::Error>)
        + Send
        + 'static,
    ) {
        #[cfg(feature = "image")]
        #[allow(unsafe_code)]
        // TODO: Concurrency
        callback(self.engines[0].0.raster_pipeline.load(_handle));

        #[cfg(not(feature = "image"))]
        callback(Err(core::image::Error::Unsupported));
    }
}

impl core::text::Renderer for Renderer {
    type Font = Font;
    type Paragraph = Paragraph;
    type Editor = Editor;

    const ICON_FONT: Font = Font::with_name("Iced-Icons");
    const CHECKMARK_ICON: char = '\u{f00c}';
    const ARROW_DOWN_ICON: char = '\u{e800}';
    const ICED_LOGO: char = '\u{e801}';
    const SCROLL_UP_ICON: char = '\u{e802}';
    const SCROLL_DOWN_ICON: char = '\u{e803}';
    const SCROLL_LEFT_ICON: char = '\u{e804}';
    const SCROLL_RIGHT_ICON: char = '\u{e805}';

    fn default_font(&self) -> Self::Font {
        self.default_font
    }

    fn default_size(&self) -> Pixels {
        self.default_text_size
    }

    fn fill_paragraph(
        &mut self,
        text: &Self::Paragraph,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();

        layer.draw_paragraph(
            text,
            position,
            color,
            clip_bounds,
            transformation,
        );
    }

    fn fill_editor(
        &mut self,
        editor: &Self::Editor,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_editor(editor, position, color, clip_bounds, transformation);
    }

    fn fill_text(
        &mut self,
        text: core::Text,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_text(text, position, color, clip_bounds, transformation);
    }
}

impl graphics::text::Renderer for Renderer {
    fn fill_raw(&mut self, raw: graphics::text::Raw) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_text_raw(raw, transformation);
    }
}

#[cfg(feature = "geometry")]
impl graphics::geometry::Renderer for Renderer {
    type Geometry = Geometry;
    type Frame = geometry::Frame;

    fn new_frame(&self, bounds: Rectangle) -> Self::Frame {
        geometry::Frame::new(bounds)
    }

    fn draw_geometry(&mut self, geometry: Self::Geometry) {
        let (layer, transformation) = self.layers.current_mut();

        match geometry {
            Geometry::Live {
                primitives,
                images,
                text,
                clip_bounds,
            } => {
                layer.draw_primitive_group(
                    primitives,
                    clip_bounds,
                    transformation,
                );

                for image in images {
                    layer.draw_image(image, transformation);
                }

                layer.draw_text_group(text, clip_bounds, transformation);
            }
            Geometry::Cache(cache) => {
                layer.draw_primitive_cache(
                    cache.primitives,
                    cache.clip_bounds,
                    transformation,
                );

                for image in cache.images.iter() {
                    layer.draw_image(image.clone(), transformation);
                }

                layer.draw_text_cache(
                    cache.text,
                    cache.clip_bounds,
                    transformation,
                );
            }
        }
    }
}

impl graphics::mesh::Renderer for Renderer {
    fn draw_mesh(&mut self, _mesh: graphics::Mesh) {
        log::warn!("iced_tiny_skia does not support drawing meshes");
    }

    fn draw_mesh_cache(&mut self, _cache: iced_graphics::mesh::Cache) {
        log::warn!("iced_tiny_skia does not support drawing meshes");
    }
}

#[cfg(feature = "image")]
impl core::image::Renderer for Renderer {
    type Handle = core::image::Handle;

    fn load_image(
        &self,
        handle: &Self::Handle,
    ) -> Result<core::image::Allocation, core::image::Error> {
        self.engines[0].0.raster_pipeline.load(handle)
    }

    fn measure_image(
        &self,
        handle: &Self::Handle,
    ) -> Option<crate::core::Size<u32>> {
        self.engines[0].0.raster_pipeline.dimensions(handle)
    }

    fn draw_image(
        &mut self,
        image: core::Image,
        bounds: Rectangle,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_raster(image, bounds, clip_bounds, transformation);
    }
}

#[cfg(feature = "svg")]
impl core::svg::Renderer for Renderer {
    fn measure_svg(
        &self,
        handle: &core::svg::Handle,
    ) -> crate::core::Size<u32> {
        self.engines[0].0.vector_pipeline.viewport_dimensions(handle)
    }

    fn draw_svg(
        &mut self,
        svg: core::Svg,
        bounds: Rectangle,
        clip_bounds: Rectangle,
    ) {
        let (layer, transformation) = self.layers.current_mut();
        layer.draw_svg(svg, bounds, clip_bounds, transformation);
    }
}

impl compositor::Default for Renderer {
    type Compositor = window::Compositor;
}

impl renderer::Headless for Renderer {
    async fn new(
        default_font: Font,
        default_text_size: Pixels,
        backend: Option<&str>,
    ) -> Option<Self> {
        if backend.is_some_and(|backend| {
            !["tiny-skia", "tiny_skia"].contains(&backend)
        }) {
            return None;
        }

        Some(Self::new(default_font, default_text_size))
    }

    fn name(&self) -> String {
        "tiny-skia".to_owned()
    }

    fn screenshot(
        &mut self,
        size: Size<u32>,
        scale_factor: f32,
        background_color: Color,
    ) -> Vec<u8> {
        let viewport = Viewport::with_physical_size(size, scale_factor);

        window::compositor::screenshot(self, &viewport, background_color)
    }
}
