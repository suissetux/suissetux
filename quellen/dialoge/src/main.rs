// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suidialog`: alle kleinen Fenster von SuisseTux in einem Programm. Unter welchem Namen es läuft, bestimmt die Aufgabe:
//! Passwortabfrage für Systemrechte (`suidialog agent`), `kdialog`, `zenity`, `kwin_killer_helper`, `kwin_dialog_helper`, `pinentry`, `ssh-askpass` und `suissetux-netzlaufwerk`.
//! `suidialog ueber <programm>` zeigt für jedes eigene Programm Herkunft, Lizenz und Hinweise.
//! Grundsatz: Geht hier etwas nicht, übernimmt das ursprüngliche Programm. Niemand steht ohne Passwortabfrage da.
#[cfg(test)] mod bilder; mod baukasten; mod dialog; mod feld; mod fenster; mod fortschritt; mod helfer; mod karte; mod kd; mod netz; mod pin; mod polkit; mod portal; mod rahmenlos; mod satz; mod smb; mod suche; mod text; mod texte; mod toeter; mod ueber; mod wer; mod ze;
use dialog::Plan; use fenster::Nachricht; use fortschritt::Fort;
use std::{ffi::OsString, io::{BufRead, Write}, path::Path};
pub type Fehler = Box<dyn std::error::Error + Send + Sync>;
/// Ohne `println!`: Ein geschlossenes Rohr ist kein Absturz
pub fn ausgeben(s: &str) { let mut o = std::io::stdout().lock(); let _ = o.write_all(s.as_bytes()).and_then(|_| o.flush()); }
pub fn kann_zeigen() -> bool { wayland_client::Connection::connect_to_env().is_ok() }
fn zeilen() -> calloop::channel::Channel<Nachricht> { let (tx, rx) = calloop::channel::channel(); std::thread::spawn(move || { let mut e = std::io::stdin().lock(); let mut b = vec![]; loop { b.clear(); match e.read_until(b'\n', &mut b) { Ok(n) if n > 0 => { let s = String::from_utf8_lossy(&b); if tx.send(Nachricht::Fort(Fort::Zeile(s.trim_end_matches(['\n', '\r']).into()))).is_err() { break } } _ => { let _ = tx.send(Nachricht::Fort(Fort::Ende)); break } } } }); rx }
/// Aufruf von kdialog oder zenity ausführen
fn ausfuehren(name: &str, argumente: &[OsString], plan: fn(&[String]) -> Plan) -> i32 {
    let pfad = format!("/usr/bin/{name}"); let original = || { if Path::new(&pfad).exists() { let e = wer::werden(&pfad, argumente); eprintln!("{pfad}: {e}") } else if argumente.iter().any(|a| a == "--version") { ausgeben(if name == "zenity" { "4.2.1\n" } else { "kdialog 25.12.3\n" }); return 0 } else { eprintln!("{name}: {}", texte::t("Diese Form des Aufrufs wird nicht unterstützt.")) } 255 };
    let Some(worte) = argumente.iter().map(|a| a.to_str().map(str::to_string)).collect::<Option<Vec<_>>>() else { return original() }; if !kann_zeigen() { return original() }
    match plan(&worte) {
        Plan::Original => original(), Plan::Sagen { aus, fehler, code } => { eprint!("{fehler}"); ausgeben(&aus); code } Plan::Datei(w) => match portal::waehlen(&w) { Ok(a) => { ausgeben(&a.text); a.code } Err(e) => { eprintln!("Portal: {e}"); original() } }, Plan::Fortschritt(a) => match fortschritt::starten(&a) { Ok(z) => { ausgeben(&format!("{z}\n")); 0 } Err(e) => { eprintln!("{e}"); original() } },
        Plan::Zeigen { dialog, fertig, stdin } => match dialog.zeigen(stdin.then(zeilen)) { Ok(d) => { let a = fertig(&d, d.wahl.unwrap_or(dialog::Wahl::Zu)); ausgeben(&a.text); a.code } Err(e) => { eprintln!("{name}: {e}"); if stdin { 255 } else { original() } } }
    }
}
/// „Öffnen mit“ im Portal von KDE bietet „Weitere in Discover suchen“ an. Ohne Discover öffnet der Knopf Sui-Software.
fn laden(a: &[OsString]) -> i32 {
    use std::os::unix::process::CommandExt; let discover = Path::new("/usr/bin/plasma-discover"); let mut c = if discover.exists() { let mut c = std::process::Command::new(discover); c.args(a); c } else { std::process::Command::new("/usr/bin/suisoftware") };
    let e = c.exec(); eprintln!("suidialog: {e}"); 1
}
fn main() {
    let mut a = std::env::args_os(); let ich = a.next().unwrap_or_default(); let a: Vec<OsString> = a.collect(); let ich = Path::new(&ich).file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(); let worte = || a.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>(); let ergebnis = |r: Result<(), Fehler>| match r { Ok(()) => 0, Err(e) => { eprintln!("suidialog: {e}"); 1 } };
    let c = match ich.as_str() {
        "kdialog" => ausfuehren("kdialog", &a, kd::plan), "zenity" => ausfuehren("zenity", &a, ze::plan), "kwin_killer_helper" => toeter::fragen(&a), "kwin_dialog_helper" => rahmenlos::fragen(&a), "plasma-discover" => laden(&a), netz::NAME => ergebnis(netz::fenster(&worte())), "ssh-askpass" | "suidialog-askpass" => pin::askpass(&worte()), n if n.starts_with("pinentry") || n == "suidialog-pinentry" => pin::pinentry(&a),
        _ => match a.first().and_then(|a| a.to_str()) { Some("ueber") if a.len() == 2 => ueber::zeigen(&worte()[1]), Some("agent") if a.len() == 1 => ergebnis(polkit::agent()), Some("karte") if a.len() == 1 => ergebnis(polkit::karte()), Some("fortschritt") if a.len() == 1 => ergebnis(fortschritt::fenster()), Some("kdialog") => ausfuehren("kdialog", &a[1..], kd::plan), Some("zenity") => ausfuehren("zenity", &a[1..], ze::plan), Some("pinentry") => pin::pinentry(&a[1..]), Some("askpass") => pin::askpass(&worte()[1..]), _ => { eprintln!("suidialog agent | kdialog … | zenity … | pinentry … | askpass …"); 2 } }
    }; std::process::exit(c)
}
