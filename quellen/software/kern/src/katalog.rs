// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Der Katalog: Apps aus allen drei Quellen, gleiche Apps zusammengeführt.
use crate::{apt::Angaben, auswahl, text};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Format { Sui, Paket, Flatpak, AppImage }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bereich { Internet, Buero, Grafik, Medien, Spiele, Technik, Lernen, System }
impl Bereich {
    pub const ALLE: [Bereich; 8] = [Bereich::Internet, Bereich::Buero, Bereich::Grafik, Bereich::Medien, Bereich::Spiele, Bereich::Technik, Bereich::Lernen, Bereich::System];
    pub fn name(self) -> &'static str {
        match self { Bereich::Internet => "Internet", Bereich::Buero => "Büro", Bereich::Grafik => "Grafik", Bereich::Medien => "Medien", Bereich::Spiele => "Spiele", Bereich::Technik => "Technik", Bereich::Lernen => "Lernen", Bereich::System => "System" }
    }
    /// Hauptgruppen von freedesktop.org
    pub fn aus<'a>(k: impl Iterator<Item = &'a str> + Clone) -> Vec<Bereich> {
        let hat = |v: &[&str]| k.clone().any(|x| v.contains(&x));
        let mut aus = Vec::new();
        if hat(&["Game"]) { aus.push(Bereich::Spiele) }
        if hat(&["Network"]) && !hat(&["Game"]) { aus.push(Bereich::Internet) }
        if hat(&["Office"]) { aus.push(Bereich::Buero) }
        if hat(&["Graphics"]) { aus.push(Bereich::Grafik) }
        if hat(&["AudioVideo", "Audio", "Video"]) { aus.push(Bereich::Medien) }
        if hat(&["Development"]) { aus.push(Bereich::Technik) }
        if hat(&["Education", "Science"]) { aus.push(Bereich::Lernen) }
        if aus.is_empty() || hat(&["System", "Settings"]) { aus.push(Bereich::System) }
        aus
    }
}

/// Eine App in einem Paketformat
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Angebot {
    pub format: Format,
    /// Paketname oder Flatpak-Kennung
    pub paket: String,
    pub version: String,
    #[serde(default)]
    pub laden: u64,
    #[serde(default)]
    pub belegt: u64,
    /// Name der `.desktop`-Datei zum Öffnen
    #[serde(default)]
    pub start: String,
    /// Installiert, aber die Startdatei fehlt (Treiber, Sammelpakete wie `wine`): kein „Öffnen“
    #[serde(default)]
    pub ohne_start: bool,
    /// Bilddatei des Symbols
    #[serde(default)]
    pub bild: Option<PathBuf>,
    /// Von Flathub geprüfter Hersteller
    #[serde(default)]
    pub geprueft: bool,
    #[serde(default)]
    pub quelle: String,
    /// Installierte Fassung; wird bei jedem Start neu ermittelt
    #[serde(skip)]
    pub installiert: Option<String>,
    #[serde(skip)]
    pub benutzer: bool,
}
impl Angebot {
    pub fn neu(format: Format, paket: &str) -> Self {
        Self { format, paket: paket.into(), version: String::new(), laden: 0, belegt: 0, start: String::new(), ohne_start: false, bild: None, geprueft: false, quelle: String::new(), installiert: None, benutzer: false }
    }
    /// Gibt es etwas zum Öffnen?
    pub fn oeffenbar(&self) -> bool { self.format == Format::Flatpak || !self.start.is_empty() && !self.ohne_start }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bild { pub klein: String, pub gross: String }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// Zusammenführung: kleingeschriebene Kennung ohne `.desktop`
    pub id: String,
    pub name: String,
    pub kurz: String,
    pub text: Vec<String>,
    pub hersteller: String,
    pub lizenz: String,
    pub webseite: String,
    pub bereiche: Vec<Bereich>,
    pub worte: Vec<String>,
    pub bilder: Vec<Bild>,
    /// Name im Symbolthema
    pub symbol: String,
    pub angebote: Vec<Angebot>,
    #[serde(skip)]
    pub such: String,
}
impl App {
    pub fn installiert(&self) -> Option<&Angebot> { self.angebote.iter().find(|a| a.installiert.is_some()) }
    /// Von uns selbst gemacht: ein Paket mit `Origin: SuisseTux`
    pub fn von_suissetux(&self) -> bool { self.angebote.iter().any(|a| a.format == Format::Sui) }
    /// Gehört fest zum System und lässt sich nicht entfernen
    pub fn fest(&self) -> bool { self.angebote.iter().any(|a| a.format == Format::Sui && a.paket.starts_with("suissetux-")) }
    /// Was vorgeschlagen wird: Installiertes, sonst Sui, Systempaket, Flatpak
    pub fn haupt(&self) -> Option<&Angebot> { self.installiert().or_else(|| self.angebote.iter().min_by_key(|a| a.format)) }
}

