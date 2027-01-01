// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-laufwerkart: Wird von udev für jedes Laufwerk gerufen und nennt für externe das passende Symbol. UDisks reicht es als „HintIconName“ weiter,
//! und Dolphin wie alle Programme mit KDEs Solid zeigen dann SSD, Festplatte, Karte oder Stick. Dieselbe Erkennung wie im Desktop (`kern::laufwerk`).
//! Liest nur Angaben des Kerns; ohne Ergebnis bleibt alles, wie es war.
use kern::laufwerk::{Art, erkennen, merkmale, stamm_im_kern};
fn main() {
    let Some(p) = std::env::args().nth(1).as_deref().and_then(stamm_im_kern) else { return };
    let a = erkennen(&merkmale(&p, &|k| std::env::var(k).ok())); if a != Art::Innen { println!("UDISKS_ICON_NAME={}", a.symbol()) }
}
