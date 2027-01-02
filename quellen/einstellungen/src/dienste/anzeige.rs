// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bildschirme über `kscreen-doctor` (libkscreen), Nachtlicht über KWin.
//! Alles Heikle läuft über `proben`: Ein eigener Wächter stellt den alten Zustand her, wenn niemand „Behalten“ drückt –
//! auch dann, wenn dieses Programm abstürzt oder der Bildschirm schwarz bleibt.
use super::*;
use crate::farbprofil;
use std::{collections::BTreeSet, io::Write, process::{Child, Command, Stdio}};
/// In der Sitzung mit dem neuen KWin kommt `kscreen-doctor` aus dessen Ordner: Der von Debian spricht ein älteres Protokoll und fände keinen Bildschirm.
static KD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| kwinwahl::kscreen_doctor(std::env::var_os("SUISSETUX_KWIN")));
/// So lange darf man überlegen
pub const FRIST: u64 = 15;

/// Name des Bildschirms aus seinen eigenen Angaben (EDID, Kennung 0xFC)
pub fn edid_name(e: &[u8]) -> Option<String> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None }
    e[54..126].chunks(18).find(|b| b[..4] == [0, 0, 0, 0xfc]).map(|b| b[5..18].iter().take_while(|c| **c != 10).map(|c| *c as char).collect::<String>().trim().to_string()).filter(|s| !s.is_empty())
}
fn bildschirmname(anschluss: &str) -> String {
    if ["eDP", "LVDS", "DSI"].iter().any(|p| anschluss.starts_with(p)) { return crate::t("Eingebauter Bildschirm").into() }
    edid(anschluss).and_then(|e| edid_name(&e)).unwrap_or_else(|| anschluss.into())
}
/// Eigene Angaben des Bildschirms, vom Kern gemerkt: Das Lesen weckt ihn nicht
pub fn edid(anschluss: &str) -> Option<Vec<u8>> { std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().find(|o| o.file_name().to_string_lossy().split_once('-').is_some_and(|(_, n)| n == anschluss)).and_then(|o| std::fs::read(o.path().join("edid")).ok()) }
pub fn auswerten(j: &serde_json::Value, name: impl Fn(&str) -> String) -> Vec<Schirm> {
    let z = |v: &serde_json::Value| v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)).unwrap_or(0) as i32;
    let mut v: Vec<Schirm> = j["outputs"].as_array().into_iter().flatten().filter(|o| o["connected"] == true).map(|o| {
        let n = o["name"].as_str().unwrap_or("").to_string();
        Schirm { name: name(&n), /* Seit 6.8 fehlt die Angabe bei Bildschirmen, die sich nicht abschalten lassen */ an: o["enabled"] != false, rang: z(&o["priority"]) as u32, x: z(&o["pos"]["x"]), y: z(&o["pos"]["y"]), massstab: o["scale"].as_f64().unwrap_or(1.0), drehung: z(&o["rotation"]).max(1),
            modus: o["currentModeId"].as_str().unwrap_or("").into(), empfohlen: o["preferredModes"][0].as_str().map(Into::into),
            modi: o["modes"].as_array().into_iter().flatten().map(|m| Modus { id: m["id"].as_str().unwrap_or("").into(), b: z(&m["size"]["width"]), h: z(&m["size"]["height"]), hz: m["refreshRate"].as_f64().unwrap_or(0.0) }).collect(),
            hell: o["brightness"].as_f64(), hdr: o["hdr"].as_bool(), weit: o["wcg"].as_bool(), vrr: o["vrrPolicy"].as_i64(), id: o["id"].as_i64().unwrap_or(0), spiegelt: o["replicationSource"].as_i64().unwrap_or(0),
            nits: o["sdr-brightness"].as_i64().filter(|_| o["hdr"] == true), farbe: o["iccProfilePath"].as_str().and_then(|p| farbprofil::aus_pfad(p, &farbprofil::ordner(), |p| p.is_file())), fremd: o["iccProfilePath"].is_string(), nits_ab_werk: 200, ddc: o["ddcCiAllowed"] == true, monitor: ddc::stand(&n, ddc::KONTRAST), scharf: ddc::stand(&n, ddc::SCHAERFE), anschluss: n, ..Default::default() }
    }).collect();
    for s in &mut v { s.fremd &= s.farbe.is_none() } v.sort_by_key(|s| s.id); v
}
/// Farbkraft und Spitzenhelligkeit stehen nicht im JSON, nur in der Ausgabe `-o`, und dort nur bei eingeschaltetem HDR; die Schärfe immer
pub fn mehr_werte(text: &str, v: &mut [Schirm]) {
    let mut klar = String::new(); let mut c = text.chars(); while let Some(z) = c.next() { if z == '\x1b' { for z in c.by_ref() { if z.is_ascii_alphabetic() { break } } } else { klar.push(z) } }
    let zahl = |s: &str| s.trim().split(|c: char| !c.is_ascii_digit() && c != '.').next().and_then(|n| n.parse::<f64>().ok()); let mut wer = None;
    for z in klar.lines().map(str::trim) {
        if let Some(r) = z.strip_prefix("Output: ") { let n = r.split_whitespace().nth(1).unwrap_or(""); wer = v.iter().position(|s| s.anschluss == n) } let Some(s) = wer.and_then(|i| v.get_mut(i)) else { continue };
        // Bei HDR gilt ein eigenes Farbprofil; das kennt erst KWin 6.8, davor meldet `kscreen-doctor` dazu nichts
        let bei_hdr = s.hdr == Some(true); let quelle = |r: &str| match r.trim() { "sRGB" => Some(Profil::Ueblich), "EDID" => Some(Profil::Monitor), "ICC" => Some(Profil::Datei(String::new())), _ => None };
        if let Some(r) = z.strip_prefix(if bei_hdr { "HDR color profile source:" } else { "Color profile source:" }) { s.profil = quelle(r).map(|q| match (q, s.profil.take()) { (Profil::Datei(_), Some(Profil::Datei(d))) => Profil::Datei(d), (q, _) => q }) }
        if let Some(r) = z.strip_prefix(if bei_hdr { "HDR ICC profile:" } else { "ICC profile:" }).map(str::trim).filter(|r| r.starts_with('/')) { if !bei_hdr || matches!(s.profil, Some(Profil::Datei(_))) { s.profil = Some(Profil::Datei(r.into())) } }
        if let Some(r) = z.strip_prefix("SDR gamut wideness:") { s.kraft = zahl(r).map(|k| (k / 100.0).clamp(0.0, 1.0)) }
        if let Some(r) = z.strip_prefix("Sharpness control: supported, set to") { s.schaerfe = zahl(r).map(|k| (k / 100.0).clamp(0.0, 1.0)) }
        // Wie `outputconfigurationstore.cpp` von KWin: mittlere Helligkeit des Bildschirms, aber mindestens 200 und höchstens 500
        if let Some(r) = z.strip_prefix("Max average brightness:") { s.nits_ab_werk = r.split_once("overridden with:").and_then(|(_, w)| zahl(w)).or_else(|| zahl(r)).map_or(200, |n| n.clamp(200.0, 500.0).round() as i64) }
        if let Some(r) = z.strip_prefix("Peak brightness:") { let eigen = r.split_once("overridden with:").and_then(|(_, w)| zahl(w)); s.gemessen = eigen.is_some(); s.spitze = eigen.or_else(|| zahl(r)).filter(|n| *n >= 1.0).map(|n| n.round() as i64) }
    }
}
/// Zwei gleiche Monitore: Der Anschluss steht dabei, sonst heissen beide gleich
fn unterscheidbar(v: &mut [Schirm]) { let n: Vec<String> = v.iter().map(|s| s.name.clone()).collect(); for s in v { if s.name != s.anschluss && n.iter().filter(|x| **x == s.name).count() > 1 { s.name = format!("{} ({})", s.name, s.anschluss) } } }
pub async fn lesen() -> Result<Anzeige, Fehler> {
    let (j, o) = ([KD.as_str(), "-j"], [KD.as_str(), "-o"]); let (j, o) = tokio::join!(laufen(&j), laufen(&o)); let j = serde_json::from_str(&j?)?; let e = kern::einstellungen::Einstellungen::laden(); let mut schirme = auswerten(&j, bildschirmname);
    mehr_werte(&o?, &mut schirme); unterscheidbar(&mut schirme);
    // Kontrast und Gamma liegen ohne HDR in einem eigenen Profil: Für den Benutzer ist das die übliche Einstellung
    for s in schirme.iter_mut().filter(|s| s.hdr != Some(true) && s.farbe.is_some() && matches!(s.profil, Some(Profil::Datei(_)))) { s.profil = Some(Profil::Ueblich) }
    if schirme.iter().any(|s| s.an && s.hdr == Some(true)) {
        // Bei HDR gilt nicht das Farbprofil, sondern der eigene Effekt; ein fremdes Profil ruht dann
        let da = bild::da().await; for s in schirme.iter_mut().filter(|s| s.an && s.hdr == Some(true)) { s.farbe = da.then(|| bild::lesen(&s.anschluss)); s.fremd = false; s.spiele = s.nits.map(spiele_lesen) } }
    Ok(Anzeige { schirme, nacht: e.nachtlicht, waerme: kde_lesen("kwinrc", "NightColor", "NightTemperature").and_then(|w| w.parse().ok()).unwrap_or(4500) })
}
impl Schirm {
    pub fn jetzt(&self) -> Option<&Modus> { self.modi.iter().find(|m| m.id == self.modus) }
    pub fn quer(&self) -> bool { !matches!(self.drehung, 2 | 8 | 32 | 128) }
    /// Fläche auf dem Schreibtisch, nach Drehung und Vergrösserung
    pub fn flaeche(&self) -> (i32, i32) {
        let (b, h) = self.jetzt().map(|m| (m.b, m.h)).unwrap_or((1920, 1080)); let (b, h) = if self.quer() { (b, h) } else { (h, b) }; let g = |x: i32| (x as f64 / self.massstab.max(0.1)).round() as i32; (g(b), g(h))
    }
    /// Auflösungen, grösste zuerst
    pub fn groessen(&self) -> Vec<(i32, i32)> { let mut v: Vec<_> = self.modi.iter().map(|m| (m.b, m.h)).filter(|g| g.0 >= 800 && g.1 >= 600 || self.jetzt().is_some_and(|j| (j.b, j.h) == *g)).collect::<BTreeSet<_>>().into_iter().collect(); v.sort_by_key(|g| std::cmp::Reverse(g.0 as i64 * g.1 as i64)); v }
    /// Bildraten der jetzigen Auflösung, höchste zuerst, je ganze Zahl nur eine
    pub fn raten(&self) -> Vec<&Modus> { let Some(j) = self.jetzt() else { return vec![] }; let mut v: Vec<&Modus> = self.modi.iter().filter(|m| (m.b, m.h) == (j.b, j.h)).collect(); v.sort_by(|a, b| b.hz.total_cmp(&a.hz)); v.dedup_by_key(|m| m.hz.round() as i64); v }
    pub fn mit_groesse(&self, g: (i32, i32)) -> Schirm {
        let hz = self.jetzt().map_or(60.0, |m| m.hz); let mut n = self.clone();
        // Gleiche Bildrate behalten, sonst die höchste, die es bei dieser Auflösung gibt
        if let Some(m) = self.modi.iter().filter(|m| (m.b, m.h) == g).max_by(|a, b| ((a.hz - hz).abs() < 1.0).cmp(&((b.hz - hz).abs() < 1.0)).then(a.hz.total_cmp(&b.hz))) { n.modus = m.id.clone() } n
    }
    /// Sinnvolle Vergrösserungen: Es bleibt immer genug Platz für ein Fenster
    pub fn stufen(&self) -> Vec<f64> { let (b, h) = self.jetzt().map(|m| (m.b, m.h)).unwrap_or((1920, 1080)); let kurz = b.min(h) as f64; let mut v: Vec<f64> = [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0].into_iter().filter(|s| *s == 1.0 || kurz / s >= 640.0).collect(); if !v.iter().any(|s| (s - self.massstab).abs() < 0.01) { v.push(self.massstab); v.sort_by(f64::total_cmp) } v }
}
/// Stufen der variablen Bildrate in der Reihenfolge der Anzeige, mit dem Wert von KWin
pub const VRR: [(i64, &str); 3] = [(0, "Aus"), (2, "Automatisch"), (1, "Immer")];
/// Beschreibung aller Bildschirme für `kscreen-doctor`; taugt darum auch für den Rückweg.
/// Ohne variable Bildrate: Die ändert nur `vrr`, und nur wenn der Benutzer sie wählt. Die Vorgabe „Aus“ kommt von KWin selbst.
pub fn befehle(v: &[Schirm]) -> Vec<String> {
    let mut aus = vec![];
    for s in v {
        let mut p = |t: String| aus.push(format!("output.{}.{t}", s.anschluss));
        if !s.an { p("disable".into()); continue }
        p("enable".into()); if !s.modus.is_empty() { p(format!("mode.{}", s.modus)) }
        p(format!("scale.{}", (s.massstab * 100.0).round() / 100.0)); p(format!("position.{},{}", s.x, s.y));
        p(format!("rotation.{}", match s.drehung { 2 => "left", 4 => "inverted", 8 => "right", 16 => "flipped", 32 => "flipped90", 64 => "flipped180", 128 => "flipped270", _ => "none" }));
        p(match v.iter().find(|q| s.spiegelt != 0 && q.id == s.spiegelt) { Some(q) => format!("mirror.{}", q.anschluss), None => "mirror.none".into() });
        if let Some(h) = s.hdr { p(format!("hdr.{}", if h { "enable" } else { "disable" })) } if let Some(h) = s.weit { p(format!("wcg.{}", if h { "enable" } else { "disable" })) }
    }
    // Rang zuletzt, dafür in der richtigen Reihenfolge. KWin zählt je nach Fassung ab 0 oder ab 1
    let mut r: Vec<&Schirm> = v.iter().filter(|s| s.an).collect(); r.sort_by_key(|s| s.rang); if r.len() > 1 { for (i, s) in r.iter().enumerate() { aus.push(format!("output.{}.priority.{}", s.anschluss, i + 1)) } }
    aus
}
/// Schiebt die übrigen nach, wenn `i` grösser oder kleiner wird, damit keine Lücke und keine Überdeckung entsteht
pub fn ersetzen(alt: &[Schirm], i: usize, neu: Schirm) -> Vec<Schirm> {
    let (a, (ab, ah), (nb, nh)) = (&alt[i], alt[i].flaeche(), neu.flaeche()); let mut v = alt.to_vec();
    for (k, s) in v.iter_mut().enumerate() { if k != i && s.an { if s.x >= a.x + ab { s.x += nb - ab } else if s.y >= a.y + ah { s.y += nh - ah } } }
    v[i] = neu; nullen(&mut v); v
}
/// Oben links ist immer 0,0
fn nullen(v: &mut [Schirm]) { let (x, y) = (v.iter().filter(|s| s.an).map(|s| s.x).min().unwrap_or(0), v.iter().filter(|s| s.an).map(|s| s.y).min().unwrap_or(0)); for s in v { s.x -= x; s.y -= y } }
/// Nach dem Ziehen: Bildschirm `i` an die nächste Kante eines anderen legen
pub fn anlegen(v: &[Schirm], i: usize, x: i32, y: i32) -> Vec<Schirm> {
    let (b, h) = v[i].flaeche(); let mut best: Option<(i64, i32, i32)> = None; let frei = |px: i32, py: i32| !v.iter().enumerate().any(|(k, s)| { let (sb, sh) = s.flaeche(); k != i && s.an && s.spiegelt == 0 && px < s.x + sb && px + b > s.x && py < s.y + sh && py + h > s.y });
    for (k, s) in v.iter().enumerate() { if k == i || !s.an || s.spiegelt != 0 { continue } let (sb, sh) = s.flaeche();
        // Nah an gleicher Ober- oder Unterkante rastet es dort ein
        let rasten = |w: i32, a: i32, l: i32, m: i32| { let w = w.clamp(a - m + 1, a + l - 1); [a, a + l - m].into_iter().find(|z| (z - w).abs() < l / 10).unwrap_or(w) };
        let (ry, rx) = (rasten(y, s.y, sh, h), rasten(x, s.x, sb, b));
        for (px, py) in [(s.x + sb, ry), (s.x - b, ry), (rx, s.y + sh), (rx, s.y - h)] { let d = (px - x) as i64 * (px - x) as i64 + (py - y) as i64 * (py - y) as i64; if frei(px, py) && best.is_none_or(|b| d < b.0) { best = Some((d, px, py)) } } }
    let mut n = v.to_vec(); if let Some((_, x, y)) = best { (n[i].x, n[i].y) = (x, y) } nullen(&mut n); n
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Betrieb { Erweitern, Gleich, Nur(usize) }
pub fn betrieb(v: &[Schirm]) -> Option<Betrieb> { let an: Vec<usize> = (0..v.len()).filter(|i| v[*i].an).collect(); if v.len() < 2 { None } else if let [i] = an[..] { Some(Betrieb::Nur(i)) } else if v.iter().any(|s| s.an && s.spiegelt != 0) { Some(Betrieb::Gleich) } else { Some(Betrieb::Erweitern) } }
pub fn umstellen(v: &[Schirm], b: Betrieb) -> Vec<Schirm> {
    let mut n = v.to_vec(); let erster = (0..v.len()).filter(|i| v[*i].an).min_by_key(|i| v[*i].rang).unwrap_or(0);
    for s in n.iter_mut() { s.spiegelt = 0; if s.modus.is_empty() { s.modus = s.empfohlen.clone().or_else(|| s.modi.first().map(|m| m.id.clone())).unwrap_or_default() } }
    match b {
        Betrieb::Nur(i) => for (k, s) in n.iter_mut().enumerate() { s.an = k == i; if s.an { (s.x, s.y, s.rang) = (0, 0, 1) } },
        Betrieb::Gleich => { let q = n[erster].id; for (k, s) in n.iter_mut().enumerate() { s.an = true; (s.x, s.y) = (0, 0); if k != erster { s.spiegelt = q; s.rang = 2 } else { s.rang = 1 } } }
        // Nebeneinander, der Hauptbildschirm links
        Betrieb::Erweitern => { let mut x = 0; let mut r = 1; for k in std::iter::once(erster).chain((0..v.len()).filter(|k| *k != erster)) { let s = &mut n[k]; s.an = true; (s.x, s.y, s.rang) = (x, 0, r); x += s.flaeche().0; r += 1 } }
    }
    n
}
pub async fn anwenden(b: &[String]) -> Result<(), Fehler> { let mut v = vec![KD.as_str()]; v.extend(b.iter().map(String::as_str)); laufen(&v).await.map(|_| ()) }
pub async fn helligkeit(anschluss: &str, v: f64) -> Result<(), Fehler> { anwenden(&[format!("output.{anschluss}.brightness.{}", (v * 100.0).round().clamp(5.0, 100.0))]).await }

pub async fn nits(anschluss: &str, n: i64) -> Result<(), Fehler> { anwenden(&[format!("output.{anschluss}.sdr-brightness.{}", n.clamp(50, 10000))]).await }
/// Kalibrierung von KDE, in der Fassung des laufenden KWin. Geht sie nicht auf, sagt es die Seite, statt still nichts zu tun
pub async fn kalibrieren(anschluss: &str) -> Result<(), Fehler> {
    let p = kwinwahl::programm(std::env::var_os("SUISSETUX_KWIN"), "hdrcalibrator"); if system::starten_und_nachsehen("hdrcalibrator", &[&p, anschluss]).await? { return Ok(()) }
    eprintln!("Kalibrierung: {p} ging gleich wieder zu"); Err(Hinweis("Die Kalibrierung liess sich nicht öffnen").into())
}
/// HDR von Windows-Spielen, getrennt vom Desktop. Dass sie sofort und für jedes Spiel gelten, besorgt `rahmen/kwin/spiele.h`
pub async fn spiele(hell: i64, spitze: i64, nits: i64) -> Result<(), Fehler> { spiele_schreiben(&Spiele::bezug(hell, nits), &spitze.clamp(100, 10_000).to_string()).await }
async fn spiele_schreiben(bezug: &str, spitze: &str) -> Result<(), Fehler> { kde("kwinrc", &[(SPIELE, "Reference", bezug), (SPIELE, "MaxLuminance", spitze)]).await?; kwin_neu().await }
const SPIELE: &str = "Windows_HDR";
fn spiele_lesen(nits: i64) -> Spiele { Spiele::aus(nits, kde_lesen("kwinrc", SPIELE, "Reference").as_deref(), kde_lesen("kwinrc", SPIELE, "MaxLuminance").as_deref()) }
pub async fn farbkraft(anschluss: &str, v: f64) -> Result<(), Fehler> { anwenden(&[format!("output.{anschluss}.sdrGamut.{}", (v * 100.0).round().clamp(0.0, 100.0))]).await }
pub async fn schaerfe(anschluss: &str, v: f64) -> Result<(), Fehler> { anwenden(&[format!("output.{anschluss}.sharpness.{}", (v * 100.0).round().clamp(0.0, 100.0))]).await }
fn ab_werk(anschluss: &str, nits: i64) -> [String; 2] { [format!("output.{anschluss}.sdr-brightness.{}", nits.clamp(200, 500)), format!("output.{anschluss}.sdrGamut.0")] }
/// `alt`: Kontrast und Gamma bei HDR, falls der Effekt geht; die Kalibrierung bleibt
pub async fn hdr_ab_werk(anschluss: &str, nits: i64, alt: Option<Farbe>) -> Result<(), Fehler> { anwenden(&ab_werk(anschluss, nits)).await?; if spiele_lesen(nits).eigen { spiele_schreiben("203", "1000").await? } if let Some(alt) = alt.filter(|f| !f.neutral()) { farbe(anschluss, Farbe::default(), alt, true).await? } Ok(()) }
/// Leerer Pfad: KWin nimmt das Profil weg und rechnet wieder ohne. Bis 6.6 schaltete der Pfad allein um, seither muss die Quelle dazu; beide Fassungen verstehen sie
fn profil_befehl(anschluss: &str, f: Farbe) -> Result<Vec<String>, Fehler> { Ok(vec![format!("output.{anschluss}.iccprofile.{}", farbprofil::ablegen(f)?), format!("output.{anschluss}.colorProfileSource.{}", if f.neutral() { "sRGB" } else { "ICC" })]) }
pub async fn farbe(anschluss: &str, neu: Farbe, alt: Farbe, hdr: bool) -> Result<(), Fehler> {
    if hdr { zuruecknehmen().await; if !neu.neutral() { waechter_starten([BILD.into(), anschluss.into(), bild::text(alt)])? } let r = bild::setzen(anschluss, neu).await; if r.is_err() { zuruecknehmen().await } return r }
    let b = profil_befehl(anschluss, neu)?; if neu.neutral() { zuruecknehmen().await; return anwenden(&b).await } proben_mit(b, profil_befehl(anschluss, alt)?).await
}

/// Ohne HDR und mit HDR hat KWin getrennte Felder; ein leerer Pfad nimmt die Datei weg
fn quelle_befehl(anschluss: &str, p: &Profil, hdr: bool) -> Vec<String> {
    let (feld, quelle) = if hdr { ("hdrIccProfile", "hdrColorProfileSource") } else { ("iccprofile", "colorProfileSource") }; let (pfad, art) = match p { Profil::Datei(d) => (d.as_str(), "ICC"), Profil::Monitor => ("", "EDID"), Profil::Ueblich => ("", if hdr { "EDID" } else { "sRGB" }) };
    vec![format!("output.{anschluss}.{feld}.{pfad}"), format!("output.{anschluss}.{quelle}.{art}")]
}
pub async fn profil(anschluss: &str, neu: &Profil, alt: &Profil, hdr: bool) -> Result<(), Fehler> { proben_mit(quelle_befehl(anschluss, neu, hdr), quelle_befehl(anschluss, alt, hdr)).await }
/// Fragt nach einer Datei und legt sie zu den eigenen Farbprofilen; `None` = abgebrochen
pub async fn profil_waehlen() -> Result<Option<String>, Fehler> { let Some(p) = portal::datei("Farbprofil auswählen", "Farbprofile", &["*.icc", "*.icm", "*.ICC", "*.ICM"], "DOWNLOAD").await? else { return Ok(None) }; Ok(Some(farbprofil::uebernehmen(std::path::Path::new(&p)).map_err(|e| { eprintln!("Farbprofil: {e}"); Hinweis("Das ist kein Farbprofil für einen Bildschirm") })?)) }

fn vrr_befehl(anschluss: &str, w: i64) -> String { format!("output.{anschluss}.vrrpolicy.{}", match w { 1 => "always", 2 => "automatic", _ => "never" }) }
pub async fn vrr(anschluss: &str, w: i64) -> Result<(), Fehler> { anwenden(&[vrr_befehl(anschluss, w)]).await }

/// Was am Monitor gilt, falls niemand „Behalten“ drückt: Der Wächter ist ein eigener Prozess, darum hier nachführen
static MONITOR_ALT: Mutex<Option<(String, u16)>> = Mutex::new(None);
fn monitor_alt() -> Option<(String, u16)> { MONITOR_ALT.lock().unwrap_or_else(|e| e.into_inner()).take() }
pub async fn monitor(anschluss: &str, neu: u16, alt: u16) -> Result<(), Fehler> {
    zuruecknehmen().await; waechter_starten([MONITOR.into(), anschluss.into(), alt.to_string()])?; *MONITOR_ALT.lock().unwrap_or_else(|e| e.into_inner()) = Some((anschluss.into(), alt));
    let r = ddc::setzen(anschluss, ddc::KONTRAST, neu).await; if r.is_err() { zuruecknehmen().await } r
}

static WAECHTER: Mutex<Option<Child>> = Mutex::new(None);
fn waechter() -> std::sync::MutexGuard<'static, Option<Child>> { WAECHTER.lock().unwrap_or_else(|e| e.into_inner()) }
/// Stellt um und lässt den Wächter mitzählen
pub async fn proben(neu: &[Schirm], alt: &[Schirm]) -> Result<(), Fehler> { let mut a = befehle(alt); a.extend(alt.iter().filter(|s| s.an).filter_map(modusmerk)); proben_mit(befehle(neu), a).await }
async fn proben_mit(neu: Vec<String>, alt: Vec<String>) -> Result<(), Fehler> {
    zuruecknehmen().await; waechter_starten(alt)?;
    if let Err(e) = anwenden(&neu).await { zuruecknehmen().await; return Err(e) } Ok(())
}
/// Auflösung und Bildrate im Klartext für den Rückweg: Die Nummer eines Modus gilt nur, bis der Bildschirm neu angesteckt wird
fn modusmerk(s: &Schirm) -> Option<String> { s.jetzt().map(|m| format!("{MODUS}{}={}x{}@{:.3}", s.anschluss, m.b, m.h, m.hz)) }
const MODUS: &str = "modus:";
/// Der Rückweg, passend zu dem, was jetzt angeschlossen ist. `kscreen-doctor` tut sonst gar nichts und meldet trotzdem Erfolg, sobald ein Bildschirm fehlt oder eine Nummer nicht mehr stimmt.
/// Zweiter Wert: Es fehlt ein Bildschirm, der alte Zustand gilt also noch nicht ganz
fn rueckweg_passend(alt: &[String], jetzt: &[Schirm]) -> (Vec<String>, bool) {
    let teile = |b: &str| b.strip_prefix("output.").and_then(|r| r.split_once('.')).map(|(n, w)| (n.to_string(), w.to_string())); let schirm = |n: &str| jetzt.iter().find(|s| s.anschluss == n); let mut fehlt = false; let mut aus = vec![];
    let modus = |s: &Schirm| -> Option<String> { let r = alt.iter().find_map(|b| b.strip_prefix(MODUS)?.strip_prefix(s.anschluss.as_str())?.strip_prefix('='))?; let (g, hz) = r.split_once('@')?; let (b, h) = g.split_once('x')?; let (b, h, hz): (i32, i32, f64) = (b.parse().ok()?, h.parse().ok()?, hz.parse().ok()?); s.modi.iter().filter(|m| (m.b, m.h) == (b, h)).min_by(|a, b| (a.hz - hz).abs().total_cmp(&(b.hz - hz).abs())).map(|m| m.id.clone()) };
    for b in alt.iter().filter(|b| !b.starts_with(MODUS)) {
        let Some((n, w)) = teile(b) else { aus.push(b.clone()); continue }; let Some(s) = schirm(&n) else { fehlt = true; continue };
        if let Some(q) = w.strip_prefix("mirror.") && q != "none" && schirm(q).is_none() { fehlt = true; aus.push(format!("output.{n}.mirror.none")); continue }
        if w.starts_with("mode.") && let Some(m) = modus(s) { aus.push(format!("output.{n}.mode.{m}")); continue }
        aus.push(b.clone());
    }
    // Nie den letzten Bildschirm ausschalten: Dann macht KWin selbst das Richtige
    if aus.iter().any(|b| b.ends_with(".disable")) && !aus.iter().any(|b| b.ends_with(".enable")) { aus.clear(); fehlt = true }
    (aus, fehlt)
}
/// Gilt wirklich, was verlangt wurde? Nur was sich eindeutig zurücklesen lässt
fn gilt(verlangt: &[String], jetzt: &[Schirm]) -> bool { let ist = befehle(jetzt); verlangt.iter().filter(|b| [".enable", ".disable"].iter().any(|e| b.ends_with(e)) && !b.contains(".hdr.") && !b.contains(".wcg.") || b.contains(".mode.") || b.contains(".scale.") || b.contains(".rotation.")).all(|b| ist.contains(b)) }
fn schirme_jetzt() -> Option<Vec<Schirm>> { let a = Command::new(KD.as_str()).arg("-j").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; Some(auswerten(&serde_json::from_slice(&a.stdout).ok()?, |n| n.into())).filter(|v| !v.is_empty()) }
/// Erstes Wort für den Rückweg über den Effekt oder den Monitor statt über `kscreen-doctor`
const BILD: &str = "bild"; const MONITOR: &str = "monitor";
/// Das eigene Programm. Kam inzwischen ein Update, liegt die laufende Datei nicht mehr da, aber am festen Ort die neue
fn selbst() -> std::path::PathBuf { std::env::current_exe().ok().filter(|p| p.is_file()).unwrap_or_else(|| "/usr/bin/suieinstellungen".into()) }
fn waechter_starten(alt: impl IntoIterator<Item = String>) -> Result<(), Fehler> {
    use std::os::unix::process::CommandExt;
    *waechter() = Some(Command::new(selbst()).arg("--waechter").arg((FRIST + 2).to_string()).args(alt).stdin(Stdio::piped()).stdout(Stdio::null()).process_group(0).spawn()?); Ok(())
}
/// „Behalten“: Der Wächter geht, ohne etwas zu tun. `false`, wenn er schon zurückgestellt hat
pub fn behalten() -> bool { let Some(mut k) = waechter().take() else { return false }; let gut = k.stdin.take().is_some_and(|mut s| s.write_all(b"behalten\n").is_ok()); if let Some((n, w)) = monitor_alt().filter(|_| !gut) { ddc::merken(&n, ddc::KONTRAST, w) } std::thread::spawn(move || k.wait()); gut }
/// Eingabe schliessen heisst für den Wächter: sofort zurück
pub async fn zuruecknehmen() { let k = waechter().take(); if let Some(mut k) = k { drop(k.stdin.take()); let _ = tokio::task::spawn_blocking(move || k.wait()).await; } if let Some((n, w)) = monitor_alt() { ddc::merken(&n, ddc::KONTRAST, w) } }
/// Endet die Sitzung mitten in der Nachfrage (Abmelden, Ausschaltknopf bei schwarzem Bild), käme niemand mehr zum Zurückstellen. Darum steht der alte Zustand so lange in dieser Datei, und der Desktop ruft beim nächsten Anmelden `--rueckweg` auf
fn rueckweg_datei() -> std::path::PathBuf { kern::konfig_ordner().join("suissetux/bildschirm-rueckweg.json") }
fn rueckweg_lesen(p: &std::path::Path) -> Option<(u32, Vec<String>)> { serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() }
/// Nur die eigene Datei wegräumen: Ein neuer Wächter kann schon seine hingelegt haben
fn rueckweg_weg(p: &std::path::Path) { if rueckweg_lesen(p).is_none_or(|(nr, _)| nr == std::process::id()) { let _ = std::fs::remove_file(p); } }
/// Was nach einer abgebrochenen Nachfrage noch zurückzustellen ist. `lebt`: Dieser Wächter zählt noch und macht es selbst
fn rueckweg_offen(p: &std::path::Path, lebt: impl Fn(u32) -> bool) -> Option<(u32, Vec<String>)> { rueckweg_lesen(p).filter(|(nr, _)| !lebt(*nr)) }
/// Fehlt ein Bildschirm, versucht es die nächste Anmeldung nochmals, höchstens eine Woche lang
fn rueckweg_erledigt(p: &std::path::Path, nr: u32, gelungen: bool) { let alt = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|z| z.elapsed().ok()).is_some_and(|v| v > Duration::from_secs(7 * 86400)); if (gelungen || alt) && rueckweg_lesen(p).is_some_and(|(n, _)| n == nr) { let _ = std::fs::remove_file(p); } }
fn waechter_lebt(nr: u32) -> bool { std::fs::read(format!("/proc/{nr}/cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|w| w == b"--waechter")) }
/// Der Benutzer ordnet selbst neu: Was von früher noch zurückzustellen wäre, gilt nicht mehr
pub fn rueckweg_vergessen() { let p = rueckweg_datei(); if let Some((nr, _)) = rueckweg_offen(&p, waechter_lebt) { rueckweg_erledigt(&p, nr, true) } }
pub fn rueckweg() -> i32 {
    let p = rueckweg_datei(); rueckweg_offen(&p, waechter_lebt).map_or(0, |(nr, a)| { let r = zurueck(&a); rueckweg_erledigt(&p, nr, r == 0); eprintln!("Eine Einstellung am Bildschirm wurde vor dem Abmelden nicht bestätigt: {}", if r == 0 { "Die alte gilt wieder" } else { "Das Zurückstellen ging noch nicht" }); r })
}
/// Eigener Prozess: `--waechter <sekunden> <alter Zustand …>`
pub fn wache(a: &[String]) -> i32 {
    let p = rueckweg_datei(); let alt = a.get(1..).unwrap_or_default(); if let Ok(j) = serde_json::to_string(&(std::process::id(), alt)) && let Err(e) = kern::sicher_schreiben(&p, &j) { eprintln!("Rückweg: {e}") }
    let frist = a.first().and_then(|s| s.parse().ok()).unwrap_or(FRIST + 2); let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut z = String::new(); let _ = std::io::stdin().read_line(&mut z); let _ = tx.send(z.trim() == "behalten"); });
    if rx.recv_timeout(Duration::from_secs(frist)).unwrap_or(false) { rueckweg_weg(&p); return 0 } let r = zurueck(alt); if r == 0 { rueckweg_weg(&p) } r
}
fn zurueck(a: &[String]) -> i32 {
    // Mehrere Versuche: Direkt nach dem Umstellen kann KWin noch beschäftigt sein
    if let Some([was, anschluss, f]) = a.get(..3) && [BILD, MONITOR].contains(&was.as_str()) {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
        for _ in 0..5 { if rt.block_on(async { if was == BILD { bild::setzen(anschluss, bild::aus(f)).await } else { ddc::setzen(anschluss, ddc::KONTRAST, f.parse()?).await } }).is_ok() { return 0 } std::thread::sleep(Duration::from_millis(700)) } return 1
    }
    for _ in 0..5 {
        if let Some(j) = schirme_jetzt() {
            // Ein Bildschirm fehlt: Was geht, gilt schon. Die Datei bleibt für die nächste Anmeldung liegen
            let (b, fehlt) = rueckweg_passend(a, &j); if b.is_empty() { return i32::from(fehlt) }
            if Command::new(KD.as_str()).args(&b).stdin(Stdio::null()).status().is_ok_and(|s| s.success()) { std::thread::sleep(Duration::from_millis(400)); if schirme_jetzt().is_some_and(|j| gilt(&b, &j)) { return i32::from(fehlt) } }
        }
        std::thread::sleep(Duration::from_millis(700))
    } 1
}

pub async fn waerme(k: u32) -> Result<(), Fehler> {
    kde("kwinrc", &[("NightColor", "NightTemperature", &k.clamp(2000, 6000).to_string())]).await?; kwin_neu().await?;
    let _ = sitzung().await?.call_method(Some("org.kde.KWin"), "/org/kde/KWin/NightLight", Some("org.kde.KWin.NightLight"), "stopPreview", &()).await; Ok(())
}
pub async fn waerme_probe(k: u32) -> Result<(), Fehler> { sitzung().await?.call_method(Some("org.kde.KWin"), "/org/kde/KWin/NightLight", Some("org.kde.KWin.NightLight"), "preview", &(k,)).await?; Ok(()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn s(id: i64, x: i32, rang: u32) -> Schirm { let m = |i: &str, b, h, hz| Modus { id: i.into(), b, h, hz }; Schirm { anschluss: format!("DP-{id}"), name: "x".into(), an: true, rang, x, massstab: 1.0, drehung: 1, modus: "1".into(), modi: vec![m("1", 1920, 1080, 60.0), m("2", 1920, 1080, 144.0), m("3", 3840, 2160, 60.0), m("4", 3840, 2160, 30.0), m("5", 640, 480, 60.0)], id, ..Default::default() } }
    #[test] fn json() {
        let j = serde_json::json!({"outputs": [{"id": 1, "name": "DP-1", "connected": true, "enabled": true, "priority": 1, "pos": {"x": 0, "y": 0}, "scale": 1.25, "rotation": 1, "currentModeId": "7", "preferredModes": ["7"], "hdr": false, "modes": [{"id": "7", "size": {"width": 2560, "height": 1440}, "refreshRate": 59.95}]}, {"id": 2, "name": "HDMI-1", "connected": false}]});
        let v = auswerten(&j, |n| n.into()); assert_eq!(v.len(), 1); assert_eq!(v[0].flaeche(), (2048, 1152)); assert_eq!((v[0].hdr, v[0].hell, v[0].vrr), (Some(false), None, None));
        let b = befehle(&v); assert!(b.contains(&"output.DP-1.scale.1.25".into()) && b.contains(&"output.DP-1.mode.7".into()) && b.contains(&"output.DP-1.hdr.disable".into()) && !b.iter().any(|x| x.contains("priority")));
    }
    #[test] fn rueckweg_nach_abgebrochener_nachfrage() {
        let p = std::env::temp_dir().join(format!("sx-rueckweg-{}.json", std::process::id())); let a = vec!["output.DP-1.scale.1.25".to_string()]; let hin = |nr: u32| std::fs::write(&p, serde_json::to_string(&(nr, &a)).unwrap()).unwrap();
        assert_eq!(rueckweg_offen(&p, |_| false), None); hin(7); assert_eq!(rueckweg_offen(&p, |n| n == 7), None, "der Wächter zählt noch"); assert!(p.exists()); assert_eq!(rueckweg_offen(&p, |_| false), Some((7, a.clone()))); rueckweg_erledigt(&p, 7, false); assert!(p.exists(), "nochmals bei der nächsten Anmeldung"); rueckweg_erledigt(&p, 8, true); assert!(p.exists(), "gehört einem neuen Wächter"); rueckweg_erledigt(&p, 7, true); assert!(!p.exists(), "nur einmal");
        hin(7); rueckweg_weg(&p); assert!(p.exists(), "gehört einem anderen Wächter"); hin(std::process::id()); rueckweg_weg(&p); assert!(!p.exists());
    }
    /// KWin zählt den Rang ab 0: Beim Umstellen blieb sonst der falsche Hauptbildschirm
    #[test] fn hauptbildschirm_bleibt() {
        let r = |v: &[Schirm]| befehle(v).into_iter().filter(|b| b.contains("priority")).collect::<Vec<_>>(); let v = vec![s(1, 1920, 1), s(2, 0, 0)]; assert_eq!(r(&v), ["output.DP-2.priority.1", "output.DP-1.priority.2"]); assert_eq!(r(&umstellen(&v, Betrieb::Erweitern))[0], "output.DP-2.priority.1");
        assert_eq!(r(&[s(1, 0, 2), s(2, 0, 1)])[0], "output.DP-2.priority.1");
    }
    #[test] fn gleiche_monitore() { let mut v = vec![s(1, 0, 0), s(2, 0, 1), s(3, 0, 2)]; v[2].name = "y".into(); unterscheidbar(&mut v); assert_eq!(v.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["x (DP-1)", "x (DP-2)", "y"]); }
    #[test] fn rueckweg_bei_anderen_bildschirmen() {
        let v = vec![s(1, 0, 0), s(2, 1920, 1)]; let mut a = befehle(&v); a.extend(v.iter().filter_map(modusmerk)); assert!(a.contains(&"modus:DP-1=1920x1080@60.000".into())); let (b, f) = rueckweg_passend(&a, &v); assert_eq!((b, f), (befehle(&v), false)); assert!(gilt(&befehle(&v), &v));
        // neu angesteckt: andere Nummern, gleiche Auflösung und Bildrate
        let mut n = v.clone(); for m in &mut n[0].modi { m.id = format!("9{}", m.id) } n[0].modus = "93".into(); let (b, f) = rueckweg_passend(&a, &n); assert!(!f && b.contains(&"output.DP-1.mode.91".into()) && !gilt(&b, &n)); n[0].modus = "91".into(); assert!(gilt(&b, &n));
        // einer ist weg
        let (b, f) = rueckweg_passend(&a, &v[..1]); assert!(f && !b.is_empty() && b.iter().all(|b| b.starts_with("output.DP-1.")));
        // nie dunkel: Übrig ist nur der, der vorher aus war
        let aus = umstellen(&v, Betrieb::Nur(0)); assert_eq!(rueckweg_passend(&befehle(&aus), &v[1..]), (vec![], true));
        let g = umstellen(&v, Betrieb::Gleich); assert!(rueckweg_passend(&befehle(&g), &v[1..]).0.contains(&"output.DP-2.mirror.none".into()));
    }
    #[test] fn aufloesung_behaelt_bildrate() { let a = s(1, 0, 1); assert_eq!(a.mit_groesse((3840, 2160)).modus, "3"); assert_eq!(a.groessen(), [(3840, 2160), (1920, 1080)]); assert_eq!(a.raten().iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["2", "1"]); let mut b = a.clone(); b.modus = "2".into(); assert_eq!(b.mit_groesse((3840, 2160)).modus, "3"); }
    #[test] fn nachbar_rueckt_nach() { let v = vec![s(1, 0, 1), s(2, 1920, 2)]; let mut n = v[0].clone(); n.massstab = 1.5; let r = ersetzen(&v, 0, n); assert_eq!((r[1].x, r[0].flaeche()), (1280, (1280, 720))); let mut l = v[1].clone(); l.drehung = 2; assert_eq!(ersetzen(&v, 1, l)[1].flaeche(), (1080, 1920)); }
    #[test] fn ziehen_rastet_ohne_ueberdeckung() {
        let v = vec![s(1, 0, 1), s(2, 1920, 2)];
        let r = anlegen(&v, 1, -1500, 40); assert_eq!((r[1].x, r[1].y, r[0].x), (0, 0, 1920)); let r = anlegen(&v, 1, 30, 900); assert_eq!((r[1].x, r[1].y), (0, 1080)); let r = anlegen(&v, 1, 200, 10); let (a, b) = (&r[0], &r[1]); assert!(b.x >= a.x + 1920 || a.x >= b.x + 1920 || b.y >= a.y + 1080 || a.y >= b.y + 1080);
    }
    #[test] fn betriebsarten() {
        let v = vec![s(1, 0, 2), s(2, 1920, 1)]; assert_eq!(betrieb(&v), Some(Betrieb::Erweitern)); let g = umstellen(&v, Betrieb::Gleich); assert_eq!((betrieb(&g), g[0].spiegelt), (Some(Betrieb::Gleich), 2)); assert!(befehle(&g).contains(&"output.DP-1.mirror.DP-2".into()));
        let n = umstellen(&v, Betrieb::Nur(0)); assert_eq!(betrieb(&n), Some(Betrieb::Nur(0))); assert!(befehle(&n).contains(&"output.DP-2.disable".into())); let e = umstellen(&n, Betrieb::Erweitern); assert_eq!((e[0].x, e[1].x, e[1].an), (0, 1920, true)); assert_eq!(betrieb(&v[..1]), None);
        for b in [Betrieb::Erweitern, Betrieb::Gleich, Betrieb::Nur(1)] { assert!(umstellen(&v, b).iter().any(|s| s.an)) }
    }
    /// Auflösung, Bildrate, Lage, Betrieb: Die Wahl des Benutzers zur variablen Bildrate bleibt unberührt
    #[test] fn vrr_nur_auf_wunsch() {
        let mut v = vec![s(1, 0, 1), s(2, 1920, 2)]; v[0].vrr = Some(0); v[1].vrr = Some(1); let gross = ersetzen(&v, 0, v[0].mit_groesse((3840, 2160)));
        for n in [v.clone(), gross, umstellen(&v, Betrieb::Gleich), umstellen(&v, Betrieb::Nur(1)), anlegen(&v, 1, -900, 0)] { assert_eq!((n[0].vrr, n[1].vrr), (Some(0), Some(1))); assert!(!befehle(&n).iter().any(|b| b.contains("vrr"))) }
        assert_eq!(VRR.map(|x| vrr_befehl("DP-1", x.0)), ["output.DP-1.vrrpolicy.never", "output.DP-1.vrrpolicy.automatic", "output.DP-1.vrrpolicy.always"]);
    }
    #[test] fn schaerfe_und_ddc_nur_wenn_gemeldet() {
        let j = serde_json::json!({"outputs": [{"id": 1, "name": "DP-1", "connected": true, "enabled": true, "ddcCiAllowed": true}, {"id": 2, "name": "DP-2", "connected": true, "enabled": true, "ddcCiAllowed": false}, {"id": 3, "name": "DP-3", "connected": true, "enabled": true}]});
        let mut v = auswerten(&j, |n| n.into()); mehr_werte("Output: 1 DP-1 a\n\tSharpness control: supported, set to 35%\nOutput: 2 DP-2 b\n\tSharpness control: unsupported\n", &mut v); assert_eq!(v.iter().map(|s| (s.ddc, s.schaerfe, s.monitor)).collect::<Vec<_>>(), [(true, Some(0.35), None), (false, None, None), (false, None, None)]);
        assert_eq!(ab_werk("DP-1", 350), ["output.DP-1.sdr-brightness.350", "output.DP-1.sdrGamut.0"]); assert!(!befehle(&v).iter().any(|b| b.contains("sharp") || b.contains("ddc")));
    }
    /// Texte wie in `doctor.cpp` von libkscreen 6.6.4, mit Farbzeichen
    #[test] fn hdr_aus_der_ausgabe() {
        let j = |hdr: bool| serde_json::json!({"outputs": [{"id": 1, "name": "DP-1", "connected": true, "enabled": true, "hdr": hdr, "sdr-brightness": 230, "wcg": hdr, "iccProfilePath": "/usr/share/color/x.icc"}, {"id": 2, "name": "HDMI-A-1", "connected": true, "enabled": true, "iccProfilePath": ""}, {"id": 3, "name": "DP-3", "connected": true, "enabled": true}]});
        let mut v = auswerten(&j(true), |n| n.into()); assert_eq!((v[0].nits, v[0].farbe, v[0].fremd, v[1].hdr, v[1].farbe, v[1].fremd, v[2].farbe, v[2].fremd), (Some(230), None, true, None, Some(Farbe::default()), false, None, false));
        let g = |s: &str| format!("\x1b[01;33m\t\t{s}: \x1b[0;0m"); let aus = |spitze: &str| format!("\x1b[01;32mOutput: \x1b[0;0m1 DP-1 abc-def\n\t\x1b[01;32menabled\n{}enabled\n{}230 nits\n{}35%\n{}{spitze}\n{}400 nits\n\x1b[01;32mOutput: \x1b[0;0m2 HDMI-A-1 x\n{}incapable\n", g("HDR"), g("SDR brightness"), g("SDR gamut wideness"), g("Peak brightness"), g("Max average brightness"), g("HDR"));
        mehr_werte(&aus("603.7 nits\x1b[01;33m, overridden with: \x1b[0;0m810 nits"), &mut v); assert_eq!((v[0].kraft, v[0].spitze, v[0].gemessen, v[1].kraft, v[1].spitze), (Some(0.35), Some(810), true, None, None)); assert_eq!((v[0].nits_ab_werk, v[1].nits_ab_werk), (400, 200));
        mehr_werte(&aus("603.7 nits"), &mut v); assert_eq!((v[0].spitze, v[0].gemessen), (Some(604), false)); mehr_werte(&aus("unknown"), &mut v); assert_eq!((v[0].spitze, v[0].gemessen), (None, false));
        assert_eq!(auswerten(&j(false), |n| n.into())[0].nits, None);
    }
    /// Texte wie in `doctor.cpp` von libkscreen 6.8.4; 6.6 schreibt nur die beiden Zeilen ohne „HDR“
    #[test] fn farbprofil_mit_und_ohne_hdr() {
        let lies = |hdr: bool, text: &str| { let mut n = s(1, 0, 1); n.hdr = Some(hdr); let mut v = vec![n]; mehr_werte(&format!("Output: 1 DP-1 a\n{text}"), &mut v); v[0].profil.clone() }; let neu = "\tHDR: enabled\n\t\tHDR color profile source: ICC\n\t\tHDR ICC profile: /a/mit Leer.zeichen.icc\n\tICC profile: none\n\tColor profile source: sRGB\n";
        assert_eq!(lies(true, neu), Some(Profil::Datei("/a/mit Leer.zeichen.icc".into()))); assert_eq!(lies(false, neu), Some(Profil::Ueblich)); assert_eq!(lies(true, "\t\tHDR color profile source: EDID\n\t\tHDR ICC profile: /alt.icc\n"), Some(Profil::Monitor));
        assert_eq!(lies(false, "\tICC profile: /x.icc\n\tColor profile source: ICC\n"), Some(Profil::Datei("/x.icc".into()))); assert_eq!(lies(false, "\tICC profile: /x.icc\n\tColor profile source: EDID\n"), Some(Profil::Monitor)); assert_eq!(lies(true, "\tICC profile: /x.icc\n\tColor profile source: ICC\n"), None); assert_eq!(lies(true, "\t\tHDR color profile source: incapable\n"), None);
        assert_eq!(quelle_befehl("DP-1", &Profil::Datei("/a b.icc".into()), true), ["output.DP-1.hdrIccProfile./a b.icc", "output.DP-1.hdrColorProfileSource.ICC"]); assert_eq!(quelle_befehl("DP-1", &Profil::Ueblich, true)[1], "output.DP-1.hdrColorProfileSource.EDID"); assert_eq!(quelle_befehl("DP-1", &Profil::Ueblich, false), ["output.DP-1.iccprofile.", "output.DP-1.colorProfileSource.sRGB"]);
    }
    /// Andere Umstellungen rühren das Farbprofil nicht an; neutral heisst ausdrücklich: kein Profil
    #[test] fn profil_nur_auf_wunsch() { let mut v = vec![s(1, 0, 1)]; v[0].farbe = Some(Farbe { kontrast: 120, gamma: 100 }); assert!(!befehle(&v).iter().any(|b| b.contains("icc"))); assert_eq!(profil_befehl("DP-1", Farbe::default()).unwrap(), ["output.DP-1.iccprofile.", "output.DP-1.colorProfileSource.sRGB"]); }
    /// Wie bei KDE: HDR und grosser Farbraum zusammen, das Profil bleibt bei KWin stehen und gilt nach HDR wieder
    #[test] fn hdr_laesst_das_profil_stehen() {
        let pfad = farbprofil::ordner().join("kontrast-120-gamma-90.icc"); let j = |hdr: bool| serde_json::json!({"outputs": [{"id": 1, "name": "DP-1", "connected": true, "enabled": true, "hdr": hdr, "wcg": hdr, "iccProfilePath": pfad.to_str().unwrap()}]});
        for hdr in [true, false] { let v = auswerten(&j(hdr), |n| n.into()); assert!(v[0].farbe.is_some() && !v[0].fremd); let b = befehle(&v); let w = if hdr { "enable" } else { "disable" }; assert!(b.contains(&format!("output.DP-1.hdr.{w}")) && b.contains(&format!("output.DP-1.wcg.{w}"))); assert!(!b.iter().any(|b| ["icc", "colorProfile", "rightnessOverride", "sdr", "brightness"].iter().any(|x| b.contains(x)))) }
    }
    #[test] fn edid() { let mut e = vec![0u8; 128]; e[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]); e[72..77].copy_from_slice(&[0, 0, 0, 0xfc, 0]); e[77..90].copy_from_slice(b"Dell U2720\n  "); assert_eq!(edid_name(&e).as_deref(), Some("Dell U2720")); assert_eq!(edid_name(&e[..90]), None); }
}
