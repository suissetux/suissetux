// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Netzwerkscanner über eSCL („AirScan“): Suche per mDNS, Klient und Freigabe. Nachgebildet nach NAPS2.Escl und EsclScanDriver.
pub mod server;
use crate::{bild::Bild, pdf::lesen as pdf, profil::*}; use serde::{Deserialize, Serialize}; use std::{collections::{BTreeMap, HashSet}, io::{BufRead, BufReader, Read}, net::{IpAddr, Ipv6Addr}, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}, time::{Duration, Instant}};

/// Sicherheitsregeln fürs Netz; wie im Original nur in der Konfigurationsdatei einstellbar
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Regel { pub ohne_https: bool, pub nur_https: bool, pub zertifikat_pruefen: bool, pub server_ohne_https: bool, pub server_nur_https: bool, pub server_jede_herkunft: bool }

pub fn eigene_adressen() -> HashSet<String> { if_addrs::get_if_addrs().unwrap_or_default().into_iter().map(|a| a.ip().to_string()).collect() }
/// Tests suchen und melden nur auf der Schleifenschnittstelle
pub static NUR_LOKAL: AtomicBool = AtomicBool::new(false);
fn mdns() -> Option<mdns_sd::ServiceDaemon> { let d = mdns_sd::ServiceDaemon::new().ok()?; if NUR_LOKAL.load(Ordering::Relaxed) { d.disable_interface(mdns_sd::IfKind::All).ok()?; d.enable_interface(mdns_sd::IfKind::LoopbackV4).ok()?; } Some(d) }
const ARTEN: [&str; 2] = ["_uscan._tcp.local.", "_uscans._tcp.local."];

#[derive(Clone, Debug, Default, PartialEq)] pub struct Dienst { pub uuid: String, pub name: String, pub wurzel: String, pub symbol: Option<String>, pub ip: Option<IpAddr>, pub port: Option<u16>, pub tls: Option<u16> }
impl Dienst {
    fn geraet(&self, r: Regel) -> Geraet { let k = Klient::dienst(self, r); let ip = self.ip.map(|i| i.to_string()).unwrap_or_default(); Geraet { treiber: Treiber::Escl, id: self.uuid.clone(), name: if self.name.is_empty() { ip } else { format!("{} ({ip})", self.name) }, symbol: self.symbol.as_deref().filter(|s| !s.trim().is_empty()).map(|s| if s.starts_with("http://") || s.starts_with("https://") { s.into() } else { format!("{}/{}", k.basis, s.trim_start_matches('/')) }), adresse: Some(format!("{}/{}", k.basis, k.wurzel)) } }
}
/// Dienste im Netz suchen; `fund` kommt je Gerät ein- oder zweimal (nochmals, wenn die gesicherte Adresse dazukommt)
fn suchen(ab: &AtomicBool, zeit: Duration, mut fund: impl FnMut(&Dienst) -> bool) {
    let Some(d) = mdns() else { return }; let e: Vec<_> = ARTEN.iter().filter_map(|a| d.browse(a).ok()).collect(); let start = Instant::now(); let mut da: BTreeMap<String, Dienst> = BTreeMap::new();
    'a: while start.elapsed() < zeit && !ab.load(Ordering::Relaxed) {
        for e in &e { while let Ok(x) = e.try_recv() {
            let mdns_sd::ServiceEvent::ServiceResolved(s) = x else { continue }; let tls = s.get_fullname().contains("._uscans.");
            // Ohne UUID (ältere Geräte) gilt der Name des Dienstes als Kennung
            let Some(uuid) = s.get_property_val_str("uuid").filter(|u| !u.is_empty()).or_else(|| s.get_fullname().split("._uscan").next().filter(|n| !n.is_empty())).map(str::to_owned) else { continue }; let i = da.entry(uuid.clone()).or_insert_with(|| Dienst { uuid, ..Default::default() }); let vor = i.clone();
            if let Some(ip) = s.get_addresses_v4().into_iter().min().map(IpAddr::V4).or_else(|| s.get_addresses().iter().map(|a| a.to_ip_addr()).find(|a| !matches!(a, IpAddr::V6(v) if v.is_unicast_link_local()))) { i.ip = Some(ip) } let port = Some(s.get_port()); if tls { i.tls = port } else { i.port = port }
            let t = |k: &str| s.get_property_val_str(k).unwrap_or("").chars().filter(|c| !c.is_control()).take(300).collect::<String>(); if i.name.is_empty() { i.name = t("ty") } if i.wurzel.is_empty() { i.wurzel = t("rs").trim_matches('/').into() } if i.symbol.is_none() || tls { i.symbol = Some(t("representation")) } if i.ip.is_some() && *i != vor && !fund(i) { break 'a }
        } }
        std::thread::sleep(Duration::from_millis(40))
    }
    if let Ok(r) = d.shutdown() { let _ = r.recv_timeout(Duration::from_millis(500)); }
}
pub fn geraete(ab: &AtomicBool, r: Regel, mut fund: impl FnMut(Geraet)) { let eigene = if NUR_LOKAL.load(Ordering::Relaxed) { HashSet::new() } else { eigene_adressen() }; suchen(ab, Duration::from_secs(60), |d| { if !d.ip.is_some_and(|i| eigene.contains(&i.to_string())) { fund(d.geraet(r)) } true }) }

