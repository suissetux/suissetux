// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeigt auf der Konsole, was die App gerade misst. Nur zum Prüfen beim Entwickeln.
use daten::{messer::{Meldung, Werk}, modell::Seite, wurzel::Wurzel};
use std::{sync::mpsc, time::{Duration, Instant}};
fn main() {
    let (s, e) = mpsc::channel(); let w = Werk::starten(Wurzel::default(), Seite::Uebersicht, false, false, move |m| { let _ = s.send(m); }); let ab = Instant::now(); let (mut bestellt, mut erstes) = (false, false);
    while let Ok(m) = e.recv_timeout(Duration::from_secs(30)) { w.gezeichnet(); match m { Meldung::Bild(b) => { if !erstes { erstes = true; eprintln!("erstes Bild nach {:?}: {}", ab.elapsed(), b.uebersicht.live[0].modell) }
    if ab.elapsed() > Duration::from_secs(4) && !bestellt { bestellt = true; w.bericht() } } Meldung::Bericht(t) => { eprintln!("Bericht nach {:?}", ab.elapsed()); println!("{t}"); return } Meldung::Antwort => {} } }
}
