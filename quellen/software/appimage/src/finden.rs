// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Quellen finden, die nicht sauber in der Datei stehen: aus dem, was der Benutzer eintippt, aus Adressen im Programm, aus Seiten und Ordnern der
//! Hersteller und aus dem öffentlichen Verzeichnis der AppImage-Leute. Gefunden heisst nie geglaubt: Von selbst gilt eine Quelle nur, wenn dort genau
//! die eigene Datei liegt (gleicher Inhalt).
use crate::{Fehler, lesen::{self, Inhalt, einfach}, netz::{Netz, dateiname, rechner}, quelle::{self, Befund, Herkunft, Neu, Quelle, Woher, fremd, gleicher_inhalt, muster, passt, vergleichen, vorab}};
use std::{cmp::Ordering, path::Path, time::Instant};

/// Hersteller, die ihre AppImages auf eigenen Seiten anbieten, ohne dass die Datei selbst darauf verweist: Name der App (nur Buchstaben und Ziffern) und die Liste ihrer Fassungen
const HERSTELLER: &[(&str, &str)] = &[
    ("kdrive", "https://www.infomaniak.com/drive/latest"),
    ("cursor", "https://www.cursor.com/api/download?platform=linux-x64&releaseTrack=stable"),
    ("digikam", "https://download.kde.org/stable/digikam/*/"),
    ("kdenlive", "https://download.kde.org/stable/kdenlive/*/linux/"),
    ("krita", "https://download.kde.org/stable/krita/*/"),
    ("gimp", "https://download.gimp.org/gimp/*/linux/"),
    ("scribus", "https://sourceforge.net/projects/scribus/rss?path=/&limit=100"),
];
const SEITE: u64 = 6 << 20;
/// Öffentliches Verzeichnis der AppImage-Leute: welche App zu welchem Projekt gehört
const VERZEICHNIS: &str = "https://appimage.github.io/feed.json";

/// Woran man die App im Namen einer Datei oder eines Projekts erkennt
pub fn schluessel(i: &Inhalt) -> String { let n = einfach(if i.urname.is_empty() { &i.name } else { &i.urname }); if n.chars().count() >= 3 { n } else { einfach(i.kennung.rsplit('.').next().unwrap_or("")) } }
pub fn aehnlich(name: &str, i: &Inhalt) -> bool { let s = schluessel(i); s.chars().count() >= 3 && einfach(name).contains(&s) }
fn hat_zahl(s: &str) -> bool { s.contains(|c: char| c.is_ascii_digit()) }
fn ist_appimage(a: &str) -> bool { dateiname(a).to_ascii_lowercase().ends_with(".appimage") }

