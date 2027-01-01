// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suissetux-zeiger <ordner>`: zeichnet die Zeiger-Designs. KWin nimmt die skalierbaren Fassungen, ältere Programme die Bilder im Xcursor-Format.
//! `suissetux-zeiger --installer <ordner>`: nur der Standardzeiger in den Grössen, die der Installer verlangt.
mod formen;
mod namen;
use formen::{DAUER, Farbe, Form, SCHRITTE};
use resvg::{tiny_skia::{Pixmap, Transform}, usvg};
use std::{fs, io, path::Path};

/// Kennung, Namen (en, de, fr, it), Farben
type Design = (&'static str, [&'static str; 4], Farbe);
const DESIGNS: [Design; 5] = [
    // Standard: dunkel mit weissem Rand, gerade stehend (Wunsch vom 28.12.2026)
    ("suissetux-zeiger", ["Dark", "Dunkel", "Foncé", "Scuro"], Farbe { f: "#10141D", r: "#FFFFFF", a: "#2F7BEA" }),
    ("suissetux-zeiger-weiss", ["White", "Weiss", "Blanc", "Bianco"], Farbe { f: "#FFFFFF", r: "#1B2333", a: "#2F7BEA" }),
    ("suissetux-zeiger-blau", ["Blue", "Blau", "Bleu", "Blu"], Farbe { f: "#2F7BEA", r: "#FFFFFF", a: "#F28A2E" }),
    ("suissetux-zeiger-violett", ["Violet", "Violett", "Violet", "Viola"], Farbe { f: "#7B5BE0", r: "#FFFFFF", a: "#F28A2E" }),
    ("suissetux-zeiger-orange", ["Orange", "Orange", "Orange", "Arancione"], Farbe { f: "#F28A2E", r: "#FFFFFF", a: "#2F7BEA" }),
];
/// Nenngrössen der Bilder; das Bild selbst ist um ein Drittel grösser
const GROESSEN: [u32; 4] = [24, 36, 48, 72];
/// Kantenlänge des Bildes zur Nenngrösse
fn kante(g: u32) -> u32 { g * 4 / 3 }

/// Der Installer läuft in Sway. Sway kennt nur Xcursor-Bilder, vergrössert sie nicht und nimmt das nächstgelegene Bild zu „Nenngrösse × Massstab“.
/// Fehlt eine Grösse, stimmt darum die Zeigergrösse auf diesem Bildschirm nicht. Eigenes Design, damit der Zeiger im Desktop gleich bleibt.
const INSTALLER: &str = "suissetux-zeiger-installer";
/// Nenngrösse im Installer; gleiche Zahl in `quellen/installer/system/sway.conf`, dem Dienst daneben und `iso/wurzel/usr/local/bin/oberflaeche`
const INSTALLER_NENN: u32 = 25;
/// 25 × Massstab, abgerundet wie in Sway: 0.67 und 0.71 (1280, 1366), 1 (1920), 1.33 (2560), 1.5 (2880), 1.67 (3200), 2 (3840 und 5120x2160), 2.67 (5120x2880), 4 (7680)
const INSTALLER_GROESSEN: [u32; 8] = [17, 25, 33, 37, 41, 50, 66, 100];
/// 30 % kleiner als der erste Zeiger des Installers: Dessen Bild war auf 5120x2160 (Massstab 2) 96 Punkte gross, neu sind es 67
fn kante_installer(g: u32) -> u32 { (g as f32 * 33.6 / INSTALLER_NENN as f32).round() as u32 }

