// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Maus und Touchpad: KWin kennt jedes Gerät und merkt sich die Werte selbst
use super::*;
use crate::daten::Zeiger;
const KW: &str = "org.kde.KWin"; const PFAD: &str = "/org/kde/KWin/InputDevice"; const IF: &str = "org.kde.KWin.InputDevice";
async fn geraete() -> Result<Vec<(String, Werte)>, Fehler> {
    let c = sitzung().await?; let w = alle_werte(c, KW, PFAD, "org.kde.KWin.InputDeviceManager").await?; let mut v = vec![];
    for n in wert::<Vec<String>>(&w, "devicesSysNames").unwrap_or_default() { let p = format!("{PFAD}/{n}"); if let Ok(w) = alle_werte(c, KW, &p, IF).await && (wert(&w, "pointer").unwrap_or(false) || wert(&w, "touchpad").unwrap_or(false)) { v.push((p, w)) } } Ok(v)
}
fn dazu(z: &mut Zeiger, w: &Werte) {
    z.da = true; let kann = |k: &str| wert::<bool>(w, k).unwrap_or(false);
    if kann("supportsPointerAcceleration") { z.tempo = z.tempo.or(wert(w, "pointerAcceleration")) } z.rad = z.rad.or(wert(w, "scrollFactor")); if kann("supportsLeftHanded") { z.links = z.links.or(wert(w, "leftHanded")) } if kann("supportsNaturalScroll") { z.natuerlich = z.natuerlich.or(wert(w, "naturalScroll")) }
    if wert::<i32>(w, "tapFingerCount").unwrap_or(0) > 0 { z.tippen = z.tippen.or(wert(w, "tapToClick")) } if kann("supportsDisableWhileTyping") { z.ruhe = z.ruhe.or(wert(w, "disableWhileTyping")) }
}
pub async fn lesen() -> Result<Zeiger2, Fehler> { let mut z = Zeiger2::default(); for (_, w) in geraete().await? { dazu(if wert(&w, "touchpad").unwrap_or(false) { &mut z.pad } else { &mut z.maus }, &w) } Ok(z) }
/// Gilt für alle Mäuse beziehungsweise alle Touchpads, damit man nicht je Gerät einstellen muss
pub async fn setzen(pad: bool, was: &'static str, w: Wert) -> Result<(), Fehler> {
    let c = sitzung().await?; let kann = match was { "pointerAcceleration" => "supportsPointerAcceleration", "leftHanded" => "supportsLeftHanded", "naturalScroll" => "supportsNaturalScroll", "disableWhileTyping" => "supportsDisableWhileTyping", _ => "" };
    for (p, g) in geraete().await? { if wert::<bool>(&g, "touchpad").unwrap_or(false) != pad || !kann.is_empty() && !wert::<bool>(&g, kann).unwrap_or(false) { continue }
        super::setzen(c, KW, &p, IF, was, match w { Wert::Ja(b) => b.into(), Wert::Zahl(z) => z.into() }).await? } Ok(())
}
