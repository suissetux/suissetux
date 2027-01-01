// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand des Fensters und alles, was darin geschieht. Gerechnet wird in rechenwerk.rs, gezeichnet in ansicht.rs.
use crate::{datum, einheiten::{self, Gebiet}, format::Region, funktion::{self, Funktion, Punkt}, grafik::Sicht, konfig::{Konfig, Kurve, Schieben, Seite}, kurse::{self, Kurse}, kwin, mass::{self, KLEINST, MINI_KLEINST}, rechenwerk::{Art, Op1, Op2, Taste, Trig, Werk, Wort, tasten}, stil::Farben, tasten as kuerzel, texte::t, zahl::{Fehler, Winkel, Zahl, gerundet, text}};
use chrono::{Datelike, Local, Months, NaiveDate};
use iced::{Point, Rectangle, Size, Subscription, Task, Theme, keyboard, widget::{canvas, operation}, window};
use std::time::{Duration, Instant};
pub type T = Task<Message>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sp { Mc, Mr, Plus, Minus, Ms }
/// Aufklappkarten
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Karte { Trig, Funktion, Bitweise, Schieben, Einheit(usize), Kalender(usize), Ablage }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WTaste { Ziffer(u8), Komma, Rueck, Ce, Vorzeichen }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rechenart { Unterschied, Dazu, Weg }
#[derive(Clone, Debug)]
pub enum Message {
    Nichts, Taste(Taste), Speicher(Sp), SpeicherNr(usize, Sp), Seite(Seite), Menue(bool), Blatt(bool), Reiter(bool), Karte(Karte, Rectangle), KarteZu, KarteWeiter(i32), KarteNimm,
    Zweite, TrUm, TrHyp, Trig(Trig), Winkel(Winkel), Fe, Basis(u32), Wort(Wort), Schiebeart(Schieben), Schieben(bool), Bits, VerlaufNimm(usize), VerlaufWeg, Kopieren, Einfuegen, Eingefuegt(Option<String>),
    Einheit(usize, usize), Suche(String), Aktiv(usize), Wandler(WTaste), KurseHolen, Kurse(Option<Box<Kurse>>), Rechenart(Rechenart), DatumText(usize, String), Tag(usize, NaiveDate), Monat(i32), Menge(usize, String), MengeUm(usize, i32),
    Sicht(Sicht, Size), Zoom(f64), Schwenk(f32, f32), KurveText(usize, String), KurveAn(usize), KurveWeg(usize), KurvePlus(&'static str), Kurvenfeld(usize), Kurvenwinkel, Punkt(usize), GrafListe(bool), GrafTippen(char),
    Obenauf(bool), ObenaufDa(bool), ObenaufJetzt(bool), ObenaufGing(bool, bool), Roh(keyboard::Event), Fokus(bool), Groesse(Size), Bild(Instant), Uhr, Aussehen, Ueber, Zu(window::Id), Ende(window::Id),
}
/// Auf- und zugehende Fläche
#[derive(Clone, Copy, Debug)]
pub struct Lauf { pub an: bool, seit: Option<Instant> }
impl Lauf { const AUS: Self = Self { an: false, seit: None }; }
const DAUER: f32 = 0.17;

/// Zwei Felder eines Umrechners; eines wird getippt, das andere gerechnet
#[derive(Clone, Debug)]
pub struct Wandler { pub aktiv: usize, pub wert: Zahl, pub roh: String, frisch: bool, pub einheit: [usize; 2] }
impl Wandler { fn neu(e: (usize, usize)) -> Self { Self { aktiv: 0, wert: Zahl::from(1), roh: "1".into(), frisch: true, einheit: [e.0, e.1] } } }
pub struct Tage { pub art: Rechenart, pub text: [String; 2], pub tag: [Option<NaiveDate>; 2], pub monat: NaiveDate, pub menge: [String; 3] }
#[derive(Default)]
pub struct Graf { pub sicht: Sicht, pub groesse: Size, pub gelesen: Vec<Result<Funktion, funktion::Fehler>>, pub punkte: Vec<Punkt>, pub gewaehlt: Option<usize>, pub cache: canvas::Cache, pub feld: usize, /** schmales Fenster: Liste der Funktionen statt des Bilds */ pub liste: bool }
pub struct Offen { pub art: Karte, pub ort: Rectangle, pub seit: Instant, pub suche: String, pub stelle: Option<usize> }

pub struct App {
    pub f: Farben, pub text: f32, pub tempo: f32, pub jetzt: Instant, pub trocken: bool, /** im Test: was nach aussen gegangen wäre */ pub getan: Vec<String>, pub groesse: Size, pub fenster: Option<window::Id>, pub region: Region, pub format: kern::format::Format,
    pub k: Konfig, alt: Konfig, groesse_neu: bool, pub standard: Werk, pub wissen: Werk, pub programm: Werk, pub speicher: Vec<Zahl>, pub menue: Lauf, pub blatt: Lauf, pub speicher_offen: bool, pub karte: Option<Offen>, pub zweite: bool, pub tr_um: bool, pub tr_hyp: bool,
    pub wandler: Wandler, pub kurse: Kurse, pub kurse_laeuft: bool, pub kurse_fehler: bool, pub tage: Tage, pub graf: Graf, pub kwin: bool, pub obenauf: bool, davor: Size, war_voll: bool,
}
pub const SUCHE: &str = "suche"; pub const ROLLEN: &str = "karte"; pub const MENUEROLLEN: &str = "menue"; pub const KURVENFELD: [&str; 20] = ["k0", "k1", "k2", "k3", "k4", "k5", "k6", "k7", "k8", "k9", "k10", "k11", "k12", "k13", "k14", "k15", "k16", "k17", "k18", "k19"];
/// Ab dieser Breite steht der Verlauf daneben

pub fn fehlertext(f: Fehler) -> &'static str { t(match f { Fehler::DurchNull => "Teilen durch null geht nicht", Fehler::Eingabe => "Ungültige Eingabe", Fehler::Undefiniert => "Ergebnis nicht definiert", Fehler::Ueberlauf => "Überlauf" }) }

/// Für die Suche: klein und ohne Akzente, „danisch“ findet „Dänische Krone“
fn glatt(s: &str) -> String { s.to_lowercase().chars().map(|c| match c { 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'ç' => 'c', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ñ' => 'n', 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', _ => c }).collect() }
/// So weit wächst Sui-Calc mit der Textgrösse mit. Darüber hätte das kleinste Fenster auf Bildschirmen mit 768 Punkten Höhe keinen Platz mehr
pub const TEXT_MAX: f32 = 1.6;
impl App {
    /// Ohne Fenster und ohne Spuren auf der Platte (Tests)
    pub fn neu(k: Konfig, kurse: Kurse) -> Self {
        let e = kern::einstellungen::Einstellungen::laden(); symbole::setzen(e.symbolwahl()); let format = kern::format::Format::system(); let heute = Local::now().date_naive(); let mut programm = Werk::neu(Art::Programmierer); (programm.basis, programm.wort) = (k.basis, k.wort); let mut wissen = Werk::neu(Art::Wissenschaftlich); (wissen.winkel, wissen.fe) = (k.winkel, k.fe);
        let mut a = Self { f: Farben::design(e.dunkel(), &e.design), text: e.text().min(TEXT_MAX), tempo: e.tempo().faktor(), jetzt: Instant::now(), trocken: true, getan: vec![], groesse: Size::new(k.breite, k.hoehe), fenster: None, region: Region::system(), speicher: k.zahlen(), alt: k.clone(), groesse_neu: false, standard: Werk::neu(Art::Standard), wissen, programm, menue: Lauf::AUS, blatt: Lauf::AUS, speicher_offen: false, karte: None, zweite: false, tr_um: false, tr_hyp: false,
            wandler: Wandler::neu((0, 0)), kurse, kurse_laeuft: false, kurse_fehler: false, tage: Tage { art: Rechenart::Unterschied, text: [format.datum(heute), format.datum(heute)], tag: [Some(heute); 2], monat: heute, menge: ["0".into(), "0".into(), "0".into()] }, graf: Graf::default(), kwin: false, obenauf: false, davor: Size::ZERO, war_voll: false, format, k };
        a.seite_vorbereiten(); a
    }
    pub fn start(wunsch: Option<Seite>) -> (Self, T) {
        let mut k = Konfig::laden(); if let Some(s) = wunsch { k.seite = s } let mut a = Self::neu(k, Kurse::laden()); a.trocken = false;
        // Die Oberfläche wächst mit der Textgrösse, das Fenster aber nur so weit, dass es auf den Bildschirm passt
        let x = a.text.min(1.3) / a.text; let g = Size::new(a.k.breite.min(4000.0), a.k.hoehe.min(3000.0)); let standard = g == Size::new(472.0, 710.0); let min = KLEINST; let g = if standard { Size::new(472.0 * x, 710.0 * x) } else { g }; let g = Size::new(g.width.max(min.width), g.height.max(min.height)); a.groesse = g;
        let (id, auf) = window::open(window::Settings { size: g, /* iced nimmt diese Angabe beim Öffnen ohne die Textgrösse */ min_size: Some(Size::new(min.width * a.text, min.height * a.text)), exit_on_close_request: false, platform_specific: window::settings::PlatformSpecific { application_id: "suicalc".into(), ..Default::default() }, ..Default::default() }); a.fenster = Some(id);
        let kurse = a.kurse_wenn_noetig(); let fokus = a.formel_fokus(); (a, Task::batch([auf.map(|_| Message::Nichts), Task::perform(kwin::da(), Message::ObenaufDa), kurse, fokus]))
    }
    /// Auf der Seite Grafik kann man gleich losschreiben
    fn formel_fokus(&self) -> T { if self.k.seite == Seite::Grafik && !self.trocken && (self.graf.liste || self.grafik_breit()) { operation::focus(KURVENFELD[self.graf.feld]) } else { T::none() } }
    pub fn titel(&self, _: window::Id) -> String { "Sui-Calc".into() }
    pub fn thema(&self, _: window::Id) -> Theme { self.f.thema() }
    pub fn faktor(&self, _: window::Id) -> f32 { self.text }
    pub fn bewegt(&self) -> bool { self.tempo > 0.0 && !self.trocken }
    /// Weich von 0 bis 1
    pub fn anteil(&self, seit: Instant) -> f32 { if !self.bewegt() { return 1.0 } let x = (self.jetzt.saturating_duration_since(seit).as_secs_f32() / (DAUER * self.tempo)).min(1.0); 1.0 - (1.0 - x).powi(3) }
    /// Wie weit eine Fläche offen ist
    pub fn offen(&self, l: Lauf) -> f32 { let x = l.seit.map_or(1.0, |s| self.anteil(s)); if l.an { x } else { 1.0 - x } }
    /// Bewegt sich gerade etwas? Der erste Moment (Anteil 0) zählt mit, sonst käme die Bewegung nie in Gang
    pub fn laeuft(&self) -> bool { [self.menue.seit, self.blatt.seit, self.karte.as_ref().map(|k| k.seit)].into_iter().flatten().any(|s| self.anteil(s) < 1.0) }
    fn schalten(&mut self, an: bool) -> Lauf { self.jetzt = Instant::now(); Lauf { an, seit: Some(self.jetzt) } }
    pub fn breit(&self) -> bool { self.groesse.width >= mass::BREIT && !self.obenauf }
    pub fn grafik_breit(&self) -> bool { self.groesse.width >= mass::GRAFIK_BREIT }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![iced::event::listen_with(hoeren), window::close_requests().map(Message::Zu), window::close_events().map(Message::Ende), Subscription::run(aussehen)];
        if self.laeuft() { v.push(window::frames().map(Message::Bild)) } if self.groesse_neu { v.push(iced::time::every(Duration::from_millis(900)).map(|_| Message::Uhr)) } Subscription::batch(v)
    }

