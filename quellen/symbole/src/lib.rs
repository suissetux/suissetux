// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbolsätze von SuisseTux: einzige Quelle für Desktop und alle eigenen Programme. Es gibt zwei Sätze, „Kiesel“ (ab Werk) und „Klassisch Modern“,
//! und für die Ordner acht Farben. Ab Werk bestimmt das Design die Ordnerfarbe; wer selbst eine wählt, behält sie auch beim Wechsel des Designs.
//!
//! Die Bilder sind eingebaut, jedes Programm nimmt nur seine Gruppen (Merkmale in Cargo.toml). Gezeichnet werden sie von `bau/werkzeug/symbole-erzeugen`.
//! Fremde Programme bekommen dasselbe Aussehen über das Symbolthema, dessen Namen `Wahl::thema` nennt.
use std::{path::{Path, PathBuf}, sync::atomic::{AtomicU8, Ordering}};
include!(concat!(env!("OUT_DIR"), "/bilder.rs"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Satz { #[default] Kiesel, Klassisch }
impl Satz {
    pub const ALLE: [Self; 2] = [Self::Kiesel, Self::Klassisch];
    /// Wert von `symbolsatz` in `desktop.toml`. Unbekanntes, etwa aus einer neueren Fassung, ergibt den Satz ab Werk
    pub fn von(id: &str) -> Self { if id == "klassisch" { Self::Klassisch } else { Self::Kiesel } }
    pub fn id(self) -> &'static str { match self { Self::Kiesel => "kiesel", Self::Klassisch => "klassisch" } }
    /// Zum Übersetzen
    pub fn name(self) -> &'static str { match self { Self::Kiesel => "Kiesel", Self::Klassisch => "Klassisch Modern" } }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Farbe { #[default] Blau, Gelb, Tuerkis, Indigo, Smaragd, Rose, Kupfer, Graphit }
impl Farbe {
    pub const ALLE: [Self; 8] = [Self::Blau, Self::Gelb, Self::Tuerkis, Self::Indigo, Self::Smaragd, Self::Rose, Self::Kupfer, Self::Graphit];
    pub fn finden(id: &str) -> Option<Self> { Self::ALLE.into_iter().find(|f| f.id() == id) }
    pub fn id(self) -> &'static str { match self { Self::Blau => "blau", Self::Gelb => "gelb", Self::Tuerkis => "tuerkis", Self::Indigo => "indigo", Self::Smaragd => "smaragd", Self::Rose => "rose", Self::Kupfer => "kupfer", Self::Graphit => "graphit" } }
    /// Zum Übersetzen
    pub fn name(self) -> &'static str { match self { Self::Blau => "Blau", Self::Gelb => "Gelb", Self::Tuerkis => "Türkis", Self::Indigo => "Indigo", Self::Smaragd => "Smaragd", Self::Rose => "Rosé", Self::Kupfer => "Kupfer", Self::Graphit => "Graphit" } }
    /// Welche Ordnerfarbe zu einem Design gehört. Gelb gehört zu keinem und ist nur von Hand wählbar
    pub fn zum_design(design: &str) -> Self { match design { "arena" => Self::Tuerkis, "indigo" => Self::Indigo, "smaragd" => Self::Smaragd, "rose" => Self::Rose, "kupfer" => Self::Kupfer, "graphit" => Self::Graphit, _ => Self::Blau } }
}
/// Wert von `ordnerfarbe` in `desktop.toml`, wenn das Design die Farbe bestimmt
pub const PASSEND: &str = "design";

/// Was gerade gilt. `farbe` ist bei Kiesel immer gesetzt; bei Klassisch Modern heisst `None`: jeder Ordner in der Farbe seiner Art
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Wahl { pub satz: Satz, pub farbe: Option<Farbe> }
/// Vor der Anmeldung, im Installer und ohne Einstellungen
impl Default for Wahl { fn default() -> Self { Self { satz: Satz::Kiesel, farbe: Some(Farbe::Blau) } } }
impl Wahl {
    /// Aus den drei Werten `symbolsatz`, `ordnerfarbe` und `design` von `desktop.toml`
    pub fn aus(symbolsatz: &str, ordnerfarbe: &str, design: &str) -> Self {
        let satz = Satz::von(symbolsatz); let eigene = Farbe::finden(ordnerfarbe);
        Self { satz, farbe: match satz { Satz::Kiesel => Some(eigene.unwrap_or(Farbe::zum_design(design))), Satz::Klassisch => eigene.filter(|f| *f == Farbe::Blau) } }
    }
    /// Name des Symbolthemas für KDE- und GTK-Programme (Ordner in `/usr/share/icons`)
    pub fn thema(self) -> &'static str {
        match (self.satz, self.farbe) {
            (Satz::Klassisch, None) => "suissetux-klassisch", (Satz::Klassisch, Some(_)) => "suissetux-klassisch-blau",
            (Satz::Kiesel, f) => match f.unwrap_or_default() { Farbe::Blau => "suissetux", Farbe::Gelb => "suissetux-gelb", Farbe::Tuerkis => "suissetux-tuerkis", Farbe::Indigo => "suissetux-indigo", Farbe::Smaragd => "suissetux-smaragd", Farbe::Rose => "suissetux-rose", Farbe::Kupfer => "suissetux-kupfer", Farbe::Graphit => "suissetux-graphit" },
        }
    }
    /// Das Thema und unsere Themen, von denen es erbt, in der Reihenfolge der Suche
    pub fn themen(self) -> Vec<&'static str> { let mut v = vec![self.thema()]; if self.satz == Satz::Klassisch && self.farbe.is_some() { v.push("suissetux-klassisch") } if v[0] != "suissetux" { v.push("suissetux") } v }
    /// Bild eines Programms aus dem gewählten Thema, etwa für `org.kde.dolphin`
    pub fn programm(self, icons: &Path, name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.contains('/') || name.starts_with('.') { return None }
        self.themen().iter().flat_map(|t| ["apps/48", "apps"].map(|o| icons.join(t).join(o).join(format!("{name}.svg")))).find(|p| p.is_file())
    }
    /// Eingebautes Bild; `None` nur, wenn es den Namen in keinem Satz gibt
    pub fn suchen(self, gruppe: &str, name: &str) -> Option<&'static [u8]> {
        let in_ = |t: &'static [(&'static str, &'static [u8])], k: &str| t.binary_search_by(|e| e.0.cmp(k)).ok().map(|i| t[i].1);
        let (erst, dann) = match self.satz { Satz::Kiesel => (KIESEL, KLASSISCH), Satz::Klassisch => (KLASSISCH, KIESEL) }; let k = format!("{gruppe}/{name}");
        self.farbe.and_then(|f| in_(erst, &format!("{k}+{}", f.id()))).or_else(|| in_(erst, &k)).or_else(|| in_(dann, &k))
    }
    /// Fehlt das Symbolthema auf der Platte, springt für einen Themennamen (`folder-music`, `text-plain` …) ein eingebautes Bild ein
    pub fn rueckfall(self, name: &str) -> Option<&'static [u8]> {
        let n = name.strip_suffix("-symbolic").unwrap_or(name); if let Some(b) = self.suchen("thema", n) { return Some(b) }
        let hat = |t: &[&str]| t.iter().any(|t| n.contains(t));
        let ersatz = if n.starts_with("folder") || matches!(n, "inode-directory" | "stock_folder" | "org.kde.dolphin") { "folder" }
            else if n.contains("trash") { "user-trash" }
            else if n.starts_with("drive-removable") || hat(&["usb", "pendrive"]) { "drive-removable-media" } else if n.starts_with("drive-") { "drive-harddisk" } else if n.starts_with("media-flash") { "media-flash-sd-mmc" } else if n.starts_with("media-optical") { "drive-optical" }
            else if n.starts_with("image-") { "image-x-generic" } else if n.starts_with("audio-x") || matches!(n, "audio-mpeg" | "audio-flac" | "audio-mp4" | "audio-ogg") { "audio-x-generic" } else if n.starts_with("video-") && n != "video-display" { "video-x-generic" }
            else if n.starts_with("network-") { "network-server" }
            else if hat(&["spreadsheet", "ms-excel"]) { "x-office-spreadsheet" } else if hat(&["presentation", "powerpoint"]) { "x-office-presentation" } else if hat(&["wordprocessing", "opendocument", "msword", "rtf"]) { "x-office-document" }
            else if n.starts_with("application-") && hat(&["zip", "compress", "tar", "rar", "7z", "archive", "package"]) { "package-x-generic" } else if n.starts_with("text-") || n.starts_with("application-") { "text-x-generic" }
            else { return None };
        self.suchen("thema", ersatz)
    }
    fn zahl(self) -> u8 { (self.satz as u8) << 4 | self.farbe.map_or(15, |f| f as u8) }
    fn von_zahl(z: u8) -> Self { Self { satz: Satz::ALLE[usize::from(z >> 4 == 1)], farbe: Farbe::ALLE.get(usize::from(z & 15)).copied() } }
}
static JETZT: AtomicU8 = AtomicU8::new(0);
/// Gilt ab sofort im ganzen Programm; meldet, ob sich etwas geändert hat. Zu rufen beim Start und wenn sich `desktop.toml` ändert
pub fn setzen(w: Wahl) -> bool { JETZT.swap(w.zahl(), Ordering::Relaxed) != w.zahl() }
pub fn wahl() -> Wahl { Wahl::von_zahl(JETZT.load(Ordering::Relaxed)) }
/// Bild im gewählten Satz. Ein unbekannter Name ist ein Programmfehler; gezeigt wird dann trotzdem etwas, nie eine Lücke
pub fn bild(gruppe: &str, name: &str) -> &'static [u8] {
    wahl().suchen(gruppe, name).unwrap_or_else(|| { debug_assert!(false, "Bild {gruppe}/{name} fehlt"); LEER })
}
/// Alle Namen einer Gruppe, ohne die Fassungen je Ordnerfarbe
pub fn namen(satz: Satz, gruppe: &str) -> impl Iterator<Item = &'static str> { let g = format!("{gruppe}/"); (match satz { Satz::Kiesel => KIESEL, Satz::Klassisch => KLASSISCH }).iter().filter_map(move |e| e.0.strip_prefix(g.as_str())).filter(|n| !n.contains('+')) }
/// Ruhiger grauer Kiesel für den Notfall
const LEER: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect x="5" y="5" width="38" height="38" rx="12" fill="#8D9BAD"/></svg>"##;

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wahl_aus_den_einstellungen() {
        let w = |s, f, d| Wahl::aus(s, f, d).thema();
        // Ab Werk bestimmt das Design; Unbekanntes schadet nicht
        for (d, t) in [("suissetux", "suissetux"), ("arena", "suissetux-tuerkis"), ("indigo", "suissetux-indigo"), ("smaragd", "suissetux-smaragd"), ("rose", "suissetux-rose"), ("kupfer", "suissetux-kupfer"), ("graphit", "suissetux-graphit"), ("neu", "suissetux")] { assert_eq!(w("kiesel", PASSEND, d), t); assert_eq!(w("", "", d), t); assert_eq!(w("neuer-satz", "pink", d), t) }
        // Von Hand gewählt: bleibt beim Wechsel des Designs
        for f in Farbe::ALLE { for d in ["suissetux", "rose", "arena"] { assert_eq!(Wahl::aus("kiesel", f.id(), d).farbe, Some(f)) } }
        // Klassisch Modern kennt nur „je nach Art“ und Blau, unabhängig vom Design
        for d in ["suissetux", "rose"] { assert_eq!([w("klassisch", PASSEND, d), w("klassisch", "gelb", d), w("klassisch", "blau", d)], ["suissetux-klassisch", "suissetux-klassisch", "suissetux-klassisch-blau"]) }
        assert_eq!(Wahl::default(), Wahl::aus("", "", ""));
    }
    #[test] fn themen_erben() {
        assert_eq!(Wahl::aus("", "gelb", "").themen(), ["suissetux-gelb", "suissetux"]); assert_eq!(Wahl::default().themen(), ["suissetux"]);
        assert_eq!(Wahl::aus("klassisch", "blau", "").themen(), ["suissetux-klassisch-blau", "suissetux-klassisch", "suissetux"]);
        for n in ["", "../x", "a/b", ".x"] { assert_eq!(Wahl::default().programm(Path::new("/"), n), None) }
    }
    #[test] fn zahl_und_zurueck() { for s in Satz::ALLE { for f in std::iter::once(None).chain(Farbe::ALLE.map(Some)) { let w = Wahl { satz: s, farbe: f }; assert_eq!(Wahl::von_zahl(w.zahl()), w) } } assert_eq!(Wahl::von_zahl(0), Wahl::default()) }
    #[cfg(feature = "alle")]
    #[test] fn beide_saetze_haben_jedes_bild() {
        for g in ["dialoge", "einstellungen", "kalender", "rechner", "scanner", "schale", "systeminfo", "thema"] {
            let (a, b): (Vec<_>, Vec<_>) = (namen(Satz::Kiesel, g).collect(), namen(Satz::Klassisch, g).collect()); assert!(!a.is_empty(), "{g}"); assert_eq!(a, b, "{g}");
            // Das Startlogo (hell und dunkel) ist das einzige Bild, das in beiden gleich ist
            for n in a { let (x, y) = (Wahl::default().suchen(g, n).unwrap(), Wahl::aus("klassisch", "", "").suchen(g, n).unwrap()); assert_eq!(x == y, g == "schale" && matches!(n, "start" | "start-dunkel"), "{g}/{n}") }
        }
        // Ordner in jeder Farbe anders
        for (g, n) in [("thema", "folder"), ("thema", "folder-music"), ("thema", "user-home"), ("schale", "files"), ("scanner", "uebernehmen")] { let mut v: Vec<_> = Farbe::ALLE.map(|f| Wahl { satz: Satz::Kiesel, farbe: Some(f) }.suchen(g, n).unwrap()).to_vec(); v.sort(); v.dedup(); assert_eq!(v.len(), 8, "{g}/{n}") }
        assert_ne!(Wahl::aus("klassisch", "blau", "").suchen("thema", "folder"), Wahl::aus("klassisch", "", "").suchen("thema", "folder"));
    }
    #[cfg(feature = "alle")]
    #[test] fn rueckfall_ohne_symbolthema() {
        let w = Wahl::default(); let da = |n: &str| w.rueckfall(n).unwrap_or_else(|| panic!("{n}"));
        for n in ["folder", "folder-red", "folder-irgendwas", "inode-directory", "user-home", "user-trash-full", "drive-harddisk-external-ssd", "media-optical", "text-plain", "text-x-rust", "application-zip", "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet", "image-png", "video-mp4", "audio-x-wav", "dialog-warning", "network-server", "user-trash-symbolic"] { da(n); }
        assert_eq!(da("folder-red"), da("folder")); assert_eq!(da("application-zip"), da("package-x-generic")); assert_ne!(da("user-trash"), da("user-trash-full"));
        // Bei fremden Programmen ist kein Bild besser als ein falsches: Der Aufrufer zeigt dann den Anfangsbuchstaben
        for n in ["firefox", "org.kde.krita", "", "vlc"] { assert!(w.rueckfall(n).is_none(), "{n}") }
    }
    #[test] fn umschalten() { let v = wahl(); let n = Wahl::aus("klassisch", "", ""); assert!(setzen(n) && !setzen(n)); assert_eq!(wahl(), n); setzen(v); }
}
