// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was auf den Seiten steht. Die Texte sind deutsch, übersetzt werden sie beim Zeichnen.
use iced::Color; use crate::stil::Farben;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Seite { /// Nur sichtbar, solange der Grafiktreiber auf seine Freigabe wartet
    Grafik, #[default] Start, Einrichten, Rundgang, Programme, Umsteigen, Sicherheit, Hilfe }
impl Seite {
    pub const ALLE: [Self; 8] = [Self::Grafik, Self::Start, Self::Einrichten, Self::Rundgang, Self::Programme, Self::Umsteigen, Self::Sicherheit, Self::Hilfe];
    pub fn kennung(self) -> &'static str { match self { Self::Grafik => "grafik", Self::Start => "start", Self::Einrichten => "einrichten", Self::Rundgang => "rundgang", Self::Programme => "programme", Self::Umsteigen => "umsteigen", Self::Sicherheit => "sicherheit", Self::Hilfe => "hilfe" } }
    pub fn aus(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|x| x.kennung() == s) }
    pub fn name(self) -> &'static str { match self { Self::Grafik => "Grafiktreiber freigeben", Self::Start => "Willkommen", Self::Einrichten => "Erste Schritte", Self::Rundgang => "Rundgang", Self::Programme => "Programme", Self::Umsteigen => "Von Windows kommen", Self::Sicherheit => "Sicher und geschützt", Self::Hilfe => "Hilfe und mehr" } }
    pub fn satz(self) -> &'static str { match self {
        Self::Grafik => "Ihre NVIDIA-Karte läuft noch mit einem einfachen Ersatz. Mit einer einmaligen Bestätigung nutzt sie ihre volle Leistung.",
        Self::Start => "", Self::Einrichten => "Gehen Sie die Karten in Ruhe durch. Alles ist freiwillig und lässt sich später jederzeit ändern.",
        Self::Rundgang => "Wählen Sie ein Thema und schauen Sie zu. Danach probieren Sie es gleich selbst aus.", Self::Programme => "Das Wichtigste ist schon da. Ein Klick öffnet das Programm.",
        Self::Umsteigen => "Vieles kennen Sie schon, es heisst hier nur anders.", Self::Sicherheit => "SuisseTux passt im Hintergrund auf. Das sollten Sie darüber wissen.", Self::Hilfe => "Tasten zum Merken, Antworten und der Weg zu uns." } }
    /// Farbiges Symbol: (Gruppe, Name) aus dem Crate `symbole`
    pub fn bild(self) -> (&'static str, &'static str) { ("schale", match self { Self::Grafik => "grafik", Self::Start => "start", Self::Einrichten => "set", Self::Rundgang => "map", Self::Programme => "store", Self::Umsteigen => "fenster", Self::Sicherheit => "e-sicherheit", Self::Hilfe => "info" }) }
    /// Jede Seite hat ihre eigene Farbe
    pub fn farbe(self, f: &Farben) -> Color { match self { Self::Start => f.akzent, Self::Grafik => f.kurven[2], Self::Einrichten => f.kurven[2], Self::Rundgang => f.kurven[4], Self::Programme => f.kurven[3], Self::Umsteigen => f.kurven[5], Self::Sicherheit => f.kurven[1], Self::Hilfe => f.kurven[0] } }
}

/// Karte beim Einrichten: `was` öffnet sich mit einem Klick
pub struct Schritt { pub id: &'static str, pub bild: (&'static str, &'static str), pub titel: &'static str, pub text: &'static str, pub knopf: &'static str, pub was: &'static [&'static str] }
pub const SCHRITTE: [Schritt; 7] = [
    Schritt { id: "updates", bild: ("schale", "firmware"), titel: "Alles auf den neusten Stand bringen", text: "Sui-Software holt Updates für System und Programme an einem Ort.", knopf: "Updates ansehen", was: &["suisoftware", "--updates"] },
    Schritt { id: "programme", bild: ("schale", "store"), titel: "Programme aussuchen", text: "Tausende freie Programme, geprüft und mit einem Klick installiert.", knopf: "Sui-Software öffnen", was: &["suisoftware"] },
    Schritt { id: "stand", bild: ("schale", "e-wiederherstellung"), titel: "Sicherungen ansehen", text: "Geht einmal etwas schief, kehren Sie zu einem früheren Stand zurück.", knopf: "Wiederherstellung öffnen", was: &["suieinstellungen", "wiederherstellung"] },
    Schritt { id: "anmelden", bild: ("schale", "e-sicherheit"), titel: "Schneller anmelden", text: "Mit Fingerabdruck oder Sicherheitsschlüssel. Ihr Passwort gilt immer weiter.", knopf: "Anmeldung einrichten", was: &["suieinstellungen", "sicherheit"] },
    Schritt { id: "drucker", bild: ("schale", "druck"), titel: "Drucker und Scanner", text: "Geräte am Kabel und im Netzwerk findet SuisseTux meist von selbst.", knopf: "Drucker öffnen", was: &["suieinstellungen", "drucker"] },
    Schritt { id: "handy", bild: ("einstellungen", "e-handy"), titel: "Handy verbinden", text: "Fotos, Dateien und Mitteilungen zwischen Handy und PC austauschen.", knopf: "Handy koppeln", was: &["suieinstellungen", "handy"] },
    Schritt { id: "design", bild: ("schale", "e-aussehen"), titel: "Farben und Hintergrund", text: "Sieben Designs, eigene Bilder, Glas und die Farbe der Ordner.", knopf: "Aussehen öffnen", was: &["suieinstellungen", "aussehen"] },
];

