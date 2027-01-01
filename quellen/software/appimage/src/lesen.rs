// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ein AppImage ansehen, ohne es auszuführen: Kopf (ELF), angehängtes Dateisystem (SquashFS), Startdatei, Logo und Update-Angaben.
//! Alles darin ist fremd: Jede Menge ist begrenzt, nichts wird ausgepackt, Pfade gelten nur innerhalb der Datei.
use crate::Fehler;
use backhand::{FilesystemReader, InnerNode};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs::File, io::{BufReader, Read, Seek, SeekFrom}, os::unix::fs::FileExt, path::{Component, Path, PathBuf}};

/// Kein sinnvolles AppImage ist grösser
pub const MAX: u64 = 8 << 30;
const MAX_TEXT: u64 = 1 << 20;
const MAX_BILD: u64 = 4 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inhalt {
    pub name: String,
    /// Name ohne Übersetzung
    pub urname: String,
    /// Name der Startdatei im AppImage, daran erkennt man dieselbe App wieder
    pub kennung: String,
    pub version: String,
    pub kurz: String,
    /// Startdatei im Original, `None` bei unbekanntem Dateisystem
    pub starter: Option<String>,
    pub bild: Option<Bild>,
    /// Update-Angabe aus dem Kopf, siehe `quelle::aus_kopf`
    pub quelle: String,
    /// Update-Angabe von Programmen auf Electron-Grundlage, der Inhalt von `app-update.yml`
    pub electron: String,
    /// Adressen aus der Beschreibung des Herstellers: Webseite, Quelltext
    pub adressen: Vec<String>,
    pub hersteller: String,
    pub lizenz: String,
    pub sha256: String,
    pub groesse: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bild { pub svg: bool, pub daten: Vec<u8> }

/// Abschnitt im ELF-Kopf: Lage und Länge
pub type Teile = HashMap<String, (u64, u64)>;
pub struct Kopf { pub teile: Teile, /// Ende des Programms, dahinter liegt das Dateisystem
    pub ende: u64, pub bogen: u16 }

fn zahl(b: &[u8], i: usize, n: usize) -> u64 { b.get(i..i + n).map_or(0, |x| x.iter().rev().fold(0, |a, y| a << 8 | u64::from(*y))) }
/// Kopf eines AppImage. Ohne das Kennzeichen „AI“ ist es keines.
pub fn kopf(f: &File) -> Result<Kopf, Fehler> {
    let laenge = f.metadata()?.len();
    let mut k = [0u8; 64]; f.read_exact_at(&mut k, 0).map_err(|_| Fehler::Datei)?;
    if !k.starts_with(b"\x7fELF") || &k[8..10] != b"AI" || k[5] != 1 || laenge > MAX { return Err(Fehler::Datei) }
    // Typ 1 (ISO 9660) baut seit Jahren niemand mehr
    if k[10] != 2 { return Err(Fehler::Datei) }
    let gross = k[4] == 2; let bogen = zahl(&k, 18, 2) as u16;
    // x86-64 und die alten 32-Bit-Programme laufen, alles andere nicht
    if !matches!(bogen, 62 | 3) { return Err(Fehler::Architektur) }
    let (tafel, je, n, namen) = if gross { (zahl(&k, 40, 8), zahl(&k, 58, 2), zahl(&k, 60, 2), zahl(&k, 62, 2)) } else { (zahl(&k, 32, 4), zahl(&k, 46, 2), zahl(&k, 48, 2), zahl(&k, 50, 2)) };
    let groesse = je * n;
    if !(40..=128).contains(&je) || tafel == 0 || tafel.checked_add(groesse).is_none_or(|e| e > laenge) { return Err(Fehler::Datei) }
    let mut t = vec![0u8; groesse as usize]; f.read_exact_at(&mut t, tafel)?;
    let lage = |i: u64| { let a = (i * je) as usize; if gross { (zahl(&t, a, 4), zahl(&t, a + 4, 4), zahl(&t, a + 24, 8), zahl(&t, a + 32, 8)) } else { (zahl(&t, a, 4), zahl(&t, a + 4, 4), zahl(&t, a + 16, 4), zahl(&t, a + 20, 4)) } };
    let (_, _, o, l) = lage(namen.min(n.saturating_sub(1)));
    let mut worte = vec![0u8; l.min(1 << 16) as usize]; f.read_exact_at(&mut worte, o)?;
    let mut teile = Teile::new(); let mut ende = tafel + groesse;
    for i in 0..n {
        let (w, art, o, l) = lage(i);
        // Art 8 belegt nichts in der Datei
        if art == 8 { continue }
        let Some(e) = o.checked_add(l).filter(|e| *e <= laenge) else { return Err(Fehler::Datei) };
        ende = ende.max(e);
        let name: Vec<u8> = worte.iter().skip(w as usize).take_while(|b| **b != 0).take(40).copied().collect();
        teile.insert(String::from_utf8_lossy(&name).into_owned(), (o, l));
    }
    Ok(Kopf { teile, ende, bogen })
}
/// Text eines Abschnitts bis zum ersten Nullbyte
pub fn abschnitt(f: &File, t: &Teile, name: &str) -> String {
    let Some((o, l)) = t.get(name) else { return String::new() };
    let mut b = vec![0u8; (*l).min(1 << 16) as usize];
    if f.read_exact_at(&mut b, *o).is_err() { return String::new() }
    b.truncate(b.iter().position(|x| *x == 0).unwrap_or(b.len()));
    String::from_utf8(b).unwrap_or_default().trim().to_string()
}
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn summe(p: &Path) -> Result<String, Fehler> { let mut h = Sha256::new(); std::io::copy(&mut File::open(p)?, &mut h)?; Ok(hex(&h.finalize())) }
/// Schnell und ohne Lesen des Inhalts
pub fn ist(p: &Path) -> bool { File::open(p).is_ok_and(|f| { let mut k = [0u8; 11]; f.read_exact_at(&mut k, 0).is_ok() && k.starts_with(b"\x7fELF") && &k[8..11] == b"AI\x02" }) }

pub fn lesen(p: &Path) -> Result<Inhalt, Fehler> {
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file()) { return Err(Fehler::Datei) }
    let mut f = File::open(p)?; let k = kopf(&f)?;
    let mut i = Inhalt { quelle: abschnitt(&f, &k.teile, ".upd_info"), groesse: f.metadata()?.len(), ..Default::default() };
    let mut h = Sha256::new(); f.seek(SeekFrom::Start(0))?; std::io::copy(&mut f, &mut h)?; i.sha256 = hex(&h.finalize());
    let datei = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Was die Bibliothek an einer kaputten Datei zu Fall bringt, darf Sui-Software nicht mitreissen
    let innen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| innen(&f, k.ende, &mut i)));
    if !matches!(innen, Ok(Some(()))) && !unbekannt(&f, k.ende) { return Err(Fehler::Datei) }
    let (name, version) = aus_dateiname(&datei);
    if i.name.is_empty() { i.name = name }
    if i.urname.is_empty() { i.urname = i.name.clone() }
    if i.kennung.is_empty() { i.kennung = i.name.clone() }
    if i.version.is_empty() { i.version = version }
    Ok(i)
}
/// Neuere Dateisysteme (DwarFS) kennt niemand ausser dem AppImage selbst: Es lässt sich einrichten, nur ohne Logo und Beschreibung
fn unbekannt(f: &File, ab: u64) -> bool { let mut b = [0u8; 6]; f.read_exact_at(&mut b, ab).is_ok() && &b == b"DWARFS" }

