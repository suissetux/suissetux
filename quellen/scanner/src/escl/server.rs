// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Freigabe: angeschlossene Scanner im Netz als eSCL-Geräte anbieten (NAPS2.Escl.Server, NAPS2.Sdk/Remoting/Server).
//! Kleiner HTTP/1.1-Server mit festen Grenzen für Anfragen, Verbindungen und Aufträge; läuft nur, wenn etwas freigegeben ist.
use super::{KOPF, RAUM, Regel, fehler_xml, schuetzen}; use crate::{pdf, profil::*, scannen::{Blatt, Meldung}, umwandlung::alle}; use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, VecDeque}, io::{BufRead, BufReader, Read, Write}, net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream}, os::fd::AsRawFd, sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Condvar, Mutex}, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)] #[serde(default)] pub struct Freigabe { pub name: String, pub geraet: Geraet, pub port: u16, pub tls: u16, /** was das Gerät kann, falls bekannt */ #[serde(skip)] pub kann: Option<Faehig> }
pub type Scan = Arc<dyn Fn(&Profil, &Arc<AtomicBool>, &mut dyn FnMut(Meldung)) -> Result<(), Fehler> + Send + Sync>;
/// Gleichbleibende Kennung je Gerät und Rechner
pub fn uuid(f: &Freigabe, instanz: &str) -> String { let h = Sha256::digest(format!("{};{};{};{instanz}", f.geraet.treiber.name(), f.geraet.id, f.name)); let h: String = h[..16].iter().map(|b| format!("{b:02x}")).collect(); format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]) }

