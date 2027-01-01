// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Passwort versiegeln und öffnen. Gemeinsam für das PAM-Modul (öffnen, im Anmeldeprozess) und fingerabdruck-versiegeln (eigener Prozess).
mod geheim;
mod helfer;
mod siegel;
pub use geheim::{Geheim, MAX, gleich};
pub use siegel::{Abgelegt, nur_finger, oeffnen, versiegeln};

/// Ordner öffnen: kein Verweis, gehört uns, für andere gesperrt
pub fn ordner(pfad: &str) -> Option<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(pfad).ok()?;
    let m = f.metadata().ok()?;
    (m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0).then_some(f)
}
