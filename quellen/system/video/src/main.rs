// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-video: Videobeschleunigung für Chromium-Browser (Chrome, Brave, Edge, Chromium, Vivaldi, Opera) mit NVIDIA-Karten. Bei AMD und Intel schalten die Browser sie selbst ein.
//!
//! `start <programm> [angaben …]`  startet den Browser, mit den nötigen Schaltern nur dann, wenn Karte und Treiber passen. Sonst startet er unverändert.
//! `einrichten`                    (root, nach jeder Änderung an Programmen) legt für installierte Browser einen Startmenü-Eintrag nach /usr/local/share/applications, der über `start` geht.
//! `konto`                         (Benutzer, beim Anmelden) dasselbe für Browser von Flathub, über deren eigene Schalterdatei.
//!
//! Am Browser selbst wird nichts verändert, darum bleibt bei seinen Updates alles bestehen. Gemessen auf RTX 5080 mit 4K60 (Wissen/03-Desktop-und-Grafik.md): gleich viele Bilder zur gleichen Zeit, ein Achtel der Last.
use std::{ffi::OsString, fs, io, os::unix::process::CommandExt, path::{Path, PathBuf}, process::{Command, ExitCode}};

const EINTRAEGE: &str = "/usr/share/applications"; const EIGENE: &str = "/usr/local/share/applications"; const MARKE: &str = "X-SuisseTux-Video=true"; const SELBST: &str = "/usr/lib/suissetux/video";
const MERKMALE: &str = "AcceleratedVideoDecodeLinuxGL,AcceleratedVideoDecodeLinuxZeroCopyGL,VaapiOnNvidiaGPUs,VaapiIgnoreDriverChecks";
/// Ab diesem NVIDIA-Treiber arbeiten Chromium und der Videotreiber zusammen
const TREIBER_AB: (u32, u32) = (565, 57);
const BROWSER: &[&str] = &["google-chrome", "brave-browser", "brave-origin", "microsoft-edge", "chromium", "chromium-browser", "vivaldi", "opera"];
/// Flathub: Kennung und Name der Schalterdatei
const FLATPAKS: &[(&str, &str)] = &[("com.google.Chrome", "chrome"), ("com.brave.Browser", "brave"), ("com.microsoft.Edge", "edge"), ("org.chromium.Chromium", "chromium")];

fn lies(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default() }
fn version(t: &str) -> Option<(u32, u32)> { let mut i = t.trim().split('.').map(str::parse); Some((i.next()?.ok()?, i.next()?.ok()?)) }
/// Hängen alle angeschlossenen Bildschirme an NVIDIA-Karten? Bei Notebooks mit zwei Karten rechnet der Browser auf der anderen, dort würde der Schalter schaden.
fn nur_nvidia(drm: &Path) -> bool {
    let mut n = 0;
    for e in fs::read_dir(drm).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().contains('-') || lies(e.path().join("status")).trim() != "connected" { continue }
        if lies(e.path().join("device/device/vendor")).trim() != "0x10de" { return false } n += 1;
    }
    n > 0
}
fn passt(wurzel: &Path) -> bool {
    version(&lies(wurzel.join("sys/module/nvidia/version"))).is_some_and(|v| v >= TREIBER_AB) && lies(wurzel.join("sys/module/nvidia_drm/parameters/modeset")).trim() == "Y"
        && wurzel.join("usr/lib/x86_64-linux-gnu/dri/nvidia_drv_video.so").exists() && nur_nvidia(&wurzel.join("sys/class/drm"))
}
/// Die Angaben für den Browser. Eigene Schalter des Benutzers bleiben gültig: Chromium nimmt von `--enable-features` nur die letzte Angabe, darum werden sie zusammengelegt.
fn angaben(rest: Vec<OsString>) -> Vec<OsString> {
    let mut m = MERKMALE.to_string(); let mut r = vec![];
    for a in rest { match a.to_str().and_then(|a| a.strip_prefix("--enable-features=")) { Some(x) => { m.push(','); m.push_str(x) } None => r.push(a) } }
    r.insert(0, format!("--enable-features={m}").into()); r
}
fn abgeschaltet(a: &[OsString]) -> bool { std::env::var_os("SUISSETUX_VIDEO_AUS").is_some() || a.iter().any(|a| a == "--disable-gpu" || a == "--disable-accelerated-video-decode") }
fn start(mut a: impl Iterator<Item = OsString>) -> ExitCode {
    let Some(p) = a.next() else { eprintln!("Aufruf: suissetux-video start <programm> …"); return ExitCode::from(2) };
    let rest: Vec<_> = a.collect(); let mut c = Command::new(&p);
    if !abgeschaltet(&rest) && passt(Path::new("/")) { c.env("LIBVA_DRIVER_NAME", "nvidia").env("NVD_BACKEND", "direct").args(angaben(rest)); } else { c.args(rest); }
    let f = c.exec(); eprintln!("{}: {f}", p.to_string_lossy()); ExitCode::from(127)
}

