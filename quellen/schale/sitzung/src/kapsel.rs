// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sitzung mit dem abgeschlossenen KWin unter `/opt/suissetux-kwin`. Startet die neuste Fassung, die hier läuft; kommt sie nicht hoch, folgt noch in derselben
//! Anmeldung die vorherige, zuletzt das KWin von Debian. Die Wahl selbst trifft `kwinwahl`; hier wird gestartet, zugesehen und Buch geführt.
//!
//! Für KWin gilt nur eine Zusatzdatei im flüchtigen Ordner der Anmeldung. Dienste und Einstellungen von Debian bleiben, wie sie sind.
use super::{EinheitProxy, KWIN, VerwalterProxy, ZIEL, beendet, zustand};
use futures_util::StreamExt;
use kern::sprache::tf;
use kwinwahl::{Fassung, Grund, SYSTEM, Schlecht, Stand};
use std::{collections::{HashMap, HashSet}, io::Write, path::{Path, PathBuf}, process::Stdio, time::{Duration, Instant}};
use zbus::{Connection, zvariant::Value};

/// Ordner der laufenden Fassung, für Einstellungen und Bildausgabe. Fehlt er, läuft das KWin von Debian
pub const MERKMAL: &str = "SUISSETUX_KWIN";
/// So lange darf KWin brauchen, bis es sich meldet
const HOCH: Duration = Duration::from_secs(25);
/// Läuft danach alles noch, gilt der Start als gelungen
const GUT: Duration = Duration::from_secs(40);
/// Neustarts von KWin, ab denen die Fassung als untauglich gilt: während des Starts und in einer ganzen Sitzung
const NEUSTARTS: (u32, u32) = (2, 4);
const ZUSATZ: &str = "90-suissetux-kapsel.conf";
const ENERGIE: &str = "/usr/lib/x86_64-linux-gnu/libexec/org_kde_powerdevil";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ende { /// abgemeldet, heruntergefahren
    Normal, /// SDDM beendet uns
    Gewollt, Gescheitert(Grund) }

