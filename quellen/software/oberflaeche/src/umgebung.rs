// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Umgebung: Aussehen des Desktops, Grafik, Starten von Apps, Neustart
use std::{collections::HashMap, path::{Path, PathBuf}, time::{Duration, SystemTime}};
use zbus::{Connection, Variant};

fn xdg(name: &str, sonst: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into())).join(sonst))
}
/// `tempo`: Faktor für alle Dauern (0 = keine Bewegung, 1 = normal). `text`: Vergrösserung von allem, 1 = 100 %
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aussehen { pub dunkel: bool, /// Kennung des Designs
    pub design: &'static str, pub symbole: symbole::Wahl, pub tempo: f32, pub text: f32, /// Erinnert der Desktop an wartende Updates?
    pub erinnern: bool }
fn datei() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config").join("suissetux/desktop.toml") }
pub fn aussehen_stand() -> Option<SystemTime> { std::fs::metadata(datei()).and_then(|m| m.modified()).ok() }
pub fn aussehen() -> Aussehen { aussehen_aus(&std::fs::read_to_string(datei()).unwrap_or_default()) }
fn aussehen_aus(t: &str) -> Aussehen {
    let v = toml::from_str::<toml::Table>(t).unwrap_or_default();
    // Gleiche Regeln wie `Tempo` und `textgroesse` in quellen/schale/kern/src/einstellungen.rs
    let tempo = if v.get("animationen").and_then(|x| x.as_bool()) == Some(false) { 0.0 } else { match v.get("tempo").and_then(|x| x.as_str()) { Some("sehr_schnell") => 0.25, Some("schnell") => 0.5, Some("vollstaendig") => 1.5, _ => 1.0 } };
    let text = v.get("textgroesse").and_then(|x| x.as_integer()).unwrap_or(100).clamp(90, 200) as f32 / 100.0;
    // Dazu die eigene Grösse der Programme (`Schrift::faktor`)
    let programme = v.get("schriften").and_then(|x| x.get("programme")).and_then(|x| x.get("groesse")).and_then(|x| x.as_integer()).unwrap_or(100).clamp(80, 150) as f32 / 100.0;
    let text = text * programme;
    let wort = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default(); let symbole = symbole::Wahl::aus(wort("symbolsatz"), wort("ordnerfarbe"), wort("design"));
    Aussehen { dunkel: v.get("thema").and_then(|x| x.as_str()) == Some("dunkel"), design: designs::finden(v.get("design").and_then(|x| x.as_str()).unwrap_or_default()).id, symbole, tempo, text, erinnern: v.get("update_erinnerung").and_then(|x| x.as_bool()).unwrap_or(true) }
}
/// Dieselbe Sperre wie `einstellungen::sperren` in quellen/schale/kern: Andere Programme ändern die Datei vielleicht gerade auch
fn sperren(o: &Path) -> Option<std::fs::File> { let f = std::fs::File::open(o).ok()?; for _ in 0..100 { match f.try_lock() { Ok(()) => return Some(f), Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(10)), Err(_) => return None } } None }
/// Nur dieses eine Feld ändern: In derselben Datei stehen alle Einstellungen des Desktops
fn erinnern_in(t: &str, an: bool) -> Option<String> { let mut v: toml::Table = toml::from_str(t).ok()?; v.insert("update_erinnerung".into(), an.into()); toml::to_string_pretty(&v).ok() }
pub fn erinnern(an: bool) -> std::io::Result<()> {
    let d = datei(); let _sperre = d.parent().and_then(|o| { std::fs::create_dir_all(o).ok()?; sperren(o) }); let t = match std::fs::read_to_string(&d) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(e) => return Err(e) };
    let neu = erinnern_in(&t, an).ok_or(std::io::ErrorKind::InvalidData)?; let neben = d.with_extension(format!("toml.{}", std::process::id())); std::fs::write(&neben, neu)?; std::fs::rename(neben, d)
}
/// Gewählte Schriftarten für Programme und Code; leer heisst Standard
pub fn schriften() -> (String, String) { schriften_aus(&std::fs::read_to_string(datei()).unwrap_or_default()) }
fn schriften_aus(t: &str) -> (String, String) {
    let v = toml::from_str::<toml::Table>(t).unwrap_or_default();
    let art = |b: &str| v.get("schriften").and_then(|x| x.get(b)).and_then(|x| x.get("art")).and_then(|x| x.as_str()).unwrap_or_default().trim().to_string();
    (art("programme"), art("code"))
}
/// Meldet sich nur, wenn sich am Aussehen des Desktops wirklich etwas geändert hat
pub fn aenderungen() -> impl iced::futures::Stream<Item = Aussehen> {
    iced::stream::channel(4, async move |mut aus: iced::futures::channel::mpsc::Sender<Aussehen>| {
        use iced::futures::SinkExt;
        let (mut stand, mut a) = (aussehen_stand(), aussehen());
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let s = aussehen_stand();
            if s == stand { continue }
            stand = s;
            let neu = aussehen();
            if neu != a { a = neu; if aus.send(neu).await.is_err() { return } }
        }
    })
}

