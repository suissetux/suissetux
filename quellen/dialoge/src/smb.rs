// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Freigaben von Windows, NAS und Samba: Adresse verstehen, Freigaben auflisten, Anmeldung prüfen, Zugang merken.
//! Gefragt wird mit `libsmbclient`, derselben Bibliothek wie Dolphin (KIO). Was hier klappt, klappt darum auch dort. Sie wird erst bei Bedarf geladen.
use crate::{Fehler, feld::Geheim};
use std::{collections::HashMap, ffi::{CStr, CString, c_char, c_int, c_void}, net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs}, time::Duration};
use zbus::zvariant::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Adresse { pub schema: String, pub nutzer: String, pub server: String, pub port: Option<u16>, pub pfad: Vec<String> }
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Falsch { Leer, Hier, Unklar }
fn hex(s: &str) -> String { let b = s.as_bytes(); let (mut v, mut i) = (Vec::with_capacity(b.len()), 0); while i < b.len() { if b[i] == b'%' && let Some(n) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8(v).unwrap_or_else(|_| s.into()) }
fn fest(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
impl Adresse {
    /// `\\server\freigabe`, `server/freigabe`, `smb://…` und die übrigen Arten, die Dolphin öffnen kann
    pub fn neu(s: &str) -> Result<Self, Falsch> {
        let s = s.trim(); if s.is_empty() { return Err(Falsch::Leer) }
        let (schema, rest, roh) = match s.split_once("://") { Some((a, r)) => (a.to_lowercase(), r.to_string(), false), None => { let r = s.replace('\\', "/"); if r.starts_with('/') && !r.starts_with("//") || r.starts_with('~') || r.as_bytes().get(1) == Some(&b':') && r.as_bytes()[0].is_ascii_alphabetic() { return Err(Falsch::Hier) } ("smb".into(), r.trim_start_matches('/').to_string(), true) } };
        let schema = match schema.as_str() { "smb" | "cifs" => "smb", "ssh" | "sftp" => "sftp", "http" | "dav" | "webdav" => "webdav", "https" | "davs" | "webdavs" => "webdavs", "ftp" => "ftp", "ftps" => "ftps", "nfs" => "nfs", "file" => return Err(Falsch::Hier), _ => return Err(Falsch::Unklar) }.to_string();
        let klar = |t: &str| if roh { t.to_string() } else { hex(t) }; let mut t = rest.split('/'); let kopf = t.next().unwrap_or(""); let pfad: Vec<String> = t.filter(|t| !t.is_empty()).map(klar).collect();
        // Ein Passwort in der Adresse nehmen wir nie an: Es stünde danach überall im Klartext
        let (nutzer, wirt) = match kopf.rsplit_once('@') { Some((n, w)) => (klar(n.split(':').next().unwrap_or("")), w), None => (String::new(), kopf) };
        let (server, port) = if let Some(r) = wirt.strip_prefix('[') { let (a, p) = r.split_once(']').ok_or(Falsch::Unklar)?; a.parse::<std::net::Ipv6Addr>().map_err(|_| Falsch::Unklar)?; (format!("[{a}]"), p.strip_prefix(':')) } else { match wirt.split_once(':') { Some((a, p)) => (a.to_string(), Some(p)), None => (wirt.to_string(), None) } };
        let port = match port { Some(p) => Some(p.parse().map_err(|_| Falsch::Unklar)?), None => None };
        if server.is_empty() || !server.starts_with('[') && !server.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c)) || pfad.iter().any(|p| p == ".." || p.chars().any(char::is_control)) || nutzer.chars().any(char::is_control) { return Err(Falsch::Unklar) }
        Ok(Self { schema, nutzer, server, port, pfad })
    }
    pub fn url(&self) -> String { let n = if self.nutzer.is_empty() { String::new() } else { format!("{}@", fest(&self.nutzer)) }; let p = self.port.map(|p| format!(":{p}")).unwrap_or_default(); format!("{}://{n}{}{p}/{}", self.schema, self.server, self.pfad.iter().map(|p| fest(p)).collect::<Vec<_>>().join("/")) }
    /// So, wie man es von Windows kennt
    pub fn lesbar(&self) -> String { if self.schema == "smb" && self.nutzer.is_empty() && self.port.is_none() { format!("\\\\{}{}", self.server, self.pfad.iter().map(|p| format!("\\{p}")).collect::<String>()) } else { self.url() } }
    pub fn name(&self) -> String { self.pfad.last().unwrap_or(&self.server).clone() }
    pub fn vorgabeport(&self) -> u16 { self.port.unwrap_or(match self.schema.as_str() { "sftp" => 22, "ftp" => 21, "ftps" => 990, "nfs" => 2049, "webdav" => 80, "webdavs" => 443, _ => 445 }) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grund { /// Diesen Namen kennt niemand
    Unbekannt, /// Keine Antwort
    Stumm, /// Computer ist da, bietet das aber nicht an
    Kein, Anmeldung, /// Freigabe oder Ordner fehlt
    Fehlt, Sonst(i32) }
/// Namen auflösen und anklopfen: Ein ausgeschalteter Computer fällt so nach vier Sekunden auf statt erst nach einer Minute
pub fn erreichbar(a: &mut Adresse) -> Result<IpAddr, Grund> {
    let finden = |n: &str| -> Option<Vec<SocketAddr>> { (n.trim_matches(['[', ']']), a.vorgabeport()).to_socket_addrs().ok().map(|v| v.collect()) }; let mut g = Grund::Unbekannt;
    // Namen ohne Punkt kennt oft nur mDNS, und dort heissen sie „name.local“
    let v = match finden(&a.server) { Some(v) => v, None if !a.server.contains(['.', '[']) => { let n = format!("{}.local", a.server); let v = finden(&n).ok_or(g)?; a.server = n; v } None => return Err(g) };
    for s in v.iter().take(4) { match TcpStream::connect_timeout(s, Duration::from_secs(4)) { Ok(_) => return Ok(s.ip()), Err(e) => g = if e.kind() == std::io::ErrorKind::ConnectionRefused { Grund::Kein } else { Grund::Stumm } } } Err(g)
}

type Ctx = *mut c_void;
type Anmelder = extern "C" fn(Ctx, *const c_char, *const c_char, *mut c_char, c_int, *mut c_char, c_int, *mut c_char, c_int);
#[repr(C)] struct Eintrag { art: u32, laenge: u32, bemerkung_l: u32, bemerkung: *const c_char, name_l: u32, name: [c_char; 1] }
struct Zugang { nutzer: CString, passwort: zeroize::Zeroizing<Vec<u8>> }
/// Schreibt höchstens `platz - 1` Bytes und immer das Ende
unsafe fn legen(ziel: *mut c_char, platz: c_int, was: &[u8]) { if ziel.is_null() || platz <= 0 { return } let n = was.len().min(platz as usize - 1); unsafe { std::ptr::copy_nonoverlapping(was.as_ptr().cast(), ziel, n); *ziel.add(n) = 0 } }
struct Smb { lib: *mut c_void }
impl Smb {
    fn laden() -> Option<Self> { let lib = unsafe { libc::dlopen(c"libsmbclient.so.0".as_ptr(), libc::RTLD_NOW) }; (!lib.is_null()).then_some(Self { lib }) }
    /// `T` ist die Signatur aus `libsmbclient.h`
    unsafe fn f<T: Copy>(&self, n: &CStr) -> Option<T> { const { assert!(size_of::<T>() == size_of::<*mut c_void>()) } let p = unsafe { libc::dlsym(self.lib, n.as_ptr()) }; (!p.is_null()).then(|| unsafe { std::mem::transmute_copy(&p) }) }
    /// Ordner öffnen und Namen samt Art lesen. Jeder Versuch hat eine eigene Verbindung, damit kein alter Zugang mitspielt.
    fn lesen(&self, url: &str, z: Option<&Zugang>) -> Option<Result<Vec<(u32, String)>, i32>> { unsafe {
        extern "C" fn anmelden(c: Ctx, _: *const c_char, _: *const c_char, _: *mut c_char, _: c_int, n: *mut c_char, nl: c_int, p: *mut c_char, pl: c_int) { ZUGANG.with(|z| { let z = z.get(); let _ = c; if z.is_null() { return } let z = unsafe { &*z }; unsafe { legen(n, nl, z.nutzer.as_bytes()); legen(p, pl, &z.passwort) } }) }
        let neu: extern "C" fn() -> Ctx = self.f(c"smbc_new_context")?; let beginn: extern "C" fn(Ctx) -> Ctx = self.f(c"smbc_init_context")?; let weg: extern "C" fn(Ctx, c_int) -> c_int = self.f(c"smbc_free_context")?; let setzen: extern "C" fn(Ctx, Anmelder) = self.f(c"smbc_setFunctionAuthDataWithContext")?;
        let frist: extern "C" fn(Ctx, c_int) = self.f(c"smbc_setTimeout")?; let auf: extern "C" fn(Ctx) -> Option<extern "C" fn(Ctx, *const c_char) -> *mut c_void> = self.f(c"smbc_getFunctionOpendir")?; let naechster: extern "C" fn(Ctx) -> Option<extern "C" fn(Ctx, *mut c_void) -> *const Eintrag> = self.f(c"smbc_getFunctionReaddir")?; let zu: extern "C" fn(Ctx) -> Option<extern "C" fn(Ctx, *mut c_void) -> c_int> = self.f(c"smbc_getFunctionClosedir")?;
        let c = neu(); if c.is_null() { return None } setzen(c, anmelden); frist(c, 10_000); for (n, w) in [(c"smbc_setOptionUseKerberos", 1), (c"smbc_setOptionFallbackAfterKerberos", 1), (c"smbc_setOptionUrlEncodeReaddirEntries", 0)] { if let Some(f) = self.f::<extern "C" fn(Ctx, c_int)>(n) { f(c, w) } }
        if beginn(c).is_null() { weg(c, 1); return None } let (auf, naechster, zu) = (auf(c)?, naechster(c)?, zu(c)?); ZUGANG.with(|x| x.set(z.map_or(std::ptr::null(), |z| z))); let u = CString::new(url).ok()?;
        *libc::__errno_location() = 0; let o = auf(c, u.as_ptr()); let nr = *libc::__errno_location();
        let aus = if o.is_null() { Err(nr) } else { let mut v = vec![]; loop { let e = naechster(c, o); if e.is_null() || v.len() >= 2000 { break } v.push(((*e).art, CStr::from_ptr((&raw const (*e).name).cast()).to_string_lossy().into_owned())) } zu(c, o); Ok(v) };
        ZUGANG.with(|x| x.set(std::ptr::null())); weg(c, 1); Some(aus)
    } }
}
thread_local! { static ZUGANG: std::cell::Cell<*const Zugang> = const { std::cell::Cell::new(std::ptr::null()) } }
/// Was ein Fehler von libsmbclient bedeutet. EINVAL steht dort für jede Ablehnung ohne eigene Nummer, vor allem für die Anmeldung: Viele NAS und Windows zeigen ohne Konto nicht einmal die Liste der Freigaben.
/// Wie Dolphin fragen wir dann nach dem Zugang. `liste`: gefragt war nach allen Freigaben, da kann keine einzelne fehlen
fn grund(e: i32, liste: bool) -> Grund {
    match e { libc::EACCES | libc::EPERM | libc::EINVAL => Grund::Anmeldung, libc::ENOENT | libc::ENODEV | libc::ENOTDIR | libc::ENXIO => if liste { Grund::Kein } else { Grund::Fehlt }, libc::ETIMEDOUT | libc::EHOSTUNREACH | libc::ENETUNREACH | libc::EHOSTDOWN => Grund::Stumm, libc::ECONNREFUSED | libc::ECONNRESET | libc::ECONNABORTED => Grund::Kein, e => Grund::Sonst(e) }
}
/// Freigaben eines Servers (Adresse ohne Pfad) oder Probe, ob sich die Freigabe öffnen lässt
pub fn fragen(a: &Adresse, nutzer: &str, passwort: &Geheim) -> Result<Vec<String>, Grund> {
    let smb = Smb::laden().ok_or(Grund::Sonst(0))?; let z = (!nutzer.is_empty()).then(|| Zugang { nutzer: CString::new(nutzer).unwrap_or_default(), passwort: zeroize::Zeroizing::new(passwort.as_bytes().to_vec()) }); let ohne = Adresse { nutzer: String::new(), ..a.clone() };
    match smb.lesen(&ohne.url(), z.as_ref()).ok_or(Grund::Sonst(0))? {
        // 3 = Dateifreigabe; Namen mit „$“ sind für die Verwaltung
        Ok(v) => { let mut v: Vec<String> = v.into_iter().filter(|(t, n)| a.pfad.is_empty() && *t == 3 && !n.ends_with('$')).map(|x| x.1).collect(); v.sort_by_key(|n| n.to_lowercase()); v.dedup(); Ok(v) }
        Err(e) => Err(grund(e, a.pfad.is_empty())),
    }
}

/// Zugang dort hinterlegen, wo Dolphin und alle Dateidialoge ihn suchen: beim Passwortdienst von KDE. Der legt ihn verschlüsselt in die digitale Brieftasche (KWallet).
/// Ohne `merken` stellen wir dort gleich wieder her, was vorher war; der Dienst behält den Zugang dann nur, solange ein Fenster ihn braucht.
pub async fn hinterlegen(a: &Adresse, nutzer: &str, passwort: &Geheim, merken: bool) -> Result<(), Fehler> {
    let c = zbus::connection::Builder::session()?.build().await?; const APP: &str = "suissetux-netzlaufwerk"; const FACH: &str = "Passwords"; let schluessel = format!("{}-{}:{}", a.schema, a.server.to_lowercase(), a.port.map_or(-1, i32::from)); let (dienst, pfad, art) = (Some("org.kde.kwalletd6"), "/modules/kwalletd6", Some("org.kde.KWallet"));
    // Ist die Brieftasche ausgeschaltet, speichert der Dienst von sich aus nichts
    let mut zurueck = None; if !merken { let an: bool = c.call_method(dienst, pfad, art, "isEnabled", &()).await?.body().deserialize()?; if an {
        let name: String = c.call_method(dienst, pfad, art, "networkWallet", &()).await?.body().deserialize()?; let g: i32 = c.call_method(dienst, pfad, art, "open", &(name, 0i64, APP)).await?.body().deserialize()?; if g < 0 { return Err("Brieftasche nicht offen".into()) }
        let schon: bool = c.call_method(dienst, pfad, art, "hasEntry", &(g, FACH, schluessel.as_str(), APP)).await?.body().deserialize()?; let alt: Option<Vec<u8>> = if schon { Some(c.call_method(dienst, pfad, art, "readMap", &(g, FACH, schluessel.as_str(), APP)).await?.body().deserialize()?) } else { None }; zurueck = Some((g, alt.map(zeroize::Zeroizing::new)));
    } }
    let ziel = Adresse { nutzer: String::new(), pfad: a.pfad.iter().take(1).cloned().collect(), ..a.clone() }.url(); let mehr: HashMap<String, (String, i32, Value)> = HashMap::new(); let leer = "";
    let info = (1u8, ziel.as_str(), nutzer, passwort.as_str(), leer, leer, leer, leer, leer, leer, true, false, merken, false, mehr); let r = c.call_method(Some("org.kde.kpasswdserver6"), "/modules/kpasswdserver", Some("org.kde.KPasswdServer"), "addAuthInfo", &(info, 0i64)).await;
    match zurueck { Some((g, Some(alt))) => { c.call_method(dienst, pfad, art, "writeMap", &(g, FACH, schluessel.as_str(), alt.as_slice(), APP)).await?; } Some((g, None)) => { c.call_method(dienst, pfad, art, "removeEntry", &(g, FACH, schluessel.as_str(), APP)).await?; } None => {} } r?; Ok(())
}
/// Eintrag in der Seitenleiste von Dolphin und aller Dateidialoge
pub fn anheften(a: &Adresse) -> std::io::Result<()> {
    let d = kern::daten_ordner().join("user-places.xbel"); let t = match std::fs::read_to_string(&d) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xbel>\n<xbel xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\">\n</xbel>\n".into(), Err(e) => return Err(e) };
    let nr = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); match ergaenzt(&t, a, nr) { Some(n) => kern::sicher_schreiben(&d, &n), None => Ok(()) }
}
fn ergaenzt(t: &str, a: &Adresse, nr: u64) -> Option<String> {
    let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"); let url = x(&a.url());
    // Gleiche Freigabe schon da, vielleicht unter einem anderen Benutzernamen: dann gilt der neue
    for (i, _) in t.match_indices("href=\"") { let v = i + 6; let Some(b) = t[v..].find('"').map(|b| v + b) else { break }; let da = t[v..b].replace("&amp;", "&"); if Adresse::neu(&da).is_ok_and(|d| Adresse { nutzer: String::new(), ..d } == Adresse { nutzer: String::new(), ..a.clone() }) { return (!a.nutzer.is_empty() && t[v..b] != *url).then(|| format!("{}{url}{}", &t[..v], &t[b..])) } }
    // Zwei Freigaben mit gleichem Namen unterscheiden sich durch den Server
    let mut n = x(&a.name()); if t.contains(&format!("<title>{n}</title>")) { n = format!("{n} ({})", x(&a.server)) } let i = t.rfind("</xbel>")?;
    Some(format!("{} <bookmark href=\"{url}\">\n  <title>{n}</title>\n  <info>\n   <metadata owner=\"http://freedesktop.org\">\n    <bookmark:icon name=\"folder-remote\"/>\n   </metadata>\n   <metadata owner=\"http://www.kde.org\">\n    <ID>{nr}/0</ID>\n   </metadata>\n  </info>\n </bookmark>\n{}", &t[..i], &t[i..]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn adressen() {
        let u = |s: &str| Adresse::neu(s).map(|a| a.url()); for s in [r"\\nas\Daten", "nas/Daten", "//nas/Daten/", "smb://nas/Daten", "CIFS://nas/Daten"] { assert_eq!(u(s).unwrap(), "smb://nas/Daten", "{s}") }
        assert_eq!(u(r"\\nas\Büro & Co\2026").unwrap(), "smb://nas/B%C3%BCro%20%26%20Co/2026"); assert_eq!(u("smb://nas/B%C3%BCro").unwrap(), u(r"\\nas\Büro").unwrap()); assert_eq!(u("smb://anna:geheim@nas/x").unwrap(), "smb://anna@nas/x"); assert_eq!(u("192.168.1.5").unwrap(), "smb://192.168.1.5/"); assert_eq!(u("ssh://pi@pi.local:2222/home").unwrap(), "sftp://pi@pi.local:2222/home"); assert_eq!(u("https://wolke.ch/dav").unwrap(), "webdavs://wolke.ch/dav"); assert_eq!(u("smb://[fe80::1]/x").unwrap(), "smb://[fe80::1]/x");
        assert_eq!(u(" "), Err(Falsch::Leer)); for s in ["/home/a", "~/x", r"C:\Daten", "file:///a"] { assert_eq!(u(s), Err(Falsch::Hier), "{s}") } for s in ["quatsch://a/b", "na s/x", "nas/../x", "smb:///x", "nas:x/y"] { assert_eq!(u(s), Err(Falsch::Unklar), "{s}") }
        let a = Adresse::neu("smb://nas/Daten/Kunden").unwrap(); assert_eq!((a.lesbar().as_str(), a.name().as_str()), (r"\\nas\Daten\Kunden", "Kunden")); assert_eq!(Adresse::neu(&a.lesbar()).unwrap(), a);
    }
    #[test] fn seitenleiste() {
        let leer = "<xbel>\n</xbel>\n"; let a = Adresse::neu("nas/A & B").unwrap(); let t = ergaenzt(leer, &a, 7).unwrap(); assert!(t.contains("href=\"smb://nas/A%20%26%20B\"") && t.contains("<title>A &amp; B</title>") && t.ends_with("</bookmark>\n</xbel>\n")); assert!(ergaenzt(&t, &a, 8).is_none());
        let b = ergaenzt(&t, &Adresse::neu("alt/A & B").unwrap(), 9).unwrap(); assert!(b.contains("<title>A &amp; B (alt)</title>")); let mit = Adresse::neu("smb://anna@nas/A%20%26%20B").unwrap(); let c = ergaenzt(&b, &mit, 9).unwrap(); assert!(c.contains("href=\"smb://anna@nas/A%20%26%20B\"") && c.matches("<bookmark ").count() == 2); assert!(ergaenzt(&c, &mit, 9).is_none() && ergaenzt(&c, &a, 9).is_none()); assert!(ergaenzt("kaputt", &a, 1).is_none());
    }
    #[test] fn ablehnung_heisst_anmelden() { for liste in [true, false] { for e in [libc::EINVAL, libc::EACCES, libc::EPERM] { assert_eq!(grund(e, liste), Grund::Anmeldung) } } assert_eq!((grund(libc::ENOENT, true), grund(libc::ENOENT, false)), (Grund::Kein, Grund::Fehlt)); assert_eq!(grund(libc::ETIMEDOUT, true), Grund::Stumm); }
    #[test] fn ende_steht_immer() { let mut z = [1i8; 5]; unsafe { legen(z.as_mut_ptr().cast(), 5, b"abcdefg") } assert_eq!(z, [97, 98, 99, 100, 0]); }
}
