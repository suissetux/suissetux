// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Formen, gezeichnet auf 32 × 32 (Nenngrösse 24)
/// Fläche, Rand, Akzent
#[derive(Clone, Copy)]
pub struct Farbe { pub f: &'static str, pub r: &'static str, pub a: &'static str }
pub struct Form { pub name: &'static str, pub punkt: (f32, f32), pub bilder: Vec<String> }

/// Bilder und Dauer eines Bildes in Millisekunden: eine ruhige Umdrehung in gut einer Sekunde
pub const SCHRITTE: usize = 36;
pub const DAUER: u32 = 30;
const ROT: &str = "#E0393E";
const SPUR: &str = "#C9D3E3";

/// Linke Kante genau senkrecht, damit der Zeiger nicht gekippt wirkt; rechter Flügel weich ausgeschwungen (Wunsch vom 28.12.2026, Vorbild Bibata Modern)
const PFEIL: &str = "M7.5 6.900C7.500 5.200 9.500 4.300 10.800 5.400L22 15.100C23.700 16.600 22.700 19.300 20.500 19.300C17.400 19.300 15.700 20 13.800 22.100L12.300 23.700C10.600 25.600 7.500 24.400 7.500 21.900Z";
const HAND: &str = "M12 6.200a2.100 2.100 0 0 1 4.200 0V11.800a1.900 1.900 0 0 1 3.500.900a1.900 1.900 0 0 1 3.300 1a1.800 1.800 0 0 1 3 1.500V20.500a7.200 7.200 0 0 1-7.200 7.200H17.300a7 7 0 0 1-5.600-2.800L6.600 18.100a2 2 0 0 1 2.900-2.700L12 17.500Z";

/// Leichter Schatten nach unten, wie bei den Fenstern
fn schatten(d: &str, breite: f32, voll: bool) -> String {
    let f = if voll { "#0B1020" } else { "none" };
    format!(r##"<path d="{d}" transform="translate(.3 1)" fill="{f}" stroke="#0B1020" stroke-width="{breite}" stroke-linejoin="round" stroke-linecap="round" opacity=".16"/>"##)
}
fn flaeche(d: &str, c: Farbe) -> String {
    schatten(d, 2.3, true) + &format!(r#"<path d="{d}" fill="{}" stroke="{}" stroke-width="1.7" stroke-linejoin="round"/>"#, c.f, c.r)
}
fn strich(d: &str, w: f32, farbe: &str) -> String { format!(r#"<path d="{d}" fill="none" stroke="{farbe}" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"/>"#) }
fn linie(d: &str, c: Farbe) -> String { schatten(d, 5.6, false) + &strich(d, 5.2, c.r) + &strich(d, 2.4, c.f) }
/// Mehrere dicke Striche mit einem gemeinsamen Rand
fn verbund(v: &[(&str, f32)], c: Farbe) -> String {
    let alle = |plus: f32, f: &str| v.iter().map(|(d, w)| strich(d, w + plus, f)).collect::<String>();
    v.iter().map(|(d, w)| schatten(d, w + 3.0, false)).collect::<String>() + &alle(2.8, c.r) + &alle(0.0, c.f)
}
fn marke(farbe: &str, zeichen: &str, w: f32) -> String { drehen(format!(r##"<circle cx="24.5" cy="25" r="5.4" fill="{farbe}" stroke="#FFFFFF" stroke-width="1.4"/>"##) + &strich(zeichen, w, "#FFFFFF"), "translate(.9 .5)") }
fn drehen(s: String, wie: &str) -> String { format!(r#"<g transform="{wie}">{s}</g>"#) }

fn ring(x: f32, y: f32, r: f32, w: f32, akzent: &str, bild: usize) -> String {
    let von = bild as f32 / SCHRITTE as f32 * std::f32::consts::TAU;
    let p = |a: f32| (x + r * a.cos(), y + r * a.sin());
    let ((ax, ay), (bx, by)) = (p(von), p(von + 2.1));
    let kreis = |w: f32, f: &str| format!(r#"<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{f}" stroke-width="{w}"/>"#);
    // Dünner dunkler Saum, damit der Ring auch auf Weiss steht
    kreis(w + 3.0, "#8793A8") + &kreis(w + 2.0, "#FFFFFF") + &kreis(w, SPUR) + &strich(&format!("M{ax:.3} {ay:.3}A{r} {r} 0 0 1 {bx:.3} {by:.3}"), w, akzent)
}

pub fn alle(c: Farbe) -> Vec<Form> {
    let pfeil = flaeche(PFEIL, c);
    let mit = |s: String| pfeil.clone() + &s;
    let um = |s: String| drehen(s, "rotate(90 16 16)");
    let hor = "M5 16h22M9 12l-4 4 4 4M23 12l4 4-4 4";
    let spalte = "M16 7v18M11 16H4.5M7.5 13l-3 3 3 3M21 16h6.5M24.5 13l3 3-3 3";
    let schraeg = "M8 8l16 16M8 14V8h6M24 18v6h-6";
    let auf = "M16 6v20M10.5 11.5L16 6l5.5 5.5";
    let text = "M12 5c2.6 0 4 1 4 2.6V24.4C16 26 14.6 27 12 27M20 5c-2.6 0-4 1-4 2.6M20 27c-2.6 0-4-1-4-2.6";
    let lupe = |z: &str| linie("M20 14a6.5 6.5 0 1 1-13 0a6.5 6.5 0 1 1 13 0M18.3 18.8L25 25.5", c) + &format!(r#"<circle cx="13.5" cy="14" r="5.4" fill="{}"/>"#, c.f) + &strich(z, 1.6, c.r);
    let finger = |oben: [f32; 4], daumen: &str| {
        let x = [10.4, 14.2, 18.0, 21.8];
        let s: Vec<String> = x.iter().zip(oben).map(|(x, y)| format!("M{x} {y}V18")).collect();
        let mut v: Vec<(&str, f32)> = s.iter().map(|d| (d.as_str(), 3.4)).collect();
        v.extend([(daumen, 3.4), ("M12 18.5H20.2V21C20.2 23.5 18.8 24.8 16.6 24.8H15.6C13.6 24.8 12.6 23.4 12 22.2Z", 6.6), ("M15 21H18", 6.0)]);
        verbund(&v, c) + &[12.3, 16.1, 19.9].iter().zip([oben[0].max(oben[1]), oben[1].max(oben[2]), oben[2].max(oben[3])]).map(|(x, y)| strich(&format!("M{x} {}V17", y + 0.4), 0.9, c.r)).collect::<String>()
    };
    let sperre = |w: f32, f: &str| format!(r#"<circle cx="16" cy="16" r="9" fill="none" stroke="{f}" stroke-width="{w}"/>"#) + &strich("M9.7 9.7l12.6 12.6", w, f);
    let eins = |name, punkt, s: String| Form { name, punkt, bilder: vec![s] };
    let spitze = (8.0, 4.0);
    let mitte = (16.0, 16.0);
    vec![
        eins("default", spitze, pfeil.clone()),
        eins("right_ptr", (24.0, 4.0), drehen(pfeil.clone(), "matrix(-1 0 0 1 32 0)")),
        eins("pointer", (14.0, 4.0), flaeche(HAND, c) + &strich("M16.200 12.800V16M19.700 13.600V16M23 14.600V16.400", 1.1, c.r)),
        eins("openhand", mitte, finger([10.2, 7.6, 7.8, 10.4], "M6.6 17.2L10.5 21.5")),
        eins("dnd-move", mitte, finger([14.4, 13.2, 13.2, 14.4], "M8.2 18.8L10.8 20.8")),
        eins("text", mitte, linie(text, c)),
        eins("vertical-text", mitte, um(linie(text, c))),
        Form { name: "progress", punkt: spitze, bilder: (0..SCHRITTE).map(|i| mit(ring(24.6, 24.6, 4.1, 2.3, c.a, i))).collect() },
        Form { name: "wait", punkt: mitte, bilder: (0..SCHRITTE).map(|i| ring(16.0, 16.0, 9.0, 3.6, c.a, i)).collect() },
        eins("help", spitze, mit(marke(c.a, "M22.8 23.8a1.75 1.75 0 1 1 2.5 1.55c-.6.3-.8.55-.8 1.05M24.5 28.2v.01", 1.4))),
        eins("copy", spitze, mit(marke(c.a, "M24.5 22.4v5.2M21.9 25h5.2", 1.8))),
        eins("alias", spitze, mit(marke(c.a, "M22.5 27L26.3 23.2M23.2 22.9h3.4v3.4", 1.6))),
        eins("context-menu", spitze, mit(marke(c.a, "M22.2 23h4.6M22.2 25h4.6M22.2 27h4.6", 1.1))),
        eins("no-drop", spitze, mit(marke(ROT, "M22.2 25h4.6", 1.9))),
        eins("not-allowed", mitte, sperre(7.0, "#8A1F24") + &sperre(6.0, "#FFFFFF") + &sperre(3.4, ROT)),
        eins("fleur", mitte, linie("M16 5v22M5 16h22M13 8l3-3 3 3M13 24l3 3 3-3M8 13l-3 3 3 3M24 13l3 3-3 3", c)),
        eins("size_hor", mitte, linie(hor, c)),
        eins("size_ver", mitte, um(linie(hor, c))),
        eins("size_fdiag", mitte, linie(schraeg, c)),
        eins("size_bdiag", mitte, um(linie(schraeg, c))),
        eins("col-resize", mitte, linie(spalte, c)),
        eins("row-resize", mitte, um(linie(spalte, c))),
        eins("crosshair", mitte, linie("M16 5v7M16 20v7M5 16h7M20 16h7", c)),
        eins("cell", mitte, verbund(&[("M16 8.5v15", 4.0), ("M8.5 16h15", 4.0)], c)),
        eins("x-cursor", mitte, linie("M8.5 8.5l15 15M23.5 8.5l-15 15", c)),
        eins("zoom-in", (13.5, 14.0), lupe("M13.5 11.5v5M11 14h5")),
        eins("zoom-out", (13.5, 14.0), lupe("M11 14h5")),
        eins("up-arrow", (16.0, 5.0), linie(auf, c)),
        eins("down-arrow", (16.0, 27.0), drehen(linie(auf, c), "rotate(180 16 16)")),
        eins("left-arrow", (5.0, 16.0), drehen(linie(auf, c), "rotate(-90 16 16)")),
        eins("right-arrow", (27.0, 16.0), um(linie(auf, c))),
        eins("pencil", (4.0, 28.0), flaeche("M4.2 27.8L5.6 21.8L20.6 6.8a2.2 2.2 0 0 1 3.1 0L25.2 8.3a2.2 2.2 0 0 1 0 3.1L10.2 26.4Z", c) + &strich("M18.2 9.2l4.6 4.6", 1.3, c.r)),
        eins("color-picker", (4.0, 28.0), flaeche("M4.2 27.8L5.2 23.4L15.6 13L19 16.4L8.6 26.8Z", c) + &verbund(&[("M14.5 9.5L22.5 17.5", 2.6), ("M20 12L23.3 8.7", 4.8)], Farbe { f: c.a, ..c })),
    ]
}
