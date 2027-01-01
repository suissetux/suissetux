// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kamera für das Benutzerbild, direkt über V4L2. Sie läuft nur, solange jemand zuhört: Endet die Seite mit dem Livebild, geht sie sofort aus.
//! Nichts davon wird gespeichert; das letzte Bild liegt im Arbeitsspeicher, bis es übernommen oder verworfen ist.
use crate::gesicht;
use iced::{futures::{StreamExt, channel::mpsc, stream::BoxStream}, widget::image::Handle};
use image::RgbImage;
use std::{ffi::CString, os::fd::{AsRawFd, FromRawFd, OwnedFd}, sync::Arc};

#[derive(Clone)]
pub enum Meldung { Bild { ganz: Arc<RgbImage>, spiegel: Handle }, Fehler(&'static str) }
impl std::fmt::Debug for Meldung { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(match self { Self::Bild { .. } => "Bild", Self::Fehler(e) => e }) } }
/// Kante des Livebilds in Punkten
const LIVE: u32 = 480;

// ------------------------------------------------------------------ Aufbau nach <linux/videodev2.h>, 64 Bit
#[repr(C)] struct Kann { treiber: [u8; 16], name: [u8; 32], bus: [u8; 32], fassung: u32, alle: u32, geraet: u32, rest: [u32; 3] }
#[repr(C)] struct Art { nr: u32, typ: u32, flags: u32, text: [u8; 32], format: u32, mbus: u32, rest: [u32; 3] }
#[repr(C, align(8))] struct Form { typ: u32, luft: u32, b: u32, h: u32, format: u32, feld: u32, zeile: u32, groesse: u32, rest: [u32; 44] }
#[repr(C)] struct Wunsch { menge: u32, typ: u32, speicher: u32, kann: u32, rest: u32 }
#[repr(C)] struct Puffer { nr: u32, typ: u32, voll: u32, flags: u32, feld: u32, luft: u32, zeit: [i64; 2], zeitcode: [u32; 4], folge: u32, speicher: u32, ort: u64, lang: u32, rest: [u32; 3] }
const fn nummer(richtung: u64, nr: u64, lang: usize) -> u64 { richtung << 30 | (lang as u64) << 16 | (b'V' as u64) << 8 | nr }
const QUERYCAP: u64 = nummer(2, 0, size_of::<Kann>()); const ENUM_FMT: u64 = nummer(3, 2, size_of::<Art>()); const S_FMT: u64 = nummer(3, 5, size_of::<Form>()); const REQBUFS: u64 = nummer(3, 8, size_of::<Wunsch>());
const QUERYBUF: u64 = nummer(3, 9, size_of::<Puffer>()); const QBUF: u64 = nummer(3, 15, size_of::<Puffer>()); const DQBUF: u64 = nummer(3, 17, size_of::<Puffer>()); const STREAMON: u64 = nummer(1, 18, 4); const STREAMOFF: u64 = nummer(1, 19, 4);
const AUFNAHME: u32 = 1; const MMAP: u32 = 1; const KAPUTT: u32 = 0x40;
const fn vier(c: &[u8; 4]) -> u32 { u32::from_le_bytes(*c) }
const YUYV: u32 = vier(b"YUYV"); const UYVY: u32 = vier(b"UYVY"); const NV12: u32 = vier(b"NV12"); const YU12: u32 = vier(b"YU12"); const RGB3: u32 = vier(b"RGB3"); const BGR3: u32 = vier(b"BGR3"); const MJPG: u32 = vier(b"MJPG"); const JPEG: u32 = vier(b"JPEG");
/// Was wir lesen können, das Liebste zuerst: MJPG liefert auch über USB 2 ein scharfes, flüssiges Bild
const FORMATE: [u32; 8] = [MJPG, JPEG, NV12, YUYV, UYVY, YU12, RGB3, BGR3];

fn ruf<T>(fd: &OwnedFd, was: u64, w: &mut T) -> std::io::Result<()> {
    loop { // Sicher: Jede Nummer trägt die Länge ihres Aufbaus, `w` ist genau so gross
        if unsafe { libc::ioctl(fd.as_raw_fd(), was as _, w as *mut T) } >= 0 { return Ok(()) } let e = std::io::Error::last_os_error(); if e.kind() != std::io::ErrorKind::Interrupted { return Err(e) } }
}
fn auf(p: &str) -> std::io::Result<OwnedFd> { let p = CString::new(p)?; let n = unsafe { libc::open(p.as_ptr(), libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC) }; if n < 0 { Err(std::io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(n) }) } }
fn format(fd: &OwnedFd) -> Option<u32> {
    let mut k: Kann = unsafe { std::mem::zeroed() }; ruf(fd, QUERYCAP, &mut k).ok()?; let kann = if k.alle & 0x8000_0000 != 0 { k.geraet } else { k.alle }; if kann & 1 == 0 || kann & 0x0400_0000 == 0 { return None }
    let mut v = vec![]; for nr in 0..64 { let mut a = Art { nr, typ: AUFNAHME, ..unsafe { std::mem::zeroed() } }; if ruf(fd, ENUM_FMT, &mut a).is_err() { break } v.push(a.format) } FORMATE.into_iter().find(|f| v.contains(f))
}
/// Angeschlossene Kameras (Gerät, Name). Öffnet sie nur kurz zum Fragen, sie bleiben dabei aus
pub fn geraete() -> Vec<(String, String)> {
    let mut v: Vec<(u32, String, String)> = std::fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; let nr = n.strip_prefix("video")?.parse().ok()?; let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default().trim().to_string(); let p = format!("/dev/{n}"); format(&auf(&p).ok()?).map(|_| (nr, p, name)) }).collect();
    v.sort(); v.into_iter().map(|x| (x.1, x.2)).collect()
}

