// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Eigene Texte und Vorschläge: Apps, zu denen Debian keine Angaben liefert, und die Reihenfolge auf „Entdecken“.
use crate::{katalog::{Angebot, App, Bereich, Format}, sprache::t_in};

/// Kennung von Claude Desktop im Katalog
pub const CLAUDE_ID: &str = "com.anthropic.claude";

struct Eigen { id: &'static str, name: &'static str, paket: &'static str, format: Format, start: &'static str, bereich: Bereich, hersteller: &'static str, lizenz: &'static str, webseite: &'static str, kurz: &'static str, text: &'static [&'static str], worte: &'static [&'static str] }

const EIGENE: &[Eigen] = &[
    Eigen { id: "firefox", name: "Firefox", paket: "firefox", format: Format::Paket, start: "firefox", bereich: Bereich::Internet, hersteller: "Mozilla", lizenz: "MPL-2.0", webseite: "https://www.firefox.com", kurz: "Browser",
        text: &["Schnell und sicher im Internet surfen. Firefox blockiert viele Tracker von selbst.", "Kommt direkt von Mozilla und wird mit den Updates des Systems aktuell gehalten."], worte: &["browser", "internet", "web", "mozilla"] },
    Eigen { id: "thunderbird", name: "Thunderbird", paket: "thunderbird", format: Format::Paket, start: "thunderbird", bereich: Bereich::Internet, hersteller: "Mozilla", lizenz: "MPL-2.0", webseite: "https://www.thunderbird.net", kurz: "E-Mail und Kalender",
        text: &["Alle E-Mail-Konten an einem Ort, mit Adressbuch, Kalender und Aufgaben.", "Kommt direkt von Mozilla und wird mit den Updates des Systems aktuell gehalten."], worte: &["mail", "email", "e-mail", "kalender", "mozilla"] },
    Eigen { id: "onlyoffice-desktopeditors", name: "ONLYOFFICE", paket: "onlyoffice-desktopeditors", format: Format::Paket, start: "onlyoffice-desktopeditors", bereich: Bereich::Buero, hersteller: "Ascensio System", lizenz: "AGPL-3.0", webseite: "https://www.onlyoffice.com", kurz: "Texte, Tabellen und Präsentationen",
        text: &["Dokumente, Tabellen, Präsentationen und PDF-Formulare bearbeiten. Öffnet und speichert die Formate von Microsoft Office."], worte: &["office", "word", "excel", "powerpoint", "docx", "xlsx", "pdf"] },
    Eigen { id: "steam", name: "Steam", paket: "steam-launcher", format: Format::Paket, start: "steam", bereich: Bereich::Spiele, hersteller: "Valve", lizenz: "proprietär", webseite: "https://store.steampowered.com", kurz: "Spiele kaufen und spielen",
        text: &["Der Spiele-Laden von Valve. Mit Proton laufen auch viele Spiele für Windows."], worte: &["spiele", "games", "valve", "proton"] },
    Eigen { id: "org.suissetux.suicalendar", name: "SuiCalendar", paket: "suicalendar", format: Format::Sui, start: "suicalendar", bereich: Bereich::Buero, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Termine und Aufgaben",
        text: &["Termine und Aufgaben an einem Ort: auf diesem Computer, mit Nextcloud und mit Google. Erinnert rechtzeitig und zeigt eine Übersicht über der Leiste."], worte: &["kalender", "calendar", "agenda", "termine", "aufgaben", "nextcloud"] },
    Eigen { id: "suiscanner", name: "Sui-Scanner", paket: "suissetux-scanner", format: Format::Sui, start: "suiscanner", bereich: Bereich::Buero, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Scannen und als PDF speichern",
        text: &["Dokumente scannen, Seiten ordnen und verbessern, als PDF oder Bild speichern, drucken oder mailen. Mit Texterkennung und Profilen für jeden Scanner.", "Beruht auf NAPS2 von Ben Olden-Cooligan und Mitwirkenden, neu geschrieben in Rust."], worte: &["scanner", "scannen", "scan", "pdf", "ocr", "texterkennung", "naps2", "dokument"] },
    Eigen { id: "suicalc", name: "Sui-Calc", paket: "suissetux-rechner", format: Format::Sui, start: "suicalc", bereich: Bereich::Buero, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Taschenrechner und Umrechner",
        text: &["Rechnen, Funktionen zeichnen, Einheiten und Währungen umrechnen. Mit den Ansichten Standard, Wissenschaftlich, Grafik, Programmierer und Datum."], worte: &["rechner", "taschenrechner", "calculator", "calc", "rechnen", "umrechner", "einheiten", "währung", "prozent", "hex"] },
    Eigen { id: "suisysteminfo", name: "Sui-Systeminfo", paket: "suissetux-systeminfo", format: Format::Sui, start: "suisysteminfo", bereich: Bereich::System, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Hardware, Sensoren und laufende Programme",
        text: &["Zeigt, was im Computer steckt und wie es ihm geht: Prozessor, Grafik, Speicher, Laufwerke, Netzwerk, USB und Firmware, mit Temperaturen, Lüftern und Auslastung.", "Auf der Seite „Programme“ sehen Sie, was gerade läuft, und können hängende Programme beenden."], worte: &["systeminfo", "hardware", "temperatur", "sensoren", "taskmanager", "systemmonitor", "prozesse", "auslastung"] },
    Eigen { id: "suissetux-willkommen", name: "SuisseTux-Willkommen", paket: "suissetux-willkommen", format: Format::Sui, start: "suissetux-willkommen", bereich: Bereich::System, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Rundgang und erste Schritte",
        text: &["Zeigt den Desktop in einem kurzen Rundgang, hilft beim Einrichten und erklärt, was unter Windows anders heisst. Auch später jederzeit im Startmenü."], worte: &["willkommen", "welcome", "hilfe", "rundgang", "anfänger", "einführung"] },
    Eigen { id: "suieinstellungen", name: "Einstellungen", paket: "suissetux-einstellungen", format: Format::Sui, start: "suieinstellungen", bereich: Bereich::System, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Computer nach Wunsch einrichten",
        text: &["Bildschirm, Ton, Aussehen, Internet, Geräte und Sicherheit an einem Ort, mit wenigen, klaren Schaltern."], worte: &["einstellungen", "settings", "bildschirm", "ton", "bluetooth", "wlan", "system"] },
    Eigen { id: "suisoftware", name: "Sui-Software", paket: "suissetux-software", format: Format::Sui, start: "suisoftware", bereich: Bereich::System, hersteller: "SuisseTux", lizenz: "GPL-3+", webseite: "", kurz: "Apps und Updates",
        text: &["Apps finden, installieren und entfernen. Hält System, Apps, Firmware und Grafiktreiber aktuell."], worte: &["store", "laden", "updates", "software"] },
    Eigen { id: CLAUDE_ID, name: "Claude", paket: crate::auftrag::CLAUDE, format: Format::Paket, start: "com.anthropic.Claude", bereich: Bereich::Technik, hersteller: "Anthropic", lizenz: "proprietär", webseite: "https://claude.com/download", kurz: "KI-Assistent mit Chat und Code",
        text: &["Die offizielle Desktop-App von Anthropic: Fragen stellen, Texte und Dateien bearbeiten lassen und im Bereich „Code“ mit Claude Code programmieren.", "Freiwillig: Erst beim Installieren wird die Paketquelle von Anthropic eingerichtet, beim Entfernen verschwindet sie wieder. Sie melden sich mit Ihrem Konto bei Anthropic an; für „Code“ braucht es ein kostenpflichtiges Abo."], worte: &["claude", "code", "ki", "ai", "chat", "anthropic", "programmieren", "entwickler", "assistent", "cowork"] },
];

