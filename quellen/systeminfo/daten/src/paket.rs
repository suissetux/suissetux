// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Installierte Pakete aus den Listen von dpkg und Flatpak. Ob ein Paket das neuste ist, weiss nur apt.
use crate::{text::sauber, wurzel::Wurzel};
use std::{collections::BTreeMap, process::{Command, Stdio}, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pakete { pub deb: usize, pub flatpak: usize, fassungen: BTreeMap<String, String> }
/// Von diesen Paketen interessiert die Fassung
fn wichtig(n: &str) -> bool { ["linux-", "firmware-linux", "nvidia-driver", "libnvidia-compute", "nvidia-dkms", "kwin", "mesa-vulkan", "suissetux", "amd64-microcode", "intel-microcode"].iter().any(|a| n.starts_with(a)) }
pub fn lesen(w: &Wurzel) -> Pakete {
    let mut p = Pakete::default(); let t = w.bytes("/var/lib/dpkg/status", 64 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    for a in t.split("\n\n") {
        let mut f = ("", "", ""); for z in a.lines() { if let Some(x) = z.strip_prefix("Package: ") { f.0 = x } else if let Some(x) = z.strip_prefix("Status: ") { f.1 = x } else if let Some(x) = z.strip_prefix("Version: ") { f.2 = x } }
        if !f.0.is_empty() && f.1.split(' ').next_back() == Some("installed") { p.deb += 1; if wichtig(f.0) { p.fassungen.insert(sauber(f.0, 80), sauber(f.2, 80)); } }
    }
    let heim = std::env::var("XDG_DATA_HOME").ok().filter(|_| w.echt()).unwrap_or_else(|| format!("{}/.local/share", std::env::var("HOME").unwrap_or_default()));
    p.flatpak = w.ordner("/var/lib/flatpak/app").len() + if w.echt() { w.ordner(&format!("{heim}/flatpak/app")).len() } else { 0 }; p
}
impl Pakete {
    pub fn alle(&self) -> usize { self.deb + self.flatpak }
    pub fn fassung(&self, n: &str) -> Option<&str> { self.fassungen.get(n).map(String::as_str) }
    pub fn mit(&self, anfang: &str) -> Option<(&str, &str)> { self.fassungen.iter().find(|p| p.0.starts_with(anfang)).map(|p| (p.0.as_str(), p.1.as_str())) }
    /// Paket mit dem Grafiktreiber
    pub fn nvidia(&self) -> Option<(&str, &str)> { self.fassungen.get_key_value("nvidia-driver").map(|p| (p.0.as_str(), p.1.as_str())).or_else(|| self.fassungen.iter().find(|p| p.0.starts_with("nvidia-driver-") && !p.0.contains("assistant")).map(|p| (p.0.as_str(), p.1.as_str()))) }
}
/// Die Paketverwaltung sagt, ob es das neuste Paket ist: `Some(true)` nur, wenn sie es bestätigt. Es wird nichts heruntergeladen.
pub fn neuste(paket: &str) -> Option<bool> {
    if paket.is_empty() || !paket.bytes().all(|b| b.is_ascii_alphanumeric() || b"-+.:".contains(&b)) || paket.starts_with('-') { return None }
    let t = lauf("/usr/bin/apt-cache", &["policy", paket])?; let z = |k: &str| t.lines().find_map(|z| z.trim().strip_prefix(k)).map(|s| s.trim().to_string()); let (da, neu) = (z("Installed:")?, z("Candidate:")?); (da != "(none)" && neu != "(none)").then_some(da == neu)
}
/// Festes Programm mit festen Angaben, höchstens fünf Sekunden. Nur die Ausgabe eines gelungenen Laufs zählt.
fn lauf(p: &str, a: &[&str]) -> Option<String> { ausgabe(p, a).filter(|(gut, _)| *gut).map(|(_, t)| t) }
/// Dasselbe, mit der Angabe, ob das Programm zufrieden war
pub(crate) fn ausgabe(p: &str, a: &[&str]) -> Option<(bool, String)> {
    use std::io::Read; let mut k = Command::new(p).args(a).env_clear().env("LC_ALL", "C").env("PATH", "/usr/bin:/bin").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let mut aus = k.stdout.take()?;
    let faden = std::thread::spawn(move || { let mut s = String::new(); let _ = aus.by_ref().take(1 << 20).read_to_string(&mut s); s }); let ab = Instant::now();
    loop { match k.try_wait() { Ok(Some(s)) => { let t = faden.join().ok()?; return Some((s.success(), t)) } Ok(None) if ab.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(20)), _ => { let _ = k.kill(); let _ = k.wait(); return None } } }
}
