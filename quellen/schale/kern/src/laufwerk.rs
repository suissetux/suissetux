// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was für ein Laufwerk ist das? USB-Stick, externe SSD, externe Festplatte oder Speicherkarte. Diese eine Stelle gilt für Leiste, Startmenü, Meldungen und
//! (über `laufwerkart` und udev) auch für Dolphin. Gelesen wird nur, was der Kern über das Gerät weiss; das Laufwerk selbst wird dafür nicht angesprochen.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Art { /// Fest eingebaut
    #[default] Innen, Stick, Ssd, Festplatte, Karte, /// CD, DVD oder Blu-ray
    Scheibe }
impl Art {
    /// Name im Symbolthema. Kennt ein fremdes Thema ihn nicht, nimmt es nach den Regeln der Symbolthemen den kürzeren davor („drive-harddisk“).
    pub fn symbol(self) -> &'static str { match self { Self::Innen => "drive-harddisk", Self::Stick => "drive-removable-media", Self::Ssd => "drive-harddisk-external-ssd", Self::Festplatte => "drive-harddisk-external", Self::Karte => "media-flash-sd-mmc", Self::Scheibe => "media-optical" } }
    pub fn wort(self) -> &'static str { crate::t(match self { Self::Innen => "Laufwerk", Self::Stick => "USB-Stick", Self::Ssd => "Externe SSD", Self::Festplatte => "Externe Festplatte", Self::Karte => "Speicherkarte", Self::Scheibe => "CD/DVD" }) }
    /// Steht das Wort schon im Namen („Archiv SSD“), wird es nicht wiederholt
    fn genannt(self, n: &str) -> bool { let k = n.to_lowercase(); let wort = |w: &[&str]| k.split(|c: char| !c.is_alphanumeric()).any(|t| w.contains(&t)); match self { Self::Innen | Self::Scheibe => true, Self::Stick => k.contains("usb") && k.contains("stick"), Self::Ssd => wort(&["ssd"]), Self::Festplatte => wort(&["hdd", "festplatte", "platte", "disk", "disque", "disco"]), Self::Karte => k.contains("karte") || wort(&["card", "carte", "scheda", "sd", "microsd"]) } }
    /// „Externe SSD Fotos“; ohne Namen nur „Externe SSD“
    pub fn benannt(self, n: &str) -> String { if n.is_empty() { self.wort().into() } else if self.genannt(n) { n.into() } else { format!("{} {n}", self.wort()) } }
    pub fn eingesteckt(self, n: &str) -> String { crate::tf(match self { Self::Ssd => "Externe SSD mit dem Namen „{}“ angeschlossen", Self::Festplatte => "Externe Festplatte mit dem Namen „{}“ angeschlossen", Self::Karte => "Speicherkarte mit dem Namen „{}“ eingesteckt", Self::Scheibe => "CD/DVD mit dem Namen „{}“ eingelegt", _ => "USB-Stick mit dem Namen „{}“ eingesteckt" }, n) }
    pub fn entfernt(self, n: &str) -> String { crate::tf(match self { Self::Ssd => "Externe SSD mit dem Namen „{}“ entfernt", Self::Festplatte => "Externe Festplatte mit dem Namen „{}“ entfernt", Self::Karte => "Speicherkarte mit dem Namen „{}“ entfernt", Self::Scheibe => "CD/DVD mit dem Namen „{}“ entfernt", _ => "USB-Stick mit dem Namen „{}“ entfernt" }, n) }
    pub fn zu_frueh(self) -> &'static str { crate::t(match self { Self::Ssd => "Externe SSD zu früh entfernt", Self::Festplatte => "Externe Festplatte zu früh entfernt", Self::Karte => "Speicherkarte zu früh entfernt", Self::Scheibe => "CD/DVD zu früh entfernt", _ => "USB-Stick zu früh entfernt" }) }
}

