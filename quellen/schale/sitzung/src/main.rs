// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startet die Sitzung „suissetux“ (Aufruf durch SDDM) und wartet, bis sie endet.
//!
//! Alles Weitere läuft als systemd-Benutzerdienst. Darum gilt `/etc/environment.d`, abgestürzte Teile
//! starten neu, und beim Abmelden räumt systemd alles weg.
/// Die Meldungen landen in einer Datei im persönlichen Ordner. Ist das Laufwerk voll, bräche das `eprintln!` von Rust dieses Programm ab, und niemand käme mehr auf den Desktop, um Platz zu schaffen
macro_rules! eprintln { ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stderr(), $($t)*); }} }
mod kapsel;
mod ordner;
use futures_util::StreamExt;
use std::{collections::HashMap, time::{Duration, Instant}};
use zbus::{Connection, proxy, zvariant::OwnedObjectPath};

const ZIEL: &str = "suissetux-sitzung.target";
const KWIN: &str = "plasma-kwin_wayland.service";
/// Endet KWin so früh, kam die Oberfläche nie richtig hoch
const FRUEH: Duration = Duration::from_secs(25);
/// Ausweichstufe: alles vom Prozessor zeichnen lassen
const OHNE_GPU: [&str; 3] = ["KWIN_COMPOSE=Q", "LIBGL_ALWAYS_SOFTWARE=1", "SUISSETUX_AUSWEICHSTUFE=1"];
/// Diese Werte gehören zu genau dieser Anmeldung und gehen vor. Alles andere bestimmt environment.d.
const EIGENE: [&str; 9] = ["XDG_SESSION_", "XDG_SEAT", "XDG_VTNR", "XDG_CURRENT_DESKTOP", "XDG_MENU_PREFIX", "DESKTOP_SESSION", "KDE_", "LANG", "LC_"];
/// Reste einer früheren Sitzung
const RESTE: [&str; 14] = [kapsel::MERKMAL, "XKB_DEFAULT_LAYOUT", "XKB_DEFAULT_VARIANT", "XKB_DEFAULT_MODEL", "XKB_DEFAULT_OPTIONS", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "XAUTHORITY", "NOTIFY_SOCKET", "KWIN_COMPOSE", "LIBGL_ALWAYS_SOFTWARE", "SUISSETUX_AUSWEICHSTUFE", "XDG_ACTIVATION_TOKEN"];
/// Das trägt KWin beim Hochkommen ein. Bricht es ab, bleibt der Eintrag stehen, und jedes weitere KWin (auch das von Debian) hielte sich für ein Fenster in einem anderen Desktop: Der Bildschirm bliebe schwarz
const VON_KWIN: [&str; 6] = ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "XAUTHORITY", "NOTIFY_SOCKET", "XDG_ACTIVATION_TOKEN"];
/// Nur für diesen Prozess gültig
const NIE: [&str; 7] = ["_", "SHLVL", "PWD", "OLDPWD", "INVOCATION_ID", "JOURNAL_STREAM", "SYSTEMD_EXEC_PID"];

#[proxy(interface = "org.freedesktop.systemd1.Manager", default_service = "org.freedesktop.systemd1", default_path = "/org/freedesktop/systemd1")]
trait Verwalter {
    #[zbus(property)] fn environment(&self) -> zbus::Result<Vec<String>>;
    fn unset_and_set_environment(&self, weg: &[&str], neu: &[&str]) -> zbus::Result<()>;
    fn subscribe(&self) -> zbus::Result<()>;
    fn reset_failed(&self) -> zbus::Result<()>;
    fn start_unit(&self, name: &str, art: &str) -> zbus::Result<OwnedObjectPath>;
    fn stop_unit(&self, name: &str, art: &str) -> zbus::Result<OwnedObjectPath>;
    fn load_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;
    fn reload(&self) -> zbus::Result<()>;
}
#[proxy(interface = "org.freedesktop.systemd1.Unit", default_service = "org.freedesktop.systemd1")]
trait Einheit {
    #[zbus(property(emits_changed_signal = "false"))] fn active_state(&self) -> zbus::Result<String>;
    #[zbus(property(emits_changed_signal = "false"))] fn active_enter_timestamp(&self) -> zbus::Result<u64>;
    #[zbus(property(emits_changed_signal = "false"))] fn job(&self) -> zbus::Result<(u32, OwnedObjectPath)>;
}

