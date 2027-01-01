// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Konsole folgt Hell und Dunkel: zwei Profile, die sich nur in den Farben unterscheiden. Wer ein eigenes Profil oder eigene Farben gewählt hat, behält sie.
use kern::ini;
use std::{path::Path, time::Duration};
use zbus::Connection;

pub struct Profil { datei: &'static str, name: &'static str, farben: &'static str }
const DUNKEL: Profil = Profil { datei: "SuisseTux.profile", name: "SuisseTux", farben: "Breeze" };
const HELL: Profil = Profil { datei: "SuisseTuxLight.profile", name: "SuisseTux Light", farben: "SuisseTuxLight" };
/// Zuerst das gewünschte, dann das andere
fn paar(dunkel: bool) -> (&'static Profil, &'static Profil) { if dunkel { (&DUNKEL, &HELL) } else { (&HELL, &DUNKEL) } }
/// Eigene Fassung eines unserer Profile, etwa mit anderer Schrift: Sie gilt danach auch im anderen. `None`: Es sind eigene Farben gewählt, dann bleibt alles, wie es ist
fn uebertragen(quelle: &str, von: &Profil, zu: &Profil) -> Option<String> {
    if ini::lesen(quelle, "Appearance", "ColorScheme").is_some_and(|f| !f.is_empty() && f != von.farben) { return None }
    Some(ini::setzen(&ini::setzen(quelle, "Appearance", "ColorScheme", zu.farben), "General", "Name", zu.name))
}
/// Schreibt das Standardprofil für neue Fenster. Liefert, ob unsere Profile gelten und offene Fenster mitziehen sollen
pub fn anwenden(dunkel: bool) -> bool { wechseln(&kern::konfig_ordner().join("konsolerc"), &kern::heim_ordner().join(".local/share/konsole"), dunkel) }
fn wechseln(rc: &Path, eigene: &Path, dunkel: bool) -> bool {
    let lesen = |p: &Path| match std::fs::read_to_string(p) { Ok(t) => Some(t), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()), Err(_) => None };
    let (zu, von) = paar(dunkel); let Some(alt) = lesen(rc) else { return false };
    // Ohne Angabe gilt das helle aus /etc/xdg
    let jetzt = ini::lesen(&alt, "Desktop Entry", "DefaultProfile").filter(|n| !n.is_empty()).unwrap_or(HELL.datei);
    if jetzt == zu.datei { return lesen(&eigene.join(zu.datei)).is_some_and(|t| uebertragen(&t, zu, von).is_some()) } if jetzt != von.datei { return false }
    let Some(quelle) = lesen(&eigene.join(von.datei)) else { return false }; let Some(neu) = uebertragen(&quelle, von, zu) else { return false };
    if !quelle.is_empty() && let Err(e) = kern::sicher_schreiben(&eigene.join(zu.datei), &neu) { eprintln!("Profil der Konsole: {e}"); return false }
    if let Err(e) = kern::sicher_schreiben(rc, &ini::setzen(&alt, "Desktop Entry", "DefaultProfile", zu.datei)) { eprintln!("konsolerc: {e}"); return false } true
}
/// Namen der Knoten unter einem Pfad: `<node name="3"/>`
fn knoten(xml: &str) -> Vec<&str> { xml.split("<node name=\"").skip(1).filter_map(|t| t.split('"').next()).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).take(200).collect() }
/// Offene Fenster, auch das Terminal in Dolphin und Kate. Nur wo unser anderes Profil läuft; was nicht antwortet, wechselt beim nächsten Öffnen
pub async fn offene(c: &Connection, dunkel: bool) {
    let Ok(d) = zbus::fdo::DBusProxy::new(c).await else { return }; let Ok(namen) = d.list_names().await else { return };
    for n in namen.iter().map(|n| n.as_str()).filter(|n| ["org.kde.konsole-", "org.kde.dolphin-", "org.kde.kate-"].iter().any(|a| n.starts_with(a))) { let _ = tokio::time::timeout(Duration::from_secs(3), programm(c, n, dunkel)).await; }
}
async fn programm(c: &Connection, ziel: &str, dunkel: bool) {
    let (zu, von) = paar(dunkel);
    for (ort, art, lesen, setzen) in [("/Windows", "org.kde.konsole.Window", "defaultProfile", "setDefaultProfile"), ("/Sessions", "org.kde.konsole.Session", "profile", "setProfile")] {
        let Ok(a) = c.call_method(Some(ziel), ort, Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).await else { continue }; let Ok(xml) = a.body().deserialize::<String>() else { continue };
        for k in knoten(&xml) {
            let p = format!("{ort}/{k}"); let Ok(a) = c.call_method(Some(ziel), p.as_str(), Some(art), lesen, &()).await else { continue };
            // `setProfile` meldet einen Fehler, weil die Konsole über D-Bus keine Umgebungswerte annimmt. Die Farben wechseln trotzdem, mehr wollen wir nicht
            if a.body().deserialize::<String>().is_ok_and(|n| n == von.name) { let _ = c.call_method(Some(ziel), p.as_str(), Some(art), setzen, &(zu.name,)).await; }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn standardprofil() {
        let o = std::env::temp_dir().join(format!("suissetux-konsole-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let (rc, eigene) = (o.join("konsolerc"), o.join("konsole")); std::fs::create_dir_all(&eigene).unwrap();
        let gilt = || std::fs::read_to_string(&rc).ok().and_then(|t| ini::lesen(&t, "Desktop Entry", "DefaultProfile").map(String::from));
        // Hell ist ab Werk richtig: nichts schreiben
        assert!(wechseln(&rc, &eigene, false) && !rc.exists()); assert!(wechseln(&rc, &eigene, true)); assert_eq!(gilt().as_deref(), Some("SuisseTux.profile")); assert!(!eigene.join("SuisseTux.profile").exists());
        // Eigene Schrift zieht mit, in beide Richtungen
        std::fs::write(eigene.join("SuisseTux.profile"), "[Appearance]\nFont=Hack,12\n\n[General]\nName=SuisseTux\nParent=FALLBACK/\n").unwrap(); assert!(wechseln(&rc, &eigene, false)); assert_eq!(gilt().as_deref(), Some("SuisseTuxLight.profile"));
        let t = std::fs::read_to_string(eigene.join("SuisseTuxLight.profile")).unwrap(); let w = |g, k| ini::lesen(&t, g, k); assert_eq!((w("Appearance", "Font"), w("Appearance", "ColorScheme"), w("General", "Name")), (Some("Hack,12"), Some("SuisseTuxLight"), Some("SuisseTux Light")));
        // Eigene Farben und eigene Profile bleiben
        std::fs::write(eigene.join("SuisseTuxLight.profile"), "[Appearance]\nColorScheme=Solarized\n").unwrap(); assert!(!wechseln(&rc, &eigene, true)); assert_eq!(gilt().as_deref(), Some("SuisseTuxLight.profile")); assert!(!wechseln(&rc, &eigene, false));
        std::fs::write(&rc, "[Desktop Entry]\nDefaultProfile=Meins.profile\n").unwrap(); assert!(!wechseln(&rc, &eigene, true) && !wechseln(&rc, &eigene, false)); assert_eq!(gilt().as_deref(), Some("Meins.profile")); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn knoten_lesen() { assert_eq!(knoten("<node>\n<interface name=\"x\"/>\n<node name=\"1\"/>\n<node name=\"12\"/>\n<node name=\"a/b\"/></node>"), ["1", "12"]) }
    /// Was wir hier nennen, muss so ausgeliefert werden; jede Schriftfarbe ist auf dem hellen Grund gut lesbar
    #[test] fn ausgeliefert() {
        let o = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../desktop/terminal"); let l = |n: &str| std::fs::read_to_string(o.join(n)).unwrap();
        for p in [&HELL, &DUNKEL] { let t = l(p.datei); assert_eq!((ini::lesen(&t, "General", "Name"), ini::lesen(&t, "Appearance", "ColorScheme")), (Some(p.name), Some(p.farben))) } assert_eq!(ini::lesen(&l("konsolerc"), "Desktop Entry", "DefaultProfile"), Some(HELL.datei));
        let t = l("SuisseTuxLight.colorscheme"); let hell = |g: &str| { let v: Vec<f64> = ini::lesen(&t, g, "Color").unwrap_or_else(|| panic!("{g}")).split(',').map(|z| { let x = z.parse::<f64>().unwrap() / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }).collect(); 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2] };
        let grund = hell("Background"); for g in std::iter::once("Foreground".to_string()).chain((0..8).flat_map(|i| [format!("Color{i}"), format!("Color{i}Intense")])) { let k = (grund + 0.05) / (hell(&g) + 0.05); assert!(k >= 4.5, "{g}: {k:.2}") }
    }
}
