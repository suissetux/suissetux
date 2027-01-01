// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startprogramm: `suicalc [Seite]`, etwa `suicalc wissenschaftlich` oder `suicalc währung`
use suicalc::{app::App, konfig::Seite, stil, umgebung};
fn main() {
    let a: Vec<String> = std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect();
    match a.first().map(String::as_str) { Some("--version" | "-V") => { println!("suicalc {}", env!("CARGO_PKG_VERSION")); return } Some("--help" | "-h") => { println!("suicalc [standard | wissenschaftlich | grafik | programmierer | datum | währung | länge | volumen | gewicht | temperatur | energie | fläche | geschwindigkeit | zeit | leistung | daten | druck | winkel]"); return } _ => {} }
    if rustix::process::geteuid().is_root() { eprintln!("suicalc: bitte als normaler Benutzer starten"); std::process::exit(2) }
    // Unbekanntes (auch die Adresse `calculator:` der Rechnertaste) öffnet die letzte Seite
    let wunsch = a.first().and_then(|s| Seite::aus_wort(s.trim_start_matches('-')));
    { let s = kern::einstellungen::Einstellungen::laden().schriften.programme.art; if !s.is_empty() { stil::schrift_waehlen(Box::leak(s.into_boxed_str())) } } umgebung::einrichten();
    let r = iced::daemon(move || App::start(wunsch), App::update, App::view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).run();
    if let Err(e) = r { eprintln!("suicalc: {e}"); std::process::exit(1) }
}
