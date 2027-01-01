// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Lässt sich ein Programm gefahrlos deinstallieren, und welche Symbole gehören danach weg?
//! Startmenü, Taskleiste, Desktop, Dolphin und Sui-Software fragen alle hier. Die Antwort kommt nur aus Dateien und ist schnell;
//! massgebend bleibt der Dienst von Sui-Software, der jede Entfernung vorher mit apt durchspielt.
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::SystemTime};

/// Pakete, deren Verlust den Start, die Anmeldung, das Netz oder den Desktop kostet
pub const FEST: &[&str] = &[
    // Grundsystem
    "apt", "dpkg", "bash", "dash", "libc6", "libc-bin", "coreutils", "util-linux", "mount", "e2fsprogs", "dosfstools", "init", "systemd", "systemd-sysv", "systemd-cryptsetup", "systemd-resolved", "systemd-timesyncd", "udev", "kmod",
    "dbus", "dbus-user-session", "dbus-broker", "ca-certificates", "debian-archive-keyring", "gpgv", "locales", "apparmor", "ufw",
    // Start
    "dracut", "dracut-core", "plymouth", "plymouth-label", "cryptsetup", "cryptsetup-bin", "dmsetup", "libfido2-1", "fido2-tools", "grub-common", "grub2-common", "grub-efi-amd64", "grub-efi-amd64-bin", "grub-efi-amd64-signed", "shim-signed", "efibootmgr", "mokutil", "firmware-linux", "firmware-misc-nonfree", "firmware-amd-graphics", "firmware-iwlwifi", "firmware-realtek", "suissetux-boot",
    // Anmeldung und Rechte
    "sudo", "login", "passwd", "adduser", "polkitd", "polkit-kde-agent-1", "libpam-systemd", "libpam-modules", "libpam-runtime", "sddm", "kwallet6", "libpam-kwallet5",
    // Desktop
    "kwin-wayland", "kwin-common", "kwin-data", "xwayland", "qt6-wayland", "kded6", "powerdevil", "libkscreenlocker6", "plasma-integration", "xdg-desktop-portal", "xdg-desktop-portal-kde", "libgl1-mesa-dri", "pipewire", "wireplumber", "flatpak",
    // Netz
    "network-manager", "wpasupplicant",
];
/// Dürfen nur gehen, wenn im selben Zug ein Nachfolger mit gleichem Anfang kommt
pub const MIT_ERSATZ: &[&str] = &["nvidia-open", "nvidia-driver", "nvidia-kernel-", "linux-image-amd64", "linux-headers-amd64"];
/// Teile von SuisseTux, die nur aus den eingerichteten Quellen kommen dürfen, nie aus einer heruntergeladenen Datei
pub fn fest(n: &str) -> bool { FEST.contains(&n) || n.starts_with("suissetux-") || MIT_ERSATZ.iter().chain(&["linux-image-", "linux-modules-"]).any(|a| n.starts_with(a)) }

pub const SYSTEM: &str = "/usr/share/applications";
pub const FLATPAK: &str = "/var/lib/flatpak/exports/share/applications";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Art {
    /// Paket des Systems
    Paket(String),
    Flatpak(String),
    /// Eingerichtetes AppImage; verwaltet Sui-Software
    AppImage(String),
    /// Vom Benutzer oder einem Programm angelegtes Symbol, zum Beispiel ein Spiel aus Steam
    Eigen(PathBuf),
}

/// Was die Paketverwaltung über installierte Programme weiss
#[derive(Debug, Default)]
pub struct Bestand { besitzer: HashMap<String, String>, geschuetzt: HashSet<String> }

#[derive(Default)]
struct Paket { name: String, da: bool, fest: bool, arch: String, braucht: Vec<Vec<String>>, bietet: Vec<String> }

