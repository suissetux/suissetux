// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dateidialog über das XDG-Portal (`org.freedesktop.portal.FileChooser`), passend zu jedem Desktop.

use std::collections::HashMap;

use iced::futures::StreamExt;
use mk_core::i18n::Tx;
use zbus::{OwnedObjectPath, OwnedVariant, Variant};

const ZIEL: &str = "org.freedesktop.portal.Desktop";
const PFAD: &str = "/org/freedesktop/portal/desktop";

/// `Ok(None)` = abgebrochen, `Err` = kein Portal vorhanden (der Pfad lässt sich weiterhin tippen).
pub async fn datei_waehlen(speichern: bool) -> Result<Option<String>, String> {
    waehlen(speichern).await.map_err(|e| {
        tracing::warn!("Dateidialog: {e}");
        Tx::NoFileDialog.s().to_string()
    })
}

async fn waehlen(speichern: bool) -> zbus::Result<Option<String>> {
    let conn = crate::dbus::session().await?;
    let marke = format!("suicalendar_{}_{}", std::process::id(), chrono::Utc::now().timestamp_millis());
    let absender = conn.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // Vor dem Aufruf zuhören, sonst kann die Antwort verloren gehen.
    let anfrage = zbus::Proxy::new(&conn, ZIEL, format!("{PFAD}/request/{absender}/{marke}"), "org.freedesktop.portal.Request").await?;
    let mut antwort = anfrage.receive_signal("Response").await?;

    let ics: (&str, Vec<(u32, &str)>) = (Tx::IcsFiles.s(), vec![(0, "*.ics"), (0, "*.ICS"), (1, "text/calendar")]);
    let alle: (&str, Vec<(u32, &str)>) = (Tx::AllFiles.s(), vec![(0, "*")]);
    let mut o: HashMap<&str, Variant<'_>> = HashMap::from([("handle_token", Variant::from(marke.as_str())), ("filters", Variant::from(vec![ics, alle]))]);
    if speichern {
        o.insert("current_name", Variant::from(format!("{}.ics", Tx::Calendar.s().to_lowercase())));
    }
    let auswahl = zbus::Proxy::new(&conn, ZIEL, PFAD, "org.freedesktop.portal.FileChooser").await?;
    let methode = if speichern { "SaveFile" } else { "OpenFile" };
    let _: OwnedObjectPath = auswahl.call(methode, &("", Tx::IcsFiles.s(), o)).await?;

    let Some(m) = antwort.next().await else { return Ok(None) };
    let (code, werte): (u32, HashMap<String, OwnedVariant>) = m.body().deserialize()?;
    if code != 0 {
        return Ok(None);
    }
    let uris: Vec<String> = werte.get("uris").cloned().and_then(|v| v.try_into().ok()).unwrap_or_default();
    Ok(uris.first().map(|u| crate::sysinfo::path_from_uri(u)))
}
