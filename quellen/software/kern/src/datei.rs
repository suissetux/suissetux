// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Heruntergeladene Paketdateien ansehen, bevor jemand sie installiert: `.deb`, `.flatpak`, `.flatpakref`, `.flatpakrepo`.
//! Die Art ergibt sich aus dem Inhalt, nie aus der Endung. Alles Gelesene ist fremd: begrenzt, gekürzt, nichts wird ausgeführt.
use crate::{apt, auftrag::{Grund, Plan}, flatpak::{self, Ort, Rechte}, namen, plan, schutz, sprache, text};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, os::unix::fs::{DirBuilderExt, FileExt}, path::{Path, PathBuf}, process::Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dateiart { Deb, Buendel, Verweis, Quelle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler { Fehlt, Unbekannt, Architektur, System, OhneUnterschrift, Netz }

#[derive(Clone, Debug, PartialEq)]
pub struct Datei {
    pub pfad: PathBuf,
    pub art: Dateiart,
    /// Paketname, Flatpak-Kennung oder Name der Quelle
    pub kennung: String,
    pub name: String,
    pub version: String,
    pub kurz: String,
    pub hersteller: String,
    /// Rechnername, von dem die App laut Datei stammt
    pub von: String,
    pub flathub: bool,
    /// Laufzeit oder Zusatz, nichts zum Öffnen
    pub laufzeit: bool,
    pub laden: u64,
    pub belegt: u64,
    /// `None`: steht nicht in der Datei
    pub rechte: Option<Rechte>,
    pub bild: Option<Vec<u8>>,
    /// Prüfsumme des Inhalts (nur `.deb`): Der Dienst installiert genau das, was hier angesehen wurde
    pub abdruck: String,
    pub installiert: Option<String>,
    /// Installiert ist schon eine neuere Fassung
    pub aelter: bool,
}
impl Datei {
    fn neu(pfad: &Path, art: Dateiart, kennung: String) -> Self {
        Self { pfad: pfad.into(), art, name: kennung.clone(), kennung, version: String::new(), kurz: String::new(), hersteller: String::new(), von: String::new(), flathub: false, laufzeit: false, laden: 0, belegt: 0, rechte: None, bild: None, abdruck: String::new(), installiert: None, aelter: false }
    }
}

const FLATHUB: &str = "https://dl.flathub.org/repo";
const MAX_TEXT: u64 = 1 << 20;
const MAX_FELD: u64 = 2 << 20;
/// Kein sinnvolles Paket ist grösser; schützt vor endlosen Dateien
pub const MAX_DEB: u64 = 8 << 30;

/// Nimmt Pfad, `file:`-Adresse und `flatpak+https:`-Verweis (Knopf „Install“ auf flathub.org) entgegen
pub fn ort(a: &str) -> Option<String> {
    if a.len() > 4096 || a.contains(['\0', '\n', '\r']) { return None }
    if let Some(r) = a.strip_prefix("flatpak+https://") { return text::webadresse(&format!("https://{r}")).map(|_| a.to_string()) }
    if let Some(r) = a.strip_prefix("file://") {
        let r = r.strip_prefix("localhost").unwrap_or(r);
        return r.starts_with('/').then(|| entziffern(r)).flatten();
    }
    // Andere Adressen und Schalter sind keine Dateien
    if a.contains("://") || a.starts_with('-') || a.is_empty() { return None }
    let p = if a.starts_with('/') { PathBuf::from(a) } else { std::env::current_dir().ok()?.join(a) };
    // `appstream:…` und Tippfehler nicht für Dateien halten
    (a.starts_with('/') || p.is_file()).then(|| p.to_str().map(String::from)).flatten()
}
fn entziffern(s: &str) -> Option<String> {
    let (b, mut aus, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' { aus.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?); i += 3 } else { aus.push(b[i]); i += 1 }
    }
    String::from_utf8(aus).ok().filter(|s| !s.contains(['\0', '\n', '\r']))
}

/// Eigener Ordner für kurze Zwischenablagen, nur für diesen Benutzer lesbar
pub fn ablage() -> Option<PathBuf> {
    let o = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("suisoftware");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&o).ok()?;
    Some(o)
}

