// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `sshfs` für KDE Connect: ruft das echte auf, aber mit kurzen Wartezeiten, siehe `angaben`
use std::os::unix::process::CommandExt;
fn main() { let e = std::process::Command::new("/usr/bin/sshfs").args(suihandy::angaben(std::env::args_os().skip(1))).exec(); eprintln!("sshfs: {e}"); std::process::exit(127) }
