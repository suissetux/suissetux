// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hintergrundbilder des Systems (`/usr/share/wallpapers`) und kleine Vorschaubilder davon
use crate::daten::Hintergrund;
use iced::widget::image::Handle;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{LazyLock, Mutex}, time::SystemTime};
pub const ORDNER: &str = "/usr/share/wallpapers";
/// Doppelt so gross wie eine Kachel, damit es auch bei 200 % scharf bleibt
const GROSS: (u32, u32) = (448, 252);

/// Bild mit den meisten Punkten; der Dateiname nennt die Grösse, z. B. `3840x2160.jpg`
fn groesstes(o: &Path) -> Option<PathBuf> {
    let flaeche = |p: &Path| p.file_stem().and_then(|n| n.to_str()).and_then(|n| n.split_once('x')).and_then(|(b, h)| Some(b.parse::<u64>().ok()? * h.parse::<u64>().ok()?)).unwrap_or(0);
    std::fs::read_dir(o).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_lowercase().as_str()))).max_by_key(|p| (flaeche(p), p.clone()))
}
/// Alle Pakete: zuerst der Standard, dann nach Namen in der eingestellten Sprache geordnet
pub fn sammeln(ordner: &Path, sprache: &str) -> Vec<Hintergrund> {
    let mut v: Vec<Hintergrund> = std::fs::read_dir(ordner).into_iter().flatten().flatten().filter_map(|e| {
        let o = e.path(); let hell = groesstes(&o.join("contents/images"))?; let dunkel = groesstes(&o.join("contents/images_dark")); let j: serde_json::Value = std::fs::read_to_string(o.join("metadata.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(); let k = &j["KPlugin"];
        let name = k[format!("Name[{sprache}]")].as_str().or(k["Name"].as_str()).filter(|n| !n.trim().is_empty()).map_or_else(|| e.file_name().to_string_lossy().into_owned(), |n| n.trim().to_string()); let klein = |n: &str| Some(o.join("contents").join(n)).filter(|p| p.is_file()); let w = |p: PathBuf| p.to_string_lossy().into_owned();
        Some(Hintergrund { name, hell: w(hell), dunkel: dunkel.map(w).unwrap_or_default(), klein: klein("screenshot.jpg").map(w), klein_dunkel: klein("screenshot_dark.jpg").map(w) })
    }).collect();
    let standard = Path::new(kern::hintergrund::STANDARD[0]).components().nth(4).map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
    v.sort_by_key(|h| (!h.hell.contains(&format!("/{standard}/")), h.name.to_lowercase(), h.hell.clone())); v
}
/// Rundet die oberen Ecken gleich im Bild, denn ohne Grafikkarte kann iced Bilder nicht runden
fn oben_rund(mut b: image::RgbaImage) -> image::RgbaImage {
    const R: u32 = 26; let r = R as f32; let breit = b.width();
    for y in 0..R { for x in 0..R { let (dx, dy) = (r - x as f32 - 0.5, r - y as f32 - 0.5); let a = ((r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) * 255.0) as u8; for x in [x, breit - 1 - x] { let p = b.get_pixel_mut(x, y); p.0[3] = p.0[3].min(a) } } } b
}
type Merker = HashMap<String, (Option<SystemTime>, Handle)>;
static MERKER: LazyLock<Mutex<Merker>> = LazyLock::new(Default::default);
/// Verkleinert und gemerkt: Jede Datei wird nur einmal gelesen, solange sie sich nicht ändert. Braucht Zeit, darum nie im Hauptfaden
pub fn vorschau(p: &str) -> Option<Handle> {
    let zeit = std::fs::metadata(p).ok().and_then(|m| m.modified().ok()); let merker = || MERKER.lock().unwrap_or_else(|e| e.into_inner()); if let Some((z, h)) = merker().get(p) && *z == zeit { return Some(h.clone()) }
    let b = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.resize_to_fill(GROSS.0, GROSS.1, image::imageops::FilterType::Triangle).into_rgba8(); let b = oben_rund(b); let h = Handle::from_rgba(b.width(), b.height(), b.into_raw()); merker().insert(p.into(), (zeit, h.clone())); Some(h)
}
#[cfg(test)]
mod tests { use super::*;
    /// Mit den Bildern, die der Desktop mitbringt
    #[test] fn pakete_mit_namen() {
        let o = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/hintergrund")); let v = sammeln(o, "de"); assert!(v.len() >= 6 && v[0].name == "SuisseTux Berge", "{v:?}"); assert!(v[0].hell.ends_with("SuisseTux-Berge/contents/images/5120x2880.jpg")); let g = v.iter().find(|h| h.hell.contains("SuisseTUX-Schleife/")).unwrap(); assert_eq!(g.name, "SuisseTux Schleife"); assert!(g.dunkel.contains("images_dark/") && g.klein.is_some()); assert!(g.vorschau(true).ends_with("screenshot_dark.jpg") && v.iter().filter(|h| !h.dunkel.is_empty() && h.klein.is_some()).all(|h| h.klein_dunkel.is_some()), "kleine Bilder für dunkel fehlen");
        assert_eq!(sammeln(o, "fr").iter().find(|h| h.hell == g.hell).unwrap().name, "SuisseTux Ruban"); let k = g.klein.as_ref().unwrap(); let (a, b) = (vorschau(k).unwrap(), vorschau(k).unwrap()); assert_eq!(a.id(), b.id(), "nur einmal gelesen"); assert!(vorschau("/gibt/es/nicht").is_none() && sammeln(Path::new("/gibt/es/nicht"), "de").is_empty());
    } }
