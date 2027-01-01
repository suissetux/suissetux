// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was die beiden Helfer im Hintergrund (Treiber, KWin) gemeinsam haben: Sie geben ihre Aufträge an den Dienst von Sui-Software und warten auf das Ergebnis
use kern::{BUS, PFAD, SCHNITTSTELLE, auftrag::{Art, Ergebnis, Grund, Stand as Lauf}};
use std::time::Duration;
use zbus::{Connection, Variant};

async fn ruf<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, m: &str, b: &B) -> Result<String, String> {
    c.call_method(Some(BUS), PFAD, Some(SCHNITTSTELLE), m, b).await.map_err(|e| e.to_string())?.body().deserialize::<String>().map_err(|e| e.to_string())
}
/// Wartet, solange das Fenster oder ein anderer Auftrag dran ist
pub async fn geduldig<T: serde::de::DeserializeOwned, B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, m: &str, b: &B) -> Result<T, Grund> {
    for _ in 0..720 {
        let r = ruf(c, m, b).await.map_err(|e| { eprintln!("{m}: {e}"); Grund::Fehlgeschlagen })?;
        match serde_json::from_str::<Result<T, Grund>>(&r).unwrap_or(Err(Grund::Fehlgeschlagen)) { Err(Grund::Beschaeftigt) => tokio::time::sleep(Duration::from_secs(5)).await, r => return r }
    }
    Err(Grund::Beschaeftigt)
}
pub async fn ausfuehren(c: &Connection, art: Art, pakete: &[&str]) -> Ergebnis { ausfuehren_mit(c, art, pakete, Duration::from_secs(2), |_| {}).await }
/// Wie `ausfuehren`; `melde` sieht jeden Zwischenstand. Steht das Laden drei Minuten still, wird es abgebrochen
pub async fn ausfuehren_mit(c: &Connection, art: Art, pakete: &[&str], takt: Duration, melde: impl Fn(&Lauf)) -> Ergebnis {
    let leer = |g| Ergebnis { gut: false, grund: Some(g), einzelheiten: String::new(), quellen: Vec::new() };
    let nichts: [&str; 0] = [];
    let n: u64 = match geduldig(c, "Ausfuehren", &(art.name(), pakete, &nichts[..])).await { Ok(n) => n, Err(g) => return leer(g) };
    let (mut zuletzt, mut seit) = (Lauf::default(), std::time::Instant::now());
    loop {
        tokio::time::sleep(takt).await;
        // Während sich der Dienst selbst erneuert, antwortet er kurz nicht
        let Some(s) = ruf(c, "Stand", &()).await.ok().and_then(|t| serde_json::from_str::<Lauf>(&t).ok()) else { continue };
        if s.nummer != n { return leer(Grund::Fehlgeschlagen) }
        if let Some(e) = s.ergebnis { return e }
        melde(&s);
        if s != zuletzt { (zuletzt, seit) = (s, std::time::Instant::now()) } else if s.schritt == kern::auftrag::Schritt::Laden && seit.elapsed() > Duration::from_secs(180) { let _ = c.call_method(Some(BUS), PFAD, Some(SCHNITTSTELLE), "Abbrechen", &()).await; seit = std::time::Instant::now() }
    }
}
/// Verbindung, bei der jedes Megabyte zählt (Handy als Zugangspunkt)
pub async fn getaktet(c: &Connection) -> bool {
    let r = c.call_method(Some("org.freedesktop.NetworkManager"), "/org/freedesktop/NetworkManager", Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.NetworkManager", "Metered")).await;
    r.ok().and_then(|m| m.body().deserialize::<Variant>().ok().and_then(|v| u32::try_from(v).ok())).is_some_and(|m| m == 1 || m == 3)
}
/// Die Listen lädt sonst apt täglich; hier nur nachhelfen. `None`: Es ging nicht, sonst die Quellen, die nicht gingen
pub async fn listen(c: &Connection, aelter: Duration) -> Option<Vec<String>> {
    if kern::apt::zuletzt_geprueft().and_then(|z| z.elapsed().ok()).is_some_and(|d| d <= aelter) { return Some(Vec::new()) }
    let e = ausfuehren(c, Art::Auffrischen, &[]).await;
    if !e.gut { println!("Listen: {:?}", e.grund) }
    e.gut.then_some(e.quellen)
}