// ---- XML ----
type K<'a> = roxmltree::Node<'a, 'a>;
/// Ohne eigene Entitäten: Wenige Zeilen davon füllen sonst den ganzen Speicher. Ein blosses `<!DOCTYPE>` schicken auch echte Geräte
fn xml(t: &str) -> Option<roxmltree::Document<'_>> { if t.contains("<!ENTITY") { return None } roxmltree::Document::parse_with_options(t, roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: 100_000, ..Default::default() }).ok() }
fn kinder<'a>(k: K<'a>, n: &'a str) -> impl Iterator<Item = K<'a>> { k.children().filter(move |c| c.tag_name().name() == n) }
fn kind<'a>(k: K<'a>, n: &'a str) -> Option<K<'a>> { kinder(k, n).next() }
fn inhalt(k: K, n: &str) -> Option<String> { k.children().find(|c| c.tag_name().name() == n)?.text().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()) }
fn zahl(k: K, n: &str) -> Option<u32> { inhalt(k, n)?.parse().ok() }
pub(super) fn schuetzen(t: &str) -> String { let mut o = String::with_capacity(t.len()); for c in t.chars() { match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"), c if c.is_control() && !matches!(c, '\n' | '\t') => {} c => o.push(c) } } o }
pub(super) const KOPF: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"; pub(super) const RAUM: &str = "xmlns:scan=\"http://schemas.hp.com/imaging/escl/2011/05/03\" xmlns:pwg=\"http://www.pwg.org/schemas/2010/12/sm\"";

/// Mehr Muster oder Werte je Muster hat kein Gerät; jeder Verweis auf ein Muster kopiert es
const VIELE: usize = 100;
#[derive(Clone, Debug, Default)] struct Muster { farben: Vec<String>, formate: Vec<String>, stufen: Vec<u32>, bereich: Option<(u32, u32, u32)> }
#[derive(Clone, Debug, Default)] struct Eingang { muster: Vec<Muster>, b: Option<u32>, h: Option<u32> }
#[derive(Clone, Debug, Default)] pub struct Kann { pub modell: Option<String>, pub uuid: Option<String>, erweitert: String, glas: Option<Eingang>, einzug: Option<Eingang>, beidseitig: Option<Eingang>, guete: bool, /** Meldet „keine Seite mehr“, wenn man zu schnell nach der nächsten fragt */ langsam: bool, /** Nimmt Aufträge nur für den Namen localhost an */ nur_localhost: bool }
impl Kann {
    fn lesen(t: &str) -> Option<Self> {
        let d = xml(t)?; let w = d.root_element(); if w.tag_name().name() != "ScannerCapabilities" || !w.tag_name().namespace().is_some_and(|n| n.starts_with("http://schemas.hp.com/imaging/escl/")) { return None } let mut namen = BTreeMap::new(); if let Some(p) = kind(w, "SettingProfiles") { for m in kinder(p, "SettingProfile").take(VIELE) { muster(m, &mut namen); } }
        let ein = |k: Option<K>, namen: &mut BTreeMap<String, Muster>| k.map(|k| Eingang { muster: kind(k, "SettingProfiles").map(|p| kinder(p, "SettingProfile").take(VIELE).map(|m| muster(m, namen)).collect()).unwrap_or_default(), b: zahl(k, "MaxWidth"), h: zahl(k, "MaxHeight") }); let adf = kind(w, "Adf");
        let glas = ein(kind(w, "Platen").and_then(|p| kind(p, "PlatenInputCaps")), &mut namen); let einzug = ein(adf.and_then(|a| kind(a, "AdfSimplexInputCaps")), &mut namen); let beidseitig = ein(adf.and_then(|a| kind(a, "AdfDuplexInputCaps")), &mut namen);
        // Eigenheiten einzelner Geräte wie in sane-airscan (escl_devcaps_parse)
        let modell = inhalt(w, "MakeAndModel"); let marke = |m: &str| [modell.clone(), inhalt(w, "Manufacturer")].iter().flatten().any(|x| x.to_lowercase().starts_with(m)); let langsam = marke("brother"); let nur_localhost = modell.as_deref().is_some_and(|m| matches!(m, "HP LaserJet MFP M630" | "HP Color LaserJet FlowMFP M578"));
        Some(Self { langsam, nur_localhost, modell, uuid: inhalt(w, "UUID"), erweitert: inhalt(w, "Naps2Extensions").unwrap_or_default(), glas, einzug, beidseitig, guete: kind(w, "CompressionFactorSupport").and_then(bereich) == Some((0, 100, 1)) })
    }
    fn mehr(&self, n: &str) -> bool { self.erweitert.split(';').any(|e| e == n) }
    pub fn faehig(&self) -> Faehig { let f = |e: &Option<Eingang>| e.as_ref().map(|e| { let hat = |f: &str| e.muster.iter().any(|m| m.farben.iter().any(|x| x == f)); let mut dpi: Vec<u32> = e.muster.iter().flat_map(|m| if m.stufen.is_empty() { m.bereich.map(|(a, b, s)| (a..=b).step_by(s.max(1) as usize).collect()).unwrap_or_default() } else { m.stufen.clone() }).collect(); dpi.sort(); dpi.dedup(); Koennen { farbe: hat("RGB24"), grau: hat("Grayscale8"), sw: hat("BlackAndWhite1"), dpi, flaeche: e.b.zip(e.h).map(|(b, h)| (b as f64 / 300. * 25.4, h as f64 / 300. * 25.4)) } }); Faehig { glas: f(&self.glas), einzug: f(&self.einzug), beidseitig: f(&self.beidseitig) } }
}
fn bereich(k: K) -> Option<(u32, u32, u32)> { zahl(k, "Normal")?; Some((zahl(k, "Min")?, zahl(k, "Max")?.min(20_000), zahl(k, "Step").unwrap_or(1).max(1))) }
fn muster(k: K, namen: &mut BTreeMap<String, Muster>) -> Muster {
    if let Some(r) = k.attribute("ref") { return namen.get(r).cloned().unwrap_or_default() } let texte = |a: &str, b: &[&str]| k.children().find(|c| c.tag_name().name() == a).map(|l| l.children().filter(|c| b.contains(&c.tag_name().name())).filter_map(|c| c.text().map(|t| t.trim().to_owned())).filter(|t| t.len() <= VIELE).take(VIELE).collect::<Vec<_>>()).unwrap_or_default(); let s = kind(k, "SupportedResolutions");
    let m = Muster { farben: texte("ColorModes", &["ColorMode"]), formate: texte("DocumentFormats", &["DocumentFormat", "DocumentFormatExt"]), stufen: s.and_then(|s| kind(s, "DiscreteResolutions")).map(|d| kinder(d, "DiscreteResolution").filter_map(|r| zahl(r, "XResolution").filter(|x| zahl(r, "YResolution") == Some(*x))).take(VIELE * 10).collect()).unwrap_or_default(), bereich: s.and_then(|s| { let (x, y) = (bereich(kind(s, "XResolutionRange")?)?, bereich(kind(s, "YResolutionRange")?)?); Some((x.0.max(y.0), x.1.min(y.1), x.2.max(y.2))) }) }; if let Some(n) = k.attribute("name") { namen.insert(n.into(), m.clone()); } m
}
/// Was am Einzug das Scannen verhindert. Unbekannte Meldungen zählen wie im Original nicht als Fehler
fn einzug_fehler(s: &str) -> Option<Fehler> { Some(match s { "ScannerAdfEmpty" => Fehler::EinzugLeer, "ScannerAdfJam" | "ScannerAdfMispick" | "ScannerAdfMultipickDetected" => Fehler::Papierstau, "ScannerAdfHatchOpen" | "ScannerAdfDoorOpen" => Fehler::DeckelOffen, "ScannerAdfDuplexPageTooShort" | "ScannerAdfDuplexPageTooLong" | "ScannerAdfInputTrayFailed" | "ScannerAdfInputTrayOverloaded" => Fehler::Anders(format!("eSCL: {s}")), _ => return None }) }
#[derive(Debug, Default)] struct Stand { stand: String, einzug: String, auftraege: BTreeMap<String, String> }
impl Stand { fn auftrag(&self, a: &str) -> Option<&str> { self.auftraege.iter().find(|(p, _)| *p == a || p.trim_end_matches('/').ends_with(a)).map(|a| a.1.as_str()) } }
fn stand(t: &str) -> Option<Stand> { let d = xml(t)?; let w = d.root_element(); if w.tag_name().name() != "ScannerStatus" { return None } let e = inhalt(w, "AdfState").unwrap_or_default(); Some(Stand { stand: inhalt(w, "State").unwrap_or_default(), einzug: if e == "ScannedAdfLoaded" { "ScannerAdfLoaded".into() } else { e }, auftraege: kind(w, "Jobs").map(|j| kinder(j, "JobInfo").filter_map(|i| Some((inhalt(i, "JobUri")?, inhalt(i, "JobState")?))).collect()).unwrap_or_default() }) }

// ---- Klient ----
#[derive(Debug)] enum Netz { Status(u16), Weg(String), Tls(String), Kaputt, /** Nochmals fragen nützt nichts oder schadet */ Ende(Fehler) }
impl From<Netz> for Fehler { fn from(n: Netz) -> Self { match n { Netz::Status(s) => Fehler::Anders(format!("eSCL: HTTP {s}")), Netz::Weg(t) => if t == "leer" { Fehler::Anders("eSCL: leere Antwort".into()) } else { Fehler::Verbindung }, Netz::Tls(t) => Fehler::Anders(format!("TLS: {t}")), Netz::Kaputt => Fehler::Anders("eSCL: ungültige Antwort".into()), Netz::Ende(f) => f } } }
fn netz(e: ureq::Error) -> Netz { let tls = |e: &std::io::Error| matches!(e.kind(), std::io::ErrorKind::InvalidData) || e.get_ref().is_some_and(|i| i.is::<rustls::Error>()); match e { ureq::Error::StatusCode(s) => Netz::Status(s), ureq::Error::Tls(t) => Netz::Tls(t.into()), ureq::Error::Rustls(e) => Netz::Tls(e.to_string()), ureq::Error::Io(e) if tls(&e) => Netz::Tls(e.to_string()), e => Netz::Weg(e.to_string()) } }
type Antwort = ureq::http::Response<ureq::Body>;
#[derive(Clone)] pub struct Klient { basis: String, ohne_tls: Option<String>, wurzel: String, regel: Regel }
fn wirt(ip: IpAddr) -> String { if let IpAddr::V6(v) = ip { format!("[{v}]") } else { ip.to_string() } }
impl Klient {
    fn dienst(d: &Dienst, r: Regel) -> Self { let w = wirt(d.ip.unwrap_or(IpAddr::V6(Ipv6Addr::LOCALHOST))); let http = d.port.map(|p| format!("http://{w}:{p}")); let https = d.tls.or(d.port.filter(|p| *p == 443)).map(|p| format!("https://{w}:{p}")); let (basis, zweite) = match (https, http) { (Some(s), h) if !r.ohne_https => (s, h), (_, Some(h)) => (h, None), (s, None) => (s.unwrap_or_default(), None) }; Self { basis, ohne_tls: zweite.filter(|_| !r.nur_https), wurzel: d.wurzel.clone(), regel: r } }
    /// Aus einer Adresse wie `https://192.168.1.5:443/eSCL`
    pub fn adresse(a: &str, r: Regel) -> Option<Self> { let u: ureq::http::Uri = a.parse().ok()?; let s = u.scheme_str().filter(|s| matches!(*s, "http" | "https"))?; let au = u.authority().filter(|a| !a.as_str().contains('@'))?; let port = u.port_u16().unwrap_or(if s == "https" { 443 } else { 80 }); Some(Self { basis: format!("{s}://{}:{port}", au.host()), ohne_tls: None, wurzel: u.path().trim_matches('/').into(), regel: r }) }
    fn agent(&self, antwort: u64, ganz: Option<u64>) -> ureq::Agent { let s = Duration::from_secs; ureq::Agent::config_builder().http_status_as_error(false).proxy(None).max_redirects(3).user_agent("Sui-Scanner").timeout_connect(Some(s(5))).timeout_recv_response(Some(s(antwort))).timeout_per_read(Some(s(60))).timeout_recv_body(Some(s(900))).timeout_global(ganz.map(s)).tls_config(ureq::tls::TlsConfig::builder().disable_verification(!self.regel.zertifikat_pruefen).build()).build().new_agent() }
    /// Bei einem Fehler in der Verschlüsselung einmal ohne versuchen
    fn mit(&mut self, f: impl Fn(&str) -> Result<Antwort, ureq::Error>) -> Result<Antwort, Netz> { if self.regel.nur_https && !self.basis.starts_with("https:") { return Err(Netz::Tls("nur HTTPS erlaubt".into())) } let f = |b: &str| { let r = f(b); crate::protokoll::schritt(&match &r { Ok(a) => format!("eSCL {b}: HTTP {}", a.status().as_u16()), Err(e) => format!("eSCL {b}: {e}") }); r }; match f(&self.basis).map_err(netz) { Err(Netz::Tls(t)) => match self.ohne_tls.take() { Some(o) => { self.basis = o; f(&self.basis).map_err(netz) } None => Err(Netz::Tls(t)) }, r => r } }
    fn text(&mut self, pfad: &str) -> Result<String, Netz> { let a = self.agent(10, Some(10)); let mut r = self.mit(|b| a.get(format!("{b}/{pfad}")).call())?; if !r.status().is_success() { return Err(Netz::Status(r.status().as_u16())) } Ok(r.body_mut().with_config().limit(4 << 20).lossy_utf8(true).read_to_string().map_err(netz)?.replace("<!doctype", "<!DOCTYPE")) }
    pub fn kann(&mut self) -> Result<Kann, Fehler> { let p = format!("{}/ScannerCapabilities", self.wurzel); Ok(Kann::lesen(&self.text(&p)?).ok_or(Netz::Kaputt)?) }
    fn stand(&mut self) -> Result<Stand, Netz> { let p = format!("{}/ScannerStatus", self.wurzel); stand(&self.text(&p)?).ok_or(Netz::Kaputt) }
    fn auftrag(&mut self, w: &Wunsch) -> Result<String, Netz> { let a = self.agent(30, Some(30)); let x = w.xml(); let p = format!("{}/ScanJobs", self.wurzel); let r = self.mit(|b| { let mut r = a.post(format!("{b}/{p}")).header("Content-Type", "text/xml; charset=utf-8"); if w.nur_localhost { r = r.header("Host", "localhost") } r.send(x.as_bytes()) })?; if !r.status().is_success() { return Err(Netz::Status(r.status().as_u16())) } let l = r.headers().get("location").and_then(|l| l.to_str().ok()).ok_or(Netz::Kaputt)?; let u: ureq::http::Uri = l.parse().map_err(|_| Netz::Kaputt)?; Ok(if u.scheme().is_some() { u.path().into() } else { format!("/{}", l.trim_start_matches('/')) }.trim_end_matches('/').into()) }
    fn weg(&mut self, auftrag: &str) { let a = self.agent(10, Some(10)); let _ = self.mit(|b| a.delete(format!("{b}{auftrag}")).call()); }
    /// Ein Gerät, das immer nur „noch nicht“ sagt: Nach einem Stau oder einem Abbruch am Gerät bleiben manche für immer dabei. Ein Blatt darf dauern, darum gilt die lange Frist, solange der Auftrag laut Gerät läuft
    fn aufgegeben(&mut self, auftrag: &str, einzug: bool, seit: Duration) -> Option<Result<Option<(Vec<u8>, String)>, Netz>> {
        let s = self.stand(); let weg = s.is_err(); let s = s.unwrap_or_default(); let f = einzug_fehler(&s.einzug).filter(|_| einzug); let leer = f == Some(Fehler::EinzugLeer); let a = s.auftrag(auftrag); let minuten = if weg || matches!(a, Some("Pending" | "Processing")) { 60 } else { 5 };
        match (f, a) { (Some(f), _) if !leer => Some(Err(Netz::Ende(f))), (_, Some("Canceled")) => Some(Ok(None)), (_, Some("Aborted")) => Some(if leer { Ok(None) } else { Err(Netz::Ende(Fehler::Anders("eSCL: Aborted".into()))) }), _ => (seit > Duration::from_secs(minuten * 60)).then_some(Err(Netz::Ende(Fehler::Verbindung))) }
    }
    fn blatt(&mut self, auftrag: &str, einzug: bool, kurz: bool, ab: &AtomicBool) -> Result<Option<(Vec<u8>, String)>, Netz> {
        let a = self.agent(if kurz { 10 } else { 120 }, None); let start = Instant::now(); let mut runde = 0; loop {
            let mut r = self.mit(|b| a.get(format!("{b}{auftrag}/NextDocument")).call())?; match r.status().as_u16() {
                503 => { if pause(Duration::from_secs(2), ab) { return Ok(None) } runde += 1; if runde % 3 == 0 && let Some(r) = self.aufgegeben(auftrag, einzug, start.elapsed()) { return r } } 404 | 410 => return Ok(None),
                // Bricht die Seite mittendrin ab, gilt sie beim Gerät als geholt. Nochmals fragen brächte die nächste, und eine fehlte unbemerkt
                s if (200..300).contains(&s) => { let art = r.body().mime_type().unwrap_or("").to_lowercase(); let d = r.body_mut().with_config().limit(512 << 20).read_to_vec().map_err(|e| { crate::protokoll::schritt(&format!("eSCL: Seite abgerissen: {e}")); Netz::Ende(Fehler::Verbindung) })?; return if d.is_empty() { Err(Netz::Weg("leer".into())) } else { Ok(Some((d, art))) } } s => return Err(Netz::Status(s)),
            }
        }
    }
}
struct Wunsch { nur_localhost: bool, b: u32, h: u32, x: u32, dpi: u32, farbe: &'static str, einzug: bool, beidseitig: bool, format: &'static str, guete: Option<u8> }
impl Wunsch { fn xml(&self) -> String { format!("{KOPF}<scan:ScanSettings {RAUM}><pwg:Version>2.0</pwg:Version><scan:Intent>TextAndGraphic</scan:Intent><pwg:ScanRegions pwg:MustHonor=\"true\"><pwg:ScanRegion><pwg:Height>{}</pwg:Height><pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits><pwg:Width>{}</pwg:Width><pwg:XOffset>{}</pwg:XOffset><pwg:YOffset>0</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions><pwg:InputSource>{}</pwg:InputSource><scan:Duplex>{}</scan:Duplex><scan:ColorMode>{}</scan:ColorMode><scan:XResolution>{dpi}</scan:XResolution><scan:YResolution>{dpi}</scan:YResolution>{guete}<pwg:DocumentFormat>{format}</pwg:DocumentFormat></scan:ScanSettings>", self.h, self.b, self.x, if self.einzug { "Feeder" } else { "Platen" }, self.beidseitig, self.farbe, dpi = self.dpi, guete = self.guete.map(|g| format!("<scan:CompressionFactor>{g}</scan:CompressionFactor>")).unwrap_or_default(), format = self.format) } }

fn wunsch(p: &Profil, k: &Kann) -> Result<Wunsch, Fehler> {
    let mut q = p.quelle; if q == Quelle::Auto { q = if k.glas.is_none() { Quelle::Einzug } else { Quelle::Glas } } if q == Quelle::Einzug && k.einzug.is_none() { return Err(Fehler::KeinEinzug) } if q == Quelle::Beidseitig && k.beidseitig.is_none() { return Err(Fehler::KeinDuplex) } if q == Quelle::Glas && k.glas.is_none() && k.einzug.is_some() { q = Quelle::Einzug }
    let e = match q { Quelle::Glas | Quelle::Auto => &k.glas, Quelle::Einzug => &k.einzug, Quelle::Beidseitig => &k.beidseitig }.clone().unwrap_or_default(); let mut farbe = match p.tiefe { Tiefe::Farbe => "RGB24", Tiefe::Grau => "Grayscale8", Tiefe::Sw => "BlackAndWhite1" }; let m = e.muster.iter().find(|m| m.farben.iter().any(|f| f == farbe)).or(e.muster.first()); let mut dpi = p.dpi;
    if let Some(m) = m { let hat = |f: &str| m.farben.iter().any(|x| x == f); if !hat(farbe) { if farbe == "BlackAndWhite1" && hat("Grayscale8") { farbe = "Grayscale8" } else if hat("RGB24") { farbe = "RGB24" } } if !k.mehr("AnyDpi") { if let Some(d) = m.stufen.iter().min_by_key(|d| d.abs_diff(dpi)) { dpi = *d } if let Some((a, b, _)) = m.bereich { dpi = dpi.clamp(a, b.max(a)) } } }
    let (mut b, mut h) = { let z = p.papier.masse().zoll(); ((z.0 * 300.).round() as u32, (z.1 * 300.).round() as u32) }; if let Some(m) = e.b.filter(|m| *m > 0) { b = b.min(m) } if let Some(m) = e.h.filter(|m| *m > 0) { h = h.min(m) } let rest = e.b.filter(|m| *m > 0).map_or(0, |m| m - b);
    let format = if p.tiefe == Tiefe::Sw || p.max_guete { if m.is_some_and(|m| m.formate.iter().any(|f| f == "image/png")) { "image/png" } else { "application/pdf" } } else { "image/jpeg" };
    Ok(Wunsch { nur_localhost: k.nur_localhost, b, h, x: match p.lage { Lage::Links => rest, Lage::Mitte => rest / 2, Lage::Rechts => 0 }, dpi, farbe, einzug: q != Quelle::Glas, beidseitig: q == Quelle::Beidseitig, format, guete: k.guete.then_some(p.guete) })
}
/// Bekannte Adresse und Suche im Netz gleichzeitig versuchen
fn verbinden(g: &Geraet, r: Regel, ab: &Arc<AtomicBool>) -> Result<(Klient, Kann, Option<Geraet>), Fehler> {
    if g.id.starts_with("http://") || g.id.starts_with("https://") { let mut k = Klient::adresse(&g.id, r).ok_or(Fehler::Offline)?; let c = k.kann().map_err(|f| if f == Fehler::Verbindung { Fehler::Offline } else { f })?; return Ok((k, c, None)) }
    enum E { Direkt(Option<Box<(Klient, Kann)>>), Fund(Option<Dienst>) } let (s, e) = mpsc::channel(); let schluss = Arc::new(AtomicBool::new(false)); let direkt = g.adresse.as_deref().and_then(|a| Klient::adresse(a, r)); let mut offen = 1 + direkt.is_some() as u8;
    if let Some(mut k) = direkt { let s = s.clone(); std::thread::spawn(move || { let c = k.kann().ok(); let _ = s.send(E::Direkt(c.map(|c| Box::new((k, c))))); }); }
    // Alte Kennungen haben die Form „IP|UUID“
    let uuid = g.id.rsplit('|').next().unwrap_or("").to_owned(); let halt = schluss.clone(); std::thread::spawn(move || { let mut d = None; suchen(&halt, Duration::from_secs(5), |x| { if x.uuid != uuid { return true } if d.is_none() { let h = halt.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(500)); h.store(true, Ordering::Relaxed) }); } d = Some(x.clone()); x.tls.is_none() || r.ohne_https }); let _ = s.send(E::Fund(d)); });
    struct Halt(Arc<AtomicBool>); impl Drop for Halt { fn drop(&mut self) { self.0.store(true, Ordering::Relaxed) } } let _halt = Halt(schluss);
    while offen > 0 { if ab.load(Ordering::Relaxed) { return Err(Fehler::Offline) } match e.recv_timeout(Duration::from_millis(100)) { Ok(E::Direkt(Some(k))) => return Ok((k.0, k.1, None)), Ok(E::Fund(Some(d))) => { let mut k = Klient::dienst(&d, r); let neu = d.geraet(r); let c = k.kann()?; let neu = Geraet { name: g.name.clone(), id: g.id.clone(), ..neu }; return Ok((k, c, (neu != *g).then_some(neu))) } Ok(_) => offen -= 1, Err(mpsc::RecvTimeoutError::Timeout) => {} Err(_) => break } } Err(Fehler::Offline)
}
pub fn faehig(g: &Geraet, r: Regel, ab: &Arc<AtomicBool>) -> Result<Faehig, Fehler> { Ok(verbinden(g, r, ab)?.1.faehig()) }
/// Für „Manuelle IP“: Gerät unter einer Adresse ansprechen
pub fn unter(wirt: &str, port: Option<u16>, https: bool, r: Regel) -> Result<Geraet, Fehler> { let w = wirt.trim(); let w = if w.contains(':') && !w.starts_with('[') { format!("[{w}]") } else { w.into() }; let a = format!("{}://{w}:{}/eSCL", if https { "https" } else { "http" }, port.unwrap_or(if https { 443 } else { 80 })); let k = Klient::adresse(&a, r).ok_or(Fehler::Offline)?.kann()?; let (Some(m), Some(uuid)) = (k.modell, k.uuid) else { return Err(Fehler::Anders("eSCL: UUID fehlt".into())) }; Ok(Geraet { treiber: Treiber::Escl, id: uuid, name: format!("{m} ({})", wirt.trim()), adresse: Some(a), symbol: None }) }