/// Was der Kern und udev über ein ganzes Laufwerk sagen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merkmale { pub scheibe: bool, pub aussen: bool, /// Meldet sich mit wechselbarem Datenträger: So machen es Sticks und Kartenleser, Festplatten und SSDs nie
    pub wechsel: bool, /// Antwortet auf die Fragen an ein SATA-Laufwerk: So machen es Festplatten und SSDs in einem Gehäuse, Sticks nie
    pub ata: bool, /// Der Kern nimmt „dreht“ an, solange ein Gerät nichts anderes sagt; nur „dreht nicht“ ist darum eine Auskunft
    pub dreht_nicht: bool, /// Umdrehungen laut dem Laufwerk selbst, 0 = SSD
    pub umdrehungen: Option<u32>, pub sdkarte: bool, pub stick: bool, pub modell: String, pub byte: u64 }
pub fn erkennen(m: &Merkmale) -> Art {
    let k = m.modell.to_lowercase(); let wort = |w: &[&str]| k.split(|c: char| !c.is_alphanumeric()).any(|t| w.contains(&t)); let hat = |w: &[&str]| w.iter().any(|w| k.contains(w));
    if m.scheibe { return Art::Scheibe } if m.sdkarte { return Art::Karte } if !m.aussen { return Art::Innen }
    // Die Bauform meldet kein Gerät. Sticks mit schneller SSD im Innern geben sich wie eine externe SSD aus und sind nur am Namen zu erkennen
    let klein = m.byte < 2_100_000_000_000; let schnell = hat(&["esd310", "datatraveler", "jetflash", "flash voyager", "voyager gtx"]) || matches!(k.trim(), "sandisk extreme pro" | "sandisk extreme"); if m.stick || schnell && klein { return Art::Stick }
    let ssd = hat(&["ssd", "nvme", "solid state", "crucial x", "esd380", "esd410"]);
    if m.wechsel {
        // Manche Gehäuse mit SSD melden sich trotzdem als wechselbar
        return if ssd { Art::Ssd } else if hat(&["card", "reader", "sd/mmc", "microsd", "compact flash", "sm/xd", "ms/ms-pro", "multi-card"]) || wort(&["sd", "mmc", "cf", "sdxc", "sdhc"]) { Art::Karte } else { Art::Stick }
    }
    // Einige grosse Sticks („Windows To Go“) melden sich als feste Laufwerke
    if !ssd && hat(&["cruzer", "jumpdrive", "flash drive", "flash disk", "flashdisk", "usb flash", "ultra fit", "ultra usb", "store n go", "pendrive", "transmemory", "usb stick", "mass storage", "udisk"]) && klein { return Art::Stick }
    // Gar keine Auskunft: Eine Festplatte sagt fast immer, wer sie ist. Bis 1 TB ist es darum ein Stick, ausser der Name spricht für eine Festplatte
    let platte = m.ata || m.byte > 1_100_000_000_000 || hat(&["elements", "expansion", "passport", "my book", "backup", "external", "canvio", "storejet", "lacie", "freeagent", "harddisk", "hard disk", "hard drive", "maxtor", "iomega", "buffalo", /* leere Gehäuse */ "jmicron", "jms5", "realtek", "rtl92", "asmedia", "asmt", "norelsys", "initio", "sabrent", "orico", "ugreen", "inateck", "icy box", "enclosure"]) || wort(&["wd", "wdc", "hdd", "seagate", "hitachi", "hgst"]);
    match m.umdrehungen { Some(0 | 1) => Art::Ssd, Some(_) => Art::Festplatte, None if ssd || m.dreht_nicht => Art::Ssd, None if platte => Art::Festplatte, None => Art::Stick }
}

