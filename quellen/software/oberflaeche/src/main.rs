// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
use suisoftware::{app::Laden, bus::{self, Ruf}, stil, umgebung};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("suisoftware {}", env!("CARGO_PKG_VERSION")); return }
    if args.iter().any(|a| a == "--help" || a == "-h") { println!("suisoftware [--updates | --app <id> | --suche <text> | --entfernen <starter> | appstream:<id> | <Paketdatei>]"); return }
    if rustix::process::geteuid().is_root() { eprintln!("suisoftware: bitte als normaler Benutzer starten"); std::process::exit(2) }
    if args.iter().any(|a| a == "--stand") { std::process::exit(if suisoftware::stand::ausgeben(args.iter().any(|a| a == "--frisch")) { 0 } else { 3 }) }
    if args.iter().any(|a| a == "--neues") { std::process::exit(if suisoftware::stand::neues_da() { 0 } else { 1 }) }
    // Ein schon eingerichtetes AppImage startet auf Doppelklick gleich selbst
    if let [p] = &args[..] && let Some(e) = umgebung::appimage_da(p) { let e = std::os::unix::process::CommandExt::exec(&mut std::process::Command::new(e)); eprintln!("suisoftware: {e}") }
    let ruf = Ruf::aus(&args);
    if !bus::erstes(&ruf) { return }
    if std::env::var_os("ICED_BACKEND").is_none_or(|v| v.is_empty()) && !umgebung::grafikkarte() {
        // SAFETY: Der Faden von D-Bus läuft schon, liest aber keine Umgebungswerte mehr.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") }
    }
    stil::schriften(umgebung::schriften());
    let r = iced::daemon(move || Laden::start(ruf.clone()), Laden::update, Laden::view).title(Laden::titel).theme(|l: &Laden, _| Some(l.thema())).scale_factor(|l: &Laden, _| l.aussehen.text).subscription(Laden::subscription).default_font(*stil::SCHRIFT).antialiasing(true).run();
    if let Err(e) = r { eprintln!("suisoftware: {e}"); std::process::exit(1) }
}
