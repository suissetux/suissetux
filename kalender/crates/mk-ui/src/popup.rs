// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Übersicht über der Leiste als eigene Wayland-Fläche (layer-shell).
//!
//! Der Prozess läuft ohne sichtbare Fläche weiter, damit der nächste Klick auf die Uhr sofort wirkt.
//! Die Fläche füllt den Bereich neben der Leiste und ist bis auf die Karte durchsichtig; so
//! schliesst ein Klick daneben die Übersicht.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{container, mouse_area, opaque};
use iced::{Color, Element, Length, Padding, Subscription, Task, Theme, window};
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption};
use iced_layershell::settings::{LayerShellSettings, Settings as LayerSettings, StartMode};
use iced_layershell::to_layer_message;
use mk_core::settings::Settings;
use mk_core::store::Store;

use crate::ruhig::ruhig;
use crate::app::{App, DAUER, Message, Remote, weich};
use crate::glas::{self, Glaswerk};
use crate::{dbus, style, sysinfo};

/// Ecken der Übersicht: gleich rund wie das Startmenü
pub const ECKE: f32 = 12.0;

const AUS: Duration = Duration::from_millis(110);
/// So weit gleitet die Karte beim Öffnen nach oben (px)
const WEG: f32 = 12.0;
/// So lange nach einem Schliessen durch Fokusverlust gehört ein `TogglePopup` noch zum selben Klick
const SELBER_KLICK: Duration = Duration::from_millis(400);

pub struct Uebersicht {
    pub app: App,
    pub flaeche: Option<window::Id>,
    seit: Instant,
    schliesst: bool,
    /// Die Fläche steht; erst dann beginnt das Einblenden
    bereit: bool,
    /// Wann der Klick anderswo (z. B. auf die Leistenuhr) die Übersicht geschlossen hat
    fokus_weg: Option<Instant>,
    pub glas: Glaswerk,
    /// Grösse der Fläche in Punkten des Bildschirms
    mass: iced::Size,
    /// Luft unter der schwebenden Taskleiste, wie der Desktop sie eben gemeldet hat; `None` = nach den Einstellungen
    luft: Option<u32>,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Msg {
    App(Message),
    Remote(Remote),
    Fenster(window::Id, window::Event),
    Taste(window::Id, Key, Modifiers),
    Schliessen,
    Bild,
    /// Der Bereich hinter dem Glas hat sich geändert: neu zeichnen
    Glas,
}

/// Was die Übersicht nicht selbst zeigt, übernimmt das Hauptfenster.
pub fn weiterleiten(app: &App, m: &Message) -> Option<Remote> {
    Some(match m {
        Message::ShowMain => Remote::ShowMain,
        Message::OpenTask(id) => Remote::ShowItem(id.clone()),
        Message::OpenDetail(id, rid) => match app.data.occ.iter().find(|o| &o.item_id == id && &o.recurrence_id == rid) {
            Some(o) if o.all_day => Remote::ShowOccurrence(id.clone(), o.start.date(&app.tz()).format("%Y-%m-%d").to_string()),
            Some(o) => Remote::ShowOccurrence(id.clone(), o.start_utc.to_rfc3339()),
            None => Remote::ShowItem(id.clone()),
        },
        Message::NewEvent(None, _) => Remote::NewEvent,
        Message::NewEvent(Some(at), _) => Remote::NewEventAt(at.format("%Y-%m-%dT%H:%M").to_string()),
        Message::NewTask(_) => Remote::NewTask,
        Message::NewTaskAt(d, zeit) => Remote::NewTaskAt(zeit.map_or_else(|| d.to_string(), |z| d.and_time(z).format("%Y-%m-%dT%H:%M").to_string())),
        _ => return None,
    })
}

impl Uebersicht {
    pub fn new(app: App) -> Self {
        Uebersicht { app, flaeche: None, seit: Instant::now(), schliesst: false, bereit: false, fokus_weg: None, glas: Glaswerk::default(), mass: iced::Size::ZERO, luft: None }
    }

    fn oeffnen(&mut self, tag: Option<NaiveDate>) -> Task<Msg> {
        self.app.reload_settings();
        self.app.read_desktop(true);
        self.app.popup_agenda = self.app.settings.popup.ansicht == "agenda";
        let _ = mk_core::refresh_local_tz();
        let takt = self.app.update(Message::Tick);
        let d = tag.unwrap_or_else(|| self.app.today());
        let zeigen = self.app.popup_show(d);
        // Beim Öffnen bewegt sich nur die Karte als Ganzes
        self.app.wechsel = None;
        let daten = Task::batch([takt, zeigen]).map(Msg::App);
        if self.flaeche.is_some() && !self.schliesst {
            return daten;
        }
        self.schliesst = false;
        self.seit = Instant::now();
        if self.flaeche.is_some() {
            return daten;
        }
        // Schwebt die Leiste, endet die Karte seitlich genau wie sie und die anderen Karten des Desktops
        let seite = (self.app.desktop.seite as f32 - self.app.settings.popup.rand as f32 * self.app.vergroesserung()).max(0.0).round() as i32;
        let (id, auf) = Msg::layershell_open(NewLayerShellSettings {
            size: None,
            layer: Layer::Overlay,
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            // 0 = nur der Platz neben der Leiste; deren Höhe kennt der Fensterverwalter. Schwebt sie, steht sie um ihre Luft höher
            exclusive_zone: Some(0),
            margin: Some((0, seite, self.luft.take().unwrap_or(self.app.desktop.luft) as i32, 0)),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            output_option: OutputOption::Active,
            events_transparent: false,
            namespace: Some("suicalendar".into()),
        });
        self.flaeche = Some(id);
        self.bereit = false;
        Task::batch([auf, daten])
    }