/// Eingabe oder Fundstück in eine saubere https-Adresse bringen: `git@github.com:a/b.git`, `<http://…>`, `GitHub.com/a/b`, `a/b`
pub fn ordnen(a: &str) -> Option<String> {
    let a = a.trim_matches(|c: char| c.is_whitespace() || "\"'<>()«»„“”‚‘’.,;".contains(c)); if a.is_empty() || a.len() > 2000 || a.contains(char::is_whitespace) { return None }
    let a = a.strip_prefix("git+").unwrap_or(a); let klein = a.to_ascii_lowercase();
    let a = if let Some(r) = a.strip_prefix("git@").and_then(|r| r.split_once(':')) { format!("https://{}/{}", r.0, r.1) } else if let Some(r) = klein.find("://") {
        let rest = &a[r + 3..]; if !["https", "http", "ssh", "git"].contains(&&klein[..r]) { return None } format!("https://{}", rest.strip_prefix("git@").unwrap_or(rest))
    } else { let t: Vec<&str> = a.split('/').collect(); match t[..] { [b, p] if !b.contains('.') && !b.is_empty() && !p.is_empty() => format!("https://github.com/{b}/{p}"), [r, ..] if r.contains('.') => format!("https://{a}"), _ => return None } };
    let a = a.replacen("https://api.github.com/repos/", "https://github.com/", 1).replacen("https://raw.githubusercontent.com/", "https://github.com/", 1); let r = rechner(&a)?; r.contains('.').then_some(a)
}
fn text(n: &dyn Netz, a: &str) -> Result<String, Fehler> { Ok(String::from_utf8_lossy(&n.holen(a, SEITE)?).into_owned()) }
/// Alle Verweise auf AppImages in einer Seite, gleich ob HTML, JSON, YAML, RSS oder eine Ordnerliste
pub fn verweise(t: &str, basis: &str) -> Vec<String> {
    let t = t.replace("\\/", "/").replace("\\u002F", "/").replace("\\u002f", "/").replace("&amp;", "&"); let ohne = basis.split(['?', '#']).next().unwrap_or(basis); let ordner = ohne.rsplit_once('/').map_or(ohne, |x| x.0); let Some(r) = rechner(basis) else { return Vec::new() };
    let mut v: Vec<String> = Vec::new(); let mut nur_namen: Vec<String> = Vec::new();
    for s in t.split(|c: char| c.is_whitespace() || "\"'<>()[]{},;|\\`".contains(c)) {
        let Some(e) = s.to_ascii_lowercase().find(".appimage") else { continue }; let rest = &s[e + 9..]; if !(rest.is_empty() || rest.starts_with(['?', '#']) || rest == "/download") { continue }
        let s = if let Some(x) = s.find("https://").or_else(|| s.find("http://")) { &s[x..] } else { ["href=", "src=", "url=", "url:"].iter().find_map(|v| s.strip_prefix(v)).unwrap_or(s) };
        let a = if let Some(x) = s.strip_prefix("http://") { format!("https://{x}") } else if s.starts_with("https://") { s.into() } else if s.starts_with("//") { format!("https:{s}") } else if s.starts_with('/') { format!("https://{r}{s}") } else if s.contains(':') { continue } else { let a = format!("{ordner}/{}", s.trim_start_matches("./")); if !s.contains('/') { nur_namen.push(a.clone()) } a };
        // SourceForge nennt daneben noch den blossen Pfad
        if rechner(&a).is_none() || rechner(&a).as_deref() == Some("sourceforge.net") && !a.ends_with("/download") || v.contains(&a) { continue } v.push(a); if v.len() >= 2000 { break }
    }
    // Steht der Name auch nur im Text, zählt der richtige Verweis daneben
    let echte: Vec<String> = v.iter().filter(|a| !nur_namen.contains(a)).map(|a| dateiname(a)).collect(); v.retain(|a| !nur_namen.contains(a) || !echte.contains(&dateiname(a))); v
}
/// `8.8.0`, `v3.2`, `26.12`: ein Ordner mit Versionsnummer, keine Prüfsumme
fn versionsordner(s: &str) -> bool { let z = s.strip_prefix(['v', 'V']).unwrap_or(s); s.len() <= 24 && z.starts_with(|c: char| c.is_ascii_digit()) && (z.contains('.') || z.len() <= 6 && z.bytes().all(|b| b.is_ascii_digit())) && z.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) }
fn ordner(t: &str) -> Vec<String> {
    let mut v: Vec<String> = t.split(['"', '\'']).filter_map(|s| s.trim_start_matches("./").strip_suffix('/')).filter(|s| versionsordner(s) && !vorab(s)).map(str::to_string).collect();
    v.sort_by(|a, b| vergleichen(b, a).unwrap_or(Ordering::Equal)); v.dedup(); v
}
/// Seite lesen; `/*/` im Pfad führt in die neusten Ordner mit Versionsnummer
fn seite_lesen(n: &dyn Netz, a: &str) -> Result<Vec<String>, Fehler> {
    let Some((vor, nach)) = a.split_once("/*/") else { return Ok(verweise(&text(n, a)?, a)) };
    // Ein ganz neuer Ordner kann noch leer sein
    for o in ordner(&text(n, &format!("{vor}/"))?).into_iter().take(4) { match seite_lesen(n, &format!("{vor}/{o}/{nach}")) { Ok(v) if !v.is_empty() => return Ok(v), Err(Fehler::Netz) => return Err(Fehler::Netz), _ => {} } }
    Err(Fehler::NichtDa)
}
/// Version aus dem Dateinamen, sonst aus dem letzten Ordner mit Versionsnummer
fn fassung(a: &str) -> String { let v = lesen::aus_dateiname(&dateiname(a)).1; if hat_zahl(&v) { return v } a.split('/').rev().skip(1).find(|t| versionsordner(t)).map(|t| t.trim_start_matches(['v', 'V']).to_string()).unwrap_or_default() }
/// Name bis zur ersten Ziffer
fn kern(n: &str) -> String { einfach(n.split(|c: char| c.is_ascii_digit() || c == '*').next().unwrap_or("")) }
/// Ordner mit Fassungen zum Ausprobieren: `…/scribus-devel/1.7.4/…`
fn zum_testen(a: &str) -> bool { a.splitn(4, '/').nth(3).and_then(|w| w.rsplit_once('/')).is_some_and(|(w, _)| w.to_ascii_lowercase().split('/').any(|t| vorab(t) || ["devel", "unstable", "testing", "experimental"].iter().any(|x| t.contains(x)))) }
/// Der neuste Verweis, der zu unserer Datei gehört
fn waehlen(v: &[String], m: &str, server: &str) -> Option<String> {
    let gut: Vec<(&String, String)> = v.iter().map(|a| (a, dateiname(a))).filter(|(a, d)| (server.is_empty() || rechner(a).as_deref() == Some(server)) && !fremd(d) && (!vorab(d) || vorab(m))).collect();
    let mut w: Vec<&(&String, String)> = gut.iter().filter(|(_, d)| passt(m, d)).collect(); if w.is_empty() { let k = kern(m); if k.chars().count() >= 3 { w = gut.iter().filter(|(_, d)| kern(d) == k).collect() } }
    // Wer die fertige Fassung hat, soll nicht bei der Testreihe landen
    if w.iter().any(|(a, _)| !zum_testen(a)) { w.retain(|(a, _)| !zum_testen(a)) }
    w.into_iter().max_by(|a, b| vergleichen(&fassung(a.0), &fassung(b.0)).unwrap_or(Ordering::Equal).then(b.1.len().cmp(&a.1.len()))).map(|x| x.0.clone())
}
/// Was auf der Seite des Herstellers gerade die neuste Fassung ist
pub fn auf_seite(n: &dyn Netz, adresse: &str, m: &str, server: &str) -> Result<Neu, Fehler> { let a = waehlen(&seite_lesen(n, adresse)?, m, server).ok_or(Fehler::NichtDa)?; von_dort(n, &a) }
fn von_dort(n: &dyn Netz, a: &str) -> Result<Neu, Fehler> { let x = n.angabe(a)?; Ok(Neu { version: fassung(a), adresse: a.into(), groesse: x.groesse, stand: x.stand, datei: if ist_appimage(&x.datei) { x.datei } else { dateiname(a) }, ..Default::default() }) }

