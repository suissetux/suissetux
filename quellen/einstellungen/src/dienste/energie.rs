// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Energie: Zeiten, Tasten und Akku in PowerDevil, Leistungsstufe bei power-profiles-daemon, Ladegrenze bei UPower. Das Blockieren von Hand gehört der Taskleiste (org.suissetux.Desktop), hier steht derselbe Schalter.
use super::*;
use kern::energie::{DATEI as PD, gruppen, lesen as wert_aus};
const PP: &str = "org.freedesktop.UPower.PowerProfiles"; const PO: &str = "/org/freedesktop/UPower/PowerProfiles"; const UP: &str = "org.freedesktop.UPower"; const UD: &str = "org.freedesktop.UPower.Device"; const SD: &str = "org.suissetux.Desktop";
const PM: &str = "org.kde.Solid.PowerManagement"; const PA: &str = "org.kde.Solid.PowerManagement.PolicyAgent"; const BM: &str = "BatteryManagement";

pub async fn standby_geht() -> bool { let Ok(c) = systembus().await else { return false }; c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "CanSuspend", &()).await.ok().and_then(|m| m.body().deserialize::<String>().ok()).is_some_and(|a| a == "yes" || a == "challenge") }
/// Akkus des Rechners selbst, nicht die von Maus oder Kopfhörer
async fn akkus(c: &'static zbus::Connection) -> Vec<(String, Werte)> {
    let v = c.call_method(Some(UP), "/org/freedesktop/UPower", Some(UP), "EnumerateDevices", &()).await.ok().and_then(|m| m.body().deserialize::<Vec<zbus::zvariant::OwnedObjectPath>>().ok()).unwrap_or_default(); let mut aus = vec![];
    for p in v { if let Ok(w) = alle_werte(c, UP, p.as_str(), UD).await && wert::<u32>(&w, "Type") == Some(2) && wert(&w, "PowerSupply").unwrap_or(false) { aus.push((p.to_string(), w)) } } aus
}
async fn durch() -> Vec<(String, String)> {
    let Ok(c) = sitzung().await else { return vec![] }; let Ok(m) = c.call_method(Some(PM), "/org/kde/Solid/PowerManagement/PolicyAgent", Some(PA), "ListInhibitions", &()).await else { return vec![] }; let b = m.body();
    let v = b.deserialize::<Vec<(String, String)>>().or_else(|_| b.deserialize::<Vec<Vec<String>>>().map(|v| v.into_iter().filter_map(|p| { let mut p = p.into_iter(); Some((p.next()?, p.next().unwrap_or_default())) }).collect())).unwrap_or_default();
    let apps = kern::apps::alle(); let mut aus: Vec<(String, String)> = vec![]; for (n, g) in v { if n == "suissetux-desktop" || n.is_empty() { continue } let name = kern::apps::zu_fenster(&apps, &n).map_or(n, |a| a.name.clone()); if !aus.iter().any(|a| a.0 == name) { aus.push((name, g)) } } aus
}
pub async fn lesen() -> Result<Energie, Fehler> {
    let c = systembus().await?; let kann_standby = standby_geht().await; let h = alle_werte(c, "org.freedesktop.hostname1", "/org/freedesktop/hostname1", "org.freedesktop.hostname1").await.unwrap_or_default(); let vm = wert::<String>(&h, "Chassis").is_some_and(|c| c == "vm" || c == "container");
    let u = alle_werte(c, UP, "/org/freedesktop/UPower", UP).await.unwrap_or_default(); let a = akkus(c).await; let da = !a.is_empty(); let stand = if da { alle_werte(c, UP, "/org/freedesktop/UPower/devices/DisplayDevice", UD).await.ok().and_then(|w| wert::<f64>(&w, "Percentage")).map(|p| p.round() as u8) } else { None };
    let p = alle_werte(c, PP, PO, PP).await.unwrap_or_default(); let zeiten = |akku| kern::energie::zeiten(akku, kann_standby && !vm, wert_aus);
    let zahl = |g: &str, k: &str, sonst: u32| wert_aus(g, k).and_then(|s| s.trim().parse().ok()).unwrap_or(sonst); let sp = |g: &str| format!("{g}][SuspendAndShutdown"); let deckel = |g: &str| zahl(&sp(g), "LidAction", if kann_standby { STANDBY } else { NICHTS });
    let blockiert = match sitzung().await { Ok(s) => s.call_method(Some(SD), "/Desktop", Some(SD), "Blockiert", &()).await.ok().and_then(|m| m.body().deserialize().ok()), Err(_) => None };
    Ok(Energie { netz: zeiten(false), akku: da.then(|| zeiten(true)), akku_stand: stand, kann_standby, leistung: wert(&p, "ActiveProfile").unwrap_or_default(), leistungen: wert::<Vec<Werte>>(&p, "Profiles").unwrap_or_default().iter().filter_map(|p| wert(p, "Profile")).collect(),
        taste: zahl(&sp("AC"), "PowerButtonAction", FRAGEN), deckel: wert(&u, "LidIsPresent").unwrap_or(false).then(|| (deckel("AC"), deckel("Battery"))), deckel_wach: wert_aus(&sp("AC"), "InhibitLidActionWhenExternalMonitorPresent").as_deref() != Some("false"),
        niedrig: zahl(BM, "BatteryLowLevel", 10), kritisch: zahl(BM, "BatteryCriticalAction", if kann_standby { STANDBY } else { NICHTS }), kritisch_ab: zahl(BM, "BatteryCriticalLevel", 5),
        schonen: a.iter().find(|a| wert(&a.1, "ChargeThresholdSupported").unwrap_or(false)).map(|a| (wert(&a.1, "ChargeThresholdEnabled").unwrap_or(false), wert::<u32>(&a.1, "ChargeEndThreshold").filter(|p| (1..100).contains(p)).unwrap_or(80))), blockiert, durch: durch().await })
}
async fn schreiben(w: &[(&str, &str, &str)]) -> Result<(), Fehler> {
    kde(PD, w).await?; for m in ["reparseConfiguration", "refreshStatus"] { sitzung().await?.call_method(Some(PM), "/org/kde/Solid/PowerManagement", Some(PM), m, &()).await?; } Ok(())
}
/// Schalter und Sekunden in einer Untergruppe; 0 = nie
async fn frist(akku: bool, unter: &str, an: (&str, &str, &str), zeit: &str, min: u32) -> Result<(), Fehler> {
    let s = (min * 60).to_string(); let g: Vec<String> = gruppen(akku).iter().map(|p| format!("{p}][{unter}")).collect(); let mut w = vec![]; for g in &g { w.push((g.as_str(), an.0, if min == 0 { an.1 } else { an.2 })); if min > 0 { w.push((g, zeit, &s)) } } schreiben(&w).await
}
pub async fn dunkler(akku: bool, min: u32) -> Result<(), Fehler> { frist(akku, "Display", ("DimDisplayWhenIdle", "false", "true"), "DimDisplayIdleTimeoutSec", min).await }
pub async fn aus(akku: bool, min: u32) -> Result<(), Fehler> { frist(akku, "Display", ("TurnOffDisplayWhenIdle", "false", "true"), "TurnOffDisplayIdleTimeoutSec", min).await }
pub async fn standby(akku: bool, min: u32) -> Result<(), Fehler> { frist(akku, "SuspendAndShutdown", ("AutoSuspendAction", "0", "1"), "AutoSuspendIdleTimeoutSec", min).await }
async fn ueberall(g: &[&str], k: &str, w: &str) -> Result<(), Fehler> { let g: Vec<String> = g.iter().map(|p| format!("{p}][SuspendAndShutdown")).collect(); schreiben(&g.iter().map(|g| (g.as_str(), k, w)).collect::<Vec<_>>()).await }
pub async fn taste(was: u32) -> Result<(), Fehler> { ueberall(&["AC", "Battery", "LowBattery"], "PowerButtonAction", &was.to_string()).await }
pub async fn deckel(akku: bool, was: u32) -> Result<(), Fehler> { ueberall(gruppen(akku), "LidAction", &was.to_string()).await }
pub async fn deckel_wach(an: bool) -> Result<(), Fehler> { ueberall(&["AC", "Battery", "LowBattery"], "InhibitLidActionWhenExternalMonitorPresent", if an { "true" } else { "false" }).await }
pub async fn niedrig(p: u32) -> Result<(), Fehler> { schreiben(&[(BM, "BatteryLowLevel", &p.to_string())]).await }
pub async fn kritisch(was: u32) -> Result<(), Fehler> { schreiben(&[(BM, "BatteryCriticalAction", &was.to_string())]).await }
pub async fn leistung(p: &str) -> Result<(), Fehler> { setzen(systembus().await?, PP, PO, PP, "ActiveProfile", p.into()).await }
pub async fn schonen(an: bool) -> Result<(), Fehler> { let c = systembus().await?; for (p, w) in akkus(c).await { if wert(&w, "ChargeThresholdSupported").unwrap_or(false) { c.call_method(Some(UP), p.as_str(), Some(UD), "EnableChargeThreshold", &(an,)).await?; } } Ok(()) }
pub async fn blockieren(an: bool) -> Result<(), Fehler> { sitzung().await?.call_method(Some(SD), "/Desktop", Some(SD), "Blockieren", &(an,)).await?; Ok(()) }