    // ---- Rechner ----
    pub fn werk(&self) -> &Werk { match self.k.seite { Seite::Wissenschaftlich => &self.wissen, Seite::Programmierer => &self.programm, _ => &self.standard } }
    pub fn werk_mut(&mut self) -> &mut Werk { match self.k.seite { Seite::Wissenschaftlich => &mut self.wissen, Seite::Programmierer => &mut self.programm, _ => &mut self.standard } }
    pub fn rechner(&self) -> bool { matches!(self.k.seite, Seite::Standard | Seite::Wissenschaftlich | Seite::Programmierer) }
    fn speichern(&mut self, i: Option<usize>, s: Sp) {
        let w = self.werk_mut(); if w.fehler.is_some() && !matches!(s, Sp::Mc | Sp::Mr) { return } w.uebernehmen(); let w = w.wert(); let i = i.unwrap_or(0);
        match s {
            Sp::Mc => { if i < self.speicher.len() { self.speicher.remove(i); } } Sp::Mr => if let Some(z) = self.speicher.get(i).cloned() { self.werk_mut().taste(Taste::Wert(z)); self.blatt_zu() }, Sp::Ms => { self.speicher.insert(0, w); self.speicher.truncate(100) }
            Sp::Plus | Sp::Minus => { let alt = self.speicher.get(i).cloned().unwrap_or_default(); let n = if s == Sp::Plus { alt.plus(&w) } else { alt.minus(&w) }; if let Ok(n) = n { if i < self.speicher.len() { self.speicher[i] = n } else { self.speicher.insert(0, n) } } }
        } let v = std::mem::take(&mut self.speicher); self.k.zahlen_setzen(&v); self.speicher = v;
    }
    fn blatt_zu(&mut self) { if self.blatt.an { self.blatt = self.schalten(false) } }
    /// Schieben je nach gewählter Art: mit Zahl dahinter oder gleich um eine Stelle im Kreis
    fn schiebe(&mut self, links: bool) { let t = match (self.k.schieben, links) { (Schieben::Arithmetisch | Schieben::Logisch, true) => Taste::Zwei(Op2::Links), (Schieben::Arithmetisch, false) => Taste::Zwei(Op2::Rechts), (Schieben::Logisch, false) => Taste::Zwei(Op2::RechtsLogisch), (Schieben::Zyklisch, true) => Taste::Eins(Op1::RolL), (Schieben::Zyklisch, false) => Taste::Eins(Op1::RolR), (Schieben::Uebertrag, true) => Taste::Eins(Op1::RolUeL), (Schieben::Uebertrag, false) => Taste::Eins(Op1::RolUeR) }; self.programm.taste(t) }