/// `a (>= 1) | b, c:any` als Gruppen von Namen
fn gruppen(s: &str) -> Vec<Vec<String>> {
    s.split(',').map(|g| g.split('|').filter_map(|w| w.split_whitespace().next()).map(|w| w.split(':').next().unwrap_or(w).to_string()).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect()
}
fn pakete(t: &str) -> Vec<Paket> {
    t.split("\n\n").filter_map(|a| {
        let mut p = Paket::default();
        for z in a.lines() {
            if z.starts_with(' ') { continue }
            let Some((k, w)) = z.split_once(": ") else { continue };
            match k {
                "Package" => p.name = w.into(),
                "Status" => p.da = w.split(' ').nth(2).is_some_and(|x| x != "not-installed" && x != "config-files"),
                "Architecture" => p.arch = w.into(),
                "Essential" | "Protected" => p.fest |= w == "yes",
                "Priority" => p.fest |= w == "required",
                "Depends" | "Pre-Depends" => p.braucht.extend(gruppen(w)),
                "Provides" => p.bietet = gruppen(w).concat(),
                _ => {}
            }
        }
        (p.da && !p.name.is_empty()).then_some(p)
    }).collect()
}
/// Alles, was ein geschütztes Paket zwingend braucht, ist auch geschützt. Gibt es dafür zwei installierte Möglichkeiten, bleibt es frei.
fn geschuetzt(alle: &[Paket]) -> HashSet<String> {
    let eigen = alle.iter().find(|p| p.name == "dpkg").map(|p| p.arch.clone()).unwrap_or_else(|| "amd64".into());
    let hier: Vec<&Paket> = alle.iter().filter(|p| p.arch == eigen || p.arch == "all").collect();
    let mut wer: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, p) in hier.iter().enumerate() { for n in std::iter::once(&p.name).chain(&p.bietet) { wer.entry(n).or_default().push(i) } }
    let mut offen: Vec<usize> = hier.iter().enumerate().filter(|(_, p)| p.fest || fest(&p.name)).map(|(i, _)| i).collect();
    let mut da: HashSet<usize> = offen.iter().copied().collect();
    while let Some(i) = offen.pop() {
        for g in &hier[i].braucht {
            let mut m: Vec<usize> = g.iter().flat_map(|n| wer.get(n.as_str()).into_iter().flatten().copied()).collect();
            m.sort_unstable(); m.dedup();
            if let [x] = m[..] && da.insert(x) { offen.push(x) }
        }
    }
    da.into_iter().map(|i| hier[i].name.clone()).collect()
}
/// Kennung eines Starters aus seinem Platz unter `applications`
fn kennung(rest: &str) -> Option<String> { Some(rest.strip_suffix(".desktop")?.replace('/', "-")).filter(|k| !k.is_empty()) }

impl Bestand {
    pub fn lesen(dpkg: &Path) -> Bestand {
        let geschuetzt = geschuetzt(&pakete(&String::from_utf8_lossy(&std::fs::read(dpkg.join("status")).unwrap_or_default())));
        let vor = format!("{SYSTEM}/");
        let mut besitzer = HashMap::new();
        for e in std::fs::read_dir(dpkg.join("info")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Some(p) = n.strip_suffix(".list") else { continue };
            let Ok(t) = std::fs::read(e.path()) else { continue };
            let t = String::from_utf8_lossy(&t);
            for k in t.lines().filter_map(|z| z.strip_prefix(&vor)).filter_map(kennung) { besitzer.insert(k, p.split(':').next().unwrap_or(p).to_string()); }
        }
        Bestand { besitzer, geschuetzt }
    }
    /// Gemerkt, bis sich an den Paketen etwas ändert
    pub fn jetzt() -> Arc<Bestand> {
        static ALT: Mutex<Option<(SystemTime, Arc<Bestand>)>> = Mutex::new(None);
        let o = Path::new("/var/lib/dpkg");
        let z = std::fs::metadata(o.join("status")).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let mut alt = ALT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((a, b)) = &*alt && *a == z { return b.clone() }
        let b = Arc::new(Bestand::lesen(o));
        *alt = Some((z, b.clone()));
        b
    }
    pub fn schutz(&self, paket: &str) -> bool { fest(paket) || self.geschuetzt.contains(paket) }
    pub fn paket(&self, id: &str) -> Option<&str> { self.besitzer.get(id).map(String::as_str) }
    /// Alle Starter, die zu einem Paket gehören
    pub fn starter(&self, paket: &str) -> Vec<String> { self.besitzer.iter().filter(|(_, p)| *p == paket).map(|(k, _)| k.clone()).collect() }
}

