// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Abgeschlossenes KWin unter `/opt/suissetux-kwin`: Was darf ohne Rückfrage kommen und gehen? Jede Fassung ist ein eigenes Paket (`suissetux-kwin-6.8.4-1`),
//! `suissetux-kwin` zieht immer die neuste nach. So liegt die vorherige noch da, wenn die neue nicht läuft. Welche startet, entscheidet `kwinwahl` bei der Anmeldung.
//! Hier wird nur gelesen und entschieden; installiert wird im Dienst (`Art::Kwin`), angestossen vom Zeitgeber `suissetux-kwin.timer`.
use crate::auftrag::Plan;
pub use kwinwahl::{Fassung, Grund as Sperre, ORT, SYSTEM, Stand as Merkbuch};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

pub const STAND: &str = "/var/lib/suissetux-software/kwin.json";
/// Gibt es diese Datei, bleiben die Fassungen, wie sie sind
pub const AUS: &str = "/var/lib/suissetux-software/kwin-aus";
pub const PAKET: &str = "suissetux-kwin";
/// So viele Fassungen bleiben immer: die neuste und eine, auf die sich zurückgehen lässt
const BLEIBEN: usize = 2;
/// Wer eine ältere Fassung benutzt, behält sie
const BENUTZT: u64 = 60 * 24 * 3600;

