// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bilder: Symbole und Bildschirmfotos. Fremde Dateien werden nur in festen Grenzen gelesen.
use crate::zeichen;
use iced::widget::image::Handle;
use kern::katalog::App;
use std::{collections::HashMap, io::Read, path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex}, time::Duration};

const MAX_DATEI: u64 = 10 << 20;

/// Pixel eines Bildes; grösser als `max` wird verkleinert
pub fn lesen(b: &[u8], max: u32) -> Option<image::RgbaImage> {
    if b.len() as u64 > MAX_DATEI { return None }
    let mut l = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    let mut g = image::Limits::default();
    (g.max_image_width, g.max_image_height, g.max_alloc) = (Some(8000), Some(8000), Some(160 << 20));
    l.limits(g);
    let i = l.decode().ok()?;
    let i = if i.width().max(i.height()) > max { i.resize(max, max, image::imageops::FilterType::Triangle) } else { i };
    Some(i.into_rgba8())
}
/// Symbol aus einer heruntergeladenen Datei
pub fn aus_datei(b: &[u8]) -> Option<Handle> { lesen(b, 128).map(griff).or_else(|| svg(std::str::from_utf8(b).ok()?, 128, 128)) }
/// Logo einer App bei Flathub, solange der Katalog noch nicht da ist
pub fn flathub(kennung: &str) -> Option<Handle> { kern::namen::flatpak(kennung).then(|| holen(&format!("https://dl.flathub.org/repo/appstream/x86_64/icons/128x128/{kennung}.png"), 128)).flatten() }
/// Punkte eines Symbols für die Mitteilung; Mitteilungen brauchen kein grosses Bild
pub fn rgba(h: &Handle) -> Option<crate::mitteilung::Bild> { match h { Handle::Rgba { width, height, pixels, .. } if *width <= 512 && *height <= 512 => Some((*width, *height, pixels.to_vec())), _ => None } }
fn griff(i: image::RgbaImage) -> Handle { Handle::from_rgba(i.width(), i.height(), i.into_raw()) }