    // ---- Umrechner ----
    pub fn gebiet(&self) -> Option<Gebiet> { if let Seite::Konverter(g) = self.k.seite { Some(g) } else { None } }
    /// Währungen, für die es Kurse gibt, nach Namen geordnet; die häufigsten hier zuerst
    pub fn waehrungen(&self) -> Vec<String> { let mut v: Vec<String> = if self.kurse.da() { self.kurse.je_euro.keys().cloned().collect() } else { kurse::NAMEN.iter().map(|n| n.0.to_owned()).collect() }; let vorne = ["CHF", "EUR", "USD", "GBP"]; v.sort_by_key(|k| (vorne.iter().position(|v| v == k).unwrap_or(9), kurse::name(k).to_lowercase())); v }
    pub fn umgerechnet(&self) -> Option<Zahl> { let w = &self.wandler; let (a, b) = (w.einheit[w.aktiv], w.einheit[1 - w.aktiv]); let g = self.gebiet()?; if g != Gebiet::Waehrung { return Some(einheiten::umrechnen(g, &w.wert, a, b)) } let v = self.waehrungen(); self.kurse.umrechnen(&w.wert, v.get(a)?, v.get(b)?) }
    /// Text eines Felds, innen mit Punkt
    pub fn feldtext(&self, i: usize) -> String {
        let w = &self.wandler; if i == w.aktiv { return w.roh.clone() } let Some(z) = self.umgerechnet() else { return "–".into() }; if self.gebiet() == Some(Gebiet::Waehrung) { let v = self.waehrungen(); let k = &v[w.einheit[i]]; return geld(&z, kurse::NAMEN.iter().find(|n| n.0 == k).map_or(2, |n| n.2)) }
        einheiten::schreiben(&z, w.roh.bytes().filter(u8::is_ascii_digit).count())
    }
    fn wandler_taste(&mut self, t: WTaste) {
        let minus = self.gebiet().is_some_and(Gebiet::minus); let w = &mut self.wandler; if w.frisch && !matches!(t, WTaste::Vorzeichen) { w.roh = "0".into() } w.frisch = false; let n = w.roh.bytes().filter(u8::is_ascii_digit).count();
        match t {
            WTaste::Ziffer(z) => if n < 15 || w.roh == "0" { if w.roh == "0" || w.roh == "-0" { w.roh.pop(); } w.roh.push((b'0' + z) as char) }, WTaste::Komma => if !w.roh.contains('.') { w.roh.push('.') }, WTaste::Rueck => { w.roh.pop(); if w.roh.is_empty() || w.roh == "-" { w.roh = "0".into() } } WTaste::Ce => w.roh = "0".into(),
            WTaste::Vorzeichen => if minus { w.roh = w.roh.strip_prefix('-').map_or_else(|| format!("-{}", w.roh), str::to_owned) },
        } w.wert = Zahl::lesen(&w.roh).unwrap_or_default();
    }
    fn einheiten_merken(&mut self) { let Some(g) = self.gebiet() else { return }; let e = self.wandler.einheit; let paar = if g == Gebiet::Waehrung { let v = self.waehrungen(); (v[e[0]].clone(), v[e[1]].clone()) } else { let v = g.einheiten(); (v[e[0]].kurz.to_owned(), v[e[1]].kurz.to_owned()) }; self.k.einheiten.insert(format!("{g:?}"), paar); }
    fn seite_vorbereiten(&mut self) {
        if let Some(g) = self.gebiet() { let e = if g == Gebiet::Waehrung { let v = self.waehrungen(); let (a, b) = self.k.waehrungen(); let i = |k: &str| v.iter().position(|x| x == k); (i(&a).unwrap_or(0), i(&b).unwrap_or(1)) } else { self.k.einheitenpaar(g) }; self.wandler = Wandler::neu(e) }
        if self.k.seite == Seite::Grafik { self.kurven_lesen() }
    }
    fn kurse_wenn_noetig(&mut self) -> T { if self.k.seite == Seite::Konverter(Gebiet::Waehrung) && self.kurse.faellig(kurse::jetzt()) { self.kurse_holen() } else { T::none() } }
    fn kurse_holen(&mut self) -> T { if self.kurse_laeuft { return T::none() } self.kurse_laeuft = true; self.kurse_fehler = false; if self.trocken { self.getan.push("kurse holen".into()); return T::none() } Task::perform(async { tokio::task::spawn_blocking(kurse::holen).await.ok().flatten().map(Box::new) }, Message::Kurse) }
    fn kurse_da(&mut self, k: Option<Box<Kurse>>) {
        self.kurse_laeuft = false; self.kurse_fehler = k.is_none(); let v = self.waehrungen(); let namen = self.wandler.einheit.map(|i| v.get(i).cloned().unwrap_or_default());
        match k { Some(k) => self.kurse = *k, None => self.kurse.versuch = kurse::jetzt() } if !self.trocken { let _ = self.kurse.speichern(); }
        if self.gebiet() == Some(Gebiet::Waehrung) { let v = self.waehrungen(); for (e, n) in self.wandler.einheit.iter_mut().zip(namen) { *e = v.iter().position(|x| *x == n).unwrap_or(0) } }
    }
    /// Zeilen der Einheitenliste, die zur Suche passen: (Stelle, Name, Kürzel)
    pub fn einheitenliste(&self, suche: &str) -> Vec<(usize, String, String)> {
        let v: Vec<(usize, String, String)> = match self.gebiet() { Some(Gebiet::Waehrung) => self.waehrungen().into_iter().enumerate().map(|(i, k)| (i, kurse::name(&k), k)).collect(), Some(g) => g.einheiten().iter().enumerate().map(|(i, e)| (i, t(e.name).to_owned(), e.kurz.to_owned())).collect(), None => vec![] };
        let s = glatt(suche.trim()); if s.is_empty() { return v } v.into_iter().filter(|(_, n, k)| glatt(n).contains(&s) || glatt(k).contains(&s)).collect()
    }