pub fn scannen(p: &Profil, r: Regel, ab: &Arc<AtomicBool>, melden: &mut dyn FnMut(Ereignis)) -> Result<(), Fehler> {
    if p.quelle != Quelle::Auto { return einmal(p, None, r, ab, melden) }
    // „Automatisch“ fragt nicht, sondern probiert: Ob Papier im Einzug liegt, melden manche Geräte falsch oder gar nicht (Brother meldet „leer“, andere immer „voll“). Nur der Auftrag selbst sagt es sicher.
    let (mut bilder, mut beides) = (0, false); let e = einmal(p, Some(&mut beides), r, ab, &mut |e| { bilder += matches!(e, Ereignis::Bild(_)) as usize; melden(e) });
    // Andere Fehler gehören dem Benutzer gemeldet: Das Glas lieferte sonst ein leeres Bild, und das Papier bliebe im Einzug stecken
    match e { Err(Fehler::EinzugLeer | Fehler::KeinEinzug) if beides && bilder == 0 && !ab.load(Ordering::Relaxed) => { crate::protokoll::schritt("eSCL: Automatisch, nichts im Einzug, nehme das Glas"); einmal(&Profil { quelle: Quelle::Glas, ..p.clone() }, None, r, ab, melden) } e => e }
}
/// `auto`: zuerst den Einzug versuchen; wird wahr, wenn danach noch das Glas bleibt
fn einmal(p: &Profil, auto: Option<&mut bool>, r: Regel, ab: &Arc<AtomicBool>, melden: &mut dyn FnMut(Ereignis)) -> Result<(), Fehler> {
    let g = p.geraet.as_ref().ok_or(Fehler::KeinGeraet)?; let (mut k, kann, neu) = match verbinden(g, r, ab) { Err(_) if ab.load(Ordering::Relaxed) => return Ok(()), r => r? }; if let Some(n) = neu { melden(Ereignis::Geraet(n)) }
    let mut einzug = None; let mut glas = false; if let Some(beides) = auto && kann.einzug.is_some() { glas = kann.glas.is_some(); *beides = glas; einzug = Some(Profil { quelle: Quelle::Einzug, ..p.clone() }) } let p = einzug.as_ref().unwrap_or(p);
    let Some(s) = bereit(&mut k, p.quelle, einzug.is_some(), ab)? else { return Ok(()) }; let mut w = wunsch(p, &kann)?; crate::protokoll::schritt(&format!("eSCL: Stand „{}“, Einzug „{}“, Auftrag für {}", s.stand, s.einzug, if w.einzug { "Einzug" } else { "Glas" }));
    // Stau und offener Deckel gelten, „leer“ nicht: Das zeigt erst der Auftrag
    if w.einzug && let Some(f) = einzug_fehler(&s.einzug).filter(|f| *f != Fehler::EinzugLeer) { return Err(f) }
    let mut versuche = 0; let auftrag = loop { match k.auftrag(&w) {
        Err(Netz::Status(409)) if w.farbe == "BlackAndWhite1" => { w.farbe = "Grayscale8"; w.format = "image/jpeg" }
        // Noch am Aufwachen oder mit dem letzten Auftrag beschäftigt
        Err(Netz::Status(503)) if versuche < 10 => { versuche += 1; if pause(Duration::from_secs(1), ab) { return Ok(()) } }
        // Manche melden erst hier, dass kein Papier da ist, und nicht alle mit 409. Bei „Automatisch“ bleibt nach jeder Ablehnung das Glas
        Err(Netz::Status(n)) if w.einzug => return Err(k.stand().ok().and_then(|s| einzug_fehler(&s.einzug)).unwrap_or(match n { 503 => Fehler::Beschaeftigt, 409 => Fehler::EinzugLeer, _ if glas => Fehler::EinzugLeer, _ => Netz::Status(n).into() })),
        Err(Netz::Status(503)) => return Err(Fehler::Beschaeftigt), a => break a?
    } };
    // Manche Geräte bleiben belegt, bis der Auftrag gelöscht ist; beim Abbrechen löst das Löschen auch die wartende Abfrage
    let fertig = Arc::new(AtomicBool::new(false)); let wache = { let (mut k, a, ab, f) = (k.clone(), auftrag.clone(), ab.clone(), fertig.clone()); std::thread::spawn(move || { while !f.load(Ordering::Relaxed) && !ab.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(50)) } k.weg(&a) }) };
    let e = seiten(&mut k, &kann, &w, &auftrag, ab, melden); let e = match e { Err(_) if ab.load(Ordering::Relaxed) => Ok(()), Err(f) if kann.mehr("ErrorDetails") => Err(k.text(&format!("{}/ErrorDetails", auftrag.trim_start_matches('/'))).ok().and_then(|t| fehler_lesen(&t)).unwrap_or(f)), e => e }; fertig.store(true, Ordering::Relaxed); 
    // Beim Abbrechen nur kurz: Das Löschen soll noch hinaus, auch wenn das Programm gleich endet
    let bis = Instant::now() + Duration::from_secs(2); while !wache.is_finished() && (!ab.load(Ordering::Relaxed) || Instant::now() < bis) { std::thread::sleep(Duration::from_millis(10)) } e
}
/// Warten, dabei auf Abbrechen achten; wahr heisst abgebrochen
fn pause(d: Duration, ab: &AtomicBool) -> bool { let s = Instant::now(); while s.elapsed() < d { if ab.load(Ordering::Relaxed) { return true } std::thread::sleep(Duration::from_millis(25)) } ab.load(Ordering::Relaxed) }
/// Bis das Gerät bereit ist. Beim Aufwärmen und kurz nach einem Auftrag ist es noch beschäftigt, und ein Gerät, das eben aufwacht, meldet den Einzug anfangs als leer. `None`: abgebrochen
fn bereit(k: &mut Klient, q: Quelle, auto: bool, ab: &AtomicBool) -> Result<Option<Stand>, Fehler> {
    let start = Instant::now(); let mut leer = 0; let geduld = match q { _ if auto => 1, Quelle::Einzug | Quelle::Beidseitig => 4, _ => 0 };
    loop { let s = k.stand()?; if ab.load(Ordering::Relaxed) { return Ok(None) }
        // Steht das Gerät wegen eines Staus still, soll der Stau gemeldet werden und nicht „beschäftigt“
        if matches!(q, Quelle::Einzug | Quelle::Beidseitig) && let Some(f) = einzug_fehler(&s.einzug).filter(|f| *f != Fehler::EinzugLeer) { return Err(f) }
        match s.stand.as_str() { "Down" => return Err(Fehler::Offline), "Processing" | "Testing" | "Stopped" => if start.elapsed() > Duration::from_secs(15) { return Err(Fehler::Beschaeftigt) }, _ if s.einzug == "ScannerAdfEmpty" && leer < geduld => leer += 1, _ => return Ok(Some(s)) } if pause(Duration::from_millis(500), ab) { return Ok(None) } }
}
/// „Keine Seite mehr“ stimmt nicht immer: Liegt noch Papier im Einzug oder läuft der Auftrag noch, wird nochmals gefragt
fn wirklich_fertig(k: &mut Klient, kann: &Kann, auftrag: &str, versuch: usize) -> bool { let Ok(s) = k.stand() else { return true }; let a = s.auftrag(auftrag); match a { Some("Completed" | "Canceled" | "Aborted") => !(kann.langsam && versuch == 0 && a == Some("Completed")), Some("Pending" | "Processing") => versuch >= 3, _ => versuch >= if s.einzug == "ScannerAdfLoaded" { 3 } else { kann.langsam as usize } } }

