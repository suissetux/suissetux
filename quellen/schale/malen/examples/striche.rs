// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Werkzeug für den Symbolsatz: macht aus Strichen gefüllte Umrisse, damit KDE und GTK die Zeichen gleich einfärben.
//! Eingabe je Zeile: Name, Strichbreite, Pfad (mit Tabulator getrennt); Ausgabe: Name, Umriss
use std::io::{BufRead, Write};
use tiny_skia::{LineCap, LineJoin, PathSegment as P, Stroke};
fn main() {
    let mut aus = std::io::BufWriter::new(std::io::stdout().lock());
    for z in std::io::stdin().lock().lines() {
        let z = z.expect("Eingabe"); let mut t = z.splitn(3, '\t');
        let (Some(n), Some(b), Some(d)) = (t.next(), t.next().and_then(|b| b.parse::<f32>().ok()), t.next()) else { panic!("Zeile: {z}") };
        let baum = resvg::usvg::Tree::from_str(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="#000"/></svg>"##), &Default::default(), &Default::default()).unwrap_or_else(|e| panic!("{n}: {e}"));
        let resvg::usvg::Node::Path(p) = &baum.root().children()[0] else { panic!("{n}: kein Pfad") };
        let u = p.data().stroke(&Stroke { width: b, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, 8.0).unwrap_or_else(|| panic!("{n}: kein Umriss"));
        let f = |v: f32| { let s = format!("{v:.2}"); s.trim_end_matches('0').trim_end_matches('.').to_string() };
        let mut s = String::new();
        for e in u.segments() { match e {
            P::MoveTo(a) => s += &format!("M{} {}", f(a.x), f(a.y)), P::LineTo(a) => s += &format!("L{} {}", f(a.x), f(a.y)),
            P::QuadTo(a, b) => s += &format!("Q{} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y)), P::CubicTo(a, b, c) => s += &format!("C{} {} {} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y), f(c.x), f(c.y)), P::Close => s.push('Z'),
        } }
        writeln!(aus, "{n}\t{s}").expect("Ausgabe");
    }
}
