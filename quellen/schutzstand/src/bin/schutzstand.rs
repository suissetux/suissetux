// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `schutzstand`: gibt den Stand von AppArmor und Antivirenprogrammen als JSON aus. Als root liest es selbst, sonst fragt es den Dienst.
#![forbid(unsafe_code)]
fn main() {
    if std::env::args().len() > 1 { eprintln!("schutzstand: gibt den Stand von AppArmor und Antivirenprogrammen als JSON aus und nimmt keine Angaben an"); std::process::exit(2) }
    let r = tokio::runtime::Builder::new_current_thread().enable_all().build().map(|l| l.block_on(async {
        let c = tokio::time::timeout(std::time::Duration::from_secs(5), zbus::Connection::system()).await.ok().and_then(|c| c.map_err(|e| eprintln!("Systembus: {e}")).ok()); schutzstand::bus::bericht(c.as_ref()).await
    }));
    match r.map_err(|e| e.to_string()).and_then(|b| serde_json::to_string_pretty(&b).map_err(|e| e.to_string())) { Ok(t) => { use std::io::Write; if writeln!(std::io::stdout(), "{t}").is_err() { std::process::exit(1) } } Err(e) => { eprintln!("schutzstand: {e}"); std::process::exit(1) } }
}
