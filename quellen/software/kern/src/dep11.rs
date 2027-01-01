// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppStream-Daten von Debian (DEP-11, YAML)
use crate::{katalog::{Angebot, App, Bereich, Bild, Format, SYMBOLE_APT, schluessel}, text};
use serde::Deserialize;
use std::{collections::HashMap, path::PathBuf};

type Sprachen = HashMap<String, String>;
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Kopf { #[serde(default)] origin: String, #[serde(default)] media_base_url: String }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Teil {
    #[serde(rename = "Type")] art: String,
    #[serde(rename = "ID")] id: String,
    #[serde(default)] package: String,
    #[serde(default)] name: Sprachen,
    #[serde(default)] summary: Sprachen,
    #[serde(default)] description: Sprachen,
    #[serde(default)] project_license: String,
    #[serde(default)] project_group: String,
    #[serde(default)] developer: Option<Entwickler>,
    #[serde(default)] categories: Vec<String>,
    #[serde(default)] keywords: HashMap<String, Vec<String>>,
    #[serde(default)] url: HashMap<String, String>,
    #[serde(default)] icon: Symbol,
    #[serde(default)] launchable: HashMap<String, Vec<String>>,
    #[serde(default)] screenshots: Vec<Foto>,
}
#[derive(Deserialize)]
struct Entwickler { #[serde(default)] name: Sprachen }
#[derive(Default, Deserialize)]
struct Symbol { #[serde(default)] cached: Vec<Ablage>, #[serde(default)] stock: String }
#[derive(Deserialize)]
struct Ablage { name: String, #[serde(default)] width: u32, #[serde(default)] scale: Option<u32> }
#[derive(Deserialize)]
struct Foto { #[serde(default)] default: bool, #[serde(default)] thumbnails: Vec<Adresse>, #[serde(rename = "source-image")] quelle: Option<Adresse> }
#[derive(Deserialize)]
struct Adresse { url: String, #[serde(default)] width: u32 }

fn waehle<'a, T>(m: &'a HashMap<String, T>, s: &str) -> Option<&'a T> {
    m.get(s).or_else(|| m.get(&format!("{s}-{}", s.to_uppercase()))).or_else(|| m.get("C")).or_else(|| m.get("en"))
}

pub fn lesen(yaml: &str, sprache: &str) -> Vec<App> {
    let mut aus = Vec::new();
    let mut kopf = Kopf { origin: String::new(), media_base_url: String::new() };
    // Jeden Eintrag für sich lesen: Ein fehlerhafter kostet nur sich selbst
    for (i, d) in yaml.split("\n---\n").enumerate() {
        let d = d.strip_prefix("---\n").unwrap_or(d);
        if i == 0 { if let Ok(k) = serde_yaml_ng::from_str::<Kopf>(d) { kopf = k } continue }
        if !d.lines().take(3).any(|z| z == "Type: desktop-application" || z == "Type: desktop") { continue }
        if let Ok(t) = serde_yaml_ng::from_str::<Teil>(d) && let Some(a) = app(t, &kopf, sprache) { aus.push(a) }
    }
    aus
}

fn app(t: Teil, k: &Kopf, s: &str) -> Option<App> {
    if !t.art.starts_with("desktop") || !crate::namen::paket(&t.package) { return None }
    let name = text::zeile(waehle(&t.name, s)?, 80);
    let start = t.launchable.get("desktop-id").and_then(|v| v.first()).cloned().unwrap_or_else(|| if t.id.ends_with(".desktop") { t.id.clone() } else { format!("{}.desktop", t.id) });
    let gut = |n: &str| !n.contains('/') && !n.starts_with('.');
    let symbol = t.icon.cached.iter().filter(|c| gut(&c.name)).max_by_key(|c| (c.width, c.scale.unwrap_or(1) == 1)).filter(|_| gut(&k.origin));
    let basis = k.media_base_url.trim_end_matches('/');
    let voll = |u: &str| if u.starts_with("http") { u.to_string() } else { format!("{basis}/{u}") };
    let mut fotos: Vec<&Foto> = t.screenshots.iter().collect();
    fotos.sort_by_key(|f| !f.default);
    let bilder = fotos.into_iter().filter_map(|f| {
        let klein = f.thumbnails.iter().filter(|a| a.width >= 600).min_by_key(|a| a.width).or_else(|| f.thumbnails.iter().max_by_key(|a| a.width)).or(f.quelle.as_ref())?;
        let gross = f.thumbnails.iter().max_by_key(|a| a.width).or(f.quelle.as_ref())?;
        Some(Bild { klein: voll(&klein.url), gross: voll(&gross.url) })
    }).take(6).collect();
    Some(App {
        id: schluessel(&t.id),
        name,
        kurz: text::zeile(waehle(&t.summary, s).map_or("", |x| x), 160),
        text: text::absaetze(waehle(&t.description, s).map_or("", |x| x)),
        hersteller: text::zeile(t.developer.as_ref().and_then(|d| waehle(&d.name, s)).unwrap_or(&t.project_group), 80),
        lizenz: lizenz(&t.project_license),
        webseite: t.url.get("homepage").and_then(|u| text::webadresse(u)).unwrap_or_default(),
        bereiche: Bereich::aus(t.categories.iter().map(String::as_str)),
        worte: waehle(&t.keywords, s).map(|w| w.iter().take(30).map(|x| text::zeile(x, 40)).collect()).unwrap_or_default(),
        bilder,
        symbol: t.icon.stock,
        angebote: vec![Angebot {
            start: schluessel_gross(&start),
            bild: symbol.map(|c| PathBuf::from(SYMBOLE_APT).join(&k.origin).join(format!("{0}x{0}", c.width)).join(&c.name)),
            ..Angebot::neu(Format::Paket, &t.package)
        }],
        such: String::new(),
    })
}
fn schluessel_gross(s: &str) -> String { s.strip_suffix(".desktop").unwrap_or(s).to_string() }

/// `LicenseRef-proprietary=…` und lange Ausdrücke kürzen
pub fn lizenz(l: &str) -> String {
    let l = l.trim();
    if l.starts_with("LicenseRef-proprietary") { return "proprietär".into() }
    if l.starts_with("LicenseRef-free") { return "frei".into() }
    let l = l.split('=').next().unwrap_or("");
    text::zeile(&l.replace("-or-later", "+").replace("-only", "").replace("GPL-3.0+", "GPL-3+").replace("GPL-2.0+", "GPL-2+"), 28)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROBE: &str = "---\nFile: DEP-11\nOrigin: debian-x\nMediaBaseUrl: https://m.x/y\n---\nType: desktop-application\nID: org.videolan.vlc\nPackage: vlc\nProjectLicense: GPL-2.0-or-later\nName:\n  C: VLC\n  de: VLC de\nSummary:\n  C: Player\nDescription:\n  C: >-\n    <p>Eins</p>\n  de: >-\n    <p>Zwei <b>fett</b></p>\nCategories:\n- AudioVideo\nIcon:\n  cached:\n  - name: vlc_vlc.png\n    width: 64\n    height: 64\n  - name: vlc_vlc.png\n    width: 128\n    height: 128\nLaunchable:\n  desktop-id:\n  - vlc.desktop\nScreenshots:\n- default: true\n  thumbnails:\n  - url: a/752.png\n    width: 752\n    height: 1\n  source-image:\n    url: a/o.png\n    width: 9\n    height: 9\n---\nType: desktop-application\nID: [kaputt\n---\nType: font\nID: f\nPackage: f\n---\nType: desktop-application\nID: b.desktop\nPackage: bb\nName:\n  C: B\n";
    #[test]
    fn liest_und_uebersteht_fehler() {
        let v = lesen(PROBE, "de");
        assert_eq!(v.len(), 2);
        let a = &v[0];
        assert_eq!((a.name.as_str(), a.kurz.as_str(), a.lizenz.as_str()), ("VLC de", "Player", "GPL-2+"));
        assert_eq!(a.text, ["Zwei fett"]);
        assert_eq!(a.bilder[0].klein, "https://m.x/y/a/752.png");
        assert_eq!(a.angebote[0].bild.as_deref(), Some(std::path::Path::new("/var/lib/swcatalog/icons/debian-x/128x128/vlc_vlc.png")));
        assert_eq!((a.angebote[0].start.as_str(), v[1].angebote[0].start.as_str(), v[1].id.as_str()), ("vlc", "b", "b"));
    }
}