/// Lektion im Rundgang mit den Tasten, die sie zeigt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lektion { #[default] Startmenue, Andocken, Schnell, Ablage, Kalender, Rechtsklick }
impl Lektion {
    pub const ALLE: [Self; 6] = [Self::Startmenue, Self::Andocken, Self::Schnell, Self::Ablage, Self::Kalender, Self::Rechtsklick];
    pub fn name(self) -> &'static str { match self { Self::Startmenue => "Startmenü und Suche", Self::Andocken => "Fenster andocken", Self::Schnell => "Schnelleinstellungen", Self::Ablage => "Zwischenablage", Self::Kalender => "Kalender", Self::Rechtsklick => "Rechtsklick" } }
    pub fn text(self) -> &'static str { match self {
        Self::Startmenue => "Windows-Taste drücken und lostippen: Programme, Dateien und Einstellungen erscheinen sofort.",
        Self::Andocken => "Mit der Windows-Taste und einem Pfeil teilen sich zwei Fenster den Bildschirm. Es geht auch mit der Maus: Fenster an den Rand ziehen.",
        Self::Schnell => "WLAN, Ton, Helligkeit und Nachtlicht liegen unten rechts in der Taskleiste, immer einen Klick entfernt.",
        Self::Ablage => "Was Sie kopieren, bleibt gemerkt. Öffnen Sie die Liste und fügen Sie auch ältere Texte und Bilder ein.",
        Self::Kalender => "Ein Klick auf die Uhr öffnet Ihren Kalender mit Terminen und Feiertagen.",
        Self::Rechtsklick => "Die rechte Maustaste zeigt überall, was gerade möglich ist: neue Dateien, Drucken, Umwandeln und mehr." } }
    /// Mehrere Tasten zusammen; leer: Es geht mit der Maus
    pub fn tasten(self) -> &'static [&'static str] { match self { Self::Startmenue => &["Win"], Self::Andocken => &["Win", "←"], Self::Schnell => &["Win", "A"], Self::Ablage => &["Win", "V"], Self::Kalender | Self::Rechtsklick => &[] } }
    pub fn selbst(self) -> &'static str { match self { Self::Kalender => "Klicken Sie jetzt unten rechts auf die Uhr.", Self::Rechtsklick => "Klicken Sie jetzt mit der rechten Maustaste auf den Desktop.", _ => "Probieren Sie es jetzt gleich selbst aus:" } }
}

/// Programme: Kennung der .desktop-Datei und wofür sie gut sind. Gezeigt wird nur, was installiert ist
pub const PROGRAMME: [(&str, &str); 16] = [("firefox", "Im Internet surfen"), ("thunderbird", "E-Mails lesen und schreiben"), ("onlyoffice-desktopeditors", "Texte, Tabellen und Präsentationen"), ("suicalendar", "Termine und Feiertage"), ("org.kde.dolphin", "Dateien und Ordner"), ("org.kde.gwenview", "Fotos ansehen"), ("org.kde.krita", "Malen und Bilder bearbeiten"), ("vlc", "Filme und Musik abspielen"),
    ("steam", "Spiele, auch viele für Windows"), ("suiscanner", "Papier einscannen, Text erkennen"), ("suicalc", "Rechnen und umrechnen"), ("suisysteminfo", "Was im PC steckt und läuft"), ("org.kde.okular", "PDF lesen und unterschreiben"), ("org.kde.kate", "Notizen und einfache Texte"), ("org.kde.spectacle", "Den Bildschirm fotografieren"), ("suissetux-netzlaufwerk", "Ordner anderer Computer öffnen")];
