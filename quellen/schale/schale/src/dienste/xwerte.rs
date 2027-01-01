// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Richtige Grösse für Programme, die noch über X11 laufen (viele Flatpaks, z. B. Krita). KWin lässt sie selbst in voller Auflösung zeichnen
//! und sagt ihnen über `Xft.dpi` und XSettings, wie gross. Unter Plasma setzen das kcm_fonts und kde-gtk-config; hier stehen dieselben Werte.
use kern::ini;
use std::{path::Path, time::Duration};

#[derive(Clone, Debug, PartialEq)]
struct Werte { skala: f64, text: f64, dunkel: bool, symbole: &'static str, tempo: f32, /** Schriftart und Grösse in Punkt für GTK-Programme */ schrift: String, /** Mauszeiger und seine Grösse aus den Einstellungen */ zeiger: (String, u32) }
fn werte(kwinrc: &str, maus: &[String], e: &kern::einstellungen::Einstellungen) -> Werte {
    let skala = ini::lesen(kwinrc, "Xwayland", "Scale").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(1.0, 4.0); Werte { skala, text: e.text() as f64, dunkel: e.dunkel(), symbole: e.symbolwahl().thema(), tempo: e.tempo().faktor(), schrift: schrift(&e.schriften.programme), zeiger: zeiger(maus) }
}
/// „Figtree 10“; die Textgrösse steckt schon in der Schriftauflösung. Ohne Zeichen, die aus der Zeile ausbrechen könnten
fn schrift(s: &kern::einstellungen::Schrift) -> String { let a: String = s.art.chars().filter(|c| !c.is_control() && !matches!(c, '"' | '\\')).collect(); let a = a.trim(); format!("{} {}", if a.is_empty() { "Figtree" } else { a }, (10.0 * s.faktor()).round() as u32) }
/// Gewählter Mauszeiger: zuerst die Datei des Benutzers, dann die des Systems. Nur ein schlichter Name, er steht nachher in fremden Einstellungsdateien.
fn zeiger(dateien: &[String]) -> (String, u32) {
    let w = |k: &str| dateien.iter().find_map(|d| ini::lesen(d, "Mouse", k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()));
    (w("cursorTheme").filter(|n| n.len() < 100 && !n.starts_with('.') && n.chars().all(|c| c.is_alphanumeric() || "._- ".contains(c))).unwrap_or_else(|| "suissetux-zeiger".into()), w("cursorSize").and_then(|v| v.parse().ok()).unwrap_or(24).clamp(16, 128))
}
impl Werte {
    /// Wie `krdb.cpp` und `fontinit.cpp` von Plasma: 96 dpi mal Skalierung
    fn xrdb(&self) -> String { format!("Xft.dpi: {}\nXft.antialias: 1\nXft.hinting: 1\nXft.hintstyle: hintslight\nXft.rgba: none\nXcursor.theme: {}\nXcursor.size: {}\n", (96.0 * self.skala) as i32, self.zeiger.0, (self.zeiger.1 as f64 * self.skala) as i32) }
    /// Wie `gtkconfig.cpp` von kde-gtk-config: ganze Skalierung für Fenster, der Rest steckt in der Schriftauflösung
    fn xsettings(&self) -> String {
        let ganz = self.skala as i32; let dpi = (96.0 * 1024.0 * self.skala * self.text / ganz as f64) as i32;
        format!("# Schreibt der Desktop, eigene Änderungen gehen verloren\nGdk/WindowScalingFactor {ganz}\nGdk/UnscaledDPI {dpi}\nGtk/CursorThemeName \"{}\"\nGtk/CursorThemeSize {}\nGtk/FontName \"{}\"\nNet/IconThemeName \"{}\"\nNet/SoundThemeName \"suissetux\"\nNet/ThemeName \"SuisseTux\"\nGtk/ApplicationPreferDarkTheme {}\nGtk/EnableAnimations {}\n", self.zeiger.0, (self.zeiger.1 as f64 * self.skala) as i32, self.schrift, self.symbole, self.dunkel as i32, (self.tempo > 0.0) as i32)
    }
}
/// Schreibt die Werte und lässt den Dienst sie anwenden (`xrdb` und `xsettingsd`)
fn anwenden(w: &Werte) {
    let o = kern::konfig_ordner().join("xsettingsd"); let _ = std::fs::create_dir_all(&o);
    for (n, neu) in [("xrdb.conf", w.xrdb()), ("xsettingsd.conf", w.xsettings())] { let p = o.join(n); if std::fs::read_to_string(&p).ok().as_deref() != Some(&neu) && let Err(e) = kern::sicher_schreiben(&p, &neu) { eprintln!("{}: {e}", p.display()) } }
    match std::process::Command::new("systemctl").args(["--user", "--no-block", "reload-or-restart", "suissetux-xsettings.service"]).stdin(std::process::Stdio::null()).status() { Ok(s) if s.success() => {} r => eprintln!("XSettings: {r:?}") }
}
/// Setzt die Werte beim Start und sobald KWin eine andere Skalierung einträgt oder sich die Einstellungen ändern
pub fn laufen() {
    use notify::{RecursiveMode, Watcher}; let o = kern::konfig_ordner(); let d = kern::einstellungen::Einstellungen::datei(); let lesen = || werte(&std::fs::read_to_string(o.join("kwinrc")).unwrap_or_default(), &[o.join("kcminputrc"), "/etc/xdg/kcminputrc".into()].map(|p| std::fs::read_to_string(p).unwrap_or_default()), &kern::einstellungen::Einstellungen::laden());
    let (tx, rx) = std::sync::mpsc::channel(); let mut w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access() && e.paths.iter().any(|p| matches!(p.file_name().and_then(|n| n.to_str()), Some("kwinrc" | "kcminputrc" | "desktop.toml")))) { let _ = tx.send(()); }).ok();
    if let Some(w) = &mut w { for o in [Some(o.as_path()), d.parent()].into_iter().flatten().map(Path::to_path_buf) { let _ = std::fs::create_dir_all(&o); let _ = w.watch(&o, RecursiveMode::NonRecursive); } }
    let mut alt = lesen(); anwenden(&alt); while rx.recv().is_ok() { while rx.recv_timeout(Duration::from_millis(300)).is_ok() {} let neu = lesen(); if neu != alt { anwenden(&neu); alt = neu } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wie_plasma() {
        let e = kern::einstellungen::Einstellungen::default(); let w = werte("[Xwayland]\nScale=2\n", &[], &e); assert!(w.xrdb().starts_with("Xft.dpi: 192\n")); let x = w.xsettings(); assert!(x.contains("Gdk/WindowScalingFactor 2\nGdk/UnscaledDPI 98304\n"), "{x}");
        let w = werte("[Xwayland]\nScale=1.5\n", &[], &e); assert!(w.xrdb().starts_with("Xft.dpi: 144\n") && w.xsettings().contains("Gdk/WindowScalingFactor 1\nGdk/UnscaledDPI 147456\n")); assert!(w.xsettings().contains("Gtk/FontName \"Figtree 10\"\n"));
        let mut f = e.clone(); (f.schriften.programme.art, f.schriften.programme.groesse) = ("Noto \"Serif\n".into(), 120); assert!(werte("", &[], &f).xsettings().contains("Gtk/FontName \"Noto Serif 12\"\n")); assert!(x.contains("Net/IconThemeName \"suissetux\"\n")); f.design = "smaragd".into(); assert!(werte("", &[], &f).xsettings().contains("Net/IconThemeName \"suissetux-smaragd\"\n")); assert_eq!(werte("", &[], &e).skala, 1.0); assert_eq!(werte("[Xwayland]\nScale=nan\n", &[], &e).skala, 1.0);
    }
    #[test] fn zeiger_wie_eingestellt() {
        let e = kern::einstellungen::Einstellungen::default(); let d = |s: &str| s.to_string(); let ab_werk = d("[Mouse]\ncursorTheme=suissetux-zeiger\ncursorSize=24\n");
        let w = werte("[Xwayland]\nScale=2\n", &[d("[Mouse]\ncursorTheme=suissetux-zeiger-blau\n"), ab_werk.clone()], &e); assert!(w.xrdb().ends_with("Xcursor.theme: suissetux-zeiger-blau\nXcursor.size: 48\n")); assert!(w.xsettings().contains("Gtk/CursorThemeName \"suissetux-zeiger-blau\"\nGtk/CursorThemeSize 48\n"));
        assert_eq!(zeiger(&[d(""), ab_werk.clone()]), (d("suissetux-zeiger"), 24)); assert_eq!(zeiger(&[d("[Mouse]\ncursorTheme=a\"b\ncursorSize=9999\n"), ab_werk]), (d("suissetux-zeiger"), 128)); assert_eq!(zeiger(&[]).0, "suissetux-zeiger");
    }
}
