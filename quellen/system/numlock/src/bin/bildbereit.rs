// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! bildbereit: Gibt es eine Grafikkarte mit Treiber? Fragt systemd vor dem Anmeldebildschirm.
//!
//! Debians Kernel bringt ohne den Treiber der Karte nur einen einfachen Bildspeicher mit, und darauf läuft kein Wayland. Mit `nomodeset` oder einer ganz neuen Karte
//! bliebe der Bildschirm nach dem Startbild schwarz. Dann lässt systemd den Anmeldebildschirm weg, und es erscheint die Textanmeldung mit einer Erklärung.
//! Aufruf: `bildbereit` (Erfolg = Karte da, Anmeldebildschirm starten) und `bildbereit --fehlt` (Erfolg = keine Karte; legt die Erklärung für die Textanmeldung ab).
//! Kommt die Karte erst später (langsamer Treiber), holt `bildbereit --spaet` den Anmeldebildschirm nach (Erfolg = er war weggelassen, und jetzt ist sie da).
//! Wichtigste Regel: Im Zweifel startet der Anmeldebildschirm. Nur wenn sicher keine Karte da ist, entfällt er.
//! SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io::ErrorKind, path::Path, process::ExitCode, thread::sleep, time::{Duration, Instant}};

const KARTEN: &str = "/sys/class/drm"; const MELDUNG: &str = "/run/issue.d/50-suissetux.issue"; /// Liegt da, solange der Anmeldebildschirm weggelassen ist
const WEG: &str = "/run/suissetux-ohnebild";
/// So lange darf ein Treiber brauchen, bis seine Karte erscheint
const GEDULD: Duration = Duration::from_secs(8);

