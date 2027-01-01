// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Finger einlernen: das Bild aus dem Installer und das kleine Programm mit Rechten.
//!
//! Die Oberfläche ruft `/usr/lib/suissetux/finger-einrichten <finger>` über pkexec auf, zum Löschen `--loeschen <finger>` oder `--alle`; immer nur für das eigene Konto. Fehlt das Fingerpaket, weil es bei der Installation
//! nicht gewählt war, spielt es dieses zuerst ein; danach übernimmt `suissetux-fingerabdruck`. So bleibt es bei einer Passwortfrage.
use crate::{daten::Schritt, stil::Farben, umstellen};
use iced::{Element, Theme, widget::{stack, svg}};
use std::{collections::BTreeSet, io::Write, os::unix::process::CommandExt, process::{Command, ExitCode, Stdio}, sync::LazyLock, time::Instant};

pub const PROGRAMM: &str = "/usr/lib/suissetux/finger-einrichten";
pub const VERWALTEN: &str = "/usr/bin/suissetux-fingerabdruck";
/// Ausgänge dieses Programms; 0 bis 9 kommen von `suissetux-fingerabdruck`
pub const OHNE_NETZ: i32 = 10; pub const NICHT_INSTALLIERT: i32 = 11;
/// Gleiche Reihenfolge wie `protokoll::FINGER`
pub const NAMEN: [&str; 10] = ["Rechter Zeigefinger", "Rechter Mittelfinger", "Rechter Daumen", "Rechter Ringfinger", "Rechter kleiner Finger", "Linker Zeigefinger", "Linker Mittelfinger", "Linker Daumen", "Linker Ringfinger", "Linker kleiner Finger"];

/// Wie weit das Einlernen ist
#[derive(Clone, Debug, PartialEq)]
pub enum Lage { Wahl, /// Das Passwortfenster ist offen
    Passwort, Paket(Schritt, u8), Laeuft { nr: u32, von: u32, hinweis: &'static str, seit: Instant }, Fertig, Fehler(&'static str) }
impl Lage {
    pub fn unterwegs(&self) -> bool { matches!(self, Lage::Passwort | Lage::Paket(..) | Lage::Laeuft { .. }) }
    /// Zeile von `suissetux-fingerabdruck` oder von unserem Programm
    pub fn weiter(&mut self, z: &str) {
        if let Some(r) = z.strip_prefix("Paket: ") { if let Some((s, p)) = r.split_once(' ').and_then(|(s, p)| Some((match s { "laden" => Schritt::Laden, _ => Schritt::Einspielen }, p.parse().ok()?))) { *self = Lage::Paket(s, p) } return }
        if z.starts_with("Enrolling ") || z.starts_with("Using device ") { if !matches!(self, Lage::Laeuft { .. }) { *self = Lage::Laeuft { nr: 0, von: 0, hinweis: "Den Finger auf den Sensor legen und wieder abheben.", seit: Instant::now() } } return }
        let Lage::Laeuft { nr, von, hinweis, seit } = self else { return };
        if let Some(n) = z.strip_prefix("Berührungen: ").and_then(|n| n.trim().parse().ok()) { *von = n; return }
        let Some(e) = z.strip_prefix("Enroll result: ") else { return };
        *hinweis = match e.trim() {
            "enroll-stage-passed" => { *nr += 1; *von = (*von).max(*nr); *seit = Instant::now(); ["Jetzt mehr mit der unteren Hälfte.", "Gut. Finger abheben und wieder auflegen.", "Jetzt etwas weiter links auflegen.", "Jetzt etwas weiter rechts auflegen.", "Jetzt mehr mit der Fingerspitze."][*nr as usize % 5] }
            "enroll-swipe-too-short" | "enroll-too-fast" => "Das war zu kurz. Bitte etwas länger.", "enroll-finger-not-centered" => "Bitte den Finger in die Mitte legen.", "enroll-remove-and-retry" => "Finger abheben und noch einmal auflegen.", "enroll-retry-scan" => "Nicht lesbar. Bitte noch einmal auflegen.",
            "enroll-duplicate" => { *self = Lage::Fehler("Dieser Finger ist schon gespeichert, vielleicht bei einem anderen Benutzer. Bitte einen anderen nehmen."); return }
            "enroll-disconnected" => { *self = Lage::Fehler("Der Sensor antwortet nicht mehr. Ist er richtig angeschlossen?"); return }
            _ => return,
        };
    }
}