#[proxy(interface = "org.freedesktop.locale1", default_service = "org.freedesktop.locale1", default_path = "/org/freedesktop/locale1")]
trait Tastatur {
    #[zbus(property, name = "X11Layout")] fn layout(&self) -> zbus::Result<String>;
    #[zbus(property, name = "X11Model")] fn modell(&self) -> zbus::Result<String>;
    #[zbus(property, name = "X11Variant")] fn variante(&self) -> zbus::Result<String>;
    #[zbus(property, name = "X11Options")] fn optionen(&self) -> zbus::Result<String>;
}
/// Tastatur des Systems, dieselbe wie beim Anmelden. Eine eigene Wahl in ~/.config/kxkbrc geht in KWin vor.
async fn tastatur() -> zbus::Result<Vec<String>> {
    let c = Connection::system().await?; let t = TastaturProxy::new(&c).await?;
    Ok(tastaturwerte(&t.layout().await?, &t.variante().await?, &t.modell().await?, &t.optionen().await?))
}
fn tastaturwerte(layout: &str, variante: &str, modell: &str, optionen: &str) -> Vec<String> {
    if layout.is_empty() { return vec![] }
    [("LAYOUT", layout), ("VARIANT", variante), ("MODEL", modell), ("OPTIONS", optionen)].iter().filter(|(_, w)| !w.is_empty()).map(|(n, w)| format!("XKB_DEFAULT_{n}={w}")).collect()
}

