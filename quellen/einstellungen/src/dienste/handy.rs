// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Handys und Tablets über KDE Connect (D-Bus): suchen, koppeln mit Prüfcode, Akku, Datei senden, durchsuchen, klingeln lassen.
//! Alles läuft im eigenen Netz direkt zwischen den Geräten. Die Zwischenablage regelt `crate::handy`.
use super::*;
use crate::handy::{self as vorgabe, TOR, WURZEL, ZIEL};
const G: &str = "org.kde.kdeconnect.device"; const MITTEILUNGEN: &str = "kdeconnect_notifications";
/// Hier gibt es die App fürs Handy, für Android und iPhone
pub const APP: &str = "https://kdeconnect.kde.org/download.html";

async fn rufen<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, pfad: &str, tor: &str, was: &str, b: &B, frist: u64) -> Result<zbus::Message, Fehler> { Ok(tokio::time::timeout(Duration::from_secs(frist), c.call_method(Some(ZIEL), pfad, Some(tor), was, b)).await??) }
fn pfad(id: &str) -> String { format!("{WURZEL}/devices/{id}") }
async fn telefon(c: &Connection, id: String) -> Result<Telefon, Fehler> {
    let p = pfad(&id); let w = alle_werte(c, ZIEL, &p, G).await?; let ja = |k| wert::<bool>(&w, k).unwrap_or(false); let (gekoppelt, da) = (ja("isPaired"), ja("isReachable"));
    let frage = if ja("isPairRequestedByPeer") { Frage::Dort } else if ja("isPairRequested") { Frage::Hier } else { Frage::Keine };
    let mut t = Telefon { name: wert(&w, "name").unwrap_or_default(), art: Telefonart::aus(&wert::<String>(&w, "type").unwrap_or_default()), code: if frage == Frage::Keine { String::new() } else { wert(&w, "verificationKey").unwrap_or_default() }, gekoppelt, da, frage, ..Default::default() };
    if gekoppelt {
        t.ablage = vorgabe::teilt(&vorgabe::ordner(), &id); t.mitteilungen = rufen(c, &p, G, "isPluginEnabled", &(MITTEILUNGEN,), 5).await?.body().deserialize()?;
        if da {
            // Nur was die App auf dem Handy erlaubt, ist geladen
            let geladen: Vec<String> = rufen(c, &p, G, "loadedPlugins", &(), 5).await?.body().deserialize()?; let hat = |n: &str| geladen.iter().any(|g| g == n); (t.senden, t.klingeln, t.ordner) = (hat("kdeconnect_share"), hat("kdeconnect_findmyphone"), hat("kdeconnect_sftp"));
            if hat("kdeconnect_battery") && let Ok(b) = alle_werte(c, ZIEL, &format!("{p}/battery"), &format!("{G}.battery")).await { t.akku = wert::<i32>(&b, "charge").and_then(|n| u8::try_from(n).ok()).filter(|n| *n <= 100); t.laedt = wert(&b, "isCharging").unwrap_or(false) }
        }
    }
    t.id = id; Ok(t)
}
/// Zuerst die eigenen, dann nach Namen: Beim Koppeln soll keine Zeile unter dem Mauszeiger wegspringen
fn ordnen(v: &mut [Telefon]) { v.sort_by(|a, b| b.gekoppelt.cmp(&a.gekoppelt).then_with(|| (&a.name, &a.id).cmp(&(&b.name, &b.id)))) }
/// Fragt KDE Connect; der D-Bus startet es bei Bedarf
pub async fn lesen() -> Result<Handyseite, Fehler> {
    if !im_pfad("kdeconnectd") { return Ok(Handyseite::default()) } let c = sitzung().await?; let mut h = Handyseite { da: true, ..Default::default() };
    h.pc = rufen(c, WURZEL, TOR, "announcedName", &(), 20).await?.body().deserialize()?; let ids: Vec<String> = rufen(c, WURZEL, TOR, "devices", &(false, false), 5).await?.body().deserialize()?;
    // Eines kann in diesem Augenblick verschwinden
    for id in ids.into_iter().filter(|i| vorgabe::kennung_ok(i)) { match telefon(c, id).await { Ok(t) if t.gekoppelt || t.da => h.geraete.push(t), Ok(_) => {} Err(e) => eprintln!("Handy: {e}") } } ordnen(&mut h.geraete); Ok(h)
}
/// Namen der gekoppelten Geräte für die Übersicht, ohne den Dienst dafür zu starten
pub async fn namen() -> Vec<String> {
    let Ok(c) = sitzung().await else { return vec![] }; if !gibt_es(c, ZIEL).await { return vec![] }
    let m = rufen(c, WURZEL, TOR, "deviceNames", &(false, true), 3).await.ok().and_then(|m| m.body().deserialize::<HashMap<String, String>>().ok()).unwrap_or_default(); let mut v: Vec<String> = m.into_values().collect(); v.sort(); v
}
/// Im ganzen Netz nachfragen; Antworten kommen als Meldung
pub async fn suchen() -> Result<(), Fehler> { if im_pfad("kdeconnectd") { rufen(sitzung().await?, WURZEL, TOR, "forceOnNetworkChange", &(), 20).await?; } Ok(()) }
fn adresse(p: &str) -> String { let mut s = String::from("file://"); for b in p.bytes() { if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) { s.push(b as char) } else { s += &format!("%{b:02X}") } } s }
pub async fn tun(id: &str, was: Handytat) -> Result<Folge, Fehler> {
    if !vorgabe::kennung_ok(id) { return Err("Kennung".into()) } let c = sitzung().await?; let p = pfad(id); let geraet = async |was: &str| rufen(c, &p, G, was, &(), 10).await.map(|_| Folge::Nichts);
    match was {
        // Vor dem Koppeln muss die Vorgabe für die Zwischenablage liegen, auch wenn der Dienst dafür einmal nicht läuft
        Handytat::Koppeln => { vorgabe::vorgeben(&vorgabe::ordner(), id)?; geraet("requestPairing").await } Handytat::Ja => { vorgabe::vorgeben(&vorgabe::ordner(), id)?; geraet("acceptPairing").await }
        Handytat::Nein => geraet("cancelPairing").await, Handytat::Weg => geraet("unpair").await, Handytat::Klingeln => rufen(c, &format!("{p}/findmyphone"), &format!("{G}.findmyphone"), "ring", &(), 10).await.map(|_| Folge::Gesagt("Das Handy klingelt")),
        Handytat::Datei => { let Some(d) = portal::datei("Datei ans Handy senden", "Alle Dateien", &["*"], "DOCUMENTS").await? else { return Ok(Folge::Nichts) }; rufen(c, &format!("{p}/share"), &format!("{G}.share"), "shareUrl", &(adresse(&d),), 10).await.map(|_| Folge::Gesagt("Die Datei geht ans Handy")) }
        Handytat::Ordner => { let (p, tor) = (format!("{p}/sftp"), format!("{G}.sftp")); if rufen(c, &p, &tor, "startBrowsing", &(), 40).await?.body().deserialize::<bool>()? { return Ok(Folge::Nichts) }
            if let Ok(m) = rufen(c, &p, &tor, "getMountError", &(), 5).await { eprintln!("Handy: {}", m.body().deserialize::<String>().unwrap_or_default()) } Err(Hinweis("Das Handy gibt seine Dateien nicht frei. Bitte dort in KDE Connect erlauben").into()) }
        Handytat::Ablage(an) => { vorgabe::waehlen(&vorgabe::ordner(), id, an)?; vorgabe::neu_lesen(c, id).await?; Ok(Folge::Nichts) } Handytat::Mitteilungen(an) => rufen(c, &p, G, "setPluginEnabled", &(MITTEILUNGEN, an), 10).await.map(|_| Folge::Nichts),
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn adressen() { assert_eq!(adresse("/home/a/Zürich See+1.jpg"), "file:///home/a/Z%C3%BCrich%20See%2B1.jpg"); assert_eq!(portal::pfad(&adresse("/a/50 % #1?.txt")).as_deref(), Some("/a/50 % #1?.txt")) }
    #[test] fn reihenfolge() { let t = |n: &str, g| Telefon { name: n.into(), id: n.into(), gekoppelt: g, ..Default::default() }; let mut v = vec![t("b", false), t("z", true), t("a", false)]; ordnen(&mut v); assert_eq!(v.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["z", "a", "b"]) }
}