/// `Some(true)`: Karte da, `Some(false)`: sicher keine, `None`: nicht lesbar
fn karte(ordner: &Path) -> Option<bool> {
    match fs::read_dir(ordner) {
        Ok(v) => Some(v.flatten().any(|e| e.file_name().to_string_lossy().strip_prefix("card").is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())))),
        Err(f) if f.kind() == ErrorKind::NotFound => Some(false), Err(_) => None,
    }
}
fn ohne_treiber(zeile: &str) -> bool { zeile.split_ascii_whitespace().any(|a| a == "nomodeset") }
/// Wartet auf die Karte; mit `nomodeset` kommt sicher keine
fn bereit(ordner: &Path, zeile: &str, geduld: Duration) -> bool {
    let b = Instant::now(); loop { if karte(ordner) != Some(false) { return true } if ohne_treiber(zeile) || b.elapsed() >= geduld { return false } sleep(Duration::from_millis(100)) }
}
/// Sprache aus /etc/default/locale oder /etc/locale.conf
fn sprache(texte: &[String]) -> usize {
    let s = texte.iter().flat_map(|t| t.lines()).find_map(|z| z.trim().strip_prefix("LANG=")).unwrap_or("de").trim_matches('"'); ["de", "fr", "it"].iter().position(|k| s.starts_with(k)).unwrap_or(3)
}
/// Rückwärtsstriche stehen in dieser Datei für Sonderwerte von agetty und kommen darum nicht vor
fn erklaerung(s: usize, nomodeset: bool) -> String {
    let titel = ["Kein Treiber für die Grafikkarte aktiv. Darum erscheint hier die Textanmeldung.", "Aucun pilote graphique actif. C’est pourquoi la connexion en mode texte s’affiche ici.", "Nessun driver grafico attivo. Per questo appare qui l’accesso in modalità testo.", "No graphics driver is active, so the text login appears here."][s];
    let weg = if nomodeset { ["Der PC wurde mit „nomodeset“ gestartet. Starten Sie ihn ohne diesen Zusatz neu: systemctl reboot", "Le PC a été démarré avec « nomodeset ». Redémarrez-le sans cette option : systemctl reboot", "Il PC è stato avviato con «nomodeset». Lo riavvii senza questa opzione: systemctl reboot", "The PC was started with “nomodeset”. Restart it without this option: systemctl reboot"][s] }
        else { ["Melden Sie sich an und holen Sie Updates: sudo apt update && sudo apt full-upgrade\nHilft das nicht, wählen Sie im Bootmenü den älteren Kernel oder einen früheren Stand.", "Connectez-vous et installez les mises à jour : sudo apt update && sudo apt full-upgrade\nSi cela ne suffit pas, choisissez dans le menu de démarrage l’ancien noyau ou un état antérieur.", "Acceda e installi gli aggiornamenti: sudo apt update && sudo apt full-upgrade\nSe non basta, scelga nel menu di avvio il kernel precedente o uno stato precedente.", "Log in and install the updates: sudo apt update && sudo apt full-upgrade\nIf that does not help, choose the older kernel or an earlier state in the boot menu."][s] };
    format!("\n{titel}\n{weg}\n\n")
}
fn main() -> ExitCode {
    let zeile = fs::read_to_string("/proc/cmdline").unwrap_or_default(); let art = std::env::args().nth(1).unwrap_or_default();
    if art == "--spaet" { return if Path::new(WEG).exists() && karte(Path::new(KARTEN)) == Some(true) { ExitCode::SUCCESS } else { ExitCode::FAILURE } }
    let da = bereit(Path::new(KARTEN), &zeile, if art == "--fehlt" { Duration::ZERO } else { GEDULD });
    if art != "--fehlt" { if da { let _ = fs::remove_file(WEG); let _ = fs::remove_file(MELDUNG); return ExitCode::SUCCESS } if let Err(f) = fs::write(WEG, "") { eprintln!("{WEG}: {f}") } return ExitCode::FAILURE }
    if da { return ExitCode::FAILURE }
    let s = sprache(&["/etc/default/locale", "/etc/locale.conf"].map(|p| fs::read_to_string(p).unwrap_or_default()));
    if let Err(f) = fs::create_dir_all("/run/issue.d").and_then(|()| fs::write(MELDUNG, erklaerung(s, ohne_treiber(&zeile)))) { eprintln!("{MELDUNG}: {f}") }
    ExitCode::SUCCESS
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ordner(n: &str, e: &[&str]) -> std::path::PathBuf { let o = std::env::temp_dir().join(format!("sx-bild-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(&o).unwrap(); for x in e { fs::write(o.join(x), "").unwrap() } o }
    #[test] fn karten() {
        let (voll, leer) = (ordner("voll", &["card1", "card1-DP-1", "renderD128", "version"]), ordner("leer", &["version", "renderD128", "cardfremd"]));
        assert_eq!([karte(&voll), karte(&leer), karte(Path::new("/gibt/es/nicht"))], [Some(true), Some(false), Some(false)]);
        // Nicht lesbar: lieber starten als aussperren
        let datei = voll.join("version"); assert_eq!(karte(&datei), None); assert!(bereit(&datei, "nomodeset", Duration::ZERO));
        assert!(bereit(&voll, "nomodeset", Duration::ZERO)); let b = Instant::now(); assert!(!bereit(&leer, "quiet nomodeset", GEDULD) && b.elapsed() < Duration::from_secs(1)); assert!(!bereit(&leer, "quiet", Duration::from_millis(150)) && b.elapsed() >= Duration::from_millis(150));
        for o in [voll, leer] { fs::remove_dir_all(o).unwrap() }
    }
    #[test] fn texte() {
        let s = |t: &str| sprache(&[String::new(), t.to_string()]); assert_eq!([s("LANG=de_CH.UTF-8"), s("LC_TIME=it_CH\nLANG=\"fr_CH.UTF-8\"\n"), s("LANG=it_IT.UTF-8"), s("LANG=en_US.UTF-8"), s("LANG=C"), s("")], [0, 1, 2, 3, 3, 0]);
        for s in 0..4 { for n in [false, true] { let t = erklaerung(s, n); assert!(!t.contains('\\') && !t.contains('ß') && t.contains("systemctl reboot") == n && t.lines().all(|z| z.chars().count() <= 100), "{t}") } }
    }
}
