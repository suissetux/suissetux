// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wann eine Mitteilung fällig ist: wenn ein installiertes Antivirenprogramm schlechter dasteht als zuvor. Genau einmal je Ausfall;
//! erst wenn es wieder läuft, zählt der nächste. Was sich nicht feststellen lässt, ist nie ein Ausfall.
use crate::{Bericht, Echtzeit, Programm, Stand, lesen};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Was { /// Läuft gar nicht mehr
    Programm, /// Läuft, prüft Dateien aber nicht mehr von selbst
    Echtzeit }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausfall { pub was: Was, pub name: String, pub symbol: Option<String> }
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Merk { rang: u8, /// Rang, bei dem gemeldet wurde
    #[serde(default)] gemeldet: Option<u8> }
/// Bester Stand je Programm, den es seit dem letzten Ausfall hatte
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merker { #[serde(default)] programme: BTreeMap<String, Merk> }

/// 0 läuft nicht, 1 läuft ohne Echtzeitschutz, 2 schützt. `None`: nicht sicher feststellbar
fn rang(p: &Programm) -> Option<u8> {
    match (p.stand, p.echtzeit) { (Stand::NichtAktiv, _) => Some(0), (Stand::Aktiv, Echtzeit::Aus) => Some(1), (Stand::Aktiv, Echtzeit::Blockiert | Echtzeit::Meldet | Echtzeit::Geladen) => Some(2), _ => None }
}
impl Merker {
    pub fn laden(p: &Path) -> Self { lesen(p, 64 * 1024).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    pub fn speichern(&self, p: &Path) -> io::Result<()> {
        if let Some(o) = p.parent() { std::fs::create_dir_all(o)? } let neu = p.with_extension("neu"); std::fs::write(&neu, serde_json::to_string(self)?)?; std::fs::rename(neu, p)
    }
    fn schlechter(&self, p: &Programm) -> bool { match (self.programme.get(&p.kennung), rang(p)) { (Some(m), Some(r)) => r < m.rang && m.gemeldet.is_none(), _ => false } }
    /// Steht etwas schlechter da? Dann lohnt ein zweiter Blick, bevor es jemand erfährt
    pub fn verdacht(&self, b: &Bericht) -> bool { b.programme.iter().any(|p| self.schlechter(p)) }
    /// Übernimmt den Stand und nennt, was ausgefallen ist
    pub fn uebernehmen(&mut self, b: &Bericht) -> Vec<Ausfall> {
        // Entfernt heisst gewollt: vergessen, ohne etwas zu sagen
        self.programme.retain(|k, _| b.programme.iter().any(|p| p.kennung == *k)); let mut aus = vec![];
        for p in &b.programme {
            let Some(r) = rang(p) else {
                // Läuft, mehr ist nicht bekannt: Das genügt, um später zu merken, dass es nicht mehr läuft
                if p.stand == Stand::Aktiv { let m = self.programme.entry(p.kennung.clone()).or_default(); m.rang = m.rang.max(1); if m.gemeldet == Some(0) { m.gemeldet = None } } continue };
            if self.schlechter(p) { aus.push(Ausfall { was: if r == 0 { Was::Programm } else { Was::Echtzeit }, name: p.name.clone(), symbol: p.symbol.clone() }); if let Some(m) = self.programme.get_mut(&p.kennung) { m.gemeldet = Some(r) } continue }
            let m = self.programme.entry(p.kennung.clone()).or_default(); if r >= m.rang { *m = Merk { rang: r, gemeldet: None } }
        } aus
    }
}
pub fn datei() -> Option<PathBuf> { std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state"))).map(|p| p.join("suissetux/schutz.json")) }

/// Titel und Text in Deutsch, Französisch, Italienisch, Englisch
pub fn text(a: &Ausfall, sprache: usize) -> (String, &'static str) {
    const T: [[[&str; 2]; 4]; 2] = [[
        ["{} schützt diesen PC nicht mehr", "Das Antivirenprogramm läuft nicht. Öffnen Sie es oder starten Sie den PC neu."],
        ["{} ne protège plus ce PC", "L’antivirus ne fonctionne pas. Ouvrez-le ou redémarrez le PC."],
        ["{} non protegge più questo PC", "L’antivirus non è in funzione. Lo apra o riavvii il PC."],
        ["{} no longer protects this PC", "The antivirus program is not running. Open it or restart the PC."],
    ], [
        ["Der Echtzeitschutz von {} ist aus", "Das Programm läuft, prüft Dateien aber nicht mehr von selbst."],
        ["La protection en temps réel de {} est désactivée", "Le programme fonctionne, mais ne contrôle plus les fichiers de lui-même."],
        ["La protezione in tempo reale di {} è disattivata", "Il programma è in funzione, ma non controlla più i file da solo."],
        ["Real-time protection of {} is off", "The program is running, but it no longer checks files on its own."],
    ]];
    let [titel, text] = T[usize::from(a.was == Was::Echtzeit)][sprache.min(3)]; (titel.replace("{}", &a.name), text)
}
/// Wie überall im System: LANGUAGE vor LANG, bei „C“ Englisch
pub fn sprache() -> usize {
    let v = |k: &str| std::env::var(k).ok().filter(|w| !w.is_empty()); let l = v("LC_ALL").or_else(|| v("LC_MESSAGES")).or_else(|| v("LANG")).unwrap_or_default(); if l.is_empty() || l.starts_with("C") || l.starts_with("POSIX") { return 3 }
    format!("{}:{l}", v("LANGUAGE").unwrap_or_default()).split(':').find_map(|w| ["de", "fr", "it", "en"].iter().position(|s| w.get(..2) == Some(s))).unwrap_or(3)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn b(v: &[(&str, Stand, Echtzeit)]) -> Bericht { Bericht { programme: v.iter().map(|(k, s, e)| Programm { kennung: k.to_string(), name: k.to_uppercase(), stand: *s, echtzeit: *e, ..Default::default() }).collect(), ..Default::default() } }
    use Echtzeit::{Aus, Blockiert, Meldet, Unbekannt}; use Stand::{Aktiv, NichtAktiv};
    #[test] fn einmal_je_ausfall() {
        let mut m = Merker::default(); assert!(m.uebernehmen(&b(&[("a", Aktiv, Blockiert)])).is_empty());
        let weg = b(&[("a", NichtAktiv, Aus)]); assert!(m.verdacht(&weg)); let v = m.uebernehmen(&weg); assert_eq!((v.len(), &v[0].was, v[0].name.as_str()), (1, &Was::Programm, "A"));
        // Bleibt es so, kommt nichts mehr, auch nicht nach einem Neustart des Wächters
        let mut m: Merker = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap(); assert!(!m.verdacht(&weg) && m.uebernehmen(&weg).is_empty());
        // Wieder gut, dann der nächste Ausfall
        assert!(m.uebernehmen(&b(&[("a", Aktiv, Meldet)])).is_empty()); let v = m.uebernehmen(&b(&[("a", Aktiv, Aus)])); assert_eq!(v[0].was, Was::Echtzeit); assert!(m.uebernehmen(&weg).is_empty(), "derselbe Ausfall");
    }
    #[test] fn kein_fehlalarm() {
        let mut m = Merker::default(); // Von Anfang an nicht aktiv oder ohne Echtzeitschutz: kein Ausfall
        for (s, e) in [(NichtAktiv, Aus), (Aktiv, Aus), (Aktiv, Aus)] { assert!(m.uebernehmen(&b(&[("clamav", s, e)])).is_empty()) }
        assert!(m.uebernehmen(&b(&[("clamav", Aktiv, Blockiert)])).is_empty()); for (s, e) in [(Aktiv, Unbekannt), (Stand::Unbekannt, Unbekannt), (Stand::Unbekannt, Aus)] { let x = b(&[("clamav", s, e)]); assert!(!m.verdacht(&x) && m.uebernehmen(&x).is_empty(), "nicht feststellbar") }
        assert!(m.uebernehmen(&b(&[])).is_empty(), "entfernt"); assert!(m.uebernehmen(&b(&[("clamav", NichtAktiv, Aus)])).is_empty(), "neu installiert");
        // Nur „läuft“ bekannt: Hört es auf, ist das ein Ausfall
        let mut m = Merker::default(); assert!(m.uebernehmen(&b(&[("falcon", Aktiv, Unbekannt)])).is_empty()); assert_eq!(m.uebernehmen(&b(&[("falcon", NichtAktiv, Aus)])).len(), 1); assert!(m.uebernehmen(&b(&[("falcon", Aktiv, Unbekannt)])).is_empty()); assert_eq!(m.uebernehmen(&b(&[("falcon", NichtAktiv, Aus)])).len(), 1, "zweiter Ausfall");
    }
    #[test] fn texte() { for w in [Was::Programm, Was::Echtzeit] { let a = Ausfall { was: w, name: "ESET".into(), symbol: None }; let v: Vec<_> = (0..4).map(|s| text(&a, s)).collect(); assert!(v.iter().all(|(t, u)| t.contains("ESET") && !t.contains("{}") && !u.is_empty() && !u.contains('ß'))); assert!((1..4).all(|i| v[i] != v[0])) } }
}
