// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Energie: was eingestellt ist (PowerDevil), die Leistungsstufe (power-profiles-daemon) und wer das Energiesparen gerade verhindert.
//! „Blockieren“ ist eine gewöhnliche Sperre bei PowerDevil, wie sie auch ein Videoprogramm setzt. Sie hängt an unserer Verbindung und endet darum spätestens mit der Sitzung.
use super::*;
use crate::daten::Energie;
use std::sync::{Arc, Mutex};
const PD: &str = "org.kde.Solid.PowerManagement"; const PA: &str = "org.kde.Solid.PowerManagement.PolicyAgent"; const PP: &str = "/org/kde/Solid/PowerManagement/PolicyAgent";
const LP: &str = "org.freedesktop.UPower.PowerProfiles"; const LO: &str = "/org/freedesktop/UPower/PowerProfiles";
/// Unter diesem Namen steht unsere eigene Sperre in der Liste
const WIR: &str = "suissetux-desktop";
/// Standby (1) und Bildschirm samt Sperre (4)
const WAS: u32 = 1 | 4;

/// `an`: gewünscht; `nr`: die Sperre bei PowerDevil und die Verbindung, der sie gilt
#[derive(Default)] struct Sperre { an: bool, nr: Option<u32>, wer: String }
#[derive(Clone)] pub struct Griff { c: Connection, s: Arc<Mutex<Sperre>>, tx: mpsc::UnboundedSender<()> }
impl Griff {
    pub fn blockiert(&self) -> bool { let s = self.s.lock().unwrap(); s.an && s.nr.is_some() }
    pub async fn blockieren(&self, an: bool) -> Result<(), Fehler> { self.s.lock().unwrap().an = an; let r = self.stellen().await; let _ = self.tx.send(()); r }
    /// Sperre setzen oder lösen, je nach Wunsch. Startet PowerDevil neu, kennt er sie nicht mehr: dann nochmals.
    async fn stellen(&self) -> Result<(), Fehler> {
        let wer: String = self.c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(PD,)).await?.body().deserialize()?;
        let (an, nr) = { let mut s = self.s.lock().unwrap(); if s.wer != wer { s.nr = None; s.wer = wer } (s.an, s.nr) };
        match (an, nr) {
            (true, None) => { let n: u32 = self.c.call_method(Some(PD), PP, Some(PA), "AddInhibition", &(WAS, WIR, kern::t("Von Hand blockiert"))).await?.body().deserialize()?; self.s.lock().unwrap().nr = Some(n) }
            (false, Some(n)) => { self.c.call_method(Some(PD), PP, Some(PA), "ReleaseInhibition", &(n,)).await?; self.s.lock().unwrap().nr = None }
            _ => {}
        } Ok(())
    }
}
/// Programme, die gerade blockieren (Name, Grund), ohne unsere eigene Sperre
fn andere(v: Vec<(String, String)>) -> Vec<(String, String)> { let mut aus: Vec<(String, String)> = vec![]; for (n, g) in v { if n != WIR && !n.is_empty() && !aus.iter().any(|a| a.0 == n) { aus.push((n, g)) } } aus }
async fn sperren(c: &Connection) -> Vec<(String, String)> {
    let Ok(m) = c.call_method(Some(PD), PP, Some(PA), "ListInhibitions", &()).await else { return vec![] }; let b = m.body();
    // Je nach Version Paare oder Listen
    b.deserialize::<Vec<(String, String)>>().or_else(|_| b.deserialize::<Vec<Vec<String>>>().map(|v| v.into_iter().filter_map(|p| { let mut p = p.into_iter(); Some((p.next()?, p.next().unwrap_or_default())) }).collect())).map(andere).unwrap_or_default()
}
async fn lesen(c: &Connection, s: Option<&Connection>, griff: &Griff) -> Energie {
    let (mut akku, mut kann, mut vm, mut l) = (false, false, false, Werte::new());
    if let Some(s) = s {
        akku = alle_werte(s, "org.freedesktop.UPower", "/org/freedesktop/UPower", "org.freedesktop.UPower").await.ok().and_then(|w| wert(&w, "OnBattery")).unwrap_or(false);
        kann = strom::anmelde(s, "CanSuspend", &()).await.ok().and_then(|m| m.body().deserialize::<String>().ok()).is_some_and(|a| a == "yes" || a == "challenge");
        vm = alle_werte(s, "org.freedesktop.hostname1", "/org/freedesktop/hostname1", "org.freedesktop.hostname1").await.ok().and_then(|w| wert::<String>(&w, "Chassis")).is_some_and(|c| c == "vm" || c == "container");
        l = alle_werte(s, "org.freedesktop.UPower.PowerProfiles", LO, LP).await.unwrap_or_default();
    }
    let mut z = kern::energie::zeiten(akku, kann && !vm, kern::energie::lesen); if !kann { z.standby = 0 }
    let blockiert = griff.blockiert();
    Energie { zeiten: z, kann_standby: kann, blockiert, durch: sperren(c).await, leistung: wert(&l, "ActiveProfile").unwrap_or_default(), leistungen: wert::<Vec<Werte>>(&l, "Profiles").unwrap_or_default().iter().filter_map(|p| wert(p, "Profile")).collect() }
}
pub async fn leistung(s: &Connection, stufe: &str) -> Result<(), Fehler> { setzen(s, "org.freedesktop.UPower.PowerProfiles", LO, LP, "ActiveProfile", stufe.into()).await }
/// Hört auf PowerDevil, seine Einstellungen, das Netzteil und die Leistungsstufe
pub fn beginnen(c: &Connection, s: Option<&Connection>, ev: Ev) -> Griff {
    let (tx, rx) = mpsc::unbounded_channel(); let g = Griff { c: c.clone(), s: Default::default(), tx: tx.clone() };
    if let Some(s) = s.cloned() { tokio::spawn(async move { protokoll("Energie", beobachten(&s, &["type='signal',sender='org.freedesktop.UPower.PowerProfiles'", "type='signal',sender='org.freedesktop.UPower',path='/org/freedesktop/UPower',interface='org.freedesktop.DBus.Properties'"], None, || { let _ = tx.send(()); async {} }).await) }); }
    let (c, s, g2) = (c.clone(), s.cloned(), g.clone());
    tokio::spawn(async move { protokoll("Energie", beobachten(&c, &["type='signal',sender='org.kde.Solid.PowerManagement',path='/org/kde/Solid/PowerManagement/PolicyAgent'", "type='signal',path='/powerdevilrc',interface='org.kde.kconfig.notify'", "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.kde.Solid.PowerManagement'"], Some(rx), || { let (c, s, g, ev) = (c.clone(), s.clone(), g2.clone(), ev.clone()); async move {
        let _ = g.stellen().await; let _ = ev.send(Ereignis::Energie(lesen(&c, s.as_ref(), &g).await));
    } }).await) }); g
}
#[cfg(test)]
mod tests { use super::*; #[test] fn eigene_sperre_nicht_in_der_liste() { let p = |a: &str, b: &str| (a.to_string(), b.to_string()); assert_eq!(andere(vec![p("firefox", "Video"), p(WIR, "x"), p("firefox", "Ton"), p("", "y"), p("vlc", "")]), [p("firefox", "Video"), p("vlc", "")]) } }
