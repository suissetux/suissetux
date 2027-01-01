// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Paketlisten. Die Listen in `bau/listen` gelten für Installer und Testbau gemeinsam. Eigene Pakete kommen aus der signierten Quelle auf dem Installationsmedium.
use crate::geraete::Grafik;
use protokoll::{Dateisystem, Nvidia, Sprache};

pub const GRUND: &str = include_str!("../../../../listen/grund");
pub const KERNEL: &str = include_str!("../../../../listen/kernel");
const DESKTOP: &str = include_str!("../../../../listen/desktop");
const MEDIEN: &str = include_str!("../../../../listen/medien");
const SPIELE: &str = include_str!("../../../../listen/spiele");
pub const NVIDIA: &str = include_str!("../../../../listen/nvidia");
/// SuisseTux selbst (suissetux-release, -boot und -schluessel kommen schon früher)
const EIGENE: &[&str] = &["suissetux-desktop", "suissetux-dateien", "suissetux-einstellungen", "suissetux-software", "suissetux-scanner", "suissetux-systeminfo", "suissetux-anmeldung", "suissetux-startwaechter", "suissetux-werbeschutz", "suicalendar", "suissetux-rechner", "suissetux-dialoge", "suissetux-willkommen", "suissetux-schutz", "suissetux-schutzstand", "suissetux-geraetesuche", "suissetux-kwin"];

pub fn liste(t: &'static str) -> Vec<&'static str> { t.lines().filter(|z| !z.starts_with('#')).flat_map(str::split_whitespace).collect() }

/// Mesa bringt Vulkan und Videobeschleunigung für AMD, Intel, nouveau und virtuelle Maschinen in einem
const MESA: &[&str] = &["libgl1-mesa-dri", "libgl1-mesa-dri:i386", "mesa-vulkan-drivers", "mesa-vulkan-drivers:i386", "mesa-va-drivers", "libvulkan1", "libvulkan1:i386", "vulkan-tools", "vainfo"];
pub fn treiber(g: &Grafik) -> Vec<&'static str> {
    let mut p = MESA.to_vec();
    // Ausweichweg für jede NVIDIA-Karte: Lädt der Treiber von NVIDIA nicht, zeigt nouveau das Bild, und dafür braucht es diese Firmware
    if g.nvidia != Nvidia::Keine { p.push("firmware-nvidia-graphics") }
    // Videobeschleunigung für Intel: ab 2014 und für ältere Prozessoren
    if g.intel { p.extend(["intel-media-va-driver", "i965-va-driver"]) }
    p
}
/// Wege zurück: bei ext4 Timeshift, bei Btrfs die eigenen Stände. Beide zusammen kämen sich in die Quere: Timeshift tauscht `@` aus, ohne unsere Kernel in /boot zu kennen
pub fn programme(s: &Sprache, d: Dateisystem) -> Vec<String> {
    let mut p: Vec<String> = [DESKTOP, MEDIEN, SPIELE].into_iter().flat_map(liste).filter(|x| !SPRACHTEILE.iter().any(|t| x.starts_with(t))).chain(EIGENE.iter().copied()).map(str::to_owned).collect();
    if let Some(m) = s.mozilla { p.push(format!("firefox-l10n-{m}")); p.push(format!("thunderbird-l10n-{m}")); }
    if d == Dateisystem::Btrfs { p.retain(|x| x != "timeshift"); p.push("suissetux-staende".into()) }
    // Briefe kommen in jeder Landessprache: Texterkennung in allen, dazu die gewählte
    p.extend(["deu", "fra", "ita", "eng", s.tesseract].map(|x| format!("tesseract-ocr-{x}")));
    // Rechtschreibung in der gewählten Sprache, dazu Englisch als zweite; Anleitungen für das Terminal. Die Übersetzungen der Programme stecken bei Debian in den Paketen selbst
    p.push(s.woerterbuch.into());
    // Silbentrennung, Synonyme und Wortliste, damit später installierte Programme wie LibreOffice sofort alles haben
    p.extend(sprachhilfen(s.locale).iter().map(|x| (*x).to_owned()));
    if s.oberflaeche != "en" { p.push("hunspell-en-us".into()); p.push(format!("manpages-{}", s.oberflaeche)); }
    p.sort(); p.dedup(); p
}
fn sprachhilfen(l: &str) -> &'static [&'static str] {
    match l {
        "de_CH" => &["hyphen-de", "mythes-de-ch", "wswiss"], "de_AT" => &["hyphen-de", "mythes-de", "wogerman"], "fr_CH" | "fr_FR" => &["hyphen-fr", "mythes-fr", "wfrench"], "it_CH" | "it_IT" => &["hyphen-it", "mythes-it", "witalian"],
        "en_GB" => &["hyphen-en-gb", "mythes-en-us", "wbritish"], "en_US" => &["hyphen-en-us", "mythes-en-us", "wamerican"], _ => &["hyphen-de", "mythes-de", "wngerman"],
    }
}
/// Sprachabhängiges wählt `programme` selbst; in den Listen steht es nur für den Testbau
const SPRACHTEILE: &[&str] = &["firefox-l10n-", "thunderbird-l10n-", "tesseract-ocr-", "hunspell-"];
/// Nur auf Wunsch: Anmeldung mit Fingerabdruck, für jeden Sensor, den fprintd kennt; der CS9711 braucht dazu unseren Treiber
pub fn finger(cs9711: bool) -> &'static [&'static str] { if cs9711 { &["fprintd", "suissetux-fingerabdruck", "suissetux-cs9711"] } else { &["fprintd", "suissetux-fingerabdruck"] } }

