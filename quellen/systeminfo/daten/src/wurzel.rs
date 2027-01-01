// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alle Dateien liest die App über eine Wurzel: echt ist das `/`, in den Tests ein nachgebauter Ordner.
use crate::text::sauber;
use std::{io::Read, path::{Path, PathBuf}, str::FromStr};

#[derive(Clone, Debug)]
pub struct Wurzel(PathBuf);
impl Default for Wurzel { fn default() -> Self { Self("/".into()) } }
impl Wurzel {
    pub fn neu(p: impl Into<PathBuf>) -> Self { Self(p.into()) }
    pub fn echt(&self) -> bool { self.0 == Path::new("/") }
    pub fn pfad(&self, p: &str) -> PathBuf { self.0.join(p.trim_start_matches('/')) }
    /// Höchstens `grenze` Bytes; Fehler, leere Dateien und alles, was keine gewöhnliche Datei ist, sind `None`. Auf einem fremden Stick könnte dort auch eine Leitung liegen, an der das Lesen hängen bliebe.
    pub fn bytes(&self, p: &str, grenze: u64) -> Option<Vec<u8>> { use std::os::unix::fs::OpenOptionsExt; let mut b = vec![]; let d = std::fs::OpenOptions::new().read(true).custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32).open(self.pfad(p)).ok()?; if !d.metadata().ok()?.is_file() { return None } d.take(grenze).read_to_end(&mut b).ok()?; (!b.is_empty()).then_some(b) }
    /// Genau `laenge` Bytes ab einer Stelle; alles davor und dahinter wird nicht angefasst
    pub fn ausschnitt(&self, p: &str, ab: u64, laenge: usize) -> Option<Vec<u8>> { use std::os::unix::fs::FileExt; let mut b = vec![0; laenge.min(4096)]; std::fs::File::open(self.pfad(p)).ok()?.read_exact_at(&mut b, ab).ok()?; Some(b) }
    /// Ganze Datei als Text, zum Beispiel aus /proc
    pub fn datei(&self, p: &str) -> Option<String> { self.bytes(p, 16 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()) }
    /// Kurze Angabe eines Geräts, gesäubert; leer ist `None`
    pub fn text(&self, p: &str) -> Option<String> { let b = self.bytes(p, 4096)?; let t = sauber(&String::from_utf8_lossy(&b), 120); (!t.is_empty()).then_some(t) }
    pub fn zahl<T: FromStr>(&self, p: &str) -> Option<T> { self.text(p)?.split_whitespace().next()?.parse().ok() }
    pub fn hex(&self, p: &str) -> Option<u32> { u32::from_str_radix(self.text(p)?.trim_start_matches("0x"), 16).ok() }
    pub fn ordner(&self, p: &str) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(self.pfad(p)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort_by(|a, b| natuerlich(a, b)); v }
    pub fn gibt(&self, p: &str) -> bool { self.pfad(p).exists() }
    /// Letzter Teil des Ziels einer Verknüpfung, etwa der Name eines Treibers
    pub fn verweis(&self, p: &str) -> Option<String> { Some(std::fs::read_link(self.pfad(p)).ok()?.file_name()?.to_string_lossy().into_owned()) }
    /// Wirklicher Ort ohne die Wurzel davor
    pub fn ziel(&self, p: &str) -> Option<String> { let w = self.0.canonicalize().ok()?; let z = self.pfad(p).canonicalize().ok()?; Some(format!("/{}", z.strip_prefix(w).ok()?.to_string_lossy())) }
}
/// „hwmon10“ kommt nach „hwmon9“
pub fn natuerlich(a: &str, b: &str) -> std::cmp::Ordering {
    let teile = |s: &str| { let mut v: Vec<(bool, u64, String)> = vec![]; for c in s.chars() { let z = c.is_ascii_digit(); match v.last_mut() { Some(l) if l.0 == z => l.2.push(c), _ => v.push((z, 0, c.to_string())) } } for t in &mut v { if t.0 { t.1 = t.2.parse().unwrap_or(u64::MAX) } } v };
    teile(a).cmp(&teile(b))
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn reihenfolge() { let mut v = vec!["nvme10n1", "nvme2n1", "nvme1n1", "loop0"]; v.sort_by(|a, b| natuerlich(a, b)); assert_eq!(v, ["loop0", "nvme1n1", "nvme2n1", "nvme10n1"]) }
    /// Eine Leitung an der Stelle einer Datei hält nichts auf
    #[test] fn nur_gewoehnliche_dateien() {
        let o = std::env::temp_dir().join(format!("sui-wurzel-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); assert!(std::process::Command::new("mkfifo").arg(o.join("leitung")).status().unwrap().success()); std::fs::write(o.join("datei"), "x").unwrap();
        let w = Wurzel::neu(&o); assert!(w.bytes("leitung", 10).is_none() && w.bytes("datei", 10).is_some() && w.bytes("/", 10).is_none()); std::fs::remove_dir_all(&o).unwrap()
    }
    #[test] fn fehlendes() { let w = Wurzel::neu("/gibt/es/nicht"); assert!(w.text("a").is_none() && w.ordner("/sys").is_empty() && w.ziel("x").is_none() && !w.gibt("/sys")) }
}
