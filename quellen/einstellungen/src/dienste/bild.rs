// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kontrast und Gamma bei eingeschaltetem HDR: KWin wendet dort keine Farbprofile an, darum rechnet ein eigener KWin-Effekt
//! (`daten/effekt`) dieselbe Kurve. Er ist nur geladen, solange ein Wert von 100 abweicht; sonst greift nichts ein.
use super::*;
use crate::farbprofil::{GAMMA, KONTRAST};
const NAME: &str = "suissetux_bild"; const GRUPPE: &str = "Effect-suissetux_bild";

pub fn text(f: Farbe) -> String { format!("{},{}", f.kontrast, f.gamma) }
/// Unlesbares und Werte ausserhalb der Grenzen gelten als neutral
pub fn aus(s: &str) -> Farbe { let gut = |w: &str, (u, o): (u16, u16)| w.trim().parse::<u16>().ok().filter(|w| (u..=o).contains(w)); s.split_once(',').and_then(|(k, g)| Some(Farbe { kontrast: gut(k, KONTRAST)?, gamma: gut(g, GAMMA)? })).unwrap_or_default() }
pub fn lesen(anschluss: &str) -> Farbe { kde_lesen("kwinrc", GRUPPE, anschluss).map_or_else(Farbe::default, |s| aus(&s)) }
async fn effekt(was: &str) -> Result<Option<bool>, Fehler> { Ok(sitzung().await?.call_method(Some("org.kde.KWin"), "/Effects", Some("org.kde.kwin.Effects"), was, &(NAME,)).await?.body().deserialize::<bool>().ok()) }
/// Passt das Modul zur laufenden Fassung von KWin? Sonst zeigt die Seite keinen Regler, der nichts tut
pub async fn da() -> bool { effekt("isEffectSupported").await.ok().flatten().unwrap_or(false) }
/// Weicht irgendein Bildschirm ab? Bestimmt, ob der Effekt gebraucht wird
fn gebraucht(kwinrc: &str) -> bool {
    let kopf = format!("[{GRUPPE}]"); let mut drin = false; kwinrc.lines().map(str::trim).any(|z| { if z.starts_with('[') { drin = z == kopf; return false } drin && z.split_once('=').is_some_and(|(_, w)| !aus(w).neutral()) })
}
pub async fn setzen(anschluss: &str, f: Farbe) -> Result<(), Fehler> {
    let vorher = lesen(anschluss); kde("kwinrc", &[(GRUPPE, anschluss, &text(f))]).await?; let an = gebraucht(&std::fs::read_to_string(kern::konfig_ordner().join("kwinrc")).unwrap_or_default());
    kde("kwinrc", &[("Plugins", &format!("{NAME}Enabled"), if an { "true" } else { "false" })]).await?;
    if !an { effekt("unloadEffect").await?; return Ok(()) }
    if effekt("isEffectLoaded").await? == Some(true) { effekt("reconfigureEffect").await?; return Ok(()) }
    if effekt("loadEffect").await? != Some(true) { kde("kwinrc", &[(GRUPPE, anschluss, &text(vorher)), ("Plugins", &format!("{NAME}Enabled"), "false")]).await?; return Err("KWin lädt den Effekt nicht".into()) } Ok(())
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn werte_und_bedarf() {
        for (s, w) in [("120,90", (120, 90)), ("100,100", (100, 100)), ("", (100, 100)), ("20,100", (100, 100)), ("100", (100, 100)), ("x,y", (100, 100))] { let f = aus(s); assert_eq!((f.kontrast, f.gamma), w, "{s}") } let f = Farbe { kontrast: 135, gamma: 70 }; assert_eq!(aus(&text(f)), f);
        let t = |k: &str| format!("[Compositing]\nx=1\n[{GRUPPE}]\nDP-1={k}\nDP-2=100,100\n[Andere]\nDP-1=150,150\n"); assert!(gebraucht(&t("105,100")) && !gebraucht(&t("100,100")) && !gebraucht(""));
    } }
