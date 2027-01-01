// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Farben, Schriftgrößen und Abstände – alles aus den Einstellungen abgeleitet.
//!
//! Die Werte entsprechen `Wissen/03-Desktop-und-Grafik.md` (hell/dunkel). Schriftgrößen werden
//! relativ zur Grundschriftgröße berechnet und nie kleiner als diese.

use iced::border::Radius;
use iced::font::Weight;
use iced::overlay::menu;
use iced::widget::{button, canvas, checkbox, container, pick_list, scrollable, text_editor, text_input};
use iced::{Background, Border, Color, Font, Point, Rectangle, Renderer, Shadow, Size, Theme, mouse};
use mk_core::colors;
use mk_core::settings::{Density, Settings};

thread_local!(static SICHTBAR: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) });

/// Baut eine Ansicht mit verminderter Deckkraft (Ein- und Ausblenden). Alle Farben entstehen
/// über [`hex`], [`hexa`] und [`alpha`] und bekommen den Faktor dort.
pub fn mit_deckkraft<R>(a: f32, f: impl FnOnce() -> R) -> R {
    let alt = SICHTBAR.replace(a.clamp(0.0, 1.0));
    let r = f();
    SICHTBAR.set(alt);
    r
}

fn sichtbar() -> f32 {
    SICHTBAR.get()
}

/// Wandelt `#rrggbb` in eine iced-Farbe.
pub fn hex(c: &str) -> Color {
    let (r, g, b) = colors::rgb(c).unwrap_or((128, 128, 128));
    Color { a: sichtbar(), ..Color::from_rgb8(r, g, b) }
}

pub fn hexa(c: &str, a: f32) -> Color {
    alpha(hex(c), a)
}

/// Gleiche Farbe mit Deckkraft `a`
pub fn alpha(c: Color, a: f32) -> Color {
    Color { a: a * sichtbar(), ..c }
}

/// Akzentfarbe von SuisseTux im gewählten Design
pub fn standard_accent(dark: bool, design: &str) -> Color {
    designs::eigen(design, dark).map_or_else(|| hex(if dark { colors::AKZENT_DUNKEL } else { colors::AKZENT }), |s| zahl(s.akzent))
}
fn zahl(c: u32) -> Color {
    hex(&format!("#{c:06x}"))
}

/// Farbpalette eines Themas (entspricht den CSS-Variablen der Entwürfe).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pal {
    pub dark: bool,
    pub surface1: Color,
    pub surface2: Color,
    pub bg_neutral: Color,
    pub border: Color,
    pub border_strong: Color,
    pub border_stronger: Color,
    pub text: Color,
    pub text2: Color,
    pub muted: Color,
    pub accent_text: Color,
    pub danger: Color,
    pub field: Color,
    pub hover: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub bg_accent: Color,
    /// Umrandung der Übersicht über der Taskleiste und ihre Dicke
    pub frame: Color,
    pub frame_width: f32,
    /// Nur auf Glas: Lichtkante von oben links nach unten rechts und die feine dunkle Linie aussen, wie im Startmenü
    pub licht: Option<([Color; 3], Color)>,
}

