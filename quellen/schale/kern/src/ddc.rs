// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Der Monitor selbst, direkt über das Bildschirmkabel (DDC/CI): Helligkeit, Kontrast, Schärfe. Nur Anschlüsse von Grafikkarten werden
//! angefasst, nie der Bus der Hauptplatine. Wie `ddcutil` sperrt jeder Zugriff den Bus mit `flock`, damit sich Programme nicht ins Wort fallen.
use rustix::{fs::{FlockOperation, flock}, io::Errno, ioctl::{self, Ioctl, IoctlOutput, Opcode}};
use std::{fs::File, io, path::{Path, PathBuf}, time::{Duration, Instant}};

pub const HELLIGKEIT: u8 = 0x10; pub const KONTRAST: u8 = 0x12; pub const SCHAERFE: u8 = 0x87;
const MONITOR: u16 = 0x37; const ANGABEN: u16 = 0x50; const LESEN: u16 = 1;

/// `struct i2c_msg` und `struct i2c_rdwr_ioctl_data` aus <linux/i2c.h>, <linux/i2c-dev.h>
#[repr(C)] struct Nachricht { ziel: u16, art: u16, laenge: u16, daten: *mut u8 }
#[repr(C)] struct Paket { nachrichten: *mut Nachricht, zahl: u32 }
struct Uebertragen<'a> { paket: Paket, _daten: std::marker::PhantomData<&'a mut [u8]> }
// SAFETY: I2C_RDWR (0x0707) erwartet genau `Paket`; Nachrichten und Daten leben, bis der Aufruf zurück ist (`uebertragen`)
unsafe impl Ioctl for Uebertragen<'_> {
    type Output = i32; const IS_MUTATING: bool = true;
    fn opcode(&self) -> Opcode { 0x0707 }
    fn as_ptr(&mut self) -> *mut core::ffi::c_void { (&raw mut self.paket).cast() }
    unsafe fn output_from_ptr(n: IoctlOutput, _: *mut core::ffi::c_void) -> rustix::io::Result<i32> { Ok(n) }
}
fn uebertragen(d: &File, teile: &mut [(u16, u16, &mut [u8])]) -> io::Result<()> {
    let mut n: Vec<Nachricht> = teile.iter_mut().map(|(ziel, art, t)| Nachricht { ziel: *ziel, art: *art, laenge: t.len() as u16, daten: t.as_mut_ptr() }).collect(); let zahl = n.len() as u32;
    // SAFETY: siehe oben; `n` und `teile` bleiben bis nach dem Aufruf bestehen, die Längen stimmen
    let r = unsafe { ioctl::ioctl(d, Uebertragen { paket: Paket { nachrichten: n.as_mut_ptr(), zahl }, _daten: std::marker::PhantomData }) }?; if r as u32 == zahl { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}

fn xor(anfang: u8, b: &[u8]) -> u8 { b.iter().fold(anfang, |a, b| a ^ b) }
fn frage(merkmal: u8) -> [u8; 5] { let mut b = [0x51, 0x82, 0x01, merkmal, 0]; b[4] = xor(0x6e, &b[..4]); b }
fn befehl(merkmal: u8, w: u16) -> [u8; 7] { let mut b = [0x51, 0x84, 0x03, merkmal, (w >> 8) as u8, w as u8, 0]; b[6] = xor(0x6e, &b[..6]); b }
#[derive(Debug, PartialEq)] enum Antwort { Wert(u16, u16), KenntEsNicht, Unklar }
fn antwort(b: &[u8; 11], merkmal: u8) -> Antwort {
    if b[0] != 0x6e || b[1] != 0x88 || b[2] != 0x02 || b[4] != merkmal || xor(0x50, &b[..10]) != b[10] { return Antwort::Unklar }
    if b[3] != 0 { return Antwort::KenntEsNicht } let z = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]); let (max, mut jetzt) = (z(6), z(8));
    // Bis 255 Stufen zählt nur das untere Byte; im oberen schicken manche Monitore Unsinn mit (`ddcutil` vergleicht auch nur dieses)
    if max < 256 { jetzt &= 0xff } if max == 0 || jetzt > max { Antwort::KenntEsNicht } else { Antwort::Wert(jetzt, max) }
}

