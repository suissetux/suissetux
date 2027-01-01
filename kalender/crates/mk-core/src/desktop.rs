// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen des SuisseTux-Desktops (`~/.config/suissetux/desktop.toml`), nur lesend.

use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub struct Desktop {
    /// Der Desktop ist SuisseTux; dort bewegt der Fensterverwalter die Übersicht (Effekt `suissetux-karten`)
    pub da: bool,
    /// Dunkles Aussehen; `None`, wenn der Desktop nichts vorgibt
    pub dunkel: Option<bool>,
    pub animationen: bool,
    /// Dauer der Bewegungen gegenüber „Normal“ (Aus 0, sehr schnell 0.25, schnell 0.5, vollständig 1.5)
    pub tempo: f32,
    /// Textgrösse des ganzen Desktops, 1.0 = 100 %
    pub text: f32,
    /// Kennung des gewählten Designs (`designs::ALLE`)
    pub design: &'static str,
    /// Kennung des Symbolsatzes, leer = Standard. Die Bilder gehören zum Crate `symbole`
    pub symbolsatz: String,
    /// Aussehen „Glas“ ist eingeschaltet
    pub glas: bool,
    /// Luft unter der schwebenden Taskleiste in Punkten des Bildschirms, 0 = sie schwebt nicht
    pub luft: u32,
    /// So weit hält die schwebende Taskleiste vom seitlichen Rand Abstand, 0 = sie schwebt nicht
    pub seite: u32,
}

impl Default for Desktop {
    fn default() -> Self {
        Desktop { da: false, dunkel: None, animationen: true, tempo: 1.0, text: 1.0, design: designs::GRUND, symbolsatz: String::new(), glas: false, luft: 0, seite: 0 }
    }
}

pub fn datei() -> PathBuf {
    crate::paths::xdg("XDG_CONFIG_HOME", ".config").join("suissetux/desktop.toml")
}

/// Zeitpunkt der letzten Änderung (um nur bei Bedarf neu zu lesen)
pub fn stand() -> Option<SystemTime> {
    std::fs::metadata(datei()).and_then(|m| m.modified()).ok()
}

pub fn laden() -> Desktop {
    std::fs::read_to_string(datei()).map(|t| aus_text(&t)).unwrap_or_default()
}

/// Schriftart und Grösse, die in den Einstellungen für „Programme“ gewählt sind
fn programme(v: &toml::Table) -> Option<&toml::Table> {
    v.get("schriften")?.as_table()?.get("programme")?.as_table()
}

/// Gewählte Schriftart der Programme; `None` = Standard
pub fn schriftart() -> Option<String> {
    art_aus(&std::fs::read_to_string(datei()).ok()?)
}

fn art_aus(t: &str) -> Option<String> {
    let v = toml::from_str::<toml::Table>(t).ok()?;
    programme(&v)?.get("art")?.as_str().map(str::trim).filter(|a| !a.is_empty()).map(String::from)
}

fn aus_text(t: &str) -> Desktop {
    let Ok(v) = toml::from_str::<toml::Table>(t) else { return Desktop::default() };
    let tempo = match v.get("tempo").and_then(|x| x.as_str()) {
        _ if v.get("animationen").and_then(|x| x.as_bool()) == Some(false) => 0.0,
        Some("aus") => 0.0,
        Some("sehr_schnell") => 0.25,
        Some("schnell") => 0.5,
        Some("vollstaendig") => 1.5,
        _ => 1.0,
    };
    let textgroesse = v.get("textgroesse").and_then(|x| x.as_integer()).unwrap_or(100).clamp(90, 200) as f32 / 100.0;
    Desktop {
        da: true,
        dunkel: v.get("thema").and_then(|x| x.as_str()).map(|x| x == "dunkel"),
        animationen: tempo > 0.0,
        tempo,
        text: textgroesse
            * programme(&v).and_then(|p| p.get("groesse")?.as_integer()).unwrap_or(100).clamp(80, 150) as f32 / 100.0,
        design: designs::finden(v.get("design").and_then(|x| x.as_str()).unwrap_or_default()).id,
        symbolsatz: v.get("symbolsatz").and_then(|x| x.as_str()).unwrap_or_default().into(),
        glas: v.get("glas").and_then(|x| x.as_bool()).unwrap_or_default(),
        // `SCHWEBEN` in quellen/schale/kern/src/einstellungen.rs
        luft: if v.get("leiste_schwebend").and_then(|x| x.as_bool()).unwrap_or_default() { (14.0 * textgroesse).round() as u32 } else { 0 },
        seite: if v.get("leiste_schwebend").and_then(|x| x.as_bool()).unwrap_or_default() { (15.0 * textgroesse).round() as u32 } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schrift_der_programme() {
        let t = "textgroesse = 200\n[schriften.programme]\nart = \"Noto Sans\"\ngroesse = 125\n";
        assert_eq!(art_aus(t).as_deref(), Some("Noto Sans"));
        assert_eq!(aus_text(t).text, 2.5);
        assert_eq!(art_aus("[schriften.programme]\nart = \"\"\n"), None);
    }
    #[test]
    fn liest_nur_was_da_ist() {
        assert_eq!(aus_text("thema = \"dunkel\"\nanimationen = false\nleiste = []\n"), Desktop { da: true, dunkel: Some(true), animationen: false, tempo: 0.0, ..Desktop::default() });
        assert_eq!([aus_text("design = \"arena\"").design, aus_text("design = \"unbekannt\"").design], ["arena", "suissetux"]);
        assert_eq!(aus_text("thema = \"hell\""), Desktop { da: true, dunkel: Some(false), ..Desktop::default() });
        let d = aus_text("tempo = \"schnell\"\ntextgroesse = 125\n");
        assert_eq!((d.tempo, d.text, d.animationen), (0.5, 1.25, true));
        assert_eq!(aus_text("tempo = \"aus\"").tempo, 0.0);
        assert_eq!([aus_text("leiste_schwebend = true\ntextgroesse = 150").luft, aus_text("").luft], [21, 0]);
        assert_eq!([aus_text("leiste_schwebend = true").seite, aus_text("").seite], [15, 0]);
        assert_eq!([aus_text("glas = true").glas, aus_text("").glas], [true, false]);
        assert_eq!(aus_text("kaputt = = ="), Desktop::default());
    }
}
