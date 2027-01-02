// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Welche Fassung von KWin startet in der neuen Sitzung?
//!
//! Neben dem KWin von Debian liegen abgeschlossene Fassungen unter `/opt/suissetux-kwin/<Plasma>-<Ausgabe>`. Gestartet wird die neuste, die hier läuft.
//! Kommt sie nicht hoch, folgt die vorherige, zuletzt das KWin von Debian. Was einmal scheiterte, wird erst wieder versucht, wenn sich Fassung, Kernel
//! oder Grafiktreiber geändert haben oder der Benutzer es in Sui-Software verlangt. Entscheidet nur, startet nichts; die Sitzung und Sui-Software fragen beide hier.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub const ORT: &str = "/opt/suissetux-kwin";
/// Name für das KWin von Debian in der Wahl des Benutzers
pub const SYSTEM: &str = "system";
/// Entsteht als Letztes beim Einrichten, nachdem ein Probelauf gelang. Ohne sie gilt eine Fassung als nicht da
pub const MARKE: &str = "bereit";
/// Verbesserte Hilfsprogramme zu einer Fassung (Paket `suissetux-einstellungen`) und unter `plugins` unsere Module für KWin (Paket `suissetux-rahmen`)
pub const NACHTRAG: &str = "/usr/lib/suissetux/kwin-nachtrag";
/// Mehr Fassungen werden bei einer Anmeldung nicht versucht
const VERSUCHE: usize = 2;

