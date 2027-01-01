//! Herkunftsvermerk, Lizenz und Hinweise zur Nutzung: eine einzige Stelle für alle Programme, den Installer und die Pakete.
//! Ändert sich der Text der Hinweise, ändert sich auch `fassung()`; der Installer hält fest, welche Fassung angenommen wurde.
/// Dieser Vermerk muss nach LIZENZ-ZUSATZ.md in jeder Kopie erhalten bleiben
pub const VERMERK: &str = "Original: SuisseTux, https://github.com/suissetux/suissetux";
pub const QUELLE: &str = "https://github.com/suissetux/suissetux";
pub const URHEBER: &str = "© 2026 SuisseTux";
pub const LIZENZ: &str = "GPL-3.0-or-later";
/// Hier liegen die Texte auf einem installierten System
pub const ORDNER: &str = "/usr/share/doc/suissetux";
/// Reihenfolge der Sprachen wie überall in SuisseTux
pub const SPRACHEN: [&str; 4] = ["de", "fr", "it", "en"];
const HINWEISE: [&str; 4] = [include_str!("../texte/hinweise-de.txt"), include_str!("../texte/hinweise-fr.txt"), include_str!("../texte/hinweise-it.txt"), include_str!("../texte/hinweise-en.txt")];
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Abschnitt<'a> { pub titel: &'a str, pub text: &'a str }
fn welche(sprache: &str) -> usize { SPRACHEN.iter().position(|s| sprache.starts_with(s)).unwrap_or(3) }
/// Überschrift der Hinweise in dieser Sprache („de“, „fr_CH“ …); Unbekanntes wird Englisch
pub fn titel(sprache: &str) -> &'static str { HINWEISE[welche(sprache)].lines().next().unwrap_or("") }
pub fn hinweise(sprache: &str) -> Vec<Abschnitt<'static>> {
    HINWEISE[welche(sprache)].split("\n# ").skip(1).filter_map(|a| a.split_once('\n')).map(|(titel, text)| Abschnitt { titel, text: text.trim_end() }).collect()
}
/// Kennzahl des Wortlauts in allen Sprachen (FNV-1a), damit sich sagen lässt, welche Fassung jemand angenommen hat
pub fn fassung() -> String { format!("{:016x}", HINWEISE.iter().flat_map(|t| t.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))) }

