// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startprogramm: `suieinstellungen [seite]`. Ein zweiter Aufruf öffnet die Seite im schon offenen Fenster.
use suieinstellungen::{app::App, daten::Seite, dienste, stil, umgebung};

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    if let Some(s) = a.first().and_then(|w| Seite::von_plasma(w)) { let Some(s) = s else { return }; a.clear(); if !s.is_empty() { a.push(s.into()) } }
    match a.first().map(String::as_str) {
        Some("--waechter") => std::process::exit(dienste::anzeige::wache(&a[1..])),
        Some("--rueckweg") => std::process::exit(dienste::anzeige::rueckweg()),
        // Schnelle Wahl ohne Fenster, zum Beispiel aus „SuisseTux-Willkommen“
        Some("--setzen") if !rustix::process::geteuid().is_root() => std::process::exit(match a.get(1).map(|s| dienste::aussehen::setzen(s)) { Some(Ok(())) => 0, Some(Err(e)) => { eprintln!("suieinstellungen: {e}"); 1 } None => 2 }),
        Some("--version" | "-V") => { println!("suieinstellungen {}", env!("CARGO_PKG_VERSION")); return }
        Some("--help" | "-h") => { println!("suieinstellungen [{}]", Seite::ALLE.map(|s| s.name().to_lowercase().replace(' ', "-")).join(" | ")); return }
        _ => {}
    }
    if rustix::process::geteuid().is_root() { eprintln!("suieinstellungen: bitte als normaler Benutzer starten"); std::process::exit(2) }
    let seite = a.first().and_then(|s| { let r = Seite::aus(s); if r.is_none() { eprintln!("suieinstellungen: Seite „{s}“ gibt es nicht") } r });
    let stelle = a.first().and_then(|s| Seite::stelle(s)); let drucker = a.first().and_then(|s| Seite::drucker(s)).map(String::from); let neuer = a.first().and_then(|s| suieinstellungen::daten::Druckfund::aus_aufruf(s));
    { let a = kern::einstellungen::Einstellungen::laden().schriften.programme.art; if !a.is_empty() && let Some(s) = dienste::schriften::finden(&a) { stil::schrift_waehlen(&s.name) } }
    umgebung::einrichten(); if !dienste::fenster::erstes(a.first().filter(|_| seite.is_some()).cloned()) { return }
    // Mit grösserem Text öffnet sich das Fenster etwas grösser, aber nie über den Bildschirm hinaus
    let k = { let f = kern::einstellungen::Einstellungen::laden().text(); f.min(1.25) / f }; let g = |b: f32, h: f32| iced::Size::new(b, h);
    let fenster = iced::window::Settings { size: g(1120.0 * k, 780.0 * k), /* iced nimmt diese Angabe beim Öffnen ohne die Textgrösse */ min_size: Some(g(620.0, 505.0)), platform_specific: iced::window::settings::PlatformSpecific { application_id: "suieinstellungen".into(), ..Default::default() }, ..Default::default() };
    let r = iced::application(move || App::start(seite, stelle, drucker.clone(), neuer.clone()), App::update, App::view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).window(fenster).executor::<suieinstellungen::ablauf::Ablauf>().run();
    if let Err(e) = r { eprintln!("suieinstellungen: {e}"); std::process::exit(1) }
}