/// Angaben von udev über ein Gerät, z. B. „ID_ATA_ROTATION_RATE_RPM“
fn udev(p: &Path) -> Vec<(String, String)> {
    let Ok(n) = std::fs::read_to_string(p.join("dev")) else { return vec![] };
    std::fs::read_to_string(format!("/run/udev/data/b{}", n.trim())).unwrap_or_default().lines().filter_map(|z| z.strip_prefix("E:")?.split_once('=')).map(|(k, w)| (k.into(), w.into())).collect()
}
pub(crate) fn am_usb(p: &Path) -> bool { p.components().any(|c| c.as_os_str().to_string_lossy().starts_with("usb")) }
/// Ganzes Laufwerk im Kern: hinter einem entschlüsselten Bereich und einer Partition
pub fn stamm(geraet: &str) -> Option<PathBuf> { let g = std::fs::canonicalize(geraet).ok()?; stamm_im_kern(&g.file_name()?.to_string_lossy()) }
pub fn stamm_im_kern(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') { return None } let mut p = std::fs::canonicalize(Path::new("/sys/class/block").join(name)).ok()?;
    for _ in 0..4 { let Some(u) = std::fs::read_dir(p.join("slaves")).ok().and_then(|mut d| d.next()).and_then(|e| e.ok()) else { break }; p = std::fs::canonicalize(u.path()).ok()? }
    if p.join("partition").exists() { p = p.parent()?.to_path_buf() } Some(p)
}
/// `umgebung`: Angaben, die udev gerade erst sammelt und noch nicht abgelegt hat
pub fn merkmale(p: &Path, umgebung: &dyn Fn(&str) -> Option<String>) -> Merkmale {
    let lies = |n: &str| std::fs::read_to_string(p.join(n)).map(|t| t.trim().to_string()).unwrap_or_default(); let u = udev(p); let e = |k: &str| umgebung(k).or_else(|| u.iter().find(|x| x.0 == k).map(|x| x.1.clone()));
    // Über Thunderbolt hängt eine SSD wie eine eingebaute am PCI-Bus; der Kern kennzeichnet solche Anschlüsse
    let pci_aussen = || p.ancestors().take_while(|a| a.starts_with("/sys/devices")).any(|a| a != p && std::fs::read_to_string(a.join("removable")).is_ok_and(|t| t.trim() == "removable"));
    Merkmale { scheibe: p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("sr")), aussen: am_usb(p) || pci_aussen(), wechsel: lies("removable") == "1", ata: e("ID_ATA").as_deref() == Some("1"), dreht_nicht: lies("queue/rotational") == "0", umdrehungen: e("ID_ATA_ROTATION_RATE_RPM").and_then(|n| n.parse().ok()),
        sdkarte: lies("device/type") == "SD" || ["ID_DRIVE_FLASH_SD", "ID_DRIVE_FLASH_SDHC", "ID_DRIVE_FLASH_SDXC", "ID_DRIVE_FLASH_SDIO", "ID_DRIVE_FLASH_MMC", "ID_DRIVE_FLASH_CF", "ID_DRIVE_FLASH_MS", "ID_DRIVE_FLASH_SM"].iter().any(|k| e(k).as_deref() == Some("1")),
        stick: e("ID_DRIVE_THUMB").as_deref() == Some("1"), modell: format!("{} {}", lies("device/vendor"), lies("device/model")).trim().to_string(), byte: lies("size").parse::<u64>().unwrap_or(0) * 512 }
}
pub fn art(p: &Path) -> Art { erkennen(&merkmale(p, &|_| None)) }
/// Art des Laufwerks hinter einem Gerät wie `/dev/sdb1` oder `/dev/dm-3`
pub fn art_von(geraet: &str) -> Art { stamm(geraet).map(|p| art(&p)).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    fn m(wechsel: bool, dreht_nicht: bool, umdrehungen: Option<u32>, modell: &str) -> Merkmale { Merkmale { aussen: true, wechsel, dreht_nicht, umdrehungen, modell: modell.into(), byte: 1_000_000_000_000, ..Default::default() } }
    #[test] fn arten() {
        for (x, soll) in [
            (m(false, true, None, "Samsung PSSD T7 Shield"), Art::Ssd), (m(false, true, None, "Samsung PSSD T7"), Art::Ssd), (m(false, true, None, "SanDisk Extreme 55AE"), Art::Ssd), (m(false, false, Some(0), "ASMT 2115"), Art::Ssd), (m(false, true, None, "Realtek RTL9210"), Art::Ssd), (m(true, false, None, "Extreme SSD"), Art::Ssd),
            // Externe SSD, die der Kern nicht als solche meldet: Auch ohne seine Angabe muss es stimmen
            (m(false, true, None, "Samsung PSSD T7 Shield"), Art::Ssd), (m(false, false, None, "Samsung PSSD T7 Shield"), Art::Ssd), (m(false, true, None, "ESD380C TS1TESD380C"), Art::Ssd), (m(false, false, None, "ESD380C TS1TESD380C"), Art::Ssd),
            (m(false, false, None, "WD Elements 25A2"), Art::Festplatte), (m(false, false, Some(5400), "TOSHIBA External USB 3.0"), Art::Festplatte), (m(false, false, None, "Seagate Expansion"), Art::Festplatte), (m(false, false, Some(7200), "JMicron Generic"), Art::Festplatte),
            (m(true, false, None, "SanDisk Ultra"), Art::Stick), (m(true, false, None, "Kingston DataTraveler 3.0"), Art::Stick), (m(false, false, None, "Kingston DataTraveler Max"), Art::Stick), (m(true, false, None, "General UDisk"), Art::Stick), (m(true, true, None, "Intenso Rainbow Line"), Art::Stick),
            // Sticks, die sich wie ein festes Laufwerk melden: mit SSD im Innern am Namen, sonst daran, dass sie gar nichts sagen
            (m(false, true, None, "Transcend ESD310C"), Art::Stick), (m(false, true, None, "SanDisk Extreme Pro"), Art::Stick), (m(false, true, None, "SanDisk Extreme Pro 55AF"), Art::Ssd), (m(false, true, None, "Kingston DataTraveler Max"), Art::Stick), (m(false, true, None, "Corsair Voyager GTX"), Art::Stick),
            (m(false, false, None, "Generic USB Disk"), Art::Stick), (m(false, false, None, "VendorCo ProductCode"), Art::Stick), (Merkmale { ata: true, ..m(false, false, None, "Generic External") }, Art::Festplatte), (Merkmale { ata: true, ..m(false, false, None, "Abc 123") }, Art::Festplatte), (Merkmale { byte: 4_000_000_000_000, ..m(false, false, None, "Abc 123") }, Art::Festplatte), (m(false, false, None, "ORICO Enclosure"), Art::Festplatte),
            (Merkmale { byte: 500_000_000, ..m(true, false, None, "USB DISK 2.0") }, Art::Stick), (Merkmale { byte: 500_000_000, ..m(false, false, None, "USB DISK 2.0") }, Art::Stick),
            (m(true, false, None, "Generic- SD/MMC"), Art::Karte), (m(true, false, None, "Generic STORAGE CARD READER"), Art::Karte),
            (Merkmale { aussen: false, dreht_nicht: true, modell: "Samsung SSD 990 PRO".into(), ..Default::default() }, Art::Innen), (Merkmale { sdkarte: true, modell: "SD64G".into(), ..Default::default() }, Art::Karte), (Merkmale { aussen: true, stick: true, modell: "X".into(), ..Default::default() }, Art::Stick), (Merkmale { aussen: true, wechsel: true, scheibe: true, modell: "DVD-RW".into(), ..Default::default() }, Art::Scheibe) ] { assert_eq!(erkennen(&x), soll, "{}", x.modell) }
    }
    #[test] fn namen() {
        assert_eq!([Art::Ssd.benannt("Fotos"), Art::Ssd.benannt("Archiv SSD"), Art::Ssd.benannt("PSSD T9"), Art::Ssd.benannt(""), Art::Festplatte.benannt("Elements"), Art::Festplatte.benannt("Meine Festplatte"), Art::Stick.benannt("USB STICK"), Art::Stick.benannt("FOTOS"), Art::Karte.benannt("EOS_DIGITAL"), Art::Innen.benannt("Daten")],
            ["Externe SSD Fotos", "Archiv SSD", "Externe SSD PSSD T9", "Externe SSD", "Externe Festplatte Elements", "Meine Festplatte", "USB STICK", "USB-Stick FOTOS", "Speicherkarte EOS_DIGITAL", "Daten"]);
        assert_eq!(Art::Ssd.eingesteckt("T7"), "Externe SSD mit dem Namen „T7“ angeschlossen");
    }
    #[test] fn wo() { assert!(am_usb(Path::new("/sys/devices/pci0000:00/0000:00:14.0/usb11/11-1/11-1:1.0/host14/target14:0:0/14:0:0:0/block/sda")) && !am_usb(Path::new("/sys/devices/pci0000:00/0000:01:00.0/nvme/nvme0/nvme0n1"))); assert!(stamm_im_kern("../x").is_none() && stamm_im_kern("gibtsnicht").is_none()); }
}
