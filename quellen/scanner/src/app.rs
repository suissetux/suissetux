// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Zustand des Fensters und alles, was darin geschieht. Schweres (Lesen, Rechnen, Scannen, Speichern) läuft auf eigenen Fäden und meldet sich über `Post`.
use crate::{aktion::{self, Aktion}, ausgabe::{Gegenueber, Ueberschreiben}, dialoge::Dialog, editor::Editor, flaeche, halt, konfig::{self, Aussehen, Konfig, Vorschauart}, liste::Liste, namen::Namen, ocr::Schlange, profil::{self, Profil}, speicher::{Fund, Seite, Sitzung}, stil::Farben, teile::EINGABE, teilen::Teiler, texte::{t, tf}};
use iced::{Point, Rectangle, Size, Subscription, Task, Theme, Vector, futures::{StreamExt, channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded}, stream::BoxStream}, keyboard::{self, Key, Modifiers, key::Named}, widget::{image::Handle, operation}, window};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc}, time::{Duration, Instant}}; pub type T = Task<Message>;

/// Eine Änderung am Zustand, die ein Knopf oder ein Faden auslöst
#[derive(Clone)] pub struct Tat(Arc<dyn Fn(&mut App) -> T + Send + Sync>); impl std::fmt::Debug for Tat { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Tat") } }
pub fn tat(f: impl Fn(&mut App) + Send + Sync + 'static) -> Message { Message::Tat(Tat(Arc::new(move |a| { f(a); T::none() }))) }
pub fn tat_mit(f: impl Fn(&mut App) -> T + Send + Sync + 'static) -> Message { Message::Tat(Tat(Arc::new(f))) }
/// Für Ergebnisse von Fäden, die nur einmal ankommen
pub fn einmal(f: impl FnOnce(&mut App) -> T + Send + 'static) -> Message { let f = Mutex::new(Some(f)); tat_mit(move |a| { let g = f.lock().unwrap().take(); g.map_or_else(T::none, |g| g(a)) }) }
/// Zeile einer Auswahlliste oder eines Menüs
#[derive(Clone, Debug, Default)] pub struct Eintrag { pub text: String, pub zeichen: Option<&'static str>, pub kuerzel: String, pub m: Option<Message>, pub an: bool, pub strich: bool, pub gefahr: bool }
impl Eintrag { pub fn neu(text: impl Into<String>, an: bool, m: Message) -> Self { Self { text: text.into(), an, m: Some(m), ..Default::default() } } pub fn strich() -> Self { Self { strich: true, ..Default::default() } } pub fn mit(self, z: &'static str) -> Self { Self { zeichen: Some(z), ..self } } }
#[derive(Clone, Copy, Debug)] pub enum Maus { Bei(Point), Raus, Druck, Los, Rechts, Doppelt, Rollt(f32, Size) }
#[derive(Clone, Debug)] pub enum Message { Nichts, Tat(Tat), Tun(Aktion), Liste(Arc<Vec<Eintrag>>, Rectangle), ListeZu, Waehle(usize), Taste(window::Id, keyboard::Event), Mods(Modifiers), Groesse(window::Id, Size), Bild(Instant), Uhr, ZuWunsch(window::Id), Zu(window::Id), Abgelegt(PathBuf), Gitter(Maus), Blick(Option<window::Id>, Option<f32>, Size), DialogZu, DialogOk }

/// Verbindung der Fäden zum Fenster
#[derive(Clone)] pub struct Post { tx: UnboundedSender<Message>, offen: Arc<AtomicUsize> }
impl Post {
    pub fn senden(&self, m: Message) { let _ = self.tx.unbounded_send(m); } pub fn tun(&self, f: impl FnOnce(&mut App) + Send + 'static) { self.senden(einmal(move |a| { f(a); T::none() })) }
    pub fn hintergrund(&self, f: impl FnOnce(&Post) + Send + 'static) { struct Zaehler(Arc<AtomicUsize>); impl Drop for Zaehler { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } } self.offen.fetch_add(1, Ordering::SeqCst); let z = Zaehler(self.offen.clone()); let p = self.clone(); std::thread::spawn(move || { let _z = z; f(&p) }); }
}
#[derive(Clone)] pub struct Eingang(Arc<Mutex<Option<UnboundedReceiver<Message>>>>); impl std::hash::Hash for Eingang { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { h.write_u8(1) } }
fn strom(e: &Eingang) -> BoxStream<'static, Message> { match e.0.lock().unwrap().take() { Some(r) => r.boxed(), None => iced::futures::stream::pending().boxed() } }

/// Laufender Vorgang, unten rechts mit Fortschritt zu sehen
pub struct Vorgang { pub id: u64, pub art: Art, pub text: String, pub stand: Option<f32>, pub zahl: String, pub ab: Arc<AtomicBool> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Art { Scan, Speichern, Einlesen, Ocr, Andere }
pub struct Hinweis { pub id: u64, pub text: String, pub datei: Option<PathBuf>, pub zuruecknehmen: bool, pub seit: Instant }
/// Rückfrage eines Fadens; er wartet, bis eine Antwort kommt
#[derive(Clone, Debug)] pub enum Frage { Ueberschreiben { pfad: PathBuf, mehrere: bool }, Nochmal(String), Passwort { datei: String, falsch: bool, wort: String }, Weiter(usize) }
#[derive(Clone, Debug)] pub enum Antwort { Ueberschreiben(Ueberschreiben), Ja(bool), Wort(Option<String>) }
pub struct Gegen { pub post: Post, pub id: u64 }
impl Gegen { fn fragen(&self, f: Frage) -> Option<Antwort> { let (tx, rx) = mpsc::channel(); self.post.senden(einmal(move |a| a.dialog(Dialog::Frage(f, tx)))); rx.recv().ok() } }
impl Gegenueber for Gegen {
    fn stand(&self, was: &str, n: usize, von: usize) { let (id, was) = (self.id, was.to_owned()); self.post.tun(move |a| if let Some(v) = a.vorgaenge.iter_mut().find(|v| v.id == id) { if !was.is_empty() { v.text = was } v.stand = (von > 0).then(|| n as f32 / von as f32); v.zahl = if von > 1 { format!("{n} / {von}") } else { String::new() } }) }
    fn ueberschreiben(&self, p: &Path, mehrere: bool) -> Ueberschreiben { match self.fragen(Frage::Ueberschreiben { pfad: p.into(), mehrere }) { Some(Antwort::Ueberschreiben(u)) => u, _ => Ueberschreiben::Abbrechen } } fn nochmal(&self, f: &str) -> bool { matches!(self.fragen(Frage::Nochmal(f.into())), Some(Antwort::Ja(true))) } fn weiter(&self, nr: usize) -> bool { matches!(self.fragen(Frage::Weiter(nr)), Some(Antwort::Ja(true))) }
    fn passwort(&self, d: &str, n: usize) -> Option<String> { match self.fragen(Frage::Passwort { datei: d.into(), falsch: n > 0, wort: String::new() }) { Some(Antwort::Wort(w)) => w, _ => None } } fn ziel(&self, v: &Path) -> Option<PathBuf> { crate::dienste::speichern(t("Speichern unter"), v, crate::dienste::Filter::Beides).ok().flatten() }
    fn fertig(&self, p: &Path, n: usize) { let p = p.to_path_buf(); self.post.tun(move |a| a.gespeichert_melden(&p, n)) }
    fn ohne_text(&self, n: usize) { let s = crate::ausgabe::ohne_text(n); self.post.tun(move |a| { a.hinweise.retain(|h| h.text != s); a.hinweis(s) }) }
}

/// Miniaturen: immer nur das rechnen, was gerade zu sehen ist oder gleich kommt
pub struct Klein { pub schluessel: u64, pub px: u32, pub handle: Handle, pub masse: Size, pub _halt: Option<iced::widget::image::Allocation> }
type Auftraege = (Mutex<(Vec<(Seite, u64, u32)>, bool)>, Condvar); pub struct Bilder { pub fertig: HashMap<u64, Klein>, auftraege: Arc<Auftraege>, laeuft: Arc<Mutex<HashSet<(u64, u64, u32)>>>, faeden: usize }
impl Drop for Bilder { fn drop(&mut self) { self.auftraege.0.lock().unwrap().1 = true; self.auftraege.1.notify_all() } }
/// Kennung des Aussehens einer Seite: Datei und Bearbeitung
pub fn schluessel(s: &Seite) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (Arc::as_ptr(&s.datei) as usize).hash(&mut h); if !s.schritte.is_empty() { serde_json::to_string(&s.schritte).unwrap_or_default().hash(&mut h) } h.finish() }
pub fn handle(b: crate::bild::Bild) -> Handle { Handle::from_rgba(b.b as u32, b.h as u32, b.rgba()) }
impl Bilder {
    fn neu() -> Self { Self { fertig: HashMap::new(), auftraege: Arc::default(), laeuft: Arc::default(), faeden: 0 } }
    fn bestellen(&mut self, v: Vec<(Seite, u64, u32)>, post: &Post) {
        let v: Vec<_> = { let l = self.laeuft.lock().unwrap(); v.into_iter().filter(|(s, k, px)| !l.contains(&(s.nr, *k, *px)) && self.fertig.get(&s.nr).is_none_or(|f| f.schluessel != *k || f.px != *px)).collect() }; let n = v.len(); { let mut a = self.auftraege.0.lock().unwrap(); a.0 = v; a.0.reverse() } let soll = n.min(std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6)); self.auftraege.1.notify_all();
        while self.faeden < soll { self.faeden += 1; let (a, l, post) = (self.auftraege.clone(), self.laeuft.clone(), post.clone()); std::thread::spawn(move || loop {
            let (s, k, px) = { let mut q = a.0.lock().unwrap(); loop { if q.1 { return } if let Some(x) = q.0.pop() { l.lock().unwrap().insert((x.0.nr, x.1, x.2)); break x } q = a.1.wait(q).unwrap() } }; post.offen.fetch_add(1, Ordering::SeqCst); let nr = s.nr; let r = s.bild().map(|b| { let m = Size::new(b.b as f32, b.h as f32); (handle(b.miniatur(px as usize)), m) }); drop(s); l.lock().unwrap().remove(&(nr, k, px));
            post.senden(einmal(move |a| { let Ok((h, masse)) = r else { return T::none() }; let neu = Klein { schluessel: k, px, handle: h.clone(), masse, _halt: None }; if a.trocken { a.bilder.fertig.insert(nr, neu); return T::none() }
                iced::widget::image::allocate(h).map(move |r| { let neu = Klein { schluessel: neu.schluessel, px: neu.px, handle: neu.handle.clone(), masse: neu.masse, _halt: r.ok() }; einmal(move |a| { if a.liste.stelle(nr).is_some() { a.bilder.fertig.insert(nr, neu); } T::none() }) }) })); post.offen.fetch_sub(1, Ordering::SeqCst);
        }); }
    }
}
/// Eine Seite gross ansehen: im Vorschaubereich oder in einem eigenen Fenster
#[derive(Default)] pub struct Blick { pub nr: Option<u64>, pub zoom: Option<f32>, pub flaeche: Size, pub bild: Option<Gezeigt>, bestellt: Option<(u64, u32)>, _halt: Option<iced::widget::image::Allocation> }
impl Blick { pub fn auf(nr: Option<u64>, flaeche: Size) -> Self { Self { nr, flaeche, ..Default::default() } } }
pub struct Gezeigt { pub nr: u64, pub schluessel: u64, pub px: u32, pub handle: Handle, pub masse: Size }
#[derive(Default)] pub struct Gitter { pub y: f32, pub sicht: Size, pub maus: Option<Point>, druck: Option<(Point, Option<u64>)>, pub zieht: Option<usize>, pub rahmen: Option<Rectangle>, anker: Option<u64>, vorher: std::collections::BTreeSet<u64> }
/// Raster der Miniaturen
#[derive(Clone, Copy, Debug)] pub struct Form { pub spalten: usize, pub b: f32, pub h: f32, pub links: f32, pub n: usize } pub const LUFT: f32 = 10.0;
impl Form {
    pub fn neu(breite: f32, miniatur: f32, zahlen: bool, n: usize) -> Self { let (b, h) = (miniatur + 24., miniatur + 24. + if zahlen { 24. } else { 0. }); let platz = (breite - 2. * LUFT - 8.).max(b); let spalten = ((platz / b) as usize).max(1); Self { spalten, b, h, links: LUFT + ((platz - spalten as f32 * b) / 2.).max(0.).min(if n < spalten { 0. } else { f32::MAX }), n } }
    pub fn zeilen(&self) -> usize { self.n.div_ceil(self.spalten) } pub fn hoehe(&self) -> f32 { self.zeilen() as f32 * self.h + 2. * LUFT } pub fn kasten(&self, i: usize) -> Rectangle { Rectangle::new(Point::new(self.links + (i % self.spalten) as f32 * self.b, LUFT + (i / self.spalten) as f32 * self.h), Size::new(self.b, self.h)) }
    pub fn bei(&self, p: Point) -> Option<usize> { let (x, y) = ((p.x - self.links) / self.b, (p.y - LUFT) / self.h); if x < 0. || y < 0. || x as usize >= self.spalten { return None } let i = y as usize * self.spalten + x as usize; (i < self.n && self.kasten(i).shrink(4.).contains(p)).then_some(i) }
    /// Stelle, vor der ein gezogenes Blatt landet
    pub fn einfuegen(&self, p: Point) -> usize { let z = ((p.y - LUFT) / self.h).max(0.) as usize; let s = ((p.x - self.links) / self.b + 0.5).clamp(0., self.spalten as f32) as usize; (z * self.spalten + s).min(self.n) }
    pub fn sichtbar(&self, y: f32, h: f32) -> std::ops::Range<usize> { let von = ((y - LUFT) / self.h).max(0.) as usize; let bis = ((y + h - LUFT) / self.h).max(0.) as usize + 1; (von * self.spalten).min(self.n)..(bis * self.spalten).min(self.n) }
}
pub struct Popup { pub v: Arc<Vec<Eintrag>>, pub ort: Rectangle, pub stelle: Option<usize>, pub seit: Instant }
/// Schreibt Einstellungen und Profile gebündelt auf die Platte
struct Schreiber(Option<mpsc::Sender<(Konfig, Vec<Profil>)>>, Option<std::thread::JoinHandle<()>>);
impl Schreiber { fn neu(post: Post) -> Self { let (tx, rx) = mpsc::channel::<(Konfig, Vec<Profil>)>(); Self(Some(tx), Some(std::thread::spawn(move || while let Ok(mut v) = rx.recv() { while let Ok(n) = rx.recv_timeout(Duration::from_millis(250)) { v = n } if let Err(e) = v.0.speichern().and_then(|_| konfig::profile_speichern(&v.1)) { post.tun(move |a| a.hinweis(tf("Einstellungen nicht gespeichert: {n}", &[("{n}", &e)]))) } }))) } }
impl Drop for Schreiber { fn drop(&mut self) { self.0 = None; if let Some(f) = self.1.take() { let _ = f.join(); } } }

pub const GITTER: &str = "gitter"; pub const DIALOGROLLEN: &str = "dialog"; const EINBLENDEN: f32 = 0.14; pub const LEISTE_BREIT: f32 = 1130.0;
pub struct App {
    pub f: Farben, pub text: f32, pub tempo: f32, pub jetzt: Instant, pub trocken: bool, /** im Test: was nach aussen gegangen wäre */ pub getan: Vec<String>, pub groesse: Size, pub mods: Modifiers,
    pub k: Konfig, k_alt: Konfig, pub profile: Vec<Profil>, profile_alt: Vec<Profil>, schreiber: Option<Schreiber>, pub liste: Liste, stand_alt: u64, pub sitzung: Option<Arc<Sitzung>>, pub namen: Arc<Namen>, pub schlange: Schlange, pub post: Post, eingang: Eingang,
    pub dialoge: Vec<Dialog>, pub dialog_seit: Instant, pub popup: Option<Popup>, pub vorgaenge: Vec<Vorgang>, pub hinweise: Vec<Hinweis>, nr: u64, pub bilder: Bilder, pub blick: Blick, pub fenster: HashMap<window::Id, Blick>, pub haupt: Option<window::Id>, pub gitter: Gitter, pub editor: Option<Editor>,
    pub kopiert: Vec<Seite>, pub kopie_marke: Option<u64>, pub teiler: Option<Teiler>, pub fund: Option<Fund>, pub ocr_stand: (usize, usize), pub aussen: Arc<Mutex<HashSet<u64>>>, pub zaehler: u64, /** Befehl, dessen Kürzel gerade aufgenommen wird */ pub kuerzel_fuer: Option<Aktion>, pub ende: Arc<AtomicBool>, voll: Arc<Mutex<Option<(u64, Arc<crate::bild::Bild>)>>>,
}
impl App {
    /// Ohne Fenster und ohne Spuren auf der Platte (Tests)
    pub fn neu() -> Self {
        let e = kern::einstellungen::Einstellungen::laden(); symbole::setzen(e.symbolwahl()); let k = Konfig::laden(); let profile = konfig::profile(); let jetzt = Instant::now(); let (tx, rx) = unbounded(); let dunkel = match k.aussehen { Aussehen::System => e.dunkel(), a => a == Aussehen::Dunkel };
        Self { f: Farben::design(dunkel, &e.design), text: e.text(), tempo: e.tempo().faktor(), jetzt, trocken: true, getan: vec![], groesse: Size::new(1290., 800.), mods: Modifiers::empty(), k_alt: k.clone(), profile_alt: profile.clone(), schreiber: None, blick: Blick::default(), k, profile, liste: Liste::default(), stand_alt: 0, sitzung: None, namen: Arc::default(), schlange: Schlange::default(), post: Post { tx, offen: Arc::default() }, eingang: Eingang(Arc::new(Mutex::new(Some(rx)))), dialoge: vec![], dialog_seit: jetzt, popup: None, vorgaenge: vec![], hinweise: vec![], nr: 0, bilder: Bilder::neu(), fenster: HashMap::new(), haupt: None, gitter: Gitter::default(), editor: None, kopiert: vec![], kopie_marke: None, teiler: None, fund: None, ocr_stand: (0, 0), aussen: Arc::default(), zaehler: 0, kuerzel_fuer: None, ende: Arc::default(), voll: Arc::default() }
    }
    pub fn start(dateien: Vec<PathBuf>) -> (Self, T) {
        let mut a = Self::neu(); a.trocken = false; a.schreiber = Some(Schreiber::neu(a.post.clone())); let x = a.text.min(1.25) / a.text; let g = |b: f32, h: f32| Size::new(b, h);
        let (id, auf) = window::open(window::Settings { size: g(1290. * x, 800. * x), /* iced nimmt diese Angabe beim Öffnen ohne die Textgrösse */ min_size: Some(g(620., 420.)), exit_on_close_request: false, platform_specific: plattform(), ..Default::default() }); a.haupt = Some(id);
        match Sitzung::neu() { Ok(s) => a.sitzung = Some(Arc::new(s)), Err(e) => a.dialoge.push(Dialog::Fehler { text: t("Der Ordner für die Seiten lässt sich nicht anlegen.").into(), mehr: Some(e), offen: false, nochmal: None }) }
        a.fund = Fund::suchen(); if a.fund.is_some() { if a.k.sitzung_behalten { a.wiederherstellen() } else { a.dialoge.push(Dialog::Wiederherstellen) } }
        a.teiler = Teiler::starten(&a.k); aussehen_beobachten(&a.post, a.ende.clone()); let mut v = vec![auf.map(|_| Message::Nichts)]; if !dateien.is_empty() { v.push(a.uebernehmen(dateien)) } (a, Task::batch(v))
    }
    pub fn thema(&self, _: window::Id) -> Theme { self.f.thema() } pub fn faktor(&self, _: window::Id) -> f32 { self.text }
    pub fn titel(&self, w: window::Id) -> String { let n = "Sui-Scanner"; if let Some(b) = self.fenster.get(&w) { return b.nr.and_then(|n| self.liste.stelle(n)).map_or(n.into(), |i| tf("Seite {n} von {a}", &[("{n}", &(i + 1).to_string()), ("{a}", &self.liste.seiten.len().to_string())]) + " – " + n) } profil::standard(&self.profile).map_or(n.into(), |i| format!("{n} – {}", self.profile[i].name)) }
    pub fn bewegt(&self) -> bool { self.tempo > 0. && !self.trocken }
    /// Weiches Einblenden, 0 bis 1
    pub fn anteil(&self, seit: Instant) -> f32 { if !self.bewegt() { return 1. } let x = (self.jetzt.saturating_duration_since(seit).as_secs_f32() / (EINBLENDEN * self.tempo)).min(1.); 1. - (1. - x).powi(2) }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![Subscription::run_with(self.eingang.clone(), strom), iced::event::listen_with(hoeren), window::resize_events().map(|(w, g)| Message::Groesse(w, g)), window::close_requests().map(Message::ZuWunsch), window::close_events().map(Message::Zu)];
        if self.anteil(self.dialog_seit) < 1. || self.popup.as_ref().is_some_and(|p| self.anteil(p.seit) < 1.) || self.hinweise.iter().any(|h| self.anteil(h.seit) < 1.) || self.gitter.zieht.is_some() || self.bewegt() && self.vorgaenge.iter().any(|v| v.stand.is_none()) { v.push(window::frames().map(Message::Bild)) } if !self.hinweise.is_empty() { v.push(iced::time::every(Duration::from_millis(500)).map(|_| Message::Uhr)) } Subscription::batch(v)
    }
    pub fn update(&mut self, m: Message) -> T {
        if let Message::Bild(n) = m { self.jetzt = n; return self.randrollen() } let r = self.tue(m); let n = self.nachher(); Task::batch([r, n])
    }
    fn tue(&mut self, m: Message) -> T {
        match m {
            Message::Nichts | Message::Bild(_) => {} Message::Tat(f) => return (f.0)(self), Message::Tun(a) => { self.popup = None; return self.tun(a) } Message::Liste(v, ort) => { self.jetzt = Instant::now(); self.popup = (!v.is_empty()).then(|| Popup { stelle: None, v, ort, seit: self.jetzt }) } Message::ListeZu => self.popup = None,
            Message::Waehle(i) => if let Some(m) = self.popup.take().and_then(|p| p.v.get(i).and_then(|e| e.m.clone())) { return self.tue(m) }, Message::Mods(x) => self.mods = x, Message::Taste(w, e) => return self.taste(w, e), Message::Uhr => { let n = Instant::now(); self.jetzt = n; self.hinweise.retain(|h| n.duration_since(h.seit) < Duration::from_secs(6)) }
            Message::Groesse(w, g) => if Some(w) == self.haupt { self.groesse = g; self.popup = None }, Message::ZuWunsch(w) => if Some(w) == self.haupt { return self.beenden() } else { return window::close(w) }, Message::Zu(w) => { self.fenster.remove(&w); if Some(w) == self.haupt { return self.schluss() } }
            Message::Abgelegt(p) => return self.uebernehmen(vec![p]), Message::Gitter(m) => return self.gitter_maus(m), Message::Blick(w, z, g) => { let b = match w { Some(w) => match self.fenster.get_mut(&w) { Some(b) => b, None => return T::none() }, None => &mut self.blick }; b.zoom = z; b.flaeche = g }
            Message::DialogZu => return self.dialog_zu(), Message::DialogOk => return self.dialog_ok(),
        } T::none()
    }
    /// Nach jeder Nachricht: speichern, was sich geändert hat, und bestellen, was zu sehen ist
    fn nachher(&mut self) -> T {
        if self.k != self.k_alt || self.profile != self.profile_alt { self.k_alt = self.k.clone(); self.profile_alt = self.profile.clone(); if let Some(Schreiber(Some(s), _)) = &self.schreiber { let _ = s.send((self.k.clone(), self.profile.clone())); } let e = kern::einstellungen::Einstellungen::laden(); self.farben(match self.k.aussehen { Aussehen::System => e.dunkel(), a => a == Aussehen::Dunkel }, &e.design) }
        use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); for s in &self.liste.seiten { (s.nr, schluessel(s)).hash(&mut h) } let stand = h.finish(); if stand != self.stand_alt { self.stand_alt = stand; if let Some(s) = &self.sitzung { s.merken(&self.liste.seiten) } let da: HashSet<u64> = self.liste.seiten.iter().map(|s| s.nr).collect(); self.bilder.fertig.retain(|n, _| da.contains(n)); *self.aussen.lock().unwrap() = da }
        self.miniaturen(); self.blicke()
    }
    fn farben(&mut self, dunkel: bool, design: &str) { self.f = Farben::design(dunkel, design) } pub fn aussehen_neu(&mut self) { let e = kern::einstellungen::Einstellungen::laden(); (self.text, self.tempo) = (e.text(), e.tempo().faktor()); symbole::setzen(e.symbolwahl()); self.farben(match self.k.aussehen { Aussehen::System => e.dunkel(), a => a == Aussehen::Dunkel }, &e.design) }

    // ---- Miniaturen und Vorschau ----
    pub fn form(&self) -> Form { Form::neu(self.gitter.sicht.width, self.k.miniatur as f32, self.k.seitenzahlen, self.liste.seiten.len()) }
    /// Bildpunkte je Miniatur in Stufen, damit beim Vergrössern nicht dauernd neu gerechnet wird
    fn stufe(&self) -> u32 { let soll = self.k.miniatur as f32 * self.text * crate::rollen::massstab(); [96, 128, 192, 256, 384, 512, 768, 1024, 1536].into_iter().find(|s| *s as f32 >= soll).unwrap_or(2048) }
    fn miniaturen(&mut self) {
        if self.gitter.sicht.width <= 0. { return } let f = self.form(); let (y, h) = (self.gitter.y, self.gitter.sicht.height); let px = self.stufe(); let sicht = f.sichtbar(y, h); let mut v: Vec<usize> = sicht.clone().collect(); let nah = f.sichtbar(y - h, 3. * h); v.extend(nah.filter(|i| !sicht.contains(i))); if self.dialoge.iter().any(|d| matches!(d, Dialog::Beidseitig { .. })) { v = (0..f.n).collect() }
        // Weit Entferntes loslassen, sonst wächst der Speicher bei vielen hundert Seiten
        if f.n > 200 { let weit = f.sichtbar(y - 4. * h, 9. * h); let da: HashSet<u64> = weit.map(|i| self.liste.seiten[i].nr).collect(); self.bilder.fertig.retain(|n, _| da.contains(n)) } let auftraege = v.into_iter().map(|i| { let s = &self.liste.seiten[i]; (s.clone(), schluessel(s), px) }).collect(); self.bilder.bestellen(auftraege, &self.post)
    }
    fn blicke(&mut self) -> T {
        if self.k.vorschau_an { if self.blick.nr.is_none_or(|n| self.liste.stelle(n).is_none() || !self.liste.wahl.contains(&n) && !self.liste.wahl.is_empty()) { self.blick.nr = self.liste.seiten.iter().find(|s| self.liste.wahl.contains(&s.nr)).or(self.liste.seiten.first()).map(|s| s.nr); self.blick.zoom = None } } else { self.blick = Blick::default() }
        let zu: Vec<window::Id> = self.fenster.iter().filter(|(_, b)| b.nr.is_none_or(|n| self.liste.stelle(n).is_none())).map(|(w, _)| *w).collect(); let mut t: Vec<T> = zu.into_iter().map(window::close).collect(); let ids: Vec<Option<window::Id>> = self.fenster.keys().map(|w| Some(*w)).chain([None]).collect(); let je = self.text * crate::rollen::massstab();
        for w in ids { let Some(b) = (match w { Some(w) => self.fenster.get_mut(&w), None => Some(&mut self.blick) }) else { continue }; let Some(s) = b.nr.and_then(|n| self.liste.seiten.iter().find(|s| s.nr == n)) else { b.bild = None; continue }; if b.flaeche.width < 1. { continue }
            let k = schluessel(s); let masse = b.bild.as_ref().filter(|g| g.nr == s.nr).map(|g| g.masse).or(self.bilder.fertig.get(&s.nr).map(|k| k.masse)); let soll = masse.map(|m| { let z = b.zoom.unwrap_or_else(|| flaeche::passend(m, b.flaeche, flaeche::RAND) * je); (m.width.max(m.height) * z.min(1.)) as u32 }).unwrap_or(1024); let voll = masse.map_or(u32::MAX, |m| m.width.max(m.height) as u32); let px = [512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192].into_iter().find(|p| *p >= soll).unwrap_or(8192).min(voll);
            if b.bild.as_ref().is_some_and(|g| g.nr == s.nr && g.schluessel == k && g.px >= px) || b.bestellt == Some((k, px)) { continue } b.bestellt = Some((k, px)); let (s, voll) = (s.clone(), self.voll.clone());
            self.post.hintergrund(move |post| { let da = voll.lock().unwrap().as_ref().filter(|v| v.0 == k).map(|v| v.1.clone()); let r = match da { Some(b) => Ok(b), None => s.bild().map(|b| { let b = Arc::new(b); *voll.lock().unwrap() = Some((k, b.clone())); b }) }; let nr = s.nr; let r = r.map(|b| { let m = Size::new(b.b as f32, b.h as f32); (if b.b.max(b.h) as u32 <= px { handle(Arc::unwrap_or_clone(b)) } else { handle(b.miniatur(px as usize)) }, m) });
                post.senden(einmal(move |a| { let Ok((h, masse)) = r else { return T::none() }; let g = Gezeigt { nr, schluessel: k, px, handle: h.clone(), masse }; let setzen = move |a: &mut App, halt| { let b = match w { Some(w) => a.fenster.get_mut(&w), None => Some(&mut a.blick) }; if let Some(b) = b && b.nr == Some(nr) && b.bestellt == Some((k, px)) { b.bild = Some(g); b._halt = halt; b.bestellt = None } T::none() }; if a.trocken { return setzen(a, None) } let s = Mutex::new(Some(setzen)); iced::widget::image::allocate(h).map(move |r| { let s = s.lock().unwrap().take(); einmal(move |a| s.map_or_else(T::none, |s| s(a, r.ok()))) }) })) })
        } if t.is_empty() { T::none() } else { Task::batch(t.drain(..)) }
    }
    /// Beim Ziehen an den Rand rollt das Raster weiter
    fn randrollen(&mut self) -> T { let (Some(_), Some(p)) = (self.gitter.zieht, self.gitter.maus) else { return T::none() }; let y = p.y - self.gitter.y; let h = self.gitter.sicht.height; let d = if y < 40. { -(40. - y).min(40.) * 0.3 } else if y > h - 40. { (y - h + 40.).min(40.) * 0.3 } else { return T::none() }; operation::scroll_by(GITTER, operation::AbsoluteOffset { x: 0., y: d }) }
    fn gitter_maus(&mut self, m: Maus) -> T {
        let f = self.form(); let nr = |a: &Self, p: Point| f.bei(p).map(|i| a.liste.seiten[i].nr); let (strg, umsch) = (self.mods.command(), self.mods.shift());
        match m {
            Maus::Rollt(y, g) => { (self.gitter.y, self.gitter.sicht) = (y, g) } Maus::Raus => if self.gitter.druck.is_none() { self.gitter.maus = None },
            Maus::Bei(p) => { self.gitter.maus = Some(p); if let Some((von, auf)) = self.gitter.druck && (self.gitter.zieht.is_some() || self.gitter.rahmen.is_some() || von.distance(p) > 6.) { if auf.is_some() { self.gitter.zieht = Some(f.einfuegen(p)) } else { let r = Rectangle::new(Point::new(von.x.min(p.x), von.y.min(p.y)), Size::new((von.x - p.x).abs(), (von.y - p.y).abs())); self.gitter.rahmen = Some(r); self.liste.wahl = self.gitter.vorher.clone(); for i in 0..f.n { if f.kasten(i).shrink(8.).intersects(&r) { self.liste.wahl.insert(self.liste.seiten[i].nr); } } } } }
            Maus::Druck => { let Some(p) = self.gitter.maus else { return T::none() }; let n = nr(self, p); self.gitter.druck = Some((p, n)); match n { Some(n) if umsch => self.bereich(n), Some(n) if strg => { if !self.liste.wahl.remove(&n) { self.liste.wahl.insert(n); } self.gitter.anker = Some(n) } Some(n) => { if !self.liste.wahl.contains(&n) { self.liste.wahl = [n].into() } self.gitter.anker = Some(n); self.blick_auf(n) } None if !strg && !umsch => self.liste.wahl.clear(), None => {} } self.gitter.vorher = self.liste.wahl.clone() }
            Maus::Los => { let d = self.gitter.druck.take(); self.gitter.rahmen = None; if let Some(i) = self.gitter.zieht.take() { self.liste.ordnen(crate::liste::Ordnen::Nach(i)) } else if let Some((_, Some(n))) = d && !strg && !umsch && self.liste.wahl.len() > 1 { self.liste.wahl = [n].into(); self.blick_auf(n) } }
            Maus::Doppelt => if let Some(n) = self.gitter.maus.and_then(|p| nr(self, p)) { self.gitter.druck = None; self.liste.wahl = [n].into(); return self.tun(Aktion::Ansicht) },
            Maus::Rechts => { let Some(p) = self.gitter.maus else { return T::none() }; if let Some(n) = nr(self, p) { if !self.liste.wahl.contains(&n) { self.liste.wahl = [n].into(); self.blick_auf(n) } } else { self.liste.wahl.clear() } let ort = Rectangle::new(Point::new(p.x + self.seitenbreite(), p.y - self.gitter.y + self.leistenhoehe()), Size::ZERO); let v = self.kontext(); return self.tue(Message::Liste(Arc::new(v), ort)) }
        } T::none()
    }
    pub fn blick_auf(&mut self, n: u64) { if self.blick.nr != Some(n) { self.blick.nr = Some(n); self.blick.zoom = None } }
    fn bereich(&mut self, n: u64) { let a = self.gitter.anker.and_then(|a| self.liste.stelle(a)).unwrap_or(0); let b = self.liste.stelle(n).unwrap_or(a); self.liste.wahl = self.liste.seiten[a.min(b)..=a.max(b)].iter().map(|s| s.nr).collect(); self.blick_auf(n) }
    /// Mit den Pfeiltasten durch die Seiten
    fn springen(&mut self, ziel: impl Fn(usize, &Form) -> i64) -> T { let f = self.form(); if f.n == 0 { return T::none() } let jetzt = self.blick.nr.filter(|n| self.liste.wahl.contains(n)).and_then(|n| self.liste.stelle(n)).or_else(|| self.liste.seiten.iter().position(|s| self.liste.wahl.contains(&s.nr))); let i = jetzt.map_or(0, |j| ziel(j, &f).clamp(0, f.n as i64 - 1) as usize); let n = self.liste.seiten[i].nr; if self.mods.shift() { self.bereich(n) } else { self.liste.wahl = [n].into(); self.gitter.anker = Some(n); self.blick_auf(n) } self.zeigen(i) }
    pub fn zeigen(&mut self, i: usize) -> T { let k = self.form().kasten(i); let (y, h) = (self.gitter.y, self.gitter.sicht.height); let ziel = if k.y < y + 4. { k.y - LUFT } else if k.y + k.height > y + h - 4. { k.y + k.height - h + LUFT } else { return T::none() }; self.gitter.y = ziel.max(0.); operation::scroll_to(GITTER, operation::AbsoluteOffset { x: 0., y: ziel.max(0.) }) }
    pub fn blaettern(&mut self, w: Option<window::Id>, um: i64) { let n = self.liste.seiten.len() as i64; let b = match w { Some(w) => self.fenster.get(&w).and_then(|b| b.nr), None => self.blick.nr }; let Some(i) = b.and_then(|b| self.liste.stelle(b)) else { return }; let nr = self.liste.seiten[(i as i64 + um).clamp(0, n - 1) as usize].nr; match w { Some(w) => if let Some(b) = self.fenster.get_mut(&w) && b.nr != Some(nr) { b.nr = Some(nr); b.zoom = None }, None => { self.liste.wahl = [nr].into(); self.gitter.anker = Some(nr); self.blick_auf(nr) } } }
    pub fn zoomen(&mut self, w: Option<window::Id>, stufen: f32) { let je = self.text * crate::rollen::massstab(); let b = match w { Some(w) => match self.fenster.get_mut(&w) { Some(b) => b, None => return }, None => &mut self.blick }; let Some(m) = b.bild.as_ref().map(|g| g.masse) else { return }; let passt = flaeche::passend(m, b.flaeche, flaeche::RAND) * je; b.zoom = Some((b.zoom.unwrap_or(passt) * flaeche::STUFE.powf(stufen)).clamp(passt.min(1.) * 0.5, 16.)) }

    // ---- Tasten ----
    fn taste(&mut self, w: window::Id, e: keyboard::Event) -> T {
        let keyboard::Event::KeyPressed { key, modifiers: m, .. } = e else { return T::none() }; self.mods = m; let named = if let Key::Named(n) = &key { Some(*n) } else { None };
        if let Some(p) = &mut self.popup { let v = p.v.clone(); let gut = |i: &usize| v[*i].m.is_some(); match named { Some(Named::Escape) => self.popup = None, Some(Named::ArrowDown | Named::Tab) => p.stelle = (p.stelle.map_or(0, |s| s + 1)..v.len()).find(gut).or(p.stelle), Some(Named::ArrowUp) => p.stelle = (0..p.stelle.unwrap_or(v.len())).rev().find(gut).or(p.stelle), Some(Named::Enter | Named::Space) => if let Some(i) = p.stelle { return self.tue(Message::Waehle(i)) }, _ => {} } return T::none() }
        if named == Some(Named::Tab) { return if m.shift() { operation::focus_previous() } else { operation::focus_next() } }
        if self.kuerzel_hoeren(&key, m) { return T::none() }
        if !self.dialoge.is_empty() { return match named { Some(Named::Escape) => self.dialog_zu(), Some(Named::Enter) => self.dialog_ok(), Some(Named::F5) if matches!(self.dialoge.last(), Some(Dialog::Geraete { .. })) => { self.suche_starten(); T::none() } _ => T::none() } } if self.editor.is_some() { return self.editor_taste(&key, m) }
        if self.fenster.contains_key(&w) { match named { Some(Named::ArrowLeft | Named::PageUp | Named::ArrowUp) => self.blaettern(Some(w), -1), Some(Named::ArrowRight | Named::PageDown | Named::ArrowDown) => self.blaettern(Some(w), 1), Some(Named::Escape) => return window::close(w), _ => match aktion::aus_taste(&key, m).and_then(|t| aktion::suchen(&self.k, &t)) { Some(Aktion::ZoomPlus) => self.zoomen(Some(w), 1.), Some(Aktion::ZoomMinus) => self.zoomen(Some(w), -1.), Some(a) if a.bild() => { let alt = std::mem::take(&mut self.liste.wahl); if let Some(n) = self.fenster[&w].nr { self.liste.wahl = [n].into() } let r = self.tun(a); if self.editor.is_none() && self.dialoge.is_empty() { let da: HashSet<u64> = self.liste.seiten.iter().map(|s| s.nr).collect(); self.liste.wahl = alt.into_iter().filter(|n| da.contains(n)).collect() } return r } _ => {} } } return T::none() }
        if let Some(a) = aktion::aus_taste(&key, m).and_then(|t| aktion::suchen(&self.k, &t)) { return self.tun(a) } if m.command() || m.alt() { return T::none() }
        match named { Some(Named::ArrowLeft) => self.springen(|i, _| i as i64 - 1), Some(Named::ArrowRight) => self.springen(|i, _| i as i64 + 1), Some(Named::ArrowUp) => self.springen(|i, f| if i < f.spalten { i as i64 } else { (i - f.spalten) as i64 }), Some(Named::ArrowDown) => self.springen(|i, f| if i + f.spalten < f.n { (i + f.spalten) as i64 } else { i as i64 }), Some(Named::Home) => self.springen(|_, _| 0), Some(Named::End) => self.springen(|_, f| f.n as i64), Some(Named::PageUp) => { let z = (self.gitter.sicht.height / self.form().h).max(1.) as usize; self.springen(move |i, f| i as i64 - (z * f.spalten) as i64) } Some(Named::PageDown) => { let z = (self.gitter.sicht.height / self.form().h).max(1.) as usize; self.springen(move |i, f| i as i64 + (z * f.spalten) as i64) } Some(Named::Enter) => self.tun(Aktion::Ansicht), Some(Named::Escape) => { self.liste.wahl.clear(); T::none() } _ => T::none() }
    }

    // ---- Dialoge, Vorgänge, Hinweise ----
    pub fn dialog(&mut self, d: Dialog) -> T { if let Dialog::Fehler { text, mehr, .. } = &d { crate::protokoll::fehler(&format!("{text} {}", mehr.as_deref().unwrap_or_default())) } self.popup = None; self.jetzt = Instant::now(); if self.dialoge.is_empty() { self.dialog_seit = self.jetzt } self.dialoge.push(d); operation::focus(EINGABE) }
    pub fn fehler(&mut self, text: impl Into<String>, mehr: Option<String>) -> T { self.dialog(Dialog::Fehler { text: text.into(), mehr, offen: false, nochmal: None }) }
    pub fn vorgang(&mut self, art: Art, text: impl Into<String>) -> (u64, Arc<AtomicBool>) { self.nr += 1; let ab = Arc::new(AtomicBool::new(false)); self.vorgaenge.push(Vorgang { id: self.nr, art, text: text.into(), stand: None, zahl: String::new(), ab: ab.clone() }); (self.nr, ab) }
    pub fn vorgang_weg(&mut self, id: u64) { self.vorgaenge.retain(|v| v.id != id) } pub fn laeuft(&self, a: Art) -> bool { self.vorgaenge.iter().any(|v| v.art == a) }
    pub fn hinweis(&mut self, text: impl Into<String>) { self.hinweis_mit(text, None, false) } pub fn hinweis_mit(&mut self, text: impl Into<String>, datei: Option<PathBuf>, zuruecknehmen: bool) { if self.k.keine_meldungen && !zuruecknehmen { return } self.nr += 1; self.jetzt = Instant::now(); self.hinweise.push(Hinweis { id: self.nr, text: text.into(), datei, zuruecknehmen, seit: self.jetzt }); if self.hinweise.len() > 4 { self.hinweise.remove(0); } }
    pub fn gespeichert_melden(&mut self, p: &Path, n: usize) { let s = if n == 1 { t("1 Seite gespeichert").into() } else { tf("{n} Seiten gespeichert", &[("{n}", &n.to_string())]) }; self.hinweis_mit(s, Some(p.into()), false) }
    pub fn beenden(&mut self) -> T { let laufend = self.vorgaenge.iter().any(|v| v.art != Art::Ocr); if laufend || self.liste.ungespeichert() && !self.liste.seiten.is_empty() && !self.k.sitzung_behalten && !self.k.ohne_schlussfrage { self.dialog(Dialog::Beenden { laufend }) } else { self.schluss() } }
    pub fn schluss(&mut self) -> T { self.ende.store(true, Ordering::Relaxed); for v in &self.vorgaenge { v.ab.store(true, Ordering::Relaxed) } self.dialoge.clear(); if self.trocken { self.getan.push("beenden".into()); return T::none() } if let Some(s) = self.sitzung.take() { s.schliessen(self.k.sitzung_behalten && !self.liste.seiten.is_empty()) } crate::hinaus::behalten(); self.schreiber = None; self.teiler = None; iced::exit() }

    /// Test: warten, bis alle Fäden fertig sind, und ihre Meldungen verarbeiten
    pub fn abwarten(&mut self) { let ende = Instant::now() + Duration::from_secs(60); let mut ruhig = 0; while ruhig < 3 { let m = { let mut e = self.eingang.0.lock().unwrap(); e.as_mut().and_then(|r| r.try_recv().ok()) }; match m { Some(m) => { let _ = self.update(m); ruhig = 0 } None if self.post.offen.load(Ordering::SeqCst) == 0 && self.bilder.auftraege.0.lock().unwrap().0.is_empty() => { ruhig += 1; std::thread::sleep(Duration::from_millis(3)) } None => { assert!(Instant::now() < ende, "ein Faden wird nicht fertig"); std::thread::sleep(Duration::from_millis(2)) } } } }
    /// Test: verarbeiten, bis `f` gilt
    pub fn abwarten_bis(&mut self, f: impl Fn(&App) -> bool) { let ende = Instant::now() + Duration::from_secs(60); while !f(self) { assert!(Instant::now() < ende, "geschieht nicht"); let m = { let mut e = self.eingang.0.lock().unwrap(); e.as_mut().and_then(|r| r.try_recv().ok()) }; if let Some(m) = m { let _ = self.update(m); } else { std::thread::sleep(Duration::from_millis(2)) } } }
    pub fn vorschau_bereich(&self) -> bool { self.k.vorschauart != Vorschauart::Fenster && (self.k.vorschauart == Vorschauart::Bereich || self.k.vorschau_zuletzt_bereich) }
    pub fn mitte(&self) -> Vector { Vector::new(self.groesse.width / 2., self.groesse.height / 2.) }
}
pub fn plattform() -> window::settings::PlatformSpecific { window::settings::PlatformSpecific { application_id: "suiscanner".into(), ..Default::default() } }
/// Hell oder dunkel, Textgrösse und Tempo ändern sich im laufenden Betrieb
fn aussehen_beobachten(post: &Post, ende: Arc<AtomicBool>) { let post = post.clone(); std::thread::spawn(move || { let stand = || std::fs::metadata(kern::einstellungen::Einstellungen::datei()).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); let mut alt = stand(); while !ende.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(700)); let n = stand(); if n != alt { alt = n; post.tun(|a| a.aussehen_neu()) } } }); }
fn hoeren(e: iced::Event, s: iced::event::Status, w: window::Id) -> Option<Message> { use iced::Event; let frei = s == iced::event::Status::Ignored; match e { Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => Some(Message::Mods(m)), Event::Keyboard(k @ keyboard::Event::KeyPressed { .. }) if frei || matches!(k, keyboard::Event::KeyPressed { key: Key::Named(Named::Escape), .. }) => Some(Message::Taste(w, k)), Event::Window(window::Event::FileDropped(p)) => Some(Message::Abgelegt(p)), _ => None } }
/// Rollt im Dialog zum Element mit dem Fokus
pub fn fokus_zeigen() -> T { iced::advanced::widget::operate(halt::fokus_zeigen(DIALOGROLLEN)).then(|y| operation::scroll_to(DIALOGROLLEN, operation::AbsoluteOffset { x: 0., y })) }
