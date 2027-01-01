// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-schale: der Desktop von SuisseTux. Hintergrund, Taskleiste, Startmenü, Schnelleinstellungen, Mitteilungen.
//! Zeichnet auf dem Prozessor, darum gleich auf AMD, Intel, NVIDIA und in virtuellen Maschinen.
mod aktion; mod ansicht; mod baukasten; mod bedienung; mod daten; mod dienste; mod flaeche; mod glas; mod konsole; mod leistenbed; mod menues; mod startbed; mod tisch; mod thema; mod wayland; mod zustand;

/// Wurde die letzte Sitzung beendet, während die Einstellungen „So behalten?“ fragten, gilt am Bildschirm wieder das Alte
fn rueckweg() { if kern::konfig_ordner().join("suissetux/bildschirm-rueckweg.json").exists() { std::thread::spawn(|| if let Err(e) = std::process::Command::new("/usr/bin/suieinstellungen").arg("--rueckweg").status() { eprintln!("Bildschirm: {e}") }); } }

fn main() {
    // Ein Absturz in einem Faden soll den ganzen Desktop neu starten, statt ihn halb tot stehen zu lassen
    let alt = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| { alt(i); std::process::exit(101) }));
    match std::env::args().nth(1).as_deref() {
        Some("--version") => println!("suissetux-schale {}", env!("CARGO_PKG_VERSION")),
        Some("--thema") => thema::anwenden(&kern::einstellungen::Einstellungen::laden()),
        // Aufruf von Sui-Software nach dem Deinstallieren. Der laufende Desktop liest die Datei von selbst neu.
        Some("--vergessen") => { let ids: Vec<String> = std::env::args().skip(2).collect(); let mut e = kern::einstellungen::Einstellungen::laden(); if e.vergessen(&ids) { e.speichern() } }
        Some(a) => { eprintln!("Unbekannt: {a}\nAufruf: suissetux-schale [--version | --thema | --vergessen <starter>…]"); std::process::exit(2) }
        // Gleich beim Anmelden angleichen: die Konsole und, nach einem Update mit schon gewähltem Design, alle Dateien mit Farben. Geschrieben wird nur, was sich geändert hat
        None => if let Err(e) = { std::thread::spawn(thema::beim_anmelden); rueckweg(); wayland::laufen() } { eprintln!("suissetux-schale: {e}"); std::process::exit(1) }
    }
}