impl Pal {
    /// Werte aus `Wissen/03-Desktop-und-Grafik.md`. `accent` leer = SuisseTux-Blau.
    pub fn new(dark: bool, accent: &str) -> Pal {
        let eigen = colors::normalize(accent).filter(|a| a != colors::AKZENT);
        let accent_hex = eigen.clone().unwrap_or_else(|| if dark { colors::AKZENT_DUNKEL } else { colors::AKZENT }.to_string());
        let a = hex(&accent_hex);
        if dark {
            Pal {
                dark,
                surface1: hex("#292b31"),
                surface2: hex("#17181c"),
                bg_neutral: hex("#22242a"),
                border: hex("#3d4048"),
                border_strong: hex("#4a4e58"),
                border_stronger: hex("#7d828d"),
                text: hex("#f4f5f7"),
                text2: hex("#b9bdc7"),
                muted: hex("#a3a8b3"),
                accent_text: if eigen.is_some() { hex(&colors::mix(&accent_hex, "#ffffff", 0.6)) } else { a },
                danger: hex("#ff9a9f"),
                field: hex("#22242a"),
                hover: hexa("#ffffff", 0.07),
                accent: a,
                on_accent: if eigen.is_some() { hex(colors::text_on(&accent_hex)) } else { hex("#0a1a2e") },
                bg_accent: alpha(a, 0.18),
                frame: hex("#3d4048"),
                frame_width: 1.0,
                licht: None,
            }
        } else {
            Pal {
                dark,
                surface1: hex("#ffffff"),
                surface2: hex("#f7f8fa"),
                bg_neutral: hex("#eef0f4"),
                border: hex("#e1e3e8"),
                border_strong: hex("#cfd3da"),
                border_stronger: hex("#8a909c"),
                text: hex("#1b1b1f"),
                text2: hex("#555963"),
                muted: hex("#666b76"),
                accent_text: if eigen.is_some() { hex(&colors::mix(&accent_hex, "#000000", 0.72)) } else { a },
                danger: hex("#b3261e"),
                field: hex("#f7f8fa"),
                hover: hexa("#0a1222", 0.05),
                accent: a,
                on_accent: if eigen.is_some() { hex(colors::text_on(&accent_hex)) } else { hex("#ffffff") },
                bg_accent: if eigen.is_some() { alpha(a, 0.13) } else { hex("#e3edfb") },
                frame: hex("#e1e3e8"),
                frame_width: 1.0,
                licht: None,
            }
        }
    }

    /// Farben des gewählten Designs. Eine eigene Akzentfarbe des Kalenders behält Vorrang.
    pub fn design(self, design: &str, accent: &str) -> Pal {
        let Some(s) = designs::eigen(design, self.dark) else { return self };
        let p = Pal {
            surface1: zahl(s.karte),
            surface2: zahl(s.feld),
            bg_neutral: zahl(designs::misch(s.feld, s.linie, 0.4)),
            border: zahl(s.linie),
            border_strong: zahl(s.rand()),
            border_stronger: zahl(designs::misch(s.linie, s.matt, 0.6)),
            text: zahl(s.text),
            text2: zahl(s.matt),
            muted: zahl(s.matt),
            field: zahl(s.feld),
            frame: zahl(s.rahmen),
            frame_width: 2.0,
            ..self
        };
        if colors::normalize(accent).is_some_and(|a| a != colors::AKZENT) { return p }
        let a = zahl(s.akzent);
        Pal { accent: a, accent_text: a, on_accent: zahl(s.auf), bg_accent: zahl(s.weich), ..p }
    }

    /// Dieselben Farben auf Glas. Jede Schriftfarbe ist für den schlimmsten Hintergrund gerechnet und bleibt überall lesbar.
    pub fn glas(self, design: &str) -> Pal {
        let g = designs::glas::Glas::von(design, self.dark);
        let d = |x: designs::glas::Deck| alpha(zahl(x.farbe), x.deck);
        let lesbar = |c: Color| zahl(g.lesbar(u32::from_str_radix(&to_hex(c)[1..], 16).unwrap_or(g.text)));
        Pal {
            surface1: d(g.ton),
            surface2: d(g.kachel),
            bg_neutral: d(g.kachel),
            field: d(g.kachel),
            border: d(g.linie),
            border_strong: d(g.linie),
            border_stronger: lesbar(self.border_stronger),
            text: zahl(g.text),
            text2: zahl(g.matt),
            muted: zahl(g.matt),
            accent_text: lesbar(self.accent_text),
            danger: lesbar(self.danger),
            bg_accent: d(g.weich),
            // Die Umrandung des Designs bleibt: Sie ist an jedem Fenster und jeder Karte dieselbe
            licht: Some((g.licht.map(|a| hexa("#ffffff", a)), hexa("#0a1222", g.schatten))),
            ..self
        }
    }

    /// Hintergrund einer Terminkarte: Terminfarbe leicht auf die Fläche gemischt.
    pub fn event_bg_hex(&self, color: &str) -> String {
        colors::mix(color, &to_hex(self.surface1), if self.dark { 0.26 } else { 0.15 })
    }

    pub fn accent_hex(&self) -> String {
        to_hex(self.accent)
    }

    pub fn theme(&self) -> Theme {
        Theme::custom(
            if self.dark { "SuisseTux dunkel" } else { "SuisseTux hell" },
            iced::theme::Palette {
                background: self.surface2,
                text: self.text,
                primary: self.accent,
                success: self.accent,
                warning: hex("#f9a825"),
                danger: self.danger,
            },
        )
    }
}