pub fn lesen(p: &Path) -> Result<Datei, Fehler> {
    // Nur echte Dateien: Eine Leitung oder ein Gerät würde beim Öffnen hängen
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file()) { return Err(Fehler::Fehlt) }
    let f = File::open(p).map_err(|_| Fehler::Fehlt)?;
    let mut kopf = [0u8; 32];
    let n = f.read_at(&mut kopf, 0).map_err(|_| Fehler::Fehlt)?;
    if kopf[..n].starts_with(b"!<arch>\ndebian-binary") { return deb(p, f) }
    if let Ok(b) = buendel(p, &f) { return b.and_then(|d| Ok(Datei { abdruck: summe(&f)?, ..d })) }
    let mut t = String::new();
    (&f).take(MAX_TEXT).read_to_string(&mut t).map_err(|_| Fehler::Unbekannt)?;
    let d = verweis(p, &t)?;
    // Mehr als gelesen wurde, darf auch nicht drinstehen
    if f.metadata().map_err(|_| Fehler::Fehlt)?.len() > MAX_TEXT { return Err(Fehler::Unbekannt) }
    Ok(Datei { abdruck: summe(&f)?, ..d })
}
fn summe(mut f: &File) -> Result<String, Fehler> {
    use std::io::Seek;
    let mut h = Sha256::new();
    f.rewind().and_then(|()| std::io::copy(&mut f, &mut h)).map_err(|_| Fehler::Fehlt)?;
    Ok(hex(&h.finalize()))
}