    // ---- Datum ----
    pub fn ergebnisdatum(&self) -> Option<NaiveDate> { let n = |i: usize| self.tage.menge[i].parse::<u32>().unwrap_or(0); datum::zaehlen(self.tage.tag[0]?, self.tage.art == Rechenart::Weg, n(0), n(1), n(2)) }
    fn tag_setzen(&mut self, i: usize, d: NaiveDate) { self.tage.tag[i] = Some(d); self.tage.text[i] = self.format.datum(d) }

    // ---- Grafik ----
    fn kurven_lesen(&mut self) {
        // Unten steht immer ein leeres Feld für die nächste Funktion
        while self.k.kurven.len() > 1 && self.k.kurven[self.k.kurven.len() - 2..].iter().all(|k| k.text.trim().is_empty()) { self.k.kurven.pop(); } if self.k.kurven.last().is_none_or(|k| !k.text.trim().is_empty()) && self.k.kurven.len() < KURVENFELD.len() { self.k.kurven.push(Kurve { text: String::new(), an: true }) }
        self.graf.gelesen = self.k.kurven.iter().map(|k| Funktion::lesen(&k.text).map(|f| f.mit_winkel(self.k.kurvenwinkel))).collect(); self.graf.feld = self.graf.feld.min(self.k.kurven.len() - 1); self.graf_neu(true)
    }
    pub fn sichtbare(&self) -> Vec<(usize, &Funktion)> { self.graf.gelesen.iter().enumerate().filter(|(i, _)| self.k.kurven[*i].an).filter_map(|(i, f)| Some((i, f.as_ref().ok()?))).collect() }
    fn graf_neu(&mut self, wahl_weg: bool) { let (a, b) = self.graf.sicht.bereich(self.graf.groesse.width.max(1.0)); let p = funktion::punkte(&self.sichtbare(), a, b); self.graf.punkte = p; if wahl_weg { self.graf.gewaehlt = None } self.graf.cache.clear() }