/// Meldet sich, wenn jemand anders Pakete geändert oder nach Updates gesehen hat: der Zeitplan für KWin und den Grafiktreiber, die Sicherheitsupdates, apt im Terminal.
/// Erst, wenn sich zwei Sekunden lang nichts mehr tut: Während apt arbeitet, ändert sich die Liste ständig
pub fn von_aussen() -> impl iced::futures::Stream<Item = ()> {
    iced::stream::channel(1, async move |mut aus: iced::futures::channel::mpsc::Sender<()>| {
        use iced::futures::SinkExt;
        let mut r = Ruhe::neu(paketstand());
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if r.fertig(paketstand()) && aus.send(()).await.is_err() { return }
        }
    })
}
type Paketstand = [Option<SystemTime>; 5];
/// Die letzten beiden: `apt update` hat neue Listen gebracht, und unser eigener Dienst hat nachgesehen
fn paketstand() -> Paketstand { [kern::kwin::STAND, kern::treiber::STAND, "/var/lib/dpkg/status", "/var/lib/apt/lists", "/var/lib/suissetux-software/geprueft"].map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()) }
struct Ruhe { gemeldet: Paketstand, zuletzt: Paketstand }
impl Ruhe {
    fn neu(s: Paketstand) -> Self { Self { gemeldet: s, zuletzt: s } }
    fn fertig(&mut self, s: Paketstand) -> bool {
        let still = s == self.zuletzt; self.zuletzt = s;
        if still && s != self.gemeldet { self.gemeldet = s; true } else { false }
    }
}

/// Zeichnet eine echte Grafikkarte? In virtuellen Maschinen ist der Prozessor schneller und sicherer.
pub fn grafikkarte() -> bool {
    std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("renderD")).any(|e| {
        std::fs::read_link(e.path().join("device/driver")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).is_some_and(|t| ["amdgpu", "i915", "xe", "nvidia", "nouveau", "radeon"].contains(&t.as_str()))
    })
}

const SD: &str = "org.freedesktop.systemd1";
fn einheit(id: &str, zahl: u64) -> String {
    let n: String = id.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'.' || b == b'_' { (b as char).to_string() } else { format!("\\x{b:02x}") }).collect();
    format!("app-suisoftware-{n}@{zahl:x}.service")
}
fn im_pfad(p: &str) -> Option<String> {
    if p.starts_with('/') { return Path::new(p).exists().then(|| p.into()) }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|o| o.join(p)).find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}
/// Wie das Öffnen ausging. `Beendet`: Die App lief an und war gleich wieder weg, mit einem Fehler; dazu ihre letzten Meldungen.
#[derive(Clone, Debug, PartialEq)]
pub enum Start { Gut, Beendet(String), Nicht(String) }
/// So lange nach dem Öffnen gilt ein Fehler als „gleich wieder beendet“
pub const KURZ: Duration = Duration::from_secs(10);
/// Die App stellt zuerst eine Frage: Lesen braucht Zeit
pub const LANGE: Duration = Duration::from_secs(300);

/// Hat die App ihre Frage beim ersten Öffnen noch vor sich? `spur` liegt im Ordner der Flatpak-App.
pub fn fragt_noch(paket: &str, spur: &str) -> bool { std::env::var_os("HOME").is_some_and(|h| !Path::new(&h).join(".var/app").join(paket).join(spur).exists()) }