/// Pfad innerhalb des Dateisystems auflösen, ohne je hinauszukommen
fn normal(p: &Path) -> PathBuf {
    let mut a = PathBuf::from("/");
    for c in p.components() { match c { Component::Normal(n) => a.push(n), Component::ParentDir => { a.pop(); } _ => {} } }
    a
}
fn innen(f: &File, ab: u64, i: &mut Inhalt) -> Option<()> {
    let fs = FilesystemReader::from_reader_with_offset(BufReader::new(f.try_clone().ok()?), ab).map_err(|e| eprintln!("AppImage: {e}")).ok()?;
    let alle: HashMap<&Path, &InnerNode<_>> = fs.files().take(400_000).map(|n| (n.fullpath.as_path(), &n.inner)).collect();
    let holen = |p: &Path, max: u64| -> Option<Vec<u8>> {
        let mut p = normal(p);
        for _ in 0..8 {
            match alle.get(p.as_path())? {
                InnerNode::Symlink(l) => { let z = if l.link.is_absolute() { l.link.clone() } else { p.parent()?.join(&l.link) }; p = normal(&z) }
                InnerNode::File(d) => { if d.file_len() as u64 > max { return None } let mut b = Vec::new(); fs.file(d).reader().take(max).read_to_end(&mut b).ok()?; return Some(b) }
                _ => return None,
            }
        }
        None
    };
    // Die Startdatei liegt laut Vorschrift zuoberst
    let mut oben: Vec<&Path> = alle.keys().copied().filter(|p| p.parent() == Some(Path::new("/")) && p.extension().is_some_and(|e| e == "desktop")).collect(); oben.sort();
    let (pfad, text) = oben.iter().find_map(|p| Some((*p, String::from_utf8(holen(p, MAX_TEXT)?).ok()?)).filter(|(_, t)| t.contains("[Desktop Entry]")))?;
    i.kennung = pfad.file_stem()?.to_string_lossy().chars().filter(|c| !c.is_control()).take(100).collect();
    let w = |k: &str| wert(&text, k);
    let e = kern::desktop::aus_text(&text, kern::sprache::kuerzel())?;
    (i.name, i.kurz, i.version) = (e.name, e.kurz, kern::text::zeile(&w("X-AppImage-Version"), 40));
    i.urname = kern::text::zeile(&w("Name"), 80); let symbol = w("Icon");
    // Beschreibung des Herstellers
    for o in ["/usr/share/metainfo", "/usr/share/appdata"] {
        let mut v: Vec<&Path> = alle.keys().copied().filter(|p| p.parent() == Some(Path::new(o)) && p.extension().is_some_and(|e| e == "xml")).collect(); v.sort_by_key(|p| !p.to_string_lossy().contains(i.kennung.as_str()));
        if let Some(b) = v.first().and_then(|p| holen(p, MAX_TEXT)) { beschreibung(&b, i); break }
    }
    if let Some(p) = alle.keys().copied().filter(|p| p.ends_with("resources/app-update.yml")).min_by_key(|p| p.components().count()) { i.electron = holen(p, 1 << 16).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default() }
    // Logo: das grösste passende im Programm, sonst das Bild zuoberst
    let namen: Vec<String> = [symbol.rsplit('/').next().unwrap_or("").trim_end_matches(".png").trim_end_matches(".svg").to_string(), i.kennung.clone()].into_iter().filter(|s| !s.is_empty()).collect();
    let mut kandidaten: Vec<(u32, PathBuf)> = Vec::new();
    for n in &namen {
        kandidaten.push((900, format!("/usr/share/icons/hicolor/scalable/apps/{n}.svg").into())); kandidaten.push((950, format!("/{n}.svg").into()));
        for g in [512u32, 256, 128] { kandidaten.push((g, format!("/usr/share/icons/hicolor/{g}x{g}/apps/{n}.png").into())) }
        kandidaten.push((100, format!("/{n}.png").into()));
    }
    kandidaten.push((90, "/.DirIcon".into())); kandidaten.sort_by_key(|(g, _)| std::cmp::Reverse(*g));
    i.bild = kandidaten.iter().find_map(|(_, p)| holen(p, MAX_BILD).and_then(bild));
    i.starter = Some(text);
    Some(())
}
/// Zeichen, die in einer Adresse vorkommen
fn adresszeichen(b: u8) -> bool { b.is_ascii_alphanumeric() || b"-._~:/?#@!$&+,;=%{}".contains(&b) }
/// Alle https-Adressen in rohen Daten, auch in Text mit zwei Bytes je Zeichen (so legt Qt ihn ab)
pub fn adressen_in(b: &[u8], aus: &mut std::collections::BTreeSet<String>) {
    const KURZ: &[u8] = b"https://"; const WEIT: &[u8] = b"h\0t\0t\0p\0s\0:\0/\0/\0"; let mut i = 0;
    while i + KURZ.len() < b.len() && aus.len() < 20_000 {
        let Some(k) = b[i..].iter().position(|x| *x == b'h') else { return }; i += k; let weit = b[i..].starts_with(WEIT);
        if !weit && !b[i..].starts_with(KURZ) { i += 1; continue }
        let s: Vec<u8> = if weit { b[i..].chunks_exact(2).take(400).take_while(|z| z[1] == 0 && adresszeichen(z[0])).map(|z| z[0]).collect() } else { b[i..].iter().take(400).take_while(|x| adresszeichen(**x)).copied().collect() };
        i += s.len() * if weit { 2 } else { 1 }; if (12..400).contains(&s.len()) && let Ok(s) = String::from_utf8(s) { aus.insert(s.trim_end_matches(['.', ',', ';', ':', '!']).to_string()); }
    }
}
/// Adressen, die in den eigenen Programmdateien der App stehen. Ihre Hilfsbibliotheken bleiben aus dem Spiel: Dort stehen nur die Seiten anderer
pub fn eingebettet(p: &Path, schluessel: &str, bis: std::time::Instant) -> Vec<String> {
    let suche = || -> Option<std::collections::BTreeSet<String>> {
        let f = File::open(p).ok()?; let k = kopf(&f).ok()?; let fs = FilesystemReader::from_reader_with_offset(BufReader::new(f), k.ende).ok()?;
        let rang = |p: &Path, l: u64| -> Option<u8> {
            let (n, t) = (p.file_name()?.to_string_lossy().to_ascii_lowercase(), p.to_string_lossy().to_ascii_lowercase()); let eigen = einfach(&n).contains(schluessel);
            if l > 400 << 20 || l < 20 || n.ends_with(".qm") || n.ends_with(".png") || n.ends_with(".svg") || n.ends_with(".pak") { return None }
            if n == "app.asar" || n == "product.json" || n == "package.json" && t.matches("node_modules").count() == 0 { Some(0) } else if eigen && !n.contains(".so") { Some(1) } else if t.starts_with("/usr/bin/") || p.parent() == Some(Path::new("/")) && !t.ends_with("apprun") { Some(2) } else if eigen { Some(3) } else { None }
        };
        let mut v: Vec<(u8, u64, &backhand::SquashfsFileReader)> = fs.files().take(400_000).filter_map(|n| match &n.inner { InnerNode::File(d) => Some((rang(&n.fullpath, d.file_len() as u64)?, d.file_len() as u64, d)), _ => None }).collect(); v.sort_by_key(|x| (x.0, x.1));
        let (mut aus, mut rest) = (std::collections::BTreeSet::new(), 600u64 << 20);
        for (_, l, d) in v.into_iter().take(60) {
            if l > rest || std::time::Instant::now() > bis { break } rest -= l; let mut r = fs.file(d).reader(); let mut puffer = vec![0u8; 1 << 20]; let mut alt: Vec<u8> = Vec::new();
            loop { let n = r.read(&mut puffer).ok()?; if n == 0 || std::time::Instant::now() > bis { break } alt.extend_from_slice(&puffer[..n]); if alt.len() < 1 << 20 { continue } adressen_in(&alt, &mut aus); let ab = alt.len() - 800; alt.drain(..ab); }
            adressen_in(&alt, &mut aus);
        }
        Some(aus)
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(suche)).ok().flatten().unwrap_or_default().into_iter().collect()
}
/// Nur Buchstaben und Ziffern, klein: So lassen sich „kDrive“, „desktop-kDrive“ und „k-drive“ vergleichen
pub fn einfach(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
/// Art des Bildes nach dem Inhalt, nie nach dem Namen
fn bild(b: Vec<u8>) -> Option<Bild> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { return Some(Bild { svg: false, daten: b }) }
    let kopf = String::from_utf8_lossy(&b[..b.len().min(4096)]).into_owned();
    kopf.contains("<svg").then_some(Bild { svg: true, daten: b })
}
/// Wert aus dem Hauptabschnitt einer Startdatei
pub fn wert(t: &str, k: &str) -> String {
    let mut drin = false;
    for z in t.lines() { if z.starts_with('[') { drin = z.trim() == "[Desktop Entry]"; continue } if drin && let Some((a, b)) = z.split_once('=') && a.trim() == k { return b.trim().to_string() } }
    String::new()
}
/// AppStream: Version, Hersteller, Lizenz, Adressen
fn beschreibung(b: &[u8], i: &mut Inhalt) {
    use quick_xml::{Reader, events::Event};
    let mut r = Reader::from_reader(b); let mut buf = Vec::new(); let mut weg: Vec<String> = Vec::new(); let mut version = String::new();
    for _ in 0..200_000 {
        let e = r.read_event_into(&mut buf); let leer = matches!(e, Ok(Event::Empty(_)));
        match e {
            Ok(Event::Start(s) | Event::Empty(s)) => {
                let n = s.local_name().as_ref().to_string();
                if n == "release" && version.is_empty() { version = s.attributes().flatten().find(|a| a.key.as_ref() == "version").map(|a| a.value.to_string()).unwrap_or_default() }
                if !leer { weg.push(n) }
            }
            Ok(Event::End(_)) => { weg.pop(); }
            Ok(Event::Text(x)) => {
                let s = x.trim().to_string(); if s.is_empty() { buf.clear(); continue }
                match weg.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                    [_, "url"] => if let Some(a) = kern::text::webadresse(&s) && i.adressen.len() < 12 { i.adressen.push(a) },
                    [_, "project_license"] if i.lizenz.is_empty() => i.lizenz = kern::text::zeile(&s, 60),
                    [_, "developer", "name"] | [_, "developer_name"] if i.hersteller.is_empty() => i.hersteller = kern::text::zeile(&s, 60),
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    if i.version.is_empty() { i.version = kern::text::zeile(&version, 40) }
}
/// Teile eines Dateinamens, die eine Bauart nennen
pub const BOGEN: &[&str] = &["x86_64", "x86-64", "amd64", "x64", "i686", "i386", "aarch64", "arm64", "armv7l", "armhf"];
/// `Krita-5.3.1-x86_64.AppImage` → („Krita“, „5.3.1“)
pub fn aus_dateiname(n: &str) -> (String, String) {
    let mut s = n.to_string();
    if s.to_ascii_lowercase().ends_with(".appimage") { s.truncate(s.len() - 9) }
    // Kopien aus dem Browser: „App (1).AppImage“
    if let Some(i) = s.rfind(" (") && s.ends_with(')') { s.truncate(i) }
    for b in BOGEN { if let Some(i) = s.to_ascii_lowercase().find(b) { s.replace_range(i..i + b.len(), "") } }
    let (mut name, mut version) = (Vec::new(), String::new());
    for w in s.split(['-', '_', ' ']).filter(|w| !w.is_empty()) {
        let z = w.trim_start_matches(['v', 'V']);
        if version.is_empty() && z.starts_with(|c: char| c.is_ascii_digit()) && (z.contains('.') || !name.is_empty()) { version = z.trim_matches('.').into() } else if version.is_empty() && !["linux", "gnu", "appimage"].contains(&w.to_ascii_lowercase().as_str()) { name.push(w) }
    }
    let name = kern::text::zeile(name.join(" ").trim_matches('.'), 60);
    (if name.is_empty() { "AppImage".into() } else { name }, kern::text::zeile(&version, 40))
}