/// Müssen nach der Installation eingeschaltet sein. Die meisten schaltet Debian beim Einrichten selbst ein.
pub const DIENSTE: &[&str] = &["NetworkManager.service", "bluetooth.service", "avahi-daemon.service", "cups.socket", "cups.service", "apparmor.service", "ufw.service", "power-profiles-daemon.service", "sddm.service", "systemd-timesyncd.service", "systemd-resolved.service", "fstrim.timer", "fwupd-refresh.timer", "unattended-upgrades.service"];

#[cfg(test)]
mod tests {
    use super::*;
    /// Gibt alle Paketnamen aus; der Aufrufer prüft sie gegen die Paketquellen
    #[test] fn namen() {
        let g = |n, amd, intel| Grafik { name: String::new(), nvidia: n, amd, intel, module: vec![] };
        let mut alle: Vec<String> = liste(GRUND).into_iter().chain(liste(KERNEL)).map(str::to_owned).collect();
        alle.extend(liste(NVIDIA).into_iter().map(String::from)); for k in [g(Nvidia::Aktuell, true, false), g(Nvidia::Alt, false, true)] { alle.extend(treiber(&k).into_iter().map(String::from)) }
        for s in protokoll::SPRACHEN { alle.extend(programme(s, Dateisystem::Ext4)) }
        alle.extend(finger(true).iter().map(|x| (*x).to_owned()));
        alle.sort(); alle.dedup(); for a in alle { println!("PAKET {a}") }
    }
    #[test] fn sprachen_getrennt() {
        let p = programme(protokoll::sprache("fr_CH").unwrap(), Dateisystem::Ext4);
        assert!(p.contains(&"firefox-l10n-fr".into()) && !p.iter().any(|x| x == "firefox-l10n-de" || x == "hunspell-de-ch") && p.contains(&"firefox".into()) && p.contains(&"thunderbird".into()));
        let hat = |d, n: &str| programme(protokoll::sprache("de_CH").unwrap(), d).iter().any(|x| x == n); assert!(hat(Dateisystem::Ext4, "timeshift") && !hat(Dateisystem::Ext4, "suissetux-staende") && !hat(Dateisystem::Btrfs, "timeshift") && hat(Dateisystem::Btrfs, "suissetux-staende"));
        assert!(!p.iter().any(|x| x.contains("esr") || x.contains("beta")));
        for s in protokoll::SPRACHEN { assert!(sprachhilfen(s.locale)[0].starts_with(&format!("hyphen-{}", s.oberflaeche)), "{}", s.locale) }
        for x in ["deu", "fra", "ita", "eng"] { assert_eq!(p.iter().filter(|p| **p == format!("tesseract-ocr-{x}")).count(), 1) }
    }
}
