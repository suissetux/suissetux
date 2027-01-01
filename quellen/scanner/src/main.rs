// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Startprogramm: `suiscanner [Dateien …]` öffnet das Fenster, `suiscanner scan …` arbeitet auf der Befehlszeile, `suiscanner server` gibt Scanner als Dienst frei.
use std::path::PathBuf; use suiscanner::{app::App, befehlszeile, dienste, konfig::Konfig, stil, teilen, umgebung};
/// Treiber mit eigenem Lesefaden (pixma, avision, umax, plustek und andere) lassen ihn mit PTHREAD_CANCEL_ASYNCHRONOUS an jeder Stelle abbrechen. Trifft es ihn mitten im Freigeben von Speicher, bleibt dessen Sperre zu, und der nächste Durchgang steht still (mit dem Prüfgerät in einem von hundert Läufen).
/// Die Treiber finden zuerst diese Fassung: Es bleibt beim Abbrechen an sicheren Stellen wie Lesen, Schreiben und Warten. Sonst ruft das Programm diese Funktion nirgends auf
#[unsafe(no_mangle)] pub extern "C" fn pthread_setcanceltype(_art: std::ffi::c_int, alt: *mut std::ffi::c_int) -> std::ffi::c_int { if !alt.is_null() { unsafe { *alt = 0 } } 0 }
#[used] static FUER_TREIBER: extern "C" fn(std::ffi::c_int, *mut std::ffi::c_int) -> std::ffi::c_int = pthread_setcanceltype;
fn main() {
    let a: Vec<String> = std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect();
    match a.first().map(String::as_str) {
        Some("--sane-arbeiter") => return suiscanner::sane::arbeiter(), Some("--version" | "-V") => { println!("suiscanner {}", env!("CARGO_PKG_VERSION")); return } Some("--help" | "-h") => { println!("suiscanner [Dateien …]\nsuiscanner scan --help\nsuiscanner server"); return } _ => {}
    }
    if rustix::process::geteuid().is_root() { eprintln!("suiscanner: bitte als normaler Benutzer starten"); std::process::exit(2) } suiscanner::ablage::aufraeumen(); match a.first().map(String::as_str) { Some("scan") => std::process::exit(befehlszeile::start(&a[1..])), Some("server") => return teilen::dienst(), _ => {} }
    let dateien: Vec<PathBuf> = std::env::args_os().skip(1).filter(|s| s != "--").map(PathBuf::from).map(|p| std::path::absolute(&p).unwrap_or(p)).collect(); let einzeln = Konfig::laden().ein_fenster; if einzeln && dienste::weiterreichen(&dateien) { return }
    { let s = kern::einstellungen::Einstellungen::laden().schriften.programme.art; if !s.is_empty() { stil::schrift_waehlen(Box::leak(s.into_boxed_str())) } } umgebung::einrichten();
    let r = iced::daemon(move || { let (a, t) = App::start(dateien.clone()); if einzeln { dienste::anmelden(&a.post) } (a, t) }, App::update, App::view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).run();
    if let Err(e) = r { eprintln!("suiscanner: {e}"); std::process::exit(1) }
}