// ---- .deb ----
fn deb(p: &Path, mut f: File) -> Result<Datei, Fehler> {
    let groesse = f.metadata().map_err(|_| Fehler::Fehlt)?.len();
    if groesse > MAX_DEB { return Err(Fehler::Unbekannt) }
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|_| Fehler::Fehlt)?;
    let mut d = deb_felder(p)?;
    d.laden = groesse;
    d.abdruck = hex(&h.finalize());
    if let Some((eintrag, bild)) = deb_inhalt(p, &d.kennung) {
        if let Some(e) = eintrag {
            if !e.name.is_empty() { d.name = e.name }
            if !e.kurz.is_empty() { d.kurz = text::kuerzen_wort(&e.kurz, 110) }
        }
        d.bild = bild;
    }
    d.installiert = apt::installiert().remove(&d.kennung);
    if let Some(alt) = &d.installiert { d.aelter = apt::befehl("dpkg").args(["--compare-versions", &d.version, "lt", alt]).status().is_ok_and(|s| s.success()) }
    Ok(d)
}
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
/// Angaben aus dem Paket, streng geprüft. Auch der Dienst liest sie so, bevor er etwas tut.
pub fn deb_felder(p: &Path) -> Result<Datei, Fehler> {
    let o = apt::befehl("dpkg-deb").arg("--field").arg(p).args(["Package", "Version", "Architecture", "Maintainer", "Installed-Size", "Homepage", "Description"]).output().map_err(|_| Fehler::Unbekannt)?;
    if !o.status.success() { return Err(Fehler::Unbekannt) }
    deb_aus(p, &String::from_utf8_lossy(&o.stdout))
}
fn deb_aus(p: &Path, t: &str) -> Result<Datei, Fehler> {
    let w = |k: &str| t.lines().find_map(|z| z.strip_prefix(k)?.strip_prefix(':')).map(str::trim).unwrap_or("");
    let (name, version) = (w("Package"), w("Version"));
    if !namen::paket(name) || version.is_empty() || version.len() > 100 || !version.bytes().all(|b| b.is_ascii_alphanumeric() || b".+-~:".contains(&b)) { return Err(Fehler::Unbekannt) }
    if !matches!(w("Architecture"), "amd64" | "i386" | "all") { return Err(Fehler::Architektur) }
    // Teile von SuisseTux kommen nur aus den geprüften Quellen, nie aus einer Datei
    if schutz::fest(name) { return Err(Fehler::System) }
    let mut d = Datei::neu(p, Dateiart::Deb, name.into());
    d.version = version.into();
    d.kurz = text::kuerzen_wort(&text::zeile(w("Description"), 200), 110);
    d.hersteller = text::zeile(w("Maintainer").split('<').next().unwrap_or(""), 60);
    d.von = text::webadresse(w("Homepage")).map(|a| text::zeile(&apt::rechner(&a), 80)).unwrap_or_default();
    d.belegt = w("Installed-Size").parse::<u64>().unwrap_or(0).saturating_mul(1024);
    Ok(d)
}
/// Startdatei und Original-Logo aus dem Paket. Gelesen wird nur im Speicher, ausgepackt wird nichts.
fn deb_inhalt(p: &Path, paket: &str) -> Option<(Option<crate::desktop::Eintrag>, Option<Vec<u8>>)> {
    let mut kind = apt::befehl("dpkg-deb").arg("--fsys-tarfile").arg(p).stdout(Stdio::piped()).spawn().ok()?;
    // Ausgepackt kann ein kleines Paket riesig sein; nach 32 GB ist Schluss
    let r = kind.stdout.take().map(|aus| tar_inhalt(aus.take(32 << 30), paket));
    // Nach einem Abbruch ist die Leitung zu; dpkg-deb endet dann von selbst
    let _ = kind.wait();
    r
}
fn tar_inhalt(aus: impl Read, paket: &str) -> (Option<crate::desktop::Eintrag>, Option<Vec<u8>>) {
    let (mut starter, mut bilder, mut platz): (Vec<crate::desktop::Eintrag>, Vec<(String, Vec<u8>)>, u64) = (Vec::new(), Vec::new(), 64 << 20);
    let mut a = tar::Archive::new(aus);
    // Lange Namen stehen in einem eigenen Eintrag davor. `raw`: Der Baustein läse ihn sonst ohne Grenze in den Speicher, ein böses Paket füllte ihn ganz
    let mut lang: Option<Vec<u8>> = None;
    for e in a.entries().map(|e| e.raw(true)).into_iter().flatten().take(400_000) {
        let Ok(e) = e else { break };
        let art = e.header().entry_type();
        if art.is_gnu_longname() {
            let mut b = Vec::new();
            if e.size() > 4096 || e.take(4096).read_to_end(&mut b).is_err() { break }
            while b.last() == Some(&0) { b.pop(); }
            lang = Some(b);
            continue
        }
        if art.is_gnu_longlink() { continue }
        let name = lang.take().unwrap_or_else(|| e.path_bytes().into_owned());
        if !art.is_file() { continue }
        let n = String::from_utf8_lossy(&name).trim_start_matches("./").to_string();
        let g = e.size();
        if n.starts_with("usr/share/applications/") && n.ends_with(".desktop") && g < 200_000 && starter.len() < 20 {
            let mut t = Vec::new();
            if e.take(200_000).read_to_end(&mut t).is_ok() && let Some(d) = crate::desktop::aus_text(&String::from_utf8_lossy(&t), sprache::kuerzel()) { starter.push(d) }
        } else if (n.ends_with(".png") || n.ends_with(".svg")) && (200..MAX_FELD).contains(&g) && g <= platz && bildwert(&n, "", paket) > 0 {
            let mut b = Vec::new();
            if e.take(MAX_FELD).read_to_end(&mut b).is_ok() { platz -= g; bilder.push((n, b)) }
        }
    }
    // Die sichtbare Startdatei mit dem kürzesten Namen ist die Hauptapp, die übrigen sind Zusätze
    let s = starter.into_iter().filter(|e| !e.befehl.is_empty()).min_by_key(|e| (!e.sichtbar, e.name.chars().count()));
    let symbol = s.as_ref().map(|e| e.symbol.clone()).unwrap_or_default();
    let bild = bilder.into_iter().max_by_key(|(n, b)| (bildwert(n, &symbol, paket), b.len())).map(|(_, b)| b);
    (s, bild)
}
/// Wie gut passt ein Bild als Logo? 0: gar nicht. `symbol` aus der Startdatei zählt am meisten.
fn bildwert(pfad: &str, symbol: &str, paket: &str) -> u32 {
    let klein = pfad.to_ascii_lowercase();
    let name = klein.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or("", |x| x.0);
    let s = symbol.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let s = s.strip_suffix(".png").or_else(|| s.strip_suffix(".svg")).unwrap_or(&s);
    let kurz = paket.split('-').next().unwrap_or(paket);
    let mut w = 0;
    if !s.is_empty() && (name == s || klein.trim_start_matches('/') == symbol.trim_start_matches('/').to_ascii_lowercase()) { w += 1000 }
    if (klein.contains("/icons/") && klein.contains("/apps/")) || klein.contains("/pixmaps/") { w += 200 }
    if name.contains(kurz) { w += 100 }
    if name.starts_with("logo") || name.starts_with("icon") || name.contains("product_logo") || name.ends_with("logo") { w += 60 }
    if w == 0 { return 0 }
    // Einfarbige und Leistensymbole sind nicht das Logo
    if ["symbolic", "mono", "tray", "status", "indicator"].iter().any(|x| klein.contains(x)) { return if w >= 1000 { 100 } else { 1 } }
    let gross = klein.split(|c: char| !c.is_ascii_digit()).filter_map(|z| z.parse::<u32>().ok()).filter(|z| (16..=1024).contains(z)).max().unwrap_or(0);
    w + if klein.ends_with(".svg") { 30 } else { match gross { 128..=512 => 40, 513.. => 20, 64..=127 => 10, _ => 0 } }
}
/// Was apt mit dieser Datei täte (ändert nichts). Massgebend ist später die gleiche Prüfung im Dienst.
pub fn deb_plan(p: &Path) -> Result<Plan, Grund> {
    // apt deutet Sonderzeichen und Endungen im Namen; über eine Verknüpfung bekommt es immer denselben schlichten Namen
    let v = ablage().ok_or(Grund::Fehlgeschlagen)?.join(format!("ansehen-{}.deb", std::process::id()));
    let _ = std::fs::remove_file(&v);
    std::os::unix::fs::symlink(p, &v).map_err(|_| Grund::Fehlgeschlagen)?;
    let o = apt::befehl("apt-get").args(["-s", "-y", "-q", "-o", "Debug::NoLocking=1", "install"]).arg(&v).stderr(Stdio::piped()).output();
    let _ = std::fs::remove_file(&v);
    let o = o.map_err(|_| Grund::Fehlgeschlagen)?;
    let t = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if !o.status.success() { return Err(if t.contains("unmet dependencies") || t.contains("Unable to satisfy") { Grund::Unvertraeglich } else { plan::grund(&t) }) }
    let mut p = plan::lesen(&t);
    p.geschuetzt = schutz::verletzt(&p, "");
    let g = apt::zeigen(&p.neu.iter().chain(&p.hoch).map(|x| x.name.clone()).collect::<Vec<_>>());
    for x in p.neu.iter_mut().chain(&mut p.hoch) { x.groesse = g.get(x.name.split(':').next().unwrap_or("")).map_or(0, |a| a.laden); p.laden += x.groesse }
    Ok(p)
}

