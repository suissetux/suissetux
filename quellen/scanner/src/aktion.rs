// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Alle Befehle mit Namen, Zeichen und Tastenkürzel ab Werk (KeyboardShortcuts und DesktopCommands aus NAPS2)
use crate::{konfig::Konfig, texte::{t, tf}, zeichen as z}; use iced::keyboard::{Key, Modifiers, key::Named};
macro_rules! aktionen { ($($n:ident $k:literal $titel:literal $taste:literal $zeichen:expr;)*) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Aktion { /** Mit Profil 1 bis 12 scannen */ Profil(u8), $($n),* }
    const EINFACH: &[(Aktion, &str, &str, &str, &str)] = &[$((Aktion::$n, $k, $titel, $taste, $zeichen)),*];
} }
aktionen! {
    Scannen "scannen" "Scannen" "Ctrl+Enter" z::SCANNEN; NeuesProfil "neues-profil" "Neues Profil" "Ctrl+N" z::PLUS; Stapel "stapel" "Stapelscan" "Ctrl+B" z::BLAETTER;
    Profile "profile" "Profile" "Ctrl+L" z::REGLER; Freigabe "freigabe" "Scanner freigeben" "Ctrl+G" z::TEILEN; Ocr "texterkennung" "Texterkennung" "Ctrl+Alt+O" z::SCHRIFT_; Uebernehmen "uebernehmen" "Datei öffnen" "Ctrl+O" z::LADEN;
    PdfAlle "pdf-alle" "Alle als PDF speichern" "Ctrl+S" z::SPEICHERN; PdfAuswahl "pdf-auswahl" "Auswahl als PDF speichern" "Ctrl+Shift+S" z::SPEICHERN; PdfEinst "pdf-einstellungen" "PDF-Einstellungen" "Ctrl+Alt+P" z::REGLER;
    BilderAlle "bilder-alle" "Alle als Bilder speichern" "Ctrl+I" z::SPEICHERN; BilderAuswahl "bilder-auswahl" "Auswahl als Bilder speichern" "Ctrl+Shift+I" z::SPEICHERN; BilderEinst "bilder-einstellungen" "Bild-Einstellungen" "Ctrl+Alt+I" z::REGLER;
    MailAlle "mail-alle" "Alle als E-Mail senden" "Ctrl+E" z::BRIEF; MailAuswahl "mail-auswahl" "Auswahl als E-Mail senden" "Ctrl+Shift+E" z::BRIEF; MailEinst "mail-einstellungen" "E-Mail-Einstellungen" "Ctrl+Alt+E" z::REGLER;
    Drucken "drucken" "Drucken" "Ctrl+P" z::DRUCKEN;
    Ansicht "ansicht" "Ansicht" "" z::LUPE; NeuesFenster "neues-fenster" "In neuem Fenster ansehen" "" z::FENSTER; Zuschneiden "zuschneiden" "Zuschneiden" "" z::ZUSCHNEIDEN; Helligkeit "helligkeit" "Helligkeit und Kontrast" "" z::SONNE; Farbton "farbton" "Farbton und Sättigung" "" z::FARBE; Schwarzweiss "schwarzweiss" "Schwarzweiss" "" z::KONTRAST; Schaerfen "schaerfen" "Schärfen" "" z::MESSEN;
    Dokument "dokument" "Dokument verbessern" "" z::ZAUBER; Komprimieren "komprimieren" "Verkleinern" "" z::GROESSE; Teilen "teilen" "Seite teilen" "" z::SPIEGELN; Zusammenfuegen "zusammenfuegen" "Seiten zusammenfügen" "" z::ZUSAMMEN; BearbeitenMit "bearbeiten-mit" "Bearbeiten mit …" "" z::EXTERN; Zuruecksetzen "zuruecksetzen" "Bearbeitung zurücksetzen" "" z::RESET;
    Links "links" "Nach links drehen" "Ctrl+Shift+Left" z::DREHEN_L; Rechts "rechts" "Nach rechts drehen" "Ctrl+Shift+Right" z::DREHEN_R; Kippen "kippen" "Um 180 Grad drehen" "Ctrl+Shift+Down" z::NEU; Gerade "gerade" "Gerade richten" "" z::BREITE; Drehen "drehen" "Frei drehen" "" z::REGLER;
    Hoch "hoch" "Nach vorne" "Ctrl+Up" z::HOCH; Runter "runter" "Nach hinten" "Ctrl+Down" z::RUNTER;
    Beidseitig "beidseitig" "Von Hand beidseitig" "" z::SEITEN; Verschraenken "verschraenken" "Verschränken" "" z::TAUSCHEN; Entschraenken "entschraenken" "Verschränken aufheben" "" z::TAUSCHEN; AndersVerschraenken "anders-verschraenken" "Verschränken, Rückseiten umgekehrt" "" z::TAUSCHEN; AndersEntschraenken "anders-entschraenken" "Aufheben, Rückseiten umgekehrt" "" z::TAUSCHEN; AlleUmkehren "alle-umkehren" "Reihenfolge umkehren" "" z::UMKEHREN; AuswahlUmkehren "auswahl-umkehren" "Reihenfolge der Auswahl umkehren" "" z::UMKEHREN;
    Loeschen "loeschen" "Löschen" "Delete" z::EIMER; AllesLoeschen "alles-loeschen" "Alles löschen" "Ctrl+Shift+Delete" z::EIMER; Einstellungen "einstellungen" "Einstellungen" "Ctrl+," z::REGLER; Ueber "ueber" "Über Sui-Scanner" "F1" z::INFO;
    ZoomPlus "zoom-plus" "Vergrössern" "Ctrl++" z::PLUS; ZoomMinus "zoom-minus" "Verkleinern der Ansicht" "Ctrl+-" z::MINUS; Seitenleiste "seitenleiste" "Seitenleiste" "" z::MENUE; Vorschau "vorschau" "Vorschau" "" z::VORSCHAU;
    AllesWaehlen "alles-waehlen" "Alles auswählen" "Ctrl+A" z::ALLES; Kopieren "kopieren" "Kopieren" "Ctrl+C" z::KOPIEREN; Einfuegen "einfuegen" "Einfügen" "Ctrl+V" z::EINFUEGEN; Rueckgaengig "rueckgaengig" "Rückgängig" "Ctrl+Z" z::ZURUECKNEHMEN; Wiederholen "wiederholen" "Wiederholen" "Ctrl+Shift+Z" z::WIEDERHOLEN;
}
impl Aktion {
    /// Reihenfolge wie in den Einstellungen
    pub fn alle() -> Vec<Self> { let mut v = vec![Self::Scannen]; v.extend((1..=12).map(Self::Profil)); v.extend(EINFACH[1..].iter().map(|e| e.0)); v }
    fn e(self) -> &'static (Aktion, &'static str, &'static str, &'static str, &'static str) { EINFACH.iter().find(|e| e.0 == self).unwrap_or(&EINFACH[0]) }
    pub fn schluessel(self) -> String { if let Self::Profil(n) = self { format!("profil-{n}") } else { self.e().1.into() } }
    pub fn titel(self) -> String { if let Self::Profil(n) = self { tf("Mit Profil {n} scannen", &[("{n}", &n.to_string())]) } else { t(self.e().2).into() } }
    pub fn zeichen(self) -> &'static str { if let Self::Profil(_) = self { z::SCANNEN } else { self.e().4 } }
    pub fn ab_werk(self) -> String { match self { Self::Profil(n @ 1..=11) => format!("F{}", n + 1), Self::Profil(_) => String::new(), _ => self.e().3.into() } }
    pub fn kuerzel(self, k: &Konfig) -> String { k.kuerzel.get(&self.schluessel()).cloned().unwrap_or_else(|| self.ab_werk()) }
}
/// Wie das Kürzel auf der Tastatur heisst
pub fn anzeige(k: &str) -> String { if k.is_empty() { return String::new() } let (vorne, taste) = if let Some(v) = k.strip_suffix("++") { (v, "+") } else { k.rsplit_once('+').unwrap_or(("", k)) }; let mut v: Vec<&str> = vorne.split('+').filter(|x| !x.is_empty()).map(|x| match x { "Ctrl" => t("Strg"), "Shift" => t("Umschalt"), "Alt" => "Alt", _ => x }).collect(); v.push(match taste { "Left" => "←", "Right" => "→", "Up" => "↑", "Down" => "↓", "Delete" => t("Entf"), "Enter" => t("Eingabe"), "Space" => t("Leertaste"), "Home" => t("Pos1"), "End" => t("Ende"), "PageUp" => t("Bild auf"), "PageDown" => t("Bild ab"), "Insert" => t("Einfg"), "Backspace" => t("Rück"), x => x }); v.join("+") }
/// Kürzel aus einem Tastendruck; Umschalt-, Strg- und Alt-Taste allein geben nichts
pub fn aus_taste(k: &Key, m: Modifiers) -> Option<String> {
    let t = match k { Key::Named(n) => match n { Named::Enter => "Enter".into(), Named::Delete => "Delete".into(), Named::Space => "Space".into(), Named::ArrowLeft => "Left".into(), Named::ArrowRight => "Right".into(), Named::ArrowUp => "Up".into(), Named::ArrowDown => "Down".into(), Named::Home => "Home".into(), Named::End => "End".into(), Named::PageUp => "PageUp".into(), Named::PageDown => "PageDown".into(), Named::Insert => "Insert".into(), Named::Backspace => "Backspace".into(), n => { let s = format!("{n:?}"); if s.len() > 1 && s.starts_with('F') && s[1..].bytes().all(|b| b.is_ascii_digit()) { s } else { return None } } }, Key::Character(c) => c.to_uppercase(), Key::Unidentified => return None };
    let mut s = String::new(); if m.command() { s.push_str("Ctrl+") } if m.alt() { s.push_str("Alt+") } if m.shift() && !matches!(t.as_str(), "+") { s.push_str("Shift+") } s.push_str(&t); Some(s)
}
pub fn suchen(k: &Konfig, kuerzel: &str) -> Option<Aktion> { let gleich = |x: &str| !x.is_empty() && x == kuerzel; match kuerzel { "Ctrl+." => return Some(Aktion::Scannen), "Ctrl+=" => return Some(Aktion::ZoomPlus), "Ctrl+Left" if !k.kuerzel.values().any(|v| gleich(v)) => return Some(Aktion::Hoch), "Ctrl+Right" if !k.kuerzel.values().any(|v| gleich(v)) => return Some(Aktion::Runter), "Ctrl+Y" if !k.kuerzel.values().any(|v| gleich(v)) => return Some(Aktion::Wiederholen), _ => {} } Aktion::alle().into_iter().find(|a| gleich(&a.kuerzel(k))) }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn kuerzel() { let mut k = Konfig::default(); let ctrl = Modifiers::CTRL; assert_eq!(suchen(&k, &aus_taste(&Key::Character("s".into()), ctrl | Modifiers::SHIFT).unwrap()), Some(Aktion::PdfAuswahl)); assert_eq!(suchen(&k, &aus_taste(&Key::Character("+".into()), ctrl).unwrap()), Some(Aktion::ZoomPlus)); assert_eq!(suchen(&k, &aus_taste(&Key::Named(Named::F2), Modifiers::empty()).unwrap()), Some(Aktion::Profil(1))); assert_eq!(aus_taste(&Key::Named(Named::Control), ctrl), None); assert_eq!(anzeige("Ctrl++"), "Strg++"); assert_eq!(anzeige("Ctrl+Shift+Left"), "Strg+Umschalt+←");
        k.kuerzel.insert("profil-1".into(), String::new()); k.kuerzel.insert("ansicht".into(), "Space".into()); assert_eq!(suchen(&k, "F2"), None); assert_eq!(suchen(&k, "Space"), Some(Aktion::Ansicht)); let mut v: Vec<_> = Aktion::alle().iter().map(|a| a.schluessel()).collect(); let n = v.len(); v.sort(); v.dedup(); assert_eq!(v.len(), n); let mut v: Vec<_> = Aktion::alle().iter().map(|a| a.ab_werk()).filter(|x| !x.is_empty()).collect(); let n = v.len(); v.sort(); v.dedup(); assert_eq!(v.len(), n, "kein Kürzel doppelt"); } }
