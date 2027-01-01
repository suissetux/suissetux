// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Rechtsklick auf die Titelleiste: Der Fensterrahmen in KWin ruft hier an, die Oberfläche zeigt das Menü. Meldet sich niemand, zeigt KWin sein eigenes.
use super::*;
struct Dienst { ev: Ev, kraft: energie::Griff }
#[zbus::interface(name = "org.suissetux.Desktop")]
impl Dienst {
    /// Energiesparen von Hand blockieren, wie in der Taskleiste; die Einstellungen zeigen denselben Schalter
    async fn blockieren(&self, an: bool) -> zbus::fdo::Result<()> { self.kraft.blockieren(an).await.map_err(|e| zbus::fdo::Error::Failed(e.to_string())) }
    fn blockiert(&self) -> bool { self.kraft.blockiert() }
    /// Titel des Fensters (KWin macht gleiche Titel mit einer Nummer eindeutig) und Lage der Maus auf dem ganzen Arbeitsbereich
    fn titelmenue(&self, titel: &str, x: f64, y: f64) -> zbus::fdo::Result<()> {
        if !x.is_finite() || !y.is_finite() { return Err(zbus::fdo::Error::InvalidArgs("Lage".into())) }
        self.ev.send(Ereignis::Titelmenue(titel.to_string(), x as f32, y as f32)).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }
    // Programme mit Schutzprofil dürfen selbst nichts starten, was ohne Profil liefe. Sie bitten den Desktop, und er lässt nur diese wenigen Dinge zu
    /// Datei, Ordner oder Adresse mit dem dafür eingestellten Programm öffnen
    fn oeffnen(&self, adresse: &str) -> zbus::fdo::Result<()> { if !adresse_gut(adresse) { return Err(ungueltig()) } self.starten(vec!["xdg-open".into(), adresse.into()]) }
    /// Dateien mit einer installierten App öffnen
    fn oeffnen_mit(&self, app: String, dateien: Vec<String>) -> zbus::fdo::Result<()> { if app.is_empty() || dateien.is_empty() || dateien.len() > 2000 || !dateien.iter().all(|d| pfad_gut(d)) { return Err(ungueltig()) } self.senden(Ereignis::MitApp(app, dateien)) }
    /// Neues E-Mail; gesendet wird erst im Mailprogramm
    fn verfassen(&self, programm: &str, angaben: Vec<String>) -> zbus::fdo::Result<()> { if !post_gut(programm, &angaben) { return Err(ungueltig()) } self.starten(std::iter::once(programm.to_string()).chain(angaben).collect()) }
    /// Eine Seite der Einstellungen
    fn einstellungen(&self, seite: &str) -> zbus::fdo::Result<()> { if seite.is_empty() || !seite.chars().all(|c| c.is_ascii_lowercase() || c == '-') || seite.starts_with('-') { return Err(ungueltig()) } self.starten(vec!["suieinstellungen".into(), seite.into()]) }
    /// Freigabe von Sui-Scanner nach dem Anmelden von selbst starten
    async fn scannerfreigabe(&self, an: bool) -> zbus::fdo::Result<()> { if freigabe(&kern::konfig_ordner().join("systemd/user"), an).await { Ok(()) } else { Err(zbus::fdo::Error::Failed("systemctl".into())) } }
}
impl Dienst { fn senden(&self, e: Ereignis) -> zbus::fdo::Result<()> { self.ev.send(e).map_err(|e| zbus::fdo::Error::Failed(e.to_string())) } fn starten(&self, b: Vec<String>) -> zbus::fdo::Result<()> { self.senden(Ereignis::Befehl(b)) } }
fn ungueltig() -> zbus::fdo::Error { zbus::fdo::Error::InvalidArgs("nicht erlaubt".into()) }
fn sauber(t: &str) -> bool { !t.is_empty() && t.len() < 32_768 && !t.chars().any(char::is_control) }
fn pfad_gut(t: &str) -> bool { t.starts_with('/') && sauber(t) }
/// Ein ganzer Pfad oder eine Adresse mit Schema, nie etwas, das wie ein Schalter aussieht
fn adresse_gut(t: &str) -> bool { pfad_gut(t) || sauber(t) && t.split_once(':').is_some_and(|(s, r)| !r.is_empty() && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))) }
fn post_gut(programm: &str, a: &[String]) -> bool {
    if a.len() > 2000 || a.iter().any(|a| a.len() > 1_000_000 || a.contains('\0')) { return false }
    match programm {
        "thunderbird" => matches!(a, [s, _] if s == "-compose"),
        "xdg-email" => { let mut a = a.iter(); while let Some(s) = a.next() { match s.as_str() { "--utf8" => {} "--subject" | "--body" | "--cc" | "--bcc" => if a.next().is_none() { return false }, "--attach" => if !a.next().is_some_and(|p| pfad_gut(p)) { return false }, s => if s.starts_with('-') || s.is_empty() { return false } } } true }
        _ => false,
    }
}
/// Frühere Ausgaben schrieben die Unit selbst in den Ordner des Benutzers; jetzt liegt sie im Paket
async fn freigabe(o: &std::path::Path, an: bool) -> bool {
    const UNIT: &str = "suiscanner-freigabe.service"; let eigene = o.join(UNIT); let eigene = std::fs::read_to_string(&eigene).is_ok_and(|t| t.contains("Sui-Scanner Freigabe")).then_some(eigene);
    async fn ruf(a: &[&str]) -> bool { tokio::process::Command::new("systemctl").arg("--user").args(a).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().await.is_ok_and(|s| s.success()) }
    if !an || eigene.is_some() { let aus = ruf(&["disable", "--now", UNIT]).await; if let Some(e) = eigene { let _ = std::fs::remove_file(e); ruf(&["daemon-reload"]).await; } if !an { return aus } } ruf(&["enable", "--now", UNIT]).await
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Ein übernommenes Programm darf über den Desktop nichts Beliebiges starten
    #[test] fn nur_erlaubtes() {
        for (t, gut) in [("/home/a/Meine Scans", true), ("https://example.org/?a=b&c=--x", true), ("mailto:a@example.org", true), ("file:///home/a/x.pdf", true), ("--version", false), ("x.pdf", false), ("", false), ("https:", false), ("-a:b", false), ("/a\nb", false)] { assert_eq!(adresse_gut(t), gut, "{t}") }
        let p = |p: &str, a: &[&str]| post_gut(p, &a.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert!(p("thunderbird", &["-compose", "attachment='file:///x.pdf'"]) && p("xdg-email", &["--utf8", "--subject", "-Grüezi", "--body", "a\nb", "--cc", "a@example.org", "--attach", "/x/y.pdf", "c@example.org"]) && p("xdg-email", &[]));
        assert!(!p("thunderbird", &["--app", "/tmp/x"]) && !p("thunderbird", &["-compose", "a", "b"]) && !p("xdg-email", &["--attach", "y.pdf"]) && !p("xdg-email", &["--attach"]) && !p("xdg-email", &["--manual"]) && !p("sh", &["-c", "x"]));
    }
}
pub async fn beginnen(c: &Connection, kraft: energie::Griff, ev: Ev) -> Result<(), Fehler> { c.object_server().at("/Desktop", Dienst { ev, kraft }).await?; c.request_name("org.suissetux.Desktop").await?; Ok(()) }
/// Die Ein-/Aus-Taste am Gehäuse: PowerDevil bittet dann den Desktop, nachzufragen. Diese Stelle besetzt sonst Plasma.
struct Abfrage { ev: Ev }
#[zbus::interface(name = "org.kde.LogoutPrompt")]
impl Abfrage {
    #[zbus(name = "promptLogout")] fn abmelden(&self) { let _ = self.ev.send(Ereignis::Taste("ende".into())); }
    #[zbus(name = "promptShutDown")] fn ausschalten(&self) { let _ = self.ev.send(Ereignis::Taste("ausschalten".into())); }
    #[zbus(name = "promptReboot")] fn neustart(&self) { let _ = self.ev.send(Ereignis::Taste("neustart".into())); }
    #[zbus(name = "promptAll")] fn alles(&self) { let _ = self.ev.send(Ereignis::Taste("ausschalten".into())); }
}
pub async fn abfrage(c: &Connection, ev: Ev) -> Result<(), Fehler> { c.object_server().at("/LogoutPrompt", Abfrage { ev }).await?; c.request_name("org.kde.LogoutPrompt").await?; Ok(()) }
/// Umgeklappte und abgenommene Geräte: KWin meldet den Tablet-Modus
pub async fn tablet(c: &Connection) -> Result<(), Fehler> {
    beobachten(c, &["type='signal',sender='org.kde.KWin',interface='org.kde.KWin.TabletModeManager'", "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.kde.KWin'"], None, || { let c = c.clone(); async move {
        let Ok(w) = alle_werte(&c, "org.kde.KWin", "/org/kde/KWin", "org.kde.KWin.TabletModeManager").await else { return };
        if crate::thema::finger(wert(&w, "tabletMode").unwrap_or(false)) { protokoll("Tablet-Modus", c.call_method(Some("org.kde.KWin"), "/KWin", Some("org.kde.KWin"), "reconfigure", &()).await.map(|_| ()).map_err(Into::into)) }
    } }).await
}