/// `6.8.4-1`: Fassung von Plasma und unsere Ausgabe davon
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fassung { zahl: Vec<u32>, pub name: String }
impl Fassung {
    pub fn aus(name: &str) -> Option<Self> {
        let (p, a) = name.split_once('-')?; let z = |s: &str| (!s.is_empty() && s.len() < 6 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
        let mut zahl = p.split('.').map(z).collect::<Option<Vec<_>>>()?; if zahl.len() != 3 { return None } zahl.push(z(a)?); Some(Self { zahl, name: name.into() })
    }
    /// `6.8.4`
    pub fn plasma(&self) -> &str { self.name.split('-').next().unwrap_or(&self.name) }
    /// `6.8`: Innerhalb einer Reihe bleiben die Einstellungen verträglich
    pub fn reihe(&self) -> String { format!("{}.{}", self.zahl[0], self.zahl[1]) }
    pub fn ordner(&self) -> PathBuf { Path::new(ORT).join(&self.name) }
}
/// Vollständig eingerichtete Fassungen, neuste zuerst
pub fn installiert() -> Vec<Fassung> { installiert_in(Path::new(ORT)) }
pub fn installiert_in(ort: &Path) -> Vec<Fassung> {
    let mut v: Vec<Fassung> = std::fs::read_dir(ort).into_iter().flatten().flatten().filter(|e| e.path().join(MARKE).is_file() && e.path().join("bin/kwin_wayland").is_file()).filter_map(|e| Fassung::aus(e.file_name().to_str()?)).collect();
    v.sort_by(|a, b| b.cmp(a)); v
}
/// Wovon ausser KWin selbst abhängt, ob ein Bild kommt
pub fn umfeld() -> String {
    let l = |p: &str| std::fs::read_to_string(p).unwrap_or_default().trim().to_string(); let nv = l("/sys/module/nvidia/version");
    format!("{}{}", l("/proc/sys/kernel/osrelease"), if nv.is_empty() { nv } else { format!(" nvidia {nv}") })
}
/// Programm für Bildschirme (`kscreen-doctor`, `hdrcalibrator`), das zum laufenden KWin passt: Die von Debian sprechen ein älteres Protokoll und fänden
/// in der neuen Sitzung keinen Bildschirm. `kwin`: Wert von `SUISSETUX_KWIN`, den die Sitzung setzt
///
/// Eine Fassung ist abgeschlossen und wiegt über 100 MB. Ein verbessertes Hilfsprogramm dazu kommt darum einzeln, unter `NACHTRAG/<Fassung>/`, und geht vor
pub fn programm(kwin: Option<std::ffi::OsString>, name: &str) -> String {
    let p = kwin.map(PathBuf::from).filter(|p| p.parent() == Some(Path::new(ORT))).and_then(|p| [Path::new(NACHTRAG).join(p.file_name()?), p.join("system/bin")].into_iter().map(|o| o.join(name)).find(|p| p.is_file()));
    p.and_then(|p| p.into_os_string().into_string().ok()).unwrap_or_else(|| name.into())
}
pub fn kscreen_doctor(kwin: Option<std::ffi::OsString>) -> String { programm(kwin, "kscreen-doctor") }
/// Nummer des laufenden Systemstarts
pub fn start() -> String { std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().to_string() }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grund {
    /// Kam nicht hoch
    Start,
    /// Die Sitzung brach ab, bevor sie als gut galt, zum Beispiel weil der PC hing
    Abgebrochen,
    /// Stürzte in einer Sitzung mehrmals ab
    Abstuerze,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schlecht {
    pub umfeld: String, pub grund: Grund,
    /// Der Benutzer weiss es schon
    #[serde(default)] pub gemeldet: bool,
}
impl Schlecht { pub fn neu(umfeld: &str, grund: Grund) -> Self { Self { umfeld: umfeld.into(), grund, gemeldet: false } } }

/// Merkbuch des Benutzers: `~/.local/state/suissetux/kwin.json`
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    /// Feste Wahl: Name einer Fassung oder [`SYSTEM`]. Leer: immer die neuste
    pub wahl: Option<String>,
    pub schlecht: BTreeMap<String, Schlecht>,
    /// Steht von Beginn eines Versuchs, bis die Sitzung als gut gilt oder ordentlich endet
    pub offen: Option<String>,
    /// Zuletzt gestartet: Name einer Fassung oder [`SYSTEM`]
    pub laeuft: Option<String>,
    /// Zuletzt für gut befunden
    pub gut: Option<String>,
    /// Lief mit genau diesem Kernel und Treiber schon einmal gut: Name und Umfeld
    pub bewaehrt: Option<(String, String)>,
    /// Ein Abbruch einer bewährten Fassung ist schon verziehen; erst der zweite nacheinander zählt
    pub nachsicht: bool,
    /// Reihe, aus der die Einstellungen der Bildschirme gerade stammen
    pub reihe: Option<String>,
}
impl Stand {
    pub fn datei(stand: &Path) -> PathBuf { stand.join("kwin.json") }
    /// Ein unlesbares Merkbuch zählt wie keines: Es darf nie die Anmeldung verhindern
    pub fn laden(stand: &Path) -> Self { std::fs::read(Self::datei(stand)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    /// Auch nach einem Stromausfall steht der letzte Versuch darin, darum gleich auf die Platte
    pub fn sichern(&self, stand: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(stand)?; let (ziel, neu) = (Self::datei(stand), stand.join("kwin.json.neu")); std::fs::write(&neu, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        std::fs::File::open(&neu)?.sync_all()?; std::fs::rename(&neu, ziel)?; std::fs::File::open(stand)?.sync_all()
    }
    /// Frisch lesen, ändern, sichern. Die laufende Sitzung und Sui-Software schreiben beide hinein; die Sperre verhindert, dass eine Wahl verloren geht
    pub fn aendern<R>(stand: &Path, f: impl FnOnce(&mut Self) -> R) -> std::io::Result<R> {
        std::fs::create_dir_all(stand)?; let sperre = std::fs::File::create(stand.join("kwin.sperre"))?; sperre.lock()?; let mut s = Self::laden(stand); let vorher = s.clone(); let r = f(&mut s); if s != vorher { s.sichern(stand)? } Ok(r)
    }
    /// Was dem Benutzer noch zu sagen ist: neuste gesperrte Fassung, von der er nichts weiss. Gilt danach als gemeldet
    pub fn zu_melden(&mut self, umfeld: &str) -> Option<(Fassung, Grund)> {
        let r = self.schlecht.iter().filter(|(_, s)| !s.gemeldet && s.umfeld == umfeld).filter_map(|(n, s)| Some((Fassung::aus(n)?, s.grund))).max_by(|a, b| a.0.cmp(&b.0)); self.schlecht.values_mut().for_each(|s| s.gemeldet = true); r
    }
    /// Ein Versuch blieb offen: Der PC wurde hart ausgeschaltet oder hing
    /// Lief die Fassung hier schon gut, war es viel eher ein Stromausfall: Dann bekommt sie noch einen Versuch
    pub fn aufarbeiten(&mut self, umfeld: &str) -> Option<String> {
        let n = self.offen.take()?; if !self.nachsicht && self.bewaehrt.as_ref().is_some_and(|(b, u)| *b == n && u == umfeld) { self.nachsicht = true; return Some(n) }
        if n != SYSTEM { self.schlecht.insert(n.clone(), Schlecht::neu(umfeld, Grund::Abgebrochen)); } Some(n)
    }
    pub fn gelungen(&mut self, name: &str, umfeld: &str) { self.offen = None; self.nachsicht = false; self.gut = Some(name.into()); self.bewaehrt = Some((name.into(), umfeld.into())) }
    pub fn gesperrt(&self, name: &str, umfeld: &str) -> Option<Grund> { self.schlecht.get(name).filter(|s| s.umfeld == umfeld).map(|s| s.grund) }
    /// Was der Reihe nach versucht wird. Danach kommt immer das KWin von Debian
    pub fn reihenfolge(&self, da: &[Fassung], umfeld: &str) -> Vec<Fassung> {
        if self.wahl.as_deref() == Some(SYSTEM) { return Vec::new() }
        let mut v: Vec<Fassung> = da.iter().filter(|f| self.gesperrt(&f.name, umfeld).is_none()).cloned().collect();
        // Die gewählte zuerst; stürzt sie, geht es mit der neusten weiter
        if let Some(i) = self.wahl.as_ref().and_then(|w| v.iter().position(|f| &f.name == w)) { let f = v.remove(i); v.insert(0, f) }
        v.truncate(VERSUCHE); v
    }
    /// Wahl aus Sui-Software. Wer eine Fassung selbst wählt, will sie nochmals versuchen
    pub fn waehlen(&mut self, wahl: Option<&str>) { match wahl { Some(w) => { self.schlecht.remove(w); } None => self.schlecht.clear() } self.wahl = wahl.map(str::to_string) }
    /// Nicht mehr Installiertes vergessen
    pub fn aufraeumen(&mut self, da: &[Fassung]) { let hier = |n: &str| n == SYSTEM || da.iter().any(|f| f.name == n); self.schlecht.retain(|n, _| hier(n)); if self.wahl.as_deref().is_some_and(|w| !hier(w)) { self.wahl = None } }
}
/// `~/.local/state/suissetux`
pub fn ablage() -> Option<PathBuf> { let e = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute()); Some(e("XDG_STATE_HOME").or_else(|| Some(e("HOME")?.join(".local/state")))?.join("suissetux")) }

/// Bildschirme je Reihe getrennt merken: Eine neuere Reihe schreibt Angaben, die eine ältere nicht kennt. Beim Wechsel kommt der eigene Stand der Reihe zurück;
/// gibt es noch keinen, übernimmt sie den bisherigen. Gibt an, ob etwas gewechselt hat.
pub fn bildschirme(konfig: &Path, stand: &Path, merk: &mut Stand, neu: &str) -> std::io::Result<bool> {
    let alt = merk.reihe.clone().unwrap_or_else(|| "bisher".into()); if alt == neu { return Ok(false) }
    let (hier, lager) = (konfig.join("kwinoutputconfig.json"), stand.join("bildschirme")); std::fs::create_dir_all(&lager)?;
    if hier.is_file() { std::fs::copy(&hier, lager.join(format!("{alt}.json")))?; }
    // Der erste Start mit einer eigenen Reihe nach „bisher“ übernimmt alles
    let eigen = lager.join(format!("{neu}.json")); if eigen.is_file() { let t = konfig.join("kwinoutputconfig.json.neu"); std::fs::create_dir_all(konfig)?; std::fs::copy(&eigen, &t)?; std::fs::rename(t, hier)?; }
    merk.reihe = Some(neu.into()); Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(v: &[&str]) -> Vec<Fassung> { let mut v: Vec<_> = v.iter().map(|n| Fassung::aus(n).unwrap()).collect(); v.sort_by(|a, b| b.cmp(a)); v }
    fn n(v: Vec<Fassung>) -> Vec<String> { v.into_iter().map(|f| f.name).collect() }
    fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("kwinwahl-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap(); o }
    #[test] fn fassungen() {
        assert_eq!(n(f(&["6.8.4-1", "6.8.10-1", "6.8.4-2", "6.10.0-1"])), ["6.10.0-1", "6.8.10-1", "6.8.4-2", "6.8.4-1"]);
        for x in ["", "6.8-1", "6.8.4", "6.8.4-", "6.8.4-1a", "../x-1", "6.8.4.1-1", "6.8.-1"] { assert!(Fassung::aus(x).is_none(), "{x}") }
        let a = Fassung::aus("6.8.4-1").unwrap(); assert_eq!((a.plasma(), a.reihe().as_str(), a.ordner()), ("6.8.4", "6.8", PathBuf::from("/opt/suissetux-kwin/6.8.4-1")));
    }
    #[test] fn doctor_nur_aus_der_kapsel() { for x in [None, Some("/tmp/x"), Some("/opt/suissetux-kwin/9.9.9-9"), Some("/opt/suissetux-kwin/../x")] { assert_eq!(kscreen_doctor(x.map(Into::into)), "kscreen-doctor") } }
    #[test] fn nur_fertig_eingerichtete() {
        let o = ordner("da"); for (n, teile) in [("6.8.4-1", &["bereit", "bin/kwin_wayland"][..]), ("6.8.5-1", &["bin/kwin_wayland"]), ("6.8.6-1", &["bereit"]), ("fremd", &["bereit", "bin/kwin_wayland"])] { for t in teile { let p = o.join(n).join(t); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "").unwrap(); } }
        assert_eq!(n(installiert_in(&o)), ["6.8.4-1"]); assert!(installiert_in(&o.join("fehlt")).is_empty()); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn stromausfall_kurz_nach_der_anmeldung() {
        let da = f(&["6.8.4-1"]); let mut s = Stand::default(); s.gelungen("6.8.4-1", "k1"); let ab = |s: &mut Stand, u: &str| { s.offen = Some("6.8.4-1".into()); s.aufarbeiten(u) };
        assert!(ab(&mut s, "k1").is_some()); assert_eq!(s.gesperrt("6.8.4-1", "k1"), None); assert_eq!(s.reihenfolge(&da, "k1").len(), 1);
        // zweimal nacheinander: dann liegt es wohl doch daran
        ab(&mut s, "k1"); assert_eq!(s.gesperrt("6.8.4-1", "k1"), Some(Grund::Abgebrochen));
        // dazwischen gelungen: wieder ein Versuch frei. Neuer Kernel oder Treiber: keiner
        let mut s = Stand::default(); s.gelungen("6.8.4-1", "k1"); ab(&mut s, "k1"); s.gelungen("6.8.4-1", "k1"); ab(&mut s, "k1"); assert_eq!(s.gesperrt("6.8.4-1", "k1"), None); let mut s = Stand::default(); s.gelungen("6.8.4-1", "k1"); ab(&mut s, "k2"); assert_eq!(s.gesperrt("6.8.4-1", "k2"), Some(Grund::Abgebrochen));
    }
    #[test] fn rueckfall_und_neuer_versuch() {
        let da = f(&["6.8.4-1", "6.8.5-1", "6.8.6-1"]); let mut s = Stand::default(); assert_eq!(n(s.reihenfolge(&da, "k1")), ["6.8.6-1", "6.8.5-1"]);
        // Hing der PC beim Start, bleibt diese Fassung weg, bis sich Kernel oder Treiber ändern
        s.offen = Some("6.8.6-1".into()); assert_eq!(s.aufarbeiten("k1").as_deref(), Some("6.8.6-1")); assert_eq!(s.gesperrt("6.8.6-1", "k1"), Some(Grund::Abgebrochen));
        assert_eq!(n(s.reihenfolge(&da, "k1")), ["6.8.5-1", "6.8.4-1"]); assert_eq!(n(s.reihenfolge(&da, "k2")), ["6.8.6-1", "6.8.5-1"]); assert!(s.aufarbeiten("k1").is_none());
        for x in ["6.8.5-1", "6.8.4-1"] { s.schlecht.insert(x.into(), Schlecht::neu("k1", Grund::Start)); } assert!(s.reihenfolge(&da, "k1").is_empty());
        s.waehlen(None); assert_eq!(s.reihenfolge(&da, "k1").len(), 2);
    }
    #[test] fn meldung_kommt_einmal() {
        let mut s = Stand::default(); for x in ["6.8.4-1", "6.8.10-1"] { s.schlecht.insert(x.into(), Schlecht::neu("k", Grund::Abstuerze)); } assert!(s.clone().zu_melden("k2").is_none());
        assert_eq!(s.zu_melden("k").map(|(f, g)| (f.name, g)), Some(("6.8.10-1".into(), Grund::Abstuerze))); assert!(s.zu_melden("k").is_none()); assert!(s.gesperrt("6.8.10-1", "k").is_some());
        let alt: Schlecht = serde_json::from_str(r#"{"umfeld":"k","grund":"start"}"#).unwrap(); assert!(!alt.gemeldet);
    }
    #[test] fn wahl_des_benutzers() {
        let da = f(&["6.8.4-1", "6.8.5-1"]); let mut s = Stand::default(); s.waehlen(Some("6.8.4-1")); assert_eq!(n(s.reihenfolge(&da, "k")), ["6.8.4-1", "6.8.5-1"]);
        s.waehlen(Some(SYSTEM)); assert!(s.reihenfolge(&da, "k").is_empty()); s.waehlen(Some("6.8.4-1")); s.schlecht.insert("6.8.4-1".into(), Schlecht::neu("k", Grund::Start)); assert_eq!(n(s.reihenfolge(&da, "k")), ["6.8.5-1"]);
        s.waehlen(Some("6.8.4-1")); assert!(s.gesperrt("6.8.4-1", "k").is_none()); s.aufraeumen(&f(&["6.8.5-1"])); assert_eq!(s.wahl, None); s.waehlen(Some(SYSTEM)); s.aufraeumen(&[]); assert_eq!(s.wahl.as_deref(), Some(SYSTEM));
    }
    #[test] fn merkbuch() {
        let o = ordner("buch"); assert_eq!(Stand::laden(&o), Stand::default()); let s = Stand { wahl: Some(SYSTEM.into()), offen: Some("6.8.4-1".into()), ..Default::default() }; s.sichern(&o.join("neu")).unwrap(); assert_eq!(Stand::laden(&o.join("neu")), s);
        let e = o.join("beide"); Stand::aendern(&e, |s| s.offen = Some("6.8.5-1".into())).unwrap(); Stand::aendern(&e, |s| s.waehlen(Some(SYSTEM))).unwrap(); let s = Stand::laden(&e); assert_eq!((s.offen.as_deref(), s.wahl.as_deref()), (Some("6.8.5-1"), Some(SYSTEM)));
        std::fs::write(Stand::datei(&o), "{kaputt").unwrap(); assert_eq!(Stand::laden(&o), Stand::default()); std::fs::write(Stand::datei(&o), r#"{"gut":"6.8.4-1","neues_feld":3}"#).unwrap(); assert_eq!(Stand::laden(&o).gut.as_deref(), Some("6.8.4-1")); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn bildschirme_je_reihe() {
        let o = ordner("schirm"); let (k, s) = (o.join("k"), o.join("s")); std::fs::create_dir_all(&k).unwrap(); let d = k.join("kwinoutputconfig.json"); let mut m = Stand::default(); let lies = || std::fs::read_to_string(&d).unwrap();
        std::fs::write(&d, "alt").unwrap(); assert!(bildschirme(&k, &s, &mut m, "6.8").unwrap()); assert_eq!(lies(), "alt"); assert!(!bildschirme(&k, &s, &mut m, "6.8").unwrap());
        std::fs::write(&d, "neu").unwrap(); assert!(bildschirme(&k, &s, &mut m, "bisher").unwrap()); assert_eq!(lies(), "alt"); assert!(bildschirme(&k, &s, &mut m, "6.8").unwrap()); assert_eq!(lies(), "neu");
        std::fs::remove_file(&d).unwrap(); let mut leer = Stand::default(); assert!(bildschirme(&k, &o.join("s2"), &mut leer, "6.8").unwrap()); assert!(!d.exists()); std::fs::remove_dir_all(o).unwrap();
    }
}
