// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand des Fensters und was bei jeder Nachricht geschieht
use crate::{fenster::{self, Ereignis}, gesundheit, halt, kwin, programmseite, seiten, stil::{self, Farben}, symbole::{self, Wunsch}, wache};
use daten::{bild::Bild, messer::{Meldung, Werk}, modell::Seite, programme::{self, Programm}, wurzel::Wurzel};
use iced::widget::{image::Handle, operation};
use iced::{Element, Size, Subscription, Task, Theme, keyboard::{self, Key, key::Named}, time::{Duration, Instant}, window};
use std::{collections::HashMap, path::PathBuf, sync::Arc};
type T = Task<Message>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spalte { Name, Prozessor, #[default] Speicher }
#[derive(Clone, Debug)]
pub enum Message {
    Nichts, /// F5 oder Rechtsklick: alles neu lesen
    Neu, Messung(Arc<Bild>), Bericht(String), Zeigen(Option<Seite>), Seite(Seite), Dunkel, BerichtHolen, Antwortzeit, AntwortDa, Karte(usize), /// Gesundheitswerte dieses Laufwerks zeigen
    Gesundheit(String), AlleWerte, Suche(String), Sortieren(Spalte), Alle(bool), Beenden(String), Fragen(String), Sofort, Abbrechen, Beendet(String, usize), Updates, Taste(keyboard::Event), Groesse(Size), Uhr, Bild(Instant), Symbole(Vec<(Wunsch, Option<Handle>)>), Rollen(f32), Aussehen, /// Herkunft, Lizenz und Hinweise
    Ueber,
}
/// Was der Benutzer mit einem Programm schon versucht hat
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Versuch { Laeuft(Instant), /// Läuft trotz der Bitte noch
    Bleibt, /// Kein Prozess hat das Zeichen bekommen
    Fehl }
/// So lange darf sich ein Programm Zeit lassen, bis „Sofort beenden“ erscheint
const GEDULD: Duration = Duration::from_secs(4);
const EINBLENDEN: f32 = 0.14; pub const INHALT: &str = "inhalt"; pub const SUCHE: &str = "suche"; pub const NEIN: &str = "nein"; pub const JA: &str = "ja";
/// Darunter schrumpft die Seitenleiste auf die Symbole
const SCHMAL: f32 = 738.0;
/// Grösse des Fensters beim ersten Öffnen
pub const FENSTER: Size = Size::new(1200.0, 850.0);

pub struct App {
    pub f: Farben, /// Eigene Wahl statt der des Desktops
    pub eigen: Option<bool>, pub text: f32, pub tempo: f32, pub seite: Seite, pub bild: Arc<Bild>, pub breite: f32, pub hoehe: f32, pub karte: usize, /// Laufwerk, dessen Gesundheitswerte zu sehen sind; ohne Wahl das mit dem ernstesten Urteil
    pub laufwerk: Option<String>, pub alle_werte: bool, pub kopiert: Option<Instant>, /// Seit wann der Bericht entsteht
    pub holt: Option<Instant>, pub misst: Option<Instant>, pub suche: String, pub spalte: Spalte, pub abwaerts: bool, pub alle: bool, pub versuche: HashMap<String, Versuch>, pub nachfrage: Option<Programm>, /// Im Dialog hat „Sofort beenden“ den Fokus, sonst „Abbrechen“
    ernst: bool, pub symbole: HashMap<Wunsch, Option<Handle>>,
    pub jetzt: Instant, seite_seit: Instant, werk: Option<Werk>, /// In Tests: nichts am PC ändern, nur merken
    pub trocken: bool, pub getan: Vec<String>,
}
impl App {
    pub fn neu(seite: Seite) -> Self {
        let e = kern::einstellungen::Einstellungen::laden(); ::symbole::setzen(e.symbolwahl()); let n = Instant::now();
        Self { f: Farben::design(e.dunkel(), &e.design), eigen: None, text: e.text(), tempo: e.tempo().faktor(), seite, bild: Arc::default(), breite: FENSTER.width, hoehe: FENSTER.height, karte: 0, laufwerk: None, alle_werte: false, kopiert: None, holt: None, misst: None, suche: String::new(), spalte: Spalte::default(), abwaerts: true, alle: false, versuche: HashMap::new(), nachfrage: None, ernst: false, symbole: HashMap::new(), jetzt: n, seite_seit: n - Duration::from_secs(9), werk: None, trocken: true, getan: vec![] }
    }
    /// `werk` misst schon, während das Fenster noch entsteht
    pub fn start(seite: Seite, werk: Werk) -> (Self, T) { let mut a = Self::neu(seite); a.trocken = false; a.eigen = eigene_lesen().filter(|e| *e != a.f.dunkel); if let Some(d) = a.eigen { a.f = Farben::design(d, &kern::einstellungen::Einstellungen::laden().design); werk.dunkel(d) } a.werk = Some(werk); (a, T::none()) }
    pub fn titel(&self) -> String { "Sui-Systeminfo".into() }
    pub fn thema(&self) -> Theme { self.f.thema() }
    pub fn faktor(&self) -> f32 { self.text }
    pub fn bewegt(&self) -> bool { self.tempo > 0.0 && !self.trocken }
    /// Deckkraft der Seite kurz nach dem Wechsel
    pub fn blende(&self) -> f32 { if !self.bewegt() { return 1.0 } let x = (self.jetzt.saturating_duration_since(self.seite_seit).as_secs_f32() / (EINBLENDEN * self.tempo)).min(1.0); 1.0 - (1.0 - x).powi(2) }
    pub fn schmal(&self) -> bool { self.breite < SCHMAL }
    /// Breite der Seitenleiste samt Trennlinie
    pub fn leiste(&self) -> f32 { if self.schmal() { stil::klein(65.0) + 1.0 } else { stil::knapp(219.0) + 1.0 } }
    /// Rand links und rechts neben den Karten
    pub fn rand(&self) -> f32 { stil::klein(if self.schmal() { 20.0 } else { 32.0 }) }
    /// Platz für die Karten im Mass des Entwurfs, ohne Seitenleiste und Ränder
    pub fn platz(&self) -> f32 { stil::entwurf(self.breite - self.leiste() - 2.0 * self.rand()) }
    pub fn view(&self) -> Element<'_, Message> { let w = self.werk.clone(); wache::wache(seiten::fenster(self), move || if let Some(w) = &w { w.gezeichnet() }) }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![Subscription::run(ereignisse), Subscription::run(aussehen), iced::event::listen_with(hoeren)]; if self.blende() < 1.0 { v.push(window::frames().map(Message::Bild)) }
        if self.kopiert.is_some() || self.holt.is_some() || self.misst.is_some() || self.versuche.values().any(|v| matches!(v, Versuch::Laeuft(_))) { v.push(iced::time::every(Duration::from_millis(500)).map(|_| Message::Uhr)) } Subscription::batch(v)
    }
    fn oeffnen(&mut self, s: Seite) -> T { if s == self.seite { return T::none() } self.seite = s; self.nachfrage = None; self.jetzt = Instant::now(); self.seite_seit = self.jetzt; if let Some(w) = &self.werk { w.seite(s) } operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y: 0.0 }) }
    pub fn programm(&self, k: &str) -> Option<&Programm> { let p = &self.bild.programme; p.apps.iter().chain(&p.prozesse).find(|p| p.schluessel == k) }
    /// Fehlende Symbole im Hintergrund malen
    fn symbole_holen(&mut self) -> T {
        let d = self.f.dunkel; let mut v: Vec<Wunsch> = match self.seite { Seite::Programme => programmseite::zeilen(self).into_iter().map(|p| symbole::app(&p.schluessel, &p.symbol, d)).collect(), Seite::System => self.bild.system.distros.iter().filter(|x| !x.logo.is_empty()).map(|x| symbole::logo(&x.logo, false)).collect(), _ => return T::none() }; v.retain(|w| !self.symbole.contains_key(w)); v.sort_by(|a, b| a.name.cmp(&b.name)); v.dedup(); if v.is_empty() || self.trocken { return T::none() }
        for w in &v { self.symbole.insert(w.clone(), None); } Task::perform(tokio::task::spawn_blocking(move || v.into_iter().map(|w| { let b = symbole::bild(&w); (w, b) }).collect::<Vec<_>>()), |v| v.map_or(Message::Nichts, Message::Symbole))
    }
    pub fn update(&mut self, m: Message) -> T {
        match m {
            Message::Nichts => {}
            Message::Ueber => if self.trocken { self.getan.push("ueber".into()) } else { herkunft::zeigen("suisysteminfo") },
            Message::Neu => if self.nachfrage.is_none() { self.jetzt = Instant::now(); self.seite_seit = self.jetzt; if let Some(w) = &self.werk { w.frisch() } self.symbole.clear(); return self.symbole_holen() },
            Message::Messung(b) => { self.bild = b; self.jetzt = Instant::now(); if self.karte >= self.bild.grafik.len() { self.karte = 0 } let p = &self.bild.programme; if !p.prozesse.is_empty() { self.versuche.retain(|k, _| p.apps.iter().chain(&p.prozesse).any(|p| p.schluessel == *k)); if self.nachfrage.as_ref().is_some_and(|n| !p.apps.iter().chain(&p.prozesse).any(|p| p.schluessel == n.schluessel)) { self.nachfrage = None } } return self.symbole_holen() }
            Message::Bericht(s) => { self.holt = None; self.kopiert = Some(Instant::now()); if self.trocken { self.getan.push(s); return T::none() } return iced::clipboard::write(s) }
            Message::Zeigen(s) => { let a = s.map_or_else(T::none, |s| self.oeffnen(s)); if self.trocken { return a } return Task::batch([a, window::latest().and_then(window::gain_focus), Task::perform(crate::vorne::vorne(), |()| Message::Nichts)]) }
            Message::Seite(s) => { let a = self.oeffnen(s); return Task::batch([a, self.symbole_holen()]) }
            Message::Dunkel => { let d = !self.f.dunkel; let e = kern::einstellungen::Einstellungen::laden(); self.f = Farben::design(d, &e.design); let desktop = e.dunkel(); self.eigen = (d != desktop).then_some(d); if !self.trocken { eigene_merken(self.eigen) }
            if let Some(w) = &self.werk { w.dunkel(d) } return self.symbole_holen() }
            Message::BerichtHolen => { self.kopiert = None; self.holt = Some(Instant::now()); match &self.werk { Some(w) => w.bericht(), None => { let s = daten::bild::bericht(&self.bild); return self.update(Message::Bericht(s)) } } }
            Message::Antwortzeit => { self.misst = Some(Instant::now()); if let Some(w) = &self.werk { w.antwortzeit() } }
            Message::AntwortDa => self.misst = None,
            Message::Karte(i) => self.karte = i,
            Message::Gesundheit(k) => { self.laufwerk = Some(k); return iced::advanced::widget::operate(gesundheit::zeigen(INHALT)).map(Message::Rollen) }
            Message::AlleWerte => self.alle_werte = !self.alle_werte,
            Message::Suche(s) => { self.suche = s; return self.symbole_holen() }
            Message::Sortieren(s) => if self.spalte == s { self.abwaerts = !self.abwaerts } else { self.spalte = s; self.abwaerts = s != Spalte::Name },
            Message::Alle(a) => { self.alle = a; return Task::batch([operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y: 0.0 }), self.symbole_holen()]) }
            Message::Beenden(k) => if let Some(p) = self.programm(&k).filter(|p| !p.geschuetzt).cloned() { self.versuche.insert(k.clone(), Versuch::Laeuft(Instant::now())); if self.trocken { self.getan.push(format!("beenden {k}")); return T::none() }
            if self.bild.vorfuehrung { return T::none() } return Task::perform(sanft(p), move |n| Message::Beendet(k.clone(), n)) },
            Message::Fragen(k) => { self.nachfrage = self.programm(&k).filter(|p| !p.geschuetzt).cloned(); self.ernst = false; return operation::focus(NEIN) }
            Message::Abbrechen => self.nachfrage = None,
            Message::Sofort => if let Some(p) = self.nachfrage.take() { let k = p.schluessel.clone(); self.versuche.insert(k.clone(), Versuch::Laeuft(Instant::now())); if self.trocken { self.getan.push(format!("sofort {k}")); return T::none() }
            if self.bild.vorfuehrung { return T::none() } let p = self.programm(&k).cloned().unwrap_or(p); return Task::perform(tokio::task::spawn_blocking(move || programme::beenden(&Wurzel::default(), &p, true)), move |n| Message::Beendet(k.clone(), n.unwrap_or(0))) },
            Message::Beendet(k, n) => if n == 0 && self.versuche.contains_key(&k) { self.versuche.insert(k, Versuch::Fehl); },
            Message::Updates => if self.trocken { self.getan.push("updates".into()) } else if let Err(e) = starten("suisoftware", &["--updates"]) { eprintln!("suisoftware: {e}") },
            Message::Taste(e) => return self.taste(e),
            Message::Groesse(g) => (self.breite, self.hoehe) = (g.width, g.height),
            Message::Uhr => { self.jetzt = Instant::now(); let n = self.jetzt; let alt = |s: Option<Instant>, sek| s.filter(|s| n.saturating_duration_since(*s) < Duration::from_secs(sek)); self.kopiert = alt(self.kopiert, 3); self.holt = alt(self.holt, 40); self.misst = alt(self.misst, 6); for v in self.versuche.values_mut() { if let Versuch::Laeuft(s) = v && n.saturating_duration_since(*s) > GEDULD { *v = Versuch::Bleibt } } }
            Message::Bild(n) => self.jetzt = n,
            Message::Symbole(v) => self.symbole.extend(v),
            Message::Rollen(y) => return operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y }),
            Message::Aussehen => { let e = kern::einstellungen::Einstellungen::laden(); self.text = e.text(); self.tempo = e.tempo().faktor(); let d = e.dunkel();
                // Wechselt der Desktop, gilt er wieder: Die eigene Wahl war das Gegenteil des alten Zustands
                if self.eigen == Some(d) { self.eigen = None; eigene_merken(None) } let d = self.eigen.unwrap_or(d); let um = d != self.f.dunkel; self.f = Farben::design(d, &e.design); if um && let Some(w) = &self.werk { w.dunkel(d) } if ::symbole::setzen(e.symbolwahl()) || um { return self.symbole_holen() } }
        }
        T::none()
    }
    fn taste(&mut self, e: keyboard::Event) -> T {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = e else { return T::none() };
        match key.as_ref() {
            Key::Named(Named::Tab) if self.nachfrage.is_some() => { self.ernst = !self.ernst; return operation::focus(if self.ernst { JA } else { NEIN }) }
            Key::Named(Named::Tab) if !modifiers.control() => return Task::batch([if modifiers.shift() { operation::focus_previous() } else { operation::focus_next() }, iced::advanced::widget::operate(halt::fokus_zeigen(INHALT)).map(Message::Rollen)]),
            Key::Named(Named::Escape) => if self.nachfrage.take().is_none() && self.seite == Seite::Programme && !self.suche.is_empty() { return self.update(Message::Suche(String::new())) },
            // Eine Seite weiter oder zurück
            Key::Named(n @ (Named::PageDown | Named::PageUp | Named::Tab)) if modifiers.control() && self.nachfrage.is_none() => { let i = Seite::ALLE.iter().position(|s| *s == self.seite).unwrap_or(0); let zahl = Seite::ALLE.len(); let zurueck = n == Named::PageUp || n == Named::Tab && modifiers.shift(); return self.update(Message::Seite(Seite::ALLE[if zurueck { i + zahl - 1 } else { i + 1 } % zahl])) }
            Key::Named(n @ (Named::PageDown | Named::PageUp)) if self.nachfrage.is_none() => return operation::scroll_by(INHALT, operation::AbsoluteOffset { x: 0.0, y: if n == Named::PageDown { 0.85 } else { -0.85 } * self.hoehe }),
            Key::Named(n @ (Named::Home | Named::End)) if self.nachfrage.is_none() => return operation::snap_to(INHALT, operation::RelativeOffset { x: 0.0, y: if n == Named::End { 1.0 } else { 0.0 } }),
            Key::Character("f") if modifiers.command() && self.seite == Seite::Programme => return operation::focus(SUCHE),
            Key::Character("c") if modifiers.command() && self.nachfrage.is_none() => return self.update(Message::BerichtHolen),
            _ => {}
        }
        T::none()
    }
}
/// Zuerst die Fenster schliessen lassen, damit die App nach dem Speichern fragen kann. Nur wer sicher kein Fenster hat, bekommt das Zeichen: Schweigt KWin, wäre sonst Ungespeichertes weg. Dann bleibt „Sofort beenden“.
async fn sanft(p: Programm) -> usize { match kwin::schliessen(p.prozesse.iter().map(|p| p.0).collect()).await { Some(0) => {} Some(n) => return n as usize, None => return 1 } tokio::task::spawn_blocking(move || programme::beenden(&Wurzel::default(), &p, false)).await.unwrap_or(0) }
/// Startet ein Programm, das weiterläuft, auch wenn dieses Fenster zugeht
fn starten(was: &str, mit: &[&str]) -> std::io::Result<()> { use std::{os::unix::process::CommandExt, process::{Command, Stdio}}; let mut k = Command::new(was).args(mit).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn()?; std::thread::spawn(move || k.wait()); Ok(()) }
fn eigene_datei() -> PathBuf { kern::konfig_ordner().join("suissetux/suisysteminfo.json") }
fn eigene_lesen() -> Option<bool> { serde_json::from_slice::<serde_json::Value>(&std::fs::read(eigene_datei()).ok()?).ok()?["dunkel"].as_bool() }
fn eigene_merken(d: Option<bool>) { let p = eigene_datei(); let r = match d { Some(d) => kern::sicher_schreiben(&p, &serde_json::json!({ "dunkel": d }).to_string()), None => match std::fs::remove_file(&p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }; if let Err(e) = r { eprintln!("{}: {e}", p.display()) } }
fn ereignisse() -> impl iced::futures::Stream<Item = Message> { use iced::futures::StreamExt; fenster::meldungen().map(|e| match e { Ereignis::Messung(Meldung::Bild(b)) => Message::Messung(b), Ereignis::Messung(Meldung::Bericht(s)) => Message::Bericht(s), Ereignis::Messung(Meldung::Antwort) => Message::AntwortDa, Ereignis::Zeigen(s) => Message::Zeigen(s) }) }
fn hoeren(e: iced::Event, s: iced::event::Status, _: window::Id) -> Option<Message> { use iced::Event; match e { Event::Keyboard(k @ keyboard::Event::KeyPressed { .. }) if s == iced::event::Status::Ignored || matches!(&k, keyboard::Event::KeyPressed { key: Key::Named(Named::Escape | Named::Tab), .. }) => Some(Message::Taste(k)), Event::Window(window::Event::Resized(g)) => Some(Message::Groesse(g)), _ => None } }
/// Hell oder dunkel, Textgrösse und Tempo ändern sich im laufenden Betrieb. Gemeldet wird nur eine Änderung.
fn aussehen() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async |mut tx: iced::futures::channel::mpsc::Sender<Message>| { use iced::futures::SinkExt; let stand = || std::fs::metadata(kern::einstellungen::Einstellungen::datei()).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); let mut alt = stand(); loop { tokio::time::sleep(Duration::from_millis(900)).await; let n = stand(); if n != alt { alt = n; if tx.send(Message::Aussehen).await.is_err() { return } } } })
}
