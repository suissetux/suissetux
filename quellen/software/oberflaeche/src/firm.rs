// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Firmware einspielen. fwupd fragt selbst nach dem Passwort, wenn es nötig ist, und prüft Unterschrift und Stromversorgung.
use crate::flat::Lage;
use iced::futures::{SinkExt, Stream, channel::mpsc};
use std::{process::Stdio, time::Duration};

const FW: &str = "org.freedesktop.fwupd";
async fn prozent(c: &zbus::Connection) -> Option<f32> {
    let m = c.call_method(Some(FW), "/", Some("org.freedesktop.DBus.Properties"), "Get", &(FW, "Percentage")).await.ok()?;
    u32::try_from(m.body().deserialize::<zbus::Variant>().ok()?).ok().filter(|p| (1..=100).contains(p)).map(|p| p as f32 / 100.0)
}
/// Ein Gerät erneuern. Neu gestartet wird nie von selbst.
pub fn einspielen(id: String) -> impl Stream<Item = Lage> {
    iced::stream::channel(32, async move |mut aus: mpsc::Sender<Lage>| {
        let r = lauf(&id, &mut aus).await;
        let _ = aus.send(Lage::Fertig(r)).await;
    })
}
async fn lauf(id: &str, aus: &mut mpsc::Sender<Lage>) -> Result<(), String> {
    if !kern::firmware::kennung(id) { return Err(kern::sprache::t("Kennung ungültig").into()) }
    let k = tokio::process::Command::new("/usr/bin/fwupdmgr").args(["update", id, "-y", "--no-reboot-check", "--no-unreported-check", "--no-metadata-check", "--no-remote-check"]).env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let bus = zbus::Connection::system().await.ok();
    let mut ende = std::pin::pin!(k.wait_with_output());
    let o = loop {
        match tokio::time::timeout(Duration::from_millis(400), &mut ende).await {
            Ok(o) => break o.map_err(|e| e.to_string())?,
            Err(_) => if let Some(c) = &bus { let _ = aus.send(Lage::Anteil(prozent(c).await)).await; }
        }
    };
    if o.status.success() { return Ok(()) }
    let t = format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let z: Vec<&str> = t.lines().map(|z| z.rsplit('\r').next().unwrap_or(z).trim()).filter(|z| !z.is_empty()).collect();
    Err(z[z.len().saturating_sub(12)..].join("\n"))
}
