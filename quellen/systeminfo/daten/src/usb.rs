// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alle USB-Geräte aus /sys/bus/usb/devices. Seriennummern werden nicht gelesen.
use crate::{format, kennungen, modell::{Art, Eintrag, Gruppe, Kopf, Laufwerk, Liste}, text::{geraetename, marke}, texte::{t, tf}, wurzel::Wurzel};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geraet { pub kennung: String, pub art: Art, pub gattung: &'static str, pub name: String, pub hersteller: String, pub mbit: f64, pub fassung: String, pub milliampere: u32, pub eigener_strom: bool, pub fest: bool, pub anschluesse: u32, pub belegt: u32, h: u16 }
/// `0x0404` ist als Dezimalzahl gemeint: 4.04
fn fassung(s: &str) -> String { u16::from_str_radix(s.trim(), 16).map(|n| if n == 0 { String::new() } else { format!("{:x}.{:02x}", n >> 8, n & 255) }).unwrap_or_default() }
struct Schnitt { ort: String, k: (u32, u32, u32), name: String }
fn einordnen(w: &Wurzel, o: &str, n: &str, h: u16, s: &[Schnitt], platten: &[Laufwerk]) -> (Art, &'static str) {
    let hat = |a: u32| s.iter().any(|s| s.k.0 == a); let klein = n.to_lowercase(); let klasse = w.hex(&format!("{o}/bDeviceClass")).unwrap_or(0);
    if klasse == 9 { return ("hub", "Hub") }
    if hat(8) {
        let z = w.ziel(o).unwrap_or_default(); let l: Vec<&Laufwerk> = platten.iter().filter(|p| w.ziel(&format!("/sys/block/{}", p.kennung)).is_some_and(|b| b.starts_with(&format!("{z}/")))).collect();
        return match l.first().map(|l| l.art) { Some("sd") => ("sd", t("Kartenleser")), Some(a @ ("bluray" | "dvd" | "floppy")) => (a, t("Laufwerk")), Some(a) => (a, t("Speicher")), None if klein.contains("card") || klein.contains("reader") => ("sd", t("Kartenleser")), None => ("usb", t("Speicher")) };
    }
    // Sicherheitsschlüssel: HID mit der FIDO-Nutzungsseite 0xF1D0, oder ein YubiKey nur mit Chipkarte
    let hid = || s.iter().filter(|s| s.k.0 == 3).flat_map(|s| w.ordner(&s.ort).into_iter().filter(|n| n.matches(':').count() == 2 && n.contains('.')).map(move |n| format!("{}/{n}", s.ort)));
    let anfang = |d: &str| w.bytes(&format!("{d}/report_descriptor"), 4096).unwrap_or_default(); if hid().any(|d| anfang(&d).starts_with(&[0x06, 0xd0, 0xf1])) || h == 0x1050 { return ("key", "FIDO2") }
    if hat(0x0b) { return ("key", t("Chipkarte")) }
    if klein.contains("fingerprint") || klein.contains("fingprint") { return ("bios", t("Fingerabdruckleser")) }
    if hat(0x0e) { return ("cam", t("Video")) }
    if hat(7) { return ("printer", t("Drucker")) }
    if hat(1) { return (if ["headset", "headphone", "earphone", "buds", "kopfh"].iter().any(|k| klein.contains(k)) { "headset" } else if ["microphone", "mikrofon", " mic"].iter().any(|k| klein.contains(k)) { "mic" } else { "speaker" }, t("Audio")) }
    if klasse == 0xe0 || hat(0xe0) { return if s.iter().any(|s| s.k == (0xe0, 1, 1)) { ("bt", t("Funk")) } else { ("wifi", t("Funk")) } }
    if s.iter().any(|s| s.k.0 == 6 || s.name == "MTP") { return if ["camera", "canon", "nikon", "eos", "lumix"].iter().any(|k| klein.contains(k)) { ("photo", t("Kamera")) } else { ("phone", t("Smartphone")) } }
    if s.iter().any(|s| s.k.0 == 2 && [6, 0x0a, 0x0d].contains(&s.k.1)) { return ("lan", t("Netzwerk")) }
    if hat(3) {
        if hid().any(|d| w.ordner(&format!("{d}/input")).iter().any(|i| w.ordner(&format!("{d}/input/{i}")).iter().any(|e| e.starts_with("js")))) { return ("pad", t("Eingabe")) }
        if hid().any(|d| matches!(anfang(&d).get(..4), Some([5, 0x0d, 9, 1 | 2]))) { return ("pen", t("Eingabe")) }
        // Welche Taste zuerst kommt, sagt das Gerät selbst: 1 Tastatur, 2 Maus
        return match s.iter().find(|s| s.k.0 == 3 && s.k.2 > 0).map(|s| s.k.2) { Some(1) => ("kbd", t("Eingabe")), Some(2) => ("mouse", t("Eingabe")), _ => ("bios", t("Gerät")) };
    }
    if klein.contains("wireless") || klein.contains("802.11") || klein.contains("wlan") { return ("wifi", t("Funk")) } ("bios", t("Gerät"))
}
/// (Geräte, Zahl der Controller)
pub fn lesen(w: &Wurzel, platten: &[Laufwerk]) -> (Vec<Geraet>, usize) {
    let b = "/sys/bus/usb/devices"; let alle = w.ordner(b); let mut controller = BTreeSet::new(); let mut roh = vec![];
    for n in &alle { if n.contains(':') { continue } let o = format!("{b}/{n}"); if n.starts_with("usb") { controller.insert(w.ziel(&o).and_then(|z| z.rsplit_once('/').map(|x| x.0.to_string()))); continue } let k = |d: &str| w.hex(&format!("{o}/{d}")).unwrap_or(0) as u16; roh.push((n.clone(), o.clone(), k("idVendor"), k("idProduct"))) }
    let namen = kennungen::lesen(w, kennungen::USB, &roh.iter().map(|r| (r.2, r.3)).collect::<Vec<_>>());
    let v = roh.into_iter().map(|(n, o, h, g)| {
        let s: Vec<Schnitt> = alle.iter().filter(|x| x.split_once(':').is_some_and(|x| x.0 == n)).map(|x| { let ort = format!("{b}/{x}"); let k = |d: &str| w.hex(&format!("{ort}/{d}")).unwrap_or(0); Schnitt { k: (k("bInterfaceClass"), k("bInterfaceSubClass"), k("bInterfaceProtocol")), name: w.text(&format!("{ort}/interface")).unwrap_or_default(), ort } }).collect();
        let hersteller = w.text(&format!("{o}/manufacturer")).or_else(|| namen.hersteller(h).map(String::from)).unwrap_or_default(); let produkt = w.text(&format!("{o}/product")).or_else(|| namen.geraet((h, g)).map(String::from)).unwrap_or_default(); let name = geraetename(&hersteller, &produkt); let (art, gattung) = einordnen(w, &o, &name, h, &s, platten); let anschluesse: u32 = w.zahl(&format!("{o}/maxchild")).unwrap_or(0);
        Geraet { art, gattung, name: if art == "hub" && (name.is_empty() || name.to_lowercase().ends_with("hub")) || name.is_empty() && art == "hub" { t("USB-Hub").into() } else if name.is_empty() { t("Unbekanntes Gerät").into() } else { name }, hersteller, mbit: w.zahl(&format!("{o}/speed")).unwrap_or(0.0), fassung: w.text(&format!("{o}/bcdDevice")).map(|s| fassung(&s)).unwrap_or_default(), milliampere: w.text(&format!("{o}/bMaxPower")).and_then(|s| s.trim_end_matches("mA").trim().parse().ok()).unwrap_or(0), eigener_strom: w.hex(&format!("{o}/bmAttributes")).is_some_and(|a| a & 0x40 != 0), fest: w.text(&format!("{o}/removable")).as_deref() == Some("fixed"), belegt: alle.iter().filter(|x| !x.contains(':') && x.strip_prefix(n.as_str()).is_some_and(|r| { let r = r.strip_prefix(if n.contains('.') || n.contains('-') { '.' } else { '-' }); r.is_some_and(|r| !r.is_empty() && !r.contains('.')) })).count() as u32, anschluesse, h, kennung: n }
    }).collect(); (v, controller.len())
}
impl Geraet {
    /// `genauer`: Firmware-Stand laut fwupd, falls bekannt
    pub fn eintrag(&self, genauer: Option<&str>) -> Eintrag {
        let b = if self.art == "hub" && self.anschluesse > 0 { tf("{h}, {n} Anschlüsse", &[("{h}", &self.name), ("{n}", &self.anschluesse.to_string())]) } else { self.name.clone() }; let f = genauer.unwrap_or(&self.fassung);
        let strom = if self.art == "hub" { tf("{n} belegt", &[("{n}", &self.belegt.to_string())]) } else if self.fest { t("intern").into() } else if self.eigener_strom || self.milliampere == 0 { t("eigene Stromversorgung").into() } else { tf("max. {n} mA", &[("{n}", &self.milliampere.to_string())]) };
        let c = if f.is_empty() { strom } else { format!("{}, {strom}", tf("Firmware {v}", &[("{v}", f)])) }; Eintrag::neu(self.art, format!("{}, {}", self.gattung, format::leitung(self.mbit)), b, c).marke(marke(&self.hersteller).or_else(|| marke(&self.name)))
    }
    pub fn nummer(&self) -> u16 { self.h }
}
pub fn liste(v: &[Geraet], controller: usize, genauer: &dyn Fn(&Geraet) -> Option<String>) -> Liste {
    let e = |schnell: bool| v.iter().filter(|g| (g.mbit >= 5000.0) == schnell).map(|g| g.eintrag(genauer(g).as_deref())).collect::<Vec<_>>();
    let unter = match (v.len(), controller) { (0, _) => t("Kein Gerät angeschlossen").to_string(), (1, _) => t("Ein Gerät").into(), (n, 0 | 1) => tf("{n} Geräte", &[("{n}", &n.to_string())]), (n, c) => tf("{n} Geräte an {c} Controllern", &[("{n}", &n.to_string()), ("{c}", &c.to_string())]) };
    Liste { kopf: Kopf { art: "hub", titel: t("USB-Geräte").into(), unter, marke: None }, gruppen: vec![Gruppe::neu(t("USB 3 und schneller"), e(true)), Gruppe::neu(t("USB 2"), e(false))].into_iter().filter(|g| !g.eintraege.is_empty()).collect(), distros: vec![] }
}
/// Ändert sich beim Ein- und Ausstecken
pub fn merkmal(w: &Wurzel) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); w.ordner("/sys/bus/usb/devices").hash(&mut h); h.finish() }
#[cfg(test)]
mod tests { use super::*; #[test] fn fassungen() { assert_eq!([fassung("0404"), fassung("6090"), fassung("0100"), fassung("0000")], ["4.04", "60.90", "1.00", ""]) } }
