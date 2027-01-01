// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kontrast und Gamma eines Bildschirms: KWin kennt dafür keinen Regler, wendet aber die Kurve `vcgt` eines ICC-Profils an.
//! Das Profil beschreibt genau KWins eigene Annahme (BT.709, Gamma 2,2), damit nur die Kurve etwas ändert.
//! Neutral heisst: gar kein Profil, denn schon ein wirkungsloses kann den direkten Bildweg für Spiele kosten.
use std::path::{Path, PathBuf};

/// Beide in Hundertsteln, 100 = neutral. Gamma über 100 hellt dunkle Stellen auf, Kontrast über 100 trennt hell und dunkel stärker
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Farbe { pub kontrast: u16, pub gamma: u16 }
impl Default for Farbe { fn default() -> Self { Farbe { kontrast: 100, gamma: 100 } } }
pub const KONTRAST: (u16, u16) = (70, 150); pub const GAMMA: (u16, u16) = (70, 150); pub const SCHRITT: u16 = 5;
const STUFEN: u16 = 1024;

impl Farbe {
    pub fn neutral(self) -> bool { self == Farbe::default() }
    fn erlaubt(self) -> bool { let gut = |w: u16, (u, o): (u16, u16)| (u..=o).contains(&w) && w.is_multiple_of(SCHRITT); gut(self.kontrast, KONTRAST) && gut(self.gamma, GAMMA) }
    /// Die Werte stehen im Namen: So liest die Seite sie wieder aus, und gleiche Werte teilen sich eine Datei
    fn datei(self) -> String { format!("kontrast-{}-gamma-{}.icc", self.kontrast, self.gamma) }
    /// Schwarz bleibt Schwarz und Weiss bleibt Weiss, dazwischen steigt die Kurve immer: Das Bild kann nie verschwinden
    pub fn kurve(self, x: f64) -> f64 {
        let (k, g) = (self.kontrast as f64 / 100.0, self.gamma as f64 / 100.0); let x = x.clamp(0.0, 1.0);
        let s = if x < 0.5 { 0.5 * (2.0 * x).powf(k) } else { 1.0 - 0.5 * (2.0 * (1.0 - x)).powf(k) }; s.powf(1.0 / g)
    }
}
pub fn ordner() -> PathBuf { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| kern::heim_ordner().join(".local/share")).join("suissetux/farbprofile") }
/// `None`: fremdes Profil, daran rühren wir nicht. Fehlt unsere Datei, zeigt KWin das Bild neutral
pub fn aus_pfad(pfad: &str, ordner: &Path, da: impl Fn(&Path) -> bool) -> Option<Farbe> {
    if pfad.is_empty() { return Some(Farbe::default()) } let p = Path::new(pfad); if p.parent() != Some(ordner) { return None }
    let (k, g) = p.file_name()?.to_str()?.strip_prefix("kontrast-")?.strip_suffix(".icc")?.split_once("-gamma-")?; let f = Farbe { kontrast: k.parse().ok()?, gamma: g.parse().ok()? };
    if !f.erlaubt() || f.datei() != p.file_name()?.to_str()? { return None } Some(if da(p) { f } else { Farbe::default() })
}
/// Pfad für KWin; leer bei neutral. Legt das Profil an, falls es fehlt
pub fn ablegen(f: Farbe) -> std::io::Result<String> {
    if f.neutral() { return Ok(String::new()) } if !f.erlaubt() { return Err(std::io::Error::other("Wert ausserhalb der Grenzen")) }
    let o = ordner(); std::fs::create_dir_all(&o)?; let p = o.join(f.datei()); let soll = profil(f); if std::fs::read(&p).ok().as_ref() != Some(&soll) { let neu = o.join(format!(".{}.{}", f.datei(), std::process::id())); std::fs::write(&neu, &soll)?; std::fs::rename(&neu, &p)? }
    p.to_str().map(Into::into).ok_or_else(|| std::io::Error::other("Pfad"))
}

