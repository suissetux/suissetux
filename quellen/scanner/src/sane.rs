// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! SANE-Scanner über libsane.so.1. Treiber stürzen gern ab oder hängen, darum läuft SANE wie im Original in einem eigenen
//! Prozess (`suiscanner --sane-arbeiter`), der über Ein- und Ausgabe mit dem Programm spricht.
//! Nachgebildet nach NAPS2.Sdk/Scan/Internal/Sane.
use crate::{ablage, bild::Bild, profil::*, sane_woerter as w}; use serde::{Deserialize, Serialize}; use std::{collections::BTreeMap, ffi::{c_char, c_int, c_void, CStr, CString}, io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};

// ---- Schnittstelle von libsane ----
type Griff = *mut c_void; type St = c_int;
#[repr(C)] struct CGeraet { name: *const c_char, hersteller: *const c_char, modell: *const c_char, art: *const c_char }
#[repr(C)] struct COption { name: *const c_char, titel: *const c_char, text: *const c_char, art: c_int, einheit: c_int, groesse: c_int, kann: c_int, grenze: c_int, werte: *const c_void }
#[repr(C)] #[derive(Default)] struct CForm { art: c_int, letzte: c_int, byte_zeile: c_int, punkte: c_int, zeilen: c_int, tiefe: c_int }
struct Lib { _l: libloading::Library, geraete: unsafe extern "C" fn(*mut *const *const CGeraet, c_int) -> St, oeffnen: unsafe extern "C" fn(*const c_char, *mut Griff) -> St, schliessen: unsafe extern "C" fn(Griff), option: unsafe extern "C" fn(Griff, c_int) -> *const COption, regeln: unsafe extern "C" fn(Griff, c_int, c_int, *mut c_void, *mut c_int) -> St, form: unsafe extern "C" fn(Griff, *mut CForm) -> St, start: unsafe extern "C" fn(Griff) -> St, lesen: unsafe extern "C" fn(Griff, *mut u8, c_int, *mut c_int) -> St, ab: unsafe extern "C" fn(Griff), ende: unsafe extern "C" fn() }
const EOF: St = 5; const KEIN_PAPIER: St = 7; /** keiner von SANE */ const ZU_GROSS: St = -1;
fn fehler(s: St) -> Fehler { match s { 3 => Fehler::Beschaeftigt, 4 => Fehler::Offline, 6 => Fehler::Papierstau, KEIN_PAPIER => Fehler::EinzugLeer, 8 => Fehler::DeckelOffen, 9 => Fehler::Verbindung, ZU_GROSS => Fehler::Anders(crate::texte::t("Das Bild wird zu gross. Wählen Sie eine kleinere Auflösung oder Fläche.").into()), s => Fehler::Anders(format!("SANE: {}", ["Good", "Unsupported", "Cancelled", "Device busy", "Invalid", "EOF", "Jammed", "No documents", "Cover open", "I/O error", "Out of memory", "Access denied"].get(s as usize).unwrap_or(&"?"))) } }
fn pruefe(s: St) -> Result<(), St> { if s == 0 { Ok(()) } else { Err(s) } }
unsafe fn text(p: *const c_char) -> String { if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() } }

impl Lib {
    fn laden() -> Result<Arc<Self>, Fehler> {
        // Sicher, solange die Bibliothek die dokumentierte SANE-1-Schnittstelle hat; die Zeiger leben so lange wie `_l`
        unsafe {
            let l = libloading::Library::new("libsane.so.1").map_err(|_| Fehler::Treiber)?; macro_rules! f { ($n:literal) => { *l.get($n).map_err(|_| Fehler::Treiber)? } }
            let start: unsafe extern "C" fn(*mut c_int, *const c_void) -> St = f!(b"sane_init\0"); let mut v = 0; pruefe(start(&mut v, std::ptr::null())).map_err(fehler)?;
            Ok(Arc::new(Self { geraete: f!(b"sane_get_devices\0"), oeffnen: f!(b"sane_open\0"), schliessen: f!(b"sane_close\0"), option: f!(b"sane_get_option_descriptor\0"), regeln: f!(b"sane_control_option\0"), form: f!(b"sane_get_parameters\0"), start: f!(b"sane_start\0"), lesen: f!(b"sane_read\0"), ab: f!(b"sane_cancel\0"), ende: f!(b"sane_exit\0"), _l: l }))
        }
    }
    fn liste(&self) -> Result<Vec<[String; 4]>, Fehler> { unsafe { let mut p = std::ptr::null(); pruefe((self.geraete)(&mut p, 0)).map_err(fehler)?; let mut v = vec![]; if p.is_null() { return Ok(v) } while !(*p).is_null() { let g = &**p; v.push([text(g.name), text(g.hersteller), text(g.modell), text(g.art)]); p = p.add(1) } Ok(v) } }
    fn oeffnen(self: &Arc<Self>, name: &str) -> Result<Offen, Fehler> { let n = CString::new(name).map_err(|_| Fehler::Offline)?; let mut g = std::ptr::null_mut(); unsafe { pruefe((self.oeffnen)(n.as_ptr(), &mut g)).map_err(fehler)? } let mut o = Offen { l: self.clone(), g, o: vec![], beendet: Arc::new(AtomicBool::new(false)) }; o.nachladen(); Ok(o) }
}

impl Lib {
    /// Gerät öffnen. Viele Kennungen ändern sich beim Einstecken oder bei jeder Suche (`epsonds:libusb:001:004`, `airscan:e0:…`), dann wird dasselbe Gerät unter der neuen gesucht. Direkt nach einem anderen Zugriff ist es oft noch kurz belegt
    fn finden(self: &Arc<Self>, id: &str, name: &str, ab: &AtomicBool) -> Result<(Offen, Option<[String; 4]>), Fehler> {
        let start = Instant::now(); let warten = |id: &str| loop { match self.oeffnen(id) { Err(Fehler::Beschaeftigt) if start.elapsed() < Duration::from_secs(8) && !ab.load(Ordering::Relaxed) => std::thread::sleep(Duration::from_millis(500)), r => return r } };
        match warten(id) { Err(f @ (Fehler::Offline | Fehler::Verbindung)) => { let v = self.liste().unwrap_or_default(); let Some(g) = wiederfinden(&v, id, name) else { return Err(f) }; crate::protokoll::schritt(&format!("SANE {id} heisst jetzt {}", g[0])); Ok((warten(&g[0])?, Some(g.clone()))) } r => Ok((r?, None)) }
    }
}
/// Dasselbe Gerät unter einer neuen Kennung; bei mehreren gleichen lieber keines als das falsche
fn wiederfinden<'a>(v: &'a [[String; 4]], id: &str, name: &str) -> Option<&'a [String; 4]> {
    let teile = |id: &str| -> Option<(char, String)> { let r = id.strip_prefix("airscan:")?; let (k, n) = r.split_once(':')?; Some((k.chars().next()?, n.to_owned())) }; let t = treiber(id); let stamm = |n: &str| n.rsplit_once(" (").map_or(n, |x| x.0).trim().to_owned(); let eins = |f: &dyn Fn(&[String; 4]) -> bool| { let mut i = v.iter().filter(|g| treiber(&g[0]) == t && f(g)); let g = i.next()?; i.next().is_none().then_some(g) };
    if let Some((art, n)) = teile(id) { let da = |g: &[String; 4], gleich: bool| teile(&g[0]).is_some_and(|(a, m)| m == n && (!gleich || a == art)); if let Some(g) = eins(&|g| da(g, true)).or_else(|| eins(&|g| da(g, false))) { return Some(g) } }
    if stamm(name).is_empty() { return None } eins(&|g| anzeigename(g) == name).or_else(|| eins(&|g| stamm(&anzeigename(g)) == stamm(name)))
}

