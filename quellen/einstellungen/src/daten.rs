// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was die Seiten zeigen (`Daten`) und was sie auslösen können (`Tat`).
pub use crate::farbprofil::Farbe; pub use crate::firewall::Firewall;
pub use kern::einstellungen::{Lage, Schrift, Schriften, Symbolgroesse, Tempo};

/// Ein Bereich oder eine Unterseite. Links stehen nur die neun Bereiche.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seite { Bildschirm, Ton, Aussehen, Internet, Geraete, Apps, Energie, Sicherheit, System, Schriften, Bluetooth, Maus, Tastatur, Drucker, Firewall, Zeit, Info, Benutzer, Kabel, Wlan, Vpn, Proxy, Handy, Wiederherstellung }
impl Seite {
    pub const BEREICHE: [Seite; 9] = [Seite::Bildschirm, Seite::Ton, Seite::Aussehen, Seite::Internet, Seite::Geraete, Seite::Apps, Seite::Energie, Seite::Sicherheit, Seite::System];
    pub const ALLE: [Seite; 24] = [Seite::Bildschirm, Seite::Ton, Seite::Aussehen, Seite::Internet, Seite::Geraete, Seite::Apps, Seite::Energie, Seite::Sicherheit, Seite::System, Seite::Schriften, Seite::Bluetooth, Seite::Maus, Seite::Tastatur, Seite::Drucker, Seite::Firewall, Seite::Zeit, Seite::Info, Seite::Benutzer, Seite::Kabel, Seite::Wlan, Seite::Vpn, Seite::Proxy, Seite::Handy, Seite::Wiederherstellung];
    pub fn name(self) -> &'static str {
        match self { Self::Bildschirm => "Bildschirm", Self::Ton => "Ton", Self::Aussehen => "Aussehen", Self::Internet => "Internet", Self::Geraete => "Geräte", Self::Apps => "Apps", Self::Energie => "Energie", Self::Sicherheit => "Benutzer und Sicherheit", Self::System => "System",
            Self::Schriften => "Schrift und Symbole", Self::Bluetooth => "Bluetooth", Self::Maus => "Maus und Touchpad", Self::Tastatur => "Tastatur", Self::Drucker => "Drucker", Self::Firewall => "Firewall", Self::Zeit => "Datum und Sprache", Self::Info => "Über diesen PC", Self::Benutzer => "Benutzer", Self::Kabel => "Kabel", Self::Wlan => "WLAN", Self::Vpn => "VPN", Self::Proxy => "Proxy", Self::Handy => "Handy", Self::Wiederherstellung => "Wiederherstellung" }
    }
    /// Feste Kennung für den Fokus in der Seitenleiste
    pub fn kennung(self) -> &'static str { self.name() }
    /// Bereich, zu dem eine Unterseite gehört
    pub fn bereich(self) -> Seite { match self { Self::Schriften => Self::Aussehen, Self::Bluetooth | Self::Handy | Self::Maus | Self::Tastatur | Self::Drucker => Self::Geraete, Self::Firewall | Self::Benutzer => Self::Sicherheit, Self::Zeit | Self::Info | Self::Wiederherstellung => Self::System, Self::Kabel | Self::Wlan | Self::Vpn | Self::Proxy => Self::Internet, s => s } }
    /// Namen für den Aufruf `suieinstellungen <seite>`, auch gebräuchliche andere
    pub fn aus(wort: &str) -> Option<Seite> {
        if Self::drucker(wort).is_some() || Druckfund::aus_aufruf(wort).is_some() { return Some(Self::Drucker) }
        Some(match kern::suche::schlicht(wort.trim().trim_start_matches('-')).as_str() {
            "bildschirm" | "anzeige" | "display" | "monitor" | "nachtlicht" | "helligkeit" => Self::Bildschirm,
            "ton" | "audio" | "sound" | "mikrofon" => Self::Ton,
            "aussehen" | "design" | "hintergrund" | "schrift" | "personalisierung" => Self::Aussehen,
            "internet" | "netzwerk" | "netz" | "hotspot" | "flugmodus" | "internet:hotspot" | "internet:flugmodus" => Self::Internet,
            "kabel" | "lan" | "ethernet" | "internet:kabel" => Self::Kabel, "wlan" | "wifi" | "internet:wlan" => Self::Wlan, "vpn" | "wireguard" | "internet:vpn" => Self::Vpn, "proxy" | "internet:proxy" => Self::Proxy,
            "gerate" | "geraete" => Self::Geraete, "drucker" | "drucken" | "printer" | "scanner" => Self::Drucker, "firewall" | "ufw" | "gufw" => Self::Firewall,
            "apps" | "standard-apps" | "autostart" => Self::Apps,
            "sicherheit" | "benutzer und sicherheit" | "benutzer-und-sicherheit" | "passwort" | "fingerabdruck" | "sperre" | "schluessel" | "schlussel" | "apparmor" | "virenschutz" | "antivirus" => Self::Sicherheit,
            "benutzer" | "konto" | "konten" | "user" | "profilbild" => Self::Benutzer,
            "energie" | "energiesparen" | "strom" | "akku" | "standby" | "leistung" => Self::Energie, "system" => Self::System,
            "schriften" | "schrift und symbole" | "schrift-und-symbole" | "schriftart" | "symbole" | "taskleiste" => Self::Schriften,
            "handy" | "telefon" | "smartphone" | "phone" | "kdeconnect" | "kde-connect" => Self::Handy, "bluetooth" => Self::Bluetooth, "maus" | "touchpad" | "maus und touchpad" | "maus-und-touchpad" => Self::Maus, "tastatur" => Self::Tastatur,
            "wiederherstellung" | "staende" | "stande" | "snapshot" | "snapshots" | "werkzustand" | "recovery" | "timeshift" => Self::Wiederherstellung,
            "zeit" | "datum" | "sprache" | "region" | "datum und sprache" | "datum-und-sprache" => Self::Zeit, "info" | "uber" | "ueber" | "uber diesen pc" | "uber-diesen-pc" => Self::Info,
            _ => return None,
        })
    }
    /// Andere Programme von KDE öffnen die Systemeinstellungen von Plasma über `systemsettings://<modul>/…`. Die gibt es hier nicht, darum kommt die passende Seite von uns.
    /// `None`: kein solcher Aufruf. `Some(None)`: nichts zu zeigen. Nach dem Anmelden eines Tastenkürzels öffnet das Portal von sich aus eine Übersicht; das Kürzel gilt da schon.
    pub fn von_plasma(wort: &str) -> Option<Option<&'static str>> {
        let r = wort.strip_prefix("systemsettings:")?.trim_start_matches('/'); let m = r.split(['/', '?', '#']).next().unwrap_or(""); let m = m.strip_prefix("kcm_").unwrap_or(m);
        Some(Some(match m {
            "keys" | "khotkeys" => return Some(None), "kscreen" | "nightcolor" | "nightlight" => "bildschirm", "pulseaudio" | "soundtheme" => "ton", "lookandfeel" | "colors" | "style" | "desktoptheme" | "wallpaper" | "animations" => "aussehen", "fonts" | "icons" | "cursortheme" => "schriften",
            "networkmanagement" | "netpref" => "internet", "proxy" => "proxy", "bluetooth" => "bluetooth", "kdeconnect" => "handy", "mouse" | "touchpad" => "maus", "keyboard" | "virtualkeyboard" => "tastatur", "printer_manager" => "drucker", "firewall" => "firewall",
            "users" => "benutzer", "screenlocker" => "sicherheit", "powerdevilprofilesconfig" | "mobile_power" | "energyinfo" => "energie", "clock" | "regionandlang" | "translations" => "zeit", "autostart" | "componentchooser" | "filetypes" => "apps", "about-distro" => "info", _ => "",
        }))
    }
    /// Zeile, die zu diesem Aufruf gehört: Sie leuchtet auf und rollt ins Bild
    pub fn stelle(wort: &str) -> Option<&'static str> { match kern::suche::schlicht(wort.trim().trim_start_matches('-')).trim_start_matches("internet:") { "taskleiste" => Some("Taskleiste"), "hotspot" => Some("Hotspot"), "flugmodus" => Some("Flugmodus"), "apparmor" => Some("Schutz vor schädlichen Programmen (AppArmor)"), "virenschutz" | "antivirus" => Some("Antivirenprogramm"), _ => None } }
    /// „drucker:<kennung>“: Dieser Drucker soll aufgeklappt sein
    pub fn drucker(wort: &str) -> Option<&str> { wort.strip_prefix("drucker:").filter(|k| !k.is_empty()) }
    /// Eine der Seiten rund ums Netz: Sie teilen sich denselben gelesenen Stand
    pub fn netz(self) -> bool { self.bereich() == Self::Internet }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modus { pub id: String, pub b: i32, pub h: i32, pub hz: f64 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schirm {
    pub anschluss: String, pub name: String, pub an: bool, pub rang: u32, pub x: i32, pub y: i32, pub massstab: f64,
    /// 1 = normal, 2 = links, 4 = kopfüber, 8 = rechts (wie libkscreen)
    pub drehung: i32,
    pub modus: String, pub modi: Vec<Modus>, pub empfohlen: Option<String>,
    pub hell: Option<f64>, pub hdr: Option<bool>, pub weit: Option<bool>, pub vrr: Option<i64>, pub id: i64, pub spiegelt: i64,
    /// Nur bei eingeschaltetem HDR: Helligkeit (Nits) und Farbkraft (0–1) normaler Inhalte, Spitzenhelligkeit und ob sie gemessen ist
    pub nits: Option<i64>, pub kraft: Option<f64>, pub spitze: Option<i64>, pub gemessen: bool,
    /// Kontrast und Gamma; `None`, wenn es nicht geht. `fremd`: Ein anderes Farbprofil ist aktiv, daran rühren wir nicht
    pub farbe: Option<Farbe>, pub fremd: bool,
    /// Weisswert, den KWin bei HDR ohne Zutun nimmt
    pub nits_ab_werk: i64,
    /// Eigene HDR-Werte für Windows-Spiele, getrennt vom Desktop; nur bei eingeschaltetem HDR
    pub spiele: Option<Spiele>,
    /// Schärfe (0–1), nur wenn die Grafikkarte sie kann. `ddc`: KWin hat DDC/CI festgestellt; `monitor`: Kontrast im Gerät (Wert, Höchstwert)
    pub schaerfe: Option<f64>, pub ddc: bool, pub monitor: Option<(u16, u16)>, /// Schärfe im Gerät (Wert, Höchstwert)
    pub scharf: Option<(u16, u16)>,
    /// Woher KWin die Farben des Bildschirms nimmt; `None`: nicht einstellbar
    pub profil: Option<Profil>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Profil { /// sRGB, KWins Vorgabe ohne HDR
    Ueblich, /// Angaben des Monitors, KWins Vorgabe bei HDR
    Monitor, /// Datei des Herstellers oder aus einer Messung
    Datei(String) }
/// Was KWin mit HDR-Bildern von Windows-Spielen macht (`[Windows_HDR]` in kwinrc). `hell`: Helligkeit in Prozent, 100 zeigt das Spiel genau so, wie es ist;
/// `spitze`: So hell in Nits werden die hellsten Stellen laut Spiel. `eigen`: nicht mehr die Werte, die KWin ohne Zutun nimmt.
/// Prozent statt Nits, weil KWin helle Bilder an den Bildschirm angleicht: Wie viele Nits am Ende leuchten, hängt vom Monitor ab (nachgemessen)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spiele { pub hell: i64, pub spitze: i64, pub eigen: bool }
impl Spiele {
    /// Vorgaben von KWin: Weiss im Spiel mit 203 Nits (ITU-R BT.2408) wird so hell wie das Weiss des Desktops, hellste Stellen mit 1000 Nits
    pub const BEZUG: f64 = 203.0; pub const SPITZE: i64 = 1000;
    /// `nits`: Weiss des Desktops
    pub fn ab_werk(nits: i64) -> Self { Self::aus(nits, None, None) }
    /// `bezug` und `spitze`, wie sie in kwinrc stehen. Was KWin nicht lesen kann, gilt auch hier als nicht gesetzt
    pub fn aus(nits: i64, bezug: Option<&str>, spitze: Option<&str>) -> Self {
        let b = bezug.and_then(|b| b.trim().parse::<f64>().ok()).filter(|b| *b >= 1.0 && b.is_finite()).unwrap_or(Self::BEZUG); let s = spitze.and_then(|s| s.trim().parse::<i64>().ok()).filter(|s| *s > 0).unwrap_or(Self::SPITZE);
        Self { hell: (100.0 * nits as f64 / b).round() as i64, spitze: s, eigen: (b - Self::BEZUG).abs() > 0.5 || s != Self::SPITZE }
    }
    /// Bezug für kwinrc, damit das Spiel `hell` Prozent hell erscheint, egal wie hell der Desktop ist
    pub fn bezug(hell: i64, nits: i64) -> String { format!("{:.2}", (100.0 * nits.max(1) as f64 / hell.max(1) as f64).clamp(1.0, 10_000.0)) }
    /// Der Regler für die hellsten Stellen geht in Schritten von 50 und rastet bei der Spitze des Bildschirms ein: Dort passt beides genau zusammen
    pub fn rasten(v: f32, schirm: Option<i64>) -> i64 { match schirm { Some(s) if (v - s as f32).abs() <= 25.0 => s, _ => (v / 50.0).round() as i64 * 50 } }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Anzeige { pub schirme: Vec<Schirm>, pub nacht: bool, pub waerme: u32 }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tonweg { pub id: String, pub name: String, pub laut: f32, pub stumm: bool,
    /// Lautsprecher in der Reihenfolge der Kanäle (Kürzel von PipeWire); links gegen rechts von -1 bis 1, wenn es beides gibt; Nummer der Soundkarte
    pub kanaele: Vec<&'static str>, pub balance: Option<f32>, pub karte: Option<u32> }
/// Von vorne nach hinten, wie sie im Raum stehen
pub const LAUTSPRECHERPLAETZE: [[&str; 3]; 3] = [["FL", "FC", "FR"], ["SL", "LFE", "SR"], ["RL", "RC", "RR"]]; pub const MONO: &str = "MONO";
pub fn kanalname(k: &str) -> &'static str { match k { "FL" => "Vorne links", "FR" => "Vorne rechts", "FC" => "Mitte", "LFE" => "Tiefton", "SL" => "Seite links", "SR" => "Seite rechts", "RL" => "Hinten links", "RR" => "Hinten rechts", "RC" => "Hinten Mitte", _ => "Mono" } }
/// Soundkarte mit ihren Betriebsarten: Kennung, Name, Rang
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tonkarte { pub nr: u32, pub name: String, pub profil: String, pub profile: Vec<(String, String, u32)> }
impl Tonkarte { pub fn anordnungen(&self) -> Vec<(u8, String)> { kern::klang::anordnungen(&self.profile.iter().map(|p| (p.0.clone(), p.2)).collect::<Vec<_>>(), &self.profil) } }
/// App, die gerade Ton abspielt
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tonapp { pub nr: u32, pub name: String, pub symbol: String, pub laut: f32, pub stumm: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ton { pub ausgaben: Vec<Tonweg>, pub ausgabe: String, pub eingaben: Vec<Tonweg>, pub eingabe: String, pub karten: Vec<Tonkarte>, pub apps: Vec<Tonapp> }

#[derive(Clone, Debug, Default)]
pub struct Aussehen { pub dunkel: bool, /// Kennung des Designs; `design_bild`: Das Hintergrundbild wechselt mit; `designbilder`: kleine Vorschau hell und dunkel, geordnet wie `designs::ALLE`
    pub design: String, pub design_bild: bool, pub designbilder: Vec<[String; 2]>, pub klaenge: kern::einstellungen::Klaenge, pub erinnern: bool, /// Eingestellte Bilder für hell und dunkel; leer = die gezeichneten Berge
    pub bild: String, pub bild_dunkel: String, pub bilder: Vec<Hintergrund>, /// Prozent, 90 bis 200
    pub text: u32, pub tempo: Tempo, pub leiste: Symbolgroesse, pub desktop: Symbolgroesse, /// Punkte, auch eigene Werte aus „Startmenü einrichten“
    pub menue: u32, pub info: Symbolgroesse, /// Dolphin; leer, wenn dort selbst etwas anderes eingestellt ist
    pub dateien: Option<Symbolgroesse>, /// Schrift je Bereich; die Grösse im Startmenü steht für sich
    pub schriften: Schriften, pub menue_schrift: u32,
    /// Farbe und Grösse des Mauszeigers; leer, wenn ein fremder Zeiger eingestellt ist
    pub zeiger: Option<u8>, pub zeigergroesse: u8,
    /// Höhe der Taskleiste in Punkten, 0 = passend zu den Symbolen; wo Symbole und Startmenü stehen
    pub leistenhoehe: u32, /// Die Taskleiste schwebt über dem unteren Rand
    pub schwebend: bool, pub leistenlage: Lage, pub menuelage: Lage, pub titelleiste: bool, pub uebersicht: bool,
    /// Höhe der Fenstertitel in Punkten, 0 = Standard; `titelzeile`: so hoch ist eine Zeile der Titelschrift
    pub titelhoehe: u32, pub titelzeile: f32, /// Milchglas; `weich`: ob KWin auf diesem Rechner weichzeichnen kann
    pub glas: bool, pub weich: bool, /// Symbolsatz und Ordnerfarbe, wie sie in `desktop.toml` stehen
    pub symbolsatz: String, pub ordnerfarbe: String }

/// Ein Hintergrund des Systems: Bilder für hell und dunkel (`dunkel` leer: dasselbe), `klein` und `klein_dunkel` fertige Vorschauen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hintergrund { pub name: String, pub hell: String, pub dunkel: String, pub klein: Option<String>, pub klein_dunkel: Option<String> }
impl Hintergrund { /// Datei für das Vorschaubild: im Dunkeln das dunkle Bild, denn das sieht man danach auch
    pub fn vorschau(&self, dunkel: bool) -> &str { if dunkel && !self.dunkel.is_empty() { self.klein_dunkel.as_deref().unwrap_or(&self.dunkel) } else { self.klein.as_deref().unwrap_or(&self.hell) } } }
/// Wo Symbole eine eigene Grösse haben
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ort { Leiste, Info, Menue, Desktop, Dateien }
/// Eine installierte Schrift; `fest`: jedes Zeichen gleich breit
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schriftart { pub name: String, pub fest: bool }
/// Bereiche mit eigener Schrift, in der Reihenfolge der Seite
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schriftort { Programme, Titel, Leiste, Menue, Desktop, Code }
impl Schriftort {
    pub const ALLE: [Schriftort; 6] = [Self::Programme, Self::Titel, Self::Leiste, Self::Menue, Self::Desktop, Self::Code];
    pub fn name(self) -> &'static str { match self { Self::Programme => "Programme", Self::Titel => "Fenstertitel", Self::Leiste => "Taskleiste und Menüs", Self::Menue => "Startmenü", Self::Desktop => "Desktop", Self::Code => "Terminal und Code" } }
    pub fn standard(self) -> &'static str { if self == Self::Code { "Monaspace Neon" } else { "Figtree" } }
    /// Gruppe unter `schriften` in `desktop.toml`
    pub fn feld(self) -> &'static str { match self { Self::Programme => "programme", Self::Titel => "titel", Self::Leiste => "leiste", Self::Menue => "menue", Self::Desktop => "desktop", Self::Code => "code" } }
    pub fn aus(self, s: &Schriften) -> &Schrift { match self { Self::Programme => &s.programme, Self::Titel => &s.titel, Self::Leiste => &s.leiste, Self::Menue => &s.menue, Self::Desktop => &s.desktop, Self::Code => &s.code } }
    pub fn aus_mut(self, s: &mut Schriften) -> &mut Schrift { match self { Self::Programme => &mut s.programme, Self::Titel => &mut s.titel, Self::Leiste => &mut s.leiste, Self::Menue => &mut s.menue, Self::Desktop => &mut s.desktop, Self::Code => &mut s.code } }
    /// Prozent; beim Startmenü dieselben Grenzen wie in „Startmenü einrichten“
    pub fn grenzen(self) -> (u32, u32) { if self == Self::Menue { (70, 160) } else { Schrift::GRENZEN } }
    /// Gilt auch für Programme, nicht nur für den Desktop
    pub fn programme(self) -> bool { matches!(self, Self::Programme | Self::Titel | Self::Code) }
}
impl Aussehen {
    pub fn symbolwahl(&self) -> symbole::Wahl { symbole::Wahl::aus(&self.symbolsatz, &self.ordnerfarbe, &self.design) }
    pub fn schriftgroesse(&self, o: Schriftort) -> u32 { let (u, m) = o.grenzen(); if o == Schriftort::Menue { self.menue_schrift } else { o.aus(&self.schriften).groesse }.clamp(u, m) }
    /// Niedriger als die Schrift werden die Titelleisten nie; der Fensterrahmen rechnet gleich
    pub fn titelgrenzen(&self) -> (u32, u32) { let u = kern::einstellungen::Einstellungen::titel_mindest(self.titelzeile); (u, kern::einstellungen::Einstellungen::TITEL_HOEHE.1.max(u)) }
    pub fn titelhoch(&self, hoehe: u32) -> u32 { kern::einstellungen::Einstellungen { titel_hoehe: hoehe, ..Default::default() }.titel_hoch(self.titelzeile) }
    /// Steht auf der Seite „Schrift und Symbole“ alles auf Standard?
    pub fn schriften_ab_werk(&self) -> bool { let m = Symbolgroesse::Mittel; self.schriften == Schriften::default() && self.menue_schrift == 100 && self.menue == 48 && self.leistenhoehe == 0 && !self.schwebend && [self.leistenlage, self.menuelage] == [Lage::Mitte; 2] && [self.leiste, self.info, self.desktop] == [m; 3] && self.dateien == Some(m) }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wlan { pub name: String, pub staerke: u8, pub gesichert: bool, pub firma: bool, pub bekannt: bool, pub aktiv: bool }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Netzstand { /// Der PC verwaltet das Gerät nicht, oder es ist ausgeschaltet
    #[default] Aus, KeinKabel, Getrennt, Verbindet, Verbunden }
/// Eine Netzwerkkarte mit allem, was man über ihre Verbindung wissen will
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Netzgeraet { pub pfad: String, /// Name im System, zum Beispiel `eno1`
    pub name: String, pub stand: Netzstand, /// Mbit/s, 0 = unbekannt
    pub tempo: u32, pub mac: String, pub v4: Vec<String>, pub v6: Vec<String>, pub gateway: Vec<String>, pub dns: Vec<String>, /// Empfangen und gesendet, in Byte
    pub daten: Option<(u64, u64)>, /// Benutzte Verbindung
    pub verb: String, /// WLAN: Name des Netzes, Signal, Frequenz in MHz, Kennung des Senders
    pub ssid: String, pub signal: u8, pub mhz: u32, pub bssid: String, /// Mobilfunk: Anbieter; die SIM-Karte wartet auf ihre PIN
    pub anbieter: String, pub pin: bool }
impl Netzgeraet { /// Erste Adresse ohne die Netzlänge
    pub fn adresse(&self) -> &str { self.v4.first().or(self.v6.first()).map_or("", |a| a.split('/').next().unwrap_or("")) } }
/// Gespeicherte Verbindung
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verbindung { pub pfad: String, pub name: String, pub art: crate::netz::Art, pub an: bool, pub auto: bool, pub ssid: String, /// Sekunden seit 1970, 0 = noch nie
    pub zuletzt: u64 }
/// VPN, das ein anderes Programm aufgebaut hat (Proton VPN, Mullvad …): hier lässt es sich trennen, aber nicht einstellen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fremdvpn { pub vpn: kern::vpn::Vpn, /// App des Anbieters: Kennung und Name
    pub app: Option<(String, String)> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hotspot { pub pfad: String, pub name: String, pub an: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Netz { /// Der Netzwerkdienst antwortet
    pub da: bool, /// Hauptschalter
    pub an: bool, /// Wie NetworkManager: 2 = Anmeldeseite, 3 = kein Internet, 4 = alles gut
    pub internet: u32, pub wlan_an: bool, /// Am Gehäuse oder mit einer Taste ausgeschaltet
    pub wlan_gesperrt: bool, pub mobil_an: bool, /// Alles, was funkt, ist aus; nur bei mehr als einer Art Funk
    pub flug: Option<bool>, pub netze: Vec<Wlan>, pub kabel: Vec<Netzgeraet>, pub wlan: Vec<Netzgeraet>, pub mobil: Vec<Netzgeraet>, pub verbindungen: Vec<Verbindung>, pub fremdvpn: Vec<Fremdvpn>, /// Das WLAN-Gerät kann selbst Sender sein
    pub kann_hotspot: bool, pub hotspot: Option<Hotspot>, pub proxy: crate::dienste::proxy::Proxy, pub rechner: String }
impl Netz { pub fn von(&self, art: crate::netz::Art) -> impl Iterator<Item = &Verbindung> { self.verbindungen.iter().filter(move |v| v.art == art) } }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BtGeraet { pub pfad: String, pub name: String, pub art: kern::btart::Art, pub gekoppelt: bool, pub verbunden: bool, pub akku: Option<u8> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bluetooth { pub da: bool, pub an: bool, pub sucht: bool, pub geraete: Vec<BtGeraet> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zeiger { pub da: bool, pub tempo: Option<f64>, pub rad: Option<f64>, pub links: Option<bool>, pub natuerlich: Option<bool>, pub tippen: Option<bool>, pub ruhe: Option<bool> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zeiger2 { pub maus: Zeiger, pub pad: Zeiger }
/// Tastaturbelegung: Kürzel, Variante, Name in der Sprache des Benutzers
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Belegung { pub art: String, pub form: String, pub name: String }
impl std::fmt::Display for Belegung { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.name) } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tastatur { pub alle: Vec<Belegung>, pub gewaehlt: Vec<Belegung>, pub tempo: u8, /// `None`: Das Programm dazu fehlt
    pub numlock: Option<bool> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geraete { pub bluetooth: Option<bool>, pub verbunden: Vec<String>, /// `None`: Der Druckdienst antwortet nicht
    pub drucker: Option<Vec<String>>, pub belegung: String, /// Gekoppelte Handys
    pub handys: Vec<String> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Telefonart { #[default] Handy, Tablet, Pc }
impl Telefonart { pub fn aus(s: &str) -> Self { match s { "tablet" => Self::Tablet, "desktop" | "laptop" | "tv" => Self::Pc, _ => Self::Handy } } }
/// Kopplung im Gang: hier begonnen (am Handy bestätigen) oder dort (hier bestätigen)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frage { #[default] Keine, Hier, Dort }
/// Ein Gerät in KDE Connect. `code` steht zum Vergleichen auf beiden Geräten; `senden`, `klingeln`, `ordner`: Die App auf dem Handy lässt es zu
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Telefon { pub id: String, pub name: String, pub art: Telefonart, pub gekoppelt: bool, pub da: bool, pub frage: Frage, pub code: String, pub akku: Option<u8>, pub laedt: bool, pub ablage: bool, pub mitteilungen: bool, pub senden: bool, pub klingeln: bool, pub ordner: bool }
/// `pc`: So heisst dieser PC auf dem Handy
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Handyseite { pub da: bool, pub pc: String, pub geraete: Vec<Telefon> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handytat { Koppeln, Ja, Nein, Weg, Klingeln, Datei, Ordner, Ablage(bool), Mitteilungen(bool) }

pub use druckstand::{Stand as Druckstand, Tinte};
/// Einstellung aus dem Treiber: (Kennung, Name) je Wert. `rang` 0: nur unter „Weitere Einstellungen“
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Druckoption { pub schluessel: String, pub name: String, pub jetzt: String, pub werte: Vec<(String, String)>, pub rang: u8 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drucker { pub kennung: String, pub name: String, pub ort: String, pub modell: String, pub adresse: String, pub standard: bool, pub stand: Druckstand, pub grund: Option<&'static str>, pub auftraege: u32, pub tinte: Vec<Tinte>, pub optionen: Vec<Druckoption>, /// Eingerichtet, aber ausgeschaltet oder abgesteckt
    pub weg: bool, /// Steht noch nicht fest
    pub offen: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Druckauftrag { pub nr: i32, pub drucker: String, pub titel: String, pub laeuft: bool }
/// `dienst`: CUPS antwortet
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Druckseite { /// An Toner und Tinte erinnern
    pub erinnern: bool, /// Neue Drucker mit einer Mitteilung anbieten
    pub anbieten: bool, pub dienst: bool, pub drucker: Vec<Drucker>, pub auftraege: Vec<Druckauftrag> }
pub use druckstand::Druckfund;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zeit { pub auto: bool, pub kann_auto: bool, pub zone: String, pub zonen: Vec<(String, String)>, pub sprache: String, pub sprachen: Vec<(String, String)>, pub region: String, pub regionen: Vec<(String, String)>, pub metrisch: bool, pub neu_anmelden: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppWahl { pub id: String, pub name: String, pub symbol: String }
impl std::fmt::Display for AppWahl { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.name) } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selbststart { pub datei: String, pub name: String, pub symbol: String, pub an: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apps { /// je Aufgabe: mögliche Apps und die gewählte
    pub standard: Vec<(Vec<AppWahl>, Option<AppWahl>)>, pub start: Vec<Selbststart>, pub weitere: Vec<AppWahl> }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Finger { #[default] KeinSensor, /// Sensor da, aber bei der Installation nicht gewählt: Das Programm kommt beim Einrichten dazu
    Fehlt, Aus, An }
/// Sperre für Werbung und Tracker (Paket suissetux-werbeschutz). `geprueft`: Sekunden seit 1970, 0 = noch nie
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Werbeschutz { pub an: bool, pub kaputt: bool, pub geprueft: i64 }
/// Ein Konto auf diesem PC. `laufwerk`: hat ein eigenes Passwort für das verschlüsselte Laufwerk
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person { pub konto: String, pub name: String, pub verwalter: bool, pub ich: bool, /// Merkmal für `App::bilder`
    pub bild: Option<String>, pub laufwerk: bool }
/// `auto`: Wer beim Start ohne Passwort angemeldet wird. `finger`: Jemand hat einen Fingerabdruck. `kameras`: Gerät und Name
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Benutzerseite { pub leute: Vec<Person>, pub auto: Option<String>, pub finger: bool, pub verschluesselt: Option<bool>, pub kameras: Vec<(String, String)> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sicherheit { pub benutzer: String, pub name: String, pub bild: Option<String>, pub sperre: u32, pub finger: Finger, /// Gespeicherte Finger dieses Kontos als Stellen in `finger::NAMEN`; `None`: Der Sensor antwortet nicht
    pub fingerliste: Option<Vec<usize>>, pub laufwerk: Option<bool>, pub firewall: bool, pub secureboot: Option<bool>, /// `None`: nicht installiert
    /// AppArmor und Antivirenprogramme; `None`: noch keine Antwort
    pub schutz: Option<schutzstand::Bericht>,
    pub werbung: Option<Werbeschutz>, /// `None`: für die Festplatte nicht eingerichtet und nichts daran zu tun
    pub schluessel: Option<Schluessel> }
/// Sicherheitsschlüssel (YubiKey), der die Festplatte beim Start öffnet
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Schluessel { pub da: bool, /// Nach drei Fehlversuchen nimmt er keinen Finger mehr an, bis er seine PIN bekommt
    pub gesperrt: bool, pub pin_uebrig: Option<u32> }

pub use kern::energie::Zeiten;
/// Was PowerDevil bei Taste, Deckel und leerem Akku tun kann (seine eigenen Zahlen)
pub const NICHTS: u32 = 0; pub const STANDBY: u32 = 1; pub const AUSSCHALTEN: u32 = 8; pub const FRAGEN: u32 = 16; pub const SPERREN: u32 = 32; pub const DUNKEL: u32 = 64;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Energie {
    pub netz: Zeiten, pub akku: Option<Zeiten>, pub akku_stand: Option<u8>, pub kann_standby: bool, pub leistung: String, pub leistungen: Vec<String>,
    pub taste: u32, /// Deckel zu: am Netz, mit Akku; `None` ohne Deckel
    pub deckel: Option<(u32, u32)>, pub deckel_wach: bool, pub niedrig: u32, pub kritisch: u32, pub kritisch_ab: u32, /// Ladegrenze: an, Prozent; `None`, wenn der Akku sie nicht kann
    pub schonen: Option<(bool, u32)>, /// Von Hand blockiert; `None`, wenn die Taskleiste nicht antwortet. `durch`: Programme, die gerade blockieren (Name, Grund)
    pub blockiert: Option<bool>, pub durch: Vec<(String, String)>,
}
impl Energie { pub fn etwas(&self) -> bool { self.netz.etwas() || self.akku.is_some_and(|a| a.etwas()) } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub name: String, pub modell: String, pub updates: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info { pub zeilen: Vec<(&'static str, String)>, pub platz: (u64, u64), /// Sui-Systeminfo ist installiert
    pub mehr: bool }

impl Teil { pub fn seite(&self) -> Seite { match self { Self::Anzeige(_) => Seite::Bildschirm, Self::Ton(_) => Seite::Ton, Self::Aussehen(_) => Seite::Aussehen, Self::Netz(_) => Seite::Internet, Self::Geraete(_) => Seite::Geraete, Self::Bluetooth(_) => Seite::Bluetooth, Self::Handy(_) => Seite::Handy, Self::Zeiger(_) => Seite::Maus, Self::Tastatur(_) => Seite::Tastatur, Self::Drucker(_) => Seite::Drucker, Self::Firewall(_) => Seite::Firewall, Self::Zeit(_) => Seite::Zeit, Self::Apps(_) => Seite::Apps, Self::Sicherheit(_) => Seite::Sicherheit, Self::Energie(_) => Seite::Energie, Self::System(_) => Seite::System, Self::Info(_) => Seite::Info, Self::Benutzer(_) => Seite::Benutzer, Self::Staende(_) => Seite::Wiederherstellung } } }
/// Fertig gelesener Teil
#[derive(Clone, Debug)]
pub enum Teil { Anzeige(Anzeige), Ton(Ton), Aussehen(Aussehen), Netz(Netz), Geraete(Geraete), Bluetooth(Bluetooth), Zeiger(Zeiger2), Tastatur(Tastatur), Drucker(Druckseite), Firewall(Firewall), Zeit(Zeit), Apps(Apps), Sicherheit(Sicherheit), Energie(Energie), System(System), Info(Info), Benutzer(Benutzerseite), Handy(Handyseite), /** `None`: Dieses System liegt nicht auf Btrfs */ Staende(Option<staende::Uebersicht>) }
/// Wie weit der Wechsel der Sprache ist (Dienst mit Rechten, siehe `umstellen`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schritt { Laden, Einspielen, Anpassen }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprachlauf { pub ziel: String, pub schritt: Schritt, pub prozent: u8 }
impl Sprachlauf {
    pub fn zeile(&self) -> String { format!("{} {} {}\n", self.ziel, match self.schritt { Schritt::Laden => "laden", Schritt::Einspielen => "einspielen", Schritt::Anpassen => "anpassen" }, self.prozent) }
    pub fn aus(z: &str) -> Option<Self> { let mut w = z.split_whitespace(); Some(Self { ziel: w.next()?.into(), schritt: match w.next()? { "laden" => Schritt::Laden, "einspielen" => Schritt::Einspielen, "anpassen" => Schritt::Anpassen, _ => return None }, prozent: w.next()?.parse().ok()? }) }
}
#[derive(Debug, Default)]
pub struct Daten {
    pub sprachlauf: Option<Sprachlauf>,
    pub anzeige: Option<Anzeige>, pub ton: Option<Ton>, pub aussehen: Option<Aussehen>, pub netz: Option<Netz>, pub geraete: Option<Geraete>, pub bluetooth: Option<Bluetooth>, pub zeiger: Option<Zeiger2>,
    pub tastatur: Option<Tastatur>, pub drucker: Option<Druckseite>, pub firewall: Option<Firewall>, pub zeit: Option<Zeit>, pub apps: Option<Apps>, pub sicherheit: Option<Sicherheit>, pub energie: Option<Energie>, pub system: Option<System>, pub info: Option<Info>, pub benutzer: Option<Benutzerseite>, pub handy: Option<Handyseite>, pub staende: Option<Option<staende::Uebersicht>>,
}
impl Daten {
    pub fn nimm(&mut self, t: Teil) {
        match t { Teil::Anzeige(x) => self.anzeige = Some(x), Teil::Ton(x) => self.ton = Some(x), Teil::Aussehen(x) => self.aussehen = Some(x), Teil::Netz(x) => self.netz = Some(x), Teil::Geraete(x) => self.geraete = Some(x), Teil::Bluetooth(x) => self.bluetooth = Some(x),
            Teil::Zeiger(x) => self.zeiger = Some(x), Teil::Tastatur(x) => self.tastatur = Some(x), Teil::Drucker(x) => self.drucker = Some(x), Teil::Firewall(x) => self.firewall = Some(x), Teil::Zeit(x) => self.zeit = Some(x), Teil::Apps(x) => self.apps = Some(x), Teil::Sicherheit(x) => self.sicherheit = Some(x), Teil::Energie(x) => self.energie = Some(x), Teil::System(x) => self.system = Some(x), Teil::Info(x) => self.info = Some(x), Teil::Benutzer(x) => self.benutzer = Some(x), Teil::Handy(x) => self.handy = Some(x), Teil::Staende(x) => self.staende = Some(x) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wert { Ja(bool), Zahl(f64) }

/// Alles, was am System etwas ändert
#[derive(Clone, Debug, PartialEq)]
pub enum Tat {
    /// Neuer Zustand aller Bildschirme; `alt` für die Rückkehr. Fragt danach „Behalten?“
    Anzeige { neu: Vec<Schirm>, alt: Vec<Schirm> },
    /// Ohne Rückfrage: Anordnung und Hauptbildschirm können nichts schwarz machen
    Anordnung(Vec<Schirm>),
    /// Variable Bildrate, nur auf Wunsch des Benutzers: (Anschluss, Wert von KWin)
    Vrr(String, i64), Helligkeit(String, f64), Nits(String, i64), Farbkraft(String, f64), Kalibrieren(String), /// `nits`: Weiss des Desktops, auf das KWin die Spiele bezieht
    Spiele { hell: i64, spitze: i64, nits: i64 },
    /// Kontrast und Gamma. Fragt danach „Behalten?“, ausser beim Zurücksetzen. `hdr`: über den KWin-Effekt statt über ein Farbprofil
    Farbe { anschluss: String, neu: Farbe, alt: Farbe, hdr: bool },
    /// Alles, was das Bild bei HDR verändert, auf die Werte von KWin
    HdrAbWerk { anschluss: String, nits: i64, alt: Option<Farbe> }, Schaerfe(String, f64),
    /// Kontrast im Monitor über DDC/CI; fragt danach „Behalten?“
    Monitor { anschluss: String, neu: u16, alt: u16 }, /// Schärfe im Monitor; kann das Bild nicht unlesbar machen, darum ohne Rückfrage
    MonitorSchaerfe(String, u16),
    /// Farbprofil des Bildschirms; fragt danach „Behalten?“
    Profil { anschluss: String, neu: Profil, alt: Profil, hdr: bool }, Nachtlicht(bool), Waerme(u32), WaermeProbe(u32),
    Laut(f32), Stumm(bool), Ausgabe(String), MikroLaut(f32), MikroStumm(bool), Eingabe(String), Balance(f32), /// Karte und Profil; der Ausgang zieht mit
    Betriebsart(u32, String), AppLaut(u32, f32), AppStumm(u32, bool),
    /// Ein Lautsprecher oder alle nacheinander
    Testton { ziel: String, kanaele: Vec<&'static str>, nur: Option<usize> }, Mikroprobe(String),
    Dunkel(bool), Design(&'static str), DesignBild(bool), Symbolsatz(symbole::Satz), /** `None`: passend zum Design */ Ordnerfarbe(Option<symbole::Farbe>), Bild { hell: String, dunkel: String }, BildWaehlen(kern::hintergrund::Ziel), Textgroesse(u32), Symbole(Ort, Symbolgroesse), /// Leerer Name: Standard
    SchriftArt(Schriftort, String), SchriftGroesse(Schriftort, u32), SchriftenAbWerk, Tempo(Tempo), Klaenge(kern::einstellungen::Klaenge), Klangprobe(kern::klaenge::Klang, String), Erinnern(bool), TonerErinnern(bool), DruckerAnbieten(bool), Mauszeiger(u8), Zeigergroesse(u8), /// 0 = passend zu den Symbolen
    Leistenhoehe(u32), /// Das Startmenü zieht mit
    Leistenlage(Lage), Menuelage(Lage), Schweben(bool), Titelleiste(bool), Uebersicht(bool), /// 0 = Standard
    Titelhoehe(u32), Glas(bool),
    WlanAn(bool), WlanSuchen, WlanVerbinden(String, Option<Geheim>), WlanTrennen, WlanVergessen(String), VpnDatei, VpnAn(String, bool), VpnWeg(String), FremdvpnAus(Box<kern::vpn::Vpn>), AppStarten(String),
    /// Hauptschalter für alles, was mit Netzwerk zu tun hat
    NetzAn(bool), Flugmodus(bool), MobilAn(bool), /// Netzwerkkarte verbinden oder trennen
    GeraetAn(String, bool), /// Gespeicherte Verbindung benutzen, zum Bearbeiten lesen, löschen
    VerbAn(String), VerbLesen(String), VerbWeg(String), VerbSichern(Box<Netzauftrag>), /// Die letzte Änderung an einer Verbindung zurücknehmen
    NetzZurueck, WlanWort { pfad: String, name: String }, HotspotAn(bool), Hotspot { name: String, wort: Geheim, band: crate::netz::Band }, HotspotLesen, Proxy(crate::dienste::proxy::Proxy), /// Zertifikat oder Schlüssel für die Anmeldung auswählen
    Netzdatei(crate::netzseite::Datei), Anmeldeseite,
    BtAn(bool), BtSuchen(bool), BtKoppeln(String), BtVerbinden(String, bool), BtWeg(String), BtAntwort(bool), HandySuchen, /// Kennung des Handys
    Handy(String, Handytat),
    Zeiger { pad: bool, was: &'static str, wert: Wert },
    Belegungen(Vec<Belegung>), Tastentempo(u8), Numlock(bool),
    DruckerSuchen, DruckerTreiber, /// Gefundenen Drucker einrichten, wenn nötig mit von Hand gewähltem Treiber
    DruckerNeu(Druckfund, Option<String>), /// Dasselbe mit eingetippter Adresse
    DruckerAdresse(String, Option<String>), DruckerStandard(String), DruckerOption { kennung: String, schluessel: String, wert: String }, DruckerName { kennung: String, name: String, ort: String },
    DruckerAnhalten(String, bool), DruckerWeg(String), Testseite(String), AuftragWeg(i32), Firewall(crate::firewall::Auftrag), Stand(crate::standseite::Standtat), Timeshift,
    ZeitAuto(bool), ZeitStellen(i64), Zone(String), Sprache(String), Region(String), Metrisch(bool), Abmelden,
    Standard(usize, String), StartAn(String, bool), StartNeu(String), StartWeg(String),
    Sperre(u32), Passwort(Geheim, Geheim), /// Stelle in `protokoll::FINGER`
    FingerEin(usize), /// Einer oder alle
    FingerWeg(Option<usize>), /// PIN des Sicherheitsschlüssels, hebt die Sperre seines Fingerabdrucks auf
    SchluesselFrei(Geheim), Werbeschutz(bool), Brieftasche, /// Bild nur beim Anlegen
    Benutzer(crate::benutzer::Auftrag, Option<crate::gesicht::Gesicht>), /// `None`: ohne Bild
    EigenesBild(Option<crate::gesicht::Gesicht>),
    Dunkler { akku: bool, min: u32 }, Aus { akku: bool, min: u32 }, Standby { akku: bool, min: u32 }, Leistung(String), Einschalttaste(u32), Deckel { akku: bool, was: u32 }, DeckelWach(bool), AkkuNiedrig(u32), AkkuKritisch(u32), AkkuSchonen(bool), Blockieren(bool), /// Sui-Systeminfo auf einer Seite öffnen
    Systeminfo(&'static str), Name(String), Updates, /// Herkunft, Lizenz und Hinweise zur Nutzung
    Ueber,
}
/// Verbindung ändern (`pfad`) oder neu anlegen; `vor` ist der Stand, den der Dialog gelesen hat
#[derive(Clone, Debug, PartialEq)]
pub struct Netzauftrag { pub pfad: Option<String>, pub vor: crate::netz::Angaben, pub neu: crate::netz::Angaben }
/// Passwort: erscheint nie in Meldungen oder Protokollen
#[derive(Clone, Default, PartialEq)]
pub struct Geheim(pub String);
impl std::fmt::Debug for Geheim { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("***") } }

/// Was die Dienste von sich aus melden
#[derive(Clone, Debug)]
pub enum Ereignis {
    Teil(Teil), /// Seite und wenn nötig die Zeile darauf
    Seite(Option<Seite>, Option<&'static str>), /// Diesen Drucker aufklappen
    DruckerZeigen(String), /// Klick auf „Einrichten“ in der Mitteilung zu einem neuen Drucker
    DruckerEinrichten(Druckfund), /// Nachtlicht wurde anderswo geändert
    Nacht, /// Sprachwechsel: wie weit, oder `None`, wenn keiner läuft
    Sprache(Option<Sprachlauf>), BtFrage { name: String, code: Option<String> }, BtFertig, FingerSchritt(String),
}
/// Ergebnis einer Tat, das mehr ist als „hat geklappt“
#[derive(Clone, Debug)]
pub enum Folge { Nichts, /// `true`: Es gibt gespeicherte Passwörter, die noch das alte Passwort haben
    PasswortNeu(bool), FingerFertig, /// Name des Ordners mit behaltenen Dateien, sonst leer
    Benutzer(crate::benutzer::Ergebnis), EigenesBild, SchluesselFrei, SpracheNeu, Druckfunde(Vec<Druckfund>), Treiber(Vec<(String, String)>), /// Kennung des neuen Druckers und seine Adresse
    DruckerDa(String, String), /// CUPS kennt keinen passenden Treiber: von Hand wählen
    TreiberFehlt(Druckfund), Testseite, /// Verbindung zum Bearbeiten; wird sie gerade benutzt?
    Verbindung(String, Box<crate::netz::Angaben>), /// Name der Verbindung, wenn man zurück kann
    VerbFertig(Option<String>), WlanWort { name: String, wort: Geheim, versteckt: bool }, Hotspot { name: String, wort: Geheim, band: crate::netz::Band }, Netzdatei(crate::netzseite::Datei, String), NetzZurueck, /// Nur eine Meldung
    Gesagt(&'static str) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn namen_fuer_den_aufruf() {
        for (w, s) in [("systemsettings://kcm_keys/app", Some(None)), ("systemsettings:kcm_users", Some(Some("benutzer"))), ("systemsettings://kcm_gibtesnicht", Some(Some(""))), ("systemsettings:", Some(Some(""))), ("drucker", None)] { assert_eq!(Seite::von_plasma(w), s, "{w}") }
        for m in ["kscreen", "pulseaudio", "style", "icons", "netpref", "proxy", "bluetooth", "kdeconnect", "mouse", "keyboard", "printer_manager", "firewall", "users", "screenlocker", "energyinfo", "clock", "autostart", "about-distro"] { assert!(Seite::aus(Seite::von_plasma(&format!("systemsettings://kcm_{m}")).unwrap().unwrap()).is_some(), "{m}") }
        for (w, s) in [("anzeige", Seite::Bildschirm), ("Geräte", Seite::Geraete), ("WLAN", Seite::Wlan), ("netzwerk", Seite::Internet), ("internet:kabel", Seite::Kabel), ("internet:wlan", Seite::Wlan), ("internet:vpn", Seite::Vpn), ("internet:proxy", Seite::Proxy), ("hotspot", Seite::Internet), ("Über", Seite::Info), ("schlüssel", Seite::Sicherheit), ("energie", Seite::Energie), ("akku", Seite::Energie), ("benutzer", Seite::Benutzer), ("taskleiste", Seite::Schriften), ("fingerabdruck", Seite::Sicherheit), ("ufw", Seite::Firewall), ("drucker", Seite::Drucker), ("bildschirm", Seite::Bildschirm), ("aussehen", Seite::Aussehen), ("system", Seite::System)] { assert_eq!(Seite::aus(w), Some(s), "{w}") }
        assert_eq!(Seite::aus("quatsch"), None); assert_eq!((Seite::stelle("internet:hotspot"), Seite::stelle("flugmodus"), Seite::stelle("internet")), (Some("Hotspot"), Some("Flugmodus"), None));
        for s in Seite::ALLE { assert!(Seite::BEREICHE.contains(&s.bereich())); assert_eq!(Seite::aus(s.name()), Some(s), "{s:?}"); assert_eq!(Seite::aus(&s.name().to_lowercase().replace(' ', "-")), Some(s)) }
    }
    #[test] fn passwort_steht_nie_im_protokoll() { let t = format!("{:?}", Tat::Passwort(Geheim("a1b2".into()), Geheim("c3d4".into()))); assert!(!t.contains("a1b2") && !t.contains("c3d4")) }
}