// ---- .flatpakref und .flatpakrepo ----
/// Ergänzt die Herkunft um eine Laufzeitquelle, die weder Flathub noch der Anbieter selbst ist
fn fremde_laufzeit(adresse: &str, von: &mut String) -> bool {
    let r = text::zeile(&apt::rechner(adresse), 80); if adresse.is_empty() || r == "dl.flathub.org" || r == *von { return false }
    let r = if r.is_empty() { text::zeile(adresse, 80) } else { r }; if von.is_empty() { *von = r } else { *von = format!("{von}, {r}") } true
}
fn verweis(p: &Path, t: &str) -> Result<Datei, Fehler> {
    let mut gruppe = "";
    let mut felder: Vec<(&str, &str)> = Vec::new();
    for z in t.lines().map(str::trim) {
        // Eine zweite Gruppe oder ein doppelter Schlüssel: Flatpak könnte etwas anderes lesen als wir anzeigen
        if z.starts_with('[') { if !gruppe.is_empty() { return Err(Fehler::Unbekannt) } gruppe = z; continue }
        if gruppe.is_empty() && !z.is_empty() && !z.starts_with('#') { return Err(Fehler::Unbekannt) }
        if let Some((k, w)) = z.split_once('=') { let k = k.trim(); if felder.iter().any(|f| f.0 == k) { return Err(Fehler::Unbekannt) } felder.push((k, w.trim())) }
    }
    let w = |k: &str| felder.iter().find(|(n, _)| *n == k).map_or("", |(_, w)| *w);
    let art = match gruppe { "[Flatpak Ref]" => Dateiart::Verweis, "[Flatpak Repo]" => Dateiart::Quelle, _ => return Err(Fehler::Unbekannt) };
    let adresse = text::webadresse(w("Url")).filter(|a| a.starts_with("https://")).ok_or(Fehler::Unbekannt)?;
    let flathub = adresse.trim_end_matches('/') == FLATHUB;
    // Ohne Schlüssel liesse sich nie prüfen, von wem die App kommt
    if !flathub && w("GPGKey").len() < 100 { return Err(Fehler::OhneUnterschrift) }
    let mut von = text::zeile(&apt::rechner(&adresse), 80);
    // Fehlt die Laufzeit, richtet Flatpak auch deren Quelle ein. Eine fremde soll man vorher sehen
    let laufzeit = art == Dateiart::Verweis && fremde_laufzeit(w("RuntimeRepo"), &mut von);
    let kennung = if art == Dateiart::Verweis { w("Name").to_string() } else if flathub { "flathub".into() } else { quellname(p, w("Title"), &von) };
    if art == Dateiart::Verweis && !namen::flatpak(&kennung) { return Err(Fehler::Unbekannt) }
    let mut d = Datei::neu(p, art, kennung);
    if let Some(n) = Some(text::zeile(w("Title"), 60)).filter(|n| !n.is_empty() && !n.contains(&d.kennung)) { d.name = n }
    d.kurz = text::kuerzen_wort(&text::zeile(w(if w("Comment").is_empty() { "Description" } else { "Comment" }), 200), 110);
    (d.von, d.flathub, d.laufzeit) = (von, flathub && !laufzeit, w("IsRuntime").eq_ignore_ascii_case("true"));
    d.installiert = if art == Dateiart::Quelle { flatpak::quellen().iter().any(|(n, a, o)| *o == Ort::System && (*n == d.kennung || a.trim_end_matches('/') == adresse.trim_end_matches('/'))).then(String::new) } else { da(&d.kennung) };
    Ok(d)
}
fn da(kennung: &str) -> Option<String> { flatpak::installiert().into_iter().find(|e| e.kennung == kennung).map(|e| e.version) }
/// Kurzname für Flatpak: `Meine Quelle.flatpakrepo` → `meine-quelle`
fn quellname(p: &Path, titel: &str, von: &str) -> String {
    let rein = |s: &str| text::falten(s).split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("-").chars().take(40).collect::<String>().trim_matches('-').to_string();
    // Browser hängen bei gleichen Namen „(1)“ an, darum zuerst der Titel
    [titel, &p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), von].iter().map(|s| rein(s)).find(|s| !s.is_empty() && s != "flathub").unwrap_or_else(|| "quelle".into())
}