/// Woher Programme kommen
pub const QUELLEN: [(&str, &str, &str, &str); 3] = [("schale", "store", "Sui-Software", "Der erste Weg. Hier ist alles geprüft und bleibt von selbst aktuell."), ("thema", "package-x-generic", "Datei aus dem Internet", "Pakete mit .deb und .flatpak öffnen Sie mit einem Doppelklick."), ("schale", "appimage", "AppImage", "Ein Programm in einer einzigen Datei. Sui-Software legt es ins Startmenü.")];

/// Umsteigen: unter Windows, hier, Erklärung, Bild (`app`: das Original-Symbol aus [`PROGRAMME`]), was sich öffnet. Fremde Programme über `gio launch`: Nur was im Schutzprofil `suissetux-willkommen` steht, darf von hier aus starten
pub const VERGLEICH: [(&str, &str, &str, (&str, &str), &[&str]); 8] = [
    ("Explorer", "Dateien", "Ordner, USB-Sticks und Netzlaufwerke", ("schale", "files"), &["dolphin", "--new-window"]),
    ("Systemsteuerung", "Einstellungen", "Alles an einem Ort, mit Suche", ("schale", "set"), &["suieinstellungen"]),
    ("Microsoft Store", "Sui-Software", "Installieren, aktualisieren, entfernen", ("schale", "store"), &["suisoftware"]),
    ("Task-Manager", "Sui-Systeminfo", "Was läuft, und was es braucht", ("app", "suisysteminfo"), &["suisysteminfo", "programme"]),
    ("Snipping Tool", "Bildschirmfoto", "Bereich, Fenster oder ganzer Bildschirm", ("app", "org.kde.spectacle"), &["gio", "launch", "/usr/share/applications/org.kde.spectacle.desktop"]),
    ("Word, Excel, PowerPoint", "ONLYOFFICE", "Öffnet und speichert dieselben Dateien", ("app", "onlyoffice-desktopeditors"), &["gio", "launch", "/usr/share/applications/onlyoffice-desktopeditors.desktop"]),
    ("Paint", "Krita", "Vom schnellen Strich bis zum Gemälde", ("app", "org.kde.krita"), &["gio", "launch", "/usr/share/applications/org.kde.krita.desktop"]),
    ("Systemwiederherstellung", "Wiederherstellung", "Mit wenigen Klicks zurück", ("schale", "e-wiederherstellung"), &["suieinstellungen", "wiederherstellung"]),
];
/// Gut zu wissen für alle, die von Windows kommen
pub const TIPPS: [(&str, &str); 3] = [("Kein Laufwerk C:", "Ihre Dateien liegen im persönlichen Ordner. USB-Sticks und andere Laufwerke erscheinen links in „Dateien“."), ("Programme mit .exe", "Spiele laufen über Steam. Für andere Windows-Programme gibt es meist ein freies Gegenstück in Sui-Software."), ("Updates ohne Zwang", "Sie bestimmen, wann aktualisiert und neu gestartet wird.")];

/// Tasten zum Merken
pub const TASTEN: [(&[&str], &str); 10] = [(&["Win"], "Startmenü öffnen"), (&["Win", "S"], "Suchen"), (&["Win", "E"], "Dateien öffnen"), (&["Win", "I"], "Einstellungen öffnen"), (&["Win", "V"], "Zwischenablage zeigen"), (&["Win", "A"], "Schnelleinstellungen"), (&["Win", "N"], "Mitteilungen"), (&["Win", "←"], "Fenster links andocken"), (&["Strg", "Umschalt", "Esc"], "Laufende Programme"), (&["Strg", "Alt", "Entf"], "Abmelden oder ausschalten")];

/// Schritte auf dem blauen Bildschirm: Satz, Kopf, Zeilen, gewählte Zeile
pub const BLAU: [(&str, &str, &[&str], usize); 5] = [
    ("Innert 10 Sekunden eine Taste drücken", "Shim UEFI key management", &["", "Press any key to", "perform MOK management"], 9), ("«Enroll MOK» wählen", "Perform MOK management", &["Continue boot", "Enroll MOK", "Enroll key from disk", "Enroll hash from disk"], 1),
    ("«Continue» wählen", "[Enroll MOK]", &["View key 0", "Continue"], 1), ("«Yes» wählen, dann den Code eintippen", "Enroll the key(s)?", &["No", "Yes", "", "Password: _"], 1), ("«Reboot» wählen, fertig", "Perform MOK management", &["Reboot", "Enroll key from disk", "Enroll hash from disk"], 0)];
