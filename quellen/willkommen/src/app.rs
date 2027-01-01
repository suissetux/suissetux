// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand des Fensters und was bei jeder Nachricht geschieht
use crate::{ansicht, bilder, grafik, halt, inhalt::{Lektion, PROGRAMME, SCHRITTE, Seite}, stand::Stand, stil::Farben, symbolbild::{self, Wunsch}};
use iced::widget::{image::Handle, operation};
use iced::{Element, Size, Subscription, Task, Theme, keyboard::{self, Key, key::Named}, time::{Duration, Instant}, window};
use kern::einstellungen::{Einstellungen, Lage}; use std::collections::HashMap;
type T = Task<Message>;
pub const FENSTER: Size = Size::new(1140.0, 780.0); pub const INHALT: &str = "inhalt";
const EINBLENDEN: f32 = 0.32;

#[derive(Clone, Debug)]
pub enum Message {
    Nichts, Seite(Seite), Weiter, Zurueck, /// Karte beim Einrichten öffnen, sie gilt dann als erledigt
    Schritt(usize), Haken(usize), Dunkel(bool), Leiste(Lage), Schweben(bool), Lektion(Lektion), /// Installiertes Programm öffnen (Nummer in `apps`)
    Programm(usize), Starten(&'static [&'static str]), Netz, Ueber(&'static str), BeimAnmelden(bool), Freigeben, Freigabe(Result<Option<String>, String>), Neustart, Nie,
    Symbole(Vec<(Wunsch, Option<Handle>)>), Maus(f32), Bild(Instant), Groesse(Size), Vorn(bool), Taste(keyboard::Event), Rollen(f32), Aussehen, Fertig,
}
/// Installiertes Programm mit unserem Satz dazu
#[derive(Clone, Debug)]
pub struct Programm { pub id: String, pub name: String, pub symbol: String, pub datei: std::path::PathBuf, pub text: &'static str }
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Freigabe { #[default] Offen, Laeuft, Code(String), Schon, Fehler }

pub struct App {
    pub f: Farben, pub text: f32, pub tempo: f32, pub seite: Seite, pub stand: Stand, /// Die Seite „Grafiktreiber freigeben“ gehört dazu
    pub mit_freigabe: bool, pub freigabe: Freigabe, pub dunkel: bool, pub lage: Lage, pub schwebend: bool, pub lektion: Lektion, pub apps: Vec<Programm>, pub symbole: HashMap<Wunsch, Option<Handle>>, /// Snapshots gibt es nur mit Btrfs
    pub btrfs: bool, pub stunde: u32, pub breite: f32, pub hoehe: f32, pub maus: f32, maus_ziel: f32, pub vorn: bool, pub jetzt: Instant, pub seit: Instant, pub lektion_seit: Instant, pub konfetti: Option<Instant>, /// Ohne Grafikkarte zeichnet der Prozessor: weniger Bilder je Sekunde
    langsam: bool, /// In Tests: nichts starten, nur merken
    pub trocken: bool, pub getan: Vec<String>,
}
impl App {
    pub fn neu(seite: Seite, stand: Stand, mit_freigabe: bool) -> Self {
        let e = Einstellungen::laden(); symbole::setzen(e.symbolwahl()); let n = Instant::now(); let lang = n - Duration::from_secs(60);
        Self { f: Farben::design(e.dunkel(), &e.design), text: e.text(), tempo: e.tempo().faktor(), seite, stand, mit_freigabe, freigabe: Freigabe::Offen, dunkel: e.dunkel(), lage: e.leiste_lage, schwebend: e.leiste_schwebend, lektion: Lektion::default(), apps: vec![], symbole: HashMap::new(), btrfs: btrfs(), stunde: { use chrono::Timelike; chrono::Local::now().hour() }, breite: FENSTER.width, hoehe: FENSTER.height, maus: 0.0, maus_ziel: 0.0, vorn: true, jetzt: n, seit: lang, lektion_seit: lang, konfetti: None, langsam: std::env::var("ICED_BACKEND").is_ok_and(|b| b == "tiny-skia"), trocken: true, getan: vec![] }
    }
    pub fn start(seite: Seite, stand: Stand, mit_freigabe: bool) -> (Self, T) { let mut a = Self::neu(seite, stand, mit_freigabe); a.trocken = false; a.seit = a.jetzt; a.lektion_seit = a.jetzt; a.apps = programme(); let t = a.symbole_holen(); (a, t) }
    pub fn titel(&self) -> String { herkunft::finden("suissetux-willkommen").map_or("SuisseTux", |a| a.name(kern::sprache::kuerzel())).into() }
    pub fn thema(&self) -> Theme { self.f.thema() }
    pub fn faktor(&self) -> f32 { self.text }
    pub fn view(&self) -> Element<'_, Message> { ansicht::fenster(self) }
    pub fn seiten(&self) -> &'static [Seite] { if self.mit_freigabe { &Seite::ALLE } else { &Seite::ALLE[1..] } }
    pub fn bewegt(&self) -> bool { self.tempo > 0.0 && !self.trocken }
    fn seit(&self, s: Instant) -> f32 { self.jetzt.saturating_duration_since(s).as_secs_f32() }
    /// Sekunden seit dem Öffnen der Seite und seit Beginn der Lektion
    pub fn t(&self) -> f32 { self.seit(self.seit) }
    pub fn lt(&self) -> f32 { self.seit(self.lektion_seit) }
    pub fn konfetti_t(&self) -> Option<f32> { self.konfetti.map(|k| self.seit(k)).filter(|t| *t < bilder::KONFETTI) }
    /// Deckkraft des n-ten Teils der Seite: Sie kommen kurz nacheinander herein
    pub fn blende(&self, n: usize) -> f32 { if !self.bewegt() { return 1.0 } bilder::ausklang((self.t() - 0.05 * n.min(9) as f32 * self.tempo) / (EINBLENDEN * self.tempo)) }
    fn laeuft(&self) -> bool { self.bewegt() && (self.vorn && matches!(self.seite, Seite::Start | Seite::Rundgang | Seite::Sicherheit) || self.t() < 1.2 * self.tempo.max(1.0) || self.konfetti_t().is_some()) }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![iced::event::listen_with(hoeren), Subscription::run(aussehen), Subscription::run(|| { use iced::futures::StreamExt; crate::fenster::wuensche().map(Message::Seite) })];
        if self.laeuft() { v.push(if self.langsam { iced::time::every(Duration::from_millis(50)).map(Message::Bild) } else { window::frames().map(Message::Bild) }) } Subscription::batch(v)
    }
    fn oeffnen(&mut self, s: Seite) -> T { if s == self.seite { return T::none() } self.seite = s; self.jetzt = Instant::now(); self.seit = self.jetzt; self.lektion_seit = self.jetzt; operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y: 0.0 }) }
    fn weiter(&mut self, d: isize) -> T { let v = self.seiten(); let i = v.iter().position(|s| *s == self.seite).unwrap_or(0) as isize + d; if i < 0 || i as usize >= v.len() { return T::none() } let s = v[i as usize]; self.oeffnen(s) }
    pub fn wunsch(&self, p: &Programm) -> Wunsch { symbolbild::app(&p.id, &p.symbol, self.f.dunkel) }
    /// Fehlende Symbole im Hintergrund malen
    fn symbole_holen(&mut self) -> T {
        let mut v: Vec<Wunsch> = self.apps.iter().map(|p| self.wunsch(p)).filter(|w| !self.symbole.contains_key(w)).collect(); v.dedup(); if v.is_empty() || self.trocken { return T::none() } for w in &v { self.symbole.insert(w.clone(), None); }
        Task::perform(tokio::task::spawn_blocking(move || v.into_iter().map(|w| { let b = symbolbild::bild(&w); (w, b) }).collect::<Vec<_>>()), |v| v.map_or(Message::Nichts, Message::Symbole))
    }
    fn starten(&mut self, v: &[&str]) { if self.trocken { self.getan.push(v.join(" ")); return } if let Err(e) = los(v) { eprintln!("suissetux-willkommen: {}: {e}", v[0]) } }
    fn sichern(&self) { if !self.trocken { self.stand.sichern() } }
    pub fn erledigt(&self, i: usize) -> bool { self.stand.erledigt.iter().any(|x| x == SCHRITTE[i].id) }
    pub fn anzahl(&self) -> usize { (0..SCHRITTE.len()).filter(|i| self.erledigt(*i)).count() }
    fn haken(&mut self, i: usize, an: bool) { let vor = self.anzahl(); self.stand.haken(SCHRITTE[i].id, an); if an && vor < SCHRITTE.len() && self.anzahl() == SCHRITTE.len() { self.jetzt = Instant::now(); self.konfetti = Some(self.jetzt) } self.sichern() }
    pub fn update(&mut self, m: Message) -> T {
        match m {
            Message::Nichts => {}
            Message::Seite(s) => { let a = self.oeffnen(s); if self.trocken { return a } return Task::batch([a, window::latest().and_then(window::gain_focus), Task::perform(crate::vorne::vorne(), |()| Message::Nichts)]) }
            Message::Weiter => return self.weiter(1), Message::Zurueck => return self.weiter(-1),
            Message::Schritt(i) => { self.starten(SCHRITTE[i].was); self.haken(i, true) }
            Message::Haken(i) => { let an = !self.erledigt(i); self.haken(i, an) }
            // Die Einstellungen setzen es, damit auch Fensterrahmen und fremde Programme mitziehen
            Message::Dunkel(d) => { self.dunkel = d; self.starten(&["suieinstellungen", "--setzen", if d { "dunkel" } else { "hell" }]) }
            Message::Leiste(l) => { self.lage = l; self.starten(&["suieinstellungen", "--setzen", if l == Lage::Links { "leiste-links" } else { "leiste-mitte" }]) }
            Message::Schweben(an) => { self.schwebend = an; self.starten(&["suieinstellungen", "--setzen", if an { "leiste-schwebend" } else { "leiste-am-rand" }]) }
            Message::Lektion(l) => { self.lektion = l; self.jetzt = Instant::now(); self.lektion_seit = self.jetzt }
            Message::Programm(i) => if let Some(p) = self.apps.get(i) { let d = p.datei.to_string_lossy().into_owned(); self.starten(&["gio", "launch", &d]) },
            Message::Starten(v) => self.starten(v),
            Message::Netz => self.starten(&["xdg-open", herkunft::QUELLE]),
            Message::Ueber(k) => if self.trocken { self.getan.push(format!("ueber {k}")) } else { herkunft::zeigen(k) },
            Message::BeimAnmelden(an) => { self.stand.beim_anmelden = an; self.sichern() }
            Message::Freigeben => { self.freigabe = Freigabe::Laeuft; if self.trocken { self.getan.push("freigeben".into()); return T::none() } return Task::perform(grafik::freigeben(), Message::Freigabe) }
            Message::Freigabe(r) => self.freigabe = match r { Ok(Some(c)) => Freigabe::Code(c), Ok(None) => Freigabe::Schon, Err(e) => { eprintln!("suissetux-willkommen: Freigabe: {e}"); Freigabe::Fehler } },
            Message::Neustart => self.starten(&["systemctl", "reboot"]),
            Message::Nie => { self.stand.grafik_nie = true; self.sichern(); return self.weiter(1) }
            Message::Symbole(v) => self.symbole.extend(v),
            Message::Maus(x) => self.maus_ziel = x,
            Message::Bild(n) => { self.jetzt = n; self.maus += (self.maus_ziel - self.maus) * 0.07; if self.konfetti.is_some() && self.konfetti_t().is_none() { self.konfetti = None } }
            Message::Groesse(g) => (self.breite, self.hoehe) = (g.width, g.height),
            Message::Vorn(v) => { self.vorn = v; self.jetzt = Instant::now() }
            Message::Rollen(y) => return operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y }),
            Message::Aussehen => { let e = Einstellungen::laden(); self.text = e.text(); self.tempo = e.tempo().faktor(); (self.dunkel, self.lage, self.schwebend) = (e.dunkel(), e.leiste_lage, e.leiste_schwebend); let um = self.f.dunkel != self.dunkel; self.f = Farben::design(self.dunkel, &e.design); if symbole::setzen(e.symbolwahl()) || um { return self.symbole_holen() } }
            Message::Fertig => { if self.trocken { self.getan.push("fertig".into()); return T::none() } return iced::exit() }
            Message::Taste(e) => return self.taste(e),
        }
        T::none()
    }
    fn taste(&mut self, e: keyboard::Event) -> T {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = e else { return T::none() };
        match key.as_ref() {
            Key::Named(Named::Tab) if !modifiers.control() => Task::batch([if modifiers.shift() { operation::focus_previous() } else { operation::focus_next() }, iced::advanced::widget::operate(halt::fokus_zeigen(INHALT)).map(Message::Rollen)]),
            Key::Named(Named::Tab) => self.weiter(if modifiers.shift() { -1 } else { 1 }),
            Key::Named(Named::ArrowRight) => self.weiter(1), Key::Named(Named::ArrowLeft) => self.weiter(-1),
            Key::Named(n @ (Named::PageDown | Named::PageUp | Named::ArrowDown | Named::ArrowUp)) => { let k = if matches!(n, Named::PageDown | Named::PageUp) { 0.8 * self.hoehe } else { 60.0 }; operation::scroll_by(INHALT, operation::AbsoluteOffset { x: 0.0, y: if matches!(n, Named::PageDown | Named::ArrowDown) { k } else { -k } }) }
            _ => T::none(),
        }
    }
}
/// Dateisystem der Systempartition
fn btrfs() -> bool { rustix::fs::statfs("/").is_ok_and(|s| s.f_type as i64 & 0xffff_ffff == 0x9123_683E) }
fn programme() -> Vec<Programm> { let alle = kern::apps::alle(); PROGRAMME.iter().filter_map(|(id, text)| alle.iter().find(|a| a.id == *id).map(|a| Programm { id: a.id.clone(), name: a.name.clone(), symbol: a.symbol.clone(), datei: a.datei.clone(), text })).collect() }
/// Startet ein Programm, das weiterläuft, auch wenn dieses Fenster zugeht
fn los(v: &[&str]) -> std::io::Result<()> { use std::{os::unix::process::CommandExt, process::{Command, Stdio}}; let mut k = Command::new(v[0]).args(&v[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn()?; std::thread::spawn(move || k.wait()); Ok(()) }
fn hoeren(e: iced::Event, s: iced::event::Status, _: window::Id) -> Option<Message> { use iced::Event; match e { Event::Keyboard(k @ keyboard::Event::KeyPressed { .. }) if s == iced::event::Status::Ignored || matches!(&k, keyboard::Event::KeyPressed { key: Key::Named(Named::Tab), .. }) => Some(Message::Taste(k)), Event::Window(window::Event::Resized(g)) => Some(Message::Groesse(g)), Event::Window(window::Event::Focused) => Some(Message::Vorn(true)), Event::Window(window::Event::Unfocused) => Some(Message::Vorn(false)), _ => None } }
/// Hell oder dunkel, Textgrösse und Tempo ändern sich im laufenden Betrieb. Gemeldet wird nur eine Änderung.
fn aussehen() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async |mut tx: iced::futures::channel::mpsc::Sender<Message>| { use iced::futures::SinkExt; let stand = || std::fs::metadata(Einstellungen::datei()).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); let mut alt = stand(); loop { tokio::time::sleep(Duration::from_millis(400)).await; let n = stand(); if n != alt { alt = n; if tx.send(Message::Aussehen).await.is_err() { return } } } })
}
