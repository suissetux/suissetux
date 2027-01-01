// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Seiten einer Sitzung: jede liegt als Datei auf der Platte, dazu ein Verzeichnis, aus dem sich nach einem Absturz alles
//! wiederherstellen lässt (RecoveryStorageManager, RecoverableFolder, ProcessedImage aus NAPS2)
use crate::{ablage, bild::{Bild, Herkunft, Art, datei_lesen, MAX_DATEI}, pdf::lesen as pdf, scannen::Blatt, umwandlung::{alle, Schritt}}; use serde::{Deserialize, Serialize};
use std::{fs::File, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, mpsc, Arc, Mutex}, time::{Duration, SystemTime}};
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Art_ { Png, Jpeg, Pdf }
/// Datei einer Seite; verschwindet mit der letzten Seite, die sie braucht
#[derive(Debug)] pub struct Datei { pub pfad: PathBuf, pub art: Art_, behalten: Arc<AtomicBool> }
impl Drop for Datei { fn drop(&mut self) { if !self.behalten.load(Ordering::Relaxed) { let _ = std::fs::remove_file(&self.pfad); } } }
static NR: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Debug)] pub struct Seite { pub nr: u64, pub datei: Arc<Datei>, pub schritte: Vec<Schritt>, pub guete: u8, pub verlustfrei: bool, pub ursprung: Option<PathBuf>, pub trennblatt: bool }
#[derive(Serialize, Deserialize)] struct Eintrag { datei: String, #[serde(default)] schritte: Vec<Schritt>, #[serde(default = "guete")] guete: u8, #[serde(default)] verlustfrei: bool }
fn guete() -> u8 { 75 }
impl Seite {
    pub fn neue_nr() -> u64 { NR.fetch_add(1, Ordering::Relaxed) }
    /// Eigenständige Kopie auf derselben Datei
    pub fn kopie(&self) -> Self { Self { nr: Self::neue_nr(), ..self.clone() } }
    /// Bild ohne Bearbeitungsschritte
    pub fn roh(&self) -> Result<Bild, String> { match self.datei.art { Art_::Pdf => pdf::zeichnen(&self.datei.pfad), _ => Bild::datei(&self.datei.pfad) } }
    pub fn bild(&self) -> Result<Bild, String> { Ok(alle(self.roh()?, &self.schritte)) }
    /// Gleicher Inhalt?
    pub fn gleich(&self, a: &Self) -> bool { Arc::ptr_eq(&self.datei, &a.datei) && self.schritte == a.schritte }
}

