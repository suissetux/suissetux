// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Der Arbeitsprozess für SANE stellt den Treibern eine eigene Fassung von pthread_setcanceltype bereit (src/main.rs); dafür muss sie nach aussen sichtbar sein
fn main() { println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic-symbol=pthread_setcanceltype"); println!("cargo:rerun-if-changed=build.rs"); }
