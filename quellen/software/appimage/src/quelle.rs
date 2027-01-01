// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Woher ein AppImage stammt und wo es neuere gibt.
//!
//! Zur Herkunft führen die Update-Angabe im Kopf der Datei oder im Programm, die Adresse, die der Browser beim Laden vermerkt hat, die
//! Projektseite aus der Beschreibung des Herstellers, was `finden` sonst noch entdeckt, und schliesslich der Beweis: Am Original-Ort muss genau diese Datei liegen (gleiche
//! Prüfsumme). Danach bleibt die Quelle fest. Wechselt das Projekt den Besitzer, gibt es keine Updates mehr, bis jemand neu entscheidet.
use crate::{Fehler, finden, lesen::{self, BOGEN, Inhalt}, netz::{Netz, dateiname, rechner}};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "lowercase")]
pub enum Quelle {
    /// `kanal`: `latest`, `latest-pre` oder ein fester Name wie `continuous`
    GitHub { besitzer: String, projekt: String, kanal: String, muster: String },
    Codeberg { besitzer: String, projekt: String, muster: String },
    /// Datei auf der Seite des Herstellers mit einem Verzeichnis (zsync) daneben
    Zsync { adresse: String },
    /// Verzeichnis neuer Fassungen von Programmen auf Electron-Grundlage, meist `latest-linux.yml`, mit Prüfsumme
    Electron { adresse: String },
    /// Seite, Liste oder Ordner des Herstellers mit Verweisen auf seine Dateien. `/*/` im Pfad steht für Ordner mit Versionsnummer. Gültig sind nur
    /// Verweise auf `server`: Dort lag die bewiesene Datei
    Seite { adresse: String, muster: String, server: String },
    /// Feste Adresse einer Datei, ohne Verzeichnis dazu
    Datei { adresse: String },
}
/// Wer die Quelle nennt. Davon hängt ab, was als Beweis genügt
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woher { /** Update-Angabe im Kopf der Datei */ Kopf, /** Update-Angabe im Programm */ Programm, /** Irgendwo gefunden: gilt nur, wenn genau diese Datei dort liegt */ Hinweis, /** Mitgelieferte Liste bekannter Hersteller */ Liste, /** Vom Benutzer eingegeben */ Benutzer }
impl Woher { fn selbst(self) -> bool { matches!(self, Woher::Kopf | Woher::Programm) } fn vertraut(self) -> bool { matches!(self, Woher::Liste | Woher::Benutzer) } }
/// Wie sicher die Herkunft ist
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Herkunft {
    /// Genau diese Datei liegt am Original-Ort
    Bestaetigt,
    /// Die Datei nennt den Ort selbst, liegt dort aber (so) nicht mehr
    Genannt,
    /// Gleicher Name am Original-Ort, aber anderer Inhalt: verändert oder vertauscht
    Abweichend,
    #[default] Unbekannt,
}
/// Eine Fassung am Original-Ort
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Neu { pub version: String, pub adresse: String, pub groesse: u64, #[serde(default)] pub sha256: String, #[serde(default)] pub sha1: String, /// Wie Electron sie schreibt (Base64)
    #[serde(default)] pub sha512: String, /// Zeitpunkt der Veröffentlichung, `2026-12-23T22:22:30Z`
    #[serde(default)] pub stand: String, /// Dateiname dort
    #[serde(default)] pub datei: String, /// Neuste Fassung des Herstellers, wenn es sie nicht als AppImage gibt
    #[serde(default, skip_serializing_if = "String::is_empty")] pub ohne: String }
/// Was die Prüfung der Herkunft ergab
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Befund { pub herkunft: Herkunft, pub quelle: Option<Quelle>, /// Nummer des Projekts, sie bleibt beim Umbenennen gleich und wechselt bei einem Nachahmer
    pub nummer: u64, pub stand: String, pub version: String, /// Kein Netz: Die Frage blieb offen
    pub offen: bool, /// Nur über den Namen der App gefunden: Dort liegt zwar genau diese Datei, aber hinlegen kann sie jeder. Ob es der Hersteller ist, entscheidet der Benutzer
    pub nur_name: bool }

fn name_gut(s: &str) -> bool { !s.is_empty() && s.len() <= 100 && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) }
fn kanal_gut(s: &str) -> bool { !s.is_empty() && s.len() <= 100 && !s.contains("..") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)) }