/// Datei des Benutzers zu den eigenen legen: Sonst wäre das Profil weg, sobald jemand den Download löscht. Nur Profile der Klasse Bildschirm
pub fn uebernehmen(von: &Path) -> std::io::Result<String> { uebernehmen_nach(von, &ordner().join("eigene")) }
fn uebernehmen_nach(von: &Path, ordner: &Path) -> std::io::Result<String> {
    use std::io::{Error, Read}; let mut d = vec![]; std::fs::File::open(von)?.take(GROESSTE + 1).read_to_end(&mut d)?; if !fuer_bildschirme(&d) { return Err(Error::other("kein Farbprofil für einen Bildschirm")) }
    let name: String = von.file_stem().and_then(|n| n.to_str()).unwrap_or("Farbprofil").chars().filter(|c| c.is_alphanumeric() || " -_()+".contains(*c)).take(80).collect(); let name = name.trim(); let name = if name.is_empty() { "Farbprofil" } else { name };
    std::fs::create_dir_all(ordner)?; let ziel = ordner.join(format!("{name}.icc")); let neu = ordner.join(format!(".neu.{}", std::process::id())); std::fs::write(&neu, &d)?; std::fs::rename(&neu, &ziel)?; ziel.to_str().map(Into::into).ok_or_else(|| Error::other("Pfad"))
}
const GROESSTE: u64 = 32 << 20;
/// Kopf nach ICC.1: Grösse, Klasse „mntr“, Farbraum RGB und die Kennung „acsp“
fn fuer_bildschirme(d: &[u8]) -> bool { d.len() >= 132 && d.len() as u64 <= GROESSTE && u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as usize <= d.len() && &d[12..16] == b"mntr" && &d[16..20] == b"RGB " && &d[36..40] == b"acsp" }

/// ICC-Profil, Fassung 4.3, Klasse Bildschirm
pub fn profil(f: Farbe) -> Vec<u8> {
    let fest = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes(); let zahlen = |art: &[u8; 4], v: &[f64]| { let mut t = art.to_vec(); t.extend([0; 4]); for x in v { t.extend(fest(*x)) } t };
    let text = |s: &str| { let u: Vec<u8> = s.encode_utf16().flat_map(u16::to_be_bytes).collect(); let mut t = b"mluc".to_vec(); t.extend([0; 4]); for z in [1u32, 12] { t.extend(z.to_be_bytes()) } t.extend(b"enUS"); t.extend((u.len() as u32).to_be_bytes()); t.extend(28u32.to_be_bytes()); t.extend(u); t };
    let mut gamma = b"para".to_vec(); gamma.extend([0; 8]); gamma.extend(fest(2.2));
    let mut vcgt = b"vcgt".to_vec(); vcgt.extend([0; 8]); for z in [3, STUFEN, 2] { vcgt.extend(z.to_be_bytes()) }
    for _ in 0..3 { for i in 0..STUFEN { vcgt.extend(((f.kurve(i as f64 / (STUFEN - 1) as f64) * 65535.0).round() as u16).to_be_bytes()) } }
    // BT.709 auf D50 umgerechnet (Bradford), wie im sRGB-Profil des ICC
    let teile: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"desc", text(&format!("SuisseTux {} {}", f.kontrast, f.gamma))), (b"cprt", text("Public Domain")), (b"wtpt", zahlen(b"XYZ ", &[0.9642, 1.0, 0.8249])),
        (b"chad", zahlen(b"sf32", &[1.0478112, 0.0228866, -0.0501270, 0.0295424, 0.9904844, -0.0170491, -0.0092345, 0.0150436, 0.7521316])),
        (b"rXYZ", zahlen(b"XYZ ", &[0.4360747, 0.2225045, 0.0139322])), (b"gXYZ", zahlen(b"XYZ ", &[0.3850649, 0.7168786, 0.0971045])), (b"bXYZ", zahlen(b"XYZ ", &[0.1430804, 0.0606169, 0.7141733])),
        (b"rTRC", gamma.clone()), (b"gTRC", gamma.clone()), (b"bTRC", gamma), (b"vcgt", vcgt)];
    let (mut tafel, mut daten) = ((teile.len() as u32).to_be_bytes().to_vec(), vec![]); let anfang = 128 + 4 + 12 * teile.len();
    for (n, mut t) in teile { tafel.extend(n); tafel.extend(((anfang + daten.len()) as u32).to_be_bytes()); tafel.extend((t.len() as u32).to_be_bytes()); t.resize(t.len().next_multiple_of(4), 0); daten.extend(t) }
    let mut k = vec![0u8; 128]; k[..4].copy_from_slice(&((anfang + daten.len()) as u32).to_be_bytes()); k[8..12].copy_from_slice(&[4, 0x30, 0, 0]); k[12..24].copy_from_slice(b"mntrRGB XYZ "); for (i, z) in [2026u16, 1, 1].iter().enumerate() { k[24 + 2 * i..26 + 2 * i].copy_from_slice(&z.to_be_bytes()) }
    k[36..40].copy_from_slice(b"acsp"); for (i, v) in [0.9642, 1.0, 0.8249].iter().enumerate() { k[68 + 4 * i..72 + 4 * i].copy_from_slice(&fest(*v)) } k.extend(tafel); k.extend(daten); k
}

