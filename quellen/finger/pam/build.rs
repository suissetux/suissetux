// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bindet an die Laufzeitbibliothek von PAM; das Entwicklerpaket libpam0g-dev ist damit nicht nötig
fn main() { println!("cargo:rustc-link-arg=-l:libpam.so.0"); println!("cargo:rustc-link-arg=-Wl,-z,relro,-z,now"); println!("cargo:rerun-if-changed=build.rs"); }
