// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Firmware-Stände. Die App zeigt sie nur an und spielt nichts ein; „Aktuell“ steht nur, wenn fwupd es bestätigt.
use crate::{bus::{self, Bus}, grafik::Karte, mainboard::Brett, modell::{Art, Eintrag, Gruppe, Kopf, Laufwerk, Liste, Ton}, netz::{Adapter, Sorte}, paket::Pakete, prozessor::Prozessor, text::{geraetename, hersteller, marke, sauber}, texte::{t, tf}, usb::Geraet};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stand { Aktuell, Update(String), #[default] Anzeige }
/// Ein Gerät, wie fwupd es kennt
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bekannt { pub plugin: String, pub name: String, pub hersteller: String, pub fassung: String, pub stand: Stand }
const ERNEUERBAR: u64 = 1 << 1; const IM_VERZEICHNIS: u64 = 1 << 5;
/// Paket mit der Firmware für Geräte
pub const PAKET: &str = "firmware-linux";
/// `None`: fwupd ist nicht da oder noch am Starten
pub fn fragen(b: &Bus) -> Option<Vec<Bekannt>> {
    // Antwortet fwupd auf ein Gerät gar nicht, schweigt es auch zu den übrigen; jedes einzeln abzuwarten hielte alles auf
    let mut stumm = false;
    Some(b.fwupd_geraete()?.iter().map(|d| {
        let g = |k: &str| bus::text(d, k).map(|s| sauber(&s, 60)).unwrap_or_default(); let f = bus::zahl(d, "Flags").unwrap_or(0); let id = bus::text(d, "DeviceId").filter(|i| i.len() == 40 && i.bytes().all(|b| b.is_ascii_hexdigit()));
        // Ohne Eintrag im Verzeichnis der Hersteller sagt „nichts Neues“ gar nichts aus
        let stand = match id { Some(i) if !stumm && f & ERNEUERBAR != 0 && f & IM_VERZEICHNIS != 0 => { let ab = std::time::Instant::now(); let n = b.fwupd_neuer(&i); stumm = n == Err(false) && ab.elapsed().as_secs() >= 5; match n { Ok(n) => Stand::Update(sauber(&n, 40)), Err(true) => Stand::Aktuell, Err(false) => Stand::Anzeige } } _ => Stand::Anzeige };
        Bekannt { plugin: g("Plugin"), name: g("Name"), hersteller: g("Vendor"), fassung: g("Version"), stand }
    }).collect())
}
fn eintrag(art: Art, a: impl Into<String>, b: impl Into<String>, s: &Stand) -> Eintrag { match s { Stand::Aktuell => Eintrag::neu(art, a, b, t("Aktuell")).ton(Ton::Gut), Stand::Update(n) => Eintrag::neu(art, a, b, tf("Update auf {v}", &[("{v}", n)])).ton(Ton::Neu), Stand::Anzeige => Eintrag::neu(art, a, b, t("Nur Anzeige")) } }
pub struct Umfeld<'a> { pub bekannt: Option<&'a [Bekannt]>, pub brett: &'a Brett, pub prozessor: &'a Prozessor, pub karten: &'a [Karte], pub platten: &'a [Laufwerk], pub netz: &'a [Adapter], pub usb: &'a [Geraet], pub pakete: &'a Pakete, pub paket_neu: Option<bool> }
pub fn liste(u: &Umfeld) -> Liste {
    let k = u.bekannt.unwrap_or(&[]); let von = |p: &str| k.iter().find(|b| b.plugin == p); let stand = |b: Option<&Bekannt>| b.map(|b| b.stand.clone()).unwrap_or_default(); let mut v = vec![];
    if !u.brett.bios.is_empty() { v.push(eintrag("bios", "UEFI-BIOS", &*u.brett.bios, &stand(k.iter().find(|b| b.plugin.starts_with("uefi_capsule") && b.name == "System Firmware"))).marke(marke(&u.brett.hersteller))) }
    if !u.prozessor.mikrocode.is_empty() { v.push(eintrag("cpu", t("Prozessor-Mikrocode"), &*u.prozessor.mikrocode, &stand(von("cpu"))).marke(marke(&u.prozessor.hersteller))) }
    for g in u.karten.iter().filter(|g| !g.vbios.is_empty()) { v.push(eintrag("gpu", t("Grafikkarten-BIOS"), &*g.vbios, &Stand::Anzeige).marke(g.marke())) }
    if let Some(b) = von("tpm") { v.push(eintrag("tpm", "TPM", format!("{} {}", b.hersteller, b.fassung).trim(), &b.stand).marke(marke(&b.hersteller))) }
    if let Some(b) = von("uefi_dbx") { v.push(eintrag("shield", t("Secure-Boot-Sperrliste"), format!("dbx {}", b.fassung), &b.stand)) }
    if let Some(p) = u.pakete.fassung(PAKET) { v.push(eintrag("pkg", t("Firmware-Paket"), format!("{PAKET} {}", kurz(p)), &if u.paket_neu == Some(true) { Stand::Aktuell } else { Stand::Anzeige })) }
    // Laufwerke nennt die App wie auf der Seite „Laufwerke“, fwupd weiss dazu, ob es Neues gibt
    let mut d = vec![]; for p in u.platten.iter().filter(|p| !p.firmware.is_empty() && !["usb", "sd", "exthdd"].contains(&p.art)) { let b = k.iter().find(|b| (b.plugin == "nvme" || b.plugin == "ata") && b.fassung == p.firmware && gleich(&b.name, &p.name)); d.push(eintrag(p.art, &*p.name, &*p.firmware, &stand(b)).marke(p.marke.clone())) }
    for b in k.iter().filter(|b| !["nvme", "ata", "cpu", "tpm", "pci_psp", "linux_display"].contains(&b.plugin.as_str()) && !b.plugin.starts_with("uefi") && !b.name.is_empty() && !b.fassung.is_empty()) {
        let n = b.name.to_lowercase(); let art = u.usb.iter().find(|g| gleich(&g.name, &b.name)).map(|g| g.art).unwrap_or(if n.contains("key") || n.contains("tastatur") { "kbd" } else if n.contains("mouse") || n.contains("maus") { "mouse" } else if n.contains("dock") || n.contains("hub") || n.contains("usb4") || n.contains("thunderbolt") || n.contains("receiver") { "hub" } else { "bios" });
        d.push(eintrag(art, geraetename(&b.hersteller, &b.name), &*b.fassung, &b.stand).marke(marke(&b.hersteller)))
    }
    for a in u.netz.iter().filter(|a| !a.firmware.is_empty()) { d.push(eintrag(a.art(), if a.sorte == Sorte::Kabel { t("Netzwerkkarte") } else { t("WLAN") }, &*a.firmware, &Stand::Anzeige).marke(a.marke.clone())) }
    // Die Firmware eines Sicherheitsschlüssels lässt sich mit Absicht nicht ändern
    for g in u.usb.iter().filter(|g| g.art == "key" && !g.fassung.is_empty()) { let mut e = eintrag("key", t("Sicherheitsschlüssel"), &*g.fassung, &Stand::Anzeige).marke(marke(&hersteller(&g.hersteller))); if g.nummer() == 0x1050 { e.c = t("Nicht änderbar").into() } d.push(e) }
    let neu = v.iter().chain(&d).filter(|e| e.ton == Ton::Neu).count(); let gut = v.iter().chain(&d).any(|e| e.ton == Ton::Gut);
    let unter = match (u.bekannt.is_some(), neu) { (false, _) => t("Nur Anzeige: Der Dienst für Firmware antwortet nicht").to_string(), (_, 0) if gut => t("Keine Updates verfügbar").into(), (_, 0) => t("Für diese Geräte sind keine Updates bekannt").into(), (_, 1) => t("Ein Update verfügbar").into(), (_, n) => tf("{n} Updates verfügbar", &[("{n}", &n.to_string())]) };
    Liste { kopf: Kopf { art: "bios", titel: t("Firmware").into(), unter, marke: None }, gruppen: vec![Gruppe::neu(t("Mainboard, Prozessor und Grafik"), v), Gruppe::neu(t("Laufwerke und Geräte"), d)].into_iter().filter(|g| !g.eintraege.is_empty()).collect(), distros: vec![] }
}
/// „20260319.git217ca6e4-0ubuntu3“ wird „20260319“
fn kurz(v: &str) -> &str { v.split(['.', '-', '+']).next().unwrap_or(v) }
/// Beide Seiten nennen dasselbe Gerät oft etwas anders: „SKC3000S“ und „Kingston SKC3000S 2“
fn gleich(a: &str, b: &str) -> bool { let e = |s: &str| s.to_lowercase().replace([' ', '_', '-'], ""); let (a, b) = (e(a), e(b)); a.len() > 3 && b.len() > 3 && (a.contains(&b) || b.contains(&a)) }
/// Genauere Firmware für ein USB-Gerät, wenn fwupd es unter demselben Namen kennt
pub fn genauer(k: &[Bekannt], g: &Geraet) -> Option<String> { k.iter().find(|b| !b.plugin.starts_with("uefi") && !b.fassung.is_empty() && gleich(&b.name, &g.name)).map(|b| b.fassung.clone()) }
