// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben und Stile nach `Wissen/03-Desktop-und-Grafik.md`, hell und dunkel
use std::sync::{LazyLock, OnceLock};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector, font::Weight, widget::{button, container, scrollable, text_input}};

thread_local!(static SICHTBAR: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) });
/// Grundschrift 10 Punkt: Die Masse aus den Entwürfen galten für 11. Kleines bleibt lesbar und schrumpft höchstens bis 11,5 Pixel
pub fn px(v: f32) -> f32 { let k = (v * 20.0 / 11.0).round() / 2.0; if v <= 11.5 { v } else { k.max(11.5) } }
/// Baut eine Ansicht mit verminderter Deckkraft (Ein- und Ausblenden); alle Farben entstehen über [`f`] und [`fa`]
pub fn mit_deckkraft<R>(a: f32, bau: impl FnOnce() -> R) -> R {
    let alt = SICHTBAR.replace(SICHTBAR.get() * a.clamp(0.0, 1.0));
    let r = bau();
    SICHTBAR.set(alt);
    r
}
pub fn sichtbar() -> f32 { SICHTBAR.get() }
pub fn f(c: u32) -> Color { fa(c, 1.0) }
pub fn fa(c: u32, a: f32) -> Color { Color { a: a * sichtbar(), ..Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8) } }

/// Vom Benutzer gewählte Schriftarten (Programme, Code), beim Start einmal festgelegt
static WAHL: OnceLock<(Option<String>, Option<String>)> = OnceLock::new();
/// Übernimmt nur Schriften, die es wirklich gibt; leer oder entfernt heisst Standard
pub fn schriften((programme, code): (String, String)) {
    let da = |n: String| (!n.is_empty() && iced::advanced::graphics::text::font_system().write().is_ok_and(|mut s| s.raw().db().faces().any(|f| f.families.iter().any(|(x, _)| *x == n)))).then_some(n);
    let _ = WAHL.set((da(programme), da(code)));
}
fn name(n: Option<&'static String>, sonst: &'static str) -> Font { Font::with_name(n.map_or(sonst, |n| n.as_str())) }
pub static SCHRIFT: LazyLock<Font> = LazyLock::new(|| name(WAHL.get().and_then(|w| w.0.as_ref()), "Figtree"));
pub static MITTEL: LazyLock<Font> = LazyLock::new(|| Font { weight: Weight::Medium, ..*SCHRIFT });
pub static FETT: LazyLock<Font> = LazyLock::new(|| Font { weight: Weight::Semibold, ..*SCHRIFT });
pub static CODE: LazyLock<Font> = LazyLock::new(|| name(WAHL.get().and_then(|w| w.1.as_ref()), "Monaspace Neon"));

/// Farben als 0xRRGGBB, damit auch die Bilder sie verwenden können
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farben { pub dunkel: bool, pub grund: u32, pub karte: u32, pub text: u32, pub matt: u32, pub linie: u32, pub rand: u32, pub akzent: u32, pub auf: u32, pub sanft: u32, pub gut: u32, pub schlecht: u32, pub warn: u32 }
pub const HELL: Farben = Farben { dunkel: false, grund: 0xF7F8FA, karte: 0xFFFFFF, text: 0x1B1B1F, matt: 0x555963, linie: 0xE1E3E8, rand: 0xCFD3DA, akzent: 0x0B5FCC, auf: 0xFFFFFF, sanft: 0xE3EDFB, gut: 0x15803D, schlecht: 0xB3261E, warn: 0x9A5B00 };
pub const DUNKEL: Farben = Farben { dunkel: true, grund: 0x17181C, karte: 0x292B31, text: 0xF4F5F7, matt: 0xB9BDC7, linie: 0x3D4048, rand: 0x4A4E58, akzent: 0x6CB1FF, auf: 0x0A1A2E, sanft: 0x37465C, gut: 0x2E9E5B, schlecht: 0xFF9A9F, warn: 0xFFC46B };
impl Farben {
    /// Im gewählten Design; beim Grunddesign genau die Werte oben
    pub fn design(dunkel: bool, id: &str) -> Self {
        let f = if dunkel { DUNKEL } else { HELL }; let Some(s) = designs::eigen(id, dunkel) else { return f };
        Self { grund: s.feld, karte: s.karte, text: s.text, matt: s.matt, linie: s.linie, rand: s.rand(), akzent: s.akzent, auf: s.auf, sanft: s.weich, ..f }
    }
}

