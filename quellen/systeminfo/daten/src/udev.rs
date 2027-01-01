// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Angaben der udev-Datenbank zu einem Gerät (`/run/udev/data`), jeder darf sie lesen
use crate::wurzel::Wurzel;
use std::collections::HashMap;
/// `geraet`: „b259:3“ für ein Laufwerk oder „+usb:1-2“; Seriennummern werden gar nicht erst übernommen
pub fn lesen(w: &Wurzel, geraet: &str) -> HashMap<String, String> {
    w.datei(&format!("/run/udev/data/{geraet}")).unwrap_or_default().lines().filter_map(|z| z.strip_prefix("E:")?.split_once('=')).filter(|(k, _)| !k.contains("SERIAL") && !k.contains("WWN")).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
