// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Namen zu Kennungen aus `pci.ids` und `usb.ids`. Die Dateien haben über ein Megabyte, darum wird nur einmal gelesen und nur das Gesuchte behalten.
use crate::{text::sauber, wurzel::Wurzel};
use std::collections::HashMap;

/// (Hersteller, Gerät)
pub type Kennung = (u16, u16);
#[derive(Default)]
pub struct Namen { hersteller: HashMap<u16, String>, geraete: HashMap<Kennung, String> }
impl Namen {
    pub fn hersteller(&self, h: u16) -> Option<&str> { self.hersteller.get(&h).map(String::as_str) }
    pub fn geraet(&self, k: Kennung) -> Option<&str> { self.geraete.get(&k).map(String::as_str) }
}
pub fn lesen(w: &Wurzel, dateien: &[&str], gesucht: &[Kennung]) -> Namen {
    let mut n = Namen::default(); if gesucht.is_empty() { return n } let Some(t) = dateien.iter().find_map(|d| w.datei(d)) else { return n }; let mut hier = None;
    for z in t.lines() {
        // Danach kommen Klassen, keine Hersteller mehr
        if z.starts_with("C ") { break } let id = |s: &str| u16::from_str_radix(s.get(..4)?, 16).ok();
        if !z.starts_with(['\t', '#']) && let Some(h) = id(z) { hier = gesucht.iter().any(|g| g.0 == h).then_some(h); if let Some(h) = hier { n.hersteller.insert(h, sauber(&z[4..], 60)); } }
        else if let (Some(h), Some(r)) = (hier, z.strip_prefix('\t')) && !r.starts_with('\t') && let Some(g) = id(r) && gesucht.contains(&(h, g)) { n.geraete.insert((h, g), sauber(&r[4..], 80)); }
    }
    n
}
pub const PCI: &[&str] = &["/usr/share/misc/pci.ids", "/usr/share/hwdata/pci.ids"];
pub const USB: &[&str] = &["/usr/share/misc/usb.ids", "/var/lib/usbutils/usb.ids", "/usr/share/hwdata/usb.ids"];
/// „GB203 [GeForce RTX 5080]“ wird „GeForce RTX 5080“
pub fn handelsname(s: &str) -> &str { match (s.rfind('['), s.rfind(']')) { (Some(a), Some(b)) if a + 1 < b => &s[a + 1..b], _ => s } }

/// Kartenhersteller nach PCI-Unterkennung; der volle Name aus `pci.ids` wäre im Titel zu lang
pub fn kartenhersteller(sub: u16) -> Option<&'static str> { Some(match sub { 0x19da => "Zotac", 0x1043 => "ASUS", 0x1458 => "Gigabyte", 0x1462 => "MSI", 0x3842 => "EVGA", 0x1569 => "Palit", 0x196e => "PNY", 0x1da2 => "Sapphire", 0x1682 => "XFX", 0x148c => "PowerColor", 0x1849 => "ASRock", 0x7377 => "Colorful", _ => return None }) }
