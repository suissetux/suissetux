// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! svg2png <schriftordner> <ein.svg> <aus.png> […]: rechnet SVG-Bilder für Startbild und Bootmenü in PNG um. Nur mit den Schriften aus dem Ordner, fehlt eine, bricht es ab.
use resvg::{tiny_skia, usvg};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let mut o = usvg::Options::default();
    o.fontdb_mut().load_fonts_dir(&a[0]); assert!(o.fontdb.faces().count() > 0, "keine Schriften in {}", a[0]);
    o.font_family = "Figtree".into();
    for p in a[1..].chunks_exact(2) {
        let t = std::fs::read(&p[0]).unwrap(); let b = usvg::Tree::from_data(&t, &o).unwrap(); let g = b.size().to_int_size();
        let mut m = tiny_skia::Pixmap::new(g.width(), g.height()).unwrap(); resvg::render(&b, Default::default(), &mut m.as_mut()); m.save_png(&p[1]).unwrap();
    }
}