impl Quelle {
    /// Für Menschen: `github.com/krita/krita`
    pub fn ort(&self) -> String { match self { Quelle::GitHub { besitzer, projekt, .. } => format!("github.com/{besitzer}/{projekt}"), Quelle::Codeberg { besitzer, projekt, .. } => format!("codeberg.org/{besitzer}/{projekt}"), Quelle::Zsync { adresse } | Quelle::Electron { adresse } | Quelle::Datei { adresse } => rechner(adresse).unwrap_or_default(),
        // GitLab und SourceForge: das Projekt, nicht die Schnittstelle
        Quelle::Seite { adresse, .. } => { let r = rechner(adresse).unwrap_or_default(); if let Some(p) = adresse.split_once("/api/v4/projects/").and_then(|x| x.1.split('/').next()) { format!("{r}/{}", p.replace("%2F", "/")) } else if let Some(p) = adresse.strip_prefix("https://sourceforge.net/projects/").and_then(|x| x.split('/').next()) { format!("{r}/projects/{p}") } else { r } } } }
    pub fn seite(&self) -> String { format!("https://{}", self.ort()) }
    fn darf(&self, r: &str) -> bool {
        match self {
            Quelle::GitHub { .. } => r == "github.com" || r.ends_with(".githubusercontent.com"), Quelle::Codeberg { .. } => r == "codeberg.org" || r.ends_with(".codeberg.org"),
            // Viele Seiten leiten auf einen Verteiler um; die Prüfsumme aus dem Verzeichnis entscheidet
            Quelle::Zsync { .. } | Quelle::Electron { .. } | Quelle::Seite { .. } | Quelle::Datei { .. } => true,
        }
    }
}
/// `gh-releases-zsync|besitzer|projekt|latest|App-*x86_64.AppImage.zsync`, dasselbe mit `gh-releases-direct`, oder `zsync|https://…`
pub fn aus_kopf(s: &str) -> Option<Quelle> {
    let t: Vec<&str> = s.split('|').map(str::trim).collect();
    match t[..] {
        ["gh-releases-zsync" | "gh-releases-direct", b, p, k, m] if name_gut(b) && name_gut(p) && kanal_gut(k) && m.len() <= 200 => Some(Quelle::GitHub { besitzer: b.into(), projekt: p.into(), kanal: k.into(), muster: m.strip_suffix(".zsync").unwrap_or(m).into() }),
        ["zsync", a] if a.len() <= 2000 => rechner(a).map(|_| Quelle::Zsync { adresse: a.into() }),
        _ => None,
    }
}
/// Projektseite oder Adresse einer geladenen Datei; `datei` ist ihr Name dort. Kennt GitHub, Codeberg, GitLab (auch auf eigenen Servern) und SourceForge
pub fn aus_adresse(a: &str, datei: &str) -> Option<Quelle> {
    let a = finden::ordnen(a)?; let r = rechner(&a)?; let r = r.strip_prefix("www.").unwrap_or(&r).to_string(); let weg: Vec<&str> = a.split(['?', '#']).next()?.splitn(4, '/').nth(3).unwrap_or("").split('/').filter(|t| !t.is_empty()).collect();
    if r == "sourceforge.net" && let ["projects" | "p", p, ..] = weg[..] && name_gut(p) { return Some(Quelle::Seite { adresse: format!("https://sourceforge.net/projects/{p}/rss?path=/&limit=100"), muster: muster(datei), server: String::new() }) }
    // Erst was vor `/-/` steht, ist bei GitLab das Projekt; es kann in Untergruppen liegen
    if r.starts_with("gitlab.") || ["invent.kde.org", "framagit.org", "salsa.debian.org"].contains(&r.as_str()) {
        let p: Vec<&str> = weg.iter().take_while(|t| **t != "-").map(|t| t.trim_end_matches(".git")).collect(); if !(2..=6).contains(&p.len()) || !p.iter().all(|t| name_gut(t)) || p[0] == "api" { return None }
        return Some(Quelle::Seite { adresse: format!("https://{r}/api/v4/projects/{}/releases?per_page=20", p.join("%2F")), muster: muster(datei), server: String::new() })
    }
    let (b, p) = (*weg.first()?, weg.get(1)?.trim_end_matches(".git")); if !name_gut(b) || !name_gut(p) { return None }
    let name = match weg[2..] { ["releases", "download", _, n] => n, _ => datei }; let (besitzer, projekt, muster) = (b.into(), p.into(), muster(name));
    match r.as_str() { "github.com" if !["orgs", "topics", "sponsors", "features", "marketplace", "apps", "users", "settings", "search"].contains(&b) => Some(Quelle::GitHub { besitzer, projekt, kanal: "latest".into(), muster }), "codeberg.org" => Some(Quelle::Codeberg { besitzer, projekt, muster }), _ => None }
}
/// Aus dem Dateinamen ein Muster für spätere Fassungen: Nummern werden zu `*`, die Bauart bleibt
pub fn muster(name: &str) -> String {
    let mut aus = String::new(); let klein = name.to_ascii_lowercase(); let mut i = 0;
    while i < name.len() {
        if let Some(b) = BOGEN.iter().find(|b| klein[i..].starts_with(**b)) { aus.push_str(&name[i..i + b.len()]); i += b.len(); continue }
        let Some(c) = name[i..].chars().next() else { break };
        if c.is_ascii_digit() { while let Some(z) = name[i..].chars().next() && (z.is_ascii_digit() || z == '.' && name[i + 1..].starts_with(|n: char| n.is_ascii_digit())) { i += 1 } if !aus.ends_with('*') { aus.push('*') } } else { aus.push(c); i += c.len_utf8() }
    }
    aus
}
pub fn passt(muster: &str, name: &str) -> bool {
    let (m, n) = (muster.to_ascii_lowercase(), name.to_ascii_lowercase()); let t: Vec<&str> = m.split('*').collect();
    if t.len() == 1 { return m == n }
    let Some(mut r) = n.strip_prefix(t[0]) else { return false };
    for x in &t[1..t.len() - 1] { let Some(i) = r.find(x) else { return false }; r = &r[i + x.len()..] }
    r.len() >= t[t.len() - 1].len() && r.ends_with(t[t.len() - 1])
}
/// Nennt der Name eine fremde Bauart?
pub fn fremd(n: &str) -> bool { let n = n.to_ascii_lowercase(); ["aarch64", "arm64", "armv7", "armhf", "armv6", "riscv", "ppc64", "s390x", "loong", "i386", "i686", "ia32"].iter().any(|b| n.contains(b)) }
/// Nennt der Name eine Vorabfassung?
pub fn vorab(n: &str) -> bool { let n = n.to_ascii_lowercase(); ["alpha", "beta", "-rc", ".rc", "_rc", "~rc", "nightly", "preview", "canary", "weekly", "snapshot", "insider", "-dev"].iter().any(|b| n.contains(b)) }
/// Versionen nach ihren Zahlen vergleichen; `None`, wenn eine keine hat
pub fn vergleichen(a: &str, b: &str) -> Option<Ordering> {
    let z = |s: &str| -> Vec<u64> { let s = s.trim_start_matches(|c: char| !c.is_ascii_digit()); let s = s.split(['+', '~']).next().unwrap_or(""); s.split(|c: char| !c.is_ascii_digit()).filter_map(|t| t.parse().ok()).take(6).collect() };
    let (mut a, mut b) = (z(a), z(b)); if a.is_empty() || b.is_empty() { return None } let n = a.len().max(b.len()); a.resize(n, 0); b.resize(n, 0); Some(a.cmp(&b))
}

