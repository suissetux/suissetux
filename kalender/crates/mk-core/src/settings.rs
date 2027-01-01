// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen (TOML, ~/.config/suicalendar/einstellungen.toml).
//!
//! Alle Maße, Schriften und Farben der Oberfläche kommen von hier – nichts ist fest im Code.
//! Zugangsdaten stehen NIE in dieser Datei (die liegen im Schlüsselbund).

use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub darstellung: Appearance,
    pub popup: Popup,
    pub fenster: MainWindow,
    pub kalender: CalendarPrefs,
    pub erinnerungen: Reminders,
    pub sync: SyncPrefs,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            darstellung: Appearance::default(),
            popup: Popup::default(),
            fenster: MainWindow::default(),
            kalender: CalendarPrefs::default(),
            erinnerungen: Reminders::default(),
            sync: SyncPrefs::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    /// Folgt dem hellen/dunklen Aussehen des Desktops
    System,
    Hell,
    Dunkel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    Kompakt,
    Normal,
    Gross,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub thema: ThemeMode,
    /// Leer = Figtree, die Schrift von SuisseTux
    pub schriftart: String,
    /// Grundschriftgröße in px (Entwurf: 13)
    pub schriftgroesse: f32,
    /// Akzentfarbe; leer = SuisseTux-Blau (hell und dunkel passend)
    pub akzentfarbe: String,
    pub dichte: Density,
    /// Eckenradius der Karten in px
    pub eckenradius: f32,
    /// Lange Titel umbrechen statt abschneiden
    pub titel_umbrechen: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            thema: ThemeMode::System,
            schriftart: String::new(),
            schriftgroesse: 12.0,
            akzentfarbe: String::new(),
            dichte: Density::Normal,
            eckenradius: 12.0,
            titel_umbrechen: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Popup {
    pub breite: f32,
    pub hoehe: f32,
    /// Höhe der Monatskacheln in px (Entwurf: 92)
    pub kachelhoehe: f32,
    /// Abstand zum Bildschirmrand und zur Leiste
    pub rand: i32,
    /// Monat oder Agenda
    pub ansicht: String,
    /// Höchstzahl Einträge je Monatskachel vor „+N weitere“
    pub eintraege_pro_kachel: usize,
    /// Klick neben die Übersicht schliesst sie
    pub schliessen_bei_fokusverlust: bool,
}