fn heim() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
fn umgebung(name: &str, sonst: &str) -> PathBuf { std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| heim().join(sonst)) }
fn eigene() -> PathBuf { umgebung("XDG_DATA_HOME", ".local/share").join("applications") }
fn flatpak_orte() -> [PathBuf; 2] { [FLATPAK.into(), umgebung("XDG_DATA_HOME", ".local/share").join("flatpak/exports/share/applications")] }
fn wert(datei: &Path, name: &str) -> Option<String> {
    if std::fs::metadata(datei).ok()?.len() > 1 << 20 { return None }
    let t = String::from_utf8_lossy(&std::fs::read(datei).ok()?).into_owned();
    let mut drin = false;
    for z in t.lines() {
        if z.starts_with('[') { drin = z.trim() == "[Desktop Entry]"; continue }
        if drin && let Some((k, w)) = z.split_once('=') && k.trim() == name { return Some(w.trim().to_string()) }
    }
    None
}
fn id_gut(id: &str) -> bool { !id.is_empty() && id.len() < 256 && !id.starts_with('.') && !id.contains(['/', '\0']) }

/// Darf man dieses Programm entfernen? `None`: Teil des Systems oder unbekannt, dann gibt es den Eintrag nicht.
pub fn art(id: &str) -> Option<Art> { art_mit(&Bestand::jetzt(), id, &flatpak_orte(), &eigene()) }
fn art_mit(b: &Bestand, id: &str, flatpak: &[PathBuf], eigene: &Path) -> Option<Art> {
    if !id_gut(id) { return None }
    // Eine bearbeitete Fassung im eigenen Ordner verdeckt nur das Programm des Systems
    if let Some(p) = b.paket(id) { return (!b.schutz(p)).then(|| Art::Paket(p.into())) }
    let d = format!("{id}.desktop");
    if let Some(f) = flatpak.iter().map(|o| o.join(&d)).find(|p| p.exists()) { return Some(Art::Flatpak(wert(&f, "X-Flatpak").filter(|x| id_gut(x)).unwrap_or_else(|| id.into()))) }
    if Path::new(SYSTEM).join(&d).exists() { return None }
    Some(eigene.join(&d)).filter(|p| p.is_file()).map(|p| if wert(&p, "X-SuisseTux-AppImage").as_deref() == Some(id) { Art::AppImage(id.into()) } else { Art::Eigen(p) })
}
/// Kennung zu einer Startdatei, die irgendwo liegt, zum Beispiel auf dem Desktop
pub fn von_datei(p: &Path) -> Option<String> {
    let echt = std::fs::canonicalize(p).ok()?;
    if echt.extension()? != "desktop" { return None }
    if let Ok(r) = echt.strip_prefix(SYSTEM) { return kennung(r.to_str()?) }
    // Flatpak zeigt über mehrere Verweise in seinen eigenen Baum; der Dateiname bleibt dabei gleich
    echt.file_stem()?.to_str().filter(|k| id_gut(k)).map(str::to_string)
}
/// Ein Spiel aus Steam: Entfernen kann es nur Steam selbst
pub fn steam(datei: &Path) -> Option<String> { let e = wert(datei, "Exec")?; let n: String = e.split("steam://rungameid/").nth(1)?.chars().take_while(char::is_ascii_digit).collect(); (!n.is_empty()).then_some(n) }

