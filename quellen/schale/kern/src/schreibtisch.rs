// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbole auf dem Desktop: Einträge lesen, sortieren und auf das Raster verteilen
use crate::einstellungen::{Sortierung, Symbolgroesse};
use std::{collections::{BTreeMap, HashSet}, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art { Rechner, Heim, Papierkorb, Laufwerk, Ordner, Datei, App }
/// `id` ist der Dateiname; Arbeitsplatz, persönlicher Ordner, Papierkorb und Laufwerke beginnen mit „:“ (so darf eine Datei zwar auch heissen, ihr Name bekommt dann ein „./“ davor)
#[derive(Clone, Debug, PartialEq)]
pub struct Eintrag { pub id: String, pub pfad: PathBuf, pub name: String, pub symbol: String, pub art: Art, pub groesse: u64, pub zeit: u64, pub verknuepft: bool }
impl Eintrag {
    pub fn endung(&self) -> String { self.pfad.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
    /// Liegt als Datei im Ordner des Desktops (keines der festen Symbole, kein Laufwerk)
    pub fn datei(&self) -> bool { !matches!(self.art, Art::Rechner | Art::Heim | Art::Papierkorb | Art::Laufwerk) }
}
pub fn kennung(name: &str) -> String { if name.starts_with(':') { format!("./{name}") } else { name.into() } }
/// Ordner des Desktops; fehlt er in den Vorgaben, dann `~/Desktop`, wenn es ihn gibt
pub fn ordner() -> Option<PathBuf> { crate::orte::benutzerordner("DESKTOP").or_else(|| Some(crate::heim_ordner().join("Desktop")).filter(|p| p.is_dir())) }
/// Dokumente, Bilder und so weiter mit ihrem eigenen Symbol, wie in Dolphin
fn standardordner() -> Vec<(PathBuf, &'static str)> {
    [("DOCUMENTS", "folder-documents"), ("DOWNLOAD", "folder-downloads"), ("PICTURES", "folder-pictures"), ("MUSIC", "folder-music"), ("VIDEOS", "folder-videos"), ("TEMPLATES", "folder-templates"), ("PUBLICSHARE", "folder-publicshare"), ("DESKTOP", "user-desktop")].into_iter()
        .filter_map(|(k, s)| Some((std::fs::canonicalize(crate::orte::benutzerordner(k)?).ok()?, s))).chain(std::fs::canonicalize(crate::heim_ordner()).ok().map(|h| (h, "user-home"))).collect()
}
/// Liegt die Adresse auf einem Ordner, den man nicht verschieben sollte? Persönlicher Ordner, Dokumente, Bilder …, ganze Laufwerke
pub fn fester_ort(p: &Path) -> bool { let Ok(p) = std::fs::canonicalize(p) else { return false }; p.parent().is_none() || standardordner().iter().any(|(o, _)| *o == p) || crate::orte::laufwerke().iter().any(|l| crate::zuletzt::pfad_aus_adresse(&l.adresse).is_some_and(|l| l == p)) }
/// Farbe oder Symbol, das Dolphin für den Ordner in `.directory` gemerkt hat
fn gemerktes_symbol(ordner: &Path) -> Option<String> {
    let d = ordner.join(".directory"); if std::fs::metadata(&d).ok().filter(|m| m.is_file())?.len() > 65_536 { return None } let t = std::fs::read_to_string(d).ok()?; let mut hier = false;
    let w = t.lines().map(str::trim).find_map(|z| { if z.starts_with('[') { hier = z == "[Desktop Entry]"; None } else if hier { z.strip_prefix("Icon=").map(str::trim) } else { None } }).filter(|w| !w.is_empty())?;
    // Bild im Ordner selbst: „./bild.png“
    Some(match w.strip_prefix("./") { Some(r) => ordner.join(r).to_string_lossy().into_owned(), None => w.into() })
}
/// Eigenes Symbol eines Ordners: in Dolphin gewählt oder das von „Musik“, „Bilder“ und so weiter
pub fn ordnersymbol(ordner: &Path) -> Option<String> { eigenes_symbol(ordner, &standardordner()) }
fn eigenes_symbol(ordner: &Path, standard: &[(PathBuf, &'static str)]) -> Option<String> { gemerktes_symbol(ordner).or_else(|| { let p = std::fs::canonicalize(ordner).ok()?; standard.iter().find(|(o, _)| *o == p).map(|x| x.1.to_string()) }) }
/// Dateien im Ordner; versteckte und halbfertige bleiben weg
pub fn lesen(ordner: &Path) -> Vec<Eintrag> {
    let (sprachen, desktop) = (crate::apps::sprachfolge(), ["KDE".to_string()]); let standard = standardordner();
    std::fs::read_dir(ordner).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned(); if name.starts_with('.') || name.ends_with('~') || name.ends_with(".part") || name.ends_with(".crdownload") { return None }
        let pfad = e.path(); let verknuepft = e.file_type().is_ok_and(|t| t.is_symlink()); let m = std::fs::metadata(&pfad).or_else(|_| std::fs::symlink_metadata(&pfad)).ok()?;
        let zeit = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0); let id = kennung(&name);
        let mut neu = Eintrag { id, name, symbol: String::new(), art: if m.is_dir() { Art::Ordner } else { Art::Datei }, groesse: if m.is_dir() { 0 } else { m.len() }, zeit, verknuepft, pfad };
        if neu.art == Art::Ordner { neu.symbol = eigenes_symbol(&neu.pfad, &standard).unwrap_or_default() }
        if neu.art == Art::Datei && neu.endung() == "desktop" && m.len() < 262_144 && let Ok(t) = std::fs::read_to_string(&neu.pfad) {
            // Verweise auf Adressen und Apps zeigen ihren Namen und ihr Bild
            let verweis = t.lines().any(|z| z.trim() == "Type=Link"); let t = t.replace("Type=Link", "Type=Application\nExec=x");
            if let Some(a) = crate::apps::lesen(&t, "x", &neu.pfad, &sprachen, &desktop) {
                // Eine umbenannte Verknüpfung heisst, wie der Benutzer sie genannt hat; das Original gehört dem System
                let stamm = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()); let eigen = std::fs::read_link(&neu.pfad).ok().and_then(|z| stamm(&z)).zip(stamm(&neu.pfad)).filter(|(z, s)| z != s).map(|x| x.1);
                neu.name = eigen.unwrap_or(a.name); neu.symbol = a.symbol; neu.art = Art::App; neu.verknuepft |= verweis
            }
        }
        Some(neu)
    }).collect()
}
/// Zahlen im Namen zählen als Zahl: „Bild 2“ kommt vor „Bild 10“
pub fn vergleichen(a: &str, b: &str) -> std::cmp::Ordering {
    fn teile(s: &str) -> Vec<(u64, String)> {
        let mut v: Vec<(u64, String)> = vec![]; let mut zahl = String::new(); let mut wort = String::new();
        for c in crate::suche::schlicht(s).chars() { if c.is_ascii_digit() { if !wort.is_empty() { v.push((u64::MAX, std::mem::take(&mut wort))) } zahl.push(c) } else { if !zahl.is_empty() { v.push((std::mem::take(&mut zahl).parse().unwrap_or(u64::MAX - 1), String::new())) } wort.push(c) } }
        if !zahl.is_empty() { v.push((zahl.parse().unwrap_or(u64::MAX - 1), String::new())) } if !wort.is_empty() { v.push((u64::MAX, wort)) } v
    }
    teile(a).cmp(&teile(b)).then_with(|| a.cmp(b))
}
/// Arbeitsplatz, persönlicher Ordner, Papierkorb und Laufwerke zuerst (wie bei Windows), dann Ordner, dann alles andere nach Wunsch
pub fn sortieren(v: &mut [Eintrag], s: Sortierung) {
    let rang = |a: Art| match a { Art::Rechner => 0, Art::Heim => 1, Art::Papierkorb => 2, Art::Laufwerk => 3, Art::Ordner => 4, _ => 5 };
    v.sort_by(|a, b| rang(a.art).cmp(&rang(b.art)).then_with(|| match s { Sortierung::Name => std::cmp::Ordering::Equal, Sortierung::Groesse => b.groesse.cmp(&a.groesse), Sortierung::Typ => a.endung().cmp(&b.endung()), Sortierung::Datum => b.zeit.cmp(&a.zeit) }).then_with(|| vergleichen(&a.name, &b.name)))
}
/// Masse des Rasters in logischen Pixeln
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raster { pub b: f32, pub h: f32, pub bild: f32, /** Schriftfaktor der Beschriftung */ pub schrift: f32, pub spalten: i32, pub reihen: i32 }
pub const RAND: f32 = 16.0;
impl Raster {
    pub fn neu(g: Symbolgroesse, schrift: f32, breite: f32, hoehe: f32) -> Self {
        let (b, h, bild) = match g { Symbolgroesse::Gross => (136.0, 132.0, 76.0), Symbolgroesse::Mittel => (112.0, 108.0, 52.0), Symbolgroesse::Klein => (92.0, 88.0, 36.0) };
        // Zwei Zeilen Beschriftung brauchen bei grösserer Schrift mehr Platz
        let b = (b * (1.0 + (schrift - 1.0).max(0.0) * 0.6)).round(); let h = (h + 34.0 * (schrift - 1.0)).round(); Self { b, h, bild, schrift, spalten: (((breite - 2.0 * RAND) / b) as i32).max(1), reihen: (((hoehe - 2.0 * RAND) / h) as i32).max(1) }
    }
    pub fn ecke(&self, p: (i32, i32)) -> (f32, f32) { (RAND + p.0 as f32 * self.b, RAND + p.1 as f32 * self.h) }
    pub fn platz(&self, x: f32, y: f32) -> (i32, i32) { ((((x - RAND) / self.b).floor() as i32).clamp(0, self.spalten - 1), (((y - RAND) / self.h).floor() as i32).clamp(0, self.reihen - 1)) }
    fn n(&self, i: i32) -> (i32, i32) { (i / self.reihen, i % self.reihen) }
}
/// Verteilt spaltenweise. Gespeicherte Plätze gehen vor; passt einer nicht mehr auf den Bildschirm, bekommt der Eintrag vorerst einen freien.
pub fn verteilen(v: &[Eintrag], alt: &BTreeMap<String, (i32, i32)>, r: &Raster) -> Vec<(i32, i32)> {
    let mut belegt = HashSet::new();
    let mut aus: Vec<Option<(i32, i32)>> = v.iter().map(|e| alt.get(&e.id).copied().filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < r.spalten && p.1 < r.reihen && belegt.insert(*p))).collect();
    let mut i = 0; for a in aus.iter_mut().filter(|a| a.is_none()) { while belegt.contains(&r.n(i)) { i += 1 } belegt.insert(r.n(i)); *a = Some(r.n(i)) }
    aus.into_iter().flatten().collect()
}
/// Gewählte um denselben Weg verschieben; besetzte Plätze weichen auf den nächsten freien aus
pub fn verschieben(v: &[Eintrag], plaetze: &[(i32, i32)], wahl: &HashSet<String>, dx: i32, dy: i32, r: &Raster) -> Vec<(i32, i32)> {
    let mut aus = plaetze.to_vec(); let mut belegt: HashSet<(i32, i32)> = v.iter().zip(plaetze).filter(|(e, _)| !wahl.contains(&e.id)).map(|x| *x.1).collect();
    for (i, e) in v.iter().enumerate().filter(|(_, e)| wahl.contains(&e.id)) {
        let _ = e; let ziel = ((plaetze[i].0 + dx).clamp(0, r.spalten - 1), (plaetze[i].1 + dy).clamp(0, r.reihen - 1));
        let p = if belegt.contains(&ziel) { (0..r.spalten * r.reihen).map(|n| r.n(n)).filter(|p| !belegt.contains(p)).min_by_key(|p| (p.0 - ziel.0).pow(2) + (p.1 - ziel.1).pow(2)).unwrap_or(ziel) } else { ziel }; belegt.insert(p); aus[i] = p
    } aus
}
/// Freier Name im Ordner: „Bericht (2).pdf“
pub fn freier_name(ordner: &Path, name: &str) -> PathBuf {
    let frei = |p: &Path| std::fs::symlink_metadata(p).is_err(); let p = ordner.join(name); if frei(&p) { return p }
    let (stamm, endung) = match name.rfind('.').filter(|i| *i > 0) { Some(i) if !ordner.join(name).is_dir() => { let i = if name[..i].ends_with(".tar") { i - 4 } else { i }; name.split_at(i) } _ => (name, "") };
    (2..10_000).map(|n| ordner.join(format!("{stamm} ({n}){endung}"))).find(|p| frei(p)).unwrap_or(p)
}
/// Neuer Name aus dem Textfeld
pub fn name_erlaubt(n: &str) -> bool { !n.trim().is_empty() && n != "." && n != ".." && !n.contains('/') && !n.contains('\0') && n.len() <= 255 }
/// Neuer Name in einer Verknüpfung; Übersetzungen des alten Namens fallen weg
pub fn umbenannt(text: &str, name: &str) -> String {
    let name = name.replace('\\', "\\\\"); let (mut hier, mut fertig, mut aus) = (false, false, String::new());
    for z in text.lines() { if z.starts_with('[') { hier = z.trim() == "[Desktop Entry]" } if hier && z.starts_with("Name[") { continue } if hier && z.starts_with("Name=") { if !fertig { aus += &format!("Name={name}\n"); fertig = true } continue } aus += z; aus.push('\n') } aus
}
/// Verknüpfung auf etwas im Netz: Name und Inhalt der Datei. `None`, wenn die Adresse nichts zum Öffnen ist
pub fn netzverweis(adresse: &str) -> Option<(String, String)> {
    let (schema, rest) = adresse.split_once(":/")?; if adresse.contains(|c: char| c.is_control()) { return None } let klar = |s: &str| crate::zuletzt::pfad_aus_adresse(&format!("file:///{s}")).map(|p| p.to_string_lossy().trim_start_matches('/').to_string()).unwrap_or_else(|| s.into());
    let web = matches!(schema, "http" | "https"); if !web && !matches!(schema, "smb" | "sftp" | "fish" | "ftp" | "ftps" | "nfs" | "webdav" | "webdavs" | "dav" | "davs" | "mtp" | "kdeconnect" | "remote" | "arbeitsplatz") { return None }
    let teile: Vec<&str> = rest.split(['?', '#']).next().unwrap_or("").split('/').filter(|t| !t.is_empty()).collect(); let letzter = teile.last().map(|t| klar(if teile.len() == 1 { t.rsplit('@').next().unwrap_or(t) } else { t })).filter(|n| !n.trim().is_empty());
    let name = match schema { "remote" => crate::t("Netzwerk").to_string(), "arbeitsplatz" if teile.is_empty() => crate::t("Arbeitsplatz").into(), "kdeconnect" if teile.len() < 2 => crate::t("Handy").into(), "smb" if teile.is_empty() => crate::t("Netzwerk").into(), _ => letzter? }.replace(|c: char| c == '/' || c.is_control(), " ");
    let art = crate::arten::nach_namen(&name).filter(|_| !web && teile.len() > 1); let symbol = if web { "internet-web-browser".to_string() } else if let Some(a) = art { crate::arten::symbolname(&a) } else { match schema { "remote" => "folder-network", "arbeitsplatz" => "computer", "kdeconnect" | "mtp" => "smartphone", "smb" if teile.is_empty() => "folder-network", _ => "folder-remote" }.into() };
    let text = format!("[Desktop Entry]\nType=Link\nName={}\nIcon={symbol}\nURL={}\n", name.replace('\\', "\\\\"), adresse.replace('\\', "%5C")); Some((name, text))
}
/// KDE hängt Netzordner für andere Apps unter `/run/user/…/kio-fuse-…/smb/server/ordner` ein. Der Pfad gilt nur bis zum Abmelden, die Adresse dahinter immer.
pub fn dauerhaft(p: &Path) -> Option<String> {
    let mut t = p.strip_prefix("/run/user").ok()?.components(); t.next()?; if !t.next()?.as_os_str().to_string_lossy().starts_with("kio-fuse-") { return None }
    let (schema, server) = (t.next()?.as_os_str().to_string_lossy().into_owned(), t.next()?.as_os_str().to_string_lossy().into_owned()); let rest = crate::orte::adresse(&Path::new("/").join(t.as_path())); Some(format!("{schema}://{server}{}", rest.strip_prefix("file://")?.trim_end_matches('/')))
}
/// Adressen aus `text/uri-list`; anderes (etwa „--option“) gelangt nie als Angabe an ein Programm
pub fn adressen(t: &str) -> Vec<String> { t.lines().map(|z| z.trim()).filter(|z| z.split_once(":/").is_some_and(|(s, _)| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)))).map(str::to_string).collect() }
#[cfg(test)]
mod tests {
    use super::*;
    fn e(n: &str, art: Art, groesse: u64, zeit: u64) -> Eintrag { Eintrag { id: n.into(), pfad: PathBuf::from("/d").join(n), name: n.into(), symbol: String::new(), art, groesse, zeit, verknuepft: false } }
    fn namen(v: &[Eintrag]) -> Vec<&str> { v.iter().map(|e| e.id.as_str()).collect() }
    #[test] fn reihenfolge() {
        let mut v = vec![e("Bild 10.png", Art::Datei, 5, 1), e("Bild 2.png", Art::Datei, 9, 2), e("ähre.txt", Art::Datei, 1, 9), e("Zoo", Art::Ordner, 0, 0), e(":papierkorb", Art::Papierkorb, 0, 0), e(":l", Art::Laufwerk, 0, 0), e(":heim", Art::Heim, 0, 0), e(":arbeitsplatz", Art::Rechner, 0, 0)];
        sortieren(&mut v, Sortierung::Name); assert_eq!(namen(&v), [":arbeitsplatz", ":heim", ":papierkorb", ":l", "Zoo", "ähre.txt", "Bild 2.png", "Bild 10.png"]);
        sortieren(&mut v, Sortierung::Groesse); assert_eq!(namen(&v)[5..], ["Bild 2.png", "Bild 10.png", "ähre.txt"]); sortieren(&mut v, Sortierung::Datum); assert_eq!(namen(&v)[5], "ähre.txt"); sortieren(&mut v, Sortierung::Typ); assert_eq!(namen(&v)[7], "ähre.txt");
    }
    #[test] fn plaetze() {
        let r = Raster::neu(Symbolgroesse::Mittel, 1.0, 2.0 * RAND + 3.0 * 112.0, 2.0 * RAND + 2.0 * 108.0 + 5.0); assert_eq!((r.spalten, r.reihen), (3, 2)); let v = [e("a", Art::Datei, 0, 0), e("b", Art::Datei, 0, 0), e("c", Art::Datei, 0, 0), e("d", Art::Datei, 0, 0)];
        assert_eq!(verteilen(&v, &BTreeMap::new(), &r), [(0, 0), (0, 1), (1, 0), (1, 1)]);
        let alt = BTreeMap::from([("c".to_string(), (0, 0)), ("d".to_string(), (0, 0)), ("a".to_string(), (9, 9))]); assert_eq!(verteilen(&v, &alt, &r), [(0, 1), (1, 0), (0, 0), (1, 1)]);
        let p = [(0, 0), (0, 1), (1, 0), (1, 1)]; let w = HashSet::from(["a".to_string(), "b".to_string()]); assert_eq!(verschieben(&v, &p, &w, 2, 0, &r), [(2, 0), (2, 1), (1, 0), (1, 1)]);
        let w = HashSet::from(["a".to_string()]); assert_eq!(verschieben(&v, &p, &w, 1, 0, &r)[0], (0, 0)); assert_eq!(r.platz(-5.0, 9999.0), (0, 1)); assert_eq!(r.platz(RAND + 113.0, RAND), (1, 0));
        // Mehr Einträge als Plätze: es geht rechts weiter, nichts stürzt ab
        let viele: Vec<Eintrag> = (0..9).map(|i| e(&i.to_string(), Art::Datei, 0, 0)).collect(); assert_eq!(verteilen(&viele, &BTreeMap::new(), &r)[8], (4, 0)); let alle = (0..9).map(|i| i.to_string()).collect(); assert_eq!(verschieben(&viele, &verteilen(&viele, &BTreeMap::new(), &r), &alle, 1, 1, &r).len(), 9);
    }
    #[test] fn ordner_lesen() {
        let o = std::env::temp_dir().join(format!("sx-tisch-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("Ordner.d")).unwrap(); let w = |n: &str, t: &str| std::fs::write(o.join(n), t).unwrap();
        w("a.txt", "x"); w(".weg", ""); w("b.part", ""); w(":papierkorb", ""); w("s.desktop", "[Desktop Entry]\nType=Application\nName=Steam\nIcon=steam\nExec=steam\n"); w("l.desktop", "[Desktop Entry]\nType=Link\nName=Web\nURL=https://x\nIcon=globe\n"); w("kaputt.desktop", "nichts"); std::os::unix::fs::symlink("/gibt/es/nicht", o.join("tot")).unwrap();
        let mut v = lesen(&o); sortieren(&mut v, Sortierung::Name); assert_eq!(v.iter().map(|e| (e.id.as_str(), e.name.as_str(), e.art)).collect::<Vec<_>>(), [("Ordner.d", "Ordner.d", Art::Ordner), ("./:papierkorb", ":papierkorb", Art::Datei), ("a.txt", "a.txt", Art::Datei), ("kaputt.desktop", "kaputt.desktop", Art::Datei), ("s.desktop", "Steam", Art::App), ("tot", "tot", Art::Datei), ("l.desktop", "Web", Art::App)]);
        w("x.tar.gz", ""); assert_eq!(freier_name(&o, "a.txt"), o.join("a (2).txt")); assert_eq!(freier_name(&o, "Ordner.d"), o.join("Ordner.d (2)")); assert_eq!(freier_name(&o, "x.tar.gz"), o.join("x (2).tar.gz")); assert_eq!(freier_name(&o, "tot"), o.join("tot (2)")); assert_eq!(freier_name(&o, "neu"), o.join("neu")); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn ordner_wie_in_dolphin() {
        let o = std::env::temp_dir().join(format!("sx-farbe-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); for d in ["rot", "bild", "schlicht"] { std::fs::create_dir_all(o.join(d)).unwrap() }
        std::fs::write(o.join("rot/.directory"), "[Dolphin]\nIcon=falsch\n[Desktop Entry]\nIcon=folder-red\n").unwrap(); std::fs::write(o.join("bild/.directory"), "[Desktop Entry]\nIcon=./x.png\n").unwrap(); std::os::unix::fs::symlink(o.join("rot"), o.join("zu rot")).unwrap();
        let v = lesen(&o); let s = |n: &str| v.iter().find(|e| e.id == n).map(|e| e.symbol.clone()).unwrap(); assert_eq!([s("rot"), s("zu rot"), s("schlicht")], ["folder-red", "folder-red", ""]); assert_eq!(s("bild"), o.join("bild/x.png").to_string_lossy()); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn verweise_ins_netz() {
        let (n, t) = netzverweis("smb://anna@nas/Gemeinsame%20Daten/Büro").unwrap(); assert_eq!(n, "Büro"); assert!(t.contains("Type=Link\nName=Büro\nIcon=folder-remote\nURL=smb://anna@nas/Gemeinsame%20Daten/Büro\n"));
        let name = |a: &str| netzverweis(a).map(|x| x.0); assert_eq!([name("smb://nas/a%20b/"), name("smb://user@nas/"), name("smb:/"), name("https://x.ch/a/b?c=/d")].map(|n| n.unwrap()), ["a b", "nas", "Netzwerk", "b"]); assert!(netzverweis("smb://nas/x/Bericht.pdf").unwrap().1.contains("Icon=application-pdf"));
        for a in ["javascript:/x", "file:///etc", "trash:/", "smb://nas/a\nExec=x", "nichts"] { assert!(name(a).is_none(), "{a}") } assert!(!name("smb://nas/a%0AExec%3Dx").unwrap().contains('\n'));
        assert_eq!(dauerhaft(Path::new("/run/user/1000/kio-fuse-AbC/smb/anna@nas/Daten/a b")).unwrap(), "smb://anna@nas/Daten/a%20b"); assert!(dauerhaft(Path::new("/run/user/1000/gvfs/x/y")).is_none()); assert!(dauerhaft(Path::new("/home/a")).is_none());
        assert_eq!(umbenannt("[Desktop Entry]\nName=Alt\nName[de]=Alt\nURL=x\n[A]\nName=bleibt\n", "Neu"), "[Desktop Entry]\nName=Neu\nURL=x\n[A]\nName=bleibt\n");
    }
    #[test] fn texte() { assert!(name_erlaubt("ä b.txt")); for n in ["", "  ", ".", "..", "a/b"] { assert!(!name_erlaubt(n), "{n}") } assert_eq!(adressen("# x\r\nfile:///a%20b\r\n\r\nfile:///c\n"), ["file:///a%20b", "file:///c"]); }
}