/// Pfad einer Einheit auf D-Bus: alles ausser Buchstaben und Ziffern als `_xx`
fn einheit_pfad(e: &str) -> String { let n: String = e.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("_{b:02x}") }).collect(); format!("/org/freedesktop/systemd1/unit/{n}") }
type Post = iced::futures::stream::BoxStream<'static, String>;
/// Zustände der Einheit, von ihrem Anfang an. Vor dem Start anmelden, sonst fehlt ein schnelles Ende.
async fn zustaende(c: &Connection, e: &str) -> zbus::Result<Post> {
    use iced::futures::StreamExt;
    let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.freedesktop.DBus.Properties").member("PropertiesChanged").path(einheit_pfad(e)).build()?;
    let s = zbus::MessageStream::for_match_rule(regel, c, Some(std::num::NonZeroUsize::new(64).unwrap())).await?;
    c.call_method(Some(SD), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "Subscribe", &()).await?;
    Ok(s.filter_map(async |m| {
        let m = m.ok()?;
        let b = m.body();
        let (_, neu, _): (String, HashMap<String, Variant>, Vec<String>) = b.deserialize().ok()?;
        neu.get("ActiveState")?.downcast_ref::<String>().ok()
    }).boxed())
}
/// Wartet höchstens `frist`, ob die App mit einem Fehler endet. Ein gewöhnliches Ende ist keiner.
async fn abwarten(mut post: Post, e: &str, frist: Duration) -> Start {
    use iced::futures::StreamExt;
    // Vor dem Start heisst der Zustand auch schon „inactive“: Erst danach ist es ein Ende
    let mut lief = false;
    let ende = async { while let Some(z) = post.next().await { match z.as_str() { "failed" => return true, "inactive" if lief => return false, "inactive" => {} _ => lief = true } } false };
    if !tokio::time::timeout(frist, ende).await.unwrap_or(false) { return Start::Gut }
    // Das Protokoll schreibt einen Augenblick später
    tokio::time::sleep(Duration::from_millis(400)).await;
    let o = tokio::process::Command::new("journalctl").args(["--user", "--no-pager", "-q", "-o", "cat", "-n", "20", "-u", e]).stdin(std::process::Stdio::null()).output().await;
    Start::Beendet(o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default())
}
/// Startet eine App als eigene Einheit von systemd: Sie bleibt offen, wenn Sui-Software schliesst
async fn starten(id: &str, befehl: Vec<String>, frist: Duration) -> Start {
    let Some(prog) = befehl.first().and_then(|p| im_pfad(p)) else { return Start::Nicht(format!("{id}: Programm fehlt")) };
    let heim = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    if let Ok(c) = Connection::session().await {
        let zahl = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let name = einheit(id, zahl);
        let post = zustaende(&c, &name).await.map_err(|f| eprintln!("{id}: Ende nicht zu beobachten: {f}")).ok();
        let e: Vec<(&str, Variant)> = vec![("Description", id.into()), ("Type", "exec".into()), ("ExitType", "cgroup".into()), ("CollectMode", "inactive-or-failed".into()), ("Slice", "app.slice".into()), ("WorkingDirectory", heim.as_str().into()), ("ExecStart", Variant::from(vec![(prog.as_str(), befehl.clone(), false)]))];
        match c.call_method(Some(SD), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StartTransientUnit", &(name.as_str(), "fail", e, Vec::<(String, Vec<(String, Variant)>)>::new())).await {
            Ok(_) => return match post { Some(p) => abwarten(p, &name, frist).await, None => Start::Gut },
            Err(f) => eprintln!("systemd startet {id} nicht, starte direkt: {f}"),
        }
    }
    let mut k = match tokio::process::Command::new(prog).args(&befehl[1..]).current_dir(heim).stdin(std::process::Stdio::null()).process_group(0).spawn() { Ok(k) => k, Err(e) => return Start::Nicht(format!("{id}: {e}")) };
    match tokio::time::timeout(frist, k.wait()).await {
        Ok(Ok(s)) if !s.success() => Start::Beendet(String::new()),
        Ok(_) => Start::Gut,
        Err(_) => { tokio::spawn(async move { let _ = k.wait().await; }); Start::Gut }
    }
}
pub async fn oeffnen(angebot: kern::katalog::Angebot, frist: Duration) -> Start {
    if angebot.format == kern::katalog::Format::Flatpak { return starten(&angebot.paket, vec!["flatpak".into(), "run".into(), angebot.paket.clone()], frist).await }
    let Some(e) = kern::desktop::finden(&angebot.start).and_then(|d| kern::desktop::lesen(&d, kern::sprache::kuerzel())) else { return Start::Nicht(format!("{}: Startdatei fehlt", angebot.start)) };
    let mut b = kern::desktop::zerlegen(&e.befehl);
    if e.terminal { b.splice(0..0, ["konsole".to_string(), "-e".into()]); }
    starten(&e.kennung, b, frist).await
}
/// Gehört dieser Pfad (auch als `file://`) zu einem eingerichteten AppImage?
pub fn appimage_da(p: &str) -> Option<PathBuf> { let p = kern::datei::ort(p)?; let e = appimage::Buch::hier()?.mit_datei(Path::new(&p))?; (std::fs::metadata(&e.datei).ok()?.len() == e.groesse).then_some(e.datei) }
/// Ein AppImage starten, ohne es einzurichten
pub async fn einmal(p: PathBuf, name: String) -> Start {
    use std::os::unix::fs::PermissionsExt;
    if let Err(e) = std::fs::metadata(&p).and_then(|m| std::fs::set_permissions(&p, std::fs::Permissions::from_mode(m.permissions().mode() | 0o100))) { return Start::Nicht(format!("{name}: {e}")) }
    starten(&name, vec![p.to_string_lossy().into_owned()], KURZ).await
}
pub async fn adresse(a: String) -> Start {
    let Some(a) = kern::text::webadresse(&a) else { return Start::Nicht("Adresse ungültig".into()) };
    starten("xdg-open", vec!["xdg-open".into(), a], KURZ).await
}
/// Kleinen Helfer starten, ohne auf ihn zu warten. Fehlt er, geschieht nichts.
pub fn los(prog: &str, args: &[&str]) {
    use std::os::unix::process::CommandExt;
    let n = std::process::Stdio::null;
    if let Ok(mut k) = std::process::Command::new(prog).args(args).stdin(n()).stdout(n()).stderr(n()).process_group(0).spawn() { std::thread::spawn(move || k.wait()); }
}
pub async fn neustarten() -> Result<(), String> {
    let c = Connection::system().await.map_err(|e| e.to_string())?;
    c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "Reboot", &(true,)).await.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn aenderung_von_aussen_erst_wenn_ruhe_ist() {
        let z = |n: u64| [Some(SystemTime::UNIX_EPOCH + Duration::from_secs(n)), None, None, None, None];
        let mut r = Ruhe::neu(z(1));
        assert_eq!([1, 2, 3, 3, 3, 1, 1].map(|n| r.fertig(z(n))), [false, false, false, true, false, false, true]);
    }
    use super::*;
    #[test]
    fn desktop_datei() {
        assert_eq!(aussehen_aus("thema = \"dunkel\"\nanimationen = false\ntempo = \"schnell\""), Aussehen { dunkel: true, design: "suissetux", symbole: Default::default(), tempo: 0.0, text: 1.0, erinnern: true });
        assert_eq!(aussehen_aus("kaputt = ="), Aussehen { dunkel: false, design: "suissetux", symbole: Default::default(), tempo: 1.0, text: 1.0, erinnern: true }); let r = aussehen_aus("design = \"rose\""); assert_eq!((r.design, r.symbole.thema()), ("rose", "suissetux-rose")); assert_eq!(aussehen_aus("design = \"rose\"\nsymbolsatz = \"klassisch\"").symbole.thema(), "suissetux-klassisch");
        let neu = erinnern_in("thema = \"dunkel\"\n[menue]\nbreite = 700\n", false).unwrap(); assert!(!aussehen_aus(&neu).erinnern && aussehen_aus(&neu).dunkel && neu.contains("breite = 700")); assert!(erinnern_in("kaputt = =", true).is_none());
        let t = |s: &str| aussehen_aus(&format!("tempo = \"{s}\"")).tempo;
        assert_eq!([t("sehr_schnell"), t("schnell"), t("normal"), t("vollstaendig"), t("aus"), t("x")], [0.25, 0.5, 1.0, 1.5, 1.0, 1.0]);
        let g = |n: i64| aussehen_aus(&format!("textgroesse = {n}")).text;
        assert_eq!([g(125), g(900), g(0), g(-5)], [1.25, 2.0, 0.9, 0.9]);
        let s = "textgroesse = 150\n[schriften.programme]\nart = \"Noto Sans\"\ngroesse = 900\n[schriften.code]\nart = \"Hack\"";
        assert_eq!((aussehen_aus(s).text, schriften_aus(s)), (2.25, ("Noto Sans".into(), "Hack".into())));
        assert_eq!((aussehen_aus("schriften = 3").text, schriften_aus("schriften = 3")), (1.0, Default::default()));
    }
    #[test]
    fn einheiten() {
        assert_eq!(einheit("a-b", 255), "app-suisoftware-a\\x2db@ff.service");
        assert_eq!(einheit_pfad(&einheit("a", 1)), "/org/freedesktop/systemd1/unit/app_2dsuisoftware_2da_401_2eservice");
    }
    /// Braucht einen laufenden Benutzer-Manager von systemd: `./bauen test -- --ignored gleich_beendet`
    #[test]
    #[ignore]
    fn gleich_beendet() {
        let r = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let sh = |b: &str| vec!["sh".to_string(), "-c".into(), b.into()];
        r.block_on(async {
            let Start::Beendet(t) = starten("probe-fehler", sh("echo Grund; sleep 0.3; exit 1"), Duration::from_secs(5)).await else { panic!("Fehler nicht bemerkt") };
            assert!(t.contains("Grund"), "{t}");
            assert_eq!(starten("probe-gut", sh("sleep 0.2"), Duration::from_secs(5)).await, Start::Gut);
            assert_eq!(starten("probe-laeuft", sh("sleep 2; exit 1"), Duration::from_secs(1)).await, Start::Gut);
            assert!(matches!(starten("gibt-es-nicht", vec!["gibt-es-nicht".into()], KURZ).await, Start::Nicht(_)));
        });
    }
}
