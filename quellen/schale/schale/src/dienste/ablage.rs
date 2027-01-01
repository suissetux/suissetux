// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zwischenablage: hält den Inhalt fest, auch wenn das Programm schliesst, aus dem er stammt, und führt den Verlauf.
//! Eigener Faden mit eigener Verbindung zu KWin (ext-data-control): Ein träges Programm bremst den Desktop so nie.
use super::Ev;
use crate::daten::{Ablageart, Ablagezeile, Ereignis};
use calloop::{EventLoop, channel};
use calloop_wayland_source::WaylandSource;
use kern::ablage::{BILD_MAX, Eintrag, Inhalt, MARKE, TEXT_MAX, Verlauf};
use std::{collections::HashMap, io::{Read, Write}, os::fd::{AsFd, OwnedFd}, sync::Arc, time::{Duration, Instant}};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, backend::ObjectId, event_created_child, globals::{GlobalListContents, registry_queue_init}, protocol::{wl_registry::WlRegistry, wl_seat::WlSeat}};
use wayland_protocols::ext::data_control::v1::client::{ext_data_control_device_v1::{self as dev, ExtDataControlDeviceV1 as Geraet}, ext_data_control_manager_v1::ExtDataControlManagerV1 as Verwalter, ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1 as Angebot}, ext_data_control_source_v1::{self as source, ExtDataControlSourceV1 as Quelle}};