/// Kurzer Name und kurzer Text für „Beliebt“: Die Kataloge sind dort oft lang oder nur englisch
const KURZ: &[(&str, &str, &str)] = &[
    ("org.kde.krita", "Krita", "Malen und zeichnen"), ("org.kde.kdenlive", "Kdenlive", "Videos schneiden"), ("com.nextcloud.desktopclient.nextcloud", "Nextcloud", "Dateien abgleichen"),
    ("org.signal.signal", "Signal", "Private Nachrichten"), ("org.keepassxc.keepassxc", "KeePassXC", "Passwörter sicher aufbewahren"), ("org.inkscape.inkscape", "Inkscape", "Zeichnen mit Vektoren"),
    ("org.strawberrymusicplayer.strawberry", "Strawberry", "Musiksammlung"), ("org.kde.marble", "Marble", "Karten und Globus"), ("com.obsproject.studio", "OBS Studio", "Bildschirm aufnehmen und senden"),
    ("org.audacityteam.audacity", "Audacity", "Ton aufnehmen und schneiden"), ("org.kde.digikam", "digiKam", "Fotos verwalten"), ("org.blender.blender", "Blender", "3D-Modelle und Animation"),
];
pub fn kurztexte(apps: &mut [App], sprache: &str) {
    for a in apps { if let Some((_, n, k)) = KURZ.iter().find(|(i, _, _)| *i == a.id) { (a.name, a.kurz) = ((*n).into(), t_in(sprache, k).into()) } }
}