    fn schliessen(&mut self) -> Task<Msg> {
        if self.flaeche.is_none() || self.schliesst {
            return Task::none();
        }
        self.schliesst = true;
        self.seit = Instant::now();
        if self.selbst() { Task::none() } else { self.weg() }
    }

    fn weg(&mut self) -> Task<Msg> {
        self.schliesst = false;
        self.glas.los();
        (self.app.picker, self.app.neu) = (None, None);
        match self.flaeche.take() {
            Some(id) => Task::done(Msg::RemoveWindow(id)),
            None => Task::none(),
        }
    }

    /// Bewegt die Übersicht sich selbst? Unter SuisseTux macht das der Fensterverwalter auf der Grafikkarte.
    fn selbst(&self) -> bool {
        self.app.animationen && !self.app.desktop.da
    }

    fn sichtbar(&self) -> f32 {
        if !self.selbst() || self.app.freeze_now {
            return 1.0;
        }
        if !self.bereit {
            return 0.0;
        }
        let t = self.seit.elapsed().as_secs_f32();
        if self.schliesst { 1.0 - (t / AUS.as_secs_f32()).clamp(0.0, 1.0) } else { weich(t / DAUER.as_secs_f32()) }
    }

    fn remote(&mut self, r: Remote) -> Task<Msg> {
        match r {
            Remote::TogglePopup | Remote::TogglePopupAbove(_) if self.flaeche.is_some() && !self.schliesst => self.schliessen(),
            // Die Leiste nahm beim Drücken den Fokus: dieser Klick hat bereits geschlossen
            Remote::TogglePopup | Remote::TogglePopupAbove(_) if self.fokus_weg.take().is_some_and(|t| t.elapsed() < SELBER_KLICK) => Task::none(),
            Remote::TogglePopup => self.oeffnen(None),
            Remote::TogglePopupAbove(luft) => {
                self.luft = Some(luft);
                self.oeffnen(None)
            }
            Remote::ShowPopup(d) => {
                let d = d.and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
                self.oeffnen(d)
            }
            Remote::HidePopup => self.schliessen(),
            r => {
                let zu = self.schliessen();
                Task::batch([zu, Task::future(dbus::open_in_window(r)).discard()])
            }
        }
    }

    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        let t = self.tun(m);
        self.app.glas = self.app.desktop.glas && self.glas.kann();
        if self.flaeche.is_some() && self.bereit {
            self.glas.setzen(self.app.glas.then(|| self.karte()));
        }
        t
    }

    /// Lage der Karte auf der Fläche samt Eckenradius, wie [`Self::view`] sie zeichnet
    fn karte(&self) -> (iced::Rectangle, f32) {
        let (p, s) = (&self.app.settings.popup, self.app.vergroesserung());
        let rand = p.rand as f32 * s;
        let width = (p.breite as f32 * s).min(self.mass.width - 2.0 * rand);
        let height = (p.hoehe as f32 * s).min(self.mass.height - 2.0 * rand);
        (iced::Rectangle { x: self.mass.width - rand - width, y: self.mass.height - rand - height, width, height }, self.app.ui().r(ECKE) * s)
    }