impl Default for Popup {
    fn default() -> Self {
        Popup {
            breite: 720.0,
            hoehe: 780.0,
            kachelhoehe: 92.0,
            rand: 12,
            ansicht: "monat".into(),
            eintraege_pro_kachel: 2,
            schliessen_bei_fokusverlust: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MainWindow {
    pub breite: f32,
    pub hoehe: f32,
    pub seitenleiste_breite: f32,
    pub aufgabenspalte_breite: f32,
    pub seitenleiste_sichtbar: bool,
    pub aufgabenspalte_sichtbar: bool,
    /// woche | monat | tag | raster | agenda | aufgaben
    pub ansicht: String,
    /// Mindestbreite einer Tagesspalte im Stundenraster (Lesbarkeitsregel)
    pub min_spaltenbreite: f32,
    /// Höhe einer Stunde im Stundenraster in px
    pub stundenhoehe: f32,
    /// Breite der Datumsspalte in der Wochenliste
    pub datumsspalte_breite: f32,
    /// Mindestbreite einer Terminkarte in der Wochenliste
    pub kartenbreite: f32,
}

impl Default for MainWindow {
    fn default() -> Self {
        MainWindow {
            breite: 1200.0,
            hoehe: 780.0,
            seitenleiste_breite: 240.0,
            aufgabenspalte_breite: 300.0,
            seitenleiste_sichtbar: true,
            aufgabenspalte_sichtbar: true,
            ansicht: "woche".into(),
            min_spaltenbreite: 150.0,
            stundenhoehe: 48.0,
            datumsspalte_breite: 90.0,
            kartenbreite: 200.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarPrefs {
    /// 1 = Montag … 7 = Sonntag
    pub wochenbeginn: u8,
    pub kalenderwochen: bool,
    pub arbeitsbeginn: u8,
    pub arbeitsende: u8,
    /// Arbeitstage 1–7
    pub arbeitstage: Vec<u8>,
    /// Standarddauer neuer Termine in Minuten
    pub standarddauer_min: i64,
    /// ID des Standardkalenders für neue Termine
    pub standardkalender: Option<String>,
    /// ID der Standardliste für neue Aufgaben
    pub standardliste: Option<String>,
    /// Feiertage: z. B. "DE", "DE-BY", "CH", "CH-ZH", "AT"; leer = aus
    pub feiertage: String,
    /// Aufgaben mit Fälligkeit im Kalender anzeigen
    pub aufgaben_im_kalender: bool,
    /// Leer = Systemzeitzone
    pub zeitzone: String,
}

impl Default for CalendarPrefs {
    fn default() -> Self {
        CalendarPrefs {
            wochenbeginn: 1,
            kalenderwochen: true,
            arbeitsbeginn: 8,
            arbeitsende: 18,
            arbeitstage: vec![1, 2, 3, 4, 5],
            standarddauer_min: 60,
            standardkalender: None,
            standardliste: None,
            feiertage: String::new(),
            aufgaben_im_kalender: true,
            zeitzone: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reminders {
    pub aktiv: bool,
    /// Erinnerung für Termine ohne eigene Erinnerung (Minuten vorher; `None` = keine)
    pub standard_termin_min: Option<i64>,
    /// Ganztägige Termine ohne eigene Erinnerung: am Vortag um diese Uhrzeit (Stunde)
    pub ganztags_vortag_stunde: Option<u8>,
    /// Aufgaben mit Fälligkeitsdatum ohne Uhrzeit: um diese Uhrzeit erinnern
    pub aufgaben_stunde: u8,
    /// Benachrichtigung bleibt sichtbar, bis sie bestätigt wird
    pub bis_bestaetigt: bool,
    /// Erinnerungen für abgelehnte Termine
    pub bei_abgelehnten: bool,
    /// Verpasste Erinnerungen nachholen (wie weit zurück, Stunden)
    pub nachholen_stunden: i64,
    /// Auswahl beim Schlummern (Minuten)
    pub schlummern_min: Vec<i64>,
    pub ton: bool,
}

impl Default for Reminders {
    fn default() -> Self {
        Reminders {
            aktiv: true,
            standard_termin_min: Some(15),
            ganztags_vortag_stunde: Some(18),
            aufgaben_stunde: 9,
            bis_bestaetigt: true,
            bei_abgelehnten: false,
            nachholen_stunden: 24,
            schlummern_min: vec![5, 10, 15, 30, 60],
            ton: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncPrefs {
    /// Minuten zwischen zwei Abgleichen
    pub intervall_min: u64,
    /// Server, mit denen unverschlüsselt (http://) gesprochen werden darf: `"nas.local"` oder
    /// `"192.168.1.5:8080"`. Standardmäßig keiner.
    #[serde(deserialize_with = "server_list")]
    pub http_erlauben: Vec<String>,
}

/// Liste von Servern. Früher stand hier ein globales `true`/`false`; das darf nicht die ganze
/// Einstellungsdatei ungültig machen, schaltet aber auch nichts mehr pauschal frei.
fn server_list<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<String>, D::Error> {
    Ok(match toml::Value::deserialize(d)? {
        toml::Value::Array(v) => v.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect(),
        toml::Value::Boolean(false) => Vec::new(),
        _ => {
            tracing::warn!("Einstellung sync.http_erlauben: http:// gilt nur noch je Server, z. B. http_erlauben = [\"nas.local\"]. Der bisherige Wert wird ignoriert.");
            Vec::new()
        }
    })
}

impl Default for SyncPrefs {
    fn default() -> Self {
        SyncPrefs { intervall_min: 10, http_erlauben: Vec::new() }
    }
}

impl Settings {
    /// Lädt die Einstellungen; fehlende oder fehlerhafte Werte bekommen Standardwerte.
    pub fn load_from(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(s) => match toml::from_str::<Settings>(&s) {
                Ok(v) => v.sanitized(),
                Err(e) => {
                    tracing::warn!("Einstellungen fehlerhaft, Standardwerte werden verwendet: {e}");
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        }
    }

    pub fn load() -> Settings {
        Self::load_from(&crate::paths::settings_file())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let text = format!(
            "# SuiCalendar – Einstellungen\n# Diese Datei enthält keine Zugangsdaten. Änderungen wirken nach dem Speichern sofort.\n\n{}",
            toml::to_string_pretty(self)?
        );
        if let Some(d) = path.parent() {
            crate::paths::ensure_private_dir(d)?;
        }
        crate::paths::write_private(path, text.as_bytes())
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&crate::paths::settings_file())
    }

    /// Begrenzt Werte auf sinnvolle Bereiche (Schutz vor kaputten Dateien).
    pub fn sanitized(mut self) -> Settings {
        let a = &mut self.darstellung;
        a.schriftgroesse = a.schriftgroesse.clamp(9.0, 32.0);
        a.eckenradius = a.eckenradius.clamp(0.0, 32.0);
        if crate::colors::normalize(&a.akzentfarbe).is_none() {
            a.akzentfarbe = String::new();
        }
        let p = &mut self.popup;
        p.breite = p.breite.clamp(360.0, 3000.0);
        p.hoehe = p.hoehe.clamp(320.0, 3000.0);
        p.kachelhoehe = p.kachelhoehe.clamp(40.0, 300.0);
        p.eintraege_pro_kachel = p.eintraege_pro_kachel.clamp(1, 10);
        p.rand = p.rand.clamp(0, 400);
        let f = &mut self.fenster;
        f.breite = f.breite.clamp(480.0, 6000.0);
        f.hoehe = f.hoehe.clamp(360.0, 4000.0);
        f.seitenleiste_breite = f.seitenleiste_breite.clamp(140.0, 800.0);
        f.aufgabenspalte_breite = f.aufgabenspalte_breite.clamp(160.0, 900.0);
        f.min_spaltenbreite = f.min_spaltenbreite.clamp(60.0, 800.0);
        f.stundenhoehe = f.stundenhoehe.clamp(20.0, 200.0);
        f.datumsspalte_breite = f.datumsspalte_breite.clamp(50.0, 300.0);
        f.kartenbreite = f.kartenbreite.clamp(100.0, 800.0);
        let k = &mut self.kalender;
        k.wochenbeginn = k.wochenbeginn.clamp(1, 7);
        k.arbeitsbeginn = k.arbeitsbeginn.min(23);
        k.arbeitsende = k.arbeitsende.clamp(k.arbeitsbeginn + 1, 24);
        k.arbeitstage.retain(|d| (1..=7).contains(d));
        k.standarddauer_min = k.standarddauer_min.clamp(5, 24 * 60);
        let r = &mut self.erinnerungen;
        r.aufgaben_stunde = r.aufgaben_stunde.min(23);
        r.nachholen_stunden = r.nachholen_stunden.clamp(0, 24 * 14);
        r.schlummern_min.retain(|m| (1..=24 * 60).contains(m));
        if r.schlummern_min.is_empty() {
            r.schlummern_min = vec![5, 10, 15, 30, 60];
        }
        if let Some(h) = r.ganztags_vortag_stunde {
            r.ganztags_vortag_stunde = Some(h.min(23));
        }
        self.sync.intervall_min = self.sync.intervall_min.clamp(1, 24 * 60);
        self
    }

    /// Zeitzone aus den Einstellungen oder die des Systems.
    pub fn timezone(&self) -> chrono_tz::Tz {
        self.configured_tz().unwrap_or_else(crate::system_tz)
    }

    fn configured_tz(&self) -> Option<chrono_tz::Tz> {
        let name = self.kalender.zeitzone.trim();
        if name.is_empty() { None } else { crate::ical::resolve_tz(name) }
    }

    /// Macht die eingestellte Zeitzone zur Zeitzone dieses Prozesses ([`crate::local_tz`]).
    /// Nach dem Laden und nach jeder Änderung aufrufen.
    pub fn apply_timezone(&self) {
        crate::set_configured_tz(self.configured_tz());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_and_sanitize() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("e.toml");
        let mut s = Settings::default();
        s.popup.kachelhoehe = 110.0;
        s.save_to(&p).unwrap();
        assert_eq!(Settings::load_from(&p), s);
        std::fs::write(&p, "[darstellung]\nschriftgroesse = 900\n[popup]\nkachelhoehe = -5\n").unwrap();
        let l = Settings::load_from(&p);
        assert_eq!(l.darstellung.schriftgroesse, 32.0);
        assert_eq!(l.popup.kachelhoehe, 40.0);
        assert_eq!(l.popup.breite, Popup::default().breite);
        // Ältere Datei mit globalem Schalter: übrige Einstellungen bleiben, http wird nicht pauschal erlaubt
        std::fs::write(&p, "[popup]\nkachelhoehe = 77\n[sync]\nintervall_min = 3\nhttp_erlauben = true\n").unwrap();
        let l = Settings::load_from(&p);
        assert_eq!((l.popup.kachelhoehe, l.sync.intervall_min, l.sync.http_erlauben.len()), (77.0, 3, 0));
        std::fs::write(&p, "[sync]\nhttp_erlauben = [\"NAS.local\", \"10.0.0.2:8080\"]\n").unwrap();
        assert_eq!(Settings::load_from(&p).sync.http_erlauben, ["nas.local", "10.0.0.2:8080"]);
        std::fs::write(&p, "kaputt = = =").unwrap();
        assert_eq!(Settings::load_from(&p), Settings::default());
        assert_eq!(Settings::default().darstellung.schriftgroesse, 12.0);
        assert_eq!(Settings::default().popup.kachelhoehe, 92.0);
    }
}