/// Nächste mögliche Versionsnummern: `3.8.9.2` → `3.8.9.3`, `3.8.10.0`, `3.8.10.1`, `3.9.0.0` …
fn nachbarn(v: &str) -> Vec<String> {
    let z: Vec<u64> = v.split('.').filter_map(|t| t.parse().ok()).collect(); if z.len() != v.split('.').count() || !(2..=4).contains(&z.len()) { return Vec::new() } let mut aus = Vec::new();
    for s in (0..z.len()).rev() { for d in 1..=if s == 0 { 1 } else { 3 } { let mut w = z.clone(); w[s] += d; for x in &mut w[s + 1..] { *x = 0 } let t = |w: &[u64]| w.iter().map(u64::to_string).collect::<Vec<_>>().join("."); aus.push(t(&w)); if z.len() == 4 && s < 3 { w[3] = 1; aus.push(t(&w)) } } } aus
}
/// Feste Adresse: Steht keine Nummer darin, wechselt die Datei am selben Ort. Sonst nachsehen, ob es daneben schon die nächste Nummer gibt
pub fn feste(n: &dyn Netz, a: &str) -> Result<Neu, Fehler> {
    let v = fassung(a); let mut best: Option<Neu> = None;
    if hat_zahl(&v) { for w in nachbarn(&v) { match von_dort(n, &a.replace(&v, &w)) { Ok(x) if x.groesse > 1 << 20 && ist_appimage(&x.datei) => if best.as_ref().is_none_or(|b| vergleichen(&x.version, &b.version) == Some(Ordering::Greater)) { best = Some(x) }, Err(Fehler::Netz) => return Err(Fehler::Netz), _ => {} } } }
    match best { Some(x) => Ok(x), None => match von_dort(n, a) { Err(Fehler::NichtDa) if hat_zahl(&v) => Ok(Neu { version: v, adresse: a.into(), datei: dateiname(a), ..Default::default() }), r => r } }
}

