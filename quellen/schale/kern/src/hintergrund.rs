// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hintergrundbilder: Standard ab Werk und das passende Bild eines Pakets für jeden Bildschirm
use std::path::{Path, PathBuf};
/// SuisseTux-Berge, hell und dunkel (neue Identität, 1.1.2027). Fehlt die Datei, zeichnet der Desktop seine Berge selbst.
pub const STANDARD: [&str; 2] = ["/usr/share/wallpapers/SuisseTux-Berge/contents/images/5120x2880.jpg", "/usr/share/wallpapers/SuisseTux-Berge/contents/images_dark/5120x2880.jpg"];
/// Frühere Bergbilder gibt es nicht mehr. Wer eines davon eingestellt hatte, bekommt das neue Standardbild; eigene Bilder bleiben unberührt, auch wenn ihr Laufwerk gerade fehlt.
pub fn nachgefuehrt(hell: &mut String, dunkel: &mut String) {
    for (p, neu) in [(hell, STANDARD[0]), (dunkel, STANDARD[1])] { if p.starts_with("/usr/share/wallpapers/SuisseTUX") && !Path::new(p.as_str()).exists() { *p = neu.into() } }
}
/// Bilder zu einem Design, hell und dunkel. `None`, wenn das Paket mit den Bildern fehlt: Dann bleibt das bisherige Bild.
pub fn zum_design(id: &str) -> Option<[String; 2]> { zum_design_aus(Path::new("/usr/share/wallpapers"), id) }
/// Hat jemand dieses Bild selbst ausgesucht? Mitgelieferte und die gezeichneten Berge (leer) zählen nicht
pub fn eigenes(p: &str) -> bool { !p.is_empty() && !p.starts_with("/usr/share/wallpapers/") }
/// Was im Dunkeln wirklich zu sehen ist: Ohne zweites Bild gilt das helle auch dort
pub fn im_dunkeln<'a>(hell: &'a str, dunkel: &'a str) -> &'a str { if dunkel.is_empty() { hell } else { dunkel } }
/// Bilder nach einem Wechsel des Designs: Nur mitgelieferte wechseln mit, ein eigenes bleibt immer. `None`: nichts zu ändern
pub fn beim_wechsel(hell: &str, dunkel: &str, id: &str) -> Option<[String; 2]> { zum_design(id).map(|neu| behalten(hell, dunkel, neu)) }
fn behalten(hell: &str, dunkel: &str, [h, d]: [String; 2]) -> [String; 2] { let k = im_dunkeln(hell, dunkel); [if eigenes(hell) { hell.into() } else { h }, if eigenes(k) { k.into() } else { d }] }
/// Wofür ein ausgesuchtes Bild gilt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ziel { #[default] Beide, Hell, Dunkel }
/// Setzt das Bild `h`/`d` (`d` leer = dasselbe) nur dort ein, wo es gelten soll; das andere bleibt, wie man es heute sieht
pub fn einsetzen(ziel: Ziel, jetzt: [&str; 2], h: &str, d: &str) -> [String; 2] {
    let k = im_dunkeln(jetzt[0], jetzt[1]);
    match ziel { Ziel::Beide => [h.into(), d.into()], Ziel::Hell => [h.into(), if k.is_empty() { STANDARD[1] } else { k }.into()], Ziel::Dunkel => [jetzt[0].into(), im_dunkeln(h, d).into()] }
}
fn zum_design_aus(ordner: &Path, id: &str) -> Option<[String; 2]> { let d = designs::finden(id); let Some(b) = [false, true].map(|x| d.bild(ordner, x)).into_iter().collect::<Option<Vec<_>>>() else { return Some(STANDARD.map(String::from)) }; b.iter().all(|p| Path::new(p).is_file()).then(|| [b[0].clone(), b[1].clone()]) }
/// Kleine Vorschau zum Design, hell und dunkel, für die Kacheln in den Einstellungen
pub fn klein(ordner: &Path, id: &str) -> [String; 2] {
    let d = designs::finden(id); let o = if d.grund() { Path::new(STANDARD[0]).components().nth(4).map(|c| ordner.join(c)).unwrap_or_default() } else { ordner.join(d.paket()) };
    ["screenshot.jpg", "screenshot_dark.jpg"].map(|n| o.join("contents").join(n).to_string_lossy().into_owned())
}