pub struct Wahl { offen: Vec<Fassung>, ablage: Option<PathBuf>, umfeld: String, neu: bool }
impl Wahl {
    pub fn neu(gewuenscht: bool) -> Self {
        let mut s = Self { offen: vec![], ablage: kwinwahl::ablage(), umfeld: kwinwahl::umfeld(), neu: gewuenscht }; if !gewuenscht { return s }
        let (da, umfeld) = (kwinwahl::installiert(), s.umfeld.clone()); let (abgebrochen, offen) = s.merken(|m| { m.aufraeumen(&da); (m.aufarbeiten(&umfeld).filter(|n| n != SYSTEM), m.reihenfolge(&da, &umfeld)) }).unwrap_or_else(|| (None, da.iter().take(1).cloned().collect()));
        if let Some(n) = abgebrochen { s.protokoll(&format!("KWin {n}: Die letzte Sitzung brach beim Start ab")) }
        s.protokoll(&format!("Anmeldung, zur Wahl: {}", if offen.is_empty() { "nur KWin von Debian".into() } else { offen.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ") })); s.offen = offen; s
    }
    /// Ein Merkbuch, das sich nicht schreiben lässt (Platte voll), darf die Anmeldung nicht verhindern
    fn merken<R>(&self, f: impl FnOnce(&mut Stand) -> R) -> Option<R> { let a = self.ablage.as_ref()?; Stand::aendern(a, f).map_err(|e| eprintln!("suissetux-sitzung: Merkbuch: {e}")).ok() }
    /// `~/.local/state/suissetux/kwin.log`, damit sich ein Fehlstart auch später noch erklären lässt
    fn protokoll(&self, t: &str) {
        eprintln!("suissetux-sitzung: {t}"); let Some(a) = &self.ablage else { return }; let p = a.join("kwin.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 256 << 10) { let _ = std::fs::rename(&p, a.join("kwin.1.log")); }
        let _ = std::fs::create_dir_all(a); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{} {t} [{}]", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), self.umfeld); }
    }
    /// Nächste Fassung, deren Programme sich mit den Bibliotheken dieses Systems starten lassen
    pub fn naechste(&mut self) -> Option<Fassung> {
        while !self.offen.is_empty() { let f = self.offen.remove(0); if probelauf(&f.ordner()) { return Some(f) } self.schlecht(&f, Grund::Start, "Probelauf gescheitert") } None
    }
    fn schlecht(&self, f: &Fassung, grund: Grund, warum: &str) { self.protokoll(&format!("KWin {}: {warum}", f.name)); self.merken(|m| { m.schlecht.insert(f.name.clone(), Schlecht::neu(&self.umfeld, grund)); m.offen = None }); }
    fn bildschirme(&self, reihe: &str) { if let (Some(a), Some(k)) = (&self.ablage, konfig()) && let Some(Err(e)) = self.merken(|m| kwinwahl::bildschirme(&k, a, m, reihe)) { eprintln!("suissetux-sitzung: Bildschirme: {e}") } }
    pub async fn vorbereiten(&self, m: &VerwalterProxy<'_>, f: &Fassung) {
        self.bildschirme(&f.reihe()); self.merken(|m| { m.offen = Some(f.name.clone()); m.laeuft = Some(f.name.clone()) }); let o = f.ordner(); let _ = m.unset_and_set_environment(&[], &[&format!("{MERKMAL}={}", o.display())]).await;
        umschalten(m, Some(&o)).await;
    }
    pub async fn vorbereiten_system(&self, m: &VerwalterProxy<'_>) {
        // Wer die neue Sitzung nie benutzt hat, bekommt auch kein Merkbuch
        if self.neu || self.ablage.as_deref().is_some_and(|a| Stand::datei(a).exists()) { self.bildschirme("bisher"); self.merken(|m| { m.laeuft = Some(SYSTEM.into()); m.offen = None }); }
        let _ = m.unset_and_set_environment(&[MERKMAL], &[]).await; umschalten(m, None).await;
    }
    /// Sieht der Sitzung zu, bis sie endet oder als gescheitert gilt
    pub async fn begleiten(&self, c: &Connection, m: &VerwalterProxy<'_>, f: &Fassung) -> zbus::Result<Ende> {
        let beginn = Instant::now(); let dbus = zbus::fdo::DBusProxy::new(c).await?; let mut wechsel = dbus.receive_name_owner_changed_with_args(&[(0, "org.kde.KWin")]).await?;
        // Jeder Start von KWin hat einen eigenen Namen am D-Bus
        let mut starts: HashSet<String> = dbus.get_name_owner("org.kde.KWin".try_into()?).await.ok().map(|n| n.to_string()).into_iter().collect(); let (mut gut, mut kommt, mut unruhig) = (false, true, false);
        loop {
            let takt = if gut { Duration::from_secs(20) } else { Duration::from_millis(500) };
            tokio::select! { e = wechsel.next() => if let Some(e) = e && let Ok(a) = e.args() && let Some(n) = a.new_owner().as_ref() { starts.insert(n.to_string()); }, _ = tokio::time::sleep(takt) => {} }
            let neu = starts.len().saturating_sub(1) as u32; let ziel = zustand(c, m, ZIEL).await?; if ziel == "active" { kommt = false }
            // Gleich nach dem Einreihen kann das Ziel noch als beendet gelten
            if beendet(&ziel) && !(kommt && beginn.elapsed() < Duration::from_secs(5)) {
                if gut { return Ok(Ende::Normal) }
                // Wer sich gleich wieder abmeldet, hatte ein Bild. Bei einem Fehlstart ging KWin von selbst
                return Ok(if ziel == "inactive" && neu == 0 && !starts.is_empty() && schale_lief(c, m, beginn).await { Ende::Normal } else { Ende::Gescheitert(Grund::Start) })
            }
            if gut {
                if neu >= NEUSTARTS.1 && !unruhig { unruhig = true; self.schlecht(f, Grund::Abstuerze, "stürzte in dieser Sitzung mehrmals ab, ab der nächsten Anmeldung kommt eine andere Fassung") } continue
            }
            if neu >= NEUSTARTS.0 { self.protokoll(&format!("KWin {}: beim Start {neu} mal abgestürzt", f.name)); return Ok(Ende::Gescheitert(Grund::Start)) }
            if starts.is_empty() && beginn.elapsed() > HOCH { self.protokoll(&format!("KWin {}: meldet sich nicht", f.name)); return Ok(Ende::Gescheitert(Grund::Start)) }
            if beginn.elapsed() > GUT {
                // Ein KWin, zu dem unser Desktop nicht passt, zeigt nur einen leeren Bildschirm
                if zustand(c, m, "suissetux-schale.service").await? != "active" { self.protokoll(&format!("KWin {}: läuft, aber der Desktop nicht", f.name)); return Ok(Ende::Gescheitert(Grund::Start)) }
                gut = true; self.merken(|m| { m.offen = None; m.gut = Some(f.name.clone()) }); self.protokoll(&format!("KWin {}: läuft", f.name)); if let Some(t) = self.hinweis() { tokio::spawn(melden(c.clone(), t)); }
            }
        }
    }
    pub fn beendet(&self, f: &Fassung, e: Ende) { match e { Ende::Gescheitert(g) => self.schlecht(f, g, "kam nicht hoch"), _ => { self.merken(|m| m.offen = None); } } }
    /// Was der Benutzer erfahren soll, sobald ein Bild da ist
    pub fn hinweis(&self) -> Option<String> {
        let (f, g) = self.merken(|m| m.zu_melden(&self.umfeld))??;
        Some(tf(if g == Grund::Abstuerze { "KWin {} ist mehrmals abgestürzt. Sie arbeiten jetzt mit einer anderen Fassung, Ihre Daten sind unberührt. In Sui-Software unter „Updates“ können Sie es nochmals versuchen." }
            else { "KWin {} liess sich nicht starten. Sie arbeiten jetzt mit einer anderen Fassung, Ihre Daten sind unberührt. In Sui-Software unter „Updates“ können Sie es nochmals versuchen." }, f.plasma()))
    }
}
fn konfig() -> Option<PathBuf> { let e = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute()); e("XDG_CONFIG_HOME").or_else(|| Some(e("HOME")?.join(".config"))) }
/// Kam unser Desktop seit `beginn` hoch?
async fn schale_lief(c: &Connection, m: &VerwalterProxy<'_>, beginn: Instant) -> bool {
    let Ok(p) = m.load_unit("suissetux-schale.service").await else { return false }; let Ok(b) = EinheitProxy::builder(c).path(p) else { return false }; let Ok(e) = b.cache_properties(zbus::proxy::CacheProperties::No).build().await else { return false };
    let seit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().saturating_sub(beginn.elapsed()).as_micros() as u64; e.active_enter_timestamp().await.is_ok_and(|t| t >= seit)
}
/// `kwin_wayland --version` lädt alle Bibliotheken, ohne etwas zu öffnen. Hat ein Update von Debian eine davon unverträglich gemacht, zeigt es sich hier statt als schwarzer Bildschirm
fn probelauf(o: &Path) -> bool {
    let Ok(mut k) = std::process::Command::new(o.join("bin/kwin_wayland")).arg("--version").env("QT_QPA_PLATFORM", "offscreen").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    for _ in 0..500 { match k.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) => std::thread::sleep(Duration::from_millis(10)), Err(_) => break } } let _ = k.kill(); let _ = k.wait(); false
}

/// Zusatzdateien für die Dienste, je Dienst. Der Ordner `start` enthält nur `kwin_wayland`: So findet der Aufpasser die richtige Fassung, und gestartete Programme sehen sonst nichts von der Kapsel
fn zusaetze(o: &Path, pfad: &str, wecken: bool, nachtrag: Option<&Path>) -> Vec<(&'static str, String)> {
    let o = o.display(); let schirme = format!("[Service]\nEnvironment=LD_LIBRARY_PATH={o}/system/lib\n");
    // Die Energieverwaltung darf den Rechner wecken (Dateirecht cap_wake_alarm). Bei solchen Programmen übergeht der Lader LD_LIBRARY_PATH, sie sähe also keinen Bildschirm.
    // Darum startet der Lader sie selbst, und dasselbe Recht kommt vom Benutzer-Verwalter
    let recht = if wecken { "AmbientCapabilities=CAP_WAKE_ALARM\n" } else { "" };
    let energie = format!("[Service]\n{recht}ExecStart=\nExecStart={o}/system/start/org_kde_powerdevil --library-path {o}/system/lib {ENERGIE}\n");
    // Verbesserte Module zu dieser Fassung: Qt sucht dort zuerst. Nur KWin bekommt den Wert
    let nachtrag = nachtrag.map(|n| format!("Environment=QT_PLUGIN_PATH={}\n", n.display())).unwrap_or_default();
    vec![(KWIN, format!("[Service]\nExecStart=\nExecStart={o}/bin/kwin_wayland_wrapper --xwayland\nEnvironment=\"PATH={o}/start:{pfad}\"\n{nachtrag}")), ("plasma-powerdevil.service", energie), ("plasma-kded6.service", schirme)]
}
/// Legt die Zusatzdateien an oder nimmt sie weg; `true`, wenn sich etwas geändert hat
fn ablegen(ordner: &Path, kapsel: Option<&Path>, pfad: &str, wecken: bool, nachtrag: Option<&Path>) -> std::io::Result<bool> {
    let mut anders = false;
    for (dienst, text) in zusaetze(kapsel.unwrap_or(Path::new("/")), pfad, wecken, nachtrag) {
        let d = ordner.join(format!("{dienst}.d")).join(ZUSATZ); let da = std::fs::read_to_string(&d).ok();
        match kapsel { Some(_) if da.as_deref() != Some(&text) => { std::fs::create_dir_all(d.parent().unwrap_or(ordner))?; std::fs::write(&d, text)?; anders = true } None if da.is_some() => { std::fs::remove_file(&d)?; anders = true } _ => {} }
    } Ok(anders)
}
/// Hat der Verwalter der Benutzerdienste das Recht, den Rechner zu wecken? Ohne es scheiterte ein Dienst, der es verlangt, schon beim Start
fn darf_wecken() -> bool {
    use std::os::unix::fs::MetadataExt;
    let ich = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(u32::MAX); let Ok(l) = std::fs::read_dir("/proc") else { return false };
    l.flatten().map(|e| e.path()).filter(|p| p.metadata().is_ok_and(|m| m.uid() == ich) && std::fs::read_to_string(p.join("comm")).is_ok_and(|c| c.trim() == "systemd")).any(|p| std::fs::read_to_string(p.join("status")).is_ok_and(|s| recht_wecken(&s)))
}
fn recht_wecken(status: &str) -> bool { status.lines().find_map(|z| z.strip_prefix("CapPrm:")).and_then(|w| u64::from_str_radix(w.trim(), 16).ok()).is_some_and(|w| w >> 35 & 1 == 1) }
async fn umschalten(m: &VerwalterProxy<'_>, kapsel: Option<&Path>) {
    let Some(r) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()) else { return };
    let pfad = std::env::var("PATH").ok().filter(|p| !p.is_empty() && !p.contains(['"', '\n', '%', '\\'])).unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into());
    let nachtrag = kapsel.and_then(|k| Some(Path::new(kwinwahl::NACHTRAG).join(k.file_name()?).join("plugins"))).filter(|p| p.is_dir());
    match ablegen(&r.join("systemd/user"), kapsel, &pfad, darf_wecken(), nachtrag.as_deref()) { Ok(true) => if let Err(e) = m.reload().await { eprintln!("suissetux-sitzung: systemd: {e}") }, Ok(false) => {} Err(e) => eprintln!("suissetux-sitzung: Zusatzdatei: {e}") }
}