pub fn an() -> bool { !Path::new(AUS).exists() }
/// `suissetux-kwin-6.8.4-1` → 6.8.4-1
pub fn fassung(paket: &str) -> Option<Fassung> { Fassung::aus(paket.strip_prefix(PAKET)?.strip_prefix('-')?) }
pub fn paketname(f: &Fassung) -> String { format!("{PAKET}-{}", f.name) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lage {
    #[default] Unbekannt,
    /// Nichts Neueres in den Quellen
    Aktuell,
    /// Eine neue Fassung wird gerade eingespielt
    Bereit,
    /// Es ist keine Quelle im Internet eingetragen
    KeineQuelle,
    /// Die Quelle antwortet nicht, oder ihre Unterschrift stimmt nicht
    Quelle,
    /// Eingespielt, aber die Programme starten auf diesem System nicht
    Untauglich,
    Akku, Getaktet, KeinPlatz, KeinNetz, Fehler,
}
/// Was der Dienst zuletzt festgestellt hat
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    /// Sekunden seit 1970
    pub geprueft: u64, pub lage: Lage,
    /// Zuletzt eingespielt: Fassung und wann
    pub neu: Option<(String, u64)>,
    /// Wann welche Fassung zuletzt lief
    pub gesehen: BTreeMap<String, u64>,
}
impl Stand {
    pub fn laden() -> Self { std::fs::read(STAND).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn sichern(&self) -> std::io::Result<()> {
        if let Some(o) = Path::new(STAND).parent() { std::fs::create_dir_all(o)? }
        let neu = format!("{STAND}.neu");
        std::fs::write(&neu, serde_json::to_vec(self).unwrap_or_default())?;
        std::fs::rename(neu, STAND)
    }
}

/// Fassungen, die gerade laufen, gleich bei welchem Benutzer
pub fn laufende() -> BTreeSet<String> { laufende_in(Path::new("/proc")) }
fn laufende_in(proc: &Path) -> BTreeSet<String> {
    std::fs::read_dir(proc).into_iter().flatten().flatten().filter_map(|e| std::fs::read_link(e.path().join("exe")).ok()).filter_map(|p| Some(p.to_str()?.strip_prefix(ORT)?.strip_prefix('/')?.split('/').next()?.to_string())).filter(|n| Fassung::aus(n).is_some()).collect()
}
/// Alte Fassungen, die weg dürfen. `da`: installierte Pakete, `bereit`: davon fertig eingerichtet
pub fn veraltet(da: &[Fassung], bereit: &[Fassung], laufen: &BTreeSet<String>, gesehen: &BTreeMap<String, u64>, jetzt: u64) -> Vec<Fassung> {
    let mut v = da.to_vec();
    v.sort_by(|a, b| b.cmp(a));
    v.iter().filter(|f| bereit.iter().filter(|b| b > f).count() >= BLEIBEN && !laufen.contains(&f.name) && gesehen.get(&f.name).is_none_or(|z| jetzt.saturating_sub(*z) > BENUTZT)).cloned().collect()
}

/// Darf dieser Plan ohne Rückfrage laufen? Entweder kommt eine Fassung dazu: nur eigene Pakete aus der eigenen Quelle und was sie von Debian brauchen, nichts geht weg.
/// Oder es wird aufgeräumt: Dann gehen nur Fassungen aus `alt`, und nichts kommt.
pub fn erlaubt(p: &Plan, alt: &[Fassung]) -> bool {
    let mut kommt = p.neu.iter().chain(&p.hoch).peekable();
    if kommt.peek().is_none() { return p.geschuetzt.is_empty() && p.weg.iter().all(|x| fassung(&x.name).is_some_and(|f| alt.contains(&f))) }
    p.weg.is_empty() && p.geschuetzt.is_empty() && kommt.all(|x| x.herkunft.starts_with("Debian") || (x.herkunft.starts_with("SuisseTux:") && x.name.starts_with("suissetux-")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auftrag::Posten;
    fn f(v: &[&str]) -> Vec<Fassung> { v.iter().map(|n| Fassung::aus(n).unwrap()).collect() }
    fn p(n: &str, h: &str) -> Posten { Posten { name: n.into(), herkunft: h.into(), ..Default::default() } }
    #[test]
    fn namen() {
        assert_eq!(fassung("suissetux-kwin-6.8.4-1").map(|f| f.name), Some("6.8.4-1".into()));
        for n in ["suissetux-kwin", "suissetux-kwin-", "suissetux-kwin-x", "suissetux-kwind-6.8.4-1", "kwin-wayland"] { assert!(fassung(n).is_none(), "{n}") }
        assert_eq!(paketname(&f(&["6.8.4-1"])[0]), "suissetux-kwin-6.8.4-1");
    }
    #[test]
    fn zwei_bleiben() {
        let da = f(&["6.8.4-1", "6.8.5-1", "6.8.6-1", "6.9.0-1"]);
        let (leer, nie) = (BTreeSet::new(), BTreeMap::new());
        let namen = |v: Vec<Fassung>| v.into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(namen(veraltet(&da, &da, &leer, &nie, 9)), ["6.8.5-1", "6.8.4-1"]);
        // Die neuste ist nicht fertig eingerichtet: Dann zählen die beiden davor
        assert_eq!(namen(veraltet(&da, &da[..3], &leer, &nie, 9)), ["6.8.4-1"]);
        // Läuft gerade oder lief kürzlich
        assert_eq!(namen(veraltet(&da, &da, &BTreeSet::from(["6.8.4-1".to_string()]), &nie, 9)), ["6.8.5-1"]);
        let g = BTreeMap::from([("6.8.5-1".to_string(), 1000u64)]);
        assert_eq!(namen(veraltet(&da, &da, &leer, &g, 1000 + BENUTZT)), ["6.8.4-1"]);
        assert_eq!(veraltet(&da, &da, &leer, &g, 1001 + BENUTZT).len(), 2);
        assert!(veraltet(&da[..2], &da[..2], &leer, &nie, 9).is_empty() && veraltet(&da, &[], &leer, &nie, 9).is_empty());
    }
    #[test]
    fn nur_das_noetige() {
        let alt = f(&["6.8.4-1"]);
        let neu = |v: Vec<Posten>| Plan { neu: v, ..Default::default() };
        assert!(erlaubt(&neu(vec![p("suissetux-kwin-6.8.6-1", "SuisseTux:localhost"), p("libfoo1", "Debian:13.8/stable")]), &alt));
        assert!(!erlaubt(&neu(vec![p("suissetux-kwin-6.8.6-1", "Fremd:x")]), &alt) && !erlaubt(&neu(vec![p("kwin-wayland", "SuisseTux:localhost")]), &alt));
        assert!(!erlaubt(&Plan { weg: vec![p("kwin-wayland", "")], ..neu(vec![p("suissetux-kwin-6.8.6-1", "SuisseTux:localhost")]) }, &alt));
        assert!(!erlaubt(&Plan { weg: vec![p("suissetux-kwin-6.8.4-1", "")], ..neu(vec![p("suissetux-kwin-6.8.6-1", "SuisseTux:localhost")]) }, &alt));
        assert!(erlaubt(&Plan { weg: vec![p("suissetux-kwin-6.8.4-1", "")], ..Default::default() }, &alt));
        for n in ["suissetux-kwin-6.8.5-1", "suissetux-kwin", "vlc"] { assert!(!erlaubt(&Plan { weg: vec![p(n, "")], ..Default::default() }, &alt), "{n}") }
    }
    #[test]
    fn wer_laeuft() {
        let o = std::env::temp_dir().join(format!("suisoftware-kwin-{}", std::process::id()));
        for (n, z) in [("1", "/usr/bin/kwin_wayland"), ("2", "/opt/suissetux-kwin/6.8.4-1/bin/kwin_wayland"), ("3", "/opt/suissetux-kwin/6.8.5-1/bin/kwin_wayland (deleted)"), ("4", "/opt/suissetux-kwinx/6.8.6-1/bin/x")] { std::fs::create_dir_all(o.join(n)).unwrap(); std::os::unix::fs::symlink(z, o.join(n).join("exe")).unwrap(); }
        assert_eq!(laufende_in(&o), BTreeSet::from(["6.8.4-1".to_string(), "6.8.5-1".to_string()]));
        std::fs::remove_dir_all(o).unwrap();
    }
}
