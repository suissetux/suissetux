// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! SuiCalendar – Oberfläche (iced): Popup rechts unten und Hauptfenster.

pub mod app;
pub mod auswahl;
pub mod data;
pub mod dbus;
pub mod feld;
pub mod fmt;
pub mod forms;
pub mod glas;
pub mod liste;
pub mod neu;
pub mod style;
pub mod popup;
pub mod portal;
pub mod ruhig;
pub mod sysinfo;
pub mod view_edit;
pub mod view_main;
pub mod view_popup;
pub mod view_settings;
pub mod widgets;

use mk_core::i18n::tf;
pub use app::{App, Message, Remote};

/// Was ein Programmaufruf tun soll
#[derive(Debug, PartialEq)]
pub struct Start {
    pub befehle: Vec<Remote>,
    /// Nur die Übersicht bereithalten (Start durch D-Bus)
    pub hintergrund: bool,
}

/// Startargumente → Befehle. Ohne Angabe: Hauptfenster.
pub fn parse_args(args: &[String]) -> Result<Start, String> {
    let (mut popup, mut neu, mut aufgabe, mut hintergrund) = (false, false, false, false);
    let mut tag: Option<String> = None;
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--popup" => popup = true,
            "--main" => out.push(Remote::ShowMain),
            "--neu" => neu = true,
            "--aufgabe" => aufgabe = true,
            "--einstellungen" => out.push(Remote::Settings),
            "--hintergrund" => hintergrund = true,
            "--item" => out.push(Remote::ShowItem(it.next().ok_or_else(|| tf!(ArgNeedsValue, a))?.clone())),
            "--datum" | "--date" => {
                let v = it.next().ok_or_else(|| tf!(ArgNeedsValue, a))?.trim();
                // In fester Form weitergeben, damit „2026-1-5“ überall gleich verstanden wird
                let d = chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| tf!(BadDate, v))?;
                tag = Some(d.format("%Y-%m-%d").to_string());
            }
            "--help" | "-h" => return Err(String::new()),
            s if s.starts_with('-') => return Err(tf!(UnknownOption, s)),
            s => out.push(Remote::OpenUri(s.to_string())),
        }
    }
    // Der Tag gehört zur Übersicht oder zum neuen Termin, sonst zum Hauptfenster
    if aufgabe {
        out.push(tag.clone().map_or(Remote::NewTask, Remote::NewTaskAt));
    }
    match (popup, neu, tag.filter(|_| !aufgabe)) {
        (false, false, Some(d)) => out.push(Remote::ShowDate(d)),
        (p, n, tag) => {
            if p {
                out.push(tag.clone().map_or(Remote::TogglePopup, |d| Remote::ShowPopup(Some(d))));
            }
            if n {
                out.push(tag.map_or(Remote::NewEvent, Remote::NewEventAt));
            }
        }
    }
    if out.is_empty() && !hintergrund {
        out.push(Remote::ShowMain);
    }
    Ok(Start { befehle: out, hintergrund })
}