#[derive(Clone, Debug, PartialEq)] pub enum Art { Schalter, Ganz, Fest, Text, Knopf, Gruppe }
#[derive(Clone, Debug, PartialEq)] pub enum Grenze { Keine, Bereich(f64, f64, f64), Zahlen(Vec<f64>), Worte(Vec<String>) }
#[derive(Clone, Debug)] pub struct Option_ { nr: c_int, name: String, art: Art, punkte: bool, mm: bool, groesse: usize, setzbar: bool, grenze: Grenze }
fn fest(x: c_int) -> f64 { x as f64 / 65536. }

struct Offen { l: Arc<Lib>, g: Griff, o: Vec<Option_>, beendet: Arc<AtomicBool> }
impl Drop for Offen { fn drop(&mut self) { self.abbrechen(); unsafe { (self.l.schliessen)(self.g) } } }
/// Alles, was ein Treiber an Einstellungen bietet; für Tests nachstellbar
trait Regler { fn opt(&self, n: &str) -> Option<Option_>; fn setzen(&mut self, o: &Option_, w: Wert) -> bool; fn lesen(&self, o: &Option_) -> Option<f64>; }
#[derive(Debug)] enum Wert<'a> { Ja(bool), Zahl(f64), Text(&'a str) }

impl Offen {
    /// Genau einmal abbrechen, auch wenn zwei Fäden es wollen
    fn abbrechen(&self) { if !self.beendet.swap(true, Ordering::SeqCst) { unsafe { (self.l.ab)(self.g) } } }
    fn nachladen(&mut self) {
        self.o.clear(); let mut nr = 1;
        unsafe {
            loop {
                let p = (self.l.option)(self.g, nr); if p.is_null() || nr > 4000 { break } let c = &*p; let art = match c.art { 0 => Art::Schalter, 1 => Art::Ganz, 2 => Art::Fest, 3 => Art::Text, 4 => Art::Knopf, _ => Art::Gruppe }; let zahl = |x: c_int| if art == Art::Fest { fest(x) } else { x as f64 }; let z = c.werte as *const c_int;
                let grenze = if c.werte.is_null() { Grenze::Keine } else { match c.grenze { 1 => Grenze::Bereich(zahl(*z), zahl(*z.add(1)), zahl(*z.add(2))), 2 => Grenze::Zahlen((0..(*z).clamp(0, 100_000)).map(|i| zahl(*z.add(i as usize + 1))).collect()), 3 => { let mut v = vec![]; let mut t = c.werte as *const *const c_char; while !(*t).is_null() && v.len() < 10_000 { v.push(text(*t)); t = t.add(1) } Grenze::Worte(v) } _ => Grenze::Keine } };
                if art != Art::Gruppe && !c.name.is_null() { let name = text(c.name); if !name.is_empty() && !self.o.iter().any(|o| o.name == name) { self.o.push(Option_ { nr, name, art, punkte: c.einheit == 1, mm: c.einheit == 3, groesse: c.groesse.max(0) as usize, setzbar: c.kann & 1 != 0 && c.kann & 32 == 0, grenze }) } } nr += 1
            }
        }
    }
    fn rahmen(&mut self, nr: usize, melden: &mut dyn FnMut(Ereignis)) -> Result<Option<(CForm, Vec<u8>)>, St> {
        let mut f = CForm::default(); unsafe { pruefe((self.l.start)(self.g))?; if nr == 0 { melden(Ereignis::Seite) } pruefe((self.l.form)(self.g, &mut f))? } if f.byte_zeile <= 0 || f.punkte <= 0 { return Err(4) } if zu_gross(&f, 0) { return Err(ZU_GROSS) }
        let mehrere = matches!(f.art, 2..=4); let voll = if f.zeilen > 0 { f.byte_zeile as usize * f.zeilen as usize } else { 0 }; let alles = if mehrere { voll * 3 } else { voll }; let mut d = Vec::with_capacity(voll.min(1 << 30)); let mut puffer = vec![0u8; 1 << 16]; let mut letzte = Instant::now();
        loop {
            let mut n = 0; match unsafe { (self.l.lesen)(self.g, puffer.as_mut_ptr(), puffer.len() as c_int, &mut n) } { 0 => {} EOF | KEIN_PAPIER => break, s => return Err(s) }
            d.extend(&puffer[..(n.max(0) as usize).min(puffer.len())]); if zu_gross(&f, d.len()) { return Err(ZU_GROSS) } if alles > 0 && letzte.elapsed() > Duration::from_millis(60) { letzte = Instant::now(); melden(Ereignis::Anteil(((nr * voll + d.len()) as f32 / alles as f32).min(1.))) }
        }
        if d.is_empty() { return Ok(None) } f.zeilen = (d.len() / f.byte_zeile as usize) as c_int; Ok(Some((f, d)))
    }
    fn seite(&mut self, dpi: (f64, f64), melden: &mut dyn FnMut(Ereignis)) -> Result<Option<Bild>, St> {
        let Some((f, d)) = self.rahmen(0, melden)? else { return Ok(None) }; let b = if matches!(f.art, 2..=4) {
            let mut e = [None, None, None]; let (p, z) = (f.punkte as usize, f.zeilen as usize); let mut rahmen = Some((f, d)); for n in 0..3 { let (f, d) = match rahmen.take() { Some(r) => r, None => self.rahmen(n, melden)?.ok_or(4)? }; let k = usize::try_from(f.art - 2).ok().filter(|k| *k < 3).ok_or(4)?; e[k] = Some(ebene(&f, &d, 1).ok_or(4)?) }
            let [Some(r), Some(g), Some(b)] = e else { return Err(4) }; if r.len() < p * z || g.len() < p * z || b.len() < p * z { return Err(4) } Bild::mit(p, z, 3, (0..p * z).flat_map(|i| [r[i], g[i], b[i]]).collect())
        } else { einrahmen(&f, &d) }; let mut b = b.ok_or(4)?; b.dpi = (dpi.0 as f32, dpi.1 as f32); Ok(Some(b))
    }
}
/// Gleich nach dem Start und beim Lesen prüfen: Erst das fertige Bild abzulehnen hiesse, minutenlang umsonst zu scannen. Manche Treiber kennen die Anzahl Zeilen vorher nicht
fn zu_gross(f: &CForm, gelesen: usize) -> bool { let zeilen = (f.zeilen.max(0) as u64).max(gelesen as u64 / f.byte_zeile as u64); f.punkte as u64 * zeilen > crate::bild::MAX_PUNKTE || gelesen as u64 > crate::bild::MAX_PUNKTE * 6 }
/// Zeilen ohne Füllbytes; 16 Bit je Farbe werden auf 8 gekürzt
fn ebene(f: &CForm, d: &[u8], k: usize) -> Option<Vec<u8>> { let (p, z) = (f.punkte as usize * k, f.byte_zeile as usize); match f.tiefe { 8 if z >= p => Some(d.chunks_exact(z).flat_map(|r| r[..p].iter().copied()).collect()), 16 if z >= p * 2 => Some(d.chunks_exact(z).flat_map(|r| r[..p * 2].chunks_exact(2).map(|b| (u16::from_ne_bytes([b[0], b[1]]) >> 8) as u8)).collect()), _ => None } }
fn einrahmen(f: &CForm, d: &[u8]) -> Option<Bild> {
    let (b, h) = (f.punkte as usize, f.zeilen as usize); match (f.tiefe, f.art) {
        // Bei einem Bit bedeutet 0 Weiss
        (1, 0) => { let z = f.byte_zeile as usize; let zb = b.div_ceil(8); if z < zb { return None } let v: Vec<u8> = d.chunks_exact(z).flat_map(|r| r[..zb].iter().copied()).collect(); Bild::aus_bits(b, h, &v, true) }
        (8 | 16, 0) => Bild::mit(b, h, 1, ebene(f, d, 1)?), (8 | 16, 1) => Bild::mit(b, h, 3, ebene(f, d, 3)?), _ => None,
    }
}
impl Regler for Offen {
    fn opt(&self, n: &str) -> Option<Option_> { self.o.iter().find(|o| o.name == n).cloned() }
    fn setzen(&mut self, o: &Option_, w: Wert) -> bool {
        // Eine ganze Liste von Zahlen: Der Treiber läse und schriebe über unseren einen Wert hinaus
        if !matches!(w, Wert::Text(_)) && o.groesse > 4 { return false }
        let was = if crate::protokoll::an() { format!("{w:?}") } else { String::new() }; let mut info = 0; let s = unsafe { match w {
            Wert::Ja(b) => { let mut x: c_int = b.into(); (self.l.regeln)(self.g, o.nr, 1, &mut x as *mut c_int as *mut c_void, &mut info) } Wert::Zahl(z) => { let mut x: c_int = if o.art == Art::Fest { (z * 65536.).round() as c_int } else { z as c_int }; (self.l.regeln)(self.g, o.nr, 1, &mut x as *mut c_int as *mut c_void, &mut info) }
            // Der Treiber darf den ganzen Puffer beschreiben, darum so gross wie von ihm angegeben
            Wert::Text(t) => { let mut b = t.as_bytes().to_vec(); b.push(0); if b.len() < o.groesse { b.resize(o.groesse, 0) } (self.l.regeln)(self.g, o.nr, 1, b.as_mut_ptr() as *mut c_void, &mut info) }
        } }; crate::protokoll::schritt(&format!("SANE {} = {was}: {s}", o.name)); if s == 0 && info & 2 != 0 { self.nachladen() } s == 0
    }
    fn lesen(&self, o: &Option_) -> Option<f64> { if !matches!(o.art, Art::Ganz | Art::Fest | Art::Schalter) || o.groesse > 4 { return None } let mut x: c_int = 0; let mut i = 0; (unsafe { (self.l.regeln)(self.g, o.nr, 0, &mut x as *mut c_int as *mut c_void, &mut i) } == 0).then(|| if o.art == Art::Fest { fest(x) } else { x as f64 }) }
}

