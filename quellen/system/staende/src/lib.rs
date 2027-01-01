// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Frühere Stände des Systems auf Btrfs: anlegen, zur Probe starten, behalten, aufräumen.
//!
//! Aufbau
//!   @                       das normale System; so heisst es immer, auch nach dem Zurückrollen
//!   @snapshots/<nr>/system  ein Stand, nur lesbar; daneben `angaben.json`
//!   @stand-<nr>             beschreibbare Kopie davon, nur sie wird gestartet. Der Stand selbst bleibt dabei unverändert
//!   /boot/staende/<summe>   Kernel und Startabbilder der Stände, gleiche nur einmal. /boot ist eine eigene Partition, ein Snapshot enthält es nicht
//!
//! Ein Stand startet zuerst zur Probe: `@` bleibt, wie es ist, und ein Neustart führt zurück. Erst „Behalten“ tauscht die beiden.
//! Persönliche Dateien (`@home`) liegen ausserhalb und ändern sich dabei nie.  SPDX-License-Identifier: GPL-3.0-or-later
pub mod kontrolle;
pub mod konten;
pub mod kern;
pub mod probe;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};

pub type Erg<T> = io::Result<T>;
pub fn fehler<T>(t: impl Into<String>) -> Erg<T> { Err(io::Error::other(t.into())) }

/// Ort der Stände im laufenden System; nur root darf hinein, denn alte Stände enthalten auch alte, unsichere Programme
pub const ORT: &str = "/.snapshots";
pub const ABLAGE: &str = "/boot/staende";
/// Merker im System selbst. Er wird mit jedem Stand mitgenommen, darum steht hier nichts, was über einen Stand hinaus gelten muss
pub const MERKER: &str = "/var/lib/suissetux/staende";
/// Für alle lesbare Übersicht, daraus zeichnen die Einstellungen ihre Seite
pub const UEBERSICHT: &str = "/run/suissetux/staende.json";
pub const GRUBENV: &str = "/boot/grub/grubenv";
/// So viele gewöhnliche Stände bleiben
pub const HOECHSTENS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    Normal,
    /// Nach bestandener Prüfung von selbst erneuert, nicht löschbar
    Geprueft,
    /// Gleich nach der Installation, nie verändert, nicht löschbar
    Werk,
    /// Stand gleich nach dem letzten Update; wird er für gut befunden, wird daraus der geprüfte. Bis dahin nirgends sichtbar
    Anwaerter,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Anlass { Update, Hand, Zurueck, Installation, Pruefung }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kern { pub version: String, /** Name in /boot → SHA-256 in der Ablage */ pub dateien: BTreeMap<String, String> }
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    pub nr: u32, pub art: Art, pub anlass: Anlass,
    /// Sekunden seit 1970
    pub zeit: u64,
    /// Selbst gewählter Name, sonst leer
    #[serde(default)] pub name: String,
    /// Der erste ist der, mit dem der Stand startet
    pub kerne: Vec<Kern>,
    /// Tage (seit 1970), an denen dieser Stand die Prüfung bestanden hat
    #[serde(default)] pub tage: Vec<u32>,
}
impl Stand {
    pub fn fest(&self) -> bool { matches!(self.art, Art::Geprueft | Art::Werk) }
    pub fn sichtbar(&self) -> bool { self.art != Art::Anwaerter }
}
pub fn kopie(nr: u32) -> String { format!("@stand-{nr}") }
/// Nummer aus `@stand-12`
pub fn nummer(name: &str) -> Option<u32> { let n = name.strip_prefix("@stand-")?; if n.is_empty() || n.len() > 9 || !n.bytes().all(|b| b.is_ascii_digit()) { return None } n.parse().ok() }

/// Alle Stände, neuste zuerst. Was unfertig oder unlesbar ist, zählt nicht
pub fn lesen(ort: &Path) -> Vec<Stand> {
    let mut v: Vec<Stand> = fs::read_dir(ort).into_iter().flatten().flatten().filter_map(|e| {
        let nr: u32 = e.file_name().to_str()?.parse().ok()?; let s: Stand = serde_json::from_slice(&fs::read(e.path().join("angaben.json")).ok()?).ok()?;
        (s.nr == nr && !s.kerne.is_empty() && e.path().join("system").is_dir()).then_some(s)
    }).collect();
    v.sort_by_key(|s| std::cmp::Reverse((s.zeit, s.nr))); v
}
/// In der Reihenfolge des Bootmenüs und der Einstellungen: geprüfter, gewöhnliche (neuste zuerst), Werkzustand
pub fn geordnet(mut v: Vec<Stand>) -> Vec<Stand> { v.retain(Stand::sichtbar); v.sort_by_key(|s| match s.art { Art::Geprueft => 0, Art::Werk => 2, _ => 1 }); v }

