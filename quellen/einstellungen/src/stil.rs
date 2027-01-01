// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben und Formen aus den Entwürfen (`Wissen/03-Desktop-und-Grafik.md`), gleich wie Taskleiste und Startmenü.
use iced::widget::{container, scrollable, slider, text_input};
use iced::{Border, Color, Font, Shadow, Theme, Vector, font::Weight};

/// Standard für Text und für Terminal und Code
pub const FIGTREE: Font = Font::with_name("Figtree"); pub const CODE: Font = Font::with_name("Monaspace Neon Var");
/// Schrift der Oberfläche: beim Start aus „Schrift und Symbole“, sonst Figtree
static ART: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
/// Grundschrift 10 Punkt: Die Masse aus den Entwürfen galten für 11. Kleines bleibt lesbar und schrumpft höchstens bis 11,5 Pixel
pub fn px(v: f32) -> f32 { let k = (v * 20.0 / 11.0).round() / 2.0; if v <= 11.5 { v } else { k.max(11.5) } }
pub fn schrift_waehlen(name: &'static str) { let _ = ART.set(name); }
pub fn schrift() -> Font { Font::with_name(ART.get().copied().unwrap_or("Figtree")) }
pub fn halbfett() -> Font { Font { weight: Weight::Semibold, ..schrift() } }
pub fn mittel() -> Font { Font { weight: Weight::Medium, ..schrift() } }

pub const fn rgb(c: u32) -> Color {
    Color { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a: 1.0 }
}
pub fn deck(c: Color, a: f32) -> Color { Color { a: c.a * a, ..c } }
/// `a` zu `b`, `t` von 0 bis 1
pub fn misch(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * t;
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farben {
    pub dunkel: bool,
    pub grund: Color, pub karte: Color, pub text: Color, pub matt: Color, pub linie: Color,
    pub akzent: Color, pub auf: Color, pub sanft: Color, pub feld: Color, pub aus: Color,
    pub gefahr: Color, pub gut: Color, pub flaeche: Color, pub berge: [Color; 3],
    /// Deckkraft beim Ein- und Ausblenden
    pub da: f32,
}
impl Farben {
    pub fn neu(dunkel: bool) -> Self {
        if dunkel {
            Self { dunkel, grund: rgb(0x17181c), karte: rgb(0x292b31), text: rgb(0xf4f5f7), matt: rgb(0xb9bdc7), linie: rgb(0x3d4048), akzent: rgb(0x6cb1ff), auf: rgb(0x0a1a2e), sanft: rgb(0x37465c), feld: rgb(0x202227), aus: rgb(0x81868f),
                gefahr: rgb(0xff9a9f), gut: rgb(0x7bd88f), flaeche: rgb(0x202227), berge: [rgb(0x3b3a9c), rgb(0x322f86), rgb(0x24225f)], da: 1.0 }
        } else {
            Self { dunkel, grund: rgb(0xf7f8fa), karte: rgb(0xffffff), text: rgb(0x1b1b1f), matt: rgb(0x555963), linie: rgb(0xe1e3e8), akzent: rgb(0x0b5fcc), auf: rgb(0xffffff), sanft: rgb(0xe3edfb), feld: rgb(0xf7f8fa), aus: rgb(0x81868f),
                gefahr: rgb(0xb3261e), gut: rgb(0x0f7b0f), flaeche: rgb(0xdde2ea), berge: [rgb(0xbfcbfa), rgb(0x8e92f4), rgb(0x5b53de)], da: 1.0 }
        }
    }
    /// Im gewählten Design (Kennung aus den Einstellungen); beim Grunddesign genau die Werte oben. Warnfarben bleiben, wie sie sind.
    pub fn design(dunkel: bool, id: &str) -> Self {
        let f = Self::neu(dunkel); let Some(s) = kern::designs::eigen(id, dunkel) else { return f };
        Self { grund: rgb(s.feld), karte: rgb(s.karte), text: rgb(s.text), matt: rgb(s.matt), linie: rgb(s.linie), akzent: rgb(s.akzent), auf: rgb(s.auf), sanft: rgb(s.weich), feld: rgb(s.feld), aus: rgb(s.aus()), flaeche: rgb(if dunkel { s.feld } else { s.linie }), berge: s.berge().map(rgb), ..f }
    }
    /// Alle Farben mit verminderter Deckkraft, für weiche Übergänge
    pub fn mit(self, a: f32) -> Self {
        let d = |c| deck(c, a);
        Self { grund: self.grund, karte: d(self.karte), text: d(self.text), matt: d(self.matt), linie: d(self.linie), akzent: d(self.akzent), auf: d(self.auf), sanft: d(self.sanft), feld: d(self.feld), aus: d(self.aus),
            gefahr: d(self.gefahr), gut: d(self.gut), flaeche: d(self.flaeche), berge: self.berge.map(d), da: self.da * a, dunkel: self.dunkel }
    }
    pub fn thema(&self) -> Theme {
        Theme::custom("SuisseTux", iced::theme::Palette { background: self.grund, text: self.text, primary: self.akzent, success: self.gut, warning: rgb(0xb36b00), danger: self.gefahr })
    }
    fn schatten(&self, hoehe: f32, weich: f32, a: f32) -> Shadow {
        Shadow { color: Color { a: a * self.da * if self.dunkel { 2.0 } else { 1.0 }, ..rgb(0x0a1222) }, offset: Vector::new(0.0, hoehe), blur_radius: weich }
    }
}

fn rand(c: Color, b: f32, r: f32) -> Border { Border { color: c, width: b, radius: r.into() } }
pub fn voll(c: Color, r: f32) -> container::Style { container::Style { background: Some(c.into()), border: rand(Color::TRANSPARENT, 0.0, r), ..Default::default() } }
pub fn karte(f: Farben) -> container::Style { container::Style { background: Some(f.karte.into()), border: rand(f.linie, 1.0, 12.0), shadow: f.schatten(1.0, 4.0, 0.05), ..Default::default() } }
pub fn schwebend(f: Farben) -> container::Style { container::Style { background: Some(f.karte.into()), border: rand(f.linie, 1.0, 16.0), shadow: f.schatten(12.0, 36.0, 0.22), ..Default::default() } }

pub fn eingabe(f: Farben) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, s| { let an = matches!(s, text_input::Status::Focused { .. }); text_input::Style { background: f.feld.into(), border: rand(if an { f.akzent } else { f.linie }, if an { 2.0 } else { 1.0 }, 9.0), icon: f.matt, placeholder: f.matt, value: f.text, selection: deck(f.akzent, 0.35) } }
}
pub fn regler(f: Farben) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_, s| slider::Style { rail: slider::Rail { backgrounds: (f.akzent.into(), misch(f.linie, f.matt, 0.25).into()), width: 6.0, border: rand(Color::TRANSPARENT, 0.0, 3.0) },
        handle: slider::Handle { shape: slider::HandleShape::Circle { radius: if matches!(s, slider::Status::Active) { 10.0 } else { 11.0 } }, background: f.akzent.into(), border_width: 3.0, border_color: if f.dunkel { f.text } else { rgb(0xffffff) } } }
}
pub fn rollen(f: Farben) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |t, s| {
        let an = matches!(s, scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { .. });
        let r = scrollable::Rail { background: None, border: rand(Color::TRANSPARENT, 0.0, 4.0), scroller: scrollable::Scroller { background: deck(f.text, if an { 0.45 } else { 0.22 }).into(), border: rand(Color::TRANSPARENT, 0.0, 4.0) } };
        scrollable::Style { container: Default::default(), vertical_rail: r, horizontal_rail: r, gap: None, ..scrollable::default(t, s) }
    }
}
