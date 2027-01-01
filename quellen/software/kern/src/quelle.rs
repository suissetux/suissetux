// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Paketquelle von SuisseTux im Internet. Die Adresse steht an einer einzigen Stelle: in der Datei des Pakets oder, wenn vorhanden, in der des Verwalters.
//! Ohne Adresse gibt es keine Quelle, und nichts fragt irgendwo nach. Woher die Pakete kommen, ist für die Sicherheit zweitrangig: apt nimmt nur, was mit
//! dem Schlüssel aus dem Paket unterschrieben ist. Die Quelle liefert ausserdem nur eigene Pakete, nie eines von Debian.
use std::{io, path::Path};

/// Aus dem Paket suissetux-software
const VORGABE: &str = "/usr/share/suissetux/software/quelle";
/// Geht vor, auch wenn sie leer ist: So lässt sich die Quelle abschalten
const EIGENE: &str = "/etc/suissetux/quelle";
const SCHLUESSEL: &str = "/usr/share/suissetux/software/suissetux.gpg";
const LISTE: &str = "etc/apt/sources.list.d/suissetux-online.sources";
const REGEL: &str = "etc/apt/preferences.d/suissetux-online";

/// Rechner im eigenen Netz: Nur dort geht es zum Ausprobieren ohne Verschlüsselung
fn im_haus(rechner: &str) -> bool {
    rechner == "localhost" || rechner.parse::<std::net::Ipv4Addr>().is_ok_and(|i| i.is_private() || i.is_loopback())
}
/// Rechnername samt Prüfung der ganzen Adresse. Sie landet in einer Datei von apt, darum nur harmlose Zeichen
fn rechner(adresse: &str) -> Option<&str> {
    let (art, rest) = adresse.split_once("://")?;
    if adresse.len() > 300 || !rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/:".contains(&b)) || rest.contains("..") { return None }
    let ort = rest.split('/').next()?;
    let r = match ort.split_once(':') { Some((r, p)) => { p.parse::<u16>().ok()?; r } None => ort };
    (!r.is_empty() && !r.starts_with(['-', '.']) && (art == "https" || (art == "http" && im_haus(r)))).then_some(r)
}
/// Erste Zeile, die kein Kommentar ist
pub fn lesen(t: &str) -> Option<String> { t.lines().map(str::trim).find(|z| !z.is_empty() && !z.starts_with('#')).filter(|a| rechner(a).is_some()).map(|a| a.trim_end_matches('/').to_string()) }
pub fn adresse() -> Option<String> { lesen(&std::fs::read_to_string(EIGENE).or_else(|_| std::fs::read_to_string(VORGABE)).ok()?) }