#[cfg(test)]
mod tests {
    use super::*;
    fn alle() -> impl Iterator<Item = Farbe> { (KONTRAST.0..=KONTRAST.1).step_by(SCHRITT as usize).flat_map(|kontrast| (GAMMA.0..=GAMMA.1).step_by(SCHRITT as usize).map(move |gamma| Farbe { kontrast, gamma })) }
    #[test] fn eigenes_profil_uebernehmen() {
        let o = std::env::temp_dir().join(format!("profil-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let q = o.join("Monitor 5K; rm -rf.v2.icm"); let gut = profil(Farbe { kontrast: 120, gamma: 100 }); std::fs::write(&q, &gut).unwrap();
        let p = uebernehmen_nach(&q, &o.join("eigene")).unwrap(); assert!(p.ends_with("/eigene/Monitor 5K rm -rfv2.icc"), "{p}"); assert_eq!(std::fs::read(&p).unwrap(), gut); assert_eq!(aus_pfad(&p, &o, |_| true), None);
        let mut drucker = gut.clone(); drucker[12..16].copy_from_slice(b"prtr"); for d in [&b"<html>"[..], &drucker, &gut[..200], &[]] { std::fs::write(&q, d).unwrap(); assert!(uebernehmen_nach(&q, &o.join("eigene")).is_err()) } std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn bild_verschwindet_nie() { for f in alle() { assert_eq!((f.kurve(0.0), f.kurve(1.0)), (0.0, 1.0)); let v: Vec<f64> = (0..=255).map(|i| f.kurve(i as f64 / 255.0)).collect(); assert!(v.windows(2).all(|w| w[1] > w[0]), "{f:?}"); assert!(f.kurve(0.8) - f.kurve(0.2) > 0.3, "{f:?}") } let n = Farbe::default(); assert!((0..=100).all(|i| (n.kurve(i as f64 / 100.0) - i as f64 / 100.0).abs() < 1e-9)); }
    #[test] fn richtung() { let f = |kontrast, gamma| Farbe { kontrast, gamma }; assert!(f(100, 120).kurve(0.3) > 0.3 && f(100, 80).kurve(0.3) < 0.3); assert!(f(120, 100).kurve(0.3) < 0.3 && f(120, 100).kurve(0.7) > 0.7 && f(80, 100).kurve(0.3) > 0.3); }
    #[test] fn werte_im_namen() {
        let o = Path::new("/h/suissetux/farbprofile"); let lies = |p: &str| aus_pfad(p, o, |_| true); for f in alle().filter(|f| !f.neutral()) { assert_eq!(lies(o.join(f.datei()).to_str().unwrap()), Some(f)) }
        assert_eq!(lies(""), Some(Farbe::default())); for p in ["/usr/share/color/icc/x.icc", "/h/suissetux/farbprofile/x.icc", "/h/suissetux/farbprofile/kontrast-999-gamma-100.icc", "/h/suissetux/farbprofile/kontrast-0110-gamma-100.icc", "/h/suissetux/farbprofile/../kontrast-110-gamma-100.icc"] { assert_eq!(lies(p), None, "{p}") }
        assert_eq!(aus_pfad("/h/suissetux/farbprofile/kontrast-110-gamma-100.icc", o, |_| false), Some(Farbe::default()));
    }
    #[test] fn aufbau() {
        let p = profil(Farbe { kontrast: 120, gamma: 90 }); let z = |i: usize| u32::from_be_bytes(p[i..i + 4].try_into().unwrap()) as usize; assert_eq!((z(0), &p[36..40]), (p.len(), &b"acsp"[..]));
        for i in 0..z(128) { let e = 132 + 12 * i; assert!(z(e + 4).is_multiple_of(4) && z(e + 4) + z(e + 8) <= p.len()) }
    }
}