/// Passwortverwaltungen (und Firefox in privaten Fenstern) kennzeichnen so, was niemand merken soll
const GEHEIM: &str = "x-kde-passwordManagerHint";
pub enum Tun { Nehmen(u64), Loeschen(u64), Leeren, Anheften(u64, bool), Merken(bool), Gelesen(u64, Option<Inhalt>) }
pub struct Dienst(channel::Sender<Tun>);
impl Dienst {
    pub fn neu(ev: Ev, merken: bool) -> Self { let (tx, rx) = channel::channel(); let t = tx.clone(); std::thread::Builder::new().name("ablage".into()).spawn(move || if let Err(e) = laufen(ev, t, rx, merken) { eprintln!("Zwischenablage: {e}") }).expect("Faden"); Self(tx) }
    pub fn tun(&self, t: Tun) { let _ = self.0.send(t); }
}
struct Wache {
    qh: QueueHandle<Self>, conn: Connection, verw: Verwalter, geraet: Geraet, angebote: HashMap<ObjectId, Vec<String>>, jetzt: Option<Angebot>, lauf: u64,
    verlauf: Verlauf, merken: bool, /// Letzter lesbarer Inhalt; leer, wenn er geheim, zu gross oder unbekannt war
    letzter: Option<Inhalt>, /// Es liegt etwas in der Zwischenablage, auch wenn es nicht gemerkt wird
    da: bool, zurueck: Vec<Instant>, ev: Ev, tx: channel::Sender<Tun>, ende: bool,
}
type Fehler = Box<dyn std::error::Error>;
fn laufen(ev: Ev, tx: channel::Sender<Tun>, rx: channel::Channel<Tun>, merken: bool) -> Result<(), Fehler> {
    let conn = Connection::connect_to_env()?; let (g, queue) = registry_queue_init::<Wache>(&conn)?; let qh = queue.handle(); let verw: Verwalter = g.bind(&qh, 1..=1, ())?; let sitz: WlSeat = g.bind(&qh, 1..=1, ())?; let geraet = verw.get_data_device(&sitz, &qh, ());
    let mut schleife: EventLoop<Wache> = EventLoop::try_new()?; let lh = schleife.handle(); let mut w = Wache { qh, conn: conn.clone(), verw, geraet, angebote: HashMap::new(), jetzt: None, lauf: 0, verlauf: Verlauf::laden(Verlauf::ordner()), merken, letzter: None, da: false, zurueck: vec![], ev, tx, ende: false };
    WaylandSource::new(conn, queue).insert(lh.clone())?; lh.insert_source(rx, |e, _, w: &mut Wache| match e { channel::Event::Msg(t) => w.tun(t), channel::Event::Closed => w.ende = true }).map_err(|e| e.to_string())?;
    for e in w.verlauf.alle() { w.bild_zeigen(e) } w.melden(); while !w.ende { schleife.dispatch(None, &mut w)? } Ok(())
}
/// Welche Arten von einem Angebot gelesen werden: Text, HTML, Adressen, Bild. Nichts davon heisst: nicht merken.
#[derive(Debug, Default, PartialEq)]
struct Wahl { text: Option<&'static str>, html: bool, adressen: bool, bild: bool }
fn waehlen(arten: &[String]) -> Option<Wahl> {
    let da = |n: &str| arten.iter().any(|a| a == n); if da(GEHEIM) || da(MARKE) { return None }
    let text = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "TEXT", "STRING"].into_iter().find(|n| da(n)); let adressen = da("text/uri-list");
    // Tabellen und Texte kommen oft zusätzlich als Bild: Der Text zählt
    let w = Wahl { text, html: text.is_some() && da("text/html"), adressen, bild: text.is_none() && !adressen && da("image/png") }; (w != Wahl::default()).then_some(w)
}
/// Bis zum Ende lesen, höchstens `max` Bytes und nie länger als die Frist
fn lesen(fd: OwnedFd, max: usize, bis: Instant) -> Option<Vec<u8>> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll}; let mut f = std::fs::File::from(fd); let mut v = vec![]; let mut b = vec![0u8; 64 << 10];
    loop { let r = bis.checked_duration_since(Instant::now())?; let t = Timespec { tv_sec: r.as_secs() as i64, tv_nsec: r.subsec_nanos() as i64 }; match poll(&mut [PollFd::new(&f, PollFlags::IN)], Some(&t)) { Ok(0) => return None, Ok(_) => {} Err(rustix::io::Errno::INTR) => continue, Err(_) => return None }
        match f.read(&mut b) { Ok(0) => return Some(v), Ok(n) => { if v.len() + n > max { return None } v.extend_from_slice(&b[..n]) } Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => return None } }
}
/// Schreiben, ohne an einem Programm hängen zu bleiben, das nicht liest
fn geben(fd: OwnedFd, d: &[u8]) {
    use rustix::{event::{PollFd, PollFlags, Timespec, poll}, fs::{OFlags, fcntl_getfl, fcntl_setfl}}; if let Ok(a) = fcntl_getfl(&fd) { let _ = fcntl_setfl(&fd, a | OFlags::NONBLOCK); } let mut f = std::fs::File::from(fd); let mut n = 0;
    while n < d.len() { match f.write(&d[n..]) { Ok(0) => return, Ok(k) => n += k, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => if !matches!(poll(&mut [PollFd::new(&f, PollFlags::OUT)], Some(&Timespec { tv_sec: 10, tv_nsec: 0 })), Ok(1..)) { return }, Err(_) => return } }
}
/// Zeile für die Anzeige; sehr langer Text wird gekürzt, mehr als drei Zeilen zeigt die Karte nie
fn zeile(e: &Eintrag) -> Ablagezeile {
    let art = match &e.inhalt { Inhalt::Text { text, .. } => Ablageart::Text(text.lines().map(str::trim).filter(|z| !z.is_empty()).take(4).map(|z| z.chars().take(240).collect::<String>()).collect::<Vec<_>>().join("\n")), Inhalt::Bild(_) => Ablageart::Bild,
        i @ Inhalt::Dateien(_) => Ablageart::Dateien(i.pfade().iter().map(|p| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()).collect()) };
    Ablagezeile { nr: e.nr, art, zeit: e.zeit, fest: e.fest }
}
impl Wache {
    fn melden(&self) { let _ = self.ev.send(Ereignis::Ablage(self.verlauf.alle().iter().map(zeile).collect(), self.da)); }
    fn bild_zeigen(&self, e: &Eintrag) { if let Inhalt::Bild(b) = &e.inhalt { let (b, nr, ev) = (b.clone(), e.nr, self.ev.clone()); std::thread::spawn(move || if let Some((g, k, d)) = malen::kleinbild(&b, 760) { let _ = ev.send(Ereignis::Ablagebild(nr, g, k, d)); }); } }
    fn tun(&mut self, t: Tun) {
        match t {
            Tun::Gelesen(l, i) => { if l != self.lauf { return } self.letzter = i.clone(); let Some(i) = i.filter(|_| self.merken) else { return }; let nr = self.verlauf.aufnehmen(i, chrono::Local::now()); if let Some(e) = self.verlauf.finden(nr) { self.bild_zeigen(e) } }
            Tun::Nehmen(nr) => { let Some(i) = self.verlauf.finden(nr).map(|e| e.inhalt.clone()) else { return }; self.anbieten(&i); self.verlauf.aufnehmen(i.clone(), chrono::Local::now()); self.letzter = Some(i); self.da = true; let _ = self.ev.send(Ereignis::AblageBereit); }
            // Gelöscht heisst weg: Auch das Einfügen bringt es nicht zurück
            Tun::Loeschen(nr) => { if self.verlauf.finden(nr).is_some_and(|e| self.letzter.as_ref().is_some_and(|l| l.gleich(&e.inhalt))) { self.wegwerfen() } self.verlauf.loeschen(nr) } Tun::Leeren => { self.wegwerfen(); self.verlauf.leeren() } Tun::Anheften(nr, an) => self.verlauf.anheften(nr, an),
            Tun::Merken(an) => { if an == self.merken { return } self.merken = an; if !an { self.verlauf.leeren() } }
        }
        self.melden()
    }
    fn wegwerfen(&mut self) { self.lauf += 1; self.letzter = None; self.da = false; self.geraet.set_selection(None); let _ = self.conn.flush(); }
    fn anbieten(&self, i: &Inhalt) { let a = Arc::new(i.arten()); let q = self.verw.create_data_source(&self.qh, a.clone()); for (n, _) in a.iter() { q.offer(n.to_string()) } self.geraet.set_selection(Some(&q)); let _ = self.conn.flush(); }
    fn neu(&mut self, a: Option<Angebot>) {
        if let Some(alt) = std::mem::replace(&mut self.jetzt, a.clone()) { self.angebote.remove(&alt.id()); alt.destroy() }
        let Some(a) = a else {
            // Das Programm ist zu, aus dem der Inhalt stammt: Ab jetzt bietet ihn der Desktop an. Streiten zwei darum, gibt er nach.
            self.lauf += 1; let j = Instant::now(); self.zurueck.retain(|t| j - *t < Duration::from_secs(3)); if self.zurueck.len() < 4 && let Some(i) = self.letzter.clone() { self.zurueck.push(j); self.anbieten(&i) } else if self.da { self.da = false; self.melden() } return
        };
        let arten = self.angebote.get(&a.id()).cloned().unwrap_or_default(); let vorher = std::mem::replace(&mut self.da, true); if !vorher { self.melden() } if arten.iter().any(|x| x == MARKE) { return } self.lauf += 1; self.letzter = None; let Some(w) = waehlen(&arten) else { return };
        let holen = |n: &str| { let (l, s) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).ok()?; a.receive(n.into(), s.as_fd()); Some(l) };
        let (text, html, adressen, bild) = (w.text.and_then(holen), w.html.then(|| holen("text/html")).flatten(), w.adressen.then(|| holen("text/uri-list")).flatten(), w.bild.then(|| holen("image/png")).flatten()); let _ = self.conn.flush();
        let (lauf, tx) = (self.lauf, self.tx.clone()); std::thread::spawn(move || {
            let bis = Instant::now() + Duration::from_secs(8); let s = |fd: Option<OwnedFd>| fd.and_then(|f| lesen(f, TEXT_MAX, bis)).map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_string());
            let _ = tx.send(Tun::Gelesen(lauf, Inhalt::aus(s(text), s(html), s(adressen), bild.and_then(|f| lesen(f, BILD_MAX, bis)))));
        });
    }
}
impl Dispatch<WlRegistry, GlobalListContents> for Wache { fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<WlSeat, ()> for Wache { fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<Verwalter, ()> for Wache { fn event(_: &mut Self, _: &Verwalter, _: <Verwalter as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<Angebot, ()> for Wache { fn event(w: &mut Self, a: &Angebot, e: offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { if let offer::Event::Offer { mime_type } = e { w.angebote.entry(a.id()).or_default().push(mime_type) } } }
impl Dispatch<Geraet, ()> for Wache {
    fn event(w: &mut Self, _: &Geraet, e: dev::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e { dev::Event::DataOffer { id } => { w.angebote.insert(id.id(), vec![]); } dev::Event::Selection { id } => w.neu(id), dev::Event::PrimarySelection { id: Some(a) } => { w.angebote.remove(&a.id()); a.destroy() } dev::Event::Finished => w.ende = true, _ => {} }
    }
    event_created_child!(Wache, Geraet, [dev::EVT_DATA_OFFER_OPCODE => (Angebot, ())]);
}
impl Dispatch<Quelle, Arc<Vec<(&'static str, Arc<[u8]>)>>> for Wache {
    fn event(_: &mut Self, q: &Quelle, e: source::Event, a: &Arc<Vec<(&'static str, Arc<[u8]>)>>, _: &Connection, _: &QueueHandle<Self>) {
        match e { source::Event::Send { mime_type, fd } => if let Some((_, d)) = a.iter().find(|x| x.0 == mime_type) { let d = d.clone(); std::thread::spawn(move || geben(fd, &d)); }, source::Event::Cancelled => q.destroy(), _ => {} }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wahl() {
        let w = |v: &[&str]| waehlen(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(w(&["text/html", "text/plain;charset=utf-8", "text/plain"]), Some(Wahl { text: Some("text/plain;charset=utf-8"), html: true, ..Default::default() })); assert_eq!(w(&["text/plain", GEHEIM]), None); assert_eq!(w(&["text/plain", MARKE]), None); assert_eq!(w(&["image/jpeg"]), None);
        assert_eq!(w(&["text/html", "image/png"]), Some(Wahl { bild: true, ..Default::default() })); assert!(w(&["text/plain", "image/png"]).is_some_and(|w| !w.bild)); assert!(w(&["text/uri-list", "image/png"]).is_some_and(|w| w.adressen && !w.bild));
    }
    #[test] fn grosse_daten() {
        let (l, s) = rustix::pipe::pipe().unwrap(); let d = vec![7u8; 3 << 20]; let e = d.clone(); std::thread::spawn(move || geben(s, &e)); assert_eq!(lesen(l, 4 << 20, Instant::now() + Duration::from_secs(20)), Some(d));
        let (l, s) = rustix::pipe::pipe().unwrap(); std::thread::spawn(move || geben(s, &[1; 5000])); assert_eq!(lesen(l, 4000, Instant::now() + Duration::from_secs(20)), None); let (l, _s) = rustix::pipe::pipe().unwrap(); assert_eq!(lesen(l, 10, Instant::now() + Duration::from_millis(50)), None);
    }
}