/// Alles, was eine Ansicht zum Zeichnen braucht: Palette, Schrift, Größen.
#[derive(Debug, Clone, Copy)]
pub struct Ui {
    pub pal: Pal,
    /// Grundschriftgröße (px)
    pub fs: f32,
    /// Abstandsfaktor aus der Dichte
    pub sp: f32,
    pub radius: f32,
    pub font: Font,
    pub wrap: bool,
}

impl Ui {
    pub fn new(settings: &Settings, dark: bool, font: Font) -> Ui {
        let d = &settings.darstellung;
        Ui {
            pal: Pal::new(dark, &d.akzentfarbe),
            fs: d.schriftgroesse,
            sp: match d.dichte {
                Density::Kompakt => 0.75,
                Density::Normal => 1.0,
                Density::Gross => 1.3,
            },
            radius: d.eckenradius,
            font,
            wrap: d.titel_umbrechen,
        }
    }

    /// Schriftgröße relativ zum Entwurf (13 px = Grundgröße), nie kleiner als die Grundgröße.
    pub fn size(&self, design_px: f32) -> f32 {
        (design_px * self.fs / 13.0).max(self.fs).round()
    }

    /// Grundgröße
    pub fn s(&self) -> f32 {
        self.fs
    }

    /// Abstand relativ zum Entwurf, mit Dichte und Schriftgröße skaliert.
    pub fn gap(&self, design_px: f32) -> f32 {
        (design_px * self.sp * (self.fs / 13.0).max(0.8)).round()
    }

    /// Eckenradius relativ zum Einstellungswert (Entwurf: 12).
    pub fn r(&self, design_px: f32) -> f32 {
        design_px * self.radius / 12.0
    }

    pub fn bold(&self) -> Font {
        Font { weight: Weight::Semibold, ..self.font }
    }

    /// Zeilenhöhe in px für eine Schriftgröße.
    pub fn line(&self, size: f32) -> f32 {
        (size * 1.3).ceil()
    }
}

// ------------------------------------------------------------------ Stilfunktionen

pub fn card(bg: Color, border: Option<Color>, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border { color: border.unwrap_or(Color::TRANSPARENT), width: if border.is_some() { 1.0 } else { 0.0 }, radius: radius.into() },
        shadow: soft_shadow(),
        ..container::Style::default()
    }
}

/// Ganz leichte Schattierung unter Karten
pub fn soft_shadow() -> Shadow {
    Shadow { color: hexa("#0a1222", 0.05), offset: iced::Vector::new(0.0, 1.0), blur_radius: 3.0 }
}

/// Fläche einer Karte aus Glas; ihre Umrandung zeichnet [`Kante`]
pub fn glasflaeche(pal: Pal, radius: f32) -> container::Style {
    container::Style { border: Border { radius: radius.into(), ..Border::default() }, ..popup_card(pal, radius) }
}

/// Umrandung einer Karte aus Glas, Punkt für Punkt wie im Startmenü (`scheibe` in quellen/schale/schale/src/baukasten.rs)
pub struct Kante {
    pub pal: Pal,
    pub radius: f32,
}

impl<M> canvas::Program<M> for Kante {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let Some((licht, aussen)) = self.pal.licht else { return vec![] };
        let mut f = canvas::Frame::new(r, b.size());
        let mut linie = |innen: f32, dick: f32, style: canvas::Style| {
            let h = innen + dick / 2.0;
            let weg = canvas::Path::rounded_rectangle(Point::new(h, h), Size::new(b.width - 2.0 * h, b.height - 2.0 * h), (self.radius - h).max(0.0).into());
            f.stroke(&weg, canvas::Stroke { style, width: dick, ..canvas::Stroke::default() });
        };
        let d = self.pal.frame_width;
        linie(0.0, d, canvas::Style::Solid(if d > 1.0 { self.pal.frame } else { aussen }));
        let verlauf = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(b.width, b.height)).add_stop(0.0, licht[0]).add_stop(0.45, licht[1]).add_stop(1.0, licht[2]);
        linie(d, 1.0, canvas::Style::Gradient(verlauf.into()));
        vec![f.into_geometry()]
    }
}

