// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben und Formen aus dem Entwurf 07 (`Designs/07-sui-rechner`)
use iced::widget::{container, scrollable, text_input};
use iced::{Border, Color, Font, Shadow, Theme, Vector, font::Weight};

/// Schrift der Oberfläche: beim Start aus „Schrift und Symbole“, sonst Figtree
static ART: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
/// Für π, √ und Klammern wie ⌊x⌋, die Figtree nicht hat
pub const FORMEL: Font = Font::with_name("Noto Sans Math");
/// Grundschrift 10 Punkt: Die Masse aus den Entwürfen galten für 11. Kleines bleibt lesbar und schrumpft höchstens bis 11,5 Pixel
pub fn px(v: f32) -> f32 { let k = (v * 20.0 / 11.0).round() / 2.0; if v <= 11.5 { v } else { k.max(11.5) } }
pub fn schrift_waehlen(name: &'static str) { let _ = ART.set(name); }
pub fn schrift() -> Font { Font::with_name(ART.get().copied().unwrap_or("Figtree")) }
pub fn halbfett() -> Font { Font { weight: Weight::Semibold, ..schrift() } }
pub fn mittel() -> Font { Font { weight: Weight::Medium, ..schrift() } }

pub const fn rgb(c: u32) -> Color { Color { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a: 1.0 } }
pub fn deck(c: Color, a: f32) -> Color { Color { a: c.a * a, ..c } }
/// `a` zu `b`, `t` von 0 bis 1
pub fn misch(a: Color, b: Color, t: f32) -> Color { let m = |x: f32, y: f32| x + (y - x) * t; Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farben {
    pub dunkel: bool, pub grund: Color, pub karte: Color, /** Funktionstasten */ pub taste: Color, pub text: Color, pub matt: Color, pub aus: Color, pub linie: Color, pub akzent: Color, pub auf: Color, pub sanft: Color, pub gefahr: Color, /** Kurven der Grafik */ pub kurven: [Color; 6],
    /** Deckkraft beim Ein- und Ausblenden */ pub da: f32,
}
impl Farben {
    pub fn neu(dunkel: bool) -> Self {
        if dunkel { Self { dunkel, grund: rgb(0x1d1f24), karte: rgb(0x33363e), taste: rgb(0x292b31), text: rgb(0xf4f5f7), matt: rgb(0xb9bdc7), aus: rgb(0x6f7480), linie: rgb(0x3d4048), akzent: rgb(0x6cb1ff), auf: rgb(0x0a1a2e), sanft: rgb(0x37465c), gefahr: rgb(0xff9a9f), kurven: [rgb(0x6cb1ff), rgb(0xff8f86), rgb(0x6fd6a0), rgb(0xffb765), rgb(0xc3a2ff), rgb(0x5fd4cf)], da: 1.0 } }
        else { Self { dunkel, grund: rgb(0xf3f5f9), karte: rgb(0xffffff), taste: rgb(0xf8f9fc), text: rgb(0x1b1b1f), matt: rgb(0x555963), aus: rgb(0xa2a7b2), linie: rgb(0xdfe2e9), akzent: rgb(0x0b5fcc), auf: rgb(0xffffff), sanft: rgb(0xdfeafa), gefahr: rgb(0xb3261e), kurven: [rgb(0x0b5fcc), rgb(0xc9342f), rgb(0x12805f), rgb(0xc65f10), rgb(0x6f42c8), rgb(0x0e7c86)], da: 1.0 } }
    }
    /// Im gewählten Design (Kennung aus den Einstellungen); beim Grunddesign genau die Werte oben. Warnfarben bleiben, wie sie sind.
    pub fn design(dunkel: bool, id: &str) -> Self {
        let f = Self::neu(dunkel); let Some(s) = kern::designs::eigen(id, dunkel) else { return f };
        Self { grund: rgb(s.feld), karte: rgb(s.karte), text: rgb(s.text), matt: rgb(s.matt), linie: rgb(s.linie), akzent: rgb(s.akzent), auf: rgb(s.auf), sanft: rgb(s.weich), taste: rgb(s.mitte()), aus: rgb(s.aus()), ..f }
    }
    /// Alle Farben mit verminderter Deckkraft, für weiche Übergänge
    pub fn mit(self, a: f32) -> Self { let d = |c| deck(c, a); Self { grund: self.grund, karte: d(self.karte), taste: d(self.taste), text: d(self.text), matt: d(self.matt), aus: d(self.aus), linie: d(self.linie), akzent: d(self.akzent), auf: d(self.auf), sanft: d(self.sanft), gefahr: d(self.gefahr), kurven: self.kurven.map(d), da: self.da * a, dunkel: self.dunkel } }
    pub fn thema(&self) -> Theme { Theme::custom("SuisseTux", iced::theme::Palette { background: self.grund, text: self.text, primary: self.akzent, success: self.kurven[2], warning: self.kurven[3], danger: self.gefahr }) }
    pub fn schatten(&self, hoehe: f32, weich: f32, a: f32) -> Shadow { Shadow { color: Color { a: a * self.da * if self.dunkel { 2.0 } else { 1.0 }, ..rgb(0x0a1222) }, offset: Vector::new(0.0, hoehe), blur_radius: weich } }
    /// Fläche unter dem Mauszeiger: hell etwas dunkler, dunkel etwas heller
    pub fn drueber(&self, c: Color, stark: bool) -> Color { let t = if stark { 0.11 } else { 0.055 }; misch(c, if self.dunkel { Color { a: c.a, ..rgb(0xffffff) } } else { Color { a: c.a, ..rgb(0x0a1a3a) } }, t) }
}

fn rand(c: Color, b: f32, r: f32) -> Border { Border { color: c, width: b, radius: r.into() } }
pub fn voll(c: Color, r: f32) -> container::Style { container::Style { background: Some(c.into()), border: rand(Color::TRANSPARENT, 0.0, r), ..Default::default() } }
pub fn schwebend(f: Farben) -> container::Style { container::Style { background: Some(f.karte.into()), border: rand(f.linie, 1.0, 12.0), shadow: f.schatten(10.0, 30.0, 0.2), ..Default::default() } }
pub fn eingabe(f: Farben, falsch: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, s| { let an = matches!(s, text_input::Status::Focused { .. }); text_input::Style { background: f.karte.into(), border: rand(if falsch { f.gefahr } else if an { f.akzent } else { f.linie }, if an || falsch { 2.0 } else { 1.0 }, 7.0), icon: f.matt, placeholder: f.aus, value: f.text, selection: deck(f.akzent, 0.35) } }
}
/// Eingabe ohne eigenen Rahmen, die Zeile darum zeichnet ihn
pub fn eingabe_offen(f: Farben) -> impl Fn(&Theme, text_input::Status) -> text_input::Style { move |t, s| text_input::Style { background: Color::TRANSPARENT.into(), border: rand(Color::TRANSPARENT, 0.0, 0.0), ..eingabe(f, false)(t, s) } }
/// Schmaler Balken am Rand, der keinen Text verdeckt; greifen lässt er sich auf 9 Punkten Breite
pub fn balken() -> scrollable::Direction { scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(9).scroller_width(5).margin(0)) }
pub fn rollen(f: Farben) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |t, s| {
        let an = matches!(s, scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { .. });
        let r = scrollable::Rail { background: None, border: rand(Color::TRANSPARENT, 0.0, 4.0), scroller: scrollable::Scroller { background: deck(f.text, if an { 0.45 } else { 0.22 }).into(), border: rand(Color::TRANSPARENT, 0.0, 4.0) } };
        scrollable::Style { container: Default::default(), vertical_rail: r, horizontal_rail: r, gap: None, ..scrollable::default(t, s) }
    }
}
