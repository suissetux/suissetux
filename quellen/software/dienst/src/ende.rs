// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suissetux-ende <reboot|poweroff>`: spielt beim Ausschalten oder Neustarten ein, was unter „Updates“ wartet, und zeigt auf dem Startbild, was gerade geschieht.
//! Gestartet wird es von `suissetux-ende@.service`, nachdem die Anmeldung zu Ende ist. Ausschalten oder Neustarten übernimmt danach systemd, auch wenn hier etwas schiefgeht.
//! Systempakete richtet wie immer der Dienst von Sui-Software ein; hier wird nur beauftragt, gewartet und angezeigt.
//! `suissetux-ende warten`: wartet, bis kein Paket mehr eingerichtet wird. Ohne das würde ein Abbruch hier den Computer mitten im Einrichten ausschalten.
#[allow(dead_code)]
mod bote;
use kern::{apt, auftrag::{Art, Grund, Plan, Schritt, Stand}, dauer::{Rest, Teile, Tempo, Umfeld, worte}, ende::{AUFTRAG, Auftrag, BERICHT, Bericht, fortschritt}, firmware, flatpak, sprache::{self, t, tf}, terminal, treiber};
use std::{path::PathBuf, process::{Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use zbus::Connection;

fn plymouth(args: &[&str]) { let _ = Command::new("/usr/bin/plymouth").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }

/// Was auf dem Bildschirm steht. Die Nummern vor den Texten kennt `suissetux.script`; alles andere (systemd meldet dort jeden Dienst) übergeht es.
struct Anzeige { teile: Teile, jetzt: usize, seit: Instant, anteil: Option<f32>, schritt: String, stand: f64, gezeigt: [String; 3], prozent: i32, fertig: bool }
type Geteilt = Arc<Mutex<Anzeige>>;
fn mit<R>(a: &Geteilt, f: impl FnOnce(&mut Anzeige) -> R) -> R { f(&mut a.lock().unwrap_or_else(|e| e.into_inner())) }
impl Anzeige {
    fn neu() -> Self { Self { teile: Teile { laden: 20.0, system: 60.0, ..Default::default() }, jetzt: 0, seit: Instant::now(), anteil: None, schritt: t("Updates werden vorbereitet").into(), stand: 0.0, gezeigt: Default::default(), prozent: -1, fertig: false } }
    /// Neuer Abschnitt (0 Laden, 1 System, 2 Flatpak, 3 AppImages, 4 Firmware)
    fn abschnitt(&mut self, n: usize, s: &str) { if self.jetzt != n { self.jetzt = n; self.seit = Instant::now() } self.anteil = None; self.schritt = s.into() }
    /// Nur was sich geändert hat, damit nicht ständig Programme starten
    fn zeichnen(&mut self, bereit: bool) -> Vec<Vec<String>> {
        let (a, rest) = if self.fertig { (1.0, 0.0) } else { fortschritt(&self.teile, self.jetzt, self.anteil, self.seit.elapsed().as_secs_f64()) };
        // Nie rückwärts, und voll erst ganz am Schluss
        self.stand = if self.fertig { 1.0 } else { self.stand.max(a).min(0.99) }; let p = (self.stand * 100.0) as i32;
        let rest = if self.fertig || !bereit { String::new() } else if rest < 6.0 { t("Gleich fertig").to_string() } else { tf("Noch {}", &worte(rest)) };
        let mut v = Vec::new();
        if p != self.prozent { self.prozent = p; v.push(vec!["system-update".into(), format!("--progress={p}")]) }
        for (i, s) in [format!("sx2{}", self.schritt), format!("sx3{rest}")].into_iter().enumerate() { if self.gezeigt[i] != s { v.push(vec!["update".into(), format!("--status={s}")]); self.gezeigt[i] = s } } v
    }
}
fn taktgeber(a: Geteilt, bereit: Arc<AtomicBool>, halt: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || loop {
        let ende = halt.load(Ordering::Relaxed); let v = mit(&a, |a| a.zeichnen(bereit.load(Ordering::Relaxed))); for b in v { plymouth(&b.iter().map(String::as_str).collect::<Vec<_>>()) }
        if ende { return } std::thread::sleep(Duration::from_millis(400));
    })
}

/// Zwischenstand des Dienstes in Worten und als Abschnitt. Bis zur Hälfte zählt er das Laden, danach das Einrichten
fn schritt(s: &Stand, reserve: bool) -> (usize, Option<f32>, String) {
    match s.schritt {
        Schritt::Laden => (0, s.anteil.map(|a| (a * 2.0).clamp(0.0, 1.0)), t("Updates werden geladen").into()),
        Schritt::Einrichten => {
            let a = s.anteil.map(|a| ((a - 0.5) * 2.0).clamp(0.0, 1.0)); let p = s.paket.split(':').next().unwrap_or("");
            let text = if p.starts_with("linux-") || reserve && a.is_some_and(|a| a >= 1.0) { t("Linux-Kernel wird eingerichtet").into() } else if p.starts_with("dracut") || p.starts_with("grub") || p == "suissetux-boot" { t("Startdateien werden erneuert").into() } else if p.contains("nvidia") { t("Grafiktreiber wird eingerichtet").into() } else if p.is_empty() { t("System wird eingerichtet").into() } else { format!("{}{}: {}", t("System wird eingerichtet"), if sprache::kuerzel() == "fr" { "\u{a0}" } else { "" }, kern::text::kuerzen(p, 32)) };
            (1, a, text)
        }
        _ => (0, None, t("Updates werden vorbereitet").into()),
    }
}

/// Der Benutzer, der ausgeschaltet hat: Seine eigenen Apps laufen mit seinen Rechten, nie mit denen des Systems
struct Nutzer { uid: u32, name: String, heim: PathBuf }
impl Nutzer {
    fn suchen(uid: u32) -> Option<Self> { Self::aus(&String::from_utf8_lossy(&Command::new("/usr/bin/getent").args(["passwd", &uid.to_string()]).output().ok()?.stdout), uid) }
    fn aus(t: &str, uid: u32) -> Option<Self> {
        let f: Vec<&str> = t.lines().next()?.split(':').collect(); if uid < 1000 || f.len() < 7 || f[2].parse() != Ok(uid) { return None }
        let name = f[0]; if name.is_empty() || name.starts_with('-') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) || !f[5].starts_with('/') { return None }
        Some(Self { uid, name: name.into(), heim: f[5].into() })
    }
    /// Befehl als dieser Benutzer, mit sauberer Umgebung
    fn befehl(&self, was: &[&str]) -> Vec<String> {
        let mut v: Vec<String> = ["-u", &self.name, "--", "/usr/bin/env", "-i", "PATH=/usr/bin:/bin", "LC_ALL=C.UTF-8", "TERM=xterm"].map(String::from).to_vec();
        v.push(format!("HOME={}", self.heim.display())); v.push(format!("USER={}", self.name)); v.push(format!("LANG={}", sprache_lang())); v.extend(was.iter().map(|s| s.to_string())); v
    }
    fn hat_flatpaks(&self) -> bool { std::fs::read_dir(self.heim.join(".local/share/flatpak/app")).is_ok_and(|mut o| o.next().is_some()) }
    fn hat_appimages(&self) -> bool { std::fs::read_dir(self.heim.join(".local/share/suissetux/appimages")).is_ok_and(|mut o| o.next().is_some()) }
}
fn sprache_lang() -> &'static str { match sprache::kuerzel() { "fr" => "fr_CH.UTF-8", "it" => "it_CH.UTF-8", "en" => "en_US.UTF-8", _ => "de_CH.UTF-8" } }