fn masse(p: &Path) -> Option<(u32, u32)> { let (b, h) = p.file_stem()?.to_str()?.split_once('x')?; Some((b.parse().ok().filter(|b| *b > 0)?, h.parse().ok().filter(|h| *h > 0)?)) }
/// Bildpakete enthalten dasselbe Motiv in mehreren Grössen (`contents/images/5120x2160.jpg`). Zuerst zählt das Seitenverhältnis, damit möglichst nichts
/// abgeschnitten wird, dann das kleinste Bild, das den Schirm füllt. Jedes andere Bild bleibt, wie es ist.
pub fn passend(datei: &Path, b: u32, h: u32) -> PathBuf {
    let paket = datei.parent().filter(|o| o.file_name().is_some_and(|n| n == "images" || n == "images_dark") && o.parent().is_some_and(|c| c.ends_with("contents")));
    let Some(o) = paket.filter(|_| masse(datei).is_some()) else { return datei.into() }; let soll = b.max(1) as f64 / h.max(1) as f64;
    let mut v: Vec<(PathBuf, (u32, u32))> = std::fs::read_dir(o).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension() == datei.extension()).filter_map(|p| { let m = masse(&p)?; Some((p, m)) }).collect(); v.sort();
    // In Hundertsteln, damit 16:9 in jeder Grösse gleich zählt
    let wert = |m: (u32, u32)| { let krumm = ((m.0 as f64 / m.1 as f64 / soll).ln().abs() * 100.0).round() as u32; let klein = m.0 < b || m.1 < h; let punkte = m.0 as u64 * m.1 as u64; (krumm, klein, if klein { u64::MAX - punkte } else { punkte }) };
    v.into_iter().min_by_key(|(_, m)| wert(*m)).map_or_else(|| datei.into(), |(p, _)| p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bild_je_schirm() {
        let o = std::env::temp_dir().join(format!("hintergrund-{}", std::process::id())); let i = o.join("contents/images"); std::fs::create_dir_all(&i).unwrap(); for n in ["5120x2880.jpg", "5120x2160.jpg", "3840x2160.jpg", "klein.jpg"] { std::fs::write(i.join(n), "").unwrap() }
        let p = |b, h| passend(&i.join("5120x2880.jpg"), b, h).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!([p(5120, 2160), p(3440, 1440), p(3840, 2160), p(1920, 1080), p(5120, 2880), p(7680, 4320), p(2560, 1600)], ["5120x2160.jpg", "5120x2160.jpg", "3840x2160.jpg", "3840x2160.jpg", "5120x2880.jpg", "5120x2880.jpg", "3840x2160.jpg"]);
        // Eigene Bilder bleiben unberührt, auch wenn sie so heissen
        for q in [i.join("klein.jpg"), PathBuf::from("/home/a/Bilder/1920x1080.jpg"), PathBuf::from("/x")] { assert_eq!(passend(&q, 1920, 1080), q) } std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn bilder_der_designs() {
        let q = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../designs/hintergrund"); assert_eq!(zum_design_aus(&q, designs::GRUND).unwrap(), STANDARD); assert!(zum_design_aus(Path::new("/gibt/es/nicht"), "arena").is_none()); assert!(klein(&q.join("../../desktop/hintergrund"), designs::GRUND).iter().chain(&klein(&q, "arena")).all(|p| Path::new(p).is_file()));
        for d in &designs::ALLE[1..] { let [h, k] = zum_design_aus(&q, d.id).unwrap(); assert!(h.contains("/images/") && k.contains("/images_dark/")); for (b, x) in [(&h, "images"), (&k, "images_dark")] { for ((w, hoch), n) in [((5120, 2160), "5120x2160"), ((1920, 1080), "3840x2160"), ((2560, 1600), "3840x2400"), ((5120, 2880), "5120x2880"), ((2880, 1920), "3840x2560")] { let p = passend(Path::new(b), w, hoch); assert!(p.ends_with(format!("{x}/{n}.png")), "{}", p.display()) } } }
    }
    #[test] fn eigenes_bild_bleibt() {
        let neu = || ["/usr/share/wallpapers/N/h".to_string(), "/usr/share/wallpapers/N/d".to_string()]; let m = "/usr/share/wallpapers/Alt/x.jpg"; let e = "/home/a/Bilder/see.jpg"; let b = |h, d| behalten(h, d, neu()); let [n, k] = neu();
        assert_eq!(b(m, m), neu()); assert_eq!(b("", ""), neu()); assert_eq!(b(e, ""), [e, e]); assert_eq!(b(e, m), [e.to_string(), k]); assert_eq!(b(m, e), [n, e.to_string()]); assert_eq!(b(e, "/media/weg.png"), [e, "/media/weg.png"]);
    }
    #[test] fn nur_hell_oder_dunkel() {
        let s = |z, j, h, d| einsetzen(z, j, h, d); assert_eq!(s(Ziel::Beide, ["a", "b"], "x", ""), ["x", ""]); assert_eq!(s(Ziel::Hell, ["a", "b"], "x", "y"), ["x", "b"]); assert_eq!(s(Ziel::Dunkel, ["a", "b"], "x", "y"), ["a", "y"]);
        // Bisher galt ein Bild für beides: Das andere bleibt, wie man es sieht
        assert_eq!(s(Ziel::Hell, ["a", ""], "x", ""), ["x", "a"]); assert_eq!(s(Ziel::Dunkel, ["a", ""], "x", ""), ["a", "x"]); assert_eq!(s(Ziel::Hell, ["", ""], "x", ""), ["x", STANDARD[1]]);
    }
    #[test] fn alte_bergbilder() {
        let n = |h: &str, d: &str| { let (mut h, mut d) = (h.to_string(), d.to_string()); nachgefuehrt(&mut h, &mut d); [h, d] };
        assert_eq!(n("/usr/share/wallpapers/SuisseTUX-Bergsee/contents/images/5120x2880.jpg", "/usr/share/wallpapers/SuisseTUX-Gipfel/contents/images_dark/5120x2880.jpg"), STANDARD);
        for e in ["", "/home/a/Bilder/SuisseTUX.jpg", "/media/weg/x.png", "/usr/share/wallpapers/Eigenes/contents/images/1x1.png"] { assert_eq!(n(e, e), [e, e]) }
    }
    #[test] fn standard_liegt_bei() { let q = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../desktop/hintergrund"); for s in STANDARD { assert!(q.join(s.strip_prefix("/usr/share/wallpapers/").unwrap()).is_file(), "{s}") } }
}