// ---- Werte erkennen ----
fn teil(v: &str, t: &[&str]) -> bool { let v = v.to_lowercase(); t.iter().any(|t| v.contains(t)) }
fn in_(v: &str, l: &[&[&str]]) -> bool { l.iter().any(|l| l.contains(&v)) }
fn ist_duplex(v: &str) -> bool { in_(v, &[w::DUPLEX_A, w::DUPLEX_B]) || teil(v, &["duplex"]) }
fn ist_einzug(v: &str) -> bool { !ist_duplex(v) && (in_(v, &[w::EINZUG_A, w::EINZUG_B, w::EINZUG_C, w::EINZUG_VORNE]) || teil(v, &["feeder", "adf"])) }
fn ist_vorne(v: &str) -> bool { in_(v, &[w::EINZUG_VORNE]) }
fn ist_glas(v: &str) -> bool { in_(v, &[w::GLAS_A, w::GLAS_B, w::GLAS_C]) || teil(v, &["flatbed"]) }
fn ist_sw(v: &str) -> bool { in_(v, &[w::STRICH]) || teil(v, &["black and white", "black & white", "black/white"]) }
fn ist_grau(v: &str) -> bool { !teil(v, &["error diffusion"]) && (in_(v, &[w::GRAU]) || teil(v, &["gray", "grey"])) }
fn ist_farbe(v: &str) -> bool { in_(v, &[w::FARBE]) || teil(v, &["color", "colour"]) }

fn waehlen(r: &mut dyn Regler, n: &str, f: impl Fn(&str) -> bool) -> bool { let Some(o) = r.opt(n) else { return false }; if !o.setzbar || o.art != Art::Text { return false } let Grenze::Worte(v) = &o.grenze else { return false }; let Some(t) = v.iter().find(|t| f(t)).cloned() else { return false }; r.setzen(&o, Wert::Text(&t)) }
fn schalten(r: &mut dyn Regler, n: &str, ja: bool) -> bool { match r.opt(n) { Some(o) if o.setzbar && o.art == Art::Schalter => r.setzen(&o, Wert::Ja(ja)), _ => false } }
fn stellen(r: &mut dyn Regler, n: &str, z: f64) -> bool { match r.opt(n) { Some(o) if o.setzbar && matches!(o.art, Art::Ganz | Art::Fest) => r.setzen(&o, Wert::Zahl(z)), _ => false } }
fn stand(r: &dyn Regler, n: &str) -> Option<f64> { r.opt(n).and_then(|o| r.lesen(&o)) }

/// Bietet das Gerät eine passende Quelle an?
fn bietet(r: &dyn Regler, f: impl Fn(&str) -> bool) -> bool { r.opt("source").is_some_and(|o| o.setzbar && o.art == Art::Text && matches!(&o.grenze, Grenze::Worte(v) if v.iter().any(|x| f(x)))) }
/// Womit wirklich gescannt wird, und ob bei leerem Einzug das Glas dran ist. Reine Einzugscanner kennen kein Glas
fn wirklich(r: &dyn Regler, q: Quelle) -> (Quelle, bool) { let (glas, einzug) = (bietet(r, ist_glas), bietet(r, |v| ist_einzug(v) || ist_duplex(v))); match q { Quelle::Auto if einzug => (Quelle::Einzug, glas), Quelle::Auto => (Quelle::Glas, false), Quelle::Glas if einzug && !glas => (Quelle::Einzug, false), q => (q, false) } }

/// Was dem Gerät für diese Quelle sicher fehlt. Ein Flachbett läse sonst denselben Bogen ohne Ende. Ohne wählbare Quelle ist es offen, und eigene Angaben im Profil gehen vor
fn fehlt(r: &dyn Regler, q: Quelle, extra: &BTreeMap<String, String>) -> Option<Fehler> {
    let (glas, einzug) = (bietet(r, ist_glas), bietet(r, |v| ist_einzug(v) || ist_duplex(v))); let beide = || bietet(r, ist_duplex) || ["adf_mode", "adf-mode", "duplex"].iter().any(|n| r.opt(n).is_some_and(|o| o.art == Art::Schalter || matches!(&o.grenze, Grenze::Worte(v) if v.iter().any(|x| ist_duplex(x) || x == "both"))));
    match q { Quelle::Einzug if glas && !einzug && !extra.contains_key("source") => Some(Fehler::KeinEinzug), Quelle::Beidseitig if (glas || einzug) && extra.is_empty() && !beide() => Some(Fehler::KeinDuplex), _ => None }
}