fn dateien(adresse: &str) -> Option<[(&'static str, String); 2]> {
    let r = rechner(adresse)?;
    Some([
        (LISTE, format!("# Von Sui-Software. Die Adresse steht in {VORGABE}, eine eigene gehört nach {EIGENE}\nTypes: deb\nURIs: {adresse}/\nSuites: ./\nArchitectures: amd64\nSigned-By: {SCHLUESSEL}\n")),
        (REGEL, format!("# Von Sui-Software: Aus dieser Quelle kommen nur eigene Pakete\nPackage: *\nPin: origin \"{r}\"\nPin-Priority: -1\n\nPackage: suissetux-* suicalendar\nPin: origin \"{r}\"\nPin-Priority: 500\n")),
    ])
}
/// So nennt apt die Quelle, wenn sie nicht geht: Rechner und, wenn angegeben, der Anschluss
pub fn ort(adresse: &str) -> Option<&str> { adresse.split_once("://")?.1.split('/').next() }
/// Benutzt apt schon genau die eingetragene Adresse? Sonst müssen die Listen neu geladen werden, gleich wie frisch sie sind
pub fn uebernommen() -> bool { uebernommen_in(Path::new("/"), adresse().as_deref()) }
fn uebernommen_in(wurzel: &Path, adresse: Option<&str>) -> bool {
    match adresse.and_then(dateien) { Some(soll) => soll.iter().all(|(p, t)| std::fs::read_to_string(wurzel.join(p)).is_ok_and(|a| a == *t)), None => !wurzel.join(LISTE).exists() }
}
/// Bringt die Dateien von apt auf den Stand der Adresse; `true`, wenn sich etwas geändert hat
pub fn abgleichen() -> io::Result<bool> { abgleichen_in(Path::new("/"), adresse().as_deref()) }
fn abgleichen_in(wurzel: &Path, adresse: Option<&str>) -> io::Result<bool> {
    let mut anders = false;
    let Some(soll) = adresse.and_then(dateien) else {
        // Zuerst die Quelle, dann die Regel: Nie gibt es die Quelle ohne ihre Einschränkung
        for p in [LISTE, REGEL] { match std::fs::remove_file(wurzel.join(p)) { Ok(()) => anders = true, Err(e) if e.kind() == io::ErrorKind::NotFound => {} Err(e) => return Err(e) } }
        return Ok(anders);
    };
    for (p, t) in soll.iter().rev() {
        let p = wurzel.join(p);
        if std::fs::read_to_string(&p).is_ok_and(|a| a == *t) { continue }
        // Unbekannte Endungen liest apt nicht
        let neu = p.with_extension("neu");
        std::fs::write(&neu, t)?;
        std::fs::rename(neu, p)?;
        anders = true;
    }
    Ok(anders)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adressen() {
        assert_eq!(lesen("# Hinweis\n\n https://pakete.beispiel.ch/suissetux/ \nhttps://zwei.ch\n").as_deref(), Some("https://pakete.beispiel.ch/suissetux"));
        for gut in ["https://a.ch", "https://a.ch:8443/x-y/~z", "http://192.168.1.5:8000", "http://10.0.2.2:8080/repo", "http://localhost/x"] { assert_eq!(lesen(gut).as_deref(), Some(gut), "{gut}") }
        for nein in ["", "# nur Kommentar", "http://a.ch", "http://8.8.8.8/x", "ftp://a.ch", "file:///etc", "https://", "https://-x", "https://a.ch/../x", "https://a.ch/ [trusted=yes]", "https://a.ch/\"x", "https://a.ch:99999/", "https://nutzer@a.ch/"] { assert!(lesen(nein).is_none(), "{nein}") }
    }
    #[test]
    fn nur_eigene_pakete() {
        let [(_, l), (_, r)] = dateien("https://a.ch:8443/x").unwrap();
        assert!(l.contains("\nURIs: https://a.ch:8443/x/\n") && l.contains(&format!("Signed-By: {SCHLUESSEL}")) && !l.contains("rusted"));
        assert!(r.contains("Package: *\nPin: origin \"a.ch\"\nPin-Priority: -1\n"));
    }
    #[test]
    fn abgleich() {
        let w = std::env::temp_dir().join(format!("suisoftware-quelle-{}", std::process::id()));
        for o in ["etc/apt/sources.list.d", "etc/apt/preferences.d"] { std::fs::create_dir_all(w.join(o)).unwrap() }
        assert!(!abgleichen_in(&w, None).unwrap());
        assert!(uebernommen_in(&w, None) && !uebernommen_in(&w, Some("https://a.ch")) && ort("https://a.ch:8443/x") == Some("a.ch:8443"));
        assert!(abgleichen_in(&w, Some("https://a.ch")).unwrap() && !abgleichen_in(&w, Some("https://a.ch")).unwrap());
        assert!(abgleichen_in(&w, Some("https://b.ch")).unwrap() && std::fs::read_to_string(w.join(LISTE)).unwrap().contains("https://b.ch/"));
        assert!(uebernommen_in(&w, Some("https://b.ch")) && !uebernommen_in(&w, Some("https://a.ch")) && !uebernommen_in(&w, None));
        assert!(abgleichen_in(&w, None).unwrap() && !w.join(LISTE).exists() && !w.join(REGEL).exists());
        std::fs::remove_dir_all(w).unwrap();
    }
}
