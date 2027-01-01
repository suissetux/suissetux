// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleines Programm mit Rechten: liest nur den Stand der Firewall, siehe `firewall.rs`
fn main() -> std::process::ExitCode { suieinstellungen::firewall::haupt_stand() }