struct Flaeche { px: Option<f64>, py: Option<f64>, x0: f64, y0: f64, x1: f64, y1: f64 }
/// Einstellbare Fläche in Millimetern
fn flaeche(r: &dyn Regler) -> Option<Flaeche> {
    let [l, o, re, u] = ["tl-x", "tl-y", "br-x", "br-y"].map(|n| r.opt(n)); let (l, o, re, u) = (l?, o?, re?, u?); let grenzen = |o: &Option_| match &o.grenze { Grenze::Bereich(a, b, _) => Some((*a, *b)), Grenze::Zahlen(z) if !z.is_empty() => Some((z.iter().copied().fold(f64::MAX, f64::min), z.iter().copied().fold(f64::MIN, f64::max))), _ => None };
    let (px, py) = if re.punkte { match stand(r, "resolution") { Some(d) => (Some(d), Some(d)), None => (stand(r, "x-resolution"), stand(r, "y-resolution")) } } else { (None, None) }; if !re.mm && (px.is_none() || py.is_none()) { return None } let mm = |o: &Option_, z: f64, d: Option<f64>| if o.punkte { z * 25.4 / d.filter(|d| *d > 0.).unwrap_or(1.) } else { z };
    // Manche Treiber führen die wahre Grösse nur unter page-width/page-height
    let gross = |n: &str, d| r.opt(n).and_then(|o| grenzen(&o).map(|g| mm(&o, g.1, d))).unwrap_or(0.); Some(Flaeche { px, py, x0: mm(&l, grenzen(&l)?.0, px), y0: mm(&o, grenzen(&o)?.0, py), x1: mm(&re, grenzen(&re)?.1, px).max(gross("page-width", px)), y1: mm(&u, grenzen(&u)?.1, py).max(gross("page-height", py)) })
}
fn aufloesungen(r: &dyn Regler) -> Vec<u32> {
    let werte = |n: &str| r.opt(n).map(|o| match o.grenze { Grenze::Zahlen(z) => z.iter().map(|z| *z as u32).collect::<Vec<_>>(), Grenze::Bereich(a, b, s) if s >= 1. => (a as u32..=b as u32).step_by(s as usize).collect(), Grenze::Bereich(a, b, _) if b > a => (a.max(1.) as u32..=b as u32).collect(), _ => vec![] });
    let mut v = werte("resolution").unwrap_or_else(|| match (werte("x-resolution"), werte("y-resolution")) { (Some(x), Some(y)) => x.into_iter().filter(|x| y.contains(x)).collect(), (Some(x), None) => x, _ => vec![] }); v.sort(); v.dedup(); v
}
fn koennen(r: &mut dyn Regler) -> Koennen { let dpi = aufloesungen(r); let flaeche = flaeche(r).map(|f| (f.x1 - f.x0, f.y1 - f.y0)); if r.opt("mode").is_none() { return Koennen { farbe: true, grau: true, sw: true, dpi, flaeche } } Koennen { farbe: waehlen(r, "mode", ist_farbe), grau: waehlen(r, "mode", ist_grau), sw: waehlen(r, "mode", ist_sw), dpi, flaeche } }
fn faehigkeiten(r: &mut dyn Regler) -> Faehig {
    let glas = waehlen(r, "source", ist_glas).then(|| koennen(r)); let einzug = waehlen(r, "source", ist_einzug).then(|| koennen(r));
    let beidseitig = (waehlen(r, "source", ist_duplex) || waehlen(r, "adf_mode", ist_duplex) || waehlen(r, "adf-mode", ist_duplex) || schalten(r, "duplex", true) || waehlen(r, "duplex", |v| v == "both")).then(|| koennen(r));
    // Ohne wählbare Quelle ist offen, was das Gerät hat: Auch reine Einzugscanner melden dann nichts. Darum steht beides zur Wahl
    if glas.is_none() && einzug.is_none() { let k = koennen(r); Faehig { glas: Some(k.clone()), einzug: Some(k), beidseitig } } else { Faehig { glas, einzug, beidseitig } }
}

#[derive(Clone, Debug, Serialize, Deserialize)] pub struct Scan { pub geraet: String, /** Anzeigename, um das Gerät unter neuer Kennung wiederzufinden */ pub name: String, pub quelle: Quelle, pub tiefe: Tiefe, pub dpi: u32, pub mm: (f64, f64), pub lage: Lage, pub extra: BTreeMap<String, String> }
fn einstellen(r: &mut dyn Regler, a: &Scan, quelle: Quelle) -> (f64, f64) {
    match quelle {
        Quelle::Glas | Quelle::Auto => { waehlen(r, "source", ist_glas); }
        // Manche Treiber behalten „beidseitig“ vom letzten Mal
        Quelle::Einzug => { if !waehlen(r, "source", ist_vorne) { waehlen(r, "source", ist_einzug); } waehlen(r, "duplex", |v| v == "front"); if stand(r, "duplex") == Some(1.) { schalten(r, "duplex", false); } for n in ["adf_mode", "adf-mode"] { waehlen(r, n, |v| teil(v, &["simplex"])); } }
        Quelle::Beidseitig => { if !waehlen(r, "source", ist_duplex) { waehlen(r, "source", ist_einzug); } waehlen(r, "adf_mode", ist_duplex); waehlen(r, "adf-mode", ist_duplex); schalten(r, "duplex", true); waehlen(r, "duplex", |v| v == "both"); }
    }
    match a.tiefe { Tiefe::Farbe => waehlen(r, "mode", ist_farbe), Tiefe::Grau => waehlen(r, "mode", ist_grau), Tiefe::Sw => waehlen(r, "mode", ist_sw) };
    let mut ziel = a.dpi as f64; if let Some(o) = ["resolution", "x-resolution", "y-resolution"].iter().find_map(|n| r.opt(n)) { match &o.grenze { Grenze::Bereich(min, max, s) => { ziel = ziel.clamp(*min, max.max(*min)); if *s != 0. { ziel -= (ziel - min) % s } } Grenze::Zahlen(z) if !z.is_empty() => ziel = z.iter().copied().fold(f64::MAX, |b, x| if (x - ziel).abs() < (b - ziel).abs() { x } else { b }), _ => {} } }
    let dpi = if stellen(r, "resolution", ziel) { let d = stand(r, "resolution"); (d, d) } else { stellen(r, "x-resolution", ziel); stellen(r, "y-resolution", ziel); (stand(r, "x-resolution"), stand(r, "y-resolution")) }; let gut = |d: Option<f64>| d.filter(|d| *d > 0.).unwrap_or(ziel);
    if let Some(f) = flaeche(r) {
        let (b, h) = (a.mm.0.min(f.x1 - f.x0), a.mm.1.min(f.y1 - f.y0)); let rest = f.x1 - f.x0 - b; let x = f.x0 + match a.lage { Lage::Links => rest, Lage::Mitte => rest / 2., Lage::Rechts => 0. }; let zx = |v: f64| f.px.map_or(v, |d| v * d / 25.4); let zy = |v: f64| f.py.map_or(v, |d| v * d / 25.4);
        for (n, v) in [("page-width", zx(b)), ("page-height", zy(h)), ("tl-x", zx(x)), ("tl-y", zy(f.y0)), ("br-x", zx(x + b)), ("br-y", zy(f.y0 + h))] { stellen(r, n, v); }
    }
    for (n, v) in &a.extra { if let Some(o) = r.opt(n) { match o.art { Art::Schalter => if let Ok(b) = v.to_lowercase().parse() { schalten(r, n, b); }, Art::Text => { waehlen(r, n, |x| x == v); } Art::Ganz | Art::Fest => if let Ok(z) = v.parse() { stellen(r, n, z); }, _ => {} } } }
    (gut(dpi.0), gut(dpi.1))
}