    // ---- Fenster vorne halten ----
    /// `voll`: Das Fenster füllt gerade den Bildschirm und soll das nachher wieder tun
    fn vorne(&mut self, an: bool, voll: bool) -> T {
        if !self.kwin || self.obenauf == an || an && self.k.seite != Seite::Standard { return T::none() } let g = if an { self.davor = if voll { Size::new(self.k.breite, self.k.hoehe) } else { self.groesse }; self.war_voll = voll; Size::new(self.k.mini.0.clamp(MINI_KLEINST.width, 1200.0), self.k.mini.1.clamp(MINI_KLEINST.height, 1200.0)) } else { self.k.mini = (self.groesse.width.round(), self.groesse.height.round()); self.davor.max(KLEINST) };
        self.obenauf = an; self.menue = Lauf::AUS; self.blatt = Lauf::AUS; self.karte = None; if self.trocken { self.getan.push(format!("vorne {an}")); self.groesse = g; return T::none() } let Some(id) = self.fenster else { return T::none() };
        let min = if an { MINI_KLEINST } else { KLEINST }; let inhalt = ((g.width * self.text).round() as u32, (g.height * self.text).round() as u32); let voll = !an && self.war_voll; window::set_min_size(id, Some(min)).chain(Task::perform(kwin::obenauf(an, inhalt, voll), move |ok| Message::ObenaufGing(an, ok)))
    }

