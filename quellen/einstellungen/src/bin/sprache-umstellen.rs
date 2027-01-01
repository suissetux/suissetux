// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleines Programm mit Rechten für den Sprachwechsel, siehe `umstellen.rs`
fn main() -> std::process::ExitCode { suieinstellungen::umstellen::haupt(&std::env::args().skip(1).collect::<Vec<_>>()) }