pub fn schluessel(id: &str) -> String { id.strip_suffix(".desktop").unwrap_or(id).to_ascii_lowercase() }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Katalog { pub stand: String, pub apps: Vec<App> }

impl Katalog {
    /// Führt Einträge zusammen. Zuerst gelesene Texte gelten, Lücken füllen die späteren.
    pub fn zusammen(teile: Vec<App>) -> Vec<App> {
        let mut nach_id: HashMap<String, usize> = HashMap::new();
        let mut nach_paket: HashMap<String, usize> = HashMap::new();
        let mut aus: Vec<App> = Vec::new();
        for a in teile {
            if a.name.is_empty() || a.angebote.is_empty() { continue }
            let kennung = auswahl::gleich(&a.id).unwrap_or(&a.id).to_string();
            let schon = nach_id.get(&kennung).copied().or_else(|| {
                // Gleiches Paket unter zwei Kennungen: nur zusammenlegen, wenn auch der Name stimmt
                let i = *nach_paket.get(a.angebote.iter().find(|x| x.format != Format::Flatpak)?.paket.as_str())?;
                (text::falten(&aus[i].name) == text::falten(&a.name)).then_some(i)
            });
            let i = match schon {
                Some(i) => { ergaenzen(&mut aus[i], a); i }
                None => { aus.push(App { id: kennung.clone(), ..a }); aus.len() - 1 }
            };
            nach_id.insert(kennung, i);
            for x in aus[i].angebote.iter().filter(|x| x.format != Format::Flatpak) { nach_paket.entry(x.paket.clone()).or_insert(i); }
        }
        for a in &mut aus { a.angebote.sort_by_key(|x| x.format) }
        aus
    }

    /// Was apt nicht (mehr) kennt, fällt weg; Grössen und Fassungen kommen dazu.
    pub fn abgleichen(&mut self, angaben: &HashMap<String, Angaben>) {
        for a in &mut self.apps {
            a.angebote.retain_mut(|x| {
                if x.format == Format::Flatpak { return true }
                match angaben.get(&x.paket) {
                    Some(g) => { x.version = g.version.clone(); x.laden = g.laden; x.belegt = g.belegt; true }
                    _ => x.paket == crate::auftrag::CLAUDE,
                }
            });
        }
        self.apps.retain(|a| !a.angebote.is_empty());
    }

