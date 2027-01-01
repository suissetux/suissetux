// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! SuiCalendar – gemeinsamer Kern: iCalendar, Datenmodell, Wiederholungen,
//! Speicher, Erinnerungen, Einstellungen, Farben und Feiertage.

pub mod alarms;
pub mod colors;
pub mod desktop;
pub mod edit;
pub mod holidays;
pub mod i18n;
pub mod ical;
pub mod model;
pub mod paths;
pub mod recur;
pub mod settings;
pub mod store;
pub mod oeffnen;
mod texte;
pub mod uebernahme;

use std::sync::RwLock;

static SYSTEM_TZ: RwLock<Option<chrono_tz::Tz>> = RwLock::new(None);
static CONFIGURED_TZ: RwLock<Option<chrono_tz::Tz>> = RwLock::new(None);

/// Zeitzone für Anzeige und Bearbeitung: die eingestellte, sonst die des Systems.
pub fn local_tz() -> chrono_tz::Tz {
    CONFIGURED_TZ.read().unwrap_or_else(|e| e.into_inner()).unwrap_or_else(system_tz)
}

/// Übernimmt die Einstellung `kalender.zeitzone` für den ganzen Prozess (`None` = System).
/// Aufruf über [`settings::Settings::apply_timezone`].
pub fn set_configured_tz(tz: Option<chrono_tz::Tz>) {
    *CONFIGURED_TZ.write().unwrap_or_else(|e| e.into_inner()) = tz;
}

/// Zeitzone des Systems (TZ-Variable, /etc/localtime, /etc/timezone), zwischengespeichert.
pub fn system_tz() -> chrono_tz::Tz {
    if let Some(tz) = *SYSTEM_TZ.read().unwrap_or_else(|e| e.into_inner()) {
        return tz;
    }
    refresh_local_tz()
}

/// Liest die Systemzeitzone neu ein (z. B. nach einer Reise oder Zeitzonenänderung).
pub fn refresh_local_tz() -> chrono_tz::Tz {
    let tz = detect_tz().unwrap_or(chrono_tz::UTC);
    *SYSTEM_TZ.write().unwrap_or_else(|e| e.into_inner()) = Some(tz);
    tz
}

fn detect_tz() -> Option<chrono_tz::Tz> {
    if let Ok(v) = std::env::var("TZ") {
        let v = v.trim_start_matches(':');
        if let Some(tz) = ical::resolve_tz(v) {
            return Some(tz);
        }
    }
    if let Ok(target) = std::fs::read_link("/etc/localtime") {
        let s = target.to_string_lossy();
        if let Some(pos) = s.find("zoneinfo/") {
            if let Ok(tz) = s[pos + 9..].parse() {
                return Some(tz);
            }
        }
    }
    std::fs::read_to_string("/etc/timezone").ok().and_then(|s| s.trim().parse().ok())
}