    // ---- Nachrichten ----
    pub fn update(&mut self, m: Message) -> T {
        if let Message::Bild(n) = m { self.jetzt = n; return T::none() } let r = self.tue(m); (self.k.winkel, self.k.fe, self.k.basis, self.k.wort) = (self.wissen.winkel, self.wissen.fe, self.programm.basis, self.programm.wort); if self.k != self.alt { self.alt = self.k.clone(); self.sichern() } r
    }
    fn sichern(&self) { if !self.trocken { let _ = self.k.speichern(); } }
    fn tue(&mut self, m: Message) -> T {
        match m {
            Message::Nichts | Message::Bild(_) => {} Message::Taste(x) => { self.karte = None; self.werk_mut().taste(x) } Message::Speicher(Sp::Mc) => { self.speicher.clear(); self.k.speicher.clear() } Message::Speicher(s) => self.speichern(None, s), Message::SpeicherNr(i, s) => self.speichern(Some(i), s),
            Message::Seite(_) if self.obenauf => {} Message::Seite(s) => { if self.menue.an { self.menue = self.schalten(false) } self.blatt = Lauf::AUS; self.karte = None; if self.k.seite != s { self.werk_mut().uebernehmen(); self.k.seite = s; self.seite_vorbereiten() } return Task::batch([self.kurse_wenn_noetig(), self.formel_fokus()]) }
            Message::Ueber => { self.menue = Lauf::AUS; herkunft::zeigen("suicalc") }
            Message::Menue(an) => { self.karte = None; if self.menue.an != an && !self.obenauf { self.blatt = Lauf::AUS; self.menue = self.schalten(an); if an { return rollen_zeigen(MENUEROLLEN) } } } Message::Blatt(an) => if self.blatt.an != an && (!an || self.rechner() && !self.breit() && !self.obenauf) { self.karte = None; self.blatt = self.schalten(an) },
            Message::Reiter(s) => { self.speicher_offen = s; if !self.breit() && !self.blatt.an && self.rechner() { self.blatt = self.schalten(true) } }
            Message::Karte(art, ort) => { self.jetzt = Instant::now(); let stelle = if let Karte::Einheit(i) = art { Some(self.wandler.einheit[i]) } else { None }; if let Karte::Kalender(i) = art { self.tage.monat = self.tage.tag[i].unwrap_or_else(|| Local::now().date_naive()) } self.karte = Some(Offen { art, ort, seit: self.jetzt, suche: String::new(), stelle }); if let Karte::Einheit(_) = art { return Task::batch([operation::focus(SUCHE), self.karte_rollen()]) } }
            Message::KarteZu => self.karte = None, Message::KarteWeiter(d) => return self.karte_weiter(d), Message::KarteNimm => { if let Some(k) = &self.karte { match k.art { Karte::Einheit(i) => if let Some(n) = k.stelle { return self.tue(Message::Einheit(i, n)) }, Karte::Kalender(i) => { let d = self.tage.monat; return self.tue(Message::Tag(i, d)) } _ => {} } } }
            Message::Zweite => self.zweite = !self.zweite, Message::TrUm => self.tr_um = !self.tr_um, Message::TrHyp => self.tr_hyp = !self.tr_hyp, Message::Trig(f) => { self.karte = None; let o = Op1::Trig { f, hyp: self.tr_hyp, um: self.tr_um }; self.werk_mut().taste(Taste::Eins(o)) }
            Message::Winkel(w) => self.wissen.winkel = w, Message::Fe => { self.wissen.uebernehmen(); self.wissen.fe = !self.wissen.fe } Message::Basis(b) => self.programm.basis_setzen(b), Message::Wort(w) => self.programm.wort_setzen(w), Message::Schiebeart(s) => { self.k.schieben = s; self.karte = None } Message::Schieben(l) => self.schiebe(l), Message::Bits => self.k.bits = !self.k.bits,
            Message::VerlaufNimm(i) => { let w = self.werk_mut(); if let Some(e) = w.verlauf.get(i).cloned() { w.holen(&e) } self.blatt_zu() } Message::VerlaufWeg => { if self.speicher_offen { self.speicher.clear(); self.k.speicher.clear() } else { self.werk_mut().verlauf.clear() } }
            Message::Kopieren => { self.karte = None; let s = self.kopie(); if self.trocken { self.getan.push(format!("kopiert {s}")); return T::none() } return iced::clipboard::write(s) } Message::Einfuegen => { self.karte = None; if self.trocken { return T::none() } return iced::clipboard::read().map(Message::Eingefuegt) } Message::Eingefuegt(s) => if let Some(s) = s { self.einfuegen(&s) },
            Message::Einheit(i, n) => { self.karte = None; self.wandler.einheit[i] = n; self.einheiten_merken() } Message::Suche(s) => { let l = self.einheitenliste(&s); if let Some(k) = &mut self.karte { if k.stelle.is_none_or(|n| !l.iter().any(|e| e.0 == n)) || !s.is_empty() { k.stelle = l.first().map(|e| e.0) } k.suche = s } return self.karte_rollen() }
            Message::Aktiv(i) => if self.wandler.aktiv != i { let s = self.feldtext(i); if let Some(z) = self.umgerechnet() { self.wandler = Wandler { aktiv: i, wert: z, roh: s, frisch: true, einheit: self.wandler.einheit } } else { self.wandler = Wandler { aktiv: i, ..Wandler::neu(self.wandler.einheit.into()) } } }, Message::Wandler(t) => self.wandler_taste(t),
            Message::KurseHolen => return self.kurse_holen(), Message::Kurse(k) => self.kurse_da(k),
            Message::Rechenart(a) => self.tage.art = a, Message::DatumText(i, s) => { self.tage.tag[i] = datum::lesen(&s, &self.format); self.tage.text[i] = s.chars().take(12).collect() } Message::Tag(i, d) => { self.karte = None; self.tag_setzen(i, d) } Message::Monat(n) => { let m = self.tage.monat; if let Some(d) = if n < 0 { m.checked_sub_months(Months::new(n.unsigned_abs())) } else { m.checked_add_months(Months::new(n as u32)) } && (1..=9999).contains(&d.year()) { self.tage.monat = d } }
            Message::Menge(i, s) => self.tage.menge[i] = s.chars().filter(char::is_ascii_digit).take(3).collect(), Message::MengeUm(i, n) => { let w = self.tage.menge[i].parse::<i32>().unwrap_or(0); self.tage.menge[i] = (w + n).clamp(0, 999).to_string() }
            Message::Sicht(s, g) => { self.graf.sicht = s; self.graf.groesse = g; self.graf_neu(true) } Message::Zoom(k) => { self.graf.sicht = if k == 0.0 { Sicht::default() } else { self.graf.sicht.zoomen(self.graf.groesse, None, k) }; self.graf_neu(true) } Message::Schwenk(x, y) => { self.graf.sicht = self.graf.sicht.schieben(x, y); self.graf_neu(true) }
            Message::KurveText(i, s) => { self.graf.feld = i; if let Some(k) = self.k.kurven.get_mut(i) { k.text = s.chars().take(300).collect(); self.kurven_lesen() } } Message::KurveAn(i) => { if let Some(k) = self.k.kurven.get_mut(i) { k.an = !k.an } self.graf_neu(true) } Message::KurveWeg(i) => if i < self.k.kurven.len() { self.k.kurven.remove(i); self.kurven_lesen() },
            Message::KurvePlus(s) => { let i = self.graf.feld; if let Some(k) = self.k.kurven.get_mut(i) { k.text += s; self.kurven_lesen(); return Task::batch([operation::focus(KURVENFELD[i]), operation::move_cursor_to_end(KURVENFELD[i])]) } } Message::Kurvenfeld(i) => { self.graf.feld = i.min(self.k.kurven.len().saturating_sub(1)); return operation::focus(KURVENFELD[self.graf.feld]) }
            Message::GrafListe(an) => { self.graf.liste = an; return if an { self.formel_fokus() } else { self.graf.cache.clear(); T::none() } } Message::GrafTippen(c) => { self.graf.liste = true; let i = self.graf.feld; if let Some(k) = self.k.kurven.get_mut(i) { k.text.push(c); self.kurven_lesen(); if !self.trocken { return Task::batch([operation::focus(KURVENFELD[i]), operation::move_cursor_to_end(KURVENFELD[i])]) } } }
            Message::Kurvenwinkel => { self.k.kurvenwinkel = naechster_winkel(self.k.kurvenwinkel); self.kurven_lesen() } Message::Punkt(i) => self.graf.gewaehlt = if self.graf.gewaehlt == Some(i) { None } else { Some(i) },
            Message::Obenauf(true) => { if self.trocken || !self.kwin || self.obenauf || self.k.seite != Seite::Standard { return self.vorne(true, false) } if let Some(id) = self.fenster { return window::is_maximized(id).map(Message::ObenaufJetzt) } } Message::Obenauf(false) => return self.vorne(false, false), Message::ObenaufJetzt(voll) => return self.vorne(true, voll), Message::ObenaufDa(da) => self.kwin = da, Message::ObenaufGing(an, ok) => if !ok { self.kwin = false; self.obenauf = !an },
            Message::Roh(e) => return self.taste(e), Message::Fokus(vor) => return Task::batch([if vor { operation::focus_next() } else { operation::focus_previous() }, rollen_zeigen(MENUEROLLEN), rollen_zeigen(ROLLEN)]),
            // Offene Karten hängen an ihrem Knopf und der wandert; wie bei Windows gehen sie beim Ziehen am Rand zu
            Message::Groesse(g) => { if g != self.groesse { self.karte = None } self.groesse = g; if self.breit() { self.blatt = Lauf::AUS } self.groesse_neu = true } Message::Uhr => { self.groesse_neu = false; self.groesse_merken() }
            Message::Aussehen => { let e = kern::einstellungen::Einstellungen::laden(); let alt = self.text; self.tempo = e.tempo().faktor(); symbole::setzen(e.symbolwahl()); self.f = Farben::design(e.dunkel(), &e.design); self.graf.cache.clear(); return self.textgroesse(alt, e.text().min(TEXT_MAX)) }
            Message::Zu(w) => { self.groesse_merken(); self.alt = self.k.clone(); self.sichern(); if self.trocken { self.getan.push("zu".into()); return T::none() } return window::close(w) } Message::Ende(_) => return iced::exit(),
        } T::none()
    }
    /// Neue Textgrösse: Das Fenster bleibt gleich gross, hat also mehr oder weniger Platz. iced meldet das nicht von selbst.
    pub fn textgroesse(&mut self, alt: f32, neu: f32) -> T {
        if alt == neu { return T::none() } self.text = neu; let k = alt / neu; let g = |g: Size| Size::new(g.width * k, g.height * k); (self.groesse, self.davor) = (g(self.groesse), g(self.davor)); self.karte = None; if self.breit() { self.blatt = Lauf::AUS }
        let min = if self.obenauf { MINI_KLEINST } else { KLEINST }; let Some(id) = self.fenster else { return T::none() }; let klein = window::set_min_size(id, Some(min));
        // Reicht der Platz für die grössere Schrift nicht mehr, macht KWin das Fenster so gross wie nötig
        if !self.kwin || self.groesse.width >= min.width - 0.5 && self.groesse.height >= min.height - 0.5 { return klein } let g = self.groesse.max(min); klein.chain(Task::perform(kwin::obenauf(self.obenauf, ((g.width * neu).round() as u32, (g.height * neu).round() as u32), false), |_| Message::Nichts))
    }
    fn groesse_merken(&mut self) { if self.obenauf { self.k.mini = (self.groesse.width.round(), self.groesse.height.round()) } else { (self.k.breite, self.k.hoehe) = self.masse() } }
    /// Grösse für den nächsten Start. Ganze Bildschirme und grosse Zonen merkt sich das Programm nicht, sonst ginge es das nächste Mal riesig auf.
    fn masse(&self) -> (f32, f32) { let x = self.text.min(1.3) / self.text; let g = self.groesse; if g.width * self.text > 1400.0 || g.height * self.text > 1000.0 { return (self.k.breite, self.k.hoehe) } if (g.width - 472.0 * x).abs() < 2.0 && (g.height - 710.0 * x).abs() < 2.0 { (472.0, 710.0) } else { (g.width.round(), g.height.round()) } }
    fn karte_weiter(&mut self, d: i32) -> T {
        let Some(k) = &self.karte else { return T::none() }; match k.art {
            Karte::Einheit(_) => { let l = self.einheitenliste(&k.suche); if l.is_empty() { return T::none() } let i = k.stelle.and_then(|n| l.iter().position(|e| e.0 == n)).map_or(0, |i| (i as i32 + d).clamp(0, l.len() as i32 - 1) as usize); let n = l[i].0; self.karte.as_mut().unwrap().stelle = Some(n); self.karte_rollen() }
            Karte::Kalender(_) => { if let Some(t) = self.tage.monat.checked_add_signed(chrono::Duration::days(d as i64)) && (1..=9999).contains(&t.year()) { self.tage.monat = t } T::none() } _ => T::none(),
        }
    }
    /// Gewählte Zeile ins Bild holen
    fn karte_rollen(&self) -> T { let Some(k) = &self.karte else { return T::none() }; let l = self.einheitenliste(&k.suche); let Some(i) = k.stelle.and_then(|n| l.iter().position(|e| e.0 == n)) else { return T::none() }; operation::scroll_to(ROLLEN, operation::AbsoluteOffset { x: 0.0, y: (i as f32 * crate::ansicht::ZEILE - 100.0).max(0.0) }) }

