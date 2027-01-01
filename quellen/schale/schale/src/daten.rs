// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gemeinsame Daten: was die Dienste melden (`Ereignis`) und was sie tun sollen (`Befehl`)
use kern::wetter::{Lage, Ort};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Ende { Abmelden, Neustart, Aus, Papierkorb }
/// Aufträge für Dateien auf dem Desktop; Ziele sind Ordner, Quellen Adressen
#[derive(Clone, Debug, PartialEq)]
pub enum Dateitun { Wegwerfen(Vec<PathBuf>), Verschieben(Vec<String>, PathBuf), Kopieren(Vec<String>, PathBuf), Verknuepfen(Vec<String>, PathBuf), Umbenennen(PathBuf, String), Neu(String, PathBuf), VerknuepfungWaehlen(PathBuf), Rueck(Zurueck), KorbZurueck, KorbLeeren, Seitenleiste(PathBuf) }
/// Was „Rückgängig“ tut: aus dem Papierkorb holen, zurückschieben (von, nach), Neues wegwerfen
#[derive(Clone, Debug, PartialEq)]
pub enum Zurueck { Korb(Vec<String>), Verschoben(Vec<(PathBuf, PathBuf)>), /// Alter Ort, neuer Ort und, wenn auch der Name in der Datei geändert wurde, ihr früherer Inhalt
    Umbenannt(PathBuf, PathBuf, Option<String>), Neu(Vec<PathBuf>) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Netz { pub da: bool, /// In den Einstellungen ganz ausgeschaltet (Schalter „Netzwerk“)
    pub aus: bool, pub wlan_geraet: bool, pub wlan_an: bool, pub kabel: bool, /// Ein Netzwerkanschluss ist da; ein Kabel steckt darin; er verbindet gerade
    pub kabel_geraet: bool, pub kabel_steckt: bool, pub kabel_verbindet: bool, pub wlan: Option<(String, u8)>, pub verbindet: bool, pub netze: Vec<Wlan>, /// Eingerichtete VPN und alle, die gerade laufen, auch von anderen Programmen
    pub vpn: Vec<kern::vpn::Vpn> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wlan { pub name: String, pub staerke: u8, pub gesichert: bool, pub bekannt: bool, pub aktiv: bool,
    /// Firmennetz mit Benutzername: neu einrichten geht hier nicht, ein schon eingerichtetes verbindet normal
    pub firma: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bluetooth { pub da: bool, pub an: bool, pub geraete: Vec<BtGeraet> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BtGeraet { pub pfad: String, pub name: String, pub art: kern::btart::Art, pub verbunden: bool, pub akku: Option<u8> }
/// Was beim Energiesparen eingestellt ist und wer es gerade verhindert (Name, Grund)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Energie { pub zeiten: kern::energie::Zeiten, pub kann_standby: bool, pub blockiert: bool, pub durch: Vec<(String, String)>, pub leistung: String, pub leistungen: Vec<String> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Akku { pub prozent: u8, pub laedt: bool, pub minuten: u32 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ton { pub da: bool, pub laut: f32, pub stumm: bool, pub mikro: bool, pub mikro_stumm: bool, pub ausgaben: Vec<(String, String, bool)> }

#[derive(Clone, Debug, Default)]
pub struct Mitteilung { pub id: u32, pub app: String, pub symbol: String, pub bild: Option<std::sync::Arc<(u32, u32, Vec<u8>)>>, pub titel: String, pub text: String, pub aktionen: Vec<(String, String)>, pub dringend: bool, pub fluechtig: bool, pub dauer: i32, pub zeit: Option<chrono::DateTime<chrono::Local>>,
    /// Welcher Klang dazu gehört (sonst nach Art der Mitteilung); `still`: Die App macht selbst einen oder will keinen
    pub klang: Option<kern::klaenge::Klang>, pub still: bool }
/// Was in Sui-Software unter „Updates“ wartet: Zahl der Zeilen, die Namen, und ob ein Neustart fehlt.
/// `sofort`: lässt sich ohne weitere Rückfrage beim Ausschalten einspielen; `laden`, `umfang`: Bytes, und dasselbe in Worten; `dauer`: geschätzt, in Worten;
/// `passwort`: Nach der Firmware fragt der nächste Start vielleicht nach dem Passwort; `nur_firmware`: sonst wartet nichts
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Updatestand { pub zahl: u32, pub namen: Vec<String>, pub neustart: bool, pub sofort: bool, pub laden: u64, pub umfang: String, pub dauer: String, pub passwort: bool, pub nur_firmware: bool }
impl Updatestand {
    /// Höchstens drei Namen, dahinter „und weitere“
    pub fn kurz(&self) -> String { let namen = self.namen.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", "); if self.zahl as usize > self.namen.len().min(3) && !namen.is_empty() { kern::sprache::tf("{} und weitere", &namen) } else { namen } }
}
/// Darf der Dienst beim Ausschalten Updates einspielen? Gefragt wird, solange der Desktop noch da ist: Nur dort lässt sich das Passwort eingeben
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Erlaubnis { Ja, Nein, /// Noch jemand ist angemeldet
    Besetzt, Fehler }

/// Laufwerk für die Leiste: alles, was aussen angesteckt ist, und jeder Bereich im Innern, den der Benutzer eingehängt hat.
/// `kennung`: Laufwerk oder Bereich bei UDisks; `orte`: eingehängte Bereiche mit Namen und Ordner; `zu`: noch nicht geöffnete Bereiche mit ihrem Namen beim Kern
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stick { pub kennung: String, pub name: String, pub art: kern::laufwerk::Art, pub aussen: bool, pub gesperrt: bool, pub orte: Vec<(String, PathBuf)>, pub zu: Vec<String> }
impl Stick {
    /// In der Leiste steht, was offen ist oder sich mit dem Passwort öffnen lässt. Ist alles ausgehängt, darf das Laufwerk heraus und verschwindet dort.
    pub fn zeigen(&self) -> bool { !self.orte.is_empty() || self.gesperrt }
    /// Was Dolphin öffnen soll; mehrere Bereiche kommen in eigene Reiter. „arbeitsplatz:/sdb1“ hängt zuerst ein und fragt bei Bedarf nach dem Passwort.
    pub fn oeffnen(&self) -> Vec<String> { let mut v = vec!["dolphin".to_string()]; v.extend(self.orte.iter().map(|o| o.1.to_string_lossy().into_owned())); if v.len() == 1 { /* Sonst holt Dolphin ein Fenster hervor, in dem das Passwort schon einmal abgebrochen wurde, und fragt nicht mehr */ v.push("--new-window".into()); v.push(format!("arbeitsplatz:/{}", self.zu.first().map(String::as_str).unwrap_or_default())) } v }
}
/// Nachricht von SuisseTux selbst, die in der Mitteilungszentrale stehen bleibt. Mit `kennung` ersetzt sie die vorige zum selben Gerät; `aktionen` wie bei `Mitteilung`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nachricht { pub kennung: String, pub titel: String, pub text: String, pub symbol: String, pub klang: Option<kern::klaenge::Klang>, pub aktionen: Vec<(String, String)> }
#[derive(Clone, Debug, Default)]
pub struct Info { pub id: String, pub titel: String, pub symbol: String, pub ordner: String, pub bild: Option<std::sync::Arc<(u32, u32, Vec<u8>)>>, pub nur_menue: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuePunkt { pub id: i32, pub text: String, pub aktiv: bool, pub trenner: bool, pub haken: Option<bool>, pub unter: Vec<MenuePunkt> }

/// Eintrag der Zwischenablage, wie ihn die Karte zeigt
#[derive(Clone, Debug)]
pub struct Ablagezeile { pub nr: u64, pub art: Ablageart, pub zeit: chrono::DateTime<chrono::Local>, pub fest: bool }
#[derive(Clone, Debug, PartialEq)]
pub enum Ablageart { Text(String), Bild, Dateien(Vec<String>) }
/// Was die Karte „Drucker“ vom Dienst will: gleich nachsehen, Aufträge abbrechen
#[derive(Clone, Debug, PartialEq)]
pub enum Druckwunsch { Jetzt, Abbrechen(Vec<i32>), /// Diesen Drucker nicht mehr anbieten
    Nie(String) }
/// Gekoppeltes und gerade erreichbares Handy; `dateien`, `teilen` und `klingeln` sagen, was es erlaubt
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Handy { pub kennung: String, pub name: String, pub akku: Option<u8>, pub laedt: bool, pub dateien: bool, pub teilen: bool, pub klingeln: bool }
/// Ohne Dateien fragt `Senden` zuerst, welche
#[derive(Clone, Debug, PartialEq)]
pub enum Handytat { Senden(Vec<PathBuf>), Klingeln, Trennen }
#[derive(Debug)]
pub enum Ereignis {
    Drucker(Vec<druckstand::Drucker>), Handys(Vec<Handy>), /// Eine Meldung mit dieser Kennung ist überholt
    Erledigt(String),
    /// Verlauf der Zwischenablage und ob gerade etwas darin liegt; kleines Bild zu einem Eintrag (Masse des Originals, Masse, RGBA); ein gewählter Eintrag ist bereit zum Einfügen
    Ablage(Vec<Ablagezeile>, bool), Ablagebild(u64, (u32, u32), (u32, u32), Vec<u8>), AblageBereit,
    /// Bild, das eine App ihrem Fenster gibt
    Fensterbild(String, malen::Pixmap),
    Netz(Netz), NetzFehler(String), /// Name des VPN, das sich nicht schalten liess
    VpnFehler(String), Bluetooth(Bluetooth), /// Gerät hat die Verbindung verloren, ohne dass jemand sie trennte
    BtVerloren(String), Akku(Option<Akku>), Energie(Energie), /// Neuer Wert, und ob ihn die Helligkeitstaste gesetzt hat
    Helligkeit(Option<f32>, bool), HelligkeitTaste, Ton(Ton),
    Mitteilung(Mitteilung), MitteilungWeg(u32), /// Die Uhr oder die Zeitzone ist gestellt worden
    Uhr,
    Infobereich(Vec<Info>), InfoMenue(String, Vec<MenuePunkt>),
    Taste(String), AppsNeu, Zuletzt(Vec<kern::zuletzt::Eintrag>),
    Wetter(Option<Lage>), Orte(u64, Option<Vec<Ort>>), Treffer(u64, Vec<PathBuf>),
    Kann(crate::zustand::Kann), Aufgewacht, Fehler(String), KalenderFehlt,
    /// Text aus der Zwischenablage für das Feld, in das gerade getippt wird
    Einfuegen(String),
    /// Bild für den Startknopf gewählt; `desktop.toml` von anderer Seite geändert
    Startsymbol(String), Programmsymbol(String, String), EinstNeu,
    /// Was `suissetux-aktion` mit den Dateien tun kann
    DateiKann(u64, Vec<String>), Gemeldet(Nachricht), /// Ein USB-Gerät ist gekommen (`true`) oder gegangen
    Geraet(bool), /// Stand und Spur dazu (`updates::spur`); `false`: von der letzten Sitzung gemerkt, noch nicht neu gezählt
    Updates(Updatestand, crate::dienste::updates::Spur, bool), EndeErlaubt(Ende, Erlaubnis), Sticks(Vec<Stick>), /// KWin zeigt keine Vorschau: dann der Name
    VorschauFehlt, Titelmenue(String, f32, f32),
    /// Ein Programm mit Schutzprofil bittet darum: Befehl starten; Dateien mit einer App öffnen
    Befehl(Vec<String>), MitApp(String, Vec<String>),
    /// Desktop: Einträge und ob der Papierkorb voll ist; Vorlagen (Name, Pfad); fertige Vorschau (Kennung, Zeit, Breite, Höhe, RGBA)
    Tisch(Vec<kern::schreibtisch::Eintrag>, bool), Vorlagen(Vec<(String, String)>), Vorschau(String, u64, u32, u32, Vec<u8>), NeuDa(PathBuf), Machbar(Zurueck),
    /// Gelesene Adressen: hierher gezogen; aus der Zwischenablage (ausgeschnitten?)
    Abgelegt(Vec<String>), Eingefuegt(Vec<String>, bool),
}
#[derive(Debug)]
pub enum Befehl {
    Drucker(Druckwunsch), Handy(Handy, Handytat),
    WlanAn(bool), WlanSuchen, WlanVerbinden(String, Option<String>), WlanTrennen, /// Netzwerkkabel: verbinden oder trennen
    KabelAn(bool), Flugmodus(bool), Vpn(Box<kern::vpn::Vpn>, bool),
    BluetoothAn(bool), BluetoothVerbinden(String, bool),
    Helligkeit(f32), Blockieren(bool), Leistung(String),
    /// Kennung, Grund nach Vorgabe (1 abgelaufen, 2 geschlossen, 3 durch die App)
    MitteilungZu(u32, u32), MitteilungAktion(u32, String, Option<String>),
    InfoKlick(String, i32, i32), InfoMitte(String, i32, i32), InfoRad(String, i32), InfoMenue(String), InfoPunkt(String, i32),
    /// Kennung der App, Befehl, Arbeitsordner, Marke zum Aktivieren
    Starten { id: String, befehl: Vec<String>, ordner: String, marke: Option<String> },
    Sperren, Standby, Ruhezustand, BenutzerWechseln, Ende(Ende), /// Zuerst fragen, ob der Dienst darf; dann einspielen und ausschalten oder neu starten
    EndeErlauben(Ende), EndeMitUpdates(Ende), Klang(Vec<String>),
    Wetter(Ort, u32), Orte(u64, String), Suchen(u64, String), Zuletzt,
    ThemaMelden, KwinNeu, /// Nur die Fensterrahmen lesen neu ein
    RahmenNeu, Kopieren(String), Startsymbol, Programmsymbol(String), Kwinkuerzel(&'static str), DateiKann(u64, Vec<PathBuf>), Dateien(Dateitun), TischNeu, /** Netze, Geräte, Drucker, Handys und offene Ordner neu lesen */ AllesNeu, Vorschauen(Vec<(String, PathBuf, u64)>, u32), Auswerfen(PathBuf), /// nach der Kennung eines `Stick`
    AuswerfenGeraet(String), /// Übersicht ein- oder ausblenden; so viele Punkte Luft lässt die Taskleiste unter sich
    Kalender(u32), Einfuegen,
    /// Vorschau der Fenster über der Leiste, als JSON für das KWin-Skript; leer = weg
    Vorschau(String),
}
