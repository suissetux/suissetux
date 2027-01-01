// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Aus einer fremden Sperrliste nur die Domainnamen lesen. Die Liste kommt aus dem Internet und gilt als nicht vertrauenswürdig:
//! Übernommen werden ausschliesslich Namen, nie Adressen. Schlimmstenfalls sperrt sie also zu viel, umleiten kann sie nichts.
use std::collections::BTreeSet;

pub const MIN: usize = 1_000;
pub const MAX: usize = 200_000;
/// Grösser darf eine Liste nicht sein
pub const BYTES: u64 = 5 << 20;
const ZEILE: usize = 4096;

/// Nur Zeilen mit diesen Zielen sind Sperren. Alles andere wäre eine Umleitung und fällt ganz weg.
const SPERRZIELE: &[&str] = &["127.0.0.1", "0.0.0.0", "::1", "::"];
/// Namen im eigenen Netz; sie gehören nie in eine Sperrliste
const EIGENES_NETZ: &[&str] = &["localhost", "localdomain", "local", "internal", "intern", "arpa", "lan", "home"];
/// Nie gesperrt, auch keine Unterdomain: Aktualisierungen des Systems und Grundfunktionen
pub const GESCHUETZT: &[&str] = &[
    // Paketquellen und Spiegel, die der Installer einträgt
    "ubuntu.com", "canonical.com", "launchpad.net", "debian.org", "init7.net", "ethz.ch",
    "mozilla.org", "mozilla.net", "firefox.com", "thunderbird.net", "onlyoffice.com", "flathub.org", "steampowered.com", "steamcontent.com",
    // SuisseTux selbst: Ohne diese Adressen käme auch eine Korrektur dieser Liste nie an. GitHub liefert dazu AppImages
    "linux-tools.ch", "github.com", "github.io", "githubusercontent.com", "nongnu.org", "appimage.org",
    // Treiber, Kernel, Firmware
    "nvidia.com", "kernel.org", "fwupd.org",
    // diese Liste selbst, Claude Code, Router im Heimnetz
    "adaway.org", "anthropic.com", "claude.ai", "claude.com", "fritz.box",
];

/// Domainname nach den Regeln des DNS, in Kleinbuchstaben. IP-Adressen, Namen ohne Punkt und Umlaute (statt `xn--`) fallen durch.
pub fn name(roh: &str) -> Option<String> {
    if roh.len() > 253 || !roh.contains('.') { return None }
    let n = roh.to_ascii_lowercase();
    let teil = |t: &str| (1..=63).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_') && !t.starts_with('-') && !t.ends_with('-');
    let ende = n.rsplit('.').next()?;
    let ende_gut = ende.len() >= 2 && (ende.bytes().all(|b| b.is_ascii_lowercase()) || ende.starts_with("xn--"));
    (n.split('.').all(teil) && ende_gut && !EIGENES_NETZ.contains(&ende)).then_some(n)
}

/// Alle Namen aus Zeilen der Form `127.0.0.1 name [name …]  # Bemerkung`
pub fn auslesen(b: &[u8]) -> BTreeSet<String> {
    let mut aus = BTreeSet::new();
    for z in b.split(|c| *c == b'\n') {
        if z.len() > ZEILE { continue }
        let z = z.split(|c| *c == b'#').next().unwrap_or_default(); let z = z.strip_suffix(b"\r").unwrap_or(z);
        // Steuerzeichen haben hier nichts zu suchen; die ganze Zeile ist dann verdächtig
        if z.iter().any(|c| c.is_ascii_control() && *c != b'\t') { continue }
        let Ok(z) = std::str::from_utf8(z) else { continue };
        let mut w = z.split([' ', '\t']).filter(|w| !w.is_empty());
        if w.next().is_some_and(|ziel| SPERRZIELE.contains(&ziel)) { aus.extend(w.filter_map(name)) }
    }
    aus
}
/// Eine leere, abgeschnittene oder völlig andere Datei darf die alte Liste nicht ersetzen
pub fn plausibel(n: usize) -> Result<(), String> {
    if (MIN..=MAX).contains(&n) { Ok(()) } else { Err(format!("Die Liste hat {n} gültige Namen, erwartet sind {MIN} bis {MAX}")) }
}