/// Eigene Programme mit einer Oberfläche: Kennung, Name, Symbol, Paket und wofür es da ist (de, fr, it, en)
pub struct App { pub kennung: &'static str, pub name: &'static str, pub symbol: &'static str, pub paket: &'static str, pub zweck: [&'static str; 4], /// So heisst der Menüpunkt und das Fenster
    pub ueber: [&'static str; 4], /// Vorbild oder Grundlage von anderen
    pub grundlage: Option<[&'static str; 4]> }
macro_rules! app { ($k:literal, $n:literal, $p:literal, $z:expr, $g:expr) => { App { kennung: $k, name: $n, symbol: $k, paket: $p, zweck: $z, ueber: [concat!("Über ", $n), concat!("À propos de ", $n), concat!("Informazioni su ", $n), concat!("About ", $n)], grundlage: $g } } }
pub const APPS: &[App] = &[
    app!("suissetux", "SuisseTux", "suissetux-release", ["Freies Linux-System mit eigenem Desktop", "Système Linux libre avec son propre bureau", "Sistema Linux libero con un proprio desktop", "Free Linux system with its own desktop"],
        Some(["Beruht auf freier Software vieler Projekte, darunter KDE, Qt, der Linux-Kernel und Pakete von Debian.", "Repose sur les logiciels libres de nombreux projets, dont KDE, Qt, le noyau Linux et des paquets de Debian.", "Si basa sul software libero di molti progetti, tra cui KDE, Qt, il kernel Linux e pacchetti di Debian.", "Builds on free software from many projects, including KDE, Qt, the Linux kernel and packages from Debian."])),
    app!("suicalc", "Sui-Calc", "suissetux-rechner", ["Taschenrechner, Umrechner und Kurven", "Calculatrice, convertisseur et courbes", "Calcolatrice, convertitore e grafici", "Calculator, converter and graphs"],
        Some(["Das Verhalten der Tasten folgt dem quelloffenen Rechner von Microsoft (MIT-Lizenz). Microsoft hat mit Sui-Calc nichts zu tun.", "Le comportement des touches suit la calculatrice open source de Microsoft (licence MIT). Microsoft n’a aucun lien avec Sui-Calc.", "Il comportamento dei tasti segue la calcolatrice open source di Microsoft (licenza MIT). Microsoft non ha alcun legame con Sui-Calc.", "The keys behave like Microsoft’s open source calculator (MIT licence). Microsoft has no connection to Sui-Calc."])),
    app!("suisysteminfo", "Sui-Systeminfo", "suissetux-systeminfo", ["Hardware, Messwerte und laufende Programme", "Matériel, mesures et programmes en cours", "Hardware, misurazioni e programmi in esecuzione", "Hardware, readings and running programs"], None),
    app!("suisoftware", "Sui-Software", "suissetux-software", ["Programme finden, installieren und aktualisieren", "Trouver, installer et mettre à jour des programmes", "Trovare, installare e aggiornare programmi", "Find, install and update programs"], None),
    app!("suieinstellungen", "Einstellungen", "suissetux-einstellungen", ["Alle Einstellungen von SuisseTux", "Tous les réglages de SuisseTux", "Tutte le impostazioni di SuisseTux", "All settings of SuisseTux"], None),
    app!("suicalendar", "SuiCalendar", "suicalendar", ["Kalender und Aufgaben", "Calendrier et tâches", "Calendario e attività", "Calendar and tasks"], None),
    app!("suiscanner", "Sui-Scanner", "suissetux-scanner", ["Scannen, bearbeiten und als PDF speichern", "Numériser, modifier et enregistrer en PDF", "Scansionare, modificare e salvare in PDF", "Scan, edit and save as PDF"],
        Some(["Beruht auf NAPS2 von Ben Olden-Cooligan und Mitwirkenden, ist aber nicht das Original.", "Repose sur NAPS2 de Ben Olden-Cooligan et contributeurs, mais n’est pas l’original.", "Si basa su NAPS2 di Ben Olden-Cooligan e collaboratori, ma non è l’originale.", "Based on NAPS2 by Ben Olden-Cooligan and contributors, but not the original."])),
    App { kennung: "suissetux-netzlaufwerk", name: NETZ[0], symbol: "suissetux-netzlaufwerk", paket: "suissetux-dialoge", zweck: ["Freigegebene Ordner anderer Computer öffnen", "Ouvrir les dossiers partagés d’autres ordinateurs", "Aprire le cartelle condivise di altri computer", "Open shared folders on other computers"],
        ueber: ["Über „Netzlaufwerk verbinden“", "À propos de « Connecter un lecteur réseau »", "Informazioni su «Connetti unità di rete»", "About “Connect network drive”"], grundlage: None },
    App { kennung: "suissetux-willkommen", name: WILLKOMMEN[0], symbol: "suissetux-willkommen", paket: "suissetux-willkommen", zweck: ["Erste Schritte und das Wichtigste auf einen Blick", "Premiers pas et l’essentiel en un coup d’œil", "Primi passi e l’essenziale a colpo d’occhio", "First steps and the essentials at a glance"],
        ueber: ["Über SuisseTux-Willkommen", "À propos de « Bienvenue dans SuisseTux »", "Informazioni su «Benvenuti in SuisseTux»", "About “Welcome to SuisseTux”"], grundlage: None },
];
const NETZ: [&str; 4] = ["Netzlaufwerk verbinden", "Connecter un lecteur réseau", "Connetti unità di rete", "Connect network drive"];
const WILLKOMMEN: [&str; 4] = ["SuisseTux-Willkommen", "Bienvenue dans SuisseTux", "Benvenuti in SuisseTux", "Welcome to SuisseTux"];
impl App { /// Diese heissen in jeder Sprache anders, alle übrigen überall gleich
    pub fn name(&self, sprache: &str) -> &'static str { match self.kennung { "suieinstellungen" => ["Einstellungen", "Réglages", "Impostazioni", "Settings"][welche(sprache)], "suissetux-netzlaufwerk" => NETZ[welche(sprache)], "suissetux-willkommen" => WILLKOMMEN[welche(sprache)], _ => self.name } }
    pub fn ueber(&self, sprache: &str) -> &'static str { self.ueber[welche(sprache)] } pub fn zweck(&self, sprache: &str) -> &'static str { self.zweck[welche(sprache)] } pub fn grundlage(&self, sprache: &str) -> Option<&'static str> { self.grundlage.map(|g| g[welche(sprache)]) } }
pub fn finden(kennung: &str) -> Option<&'static App> { APPS.iter().find(|a| a.kennung == kennung) }
/// Beschriftung des Menüpunkts „Über …“ in dieser Sprache
pub fn ueber(kennung: &str, sprache: &str) -> &'static str { finden(kennung).map_or("", |a| a.ueber(sprache)) }
/// Öffnet das gemeinsame Fenster „Über …“. Es läuft als eigenes Programm weiter, auch wenn das aufrufende zugeht.
pub fn zeigen(kennung: &'static str) {
    use std::process::{Command, Stdio};
    match Command::new("/usr/bin/suidialog").args(["ueber", kennung]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { Ok(mut k) => { std::thread::spawn(move || k.wait()); } Err(e) => eprintln!("suidialog: {e}") }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn alle_sprachen_gleich_aufgebaut() {
        let de = hinweise("de_CH.UTF-8"); assert_eq!(de.len(), 8); assert_eq!(titel("de"), "Hinweise zur Nutzung und Haftung"); assert_eq!(titel("pt_BR"), titel("en"));
        for s in SPRACHEN { let v = hinweise(s); assert_eq!(v.len(), de.len(), "{s}"); for (a, b) in v.iter().zip(&de) { assert!(!a.titel.is_empty() && !a.titel.starts_with('#'), "{s}"); assert_eq!(a.text.lines().count(), b.text.lines().count(), "{s}: {}", a.titel); assert_eq!(a.text.matches('•').count(), b.text.matches('•').count(), "{s}: {}", a.titel) } }
    }
    #[test] fn das_noetige_steht_drin() {
        for s in SPRACHEN { let v = hinweise(s); let alles: String = v.iter().map(|a| a.text).collect(); for w in ["NVIDIA", "GNU General Public License", "github.com/suissetux/suissetux", "Debian"] { assert!(alles.contains(w), "{s}: {w}") } assert!(!alles.contains('ß'), "{s}") }
        let de: String = hinweise("de").iter().map(|a| a.text).collect(); for w in ["Hobby-Projekt", "auf eigene Gefahr", "Soweit es das Gesetz erlaubt", "keine schädliche Absicht", "Datenschutz", "Sichern Sie Ihre Daten"] { assert!(de.contains(w), "{w}") }
        let z = include_str!("../texte/LIZENZ-ZUSATZ.md"); assert!(z.matches(VERMERK).count() >= 4 && VERMERK.ends_with(QUELLE)); assert_eq!(fassung().len(), 16);
    }
    #[test] fn programme() { for a in APPS { assert!(finden(a.kennung).is_some_and(|b| b.name == a.name)); assert!(a.zweck.iter().chain(&a.ueber).chain(a.grundlage.iter().flatten()).all(|t| !t.is_empty() && !t.contains('ß'))) } assert!(finden("gibt-es-nicht").is_none() && ueber("suicalc", "fr_CH") == "À propos de Sui-Calc" && ueber("suieinstellungen", "de") == "Über Einstellungen") }
}