// ---- Electron ----
fn feld(t: &str, k: &str) -> String {
    let mut z = t.lines(); while let Some(w) = z.next() { if let Some(w) = w.trim_start_matches([' ', '-']).strip_prefix(k).and_then(|w| w.strip_prefix(':')) {
        // Lange Werte stehen in YAML auch auf der nächsten Zeile: „sha512: >-“
        let w = w.trim(); let w = if [">-", ">", "|-", "|"].contains(&w) { z.next().unwrap_or("").trim() } else { w }; return w.trim_matches(['"', '\'']).to_string() } } String::new()
}
/// `app-update.yml` im Programm: Sie sagt ihm selbst, wo es neue Fassungen gibt
pub fn aus_electron(t: &str, datei: &str) -> Option<Quelle> {
    let f = |k| feld(t, k); let kanal = { let k = f("channel"); if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) { "latest".to_string() } else { k } };
    let in_ordner = |o: String| { let o = o.replace("${os}", "linux").replace("${arch}", "x64").replacen("http://", "https://", 1); rechner(&o).map(|_| Quelle::Electron { adresse: format!("{}/{kanal}-linux.yml", o.trim_end_matches('/')) }) };
    match f("provider").as_str() {
        "github" => quelle::aus_adresse(&format!("https://github.com/{}/{}", f("owner"), f("repo")), datei), "generic" => in_ordner(f("url")),
        "s3" => { let r = f("region"); in_ordner(format!("https://{}.s3{}.amazonaws.com/{}", f("bucket"), if r.is_empty() { String::new() } else { format!(".{r}") }, f("path").trim_matches('/'))) }
        "spaces" => in_ordner(format!("https://{}.{}.digitaloceanspaces.com/{}", f("name"), f("region"), f("path").trim_matches('/'))), _ => None,
    }
}
/// `latest-linux.yml`: Version, Dateien, Prüfsummen (SHA-512)
pub fn electron(n: &dyn Netz, adresse: &str) -> Result<Neu, Fehler> {
    let t = text(n, adresse)?; let ordner = adresse.split(['?', '#']).next().unwrap_or(adresse).rsplit_once('/').map_or("", |x| x.0); let version = kern::text::zeile(&feld(&t, "version"), 40); let stand = feld(&t, "releaseDate");
    // Je Datei ein Block, der mit „- url:“ anfängt; ältere Listen nennen nur „path“
    let mut stuecke: Vec<(String, String, u64)> = t.split("- url:").skip(1).map(|b| { let b = format!("url:{}", b.split("\npath:").next().unwrap_or(b)); (feld(&b, "url"), feld(&b, "sha512"), feld(&b, "size").parse().unwrap_or(0)) }).collect();
    if stuecke.is_empty() { stuecke.push((feld(&t, "path"), feld(&t, "sha512"), 0)) }
    let (url, sha512, groesse) = stuecke.into_iter().find(|(u, s, _)| ist_appimage(u) && !fremd(&dateiname(u)) && s.len() == 88).ok_or(Fehler::NichtDa)?;
    let a = if url.starts_with("https://") { url } else if url.contains("://") { return Err(Fehler::NichtDa) } else if let Some(r) = url.strip_prefix('/') { format!("https://{}/{r}", rechner(adresse).ok_or(Fehler::Datei)?) } else { format!("{ordner}/{}", url.replace(' ', "%20")) }; rechner(&a).ok_or(Fehler::NichtDa)?;
    Ok(Neu { datei: dateiname(&a), adresse: a, version, groesse, sha512, stand, ..Default::default() })
}

// ---- Beweise ----
/// Auf der Seite oder im Ordner des Herstellers: Führt ein Verweis zu genau dieser Datei?
pub fn beweisen_seite(n: &dyn Netz, q: &Quelle, woher: Woher, i: &Inhalt, datei: &str) -> Befund {
    let Quelle::Seite { adresse, .. } = q else { return Befund::default() }; let mut b = Befund { quelle: Some(q.clone()), ..Default::default() };
    let v = match seite_lesen(n, adresse) { Ok(v) => v, Err(f) => { b.offen = f == Fehler::Netz; return b } };
    let hier: Vec<String> = v.into_iter().filter(|a| { let d = dateiname(a); !fremd(&d) && (d == datei || aehnlich(&d, i)) }).collect(); let fest = |a: &str| Quelle::Seite { adresse: adresse.clone(), muster: muster(&dateiname(a)), server: rechner(a).unwrap_or_default() };
    // Zuerst der gleiche Name, dann die gleiche Version, dann Namen ohne Nummer
    let mut m: Vec<&String> = hier.iter().filter(|a| dateiname(a) == datei || { let f = fassung(a); f.is_empty() || i.version.is_empty() || vergleichen(&f, &i.version) == Some(Ordering::Equal) }).collect(); m.sort_by_key(|a| (dateiname(a) != datei, fassung(a).is_empty()));
    for a in m.into_iter().take(4) {
        let x = match n.angabe(a) { Ok(x) => x, Err(f) => { b.offen |= f == Fehler::Netz; continue } }; let gleich = (x.groesse == i.groesse || x.groesse == 0) && match gleicher_inhalt(n, a, i) { Ok(g) => g, Err(_) => { b.offen = true; continue } };
        if gleich { return Befund { herkunft: Herkunft::Bestaetigt, quelle: Some(fest(a)), nummer: 0, stand: x.stand, version: fassung(a), ..Default::default() } }
        if dateiname(a) == datei && hat_zahl(&fassung(a)) { b.quelle = Some(fest(a)); b.herkunft = Herkunft::Abweichend; return b }
    }
    if matches!(woher, Woher::Liste | Woher::Benutzer) && let Some(a) = hier.iter().filter(|a| !vorab(&dateiname(a))).max_by(|a, b| vergleichen(&fassung(a), &fassung(b)).unwrap_or(Ordering::Equal)) { b.quelle = Some(fest(a)); b.herkunft = Herkunft::Genannt; b.offen = false } b
}
/// Ordner über einer bewiesenen Datei, in dem auch die nächsten Fassungen erscheinen
fn verzeichnis(n: &dyn Netz, a: &str, i: &Inhalt) -> Option<Quelle> {
    let (m, server) = (muster(&dateiname(a)), rechner(a)?); let ohne = a.split(['?', '#']).next()?; let t: Vec<&str> = ohne.splitn(4, '/').nth(3)?.split('/').collect(); let t: Vec<&str> = t[..t.len() - 1].iter().map(|s| if versionsordner(s) { "*" } else { s }).collect();
    let mut wege = vec![if t.is_empty() { format!("https://{server}/") } else { format!("https://{server}/{}/", t.join("/")) }]; wege.extend(hersteller(i)); wege.extend(i.adressen.iter().filter_map(|a| ordnen(a)).filter(|a| quelle::aus_adresse(a, "").is_none()).take(3));
    wege.into_iter().find(|w| seite_lesen(n, w).is_ok_and(|v| waehlen(&v, &m, &server).is_some())).map(|adresse| Quelle::Seite { adresse, muster: m, server })
}
pub fn beweisen_datei(n: &dyn Netz, a: &str, woher: Woher, i: &Inhalt, datei: &str) -> Befund {
    // Liegt sie bei GitHub und Co., ist das ganze Projekt die Quelle
    if let Some(q) = quelle::aus_adresse(a, datei).filter(|_| a.contains("/releases/download/") || a.contains("sourceforge.net/projects/")) { return quelle::beweisen(n, &[(q, woher)], i, datei, Path::new("/")) }
    let mut b = Befund { quelle: Some(Quelle::Datei { adresse: a.into() }), ..Default::default() }; let x = match n.angabe(a) { Ok(x) => x, Err(f) => { b.offen = f == Fehler::Netz; return b } }; let d = if ist_appimage(&x.datei) { x.datei.clone() } else { dateiname(a) };
    let gleich = (x.groesse == i.groesse || x.groesse == 0) && match gleicher_inhalt(n, a, i) { Ok(g) => g, Err(_) => { b.offen = true; return b } };
    if gleich { (b.herkunft, b.stand, b.version) = (Herkunft::Bestaetigt, x.stand, fassung(a)) } else if d == datei && hat_zahl(&fassung(a)) { b.herkunft = Herkunft::Abweichend; return b } else if woher == Woher::Benutzer && ist_appimage(&d) && !fremd(&d) && aehnlich(&d, i) { b.herkunft = Herkunft::Genannt } else { return b }
    if let Some(q) = verzeichnis(n, a, i) { b.quelle = Some(q) } b
}