/// Vor dem Entfernen gemerkt, damit danach jedes Symbol verschwindet
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spur { pub starter: Vec<String>, pub befehle: Vec<String> }
impl Spur {
    pub fn pakete<S: AsRef<str>>(namen: &[S]) -> Spur {
        let b = Bestand::jetzt();
        let starter: Vec<String> = namen.iter().flat_map(|n| b.starter(n.as_ref())).collect();
        let befehle = starter.iter().filter_map(|i| wert(&Path::new(SYSTEM).join(format!("{i}.desktop")), "Exec")).collect();
        Spur { starter, befehle }
    }
    pub fn flatpak(kennung: &str) -> Spur {
        let mut s = Spur::default();
        for o in flatpak_orte() { for e in std::fs::read_dir(o).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "desktop") && wert(&p, "X-Flatpak").as_deref() == Some(kennung) && let Some(k) = p.file_stem().and_then(|k| k.to_str()) && !s.starter.iter().any(|x| x == k) { s.starter.push(k.into()); s.befehle.extend(wert(&p, "Exec")) }
        } }
        if s.starter.is_empty() { s.starter.push(kennung.into()) }
        s
    }
    /// Räumt die Symbole weg und nennt die Kennungen, die es wirklich nicht mehr gibt
    pub fn aufraeumen(&self) -> Vec<String> {
        let mut orte = vec![PathBuf::from(SYSTEM), "/usr/local/share/applications".into()]; orte.extend(flatpak_orte());
        self.aufraeumen_in(&orte, &eigene(), &umgebung("XDG_CONFIG_HOME", ".config").join("autostart"), schreibtisch().as_deref())
    }
    fn aufraeumen_in(&self, system: &[PathBuf], eigene: &Path, autostart: &Path, tisch: Option<&Path>) -> Vec<String> {
        let weg: Vec<String> = self.starter.iter().filter(|i| id_gut(i) && !system.iter().any(|o| o.join(format!("{i}.desktop")).exists())).cloned().collect();
        // Ist auch nur ein Starter noch da, könnte ein gleicher Befehl ihm gehören
        let befehle: &[String] = if weg.len() == self.starter.len() { &self.befehle } else { &[] };
        for i in &weg { for o in [eigene, autostart] { let _ = std::fs::remove_file(o.join(format!("{i}.desktop"))); } }
        for e in tisch.and_then(|t| std::fs::read_dir(t).ok()).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") { continue }
            let nach = std::fs::read_link(&p).ok();
            let heisst = |p: &Path| p.file_stem().and_then(|k| k.to_str()).is_some_and(|k| weg.iter().any(|w| w == k));
            if heisst(&p) || nach.as_deref().is_some_and(heisst) || wert(&p, "Exec").is_some_and(|x| befehle.contains(&x)) { let _ = std::fs::remove_file(&p); }
        }
        weg
    }
}
/// Ordner des Desktops; ist er der persönliche Ordner selbst, gibt es keinen
fn schreibtisch() -> Option<PathBuf> {
    let t = std::fs::read_to_string(umgebung("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    let w = t.lines().find_map(|z| z.trim().strip_prefix("XDG_DESKTOP_DIR=")).map(|w| w.trim_matches('"').replace("$HOME", &heim().to_string_lossy()));
    let p = w.map(PathBuf::from).unwrap_or_else(|| heim().join("Desktop"));
    (p.is_absolute() && p != heim() && p.is_dir()).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("entfernbar-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap(); o }
    const STATUS: &str = "Package: dpkg\nEssential: yes\nStatus: install ok installed\nArchitecture: amd64\n\nPackage: suissetux-desktop\nStatus: install ok installed\nArchitecture: amd64\nDepends: dolphin (>= 4), ark | zip, mta\nRecommends: vlc\n\nPackage: dolphin\nStatus: install ok installed\nArchitecture: amd64\nDepends: libkf6:any\n\nPackage: libkf6\nStatus: install ok installed\nArchitecture: amd64\nDescription: x\n Depends: vlc\n\nPackage: ark\nStatus: install ok installed\nArchitecture: amd64\n\nPackage: vlc\nStatus: install ok installed\nArchitecture: amd64\n\nPackage: postfix\nStatus: install ok installed\nArchitecture: amd64\nProvides: mta (= 1)\n\nPackage: exim\nStatus: install ok installed\nArchitecture: amd64\nProvides: mta\n\nPackage: alt\nStatus: deinstall ok config-files\nArchitecture: amd64\n";
    #[test]
    fn schutz_geht_durch_die_abhaengigkeiten() {
        let g = geschuetzt(&pakete(STATUS));
        for n in ["dpkg", "suissetux-desktop", "dolphin", "libkf6", "ark"] { assert!(g.contains(n), "{n}") }
        for n in ["vlc", "postfix", "exim", "alt"] { assert!(!g.contains(n), "{n}") }
    }
    #[test]
    fn wer_darf_gehen() {
        let o = ordner("art"); let (f, e) = (o.join("f"), o.join("e"));
        for x in ["info", "f", "e"] { std::fs::create_dir_all(o.join(x)).unwrap() }
        std::fs::write(o.join("status"), STATUS).unwrap();
        std::fs::write(o.join("info/vlc.list"), "/usr/bin/vlc\n/usr/share/applications/vlc.desktop\n").unwrap();
        std::fs::write(o.join("info/dolphin.list"), "/usr/share/applications/org.kde.dolphin.desktop\n/usr/share/applications/kde/zwei.desktop\n").unwrap();
        std::fs::write(f.join("org.x.Y.desktop"), "[Desktop Entry]\nExec=flatpak run org.x.Y\nX-Flatpak=org.x.Y\n").unwrap();
        for (n, t) in [("vlc", "Exec=vlc"), ("spiel", "Exec=steam steam://rungameid/440")] { std::fs::write(e.join(format!("{n}.desktop")), format!("[Desktop Entry]\n{t}\n")).unwrap() }
        let b = Bestand::lesen(&o); let a = |i: &str| art_mit(&b, i, std::slice::from_ref(&f), &e);
        assert_eq!(a("vlc"), Some(Art::Paket("vlc".into())));
        assert_eq!((a("org.kde.dolphin"), a("kde-zwei"), a("gibt-es-nicht-xyz"), a("../vlc"), a("")), (None, None, None, None, None));
        assert_eq!(a("org.x.Y"), Some(Art::Flatpak("org.x.Y".into())));
        assert_eq!(a("spiel"), Some(Art::Eigen(e.join("spiel.desktop"))));
        assert_eq!((steam(&e.join("spiel.desktop")).as_deref(), steam(&e.join("vlc.desktop"))), (Some("440"), None));
        std::fs::remove_dir_all(o).unwrap();
    }
    #[test]
    fn alle_symbole_gehen_mit() {
        let o = ordner("spur"); let p = |n: &str| o.join(n);
        for x in ["sys", "eigen", "auto", "tisch"] { std::fs::create_dir_all(p(x)).unwrap() }
        let d = |n: &str, e: &str| std::fs::write(p(n), format!("[Desktop Entry]\nExec={e}\n")).unwrap();
        for n in ["eigen/vlc", "auto/vlc", "tisch/vlc", "tisch/Mein Film"] { d(&format!("{n}.desktop"), "vlc %U") }
        for n in ["eigen/kate", "tisch/kate"] { d(&format!("{n}.desktop"), "kate") }
        std::fs::write(p("tisch/vlc.txt"), "bleibt").unwrap();
        std::os::unix::fs::symlink("/usr/share/applications/vlc.desktop", p("tisch/Verweis.desktop")).unwrap();
        let s = Spur { starter: vec!["vlc".into()], befehle: vec!["vlc %U".into()] };
        let tu = |s: &Spur| s.aufraeumen_in(&[p("sys")], &p("eigen"), &p("auto"), Some(&p("tisch")));
        // Solange das Programm noch da ist, geschieht nichts
        d("sys/vlc.desktop", "vlc %U"); assert!(tu(&s).is_empty() && p("tisch/vlc.desktop").exists());
        std::fs::remove_file(p("sys/vlc.desktop")).unwrap(); assert_eq!(tu(&s), ["vlc"]);
        let rest = |n: &str| { let mut v: Vec<String> = std::fs::read_dir(p(n)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
        assert_eq!((rest("eigen"), rest("auto"), rest("tisch")), (vec!["kate.desktop".to_string()], vec![], vec!["kate.desktop".to_string(), "vlc.txt".into()]));
        std::fs::remove_dir_all(o).unwrap();
    }
    /// Auf dem laufenden System ansehen: ENTFERNBAR=1
    #[test]
    fn dieses_system() {
        if std::env::var_os("ENTFERNBAR").is_none() { return }
        let z = std::time::Instant::now(); let b = Bestand::jetzt(); println!("gelesen in {:?}, geschützt {}", z.elapsed(), b.geschuetzt.len());
        let mut v: Vec<_> = b.besitzer.iter().collect(); v.sort(); for (k, p) in v { println!("{} {k} ({p})", if b.schutz(p) { "FEST" } else { "frei" }) }
    }
}