// ---------------------------------------------------------------------- Bild
const SENSOR: &str = include_str!("../../installer/oberflaeche/ui/bilder/sensor.svg");
const SENSOR_GUT: &str = include_str!("../../installer/oberflaeche/ui/bilder/sensor-gut.svg");
/// Linien des Abdrucks mit ihrer Farbe, von innen nach aussen
static LINIEN: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| include_str!("../../installer/oberflaeche/ui/abdruck.slint").lines().filter_map(|z| { let (d, r) = z.split_once("{ d: \"")?.1.split_once("\", f: ")?; Some((d, r.split([' ', '}']).next()?)) }).collect());
/// Seitenverhältnis der Zeichnung
const B: f32 = 470.0; const H: f32 = 560.0;

fn ebene<'a, M: 'a>(inhalt: String, hoch: f32, da: f32) -> Element<'a, M> { svg::Svg::new(svg::Handle::from_memory(inhalt.into_bytes())).width(hoch * B / H).height(hoch).style(|_: &Theme, _| svg::Style { color: None }).opacity(da).into() }
fn rahmen(inhalt: &str) -> String { format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {B} {H}">{inhalt}</svg>"#) }
fn ring(anteil: f32) -> String {
    let w = anteil.min(0.9995) * std::f32::consts::TAU;
    format!(r##"<path d="M235 75A205 205 0 {} 1 {:.2} {:.2}" fill="none" stroke="#22A565" stroke-width="9" stroke-linecap="round"/>"##, (anteil > 0.5) as u8, 235.0 + 205.0 * w.sin(), 280.0 - 205.0 * w.cos())
}
fn linien(v: &[(&str, &str)]) -> String { rahmen(&v.iter().map(|(d, f)| format!(r#"<path d="{d}" fill="none" stroke="{f}" stroke-width="5.4" stroke-linecap="round"/>"#)).collect::<String>()) }
/// Anteil des Rings: läuft in knapp einer halben Sekunde zum neuen Wert
fn ringstand(nr: u32, von: u32, s: f32) -> f32 { if von == 0 { return 0.0 } let x = 1.0 - (1.0 - (s / 0.45).min(1.0)).powi(3); ((nr.saturating_sub(1)) as f32 + if nr == 0 { 0.0 } else { x }) / von as f32 }

/// Derselbe Sensor wie im Installer: Mit jeder Berührung füllen sich Abdruck und Ring
pub fn bild<'a, M: 'a>(f: Farben, lage: &Lage, hoch: f32, jetzt: Instant, bewegt: bool) -> Element<'a, M> {
    let grund = if f.dunkel { SENSOR.replace("#DCEBFA", "#2B3A52") } else { SENSOR.into() }; let mut e = stack![ebene(grund, hoch, f.da)]; let alle = &*LINIEN;
    let (anteil, voll) = match lage { Lage::Fertig => (1.0, alle.len()), Lage::Laeuft { nr, von, seit, .. } => (ringstand(*nr, *von, if bewegt { jetzt.saturating_duration_since(*seit).as_secs_f32() } else { 9.0 }), if *von == 0 { 0 } else { (*nr as usize * alle.len() / *von as usize).min(alle.len()) }), _ => return e.into() };
    e = e.push(ebene(rahmen(&format!(r#"<circle cx="235" cy="280" r="205" fill="none" stroke="{}" stroke-width="9"/>{}"#, if f.dunkel { "#3F587A" } else { "#BBD3EA" }, if anteil > 0.004 { ring(anteil) } else { String::new() })), hoch, f.da));
    if voll > 0 { e = e.push(ebene(linien(&alle[..voll]), hoch, f.da)) }
    if let Lage::Laeuft { seit, .. } = lage && voll < alle.len() {
        let puls = if bewegt { (1.0 - (jetzt.saturating_duration_since(*seit).as_secs_f32() / 1.6 * std::f32::consts::TAU).cos()) / 2.0 } else { 0.7 }; e = e.push(ebene(linien(&alle[voll..(voll + 2).min(alle.len())]), hoch, f.da * puls * 0.55));
    }
    if *lage == Lage::Fertig { e = e.push(ebene(if f.dunkel { SENSOR_GUT.replace("#F5F8FB", "#292B31") } else { SENSOR_GUT.into() }, hoch, f.da)) }
    e.into()
}

// ---------------------------------------------------------------------- Sensor am PC, auch ohne Fingerpaket
/// Der Chipsailing CS9711 läuft nur mit unserem eigenen Treiber
const CS9711: &str = "2541:0236";
/// Geräteliste, die udev von libfprint mitbringt. Im zweiten Teil stehen Sensoren, für die es keinen Treiber gibt.
const LISTE: &str = "/usr/lib/udev/hwdb.d/60-autosuspend-fingerprint-reader.hwdb";
fn bekannte(liste: &str) -> BTreeSet<String> {
    let mut v: BTreeSet<String> = liste.lines().take_while(|z| !z.starts_with("# Known unsupported")).filter_map(|z| { let r = z.strip_prefix("usb:v")?; Some(format!("{}:{}", r.get(..4)?, r.get(4..)?.strip_prefix('p')?.get(..4)?).to_ascii_lowercase()) }).collect(); v.insert(CS9711.into()); v
}
fn am_usb() -> Vec<String> {
    let lies = |p: &std::path::Path, n: &str| std::fs::read_to_string(p.join(n)).map(|t| t.trim().to_ascii_lowercase()).unwrap_or_default();
    std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten().map(|e| format!("{}:{}", lies(&e.path(), "idVendor"), lies(&e.path(), "idProduct"))).filter(|k| k.len() == 9).collect()
}
pub fn sensor_am_usb() -> bool { let b = bekannte(&std::fs::read_to_string(LISTE).unwrap_or_default()); am_usb().iter().any(|k| b.contains(k)) }

// ---------------------------------------------------------------------- Programm mit Rechten
/// Dieselben Pakete wie `finger()` im Installer
fn pakete(cs9711: bool) -> Vec<&'static str> { let mut v = vec!["fprintd", "suissetux-fingerabdruck"]; if cs9711 { v.push("suissetux-cs9711") } v }
fn fehlende() -> Vec<&'static str> { let da = umstellen::installiert(); pakete(am_usb().iter().any(|k| k == CS9711)).into_iter().filter(|p| !da.contains(*p)).collect() }
fn sagen(z: &str) { let mut a = std::io::stdout(); let _ = writeln!(a, "{z}").and_then(|()| a.flush()); }
fn einspielen() -> i32 {
    let fehlt = fehlende(); if fehlt.is_empty() { return 0 } sagen("Paket: laden 0");
    let mut melden = |s: Schritt, p: u8| sagen(&format!("Paket: {} {p}", if s == Schritt::Laden { "laden" } else { "einspielen" }));
    let listen = umstellen::apt(&["update", "-o", "APT::Update::Error-Mode=any"], &mut |_, _| {}); let mut a = vec!["install", "-y", "--no-install-recommends"]; a.extend(fehlt);
    if umstellen::apt(&a, &mut melden) { 0 } else if umstellen::ohne_netz(listen) { OHNE_NETZ } else { NICHT_INSTALLIERT }
}
/// Name des Kontos, das pkexec aufgerufen hat; nie eine Angabe von aussen
fn konto() -> Option<String> { let u = std::env::var("PKEXEC_UID").ok()?; std::fs::read_to_string("/etc/passwd").ok()?.lines().map(|z| z.split(':').collect::<Vec<_>>()).find(|f| f.len() > 2 && f[2] == u).map(|f| f[0].to_string()) }
pub fn haupt(a: &[String]) -> ExitCode {
    let root = || rustix::process::geteuid().is_root(); let nein = |t: &str| { eprintln!("finger-einrichten: {t}"); ExitCode::from(2) };
    let kennt = |f: &String| protokoll::FINGER.contains(&f.as_str());
    let weg = match a { [w, f] if w == "--loeschen" && kennt(f) => Some(Some(f)), [w] if w == "--alle" => Some(None), _ => None };
    if let Some(f) = weg {
        if !root() { return nein("nur als root") } let Some(wer) = konto() else { return nein("nur über pkexec") }; let mut k = Command::new(VERWALTEN); match f { Some(f) => k.args(["loeschen", &wer, f]), None => k.args(["entfernen", &wer]) };
        let e = k.stdin(Stdio::null()).exec(); eprintln!("{VERWALTEN}: {e}"); return ExitCode::from(NICHT_INSTALLIERT as u8)
    }
    let finger = match a { [d] if d == "--pakete" => return if root() { ExitCode::from(einspielen() as u8) } else { nein("nur als root") }, [f] if kennt(f) => f, _ => return nein("genau einen Finger angeben, zum Beispiel right-index-finger") };
    if !root() { return nein("nur als root") } let Some(wer) = konto() else { return nein("nur über pkexec") };
    if !fehlende().is_empty() {
        // Als eigener Dienst: Wer mittendrin die Einstellungen schliesst oder sich abmeldet, hinterlässt kein halbes Paket
        let r = Command::new("systemd-run").args(["--quiet", "--collect", "--wait", "--pipe", "--service-type=exec", "--unit=suissetux-finger-pakete", "--description=SuisseTux: Fingerabdruck installieren", "--", "systemd-inhibit", "--what=shutdown:sleep", "--mode=block", "--who=SuisseTux", "--why=Ein Programm wird installiert", PROGRAMM, "--pakete"]).stdin(Stdio::null()).status();
        match r.map(|s| s.code()) { Ok(Some(0)) => {} Ok(c) => return ExitCode::from(c.unwrap_or(NICHT_INSTALLIERT) as u8), Err(e) => { eprintln!("systemd-run: {e}"); return ExitCode::from(NICHT_INSTALLIERT as u8) } }
    }
    let e = Command::new(VERWALTEN).args(["einrichten", &wer, finger, "--bis-eingabe-endet"]).exec(); eprintln!("{VERWALTEN}: {e}"); ExitCode::from(NICHT_INSTALLIERT as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ablauf() {
        let mut l = Lage::Passwort; for (z, s) in [("Paket: laden 40", Lage::Paket(Schritt::Laden, 40)), ("Paket: einspielen 7", Lage::Paket(Schritt::Einspielen, 7))] { l.weiter(z); assert_eq!(l, s) }
        l.weiter("Paket: x"); l.weiter("Finger immer wieder auflegen, jedes Mal ein wenig anders (left-thumb)."); assert_eq!(l, Lage::Paket(Schritt::Einspielen, 7));
        let stand = |l: &Lage| match l { Lage::Laeuft { nr, von, hinweis, .. } => (*nr, *von, *hinweis), x => panic!("{x:?}") };
        for z in ["Using device /net/reactivated/Fprint/Device/0", "Enrolling left-thumb finger.", "Berührungen: 5"] { l.weiter(z) } assert_eq!((stand(&l).0, stand(&l).1), (0, 5));
        l.weiter("Enroll result: enroll-stage-passed"); assert_eq!(stand(&l), (1, 5, "Gut. Finger abheben und wieder auflegen.")); l.weiter("Enroll result: enroll-retry-scan"); assert_eq!(stand(&l), (1, 5, "Nicht lesbar. Bitte noch einmal auflegen."));
        for _ in 0..6 { l.weiter("Enroll result: enroll-stage-passed") } assert_eq!((stand(&l).0, stand(&l).1), (7, 7)); l.weiter("Enroll result: enroll-completed"); assert_eq!(stand(&l).0, 7);
        l.weiter("Enroll result: enroll-duplicate"); assert!(matches!(l, Lage::Fehler(_))); l.weiter("Enroll result: enroll-stage-passed"); assert!(matches!(l, Lage::Fehler(_)));
    }
    #[test] fn ring_und_linien() { assert_eq!((ringstand(0, 5, 9.0), ringstand(5, 5, 9.0), ringstand(3, 0, 9.0)), (0.0, 1.0, 0.0)); assert!((ringstand(2, 4, 0.0) - 0.25).abs() < 1e-6); assert!(LINIEN.len() > 15 && LINIEN.iter().all(|(d, f)| d.starts_with('M') && f.len() == 7 && f.starts_with('#')), "{:?}", LINIEN.iter().map(|l| l.1).collect::<Vec<_>>()) }
    #[test] fn geraeteliste() {
        let b = bekannte("# Supported by libfprint driver x\nusb:v08FFp1600*\n ID_AUTOSUSPEND=1\nusb:kaputt\nusb:v12\n\n# Known unsupported devices\nusb:v0A5Cp5802*\n"); assert_eq!(b.into_iter().collect::<Vec<_>>(), ["08ff:1600", CS9711]);
        if let Ok(t) = std::fs::read_to_string(LISTE) { assert!(bekannte(&t).len() > 100) }
    }
    #[test] fn nur_feste_finger() { for a in [vec!["zeh"], vec!["right-thumb", "alex"], vec!["--pakete", "vim"], vec!["-o"], vec![], vec!["--loeschen"], vec!["--loeschen", "zeh"], vec!["--loeschen", "left-thumb", "alex"], vec!["--alle", "alex"], vec!["--alle"]] { let a: Vec<String> = a.into_iter().map(String::from).collect(); assert_eq!(format!("{:?}", haupt(&a)), format!("{:?}", ExitCode::from(2)), "{a:?}") } assert_eq!(NAMEN.len(), protokoll::FINGER.len()) }
}