/// Flatpak mit Anzeige. Steht es fünf Minuten still, wird es abgebrochen: Niemand sitzt davor und könnte das tun
fn flatpak_lauf(a: &Geteilt, nutzer: Option<&Nutzer>, args: &[&str]) -> bool {
    static KIND: AtomicU32 = AtomicU32::new(0);
    let zuletzt = Arc::new(Mutex::new((None, Instant::now()))); let halt = Arc::new(AtomicBool::new(false)); let (z, h) = (zuletzt.clone(), halt.clone());
    let wache = std::thread::spawn(move || while !h.load(Ordering::Relaxed) { if z.lock().unwrap_or_else(|e| e.into_inner()).1.elapsed() > Duration::from_secs(300) { eprintln!("Flatpak steht still, abgebrochen"); terminal::abbrechen(&KIND); return } std::thread::sleep(Duration::from_secs(1)) });
    let mut melde = |x: Option<f32>| { let mut z = zuletzt.lock().unwrap_or_else(|e| e.into_inner()); if z.0 != x { *z = (x, Instant::now()) } mit(a, |a| a.anteil = x) };
    let r = match nutzer { None => terminal::flatpak(args, &KIND, &mut melde), Some(n) => { let b = n.befehl(&[&["/usr/bin/flatpak"], args].concat()); terminal::starten("/usr/sbin/runuser", &b.iter().map(String::as_str).collect::<Vec<_>>(), &KIND, &mut melde) } };
    halt.store(true, Ordering::Relaxed); let _ = wache.join();
    match r { Ok(()) => true, Err(e) => { eprintln!("Flatpak {args:?}: {e}"); false } }
}
/// Befehl mit Zeitgrenze
fn befristet(prog: &str, args: &[String], frist: Duration) -> Result<(), String> {
    let mut k = Command::new(prog).args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null()).spawn().map_err(|e| e.to_string())?; let bis = Instant::now() + frist;
    loop { match k.try_wait() { Ok(Some(s)) if s.success() => return Ok(()), Ok(Some(s)) => return Err(s.to_string()), Ok(None) if Instant::now() < bis => std::thread::sleep(Duration::from_millis(200)), Ok(None) => { let _ = k.kill(); let _ = k.wait(); return Err("zu lange".into()) } Err(e) => return Err(e.to_string()) } }
}
/// Serie des eben eingespielten NVIDIA-Treibers: Nach dem Neustart brauchen Flatpak-Apps dazu die passende Grafik-Laufzeit
fn nvidia_neu() -> Option<String> { let da = apt::installiert(); let v = ["nvidia-kernel-open-dkms", "nvidia-kernel-dkms"].iter().find_map(|p| da.get(*p))?; let v = v.rsplit_once(':').map_or(v.as_str(), |x| x.1); Some(v.split('-').next()?.to_string()) }

