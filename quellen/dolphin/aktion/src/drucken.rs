// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Druckt Dateien sofort auf dem Standarddrucker, ohne Fenster
use crate::{art::{self, Druck, Zwischen}, bild, melden::{self, laufen, melden, melden_knopf}, texte::{fehler, t, tf, zu}};
use std::{ffi::OsStr, path::{Path, PathBuf}, process::Command, time::Duration};
const UMWANDLER: &str = "/opt/onlyoffice/desktopeditors/converter/x2t";
const KURZ: Duration = Duration::from_secs(20);
/// CUPS-Befehl mit englischer Ausgabe und UTF-8 (danach richtet sich auch der Zeichensatz von Textdateien)
fn cups(n: &str) -> Command { let mut k = Command::new(n); k.env("LC_ALL", "C.UTF-8").env_remove("LANGUAGE"); k }
enum Drucker { Da(String), Keiner, OhneVorgabe, Stumm }
fn drucker() -> Drucker {
    let Ok(a) = laufen(cups("lpstat").arg("-d"), None, KURZ, None) else { return Drucker::Stumm };
    if let Some(n) = vorgabe(&a.aus) { return Drucker::Da(n) }
    // Steht der Dienst still, sagt „-d“ nur „keine Vorgabe“; erst „-r“ verrät es
    if laufen(cups("lpstat").arg("-r"), None, KURZ, None).map_or(true, |a| a.aus.contains("not running")) { return Drucker::Stumm }
    // Nur einer da: Dann ist klar, welcher gemeint ist
    let l = laufen(cups("lpstat").arg("-e"), None, KURZ, None).map(|a| a.aus).unwrap_or_default(); let v: Vec<&str> = l.lines().map(str::trim).filter(|z| !z.is_empty() && !z.contains(' ')).collect();
    match v[..] { [] => Drucker::Keiner, [n] => Drucker::Da(n.into()), _ => Drucker::OhneVorgabe }
}
fn vorgabe(aus: &str) -> Option<String> { aus.lines().find_map(|z| z.strip_prefix("system default destination:")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) }
/// Name, wie ihn der Benutzer kennt
fn anzeigename(d: &str) -> String {
    let a = laufen(cups("lpstat").args(["-l", "-p", d.split('/').next().unwrap_or(d)]), None, KURZ, None).map(|a| a.aus).unwrap_or_default();
    a.lines().find_map(|z| z.trim().strip_prefix("Description:")).map(str::trim).filter(|b| !b.is_empty()).unwrap_or(d).to_string()
}
fn auftrag(d: &str, titel: &str, datei: &Path, mehr: &[&str]) -> Result<(), String> {
    let titel: String = titel.chars().map(|c| if c.is_control() { ' ' } else { c }).take(120).collect();
    let mut k = cups("lp"); k.args(["-d", d, "-t", &titel]); for m in mehr { k.args(["-o", m]); } k.arg("--").arg(datei);
    match laufen(&mut k, None, Duration::from_secs(120), None) { Ok(a) if a.gut => Ok(()), Ok(a) => { eprintln!("{}", a.aus.trim()); let hat = |w: &[&str]| w.iter().any(|w| a.aus.contains(w));
            Err(if hat(&["does not exist"]) { t("Diesen Drucker gibt es nicht mehr.") } else if hat(&["not responding", "refused", "Unable to connect"]) { t("Der Druckdienst antwortet nicht.") } else { t("Der Druckdienst hat den Auftrag abgelehnt.") }.into()) }, Err(_) => Err(t("Der Druckdienst antwortet nicht.").into()) }
}
pub fn drucken(dateien: &[PathBuf]) -> bool {
    let einrichten = |titel, text| { if melden_knopf("printer", t(titel), t(text), t("Drucker einrichten")) { let _ = melden::starten("suieinstellungen", ["drucker"], None); } false };
    let d = match drucker() {
        Drucker::Da(d) => d, Drucker::Stumm => { melden("dialog-error", t("Drucken nicht möglich"), t("Der Druckdienst antwortet nicht.")); return false }
        Drucker::Keiner => return einrichten("Kein Drucker eingerichtet", "Richten Sie zuerst einen Drucker ein. Danach druckt „Drucken“ sofort."),
        Drucker::OhneVorgabe => return einrichten("Kein Standarddrucker gewählt", "Wählen Sie, welcher Drucker der Standard ist."),
    };
    let was = if let [x] = dateien { art::name(x) } else { tf("{} Dateien", &dateien.len().to_string()) }; let an = anzeigename(&d); let auf = tf("Auf „{}“", &an);
    let z = match Zwischen::neu() { Ok(z) => z, Err(e) => { melden("dialog-error", t("Drucken nicht möglich"), &fehler(&e)); return false } };
    if dateien.iter().any(|p| art::druck(p) == Some(Druck::Buero)) { melden("printer", t("Drucken wird vorbereitet"), &was) }
    // In der gewählten Reihenfolge; eine schlechte Datei hält die anderen nicht auf
    let schlecht: Vec<String> = dateien.iter().enumerate().filter_map(|(i, p)| eine(&d, p, &z.0, i).err().map(|e| zu(&art::name(p), &e))).collect(); drop(z);
    if !schlecht.is_empty() { melden("dialog-error", t("Drucken nicht möglich"), &schlecht.join("\n")); return false }
    melden("printer", t("Wird gedruckt"), &format!("{was}\n{auf}")); true
}
fn eine(d: &str, p: &Path, z: &Path, i: usize) -> Result<(), String> {
    let n = art::name(p); let f = |e: std::io::Error| fehler(&e); let passt = "print-scaling=auto-fit";
    match art::druck(p).ok_or_else(|| t("Dieses Format lässt sich nicht drucken.").to_string())? {
        Druck::Direkt => auftrag(d, &n, p, &[passt]),
        Druck::Bild => { let u = z.join(format!("{i}.bild")); let q = if bild_vorbereiten(p, &u) { &u } else { p }; auftrag(d, &n, q, &["print-scaling=fit"]) }
        Druck::Text => {
            // Über CUPS allein klebt der Text am Blattrand und bricht mitten im Wort um. Riesige Protokolle gehen trotzdem diesen schnellen Weg.
            let x = text(&std::fs::read(p).map_err(f)?); let u = z.join(format!("{i}.pdf")); let r = z.join(format!("{i}q.rtf"));
            if x.len() < 2_000_000 && std::fs::write(&r, rtf(&x)).is_ok() && umwandeln(&r, &u, z, i).is_ok() { return auftrag(d, &n, &u, &[passt]) }
            let u = z.join(format!("{i}.txt")); std::fs::write(&u, x).map_err(f)?; auftrag(d, &n, &u, &["document-format=text/plain"])
        }
        Druck::Buero => { let u = z.join(format!("{i}.pdf")); let e = art::endung(p);
            if e == "csv" || e == "tsv" { let r = z.join(format!("{i}q.rtf")); std::fs::write(&r, rtf(&spalten(&entschluesseln(&std::fs::read(p).map_err(f)?)))).map_err(f)?; umwandeln(&r, &u, z, i)? } else { umwandeln(p, &u, z, i)? }
            auftrag(d, &n, &u, &[passt]) }
    }
}
/// CUPS kennt weder WebP noch die Ausrichtung in Fotos. Falls nötig entsteht hier eine passende Kopie.
fn bild_vorbereiten(p: &Path, z: &Path) -> bool {
    let Ok(d) = std::fs::read(p) else { return false }; let Ok(f) = image::guess_format(&d) else { return false }; use image::{ImageFormat as F, metadata::Orientation};
    let a = if f == F::Jpeg { bild::ausrichtung(&d) } else { Orientation::NoTransforms }; if f == F::Tiff || (f == F::Jpeg && a == Orientation::NoTransforms) { return false }
    let Ok(mut b) = image::load_from_memory_with_format(&d, f) else { return false }; b.apply_orientation(a);
    // Durchsichtiges auf Weiss, wie auf Papier
    if b.color().has_alpha() { let mut r = b.to_rgba8(); for x in r.pixels_mut() { let a = x[3] as u32; for c in 0..3 { x[c] = ((x[c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8 } x[3] = 255 } b = r.into() }
    let b = image::DynamicImage::ImageRgb8(b.to_rgb8()); let Ok(f2) = std::fs::File::create(z) else { return false }; let w = std::io::BufWriter::new(f2);
    if f == F::Jpeg { b.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(w, 95)).is_ok() } else { b.write_with_encoder(image::codecs::png::PngEncoder::new(w)).is_ok() }
}
/// Text nach UTF-8 bringen (auch aus UTF-16 und der alten Windows-Kodierung)
fn entschluesseln(d: &[u8]) -> String {
    let u16s = |d: &[u8], g: bool| String::from_utf16_lossy(&d.chunks_exact(2).map(|b| if g { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) }).collect::<Vec<_>>());
    const W: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    match d { [0xff, 0xfe, r @ ..] => u16s(r, false), [0xfe, 0xff, r @ ..] => u16s(r, true), [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(), _ => match std::str::from_utf8(d) { Ok(s) => s.into(), Err(_) => d.iter().map(|&b| if (0x80..0xa0).contains(&b) { W[b as usize - 0x80] } else { b as char }).collect() } }
}
/// Text für den Drucker: Zeilenenden vereinheitlicht, Tabulatoren als Leerzeichen, keine Steuerzeichen
fn text(d: &[u8]) -> String {
    let t = entschluesseln(d); let mut aus = String::with_capacity(t.len()); let mut spalte = 0;
    for c in t.replace("\r\n", "\n").replace('\r', "\n").chars() { match c { '\t' => { let n = 8 - spalte % 8; aus.extend(std::iter::repeat_n(' ', n)); spalte += n } '\n' => { aus.push(c); spalte = 0 } '\x0c' => aus.push(c), c if c.is_control() => {} c => { aus.push(c); spalte += 1 } } } aus
}
/// Text als RTF: A4, Ränder, feste Schrift. Lange Zeilen brechen beim Wort um; ist vieles breiter als das Blatt (Tabellen), liegt es quer.
fn rtf(t: &str) -> String {
    let breit = t.lines().map(|z| z.chars().count()).filter(|n| *n > 88).count() * 3 > t.lines().count(); let (b, h, q) = if breit { (16838, 11906, "\\landscape") } else { (11906, 16838, "") };
    let mut a = format!("{{\\rtf1\\ansi\\ansicpg1252\\deff0{{\\fonttbl{{\\f0\\fmodern Liberation Mono;}}}}\\paperw{b}\\paperh{h}{q}\\margl1134\\margr1134\\margt1134\\margb1134\\f0\\fs{}\\sa0\\sb0 ", if breit { 17 } else { 20 });
    for c in t.trim_end().chars() { match c { '\n' => a += "\\par\n", '\x0c' => a += "\\page ", '\\' | '{' | '}' => { a.push('\\'); a.push(c) } ' '..='~' => a.push(c), c => { let mut p = [0u16; 2]; for w in c.encode_utf16(&mut p) { a += &format!("\\u{}?", *w as i16) } } } } a + "\\par}"
}
/// CSV als gerade Spalten. Trennzeichen ist, was in der ersten Zeile am häufigsten vorkommt.
fn spalten(t: &str) -> String {
    let kopf = t.lines().next().unwrap_or(""); let tr = [',', '\t', ';'].into_iter().max_by_key(|c| kopf.matches(*c).count()).unwrap_or(';'); let (mut zeilen, mut feld, mut in_text) = (vec![vec![]], String::new(), false); let mut c = t.chars().peekable();
    while let Some(x) = c.next() { match x {
        '"' if in_text && c.peek() == Some(&'"') => { feld.push('"'); c.next(); } '"' => in_text = !in_text, '\r' => {} x if x == tr && !in_text => zeilen.last_mut().unwrap().push(std::mem::take(&mut feld)),
        '\n' if !in_text => { zeilen.last_mut().unwrap().push(std::mem::take(&mut feld)); zeilen.push(vec![]) } '\n' => feld.push(' '), x => feld.push(x) } }
    zeilen.last_mut().unwrap().push(feld); let n = |s: &String| s.chars().count(); let breite: Vec<usize> = (0..zeilen.iter().map(Vec::len).max().unwrap_or(0)).map(|i| zeilen.iter().filter_map(|z| z.get(i)).map(n).max().unwrap_or(0)).collect();
    zeilen.iter().map(|z| z.iter().zip(&breite).map(|(f, b)| format!("{f}{}", " ".repeat(b - n(f) + 2))).collect::<String>().trim_end().to_string() + "\n").collect()
}
fn umwandeln(p: &Path, ziel: &Path, z: &Path, i: usize) -> Result<(), String> {
    if !melden::ausfuehrbar(Path::new(UMWANDLER)) { return Err(t("OnlyOffice fehlt. Es wandelt Office-Dateien zum Drucken um.").into()) } let f = |e: std::io::Error| fehler(&e);
    let minute = Duration::from_secs(60); let schriften = z.join("schriften");
    // Schriftliste des Systems, einmal je Druckauftrag (rund 0,2 s)
    if !schriften.is_dir() { std::fs::create_dir(&schriften).map_err(f)?; laufen(Command::new(UMWANDLER).args([OsStr::new("-create-allfonts"), schriften.as_os_str()]), None, minute, None).map_err(f)?; }
    // Eigener, einfacher Name: So kann kein Dateiname die Auftragsdatei durcheinanderbringen
    let q = z.join(format!("{i}.{}", art::endung(p))); std::fs::copy(p, &q).map_err(f)?;
    let (tmp, xml) = (z.join(format!("t{i}")), z.join(format!("{i}.xml"))); std::fs::create_dir(&tmp).map_err(f)?; let w = |p: &Path| p.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;");
    std::fs::write(&xml, format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><TaskQueueDataConvert><m_sFileFrom>{}</m_sFileFrom><m_sFileTo>{}</m_sFileTo><m_nFormatTo>513</m_nFormatTo><m_sAllFontsPath>{}</m_sAllFontsPath><m_sFontDir>{}</m_sFontDir><m_sTempDir>{}</m_sTempDir><m_bDontSaveAdditional>true</m_bDontSaveAdditional></TaskQueueDataConvert>", w(&q), w(ziel), w(&schriften.join("AllFonts.js")), w(&schriften), w(&tmp))).map_err(f)?;
    let gut = laufen(Command::new(UMWANDLER).arg(&xml), None, Duration::from_secs(300), None).is_ok_and(|a| a.gut);
    if gut && std::fs::read(ziel).is_ok_and(|d| d.starts_with(b"%PDF")) { Ok(()) } else { Err(t("Diese Datei lässt sich nicht umwandeln. Vielleicht ist sie beschädigt oder mit einem Passwort geschützt.").into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn kodierungen() {
        assert_eq!(text("Grüezi ’€\r\nx\ty".as_bytes()), "Grüezi ’€\nx       y"); assert_eq!(text(b"Gr\xfcezi \x84Z\xfcrich\x93 \x80"), "Grüezi „Zürich“ €"); assert_eq!(text(b"\xff\xfeG\0\xfc\0"), "Gü"); assert_eq!(text(b"\xef\xbb\xbfa\x1b"), "a");
        assert_eq!(spalten("Name;B\n\"Mü;ll\"\"er\";7,5\n"), "Name      B\nMü;ll\"er  7,5\n\n"); assert_eq!(spalten("a\tb,c"), "a  b,c\n");
        let r = rtf("ü{😀\nx\n"); assert!(r.ends_with(" \\u252?\\{\\u-10179?\\u-8704?\\par\nx\\par}"), "{r}"); assert!(!r.contains("landscape") && rtf(&"y".repeat(99)).contains("landscape"));
    }
    #[test] fn vorgabe_lesen() { assert_eq!(vorgabe("system default destination: HP_Büro\n").as_deref(), Some("HP_Büro")); assert_eq!(vorgabe("no system default destination\n"), None) }
}
