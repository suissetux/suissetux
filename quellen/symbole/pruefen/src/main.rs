// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! symbole-pruefen <bau>: bricht mit Fehler ab, wenn im neuen Symbolsatz etwas fehlt oder kaputt ist. Läuft vor dem Bau von suissetux-desktop.
//! symbole-pruefen png <ein.svg> <punkte> <aus.png>: rechnet eine Zeichnung in ein Pixelbild um (werkzeug/symbole-erzeugen)
//!
//! Geprüft wird: jeder Name aus Klassisch Modern ist auch in Kiesel da; jede Ordnerfarbe ist vollständig; jede SVG lässt sich lesen und zeigt etwas; kein clipPath,
//! kein Filter, keine Schrift, kein Verweis nach aussen; kein Verweis ins Leere; index.theme stimmt mit den Ordnern überein; kein Programm hat
//! Symbole fest von einem Satz eingebaut; die Kante ist auf Weiss, #292B31 und #17181C zu sehen (3 zu 1).
use resvg::{tiny_skia::{Pixmap, Transform}, usvg::{Options, Resolvers, Tree}};
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicUsize, Ordering}}};
use symbole::{Farbe, Satz, Wahl};

/// Heller Grund: alle drei Farbanteile über der Mitte
fn hell(c: u32) -> bool { c.to_be_bytes()[1..].iter().all(|x| *x > 127) }
const GRUENDE: [(&str, u32); 3] = [("Weiss", 0xFFFFFF), ("#292B31", 0x292B31), ("#17181C", 0x17181C)];
/// Kleinster Kontrast der Kante; so viele Stellen des Randes dürfen darunter liegen (Spitzen und Übergänge zwischen zwei Teilen)
const KONTRAST: f32 = 3.0; const AUSNAHMEN: f32 = 0.05;

/// `px` = 0: zwei Punkte je Einheit der Zeichnung, also 96 für die üblichen 48
fn bild(t: &[u8], px: u32) -> Result<Pixmap, String> {
    let b = Tree::from_data(t, &Options::default(), &Resolvers::default()).map_err(|e| e.to_string())?; let g = b.size(); let px = if px == 0 { (g.width().max(g.height()) * 2.0).clamp(96.0, 500.0) as u32 } else { px }; let m = px as f32 / g.width().max(g.height());
    let mut p = Pixmap::new(px, px).ok_or("Grösse")?; resvg::render(&b, Transform::from_scale(m, m), &mut p.as_mut()); Ok(p)
}
fn licht(c: [f32; 3]) -> f32 { let k = |x: f32| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }; 0.2126 * k(c[0]) + 0.7152 * k(c[1]) + 0.0722 * k(c[2]) }
/// Anteil des Randes, der sich auf einem Grund mit weniger als 3 zu 1 abhebt. Zu jeder Stelle des Randes zählt das Kräftigste in den nächsten Punkten nach innen:
/// Auf Weiss ist das die dunkle Aussenkante, auf Dunkel die helle Innenkante oder die Fläche
fn schwach(p: &Pixmap, grund: u32) -> f32 {
    let (b, h) = (p.width() as i32, p.height() as i32); let g = [16, 8, 0].map(|v| (grund >> v & 255) as f32 / 255.0); let lg = licht(g); let tief = 7;
    let deck = |x: i32, y: i32| if x < 0 || y < 0 || x >= b || y >= h { 0 } else { p.pixels()[(y * b + x) as usize].alpha() };
    let kontrast: Vec<f32> = p.pixels().iter().map(|q| { let r = 1.0 - q.alpha() as f32 / 255.0; let l = licht([q.red() as f32 / 255.0 + g[0] * r, q.green() as f32 / 255.0 + g[1] * r, q.blue() as f32 / 255.0 + g[2] * r]); (l.max(lg) + 0.05) / (l.min(lg) + 0.05) }).collect();
    // Aussen ist nur, was vom Bildrand her erreichbar ist; Löcher im Inneren zählen nicht
    let mut aussen = vec![false; (b * h) as usize]; let mut offen: Vec<(i32, i32)> = (0..b).flat_map(|i| [(i, 0), (i, h - 1), (0, i), (b - 1, i)]).collect();
    while let Some((x, y)) = offen.pop() { if x < 0 || y < 0 || x >= b || y >= h || aussen[(y * b + x) as usize] || deck(x, y) >= 128 { continue } aussen[(y * b + x) as usize] = true; offen.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]) }
    let frei = |x: i32, y: i32| x < 0 || y < 0 || x >= b || y >= h || aussen[(y * b + x) as usize]; let (mut rand, mut schlecht) = (0, 0);
    for y in 0..h { for x in 0..b {
        if deck(x, y) < 128 || !(frei(x + 1, y) || frei(x - 1, y) || frei(x, y + 1) || frei(x, y - 1)) { continue }
        rand += 1; let mut best = 0.0f32;
        for dy in -tief..=tief { for dx in -tief..=tief { let (u, v) = (x + dx, y + dy); if dx * dx + dy * dy <= tief * tief && u >= 0 && v >= 0 && u < b && v < h && deck(u, v) >= 128 { best = best.max(kontrast[(v * b + u) as usize]) } } }
        if best < KONTRAST { schlecht += 1 }
    } }
    if rand == 0 { 1.0 } else { schlecht as f32 / rand as f32 }
}
/// Alle Dateien eines Ordners, Verweise nicht verfolgt
fn dateien(o: &Path, v: &mut Vec<PathBuf>) { for e in fs::read_dir(o).into_iter().flatten().flatten() { let p = e.path(); if e.file_type().is_ok_and(|t| t.is_dir()) { dateien(&p, v) } else { v.push(p) } } }
fn stamm(p: &Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }

fn thema(aus: &Path, name: &str, f: &mut Vec<String>) -> BTreeMap<String, BTreeSet<String>> {
    let o = aus.join(name); let mut v = vec![]; dateien(&o, &mut v); let mut da: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in v.iter().filter(|p| p.extension().is_some_and(|e| e == "svg")) {
        if !p.exists() { f.push(format!("{name}: Verweis ins Leere: {}", p.strip_prefix(&o).unwrap_or(p).display())) }
        da.entry(p.parent().and_then(|q| q.strip_prefix(&o).ok()).map(|q| q.display().to_string()).unwrap_or_default()).or_default().insert(stamm(p));
    }
    let t = fs::read_to_string(o.join("index.theme")).unwrap_or_default(); let zeile = |k: &str| t.lines().find_map(|z| z.strip_prefix(k)).unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
    let genannt: BTreeSet<_> = zeile("Directories=").into_iter().collect(); let echt: BTreeSet<_> = da.keys().cloned().collect();
    if genannt != echt { f.push(format!("{name}/index.theme: Ordner stimmen nicht: {:?}", genannt.symmetric_difference(&echt).collect::<Vec<_>>())) }
    for d in &genannt { if !t.contains(&format!("\n[{d}]\n")) { f.push(format!("{name}/index.theme: Abschnitt [{d}] fehlt")) } }
    let erbt = zeile("Inherits="); if !erbt.iter().any(|e| e == "hicolor") || !erbt.iter().any(|e| e == "breeze") { f.push(format!("{name}/index.theme: erbt nicht von breeze und hicolor")) }
    da
}
fn alle(d: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<&String> { d.values().flatten().collect() }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let [w, ein, px, aus] = &a[..] && w == "png" { bild(&fs::read(ein).expect(ein), px.parse().expect("Punkte")).expect(ein).save_png(aus).expect(aus); return }
    let Some(bau) = a.first().map(PathBuf::from) else { eprintln!("symbole-pruefen <bau>"); std::process::exit(2) };
    let (aus, q) = (bau.join("quellen/grafik/aus/symbole"), bau.join("quellen")); let mut f: Vec<String> = vec![]; let zeit = std::time::Instant::now();

    // Namen und Farben
    let neu = thema(&aus, "suissetux", &mut f); let alt = thema(&aus, "suissetux-klassisch", &mut f); let da = alle(&neu);
    for n in alle(&alt).difference(&da) { f.push(format!("Kiesel: „{n}“ fehlt, Klassisch Modern hat es")) }
    for (o, namen) in &neu { if let Some(k) = o.strip_suffix("/48") { let klein = &neu[&format!("{k}/16")]; if klein != namen { f.push(format!("Kiesel {k}: nicht jedes Bild hat eine kleine und eine grosse Fassung: {:?}", klein.symmetric_difference(namen).take(5).collect::<Vec<_>>())) } } }
    let blau = thema(&aus, "suissetux-klassisch-blau", &mut f); if blau.values().any(|v| v.is_empty()) || blau.is_empty() { f.push("suissetux-klassisch-blau ist leer".into()) }
    let mut muster: Option<(String, BTreeMap<String, BTreeSet<String>>)> = None; let mut farben = 0;
    for w in Farbe::ALLE.map(|x| Wahl { satz: Satz::Kiesel, farbe: Some(x) }) {
        let n = w.thema(); if n == "suissetux" { farben += 1; continue }
        let d = thema(&aus, n, &mut f); farben += 1;
        for m in ["folder", "folder-open", "user-home", "user-desktop", "folder-documents", "folder-downloads", "folder-music", "folder-pictures", "folder-videos", "folder-remote", "inode-directory", "org.kde.dolphin"] { if !alle(&d).contains(&m.to_string()) { f.push(format!("{n}: „{m}“ fehlt")) } }
        for x in alle(&d).difference(&da) { f.push(format!("{n}: „{x}“ gibt es im Hauptthema nicht")) }
        match &muster { None => muster = Some((n.into(), d)), Some((m, e)) => if *e != d { f.push(format!("{n} hat andere Namen als {m}")) } }
    }
    // Was von der Ordnerfarbe abhängt, muss auch im kleinen Thema stehen: jeder blaue Ordner des Hauptthemas
    if let Some((m, d)) = &muster { for g in ["places/16", "places/48"] { for n in &neu[g] {
        let l = |t: &str| fs::read(aus.join(t).join(g).join(format!("{n}.svg"))).unwrap_or_default(); let grund = l("suissetux");
        let ordner = String::from_utf8_lossy(&grund).contains("#5EA9FA") && !["folder-blue"].contains(&n.as_str()); if ordner && !d[g].contains(n) { f.push(format!("{m}/{g}: „{n}“ bliebe blau")) }
    } } }
    // Eingebaute Bilder der eigenen Programme
    let mut eigene = 0;
    for g in ["dialoge", "einstellungen", "kalender", "rechner", "scanner", "schale", "systeminfo", "thema"] {
        let (x, y): (BTreeSet<_>, BTreeSet<_>) = (symbole::namen(Satz::Kiesel, g).collect(), symbole::namen(Satz::Klassisch, g).collect()); eigene += x.len();
        for n in y.symmetric_difference(&x) { f.push(format!("Programme: {g}/{n} gibt es nur in einem Satz")) }
    }
    // Die Pixelbilder müssen zur Zeichnung passen, sonst zeigen alte Programme und die Weboberfläche des Scanners ein altes Symbol
    for n in ["rechner/suicalc", "scanner/suiscanner"] {
        let o = q.join("symbole/bilder/kiesel"); let soll = fs::read(o.join(format!("{n}.svg"))).map_err(|e| e.to_string()).and_then(|t| bild(&t, 128)); let ist = Pixmap::load_png(o.join(format!("{n}-128.png")));
        if !matches!((soll, ist), (Ok(a), Ok(b)) if a.width() == b.width() && a.pixels().iter().zip(b.pixels()).all(|(x, y)| [x.red().abs_diff(y.red()), x.green().abs_diff(y.green()), x.blue().abs_diff(y.blue()), x.alpha().abs_diff(y.alpha())].iter().all(|d| *d <= 3))) { f.push(format!("{n}-128.png fehlt oder ist veraltet; werkzeug/symbole-erzeugen")) }
    }
    // Kein Programm darf Symbole fest von einem Satz haben. Ausgenommen: der Installer (vor der Anmeldung immer Kiesel), Logos und die Leisten-Zeichen
    let mut quell = vec![]; for o in ["schale", "dialoge", "einstellungen", "systeminfo", "software", "rechner", "scanner", "rahmen", "dolphin", "anmeldung"].map(|o| q.join(o)).into_iter().chain([bau.join("kalender/crates")]) { dateien(&o, &mut quell) }
    for p in quell.iter().filter(|p| p.extension().is_some_and(|e| ["rs", "cpp", "h", "qml"].contains(&e.to_str().unwrap_or_default())) && !p.components().any(|c| c.as_os_str() == "target")) {
        let t = fs::read_to_string(p).unwrap_or_default();
        for (i, z) in t.lines().enumerate() {
            let fest = (z.contains("include_bytes!") || z.contains("include_str!")) && z.contains("symbole/") && z.contains(".svg"); let pfad = z.contains("/usr/share/icons/suissetux/");
            if fest || pfad { f.push(format!("{}:{}: Symbol fest von einem Satz; statt dessen den Crate symbole fragen", p.strip_prefix(&bau).unwrap_or(p).display(), i + 1)) }
        }
        }
    // Jede Zeichnung einmal lesen, zeichnen und messen
    let mut v = vec![]; for o in [aus.clone(), q.join("symbole/bilder"), q.join("installer/oberflaeche/ui/bilder")] { dateien(&o, &mut v) }
    let v: Vec<PathBuf> = v.into_iter().filter(|p| p.extension().is_some_and(|e| e == "svg") && !p.is_symlink()).collect(); let (nr, fehler, messung) = (AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new((0usize, 0.0f32)));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(10) { s.spawn(|| while let Some(p) = v.get(nr.fetch_add(1, Ordering::Relaxed)) {
        let n = p.strip_prefix(&bau).unwrap_or(p).display().to_string(); let kaputt = |t: String| fehler.lock().unwrap().push(format!("{}: {t}", n.trim_start_matches("quellen/")));
        let Ok(t) = fs::read(p) else { kaputt("nicht lesbar".into()); continue }; let text = String::from_utf8_lossy(&t);
        let kiesel = n.contains("aus/symbole/suissetux") && !n.contains("klassisch") || n.contains("bilder/kiesel/") || n.contains("aus/symbole/hicolor");
        if kiesel { for w in ["clipPath", "clip-path", "<filter", "<mask", "<image", "<text", "<use", "href=", "font-family", "<style"] { if text.contains(w) && !(w == "<style" && n.contains("/actions/")) { kaputt(format!("enthält {w}")) } } }
        let zeichen = n.contains("/actions/"); if zeichen && !(text.contains("currentColor") && text.contains("ColorScheme-Text")) { kaputt("folgt der Schriftfarbe nicht".into()) }
        let b = match bild(&t, 0) { Ok(b) => b, Err(e) => { kaputt(format!("kaputt: {e}")); continue } };
        if !n.contains("installer/") && b.pixels().iter().filter(|q| q.alpha() > 50).count() < 60 { kaputt("zeigt nichts".into()); continue }
        // Stösst eine Form an den Bildrand, ist sie dort abgeschnitten
        let (w, h) = (b.width() as usize, b.height() as usize); let voll = |i: usize| b.pixels()[i].alpha() > 200; let rand = [(0..w).filter(|x| voll(*x)).count(), (0..w).filter(|x| voll((h - 1) * w + x)).count(), (0..h).filter(|y| voll(y * w)).count(), (0..h).filter(|y| voll(y * w + w - 1)).count()];
        if kiesel && rand.iter().any(|r| *r > 3) { kaputt(format!("am Bildrand abgeschnitten (oben, unten, links, rechts: {rand:?})")) }
        // Das Startlogo und die Logos anderer sind nicht von uns gezeichnet; Zeichen der Leisten färbt das Programm passend zum Grund
        if kiesel && !zeichen && !text.contains("SuisseTux-Logo") && !["start.svg"].iter().any(|x| n.ends_with(x)) && !n.contains("start-here") && !n.ends_with("/suissetux.svg") {
            // Das Startlogo für dunkle Leisten steht nie auf Hell
            for (g, c) in GRUENDE { if n.ends_with("start-dunkel.svg") && hell(c) { continue } let w = schwach(&b, c); let mut m = messung.lock().unwrap(); m.0 += 1; m.1 = m.1.max(w); drop(m); if w > AUSNAHMEN { kaputt(format!("Kante auf {g} an {:.0} % der Stellen unter 3 zu 1", w * 100.0)) } }
        }
    }); });
    let mut k = fehler.into_inner().unwrap(); k.sort(); f.extend(k); let (messungen, schlimmste) = messung.into_inner().unwrap();
    if !f.is_empty() { for x in &f { eprintln!("{x}") } eprintln!("Symbole: {} Fehler", f.len()); std::process::exit(1) }
    println!("Symbole in Ordnung: {} Namen, {farben} Ordnerfarben, {} Zeichnungen gelesen, {eigene} eingebaute Bilder je Satz, {messungen} Kanten gemessen (höchstens {:.1} % des Randes unter 3 zu 1), {:.1} s", da.len(), v.len(), schlimmste * 100.0, zeit.elapsed().as_secs_f32());
}