async fn im_hintergrund<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> { tokio::task::spawn_blocking(f).await.ok() }
async fn prozent(c: &Connection) -> Option<f32> {
    const FW: &str = "org.freedesktop.fwupd"; let m = c.call_method(Some(FW), "/", Some("org.freedesktop.DBus.Properties"), "Get", &(FW, "Percentage")).await.ok()?;
    u32::try_from(m.body().deserialize::<zbus::Variant>().ok()?).ok().filter(|p| (1..=100).contains(p)).map(|p| p as f32 / 100.0)
}

async fn arbeiten(a: &Geteilt, bereit: &AtomicBool, auftrag: &Auftrag) -> Bericht {
    let start = Instant::now(); let mut b = Bericht { uid: auftrag.uid, ..Default::default() }; let mut schlecht = |was: &str| if !b.probleme.iter().any(|x| x == was) { b.probleme.push(was.into()) };
    let c = match Connection::system().await { Ok(c) => c, Err(e) => { eprintln!("Systembus: {e}"); schlecht("system"); return b } };
    // Weder Ausschalttaste noch zugeklappter Deckel sollen das unterbrechen
    let _wach: Option<zbus::OwnedFd> = c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "Inhibit", &("shutdown:sleep:idle:handle-power-key:handle-suspend-key:handle-hibernate-key:handle-lid-switch", "SuisseTux", "Updates werden eingespielt", "block")).await.ok().and_then(|m| m.body().deserialize().ok());
    // Zwischen der Frage und jetzt kann das Netzteil weg sein. Ein leerer Akku mitten im Einrichten wäre schlimmer als ein Update, das wartet
    if !treiber::strom_reicht() { println!("Zu wenig Akku und kein Netzteil: nichts angefangen"); schlecht("system"); return b }
    let nichts: [&str; 0] = [];
    let plan = match bote::geduldig::<Plan, _>(&c, "Planen", &(Art::Aktualisieren.name(), &nichts[..])).await { Ok(p) => p, Err(g) => { eprintln!("Plan: {g:?}"); schlecht("system"); Plan::default() } };
    let nutzer = Nutzer::suchen(auftrag.uid).map(Arc::new);
    let ((flach, _), fw) = im_hintergrund(|| { let da = flatpak::installiert(); (flatpak::updates(&da), firmware::lesen()) }).await.unwrap_or_default();
    let (eigene, bilder) = nutzer.as_ref().map_or((false, false), |n| (n.hat_flatpaks(), n.hat_appimages()));
    let rest = Rest { flatpak: (flach.len() + usize::from(eigene), flach.iter().map(|f| f.groesse).sum()), appimage: (usize::from(bilder), 0), firmware: (fw.updates.len(), fw.updates.iter().map(|u| u.groesse).sum()) };
    let teile = Teile::schaetzen(&plan, &plan.reserve, &rest, &Tempo::lesen(), &Umfeld::lesen()); mit(a, |a| a.teile = teile); bereit.store(true, Ordering::Relaxed);
    println!("{} Pakete, {} Flatpaks, {} Mal Firmware, geschätzt {:.0} s", plan.neu.len() + plan.hoch.len(), flach.len(), fw.updates.len(), teile.summe()); let mut zahl = 0;

    if !plan.leer() {
        // Entfernt wird ohne Rückfrage nie etwas
        if !plan.weg.is_empty() { println!("Dabei fiele etwas weg: übersprungen"); schlecht("system") } else {
            let (x, reserve) = (a.clone(), !plan.reserve.is_empty());
            let e = bote::ausfuehren_mit(&c, Art::Aktualisieren, &[], Duration::from_millis(400), move |s| { let (n, anteil, text) = schritt(s, reserve); mit(&x, |a| { a.abschnitt(n.max(a.jetzt), &text); a.anteil = anteil }) }).await;
            if e.gut { zahl += plan.neu.len() + plan.hoch.len() } else { eprintln!("System: {:?} {}", e.grund, e.einzelheiten); schlecht("system"); if e.grund == Some(Grund::KeinNetz) { println!("Ohne Internet geht der Rest auch nicht"); b.sekunden = start.elapsed().as_secs(); return b } }
        }
    }
    if !flach.is_empty() || eigene {
        mit(a, |a| a.abschnitt(2, t("Flatpak-Apps werden aktualisiert"))); let (x, n, da) = (a.clone(), nutzer.clone(), flach.len());
        let gut = im_hintergrund(move || { let s = da == 0 || flatpak_lauf(&x, None, &["update", "--system"]); let e = !eigene || n.is_some_and(|n| flatpak_lauf(&x, Some(&n), &["update", "--user"])); s && e }).await.unwrap_or(false);
        if gut { zahl += flach.len() } else { schlecht("apps") }
    }
    // Zu einem neuen Grafiktreiber gleich die passende Laufzeit. Gibt es sie noch nicht, holt Sui-Software sie später
    let x = a.clone(); let _ = im_hintergrund(move || if let Some(v) = nvidia_neu() && let Some(k) = flatpak::nvidia_fehlt(Some(&v), &flatpak::installiert()) { mit(&x, |a| a.abschnitt(2, t("Flatpak-Apps werden aktualisiert"))); flatpak_lauf(&x, None, &["install", "--system", "flathub", &k]); }).await;
    if bilder && let Some(n) = nutzer.clone() {
        mit(a, |a| a.abschnitt(3, t("AppImages werden aktualisiert")));
        if let Some(Err(e)) = im_hintergrund(move || { println!("AppImages von {}", n.uid); befristet("/usr/sbin/runuser", &n.befehl(&["/usr/libexec/suissetux/suissetux-appimage", "--alle"]), Duration::from_secs(1200)) }).await { eprintln!("AppImages: {e}"); schlecht("apps") }
    }
    if !fw.updates.is_empty() {
        mit(a, |a| a.abschnitt(4, t("Firmware wird aktualisiert")));
        if treiber::akku() { println!("Firmware: ohne Netzteil nicht"); schlecht("firmware") } else {
            let anzahl = fw.updates.len() as f32;
            for (i, u) in fw.updates.iter().enumerate() {
                let args: Vec<String> = ["update", &u.id, "-y", "--no-reboot-check", "--no-unreported-check", "--no-metadata-check", "--no-remote-check"].map(String::from).to_vec();
                // Hier keine Zeitgrenze, die mitten ins Schreiben fiele: fwupd hat eigene, und die Frist ist grosszügig
                let mut lauf = std::pin::pin!(im_hintergrund(move || befristet("/usr/bin/fwupdmgr", &args, Duration::from_secs(3600))));
                let r = loop { match tokio::time::timeout(Duration::from_millis(500), &mut lauf).await { Ok(r) => break r, Err(_) => { let p = prozent(&c).await; mit(a, |a| a.anteil = p.map(|p| (i as f32 + p) / anzahl)) } } };
                match r { Some(Ok(())) => zahl += 1, r => { eprintln!("Firmware {}: {r:?}", u.name); schlecht("firmware") } }
            }
        }
    }
    b.zahl = zahl; b.sekunden = start.elapsed().as_secs(); b
}