// ---- Arbeitsprozess ----
#[derive(Serialize, Deserialize)] enum Auftrag { Liste, Faehig { geraet: String, name: String }, Scannen(Scan) }
#[derive(Serialize, Deserialize)] enum Antwort { Geraet([String; 4]), Faehig(Faehig), Seite, Anteil(f32), /** Alle Seiten sind da, der Treiber räumt noch auf */ Schluss, Bild { b: usize, h: usize, k: usize, sw: bool, dpi: (f32, f32), n: usize }, Fehler(Fehler), Fertig }

/// Hauptteil des Arbeitsprozesses: ein Auftrag, dann Ende
pub fn arbeiter() {
    crate::protokoll::schalten(std::env::var_os(crate::protokoll::UMGEBUNG).is_some());
    // Treiber schreiben gern auf die Standardausgabe; die gehört hier dem Gespräch
    let aus = unsafe { let f = libc::dup(1); libc::dup2(2, 1); libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); if f < 0 { return } <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(f) }; let mut aus = std::io::BufWriter::new(aus);
    let mut ein = BufReader::new(std::io::stdin()); let mut z = String::new(); if ein.by_ref().take(1 << 20).read_line(&mut z).is_err() { return } let Ok(a) = serde_json::from_str::<Auftrag>(&z) else { return };
    let r = ausfuehren(a, ein, &mut aus); let _ = senden(&mut aus, &match r { Ok(()) => Antwort::Fertig, Err(f) => Antwort::Fehler(f) }, None);
}
fn senden(aus: &mut impl Write, a: &Antwort, d: Option<&[u8]>) -> std::io::Result<()> { serde_json::to_writer(&mut *aus, a)?; aus.write_all(b"\n")?; if let Some(d) = d { aus.write_all(d)? } aus.flush() }
fn ausfuehren(a: Auftrag, mut ein: impl BufRead + Send + 'static, aus: &mut impl Write) -> Result<(), Fehler> {
    let l = Lib::laden()?; let weg = |_| Fehler::Verbindung; match a {
        Auftrag::Liste => for g in doppelte_weg(l.liste()?) { senden(aus, &Antwort::Geraet(g), None).map_err(weg)? }, Auftrag::Faehig { geraet, name } => { let mut o = l.finden(&geraet, &name, &AtomicBool::new(false))?.0; senden(aus, &Antwort::Faehig(faehigkeiten(&mut o)), None).map_err(weg)? }
        Auftrag::Scannen(s) => {
            let (mut o, neu) = l.finden(&s.geraet, &s.name, &AtomicBool::new(false))?; if let Some(g) = neu { senden(aus, &Antwort::Geraet(g), None).map_err(weg)? } let (mut quelle, mut dann_glas) = wirklich(&o, s.quelle); let mut dpi = einstellen(&mut o, &s, quelle); if let Some(f) = fehlt(&o, quelle, &s.extra) { return Err(f) } let abgebrochen = Arc::new(AtomicBool::new(false));
            // Jede Eingabe (oder deren Ende) heisst abbrechen; sane_cancel darf dafür aus einem anderen Faden kommen
            struct Ab(unsafe extern "C" fn(Griff), Griff); unsafe impl Send for Ab {} let ab = Ab(l.ab, o.g); let (b, m) = (o.beendet.clone(), abgebrochen.clone()); std::thread::spawn(move || { let ab = ab; let mut z = String::new(); let _ = ein.read_line(&mut z); m.store(true, Ordering::SeqCst); if !b.swap(true, Ordering::SeqCst) { unsafe { (ab.0)(ab.1) } } });
            let mut eins = false;
            loop {
                if abgebrochen.load(Ordering::SeqCst) { break } let mut melden = |e: Ereignis| { let _ = senden(aus, &match e { Ereignis::Seite => Antwort::Seite, Ereignis::Anteil(x) => Antwort::Anteil(x), _ => return }, None); };
                match o.seite(dpi, &mut melden) {
                    // „Automatisch“: Im Einzug liegt nichts, also das Glas
                    Ok(None) | Err(1 | 4 | KEIN_PAPIER) if dann_glas && !eins && !abgebrochen.load(Ordering::SeqCst) => { unsafe { (l.ab)(o.g) } o.nachladen(); dann_glas = false; quelle = Quelle::Glas; dpi = einstellen(&mut o, &s, quelle); continue }
                    Ok(Some(b)) => { eins = true; senden(aus, &Antwort::Bild { b: b.b, h: b.h, k: b.k, sw: b.sw, dpi: b.dpi, n: b.px.len() }, Some(&b.px)).map_err(weg)? } Ok(None) if quelle == Quelle::Glas => return Err(Fehler::Anders(crate::texte::t("SANE: kein Bild").into())), Ok(None) => break, Err(0 | 2) => break, Err(KEIN_PAPIER) if eins => break, Err(e) => return Err(fehler(e)) }
                if quelle == Quelle::Glas { break }
            }
            let _ = senden(aus, &Antwort::Schluss, None); o.abbrechen()
        }
    }
    // Der Faden von sane_exit kann hängen; das Programm endet danach ohnehin
    let _ = l.ende; Ok(())
}

// ---- Seite des Programms ----
/// Nach einem Update im laufenden Betrieb gibt es die eigene Datei nicht mehr („… (deleted)“); dann gilt die neue am selben Ort
fn programm() -> PathBuf { std::env::var_os("SUISCANNER_PROGRAMM").map(PathBuf::from).or_else(|| std::env::current_exe().ok().filter(|p| p.exists())).unwrap_or_else(|| "/usr/bin/suiscanner".into()) }
struct Prozess(Child); impl Drop for Prozess { fn drop(&mut self) { if !matches!(self.0.try_wait(), Ok(Some(_))) { let _ = self.0.kill(); let _ = self.0.wait(); } } }
fn gespraech(a: &Auftrag, ordner: Option<&Path>, ab: &AtomicBool, zeit: Duration, mut melden: impl FnMut(Antwort, Vec<u8>) -> Result<(), Fehler>) -> Result<(), Fehler> {
    let mut c = Command::new(programm()); c.arg("--sane-arbeiter").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()); if let Some(o) = ordner { c.env("SANE_CONFIG_DIR", o); } if crate::protokoll::an() { c.env(crate::protokoll::UMGEBUNG, "1"); }
    let mut p = Prozess(c.spawn().map_err(|e| Fehler::Anders(e.to_string()))?); let mut ein = p.0.stdin.take().unwrap(); let aus = p.0.stdout.take().unwrap(); writeln!(ein, "{}", serde_json::to_string(a).unwrap()).map_err(|_| Fehler::Verbindung)?; let mut ein = Some(ein);
    let (s, e) = std::sync::mpsc::sync_channel(4); std::thread::spawn(move || { let mut aus = BufReader::with_capacity(1 << 20, aus); loop { let mut z = String::new(); match aus.by_ref().take(16 << 20).read_line(&mut z) { Ok(n) if n > 0 => {} _ => break } let Ok(a) = serde_json::from_str::<Antwort>(&z) else { break }; let mut d = vec![]; if let Antwort::Bild { b, h, k, n, .. } = &a { if *n as u64 > crate::bild::MAX_PUNKTE * 4 || b.checked_mul(*h).and_then(|x| x.checked_mul(*k)) != Some(*n) { break } d = vec![0; *n]; if aus.read_exact(&mut d).is_err() { break } } if s.send((a, d)).is_err() { break } } });
    let mut letzte = Instant::now(); let mut schluss = None; let mut alles_da = false;
    loop {
        if ab.load(Ordering::Relaxed) && schluss.is_none() { if let Some(mut e) = ein.take() { let _ = writeln!(e, "ab"); } schluss = Some(Instant::now()) } if schluss.is_some_and(|s| s.elapsed() > Duration::from_secs(5)) { return Ok(()) } if alles_da && letzte.elapsed() > Duration::from_secs(20) { return Ok(()) } if letzte.elapsed() > zeit { return Err(Fehler::Verbindung) }
        match e.recv_timeout(Duration::from_millis(100)) { Ok((Antwort::Fertig, _)) => return Ok(()), Ok((Antwort::Fehler(f), _)) => return if schluss.is_some() { Ok(()) } else { Err(f) }, Ok((Antwort::Schluss, _)) => { letzte = Instant::now(); alles_da = true } Ok((a, d)) => { letzte = Instant::now(); if schluss.is_none() { melden(a, d)? } } Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {} Err(_) => return if schluss.is_some() { Ok(()) } else { Err(Fehler::Verbindung) } }
    }
}