// ---- Veröffentlichungen auf GitHub und Codeberg ----
#[derive(Deserialize)] struct Projekt { id: u64 }
#[derive(Deserialize)] struct Release { tag_name: String, #[serde(default)] draft: bool, #[serde(default)] prerelease: bool, #[serde(default)] published_at: Option<String>, #[serde(default)] assets: Vec<Stueck> }
#[derive(Deserialize)] struct Stueck { name: String, #[serde(default)] size: u64, #[serde(default)] digest: Option<String>, browser_download_url: String, #[serde(default)] updated_at: Option<String>, #[serde(default)] created_at: Option<String> }
impl Stueck { fn sha256(&self) -> String { self.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).unwrap_or("").to_ascii_lowercase() } }
const VIEL: u64 = 6 << 20;
fn json<T: serde::de::DeserializeOwned>(n: &dyn Netz, a: &str) -> Result<T, Fehler> { serde_json::from_slice(&n.holen(a, VIEL)?).map_err(|e| { eprintln!("AppImage: {e}"); Fehler::Netz }) }
fn stamm(q: &Quelle) -> Option<String> { match q { Quelle::GitHub { besitzer, projekt, .. } => Some(format!("https://api.github.com/repos/{besitzer}/{projekt}")), Quelle::Codeberg { besitzer, projekt, .. } => Some(format!("https://codeberg.org/api/v1/repos/{besitzer}/{projekt}")), _ => None } }
/// Genau eine Datei muss passen: zuerst nach Muster, sonst die einzige für diese Bauart
fn waehlen<'a>(r: &'a Release, muster: &str) -> Option<&'a Stueck> {
    let v: Vec<&Stueck> = r.assets.iter().filter(|a| a.name.to_ascii_lowercase().ends_with(".appimage") && !fremd(&a.name)).collect();
    let m: Vec<&Stueck> = v.iter().copied().filter(|a| passt(muster, &a.name)).collect();
    match (&m[..], &v[..]) { ([x], _) | ([], [x]) => Some(x), _ => None }
}
fn neu(q: &Quelle, r: &Release, a: &Stueck) -> Option<Neu> {
    // Der Ort muss im selben Projekt liegen
    let vor = format!("{}/releases/download/", q.seite()).to_ascii_lowercase(); if !a.browser_download_url.to_ascii_lowercase().starts_with(&vor) { return None }
    let zahl = r.tag_name.contains(|c: char| c.is_ascii_digit()); let aus_name = lesen::aus_dateiname(&a.name).1;
    Some(Neu { version: if zahl || aus_name.is_empty() { kern::text::zeile(r.tag_name.trim_start_matches(['v', 'V']), 40) } else { aus_name }, adresse: a.browser_download_url.clone(), groesse: a.size, sha256: a.sha256(), stand: a.updated_at.clone().or(a.created_at.clone()).or(r.published_at.clone()).unwrap_or_default(), datei: a.name.clone(), ..Default::default() })
}
fn liste(n: &dyn Netz, q: &Quelle) -> Result<Vec<Release>, Fehler> { let s = stamm(q).ok_or(Fehler::NichtDa)?; let v: Vec<Release> = json(n, &format!("{s}/releases?{}", if matches!(q, Quelle::GitHub { .. }) { "per_page=30" } else { "limit=30" }))?; Ok(v.into_iter().filter(|r| !r.draft).collect()) }
/// Was am Original-Ort gerade die aktuelle Fassung ist
pub fn aktuelle(n: &dyn Netz, q: &Quelle) -> Result<Neu, Fehler> {
    match q {
        Quelle::Zsync { adresse } => zsync(n, adresse), Quelle::Electron { adresse } => finden::electron(n, adresse), Quelle::Seite { adresse, muster, server } => finden::auf_seite(n, adresse, muster, server), Quelle::Datei { adresse } => finden::feste(n, adresse),
        Quelle::GitHub { kanal, muster, .. } if !kanal.starts_with("latest") => { let r: Release = json(n, &format!("{}/releases/tags/{kanal}", stamm(q).unwrap_or_default()))?; waehlen(&r, muster).and_then(|a| neu(q, &r, a)).ok_or(Fehler::NichtDa) }
        Quelle::GitHub { muster, .. } | Quelle::Codeberg { muster, .. } => {
            let vorab = matches!(q, Quelle::GitHub { kanal, .. } if kanal != "latest");
            // „latest“ bestimmt der Hersteller: So kommt nie ein Nachtrag zu einer alten Reihe
            let letzte = if vorab { None } else { json::<Release>(n, &format!("{}/releases/latest", stamm(q).unwrap_or_default())).ok() };
            if let Some(r) = &letzte && let Some(x) = waehlen(r, muster).and_then(|a| neu(q, r, a)) { return Ok(x) }
            // Dateien sind da, aber keine AppImage für diese Bauart: Der Hersteller hat damit aufgehört oder legt sie später nach
            let ohne = letzte.filter(|r| !r.assets.is_empty() && !r.assets.iter().any(|a| a.name.to_ascii_lowercase().ends_with(".appimage") && !fremd(&a.name))).map(|r| kern::text::zeile(r.tag_name.trim_start_matches(['v', 'V']), 40)).unwrap_or_default();
            // Manche Projekte kennzeichnen jede Fassung als Vorabversion: Gibt es keine andere, gilt die neuste davon
            let v = liste(n, q)?; let erste = |alle: bool| v.iter().filter(|r| alle || !r.prerelease).find_map(|r| waehlen(r, muster).and_then(|a| neu(q, r, a))); erste(vorab).or_else(|| erste(true).filter(|_| v.iter().all(|r| r.prerelease)))
                .map(|x| Neu { ohne: if vergleichen(&ohne, &x.version) == Some(Ordering::Greater) { ohne } else { String::new() }, ..x }).ok_or(Fehler::NichtDa)
        }
    }
}
/// Kopf eines zsync-Verzeichnisses: Name, Länge und Prüfsumme der aktuellen Datei
fn zsync(n: &dyn Netz, adresse: &str) -> Result<Neu, Fehler> {
    let b = n.holen(adresse, 1 << 16)?; let ende = b.windows(2).position(|w| w == b"\n\n").ok_or(Fehler::NichtDa)?; let t = String::from_utf8_lossy(&b[..ende]).into_owned();
    if !t.starts_with("zsync:") { return Err(Fehler::NichtDa) }
    let w = |k: &str| t.lines().find_map(|z| z.strip_prefix(k)?.strip_prefix(": ")).map(str::trim).unwrap_or("").to_string();
    let (url, sha1, datei) = (w("URL"), w("SHA-1").to_ascii_lowercase(), kern::text::zeile(&w("Filename"), 200)); let groesse = w("Length").parse().unwrap_or(0);
    if sha1.len() != 40 || groesse == 0 || url.is_empty() || url.contains(char::is_whitespace) { return Err(Fehler::NichtDa) }
    let ziel = if url.starts_with("https://") { url } else if url.contains("://") { return Err(Fehler::NichtDa) } else if let Some(r) = url.strip_prefix('/') { format!("https://{}/{r}", rechner(adresse).ok_or(Fehler::Datei)?) } else { format!("{}/{url}", adresse.split(['?', '#']).next().unwrap_or(adresse).rsplit_once('/').map_or("", |x| x.0)) };
    rechner(&ziel).ok_or(Fehler::NichtDa)?;
    Ok(Neu { version: lesen::aus_dateiname(&datei).1, adresse: ziel, groesse, sha1, datei, ..Default::default() })
}
pub fn nummer(n: &dyn Netz, q: &Quelle) -> Result<u64, Fehler> { match stamm(q) { Some(s) => json::<Projekt>(n, &s).map(|p| p.id), None => Ok(0) } }

