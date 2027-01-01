// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Installierte Pakete aus der Datenbank von dpkg
use crate::{Wurzel, lesen};
pub const DATENBANK: &str = "/var/lib/dpkg/status";
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paket { pub name: String, pub art: String, /// Nur die erste Zeile
    pub beschreibung: String, pub bereich: String }

pub fn installierte(w: &Wurzel) -> Vec<Paket> { w.text(DATENBANK, 64 << 20).map(|t| aus(&t)).unwrap_or_default() }
fn aus(t: &str) -> Vec<Paket> {
    t.split("\n\n").filter_map(|a| {
        let (mut p, mut da) = (Paket::default(), false);
        for z in a.lines() { if z.starts_with(' ') { continue } let Some((k, v)) = z.split_once(':') else { continue }; let v = v.trim();
            // Halb installierte und nur noch als Einstellungen vorhandene Pakete zählen nicht
            match k { "Package" => p.name = v.into(), "Status" => da = v.split(' ').next_back() == Some("installed"), "Architecture" => p.art = v.into(), "Section" => p.bereich = v.rsplit('/').next().unwrap_or(v).into(), "Description" => p.beschreibung = v.into(), _ => {} } }
        (da && name_ok(&p.name)).then_some(p)
    }).collect()
}
/// Der Name wird Teil eines Pfads
fn name_ok(s: &str) -> bool { s.len() >= 2 && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+.-".contains(&b)) && s.as_bytes()[0].is_ascii_alphanumeric() }
/// Alle Dateien eines Pakets
pub fn dateien(w: &Wurzel, p: &Paket) -> Vec<String> {
    let o = "/var/lib/dpkg/info"; [format!("{o}/{}.list", p.name), format!("{o}/{}:{}.list", p.name, p.art)].iter().find_map(|d| w.text(d, 16 << 20)).unwrap_or_default().lines().map(String::from).collect()
}
/// Paket, zu dem eine Datei gehört. `/usr/sbin/x` steht in älteren Paketen als `/sbin/x`
pub fn von(w: &Wurzel, datei: &str) -> Option<String> {
    let kurz = datei.strip_prefix("/usr").filter(|k| ["/bin/", "/sbin/", "/lib/", "/lib64/"].iter().any(|a| k.starts_with(a)));
    for e in std::fs::read_dir(w.p("/var/lib/dpkg/info")).ok()?.flatten() {
        let n = e.file_name(); let Some(n) = n.to_str().and_then(|n| n.strip_suffix(".list")) else { continue }; let Some(t) = lesen(&e.path(), 16 << 20) else { continue };
        if t.contains(kurz.unwrap_or(datei)) && t.lines().any(|z| z == datei || Some(z) == kurz) { return Some(n.split(':').next().unwrap_or(n).into()) }
    } None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn datenbank() {
        let t = "Package: clamav-daemon\nStatus: install ok installed\nSection: universe/utils\nArchitecture: amd64\nDescription: anti-virus utility for Unix - scanner daemon\n Langer: Text\n\nPackage: eea\nStatus: deinstall ok config-files\nDescription: x\n\nPackage: ../boese\nStatus: install ok installed\n\nPackage: halb\nStatus: install reinstreq half-installed\n\nPackage: gehalten\nStatus: hold ok installed\n";
        let v = aus(t); assert_eq!(v.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["clamav-daemon", "gehalten"]); assert_eq!((v[0].bereich.as_str(), v[0].beschreibung.as_str()), ("utils", "anti-virus utility for Unix - scanner daemon"));
    }
}
