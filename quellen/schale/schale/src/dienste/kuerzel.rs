// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Globale Tasten über den Kürzeldienst, der in KWin steckt (org.kde.kglobalaccel)
use super::*;
use futures_lite::StreamExt;
use zbus::zvariant::OwnedObjectPath;
const D: &str = "org.kde.kglobalaccel"; const P: &str = "/kglobalaccel"; const I: &str = "org.kde.KGlobalAccel"; const TEIL: &str = "suissetux";
/// Die Taste Meta für sich (Key_Meta). Nur der Zusatz META liesse sich zwar anmelden, geht beim Speichern aber verloren
const META_ALLEIN: i32 = 0x0100_0022; const META: i32 = 0x1000_0000; const STRG: i32 = 0x0400_0000; const ALT: i32 = 0x0800_0000;
/// Kennung, Anzeigename, Tasten (Zahlen von Qt)
const TASTEN: &[(&str, &str, &[i32])] = &[
    ("start", "Startmenü", &[META_ALLEIN, ALT | 0x0100_0030]), ("schnell", "Schnelleinstellungen", &[META | 0x41]), ("mitteilungen", "Mitteilungen", &[META | 0x4e]), ("dateien", "Dateien", &[META | 0x45]), ("einstellungen", "Einstellungen", &[META | 0x49]), ("suchen", "Suchen", &[META | 0x53]), ("zwischenablage", "Zwischenablage", &[META | 0x56]), ("ende", "Abmelden", &[STRG | ALT | 0x0100_0007]), ("systemmonitor", "Laufende Programme", &[STRG | 0x0200_0000 | 0x0100_0000]),
    // Taste mit dem Taschenrechner: Key_Calculator, bei älterer Zuordnung Key_Launch1
    ("rechner", "Rechner", &[0x0100_00cb, 0x0100_00a3]),
    ("lauter", "Lauter", &[0x0100_0072]), ("leiser", "Leiser", &[0x0100_0070]), ("stumm", "Stumm", &[0x0100_0071]), ("mikrofon", "Mikrofon", &[0x0100_0113]),
    ("abspielen", "Abspielen", &[0x0100_0080, 0x0100_0086]), ("anhalten", "Anhalten", &[0x0100_0081]), ("vorher", "Vorheriges Stück", &[0x0100_0082]), ("nachher", "Nächstes Stück", &[0x0100_0083]),
];
pub async fn laufen(c: &Connection, ev: Ev) -> Result<(), Fehler> {
    let mut s = zbus::MessageStream::for_match_rule("type='signal',sender='org.kde.kglobalaccel',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed',arg0='suissetux'", c, None).await?;
    // KWin kann beim Start noch nicht bereit sein
    for i in 0..40 { match anmelden(c).await { Ok(()) => break, Err(e) if i == 39 => return Err(e), Err(_) => tokio::time::sleep(Duration::from_millis(500)).await } }
    while let Some(Ok(m)) = s.next().await {
        let Ok((_, a, _)) = m.body().deserialize::<(String, String, i64)>() else { continue };
        let mpris = match a.as_str() { "abspielen" => "PlayPause", "anhalten" => "Stop", "vorher" => "Previous", "nachher" => "Next", _ => { let _ = ev.send(Ereignis::Taste(a)); continue } };
        let c = c.clone(); tokio::spawn(async move { protokoll("Wiedergabe", wiedergabe(&c, mpris).await) });
    }
    Ok(())
}
async fn anmelden(c: &Connection) -> Result<(), Fehler> {
    for (id, name, tasten) in TASTEN {
        let a = vec![TEIL, id, "SuisseTux", name]; let folge: Vec<(Vec<i32>,)> = tasten.iter().map(|t| (vec![*t, 0, 0, 0],)).collect();
        c.call_method(Some(D), P, Some(I), "doRegister", &(&a,)).await?;
        // 8 = Vorgabe merken, 2 = aktiv; hat der Benutzer etwas anderes gewählt, bleibt es dabei
        c.call_method(Some(D), P, Some(I), "setShortcutKeys", &(&a, &folge, 8u32 | 2)).await?; c.call_method(Some(D), P, Some(I), "setShortcutKeys", &(&a, &folge, 2u32)).await?;
    }
    let _: OwnedObjectPath = c.call_method(Some(D), P, Some(I), "getComponent", &(TEIL,)).await?.body().deserialize()?; Ok(())
}
/// Kürzel von KWin auslösen, z. B. Fenster an die linke Hälfte
pub async fn kwin(c: &Connection, name: &str) -> Result<(), Fehler> { c.call_method(Some(D), "/component/kwin", Some("org.kde.kglobalaccel.Component"), "invokeShortcut", &(name,)).await?; Ok(()) }
async fn wiedergabe(c: &Connection, was: &str) -> Result<(), Fehler> {
    let n: Vec<String> = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "ListNames", &()).await?.body().deserialize()?; let mut ziel = None;
    // Zuerst, was gerade spielt
    for n in n.into_iter().filter(|n| n.starts_with("org.mpris.MediaPlayer2.")) { let s = alle_werte(c, &n, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player").await.ok().and_then(|w| wert::<String>(&w, "PlaybackStatus")).unwrap_or_default(); if s == "Playing" { ziel = Some(n); break } if s == "Paused" || ziel.is_none() { ziel = Some(n) } }
    if let Some(z) = ziel { c.call_method(Some(z.as_str()), "/org/mpris/MediaPlayer2", Some("org.mpris.MediaPlayer2.Player"), was, &()).await?; } Ok(())
}
