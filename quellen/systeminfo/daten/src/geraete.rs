// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alles Übrige, was angeschlossen oder verbunden ist: Monitor, Kamera, Ton, Eingabe, Drucker, Netzwerkspeicher
use crate::{anzeige::Bildschirm, format, ipp::Drucker, modell::{Art, Eintrag, Gruppe, Kopf, Liste, Ton}, netz::{Adapter, Funk, Sorte}, text::{geraetename, marke}, texte::{t, tf}, usb::Geraet, wurzel::Wurzel};
use std::collections::BTreeSet;

fn verbunden(usb: bool) -> &'static str { if usb { "USB" } else { t("Eingebaut") } }
/// Bildschirme aller Arten
pub fn monitore(b: &[Bildschirm]) -> Vec<Eintrag> {
    b.iter().map(|b| { let n = b.name(); let a = b.aufloesung(); let text = [n.as_str(), a.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", "); let c: Vec<String> = [Some(b.buchse().to_string()), b.hertz()].into_iter().flatten().filter(|s| !s.is_empty()).collect(); Eintrag::neu("screen", if b.intern { t("Eingebauter Bildschirm") } else { t("Monitor") }, if text.is_empty() { t("Unbekanntes Gerät").into() } else { text }, c.join(", ")).marke(marke(&b.edid.hersteller)) }).collect()
}
fn kameras(w: &Wurzel) -> Vec<Eintrag> {
    // Eine Kamera hat oft mehrere Anschlüsse; Index 0 liefert das Bild
    let b = "/sys/class/video4linux"; let mut g = BTreeSet::new(); w.ordner(b).into_iter().filter(|n| n.starts_with("video") && w.text(&format!("{b}/{n}/index")).as_deref() == Some("0")).filter_map(|n| { let z = w.ziel(&format!("{b}/{n}/device")).unwrap_or_default(); if !g.insert(if z.is_empty() { n.clone() } else { z.clone() }) { return None } let name = geraetename("", w.text(&format!("{b}/{n}/name"))?.split(':').next().unwrap_or("")); Some(Eintrag::neu("cam", t("Kamera"), &*name, verbunden(z.contains("/usb"))).marke(marke(&name))) }).collect()
}
fn ton(w: &Wurzel) -> Vec<Eintrag> {
    let karten = w.datei("/proc/asound/cards").unwrap_or_default(); let pcm = w.datei("/proc/asound/pcm").unwrap_or_default(); let (mut aus, mut ein) = (vec![], vec![]);
    for z in karten.lines() {
        let Some((nr, r)) = z.split_once('[') else { continue }; let Ok(nr) = nr.trim().parse::<u32>() else { continue }; let name = geraetename("", r.split_once(" - ").map(|x| x.1).unwrap_or("")); let meine: Vec<&str> = pcm.lines().filter(|p| p.split(['-', ':']).next().and_then(|n| n.trim().parse::<u32>().ok()) == Some(nr)).collect();
        let ort = w.ziel(&format!("/sys/class/sound/card{nr}/device")).unwrap_or_default(); let usb = ort.contains("/usb"); let fest = usb && ort.rsplit_once('/').and_then(|x| w.text(&format!("{}/removable", x.0))).as_deref() == Some("fixed"); let hdmi = !meine.is_empty() && meine.iter().all(|p| p.contains("HDMI") || p.contains("DisplayPort")); let klein = name.to_lowercase(); let kopf = ["headset", "headphone", "buds"].iter().any(|k| klein.contains(k));
        let n = if hdmi { t("Ton über den Monitor").to_string() } else if !usb || fest { t("Mainboard-Audio").into() } else { name.clone() }; let c = if hdmi { "HDMI, DisplayPort" } else if usb && !fest { "USB" } else { t("Eingebaut") }; let hat = |k: &str| meine.iter().any(|p| p.contains(k));
        if hat("playback") { aus.push(Eintrag::neu(if kopf { "headset" } else { "speaker" }, if kopf { t("Kopfhörer") } else { t("Lautsprecher") }, &*n, c).marke(marke(&name))) }
        if hat("capture") { ein.push(Eintrag::neu("mic", t("Mikrofon"), &*n, c).marke(marke(&name))) }
    } aus.extend(ein); aus
}
struct Eingabe { bus: u32, name: String, phys: String, sysfs: String, handler: String }
/// Tastaturen, Mäuse und Gamepads; je Gerät eine Zeile, auch wenn es sich mehrfach anmeldet
fn eingaben(w: &Wurzel) -> Vec<Eintrag> {
    let text = w.datei("/proc/bus/input/devices").unwrap_or_default(); let mut gesehen = BTreeSet::new(); let mut v = vec![];
    for a in text.split("\n\n") {
        let z = |k: &str| a.lines().find_map(|z| z.strip_prefix(k)).unwrap_or("").trim().to_string(); let e = Eingabe { bus: u32::from_str_radix(z("I: Bus=").get(..4).unwrap_or(""), 16).unwrap_or(0), name: geraetename("", z("N: Name=").trim_matches('"')), phys: z("P: Phys="), sysfs: z("S: Sysfs="), handler: z("H: Handlers=") };
        // 3 USB, 5 Bluetooth, 11 fest verdrahtet, 18 und 1c im Notebook; alles andere sind Knöpfe oder nachgebildete Geräte
        if ![0x3, 0x5, 0x11, 0x18, 0x1c].contains(&e.bus) || e.phys.is_empty() || e.sysfs.contains("/virtual/") && e.bus != 5 { continue }
        let klein = e.name.to_lowercase(); let h: Vec<&str> = e.handler.split_whitespace().collect(); let hat = |k: &str| h.iter().any(|h| h.starts_with(k));
        let (art, a): (Art, &str) = if hat("js") { ("pad", t("Gamepad")) } else if klein.contains("touchscreen") { ("screen", t("Berührungsbildschirm")) } else if klein.contains("touchpad") { ("mouse", t("Touchpad")) } else if klein.contains(" pen") || klein.contains("tablet") || klein.contains("stylus") { ("pen", t("Zeichentablett")) } else if hat("mouse") { ("mouse", t("Maus")) } else if h.contains(&"sysrq") { ("kbd", t("Tastatur")) } else { continue };
        // Am USB-Gerät hängt alles vor „/input0“; bei Bluetooth der Ordner des HID-Geräts. Beides wird nur verglichen und nie gezeigt.
        let gruppe = if e.bus == 3 { e.phys.split("/input").next().unwrap_or("").to_string() } else { e.sysfs.split("/input/").next().unwrap_or("").to_string() }; if !gesehen.insert(gruppe) { continue }
        let c = match e.bus { 3 => "USB".to_string(), 5 => "Bluetooth".into(), _ => t("Eingebaut").into() }; let akku = akku(w, &e.sysfs); let n = if klein.contains("at translated") { t("Eingebaute Tastatur").to_string() } else { e.name.clone() };
        let x = Eintrag::neu(art, a, &*n, match akku { Some(p) => format!("{c}, {}", tf("Akku {n} %", &[("{n}", &p.to_string())])), None => c }).marke(marke(&e.name)); // Auch diesen Namen kann der Benutzer vergeben haben
        v.push(if e.bus == 5 { x.privat() } else { x })
    }
    let rang = |e: &Eintrag| ["kbd", "mouse", "pen", "pad", "screen"].iter().position(|a| *a == e.art); v.sort_by_key(rang); v
}
/// Ladestand zum Gerät, dessen Ordner oberhalb des Eingabegeräts liegt
fn akku(w: &Wurzel, sysfs: &str) -> Option<u8> { let b = "/sys/class/power_supply"; let geraet = format!("/sys{}", sysfs.split("/input/").next()?); if geraet.len() < 6 { return None } w.ordner(b).into_iter().find(|n| w.ziel(&format!("{b}/{n}/device")).is_some_and(|z| z == geraet)).and_then(|n| w.zahl::<u8>(&format!("{b}/{n}/capacity"))).filter(|p| *p <= 100) }
/// Akku des Computers selbst
fn eigener_akku(w: &Wurzel) -> Vec<Eintrag> {
    let b = "/sys/class/power_supply"; w.ordner(b).into_iter().filter(|n| w.text(&format!("{b}/{n}/type")).as_deref() == Some("Battery") && w.text(&format!("{b}/{n}/scope")).as_deref() != Some("Device")).filter_map(|n| {
        let g = |d: &str| w.text(&format!("{b}/{n}/{d}")); let p: u32 = w.zahl(&format!("{b}/{n}/capacity"))?; let z = |d: &str| w.zahl::<f64>(&format!("{b}/{n}/{d}")); let gesund = z("energy_full").zip(z("energy_full_design")).or_else(|| z("charge_full").zip(z("charge_full_design"))).filter(|x| x.1 > 0.0).map(|x| (x.0 / x.1 * 100.0).min(100.0));
        let s = match g("status").as_deref() { Some("Charging") => t("lädt"), Some("Discharging") => t("entlädt"), Some("Full") => t("voll"), _ => "" }; let c = gesund.map(|g| tf("Kapazität noch {n} %", &[("{n}", &format::zahl(g, 0))])).unwrap_or_default(); let u = z("voltage_now").map(|x| x / 1e6).filter(|x| (2.0..60.0).contains(x)).map(|x| format::volt(x as f32)); let c = [Some(c).filter(|c| !c.is_empty()), u].into_iter().flatten().collect::<Vec<_>>().join(", "); Some(Eintrag::neu("battery", t("Akku"), if s.is_empty() { format!("{p} %") } else { format!("{p} %, {s}") }, c))
    }).collect()
}
pub struct Umfeld<'a> { pub bild: &'a [Bildschirm], pub netz: &'a [Adapter], pub funk: &'a Funk, pub usb: &'a [Geraet], pub drucker: &'a [Drucker] }
pub fn liste(w: &Wurzel, u: &Umfeld) -> Liste {
    let mut a = monitore(u.bild); a.extend(kameras(w)); a.extend(ton(w)); let mut b = eingaben(w);
    for g in u.usb.iter().filter(|g| g.art == "key") { b.push(Eintrag::neu("key", t("Sicherheitsschlüssel"), &*g.name, "USB").marke(marke(&g.hersteller))) } for g in u.usb.iter().filter(|g| ["phone", "photo"].contains(&g.art)) { b.push(Eintrag::neu(g.art, g.gattung, &*g.name, "USB").marke(marke(&g.hersteller))) }
    b.extend(eigener_akku(w)); for n in u.netz { let (s, ton) = n.stand(); b.push(match n.sorte { Sorte::Kabel => Eintrag::neu("lan", t("Kabelnetzwerk"), &*n.name, s), _ => Eintrag::neu("wifi", n.gattung(), &*n.name, s) }.ton(ton).marke(n.marke.clone())) }
    if u.funk.da { let (s, ton) = u.funk.stand(); b.push(Eintrag::neu("bt", "Bluetooth", s, if u.funk.fassung.is_empty() { String::new() } else { tf("Version {v}", &[("{v}", &u.funk.fassung)]) }).ton(ton)) }
    // Verbundene Funkgeräte, die nicht schon als Tastatur, Maus oder Gamepad dastehen
    // Diese Namen vergibt der Benutzer („iPhone von …“), im Bericht bleiben sie weg
    for g in &u.funk.geraete { if g.name.is_empty() || b.iter().any(|e| e.b == g.name) { continue } let (art, n): (Art, &str) = match g.art.as_str() { "input-keyboard" => ("kbd", t("Tastatur")), "input-mouse" => ("mouse", t("Maus")), "input-gaming" => ("pad", t("Gamepad")), "phone" => ("phone", t("Smartphone")), s if s.starts_with("audio-head") => ("headset", t("Kopfhörer")), s if s.starts_with("audio") => ("speaker", t("Lautsprecher")), _ => ("bt", t("Gerät")) }; let ziel = if art == "headset" || art == "speaker" { &mut a } else { &mut b }; ziel.push(Eintrag::neu(art, n, &*g.name, match g.akku { Some(p) => format!("Bluetooth, {}", tf("Akku {n} %", &[("{n}", &p.to_string())])), None => "Bluetooth".into() }).marke(marke(&g.name)).privat()) }
    for d in u.drucker { let (s, ton) = match d.stand { 4 => (t("Druckt gerade"), Ton::Gut), 5 => (t("Angehalten"), Ton::Matt), _ => (t("Bereit"), Ton::Gut) }; b.push(Eintrag::neu("printer", t("Drucker"), &*d.name, format!("{s}, {}", if d.usb { "USB" } else { t("Netzwerk") })).ton(ton).marke(marke(&d.name)).privat()) }
    for (n, art) in crate::netz::ablagen(w) { b.push(Eintrag::neu("nas", t("Netzwerkspeicher"), n, tf("Eingehängt über {a}", &[("{a}", art)])).privat()) }
    Liste { kopf: Kopf { art: "kbd", titel: t("Weitere Geräte").into(), unter: t("Alles, was angeschlossen oder verbunden ist").into(), marke: None }, gruppen: vec![Gruppe::neu(t("Bild und Ton"), a), Gruppe::neu(t("Eingabe, Netzwerk und Drucken"), b)].into_iter().filter(|g| !g.eintraege.is_empty()).collect(), distros: vec![] }
}