/// SVG in ein Quadrat bzw. in `b` × `h` zeichnen. Verweise auf andere Dateien werden nicht verfolgt.
pub fn svg(t: &str, b: u32, h: u32) -> Option<Handle> {
    if t.len() as u64 > MAX_DATEI { return None }
    let r = resvg::usvg::Resolvers { image_href: resvg::usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) } };
    let baum = resvg::usvg::Tree::from_str(t, &resvg::usvg::Options::default(), &r).ok()?;
    let g = baum.size();
    let s = (b as f32 / g.width()).min(h as f32 / g.height());
    let mut p = resvg::tiny_skia::Pixmap::new(b, h)?;
    let v = resvg::tiny_skia::Transform::from_translate((b as f32 - g.width() * s) / 2.0, (h as f32 - g.height() * s) / 2.0).pre_scale(s, s);
    resvg::render(&baum, v, &mut p.as_mut());
    let roh: Vec<u8> = p.pixels().iter().flat_map(|x| { let c = x.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Some(Handle::from_rgba(b, h, roh))
}
fn datei(p: &Path, px: u32) -> Option<Handle> {
    let mut b = Vec::new();
    std::fs::File::open(p).ok()?.take(MAX_DATEI + 1).read_to_end(&mut b).ok()?;
    if p.extension().is_some_and(|e| e == "svg") { return svg(std::str::from_utf8(&b).ok()?, px, px) }
    lesen(&b, px).map(griff)
}

/// Bildpunkte je Punkt für gezeichnete Symbole in Hundertsteln: doppelt für scharfe Bildschirme, dazu die Textgrösse
static MASS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(200);
pub fn mass(text: f32) { MASS.store((text.max(1.0) * 200.0) as u32, std::sync::atomic::Ordering::Relaxed) }
fn punkte(px: u32) -> u32 { px * MASS.load(std::sync::atomic::Ordering::Relaxed) / 100 }
/// Kleine Zeichen der Oberfläche, einmal gezeichnet
type Schluessel = (usize, u32, u32, Option<symbole::Wahl>);
static ZEICHEN: LazyLock<Mutex<HashMap<Schluessel, Handle>>> = LazyLock::new(Default::default);
pub fn linie(pfad: &'static str, farbe: u32, px: u32, dicke: f32) -> Handle {
    let k = (pfad.as_ptr() as usize, farbe, punkte(px) * 100 + (dicke * 10.0) as u32, None);
    ZEICHEN.lock().unwrap_or_else(|e| e.into_inner()).entry(k).or_insert_with(|| svg(&zeichen::linie(pfad, farbe, dicke), punkte(px), punkte(px)).unwrap_or_else(|| Handle::from_rgba(1, 1, vec![0; 4]))).clone()
}
pub fn eigenes(id: &'static str, px: u32) -> Handle {
    ZEICHEN.lock().unwrap_or_else(|e| e.into_inner()).entry((id.as_ptr() as usize, 0, punkte(px), Some(symbole::wahl()))).or_insert_with(|| zeichen::eigenes(id).and_then(|s| svg(s, punkte(px), punkte(px))).unwrap_or_else(|| Handle::from_rgba(1, 1, vec![0; 4]))).clone()
}
pub fn empfehlung(i: usize, schmal: bool) -> (u32, Handle) {
    use kern::auswahl::EMPFEHLUNGEN as E; static B: [std::sync::OnceLock<(u32, Handle)>; 2 * E.len()] = [const { std::sync::OnceLock::new() }; 2 * E.len()]; let i = i % E.len();
    B[2 * i + usize::from(schmal)].get_or_init(|| { let (g, s) = zeichen::empfehlung(E[i].id, schmal); (g, svg(&s, if schmal { 600 } else { 1040 }, 420).unwrap_or_else(|| Handle::from_rgba(1, 1, vec![0; 4]))) }).clone()
}

/// Nur einfache Namen, damit aus einem Paket kein Pfad entsteht
fn name_ok(n: &str) -> bool { !n.is_empty() && !n.starts_with('.') && n.chars().all(|c| c.is_alphanumeric() || "-_.+".contains(c)) }
const ICONS: &str = "/usr/share/icons";
fn im_thema(n: &str) -> Option<PathBuf> {
    if n.starts_with("/usr/share/") && !n.contains("..") { return Some(PathBuf::from(n)).filter(|p| p.is_file()) }
    if !name_ok(n) { return None }
    if let Some(p) = symbole::wahl().programm(Path::new(ICONS), n) { return Some(p) }
    let mut v = vec![format!("/usr/share/icons/hicolor/scalable/apps/{n}.svg"), format!("/var/lib/flatpak/exports/share/icons/hicolor/scalable/apps/{n}.svg")];
    for g in ["256x256", "128x128", "512x512", "96x96", "64x64", "48x48"] { v.push(format!("/usr/share/icons/hicolor/{g}/apps/{n}.png")); v.push(format!("/var/lib/flatpak/exports/share/icons/hicolor/{g}/apps/{n}.png")) }
    v.push(format!("/usr/share/icons/breeze/apps/48/{n}.svg"));
    v.push(format!("/usr/share/pixmaps/{n}.png"));
    v.push(format!("/usr/share/pixmaps/{n}.svg"));
    v.into_iter().map(PathBuf::from).find(|p| p.is_file())
}
/// Logo aus einer Startdatei
pub fn aus_starter(e: &kern::desktop::Eintrag, px: u32) -> Option<Handle> {
    zeichen::eigenes(&e.kennung).and_then(|s| svg(s, px, px)).or_else(|| im_thema(&e.symbol).and_then(|p| datei(&p, px))).or_else(|| {
        // Eigene Starter und Spiele legen ihr Bild in den persönlichen Ordner
        let heim = PathBuf::from(std::env::var_os("HOME")?);
        if e.symbol.starts_with('/') { return Some(PathBuf::from(&e.symbol)).filter(|p| p.starts_with(&heim) && !e.symbol.contains("..")).and_then(|p| datei(&p, px)) }
        name_ok(&e.symbol).then(|| ["256x256", "128x128", "96x96", "64x64", "48x48", "32x32"].iter().find_map(|g| datei(&heim.join(format!(".local/share/icons/hicolor/{g}/apps/{}.png", e.symbol)), px))).flatten()
    })
}
/// Reihenfolge: Zeichnung des Desktops, Katalog, installiertes Symbol. Ohne Bild zeigt die Ansicht einen Buchstaben.
pub fn symbol(a: &App, px: u32) -> Option<Handle> {
    if let Some(h) = zeichen::eigenes(&a.id).and_then(|s| svg(s, px, px)) { return Some(h) }
    let thema = std::iter::once(a.symbol.as_str()).chain(a.angebote.iter().map(|x| x.start.as_str())).chain(a.angebote.iter().map(|x| x.paket.as_str()));
    let suisse = thema.clone().filter(|n| name_ok(n)).find_map(|n| symbole::wahl().programm(Path::new(ICONS), n));
    suisse.into_iter().chain(a.angebote.iter().filter_map(|x| x.bild.clone())).chain(thema.filter_map(im_thema)).find_map(|p| datei(&p, px)).or_else(|| ersatz(&a.id).and_then(|s| svg(s, px, px)))
}
/// Neutrales Zeichen, solange das Original-Logo nicht zu haben ist. Fremde Logos liegen nie im Programm selbst, sie kommen aus dem Paket des Herstellers oder aus dem Katalog
fn ersatz(id: &str) -> Option<&'static str> {
    let name = match id { "firefox" => "web", "thunderbird" => "mail", kern::auswahl::CLAUDE_ID => "k-technik", _ => return None };
    std::str::from_utf8(symbole::bild("schale", name)).ok()
}

