//! Nachrichten und Regeln, die Oberfläche und Dienst gemeinsam verwenden.
//! Je Verbindung eine Anfrage (eine JSON-Zeile), danach Antworten (je eine JSON-Zeile) bis `Gut` oder `Fehler`.
// SPDX-License-Identifier: GPL-3.0-only
mod distro;
pub use distro::{ALLE as DISTROS, Distro, distro};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const SOCKEL: &str = "/run/suissetux-installer/dienst.sock";
/// Längste erlaubte Anfrage in Bytes
pub const MAX_ANFRAGE: u64 = 16 * 1024;

/// Passwort oder PIN: wird nach Gebrauch überschrieben und erscheint nie in Ausgaben.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub struct Geheim(String);
impl Geheim {
    pub fn neu(s: impl Into<String>) -> Self { Self(s.into()) }
    pub fn lesen(&self) -> &str { &self.0 }
    pub fn leer(&self) -> bool { self.0.is_empty() }
}
impl std::fmt::Debug for Geheim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Geheim(…)") }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Anfrage {
    Erkennen,
    Netz,
    WlanVerbinden { ssid: String, passwort: Geheim },
    SchluesselStatus,
    /// Vorlage für den Schlüssel schon anlegen, solange der Mensch noch liest
    SchluesselVorbereiten { passwort: Geheim },
    SchluesselEinrichten { passwort: Geheim, pin: Geheim },
    FingerStatus,
    /// Lernt einen Finger für dieses Konto ein; `finger` ist einer aus `FINGER`
    FingerEinlernen { benutzer: String, finger: String },
    /// Bricht ein laufendes Einlernen ab und löscht schon Eingelerntes
    FingerVerwerfen,
    Installieren(Box<Auftrag>),
    Neustart,
    Ausschalten,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Antwort {
    Hardware(Hardware),
    Netz(NetzStand),
    Schluessel(SchluesselStand),
    /// Beim Einrichten: Schlüssel wartet auf Finger oder Berührung
    SchluesselWartet,
    Finger(FingerStand),
    /// Beim Einlernen: so viele von so vielen Berührungen
    FingerFortschritt { nr: u8, von: u8, hinweis: FingerHinweis },
    Schritt(Schritt),
    /// Gesamtfortschritt in Promille und Zusatz zum laufenden Schritt
    Fortschritt { promille: u16, zusatz: String },
    Zeile(String),
    /// Während der Installation: Internet weg (true) oder wieder da (false)
    NetzWarten(bool),
    /// Secure Boot mit NVIDIA-Karte: Einmal-Code, den der blaue Bildschirm beim nächsten Start verlangt
    Freigabe(Geheim),
    Gut,
    Fehler { kennung: Kennung, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kennung { Eingabe, Beschaeftigt, KeinNetz, WlanPasswort, KeinSchluessel, SchluesselUngeeignet, SchluesselAbgelehnt, PinFalsch, PinGesperrt, KeinSensor, FingerAbgelehnt, FingerBekannt, Laufwerk, Installation, Intern }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Schritt { Laufwerk, Grundsystem, Treiber, Programme, Bootmenue, Konto, Pruefung }
impl Schritt {
    pub const ALLE: [Schritt; 7] = [Schritt::Laufwerk, Schritt::Grundsystem, Schritt::Treiber, Schritt::Programme, Schritt::Bootmenue, Schritt::Konto, Schritt::Pruefung];
    pub fn nr(self) -> usize { Self::ALLE.iter().position(|s| *s == self).unwrap_or(0) }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Hardware {
    pub prozessor: String,
    pub x3d: bool,
    pub grafik: String,
    pub nvidia: Nvidia,
    pub ram_gb: u32,
    pub swap_gb: u32,
    pub secureboot: SecureBoot,
    pub laufwerke: Vec<Laufwerk>,
    /// Andere Systeme auf fest eingebauten Laufwerken, die später im Bootmenü stehen
    #[serde(default)]
    pub andere: Vec<Anderes>,
}
/// Ein anderes startbares System. `laufwerk` ist das Gerät, auf dem sein Startlader liegt: Wird genau dieses Laufwerk gelöscht, ist es weg
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anderes { pub name: String, pub art: SystemArt, pub laufwerk: String, pub modell: String, /** Windows mit BitLocker: fragt beim Start über ein fremdes Menü vielleicht nach dem Schlüssel */ pub bitlocker: bool }
/// Eindeutige Namen: Gleiche bekommen das Laufwerk dazu, ein zweites SuisseTux und ein verschlüsseltes System ohne Namen immer. `zu` ist „Verschlüsseltes System“ in der Sprache des Menschen.
pub fn eindeutig(l: &[Anderes], zu: &str) -> Vec<String> {
    let grund: Vec<&str> = l.iter().map(|s| if s.name.is_empty() { zu } else { s.name.as_str() }).collect(); let mit: Vec<String> = l.iter().zip(&grund).map(|(s, g)| format!("{g} ({})", s.modell)).collect();
    l.iter().enumerate().map(|(i, s)| {
        let gleich = grund.iter().filter(|g| **g == grund[i]).count() > 1;
        if !gleich && s.art != SystemArt::SuisseTux && !s.name.is_empty() { grund[i].to_owned() } else if mit.iter().filter(|m| **m == mit[i]).count() > 1 { format!("{} ({}, {})", grund[i], s.modell, s.laufwerk.trim_start_matches("/dev/")) } else { mit[i].clone() }
    }).collect()
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nvidia { #[default] Keine, /** offener NVIDIA-Treiber (ab Turing) */ Aktuell, /** ältere Karte: nouveau */ Alt }
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecureBoot { #[default] KeinUefi, Aus, Einrichtbar, Aktiv }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Laufwerk {
    pub pfad: String,
    pub modell: String,
    /// Seriennummer; zusammen mit Grösse und Anschluss die Sicherung gegen Verwechslung
    pub serie: String,
    /// Weltweite Kennung und Anschluss: Manche USB-Gehäuse melden alle dieselbe Seriennummer
    #[serde(default)]
    pub ort: String,
    pub bytes: u64,
    pub belegt: Option<u64>,
    pub art: LaufwerkArt,
    pub inhalt: Vec<System>,
    pub sperre: Option<Sperre>,
}
/// Was auf einem Laufwerk liegt. Verschlüsselt und ohne Namen: Der Inhalt lässt sich nicht lesen
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct System { pub art: SystemArt, pub name: String, pub verschluesselt: bool }
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SystemArt { Windows, SuisseTux, Linux, Mac, #[default] Bereich, /** Nur Startdateien: Das System selbst liegt auf einem anderen Laufwerk */ Start }
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaufwerkArt { Nvme, #[default] Ssd, Festplatte, /** USB-Stick oder Speicherkarte */ Usb, /** SSD oder Festplatte am USB-Anschluss */ Extern }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sperre { Installationsmedium, ZuKlein, Schreibgeschuetzt, InGebrauch }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetzStand { pub online: bool, pub kabel: bool, pub verbindung: String, pub wlan_geraet: bool, pub wlans: Vec<Wlan> }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Wlan { pub ssid: String, pub staerke: u8, pub gesichert: bool, pub verbunden: bool, /// Firmennetz (802.1X): braucht mehr als ein Passwort und wird erst im fertigen System eingerichtet
    #[serde(default)] pub firma: bool }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SchluesselStand { pub art: SchluesselArt, pub pin: bool, /** verbleibende PIN-Versuche */ pub versuche: Option<u8>, pub eingerichtet: bool }
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchluesselArt { #[default] Keiner, Finger, FingerLeer, Pin, Beruehren, Ungeeignet, Mehrere }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FingerStand { pub sensor: bool, /** Konto, für das schon ein Finger eingelernt ist */ pub benutzer: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FingerHinweis { Bereit, Gut, Nochmal, ZuKurz, Mitte, Abheben }
/// Adressen, die nur im eigenen Netz vorkommen. Freigaben der Firewall gelten nur für sie, nicht für das Internet
pub const HEIMNETZE: [&str; 6] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "fe80::/10", "fc00::/7"];
/// Namen der Finger bei fprintd, Reihenfolge wie `Texte.finger`
pub const FINGER: [&str; 10] = ["right-index-finger", "right-middle-finger", "right-thumb", "right-ring-finger", "right-little-finger", "left-index-finger", "left-middle-finger", "left-thumb", "left-ring-finger", "left-little-finger"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Auftrag {
    pub laufwerk: String,
    pub serie: String,
    #[serde(default)]
    pub ort: String,
    pub bytes: u64,
    #[serde(default)]
    pub dateisystem: Dateisystem,
    /// Passwort des Laufwerks; `None` = nicht verschlüsseln
    pub laufwerk_passwort: Option<Geheim>,
    pub schluessel: bool,
    pub anzeigename: String,
    pub benutzer: String,
    pub passwort: Geheim,
    pub autologin: bool,
    /// Anmeldung mit dem eingelernten Finger, mit und ohne Verschlüsselung
    #[serde(default)]
    pub finger: bool,
    pub rechner: String,
    pub sprache: String,
    pub tastatur: String,
    pub zeitzone: String,
    pub metrisch: bool,
    /// `herkunft::fassung()` der Hinweise zu Nutzung und Haftung, denen der Benutzer zugestimmt hat. Ohne sie installiert der Dienst nicht
    #[serde(default)]
    pub hinweise: String,
}

/// Btrfs mit früheren Ständen ist vorausgewählt (Entscheid vom 30.12.2026)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dateisystem { #[default] Btrfs, Ext4 }
impl Dateisystem {
    /// Grösse von EFI und `/boot` zusammen in GB. Bei Btrfs liegen dort auch die Kernel der früheren Stände
    pub const fn start_gb(self) -> u64 { match self { Self::Btrfs => 9, Self::Ext4 => 4 } }
}

/// Sprache: Gebietsschema, Oberfläche, Vorgabe für Tastatur und Zeitzone, Sprachpakete
pub struct Sprache { pub locale: &'static str, pub name: &'static str, pub oberflaeche: &'static str, pub tastatur: &'static str, pub zone: &'static str, pub mozilla: Option<&'static str>, pub tesseract: &'static str, pub woerterbuch: &'static str }
macro_rules! spr { ($($l:literal $n:literal $o:literal $t:literal $z:literal $m:expr, $te:literal $w:literal;)*) => { &[$(Sprache { locale: $l, name: $n, oberflaeche: $o, tastatur: $t, zone: $z, mozilla: $m, tesseract: $te, woerterbuch: $w }),*] } }
pub const SPRACHEN: &[Sprache] = spr![
    "de_CH" "Deutsch (Schweiz)" "de" "ch" "Europe/Zurich" Some("de"), "deu" "hunspell-de-ch";
    "de_DE" "Deutsch (Deutschland)" "de" "de" "Europe/Berlin" Some("de"), "deu" "hunspell-de-de";
    "de_AT" "Deutsch (Österreich)" "de" "at" "Europe/Vienna" Some("de"), "deu" "hunspell-de-at";
    "fr_CH" "Français (Suisse)" "fr" "ch-fr" "Europe/Zurich" Some("fr"), "fra" "hunspell-fr-comprehensive";
    "fr_FR" "Français (France)" "fr" "fr" "Europe/Paris" Some("fr"), "fra" "hunspell-fr-comprehensive";
    "it_CH" "Italiano (Svizzera)" "it" "ch" "Europe/Zurich" Some("it"), "ita" "hunspell-it";
    "it_IT" "Italiano (Italia)" "it" "it" "Europe/Rome" Some("it"), "ita" "hunspell-it";
    "en_GB" "English (United Kingdom)" "en" "gb" "Europe/London" Some("en-gb"), "eng" "hunspell-en-gb";
    "en_US" "English (United States)" "en" "us" "America/New_York" None, "eng" "hunspell-en-us";
];
/// Tastatur: XKB-Belegung für den Desktop, Konsolenbelegung für die Passwortabfrage beim Start
pub struct Tastatur { pub id: &'static str, pub name: &'static str, pub xkb: &'static str, pub variante: &'static str, pub konsole: &'static str }
pub const TASTATUREN: &[Tastatur] = &[
    Tastatur { id: "ch", name: "Deutsch (Schweiz)", xkb: "ch", variante: "", konsole: "de_CH-latin1" },
    Tastatur { id: "ch-fr", name: "Français (Suisse)", xkb: "ch", variante: "fr", konsole: "fr_CH-latin1" },
    Tastatur { id: "de", name: "Deutsch (Deutschland)", xkb: "de", variante: "", konsole: "de-latin1" },
    Tastatur { id: "at", name: "Deutsch (Österreich)", xkb: "at", variante: "", konsole: "de-latin1" },
    Tastatur { id: "fr", name: "Français (AZERTY)", xkb: "fr", variante: "", konsole: "fr-latin9" },
    Tastatur { id: "it", name: "Italiano", xkb: "it", variante: "", konsole: "it" },
    Tastatur { id: "gb", name: "English (UK)", xkb: "gb", variante: "", konsole: "uk" },
    Tastatur { id: "us", name: "English (US)", xkb: "us", variante: "", konsole: "us" },
];
pub fn sprache(l: &str) -> Option<&'static Sprache> { SPRACHEN.iter().find(|s| s.locale == l) }
pub fn tastatur(i: &str) -> Option<&'static Tastatur> { TASTATUREN.iter().find(|t| t.id == i) }

/// Auslagerungsdatei nach Lastenheft: RAM in MiB → Grösse in GB
pub fn swap_gb(ram_mib: u64) -> u32 {
    match ram_mib { 0..=4300 => 24, 4301..=8500 => 16, 8501..=16900 => 12, 16901..=33500 => 10, 33501..=132_000 => 8, _ => 0 }
}
/// Kleinstes Laufwerk in Bytes (4 GB Start, bis 24 GB Auslagerung, System mit Programmen)
pub const MIN_BYTES: u64 = 60_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mangel { Leer, ZuKurz, ZuLang, Zeichen, Vergeben, NurAscii }

const VERGEBEN: &[&str] = &["root", "bin", "daemon", "mail", "ftp", "http", "nobody", "dbus", "avahi", "cups", "polkitd", "rtkit", "git", "alpm", "uuidd", "plasmalogin", "sddm", "installer", "wheel", "users", "audio", "video", "input", "disk", "sys", "adm", "tty", "log", "games", "network", "power", "storage", "colord", "flatpak", "geoclue", "saned", "tss", "usbmux", "systemd-network", "systemd-resolve", "sudo", "admin", "plugdev", "netdev", "render", "kvm", "lp", "lpadmin", "gamemode", "man", "news", "uucp", "proxy", "backup", "list", "irc", "sync", "messagebus", "syslog", "_apt", "nvidia-persistenced", "crontab", "ssh", "sgx", "clock", "cdrom", "floppy", "tape", "dip", "staff", "shadow", "utmp", "operator", "src", "kmem", "dialout", "fax", "voice", "scanner", "bluetooth", "ssl-cert", "pipewire", "suissetux",
    // Konten und Gruppen, die Debian und unsere Pakete selbst anlegen
    "cups-browsed", "cups-pk-helper", "davfs2", "dnsmasq", "fwupd-refresh", "hplip", "i2c", "nogroup", "rdma", "sasl", "speech-dispatcher", "sshd", "statd", "www-data", "gdm", "lightdm", "libvirt", "libvirt-qemu", "docker", "vboxusers", "wireshark", "postgres", "mysql", "pulse", "pulse-access", "whoopsie", "ubuntu"];
pub fn pruefe_benutzer(s: &str) -> Result<(), Mangel> {
    if s.is_empty() { return Err(Mangel::Leer) }
    if s.len() > 32 { return Err(Mangel::ZuLang) }
    let b = s.as_bytes();
    if !b[0].is_ascii_lowercase() || !b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')) || s.ends_with('-') { return Err(Mangel::Zeichen) }
    if VERGEBEN.contains(&s) || s.starts_with("systemd-") { return Err(Mangel::Vergeben) }
    Ok(())
}
pub fn pruefe_rechner(s: &str) -> Result<(), Mangel> {
    if s.is_empty() { return Err(Mangel::Leer) }
    if s.len() > 63 { return Err(Mangel::ZuLang) }
    if s.starts_with('-') || s.ends_with('-') || !s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') { return Err(Mangel::Zeichen) }
    if s == "localhost" { return Err(Mangel::Vergeben) }
    Ok(())
}
/// Der Anzeigename landet im Feld GECOS: kein Doppelpunkt, Komma oder Steuerzeichen
pub fn pruefe_anzeigename(s: &str) -> Result<(), Mangel> {
    if s.trim().is_empty() { return Err(Mangel::Leer) }
    if s.chars().count() > 64 { return Err(Mangel::ZuLang) }
    if s.chars().any(|c| c.is_control() || matches!(c, ':' | ',' | '=' | '\\' | '"')) { return Err(Mangel::Zeichen) }
    Ok(())
}
pub fn pruefe_passwort(s: &str) -> Result<(), Mangel> {
    if s.is_empty() { return Err(Mangel::Leer) }
    if s.chars().any(char::is_control) { return Err(Mangel::Zeichen) }
    if s.chars().count() < 8 { return Err(Mangel::ZuKurz) }
    if s.len() > 256 { return Err(Mangel::ZuLang) }
    Ok(())
}
/// Laufwerkspasswort: beim Einschalten sind nur einfache Zeichen auf jeder Tastatur verlässlich tippbar
pub fn pruefe_laufwerkpasswort(s: &str) -> Result<(), Mangel> {
    pruefe_passwort(s)?;
    if s.chars().all(|c| c.is_ascii_graphic() || c == ' ') { Ok(()) } else { Err(Mangel::NurAscii) }
}
pub fn pruefe_pin(s: &str) -> Result<(), Mangel> {
    if s.chars().any(char::is_control) { return Err(Mangel::Zeichen) }
    match s.len() { 0 => Err(Mangel::Leer), 1..=3 => Err(Mangel::ZuKurz), 4..=63 => Ok(()), _ => Err(Mangel::ZuLang) }
}
pub fn pruefe_zone(s: &str) -> bool {
    !s.is_empty() && s.len() < 64 && !s.starts_with('/') && s.split('/').all(|t| !t.is_empty() && t.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'+')))
}
/// Güte 0 bis 4: Länge zählt am meisten, Wiederholungen und Folgen zählen kaum
pub fn passwort_guete(s: &str) -> u8 {
    let z: Vec<char> = s.chars().collect();
    if z.len() < 8 { return if z.is_empty() { 0 } else { 1 } }
    let neu = z.windows(2).filter(|w| w[0] != w[1] && (w[1] as i64 - w[0] as i64).abs() != 1).count() + 1;
    let arten = [z.iter().any(|c| c.is_lowercase()), z.iter().any(|c| c.is_uppercase()), z.iter().any(|c| c.is_ascii_digit()), z.iter().any(|c| !c.is_alphanumeric())].iter().filter(|x| **x).count();
    match neu + (arten - 1) * 2 { 0..=7 => 1, 8..=11 => 2, 12..=16 => 3, _ => 4 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn doppelte_namen() {
        let s = |n: &str, a, m: &str, g: &str| Anderes { name: n.into(), art: a, laufwerk: g.into(), modell: m.into(), bitlocker: false };
        let x = eindeutig(&[s("Windows 11", SystemArt::Windows, "A", "/dev/sda"), s("Linux Mint 27", SystemArt::Linux, "Samsung 990 Pro", "/dev/sdb"), s("Linux Mint 27", SystemArt::Linux, "WD Blue", "/dev/sdc"), s("SuisseTux", SystemArt::SuisseTux, "A", "/dev/sda"), s("", SystemArt::Bereich, "B", "/dev/sdd")], "Zu");
        assert_eq!(x, ["Windows 11", "Linux Mint 27 (Samsung 990 Pro)", "Linux Mint 27 (WD Blue)", "SuisseTux (A)", "Zu (B)"]);
        assert_eq!(eindeutig(&[s("Ubuntu", SystemArt::Linux, "A", "/dev/sda"), s("Ubuntu", SystemArt::Linux, "A", "/dev/sdb")], "Zu"), ["Ubuntu (A, sda)", "Ubuntu (A, sdb)"]);
    }
    #[test] fn dateisystem_vorgabe() { assert_eq!(serde_json::from_str::<Auftrag>(r#"{"laufwerk":"/dev/x","serie":"","bytes":1,"laufwerk_passwort":null,"schluessel":false,"anzeigename":"","benutzer":"","passwort":"","autologin":false,"rechner":"","sprache":"","tastatur":"","zeitzone":"","metrisch":true}"#).unwrap().dateisystem, Dateisystem::Btrfs); assert_eq!(serde_json::to_string(&Dateisystem::Ext4).unwrap(), "\"Ext4\"") }
    #[test] fn benutzer() {
        for g in ["alex", "a", "alex-2", "a_b"] { assert!(pruefe_benutzer(g).is_ok(), "{g}") }
        for s in ["", "Alex", "1a", "root", "sudo", "plugdev", "render", "a b", "a;b", "../x", "a\nb", "ä", "a-", "-a", "systemd-x"] { assert!(pruefe_benutzer(s).is_err(), "{s}") }
    }
    #[test] fn rechner() { assert!(pruefe_rechner("alex-pc").is_ok()); for s in ["", "-a", "a-", "a.b", "A", "a b", "localhost", "a\n"] { assert!(pruefe_rechner(s).is_err(), "{s}") } }
    #[test] fn namen() { assert!(pruefe_anzeigename("Zoë Müller-Bäch").is_ok()); for s in [" ", "a:b", "a\nb", "a,b"] { assert!(pruefe_anzeigename(s).is_err()) } }
    #[test] fn passwoerter() {
        assert!(pruefe_passwort("grüezi mitenand").is_ok()); assert_eq!(pruefe_laufwerkpasswort("grüezi mitenand"), Err(Mangel::NurAscii));
        assert_eq!(pruefe_passwort("kurz"), Err(Mangel::ZuKurz)); assert_eq!(pruefe_passwort("abc\ndefgh"), Err(Mangel::Zeichen));
        assert!(passwort_guete("aaaaaaaaaaaa") <= 1 && passwort_guete("12345678901") <= 2 && passwort_guete("Kuh-Berg-Mond-See") == 4);
    }
    #[test] fn zonen() { assert!(pruefe_zone("Europe/Zurich") && pruefe_zone("Etc/GMT+1")); for s in ["", "/etc/passwd", "../../etc/x", "Europe//x", "a b"] { assert!(!pruefe_zone(s), "{s}") } }
    #[test] fn swap() { for (m, g) in [(3900, 24), (7900, 16), (15900, 12), (32000, 10), (95000, 8), (128_800, 8), (257_000, 0)] { assert_eq!(swap_gb(m), g) } }
    #[test] fn geheim_bleibt_geheim() { assert!(!format!("{:?}", Anfrage::SchluesselEinrichten { passwort: Geheim::neu("test1234"), pin: Geheim::neu("9999") }).contains("test1234")) }
    #[test] fn tabellen() { for s in SPRACHEN { assert!(tastatur(s.tastatur).is_some() && pruefe_zone(s.zone)) } }
}