    // ---- Ablage ----
    fn kopie(&self) -> String {
        match self.k.seite { Seite::Konverter(_) => self.region.kopieren(&self.feldtext(1 - self.wandler.aktiv)), Seite::Datum => match self.tage.art { Rechenart::Unterschied => self.tage.tag[0].zip(self.tage.tag[1]).map_or_else(String::new, |(a, b)| datum::abstand(a, b).alle.to_string()), _ => self.ergebnisdatum().map_or_else(String::new, |d| self.format.datum(d)) }, Seite::Grafik => self.graf.gewaehlt.and_then(|i| self.graf.punkte.get(i)).map_or_else(String::new, |p| format!("{}; {}", self.region.kopieren(&p.x.to_string()), self.region.kopieren(&p.y.to_string()))), _ => { let w = self.werk(); w.fehler.map_or_else(|| self.region.kopieren(&w.anzeige()), |f| fehlertext(f).to_owned()) } }
    }
    fn einfuegen(&mut self, s: &str) {
        let s = s.trim(); if s.is_empty() || s.len() > 2000 { return } match self.k.seite {
            Seite::Konverter(g) => { let s = self.region.einfuegen(s); let Some(z) = Zahl::lesen(&s).filter(|z| g.minus() || !z.negativ()) else { return }; let r = text(&z, 15, false); self.wandler.roh = r; self.wandler.wert = z; self.wandler.frisch = true }
            Seite::Datum => if let Some(d) = datum::lesen(s, &self.format) { self.tag_setzen(0, d) }, Seite::Grafik => { let i = self.graf.feld; return drop(self.tue(Message::KurveText(i, s.lines().next().unwrap_or("").to_owned()))) }
            _ => { let (art, basis) = { let w = self.werk(); (w.art, w.basis) }; let s = if art == Art::Programmierer { s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '’' | '\'' | '_')).collect::<String>().trim_start_matches("0x").to_owned() } else { self.region.einfuegen(s) }; let w = self.werk_mut();
                match tasten(&s, art, basis) { Some(v) => for t in v { w.taste(t) }, None => { w.taste(Taste::C); w.fehler = Some(Fehler::Eingabe) } } }
        }
    }
    fn taste(&mut self, e: keyboard::Event) -> T { let m = kuerzel::zuordnen(self, &e); if matches!(m, Message::Nichts) { return T::none() } let weg = matches!(m, Message::Taste(_) | Message::Wandler(_) | Message::Seite(_) | Message::KarteZu | Message::Menue(false) | Message::Blatt(false)); let r = self.tue(m); if weg && !self.trocken { iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus()).chain(r) } else { r } }
}
pub fn naechster_winkel(w: Winkel) -> Winkel { match w { Winkel::Deg => Winkel::Rad, Winkel::Rad => Winkel::Grad, Winkel::Grad => Winkel::Deg } }
/// Betrag mit festen Nachkommastellen; sehr kleine Beträge mit vier Ziffern
pub fn geld(z: &Zahl, stellen: usize) -> String {
    let a = z.f64().abs(); if z.ist_null() || a >= if stellen == 0 { 10.0 } else { 0.1 } { let k = Zahl::from(10i64.pow(stellen as u32)); let halb = Zahl::from(1).durch(&Zahl::from(2)).unwrap_or_default(); let n = z.betrag().mal(&k).and_then(|x| x.plus(&halb)).map(|x| x.boden().als_ganz()).unwrap_or_default().to_string(); let v = if z.negativ() { "-" } else { "" }; if stellen == 0 { return format!("{v}{n}") } let n = format!("{n:0>w$}", w = stellen + 1); let (g, r) = n.split_at(n.len() - stellen); return format!("{v}{g}.{r}") } text(&gerundet(z, 4), 15, false)
}
fn hoeren(e: iced::Event, s: iced::event::Status, _: window::Id) -> Option<Message> {
    use iced::Event; let frei = s == iced::event::Status::Ignored; match e { Event::Keyboard(k @ keyboard::Event::KeyPressed { .. }) if frei || matches!(&k, keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => Some(Message::Roh(k)), Event::Window(window::Event::Resized(g)) => Some(Message::Groesse(g)), _ => None }
}
/// Hell oder dunkel, Textgrösse und Tempo ändern sich im laufenden Betrieb. Gemeldet wird nur eine Änderung.
fn aussehen() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async |mut tx: iced::futures::channel::mpsc::Sender<Message>| { use iced::futures::SinkExt; let stand = || std::fs::metadata(kern::einstellungen::Einstellungen::datei()).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); let mut alt = stand(); loop { tokio::time::sleep(Duration::from_millis(700)).await; let n = stand(); if n != alt { alt = n; if tx.send(Message::Aussehen).await.is_err() { return } } } })
}
fn rollen_zeigen(k: &'static str) -> T { iced::advanced::widget::operate(crate::halt::fokus_zeigen(k)).then(move |y| operation::scroll_to(k, operation::AbsoluteOffset { x: 0.0, y })) }
/// Stelle im Fenster als Anker einer Karte
pub fn bei(p: Point) -> Rectangle { Rectangle::new(p, Size::ZERO) }