/// Apps, die beim ersten Öffnen selbst etwas fragen, und zwar nur auf Englisch. Hier steht in der eigenen Sprache, was gemeint ist.
/// Nur Einträge, deren Ablauf in der App nachgelesen ist. `spur`: Datei im Ordner der App; gibt es sie, ist die Frage vorbei.
#[derive(Debug, PartialEq)]
pub struct Erststart { pub id: &'static str, pub format: Format, pub spur: &'static str, pub titel: &'static str, pub text: &'static str }
const ERSTSTART: &[Erststart] = &[
    // Startskript von org.signal.Signal: fragt mit zenity, solange es keine config.json gibt; „No“ endet mit Fehler 1
    Erststart { id: "org.signal.signal", format: Format::Flatpak, spur: "config/Signal/config.json", titel: "Beim ersten Öffnen fragt Signal etwas auf Englisch",
        text: "„Yes“ startet Signal, „No“ schliesst es wieder. Nach dem ersten Start kommt die Frage nicht mehr. Der Grund: Signal legt den Schlüssel zu Ihren Nachrichten unverschlüsselt auf diesem Computer ab. Geschützt sind sie durch Ihre Anmeldung und, falls gewählt, durch die Verschlüsselung der Festplatte." },
];
pub fn erststart(id: &str, format: Format) -> Option<&'static Erststart> { ERSTSTART.iter().find(|e| e.id == id && e.format == format) }

/// Alle Texte dieser Datei, für die Prüfung der Übersetzungen
#[cfg(test)]
pub fn texte() -> Vec<&'static str> { EIGENE.iter().flat_map(|e| std::iter::once(e.kurz).chain(e.text.iter().copied())).chain(EMPFEHLUNGEN.iter().map(|e| e.text)).chain(KURZ.iter().map(|k| k.2)).chain(ERSTSTART.iter().flat_map(|e| [e.titel, e.text])).collect() }

/// Verschiedene Kennungen derselben App (Systempaket und Flatpak)
const GLEICH: &[(&str, &str)] = &[
    ("org.mozilla.firefox", "firefox"), ("org.mozilla.thunderbird", "thunderbird"), ("net.thunderbird.thunderbird", "thunderbird"),
    ("org.onlyoffice.desktopeditors", "onlyoffice-desktopeditors"), ("com.valvesoftware.steam", "steam"), ("suicalendar", "org.suissetux.suicalendar"), ("claude-desktop", CLAUDE_ID), ("vlc", "org.videolan.vlc"),
    ("nextcloud", "com.nextcloud.desktopclient.nextcloud"), ("keepassxc", "org.keepassxc.keepassxc"), ("org.libreoffice.libreoffice", "libreoffice-startcenter"), ("strawberry", "org.strawberrymusicplayer.strawberry"),
    ("audacity", "org.audacityteam.audacity"), ("blender", "org.blender.blender"), ("calibre-gui", "com.calibre_ebook.calibre"), ("darktable", "org.darktable.darktable"),
];
pub fn gleich(id: &str) -> Option<&'static str> { GLEICH.iter().find(|(a, _)| *a == id).map(|(_, b)| *b) }

/// „Beliebt“ auf der ersten Seite: nur, was nicht schon vorinstalliert ist
pub const BELIEBT: &[&str] = &["org.kde.krita", "org.kde.kdenlive", "com.nextcloud.desktopclient.nextcloud", "org.signal.signal", "org.keepassxc.keepassxc", "org.inkscape.inkscape", "org.strawberrymusicplayer.strawberry", "org.kde.marble", "com.obsproject.studio", "org.audacityteam.audacity", "org.kde.digikam", "org.blender.blender"];
/// Bekanntes und Vorinstalliertes steht in Suche und Bereichen weit oben
const VORN: &[&str] = &["firefox", "thunderbird", "onlyoffice-desktopeditors", "org.videolan.vlc", "org.suissetux.suicalendar", "suiscanner", "suicalc", "suisysteminfo", "suieinstellungen", "suisoftware", "steam", "org.kde.kate", "org.kde.okular"];
pub const EXTRAS: &[&str] = &[CLAUDE_ID];
pub fn rang(id: &str) -> Option<usize> { VORN.iter().chain(BELIEBT).chain(EXTRAS).position(|x| *x == id) }