/// Wartet auf die Mitteilungen des Desktops und meldet sich dann
pub async fn melden(c: Connection, text: String) {
    let Ok(d) = zbus::fdo::DBusProxy::new(&c).await else { return }; let n = "org.freedesktop.Notifications";
    for _ in 0..120 { if let Ok(n) = n.try_into() && d.name_has_owner(n).await.unwrap_or(false) { break } tokio::time::sleep(Duration::from_millis(500)).await }
    tokio::time::sleep(Duration::from_secs(3)).await; let nichts: Vec<&str> = vec![];
    let r = c.call_method(Some(n), "/org/freedesktop/Notifications", Some(n), "Notify", &("Sui-Software", 0u32, "suisoftware", kern::sprache::t("Eine andere KWin-Fassung läuft"), text.as_str(), nichts, HashMap::from([("desktop-entry", Value::from("suisoftware")), ("x-suissetux-app", Value::from("updates"))]), 0i32)).await;
    if let Err(e) = r { eprintln!("suissetux-sitzung: Mitteilung: {e}") }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zusatzdateien() {
        let o = std::env::temp_dir().join(format!("sitzung-kapsel-{}", std::process::id())); let k = Path::new("/opt/suissetux-kwin/6.8.4-1"); let d = o.join("plasma-kwin_wayland.service.d").join(ZUSATZ);
        assert!(!ablegen(&o, None, "/bin", true, None).unwrap()); assert!(ablegen(&o, Some(k), "/usr/bin:/bin", true, None).unwrap()); assert!(!ablegen(&o, Some(k), "/usr/bin:/bin", true, None).unwrap());
        assert_eq!(std::fs::read_to_string(&d).unwrap(), "[Service]\nExecStart=\nExecStart=/opt/suissetux-kwin/6.8.4-1/bin/kwin_wayland_wrapper --xwayland\nEnvironment=\"PATH=/opt/suissetux-kwin/6.8.4-1/start:/usr/bin:/bin\"\n");
        let n = Path::new("/usr/lib/suissetux/kwin-nachtrag/6.8.4-1/plugins"); assert!(ablegen(&o, Some(k), "/usr/bin:/bin", true, Some(n)).unwrap()); assert!(std::fs::read_to_string(&d).unwrap().ends_with("start:/usr/bin:/bin\"\nEnvironment=QT_PLUGIN_PATH=/usr/lib/suissetux/kwin-nachtrag/6.8.4-1/plugins\n"));
        let e = o.join("plasma-powerdevil.service.d").join(ZUSATZ);
        assert_eq!(std::fs::read_to_string(&e).unwrap(), format!("[Service]\nAmbientCapabilities=CAP_WAKE_ALARM\nExecStart=\nExecStart=/opt/suissetux-kwin/6.8.4-1/system/start/org_kde_powerdevil --library-path /opt/suissetux-kwin/6.8.4-1/system/lib {ENERGIE}\n"));
        assert!(ablegen(&o, Some(k), "/usr/bin:/bin", false, None).unwrap()); assert!(!std::fs::read_to_string(&e).unwrap().contains("Ambient")); assert!(ablegen(&o, None, "/bin", true, None).unwrap()); assert!(!e.exists()); assert!(!d.exists()); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn recht() { assert!(recht_wecken("CapInh:\t0\nCapPrm:\t0000000800000000\n")); assert!(!recht_wecken("CapPrm:\t0000000000000000\n")); assert!(!recht_wecken("")); }
    #[test] fn probelauf_erkennt_kaputtes() { assert!(!probelauf(Path::new("/gibt/es/nicht"))); }
}
