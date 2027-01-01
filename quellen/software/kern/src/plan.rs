// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Liest, was `apt-get -s` ankündigt (immer mit LC_ALL=C aufgerufen).
use crate::auftrag::{Plan, Posten};

/// `Inst name [alt] (neu Herkunft [amd64]) []`, `Remv name [alt]`
pub fn lesen(text: &str) -> Plan {
    let mut p = Plan::default();
    let mut liste = false;
    for z in text.lines() {
        if let Some(r) = z.strip_prefix("Inst ") {
            let name = r.split(' ').next().unwrap_or("").to_string();
            let vor = r.split('(').next().unwrap_or("");
            let alt = vor.split_once('[').and_then(|(_, a)| a.split(']').next()).unwrap_or("").to_string();
            let innen = r.split_once('(').and_then(|(_, i)| i.split(')').next()).unwrap_or("");
            let (neu, rest) = innen.split_once(' ').unwrap_or((innen, ""));
            let herkunft = rest.rsplit_once(" [").map_or(rest, |(h, _)| h).to_string();
            let q = Posten { name, neu: neu.into(), herkunft, alt, groesse: 0 };
            if q.alt.is_empty() { p.neu.push(q) } else { p.hoch.push(q) }
        } else if let Some(r) = z.strip_prefix("Remv ").or_else(|| z.strip_prefix("Purg ")) {
            p.weg.push(Posten { name: r.split(' ').next().unwrap_or("").into(), alt: r.split_once('[').and_then(|(_, a)| a.split(']').next()).unwrap_or("").into(), ..Default::default() });
        } else if z.starts_with("The following") {
            liste = z.contains("kept back") || z.contains("deferred due to phasing");
        } else if liste && z.starts_with(' ') {
            p.zurueck.extend(z.split_whitespace().map(str::to_string));
        } else {
            liste = false;
        }
    }
    // Wird ein Paket ersetzt, meldet apt manchmal beides
    let bleibt: Vec<String> = p.neu.iter().chain(&p.hoch).map(|x| x.name.clone()).collect();
    p.weg.retain(|w| !bleibt.contains(&w.name));
    p.neustart = p.neu.iter().chain(&p.hoch).map(|x| x.name.clone()).filter(|n| crate::neustart::braucht(n)).collect();
    p
}

/// Fehlermeldungen von apt einordnen
pub fn grund(text: &str) -> crate::auftrag::Grund {
    use crate::auftrag::Grund::*;
    let hat = |v: &[&str]| v.iter().any(|m| text.contains(m));
    if text.contains(crate::auftrag::SPERRE) { Probe } else if text.contains(crate::auftrag::OHNE_START) { OhneStart }
    else if hat(&["No space left on device", "You don't have enough free space"]) { KeinPlatz }
    // Zuerst das: Im selben Satz steht danach „The repository …“, und das klänge nach einer falschen Unterschrift
    else if hat(&["does not have a Release file"]) { Quelle }
    else if hat(&["is not signed", "NO_PUBKEY", "BADSIG", "EXPKEYSIG", "cannot be authenticated", "Hash Sum mismatch", "The repository"]) { Signatur }
    else if hat(&["  500  ", "  502  ", "  503  ", "  504  "]) { Quelle }
    // Die Datei gibt es dort nicht mehr: Die Listen auf dem Computer sind älter als die Quelle
    else if hat(&["  404  Not Found"]) { Unbekannt }
    else if hat(&["Temporary failure resolving", "Could not resolve", "Could not connect", "Failed to fetch", "Unable to connect", "Connection timed out", "Connection failed", "Network is unreachable"]) { KeinNetz }
    else if hat(&["Could not get lock", "Unable to acquire the dpkg frontend lock", "Unable to lock"]) { Gesperrt }
    else if hat(&["Unable to locate package", "has no installation candidate"]) { Unbekannt }
    else { Fehlgeschlagen }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROBE: &str = "NOTE: This is only a simulation!
Reading package lists...
The following packages were automatically installed and are no longer required:
  liba libb
The following upgrades have been deferred due to phasing:
  gnome-disk-utility
  libudisks2-0
The following packages will be upgraded:
  firefox
Remv alt-paket [1.0]
Inst linux-image-7.0.0-56-generic (7.0.0-56.56 Debian:13.8/stable, Debian-Security:13/stable-security [amd64])
Inst firefox [161.0.1~build1] (162.0.2~build1 namespaces/moz-fx:mozilla [amd64]) []
Inst libc6:i386 [2.43-1] (2.43-2 Debian:13.8/stable [i386])
Conf firefox (162.0.2~build1 namespaces/moz-fx:mozilla [amd64])
";
    #[test]
    fn liest_apt() {
        let p = lesen(PROBE);
        assert_eq!(p.neu, [Posten { name: "linux-image-7.0.0-56-generic".into(), neu: "7.0.0-56.56".into(), herkunft: "Debian:13.8/stable, Debian-Security:13/stable-security".into(), ..Default::default() }]);
        assert_eq!(p.hoch.iter().map(|x| (x.name.as_str(), x.alt.as_str(), x.neu.as_str())).collect::<Vec<_>>(), [("firefox", "161.0.1~build1", "162.0.2~build1"), ("libc6:i386", "2.43-1", "2.43-2")]);
        assert_eq!(p.weg[0].name, "alt-paket");
        assert_eq!(p.zurueck, ["gnome-disk-utility", "libudisks2-0"]);
        assert_eq!(p.neustart, ["linux-image-7.0.0-56-generic"]);
        assert!(lesen("").leer() && lesen("Inst\nInst \nRemv").weg.is_empty());
    }
    #[test]
    fn gruende() {
        use crate::auftrag::Grund::*;
        assert_eq!(grund("E: Failed to fetch http://x  Temporary failure resolving 'x'"), KeinNetz);
        assert_eq!(grund("E: You don't have enough free space in /var/cache/apt/archives/."), KeinPlatz);
        assert_eq!(grund("Err: Hash Sum mismatch\nE: Failed to fetch"), Signatur);
        assert_eq!(grund("E: Failed to fetch http://x/a.deb  503  Service Unavailable [IP: 1.2.3.4 80]"), Quelle);
        assert_eq!(grund("E: Failed to fetch http://x/a.deb  404  Not Found [IP: 1.2.3.4 80]"), Unbekannt);
        assert_eq!(grund("E: Problem executing scripts DPkg::Pre-Invoke '[ ! -x /usr/lib/suissetux/staende ] || /usr/lib/suissetux/staende darf'\nE: Sub-process returned an error code"), Probe);
        assert_eq!(grund("E: Problem executing scripts DPkg::Pre-Invoke '[ ! -x /usr/lib/suissetux/notfall ] || /usr/lib/suissetux/notfall boot'\nE: Sub-process returned an error code"), OhneStart);
        assert_eq!(grund("Err:3 https://update.example/debian trixie Release\n  404  Not Found\nE: The repository 'https://update.example/debian trixie Release' does not have a Release file."), Quelle);
        assert_eq!(grund("dpkg: error"), Fehlgeschlagen);
    }
}