/// Ist das der Startbefehl eines bekannten Browsers? Auch „-stable“, „-beta“ und so weiter gelten.
fn browser(programm: &str) -> bool { let n = programm.rsplit('/').next().unwrap_or(""); BROWSER.iter().any(|b| n == *b || n.strip_prefix(b).is_some_and(|r| ["-stable", "-beta", "-dev", "-unstable", "-nightly", "-canary"].contains(&r))) }
/// Setzt `start` vor jeden Startbefehl des Eintrags; `None`, wenn es kein Browser ist
fn umgeschrieben(t: &str) -> Option<String> {
    let mut da = false; let mut v = String::with_capacity(t.len() + 400);
    for z in t.lines() {
        match z.strip_prefix("Exec=") { Some(b) if browser(b.split_whitespace().next().unwrap_or("")) => { da = true; v.push_str(&format!("Exec={SELBST} start {b}")) } _ => v.push_str(z) }
        v.push('\n'); if z.trim() == "[Desktop Entry]" { v.push_str(MARKE); v.push('\n') }
    }
    da.then_some(v)
}
fn schreiben(p: &Path, t: &str) -> io::Result<()> { let n = p.with_extension("neu"); fs::write(&n, t)?; fs::rename(n, p) }
fn einrichten(von: &Path, nach: &Path) -> io::Result<()> {
    let unser = |p: &Path| lies(p).lines().any(|z| z == MARKE); let ist = |p: &PathBuf| p.extension().is_some_and(|x| x == "desktop"); let mut soll = vec![];
    for p in fs::read_dir(von).into_iter().flatten().flatten().map(|e| e.path()).filter(ist) {
        let (Some(n), Some(t)) = (p.file_name(), umgeschrieben(&lies(&p))) else { continue }; let z = nach.join(n); soll.push(z.clone());
        // Einen Eintrag, den jemand selbst dort abgelegt hat, lassen wir in Ruhe
        if z.symlink_metadata().is_ok() && !unser(&z) || lies(&z) == t { continue }
        fs::create_dir_all(nach)?; schreiben(&z, &t)?;
    }
    for p in fs::read_dir(nach).into_iter().flatten().flatten().map(|e| e.path()).filter(ist) { if !soll.contains(&p) && unser(&p) { fs::remove_file(p)? } }
    Ok(())
}