const GROESSTE: u32 = 5000; const HTTP_VERBINDUNGEN: usize = 32; const SYMBOL: &[u8] = include_bytes!("../../../symbole/bilder/kiesel/scanner/suiscanner-128.png");
#[derive(Clone, Copy, PartialEq, Debug)] enum Zustand { Processing, Completed, Aborted, Canceled }
struct Innen { zustand: Zustand, blaetter: VecDeque<Arc<Vec<u8>>>, gescannt: usize, abgeholt: usize, seite: usize, anteil: f32, ende: bool, fehler: Option<Fehler>, letzte: Instant }
struct Auftrag { id: String, format: &'static str, ab: Arc<AtomicBool>, i: Mutex<Innen>, neu: Condvar, holen: Mutex<()> }
impl Auftrag {
    fn mit<T>(&self, f: impl FnOnce(&mut Innen) -> T) -> T { let mut i = self.i.lock().unwrap(); let r = f(&mut i); self.neu.notify_all(); r }
    fn abbrechen(&self) { self.ab.store(true, Ordering::Relaxed); self.mit(|i| { if i.zustand == Zustand::Processing { i.zustand = Zustand::Canceled } i.letzte = Instant::now() }) }
    /// Höchstens vier Seiten vorhalten, damit ein langsamer Empfänger den Speicher nicht füllt
    fn ablegen(&self, d: Vec<u8>) { let mut i = self.i.lock().unwrap(); while i.blaetter.len() >= 4 && !self.ab.load(Ordering::Relaxed) { i = self.neu.wait_timeout(i, Duration::from_millis(200)).unwrap().0 } i.blaetter.push_back(Arc::new(d)); i.letzte = Instant::now(); self.neu.notify_all() }
}
struct Kasten { f: Freigabe, uuid: String, port: u16, tls: u16, regel: Regel, scan: Scan, auftraege: Mutex<Vec<Arc<Auftrag>>>, belegt: Arc<AtomicBool>, verbindungen: AtomicUsize }
impl Kasten {
    fn auftrag(&self, id: &str) -> Option<Arc<Auftrag>> { self.auftraege.lock().unwrap().iter().find(|a| a.id == id).cloned() }
    fn aufraeumen(&self) { self.auftraege.lock().unwrap().retain(|a| { let i = a.i.lock().unwrap(); let alt = i.letzte.elapsed(); let weg = i.ende && i.zustand != Zustand::Processing && alt > Duration::from_secs(60) || alt > Duration::from_secs(300); if weg { a.ab.store(true, Ordering::Relaxed) } !weg }) }
    fn adresse(&self, tls: bool, was: &str) -> String { format!("http{}://suiscanner-{}.local.:{}/eSCL/{was}", if tls { "s" } else { "" }, self.uuid, if tls { self.tls } else { self.port }) }
    /// Glas, Einzug, beidseitig; was nicht bekannt ist, wird angeboten
    fn quellen(&self) -> (bool, bool, bool) { self.f.kann.as_ref().map(|k| (k.glas.is_some(), k.einzug.is_some(), k.beidseitig.is_some())).filter(|k| *k != (false, false, false)).unwrap_or((true, true, true)) }
    fn angaben(&self) -> String {
        let stufen: String = DPI.iter().map(|d| format!("<scan:DiscreteResolution><scan:XResolution>{d}</scan:XResolution><scan:YResolution>{d}</scan:YResolution></scan:DiscreteResolution>")).collect(); let formate: String = ["pwg:DocumentFormat", "scan:DocumentFormatExt"].iter().flat_map(|n| ["application/pdf", "image/jpeg", "image/png"].map(|f| format!("<{n}>{f}</{n}>"))).collect();
        let ein = format!("<scan:MinWidth>1</scan:MinWidth><scan:MaxWidth>{GROESSTE}</scan:MaxWidth><scan:MinHeight>1</scan:MinHeight><scan:MaxHeight>{GROESSTE}</scan:MaxHeight><scan:MaxScanRegions>1</scan:MaxScanRegions><scan:SettingProfiles><scan:SettingProfile><scan:ColorModes><scan:ColorMode>BlackAndWhite1</scan:ColorMode><scan:ColorMode>Grayscale8</scan:ColorMode><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes><scan:DocumentFormats>{formate}</scan:DocumentFormats><scan:SupportedResolutions><scan:DiscreteResolutions>{stufen}</scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles>"); let tls = self.regel.server_nur_https; let (glas, einseitig, beidseitig) = self.quellen(); let wenn = |ja: bool, t: String| if ja { t } else { String::new() };
        let glas = wenn(glas, format!("<scan:Platen><scan:PlatenInputCaps>{ein}</scan:PlatenInputCaps></scan:Platen>")); let einzug = wenn(einseitig || beidseitig, format!("<scan:Adf>{}{}</scan:Adf>", wenn(einseitig, format!("<scan:AdfSimplexInputCaps>{ein}</scan:AdfSimplexInputCaps>")), wenn(beidseitig, format!("<scan:AdfDuplexInputCaps>{ein}</scan:AdfDuplexInputCaps>"))));
        format!("{KOPF}<scan:ScannerCapabilities {RAUM}><pwg:Version>2.6</pwg:Version><pwg:MakeAndModel>{}</pwg:MakeAndModel><pwg:SerialNumber/><scan:Manufacturer/><scan:UUID>{}</scan:UUID><scan:AdminURI>{}</scan:AdminURI><scan:IconURI>{}</scan:IconURI><scan:Naps2Extensions>Progress;ErrorDetails;ShortTimeout;AnyDpi</scan:Naps2Extensions>{glas}{einzug}<scan:CompressionFactorSupport><scan:Min>0</scan:Min><scan:Max>100</scan:Max><scan:Normal>75</scan:Normal><scan:Step>1</scan:Step></scan:CompressionFactorSupport></scan:ScannerCapabilities>", schuetzen(&self.f.name), self.uuid, self.adresse(tls, "admin"), self.adresse(tls, "icon.png"))
    }
    fn stand(&self) -> String {
        let belegt = self.belegt.load(Ordering::Relaxed); let mut l: Vec<_> = self.auftraege.lock().unwrap().iter().map(|a| { let i = a.i.lock().unwrap(); (i.letzte.elapsed().as_secs_f64(), format!("<scan:JobInfo><pwg:JobUri>/eSCL/ScanJobs/{0}</pwg:JobUri><pwg:JobUuid>{0}</pwg:JobUuid><scan:Age>{1}</scan:Age><pwg:ImagesCompleted>{2}</pwg:ImagesCompleted><pwg:ImagesToTransfer>{3}</pwg:ImagesToTransfer><pwg:JobState>{4:?}</pwg:JobState><pwg:JobStateReasons><pwg:JobStateReason>{5}</pwg:JobStateReason></pwg:JobStateReasons></scan:JobInfo>", a.id, i.letzte.elapsed().as_secs() + 1, i.abgeholt, i.gescannt.saturating_sub(i.abgeholt), i.zustand, if i.zustand == Zustand::Processing { "JobScanning" } else { "JobCompletedSuccessfully" })) }).collect(); l.sort_by(|a, b| a.0.total_cmp(&b.0));
        format!("{KOPF}<scan:ScannerStatus {RAUM}><pwg:Version>2.6</pwg:Version><pwg:State>{}</pwg:State>{}<scan:Jobs>{}</scan:Jobs></scan:ScannerStatus>", if belegt { "Processing" } else { "Idle" }, if self.quellen() == (true, false, false) { "" } else if belegt { "<scan:AdfState>ScannerAdfProcessing</scan:AdfState>" } else { "<scan:AdfState>ScannerAdfLoaded</scan:AdfState>" }, l.into_iter().map(|x| x.1).collect::<String>())
    }
    fn neuer(self: &Arc<Self>, w: Vec<u8>) -> Result<String, u16> {
        let (p, format) = wunsch(&w, &self.f.geraet).ok_or(400u16)?; self.aufraeumen(); if self.auftraege.lock().unwrap().len() >= 50 || self.belegt.swap(true, Ordering::SeqCst) { return Err(503) }
        let a = Arc::new(Auftrag { id: crate::ablage::einmalig(), format, ab: Arc::new(AtomicBool::new(false)), neu: Condvar::new(), holen: Mutex::new(()), i: Mutex::new(Innen { zustand: Zustand::Processing, blaetter: VecDeque::new(), gescannt: 0, abgeholt: 0, seite: 1, anteil: 0., ende: false, fehler: None, letzte: Instant::now() }) }); self.auftraege.lock().unwrap().push(a.clone()); let (id, k) = (a.id.clone(), self.clone());
        // Gibt den Scanner in jedem Fall wieder frei, auch wenn beim Scannen etwas abstürzt; sonst hiesse es bis zum Neustart „besetzt“
        struct Ende(Arc<Kasten>, Arc<Auftrag>); impl Drop for Ende { fn drop(&mut self) { let mut i = self.1.i.lock().unwrap_or_else(|e| e.into_inner()); if !i.ende { self.0.belegt.store(false, Ordering::SeqCst); i.fehler = Some(Fehler::Anders("abgestürzt".into())); i.ende = true; i.letzte = Instant::now(); self.1.neu.notify_all() } } }
        let ende = Ende(self.clone(), a.clone()); std::thread::spawn(move || {
            let _ende = ende; let mut pdf = pdf::Schreiber::neu(pdf::Norm::Normal); let mut n = 0; let mut schlecht = None;
            let r = (k.scan)(&p, &a.ab, &mut |m| match m { Meldung::Seite(s) => a.mit(|i| { i.seite = s; i.anteil = 0. }), Meldung::Anteil(x) => a.mit(|i| i.anteil = x), Meldung::Blatt(b) => match kodieren(*b, &p, format) { Ok(d) => { n += 1; match d { Gut::Seite(b) => if let Err(e) = pdf.seite(b) { schlecht = Some(e) }, Gut::Datei(d) => a.ablegen(d) } a.mit(|i| { i.gescannt += 1; i.letzte = Instant::now() }) } Err(e) => schlecht = Some(e) }, _ => {} }); let mut r = match schlecht { Some(e) => Err(Fehler::Anders(e)), None => r };
            // Auch nach einem Stau: Die Seiten davor gehören dem Empfänger, der Fehler kommt danach
            if format == PDF && n > 0 { match pdf.fertig(&Default::default(), &Default::default()) { Ok(d) => a.ablegen(d), Err(e) => r = r.and(Err(Fehler::Anders(e))) } } k.belegt.store(false, Ordering::SeqCst); a.mit(|i| { i.fehler = r.err(); i.ende = true; i.letzte = Instant::now() })
        }); Ok(id)
    }
}
const PDF: &str = "application/pdf"; enum Gut { Seite(pdf::Blatt), Datei(Vec<u8>) }
fn kodieren(b: Blatt, p: &Profil, format: &str) -> Result<Gut, String> { let b = alle(b.bild, &b.schritte); Ok(match format { PDF => Gut::Seite(pdf::Blatt { inhalt: pdf::Inhalt::Bild(pdf::kodieren(b, p.guete, p.max_guete, true)?), masse: None, text: None }), "image/png" => Gut::Datei(b.png()?), _ => Gut::Datei(b.jpeg(p.guete)?) }) }
fn wunsch(d: &[u8], g: &Geraet) -> Option<(Profil, &'static str)> {
    let t = String::from_utf8_lossy(d); let d = super::xml(&t)?; let w = d.root_element(); if w.tag_name().name() != "ScanSettings" { return None } let ueberall = |n: &str| w.descendants().find(|k| k.tag_name().name() == n).and_then(|k| k.text()).map(|t| t.trim().to_owned()); let z = |n: &str| ueberall(n).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    let format = match ueberall("DocumentFormatExt").or(ueberall("DocumentFormat")).as_deref() { Some("image/png") => "image/png", Some(PDF) => PDF, _ => "image/jpeg" }; let (b, h, x) = (z("Width").min(GROESSTE * 4), z("Height").min(GROESSTE * 40), z("XOffset")); let quelle = match (ueberall("InputSource").as_deref(), ueberall("Duplex").as_deref()) { (Some("Feeder"), Some("true" | "1")) => Quelle::Beidseitig, (Some("Feeder"), _) => Quelle::Einzug, _ => Quelle::Glas };
    let lage = if x == 0 || b >= GROESSTE { Lage::Rechts } else { match x as f64 / (GROESSTE - b) as f64 { f if f <= 0.25 => Lage::Rechts, f if f >= 0.75 => Lage::Links, _ => Lage::Mitte } }; let dpi = z("XResolution").max(z("YResolution")); let dpi = if dpi == 0 { 300 } else { dpi.clamp(50, 9600) };
    Some((Profil { geraet: Some(g.clone()), quelle, tiefe: match ueberall("ColorMode").as_deref() { Some("BlackAndWhite1") => Tiefe::Sw, Some("Grayscale8" | "Grayscale16") => Tiefe::Grau, _ => Tiefe::Farbe }, dpi, papier: if b > 0 && h > 0 { Papier::Eigen { name: String::new(), masse: Masse { b: b as f64 / 300., h: h as f64 / 300., einheit: Einheit::Zoll } } } else { Papier::Letter }, lage, guete: ueberall("CompressionFactor").and_then(|t| t.parse().ok()).filter(|g| *g <= 100).unwrap_or(75), max_guete: format == "image/png", ..Default::default() }, format))
}

// ---- HTTP ----
struct Anfrage { art: String, pfad: Vec<String>, wirt: String, /** von einer Webseite, nicht von einem Scanprogramm */ fremd: bool, koerper: Vec<u8> }
/// Meint der Host diesen Rechner? Namen aus dem Internet nie: Eine Webseite kann ihren eigenen Namen auf eine Adresse im Heimnetz zeigen lassen
fn hier(h: &str) -> bool {
    if let Some(r) = h.strip_prefix('[') { return r.split_once(']').is_some_and(|(a, p)| a.split('%').next().is_some_and(|a| a.parse::<Ipv6Addr>().is_ok()) && (p.is_empty() || p.starts_with(':'))) } if h.parse::<Ipv6Addr>().is_ok() { return true }
    let n = h.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase(); n.parse::<Ipv4Addr>().is_ok() || !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c)) && (!n.contains('.') || [".local", ".localdomain", ".lan", ".internal", ".home.arpa"].iter().any(|e| n.ends_with(e)))
}
fn zeile(s: &mut impl BufRead, rest: &mut u64) -> Option<String> { let mut z = vec![]; let n = s.by_ref().take(*rest).read_until(b'\n', &mut z).ok()? as u64; *rest -= n; if !z.ends_with(b"\n") { return None } Some(String::from_utf8_lossy(&z).trim_end().to_owned()) }
fn anfrage<S: Read + Write>(s: &mut BufReader<S>) -> Option<Anfrage> {
    const KOERPER: usize = 64 << 10; let mut rest = 32u64 << 10; let e = zeile(s, &mut rest)?; let mut t = e.split(' '); let (art, pfad) = (t.next()?.to_owned(), t.next()?.to_owned()); let (mut laenge, mut stuecke, mut wirt, mut fremd) = (0usize, false, String::new(), false);
    loop { let z = zeile(s, &mut rest)?; if z.is_empty() { break } let Some((k, v)) = z.split_once(':') else { continue }; let v = v.trim(); match k.to_lowercase().as_str() { "content-length" => laenge = v.parse().ok()?, "transfer-encoding" => stuecke = v.to_lowercase().contains("chunked"), "origin" => fremd = true, "host" => { fremd |= !v.is_empty() && !hier(v); if v.len() < 256 && v.chars().all(|c| c.is_ascii_alphanumeric() || ".:-_[]".contains(c)) { wirt = v.into() } } "expect" => s.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").ok()?, _ => {} } }
    let mut koerper = vec![]; if stuecke { loop { let mut r = 64; let n = usize::from_str_radix(zeile(s, &mut r)?.split(';').next()?.trim(), 16).ok()?; if n == 0 { break } if n > KOERPER - koerper.len() { return None } let a = koerper.len(); koerper.resize(a + n, 0); s.read_exact(&mut koerper[a..]).ok()?; let mut r = 8; zeile(s, &mut r)?; } } else { if laenge > KOERPER { return None } koerper.resize(laenge, 0); s.read_exact(&mut koerper).ok()? }
    Some(Anfrage { art, pfad: pfad.split('?').next()?.split('/').filter(|t| !t.is_empty()).map(Into::into).collect(), wirt, fremd, koerper })
}
fn antwort(s: &mut impl Write, k: &Kasten, code: u16, mehr: &str, d: &[u8]) -> std::io::Result<()> { let t = match code { 200 => "OK", 201 => "Created", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 500 => "Internal Server Error", _ => "Service Unavailable" }; let frei = if k.regel.server_jede_herkunft { "Access-Control-Allow-Origin: *\r\nAccess-Control-Expose-Headers: Location\r\n" } else { "" }; write!(s, "HTTP/1.1 {code} {t}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n{frei}{mehr}Content-Length: {}\r\n\r\n", d.len())?; s.write_all(d)?; s.flush() }
fn bedienen<S: Read + Write>(s: S, k: &Arc<Kasten>, tls: bool) -> std::io::Result<()> {
    let mut s = BufReader::new(s); let Some(a) = anfrage(&mut s) else { return antwort(s.get_mut(), k, 400, "", b"") }; let s = s.get_mut(); let p: Vec<&str> = a.pfad.iter().map(|p| p.as_str()).collect(); const XML: &str = "Content-Type: text/xml; charset=utf-8\r\n"; if a.fremd && !k.regel.server_jede_herkunft { return antwort(s, k, 403, "", b"") }
    match (a.art.as_str(), &p[..]) {
        ("GET", ["eSCL", "ScannerCapabilities"]) => antwort(s, k, 200, XML, k.angaben().as_bytes()), ("GET", ["eSCL", "ScannerStatus"]) => antwort(s, k, 200, XML, k.stand().as_bytes()), ("GET", ["eSCL", "icon.png"]) => antwort(s, k, 200, "Content-Type: image/png\r\n", SYMBOL),
        ("GET", ["eSCL", "admin"]) => { let n = k.auftraege.lock().unwrap().len(); let name = schuetzen(&k.f.name); antwort(s, k, 200, "Content-Type: text/html; charset=utf-8\r\n", format!("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{name}</title></head><body><h1>{name}</h1><p>Shared by Sui-Scanner</p><ul><li>UUID: {}</li><li>Active jobs: {n}</li></ul></body></html>", k.uuid).as_bytes()) }
        ("POST", ["eSCL", "ScanJobs"]) => match k.neuer(a.koerper) { Ok(id) => { let o = if a.wirt.is_empty() { String::new() } else { format!("http{}://{}", if tls { "s" } else { "" }, a.wirt) }; antwort(s, k, 201, &format!("Location: {o}/eSCL/ScanJobs/{id}\r\n"), b"") } Err(c) => antwort(s, k, c, "", b"") },
        ("DELETE", ["eSCL", "ScanJobs", id]) => match k.auftrag(id) { Some(a) if a.i.lock().unwrap().zustand == Zustand::Processing => { a.abbrechen(); antwort(s, k, 200, "", b"") } _ => antwort(s, k, 404, "", b"") },
        ("GET", ["eSCL", "ScanJobs", id, "ErrorDetails"]) => match k.auftrag(id) { Some(a) => { let f = a.i.lock().unwrap().fehler.as_ref().map(fehler_xml).unwrap_or_default(); antwort(s, k, 200, XML, f.as_bytes()) } None => antwort(s, k, 404, "", b"") },
        ("GET", ["eSCL", "ScanJobs", id, "Progress"]) => match k.auftrag(id) { Some(a) if a.i.lock().unwrap().zustand == Zustand::Processing => fortschritt(s, &a), _ => antwort(s, k, 404, "", b"") }, ("GET", ["eSCL", "ScanJobs", id, "NextDocument"]) => match k.auftrag(id) { Some(a) => blatt(s, k, &a), None => antwort(s, k, 404, "", b"") }, ("GET", _) => antwort(s, k, 404, "", b""), _ => antwort(s, k, 405, "", b""),
    }
}
/// Je Zeile eine Zahl zwischen 0 und 1, bis die Seite fertig ist
fn fortschritt(s: &mut impl Write, a: &Auftrag) -> std::io::Result<()> {
    write!(s, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n")?; s.flush()?; let (seite, mut alt) = { let i = a.i.lock().unwrap(); (i.gescannt, -1f32) };
    loop { let (x, aus) = { let i = a.i.lock().unwrap(); let i = if i.anteil == alt { a.neu.wait_timeout(i, Duration::from_millis(500)).unwrap().0 } else { i }; (i.anteil, i.ende || i.gescannt > seite || i.zustand != Zustand::Processing) }; if x != alt { alt = x; let z = format!("{x}\n"); write!(s, "{:x}\r\n{z}\r\n", z.len())?; s.flush()? } if aus { break } } write!(s, "0\r\n\r\n")?; s.flush()
}
fn blatt(s: &mut impl Write, k: &Kasten, a: &Auftrag) -> std::io::Result<()> {
    let _nur = a.holen.lock().unwrap(); let bis = Instant::now() + Duration::from_secs(1); let d = { let mut i = a.i.lock().unwrap(); loop { match i.zustand { Zustand::Processing => {} Zustand::Aborted => { drop(i); return antwort(s, k, 500, "", b"") } _ => { drop(i); return antwort(s, k, 404, "", b"") } } if let Some(d) = i.blaetter.front() { break Some(d.clone()) } if i.ende { let f = i.fehler.is_some(); i.zustand = if f { Zustand::Aborted } else { Zustand::Completed }; i.letzte = Instant::now(); drop(i); return antwort(s, k, if f { 500 } else { 404 }, "", b"") } let r = bis.saturating_duration_since(Instant::now()); if r.is_zero() { break None } i = a.neu.wait_timeout(i, r).unwrap().0 } };
    let Some(d) = d else { return antwort(s, k, 503, "Retry-After: 2\r\n", b"") }; antwort(s, k, 200, &format!("Content-Type: {}\r\nContent-Location: /eSCL/ScanJobs/{}/1\r\n", a.format, a.id), &d)?; a.mit(|i| { i.blaetter.pop_front(); i.abgeholt = if a.format == PDF { i.gescannt } else { i.abgeholt + 1 }; i.letzte = Instant::now() }); Ok(())
}

// ---- Start und Ende ----
pub struct Server { halt: Arc<AtomicBool>, mdns: Option<mdns_sd::ServiceDaemon>, faeden: Vec<std::thread::JoinHandle<()>>, /** Name, Anschluss ohne und mit Verschlüsselung */ pub offen: Vec<(String, u16, u16)>, kaesten: Vec<Arc<Kasten>> }
fn horchen(port: u16) -> Option<(TcpListener, u16)> { let lokal = super::NUR_LOKAL.load(Ordering::Relaxed); let mut p = port; for n in 0..6 { if p == 0 || n > 0 { let mut z = [0u8; 2]; let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut z)); p = 10_001 + u16::from_ne_bytes(z) % 9_999 } let l = if lokal { TcpListener::bind((Ipv4Addr::LOCALHOST, p)) } else { TcpListener::bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), p)).or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, p))) }; if let Ok(l) = l { return Some((l, p)) } } None }
/// Schlüsseltausch mit X25519 und ML-KEM zusammen (Post-Quanten); wer das nicht kann, bekommt X25519 oder P-256
#[allow(deprecated)]
fn tls_einstellung() -> Option<Arc<rustls::ServerConfig>> { let k = rcgen::generate_simple_self_signed(vec!["suiscanner.local".into()]).ok()?; let c = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().ok()?.with_no_client_auth().with_single_cert(vec![k.cert.der().clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(k.signing_key.serialize_der().into())).ok()?; Some(Arc::new(c)) }
impl Server {
    pub fn starten(l: &[Freigabe], instanz: &str, r: Regel, scan: Scan) -> Result<Self, String> {
        let mut s = Self { halt: Arc::new(AtomicBool::new(false)), mdns: super::mdns(), faeden: vec![], offen: vec![], kaesten: vec![] }; let tls = if r.server_ohne_https { None } else { tls_einstellung() }; if r.server_nur_https && tls.is_none() { return Err("kein Zertifikat für die verschlüsselte Freigabe".into()) }
        for f in l {
            let http = if r.server_nur_https { None } else { horchen(f.port) }; let https = tls.as_ref().and_then(|t| Some((horchen(f.tls)?, t.clone()))); if http.is_none() && https.is_none() { return Err(format!("{}: kein Anschluss frei", f.name)) }
            let k = Arc::new(Kasten { uuid: uuid(f, instanz), f: f.clone(), port: http.as_ref().map_or(0, |h| h.1), tls: https.as_ref().map_or(0, |h| h.0.1), regel: r, scan: scan.clone(), auftraege: Mutex::default(), belegt: Arc::default(), verbindungen: AtomicUsize::new(0) }); s.offen.push((f.name.clone(), k.port, k.tls)); s.kaesten.push(k.clone());
            for (l, tls) in http.map(|h| (h.0, None)).into_iter().chain(https.map(|h| (h.0.0, Some(h.1)))) { let (k, halt) = (k.clone(), s.halt.clone()); s.faeden.push(std::thread::spawn(move || annehmen(l, tls, k, halt))) }
            if let Some(m) = &s.mdns { for (p, sicher) in [(k.port, false), (k.tls, true)] { if p > 0 { anmelden(m, &k, p, sicher) } } }
        } Ok(s)
    }
    pub fn aktiv(&self) -> bool { self.kaesten.iter().any(|k| k.belegt.load(Ordering::Relaxed)) }
}
impl Drop for Server { fn drop(&mut self) { self.halt.store(true, Ordering::Relaxed); for k in &self.kaesten { for a in k.auftraege.lock().unwrap().iter() { a.abbrechen() } } if let Some(r) = self.mdns.take().and_then(|m| m.shutdown().ok()) { let _ = r.recv_timeout(Duration::from_secs(1)); } for f in self.faeden.drain(..) { let _ = f.join(); } } }
fn anmelden(m: &mdns_sd::ServiceDaemon, k: &Kasten, port: u16, tls: bool) {
    let mut name: String = k.f.name.chars().filter(|c| !c.is_control()).collect(); while name.len() > 63 { name.pop(); } let ty: String = name.clone(); let p: BTreeMap<String, String> = [("txtvers", "1".into()), ("Vers", "2.0".into()), ("representation", k.adresse(tls, "icon.png")), ("adminurl", k.adresse(tls, "admin")), ("rs", "eSCL".into()), ("ty", ty), ("pdl", "application/pdf,image/jpeg,image/png".into()), ("uuid", k.uuid.clone()), ("cs", "color,grayscale,binary".into()), ("is", "platen".into()), ("duplex", "F".into())].into_iter().map(|(a, b)| (a.to_owned(), b)).collect(); let p: std::collections::HashMap<_, _> = p.into_iter().collect();
    let lokal = super::NUR_LOKAL.load(Ordering::Relaxed); if let Ok(i) = mdns_sd::ServiceInfo::new(super::ARTEN[tls as usize], &name, &format!("suiscanner-{}.local.", k.uuid), if lokal { "127.0.0.1" } else { "" }, port, p) { let _ = m.register(if lokal { i } else { i.enable_addr_auto() }); }
}
/// Gibt den Platz einer Verbindung auch dann frei, wenn ihr Faden abbricht
struct Platz<'a>(&'a AtomicUsize);
impl Drop for Platz<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }
fn annehmen(l: TcpListener, tls: Option<Arc<rustls::ServerConfig>>, k: Arc<Kasten>, halt: Arc<AtomicBool>) {
    let _ = l.set_nonblocking(true); let mut p = libc::pollfd { fd: l.as_raw_fd(), events: libc::POLLIN, revents: 0 }; let mut n = 0u32;
    while !halt.load(Ordering::Relaxed) {
        // Alle 250 ms nachsehen, ob Schluss ist
        unsafe { libc::poll(&mut p, 1, 250); } n += 1; if n.is_multiple_of(40) { k.aufraeumen() } let Ok((s, _)) = l.accept() else { continue }; if k.verbindungen.fetch_add(1, Ordering::SeqCst) >= HTTP_VERBINDUNGEN { k.verbindungen.fetch_sub(1, Ordering::SeqCst); continue }
        let (k, tls) = (k.clone(), tls.clone()); std::thread::spawn(move || { let _frei = Platz(&k.verbindungen); let _ = verbindung(s, tls, &k); });
    }
}
fn verbindung(s: TcpStream, tls: Option<Arc<rustls::ServerConfig>>, k: &Arc<Kasten>) -> std::io::Result<()> {
    s.set_nonblocking(false)?; s.set_nodelay(true)?; s.set_read_timeout(Some(Duration::from_secs(20)))?; s.set_write_timeout(Some(Duration::from_secs(60)))?; let Some(t) = tls else { return bedienen(s, k, false) };
    let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(t).map_err(std::io::Error::other)?, s); bedienen(&mut t, k, true)?; t.conn.send_close_notify(); t.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Neue Gegenstellen bekommen Post-Quanten, alte weiterhin eine Verbindung
    #[test] fn schluesseltausch() {
        use rustls::{NamedGroup as N, ProtocolVersion as V, crypto::aws_lc_rs::{default_provider, kx_group as g}};
        let tausch = |gruppen: Vec<&'static dyn rustls::crypto::SupportedKxGroup>, fassung: &'static rustls::SupportedProtocolVersion| {
            let s = tls_einstellung().unwrap(); let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(); let a = l.local_addr().unwrap(); let f = std::thread::spawn(move || { let (mut t, _) = l.accept().unwrap(); let mut c = rustls::ServerConnection::new(s).unwrap(); while c.is_handshaking() { c.complete_io(&mut t).unwrap(); } });
            #[derive(Debug)] struct Jedes; impl rustls::client::danger::ServerCertVerifier for Jedes {
                fn verify_server_cert(&self, _: &rustls::pki_types::CertificateDer<'_>, _: &[rustls::pki_types::CertificateDer<'_>], _: &rustls::pki_types::ServerName<'_>, _: &[u8], _: rustls::pki_types::UnixTime) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> { Ok(rustls::client::danger::ServerCertVerified::assertion()) }
                fn verify_tls12_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> { Ok(rustls::client::danger::HandshakeSignatureValid::assertion()) }
                fn verify_tls13_signature(&self, m: &[u8], c: &rustls::pki_types::CertificateDer<'_>, d: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> { self.verify_tls12_signature(m, c, d) }
                fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> { default_provider().signature_verification_algorithms.supported_schemes() }
            }
            let p = rustls::crypto::CryptoProvider { kx_groups: gruppen, ..default_provider() }; let k = rustls::ClientConfig::builder_with_provider(Arc::new(p)).with_protocol_versions(&[fassung]).unwrap().dangerous().with_custom_certificate_verifier(Arc::new(Jedes)).with_no_client_auth();
            let mut c = rustls::ClientConnection::new(Arc::new(k), "suiscanner.local".try_into().unwrap()).unwrap(); let mut t = TcpStream::connect(a).unwrap(); while c.is_handshaking() { c.complete_io(&mut t).unwrap(); } f.join().unwrap(); (c.protocol_version().unwrap(), c.negotiated_key_exchange_group().unwrap().name())
        };
        assert_eq!(tausch(default_provider().kx_groups, &rustls::version::TLS13), (V::TLSv1_3, N::X25519MLKEM768)); assert_eq!(tausch(vec![g::X25519], &rustls::version::TLS13), (V::TLSv1_3, N::X25519)); assert_eq!(tausch(vec![g::SECP256R1], &rustls::version::TLS12), (V::TLSv1_2, N::secp256r1));
    }
    #[test] fn wuensche() { let g = Geraet::default(); let x = |f: &str, x: u32| format!("<s:ScanSettings xmlns:s=\"a\"><s:Width>2480</s:Width><s:Height>3508</s:Height><s:XOffset>{x}</s:XOffset><s:InputSource>Feeder</s:InputSource><s:Duplex>true</s:Duplex><s:ColorMode>Grayscale8</s:ColorMode><s:XResolution>200</s:XResolution><s:DocumentFormat>{f}</s:DocumentFormat></s:ScanSettings>"); let (p, f) = wunsch(x(PDF, 2520).as_bytes(), &g).unwrap(); assert_eq!((p.quelle, p.tiefe, p.dpi, p.lage, f), (Quelle::Beidseitig, Tiefe::Grau, 200, Lage::Links, PDF)); assert_eq!(wunsch(x("x", 1260).as_bytes(), &g).unwrap().0.lage, Lage::Mitte); assert!(wunsch(b"<a>", &g).is_none()); assert!(wunsch(format!("<!DOCTYPE s>{}", x(PDF, 0)).as_bytes(), &g).is_some() && wunsch(format!("<!DOCTYPE s [<!ENTITY a \"b\">]>{}", x(PDF, 0)).as_bytes(), &g).is_none()); }
    fn kasten(regel: Regel, kann: Option<Faehig>) -> Arc<Kasten> { kasten_mit(regel, kann, Arc::new(|_, _, _| Ok(()))) }
    fn kasten_mit(regel: Regel, kann: Option<Faehig>, scan: Scan) -> Arc<Kasten> { Arc::new(Kasten { f: Freigabe { kann, ..Default::default() }, uuid: "u".into(), port: 1, tls: 0, regel, scan, auftraege: Mutex::default(), belegt: Arc::default(), verbindungen: AtomicUsize::new(0) }) }
    /// Webseiten kommen nicht an die Freigabe, Scanprogramme mit jeder Schreibweise der Adresse schon
    #[test] fn fremde_herkunft() {
        // Ein leerer Auftrag gibt 400, sobald er überhaupt gelesen wird
        let frage = |jede: bool, kopf: &str| { let t = format!("POST /eSCL/ScanJobs HTTP/1.1\r\n{kopf}Content-Length: 1\r\n\r\nx"); let n = t.len(); let mut c = std::io::Cursor::new(t.into_bytes()); bedienen(&mut c, &kasten(Regel { server_jede_herkunft: jede, ..Default::default() }, None), false).unwrap(); String::from_utf8_lossy(&c.into_inner()[n..]).split(' ').nth(1).unwrap().to_owned() };
        for h in ["192.168.1.5", "192.168.1.5:9801", "[fe80::1]:9801", "[fe80::1%25en0]:9801", "[::1]", "::1", "localhost", "LOCALHOST:9801", "suiscanner-1-2.local.:9801", "Rechner.local", "rechner:9801", "rechner.home.arpa:9801", ""] { assert_eq!(frage(false, &format!("Host: {h}\r\n")), "400", "{h}") } assert_eq!(frage(false, ""), "400");
        for h in ["example.org", "example.org:9801", "rechner.example.org.", "192.168.1.5.example.org", "local.example.org:9801", "[::1].example.org", "a\"b", "."] { assert_eq!(frage(false, &format!("Host: {h}\r\n")), "403", "{h}"); assert_eq!(frage(true, &format!("Host: {h}\r\n")), "400", "{h}") }
        for o in ["https://example.org", "null"] { let k = format!("Host: 192.168.1.5\r\nOrigin: {o}\r\n"); assert_eq!((frage(false, &k), frage(true, &k)), ("403".into(), "400".into())) }
    }
    /// Stau nach zwei Seiten: Der Empfänger bekommt sie trotzdem, erst dann den Fehler
    #[test] fn pdf_trotz_stau() {
        let k = kasten_mit(Regel::default(), None, Arc::new(|_, _, m| { for _ in 0..2 { m(Meldung::Blatt(Box::new(Blatt { bild: crate::bild::tests::seite(60, 80), schritte: vec![], trennblatt: false }))) } Err(Fehler::Papierstau) })); let id = k.neuer(format!("<s:ScanSettings xmlns:s=\"a\"><s:InputSource>Feeder</s:InputSource><s:DocumentFormat>{PDF}</s:DocumentFormat></s:ScanSettings>").into_bytes()).unwrap();
        let holen = |was: &str| { let t = format!("GET /eSCL/ScanJobs/{id}/{was} HTTP/1.1\r\n\r\n"); let n = t.len(); let mut c = std::io::Cursor::new(t.into_bytes()); bedienen(&mut c, &k, false).unwrap(); let v = c.into_inner().split_off(n); let i = v.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4; (String::from_utf8_lossy(&v[9..12]).into_owned(), v[i..].to_vec()) };
        let (code, d) = holen("NextDocument"); assert_eq!(code, "200"); assert_eq!(pdf::lesen::laden(&d, None).unwrap().get_pages().len(), 2); assert_eq!(holen("NextDocument").0, "500"); assert_eq!(super::super::fehler_lesen(&String::from_utf8(holen("ErrorDetails").1).unwrap()), Some(Fehler::Papierstau));
    }
    /// Ein Flachbett bietet keinen Einzug an; ohne Angaben alles
    #[test] fn nur_was_das_geraet_hat() {
        let da = |k: Option<Faehig>| { let k = super::super::Kann::lesen(&kasten(Regel::default(), k).angaben()).unwrap().faehig(); [k.glas.is_some(), k.einzug.is_some(), k.beidseitig.is_some()] }; let x = || Some(Koennen::default());
        assert_eq!(da(None), [true; 3]); assert_eq!(da(Some(Faehig::default())), [true; 3]); assert_eq!(da(Some(Faehig { glas: x(), ..Default::default() })), [true, false, false]); assert_eq!(da(Some(Faehig { einzug: x(), beidseitig: x(), ..Default::default() })), [false, true, true]);
    }
    #[test] fn falsche_groessen() {
        let l = |t: &str| anfrage(&mut BufReader::new(std::io::Cursor::new(t.as_bytes().to_vec()))).is_none(); let kopf = "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n";
        for n in ["ffffffffffffffff", "10000", "fffffffffffffffff", "-1"] { assert!(l(&format!("{kopf}{n}\r\nx\r\n0\r\n\r\n")), "{n}"); } assert!(l("POST /a HTTP/1.1\r\nContent-Length: 18446744073709551615\r\n\r\n"));
        let z = AtomicUsize::new(1); let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _p = Platz(&z); panic!("Absicht") })); assert_eq!(z.load(Ordering::SeqCst), 0);
    }
    #[test] fn anfragen() {
        let l = |t: &str| anfrage(&mut BufReader::new(std::io::Cursor::new(t.as_bytes().to_vec()))); let a = l("POST //eSCL/ScanJobs?x HTTP/1.1\r\nHost: a:1\r\nContent-Length: 3\r\n\r\nabc").unwrap(); assert_eq!((a.pfad, a.koerper, a.wirt), (vec!["eSCL".to_owned(), "ScanJobs".into()], b"abc".to_vec(), "a:1".into())); assert_eq!(l("POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab\r\n1\r\nc\r\n0\r\n\r\n").unwrap().koerper, b"abc"); assert!(l("POST /a HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").is_none()); assert!(l(&format!("GET /{} HTTP/1.1\r\n\r\n", "x".repeat(40_000))).is_none()); assert_eq!(l("GET / HTTP/1.1\r\nHost: a\"b\r\n\r\n").unwrap().wirt, "");
        let f = Freigabe { name: "S".into(), ..Default::default() }; assert_eq!(uuid(&f, "a"), uuid(&f, "a")); assert_ne!(uuid(&f, "a"), uuid(&f, "b")); assert_eq!(uuid(&f, "a").len(), 36);
    }
}