/// Läuft gerade ein Stand zur Probe? Gilt nach dem Unterlaufwerk, nicht nach der Kernelzeile
pub fn laeuft() -> Option<u32> { nummer(&wurzel(&fs::read_to_string("/proc/self/mountinfo").ok()?)?) }
/// Unterlaufwerk von `/`, etwa `@`
pub fn wurzel(mountinfo: &str) -> Option<String> {
    mountinfo.lines().rev().find_map(|z| { let (a, b) = z.split_once(" - ")?; let a: Vec<&str> = a.split(' ').collect(); (a.get(4) == Some(&"/") && b.starts_with("btrfs ")).then(|| a[3].trim_start_matches('/').to_owned()) })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Befund { pub was: String, pub gut: bool, #[serde(default)] pub zusatz: String }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Eintrag { pub nr: u32, pub art: String, pub anlass: String, pub zeit: u64, pub name: String, pub kern: String }
/// Was die Einstellungen anzeigen
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Uebersicht {
    pub staende: Vec<Eintrag>,
    /// Nummer des Standes, der zur Probe läuft
    pub probe: Option<u32>,
    /// Das Bootmenü hat von selbst dorthin gewechselt, weil das System zweimal nicht hochkam
    pub automatisch: bool,
    /// Der Mensch hat „Etwas stimmt nicht“ gewählt
    pub angehalten: bool,
    /// Gute Tage des Anwärters, nötig sind `noetig`
    pub tage: u32, pub noetig: u32,
    pub geprueft_am: u64, pub befunde: Vec<Befund>,
    /// Freie Bytes: Systemlaufwerk und Startpartition
    pub frei: u64, pub frei_start: u64,
}
pub fn uebersicht_lesen() -> Option<Uebersicht> { serde_json::from_slice(&fs::read(UEBERSICHT).ok()?).ok() }

/// Vollständig daneben schreiben, festhalten, dann umbenennen: nie eine halbe Datei
pub fn schreiben(p: &Path, inhalt: &[u8], rechte: u32) -> Erg<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut neu = p.as_os_str().to_owned(); neu.push(".neu"); let neu = PathBuf::from(neu); let _ = fs::remove_file(&neu);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(rechte).open(&neu)?; f.write_all(inhalt)?; f.sync_all()?; drop(f);
    fs::rename(&neu, p)?; if let Some(o) = p.parent() { fs::File::open(o)?.sync_all()? } Ok(())
}
pub fn jetzt() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

#[cfg(test)]
pub(crate) mod hilfe {
    use super::*;
    pub fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("staende-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(&o).unwrap(); o }
    pub fn stand(nr: u32, art: Art, zeit: u64) -> Stand { Stand { nr, art, anlass: Anlass::Update, zeit, name: String::new(), kerne: vec![Kern { version: "7.3.0-14-generic".into(), dateien: [("vmlinuz-7.3.0-14-generic".to_owned(), format!("{nr:064x}")), ("initrd.img-7.3.0-14-generic".to_owned(), "b".repeat(64))].into() }], tage: vec![] } }
}
#[cfg(test)]
mod tests {
    use super::{hilfe::*, *};
    #[test] fn namen() { assert_eq!(nummer("@stand-12"), Some(12)); for x in ["@", "@stand-", "@stand-1a", "@stand-1/x", "@stand-9999999999", "stand-1"] { assert_eq!(nummer(x), None, "{x}") } assert_eq!(nummer(&kopie(7)), Some(7)) }
    #[test] fn wurzel_aus_mountinfo() {
        let t = "24 1 0:22 / /proc rw - proc proc rw\n30 1 0:28 /@ / rw,noatime shared:1 - btrfs /dev/mapper/cryptroot rw,subvol=/@\n31 30 0:28 /@home /home rw - btrfs /dev/mapper/cryptroot rw\n";
        assert_eq!(wurzel(t).as_deref(), Some("@")); assert_eq!(wurzel(&t.replace("/@ / ", "/@stand-3 / ")).as_deref().and_then(nummer), Some(3)); assert_eq!(wurzel("30 1 8:1 / / rw - ext4 /dev/sda1 rw\n"), None);
    }
    #[test] fn liste() {
        let o = ordner("liste"); for (n, a, z) in [(1, Art::Werk, 10), (2, Art::Normal, 20), (3, Art::Geprueft, 15), (4, Art::Anwaerter, 40), (5, Art::Normal, 30)] { fs::create_dir_all(o.join(format!("{n}/system"))).unwrap(); fs::write(o.join(format!("{n}/angaben.json")), serde_json::to_vec(&stand(n, a, z)).unwrap()).unwrap() }
        fs::create_dir_all(o.join("6/system")).unwrap(); fs::create_dir_all(o.join("7.neu/system")).unwrap(); fs::create_dir_all(o.join("8/system")).unwrap(); fs::write(o.join("8/angaben.json"), "{halb").unwrap(); fs::create_dir_all(o.join("9/system")).unwrap(); fs::copy(o.join("5/angaben.json"), o.join("9/angaben.json")).unwrap();
        assert_eq!(lesen(&o).iter().map(|s| s.nr).collect::<Vec<_>>(), [4, 5, 2, 3, 1]); assert_eq!(geordnet(lesen(&o)).iter().map(|s| s.nr).collect::<Vec<_>>(), [3, 5, 2, 1]); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn schreiben_ganz() { let o = ordner("schreiben"); schreiben(&o.join("a"), b"1", 0o600).unwrap(); schreiben(&o.join("a"), b"2", 0o600).unwrap(); assert_eq!(fs::read(o.join("a")).unwrap(), b"2"); assert_eq!(fs::read_dir(&o).unwrap().count(), 1); fs::remove_dir_all(o).unwrap() }
}