const ANFANG: &str = "# SuisseTux Videobeschleunigung: Anfang (wird verwaltet, eigene Zeilen bitte darunter)"; const SCHLUSS: &str = "# SuisseTux Videobeschleunigung: Schluss";
/// Der Inhalt der Schalterdatei mit oder ohne unseren Teil
fn schalterdatei(alt: &str, an: bool) -> String {
    let mut v = String::new(); let mut drin = false;
    if an { v.push_str(&format!("{ANFANG}\n--enable-features={MERKMALE}\n{SCHLUSS}\n")) }
    for z in alt.lines() { if z == ANFANG { drin = true } if !drin { v.push_str(z); v.push('\n') } if z == SCHLUSS { drin = false } }
    v
}
fn konto(heim: &Path, da: impl Fn(&str) -> bool, passt: bool) -> io::Result<()> {
    for (id, name) in FLATPAKS {
        if !da(id) { continue } let p = heim.join(".var/app").join(id).join("config").join(format!("{name}-flags.conf")); let alt = lies(&p);
        // Eigene Angaben zu --enable-features gehen vor, Chromium nähme sonst nur eine von beiden
        let eigen = schalterdatei(&alt, false).lines().any(|z| z.trim_start().starts_with("--enable-features")); let neu = schalterdatei(&alt, passt && !eigen); if neu == alt { continue }
        if let Some(o) = p.parent() { fs::create_dir_all(o)? } schreiben(&p, &neu)?;
    }
    Ok(())
}
fn main() -> ExitCode {
    let mut a = std::env::args_os().skip(1);
    let r = match a.next().as_ref().and_then(|a| a.to_str()) {
        Some("start") => return start(a), Some("einrichten") => einrichten(Path::new(EINTRAEGE), Path::new(EIGENE)),
        Some("konto") => { let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from) else { return ExitCode::from(2) };
            let orte = [PathBuf::from("/var/lib/flatpak/app"), h.join(".local/share/flatpak/app")]; konto(&h, |id| orte.iter().any(|o| o.join(id).exists()), passt(Path::new("/"))) }
        _ => { eprintln!("Aufruf: suissetux-video start <programm> … | einrichten | konto"); return ExitCode::from(2) }
    };
    match r { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("suissetux-video: {e}"); ExitCode::FAILURE } }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ordner(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("sx-video-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir_all(&p).unwrap(); p }
    const D: &str = "[Desktop Entry]\nName=Brave\nExec=/usr/bin/brave-origin-stable %U\nIcon=x\n[Desktop Action neu]\nExec=/usr/bin/brave-origin-stable --incognito\n";
    #[test] fn nur_browser() {
        for b in ["/usr/bin/google-chrome-stable", "google-chrome", "/usr/bin/brave-browser", "brave-origin-stable", "/usr/bin/microsoft-edge-stable", "chromium"] { assert!(browser(b), "{b}") }
        for b in ["/usr/bin/firefox", "chrome-remote-desktop", "google-chrome-irgendwas", "claude-desktop", ""] { assert!(!browser(b), "{b}") }
    }
    #[test] fn eintrag() {
        let t = umgeschrieben(D).unwrap(); assert!(t.contains("Exec=/usr/lib/suissetux/video start /usr/bin/brave-origin-stable %U\n") && t.contains("start /usr/bin/brave-origin-stable --incognito\n") && t.contains(MARKE) && t.contains("Icon=x"));
        assert!(umgeschrieben("[Desktop Entry]\nExec=dolphin\n").is_none());
    }
    #[test] fn folgt_dem_original() {
        let o = ordner("ein"); let (v, n) = (o.join("a"), o.join("b")); fs::create_dir_all(&v).unwrap(); fs::write(v.join("brave.desktop"), D).unwrap(); fs::write(v.join("kate.desktop"), "[Desktop Entry]\nExec=kate\n").unwrap();
        einrichten(&v, &n).unwrap(); assert_eq!(fs::read_dir(&n).unwrap().count(), 1); fs::write(n.join("eigen.desktop"), "[Desktop Entry]\nExec=google-chrome\n").unwrap();
        fs::write(v.join("brave.desktop"), D.replace("Name=Brave", "Name=Neu")).unwrap(); einrichten(&v, &n).unwrap(); assert!(lies(n.join("brave.desktop")).contains("Name=Neu"));
        fs::remove_file(v.join("brave.desktop")).unwrap(); einrichten(&v, &n).unwrap(); assert!(!n.join("brave.desktop").exists() && n.join("eigen.desktop").exists());
        fs::write(v.join("eigen.desktop"), D).unwrap(); einrichten(&v, &n).unwrap(); assert!(!lies(n.join("eigen.desktop")).contains(MARKE)); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn schalter_zusammen() {
        let a = angaben(["https://a.ch", "--enable-features=Meins", "--incognito"].map(OsString::from).to_vec()); assert_eq!(a[0].to_str().unwrap(), format!("--enable-features={MERKMALE},Meins")); assert_eq!(a[1..], ["https://a.ch", "--incognito"].map(OsString::from));
        assert!(abgeschaltet(&["--disable-gpu".into()]) && !abgeschaltet(&["https://a.ch".into()]));
    }
    #[test] fn flatpak_datei() {
        let e = schalterdatei("--force-dark-mode\n", true); assert!(e.contains(MERKMALE) && e.ends_with("--force-dark-mode\n")); assert_eq!(schalterdatei(&e, true), e); assert_eq!(schalterdatei(&e, false), "--force-dark-mode\n");
        let o = ordner("konto"); konto(&o, |i| i == "com.google.Chrome", true).unwrap(); let p = o.join(".var/app/com.google.Chrome/config/chrome-flags.conf"); assert!(lies(&p).contains(MERKMALE) && !o.join(".var/app/com.brave.Browser").exists());
        fs::write(&p, format!("{}--enable-features=Eigenes\n", lies(&p))).unwrap(); konto(&o, |i| i == "com.google.Chrome", true).unwrap(); assert_eq!(lies(&p), "--enable-features=Eigenes\n"); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn karte() {
        let o = ordner("karte"); let s = |p: &str, t: &str| { let p = o.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap() };
        s("sys/module/nvidia/version", "620.85.02\n"); s("sys/module/nvidia_drm/parameters/modeset", "Y\n"); s("usr/lib/x86_64-linux-gnu/dri/nvidia_drv_video.so", ""); assert!(!passt(&o));
        s("sys/class/drm/card1-DP-1/status", "connected\n"); s("sys/class/drm/card1-DP-1/device/device/vendor", "0x10de\n"); s("sys/class/drm/card0-HDMI-A-1/status", "disconnected\n"); assert!(passt(&o));
        s("sys/class/drm/card0-eDP-1/status", "connected\n"); s("sys/class/drm/card0-eDP-1/device/device/vendor", "0x1002\n"); assert!(!passt(&o)); fs::remove_file(o.join("sys/class/drm/card0-eDP-1/status")).unwrap();
        s("sys/module/nvidia/version", "550.10\n"); assert!(!passt(&o)); fs::remove_dir_all(o).unwrap();
    }
}