fn seiten(k: &mut Klient, kann: &Kann, w: &Wunsch, auftrag: &str, ab: &Arc<AtomicBool>, melden: &mut dyn FnMut(Ereignis)) -> Result<(), Fehler> {
    let kurz = kann.mehr("ShortTimeout"); let mut zahl = 0usize; let mut dauer = Duration::ZERO; loop {
        if ab.load(Ordering::Relaxed) { return Ok(()) } if zahl > 0 && w.einzug && kann.langsam && pause((dauer / 2).min(Duration::from_secs(1)), ab) { return Ok(()) } let start = Instant::now();
        melden(Ereignis::Seite); let (s, anteile) = mpsc::channel::<f32>(); if kann.mehr("Progress") { let a = k.agent(120, None); let u = format!("{}{auftrag}/Progress", k.basis); std::thread::spawn(move || { let Ok(r) = a.get(u).call() else { return }; for z in BufReader::new(r.into_body().into_reader().take(1 << 20)).lines().map_while(Result::ok) { if let Ok(x) = z.trim().parse() { if s.send(x).is_err() { return } } } }); }
        // Die Abfrage läuft daneben: So kommt der Fortschritt laufend, und das Abbrechen wartet nie auf ein Gerät, das nicht mehr antwortet
        let (fertig, seite) = mpsc::channel(); { let (mut k, kann, auftrag, ab, einzug) = (k.clone(), kann.clone(), auftrag.to_owned(), ab.clone(), w.einzug); std::thread::spawn(move || { let (mut n, mut versuch) = (0, 0); let r = loop { match k.blatt(&auftrag, einzug, kurz, &ab) { Ok(None) if einzug && !ab.load(Ordering::Relaxed) && !wirklich_fertig(&mut k, &kann, &auftrag, versuch) => { versuch += 1; crate::protokoll::schritt("eSCL: Einzug noch nicht fertig, frage nochmals"); if pause(Duration::from_secs(1), &ab) { break Ok(None) } } Err(e @ Netz::Ende(_)) => break Err(e), Err(e) => { n += 1; let st = k.stand().ok().and_then(|s| s.auftraege.get(&auftrag).cloned()).unwrap_or_else(|| "Unknown".into()); if n > 5 || ab.load(Ordering::Relaxed) || matches!(st.as_str(), "Completed" | "Canceled" | "Aborted") { break Err(e) } std::thread::sleep(Duration::from_secs(1)) } r => break r } }; let _ = fertig.send(r); }); }
        let d = loop { if ab.load(Ordering::Relaxed) { return Ok(()) } while let Ok(x) = anteile.try_recv() { melden(Ereignis::Anteil(x)) } match seite.recv_timeout(Duration::from_millis(20)) { Ok(r) => break r, Err(mpsc::RecvTimeoutError::Timeout) => {} Err(_) => break Err(Netz::Kaputt) } };
        // Manche lehnen erst die Seite ab, wenn kein Papier da ist oder etwas klemmt
        let d = match d { Err(e) if w.einzug && (matches!(&e, Netz::Status(_)) || matches!(&e, Netz::Weg(t) if t == "leer")) => { let f = k.stand().ok().and_then(|s| einzug_fehler(&s.einzug)).filter(|f| zahl == 0 || *f != Fehler::EinzugLeer); return Err(f.unwrap_or(if zahl == 0 && matches!(e, Netz::Status(409)) { Fehler::EinzugLeer } else { e.into() })) } d => d? };
        let Some((d, art)) = d else {
            // Ein Stau mitten im Stapel oder ein leerer Einzug soll nicht wie ein fertiger Scan aussehen; fertige Seiten bleiben
            if w.einzug && !ab.load(Ordering::Relaxed) && let Some(f) = k.stand().ok().and_then(|s| einzug_fehler(&s.einzug)) && (zahl == 0 || f != Fehler::EinzugLeer) { return Err(f) } if w.einzug && zahl == 0 && !ab.load(Ordering::Relaxed) { return Err(Fehler::EinzugLeer) } return Ok(())
        }; zahl += 1; dauer = start.elapsed(); bilder(&d, &art, w.dpi, &mut |b| melden(Ereignis::Bild(b)))?
    }
}
fn bilder(d: &[u8], art: &str, gescannt: u32, je: &mut dyn FnMut(Bild)) -> Result<(), Fehler> {
    let kaputt = |_| Fehler::Anders("eSCL: Bild nicht lesbar".into()); if art == "application/pdf" || pdf::ist_pdf(d) { return pdf::je_seite(d, je).map_err(|_| Fehler::Anders("eSCL: PDF nicht lesbar".into())) } let mut b = Bild::lesen(d).map_err(kaputt)?; if art == "image/jpeg" && !(b.dpi.0 > 0. && b.dpi.1 > 0.) { b.dpi = (gescannt as f32, gescannt as f32) } je(b); Ok(())
}
const FEHLER: [(&str, Fehler); 9] = [("DeviceFeederEmptyException", Fehler::EinzugLeer), ("NoFeederSupportException", Fehler::KeinEinzug), ("NoDuplexSupportException", Fehler::KeinDuplex), ("DeviceBusyException", Fehler::Beschaeftigt), ("DeviceOfflineException", Fehler::Offline), ("DevicePaperJamException", Fehler::Papierstau), ("DeviceCoverOpenException", Fehler::DeckelOffen), ("DeviceCommunicationException", Fehler::Verbindung), ("DeviceNotFoundException", Fehler::KeinGeraet)];
fn fehler_lesen(t: &str) -> Option<Fehler> { let d = xml(t)?; let w = d.root_element(); let art = inhalt(w, "Type")?; Some(FEHLER.iter().find(|(n, _)| art.ends_with(n)).map(|f| f.1.clone()).unwrap_or_else(|| Fehler::Anders(inhalt(w, "Message").unwrap_or(art)))) }
fn fehler_xml(f: &Fehler) -> String { let art = FEHLER.iter().find(|(_, x)| x == f).map_or("DeviceException", |x| x.0); format!("{KOPF}<Error><Type>NAPS2.Scan.Exceptions.{art}</Type><Message>{}</Message></Error>", schuetzen(f.details().unwrap_or(f.text()))) }

