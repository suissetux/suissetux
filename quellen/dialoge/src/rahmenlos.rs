// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Fenster ohne Rahmen“ und „Vollbild“: Ab KWin 6.8 fragt KWin dafür `kwin_dialog_helper` (`--wid --timestamp --message noborder|fullscreen`), wenn man es über das
//! Fenstermenü eingeschaltet hat. Rückgabe 2 heisst: rückgängig machen. Nur die abgeschlossene Fassung unter /opt ruft uns auf, das KWin von Debian hat dieses Programm nicht.
use crate::{dialog::{Dialog, Teil, Wahl}, texte::{t, tf}};
use kern::ini;
/// Hier merkt sich KWin „nicht mehr zeigen“, für beide Meldungen gemeinsam
const MERKEN: (&str, &str, &str) = ("kwin_dialogsrc", "Notification Messages", "altf3warning");
#[derive(Debug, PartialEq)] struct Auftrag { fenster: String, vollbild: bool }
fn lesen(a: &[String]) -> Option<Auftrag> {
    let nach = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    Some(Auftrag { vollbild: match nach("--message")?.as_str() { "fullscreen" => true, "noborder" => false, _ => return None }, fenster: nach("--wid").filter(|w| !w.is_empty())? })
}
/// Erstes Kürzel aus `aktuell,vorgabe,name`; mehrere trennt KDE mit einem Tabulator (`\t`)
fn kuerzel(datei: &str, name: &str) -> Option<String> { let w = ini::lesen(datei, "kwin", name)?; let k = w.split(',').next()?.split("\\t").next()?.split('\t').next()?.trim(); (!k.is_empty() && k != "none").then(|| k.replace("Meta", "Windows")) }
fn merken(p: &std::path::Path) -> std::io::Result<()> { let alt = std::fs::read_to_string(p).unwrap_or_default(); let neu = p.with_extension("neu"); std::fs::write(&neu, ini::setzen(&alt, MERKEN.1, MERKEN.2, "true"))?; std::fs::rename(neu, p) }
fn dialog(a: &Auftrag, kuerzel: &str) -> Dialog {
    let (titel, satz) = if a.vollbild { (t("Fenster im Vollbild"), tf("Zurück kommen Sie mit {}.", kuerzel)) } else { (t("Fenster ohne Rahmen"), tf("Den Rahmen holen Sie mit {} über das Fenstermenü zurück.", kuerzel)) };
    Dialog { titel: titel.into(), symbol: "dialog-information".into(), text: satz, vorgabe: Wahl::Ok, eltern: a.fenster.clone(), teile: vec![Teil::Haken { id: "nie".into(), text: t("Nicht mehr zeigen").into(), an: false }], ..Default::default() }.knopf(Wahl::Ok, t("Verstanden")).knopf(Wahl::Nein, t("Rückgängig"))
}
/// Im Zweifel gilt die Wahl des Benutzers: Nur der Knopf macht sie rückgängig
pub fn fragen(argumente: &[std::ffi::OsString]) -> i32 {
    let worte: Vec<String> = argumente.iter().map(|a| a.to_string_lossy().into_owned()).collect(); let Some(a) = lesen(&worte) else { return 1 }; if !crate::kann_zeigen() { return 0 }
    let datei = std::fs::read_to_string(kern::konfig_ordner().join("kglobalshortcutsrc")).unwrap_or_default(); let menue = || kuerzel(&datei, "Window Operations Menu").unwrap_or_else(|| "Alt+F3".into()); let k = if a.vollbild { kuerzel(&datei, "Window Fullscreen").unwrap_or_else(menue) } else { menue() };
    match dialog(&a, &k).zeigen(None) {
        Ok(d) if d.wahl == Some(Wahl::Nein) => 2,
        Ok(d) => { if d.teile.iter().any(|t| matches!(t, Teil::Haken { an: true, .. })) && let Err(e) = merken(&kern::konfig_ordner().join(MERKEN.0)) { eprintln!("suidialog: {}: {e}", MERKEN.0) } 0 }
        Err(e) => { eprintln!("suidialog: {e}"); 0 }
    }
}
#[cfg(test)]
pub mod tests { use super::*;
    pub fn beispiel(vollbild: bool) -> Dialog { dialog(&Auftrag { fenster: String::new(), vollbild }, "Alt+F3") }
    #[test] fn aufruf() {
        let a = |v: &[&str]| lesen(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["-platform", "wayland", "--wid", "abc", "--timestamp", "", "--message", "noborder"]), Some(Auftrag { fenster: "abc".into(), vollbild: false })); assert!(a(&["-platform", "xcb", "--wid", "7", "--timestamp", "5", "--message", "fullscreen"]).unwrap().vollbild);
        for v in [&["--version"][..], &["--wid", "", "--message", "noborder"], &["--wid", "a", "--message", "x"], &["--message"], &[]] { assert_eq!(a(v), None, "{v:?}") }
        let d = "[kwin]\nWindow Operations Menu=Meta+F3\\tAlt+F3,Alt+F3,Fenstermenü\nWindow Fullscreen=none,,Vollbild\n"; assert_eq!(kuerzel(d, "Window Operations Menu").as_deref(), Some("Windows+F3")); assert_eq!(kuerzel(d, "Window Fullscreen"), None); assert!(beispiel(true).text.contains("Alt+F3"));
    }
}