/// Eigene Ausnahmen: ein Name je Zeile, `#` leitet eine Bemerkung ein, `*.` davor ist erlaubt. Zweiter Wert: unverständliche Zeilen
pub fn ausnahmen(t: &str) -> (Vec<String>, Vec<String>) {
    let (mut gut, mut schlecht) = (vec![], vec![]);
    for z in t.lines() {
        let z = z.split('#').next().unwrap_or_default().trim(); if z.is_empty() { continue }
        match name(z.trim_start_matches("*.").trim_matches('.')) { Some(n) => gut.push(n), None => schlecht.push(z.escape_debug().to_string()) }
    }
    (gut, schlecht)
}
/// Gleich oder Unterdomain
fn gehoert(n: &str, zu: &str) -> bool { n == zu || n.strip_suffix(zu).is_some_and(|r| r.ends_with('.')) }
/// Geschütztes, eigene Ausnahmen und schon von Hand vergebene Namen weglassen
pub fn sieben(namen: BTreeSet<String>, ausnahmen: &[String], vergeben: &BTreeSet<String>) -> BTreeSet<String> {
    namen.into_iter().filter(|n| !vergeben.contains(n) && !GESCHUETZT.iter().any(|g| gehoert(n, g)) && !ausnahmen.iter().any(|a| gehoert(n, a))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn namen(b: &[u8]) -> Vec<String> { auslesen(b).into_iter().collect() }

    #[test] fn gewoehnliche_zeilen() {
        assert_eq!(namen(b"# Kopf\n\n127.0.0.1  localhost\n::1  localhost\n127.0.0.1 ads.example.com\n0.0.0.0\tTracker.Example.NET # Bemerkung\n  0.0.0.0 a.example.org b.example.org\n:: c.example.org"),
            ["a.example.org", "ads.example.com", "b.example.org", "c.example.org", "tracker.example.net"]);
    }
    #[test] fn fremde_adressen_fallen_weg() {
        for z in ["1.2.3.4 ebanking.example.ch", "203.0.113.5\tebanking.example.ch", "2001:db8::1 ebanking.example.ch", "::ffff:1.2.3.4 ebanking.example.ch", "127.0.0.2 ebanking.example.ch", "127.1 ebanking.example.ch", "0x7f.0.0.1 ebanking.example.ch", "ebanking.example.ch", "ebanking.example.ch 127.0.0.1", "127.0.0.1ebanking.example.ch"] {
            assert!(namen(z.as_bytes()).is_empty(), "{z}");
        }
        // Eine Adresse an der Stelle des Namens wird nie zum Namen
        assert_eq!(namen(b"127.0.0.1 1.2.3.4 gut.example.com 2001:db8::1 5.6.7.8"), ["gut.example.com"]);
    }
    #[test] fn ungueltige_namen() {
        let lang = format!("{}.com", "a".repeat(64)); let zu_lang = format!("{}com", "abcdefgh.".repeat(30));
        for n in ["localhost", "router", "", ".", "a..com", ".a.com", "a.com.", "-a.com", "a-.com", "a.b-.com", "1.2.3.4", "1.2", "a.0x1", "a.c", "a.123", "a b.com", "a/b.com", "a:80.com", "a$(x).com", "a;b.com", "ä.example.com", "a.рф", "localhost.localdomain", "nas.local", "router.lan", "x.home.arpa", "x.localhost", lang.as_str(), zu_lang.as_str()] { assert_eq!(name(n), None, "{n}") }
        for n in ["a.ch", "a_b.example.com", "xn--mller-kva.example", "a.xn--p1ai", "1.example.com", "a--b.example.com"] { assert_eq!(name(n).as_deref(), Some(n)) }
        assert_eq!(name(&format!("{}.com", "a".repeat(63))).map(|n| n.len()), Some(67));
    }
    #[test] fn steuerzeichen_zeilenenden_unicode() {
        assert_eq!(namen(b"127.0.0.1 a.example.com\r\n127.0.0.1 b.example.com\r\n"), ["a.example.com", "b.example.com"]);
        // Wagenrücklauf mitten in der Zeile, Null, Escape, vertikaler Tabulator, Seitenvorschub, DEL
        for z in [&b"127.0.0.1 a.example.com\r1.2.3.4 b.example.com"[..], b"127.0.0.1 a.example.com\0", b"127.0.0.1 \x1b[2Ja.example.com", b"127.0.0.1\x0ba.example.com", b"127.0.0.1 a.example.com\x0c", b"127.0.0.1 a.example.com\x7f"] { assert!(namen(z).is_empty(), "{z:?}") }
        // Unicode-Leerzeichen und Zeilentrenner sind für uns keine; unsichtbare Zeichen machen den Namen ungültig
        for z in ["127.0.0.1\u{a0}a.example.com", "127.0.0.1 a.example.com\u{2028}1.2.3.4", "127.0.0.1 a.exam\u{200b}ple.com", "\u{feff}127.0.0.1 a.example.com", "127.0.0.1 а.example.com"] { assert!(namen(z.as_bytes()).is_empty(), "{z:?}") }
        // Kaputtes UTF-8 verdirbt nur seine Zeile, in einer Bemerkung stört es nicht
        assert_eq!(namen(b"127.0.0.1 \xff\xfe.example.com\n127.0.0.1 gut.example.com # \xff\n"), ["gut.example.com"]);
    }
    #[test] fn riesige_zeilen() {
        let mut b = b"127.0.0.1 ".to_vec(); b.extend(b"a.example.com ".repeat(300_000)); b.extend(b"\n127.0.0.1 danach.example.com\n");
        assert_eq!(namen(&b), ["danach.example.com"]); assert!(namen(&vec![b'a'; 5 << 20]).is_empty()); assert!(namen(&[]).is_empty());
    }
    #[test] fn grenzen() { for (n, gut) in [(0, false), (999, false), (1000, true), (200_000, true), (200_001, false)] { assert_eq!(plausibel(n).is_ok(), gut, "{n}") } }
    #[test] fn doppelte_zaehlen_einmal() { let b = "127.0.0.1 a.example.com\n0.0.0.0 A.example.com\n".repeat(5000); assert!(plausibel(auslesen(b.as_bytes()).len()).is_err()) }
    #[test] fn ausnahmen_und_schutz() {
        let (a, s) = ausnahmen("# Kopf\n\n gut.example.com  # Shop\n*.Stern.example\n.punkt.example.\r\n1.2.3.4\nnur-wort\nböse.example\n"); assert_eq!(a, ["gut.example.com", "stern.example", "punkt.example"]); assert_eq!(s.len(), 3);
        let alle = ["gut.example.com", "x.gut.example.com", "nichtgut.example.com", "example.com", "a.b.stern.example", "archive.ubuntu.com", "ubuntu.com", "nichtubuntu.com", "ubuntu.com.evil.example", "nas.example.org"].map(String::from).into();
        let uebrig: Vec<_> = sieben(alle, &a, &["nas.example.org".to_string()].into()).into_iter().collect();
        assert_eq!(uebrig, ["example.com", "nichtgut.example.com", "nichtubuntu.com", "ubuntu.com.evil.example"]);
    }
    #[test] fn schutzliste_ist_gueltig() { for g in GESCHUETZT { assert_eq!(name(g).as_deref(), Some(*g)) } }
    #[test] fn mitgelieferte_liste() { let n = auslesen(include_bytes!("../daten/adaway-hosts.txt")).len(); assert!((5_000..20_000).contains(&n), "{n}") }
}
