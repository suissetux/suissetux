// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was die Oberfläche zeigt: fertige Texte und Werte, noch ohne Farben und Masse.

/// Name eines Symbols aus dem Ordner `symbole`, wie im Entwurf
pub type Art = &'static str;
/// Alle Symbole, die es gibt
pub const ARTEN: [Art; 50] = ["cpu", "gpu", "ram", "board", "nvme", "ssd", "hdd", "exthdd", "usb", "sd", "floppy", "cd", "dvd", "bluray", "key", "cam", "photo", "mouse", "kbd", "screen", "headset", "speaker", "mic", "pad", "printer", "scanner", "hub", "lan", "down", "up", "wifi", "bt", "phone", "pen", "fan", "psu", "temp", "bolt", "bios", "shield", "tpm", "kernel", "windows", "theme", "pkg", "base", "os", "battery", "nas", "shield-aus"];
/// Bedeutung einer Zeile; die Farbe steht nie allein, der Text sagt dasselbe
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ton { #[default] Matt, Gut, Neu, Warnung }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eintrag { pub art: Art, pub a: String, pub b: String, pub c: String, pub ton: Ton, pub marke: Option<String>, /// Rechnername, Adressen und Ähnliches: kommt nie in den Bericht
    pub privat: bool }
impl Eintrag {
    pub fn neu(art: Art, a: impl Into<String>, b: impl Into<String>, c: impl Into<String>) -> Self { Self { art, a: a.into(), b: b.into(), c: c.into(), ..Default::default() } }
    pub fn ton(mut self, t: Ton) -> Self { self.ton = t; self }
    pub fn gut(self, ja: bool) -> Self { if ja { self.ton(Ton::Gut) } else { self } }
    pub fn marke(mut self, m: Option<String>) -> Self { self.marke = m; self }
    pub fn privat(mut self) -> Self { self.privat = true; self }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gruppe { pub name: String, pub eintraege: Vec<Eintrag> }
impl Gruppe { pub fn neu(name: &str, eintraege: Vec<Eintrag>) -> Self { Self { name: name.into(), eintraege } } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fakt { pub a: String, pub b: String, pub privat: bool }
pub fn fakt(a: &str, b: impl Into<String>) -> Fakt { Fakt { a: a.into(), b: b.into(), privat: false } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kopf { pub art: Art, pub titel: String, pub unter: String, pub marke: Option<String> }

/// Seiten mit Karten: System, Mainboard, USB, Firmware, Weitere Geräte
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Liste { pub kopf: Kopf, pub gruppen: Vec<Gruppe>, pub distros: Vec<Distro> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Distro { pub name: String, pub version: String, pub ort: String, pub art: Art, pub stand: String, pub laeuft: bool, /// Symbolname aus `LOGO=`; das Bild holt die Oberfläche aus dem Symbolthema
    pub logo: String }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Waerme { Grad(f32), /// Eine Festplatte, die gerade nichts tut: nicht wecken
    Ruht, #[default] KeinSensor }
/// Abschnitt im Balken eines Laufwerks. `belegt` fehlt, wenn die Partition nicht eingehängt ist
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Teil { pub name: String, pub gross: u64, pub belegt: Option<u64>, /// Nutzbar frei, wie es auch der Dateimanager zeigt
    pub frei: Option<u64>, pub verschluesselt: bool, pub auslagerung: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laufwerk { pub kennung: String, pub art: Art, pub name: String, pub typ: String, pub waerme: Waerme, pub gross: u64, pub teile: Vec<Teil>, pub marke: Option<String>, pub firmware: String, /// Medium fehlt (leeres Laufwerk oder Kartenleser)
    pub leer: bool }
impl Laufwerk {
    pub fn belegt(&self) -> Option<u64> { let v: Vec<u64> = self.teile.iter().filter_map(|t| t.belegt).collect(); (!v.is_empty()).then(|| v.iter().sum()) }
    pub fn frei(&self) -> Option<u64> { let v: Vec<u64> = self.teile.iter().filter_map(|t| t.frei).collect(); (!v.is_empty()).then(|| v.iter().sum()) }
}

/// Bedeutung einer Diagrammfarbe, für hell und dunkel gleich
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Farbe { #[default] Blau, Violett, Tuerkis, Orange, Gelb, Pink, Grau, Warm, Strom }
/// Teile von Laufwerken der Reihe nach, damit benachbarte Balken verschieden aussehen
pub const FOLGE: [Farbe; 6] = [Farbe::Blau, Farbe::Violett, Farbe::Tuerkis, Farbe::Orange, Farbe::Gelb, Farbe::Pink];
/// Die letzten 40 Sekunden, neuster Wert am Schluss; fehlende Werte sind `None`
pub type Verlauf = Vec<Option<f32>>;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagramm { pub art: Art, pub name: String, pub wert: String, /// Neben dem Wert, etwa „1,7 von 8 GB“
    pub dazu: String, pub skala: String, pub werte: Verlauf, /// Oberster Wert der Skala
    pub max: f32, pub farbe: Farbe }
/// Eine der drei Karten oben auf der Übersicht
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Livekarte { pub art: Art, pub name: String, pub modell: String, pub marke: Option<String>, pub wort: String, pub farbe: Farbe, pub last: Option<f32>, /// Text und Anteil am Balken (0 bis 1); ohne Messwert steht nur der Text
    pub grad: (String, Option<f32>), pub watt: (String, Option<f32>), pub watt_wort: String, /// Mengen unter dem Ring: belegt und ausgelagert
    pub mengen: Vec<Fakt>, pub verlauf: Verlauf, pub max: f32 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail { pub kopf: Kopf, pub diagramme: Vec<Diagramm>, /// Laufende Werte, danach die festen
    pub jetzt: Vec<Fakt>, pub fakten: Vec<Fakt> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Treiberfeld { pub marke: String, pub fassung: String, pub modul: String, pub stand: String, pub ton: Ton }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adapterkarte { pub art: Art, pub name: String, pub marke: Option<String>, pub stand: String, pub ton: Ton, pub werte: Vec<Fakt> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Platz { pub name: String, pub was: String, pub werte: String, pub belegt: bool }
/// Zeile mit Symbol, Titel und Unterzeile
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zeile { pub art: Art, pub titel: String, pub unter: String, pub marke: Option<String> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uebersicht { pub name: String, pub basis: String, pub kurz: Vec<Fakt>, pub live: Vec<Livekarte>, pub treiber: Treiberfeld, pub brett: Zeile, pub schutz: Zeile, pub netz: Zeile, pub ab: String, pub auf: String }

/// Alle Seiten in der Reihenfolge der Seitenleiste
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Seite { #[default] Uebersicht, System, Prozessor, Grafik, Speicher, Laufwerke, Netzwerk, Mainboard, Usb, Firmware, Geraete, Programme }
impl Seite {
    pub const ALLE: [Seite; 12] = [Self::Uebersicht, Self::System, Self::Prozessor, Self::Grafik, Self::Speicher, Self::Laufwerke, Self::Netzwerk, Self::Mainboard, Self::Usb, Self::Firmware, Self::Geraete, Self::Programme];
    /// Name für den Aufruf: `suisysteminfo laufwerke`
    pub fn kennung(self) -> &'static str { match self { Self::Uebersicht => "uebersicht", Self::System => "system", Self::Prozessor => "prozessor", Self::Grafik => "grafik", Self::Speicher => "speicher", Self::Laufwerke => "laufwerke", Self::Netzwerk => "netzwerk", Self::Mainboard => "mainboard", Self::Usb => "usb", Self::Firmware => "firmware", Self::Geraete => "geraete", Self::Programme => "programme" } }
    pub fn aus(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|x| x.kennung() == s.trim_start_matches('-')) }
    pub fn name(self) -> &'static str { crate::texte::t(match self { Self::Uebersicht => "Übersicht", Self::System => "System", Self::Prozessor => "Prozessor", Self::Grafik => "Grafikkarte", Self::Speicher => "Arbeitsspeicher", Self::Laufwerke => "Laufwerke", Self::Netzwerk => "Netzwerk", Self::Mainboard => "Mainboard", Self::Usb => "USB-Geräte", Self::Firmware => "Firmware", Self::Geraete => "Weitere Geräte", Self::Programme => "Programme" }) }
    pub fn art(self) -> Art { match self { Self::Uebersicht => "os", Self::System => "windows", Self::Prozessor => "cpu", Self::Grafik => "gpu", Self::Speicher => "ram", Self::Laufwerke => "nvme", Self::Netzwerk => "lan", Self::Mainboard => "board", Self::Usb => "usb", Self::Firmware => "bios", Self::Geraete => "kbd", Self::Programme => "pkg" } }
}
