// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Liste der bekannten Programme: eine Datei des Pakets, dazu eigene von root in `/etc`. So geht ein neues Programm ohne Neubau.
use crate::{Wurzel, lesen};
use serde::Deserialize;
use std::{os::unix::fs::MetadataExt, path::Path};

pub const DATEI: &str = "/usr/share/suissetux/schutzprogramme.toml";
pub const EIGENE: &str = "/etc/suissetux/schutzprogramme.d";
const GRENZE: u64 = 256 * 1024; const VIELE: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Technik { Fanotify, Modul, #[default] Offen }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Listenart { /// Das Datum steht vorne in der Datei
    Clamav, /// Änderungszeit der neusten Datei (oder der Datei selbst)
    Neueste }
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listenort { pub ort: String, pub art: Listenart }
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Eintrag {
    pub kennung: String, pub name: String, pub pakete: Vec<String>, pub dazu: Vec<String>, pub dateien: Vec<String>, pub ordner: Vec<String>, pub dienste: Vec<String>, pub waechter: Vec<String>,
    pub technik: Technik, pub module: Vec<String>, pub apps: Vec<String>, pub listen: Vec<Listenort>, pub unsicher: String, pub quellen: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Ausnahmen { pub programme: Vec<String>, pub pakete: Vec<String> }
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Liste { #[serde(rename = "programm")] pub programme: Vec<Eintrag>, pub ausnahmen: Ausnahmen }

/// „clamav-*“ passt auf jeden Namen mit diesem Anfang
pub fn passt(muster: &[String], name: &str) -> bool { muster.iter().any(|m| match m.strip_suffix('*') { Some(a) => name.starts_with(a), None => m == name }) }
/// Pfad ohne Umwege. Er wird als root angesehen, darum genau
fn pfad(s: &str) -> bool { s.starts_with('/') && s.len() > 1 && s.len() <= 512 && !s.ends_with('/') && !s.contains("//") && !s.chars().any(char::is_control) && !s.split('/').any(|t| t == "." || t == "..") }
fn wort(s: &str, dazu: &[u8]) -> bool { (1..=128).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_alphanumeric() || dazu.contains(&b)) }
pub fn dienstname(s: &str) -> bool { wort(s, b"@._-:\\") && [".service", ".socket"].iter().any(|e| s.len() > e.len() && s.ends_with(e)) }
impl Eintrag {
    pub fn gueltig(&self) -> bool {
        let paket = |s: &String| wort(s.strip_suffix('*').unwrap_or(s), b"+.-");
        (1..=32).contains(&self.kennung.len()) && self.kennung.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !self.name.is_empty() && crate::sauber(&self.name, 60) == self.name
            && [&self.pakete, &self.dazu, &self.dateien, &self.ordner, &self.dienste, &self.waechter, &self.module, &self.apps].iter().all(|v| v.len() <= VIELE) && self.listen.len() <= VIELE
            && self.pakete.iter().all(|s| wort(s, b"+.-")) && self.dazu.iter().all(paket) && self.dateien.iter().chain(&self.ordner).chain(self.listen.iter().map(|l| &l.ort)).all(|s| pfad(s))
            // Ein Ordner wie „/usr“ machte jedes Programm des Systems zu einem Teil davon
            && self.ordner.iter().all(|s| s.matches('/').count() >= 2 && !["/usr/bin", "/usr/sbin", "/usr/lib", "/usr/libexec", "/usr/local", "/usr/share", "/var/lib"].contains(&s.as_str()))
            && self.dienste.iter().chain(&self.waechter).all(|s| dienstname(s)) && self.module.iter().all(|s| wort(s, b"_-")) && self.apps.iter().all(|s| wort(s, b"._-"))
    }
}
impl Liste {
    fn aus(t: &str) -> Result<Self, String> {
        let mut l: Liste = toml::from_str(t).map_err(|e| e.message().to_string())?;
        l.programme.retain(|e| { let gut = e.gueltig(); if !gut { eprintln!("Eintrag „{}“ ist ungültig und wird übergangen", crate::sauber(&e.kennung, 40)) } gut }); l.programme.truncate(256); Ok(l)
    }
    /// Eigene Dateien gehen vor: Dieselbe Kennung ersetzt den Eintrag des Pakets
    pub fn laden(w: &Wurzel) -> Self {
        let mut l = Liste::default(); let mut orte = vec![w.p(DATEI)];
        let mut eigene: Vec<_> = std::fs::read_dir(w.p(EIGENE)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect(); eigene.sort(); eigene.truncate(VIELE); orte.extend(eigene);
        for p in orte { if !p.exists() { continue } if w.echt() && !vertrauenswuerdig(&p) { eprintln!("{}: gehört nicht root oder ist für andere beschreibbar", p.display()); continue }
            match lesen(&p, GRENZE).ok_or_else(|| "nicht lesbar".to_string()).and_then(|t| Self::aus(&t)) { Ok(n) => l.dazu(n), Err(e) => eprintln!("{}: {e}", p.display()) } }
        l
    }
    fn dazu(&mut self, n: Liste) {
        for e in n.programme { match self.programme.iter_mut().find(|x| x.kennung == e.kennung) { Some(x) => *x = e, None => self.programme.push(e) } }
        self.ausnahmen.programme.extend(n.ausnahmen.programme); self.ausnahmen.pakete.extend(n.ausnahmen.pakete);
    }
}
/// Nur Dateien, die allein root ändern kann
fn vertrauenswuerdig(p: &Path) -> bool {
    let gut = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0); gut(p) && p.parent().is_some_and(gut)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Die mitgelieferte Datei: Jeder Eintrag gilt, jeder nennt seine Quellen
    #[test] fn mitgeliefert() {
        let t = include_str!("../daten/schutzprogramme.toml"); let roh: Liste = toml::from_str(t).unwrap(); let l = Liste::aus(t).unwrap(); assert_eq!(l.programme.len(), roh.programme.len(), "ein Eintrag ist ungültig");
        for k in ["eset", "clamav", "bitdefender", "sophos", "defender", "kaspersky", "trendmicro", "withsecure", "avast", "drweb", "crowdstrike", "sentinelone"] { let e = l.programme.iter().find(|e| e.kennung == k).unwrap_or_else(|| panic!("{k} fehlt")); assert!(!e.quellen.is_empty() && !e.dienste.is_empty(), "{k}"); assert!(k == "clamav" || !e.unsicher.is_empty(), "{k}") }
        let mut k: Vec<_> = l.programme.iter().map(|e| &e.kennung).collect(); k.sort(); let n = k.len(); k.dedup(); assert_eq!(n, k.len());
        // Nichts davon zeigt auf Lizenz- oder Zugangsdaten
        for e in &l.programme { for p in e.dateien.iter().chain(e.listen.iter().map(|l| &l.ort)) { let p = p.to_lowercase(); assert!(!["licen", "lizenz", ".key", "/sbin/lic", "token", "passw", "secret"].iter().any(|w| p.contains(w)), "{p}") } }
    }
    #[test] fn schlechte_eintraege() {
        let e = |um: &str| Liste::aus(&format!("[[programm]]\nkennung = \"a\"\nname = \"A\"\n{um}\n")).map(|l| l.programme.len());
        assert_eq!(e(""), Ok(1)); for s in ["dateien = [\"/opt/../etc/shadow\"]", "dateien = [\"opt/a\"]", "ordner = [\"/usr\"]", "ordner = [\"/usr/bin\"]", "dienste = [\"a b.service\"]", "dienste = [\"--now\"]", "pakete = [\"a;b\"]", "module = [\"../x\"]"] { assert_eq!(e(s), Ok(0), "{s}") }
        assert!(e("geheim = 1").is_err()); assert!(Liste::aus("kaputt = = 1").is_err()); let n = Liste::aus("[[programm]]\nkennung = \"a\"\nname = \"A\\u202eB\"\n").unwrap(); assert!(n.programme.is_empty());
    }
    #[test] fn muster() { let m = ["clamav-*".to_string(), "eea".into()]; assert!(passt(&m, "clamav-base") && passt(&m, "eea") && !passt(&m, "eeab") && !passt(&m, "clamav")) }
}