/// Teil des Gerätenamens vor dem ersten Doppelpunkt
pub fn treiber(id: &str) -> &str { id.split(':').next().unwrap_or("") }
fn anzeigename(g: &[String; 4]) -> String { let [id, hersteller, modell, art] = g; match treiber(id) { "escl" => format!("{hersteller} {modell} ({id})"), "airscan" => format!("{modell} (airscan:{art})"), t => format!("{modell} ({t})") } }
/// Adressen eines Netzwerkgeräts; `airscan` nennt alle: „ip=10.0.0.5, fe80::1“
fn ips(g: &[String; 4]) -> Vec<String> { match treiber(&g[0]) { "escl" => g[0].split_once("://").and_then(|r| Some(if let Some(v6) = r.1.strip_prefix('[') { v6.split(']').next()? } else { r.1.split([':', '/']).next()? })).map(|h| if h == "localhost" { "127.0.0.1".into() } else { h.to_owned() }).into_iter().collect(), "airscan" => g[3].strip_prefix("ip=").unwrap_or("").split(',').map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect(), _ => vec![] } }
/// SANE bringt für Netzwerkscanner zwei Treiber mit. Der alte `escl` hört beim Einzug oft nach einer Seite auf; findet `airscan` dasselbe Gerät, fällt er weg
fn doppelte_weg(mut v: Vec<[String; 4]>) -> Vec<[String; 4]> { let gut: Vec<(String, Vec<String>)> = v.iter().filter(|g| treiber(&g[0]) == "airscan").map(|g| (g[2].clone(), ips(g))).collect(); v.retain(|g| treiber(&g[0]) != "escl" || !gut.iter().any(|(m, a)| *m == g[2] || *m == format!("{} {}", g[1], g[2]) || ips(g).iter().any(|i| a.contains(i)))); v }
/// Eigene Konfiguration, damit SANE nur einen Treiber fragt (geht viel schneller)
fn nur(treiber: &str) -> Option<ablage::Zwischen> {
    if treiber.is_empty() || !treiber.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) || std::env::var_os("SANE_CONFIG_DIR").is_some() { return None } let q = Path::new("/etc/sane.d"); if !q.is_dir() { return None } let z = ablage::Zwischen::neu("sane").ok()?;
    let c = format!("{treiber}.conf"); if q.join(&c).is_file() { std::fs::copy(q.join(&c), z.pfad().join(&c)).ok()?; } let d = format!("{treiber}.d"); if let Ok(v) = std::fs::read_dir(q.join(&d)) { std::fs::create_dir(z.pfad().join(&d)).ok()?; for e in v.flatten() { let _ = std::fs::copy(e.path(), z.pfad().join(&d).join(e.file_name())); } } std::fs::write(z.pfad().join("dll.conf"), format!("{treiber}\n")).ok()?; std::fs::create_dir(z.pfad().join("dll.d")).ok()?; Some(z)
}
/// Erst nur mit dem einen Treiber, bei einem Fehlschlag mit der ganzen Einrichtung von SANE: Umbenannte Geräte und Treiber mit mehreren Dateien gehen nur so
fn mit_treiber(a: &Auftrag, id: &str, ab: &AtomicBool, zeit: Duration, mut melden: impl FnMut(Antwort, Vec<u8>) -> Result<(), Fehler>) -> Result<(), Fehler> {
    let o = nur(treiber(id)); let mut da = false; let start = Instant::now(); let r = gespraech(a, o.as_ref().map(|o| o.pfad()), ab, zeit, |a, d| { da |= !matches!(a, Antwort::Geraet(_)); melden(a, d) });
    match r { Err(Fehler::Offline | Fehler::Verbindung | Fehler::Treiber) if o.is_some() && !da && !matches!(treiber(id), "airscan" | "escl" | "net") && !ab.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(40) => gespraech(a, None, ab, zeit, melden), r => r }
}
/// Angeschlossene Scanner suchen. Von diesem Rechner selbst freigegebene bleiben draussen. Geräte am USB-Kabel, die ohne Treiber gehen (ipp-usb), stehen unter 127.0.0.1 und gehören dazu
pub fn geraete(ab: &AtomicBool, mut fund: impl FnMut(Geraet)) -> Result<(), Fehler> { let mut eigene = crate::escl::eigene_adressen(); eigene.retain(|a| !a.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())); gespraech(&Auftrag::Liste, None, ab, Duration::from_secs(90), |a, _| { if let Antwort::Geraet(g) = a { if !ips(&g).iter().any(|i| eigene.contains(i)) { fund(Geraet { treiber: Treiber::Sane, name: anzeigename(&g), id: g[0].clone(), adresse: None, symbol: None }) } } Ok(()) }) }
pub fn faehig(g: &Geraet, ab: &AtomicBool) -> Result<Faehig, Fehler> { let mut r = None; mit_treiber(&Auftrag::Faehig { geraet: g.id.clone(), name: g.name.clone() }, &g.id, ab, Duration::from_secs(60), |a, _| { if let Antwort::Faehig(f) = a { r = Some(f) } Ok(()) })?; r.ok_or(Fehler::Verbindung) }
pub fn scannen(s: Scan, ab: &AtomicBool, melden: &mut dyn FnMut(Ereignis)) -> Result<(), Fehler> {
    let (id, name) = (s.geraet.clone(), s.name.clone()); mit_treiber(&Auftrag::Scannen(s), &id, ab, Duration::from_secs(300), |a, d| { match a { Antwort::Geraet(g) => melden(Ereignis::Geraet(Geraet { treiber: Treiber::Sane, name: if treiber(&g[0]) == "escl" { anzeigename(&g) } else { name.clone() }, id: g[0].clone(), adresse: None, symbol: None })), Antwort::Seite => melden(Ereignis::Seite), Antwort::Anteil(x) => melden(Ereignis::Anteil(x)), Antwort::Bild { b, h, k, sw, dpi, .. } => { let mut i = Bild::mit(b, h, k, d).ok_or(Fehler::Verbindung)?; i.sw = sw; i.dpi = dpi; melden(Ereignis::Bild(i)) } _ => {} } Ok(()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Nach { o: Vec<Option_>, getan: Vec<(String, String)>, z: BTreeMap<String, f64> }
    impl Regler for Nach { fn opt(&self, n: &str) -> Option<Option_> { self.o.iter().find(|o| o.name == n).cloned() } fn setzen(&mut self, o: &Option_, w: Wert) -> bool { let t = match w { Wert::Ja(b) => b.to_string(), Wert::Zahl(z) => { self.z.insert(o.name.clone(), z); format!("{z:.1}") } Wert::Text(t) => t.into() }; self.getan.push((o.name.clone(), t)); true } fn lesen(&self, o: &Option_) -> Option<f64> { self.z.get(&o.name).copied() } }
    fn o(name: &str, art: Art, grenze: Grenze) -> Option_ { Option_ { nr: 1, name: name.into(), punkte: false, mm: name.contains("-x") || name.contains("-y"), art, groesse: 4, setzbar: true, grenze } }
    fn worte(v: &[&str]) -> Grenze { Grenze::Worte(v.iter().map(|x| x.to_string()).collect()) }
    fn nach(quellen: &[&str]) -> Nach { let r = |a, b| Grenze::Bereich(a, b, 0.); Nach { o: vec![o("source", Art::Text, worte(quellen)), o("mode", Art::Text, worte(&["Lineart", "Error Diffusion Gray", "Gray", "Color"])), o("resolution", Art::Ganz, Grenze::Zahlen(vec![75., 150., 300., 600.])), o("tl-x", Art::Fest, r(0., 215.)), o("tl-y", Art::Fest, r(0., 297.)), o("br-x", Art::Fest, r(0., 215.)), o("br-y", Art::Fest, r(0., 297.))], getan: vec![], z: BTreeMap::new() } }
    fn hat(n: &Nach, a: &str, b: &str) -> bool { n.getan.iter().any(|g| g.0 == a && g.1 == b) }
    fn scan(quelle: Quelle, tiefe: Tiefe, lage: Lage) -> Scan { Scan { geraet: "x".into(), name: String::new(), quelle, tiefe, dpi: 200, mm: (148., 210.), lage, extra: BTreeMap::new() } }
    #[test] fn einstellungen_wie_im_original() {
        let mut n = nach(&["FlatBed", "ADF Front", "ADF Duplex", "ADF"]); assert_eq!(einstellen(&mut n, &scan(Quelle::Einzug, Tiefe::Grau, Lage::Mitte), Quelle::Einzug), (150., 150.)); assert!(hat(&n, "source", "ADF Front") && hat(&n, "mode", "Gray") && hat(&n, "tl-x", "33.5") && hat(&n, "br-x", "181.5") && hat(&n, "br-y", "210.0"), "{:?}", n.getan);
        let mut n = nach(&["Flachbett", "Dokumenteneinzug mit Duplex", "Automatischer Dokumenteneinzug"]); einstellen(&mut n, &scan(Quelle::Beidseitig, Tiefe::Sw, Lage::Links), Quelle::Beidseitig); assert!(hat(&n, "source", "Dokumenteneinzug mit Duplex") && hat(&n, "mode", "Lineart") && hat(&n, "tl-x", "67.0"), "{:?}", n.getan);
        let mut n = nach(&["Flatbed", "ADF"]); n.o.push(o("duplex", Art::Schalter, Grenze::Keine)); let f = faehigkeiten(&mut n); assert!(f.glas.is_some() && f.einzug.is_some() && f.beidseitig.is_some()); assert_eq!(f.glas.unwrap(), Koennen { farbe: true, grau: true, sw: true, dpi: vec![75, 150, 300, 600], flaeche: Some((215., 297.)) });
        let mut s = scan(Quelle::Glas, Tiefe::Farbe, Lage::Rechts); s.extra.insert("duplex".into(), "True".into()); s.extra.insert("unbekannt".into(), "1".into()); einstellen(&mut n, &s, Quelle::Glas); assert!(hat(&n, "duplex", "true") && hat(&n, "tl-x", "0.0"));
    }
    /// Fälle aus SaneScanDriverOptionTests von NAPS2, dazu Brother (brscan) und Geräte ohne wählbare Quelle
    #[test] fn quellen_aller_marken() {
        // Quellen, weitere Einstellungen, gewünscht → gesetzt; danach, ob Glas, Einzug und Beidseitig erkannt sind
        type Fall = (&'static [&'static str], &'static [(&'static str, &'static [&'static str])], bool, Quelle, &'static str, &'static [(&'static str, &'static str)], [bool; 3]);
        use Quelle::*; let faelle: [Fall; 13] = [
            (&["Flatbed", "ADF", "Duplex"], &[], false, Glas, "Flatbed", &[], [true; 3]), (&["Flatbed", "ADF", "Duplex"], &[], false, Einzug, "ADF", &[], [true; 3]), (&["Flatbed", "ADF Duplex", "ADF"], &[], false, Einzug, "ADF", &[], [true; 3]), (&["Flatbed", "ADF", "Duplex"], &[], false, Beidseitig, "Duplex", &[], [true; 3]),
            (&["Flatbed", "ADF"], &[("adf_mode", &["Simplex", "Duplex"])], false, Beidseitig, "ADF", &[("adf_mode", "Duplex")], [true; 3]), (&["Flatbed", "ADF"], &[("adf-mode", &["Simplex", "Duplex"])], false, Einzug, "ADF", &[("adf-mode", "Simplex")], [true; 3]), (&["ADF", "Duplex"], &[], false, Glas, "ADF", &[], [false, true, true]),
            (&["Feeder(left aligned)", "Feeder(left aligned,Duplex)"], &[], false, Beidseitig, "Feeder(left aligned,Duplex)", &[], [false, true, true]), (&["Auto", "Flatbed", "ADF", "ADF Front"], &[], true, Beidseitig, "ADF", &[("duplex", "true")], [true; 3]), (&["Auto", "Flatbed", "ADF", "ADF Front"], &[], true, Einzug, "ADF Front", &[], [true; 3]),
            (&["ADF", "ADF Front", "ADF Back", "ADF Both", "ADF Duplex"], &[("duplex", &["front", "back", "both"])], false, Einzug, "ADF Front", &[("duplex", "front")], [false, true, true]), (&["Flatbed", "ADF"], &[("duplex", &["front", "back", "both"])], false, Beidseitig, "ADF", &[("duplex", "both")], [true; 3]),
            (&["FlatBed", "Automatic Document Feeder(left aligned)", "Automatic Document Feeder(centrally aligned)"], &[], false, Auto, "Automatic Document Feeder(left aligned)", &[], [true, true, false]),
        ];
        for (quellen, mehr, schalter, wunsch, soll, dazu, kann) in faelle {
            let neu = || { let mut n = nach(quellen); for (k, v) in mehr { n.o.push(o(k, Art::Text, worte(v))) } if schalter { n.o.push(o("duplex", Art::Schalter, Grenze::Keine)) } n }; let mut n = neu(); let (q, glas) = wirklich(&n, wunsch); einstellen(&mut n, &scan(wunsch, Tiefe::Farbe, Lage::Mitte), q);
            assert!(hat(&n, "source", soll), "{quellen:?} {wunsch:?}: {:?}", n.getan); for (a, b) in dazu { assert!(hat(&n, a, b), "{quellen:?}: {:?}", n.getan) } assert_eq!(glas, wunsch == Auto && kann[0]); if wunsch == Einzug && schalter { assert!(!n.getan.iter().any(|g| g.0 == "duplex")) }
            let f = faehigkeiten(&mut neu()); assert_eq!([f.glas.is_some(), f.einzug.is_some(), f.beidseitig.is_some()], kann, "{quellen:?}");
        }
        // Blieb „beidseitig“ vom letzten Mal an, geht es für einseitig aus
        let mut n = nach(&["Flatbed", "ADF"]); n.o.push(o("duplex", Art::Schalter, Grenze::Keine)); n.z.insert("duplex".into(), 1.); einstellen(&mut n, &scan(Einzug, Tiefe::Farbe, Lage::Mitte), Einzug); assert!(hat(&n, "duplex", "false"));
        // Ohne wählbare Quelle: beides anbieten, „Automatisch“ nimmt eine Seite
        let mut n = nach(&[]); n.o.remove(0); assert_eq!(wirklich(&n, Auto), (Glas, false)); assert_eq!(wirklich(&n, Einzug), (Einzug, false)); let f = faehigkeiten(&mut n); assert!(f.glas.is_some() && f.einzug.is_some());
    }
    #[test] fn fehlende_quelle() {
        use Quelle::*; let leer = BTreeMap::new(); let f = |quellen: &[&str], q| fehlt(&nach(quellen), q, &leer); for q in [Einzug, Beidseitig] { assert_eq!(f(&["Flatbed", "Transparency Unit"], q), Some(if q == Einzug { Fehler::KeinEinzug } else { Fehler::KeinDuplex })) }
        assert_eq!((f(&["Flatbed"], Glas), f(&["Flatbed", "ADF"], Einzug), f(&["Flatbed", "ADF", "Duplex"], Beidseitig), f(&["Flatbed", "ADF"], Beidseitig)), (None, None, None, Some(Fehler::KeinDuplex)));
        // Duplex als eigene Einstellung, auch wenn sie gerade nicht setzbar ist
        let mut n = nach(&["Flatbed", "ADF"]); n.o.push(Option_ { setzbar: false, ..o("adf-mode", Art::Text, worte(&["Simplex", "Duplex"])) }); assert_eq!(fehlt(&n, Beidseitig, &leer), None);
        // Ohne wählbare Quelle, oder im Profil selber eingestellt
        let mut n = nach(&[]); n.o.remove(0); assert_eq!((fehlt(&n, Einzug, &leer), fehlt(&n, Beidseitig, &leer)), (None, None)); let eigen = BTreeMap::from([("source".to_owned(), "Sonderzufuhr".to_owned())]); assert_eq!((fehlt(&nach(&["Flatbed", "Sonderzufuhr"]), Einzug, &eigen), fehlt(&nach(&["Flatbed", "Sonderzufuhr"]), Beidseitig, &eigen)), (None, None));
    }
    #[test] fn unter_neuer_kennung() {
        let g = |a: &str, m: &str, d: &str| [a.to_owned(), "Brother".into(), m.into(), d.into()]; let v = [g("airscan:w0:Brother MFC", "Brother MFC", "ip=10.0.0.5"), g("airscan:e1:Brother MFC", "Brother MFC", "ip=10.0.0.5"), g("epsonds:libusb:001:009", "ES-500W", "x"), g("genesys:libusb:001:002", "LiDE 210", "x"), g("genesys:libusb:001:003", "LiDE 210", "x")]; let f = |id: &str, n: &str| wiederfinden(&v, id, n).map(|g| g[0].as_str());
        assert_eq!(f("airscan:e0:Brother MFC", ""), Some("airscan:e1:Brother MFC")); assert_eq!(f("airscan:w7:Brother MFC", "x"), Some("airscan:w0:Brother MFC")); assert_eq!(f("epsonds:libusb:001:004", "ES-500W (epsonds)"), Some("epsonds:libusb:001:009"));
        // Zwei gleiche: keines raten. Anderer Treiber oder anderes Modell: nicht dasselbe Gerät
        assert_eq!(f("genesys:libusb:001:007", "LiDE 210 (genesys)"), None); assert_eq!(f("epson2:libusb:001:004", "ES-500W (epson2)"), None); assert_eq!(f("epsonds:libusb:001:004", "ES-400 (epsonds)"), None); assert_eq!(f("airscan:e0:HP", ""), None);
    }
    #[test] fn namen_und_adressen() { let g = |a: &str, d: &str| [a.into(), "HP".into(), "X1".into(), d.into()]; assert_eq!(anzeigename(&g("escl:http://10.0.0.5:80", "")), "HP X1 (escl:http://10.0.0.5:80)"); assert_eq!(ips(&g("escl:http://10.0.0.5:80", "")), ["10.0.0.5"]); assert_eq!(ips(&g("escl:https://[fe80::1]:443", "")), ["fe80::1"]); assert_eq!(ips(&g("escl:http://localhost:60000", "")), ["127.0.0.1"]); assert_eq!(ips(&g("airscan:e0:X", "ip=1.2.3.4, ::1")), ["1.2.3.4", "::1"]); assert!(ips(&g("test:0", "")).is_empty());
        let v = doppelte_weg(vec![g("escl:http://10.0.0.5:80", ""), g("escl:http://10.0.0.9:80", ""), g("airscan:e0:HP X2", "ip=10.0.0.5"), g("test:0", "")].into_iter().zip(["a", "b", "c", "d"]).map(|(mut g, m)| { g[2] = m.into(); g }).collect()); assert_eq!(v.iter().map(|g| g[0].as_str()).collect::<Vec<_>>(), ["escl:http://10.0.0.9:80", "airscan:e0:HP X2", "test:0"]); assert_eq!(anzeigename(&g("test:0", "")), "X1 (test)"); assert!(nur("../x").is_none()); }
    #[test] fn zu_grosse_bilder() { let f = |zeilen| CForm { art: 1, letzte: 1, byte_zeile: 60_000, punkte: 20_000, zeilen, tiefe: 8 }; assert!(!zu_gross(&f(20_000), 0) && zu_gross(&f(20_001), 0)); assert!(!zu_gross(&f(-1), 60_000 * 20_000) && zu_gross(&f(-1), 60_000 * 20_001)); assert!(matches!(fehler(ZU_GROSS), Fehler::Anders(t) if !t.starts_with("SANE"))) }
    #[test] fn rahmen() { let f = CForm { art: 0, letzte: 1, byte_zeile: 3, punkte: 9, zeilen: 2, tiefe: 1 }; let b = einrahmen(&f, &[0x80, 0x80, 0, 0, 0, 0]).unwrap(); assert!(b.sw && b.px[0] == 0 && b.px[8] == 0 && b.px[1] == 255); let f = CForm { art: 1, letzte: 1, byte_zeile: 8, punkte: 2, zeilen: 1, tiefe: 8 }; assert_eq!(einrahmen(&f, &[1, 2, 3, 4, 5, 6, 9, 9]).unwrap().px, [1, 2, 3, 4, 5, 6]); }
}
