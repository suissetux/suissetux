// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startprogramm: `suisysteminfo [seite]`. Ein zweiter Aufruf zeigt die Seite im schon offenen Fenster.
use daten::{messer::Werk, modell::Seite, wurzel::Wurzel};
use iced::{Size, window};
use suisysteminfo::{app::{App, FENSTER}, fenster::{self, Ereignis}, stil, umgebung};
fn main() {
    let a: Vec<String> = std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect(); let hat = |s: &str| a.iter().any(|x| x == s);
    if hat("--version") || hat("-V") { println!("suisysteminfo {}", env!("CARGO_PKG_VERSION")); return }
    if hat("--help") || hat("-h") { println!("suisysteminfo [{}] [--vorfuehrung]", Seite::ALLE.map(Seite::kennung).join(" | ")); return }
    if rustix::process::geteuid().is_root() { eprintln!("suisysteminfo: bitte als normaler Benutzer starten"); std::process::exit(2) }
    let beispiel = hat("--vorfuehrung"); let wort = a.iter().find(|s| *s != "--vorfuehrung"); let seite = wort.and_then(|s| { let r = Seite::aus(s); if r.is_none() { eprintln!("suisysteminfo: Seite „{s}“ gibt es nicht") } r });
    { let s = kern::einstellungen::Einstellungen::laden().schriften.programme.art; if !s.is_empty() { stil::schrift_waehlen(Box::leak(s.into_boxed_str())) } } umgebung::einrichten();
    // Beispieldaten zeigen immer ein eigenes Fenster
    if !beispiel && !fenster::erstes(seite) { return } let seite = seite.unwrap_or_default(); let dunkel = kern::einstellungen::Einstellungen::laden().dunkel(); let werk = Werk::starten(Wurzel::default(), seite, dunkel, beispiel, |m| fenster::melden(Ereignis::Messung(m)));
    // Mit grösserem Text wächst das Fenster nur wenig, damit es auf den Bildschirm passt
    let k = { let f = kern::einstellungen::Einstellungen::laden().text(); f.min(1.2) / f };
    let fenster = window::Settings { size: Size::new(FENSTER.width * k, FENSTER.height * k), /* iced nimmt diese Angabe beim Öffnen ohne die Textgrösse */ min_size: Some(Size::new(900.0, 640.0)), platform_specific: window::settings::PlatformSpecific { application_id: "suisysteminfo".into(), ..Default::default() }, ..Default::default() };
    let r = iced::application(move || App::start(seite, werk.clone()), App::update, App::view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).window(fenster).run();
    if let Err(e) = r { eprintln!("suisysteminfo: {e}"); std::process::exit(1) }
}