/// Gehört der Bus zu einer Grafikkarte (PCI-Klasse 03)? Am Bus der Hauptplatine hängen Speicher und Sensoren
fn grafikbus(sys: &Path) -> bool {
    if std::fs::read_to_string(sys.join("name")).is_ok_and(|n| n.contains("SMBus")) { return false }
    sys.canonicalize().is_ok_and(|p| p.ancestors().any(|o| std::fs::read_to_string(o.join("class")).is_ok_and(|k| k.trim().starts_with("0x03"))))
}
fn busse() -> Vec<(PathBuf, PathBuf)> {
    let mut v: Vec<(PathBuf, PathBuf)> = std::fs::read_dir("/sys/bus/i2c/devices").into_iter().flatten().flatten().filter(|o| o.file_name().to_string_lossy().strip_prefix("i2c-").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))).map(|o| (o.path(), Path::new("/dev").join(o.file_name()))).filter(|(s, _)| grafikbus(s)).collect(); v.sort(); v
}
/// Angaben des Monitors (EDID), wie der Kern sie zum Anschluss kennt
pub fn edid(anschluss: &str) -> Option<Vec<u8>> { ordner(anschluss).and_then(|o| std::fs::read(o.join("edid")).ok()).filter(|e| e.len() >= 128) }
fn ordner(anschluss: &str) -> Option<PathBuf> { std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().find(|o| o.file_name().to_string_lossy().split_once('-').is_some_and(|(_, n)| n == anschluss)).map(|o| o.path()) }

pub struct Monitor { datei: File }
impl Monitor {
    /// Sucht den Bus, an dem genau dieser Monitor hängt. Zwei ohne Unterschied in den Angaben: lieber keiner als der falsche
    pub fn finden(anschluss: &str) -> Option<Self> {
        let soll = edid(anschluss)?; let am_anschluss = ordner(anschluss).and_then(|o| o.join("ddc").canonicalize().ok()).and_then(|p| Some(Path::new("/dev").join(p.file_name()?)));
        let mut v: Vec<(bool, Self)> = busse().into_iter().filter_map(|(_, d)| { let m = Self { datei: File::options().read(true).write(true).open(&d).ok()? }; m.angaben().is_some_and(|e| e[..] == soll[..128]).then(|| (Some(&d) == am_anschluss.as_ref(), m)) }).collect();
        if let Some(i) = v.iter().position(|(genau, _)| *genau) { return Some(v.swap_remove(i).1) } if v.len() == 1 { v.pop().map(|(_, m)| m) } else { None }
    }
    fn angaben(&self) -> Option<[u8; 128]> { let _s = self.sperre().ok()?; let mut e = [0u8; 128]; uebertragen(&self.datei, &mut [(ANGABEN, 0, &mut [0]), (ANGABEN, LESEN, &mut e)]).ok()?; Some(e) }
    fn sperre(&self) -> io::Result<Sperre<'_>> {
        let bis = Instant::now() + Duration::from_millis(4000);
        loop { match flock(&self.datei, FlockOperation::NonBlockingLockExclusive) { Ok(()) => return Ok(Sperre(&self.datei)), Err(Errno::WOULDBLOCK | Errno::INTR) if Instant::now() < bis => std::thread::sleep(Duration::from_millis(20)), Err(e) => return Err(e.into()) } }
    }
    /// (Wert, Höchstwert); `None`, wenn der Monitor das Merkmal nicht kennt oder nicht antwortet. Dauert rund 60 ms
    pub fn lesen(&self, merkmal: u8) -> Option<(u16, u16)> {
        let _s = self.sperre().ok()?;
        for i in 0..4 { match self.einmal(merkmal, 45 + 25 * i).0 { Antwort::Wert(w, m) => { pause(20); return Some((w, m)) } Antwort::KenntEsNicht => { pause(20); return None } Antwort::Unklar => pause(50) } }
        None
    }
    /// Eine Frage, eine Antwort, dazu die Bytes für das Protokoll. Der Bus muss gesperrt sein
    fn einmal(&self, merkmal: u8, warten: u64) -> (Antwort, [u8; 11]) {
        let mut b = [0u8; 11]; if uebertragen(&self.datei, &mut [(MONITOR, 0, &mut frage(merkmal))]).is_err() { return (Antwort::Unklar, b) }
        pause(warten); if uebertragen(&self.datei, &mut [(MONITOR, LESEN, &mut b)]).is_err() { return (Antwort::Unklar, b) } (antwort(&b, merkmal), b)
    }
    /// Schickt den Wert; die 50 ms danach verlangt die Norm
    pub fn setzen(&self, merkmal: u8, w: u16) -> io::Result<()> { let _s = self.sperre()?; let mut r = Ok(()); for _ in 0..3 { r = uebertragen(&self.datei, &mut [(MONITOR, 0, &mut befehl(merkmal, w))]); pause(50); if r.is_ok() { break } } r }
    /// Setzt und wartet, bis der Monitor den Wert auch meldet. Manche brauchen dafür eine Sekunde, überhören nach einer Pause den ersten Befehl oder
    /// runden. Zurück kommt der Wert, der danach wirklich gilt. Solange gilt die Sperre: Sonst läse ein zweiter Regler dazwischen
    pub fn setzen_und_pruefen(&self, merkmal: u8, w: u16) -> io::Result<u16> {
        let _s = self.sperre()?; let mut frist = 50;
        abwarten(w, || { let r = self.einmal(merkmal, frist); if r.0 == Antwort::Unklar { frist = (frist + 40).min(210) } r }, || uebertragen(&self.datei, &mut [(MONITOR, 0, &mut befehl(merkmal, w))]), pause).map_err(|(jetzt, b)| {
            let roh = b.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "); io::Error::other(match jetzt { Some(j) => format!("Merkmal {merkmal:02x}: {w} verlangt, der Monitor bleibt bei {j} ({roh})"), None => format!("Merkmal {merkmal:02x}: {w} verlangt, keine brauchbare Antwort ({roh})") })
        })
    }
}
/// Nach jedem Schreiben in Ruhe nachsehen (Pausen in ms), dann noch einmal schreiben: zusammen höchstens rund 3 s, meist 0,2 s
const NACHSEHEN: [&[u64]; 3] = [&[50, 60, 120, 200], &[50, 150, 300], &[50, 300, 600, 600]];
type Lesung = (Antwort, [u8; 11]);
/// Ablauf von `setzen_und_pruefen` ohne Kabel, damit er sich prüfen lässt. Fehler: (zuletzt gemeldeter Wert, letzte Bytes)
fn abwarten(w: u16, mut lesen: impl FnMut() -> Lesung, mut schreiben: impl FnMut() -> io::Result<()>, warten: impl Fn(u64)) -> Result<u16, (Option<u16>, [u8; 11])> {
    // Die Frage vorher weckt den Monitor und zeigt, wovon er sich wegbewegen muss
    let mut roh = [0u8; 11]; let mut wert = || { let (a, b) = lesen(); roh = b; if let Antwort::Wert(j, _) = a { Some(j) } else { None } };
    let vorher = wert().or_else(|| { warten(60); wert() }); warten(20); let mut zuletzt = vorher;
    for pausen in NACHSEHEN {
        if schreiben().is_err() { warten(80); continue }
        for p in pausen { warten(*p); if let Some(j) = wert() { zuletzt = Some(j); if j == w { warten(20); return Ok(j) } } }
        // Bewegt, aber anders als verlangt: Der Monitor kennt nur gröbere Stufen
        if let (Some(v), Some(j)) = (vorher, zuletzt) && j != v && j.abs_diff(w) <= v.abs_diff(w) { return Ok(j) }
    }
    Err((zuletzt, roh))
}
struct Sperre<'a>(&'a File);
impl Drop for Sperre<'_> { fn drop(&mut self) { let _ = flock(self.0, FlockOperation::Unlock); } }
fn pause(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }

#[cfg(test)]
mod tests { use super::*;
    /// Beispiele aus der Norm (VESA DDC/CI 1.1, Abschnitte 4.3 und 4.4)
    #[test] fn pakete() { assert_eq!(frage(0x10), [0x51, 0x82, 0x01, 0x10, 0xac]); let b = befehl(0x10, 0x0132); assert_eq!(b[..6], [0x51, 0x84, 0x03, 0x10, 0x01, 0x32]); assert_eq!(xor(0x6e, &b), 0); }
    #[test] fn antworten() {
        let bau = |f: &dyn Fn(&mut [u8; 11])| { let mut b = [0x6e, 0x88, 0x02, 0, 0x10, 0, 0, 100, 0, 70, 0]; f(&mut b); b[10] = xor(0x50, &b[..10]); b };
        assert_eq!(antwort(&bau(&|_| ()), 0x10), Antwort::Wert(70, 100)); assert_eq!(antwort(&bau(&|b| b[3] = 1), 0x10), Antwort::KenntEsNicht); assert_eq!(antwort(&bau(&|b| b[7] = 0), 0x10), Antwort::KenntEsNicht); assert_eq!(antwort(&bau(&|b| b[9] = 120), 0x10), Antwort::KenntEsNicht); assert_eq!(antwort(&bau(&|b| b[8] = 1), 0x10), Antwort::Wert(70, 100)); assert_eq!(antwort(&bau(&|b| { b[6] = 2; b[8] = 1 }), 0x10), Antwort::Wert(0x146, 0x264));
        // Falsches Merkmal, leere Antwort („noch beschäftigt“) und gestörte Übertragung
        assert_eq!(antwort(&bau(&|_| ()), 0x12), Antwort::Unklar); assert_eq!(antwort(&[0x6e, 0x80, 0xbe, 0, 0, 0, 0, 0, 0, 0, 0], 0x10), Antwort::Unklar); let mut k = bau(&|_| ()); k[9] ^= 1; assert_eq!(antwort(&k, 0x10), Antwort::Unklar); assert_eq!(antwort(&[0xff; 11], 0x10), Antwort::Unklar);
    }
    /// Monitor im Kleinen: übernimmt erst nach `traege` ms, überhört die ersten `taub` Befehle, schweigt `still` ms nach jedem Befehl, rundet auf `stufe`
    struct Klein { uhr: u64, wert: u16, neu: Option<(u64, u16)>, taub: u32, traege: u64, still: u64, stufe: u16, ruhe: u64, starr: bool }
    impl Klein { fn neu() -> Self { Self { uhr: 0, wert: 70, neu: None, taub: 0, traege: 0, still: 0, stufe: 1, ruhe: 0, starr: false } } }
    fn probe(k: Klein, w: u16) -> (Result<u16, Option<u16>>, u64) {
        let k = std::cell::RefCell::new(k);
        let r = abwarten(w, || { let mut k = k.borrow_mut(); k.uhr += 50; if let Some((t, n)) = k.neu && k.uhr >= t { k.wert = n; k.neu = None } if k.uhr < k.ruhe { return (Antwort::Unklar, [0; 11]) } (Antwort::Wert(k.wert, 100), [1; 11]) },
            || { let mut k = k.borrow_mut(); if k.taub > 0 { k.taub -= 1 } else if !k.starr { k.neu = Some((k.uhr + k.traege, w / k.stufe * k.stufe)); k.ruhe = k.uhr + k.still } Ok(()) }, |ms| k.borrow_mut().uhr += ms);
        (r.map_err(|e| e.0), k.into_inner().uhr)
    }
    #[test] fn traege_monitore() {
        let (r, t) = probe(Klein::neu(), 60); assert_eq!(r, Ok(60)); assert!(t < 260, "{t}");
        for (k, soll) in [(Klein { traege: 400, ..Klein::neu() }, Ok(60)), (Klein { traege: 1200, ..Klein::neu() }, Ok(60)), (Klein { taub: 1, ..Klein::neu() }, Ok(60)), (Klein { taub: 2, traege: 300, ..Klein::neu() }, Ok(60)), (Klein { still: 500, ..Klein::neu() }, Ok(60)), (Klein { starr: true, ..Klein::neu() }, Err(Some(70))), (Klein { still: 100_000, ..Klein::neu() }, Err(Some(70)))] { let (r, t) = probe(k, 60); assert_eq!(r, soll); assert!(t < 3500, "{t}") }
        // Gröbere Stufen: Es gilt, was der Monitor daraus macht; der alte Wert zählt nie als Erfolg
        assert_eq!(probe(Klein { stufe: 25, ..Klein::neu() }, 60).0, Ok(50)); assert_eq!(probe(Klein { wert: 60, starr: true, ..Klein::neu() }, 60).0, Ok(60));
    }
    #[test] fn aufbau_wie_im_kern() { assert_eq!((size_of::<Nachricht>(), size_of::<Paket>()), (16, 16)); }
    #[test] fn nur_grafikkarten() {
        let t = std::env::temp_dir().join(format!("ddc-{}", std::process::id())); for (n, klasse, name) in [("gpu", "0x030000", "NVIDIA i2c adapter 1"), ("brett", "0x0c0500", "SMBus PIIX4"), ("gpusm", "0x030000", "Radeon SMBus")] { let o = t.join(n).join("i2c-1"); std::fs::create_dir_all(&o).unwrap(); std::fs::write(t.join(n).join("class"), klasse).unwrap(); std::fs::write(o.join("name"), name).unwrap() }
        let r = ["gpu", "brett", "gpusm"].map(|n| grafikbus(&t.join(n).join("i2c-1"))); std::fs::remove_dir_all(&t).unwrap(); assert_eq!(r, [true, false, false]);
    }
}
