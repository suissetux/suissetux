// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Laufende Apps und Prozesse des angemeldeten Benutzers. Beenden lässt sich nur, was als App gestartet wurde: Desktop, Fensterverwalter und Sitzungsdienste sind geschützt.
use crate::{text::sauber, wurzel::Wurzel};
use kern::apps::{self, App};
use rustix::process::{Pid, PidfdFlags, Signal, getuid, pidfd_open, pidfd_send_signal};
use std::{collections::{BTreeMap, HashMap}, os::unix::fs::MetadataExt, time::{Duration, Instant}};

/// Prozessnummer und Startzeit: Nummern werden wieder vergeben, beide zusammen nicht
pub type Prozess = (i32, u64);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Programm { pub schluessel: String, pub name: String, /// Symbolname der App; leer, wenn keine App dahintersteht
    pub symbol: String, /// Zweite Zeile: zu welcher App ein Prozess gehört, oder seine Nummer
    pub zusatz: String, pub prozesse: Vec<Prozess>, /// Anteil am ganzen Prozessor in Prozent
    pub cpu: Option<f32>, pub speicher: u64, pub geschuetzt: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Programme { pub apps: Vec<Programm>, pub prozesse: Vec<Programm> }

struct Stand { eltern: i32, start: u64, ticks: u64, name: String }
/// `/proc/<nr>/stat`; der Name darf selbst Klammern und Leerzeichen enthalten
fn stat(t: &str) -> Option<Stand> {
    let (a, b) = (t.find('(')?, t.rfind(')')?); let f: Vec<&str> = t.get(b + 1..)?.split_whitespace().collect(); if *f.first()? == "Z" { return None } let z = |i: usize| f.get(i)?.parse::<u64>().ok();
    Some(Stand { eltern: f.get(1)?.parse().ok()?, ticks: z(11)?.checked_add(z(12)?)?, start: z(19)?, name: sauber(t.get(a + 1..b)?, 40) })
}
/// Ohne diese Programme steht der Desktop still. Der Kernel kürzt Namen auf 15 Zeichen, verglichen wird darum nur so weit.
const DESKTOP: &[&str] = &["systemd", "(sd-pam)", "dbus-daemon", "dbus-broker", "dbus-broker-launch", "kwin_wayland", "kwin_wayland_wrapper", "kwin_x11", "Xwayland", "Xorg", "suissetux-schale", "suissetux-sitzung", "suissetux-xsettings", "pipewire", "pipewire-pulse", "wireplumber", "pulseaudio", "xdg-desktop-portal", "xdg-desktop-portal-kde", "xdg-desktop-portal-gtk", "xdg-document-portal", "xdg-permission-store", "polkit-kde-authentication-agent-1", "org_kde_powerdevil", "kded6", "kwalletd6", "ksecretd", "gnome-keyring-daemon", "kscreenlocker_greet", "kglobalacceld", "at-spi-bus-launcher", "at-spi2-registryd", "gvfsd", "plasmashell", "gnome-shell", "cinnamon", "cinnamon-session", "ssh-agent", "gpg-agent", "suisysteminfo"];
fn desktop(n: &str) -> bool { let k = |s: &str| s.chars().take(15).collect::<String>(); DESKTOP.iter().any(|d| k(d) == k(n)) }
/// Hinter diesen Namen kann alles stecken; sie verraten keine App
const ALLES: &[&str] = &["sh", "bash", "dash", "zsh", "fish", "env", "python", "python3", "perl", "ruby", "node", "java", "flatpak", "bwrap", "sudo", "pkexec"];
/// Als App gestartet: eigene Einheit im Bereich der Apps, kein Dienst der Sitzung
fn als_app(cgroup: &str) -> bool { cgroup.split_once("/app.slice/").is_some_and(|(_, r)| { let e = r.trim().split('/').next().unwrap_or(""); e.starts_with("app-") || e.ends_with(".scope") }) }

struct Bekannt { cgroup: String, name: String, ticks: u64 }
#[derive(Default)]
pub struct Leser { bekannt: HashMap<Prozess, Bekannt>, zuletzt: Option<Instant>, apps: Vec<App>, geladen: Option<Instant> }
impl Leser {
    pub fn vergessen(&mut self) { self.bekannt.clear(); self.zuletzt = None }
    pub fn lesen(&mut self, w: &Wurzel) -> Programme { if self.geladen.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) { self.apps = apps::alle(); self.geladen = Some(Instant::now()) } self.lesen_um(w, Instant::now()) }
    pub fn lesen_um(&mut self, w: &Wurzel, jetzt: Instant) -> Programme {
        let ich = getuid().as_raw(); let seite = rustix::param::page_size() as u64; let takt = rustix::param::clock_ticks_per_second().max(1) as f32; let kerne = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32; let dt = self.zuletzt.map(|z| jetzt.duration_since(z).as_secs_f32()).filter(|d| *d > 0.2); self.zuletzt = Some(jetzt);
        let mut neu: HashMap<Prozess, Bekannt> = HashMap::new(); let mut eltern: HashMap<i32, i32> = HashMap::new(); let mut zeilen: Vec<(Prozess, Option<f32>, u64)> = vec![];
        for n in std::fs::read_dir(w.pfad("/proc")).into_iter().flatten().flatten() {
            let Some(nr) = n.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue }; if n.metadata().map_or(true, |m| m.uid() != ich) { continue } let o = format!("/proc/{nr}");
            let Some(s) = w.bytes(&format!("{o}/stat"), 4096).and_then(|b| stat(&String::from_utf8_lossy(&b))) else { continue }; let p = (nr, s.start); eltern.insert(nr, s.eltern);
            let speicher = w.text(&format!("{o}/statm")).and_then(|t| { let mut f = t.split(' ').skip(1).map(|x| x.parse::<u64>().ok()); Some(f.next()??.saturating_sub(f.next()??).saturating_mul(seite)) }).unwrap_or(0);
            let alt = self.bekannt.remove(&p); let cpu = alt.as_ref().zip(dt).map(|(a, dt)| (s.ticks.saturating_sub(a.ticks) as f32 / takt / dt / kerne * 100.0).clamp(0.0, 100.0));
            // Vom Aufruf zählt nur der Name des Programms: Weiter hinten können Passwörter stehen
            let b = alt.map(|a| Bekannt { ticks: s.ticks, ..a }).unwrap_or_else(|| { let c = w.bytes(&format!("{o}/cmdline"), 4096).unwrap_or_default(); let lang = String::from_utf8_lossy(c.split(|b| *b == 0).next().unwrap_or(&[])).split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string(); Bekannt { cgroup: w.datei(&format!("{o}/cgroup")).unwrap_or_default(), name: if s.name.len() >= 15 && lang.starts_with(&s.name) { sauber(&lang, 40) } else { s.name.clone() }, ticks: s.ticks } });
            neu.insert(p, b); zeilen.push((p, cpu, speicher));
        }
        self.bekannt = neu; let mut gruppen: BTreeMap<String, Programm> = BTreeMap::new(); let mut prozesse = vec![];
        for (p, cpu, speicher) in zeilen {
            let b = &self.bekannt[&p]; let geschuetzt = desktop(&b.name) || !als_app(&b.cgroup); let mut app = apps::aus_einheit(&self.apps, &b.cgroup).map(|a| a.0); if app.is_none() && !desktop(&b.name) && !ALLES.contains(&b.name.as_str()) { app = apps::zu_fenster(&self.apps, &b.name).filter(|a| !a.versteckt) }
            prozesse.push(Programm { schluessel: format!("{}-{}", p.0, p.1), name: b.name.clone(), symbol: app.map(|a| a.symbol.clone()).unwrap_or_default(), zusatz: match app { Some(a) => format!("{}, {}", a.name, p.0), None => p.0.to_string() }, prozesse: vec![p], cpu, speicher, geschuetzt });
            let Some(a) = app else { continue }; let g = gruppen.entry(a.id.clone()).or_insert_with(|| Programm { schluessel: a.id.clone(), name: a.name.clone(), symbol: a.symbol.clone(), zusatz: a.gattung.clone(), ..Default::default() });
            g.prozesse.push(p); g.speicher = g.speicher.saturating_add(speicher); g.cpu = match (g.cpu, cpu) { (Some(a), Some(b)) => Some((a + b).min(100.0)), (a, b) => a.or(b) }; g.geschuetzt |= geschuetzt;
        }
        Programme { apps: gruppen.into_values().collect(), prozesse }
    }
}
/// Schickt den Prozessen das Zeichen zum Beenden; gibt zurück, wie viele es bekommen haben. `sofort` lässt ihnen keine Zeit zum Speichern.
/// Vorher wird noch einmal geprüft, dass es derselbe eigene, ungeschützte Prozess ist.
pub fn beenden(w: &Wurzel, p: &Programm, sofort: bool) -> usize {
    if p.geschuetzt { return 0 } let nummern: Vec<i32> = p.prozesse.iter().map(|p| p.0).collect(); let ich = getuid().as_raw();
    p.prozesse.iter().filter(|(nr, start)| (|| {
        // Der Griff gehört zu genau diesem Prozess, auch wenn die Nummer gleich darauf neu vergeben wird
        let griff = pidfd_open(Pid::from_raw(*nr).filter(|_| *nr > 1)?, PidfdFlags::empty()).ok()?; let o = format!("/proc/{nr}"); let s = stat(&w.datei(&format!("{o}/stat"))?)?; if s.start != *start || std::fs::metadata(w.pfad(&o)).ok()?.uid() != ich || desktop(&s.name) || !als_app(&w.datei(&format!("{o}/cgroup"))?) { return None }
        // Beim sanften Beenden räumt das Hauptprogramm seine Helfer selbst auf
        if !sofort && nummern.contains(&s.eltern) { return None } pidfd_send_signal(&griff, if sofort { Signal::KILL } else { Signal::TERM }).ok()
    })().is_some()).count()
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn zeilen() { let z = "77 (a) b (c)) S 5 1 1 0 -1 0 0 0 0 0 30 12 0 0 20 0 1 0 9000 1 1 1"; let s = stat(z).unwrap(); assert_eq!((s.eltern, s.start, s.ticks, s.name.as_str()), (5, 9000, 42, "a) b (c)")); assert!(stat("77 (x) Z 5 1").is_none() && stat("").is_none() && stat(")(").is_none() && stat("1 (x) S").is_none()) }
    #[test] fn schutz() {
        for n in ["kwin_wayland", "polkit-kde-auth", "suissetux-schal", "xdg-desktop-por", "systemd", "suisysteminfo"] { assert!(desktop(n), "{n}") } assert!(!desktop("firefox") && !desktop("steam"));
        let o = "0::/user.slice/user-1000.slice/user@1000.service"; for (c, ja) in [("/app.slice/app-suissetux-firefox@1a.service\n", true), ("/app.slice/app-flatpak-x-1.scope", true), ("/session.slice/plasma-kwin_wayland.service", false), ("/app.slice/dbus.service", false), ("/init.scope", false), ("/background.slice/x.service", false)] { assert_eq!(als_app(&format!("{o}{c}")), ja, "{c}") } assert!(!als_app("0::/user.slice/user-1000.slice/session-2.scope"));
    }
}
