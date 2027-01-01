// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startprogramm der Oberfläche. Ein Aufruf reicht seine Befehle an einen laufenden Prozess weiter
//! oder wird selbst zum Hauptfenster bzw. zur Übersicht (siehe `dbus.rs`).

use std::sync::Arc;

use iced::Task;
use mk_core::i18n::{Tx, tf};
use mk_core::settings::Settings;
use mk_core::store::Store;
use mk_ui::dbus::{self, Forward};
use mk_ui::{App, Message, Remote, sysinfo};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("MK_LOG").unwrap_or_else(|_| "warn".into()))
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("suicalendar {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let start = match mk_ui::parse_args(&args) {
        Ok(c) => c,
        Err(e) if e.is_empty() => {
            println!("{}", Tx::UiHelp);
            return;
        }
        Err(e) => {
            eprintln!("{e}\n\n{}", Tx::UiHelp);
            std::process::exit(2);
        }
    };
    if start.hintergrund || start.befehle.iter().any(dbus::is_popup) {
        // Die Übersicht zeichnet der Prozessor: gemessen in 10–20 ms statt 110–250 ms bereit und mit
        // 21 statt 226 MB Speicher, weil kein Grafiktreiber geladen wird.
        if std::env::var_os("ICED_BACKEND").is_none_or(|v| v.is_empty()) {
            // SAFETY: Hier läuft noch kein zweiter Faden.
            unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
        }
    }
    if start.hintergrund {
        // Läuft die Übersicht schon, gibt es nichts zu tun.
        if dbus::serve(dbus::POPUP_NAME) {
            uebersicht(None);
        }
        return;
    }
    let (oben, fenster): (Vec<Remote>, Vec<Remote>) = start.befehle.into_iter().partition(dbus::is_popup);
    if !oben.is_empty() {
        let geht = weiter(dbus::forward_to_popup(&oben)) || !dbus::serve(dbus::POPUP_NAME) && weiter(dbus::forward_to_popup(&oben));
        if !geht {
            // Ohne Sitzungsbus oder ohne eingerichteten Dienst: selbst zur Übersicht werden
            uebersicht(oben.into_iter().next_back());
            return;
        }
    }
    if fenster.is_empty() {
        return;
    }
    if weiter(dbus::forward_to_window(&fenster)) || !dbus::serve(dbus::WINDOW_NAME) && weiter(dbus::forward_to_window(&fenster)) {
        return;
    }
    hauptfenster(fenster);
}

/// `true` = erledigt
fn weiter(f: impl Future<Output = Forward>) -> bool {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return false };
    match rt.block_on(f) {
        Forward::Done => true,
        Forward::NotRunning => false,
        Forward::Failed(e) => {
            eprintln!("{}", tf!(ErrorE, e));
            std::process::exit(1);
        }
    }
}

fn daten() -> (Arc<Store>, Settings) {
    if let Err(e) = mk_core::uebernahme::beim_start() {
        eprintln!("{}", tf!(TakeOverFail, format!("{e:#}")));
    }
    let s = mk_core::paths::ensure_private_dir(&mk_core::paths::data_dir()).and_then(|_| Store::open(&mk_core::paths::database()));
    match s {
        Ok(s) => (Arc::new(s), Settings::load()),
        Err(e) => {
            eprintln!("{}", tf!(DbNoOpenE, format!("{e:#}")));
            std::process::exit(1);
        }
    }
}

fn ende<E: std::fmt::Display>(r: Result<(), E>) {
    if let Err(e) = r {
        eprintln!("{}", tf!(ErrorE, e));
        std::process::exit(1);
    }
}

fn uebersicht(erster: Option<Remote>) {
    let (store, settings) = daten();
    ende(mk_ui::popup::run(store, settings, erster));
}

fn hauptfenster(befehle: Vec<Remote>) {
    let (store, settings) = daten();
    let font = sysinfo::font_for(&settings.darstellung.schriftart);
    let boot = move || {
        let mut app = App::new(store.clone(), settings.clone(), Some(mk_core::paths::settings_file()), None);
        app.font = font;
        app.read_desktop(true);
        let mut tasks = vec![app.reload()];
        for c in &befehle {
            tasks.push(app.update(Message::Remote(c.clone())));
        }
        app.wechsel = None;
        (app, Task::batch(tasks))
    };
    ende(
        iced::daemon(boot, App::update, App::view)
            .title(App::title)
            .theme(|a: &App, _| a.theme())
            .scale_factor(|a: &App, _| a.vergroesserung())
            .subscription(App::subscription)
            .default_font(font)
            .antialiasing(true)
            .run(),
    );
}