/// Schwebende Flächen (Übersicht, Dialoge, Auswahl)
pub fn popup_card(pal: Pal, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(pal.surface1)),
        border: Border { color: pal.frame, width: pal.frame_width, radius: radius.into() },
        shadow: Shadow { color: Color { a: pal.surface1.a * if pal.dark { 0.5 } else { 0.26 }, ..Color::from_rgb8(10, 18, 34) }, offset: iced::Vector::new(0.0, 12.0), blur_radius: 36.0 },
        ..container::Style::default()
    }
}

pub fn bg(c: Color) -> container::Style {
    container::Style { background: Some(Background::Color(c)), ..container::Style::default() }
}

pub fn rounded_bg(c: Color, radius: f32) -> container::Style {
    container::Style { background: Some(Background::Color(c)), border: Border { radius: radius.into(), ..Border::default() }, ..container::Style::default() }
}

pub fn top_border(c: Color) -> container::Style {
    // iced kennt keine einseitigen Rahmen; die Linie wird als eigene Zeile gezeichnet.
    bg(c)
}

/// Unsichtbarer Knopf (nur Fläche), Hover leicht hinterlegt.
pub fn ghost(pal: Pal, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: match st {
            button::Status::Hovered | button::Status::Pressed => Some(Background::Color(pal.hover)),
            _ => None,
        },
        text_color: pal.text,
        border: Border { radius: radius.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Knopf mit fester Hintergrundfarbe (Kacheln, Karten).
pub fn filled(bgc: Color, fg: Color, border: Option<(Color, f32)>, radius: f32, hover: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| {
        let mut b = bgc;
        if matches!(st, button::Status::Hovered | button::Status::Pressed) {
            b = blend(bgc, hover);
        }
        button::Style {
            background: Some(Background::Color(b)),
            text_color: fg,
            border: match border {
                Some((c, w)) => Border { color: c, width: w, radius: radius.into() },
                None => Border { radius: radius.into(), ..Border::default() },
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Runder Tag im kleinen Monat; unter der Maus mit Ring, damit man sieht, wo man ist
pub fn tag(bgc: Color, fg: Color, pal: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| {
        let drauf = matches!(st, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(if drauf && bgc.a == 0.0 { pal.bg_accent } else { bgc }.into()),
            text_color: fg,
            border: Border { color: if drauf { pal.accent } else { Color::TRANSPARENT }, width: 1.5, radius: 999.0.into() },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Zeile eines kleinen Menüs
pub fn punkt(pal: Pal, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |t, st| button::Style { background: matches!(st, button::Status::Hovered | button::Status::Pressed).then_some(pal.bg_accent.into()), ..ghost(pal, radius)(t, st) }
}

/// Blau gefüllter Hauptknopf („Neu“, „Speichern“)
pub fn primary(pal: Pal, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: Some(Background::Color(match st {
            button::Status::Hovered | button::Status::Pressed => blend(pal.accent, alpha(Color::BLACK, 0.12)),
            button::Status::Disabled => alpha(pal.accent, 0.5),
            _ => pal.accent,
        })),
        text_color: pal.on_accent,
        border: Border { radius: radius.into(), ..Border::default() },
        shadow: soft_shadow(),
        snap: true,
    }
}

/// Umrandeter Knopf (Nebenaktionen)
pub fn outline(pal: Pal, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: match st {
            button::Status::Hovered | button::Status::Pressed => Some(Background::Color(blend(pal.surface1, pal.hover))),
            _ => Some(Background::Color(pal.surface1)),
        },
        text_color: if st == button::Status::Disabled { pal.muted } else { pal.text },
        border: Border { color: pal.border_strong, width: 1.0, radius: radius.into() },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn danger_outline(pal: Pal, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: match st {
            button::Status::Hovered | button::Status::Pressed => Some(Background::Color(alpha(pal.danger, 0.08))),
            _ => None,
        },
        text_color: pal.danger,
        border: Border { color: alpha(pal.danger, 0.5), width: 1.0, radius: radius.into() },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Reiter und Listeneintrag: aktiv zart blau hinterlegt.
pub fn tab(pal: Pal, active: bool, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: if active {
            Some(Background::Color(pal.bg_accent))
        } else if matches!(st, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(pal.hover))
        } else {
            None
        },
        text_color: if active { pal.accent_text } else { pal.text2 },
        border: Border { radius: radius.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Segment (Monat/Agenda, Ansichten): aktiv blau gefüllt.
pub fn segment(pal: Pal, active: bool, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: if active {
            Some(Background::Color(pal.accent))
        } else if matches!(st, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(pal.hover))
        } else {
            None
        },
        text_color: if active { pal.on_accent } else { pal.text2 },
        border: Border { radius: radius.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Runder Abhaken-Kreis für Aufgaben.
pub fn check_circle(pal: Pal, done: bool, color: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t, st| button::Style {
        background: if done {
            Some(Background::Color(color))
        } else if matches!(st, button::Status::Hovered) {
            Some(Background::Color(alpha(color, 0.2)))
        } else {
            None
        },
        text_color: hex(colors::text_on(&to_hex(color))),
        border: Border { color: if done { color } else { pal.border_stronger }, width: 1.5, radius: Radius::new(999.0) },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn input(pal: Pal, radius: f32) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_t, st| text_input::Style {
        background: Background::Color(pal.field),
        border: Border {
            color: if matches!(st, text_input::Status::Focused { .. }) { pal.accent } else { pal.border_strong },
            width: 1.0,
            radius: radius.into(),
        },
        icon: pal.muted,
        placeholder: pal.muted,
        value: pal.text,
        selection: alpha(pal.accent, 0.3),
    }
}

fn rand(pal: Pal, aktiv: bool, radius: f32) -> Border {
    Border { color: if aktiv { pal.accent } else { pal.border_strong }, width: 1.0, radius: radius.into() }
}

pub fn editor(pal: Pal, radius: f32) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_t, st| text_editor::Style {
        background: pal.field.into(),
        border: rand(pal, matches!(st, text_editor::Status::Focused { .. }), radius),
        placeholder: pal.muted,
        value: pal.text,
        selection: alpha(pal.accent, 0.3),
    }
}

/// Auswahlfeld (geschlossen)
pub fn pick(pal: Pal, radius: f32) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_t, st| pick_list::Style {
        text_color: pal.text,
        placeholder_color: pal.muted,
        handle_color: pal.text2,
        background: if matches!(st, pick_list::Status::Hovered) { pal.hover } else { pal.field }.into(),
        border: rand(pal, matches!(st, pick_list::Status::Opened { .. }), radius),
    }
}

/// Auswahlfeld (offene Liste)
pub fn menu(pal: Pal, radius: f32) -> impl Fn(&Theme) -> menu::Style {
    move |_t| menu::Style {
        background: pal.surface1.into(),
        // Aufgeklappte Listen tragen die Umrandung des Designs wie jede Karte
        border: Border { color: pal.frame, width: pal.frame_width, radius: radius.into() },
        text_color: pal.text,
        selected_text_color: pal.on_accent,
        selected_background: pal.accent.into(),
        shadow: soft_shadow(),
    }
}

pub fn balken() -> scrollable::Direction {
    scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(7).scroller_width(7))
}

/// Schmaler, ruhiger Rollbalken
pub fn scroll(pal: Pal) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |t, st| {
        let aktiv = matches!(
            st,
            scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } | scrollable::Status::Dragged { is_vertical_scrollbar_dragged: true, .. }
        );
        let rund = Border { radius: 999.0.into(), ..Border::default() };
        let schiene = scrollable::Rail {
            background: None,
            border: rund,
            scroller: scrollable::Scroller { background: Color { a: pal.text.a * if aktiv { 0.4 } else { 0.2 }, ..pal.text }.into(), border: rund },
        };
        scrollable::Style { container: container::Style::default(), vertical_rail: schiene, horizontal_rail: schiene, gap: None, ..scrollable::default(t, st) }
    }
}

pub fn kasten(pal: Pal) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    move |_t, st| {
        let (checkbox::Status::Active { is_checked } | checkbox::Status::Hovered { is_checked } | checkbox::Status::Disabled { is_checked }) = st;
        checkbox::Style {
            background: if is_checked { pal.accent } else { pal.field }.into(),
            icon_color: pal.on_accent,
            border: rand(pal, is_checked, 4.0),
            text_color: Some(pal.text),
        }
    }
}

/// Legt `top` mit seiner Deckkraft über `base`.
pub fn blend(base: Color, top: Color) -> Color {
    let a = top.a;
    Color { r: base.r * (1.0 - a) + top.r * a, g: base.g * (1.0 - a) + top.g * a, b: base.b * (1.0 - a) + top.b * a, a: base.a.max(a) }
}

pub fn to_hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}