/// Adresse, die Browser oder wget beim Laden an der Datei vermerkt haben
pub fn vermerk(p: &Path) -> Vec<String> {
    ["user.xdg.origin.url", "user.xdg.referrer.url"].iter().filter_map(|k| { let mut b = vec![0u8; 4096]; let n = rustix::fs::getxattr(p, *k, &mut b[..]).ok()?; b.truncate(n); String::from_utf8(b).ok() }).collect()
}
/// Mögliche Quellen aus Angaben, die bei der Datei selbst stehen, die beste zuerst
pub fn moegliche(p: &Path, i: &Inhalt, datei: &str) -> Vec<(Quelle, Woher)> {
    let mut v: Vec<(Quelle, Woher)> = Vec::new();
    if let Some(q) = aus_kopf(&i.quelle) { v.push((q, Woher::Kopf)) } if let Some(q) = finden::aus_electron(&i.electron, datei) { v.push((q, Woher::Programm)) }
    for a in vermerk(p).iter().chain(&i.adressen) { let q = aus_adresse(a, datei).or_else(|| finden::ordnen(a).filter(|a| dateiname(a).to_ascii_lowercase().ends_with(".appimage")).map(|adresse| Quelle::Datei { adresse })); if let Some(q) = q && !v.iter().any(|(x, _)| x.ort().eq_ignore_ascii_case(&q.ort())) { v.push((q, Woher::Hinweis)) } }
    v.truncate(5); v
}
/// Grösser lädt die Prüfung nichts
const PRUEFBAR: u64 = 1500 << 20;
/// Liegt dort genau diese Datei? Nennt der Anbieter keine Prüfsumme, wird sie Stück für Stück geholt und gleich gerechnet, ohne sie abzulegen
pub fn gleicher_inhalt(n: &dyn Netz, adresse: &str, i: &Inhalt) -> Result<bool, Fehler> {
    use {sha2::Digest, std::io::Read}; if i.groesse == 0 || i.groesse > PRUEFBAR { return Ok(false) }
    let mut r = n.strom(adresse, &|_| true)?.take(i.groesse + 1); let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 1 << 18]; let mut da = 0;
    loop { let k = r.read(&mut b).map_err(|_| Fehler::Netz)?; if k == 0 { break } h.update(&b[..k]); da += k as u64 } Ok(da == i.groesse && lesen::hex(&h.finalize()) == i.sha256)
}
fn rang(h: Herkunft) -> u8 { match h { Herkunft::Bestaetigt => 3, Herkunft::Abweichend => 2, Herkunft::Genannt => 1, Herkunft::Unbekannt => 0 } }
pub fn besser(a: Befund, b: Befund) -> Befund { if b.quelle.is_some() && (a.quelle.is_none() || rang(b.herkunft) > rang(a.herkunft)) { b } else { Befund { offen: a.offen || b.offen, ..a } } }
/// Liegt genau diese Datei am Original-Ort? `datei` ist der Name, unter dem sie geladen wurde, `p` wo sie jetzt liegt
pub fn beweisen(n: &dyn Netz, quellen: &[(Quelle, Woher)], i: &Inhalt, datei: &str, p: &Path) -> Befund {
    let mut best = Befund::default();
    for (q, woher) in quellen { let b = match q {
            Quelle::GitHub { .. } | Quelle::Codeberg { .. } => projekt(n, q, *woher, i, datei), Quelle::Seite { .. } => finden::beweisen_seite(n, q, *woher, i, datei), Quelle::Datei { adresse } => finden::beweisen_datei(n, adresse, *woher, i, datei),
            Quelle::Zsync { .. } | Quelle::Electron { .. } => { let mut b = Befund { quelle: Some(q.clone()), herkunft: if woher.selbst() { Herkunft::Genannt } else { Herkunft::Unbekannt }, ..Default::default() };
                match aktuelle(n, q) { Ok(x) => { if (x.groesse == i.groesse || x.groesse == 0) && (!x.sha1.is_empty() && x.sha1 == sha1_von(p) || !x.sha512.is_empty() && x.sha512 == sha512_von(p)) { b.herkunft = Herkunft::Bestaetigt; (b.stand, b.version) = (x.stand, x.version) } else if woher.vertraut() && finden::aehnlich(&x.datei, i) { b.herkunft = Herkunft::Genannt } } Err(f) => b.offen = f == Fehler::Netz } b }
        };
        if b.herkunft == Herkunft::Bestaetigt { return b } best = besser(best, b) }
    best
}
/// Ein Projekt auf GitHub oder Codeberg: Ist die Datei unter seinen Veröffentlichungen?
fn projekt(n: &dyn Netz, q: &Quelle, woher: Woher, i: &Inhalt, datei: &str) -> Befund {
    let mut b = Befund { quelle: Some(q.clone()), herkunft: if woher.selbst() { Herkunft::Genannt } else { Herkunft::Unbekannt }, ..Default::default() };
    let mut v = match liste(n, q) { Ok(v) => v, Err(f) => { b.offen = f == Fehler::Netz; return b } }; let nr = |b: &mut Befund| match nummer(n, q) { Ok(x) => b.nummer = x, Err(f) => b.offen = f == Fehler::Netz };
    // Ältere Fassungen stehen weiter hinten
    if !v.iter().flat_map(|r| &r.assets).any(|a| a.sha256() == i.sha256) && v.len() >= 30 { for s in 2..=3 { let Some(st) = stamm(q) else { break }; match json::<Vec<Release>>(n, &format!("{st}/releases?{}&page={s}", if matches!(q, Quelle::GitHub { .. }) { "per_page=30" } else { "limit=30" })) { Ok(w) if !w.is_empty() => v.extend(w.into_iter().filter(|r| !r.draft)), _ => break } } }
    let alle = || v.iter().flat_map(|r| r.assets.iter().map(move |a| (r, a))); let meins = |a: &Stueck| a.name.to_ascii_lowercase().ends_with(".appimage") && !fremd(&a.name);
    let fund = alle().find(|(_, a)| a.sha256() == i.sha256).or_else(|| alle().filter(|(_, a)| a.sha256().is_empty() && a.size == i.groesse && meins(a)).take(2).find(|(_, a)| gleicher_inhalt(n, &a.browser_download_url, i).unwrap_or(false)));
    if let Some((r, a)) = fund {
        b.herkunft = Herkunft::Bestaetigt; if let Some(x) = neu(q, r, a) { (b.stand, b.version) = (x.stand, x.version) } nr(&mut b); b.offen = false;
        // Muster aus dem Namen dort, nicht aus dem der eigenen Kopie. Kam sie aus einer Vorabfassung, zählen diese auch künftig
        if woher != Woher::Kopf { match &mut b.quelle { Some(Quelle::GitHub { muster: m, kanal, .. }) => { *m = muster(&a.name); if r.prerelease { *kanal = "latest-pre".into() } } Some(Quelle::Codeberg { muster: m, .. }) => *m = muster(&a.name), _ => {} } } return b
    }
    // Derselbe Dateiname mit anderem Inhalt. Namen ohne Nummer wechseln ihren Inhalt mit jeder Fassung, die zählen nicht
    if datei.contains(|c: char| c.is_ascii_digit()) && !lesen::aus_dateiname(datei).1.is_empty() && alle().any(|(_, a)| a.name == datei && !a.sha256().is_empty()) { b.herkunft = Herkunft::Abweichend; return b }
    // Diese Fassung liegt nicht (mehr) dort. Nennt der Benutzer das Projekt selbst, genügt eine andere Fassung derselben App
    if woher.selbst() { nr(&mut b) } else if woher.vertraut() && let Some((r, a)) = alle().filter(|(_, a)| meins(a) && finden::aehnlich(&a.name, i)).min_by_key(|(r, a)| (r.prerelease, vorab(&a.name), a.name.len())) {
        b.herkunft = Herkunft::Genannt; nr(&mut b); match &mut b.quelle { Some(Quelle::GitHub { muster: m, kanal, .. }) => { *m = muster(&a.name); if r.prerelease { *kanal = "latest-pre".into() } } Some(Quelle::Codeberg { muster: m, .. }) => *m = muster(&a.name), _ => {} }
    } b
}
/// Datei vom Original-Ort laden. `melde` bekommt den Anteil und sagt, ob es weitergehen soll
pub fn laden(n: &dyn Netz, q: &Quelle, x: &Neu, ziel: &Path, melde: &mut dyn FnMut(f32) -> bool) -> Result<(), Fehler> {
    use {sha2::Digest, std::io::{Read, Write}};
    let x = &if x.groesse == 0 { Neu { groesse: n.angabe(&x.adresse)?.groesse, ..x.clone() } } else { x.clone() }; if x.groesse == 0 || x.groesse > lesen::MAX { return Err(Fehler::NichtDa) }
    if let Ok(s) = rustix::fs::statvfs(ziel.parent().unwrap_or(Path::new("/"))) && s.f_bavail.saturating_mul(s.f_frsize) < x.groesse + (64 << 20) { return Err(Fehler::Platz) }
    let mut ein = n.strom(&x.adresse, &|r| q.darf(r))?.take(x.groesse + 1);
    let mut aus = std::fs::File::create(ziel)?; let (mut a, mut b, mut c) = (sha2::Sha256::new(), <sha1::Sha1 as sha1::Digest>::new(), sha2::Sha512::new()); let (mut puffer, mut da, mut zuletzt) = (vec![0u8; 1 << 18], 0u64, 0u32);
    loop {
        let k = ein.read(&mut puffer).map_err(|_| Fehler::Netz)?; if k == 0 { break }
        aus.write_all(&puffer[..k])?; a.update(&puffer[..k]); sha1::Digest::update(&mut b, &puffer[..k]); if !x.sha512.is_empty() { c.update(&puffer[..k]) } da += k as u64;
        let p = (da * 200 / x.groesse) as u32; if p != zuletzt { zuletzt = p; if !melde(da as f32 / x.groesse as f32) { return Err(Fehler::Abgebrochen) } }
    }
    aus.sync_all()?;
    if da != x.groesse { return Err(if da < x.groesse { Fehler::Netz } else { Fehler::Pruefsumme }) }
    if !x.sha256.is_empty() && lesen::hex(&a.finalize()) != x.sha256 || !x.sha1.is_empty() && lesen::hex(&sha1::Digest::finalize(b)) != x.sha1 || !x.sha512.is_empty() && base64(&c.finalize()) != x.sha512 { return Err(Fehler::Pruefsumme) }
    Ok(())
}
pub fn sha1_von(p: &Path) -> String { let mut h = <sha1::Sha1 as sha1::Digest>::new(); let Ok(mut f) = std::fs::File::open(p) else { return String::new() }; if std::io::copy(&mut f, &mut h).is_err() { return String::new() } lesen::hex(&sha1::Digest::finalize(h)) }
pub fn sha512_von(p: &Path) -> String { use sha2::Digest; let mut h = sha2::Sha512::new(); let Ok(mut f) = std::fs::File::open(p) else { return String::new() }; if std::io::copy(&mut f, &mut h).is_err() { return String::new() } base64(&h.finalize()) }
pub fn base64(b: &[u8]) -> String {
    const Z: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; let mut s = String::new();
    for d in b.chunks(3) { let w = u32::from(d[0]) << 16 | u32::from(*d.get(1).unwrap_or(&0)) << 8 | u32::from(*d.get(2).unwrap_or(&0)); for k in 0..4 { s.push(if k <= d.len() { char::from(Z[(w >> (18 - 6 * k) & 63) as usize]) } else { '=' }) } } s
}
