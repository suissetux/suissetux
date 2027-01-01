// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Unser Abschnitt in /etc/hosts. Alles ausserhalb der beiden Marken gehört dem Benutzer und bleibt Byte für Byte, wie es ist.
use std::collections::BTreeSet;

pub const ANFANG: &str = "# >>> SuisseTux Werbeschutz: Anfang, wird automatisch gepflegt >>>";
pub const ENDE: &str = "# <<< SuisseTux Werbeschutz: Ende <<<";
/// Die Lizenz CC BY 3.0 verlangt Namen, Quelle und den Hinweis auf Änderungen
const HERKUNFT: &str = "# Liste: AdAway-Projekt (Kicelo, Dominik Schuermann und weitere), https://adaway.org/hosts.txt, CC BY 3.0 http://creativecommons.org/licenses/by/3.0/, angepasst: nur Namen, Ziel 0.0.0.0";
const HINWEIS: &str = "# Eigene Eintraege oberhalb, Ausnahmen in /etc/suissetux/werbeschutz/ausnahmen, ausschalten mit: suissetux-werbeschutz aus";
/// Der Datei fehlte vor uns das letzte Zeilenende; beim Entfernen nehmen wir es wieder weg
const ERGAENZT: &str = "# (Zeilenende davor ergaenzt)";
/// Nur IPv4: Für IPv6 antwortet systemd-resolved bei Namen aus /etc/hosts „kein Eintrag“ (in der VM mit getaddrinfo geprüft), `::` verdoppelte nur die Datei
const ZIEL: &str = "0.0.0.0 ";

#[derive(Debug, PartialEq)]
pub struct Kaputt;
#[derive(Debug, PartialEq)]
pub struct Teile { pub vor: Vec<u8>, pub nach: Vec<u8>, /// Zahl der gesperrten Namen, `None` ohne Abschnitt
    pub namen: Option<usize>, ergaenzt: bool }

fn zeilen(b: &[u8]) -> impl Iterator<Item = &[u8]> { b.split_inclusive(|c| *c == b'\n') }
fn ist(z: &[u8], marke: &str) -> bool { z.trim_ascii() == marke.as_bytes() }

