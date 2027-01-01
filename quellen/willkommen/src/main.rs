// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startprogramm: `suissetux-willkommen [seite]`. `--anmeldung` ruft der Selbststart auf: Er zeigt das Fenster nur, wenn der Benutzer es will
//! oder wenn der Grafiktreiber noch eine Freigabe braucht (Secure Boot mit NVIDIA).
use iced::{Size, window};
use willkommen::{app::{App, FENSTER}, fenster, grafik, inhalt::Seite, stand::Stand, stil, umgebung};
fn main() {
    let a: Vec<String> = std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect(); let hat = |s: &str| a.iter().any(|x| x == s);
    if hat("--version") || hat("-V") { println!("suissetux-willkommen {}", env!("CARGO_PKG_VERSION")); return }
    if hat("--help") || hat("-h") { println!("suissetux-willkommen [{}] [--anmeldung] [--grafik]", Seite::ALLE.map(Seite::kennung).join(" | ")); return }
    if rustix::process::geteuid().is_root() { eprintln!("suissetux-willkommen: bitte als normaler Benutzer starten"); std::process::exit(2) }
    let stand = Stand::laden(); let offen = grafik::offen(); let anmeldung = hat("--anmeldung");
    // Beim Anmelden: die Freigabe nur, solange sie fehlt und der Benutzer sie nicht abgelehnt hat
    let freigabe = offen && (hat("--grafik") || !stand.grafik_nie); if anmeldung && !stand.beim_anmelden && !freigabe { return }
    if hat("--grafik") && !offen { return }
    let wunsch = a.iter().find_map(|s| Seite::aus(s)); let seite = if freigabe && wunsch.is_none() { Seite::Grafik } else { wunsch.unwrap_or(Seite::Start) };
    { let s = kern::einstellungen::Einstellungen::laden().schriften.programme.art; if !s.is_empty() { stil::schrift_waehlen(Box::leak(s.into_boxed_str())) } } umgebung::einrichten();
    if !fenster::erstes(seite) { return }
    // Mit grösserem Text wächst das Fenster nur wenig, damit es auf den Bildschirm passt
    let k = { let f = kern::einstellungen::Einstellungen::laden().text(); f.min(1.2) / f };
    let w = window::Settings { size: Size::new(FENSTER.width * k, FENSTER.height * k), min_size: Some(Size::new(860.0, 620.0)), platform_specific: window::settings::PlatformSpecific { application_id: "suissetux-willkommen".into(), ..Default::default() }, ..Default::default() };
    let r = iced::application(move || App::start(seite, stand.clone(), freigabe), App::update, App::view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).window(w).run();
    if let Err(e) = r { eprintln!("suissetux-willkommen: {e}"); std::process::exit(1) }
}