/// Bildschirmfotos nur von den Servern der beiden Kataloge, ohne Umleitung anderswohin
fn erlaubt(a: &str) -> bool { ["https://appstream.debian.org/", "https://dl.flathub.org/"].iter().any(|s| a.starts_with(s)) }
pub fn holen(a: &str, max: u32) -> Option<Handle> {
    static NETZ: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().https_only(true).max_redirects(0).user_agent("suisoftware").timeout_global(Some(Duration::from_secs(20))).build().into());
    if !erlaubt(a) { return None }
    let mut r = NETZ.get(a).call().ok()?;
    let b = r.body_mut().with_config().limit(MAX_DATEI).read_to_vec().ok()?;
    lesen(&b, max).map(griff)
}

pub type Satz = Vec<(String, u32, Option<Handle>)>;
/// Mehrere Symbole auf einmal, auf vier Fäden verteilt
pub fn symbole(v: Vec<(Arc<App>, u32)>) -> Satz {
    let n = v.len().div_ceil(4).max(1);
    std::thread::scope(|s| {
        let f: Vec<_> = v.chunks(n).map(|t| s.spawn(move || t.iter().map(|(a, px)| (a.id.clone(), *px, symbol(a, *px))).collect::<Vec<_>>())).collect();
        f.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grenzen() {
        assert!(!name_ok("../x") && !name_ok("a/b") && name_ok("org.kde.krita"));
        assert!(!erlaubt("https://dl.flathub.org.evil.ch/x") && !erlaubt("http://dl.flathub.org/x") && erlaubt("https://dl.flathub.org/media/x.png"));
        assert!(lesen(b"kein Bild", 64).is_none());
        assert!(svg("<svg", 10, 10).is_none());
    }
    /// Welche Apps haben auf diesem Rechner kein Logo? SUI_LOGOS=1
    #[test]
    fn logos_im_katalog() {
        if std::env::var_os("SUI_LOGOS").is_none() { return }
        let k = kern::katalog::laden("de", None);
        let v: Vec<_> = k.apps.iter().map(|a| (Arc::new(a.clone()), 96)).collect();
        let n = v.len();
        let ohne: Vec<String> = symbole(v).into_iter().filter(|x| x.2.is_none()).map(|x| x.0).collect();
        println!("LOGOS {n} Apps, {} ohne", ohne.len());
        for a in k.apps.iter().filter(|a| ohne.contains(&a.id)) { println!("OHNE {} | {} | {:?}", a.id, a.name, a.angebote.iter().map(|x| (x.format, x.paket.as_str(), x.bild.as_ref())).collect::<Vec<_>>()) }
    }
    #[test]
    fn alle_eigenen_bilder_gehen() {
        for id in ["org.suissetux.suicalendar", "suiscanner", "suisoftware", "suieinstellungen", "firmware", "kernel", "grafik", "teile", "flatpak", "k-suissetux", "k-extras", "suissetux"] { assert!(zeichen::eigenes(id).and_then(|s| svg(s, 32, 32)).is_some(), "{id}") }
        for id in [kern::auswahl::CLAUDE_ID, "firefox", "thunderbird"] { assert!(symbol(&App { id: id.into(), ..Default::default() }, 96).is_some()) }
        for b in kern::katalog::Bereich::ALLE { assert!(zeichen::eigenes(zeichen::bereich(b)).and_then(|s| svg(s, 32, 32)).is_some()) }
        for e in kern::auswahl::EMPFEHLUNGEN { for schmal in [false, true] { assert!(svg(&zeichen::empfehlung(e.id, schmal).1, 520, 210).is_some(), "{}", e.id) } }
    }
}