/// `Kaputt`, wenn die Marken nicht genau einmal und in dieser Reihenfolge dastehen
pub fn teilen(b: &[u8]) -> Result<Teile, Kaputt> {
    let zaehlen = |m| zeilen(b).filter(|z| ist(z, m)).count();
    match (zaehlen(ANFANG), zaehlen(ENDE)) { (0, 0) => return Ok(Teile { vor: b.to_vec(), nach: vec![], namen: None, ergaenzt: false }), (1, 1) => {} _ => return Err(Kaputt) }
    let mut t = Teile { vor: vec![], nach: vec![], namen: Some(0), ergaenzt: false }; let (mut drin, mut danach, mut namen, mut fremd) = (false, false, 0, Vec::<u8>::new());
    for z in zeilen(b) {
        if ist(z, ANFANG) { if danach { return Err(Kaputt) } drin = true }
        else if ist(z, ENDE) { if !drin { return Err(Kaputt) } (drin, danach) = (false, true) }
        else if danach { t.nach.extend(z) } else if !drin { t.vor.extend(z) }
        else if ist(z, ERGAENZT) { t.ergaenzt = true } else if z.starts_with(ZIEL.as_bytes()) { namen += 1 }
        // Hat jemand seinen Eintrag zwischen unsere geschrieben, soll er nicht verloren gehen: Er kommt vor den Abschnitt
        else if !z.trim_ascii().is_empty() && !z.starts_with(b"#") { fremd.extend(z) }
    }
    if !fremd.is_empty() { t.vor.extend(fremd); t.ergaenzt = false }
    t.namen = Some(namen); Ok(t)
}
impl Teile {
    /// Ohne unseren Abschnitt
    pub fn ohne(&self) -> Vec<u8> { let mut b = self.vor.clone(); if self.ergaenzt && self.nach.is_empty() && b.ends_with(b"\n") { b.pop(); } b.extend(&self.nach); b }
    pub fn mit(&self, namen: &BTreeSet<String>) -> Vec<u8> {
        let mut b = self.vor.clone(); let fehlt = !b.is_empty() && !b.ends_with(b"\n"); if fehlt { b.push(b'\n') }
        let mut zeile = |z: &str| { b.extend(z.as_bytes()); b.push(b'\n') };
        zeile(ANFANG); if fehlt || self.ergaenzt { zeile(ERGAENZT) } zeile(HERKUNFT); zeile(HINWEIS);
        for n in namen { zeile(&format!("{ZIEL}{n}")) }
        zeile(ENDE); b.extend(&self.nach); b
    }
    /// Namen, die der Benutzer selbst einem Rechner zugeordnet hat; seine Einträge gehen vor
    pub fn vergeben(&self) -> BTreeSet<String> {
        [&self.vor, &self.nach].into_iter().flat_map(|b| zeilen(b)).flat_map(|z| String::from_utf8_lossy(z.split(|c| *c == b'#').next().unwrap_or_default()).split_whitespace().skip(1).map(str::to_ascii_lowercase).collect::<Vec<_>>()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOSTS: &[u8] = b"127.0.0.1 localhost\n127.0.1.1 pc\n\n::1 localhost\n";
    fn n(v: &[&str]) -> BTreeSet<String> { v.iter().map(|x| x.to_string()).collect() }

    #[test] fn hin_und_zurueck_byte_fuer_byte() {
        for alt in [HOSTS, b"", b"127.0.0.1 localhost", b"a\r\nb\r\n", b"\n\n\n", b"# \xff\xfe kaputt\n1.2.3.4 x", b"#ohne ende\n\n\t "] {
            let t = teilen(alt).unwrap(); assert_eq!(t.namen, None); let neu = t.mit(&n(&["a.example", "b.example"]));
            assert!(neu.starts_with(alt) && neu.ends_with(format!("{ENDE}\n").as_bytes())); let t = teilen(&neu).unwrap(); assert_eq!(t.namen, Some(2)); assert_eq!(t.ohne(), alt, "{:?}", String::from_utf8_lossy(alt));
            // Ein zweites Mal ändert nichts, auch nicht über mehrere Listen hinweg
            assert_eq!(t.mit(&n(&["a.example", "b.example"])), neu); let andere = teilen(&neu).unwrap().mit(&n(&["c.example"])); assert_eq!(teilen(&andere).unwrap().ohne(), alt);
        }
    }
    #[test] fn eintraege_nach_dem_abschnitt() {
        let mut b = teilen(HOSTS).unwrap().mit(&n(&["a.example"])); b.extend(b"192.168.1.5 nas\n"); let t = teilen(&b).unwrap(); let neu = t.mit(&n(&["b.example"]));
        assert!(neu.ends_with(b"\n192.168.1.5 nas\n")); assert_eq!(teilen(&neu).unwrap().ohne(), [HOSTS, b"192.168.1.5 nas\n"].concat());
    }
    #[test] fn eigener_eintrag_mitten_drin_bleibt() {
        let b = teilen(HOSTS).unwrap().mit(&n(&["a.example"])); let s = String::from_utf8(b).unwrap().replace("0.0.0.0 a.example\n", "0.0.0.0 a.example\n192.168.1.5 nas\n");
        let t = teilen(s.as_bytes()).unwrap(); assert_eq!(t.namen, Some(1)); assert_eq!(t.ohne(), [HOSTS, b"192.168.1.5 nas\n"].concat());
    }
    #[test] fn kaputte_marken() {
        for s in [format!("x\n{ANFANG}\n0.0.0.0 a.b\n"), format!("x\n{ENDE}\n"), format!("{ENDE}\n{ANFANG}\n"), format!("{ANFANG}\n{ENDE}\n{ANFANG}\n{ENDE}\n"), format!("{ANFANG}\n{ANFANG}\n{ENDE}\n"), format!("{ANFANG}\n{ENDE}\n{ENDE}\n")] { assert_eq!(teilen(s.as_bytes()), Err(Kaputt), "{s}") }
        // Mit Windows-Zeilenenden oder ohne letztes Zeilenende gelten die Marken trotzdem
        assert_eq!(teilen(format!("x\r\n{ANFANG}\r\n0.0.0.0 a.b\r\n{ENDE}").as_bytes()).unwrap().ohne(), b"x\r\n");
    }
    #[test] fn vergebene_namen() { let t = teilen(b"127.0.1.1 PC pc.example.com # x.example.com\n1.2.3.4\tnas.example.org\n").unwrap(); assert_eq!(t.vergeben(), n(&["pc", "pc.example.com", "nas.example.org"])) }
    #[test] fn nur_eigene_ziele() { let b = teilen(b"").unwrap().mit(&n(&["a.example", "b.example"])); for z in String::from_utf8(b).unwrap().lines() { assert!(z.starts_with('#') || z.starts_with("0.0.0.0 "), "{z}") } }
}
