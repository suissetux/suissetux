// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbole: eigene Bilder aus `quellen/symbole` im gewählten Satz, sonst aus dem Symbolthema (freedesktop.org Icon Theme). Fehlt dort eines der wichtigen, springt ein eingebautes ein.
use std::{collections::HashMap, path::{Path, PathBuf}};
use tiny_skia::{Pixmap, Transform};

pub fn eingebaut() -> impl Iterator<Item = &'static str> { ::symbole::namen(::symbole::Satz::Kiesel, "schale") }

struct Ordner { pfad: String, min: u32, max: u32, groesse: u32 }
struct Thema { wurzeln: Vec<PathBuf>, ordner: Vec<Ordner> }
pub(crate) struct Themen { themen: Vec<Thema>, bilder: Vec<PathBuf> }

fn wurzeln() -> Vec<PathBuf> {
    let heim = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut v = vec![heim.join(".local/share"), heim.join(".local/share/flatpak/exports/share")];
    v.extend(std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into()).split(':').map(PathBuf::from));
    v.push("/var/lib/flatpak/exports/share".into()); v
}
impl Thema {
    fn lesen(name: &str) -> Option<(Self, Vec<String>)> {
        let wurzeln: Vec<_> = wurzeln().into_iter().map(|w| w.join("icons").join(name)).filter(|w| w.is_dir()).collect();
        let text = wurzeln.iter().find_map(|w| std::fs::read_to_string(w.join("index.theme")).ok())?;
        let mut g: HashMap<&str, HashMap<&str, &str>> = HashMap::new(); let mut k = "";
        for z in text.lines().map(str::trim) { if let Some(n) = z.strip_prefix('[').and_then(|n| n.strip_suffix(']')) { k = n } else if let Some((a, b)) = z.split_once('=') { g.entry(k).or_default().insert(a.trim(), b.trim()); } }
        let kopf = g.get("Icon Theme")?;
        let liste = |s: &str| kopf.get(s).map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
        let ordner = liste("Directories").into_iter().chain(liste("ScaledDirectories")).filter_map(|p| {
            let o = g.get(p.as_str())?; let z = |s: &str| o.get(s).and_then(|v| v.parse::<u32>().ok());
            let groesse = z("Size")? * z("Scale").unwrap_or(1);
            let (min, max) = match *o.get("Type").unwrap_or(&"Threshold") { "Scalable" => (z("MinSize").unwrap_or(groesse), z("MaxSize").unwrap_or(groesse)), "Fixed" => (groesse, groesse), _ => { let t = z("Threshold").unwrap_or(2); (groesse.saturating_sub(t), groesse + t) } };
            Some(Ordner { pfad: p, min, max, groesse })
        }).collect();
        Some((Self { wurzeln, ordner }, liste("Inherits")))
    }
    fn suchen(&self, name: &str, px: u32) -> Option<PathBuf> {
        let mut o: Vec<&Ordner> = self.ordner.iter().collect();
        // Passende Grösse zuerst, dann grössere (verkleinern ist besser als vergrössern)
        o.sort_by_key(|o| if px >= o.min && px <= o.max { 0 } else if o.groesse > px { 1 + o.groesse - px } else { 1000 + px - o.groesse });
        for o in o { for w in &self.wurzeln { for e in ["svg", "png"] { let p = w.join(&o.pfad).join(format!("{name}.{e}")); if p.is_file() { return Some(p) } } } }
        None
    }
}
impl Themen {
    pub fn neu(dunkel: bool) -> Self {
        let (mut themen, mut da) = (vec![], vec![]);
        // Der gewählte Satz zuerst; Breeze nach Helligkeit, damit einfarbige Symbole lesbar bleiben
        let mut offen: Vec<String> = ::symbole::wahl().themen().into_iter().chain([if dunkel { "breeze-dark" } else { "breeze" }, "breeze", "hicolor", "Adwaita"]).map(String::from).collect();
        while !offen.is_empty() { let n = offen.remove(0); if da.contains(&n) { continue } if let Some((t, _)) = Thema::lesen(&n) { themen.push(t) } da.push(n); }
        Self { themen, bilder: wurzeln().into_iter().map(|w| w.join("pixmaps")).filter(|p| p.is_dir()).collect() }
    }
    fn pfad(&self, name: &str, px: u32) -> Option<PathBuf> {
        if name.starts_with('/') { return Some(name.into()).filter(|p: &PathBuf| p.is_file()) }
        // Manche .desktop-Dateien nennen die Endung mit
        let kurz = [".svg", ".png", ".xpm"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name);
        if kurz.is_empty() || kurz.contains('/') { return None }
        self.themen.iter().find_map(|t| t.suchen(kurz, px))
            .or_else(|| self.bilder.iter().flat_map(|o| ["svg", "png"].map(|e| o.join(format!("{kurz}.{e}")))).find(|p| p.is_file()))
            .or_else(|| kurz.strip_suffix("-symbolic").and_then(|k| self.pfad(k, px)))
    }
    pub fn laden(&self, name: &str, px: u32, farbe: Option<String>) -> Option<Pixmap> {
        if let Some(r) = name.strip_prefix("strich:") {
            let (dicke, d) = r.split_once(':')?;
            return svg(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="{}" stroke-width="{dicke}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#, farbe?), px);
        }
        if let Some(n) = name.strip_prefix(':') { return baum(crate::svg_baum(::symbole::wahl().suchen("schale", n)?)?, px) }
        self.pfad(name, px).and_then(|p| datei(&p, px)).or_else(|| baum(crate::svg_baum(::symbole::wahl().rueckfall(name)?)?, px))
    }
}
fn datei(p: &Path, px: u32) -> Option<Pixmap> {
    // Der Pfad kann von einer fremden App stammen: nur gewöhnliche Dateien, nie an einer Leitung hängen, nie mehr lesen als erlaubt
    use std::{io::Read, os::unix::fs::OpenOptionsExt}; const NONBLOCK: i32 = 0o4000; const MAX: u64 = 16 << 20;
    let f = std::fs::OpenOptions::new().read(true).custom_flags(NONBLOCK).open(p).ok()?; if !f.metadata().ok()?.is_file() { return None }
    let mut v = vec![]; f.take(MAX + 1).read_to_end(&mut v).ok()?; if v.len() as u64 > MAX { return None }
    if v.starts_with(b"\x89PNG") || v.starts_with(b"\xff\xd8") || v.starts_with(b"RIFF") {
        let mut l = image::ImageReader::new(std::io::Cursor::new(&v)).with_guessed_format().ok()?; let mut g = image::Limits::default(); g.max_alloc = Some(400 << 20); g.max_image_width = Some(20_000); g.max_image_height = Some(20_000); l.limits(g); let i = l.decode().ok()?;
        let i = if i.width() == px && i.height() == px { i } else if i.width().max(i.height()) > px { i.resize(px, px, image::imageops::FilterType::Lanczos3) } else { i.resize(px, px, image::imageops::FilterType::CatmullRom) }.to_rgba8();
        let (b, h) = i.dimensions(); return crate::rgba(i.into_raw(), b, h);
    }
    baum(crate::svg_baum(&v)?, px)
}
/// Grösstes PNG aus dem Bild, das KWin zu einem Fenster schickt (QIcon als QDataStream: Kopf, dann je Grösse ein PNG), auf `px` verkleinert
pub fn fensterbild(v: &[u8], px: u32) -> Option<Pixmap> {
    const KOPF: &[u8] = b"\x89PNG\r\n\x1a\n"; let mut best: Option<(u32, &[u8])> = None; let mut i = 0;
    while let Some(p) = v[i..].windows(KOPF.len()).position(|w| w == KOPF).map(|p| i + p) {
        let zahl = |a: usize| v.get(a..a + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])); let breit = zahl(p + 16).unwrap_or(0); let mut e = p + 8;
        // Von Stück zu Stück bis IEND
        let ende = loop { let Some(l) = zahl(e) else { break None }; let art = v.get(e + 4..e + 8); let Some(n) = e.checked_add(l as usize + 12).filter(|n| *n <= v.len()) else { break None }; if art == Some(b"IEND") { break Some(n) } e = n };
        let Some(n) = ende else { break }; if best.is_none_or(|b| breit > b.0) { best = Some((breit, &v[p..n])) } i = n
    }
    let mut l = image::ImageReader::with_format(std::io::Cursor::new(best?.1), image::ImageFormat::Png); let mut g = image::Limits::default(); g.max_alloc = Some(64 << 20); g.max_image_width = Some(2048); g.max_image_height = Some(2048); l.limits(g); let b = l.decode().ok()?;
    let b = if b.width().max(b.height()) > px { b.resize(px, px, image::imageops::FilterType::Lanczos3) } else { b }.to_rgba8(); let (w, h) = b.dimensions(); crate::rgba(b.into_raw(), w, h)
}
fn svg(t: &str, px: u32) -> Option<Pixmap> { baum(crate::svg_baum(t.as_bytes())?, px) }
fn baum(t: resvg::usvg::Tree, px: u32) -> Option<Pixmap> {
    let g = t.size(); let m = px as f32 / g.width().max(g.height());
    let mut p = Pixmap::new(((g.width() * m).round() as u32).max(1), ((g.height() * m).round() as u32).max(1))?;
    resvg::render(&t, Transform::from_scale(m, m), &mut p.as_mut()); Some(p)
}
#[cfg(test)]
mod fremde_symbole {
    use super::*;
    /// Fremde Symbole (Mitteilung, Infobereich) dürfen den Speicher nicht füllen: keine anderen Dateien, keine sich vervielfachenden Bausteine, keine riesigen Flächen
    #[test] fn praepariertes_svg_schadet_nicht() {
        let los = std::time::Instant::now(); let kopf = r#"xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;
        for ziel in ["/dev/zero", "file:///dev/zero", "/etc/passwd", "../../../../dev/zero"] {
            let b = crate::svg_baum(format!(r#"<svg {kopf} viewBox="0 0 9 9"><image href="{ziel}" width="9" height="9"/><image xlink:href="{ziel}" width="9" height="9"/></svg>"#).as_bytes()).expect("Der Rest des Bildes geht weiter"); assert!(!b.root().has_children(), "{ziel}");
        }
        let mut dtd = String::from("<!DOCTYPE svg [<!ENTITY a0 \"ha\">"); for i in 1..30 { dtd += &format!("<!ENTITY a{i} \"{}\">", format!("&a{};", i - 1).repeat(10)) }
        let _ = crate::svg_baum(format!("{dtd}]><svg {kopf}><text>&a29;</text></svg>").as_bytes());
        for gross in ["1e9", "1e30"] { if let Some(p) = svg(&format!(r#"<svg {kopf} width="{gross}" height="{gross}"><rect width="{gross}" height="{gross}"/></svg>"#), 48) { assert!(p.width() <= 48 && p.height() <= 48) } }
        assert!(los.elapsed().as_secs() < 5, "{:?}", los.elapsed());
    }
    #[test] fn ohne_symbolthema_keine_luecke() {
        let t = Themen { themen: vec![], bilder: vec![] }; for n in ["folder", "folder-music", "user-trash-full", "text-plain", "application-zip", "drive-harddisk", "dialog-warning", "user-trash-symbolic"] { for px in [16, 48] { assert!(t.laden(n, px, None).is_some_and(|b| b.pixels().iter().any(|p| p.alpha() > 200)), "{n}") } }
        assert!(t.laden("firefox", 48, None).is_none()); assert!(t.laden(":gibt-es-nicht", 48, None).is_none());
    }
    #[test] fn laden_nichts_nach() {
        let o = std::env::temp_dir().join(format!("malen-svg-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).save(o.join("rot.png")).unwrap(); let farbe = |p: &Path| datei(p, 16).unwrap().pixel(8, 8).unwrap().alpha();
        let s = |h: &str| { let p = o.join("a.svg"); std::fs::write(&p, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><image width="4" height="4" href="{h}"/></svg>"#)).unwrap(); p };
        for h in [o.join("rot.png").to_str().unwrap(), "/dev/zero"] { assert_eq!(farbe(&s(h)), 0, "{h}") }
        // Eingebettete Bilder und einfache Formen gehen weiter
        assert_eq!(farbe(&s("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==")), 255);
        let p = o.join("b.svg"); std::fs::write(&p, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><rect width="4" height="4" fill="#00f"/></svg>"##).unwrap(); assert_eq!(farbe(&p), 255);
        assert!(datei(Path::new("/dev/zero"), 16).is_none()); assert!(datei(&o, 16).is_none()); std::fs::remove_dir_all(o).unwrap();
    }
}