// ---- Eingabe des Benutzers ----
/// Alles, was sinnvoll ist: Projektseite, Seite des Herstellers, Ordner, Verweis auf die Datei oder auf ein Update-Verzeichnis
pub fn aus_eingabe(n: &dyn Netz, eingabe: &str, i: &Inhalt, datei: &str) -> Result<Vec<(Quelle, Woher)>, Fehler> {
    let a = ordnen(eingabe).ok_or(Fehler::Adresse)?; let ohne = a.split(['?', '#']).next().unwrap_or(&a).to_ascii_lowercase(); let w = Woher::Benutzer;
    if ohne.ends_with(".zsync") { return Ok(vec![(Quelle::Zsync { adresse: a }, w)]) } if ohne.ends_with("-linux.yml") { return Ok(vec![(Quelle::Electron { adresse: a }, w)]) }
    if let Some(q) = quelle::aus_adresse(&a, datei) { return Ok(vec![(q, w)]) } if ist_appimage(&a) { return Ok(vec![(Quelle::Datei { adresse: a }, w)]) }
    // Manche Adressen geben gleich die Datei her, ohne dass man es ihnen ansieht („…/download?platform=linux“)
    if let Ok(x) = n.angabe(&a) && ist_appimage(&x.datei) { return Ok(vec![(Quelle::Datei { adresse: a }, w)]) }
    let t = match text(n, &a) { Ok(t) => t, Err(Fehler::NichtDa) => return Ok(Vec::new()), Err(f) => return Err(f) }; let mut v = vec![(Quelle::Seite { adresse: a.clone(), muster: muster(datei), server: String::new() }, w)];
    if !ordner(&t).is_empty() { v.push((Quelle::Seite { adresse: format!("{}/*/", a.trim_end_matches('/')), muster: muster(datei), server: String::new() }, w)) }
    // Viele Seiten verweisen nur auf ihr Projekt bei GitHub
    let mut s = std::collections::BTreeSet::new(); lesen::adressen_in(t.replace("\\/", "/").as_bytes(), &mut s); v.extend(projekte(s.iter(), i, datei).into_iter().map(|q| (q, w))); Ok(v)
}
/// Projekte, deren Name zur App passt, das ähnlichste zuerst
fn projekte<'a>(v: impl Iterator<Item = &'a String>, i: &Inhalt, datei: &str) -> Vec<Quelle> {
    let s = schluessel(i); let mut w: Vec<(usize, Quelle)> = Vec::new();
    for a in v { if let Some(q) = quelle::aus_adresse(a, datei) && let Some(p) = match &q { Quelle::GitHub { projekt, .. } | Quelle::Codeberg { projekt, .. } => Some(einfach(projekt)), Quelle::Seite { .. } => Some(einfach(&q.ort())), _ => None } && s.chars().count() >= 3 && p.contains(&s) && !w.iter().any(|(_, x)| x.ort().eq_ignore_ascii_case(&q.ort())) { w.push((p.len() - s.len(), q)) } }
    w.sort_by_key(|x| x.0); w.truncate(4); w.into_iter().map(|x| x.1).collect()
}