    pub fn pakete(&self) -> Vec<String> {
        let mut v: Vec<String> = self.apps.iter().flat_map(|a| &a.angebote).filter(|a| a.format != Format::Flatpak).map(|a| a.paket.clone()).collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn installiertes(&mut self, pakete: &HashMap<String, String>, flatpaks: &[crate::flatpak::Eintrag]) {
        let f: HashMap<&str, &crate::flatpak::Eintrag> = flatpaks.iter().map(|e| (e.kennung.as_str(), e)).collect();
        for a in self.apps.iter_mut().flat_map(|a| &mut a.angebote) {
            a.installiert = if a.format == Format::Flatpak { f.get(a.paket.as_str()).map(|e| if e.version.is_empty() { a.version.clone() } else { e.version.clone() }) } else { pakete.get(&a.paket).cloned() };
            a.ohne_start = a.format != Format::Flatpak && a.installiert.is_some() && crate::desktop::finden(&a.start).is_none();
            a.benutzer = a.format == Format::Flatpak && f.get(a.paket.as_str()).is_some_and(|e| e.ort == crate::flatpak::Ort::Benutzer);
        }
    }

    pub fn suchtexte(&mut self) {
        for a in &mut self.apps { a.such = text::falten(&format!("{}\u{1}{}\u{1}{}\u{1}{}", a.name, a.worte.join(" "), a.kurz, a.angebote.iter().map(|x| x.paket.as_str()).collect::<Vec<_>>().join(" "))) }
    }

    pub fn finden(&self, id: &str) -> Option<&App> {
        let k = schluessel(id);
        let k = auswahl::gleich(&k).unwrap_or(&k).to_string();
        self.apps.iter().find(|a| a.id == k)
    }
    pub fn mit_paket(&self, paket: &str) -> Option<&App> { self.apps.iter().find(|a| a.angebote.iter().any(|x| x.paket == paket)) }

    /// Bestes zuerst. Jedes Wort muss vorkommen.
    pub fn suchen(&self, frage: &str) -> Vec<&App> {
        let f = text::falten(frage.trim());
        let worte: Vec<&str> = f.split_whitespace().collect();
        if worte.is_empty() { return Vec::new() }
        let mut v: Vec<(i32, &App)> = self.apps.iter().filter_map(|a| {
            let mut felder = a.such.split('\u{1}');
            let (name, stich, kurz, paket) = (felder.next()?, felder.next()?, felder.next()?, felder.next()?);
            let mut p = 0;
            for w in &worte {
                p += if name == *w { 120 } else if name.starts_with(w) { 80 } else if name.split_whitespace().any(|n| n.starts_with(w)) { 60 } else if paket.split(' ').any(|n| n == *w) { 50 } else if name.contains(w) { 40 } else if stich.split(' ').any(|n| n.starts_with(w)) { 25 } else if kurz.contains(w) { 15 } else if paket.contains(w) { 8 } else { return None };
            }
            if name == f { p += 200 }
            if auswahl::rang(&a.id).is_some() { p += 30 }
            if a.installiert().is_some() { p += 5 }
            Some((p - (name.chars().count() as i32 / 8).min(10), a))
        }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        v.into_iter().map(|(_, a)| a).collect()
    }

    pub fn im_bereich(&self, b: Bereich) -> Vec<&App> {
        let mut v: Vec<&App> = self.apps.iter().filter(|a| a.bereiche.contains(&b)).collect();
        v.sort_by_cached_key(|a| (auswahl::rang(&a.id).unwrap_or(usize::MAX), a.bereiche.first() != Some(&b), a.bilder.is_empty(), text::falten(&a.name)));
        v
    }
}

fn ergaenzen(a: &mut App, n: App) {
    for x in n.angebote {
        if let Some(da) = a.angebote.iter_mut().find(|y| y.format == x.format && y.paket == x.paket) {
            // Dieselbe App aus „updates“: neuere Angaben zählen nicht, nur Lücken
            if da.start.is_empty() { da.start = x.start }
            if da.bild.is_none() { da.bild = x.bild }
        } else if !a.angebote.iter().any(|y| y.format == x.format) { a.angebote.push(x) }
    }
    for (z, q) in [(&mut a.kurz, n.kurz), (&mut a.hersteller, n.hersteller), (&mut a.lizenz, n.lizenz), (&mut a.webseite, n.webseite), (&mut a.symbol, n.symbol)] { if z.is_empty() { *z = q } }
    if a.text.is_empty() { a.text = n.text }
    if a.bilder.is_empty() { a.bilder = n.bilder }
    if a.bereiche.is_empty() { a.bereiche = n.bereiche }
    for w in n.worte { if a.worte.len() < 40 && !a.worte.contains(&w) { a.worte.push(w) } }
}

pub const SYMBOLE_APT: &str = "/var/lib/swcatalog/icons";
pub const FLATHUB: &str = "/var/lib/flatpak/appstream/flathub/x86_64/active";

fn zeit(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs()) }
/// Dateien, aus denen der Katalog entsteht, mit Grösse und Zeit: ändert sich etwas, wird neu gelesen
pub fn stand(dateien: &[PathBuf], sprache: &str) -> String {
    // Ein neues Programm liest vielleicht anders: Grösse und Zeit der eigenen Datei zählen mit
    let mut s = format!("{} {sprache}", std::fs::metadata("/proc/self/exe").ok().map_or(String::new(), |m| format!("{}-{}", m.len(), zeit(&m))));
    for d in dateien {
        let m = std::fs::metadata(d).ok();
        let z = m.as_ref().map_or(0, zeit);
        s += &format!("\n{} {} {z}", d.display(), m.map_or(0, |m| m.len()));
    }
    s
}

pub fn ablage() -> Option<PathBuf> {
    let o = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    Some(o.join("suisoftware"))
}
/// Zuletzt gelesener Katalog, auch wenn er nicht mehr ganz aktuell ist (für ein sofort gefülltes Fenster)
pub fn aus_ablage(o: &Path) -> Option<Katalog> { serde_json::from_slice(&std::fs::read(o.join("katalog.json")).ok()?).ok() }

/// Liest alles neu, wenn sich die Quellen geändert haben
pub fn laden(sprache: &str, alt: Option<Katalog>) -> Katalog {
    let listen = crate::apt::listen("DEP-11");
    let flathub = PathBuf::from(FLATHUB).join("appstream.xml.gz");
    let mut dateien: Vec<PathBuf> = listen.iter().map(|l| PathBuf::from(&l.datei)).collect();
    dateien.push(flathub.clone());
    dateien.extend(crate::apt::listen("Packages").into_iter().map(|l| l.datei.into()));
    let s = stand(&dateien, sprache);
    if let Some(a) = alt.filter(|a| a.stand == s) { return a }
    // Neuere Fassungen zuerst: „updates“ und „security“ vor dem Grundbestand
    let mut listen = listen;
    listen.sort_by_key(|l| !(l.suite.contains("-updates") || l.suite.contains("-security")));
    let mut teile: Vec<App> = auswahl::apps(sprache, &crate::apt::sui_pakete());
    std::thread::scope(|r| {
        let f: Vec<_> = listen.iter().map(|l| r.spawn(move || crate::dep11::lesen(&crate::apt::inhalt(&l.datei), sprache))).collect();
        let g = r.spawn(|| std::fs::read(&flathub).map(|b| crate::flathub::lesen(&crate::apt::gz(&b), sprache)).unwrap_or_default());
        for h in f { teile.extend(h.join().unwrap_or_default()) }
        teile.extend(g.join().unwrap_or_default());
    });
    let mut k = Katalog { stand: s, apps: Katalog::zusammen(teile) };
    auswahl::kurztexte(&mut k.apps, sprache);
    let angaben = crate::apt::zeigen(&k.pakete());
    // Ohne Paketlisten (frisch installiert, noch kein Netz) nichts wegwerfen und nichts merken
    if angaben.is_empty() { k.stand.clear(); return k }
    k.abgleichen(&angaben);
    if let Some(o) = ablage() {
        // Zweimal gleichzeitig gelesen, darf keines in die halbe Datei des anderen schreiben
        static NR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let neu = o.join(format!("katalog.{}.{}", std::process::id(), NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let gut = std::fs::create_dir_all(&o).is_ok() && serde_json::to_vec(&k).is_ok_and(|b| std::fs::write(&neu, b).is_ok()) && std::fs::rename(&neu, o.join("katalog.json")).is_ok();
        if !gut { let _ = std::fs::remove_file(&neu); }
    }
    k
}

/// Installierte Programme, die in keinem Katalog stehen, aus ihren `.desktop`-Dateien
pub fn uebrige(k: &Katalog, pakete: &HashMap<String, String>, sprache: &str) -> Vec<App> {
    let bekannt: std::collections::HashSet<&str> = k.apps.iter().flat_map(|a| &a.angebote).filter(|a| a.format != Format::Flatpak).flat_map(|a| [a.paket.as_str(), a.start.as_str()]).collect();
    let dateien: Vec<PathBuf> = std::fs::read_dir("/usr/share/applications").into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "desktop")).collect();
    let eintraege: Vec<crate::desktop::Eintrag> = dateien.iter().filter_map(|p| crate::desktop::lesen(p, sprache)).filter(|e| e.sichtbar && !e.befehl.is_empty() && !bekannt.contains(e.kennung.as_str())).collect();
    if eintraege.is_empty() { return Vec::new() }
    let o = crate::apt::befehl("dpkg-query").arg("-S").args(eintraege.iter().map(|e| &e.datei)).output();
    let t = o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let besitzer: HashMap<&str, &str> = t.lines().filter_map(|z| z.split_once(": ")).map(|(p, d)| (d, p.split([',', ':']).next().unwrap_or(p))).collect();
    let mut da = std::collections::HashSet::new();
    eintraege.into_iter().filter_map(|e| {
        let paket = *besitzer.get(e.datei.to_str()?)?;
        if bekannt.contains(paket) || !da.insert(paket.to_string()) { return None }
        let format = if paket.starts_with("suissetux-") { Format::Sui } else { Format::Paket };
        let a = Angebot { version: pakete.get(paket)?.clone(), start: e.kennung.clone(), installiert: pakete.get(paket).cloned(), ..Angebot::neu(format, paket) };
        Some(App { id: e.kennung.to_ascii_lowercase(), name: e.name, kurz: e.kurz, bereiche: Bereich::aus(e.kategorien.iter().map(String::as_str)), symbol: e.symbol, angebote: vec![a], ..Default::default() })
    }).collect()
}

/// Installierte Flatpak-Apps, die kein Katalog kennt, zum Beispiel aus einer heruntergeladenen Datei
pub fn uebrige_flatpaks(k: &Katalog, da: &[crate::flatpak::Eintrag]) -> Vec<App> {
    let bekannt: std::collections::HashSet<&str> = k.apps.iter().flat_map(|a| &a.angebote).filter(|a| a.format == Format::Flatpak).map(|a| a.paket.as_str()).collect();
    let mut v: Vec<App> = Vec::new();
    for e in da.iter().filter(|e| !e.laufzeit && !bekannt.contains(e.kennung.as_str())) {
        let id = format!("{}.flatpak", e.kennung.to_ascii_lowercase());
        if v.iter().any(|a| a.id == id) { continue }
        let x = Angebot { version: e.version.clone(), belegt: e.groesse, installiert: Some(e.version.clone()), benutzer: e.ort == crate::flatpak::Ort::Benutzer, quelle: text::zeile(&e.quelle, 60), ..Angebot::neu(Format::Flatpak, &e.kennung) };
        v.push(App { id, name: if e.name.is_empty() { e.kennung.clone() } else { e.name.clone() }, symbol: e.kennung.clone(), angebote: vec![x], ..Default::default() });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(id: &str, name: &str, f: Format, p: &str) -> App { App { id: schluessel(id), name: name.into(), angebote: vec![Angebot::neu(f, p)], ..Default::default() } }
    /// Ohne Starter gibt es keinen Knopf „Öffnen“, der ins Leere führte
    #[test]
    fn oeffnen_nur_mit_starter() {
        let a = |f, start: &str, ohne| Angebot { start: start.into(), ohne_start: ohne, ..Angebot::neu(f, "x") };
        assert!(!a(Format::Paket, "", false).oeffenbar() && a(Format::Paket, "x", false).oeffenbar() && !a(Format::Paket, "x", true).oeffenbar() && a(Format::Flatpak, "", false).oeffenbar());
    }
    #[test]
    fn gleiche_app_zusammen() {
        let mut v = vec![app("org.videolan.vlc", "VLC", Format::Paket, "vlc"), app("org.videolan.VLC", "VLC", Format::Flatpak, "org.videolan.VLC"), app("vlc.desktop", "VLC", Format::Paket, "vlc"), app("x.desktop", "Anderes", Format::Paket, "vlc")];
        v[1].kurz = "Spieler".into();
        let a = Katalog::zusammen(v);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].angebote.iter().map(|x| x.format).collect::<Vec<_>>(), [Format::Paket, Format::Flatpak]);
        assert_eq!(a[0].kurz, "Spieler");
    }
    #[test]
    fn flatpak_ohne_katalog() {
        let k = Katalog { apps: vec![app("a", "A", Format::Flatpak, "org.a.A")], ..Default::default() };
        let e = |n: &str, l| crate::flatpak::Eintrag { kennung: n.into(), quelle: "b-origin".into(), laufzeit: l, ..Default::default() };
        let v = uebrige_flatpaks(&k, &[e("org.a.A", false), e("org.b.B", false), e("org.x.Platform", true)]);
        assert_eq!(v.iter().map(|a| (a.id.as_str(), a.name.as_str(), a.angebote[0].quelle.as_str())).collect::<Vec<_>>(), [("org.b.b.flatpak", "org.b.B", "b-origin")]);
    }
    #[test]
    fn snap_und_fehlendes_faellt_weg() {
        let mut k = Katalog { apps: vec![app("a", "A", Format::Paket, "a"), app("b", "B", Format::Paket, "b"), app("c", "C", Format::Paket, "chromium-browser"), app("d", "D", Format::Flatpak, "org.d.D"), app("e", "E", Format::Paket, "e")], ..Default::default() };
        let g = || Angaben { version: "1".into(), ..Default::default() };
        k.abgleichen(&HashMap::from([("a".into(), g()), ("chromium-browser".into(), g())]));
        assert_eq!(k.apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["A", "C", "D"]);
    }
    #[test]
    fn suche_ordnet() {
        let mut k = Katalog { apps: vec![app("a", "Büro-Uhr", Format::Paket, "uhr"), app("b", "Uhr", Format::Paket, "x"), app("c", "Rechner", Format::Paket, "kcalc")], ..Default::default() };
        k.apps[2].kurz = "Mit Uhr".into();
        k.suchtexte();
        let n = |f: &str| k.suchen(f).iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(n("uhr"), ["Uhr", "Büro-Uhr", "Rechner"]);
        assert_eq!(n("BURO uhr"), ["Büro-Uhr"]);
        assert_eq!(n("kcalc"), ["Rechner"]);
        assert!(n("").is_empty() && n("gibtsnicht").is_empty());
    }
    #[test]
    fn bereiche() {
        assert_eq!(Bereich::aus(["Network", "Game"].into_iter()), [Bereich::Spiele]);
        assert_eq!(Bereich::aus(["Qt"].into_iter()), [Bereich::System]);
        assert_eq!(Bereich::aus(["Office", "Education"].into_iter()), [Bereich::Buero, Bereich::Lernen]);
    }
}