/// Ordner des laufenden Programms, gesperrt, solange es läuft
pub struct Sitzung { ordner: PathBuf, behalten: Arc<AtomicBool>, sperre: Mutex<Option<File>>, schreiber: Mutex<Option<mpsc::Sender<Vec<Eintrag>>>>, faden: Mutex<Option<std::thread::JoinHandle<()>>>, nr: AtomicU64 }
fn wurzel() -> PathBuf { ablage::daten().join("sitzungen") } const VERZEICHNIS: &str = "seiten.json"; const SPERRE: &str = ".sperre";
fn sperren(p: &Path, neu: bool) -> Option<File> { let f = std::fs::OpenOptions::new().read(true).write(true).create(neu).truncate(false).open(p).ok()?; rustix::fs::flock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive).ok()?; Some(f) }
impl Sitzung {
    pub fn neu() -> Result<Self, String> {
        ablage::ordner(&wurzel())?; let ordner = wurzel().join(ablage::einmalig()); ablage::ordner(&ordner)?; let sperre = sperren(&ordner.join(SPERRE), true).ok_or(crate::texte::t("Sitzung lässt sich nicht sperren"))?; let (s, e) = mpsc::channel::<Vec<Eintrag>>(); let ziel = ordner.join(VERZEICHNIS);
        // Höchstens zehnmal in der Sekunde schreiben, immer den neusten Stand
        let faden = std::thread::spawn(move || { while let Ok(mut v) = e.recv() { while let Ok(n) = e.recv_timeout(Duration::from_millis(100)) { v = n } let _ = ablage::schreiben(&ziel, &serde_json::to_vec(&v).unwrap_or_default()); } }); Ok(Self { ordner, behalten: Arc::default(), sperre: Mutex::new(Some(sperre)), schreiber: Mutex::new(Some(s)), faden: Mutex::new(Some(faden)), nr: AtomicU64::new(1) })
    }
    fn pfad(&self, endung: &str) -> PathBuf { self.ordner.join(format!("{:05}.{endung}", self.nr.fetch_add(1, Ordering::Relaxed))) }
    fn datei(&self, art: Art_, d: &[u8]) -> Result<Arc<Datei>, String> { let pfad = self.pfad(match art { Art_::Png => "png", Art_::Jpeg => "jpg", Art_::Pdf => "pdf" }); ablage::schreiben(&pfad, d)?; Ok(Arc::new(Datei { pfad, art, behalten: self.behalten.clone() })) }
    fn seite(&self, datei: Arc<Datei>, guete: u8, verlustfrei: bool) -> Seite { Seite { nr: Seite::neue_nr(), datei, schritte: vec![], guete, verlustfrei, ursprung: None, trennblatt: false } }
    /// Bild so ablegen, dass nichts verloren geht, aber auch nichts verschwendet wird (ImageExportHelper)
    pub fn ablegen(&self, b: &Bild, guete: u8, verlustfrei: bool) -> Result<Seite, String> {
        let png = b.sw || b.inhalt() == Art::Sw || verlustfrei || b.art() == Art::Deckkraft || matches!(b.herkunft, Herkunft::Png | Herkunft::Bmp); let (art, d) = if png { (Art_::Png, b.png()?) } else { /* Über 65 535 Punkten Kantenlänge gibt es kein JPEG */ match b.jpeg(guete) { Err(_) => (Art_::Png, b.png()?), Ok(j) if b.herkunft == Herkunft::Jpeg => (Art_::Jpeg, j), Ok(j) => { let p = b.png()?; if p.len() <= j.len() { (Art_::Png, p) } else { (Art_::Jpeg, j) } } } }; Ok(self.seite(self.datei(art, &d)?, guete, verlustfrei))
    }
    pub fn blatt(&self, b: Blatt, guete: u8, verlustfrei: bool) -> Result<Seite, String> { let mut s = self.ablegen(&b.bild, guete, verlustfrei)?; s.schritte = b.schritte; s.trennblatt = b.trennblatt; Ok(s) }
    /// JPEG unverändert übernehmen
    pub fn jpeg(&self, d: &[u8]) -> Result<Seite, String> { Ok(self.seite(self.datei(Art_::Jpeg, d)?, 75, false)) }
    /// Einzelne PDF-Seite unverändert übernehmen
    pub fn pdf(&self, d: &[u8]) -> Result<Seite, String> { Ok(self.seite(self.datei(Art_::Pdf, d)?, 75, false)) }
    pub fn merken(&self, s: &[Seite]) { if let Some(w) = &*self.schreiber.lock().unwrap() { let _ = w.send(s.iter().map(|s| Eintrag { datei: s.datei.pfad.file_name().unwrap_or_default().to_string_lossy().into_owned(), schritte: s.schritte.clone(), guete: s.guete, verlustfrei: s.verlustfrei }).collect()); } }
    /// Am Ende: Seiten fürs nächste Mal behalten oder alles wegräumen
    pub fn schliessen(&self, behalten: bool) { self.behalten.store(true, Ordering::Relaxed); *self.schreiber.lock().unwrap() = None; if let Some(f) = self.faden.lock().unwrap().take() { let _ = f.join(); } if !behalten { let _ = std::fs::remove_dir_all(&self.ordner); } *self.sperre.lock().unwrap() = None; }
}
/// Seiten, die jünger sind als das Verzeichnis: Ein Stapel kommt erst am Schluss in die Liste. Ältere, die nicht darin stehen, hat jemand gelöscht
fn lose(ordner: &Path, da: Option<&[Eintrag]>) -> Vec<Eintrag> {
    let zeit = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok(); let seit = da.and_then(|_| zeit(&ordner.join(VERZEICHNIS))); let seite = |n: &str| n.split_once('.').is_some_and(|(a, b)| !a.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && matches!(b, "png" | "jpg" | "pdf"));
    let mut v: Vec<String> = std::fs::read_dir(ordner).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| seite(n) && !da.unwrap_or_default().iter().any(|d| d.datei == *n) && (seit.is_none() || zeit(&ordner.join(n)) > seit)).collect(); v.sort(); v.into_iter().map(|datei| Eintrag { datei, schritte: vec![], guete: guete(), verlustfrei: false }).collect()
}
/// Seiten eines früheren Laufs
pub struct Fund { ordner: PathBuf, _sperre: File, eintraege: Vec<Eintrag>, pub zahl: usize, pub zeit: SystemTime }
impl Fund {
    /// Neuste Sitzung, die nicht mehr läuft und Seiten hat; leere und eine Woche alte werden dabei weggeräumt
    pub fn suchen() -> Option<Self> {
        let mut l: Vec<_> = std::fs::read_dir(wurzel()).ok()?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); l.sort_by_key(|a| std::cmp::Reverse(a.0)); let mut fund = None;
        for (zeit, ordner) in l { let alt = zeit.elapsed().is_ok_and(|z| z > Duration::from_secs(7 * 86400)); let Some(sperre) = sperren(&ordner.join(SPERRE), false) else { if alt && !ordner.join(SPERRE).exists() { let _ = std::fs::remove_dir_all(&ordner); } continue }; let eintraege: Option<Vec<Eintrag>> = std::fs::read(ordner.join(VERZEICHNIS)).ok().and_then(|d| serde_json::from_slice(&d).ok()); let lose = lose(&ordner, eintraege.as_deref()); let e: Vec<Eintrag> = eintraege.into_iter().flatten().chain(lose).collect(); if !e.is_empty() { if fund.is_none() { fund = Some(Self { zahl: e.len(), ordner, _sperre: sperre, eintraege: e, zeit }) } } else { let hat = std::fs::read_dir(&ordner).into_iter().flatten().flatten().any(|e| !matches!(e.file_name().to_str(), Some(SPERRE | VERZEICHNIS))); if !hat || alt { let _ = std::fs::remove_dir_all(&ordner); } } } fund
    }
    pub fn wiederherstellen(self, s: &Sitzung) -> Vec<Seite> {
        let mut da: std::collections::HashMap<String, Arc<Datei>> = Default::default(); let v = self.eintraege.iter().filter_map(|e| { let d = match da.get(&e.datei) { Some(d) => d.clone(), None => { if e.datei.contains('/') { return None } let art = match e.datei.rsplit('.').next()? { "png" => Art_::Png, "jpg" => Art_::Jpeg, "pdf" => Art_::Pdf, _ => return None }; let pfad = s.pfad(e.datei.rsplit('.').next()?); std::fs::rename(self.ordner.join(&e.datei), &pfad).ok()?; let d = Arc::new(Datei { pfad, art, behalten: s.behalten.clone() }); da.insert(e.datei.clone(), d.clone()); d } }; Some(Seite { schritte: e.schritte.clone(), ..s.seite(d, e.guete, e.verlustfrei) }) }).collect();
        // Liess sich eine Seite nicht holen, bleibt sie, wo sie ist: lieber nochmals anbieten als verlieren
        if !self.eintraege.iter().any(|e| !e.datei.contains('/') && self.ordner.join(&e.datei).exists()) { self.loeschen() } v
    }
    pub fn loeschen(self) { let _ = std::fs::remove_dir_all(&self.ordner); }
}
/// Inhalt der Seitendatei
pub fn inhalt(s: &Seite) -> Result<Vec<u8>, String> { datei_lesen(&s.datei.pfad, MAX_DATEI) }
#[cfg(test)]
pub mod tests {
    use super::*; use crate::bild::tests::seite;
    #[test] fn sitzung_und_wiederherstellung() {
        let _e = SPERRE_.lock().unwrap(); let s = Sitzung::neu().unwrap(); let b = seite(300, 400).dpi(150., 150.); let mut a = s.ablegen(&b, 75, true).unwrap(); assert_eq!(a.datei.art, Art_::Png); assert_eq!(a.bild().unwrap().px, b.px); hinzu(&mut a, 90.); let j = s.jpeg(&b.jpeg(80).unwrap()).unwrap(); let c = a.kopie(); let weg = j.datei.pfad.clone(); s.merken(&[a.clone(), c, j.clone()]); std::thread::sleep(Duration::from_millis(250)); assert!(!Fund::suchen().is_some_and(|f| f.ordner == s.ordner), "laufende Sitzung ist gesperrt");
        let ordner = s.ordner.clone(); s.schliessen(true); assert!(weg.exists()); let f = (0..100).find_map(|_| Fund::suchen().or_else(|| { std::thread::sleep(Duration::from_millis(30)); None })).unwrap(); /* ein Kindprozess eines anderen Tests kann die Sperre noch einen Augenblick halten */ assert_eq!((f.zahl, &f.ordner), (3, &ordner)); let n = Sitzung::neu().unwrap(); let v = f.wiederherstellen(&n); assert_eq!(v.len(), 3); assert!(Arc::ptr_eq(&v[0].datei, &v[1].datei) && !ordner.exists()); assert_eq!(v[0].schritte, a.schritte); assert_eq!((v[0].bild().unwrap().b, v[2].datei.art), (400, Art_::Jpeg)); let p = v[0].datei.pfad.clone(); let mut v = v; v.remove(0); assert!(p.exists()); v.clear(); assert!(!p.exists()); let o = n.ordner.clone(); n.schliessen(false); assert!(!o.exists());
    }
    /// Ein Stapel stürzt mittendrin ab: mit leerer Liste, und mit Seiten von vorher, von denen eine gelöscht war
    #[test] fn stapel_nach_absturz() {
        let _e = SPERRE_.lock().unwrap(); let b = seite(60, 80).dpi(100., 100.); let holen = |o: &Path| { let f = (0..100).find_map(|_| Fund::suchen().filter(|f| f.ordner == o).or_else(|| { std::thread::sleep(Duration::from_millis(30)); None })).unwrap(); let n = Sitzung::neu().unwrap(); let zahl = f.zahl; let v = f.wiederherstellen(&n); assert_eq!(v.len(), zahl); assert!(!o.exists()); let h: Vec<usize> = v.iter().map(|s| s.bild().unwrap().b).collect(); drop(v); n.schliessen(false); h };
        let neu = |s: &Sitzung, breit: usize| s.ablegen(&Bild { b: breit, px: b.px[..breit * 80 * 3].to_vec(), ..b.clone() }, 75, true).unwrap();
        let s = Sitzung::neu().unwrap(); let v = [neu(&s, 50), neu(&s, 51)]; s.schliessen(true); drop(v); assert_eq!(holen(&s.ordner), [50, 51]);
        let s = Sitzung::neu().unwrap(); let v = [neu(&s, 40), neu(&s, 41)]; s.merken(&v[..1]); std::thread::sleep(Duration::from_millis(300)); let w = [neu(&s, 42), neu(&s, 43)]; s.schliessen(true); drop((v, w)); assert_eq!(holen(&s.ordner), [40, 42, 43]);
    }
    pub static SPERRE_: std::sync::Mutex<()> = std::sync::Mutex::new(()); fn hinzu(s: &mut Seite, w: f64) { crate::umwandlung::hinzu(&mut s.schritte, Schritt::Drehung(w)) }
}