// ---- Von selbst suchen ----
fn hersteller(i: &Inhalt) -> Option<String> { let s = schluessel(i); HERSTELLER.iter().find(|(n, _)| *n == s).map(|(_, a)| (*a).to_string()) }
/// Unter welchem Namen die Datei geladen worden sein könnte: Beim Einrichten bekommt sie einen kurzen
fn dateinamen(i: &Inhalt, datei: &str) -> Vec<String> {
    let mut v = Vec::new(); if hat_zahl(datei) && ist_appimage(datei) { v.push(datei.to_string()) } let (n, f) = (if i.urname.is_empty() { &i.name } else { &i.urname }, &i.version); if !hat_zahl(f) { return v }
    for n in [n.replace(' ', "-"), n.replace(' ', "")] { for e in [format!("{n}-{f}-amd64"), format!("{n}-{f}-x86_64"), format!("{n}-{f}"), format!("{n}-x86_64-{f}"), format!("{n}-{f}-linux-x86_64"), format!("{n}_{f}_amd64")] { let e = format!("{e}.AppImage"); if !v.contains(&e) { v.push(e) } } } v
}
/// Woher kommt diese Datei? Der Reihe nach, was am sichersten und schnellsten ist. Nach `bis` fängt nichts Neues mehr an
///
/// `weit`: auch über den Namen der App suchen. Dabei erfahren appimage.github.io und GitHub diesen Namen, darum nur, wenn der Benutzer gerade davorsitzt
pub fn suchen(n: &dyn Netz, p: &Path, i: &Inhalt, datei: &str, bis: Instant, weit: bool) -> Befund {
    let spaet = || Instant::now() > bis; let gut = |b: &Befund| b.herkunft == Herkunft::Bestaetigt || b.herkunft == Herkunft::Genannt && b.quelle.is_some();
    // 1. Was bei der Datei selbst steht
    let mut best = quelle::beweisen(n, &quelle::moegliche(p, i, datei), i, datei, p); if gut(&best) || best.herkunft == Herkunft::Abweichend || spaet() { return best }
    // 2. Bekannte Hersteller mit eigener Liste
    if let Some(adresse) = hersteller(i) { best = quelle::besser(best, quelle::beweisen(n, &[(Quelle::Seite { adresse, muster: muster(datei), server: String::new() }, Woher::Liste)], i, datei, p)); if gut(&best) || spaet() { return best } }
    // 3. Adressen im Programm: das eigene Projekt, und der Ort, von dem es seine Updates holt
    let a = lesen::eingebettet(p, &schluessel(i), bis); let v: Vec<_> = projekte(a.iter(), i, datei).into_iter().map(|q| (q, Woher::Hinweis)).collect();
    best = quelle::besser(best, quelle::beweisen(n, &v, i, datei, p)); if gut(&best) || spaet() { return best }
    for a in orte(&a, i) { for d in dateinamen(i, datei).iter().take(7) { if spaet() { return best } let a = format!("{a}{}", d.replace(' ', "%20")); if n.angabe(&a).is_ok_and(|x| x.groesse == i.groesse) { let b = beweisen_datei(n, &a, Woher::Hinweis, i, datei); if gut(&b) { return b } } } }
    for a in a.iter().filter(|a| a.ends_with("-linux.yml") || a.ends_with(".json") && a.contains("latest")).take(3) { if spaet() { return best } let q = if a.ends_with(".yml") { Quelle::Electron { adresse: a.clone() } } else { Quelle::Seite { adresse: a.clone(), muster: muster(datei), server: String::new() } }; best = quelle::besser(best, quelle::beweisen(n, &[(q, Woher::Hinweis)], i, datei, p)); if gut(&best) { return best } }
    if !weit { return best }
    // 4. Öffentliches Verzeichnis, 5. Suche auf GitHub nach dem Namen der App. Ohne gleichen Inhalt zählt beides nicht. Auch eine Warnung zählt nicht: Ein fremdes Projekt könnte sonst die echte Datei schlechtmachen und die eigene anbieten
    for f in [im_verzeichnis as fn(&dyn Netz, &Inhalt, &str) -> Vec<Quelle>, auf_github] { if spaet() { return best } let v: Vec<_> = f(n, i, datei).into_iter().map(|q| (q, Woher::Hinweis)).collect(); let b = quelle::beweisen(n, &v, i, datei, p); if gut(&b) { return Befund { nur_name: true, ..b } } best.offen |= b.offen }
    best
}
/// Ordner im Netz, in denen das Programm seine eigenen Dateien ablegt: `https://…/desktopclient/kDrive` → `https://…/desktopclient/`
fn orte(v: &[String], i: &Inhalt) -> Vec<String> {
    let mut w: Vec<(u8, String)> = Vec::new();
    for a in v { let ohne = a.split(['?', '#', '%', '$', '{']).next().unwrap_or(""); let Some((o, letztes)) = ohne.rsplit_once('/') else { continue }; if quelle::aus_adresse(a, "").is_some() || o.len() < 12 { continue } let k = o.to_ascii_lowercase();
        let punkte = if aehnlich(letztes, i) { 0 } else { 2 } + if ["download", "release", "update", "dist", "cdn", "appimage"].iter().any(|t| k.contains(t)) { 0 } else { 1 };
        let o = format!("{o}/"); if punkte < 3 && !w.iter().any(|(_, x)| *x == o) { w.push((punkte, o)) } }
    w.sort(); w.truncate(4); w.into_iter().map(|x| x.1).collect()
}
fn im_verzeichnis(n: &dyn Netz, i: &Inhalt, datei: &str) -> Vec<Quelle> {
    let s = schluessel(i); let Some(v) = n.holen(VERZEICHNIS, 16 << 20).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return Vec::new() };
    v["items"].as_array().into_iter().flatten().filter(|x| x["name"].as_str().is_some_and(|m| einfach(m) == s)).flat_map(|x| x["links"].as_array().cloned().unwrap_or_default()).filter_map(|l| quelle::aus_adresse(l["url"].as_str()?, datei)).take(2).collect()
}
fn auf_github(n: &dyn Netz, i: &Inhalt, datei: &str) -> Vec<Quelle> {
    let s = schluessel(i); if s.len() < 4 || !s.is_ascii() { return Vec::new() } let Some(v) = n.holen(&format!("https://api.github.com/search/repositories?q={s}+in:name&per_page=6"), SEITE).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return Vec::new() };
    v["items"].as_array().into_iter().flatten().filter_map(|x| x["full_name"].as_str()).filter(|f| f.split('/').nth(1).is_some_and(|p| einfach(p).contains(&s))).filter_map(|f| quelle::aus_adresse(&format!("https://github.com/{f}"), datei)).take(3).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app(n: &str, v: &str) -> Inhalt { Inhalt { urname: n.into(), version: v.into(), ..Default::default() } }
    #[test] fn jede_schreibweise() {
        for a in ["github.com/Probe/App", "GitHub.com/Probe/App", "https://github.com/Probe/App/", " <http://www.github.com/Probe/App.git> ", "HTTPS://github.com/Probe/App/releases", "https://github.com/Probe/App/releases/tag/v1.0", "https://github.com/Probe/App/releases/latest", "https://github.com/Probe/App/tree/main?tab=readme-ov-file#readme", "git@github.com:Probe/App.git", "git+https://github.com/Probe/App.git", "https://api.github.com/repos/Probe/App/releases", "Probe/App", "„https://github.com/Probe/App“,"] {
            match quelle::aus_adresse(a, "App-1.0.AppImage") { Some(Quelle::GitHub { besitzer, projekt, kanal, muster }) => assert_eq!((besitzer.as_str(), projekt.as_str(), kanal.as_str(), muster.as_str()), ("Probe", "App", "latest", "App-*.AppImage"), "{a}"), x => panic!("{a}: {x:?}") } }
        for a in ["", "kDrive", "file:///etc/passwd", "ftp://a.ch/x", "https://a@b.ch/x", "https://localhost/x", "javascript:alert(1)", "a b"] { assert!(ordnen(a).is_none(), "{a}") }
        assert!(matches!(quelle::aus_adresse("https://gitlab.com/gruppe/unter/app/-/releases", "a"), Some(Quelle::Seite { adresse, .. }) if adresse == "https://gitlab.com/api/v4/projects/gruppe%2Funter%2Fapp/releases?per_page=20"));
        let s = quelle::aus_adresse("https://sourceforge.net/projects/scribus/files/", "a").unwrap(); assert_eq!(s.ort(), "sourceforge.net/projects/scribus"); assert_eq!(quelle::aus_adresse("gitlab.com/a/b", "x").unwrap().ort(), "gitlab.com/a/b");
    }
    #[test] fn verweise_in_jeder_form() {
        let b = "https://a.ch/laden/liste.html"; let v = |t: &str| verweise(t, b);
        assert_eq!(v(r#"{"downloadurl": "https:\/\/b.ch\/x\/App-1.2-amd64.AppImage"}"#), ["https://b.ch/x/App-1.2-amd64.AppImage"]); assert_eq!(v("<a href=https://b.ch/App.AppImage>x</a> AppImage"), ["https://b.ch/App.AppImage"]);
        assert_eq!(v(r#"<a href="App-2.appimage">App-2.appimage</a><a href="/w/App.AppImage.zsync">z</a><a href='//c.ch/App.AppImage?x=1&amp;y=2'>"#), ["https://a.ch/laden/App-2.appimage", "https://c.ch/App.AppImage?x=1&y=2"]);
        assert_eq!(verweise("<title><![CDATA[/s/1.6/s-1.6.AppImage]]></title><link>https://sourceforge.net/projects/s/files/s/1.6/s-1.6.AppImage/download</link>", "https://sourceforge.net/projects/s/rss?path=/"), ["https://sourceforge.net/projects/s/files/s/1.6/s-1.6.AppImage/download"]);
        assert_eq!(verweise(r#"<a href="//d.x.org/3/G-3.AppImage">a</a><code>G-3.AppImage</code><a href="H-4.AppImage">b</a>"#, "https://x.org/l/"), ["https://d.x.org/3/G-3.AppImage", "https://x.org/l/H-4.AppImage"]);
        assert_eq!(feld("files:\n  - url: a.AppImage\n    sha512: >-\n      abc==\n    size: 5\n", "sha512"), "abc=="); assert_eq!(feld("sha512: 'x'\nsize: 7", "size"), "7");
        let v: Vec<String> = ["scribus/1.6.7/scribus-1.6.7-linux-x86_64.AppImage/download", "scribus-devel/1.7.4/scribus-1.7.4-linux-x86_64.AppImage/download"].map(|x| format!("https://sourceforge.net/projects/scribus/files/{x}")).into(); assert_eq!(waehlen(&v, "scribus-*-linux-x86_64.AppImage", "").as_ref(), v.first()); assert_eq!(waehlen(&v[1..], "scribus-*-linux-x86_64.AppImage", "").as_ref(), v.last());
        assert_eq!(ordner(r#"<a href="8.9.0/">x</a><a href="v8.10.0/"><a href="alt/"><a href="9.0-beta1/">"#), ["v8.10.0", "8.9.0"]); assert!(!versionsordner("7dd8d6c50e5b31703f6680c0f888041fe403ee92") && versionsordner("26.12"));
    }
    #[test] fn richtige_datei() {
        let v: Vec<String> = ["https://a.ch/kDrive-3.8.9.2-arm64.AppImage", "https://a.ch/kDrive-3.8.10.1-amd64.AppImage", "https://a.ch/kDrive-3.8.9.2-amd64.AppImage", "https://a.ch/kDrive-4.0.0-beta1-amd64.AppImage", "https://boese.ch/kDrive-9.0-amd64.AppImage", "https://a.ch/Andere-99-amd64.AppImage"].iter().map(|s| (*s).to_string()).collect();
        assert_eq!(waehlen(&v, "kDrive-*-amd64.AppImage", "a.ch").as_deref(), Some("https://a.ch/kDrive-3.8.10.1-amd64.AppImage")); assert_eq!(waehlen(&v, "Fremd-*.AppImage", "a.ch"), None);
        assert_eq!(fassung("https://a.ch/v2.3/App.AppImage"), "2.3"); let k = nachbarn("3.8.9.2"); assert!(k.contains(&"3.8.9.3".into()) && k.contains(&"3.8.10.1".into()) && k.contains(&"4.0.0.0".into()) && k.len() < 25, "{k:?}"); assert!(nachbarn("2026a").is_empty());
        assert!(aehnlich("desktop-kDrive", &app("kDrive", "")) && aehnlich("lm-studio-1.AppImage", &app("LM Studio", "")) && !aehnlich("electron", &app("kDrive", "")) && !aehnlich("xy", &app("x", "")));
        assert_eq!(dateinamen(&app("kDrive", "3.8.9.2"), "kDrive.AppImage")[0], "kDrive-3.8.9.2-amd64.AppImage"); assert_eq!(orte(&["https://d.ch/drive/desktopclient/kDrive".into(), "https://github.com/a/kdrive".into(), "https://w3.org/1999/xlink".into()], &app("kDrive", "1")), ["https://d.ch/drive/desktopclient/"]);
    }
    #[test] fn angaben_von_electron() {
        assert_eq!(aus_electron("provider: generic\nurl: https://a.ch/desktop\nupdaterCacheDirName: x\n", "a"), Some(Quelle::Electron { adresse: "https://a.ch/desktop/latest-linux.yml".into() })); assert!(matches!(aus_electron("owner: Probe\nrepo: App\nprovider: github\n", "a"), Some(Quelle::GitHub { .. }))); assert_eq!(aus_electron("provider: generic\nurl: file:///x\n", "a"), None); assert_eq!(aus_electron("", "a"), None);
    }
    #[test] fn adressen_aus_programmen() {
        let mut s = std::collections::BTreeSet::new(); let weit: Vec<u8> = "https://weit.ch/Ä".encode_utf16().flat_map(u16::to_le_bytes).collect(); lesen::adressen_in(&[b"\0\0hhttps://a.ch/x/kDrive\0h", &weit[..], b"\0\0https://b.ch/y.\"ht"].concat(), &mut s); assert_eq!(s.into_iter().collect::<Vec<_>>(), ["https://a.ch/x/kDrive", "https://b.ch/y", "https://weit.ch/"]);
    }
}