pub fn thema(p: Farben) -> Theme {
    Theme::custom(if p.dunkel { "SuisseTux dunkel" } else { "SuisseTux hell" }, iced::theme::Palette { background: voll(p.grund), text: voll(p.text), primary: voll(p.akzent), success: voll(p.gut), warning: voll(p.warn), danger: voll(p.schlecht) })
}
fn voll(c: u32) -> Color { Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8) }
fn ueber(unten: Color, oben: Color) -> Color {
    let a = oben.a;
    Color { r: unten.r * (1.0 - a) + oben.r * a, g: unten.g * (1.0 - a) + oben.g * a, b: unten.b * (1.0 - a) + oben.b * a, a: unten.a }
}
fn hauch(p: Farben) -> Color { if p.dunkel { Color { a: 0.07, ..Color::WHITE } } else { Color { a: 0.045, ..Color::from_rgb8(10, 18, 34) } } }

/// Ganz leichte Schattierung
pub fn schatten(stark: bool) -> Shadow {
    if stark { Shadow { color: fa(0x0A1222, 0.13), offset: Vector::new(0.0, 4.0), blur_radius: 14.0 } } else { Shadow { color: fa(0x0A1222, 0.05), offset: Vector::new(0.0, 1.0), blur_radius: 3.0 } }
}
/// Kachel wie das Ordner-Symbol: Verlauf von oben links, fast eckig (2,5 von 48)
pub fn kachel(c: u32, px: f32) -> impl Fn(&Theme) -> container::Style {
    let hell = { let h = |s: u32| { let v = (c >> s) & 255; (v + (255 - v) * 3 / 10) << s }; h(16) | h(8) | h(0) };
    let v = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI * 0.75)).add_stop(0.0, f(hell)).add_stop(1.0, f(c));
    move |_| container::Style { background: Some(iced::Background::Gradient(v.into())), border: Border { radius: (px * 0.06).into(), ..Default::default() }, ..Default::default() }
}
pub fn flaeche(c: u32, radius: f32) -> impl Fn(&Theme) -> container::Style { let c = f(c); move |_| container::Style { background: Some(c.into()), border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() } }
pub fn karte(p: Farben) -> impl Fn(&Theme) -> container::Style {
    let (k, l, s) = (f(p.karte), f(p.linie), schatten(false));
    move |_| container::Style { background: Some(k.into()), border: Border { color: l, width: 1.0, radius: 12.0.into() }, shadow: s, ..Default::default() }
}
pub fn schwebend(p: Farben) -> impl Fn(&Theme) -> container::Style {
    let (k, l) = (f(p.karte), f(p.linie));
    let s = Shadow { color: fa(0x0A1222, if p.dunkel { 0.5 } else { 0.24 }), offset: Vector::new(0.0, 12.0), blur_radius: 36.0 };
    move |_| container::Style { background: Some(k.into()), border: Border { color: l, width: 1.0, radius: 14.0.into() }, shadow: s, ..Default::default() }
}