struct Kamera { fd: OwnedFd, b: u32, h: u32, zeile: u32, format: u32, puffer: Vec<(*mut libc::c_void, usize)> }
impl Kamera {
    fn neu(p: &str) -> std::io::Result<Self> {
        let fd = auf(p)?; let format = format(&fd).ok_or_else(|| std::io::Error::other("kein lesbares Format"))?;
        let mut f = Form { typ: AUFNAHME, b: 1280, h: 720, format, feld: 1, ..unsafe { std::mem::zeroed() } }; ruf(&fd, S_FMT, &mut f)?;
        // Ohne MJPG schafft USB 2 so grosse Bilder nur ruckelnd
        if ![MJPG, JPEG].contains(&f.format) && f.b > 800 { let mut k = Form { typ: AUFNAHME, b: 640, h: 480, format, feld: 1, ..unsafe { std::mem::zeroed() } }; if ruf(&fd, S_FMT, &mut k).is_ok() { f = k } }
        if !FORMATE.contains(&f.format) || f.b < 32 || f.h < 32 || f.b > 8192 || f.h > 8192 { return Err(std::io::Error::other("Bildgrösse")) }
        let mut k = Kamera { fd, b: f.b, h: f.h, zeile: f.zeile, format: f.format, puffer: vec![] }; let mut w = Wunsch { menge: 4, typ: AUFNAHME, speicher: MMAP, kann: 0, rest: 0 }; ruf(&k.fd, REQBUFS, &mut w)?;
        for nr in 0..w.menge { let mut p = Self::leer(nr); ruf(&k.fd, QUERYBUF, &mut p)?; let a = unsafe { libc::mmap(std::ptr::null_mut(), p.lang as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, k.fd.as_raw_fd(), (p.ort & 0xffff_ffff) as libc::off_t) }; if a == libc::MAP_FAILED { return Err(std::io::Error::last_os_error()) } k.puffer.push((a, p.lang as usize)); ruf(&k.fd, QBUF, &mut p)? }
        ruf(&k.fd, STREAMON, &mut { AUFNAHME as i32 })?; Ok(k)
    }
    fn leer(nr: u32) -> Puffer { Puffer { nr, typ: AUFNAHME, speicher: MMAP, ..unsafe { std::mem::zeroed() } } }
    /// Nächstes Bild; `None`: noch keines da oder unvollständig
    fn bild(&self) -> std::io::Result<Option<RgbImage>> {
        let mut w = libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 }; if unsafe { libc::poll(&mut w, 1, 150) } <= 0 { return Ok(None) }
        let mut p = Self::leer(0); if let Err(e) = ruf(&self.fd, DQBUF, &mut p) { return if e.kind() == std::io::ErrorKind::WouldBlock { Ok(None) } else { Err(e) } }
        let Some((a, lang)) = self.puffer.get(p.nr as usize) else { return Ok(None) }; // Sicher: Bis zum nächsten QBUF gehört der Puffer uns
        let d = unsafe { std::slice::from_raw_parts(*a as *const u8, (p.voll as usize).min(*lang)) }; let b = if p.flags & KAPUTT != 0 { None } else { lesen(d, self.b, self.h, self.zeile as usize, self.format) }; ruf(&self.fd, QBUF, &mut p)?; Ok(b)
    }
}
impl Drop for Kamera { fn drop(&mut self) { let _ = ruf(&self.fd, STREAMOFF, &mut { AUFNAHME as i32 }); for (a, l) in &self.puffer { unsafe { libc::munmap(*a, *l); } } } }