    fn tun(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::App(Message::ClosePopup) | Msg::Schliessen => self.schliessen(),
            Msg::App(m) => match weiterleiten(&self.app, &m) {
                Some(r) => self.remote(r),
                None => self.app.update(m).map(Msg::App),
            },
            Msg::Remote(r) => self.remote(r),
            Msg::Taste(id, key, _) if Some(id) == self.flaeche => match key {
                Key::Named(Named::Escape) if self.app.neu.is_some() => self.app.update(Message::NeuZu).map(Msg::App),
                Key::Named(Named::Escape) => self.schliessen(),
                Key::Named(Named::ArrowLeft) => self.app.update(Message::PopupPrev).map(Msg::App),
                Key::Named(Named::ArrowRight) => self.app.update(Message::PopupNext).map(Msg::App),
                Key::Character(c) if c.as_str() == "t" => self.app.update(Message::PopupToday).map(Msg::App),
                _ => Task::none(),
            },
            Msg::Fenster(id, window::Event::Unfocused) if Some(id) == self.flaeche && self.app.settings.popup.schliessen_bei_fokusverlust => {
                self.fokus_weg = Some(Instant::now());
                self.schliessen()
            }
            Msg::Fenster(id, window::Event::Closed) if Some(id) == self.flaeche => {
                self.flaeche = None;
                self.schliesst = false;
                Task::none()
            }
            Msg::Fenster(id, window::Event::Resized(m)) if Some(id) == self.flaeche => {
                self.mass = m;
                Task::none()
            }
            Msg::Fenster(id, window::Event::Opened { size, .. }) if Some(id) == self.flaeche && !self.bereit => {
                self.mass = size;
                tracing::debug!("Fläche bereit nach {} ms", self.seit.elapsed().as_millis());
                self.bereit = true;
                self.seit = Instant::now();
                Task::none()
            }
            Msg::Bild => {
                tracing::trace!("Bild {} ms", self.seit.elapsed().as_millis());
                if self.schliesst && self.seit.elapsed() >= AUS {
                    return self.weg();
                }
                self.app.update(Message::Frame).map(Msg::App)
            }
            _ => Task::none(),
        }
    }

    fn bewegt(&self) -> bool {
        !self.bereit || self.schliesst || self.app.wechsel.is_some() || (self.selbst() && self.seit.elapsed() < DAUER + Duration::from_millis(60))
    }

    pub fn view(&self) -> Element<'_, Msg> {
        let a = self.sichtbar();
        let p = &self.app.settings.popup;
        let rand = p.rand as f32;
        let weg = (WEG * (1.0 - a)).min(rand);
        let karte = style::mit_deckkraft(a, || crate::view_popup::view(&self.app)).map(Msg::App);
        let karte = container(opaque(karte)).max_width(p.breite).max_height(p.hoehe);
        let ganz = container(karte)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_right(Length::Fill)
            .align_bottom(Length::Fill)
            .padding(Padding { top: rand + weg, right: rand, bottom: rand - weg, left: rand });
        ruhig(if p.schliessen_bei_fokusverlust { mouse_area(ganz).on_press(Msg::Schliessen).on_right_press(Msg::Schliessen).into() } else { Element::from(ganz) })
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        let mut v = vec![Subscription::run(dbus::remote_stream).map(Msg::Remote), Subscription::run(glas::wechsel).map(|()| Msg::Glas)];
        if self.flaeche.is_some() {
            v.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::App(Message::Tick)));
            v.push(iced::event::listen_with(|ev, status, id| match (ev, status) {
                (iced::Event::Window(e @ (window::Event::Opened { .. } | window::Event::Resized(_) | window::Event::Unfocused | window::Event::Closed)), _) => Some(Msg::Fenster(id, e)),
                (iced::Event::Keyboard(keyboard::Event::KeyPressed { key: key @ Key::Named(Named::Escape), modifiers, .. }), _) => Some(Msg::Taste(id, key, modifiers)),
                (iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }), iced::event::Status::Ignored) => Some(Msg::Taste(id, key, modifiers)),
                _ => None,
            }));
            if self.bewegt() {
                v.push(window::frames().map(|_| Msg::Bild));
            }
        }
        Subscription::batch(v)
    }
}

fn ansicht(u: &Uebersicht, _: window::Id) -> Element<'_, Msg> {
    u.view()
}

/// Startet den Prozess der Übersicht; `erster` wird sofort ausgeführt.
pub fn run(store: Arc<Store>, settings: Settings, erster: Option<Remote>) -> iced_layershell::Result {
    let font = sysinfo::font_for(&settings.darstellung.schriftart);
    let groesse = settings.darstellung.schriftgroesse;
    // Eine Verbindung für beide, damit das Glas die Fläche der Übersicht kennt
    let verbindung = wayland_client::Connection::connect_to_env().ok();
    let glaswerk = verbindung.as_ref().map(Glaswerk::neu).unwrap_or_default();
    let boot = move || {
        let mut app = App::new(store.clone(), settings.clone(), Some(mk_core::paths::settings_file()), None);
        app.font = font;
        app.read_desktop(true);
        // Daten schon beim Start laden, damit die erste Übersicht gefüllt erscheint
        let daten = app.reload().map(Msg::App);
        let mut u = Uebersicht::new(app);
        u.glas = glaswerk.clone();
        let auf = erster.clone().map_or_else(Task::none, |r| u.remote(r));
        (u, Task::batch([daten, auf]))
    };
    iced_layershell::daemon(boot, || "suicalendar".to_string(), Uebersicht::update, ansicht)
        .style(|u: &Uebersicht, _: &Theme| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: u.app.ui().pal.text })
        .theme(|u: &Uebersicht, _| u.app.theme())
        .scale_factor(|u: &Uebersicht, _| u.app.vergroesserung())
        .subscription(Uebersicht::subscription)
        .settings(LayerSettings {
            id: Some("suicalendar".into()),
            layer_settings: LayerShellSettings { start_mode: StartMode::Background, ..LayerShellSettings::default() },
            default_font: font,
            default_text_size: groesse.into(),
            antialiasing: true,
            with_connection: verbindung.map(Into::into),
            ..LayerSettings::default()
        })
        .run()
}