/// Wählt aus der Umgebung der Anmeldung, was in die Benutzerdienste gehört
fn auswahl(eigen: impl Iterator<Item = (String, String)>, dort: &[String]) -> Vec<String> {
    let da: HashMap<&str, &str> = dort.iter().filter_map(|z| z.split_once('=')).collect();
    let mut v: Vec<String> = eigen.filter(|(n, _)| !NIE.contains(&n.as_str()) && !RESTE.contains(&n.as_str()) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .filter(|(n, w)| match da.get(n.as_str()) { None => true, Some(a) => a != w && EIGENE.iter().any(|e| n.starts_with(e)) })
        .map(|(n, w)| format!("{n}={w}")).collect();
    v.sort(); v
}
/// Sprach- und Regionswerte einer früheren Anmeldung, die es heute nicht mehr gibt: Sonst gälte nach einem Wechsel die alte Region weiter
fn alte_sprache(eigen: &[String], dort: &[String]) -> Vec<String> {
    if !eigen.iter().any(|n| n == "LANG") { return vec![] }
    dort.iter().filter_map(|z| z.split_once('=')).map(|(n, _)| n).filter(|n| (n.starts_with("LC_") || *n == "LANGUAGE") && !eigen.iter().any(|e| e == n)).map(str::to_string).collect()
}
async fn zustand(c: &Connection, m: &VerwalterProxy<'_>, name: &str) -> zbus::Result<String> {
    let e = EinheitProxy::builder(c).path(m.load_unit(name).await?)?.cache_properties(zbus::proxy::CacheProperties::No).build().await?;
    let z = e.active_state().await?;
    // Ein eben erst eingereihter Start meldet noch „inactive“, das ist kein Ende
    Ok(if z == "inactive" && e.job().await?.0 != 0 { "wartet".into() } else { z })
}
fn beendet(z: &str) -> bool { z == "inactive" || z == "failed" }
/// Wartet, bis das Ziel steht oder endet. Signale wecken sofort, der Takt fängt verlorene Signale auf.
async fn warten(c: &Connection, m: &VerwalterProxy<'_>, name: &str, bis: impl Fn(&str) -> bool, hoechstens: Option<Duration>) -> zbus::Result<bool> {
    let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.freedesktop.systemd1")?.interface("org.freedesktop.systemd1.Manager")?.member("JobRemoved")?.build();
    let mut signale = zbus::MessageStream::for_match_rule(regel, c, Some(64)).await?; let ende = hoechstens.map(|h| Instant::now() + h);
    loop {
        if bis(&zustand(c, m, name).await?) { return Ok(true) } if ende.is_some_and(|e| Instant::now() > e) { return Ok(false) }
        let takt = if ende.is_some() { Duration::from_millis(500) } else { Duration::from_secs(20) };
        tokio::select! { _ = signale.next() => {}, _ = tokio::time::sleep(takt) => {} }
    }
}
/// Beendet Ziel und KWin und wartet auf beide. Ein KWin von früher hält eine tote Sitzung fest: Bliebe es am Leben, bekäme die neue Anmeldung kein Bild.
async fn stoppen(c: &Connection, m: &VerwalterProxy<'_>) {
    for (name, zeit) in [(ZIEL, 15), ("graphical-session.target", 5), (KWIN, 15)] { if m.stop_unit(name, "replace").await.is_ok() { let _ = warten(c, m, name, beendet, Some(Duration::from_secs(zeit))).await; } }
}

/// Jeder Versuch beginnt ohne Spuren des vorigen
async fn starten(m: &VerwalterProxy<'_>) -> zbus::Result<()> { m.unset_and_set_environment(&VON_KWIN, &[]).await?; let _ = m.reset_failed().await; m.start_unit(ZIEL, "replace").await.map(|_| ()) }

const GEHEIM: &str = "org.freedesktop.secrets.service";
/// Legt den Dienst von KWallet vor; `true`, wenn sich etwas geändert hat
fn geheimdienst(ziel: &std::path::Path, quelle: &std::path::Path) -> std::io::Result<bool> {
    let neu = std::fs::read(quelle.join(GEHEIM))?; let d = ziel.join(GEHEIM); if std::fs::read(&d).is_ok_and(|a| a == neu) { return Ok(false) } std::fs::create_dir_all(ziel)?; std::fs::write(d, neu)?; Ok(true)
}
async fn sitzung(neu_gewuenscht: bool) -> zbus::Result<()> {
    if let Some(h) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        let k = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| h.join(".config"));
        if let Err(e) = ordner::anlegen(&h, &k, &ordner::sprache()) { eprintln!("suissetux-sitzung: Ordner: {e}") }
        let d = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| h.join(".local/share"));
        // Bei der Anmeldung ist noch kein Handy verbunden
        if let Err(e) = kern::orte::handys_weg(&[]) { eprintln!("suissetux-sitzung: Handys: {e}") }
        if let Err(e) = ordner::seitenleiste(&h, &k, &d).and_then(|_| ordner::arbeitsplatz(&d, &ordner::sprache())).and_then(|_| ordner::ohne_zuletzt(&d)) { eprintln!("suissetux-sitzung: Seitenleiste: {e}") }
    }
    let c = Connection::session().await?; let m = VerwalterProxy::new(&c).await?; m.subscribe().await?;
    // Reste einer Sitzung, die nicht sauber endete
    if !beendet(&zustand(&c, &m, ZIEL).await?) || !beendet(&zustand(&c, &m, KWIN).await?) { stoppen(&c, &m).await }
    let dort = m.environment().await?; let alt = alte_sprache(&std::env::vars_os().filter_map(|(n, _)| n.into_string().ok()).collect::<Vec<_>>(), &dort); let mut neu = auswahl(std::env::vars(), &dort);
    match tokio::time::timeout(Duration::from_secs(4), tastatur()).await { Ok(Ok(t)) => neu.extend(t), Ok(Err(e)) => eprintln!("suissetux-sitzung: Tastatur: {e}"), Err(_) => eprintln!("suissetux-sitzung: Tastatur: keine Antwort") }
    let mut neu: Vec<&str> = neu.iter().map(String::as_str).collect();
    m.unset_and_set_environment(&RESTE.iter().copied().chain(alt.iter().map(String::as_str)).collect::<Vec<_>>(), &neu).await?;
    // Dienste, die der D-Bus selbst startet, sehen dieselben Werte
    let karte = |v: &[&str]| -> HashMap<String, String> { v.iter().filter_map(|z| z.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect() };
    let dbus = zbus::fdo::DBusProxy::new(&c).await?; let k = karte(&neu);
    // Wer nach einem Passwortspeicher fragt, bekommt KWallet, auch wenn gnome-keyring dazukam (z. B. mit Claude Desktop). Dieser Ordner geht beim D-Bus allen anderen vor.
    if let Some(r) = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from) { match geheimdienst(&r.join("dbus-1/services"), std::path::Path::new("/usr/share/suissetux/dbus")) { Ok(true) => { let _ = dbus.reload_config().await; } Ok(false) => {} Err(e) => eprintln!("suissetux-sitzung: Passwortspeicher: {e}") } }
    let _ = dbus.update_activation_environment(k.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()).await;
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?; let mut hup = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup())?;
    let mut wahl = kapsel::Wahl::neu(neu_gewuenscht);
    loop { match wahl.naechste() {
        None => break,
        Some(k) => {
            wahl.vorbereiten(&m, &k).await; starten(&m).await?;
            let ende = tokio::select! { r = wahl.begleiten(&c, &m, &k) => r?, _ = term.recv() => kapsel::Ende::Gewollt, _ = hup.recv() => kapsel::Ende::Gewollt };
            wahl.beendet(&k, ende); if ende == kapsel::Ende::Gewollt { stoppen(&c, &m).await; return Ok(()) }
            if ende == kapsel::Ende::Normal { return m.unset_and_set_environment(&RESTE, &[]).await }
            stoppen(&c, &m).await;
        }
    } }
    // Ab hier das KWin von Debian, auch als letzter Rückweg
    wahl.vorbereiten_system(&m).await; let hinweis = wahl.hinweis().map(|t| tokio::spawn(kapsel::melden(c.clone(), t)));
    for stufe in 0..2 {
        let start = Instant::now(); starten(&m).await?;
        tokio::select! {
            r = async { warten(&c, &m, ZIEL, |z| z == "active" || beendet(z), Some(Duration::from_secs(90))).await?; warten(&c, &m, ZIEL, beendet, None).await } => { r?; }
            _ = term.recv() => { stoppen(&c, &m).await; return Ok(()) }
            _ = hup.recv() => { stoppen(&c, &m).await; return Ok(()) }
        }
        let gescheitert = zustand(&c, &m, KWIN).await? == "failed";
        if stufe > 0 || !gescheitert || start.elapsed() > FRUEH { break }
        eprintln!("suissetux-sitzung: KWin kam nicht hoch, neuer Versuch ohne Grafikkarte"); stoppen(&c, &m).await;
        neu.extend(OHNE_GPU); m.unset_and_set_environment(&[], &OHNE_GPU).await?;
    }
    if let Some(h) = hinweis { h.abort() } m.unset_and_set_environment(&RESTE, &[]).await
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") { println!("suissetux-sitzung {}", env!("CARGO_PKG_VERSION")); return }
    // „neu“: Sitzung „suissetux-neu“ mit dem abgeschlossenen KWin unter /opt. Ohne Angabe wie bisher das KWin von Debian
    let neu_gewuenscht = std::env::args().nth(1).as_deref() == Some("neu");
    let vorgabe = |n: &str, w: &str| if std::env::var_os(n).is_none_or(|v| v.is_empty()) { unsafe { std::env::set_var(n, w) } }; // noch ein einziger Faden
    // QT_WAYLAND_RECONNECT: Fenster überleben einen Neustart von KWin
    for (n, w) in [("XDG_CURRENT_DESKTOP", "SuisseTux:KDE"), ("XDG_SESSION_DESKTOP", "suissetux"), ("XDG_SESSION_TYPE", "wayland"), ("XDG_MENU_PREFIX", "suissetux-"), ("KDE_FULL_SESSION", "true"), ("KDE_SESSION_VERSION", "6"), ("QT_WAYLAND_RECONNECT", "1")] { vorgabe(n, w) }
    let r = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(zbus::Error::from).and_then(|r| r.block_on(sitzung(neu_gewuenscht)));
    // Immer mit 0 enden: SDDM hält den Rückgabewert 1 für eine falsche Anmeldung und zeigt dann keinen Anmeldebildschirm mehr
    if let Err(e) = r { eprintln!("suissetux-sitzung: {e}") }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn paare(v: &[(&str, &str)]) -> impl Iterator<Item = (String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>().into_iter() }
    #[test] fn environment_d_gewinnt() {
        let dort = ["EDITOR=kate".to_string(), "PATH=/a".into(), "LANG=C".into(), "XDG_VTNR=1".into()];
        let v = auswahl(paare(&[("EDITOR", "vi"), ("PATH", "/b"), ("LANG", "de_CH.UTF-8"), ("XDG_VTNR", "2"), ("NEU", "1")]), &dort); assert_eq!(v, ["LANG=de_CH.UTF-8", "NEU=1", "XDG_VTNR=2"]);
    }
    #[test] fn versuche_sind_getrennt() { assert!(VON_KWIN.iter().all(|n| RESTE.contains(n))); }
    #[test] fn keine_reste() { assert!(auswahl(paare(&[("WAYLAND_DISPLAY", "wayland-9"), ("DISPLAY", ":0"), ("SHLVL", "2"), ("BASH_FUNC_x%%", "() {}")]), &[]).is_empty()); }
    #[test] fn schweizer_tastatur() { assert_eq!(tastaturwerte("ch", "fr", "pc105", ""), ["XKB_DEFAULT_LAYOUT=ch", "XKB_DEFAULT_VARIANT=fr", "XKB_DEFAULT_MODEL=pc105"]); assert!(tastaturwerte("", "", "pc105", "").is_empty()); }
    #[test] fn alte_region_geht() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>(); let dort = v(&["LANG=de_CH.UTF-8", "LC_TIME=fr_FR.UTF-8", "LANGUAGE=fr", "LC_PAPER=de_CH.UTF-8", "EDITOR=kate"]);
        assert_eq!(alte_sprache(&v(&["LANG", "LC_PAPER"]), &dort), ["LC_TIME", "LANGUAGE"]); assert!(alte_sprache(&v(&["HOME"]), &dort).is_empty());
    }
    #[test] fn passwortspeicher_vorgelegt() {
        let o = std::env::temp_dir().join(format!("sitzung-{}", std::process::id())); let (q, z) = (o.join("q"), o.join("z/services")); std::fs::create_dir_all(&q).unwrap(); assert!(geheimdienst(&z, &q).is_err()); std::fs::write(q.join(GEHEIM), "a").unwrap();
        assert!(geheimdienst(&z, &q).unwrap()); assert!(!geheimdienst(&z, &q).unwrap()); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn enden() { assert!(beendet("failed") && beendet("inactive") && !beendet("activating") && !beendet("active") && !beendet("deactivating") && !beendet("wartet")); }
}
