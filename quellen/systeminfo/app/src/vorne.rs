// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Das eigene Fenster nach vorne holen, auch wenn es minimiert ist. Unter Wayland kann das nur der Fensterverwalter: KWin bekommt ein winziges Skript und vergisst es gleich wieder.
//! Gemeinsam für Sui-Systeminfo, Sui-Software, Einstellungen und Willkommen (`#[path]`).
use std::{os::unix::fs::OpenOptionsExt, sync::atomic::{AtomicU32, Ordering::SeqCst}, time::Duration};
const DIENST: &str = "org.kde.KWin"; const SKRIPTE: &str = "org.kde.kwin.Scripting";
static NUMMER: AtomicU32 = AtomicU32::new(1);
fn vorne_skript(pid: u32) -> String { format!("for (const w of workspace.windowList()) if (w.pid === {pid} && w.normalWindow) {{ w.minimized = false; workspace.activeWindow = w; }}\n") }
/// Alle gewöhnlichen Fenster dieses Prozesses, das zuletzt benutzte zuvorderst
pub async fn vorne() { let _ = tokio::time::timeout(Duration::from_millis(1500), ausfuehren(&vorne_skript(std::process::id()))).await; }
pub async fn ausfuehren(skript: &str) -> zbus::Result<()> {
    use std::io::Write; let name = format!("suissetux-{}-{}", std::process::id(), NUMMER.fetch_add(1, SeqCst)); let Some(o) = std::env::var_os("XDG_RUNTIME_DIR") else { return Err(zbus::Error::Unsupported) }; let p = std::path::PathBuf::from(o).join(format!("{name}.js")); let _ = std::fs::remove_file(&p);
    let io = |e: std::io::Error| zbus::Error::InputOutput(std::sync::Arc::new(e)); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&p).and_then(|mut d| d.write_all(skript.as_bytes())).map_err(io)?;
    let r = async {
        let c = zbus::Connection::session().await?; let nr: i32 = c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "loadScript", &(p.to_string_lossy().as_ref(), &name)).await?.body().deserialize()?; if nr < 0 { return Err(zbus::Error::Unsupported) }
        let r = c.call_method(Some(DIENST), format!("/Scripting/Script{nr}").as_str(), Some("org.kde.kwin.Script"), "run", &()).await; let _ = c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "unloadScript", &(&name,)).await; r.map(|_| ())
    }.await; let _ = std::fs::remove_file(&p); r
}