fn svg(s: &str) -> String { format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">{s}</svg>"#) + "\n" }
fn bild(s: &str, px: u32) -> io::Result<Pixmap> {
    let t = usvg::Tree::from_str(&svg(s), &usvg::Options::default(), &usvg::Resolvers::default()).map_err(io::Error::other)?;
    let mut p = Pixmap::new(px, px).ok_or_else(|| io::Error::other("Grösse"))?;
    let k = px as f32 / 32.0;
    resvg::render(&t, Transform::from_scale(k, k), &mut p.as_mut());
    Ok(p)
}
/// Xcursor-Datei: Kopf, Verzeichnis, dann je Grösse alle Bilder. Jedes zweite Bild genügt hier und spart die Hälfte.
fn xcursor(f: &Form, groessen: &[u32], kante: fn(u32) -> u32) -> io::Result<Vec<u8>> {
    let schritt = if f.bilder.len() > 1 { 2 } else { 1 };
    let mut stuecke = Vec::new();
    for &g in groessen {
        let px = kante(g);
        let punkt = |x: f32| ((x * px as f32 / 32.0) as u32).min(px - 1);
        for b in f.bilder.iter().step_by(schritt) {
            let dauer = if schritt > 1 { DAUER * schritt as u32 } else { 0 };
            let mut v: Vec<u8> = [36, 0xfffd_0002, g, 1, px, px, punkt(f.punkt.0), punkt(f.punkt.1), dauer].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
            // Farben sind bei beiden schon mit der Deckkraft verrechnet, nur die Reihenfolge ist anders
            for p in bild(b, px)?.pixels() { v.extend([p.blue(), p.green(), p.red(), p.alpha()]) }
            stuecke.push((g, v));
        }
    }
    let mut aus = b"Xcur".to_vec();
    for n in [16u32, 0x1_0000, stuecke.len() as u32] { aus.extend(n.to_le_bytes()) }
    let mut ab = 16 + 12 * stuecke.len();
    for (g, v) in &stuecke { for n in [0xfffd_0002u32, *g, ab as u32] { aus.extend(n.to_le_bytes()) } ab += v.len() }
    for (_, v) in stuecke { aus.extend(v) }
    Ok(aus)
}
fn angaben(f: &Form) -> String {
    let v: Vec<String> = (0..f.bilder.len()).map(|i| {
        let dauer = if f.bilder.len() > 1 { format!("\"delay\": {DAUER}, ") } else { String::new() };
        format!("  {{ \"filename\": \"{}\", {dauer}\"hotspot_x\": {}, \"hotspot_y\": {}, \"nominal_size\": 24 }}", datei(f, i), f.punkt.0, f.punkt.1)
    }).collect();
    format!("[\n{}\n]\n", v.join(",\n"))
}
fn datei(f: &Form, i: usize) -> String { if f.bilder.len() > 1 { format!("{}-{:02}.svg", f.name, i + 1) } else { format!("{}.svg", f.name) } }

fn schreiben(ziel: &Path, (kennung, n, farbe): Design) -> io::Result<()> {
    let o = ziel.join(kennung);
    if o.exists() { fs::remove_dir_all(&o)? }
    let (x, s) = (o.join("cursors"), o.join("cursors_scalable"));
    for d in [&x, &s] { fs::create_dir_all(d)? }
    fs::write(o.join("index.theme"), format!("[Icon Theme]\nName=SuisseTux {}\nName[de]=SuisseTux {}\nName[fr]=SuisseTux {}\nName[it]=SuisseTux {}\nInherits=breeze_cursors\n", n[0], n[1], n[2], n[3]))?;
    // Ziel der Alternative „x-cursor-theme“ für Programme ohne eigene Einstellung
    fs::write(o.join("cursor.theme"), format!("[Icon Theme]\nInherits={kennung}\n"))?;
    for f in formen::alle(farbe) {
        let d = s.join(f.name);
        fs::create_dir(&d)?;
        fs::write(d.join("metadata.json"), angaben(&f))?;
        for (i, b) in f.bilder.iter().enumerate() { fs::write(d.join(datei(&f, i)), svg(b))? }
        fs::write(x.join(f.name), xcursor(&f, &GROESSEN, kante)?)?;
    }
    for (name, form) in namen::NAMEN { for d in [&x, &s] { std::os::unix::fs::symlink(form, d.join(name))? } }
    Ok(())
}
fn installer(ziel: &Path) -> io::Result<()> {
    let o = ziel.join(INSTALLER);
    if o.exists() { fs::remove_dir_all(&o)? }
    let x = o.join("cursors");
    fs::create_dir_all(&x)?;
    fs::write(o.join("index.theme"), "[Icon Theme]\nName=SuisseTux Installer\nInherits=suissetux-zeiger\n")?;
    for f in formen::alle(DESIGNS[0].2) { fs::write(x.join(f.name), xcursor(&f, &INSTALLER_GROESSEN, kante_installer)?)? }
    for (name, form) in namen::NAMEN { std::os::unix::fs::symlink(form, x.join(name))? }
    Ok(())
}
fn main() -> io::Result<()> {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    assert!(SCHRITTE.is_multiple_of(2));
    let z = match &a[..] { [w, z] if w == "--installer" => return installer(Path::new(z)), [z] => z, _ => { eprintln!("Aufruf: suissetux-zeiger [--installer] <ordner>"); std::process::exit(2) } };
    std::thread::scope(|s| DESIGNS.map(|d| { s.spawn(move || schreiben(Path::new(z), d)) }).into_iter().try_for_each(|h| h.join().expect("Zeichnen")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn formen() -> Vec<Form> { formen::alle(DESIGNS[0].2) }
    #[test]
    fn jeder_name_hat_eine_form() {
        let da: HashSet<&str> = formen().iter().map(|f| f.name).collect();
        assert_eq!(da.len(), formen().len());
        for (n, z) in namen::NAMEN { assert!(da.contains(z) && !da.contains(n), "{n} → {z}") }
        // Was Fenster, Webseiten und GTK verlangen
        let alle: HashSet<&str> = da.iter().copied().chain(namen::NAMEN.iter().map(|x| x.0)).collect();
        for n in ["default", "context-menu", "help", "pointer", "progress", "wait", "cell", "crosshair", "text", "vertical-text", "alias", "copy", "move", "no-drop", "not-allowed", "grab", "grabbing", "e-resize", "n-resize", "ne-resize", "nw-resize", "s-resize", "se-resize", "sw-resize", "w-resize", "ew-resize", "ns-resize", "nesw-resize", "nwse-resize", "col-resize", "row-resize", "all-scroll", "zoom-in", "zoom-out", "left_ptr", "xterm", "watch", "left_ptr_watch", "hand2"] { assert!(alle.contains(n), "{n}") }
    }
    /// Nichts darf am Rand abgeschnitten sein, und der Klickpunkt des Pfeils liegt an der Spitze
    #[test]
    fn passt_ins_bild() {
        for f in formen() { for b in &f.bilder {
            let p = bild(b, 128).unwrap();
            let rand = (0..128).flat_map(|i| [(i, 0), (i, 127), (0, i), (127, i)]).filter(|&(x, y)| p.pixel(x, y).unwrap().alpha() > 60).count();
            assert_eq!(rand, 0, "{} ist abgeschnitten", f.name);
        } }
        let p = bild(&formen()[0].bilder[0], 128).unwrap();
        assert!(p.pixel(33, 17).unwrap().alpha() > 200 && p.pixel(24, 8).unwrap().alpha() < 40);
    }
    #[test]
    fn xcursor_aufbau() {
        for (f, (groessen, kante)) in formen().iter().flat_map(|f| [(f, (&GROESSEN[..], kante as fn(u32) -> u32)), (f, (&INSTALLER_GROESSEN[..], kante_installer))]) {
            let b = xcursor(f, groessen, kante).unwrap();
            let z = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            let n = z(12);
            assert_eq!((&b[..4], n), (&b"Xcur"[..], groessen.len() * f.bilder.len().div_ceil(2)));
            for i in 0..n {
                let ab = z(16 + 12 * i + 8);
                let (w, h) = (z(ab + 16), z(ab + 20));
                assert!(z(ab) == 36 && z(ab + 8) == z(16 + 12 * i + 4) && z(ab + 24) < w && z(ab + 28) < h);
                assert_eq!(ab + 36 + w * h * 4, if i + 1 < n { z(16 + 12 * (i + 1) + 8) } else { b.len() });
            }
        }
    }
    /// Der Installer verlangt die Nenngrösse an drei Stellen; jede übliche Auflösung hat ihr eigenes, scharfes Bild
    #[test]
    fn installer_groesse() {
        let q = |p: &str| fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(p)).unwrap();
        assert!(q("../installer/system/sway.conf").contains(&format!("xcursor_theme {INSTALLER} {INSTALLER_NENN}\n")));
        for p in ["../installer/system/suissetux-installer.service", "../../iso/wurzel/usr/local/bin/oberflaeche"] { assert!(q(p).contains(&format!("XCURSOR_THEME={INSTALLER} XCURSOR_SIZE={INSTALLER_NENN}\n")), "{p}") }
        for (b, h) in [(1366, 768), (1920, 1080), (1920, 1200), (2560, 1440), (3440, 1440), (2880, 1800), (3200, 1800), (3840, 2160), (5120, 2160), (5120, 2880), (7680, 4320)] {
            let m = (b as f32 / 1920.0).min(h as f32 / 1080.0);
            assert!(INSTALLER_GROESSEN.contains(&((INSTALLER_NENN as f32 * m) as u32)), "{b}x{h}");
        }
        // 5120x2160: vorher Bild mit 96 Punkten, neu 30 % weniger
        assert_eq!((kante(72), kante_installer(50)), (96, 67));
    }
}
