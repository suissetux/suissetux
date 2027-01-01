// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben aus `design/farben.json`, für hell und dunkel
use daten::modell::{Farbe, Ton};
use iced::widget::{container, scrollable, text_input};
use iced::{Border, Color, Font, Theme, font::Weight};

/// Schrift der Oberfläche: beim Start aus „Schrift und Symbole“, sonst Figtree
static ART: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
pub fn schrift_waehlen(name: &'static str) { let _ = ART.set(name); }
pub fn schriftname() -> &'static str { ART.get().copied().unwrap_or("Figtree") }
pub fn schrift() -> Font { Font::with_name(schriftname()) }
pub fn mittel() -> Font { Font { weight: Weight::Medium, ..schrift() } }
pub fn halbfett() -> Font { Font { weight: Weight::Semibold, ..schrift() } }
pub fn fett() -> Font { Font { weight: Weight::Bold, ..schrift() } }

// ---- Grössen ----
/// Die Seiten nennen überall die Masse des Entwurfs. Wie gross sie wirklich erscheinen, steht nur hier:
/// Schrift 10 % kleiner; Symbole, Logos, Karten, Diagramme und Abstände unterhalb des Seitentitels 15 % kleiner.
const SCHRIFT: f32 = 0.9;
const GRAFIK: f32 = 0.85;
/// Kleiner wird keine Schrift, damit sie lesbar bleibt
const LESBAR: f32 = 11.5;
pub fn punkt(x: f32) -> f32 { (x * SCHRIFT).max(LESBAR.min(x)) }
pub fn klein(x: f32) -> f32 { (x * GRAFIK).round() }
/// Breiten und Höhen, in die Text passen muss: Sie schrumpfen nur so stark wie die Schrift
pub fn knapp(x: f32) -> f32 { (x * SCHRIFT).round() }
/// Platz in den Massen des Entwurfs
pub fn entwurf(x: f32) -> f32 { x / SCHRIFT }
pub fn innen(oben: f32, rechts: f32, unten: f32, links: f32) -> iced::Padding { iced::Padding { top: klein(oben), right: klein(rechts), bottom: klein(unten), left: klein(links) } }

pub const fn rgb(c: u32) -> Color { Color { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a: 1.0 } }
pub fn deck(c: Color, a: f32) -> Color { Color { a: c.a * a, ..c } }
/// `a` zu `b`, `t` von 0 bis 1
pub fn misch(a: Color, b: Color, t: f32) -> Color { let m = |x: f32, y: f32| x + (y - x) * t; Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farben {
    pub dunkel: bool, pub grund: Color, pub karte: Color, pub text: Color, pub matt: Color, pub linie: Color, pub akzent: Color, pub auf: Color, pub sanft: Color, pub warm: Color, pub strom: Color, pub gut: Color,
    /// Nur für echte Warnungen
    pub gefahr: Color,
    /// Logo-Felder sind immer weiss
    pub weiss: Color, pub tinte: Color,
    /// Deckkraft beim Einblenden
    pub da: f32,
}
impl Farben {
    pub fn neu(dunkel: bool) -> Self {
        let fest = |grund, karte, text, matt, linie, akzent, auf, sanft, warm, strom, gut, gefahr| Self { dunkel, grund: rgb(grund), karte: rgb(karte), text: rgb(text), matt: rgb(matt), linie: rgb(linie), akzent: rgb(akzent), auf: rgb(auf), sanft: rgb(sanft), warm: rgb(warm), strom: rgb(strom), gut: rgb(gut), gefahr: rgb(gefahr), weiss: rgb(0xffffff), tinte: rgb(0x3c4350), da: 1.0 };
        if dunkel { fest(0x17181c, 0x25272d, 0xf4f5f7, 0xb9bdc7, 0x3d4048, 0x6cb1ff, 0x0a1a2e, 0x37404f, 0xff9f5a, 0xf2c14b, 0x7ddb9a, 0xff9a9f) } else { fest(0xf7f8fa, 0xffffff, 0x1b1b1f, 0x555963, 0xe1e3e8, 0x0b5fcc, 0xffffff, 0xe3edfb, 0xde6420, 0xd99a0b, 0x15703a, 0xb3261e) }
    }
    /// Im gewählten Design (Kennung aus den Einstellungen); beim Grunddesign genau die Werte oben. Warnfarben bleiben, wie sie sind.
    pub fn design(dunkel: bool, id: &str) -> Self {
        let f = Self::neu(dunkel); let Some(s) = kern::designs::eigen(id, dunkel) else { return f };
        Self { grund: rgb(s.feld), karte: rgb(s.karte), text: rgb(s.text), matt: rgb(s.matt), linie: rgb(s.linie), akzent: rgb(s.akzent), auf: rgb(s.auf), sanft: rgb(s.weich), ..f }
    }
    /// Alle Farben mit verminderter Deckkraft, für weiche Übergänge; der Hintergrund bleibt
    pub fn mit(self, a: f32) -> Self {
        if a >= 1.0 { return self } let d = |c| deck(c, a);
        Self { karte: d(self.karte), text: d(self.text), matt: d(self.matt), linie: d(self.linie), akzent: d(self.akzent), auf: d(self.auf), sanft: d(self.sanft), warm: d(self.warm), strom: d(self.strom), gut: d(self.gut), gefahr: d(self.gefahr), weiss: d(self.weiss), tinte: d(self.tinte), da: self.da * a, ..self }
    }
    pub fn diagramm(&self, f: Farbe) -> Color {
        let (hell, dunkel) = match f { Farbe::Blau => (0x1f6fe0, 0x6cb1ff), Farbe::Violett => (0x7a4be0, 0xb79bff), Farbe::Tuerkis => (0x0e9184, 0x4fd1c0), Farbe::Orange => (0xde6420, 0xff9f5a), Farbe::Gelb => (0xd99a0b, 0xf2c14b), Farbe::Pink => (0xcc3d7c, 0xf58bb8), Farbe::Grau => (0x8c96a6, 0x7c8494), Farbe::Warm => return self.warm, Farbe::Strom => return self.strom };
        deck(rgb(if self.dunkel { dunkel } else { hell }), self.da)
    }
    pub fn ton(&self, t: Ton) -> Color { match t { Ton::Matt => self.matt, Ton::Gut => self.gut, Ton::Neu => self.akzent, Ton::Warnung => self.gefahr } }
    pub fn thema(&self) -> Theme { Theme::custom("SuisseTux", iced::theme::Palette { background: self.grund, text: self.text, primary: self.akzent, success: self.gut, warning: self.strom, danger: self.gefahr }) }
}
pub fn rand(c: Color, b: f32, r: f32) -> Border { Border { color: c, width: b, radius: r.into() } }
pub fn voll(c: Color, r: f32) -> container::Style { container::Style { background: Some(c.into()), border: rand(Color::TRANSPARENT, 0.0, r), ..Default::default() } }
pub fn kasten(grund: Color, linie: Color, r: f32) -> container::Style { container::Style { background: Some(grund.into()), border: rand(linie, 1.0, r), ..Default::default() } }
pub fn eingabe(f: Farben) -> impl Fn(&Theme, text_input::Status) -> text_input::Style { move |_, s| { let an = matches!(s, text_input::Status::Focused { .. }); text_input::Style { background: f.karte.into(), border: rand(if an { f.akzent } else { f.linie }, if an { 2.0 } else { 1.0 }, 8.0), icon: f.matt, placeholder: f.matt, value: f.text, selection: deck(f.akzent, 0.35) } } }
pub fn rollen(f: Farben) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |t, s| {
        let an = matches!(s, scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { .. });
        let r = scrollable::Rail { background: None, border: rand(Color::TRANSPARENT, 0.0, 4.0), scroller: scrollable::Scroller { background: deck(f.text, if an { 0.45 } else { 0.22 }).into(), border: rand(Color::TRANSPARENT, 0.0, 4.0) } };
        scrollable::Style { container: Default::default(), vertical_rail: r, horizontal_rail: r, gap: None, ..scrollable::default(t, s) }
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn groessen() {
        assert_eq!([30.0, 16.0, 13.0, 12.0, 10.0].map(punkt), [27.0, 14.4, 11.7, 11.5, 10.0]); assert_eq!([112.0, 40.0, 26.0, 1.0, 0.0].map(klein), [95.0, 34.0, 22.0, 1.0, 0.0]); assert_eq!([44.0, 310.0].map(knapp), [40.0, 279.0]); assert!((entwurf(knapp(310.0)) - 310.0).abs() < 1.0);
    }
}
