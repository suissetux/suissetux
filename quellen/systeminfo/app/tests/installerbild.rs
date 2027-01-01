// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bild für die Bilderschau im Installer, in der Sprache aus LC_ALL. Bewusst ohne Logos: Dort soll nichts nach Werbung der Hersteller aussehen.
//! Aufruf über `quellen/installer/oberflaeche/highlights.py`
use iced::Size;
use iced_test::Simulator;
use std::{path::PathBuf, sync::Arc};
use suisysteminfo::{app::{App, FENSTER}, stil::{self, Farben}};
#[test] #[ignore = "nur für den Installer"] fn installerbild() {
    // SAFETY: einziger Test in dieser Datei
    unsafe { std::env::set_var("ICED_TEST_BACKEND", "tiny-skia") } let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")); { let mut z = iced::advanced::graphics::text::font_system().write().unwrap(); for n in ["Regular", "Medium", "SemiBold", "Bold"] { z.load_font(std::fs::read(o.join(format!("../../schrift/Figtree-{n}.ttf"))).unwrap().into()) } }
    let _ = suisysteminfo::teile::LOGO_ORT.set(o.join("../logos")); let mut a = App::neu(daten::modell::Seite::Uebersicht); a.text = 1.0; a.f = Farben::neu(false); a.bild = Arc::new(daten::vorfuehrung::bild(0, false)); (a.breite, a.hoehe) = (FENSTER.width, FENSTER.height);
    let z = o.join("../../../arbeit/bilder-installer").join(kern::sprache::kuerzel()); std::fs::create_dir_all(&z).unwrap(); let _ = std::fs::remove_file(z.join("systeminfo-tiny-skia.png"));
    let mut u: Simulator<'_, _> = Simulator::with_size(iced::Settings { default_font: stil::schrift(), ..Default::default() }, Size::new(a.breite, a.hoehe), a.view()); assert!(u.snapshot(&a.thema()).unwrap().matches_image(z.join("systeminfo.png")).unwrap())
}