type Knopfstil = Box<dyn Fn(&Theme, button::Status) -> button::Style>;
fn drauf(s: button::Status) -> bool { matches!(s, button::Status::Hovered | button::Status::Pressed) }
pub fn haupt(p: Farben) -> Knopfstil {
    let (a, t, s) = (f(p.akzent), f(p.auf), schatten(false));
    let dunkler = Color { a: 0.12, ..Color::BLACK };
    Box::new(move |_, st| button::Style {
        background: Some(Background::Color(match st { button::Status::Disabled => Color { a: a.a * 0.45, ..a }, st if drauf(st) => ueber(a, dunkler), _ => a })),
        text_color: t, border: Border { radius: 8.0.into(), ..Default::default() }, shadow: s, snap: true,
    })
}
pub fn neben(p: Farben) -> Knopfstil {
    let (k, t, r, h, m) = (f(p.karte), f(p.text), f(p.rand), hauch(p), f(p.matt));
    Box::new(move |_, st| button::Style {
        background: Some(Background::Color(if drauf(st) { ueber(k, h) } else { k })), text_color: if st == button::Status::Disabled { m } else { t },
        border: Border { color: r, width: 1.0, radius: 8.0.into() }, shadow: Shadow::default(), snap: true,
    })
}
/// Ausgegrautes Zeichen oder Wort
pub fn blass(p: Farben) -> u32 { if p.dunkel { 0x6B707C } else { 0xA3A8B3 } }
/// „Zurück“ oben links: gleiche Fläche und Rundung wie das Suchfeld daneben
pub fn zurueck(p: Farben) -> Knopfstil {
    let (k, l, r, s, h) = (f(p.karte), f(p.linie), f(p.rand), schatten(false), hauch(p));
    Box::new(move |_, st| {
        let aus = st == button::Status::Disabled;
        button::Style {
            background: Some(Background::Color(if aus { Color { a: k.a * 0.5, ..k } } else if drauf(st) { ueber(k, h) } else { k })), text_color: f(p.text),
            border: Border { color: if drauf(st) { r } else { l }, width: 1.0, radius: 12.0.into() }, shadow: if aus { Shadow::default() } else { s }, snap: true,
        }
    })
}
/// Klickbare Karte: hebt sich beim Darüberfahren leicht ab
pub fn kartenknopf(p: Farben) -> Knopfstil {
    let (k, t, l, r, s, w, h) = (f(p.karte), f(p.text), f(p.linie), f(p.rand), schatten(true), schatten(false), hauch(p));
    Box::new(move |_, st| button::Style {
        background: Some(Background::Color(if st == button::Status::Pressed { ueber(k, h) } else { k })), text_color: t,
        border: Border { color: if drauf(st) { r } else { l }, width: 1.0, radius: 12.0.into() }, shadow: if drauf(st) { s } else { w }, snap: true,
    })
}
/// Nur Fläche beim Darüberfahren; `aktiv` ist sanft blau hinterlegt
pub fn still(p: Farben, aktiv: bool, radius: f32) -> Knopfstil {
    let (s, t) = (f(p.sanft), f(p.text));
    let h = Color { a: hauch(p).a * sichtbar(), ..hauch(p) };
    Box::new(move |_, st| button::Style {
        background: if aktiv { Some(s.into()) } else if drauf(st) { Some(h.into()) } else { None }, text_color: t,
        border: Border { radius: radius.into(), ..Default::default() }, shadow: Shadow::default(), snap: true,
    })
}
pub fn weiss() -> Knopfstil {
    let (w, t) = (f(0xFFFFFF), f(0x16244F));
    Box::new(move |_, st| button::Style { background: Some(Background::Color(if drauf(st) { Color { a: w.a * 0.9, ..w } } else { w })), text_color: t, border: Border { radius: 8.0.into(), ..Default::default() }, shadow: schatten(false), snap: true })
}
pub fn unsichtbar() -> Knopfstil { Box::new(|_, _| button::Style::default()) }

pub fn eingabe(p: Farben) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let (t, m, a) = (f(p.text), f(p.matt), fa(p.akzent, 0.3));
    move |_, _| text_input::Style { background: Color::TRANSPARENT.into(), border: Border::default(), icon: m, placeholder: m, value: t, selection: a }
}
/// Schmaler, ruhiger Rollbalken
pub fn rollen(p: Farben) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    let t = f(p.text);
    move |th, st| {
        let nah = matches!(st, scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Hovered { is_horizontal_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { .. });
        let rund = Border { radius: 999.0.into(), ..Default::default() };
        let schiene = scrollable::Rail { background: None, border: rund, scroller: scrollable::Scroller { background: Color { a: t.a * if nah { 0.4 } else { 0.18 }, ..t }.into(), border: rund } };
        scrollable::Style { container: container::Style::default(), vertical_rail: schiene, horizontal_rail: schiene, gap: None, ..scrollable::default(th, st) }
    }
}
