// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Im Vordergrund halten“: Unter Wayland kann das nur der Fensterverwalter. KWin bekommt ein winziges Skript, das genau dieses Fenster
//! (eigene Prozessnummer und Klasse) nach vorne setzt, und vergisst es gleich wieder.
use std::os::unix::fs::OpenOptionsExt;
use zbus::Connection;
const DIENST: &str = "org.kde.KWin"; const SKRIPTE: &str = "org.kde.kwin.Scripting";
/// Läuft KWin mit Skripten? Sonst gibt es den Knopf nicht.
pub async fn da() -> bool { let f = async { let c = Connection::session().await?; c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "isScriptLoaded", &("suicalc",)).await }; tokio::time::timeout(std::time::Duration::from_secs(2), f).await.is_ok_and(|r| r.is_ok()) }
/// Auch die Grösse setzt KWin: Verkleinert sich das Fenster selbst, erfährt iced 0.14 unter Wayland nichts davon und zeichnet verzerrt weiter.
/// Die rechte obere Ecke bleibt stehen, der Knopf also unter dem Mauszeiger; über den Rand des Bildschirms geht nichts hinaus.
fn skript(pid: u32, an: bool, (breite, hoehe): (u32, u32), voll: bool) -> String {
    format!("for (const w of workspace.windowList()) if (w.pid === {pid} && String(w.resourceClass) === \"suicalc\") {{
    w.keepAbove = {an}; w.setMaximize(false, false);
    const g = w.frameGeometry, c = w.clientGeometry, a = workspace.clientArea(KWin.MaximizeArea, w), b = {breite} + g.width - c.width, h = {hoehe} + g.height - c.height;
    w.frameGeometry = {{ x: Math.max(a.x, Math.min(g.x + g.width - b, a.x + a.width - b)), y: Math.max(a.y, Math.min(g.y, a.y + a.height - h)), width: b, height: h }};{}
}}\n", if voll { " w.setMaximize(true, true);" } else { "" })
}
/// `inhalt`: neue Grösse ohne Titelleiste, in Punkten von KWin; `voll`: danach den Bildschirm füllen
pub async fn obenauf(an: bool, inhalt: (u32, u32), voll: bool) -> bool { tokio::time::timeout(std::time::Duration::from_secs(3), setzen(an, inhalt, voll)).await.is_ok_and(|r| r.is_ok()) }
async fn setzen(an: bool, inhalt: (u32, u32), voll: bool) -> zbus::Result<()> {
    use std::io::Write; let pid = std::process::id(); let name = format!("suicalc-{pid}"); let Some(o) = std::env::var_os("XDG_RUNTIME_DIR") else { return Err(zbus::Error::Unsupported) }; let p = std::path::PathBuf::from(o).join(format!("{name}.js")); let _ = std::fs::remove_file(&p);
    let io = |e: std::io::Error| zbus::Error::InputOutput(std::sync::Arc::new(e)); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&p).and_then(|mut d| d.write_all(skript(pid, an, inhalt, voll).as_bytes())).map_err(io)?;
    let r = async {
        let c = Connection::session().await?; let _ = c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "unloadScript", &(&name,)).await; let nr: i32 = c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "loadScript", &(p.to_string_lossy().as_ref(), &name)).await?.body().deserialize()?; if nr < 0 { return Err(zbus::Error::Unsupported) }
        let r = c.call_method(Some(DIENST), format!("/Scripting/Script{nr}").as_str(), Some("org.kde.kwin.Script"), "run", &()).await; let _ = c.call_method(Some(DIENST), "/Scripting", Some(SKRIPTE), "unloadScript", &(&name,)).await; r.map(|_| ())
    }.await; let _ = std::fs::remove_file(&p); r
}