#[cfg(test)]
mod tests {
    use super::*;
    pub const GERAET: &str = r#"<?xml version="1.0"?><!doctype x><scan:ScannerCapabilities xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm"><pwg:MakeAndModel>HP X</pwg:MakeAndModel><scan:UUID>u-1</scan:UUID><scan:SettingProfiles><scan:SettingProfile name="a"><scan:ColorModes><scan:ColorMode>Grayscale8</scan:ColorMode><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes><scan:DocumentFormats><pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat></scan:DocumentFormats><scan:SupportedResolutions><scan:DiscreteResolutions><scan:DiscreteResolution><scan:XResolution>100</scan:XResolution><scan:YResolution>100</scan:YResolution></scan:DiscreteResolution><scan:DiscreteResolution><scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution></scan:DiscreteResolution></scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles><scan:Platen><scan:PlatenInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight><scan:SettingProfiles><scan:SettingProfile ref="a"/></scan:SettingProfiles></scan:PlatenInputCaps></scan:Platen></scan:ScannerCapabilities>"#;
    #[test] fn angaben_des_geraets() {
        let t = GERAET.replace("<!doctype", "<!DOCTYPE"); let k = Kann::lesen(&t).unwrap(); let f = k.faehig(); let g = f.glas.as_ref().unwrap(); assert!(g.farbe && g.grau && !g.sw && f.einzug.is_none()); assert_eq!(g.dpi, [100, 300]); assert_eq!(k.uuid.as_deref(), Some("u-1"));
        let p = Profil { tiefe: Tiefe::Sw, dpi: 250, papier: Papier::A3, lage: Lage::Links, ..Default::default() }; let w = wunsch(&p, &k).unwrap(); assert_eq!((w.farbe, w.dpi, w.b, w.h, w.x, w.format, w.guete), ("Grayscale8", 300, 2550, 3508, 0, "application/pdf", None)); assert_eq!(wunsch(&Profil { quelle: Quelle::Einzug, ..p.clone() }, &k).err(), Some(Fehler::KeinEinzug)); let w = wunsch(&Profil { papier: Papier::A5, tiefe: Tiefe::Farbe, ..p }, &k).unwrap(); assert_eq!((w.b, w.x, w.format), (1748, 802, "image/jpeg")); let x = w.xml(); let d = xml(&x).unwrap(); assert_eq!(inhalt(d.root_element(), "XResolution").as_deref(), Some("300")); assert!(!x.contains('{'), "{x}");
        assert!(Kann::lesen("<a/>").is_none());
    }
    #[test] fn nichts_fuellt_den_speicher() {
        let t = GERAET.replace("<!doctype x>", "<!DOCTYPE x [<!ENTITY a \"b\">]>"); assert!(Kann::lesen(&t).is_none()); assert!(Kann::lesen(&t.replace(" [<!ENTITY a \"b\">]", "")).is_some());
        let v = "<scan:SettingProfile ref=\"a\"/>"; let t = GERAET.replace("<!doctype x>", "").replace(v, &v.repeat(3000)).replace("<scan:ColorMode>RGB24</scan:ColorMode>", &format!("{}<scan:ColorMode>{}</scan:ColorMode>", "<scan:ColorMode>RGB24</scan:ColorMode>".repeat(3000), "x".repeat(3000))); let g = Kann::lesen(&t).unwrap().glas.unwrap(); assert_eq!(g.muster.len(), VIELE); assert!(g.muster.iter().all(|m| m.farben.len() == VIELE && m.farben.iter().all(|f| f.len() <= VIELE)));
    }
    #[test] fn adressen() { let r = Regel::default(); let k = Klient::adresse("https://10.0.0.5/eSCL/", r).unwrap(); assert_eq!((k.basis.as_str(), k.wurzel.as_str()), ("https://10.0.0.5:443", "eSCL")); assert!(Klient::adresse("file:///etc/passwd", r).is_none() && Klient::adresse("http://a@b/", r).is_none()); let d = Dienst { ip: Some("10.0.0.5".parse().unwrap()), port: Some(80), tls: Some(443), wurzel: "eSCL".into(), symbol: Some("/i.png".into()), uuid: "u".into(), name: "X".into() }; let g = d.geraet(r); assert_eq!((g.name.as_str(), g.adresse.as_deref(), g.symbol.as_deref()), ("X (10.0.0.5)", Some("https://10.0.0.5:443/eSCL"), Some("https://10.0.0.5:443/i.png"))); assert_eq!(Klient::dienst(&d, Regel { ohne_https: true, ..r }).basis, "http://10.0.0.5:80"); }
    #[test] fn fehler_hin_und_zurueck() { for f in FEHLER.iter().map(|f| f.1.clone()).chain([Fehler::Anders("a<b".into())]) { assert_eq!(fehler_lesen(&fehler_xml(&f)), Some(f)) } }
}