fn berichten(b: &Bericht) -> std::io::Result<()> { let neu = format!("{BERICHT}.neu"); std::fs::create_dir_all("/var/lib/suissetux-software")?; std::fs::write(&neu, serde_json::to_string(b).unwrap_or_default())?; std::fs::rename(neu, BERICHT) }
/// Solange ein anderes Programm Pakete einrichtet, darf der Computer nicht ausgehen
fn warten() {
    // Ein grosses Update darf so lange dauern, wie es braucht. Erst wenn zwanzig Minuten lang nichts mehr geschieht, hängt es
    let regung = || ["/var/lib/dpkg/status", "/var/log/dpkg.log", "/var/log/apt/term.log"].map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    let (ende, mut zuletzt, mut seit) = (Instant::now() + Duration::from_secs(170 * 60), regung(), Instant::now());
    while apt::gesperrt() && Instant::now() < ende && seit.elapsed() < Duration::from_secs(20 * 60) { std::thread::sleep(Duration::from_secs(1)); let r = regung(); if r != zuletzt { (zuletzt, seit) = (r, Instant::now()) } }
}

fn main() -> std::process::ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if !rustix::process::geteuid().is_root() { eprintln!("suissetux-ende: läuft nur als Dienst"); return 2.into() }
    let neustart = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] { ["warten"] => { warten(); return 0.into() } ["reboot"] => true, ["poweroff"] => false, _ => { eprintln!("suissetux-ende <reboot|poweroff|warten>"); return 2.into() } };
    let Some(auftrag) = std::fs::read_to_string(AUFTRAG).ok().and_then(|t| serde_json::from_str::<Auftrag>(&t).ok()) else { eprintln!("Kein Auftrag"); return 1.into() };
    // Ein Auftrag gilt einmal
    let _ = std::fs::remove_file(AUFTRAG); sprache::festlegen(sprache::aus(&auftrag.sprache));
    plymouth(&["update", &format!("--status=sx1{}", t("SuisseTux wird aktualisiert"))]); plymouth(&["update", &format!("--status=sx4{} {}", t("Bitte lassen Sie den Computer eingeschaltet."), t(if neustart { "Danach startet er von selbst neu." } else { "Danach schaltet er sich von selbst aus." }))]);
    let (anzeige, bereit, halt) = (Arc::new(Mutex::new(Anzeige::neu())), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false))); let takt = taktgeber(anzeige.clone(), bereit.clone(), halt.clone());
    let mut b = match tokio::runtime::Runtime::new() { Ok(r) => r.block_on(arbeiten(&anzeige, &bereit, &auftrag)), Err(e) => { eprintln!("{e}"); Bericht { uid: auftrag.uid, probleme: vec!["system".into()], ..Default::default() } } };
    b.wann = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()); println!("{} aktualisiert in {} s, offen: {:?}", b.zahl, b.sekunden, b.probleme);
    if let Err(e) = berichten(&b) { eprintln!("Bericht: {e}") }
    let gut = b.probleme.is_empty(); mit(&anzeige, |a| { a.fertig = true; a.schritt = t(schluss(gut, neustart)).into() }); halt.store(true, Ordering::Relaxed); let _ = takt.join(); plymouth(&["update", "--status=sx4"]);
    // Der Kernel meldet beim Ausschalten noch Belangloses in die kurze schwarze Lücke nach diesem Bild („watchdog did not stop!“). Nur echte Notfälle dürfen jetzt noch auf den Bildschirm, im Protokoll steht alles
    if let Err(e) = std::fs::write("/proc/sys/kernel/printk", "1") { eprintln!("Kernelmeldungen: {e}") }
    // Kurz stehen lassen, damit man es lesen kann
    std::thread::sleep(Duration::from_millis(if gut { 1500 } else { 4000 })); 0.into()
}
/// Blieb etwas offen, steht das da; nach der nächsten Anmeldung sagt es auch eine Mitteilung
fn schluss(gut: bool, neustart: bool) -> &'static str {
    match (gut, neustart) { (true, true) => "Fertig. Der Computer startet neu.", (true, false) => "Fertig. Der Computer schaltet aus.", (false, true) => "Nicht alles liess sich aktualisieren. Der Computer startet neu.", (false, false) => "Nicht alles liess sich aktualisieren. Der Computer schaltet aus." }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(x: Schritt, a: f32, p: &str) -> Stand { Stand { schritt: x, anteil: Some(a), paket: p.into(), ..Default::default() } }
    #[test] fn schritte_in_worten() {
        sprache::festlegen(sprache::Sprache::De);
        assert_eq!(schritt(&s(Schritt::Laden, 0.25, ""), false), (0, Some(0.5), "Updates werden geladen".into())); assert_eq!(schritt(&s(Schritt::Einrichten, 0.75, "firefox"), false), (1, Some(0.5), "System wird eingerichtet: firefox".into()));
        assert_eq!(schritt(&s(Schritt::Einrichten, 0.6, "linux-image-7.3.9+deb13-amd64"), false).2, "Linux-Kernel wird eingerichtet"); assert_eq!(schritt(&s(Schritt::Einrichten, 1.0, ""), true).2, "Linux-Kernel wird eingerichtet"); assert_eq!(schritt(&s(Schritt::Einrichten, 1.0, ""), false).2, "System wird eingerichtet"); assert_eq!(schritt(&s(Schritt::Einrichten, 0.9, "dracut"), false).2, "Startdateien werden erneuert");
    }
    #[test] fn anzeige_geht_nie_zurueck() {
        sprache::festlegen(sprache::Sprache::De); let mut a = Anzeige::neu(); let v = a.zeichnen(false); assert_eq!(v.len(), 3); assert!(v[1][1].starts_with("--status=sx2Updates werden vorbereitet") && v[2][1] == "--status=sx3"); assert!(a.zeichnen(false).is_empty());
        a.teile = Teile { laden: 10.0, system: 90.0, ..Default::default() }; a.abschnitt(1, "x"); a.anteil = Some(0.9); a.zeichnen(true); let p = a.prozent; assert!(p > 40); a.anteil = Some(0.1); a.zeichnen(true); assert_eq!(a.prozent, p); a.fertig = true; let v = a.zeichnen(true); assert!(v.contains(&vec!["system-update".to_string(), "--progress=100".into()]));
        // Länger als ein Byte Länge nimmt Plymouth nicht an
        for z in kern::texte::TEXTE { for s in z { assert!(!s.starts_with("sx")) } } for w in ["Bitte lassen Sie den Computer eingeschaltet.", "Danach schaltet er sich von selbst aus."] { assert!(t(w).len() < 120) }
    }
    #[test] fn benutzer() {
        let n = Nutzer::aus("anna:x:1000:1000:Anna,,,:/home/anna:/bin/bash\n", 1000).unwrap(); assert_eq!((n.name.as_str(), n.heim.to_str()), ("anna", Some("/home/anna"))); let b = n.befehl(&["/usr/bin/flatpak", "update"]); assert_eq!(&b[..4], ["-u", "anna", "--", "/usr/bin/env"]); assert!(b.contains(&"HOME=/home/anna".to_string()) && b.ends_with(&["/usr/bin/flatpak".into(), "update".into()]));
        for t in ["root:x:0:0::/root:/bin/sh", "-x:x:1000:1000::/home/x:/bin/sh", "a:x:1001:1001::/home/a:/bin/sh", ""] { assert!(Nutzer::aus(t, if t.starts_with("root") { 0 } else { 1000 }).is_none(), "{t}") }
    }
}