// ---- .flatpak (Bündel): ein GVariant `(a{sv}…)`, dessen erstes Feld die Angaben enthält ----
struct Stueck<'a> { f: &'a File, von: u64, lang: u64 }
impl Stueck<'_> {
    fn holen(&self, ab: u64, n: u64) -> Option<Vec<u8>> {
        if ab.checked_add(n)? > self.lang || n > MAX_FELD { return None }
        let mut b = vec![0; n as usize];
        self.f.read_exact_at(&mut b, self.von + ab).ok()?;
        Some(b)
    }
    /// Breite der Längenangaben am Ende eines Behälters
    fn breite(&self) -> u64 { match self.lang { 0..=0xff => 1, 0x100..=0xffff => 2, 0x1_0000..=0xffff_ffff => 4, _ => 8 } }
    fn zahl(&self, ab: u64) -> Option<u64> { Some(self.holen(ab, self.breite())?.iter().rev().fold(0, |s, b| s << 8 | *b as u64)) }
    fn teil(&self, ab: u64, bis: u64) -> Option<Self> { (ab <= bis && bis <= self.lang).then(|| Self { f: self.f, von: self.von + ab, lang: bis - ab }) }
}
const FELDER: &[&str] = &["ref", "metadata", "origin", "runtime-repo", "installed-size", "appdata", "icon-128", "icon-64"];
fn felder(f: &File) -> Option<Vec<(String, String, Vec<u8>)>> {
    let alles = Stueck { f, von: 0, lang: f.metadata().ok()?.len() };
    let b = alles.breite();
    let v = alles.teil(0, alles.zahl(alles.lang.checked_sub(b)?)?)?;
    let b = v.breite();
    let tabelle = v.zahl(v.lang.checked_sub(b)?)?;
    let zahl = v.lang.checked_sub(tabelle)? / b;
    if zahl == 0 || zahl > 10_000 { return None }
    let (mut aus, mut ab) = (Vec::new(), 0u64);
    for i in 0..zahl {
        let bis = v.zahl(tabelle + i * b)?;
        let e = v.teil(ab.next_multiple_of(8), bis)?;
        ab = bis;
        let ende = e.zahl(e.lang.checked_sub(e.breite())?)?;
        if !(2..=200).contains(&ende) { continue }
        let name = String::from_utf8(e.holen(0, ende - 1)?).ok()?;
        if !FELDER.contains(&name.as_str()) { continue }
        let w = e.teil(ende.next_multiple_of(8), e.lang - e.breite())?;
        let Some(mut roh) = w.holen(0, w.lang) else { continue };
        let art = String::from_utf8(roh.split_off(roh.iter().rposition(|b| *b == 0)?)).ok()?;
        aus.push((name, art[1..].to_string(), roh));
    }
    Some(aus)
}
/// Aussen `Err`: kein Bündel. Innen: ein Bündel, aber nicht für diesen Computer.
fn buendel(p: &Path, f: &File) -> Result<Result<Datei, Fehler>, ()> {
    let v = felder(f).ok_or(())?;
    let wert = |n: &str, a: &str| v.iter().find(|x| x.0 == n && x.1 == a).map(|x| x.2.as_slice());
    let wort = |n: &str| wert(n, "s").map(|b| String::from_utf8_lossy(b.strip_suffix(b"\0").unwrap_or(b)).into_owned());
    let r = wort("ref").ok_or(())?;
    let t: Vec<&str> = r.split('/').collect();
    let [art, kennung, architektur, _] = t[..] else { return Err(()) };
    if !matches!(art, "app" | "runtime") || !namen::flatpak(kennung) { return Err(()) }
    if architektur != "x86_64" { return Ok(Err(Fehler::Architektur)) }
    let mut d = Datei::neu(p, Dateiart::Buendel, kennung.into());
    d.laufzeit = art == "runtime";
    d.laden = f.metadata().map_or(0, |m| m.len());
    d.belegt = wert("installed-size", "t").and_then(|b| b.try_into().ok()).map_or(0, u64::from_be_bytes);
    d.rechte = wort("metadata").map(|m| flatpak::rechte_aus(&m));
    d.von = wort("origin").and_then(|o| text::webadresse(&o)).map(|a| text::zeile(&apt::rechner(&a), 80)).unwrap_or_default();
    // Von dort holt Flatpak eine fehlende Laufzeit; Unbekanntes soll man sehen
    fremde_laufzeit(&wort("runtime-repo").unwrap_or_default(), &mut d.von);
    d.bild = wert("icon-128", "ay").or_else(|| wert("icon-64", "ay")).map(<[u8]>::to_vec);
    if let Some(a) = wert("appdata", "ay").and_then(|b| crate::flathub::lesen(&apt::gz(b), sprache::kuerzel()).into_iter().next()) {
        if !a.name.is_empty() { d.name = text::zeile(&a.name, 60) }
        d.kurz = text::kuerzen_wort(&a.kurz, 110);
        d.hersteller = text::zeile(&a.hersteller, 60);
        d.version = a.angebote.first().map(|x| text::zeile(&x.version, 40)).unwrap_or_default();
    }
    d.installiert = da(&d.kennung);
    Ok(Ok(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn datei(name: &str, b: &[u8]) -> PathBuf {
        let o = std::env::temp_dir().join(format!("suisoftware-datei-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        std::fs::write(o.join(name), b).unwrap();
        o.join(name)
    }
    #[test]
    fn orte() {
        assert_eq!(ort("file:///home/a/Meine%20App%20%281%29.deb").as_deref(), Some("/home/a/Meine App (1).deb"));
        assert_eq!(ort("file://localhost/x/%C3%A4.flatpak").as_deref(), Some("/x/ä.flatpak"));
        assert_eq!(ort("/tmp/a b.deb").as_deref(), Some("/tmp/a b.deb"));
        assert_eq!(ort("flatpak+https://dl.flathub.org/repo/appstream/org.a.B.flatpakref").as_deref(), Some("flatpak+https://dl.flathub.org/repo/appstream/org.a.B.flatpakref"));
        for s in ["", "-y", "--x", "http://a/b.deb", "file://rechner/x", "file:///a%0Ab", "file:///a%zz", "file:///a%2", "/a\nb", "gibt-es-nicht.deb", "appstream://org.kde.krita"] { assert_eq!(ort(s), None, "{s}") }
    }
    #[test]
    fn paketfelder() {
        let gut = "Package: discord\nVersion: 1:0.0.99-2\nArchitecture: amd64\nMaintainer: Discord <a@b.c>\nInstalled-Size: 1000\nHomepage: https://discord.com/x\nDescription: Chat\n lange Zeile\n";
        let d = deb_aus(Path::new("/x"), gut).unwrap();
        assert_eq!((d.kennung.as_str(), d.version.as_str(), d.kurz.as_str(), d.hersteller.as_str(), d.von.as_str(), d.belegt), ("discord", "1:0.0.99-2", "Chat", "Discord", "discord.com", 1_024_000));
        for (alt, neu, f) in [("discord", "sddm", Fehler::System), ("discord", "suissetux-desktop", Fehler::System), ("amd64", "arm64", Fehler::Architektur), ("discord", "-y", Fehler::Unbekannt), ("1:0.0.99-2", "1 -o x", Fehler::Unbekannt)] {
            assert_eq!(deb_aus(Path::new("/x"), &gut.replacen(alt, neu, 1)).unwrap_err(), f, "{neu}");
        }
        assert!(deb_aus(Path::new("/x"), "").is_err());
    }
    #[test]
    fn verweise() {
        let r = "[Flatpak Ref]\nName=org.keepassxc.KeePassXC\nBranch=stable\nTitle=org.keepassxc.KeePassXC from flathub\nIsRuntime=false\nUrl=https://dl.flathub.org/repo/\n";
        let d = verweis(Path::new("/x"), r).unwrap();
        assert_eq!((d.art, d.kennung.as_str(), d.name.as_str(), d.flathub), (Dateiart::Verweis, "org.keepassxc.KeePassXC", "org.keepassxc.KeePassXC", true));
        let fremd = r.replace("dl.flathub.org", "dl.flathub.org.evil.ch");
        assert_eq!(verweis(Path::new("/x"), &fremd), Err(Fehler::OhneUnterschrift));
        let d = verweis(Path::new("/x"), &format!("{fremd}GPGKey={}\n", "A".repeat(200))).unwrap();
        assert_eq!((d.flathub, d.von.as_str()), (false, "dl.flathub.org.evil.ch"));
        for s in ["", "hallo", "[Flatpak Ref]\nName=--user\nUrl=https://dl.flathub.org/repo/", "[Flatpak Ref]\nName=org.a.B\nUrl=http://dl.flathub.org/repo/", "[Flatpak Ref]\nName=org.a.B", "[Desktop Entry]\nName=org.a.B\nUrl=https://x.ch"] { assert_eq!(verweis(Path::new("/x"), s), Err(Fehler::Unbekannt), "{s}") }
        for s in ["[Flatpak Repo]\nUrl=https://x.ch", "Url=https://x.ch/repo/", "Name=org.b.C"] { assert_eq!(verweis(Path::new("/x"), &format!("{r}{s}\n")), Err(Fehler::Unbekannt), "{s}") }
        let l = |a: &str| { let d = verweis(Path::new("/x"), &format!("{r}RuntimeRepo={a}\n")).unwrap(); (d.flathub, d.von) }; assert_eq!(l("https://dl.flathub.org/repo/flathub.flatpakrepo"), (true, "dl.flathub.org".into())); assert_eq!(l("https://boese.ch/x.flatpakrepo"), (false, "dl.flathub.org, boese.ch".into()));
        let q = format!("[Flatpak Repo]\nTitle=Müllers Apps!\nUrl=https://apps.example.ch/repo\nGPGKey={}\n", "A".repeat(200));
        let d = verweis(Path::new("/x/y (1).flatpakrepo"), &q).unwrap();
        assert_eq!((d.art, d.kennung.as_str(), d.name.as_str()), (Dateiart::Quelle, "mullers-apps", "Müllers Apps!"));
        assert_eq!(quellname(Path::new("/x/--.flatpakrepo"), "Flathub", "a.ch"), "a-ch");
    }
    /// Baut `(a{sv}ay)` von Hand nach den Regeln von GVariant
    fn gebaut(v: &[(&str, &str, &[u8])]) -> Vec<u8> {
        let breite = |n: usize| if n < 0xff { 1 } else if n + 2 <= 0xffff { 2 } else { 4 };
        let zahl = |n: usize, b: usize| n.to_le_bytes()[..b].to_vec();
        let auf8 = |x: &mut Vec<u8>| while x.len() % 8 != 0 { x.push(0) };
        let (mut a, mut enden) = (Vec::new(), Vec::new());
        for (k, art, w) in v {
            let mut e = [k.as_bytes(), b"\0"].concat();
            let ende = e.len();
            auf8(&mut e);
            e.extend_from_slice(w);
            e.push(0);
            e.extend_from_slice(art.as_bytes());
            let b = breite(e.len());
            e.extend(zahl(ende, b));
            auf8(&mut a);
            a.extend(e);
            enden.push(a.len());
        }
        let b = if a.len() + enden.len() <= 0xff { 1 } else if a.len() + 2 * enden.len() <= 0xffff { 2 } else { 4 };
        for e in enden { a.extend(zahl(e, b)) }
        let ende = a.len();
        a.extend_from_slice(b"rest");
        let b = breite(a.len());
        a.extend(zahl(ende, b));
        a
    }
    #[test]
    fn buendel_lesen() {
        let meta = b"[Application]\nname=org.a.B\n[Context]\nshared=network;\nfilesystems=host;\n\0";
        let viel = vec![7u8; 90_000];
        for fuell in [&viel[..10], &viel[..]] {
            let b = gebaut(&[("flatpak", "u", &[0, 1, 2, 3]), ("ref", "s", b"app/org.a.B/x86_64/stable\0"), ("metadata", "s", meta), ("teil", "ay", fuell), ("installed-size", "t", &5_000_000u64.to_be_bytes()), ("origin", "s", b"https://apps.example.ch/repo\0")]);
            let d = lesen(&datei("gut.flatpak", &b)).unwrap();
            assert_eq!((d.art, d.kennung.as_str(), d.belegt, d.von.as_str()), (Dateiart::Buendel, "org.a.B", 5_000_000, "apps.example.ch"));
            assert_eq!(d.abdruck, hex(&Sha256::digest(&b)), "über die ganze Datei");
            assert_eq!(d.rechte, Some(Rechte { netz: true, alle_dateien: true, ..Default::default() }));
            // Abgeschnitten oder verändert: nie ein Absturz
            for n in (0..b.len()).step_by(b.len() / 60 + 1) { let _ = lesen(&datei("kurz.flatpak", &b[..n])); let mut k = b.clone(); k[n] ^= 0xff; let _ = lesen(&datei("kaputt.flatpak", &k)); }
        }
        assert_eq!(lesen(&datei("arm.flatpak", &gebaut(&[("ref", "s", b"app/org.a.B/aarch64/stable\0")]))), Err(Fehler::Architektur));
        assert_eq!(lesen(&datei("boese.flatpak", &gebaut(&[("ref", "s", b"app/--user/x86_64/stable\0")]))), Err(Fehler::Unbekannt));
        assert_eq!(lesen(&datei("leer.deb", b"")), Err(Fehler::Unbekannt));
        assert_eq!(lesen(Path::new("/dev/zero")), Err(Fehler::Fehlt));
        assert_eq!(lesen(Path::new("/")), Err(Fehler::Fehlt));
    }
    #[test]
    fn logo_im_paket() {
        let bild = |n: u8| vec![n; 300];
        let mut t = tar::Builder::new(Vec::new());
        let mut dazu = |n: &str, b: &[u8]| { let mut h = tar::Header::new_gnu(); h.set_size(b.len() as u64); h.set_mode(0o644); h.set_cksum(); t.append_data(&mut h, n, b).unwrap() };
        dazu("./usr/share/discord/resources/bild.png", &bild(1));
        dazu("./usr/share/icons/hicolor/16x16/apps/discord.png", &bild(2));
        dazu("./usr/share/icons/hicolor/256x256/apps/discord.png", &bild(3));
        dazu("./usr/share/icons/hicolor/256x256/apps/discord-tray.png", &bild(4));
        dazu("./usr/share/applications/discord.desktop", b"[Desktop Entry]\nType=Application\nName=Discord\nExec=/usr/bin/discord\nIcon=discord\nComment=Chat\n");
        dazu("./usr/share/applications/discord-url.desktop", b"[Desktop Entry]\nType=Application\nName=Discord URL\nExec=x\nNoDisplay=true\n");
        let roh = t.into_inner().unwrap();
        let (e, b) = tar_inhalt(&roh[..], "discord");
        assert_eq!((e.unwrap().name.as_str(), b), ("Discord", Some(bild(3))));
        // Chrome legt sein Logo nicht zu den Symbolen
        assert!(bildwert("opt/google/chrome/product_logo_256.png", "google-chrome", "google-chrome-stable") > bildwert("opt/google/chrome/product_logo_16.png", "google-chrome", "google-chrome-stable"));
        assert_eq!(bildwert("opt/x/theme/knopf.png", "x", "xy"), 0);
        for n in (0..roh.len()).step_by(roh.len() / 40) { let _ = tar_inhalt(&roh[..n], "discord"); }
        assert_eq!(tar_inhalt(&b"quatsch"[..], "x"), (None, None));
    }
    /// Lange Namen gelten weiter, aber ein Name ohne Ende füllt den Speicher nicht
    #[test]
    fn lange_namen() {
        let bild = [7u8; 300];
        let lang = format!("./usr/share/icons/hicolor/256x256/apps/{}/discord.png", "x".repeat(150));
        let mut t = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu(); h.set_size(300); h.set_mode(0o644); h.set_cksum();
        t.append_data(&mut h, &lang, &bild[..]).unwrap();
        assert_eq!(tar_inhalt(&t.into_inner().unwrap()[..], "discord").1.as_deref(), Some(&bild[..]));
        struct Endlos(u64);
        impl Read for Endlos { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0 += b.len() as u64; assert!(self.0 < 1 << 20, "liest ohne Grenze"); b.fill(b'a'); Ok(b.len()) } }
        let mut h = tar::Header::new_gnu(); h.set_entry_type(tar::EntryType::GNULongName); h.set_size(1 << 40); h.set_cksum();
        assert_eq!(tar_inhalt(h.as_bytes().chain(Endlos(0)), "x"), (None, None));
    }
    /// Mit einem echten Paket: SUI_DEB=/pfad/x.deb
    #[test]
    fn echtes_deb() { if let Some(p) = std::env::var_os("SUI_DEB") { let mut d = lesen(Path::new(&p)).unwrap(); if let Some(b) = d.bild.take() { std::fs::write("/tmp/sui-logo", &b).unwrap(); println!("Bild {}", b.len()) } println!("{d:#?}") } }
    /// Mit einem echten Bündel: SUI_BUENDEL=/pfad/x.flatpak
    #[test]
    fn echtes_buendel() { if let Some(p) = std::env::var_os("SUI_BUENDEL") { let mut d = lesen(Path::new(&p)).unwrap(); let n = d.bild.take().map(|b| b.len()); println!("{d:#?} Bild {n:?}") } }
}