/// Wechselnde Empfehlung oben. Nie LibreOffice (Vorgabe). Das Bild dazu steht in `zeichen::empfehlung` der Oberfläche.
pub struct Empfehlung { pub id: &'static str, pub titel: &'static str, pub text: &'static str }
pub const EMPFEHLUNGEN: &[Empfehlung] = &[
    Empfehlung { id: "com.spotify.client", titel: "Spotify", text: "Ihr Soundtrack für den ganzen Tag: aufstehen, arbeiten, abtanzen." },
    Empfehlung { id: "org.kde.krita", titel: "Krita", text: "Malen, zeichnen und Bilder gestalten. Frei und ohne Abo." },
    Empfehlung { id: "org.keepassxc.keepassxc", titel: "KeePassXC", text: "Ein Hauptschlüssel für alle Schlösser. Der Tresor bleibt bei Ihnen zu Hause." },
    Empfehlung { id: "org.kde.kdenlive", titel: "Kdenlive", text: "Videos schneiden, vertonen und mit Effekten versehen." },
    Empfehlung { id: "org.gimp.gimp", titel: "GIMP", text: "Macht aus Schnappschüssen Lieblingsbilder: zuschneiden, retten, verzaubern." },
    Empfehlung { id: "com.nextcloud.desktopclient.nextcloud", titel: "Nextcloud", text: "Dateien auf allen Geräten gleich, auf Ihrem eigenen Server." },
];

/// Eigene Einträge. `sui`: Namen aus der Paketquelle von SuisseTux, auch künftige ohne eigene Texte
pub fn apps(sprache: &str, sui: &[String]) -> Vec<App> {
    let mut v: Vec<App> = EIGENE.iter().map(|e| App {
        id: e.id.into(), name: e.name.into(), kurz: t_in(sprache, e.kurz).into(), text: e.text.iter().map(|t| t_in(sprache, t).to_string()).collect(),
        hersteller: e.hersteller.into(), lizenz: e.lizenz.into(), webseite: e.webseite.into(), bereiche: vec![e.bereich], worte: e.worte.iter().map(|w| w.to_string()).collect(),
        symbol: e.start.into(), angebote: vec![Angebot { start: e.start.into(), ..Angebot::neu(e.format, e.paket) }], ..Default::default()
    }).collect();
    for p in sui.iter().filter(|p| !EIGENE.iter().any(|e| e.paket == *p)) {
        v.push(App { id: p.clone(), name: p.clone(), hersteller: "SuisseTux".into(), bereiche: vec![Bereich::System], symbol: p.clone(), angebote: vec![Angebot { start: p.clone(), ..Angebot::neu(Format::Sui, p) }], ..Default::default() });
    }
    v
}

/// Zu Firefox, Thunderbird und LibreOffice gehört das Sprachpaket, zu LibreOffice auch die Hilfe
pub fn dazu(paket: &str, locale: &str) -> Vec<String> {
    let buero = paket == "libreoffice" || ["writer", "calc", "impress", "draw", "base", "math"].iter().any(|t| paket.strip_prefix("libreoffice-") == Some(t)); if !buero && !matches!(paket, "firefox" | "thunderbird") { return Vec::new() }
    let l = locale.split('.').next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let s = l.split('-').next().unwrap_or("");
    let kuerzel = match (s, l.as_str()) { ("en", "en-us") | ("en", "en") => return Vec::new(), ("en", _) => "en-gb", ("de" | "fr" | "it", _) => s, _ => return Vec::new() };
    if buero { return vec![format!("libreoffice-l10n-{kuerzel}"), format!("libreoffice-help-{kuerzel}")] }
    vec![format!("{paket}-l10n-{kuerzel}")]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn werbung() {
        assert!(BELIEBT.iter().all(|b| KURZ.iter().any(|k| k.0 == *b)));
        for e in EMPFEHLUNGEN { assert!(BELIEBT.contains(&e.id) || ["com.spotify.client", "org.gimp.gimp"].contains(&e.id)); assert!(!e.id.contains("libreoffice")) }
        assert!(!BELIEBT.iter().any(|b| b.contains("gimp") || b.contains("libreoffice") || b.contains("snap")));
    }
    #[test]
    fn eigene_und_kuenftige() {
        let v = apps("de", &["suicalendar".into(), "suiscan".into()]);
        assert_eq!(v.iter().filter(|a| a.angebote[0].format == Format::Sui).count(), 8);
        assert!(v.iter().any(|a| a.id == "suiscan"));
        assert!(EIGENE.iter().all(|e| crate::namen::paket(e.paket)));
    }
    #[test]
    fn sprachpakete() {
        assert_eq!(dazu("firefox", "de_CH.UTF-8"), ["firefox-l10n-de"]);
        assert_eq!(dazu("thunderbird", "en_GB.UTF-8"), ["thunderbird-l10n-en-gb"]);
        assert_eq!(dazu("libreoffice", "de_CH.UTF-8"), ["libreoffice-l10n-de", "libreoffice-help-de"]); assert!(dazu("libreoffice-l10n-fr", "de_CH").is_empty() && dazu("libreoffice", "en_US.UTF-8").is_empty());
        assert!(dazu("firefox", "en_US.UTF-8").is_empty() && dazu("vlc", "de_CH").is_empty() && dazu("firefox", "C.UTF-8").is_empty());
    }
}