/// Rohes Bild in RGB. Zu kurze Daten ergeben kein Bild
fn lesen(d: &[u8], b: u32, h: u32, zeile: usize, format: u32) -> Option<RgbImage> {
    if [MJPG, JPEG].contains(&format) { return image::load_from_memory_with_format(d, image::ImageFormat::Jpeg).ok().map(|b| b.into_rgb8()).filter(|b| b.width() >= 32 && b.height() >= 32) }
    let (bb, hh) = (b as usize, h as usize); let mut aus = Vec::with_capacity(bb * hh * 3);
    // Farben nach BT.601, wie sie Webcams liefern
    let farbe = |y: u8, u: u8, v: u8| -> [u8; 3] { let (y, u, v) = ((y as i32 - 16) * 298, u as i32 - 128, v as i32 - 128); [(y + 409 * v + 128) >> 8, (y - 100 * u - 208 * v + 128) >> 8, (y + 516 * u + 128) >> 8].map(|x| x.clamp(0, 255) as u8) };
    match format {
        YUYV | UYVY => { let z = zeile.max(bb * 2); let (y0, c0) = if format == YUYV { (0, 1) } else { (1, 0) }; for r in 0..hh { let r = d.get(r * z..r * z + bb / 2 * 4)?; for p in r.chunks_exact(4) { aus.extend(farbe(p[y0], p[c0], p[c0 + 2])); aus.extend(farbe(p[y0 + 2], p[c0], p[c0 + 2])) } if bb % 2 == 1 { let n = aus.len(); aus.extend_from_within(n - 3..) } } }
        NV12 | YU12 => { let z = zeile.max(bb); let ab = z * hh; let halb = z / 2; for r in 0..hh { let y = d.get(r * z..r * z + bb)?; for (x, y) in y.iter().enumerate() { let (u, v) = if format == NV12 { let c = ab + r / 2 * z + x / 2 * 2; (*d.get(c)?, *d.get(c + 1)?) } else { let c = r / 2 * halb + x / 2; (*d.get(ab + c)?, *d.get(ab + halb * hh.div_ceil(2) + c)?) }; aus.extend(farbe(*y, u, v)) } } }
        RGB3 | BGR3 => { let z = zeile.max(bb * 3); for r in 0..hh { let r = d.get(r * z..r * z + bb * 3)?; if format == RGB3 { aus.extend_from_slice(r) } else { for p in r.chunks_exact(3) { aus.extend([p[2], p[1], p[0]]) } } } }
        _ => return None,
    } RgbImage::from_raw(b, h, aus)
}
fn lauf(p: &str, mut tx: mpsc::Sender<Meldung>) {
    let k = match Kamera::neu(p) { Ok(k) => k, Err(e) => { eprintln!("{p}: {e}"); let _ = tx.try_send(Meldung::Fehler(match e.raw_os_error() { Some(libc::EBUSY) => "Die Kamera wird gerade von einem anderen Programm benutzt", _ => "Die Kamera liess sich nicht einschalten" })); return } };
    let mut leer = 0;
    while !tx.is_closed() {
        match k.bild() {
            // Kommt das Fenster nicht nach, fällt ein Bild weg, statt sich zu stauen. Die Vorschau ist gespiegelt wie im Badezimmer
            Ok(Some(b)) => { leer = 0; let spiegel = gesicht::rund(&image::imageops::flip_horizontal(&b), LIVE); let _ = tx.try_send(Meldung::Bild { ganz: Arc::new(b), spiegel }); }
            Ok(None) => { leer += 1; if leer > 60 { let _ = tx.try_send(Meldung::Fehler("Die Kamera liefert kein Bild")); return } }
            Err(e) => { eprintln!("{p}: {e}"); let _ = tx.try_send(Meldung::Fehler("Die Kamera antwortet nicht mehr")); return }
        }
    }
}
/// Livebild, solange der Empfänger lebt
pub fn live(p: &String) -> BoxStream<'static, Meldung> { let (tx, rx) = mpsc::channel(1); let p = p.clone(); std::thread::spawn(move || lauf(&p, tx)); rx.boxed() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn aufbau_wie_im_kernel() { assert_eq!((size_of::<Kann>(), size_of::<Art>(), size_of::<Form>(), size_of::<Wunsch>(), size_of::<Puffer>()), (104, 64, 208, 20, 88)); assert_eq!((QUERYCAP, ENUM_FMT, S_FMT, REQBUFS, QUERYBUF, QBUF, DQBUF, STREAMON, STREAMOFF), (0x8068_5600, 0xc040_5602, 0xc0d0_5605, 0xc014_5608, 0xc058_5609, 0xc058_560f, 0xc058_5611, 0x4004_5612, 0x4004_5613)); }
    #[test] fn formate() {
        // Rot in jedem Format: Y 82, U 90, V 240
        let rot = |b: Option<RgbImage>| { let b = b.unwrap(); assert_eq!((b.width(), b.height()), (4, 2)); for p in b.pixels() { assert!(p.0[0] > 245 && p.0[1] < 10 && p.0[2] < 10, "{p:?}") } };
        let mut yuyv = vec![]; for _ in 0..2 { for _ in 0..2 { yuyv.extend([82, 90, 82, 240]) } yuyv.extend([0; 4]) } rot(lesen(&yuyv, 4, 2, 12, YUYV)); let uyvy: Vec<u8> = [90, 82, 240, 82].repeat(4); rot(lesen(&uyvy, 4, 2, 8, UYVY));
        let nv: Vec<u8> = [vec![82; 8], vec![90, 240, 90, 240]].concat(); rot(lesen(&nv, 4, 2, 4, NV12)); let yu: Vec<u8> = [vec![82; 8], vec![90; 2], vec![240; 2]].concat(); rot(lesen(&yu, 4, 2, 4, YU12)); rot(lesen(&[255, 0, 0].repeat(8), 4, 2, 12, RGB3)); rot(lesen(&[0, 0, 255].repeat(8), 4, 2, 12, BGR3));
        for (f, l) in [(YUYV, 15), (NV12, 11), (YU12, 11), (RGB3, 23), (MJPG, 9), (0, 99)] { assert!(lesen(&vec![1; l], 4, 2, 0, f).is_none()) }
    }
}
