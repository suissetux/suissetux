// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand und Ablauf des Fensters
use crate::{benutzerseite::{self, Bm}, netzseite::{self, Nm, VERBINDUNG}, finger::Lage, daten::*, firewall::Protokoll, dienste::{self, Fehler, Hinweis, anzeige, aussehen::MENUE, zeit}, halt, standseite::Standtat, stil::Farben, suche, t, texte::tf, zeichen};
use iced::{Rectangle, Size, Subscription, Task, Theme, keyboard::{self, Key, key::Named}, time::{Duration, Instant}, widget::operation, window};
use iced::widget::image::Handle;
use std::collections::HashMap;

pub const SUCHFELD: &str = "suche"; pub const INHALT: &str = "inhalt"; pub const LISTE: &str = "liste"; pub const LISTENSUCHE: &str = "listensuche"; pub const EINGABE: &str = "eingabe";
/// Ab so vielen Einträgen hat eine Auswahlliste ein Suchfeld
pub const MIT_SUCHE: usize = 12;
const EINBLENDEN: f32 = 0.14; const MELDUNG: Duration = Duration::from_secs(6); const LEUCHTEN: f32 = 1.8;

/// Felder mit Auswahlliste
#[derive(Clone, Debug, PartialEq)]
pub enum Feld { Profil, Betrieb, Aufloesung, Groesse, Rate, Drehung, Ausgabe, Eingabe, Betriebsart(u32), App(usize), StartNeu, Sperre, Finger, Dunkler(bool), Aus(bool), Standby(bool), Einschalttaste, Deckel(bool), AkkuNiedrig, AkkuKritisch, Zone, Sprache, Region, Belegung(usize), BelegungNeu, /// Automatische Anmeldung
    Auto, Schrift(Schriftort), /// Drucker und Einstellung
    Druckoption(String, String), Treiber, /// Verbindung einstellen
    Netz(netzseite::Liste) }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Regler { Text, Hell, Nits, Kraft, /// Helligkeit und hellste Stellen von Spielen mit HDR
    SpielHell, SpielSpitze, Kontrast, Gamma, Schaerfe, Monitor, /// Schärfe im Monitor
    Scharf, Waerme, Laut, Mikro, Balance, Klang, TonApp(u32), MausTempo, MausRad, PadTempo, PadRad, Leistenhoehe, Titelhoehe, /// Ausschnitt eines Benutzerbilds
    Bildgroesse }
#[derive(Clone, Debug)]
pub struct Wahl { pub feld: Feld, pub kasten: Rectangle, pub suche: String, pub index: usize, /// Wie weit die Liste gerollt ist: Nur sichtbare Zeilen werden gebaut
    pub y: f32, /// (Text, was geschieht, jetzt gewählt)
    pub alle: Vec<(String, Message, bool)>, /// Symbole der Apps zu `alle`, sonst leer
    pub symbole: Vec<String>, /// Dieselben Texte vereinfacht: Die Treiberliste hat Tausende Zeilen
    pub schlicht: Vec<String>, pub seit: Instant }
impl Wahl {
    pub fn treffer(&self) -> Vec<usize> { let s = kern::suche::schlicht(self.suche.trim()); (0..self.alle.len()).filter(|i| s.is_empty() || s.split_whitespace().all(|w| self.schlicht[*i].contains(w))).collect() }
}
#[derive(Clone, Debug)]
pub enum Dialog {
    /// Neue Bildschirmeinstellung: ohne Antwort geht es zurück
    Behalten { bis: Instant },
    Passwort { alt: Geheim, neu: Geheim, noch: Geheim, laeuft: bool, fehler: Option<&'static str> },
    /// Sperre des Fingerabdrucks am Sicherheitsschlüssel aufheben
    SchluesselPin { pin: Geheim, laeuft: bool, fehler: Option<&'static str> },
    Brieftasche, Name { text: String }, Uhr { datum: String, zeit: String, fehler: bool },
    Wlan { name: String, wort: Geheim }, Kopplung { name: String, code: Option<String> },
    Finger { finger: usize, lage: Lage }, /// Einer oder alle
    FingerWeg(Option<usize>), Benutzer(Box<benutzerseite::Formular>), Abmelden, VpnWeg { pfad: String, name: String },
    DruckerName { kennung: String, name: String, ort: String }, DruckerWeg { kennung: String, name: String }, /// Mit Adresse, oder für einen gefundenen Drucker ohne passenden Treiber
    DruckerNeu { fund: Option<Druckfund>, adresse: String, treiber: Option<String> },
    Verbindung(Box<netzseite::Formular>), VerbWeg { pfad: String, name: String }, Hotspot { name: String, wort: Geheim, band: crate::netz::Band }, WlanTeilen { name: String, wort: Geheim, bild: Option<Handle> },
    Regel { erlaubt: bool, hinaus: bool, proto: Protokoll, ports: String, adresse: String, name: String, fehler: Option<&'static str> }, FirewallAbWerk,
    /// Seite „Wiederherstellung“
    StandNeu { name: String }, StandProbe { nr: u32, name: String }, StandWeg { nr: u32, name: String }, StandBehalten, StandNeustart { nochmals: bool }, StandAlles { sicher: bool },
}
#[derive(Clone, Debug)]
pub enum Message {
    Zu(Seite), Nachbar(Seite, i8), Zurueck, Suche(String), Treffer(usize), Wahlpfeil(i8),
    Ereignis(Ereignis), Gelesen(Seite, Option<Teil>), Tat(Tat), Getan(Ergebnis),
    Regler(Regler, f32), ReglerLos(Regler), /// Mit den Pfeiltasten: Es gibt kein Loslassen, darum gilt der Wert nach kurzer Ruhe
    ReglerTaste(Regler, f32), ReglerRuht(Regler, u32), ReglerGetan(Regler, Option<String>), /// Datei für das Farbprofil wählen, und was daraus wurde
    Bildziel(kern::hintergrund::Ziel), ProfilWaehlen, ProfilGewaehlt(Result<Option<String>, String>), Nachlesen(Seite),
    WahlAuf(Feld, Rectangle), WahlSuche(String), WahlRollt(f32), Schriftarten(&'static [Schriftart]), Waehle(usize), WahlZu,
    Oeffnen(Dialog), Eingabe(usize, Geheim), DialogOk, DialogZu, Behalten, FingerWahl(usize), DruckerAuf(String), DruckerMehr, Treiberwahl(Option<String>), /// Zeile und Stelle im Dialog „Neue Regel“
    Regelwahl(u8, u8),
    Schirm(usize), Gezogen(usize, i32, i32), Kopieren,
    /// F5 oder Rechtsklick: Seite neu lesen
    Neu, Taste(keyboard::Event), Bild(Instant), Uhrschlag, Groesse(Size), Zeigen(f32), HervorZeigen(f32), TextAnwenden, Vorschau(String, Option<Handle>), Benutzer(Bm), Netz(Nm), /// Getippte Höhe der Taskleiste; `None` nach Enter
    HoeheText(Option<String>), TitelText(Option<String>), Nichts,
}
/// Wie eine `Tat` ausging. Text nur, wenn der Benutzer etwas davon hat
#[derive(Clone, Debug)]
pub struct Ergebnis { pub seite: Seite, pub warten: Option<String>, pub folge: Option<Folge>, pub fehler: Option<&'static str>, pub passwort: bool, /// Hat selbst die Frage „Behalten?“ gestellt
    pub probe: bool, pub gut: bool }

pub struct App {
    pub f: Farben, pub d: Daten, pub seite: Seite, pub breite: f32, pub hoehe: f32,
    pub suche: String, pub treffer: usize, pub wahl: Option<Wahl>, pub dialog: Option<Dialog>, pub meldung: Option<(&'static str, bool, Instant)>,
    /// Das nächste ausgesuchte Hintergrundbild gilt für beides, nur hell oder nur dunkel
    pub bildziel: kern::hintergrund::Ziel, pub schirm: usize, /// Was gerade dauert (WLAN-Name, Bluetooth-Pfad …)
    pub warten: Vec<String>, pub hervor: Option<(&'static str, Instant)>, /// Die gesuchte Zeile ist noch nicht ins Bild gerollt
    hervor_offen: bool, /// Am Regler gewählte Textgrösse, bevor „Anwenden“ gedrückt ist
    pub text_neu: Option<u32>, /// Von Hand getippte Höhe der Taskleiste, auch wenn sie noch nicht passt
    pub hoehe_text: Option<String>, /// Vorschaubilder nach Datei; `None`: wird noch gelesen oder geht nicht
    pub bilder: HashMap<String, Option<Handle>>,
    /// Installierte Schriften; leer, bis sie gelesen sind
    pub schriftarten: &'static [Schriftart],
    /// Kontrast und Gamma vor dem Ziehen, für den Rückweg
    pub netzi: netzseite::Ansicht, farbe_alt: Option<(usize, Farbe, bool)>, /// Gefundene Drucker (`None`: noch nie gesucht), aufgeklappter Drucker, „Weitere Einstellungen“, alle Treiber von CUPS
    pub druckfunde: Option<Vec<Druckfund>>, pub druck_offen: Option<String>, pub druck_mehr: bool, /// Aufgeklappter Benutzer und die Bilder zur Auswahl
    pub person_offen: Option<String>, pub gesichter: Vec<(std::path::PathBuf, Handle)>, pub treiber: Vec<(String, String)>, /// Dasselbe für den Kontrast im Monitor
    monitor_alt: Option<(usize, u16)>, /// Je Regler: Wer schnell zum nächsten geht, darf den vorigen nicht verlieren
    taste_nr: HashMap<Regler, u32>,
    offen: HashMap<Regler, f32>, laeuft: HashMap<Regler, bool>, ruhe: HashMap<Seite, Instant>,
    /// Zählt mit, wie oft die Seite neu gelesen wurde; jede Runde beginnt von vorn
    runde: u32, pub jetzt: Instant, seite_seit: Instant, dialog_seit: Instant, /// Faktor der Animationen, 0 = aus
    pub tempo: f32, /// Textgrösse in Prozent: So viel grösser zeigt sich dieses Fenster, denn iced kennt die Schrift des Systems nicht
    pub text: u32,
    /// Für Tests: nichts am System ändern, nur merken
    pub trocken: bool, pub getan: Vec<Tat>,
}

/// Fehler in einen Text für Menschen übersetzen; wer die Passwortfrage schliesst, soll wissen, dass nichts geschah
const OHNE_JA: &str = "Ohne Bestätigung bleibt alles, wie es war";
fn einordnen(tat: &Tat, e: &Fehler) -> Option<&'static str> {
    if let Some(h) = e.downcast_ref::<Hinweis>() { return Some(h.0) } if dienste::abgebrochen(e) { return Some(OHNE_JA) } eprintln!("{tat:?}: {e}");
    Some(match tat { Tat::WlanVerbinden(..) => "Die Verbindung kam nicht zustande. Stimmt das Passwort?", Tat::BtKoppeln(_) | Tat::Handy(_, Handytat::Koppeln | Handytat::Ja) => "Koppeln hat nicht geklappt. Ist das Gerät bereit?", Tat::BtVerbinden(..) | Tat::Handy(..) => "Das Gerät antwortet nicht", Tat::VpnDatei => "Das ist keine gültige WireGuard-Datei", Tat::VpnAn(..) | Tat::FremdvpnAus(_) => "Das VPN antwortet nicht", Tat::GeraetAn(..) | Tat::VerbAn(_) | Tat::MobilAn(_) => "Die Verbindung kam nicht zustande", Tat::HotspotAn(_) | Tat::Hotspot { .. } => "Der Hotspot liess sich nicht starten", Tat::BildWaehlen(_) => "Dieses Bild lässt sich nicht öffnen", Tat::Testton { .. } => "Der Testton konnte nicht abgespielt werden", Tat::Mikroprobe(_) => "Das Mikrofon hat nichts aufgenommen. Ist es stumm?", Tat::DruckerNeu(..) | Tat::DruckerAdresse(..) => "Der Drucker liess sich nicht einrichten", Tat::DruckerSuchen => "Die Suche nach Druckern ging nicht", _ => "Das hat nicht geklappt" })
}
/// Taten, die nach dem Passwort fragen: immer nur eine, denn polkit beantwortet keine zweite, solange ein Fenster offen ist
const RECHTE: &str = "rechte";
/// Merkmal für „läuft gerade“
fn warten(t: &Tat) -> Option<String> { Some(match t { Tat::WlanVerbinden(n, _) => n.clone(), Tat::BtKoppeln(p) | Tat::BtVerbinden(p, _) | Tat::VpnAn(p, _) | Tat::GeraetAn(p, _) | Tat::VerbAn(p) | Tat::VerbWeg(p) => p.clone(), Tat::Handy(i, Handytat::Koppeln | Handytat::Ja) => i.clone(), Tat::Handy(i, Handytat::Ordner) => format!("{i} ordner"), Tat::Handy(i, Handytat::Datei) => format!("{i} datei"), Tat::FremdvpnAus(v) => v.schluessel().into(), Tat::VerbSichern(_) | Tat::NetzZurueck => VERBINDUNG.into(), Tat::NetzAn(_) => "netz".into(), Tat::Flugmodus(_) => "flug".into(), Tat::MobilAn(_) => "mobil".into(), Tat::HotspotAn(_) | Tat::Hotspot { .. } => "hotspot".into(), Tat::WlanTrennen => "trennen".into(), Tat::Sprache(_) | Tat::Region(_) | Tat::Metrisch(_) | Tat::Zone(_) | Tat::ZeitAuto(_) | Tat::ZeitStellen(_) | Tat::Name(_) | Tat::FingerEin(_) | Tat::FingerWeg(_) | Tat::Werbeschutz(_) | Tat::Numlock(_) | Tat::Benutzer(..) => RECHTE.into(), Tat::Testton { nur, .. } => nur.map_or("ton".into(), |n| format!("ton{n}")), Tat::Mikroprobe(_) => "mikroprobe".into(), Tat::EigenesBild(_) => "eigenes bild".into(), Tat::DruckerSuchen => "druckersuche".into(), Tat::DruckerTreiber => "treiber".into(), Tat::DruckerNeu(f, _) => f.adresse.clone(), Tat::DruckerAdresse(a, _) => a.clone(), Tat::Testseite(k) => format!("testseite {k}"), Tat::Firewall(_) | Tat::Stand(_) => RECHTE.into(), _ => return None }) }

impl App {
    pub fn start(seite: Option<Seite>, stelle: Option<&'static str>, drucker: Option<String>, neuer: Option<Druckfund>) -> (App, Task<Message>) {
        let mut a = App::neu(seite.unwrap_or(Seite::Bildschirm)); let s = a.seite; let mut t = a.betreten(s); a.zeigen(stelle); a.druck_offen = drucker; if let Some(f) = neuer { t = Task::batch([t, a.drucker_einrichten(f)]) } // Das Fenster braucht einen Moment, bis man etwas sieht
        if let Some(h) = &mut a.hervor { h.1 += Duration::from_millis(500) } (a, t)
    }
    /// Ein Klick in der Mitteilung genügt: einrichten und danach die Einstellungen dieses Druckers aufklappen. Zweimal geklickt richtet nicht zweimal ein
    pub fn drucker_einrichten(&mut self, f: Druckfund) -> Task<Message> {
        if self.warten.contains(&f.adresse) { return Task::none() } let v = self.druckfunde.get_or_insert_default(); if !v.iter().any(|x| x.adresse == f.adresse) { v.insert(0, f.clone()) } self.tat(Tat::DruckerNeu(f, None))
    }
    pub fn neu(seite: Seite) -> App {
        let e = kern::einstellungen::Einstellungen::laden(); let n = Instant::now();
        symbole::setzen(e.symbolwahl()); App { runde: 0, f: Farben::design(e.dunkel(), &e.design), d: Daten::default(), seite, breite: 1120.0, hoehe: 780.0, suche: String::new(), treffer: 0, wahl: None, dialog: None, meldung: None, bildziel: Default::default(), schirm: 0, warten: vec![], hervor: None, hervor_offen: false, text_neu: None, hoehe_text: None, bilder: HashMap::new(), schriftarten: &[], druckfunde: None, druck_offen: None, druck_mehr: false, person_offen: None, gesichter: vec![], treiber: vec![], netzi: Default::default(), farbe_alt: None, monitor_alt: None, taste_nr: HashMap::new(), offen: HashMap::new(), laeuft: HashMap::new(), ruhe: HashMap::new(), jetzt: n, seite_seit: n, dialog_seit: n, tempo: e.tempo().faktor(), text: e.textgroesse.clamp(90, 200), trocken: false, getan: vec![] }
    }
    pub fn thema(&self) -> Theme { self.f.thema() }
    pub fn faktor(&self) -> f32 { self.text as f32 / 100.0 }
    pub fn bewegt(&self) -> bool { self.tempo > 0.0 && !self.trocken }
    pub fn titel(&self) -> String { t("Einstellungen").into() }
    /// Deckkraft der Seite kurz nach dem Wechsel
    pub fn blende(&self) -> f32 { self.anteil(self.seite_seit) }
    pub fn dialogblende(&self) -> f32 { self.anteil(self.dialog_seit) }
    pub fn anteil(&self, seit: Instant) -> f32 { if !self.bewegt() { return 1.0 } let x = (self.jetzt.saturating_duration_since(seit).as_secs_f32() / (EINBLENDEN * self.tempo)).min(1.0); 1.0 - (1.0 - x).powi(2) }
    pub fn leuchtet(&self) -> Option<(&'static str, f32)> { let (s, seit) = self.hervor?; let x = self.jetzt.saturating_duration_since(seit).as_secs_f32() / LEUCHTEN; (x < 1.0).then(|| (s, if x < 0.7 { 1.0 } else { (1.0 - x) / 0.3 })) }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut v = vec![Subscription::run(dienste::meldungen).map(Message::Ereignis), Subscription::run(dienste::desktopdatei).map(Message::Ereignis), Subscription::run_with((self.seite, self.runde), |(s, _)| dienste::beobachten(s)).map(Message::Ereignis),
            iced::event::listen_with(taste_hoeren), window::resize_events().map(|(_, g)| Message::Groesse(g))];
        let laeuft = self.blende() < 1.0 || self.dialogblende() < 1.0 || self.hervor.is_some() || self.wahl.as_ref().is_some_and(|w| self.anteil(w.seit) < 1.0) || self.bewegt() && matches!(self.dialog, Some(Dialog::Finger { lage: Lage::Laeuft { .. }, .. })); if laeuft { v.push(window::frames().map(Message::Bild)) }
        v.extend(self.kameralauf());
        if self.meldung.is_some() || matches!(self.dialog, Some(Dialog::Behalten { .. })) { v.push(iced::time::every(Duration::from_millis(500)).map(|_| Message::Uhrschlag)) } else if self.seite == Seite::Zeit { v.push(iced::time::every(Duration::from_secs(5)).map(|_| Message::Uhrschlag)) }
        Subscription::batch(v)
    }
    /// Sofort lesen, damit die Seite nicht erst leer erscheint; danach meldet sich `beobachten`
    fn betreten(&mut self, s: Seite) -> Task<Message> { if s == Seite::Drucker { return self.tat(Tat::DruckerSuchen) }
    if self.trocken { return Task::none() }
    if s == Seite::Bluetooth { return Self::ausfuehren(s, Tat::BtSuchen(true)) }
    if s == Seite::Handy { return Self::ausfuehren(s, Tat::HandySuchen) }
    if s == Seite::Wlan { return Self::ausfuehren(s, Tat::WlanSuchen) }
        if s == Seite::Benutzer && self.gesichter.is_empty() { return Task::perform(tokio::task::spawn_blocking(|| crate::gesicht::vorlagen(std::path::Path::new(crate::gesicht::ORDNER))), |v| v.map_or(Message::Nichts, |v| Message::Benutzer(Bm::Vorlagen(v)))) }
        if s == Seite::Schriften && self.schriftarten.is_empty() { return Task::perform(tokio::task::spawn_blocking(dienste::schriften::alle), |v| v.map_or(Message::Nichts, Message::Schriftarten)) } Task::none() }
    fn verlassen(&self, s: Seite) -> Task<Message> { if self.trocken || s != Seite::Bluetooth { Task::none() } else { Self::ausfuehren(s, Tat::BtSuchen(false)) } }
    /// Nach diesen Änderungen am Bild fragt ein Dialog, ob man noch etwas sieht
    fn heikel(tat: &Tat) -> bool { matches!(tat, Tat::Anzeige { .. } | Tat::Monitor { .. } | Tat::Profil { .. }) || matches!(tat, Tat::Farbe { neu, .. } if !neu.neutral()) }
    fn ausfuehren(seite: Seite, tat: Tat) -> Task<Message> {
        let w = warten(&tat); let passwort = matches!(tat, Tat::Passwort(..) | Tat::SchluesselFrei(..)); let probe = Self::heikel(&tat);
        Task::perform(async move { let r = dienste::tun(tat.clone()).await; let gut = r.is_ok(); let (folge, fehler) = match r { Ok(f) => (Some(f), None), Err(e) => (None, einordnen(&tat, &e)) }; Ergebnis { seite, warten: w, folge, fehler, passwort, probe, gut } }, Message::Getan)
    }
    pub(crate) fn wartet_auf_passwort(&self) -> bool { self.warten.iter().any(|w| w == RECHTE) }
    /// Zeile, die nach dem Öffnen aufleuchten und ins Bild rollen soll
    fn zeigen(&mut self, stelle: Option<&'static str>) { if let Some(s) = stelle { self.hervor = Some((s, Instant::now())); self.hervor_offen = true } }
    pub(crate) fn tat(&mut self, tat: Tat) -> Task<Message> {
        if let Some(w) = warten(&tat) { if self.warten.contains(&w) { if w == RECHTE { self.sagen("Zuerst das offene Passwortfenster beantworten", false) } return Task::none() } self.warten.push(w) }
        self.vorweg(&tat); if self.trocken { self.getan.push(tat); return Task::none() } Self::ausfuehren(self.seite, tat)
    }
    /// Anzeige sofort anpassen; das nächste Lesen bestätigt oder berichtigt sie
    fn vorweg(&mut self, tat: &Tat) {
        let d = &mut self.d;
        match tat {
            Tat::Mauszeiger(n) => if let Some(a) = &mut d.aussehen { a.zeiger = Some(*n) }, Tat::Zeigergroesse(n) => if let Some(a) = &mut d.aussehen { a.zeigergroesse = *n },
            Tat::Dunkel(an) => { if let Some(a) = &mut d.aussehen { a.dunkel = *an; self.f = Farben::design(*an, &a.design) } }
            Tat::Design(id) => if let Some(a) = &mut d.aussehen { a.design = id.to_string(); self.f = Farben::design(a.dunkel, id); if a.design_bild && let Some([h, k]) = kern::hintergrund::beim_wechsel(&a.bild, &a.bild_dunkel, id) { (a.bild, a.bild_dunkel) = (h, k) } symbole::setzen(a.symbolwahl()); },
            Tat::Symbolsatz(s) => if let Some(a) = &mut d.aussehen { a.symbolsatz = s.id().into(); symbole::setzen(a.symbolwahl()); }, Tat::Ordnerfarbe(f) => if let Some(a) = &mut d.aussehen { a.ordnerfarbe = f.map_or(symbole::PASSEND, |f| f.id()).into(); symbole::setzen(a.symbolwahl()); },
            Tat::DesignBild(an) => if let Some(a) = &mut d.aussehen { a.design_bild = *an; if *an && let Some([h, k]) = kern::hintergrund::beim_wechsel(&a.bild, &a.bild_dunkel, &a.design) { (a.bild, a.bild_dunkel) = (h, k) } },
            Tat::Tempo(t) => { if let Some(a) = &mut d.aussehen { a.tempo = *t } self.tempo = t.faktor() } Tat::Textgroesse(n) => { if let Some(a) = &mut d.aussehen { a.text = *n } self.text_neu = None; self.vergroessern(*n) }
            Tat::Klaenge(k) => if let Some(a) = &mut d.aussehen { a.klaenge = k.clone() }, Tat::Erinnern(an) => if let Some(a) = &mut d.aussehen { a.erinnern = *an }, Tat::TonerErinnern(an) => if let Some(x) = &mut d.drucker { x.erinnern = *an }, Tat::DruckerAnbieten(an) => if let Some(x) = &mut d.drucker { x.anbieten = *an },
            Tat::Leistenhoehe(n) => { self.hoehe_text = None; if let Some(a) = &mut d.aussehen { a.leistenhoehe = *n } } Tat::Leistenlage(l) => if let Some(a) = &mut d.aussehen { (a.leistenlage, a.menuelage) = (*l, *l) }, Tat::Schweben(an) => if let Some(a) = &mut d.aussehen { a.schwebend = *an }, Tat::Menuelage(l) => if let Some(a) = &mut d.aussehen { a.menuelage = *l },
            Tat::Titelleiste(an) => if let Some(a) = &mut d.aussehen { a.titelleiste = *an }, Tat::Uebersicht(an) => if let Some(a) = &mut d.aussehen { a.uebersicht = *an },
            Tat::Titelhoehe(n) => { self.hoehe_text = None; if let Some(a) = &mut d.aussehen { a.titelhoehe = *n } } Tat::Glas(an) => if let Some(a) = &mut d.aussehen { a.glas = *an },
            Tat::Bild { hell, dunkel } => if let Some(a) = &mut d.aussehen { (a.bild, a.bild_dunkel) = (hell.clone(), dunkel.clone()) },
            Tat::Symbole(o, g) => if let Some(a) = &mut d.aussehen { match o { Ort::Info => a.info = *g, Ort::Dateien => a.dateien = Some(*g), Ort::Leiste => a.leiste = *g, Ort::Desktop => a.desktop = *g, Ort::Menue => a.menue = MENUE.iter().find(|m| m.0 == *g).map_or(48, |m| m.1) } },
            Tat::SchriftArt(o, art) => if let Some(a) = &mut d.aussehen { o.aus_mut(&mut a.schriften).art = art.clone() }, Tat::SchriftGroesse(o, p) => if let Some(a) = &mut d.aussehen { if *o == Schriftort::Menue { a.menue_schrift = *p } else { o.aus_mut(&mut a.schriften).groesse = *p } },
            Tat::SchriftenAbWerk => if let Some(a) = &mut d.aussehen { let m = Symbolgroesse::Mittel; (a.schriften, a.menue_schrift, a.menue, a.leiste, a.info, a.desktop, a.dateien, a.leistenhoehe, a.schwebend, a.leistenlage, a.menuelage) = (Schriften::default(), 100, 48, m, m, m, Some(m), 0, false, kern::einstellungen::Lage::Mitte, kern::einstellungen::Lage::Mitte) },
            Tat::Handy(i, was) => if let Some(h) = d.handy.as_mut().and_then(|h| h.geraete.iter_mut().find(|g| g.id == *i)) { match was { Handytat::Ablage(an) => h.ablage = *an, Handytat::Mitteilungen(an) => h.mitteilungen = *an, _ => {} } },
            Tat::Nachtlicht(an) => if let Some(a) = &mut d.anzeige { a.nacht = *an }, Tat::Vrr(n, w) => if let Some(a) = &mut d.anzeige { for s in a.schirme.iter_mut().filter(|s| s.anschluss == *n) { s.vrr = Some(*w) } }, Tat::Profil { anschluss, neu, .. } => if let Some(a) = &mut d.anzeige { for s in a.schirme.iter_mut().filter(|s| s.anschluss == *anschluss) { s.profil = Some(neu.clone()) } }, Tat::Farbe { anschluss, neu, .. } => if let Some(a) = &mut d.anzeige { for s in a.schirme.iter_mut().filter(|s| s.anschluss == *anschluss) { s.farbe = Some(*neu) } }, Tat::HdrAbWerk { anschluss, nits, alt } => if let Some(a) = &mut d.anzeige { for s in a.schirme.iter_mut().filter(|s| s.anschluss == *anschluss) { (s.nits, s.kraft) = (s.nits.map(|_| *nits), s.kraft.map(|_| 0.0)); s.spiele = s.spiele.map(|_| Spiele::ab_werk(*nits)); if alt.is_some() { s.farbe = Some(Farbe::default()) } } }, Tat::Anzeige { neu, .. } | Tat::Anordnung(neu) => if let Some(a) = &mut d.anzeige { a.schirme = neu.clone() },
            Tat::Stumm(an) => if let Some(x) = &mut d.ton { let id = x.ausgabe.clone(); for g in x.ausgaben.iter_mut().filter(|g| g.id == id) { g.stumm = *an } }, Tat::MikroStumm(an) => if let Some(x) = &mut d.ton { let id = x.eingabe.clone(); for g in x.eingaben.iter_mut().filter(|g| g.id == id) { g.stumm = *an } },
            Tat::WlanAn(an) => if let Some(n) = &mut d.netz { n.wlan_an = *an }, Tat::BtAn(an) => if let Some(b) = &mut d.bluetooth { b.an = *an }, Tat::NetzAn(an) => if let Some(n) = &mut d.netz { n.an = *an }, Tat::MobilAn(an) => if let Some(n) = &mut d.netz { n.mobil_an = *an }, Tat::Flugmodus(an) => if let Some(n) = &mut d.netz { (n.flug, n.wlan_an, n.mobil_an) = (Some(*an), !an, !an) }, Tat::Proxy(p) => if let Some(n) = &mut d.netz { n.proxy = p.clone() }, Tat::HotspotAn(an) => if let Some(h) = d.netz.as_mut().and_then(|n| n.hotspot.as_mut()) { h.an = *an },
            Tat::GeraetAn(p, an) => if let Some(n) = &mut d.netz { for g in n.kabel.iter_mut().chain(&mut n.wlan).chain(&mut n.mobil).filter(|g| g.pfad == *p) { g.stand = if *an { Netzstand::Verbindet } else { Netzstand::Getrennt } } },
            Tat::VpnAn(p, an) => if let Some(n) = &mut d.netz { for v in n.verbindungen.iter_mut().filter(|v| v.pfad == *p) { v.an = *an } },
            Tat::Zeiger { pad, was, wert } => if let Some(z) = &mut d.zeiger { let z = if *pad { &mut z.pad } else { &mut z.maus }; match (*was, wert) { ("leftHanded", Wert::Ja(b)) => z.links = Some(*b), ("naturalScroll", Wert::Ja(b)) => z.natuerlich = Some(*b), ("tapToClick", Wert::Ja(b)) => z.tippen = Some(*b), ("disableWhileTyping", Wert::Ja(b)) => z.ruhe = Some(*b), _ => {} } },
            Tat::Tastentempo(n) => if let Some(x) = &mut d.tastatur { x.tempo = *n }, Tat::Belegungen(v) => if let Some(x) = &mut d.tastatur { x.gewaehlt = v.clone() }, Tat::Firewall(a) => if let Some(x) = &mut d.firewall { x.vorweg(a) },
            Tat::DruckerStandard(k) => if let Some(x) = &mut d.drucker { for p in &mut x.drucker { p.standard = p.kennung == *k } }, Tat::DruckerAnhalten(k, an) => if let Some(p) = d.drucker.as_mut().and_then(|x| x.drucker.iter_mut().find(|p| p.kennung == *k)) { p.stand = if *an { Druckstand::Angehalten } else { Druckstand::Bereit } },
            Tat::DruckerOption { kennung, schluessel, wert } => if let Some(o) = d.drucker.as_mut().and_then(|x| x.drucker.iter_mut().find(|p| p.kennung == *kennung)).and_then(|p| p.optionen.iter_mut().find(|o| o.schluessel == *schluessel)) { o.jetzt = wert.clone() }, Tat::AuftragWeg(n) => if let Some(x) = &mut d.drucker { x.auftraege.retain(|a| a.nr != *n) }, Tat::Leistung(p) => if let Some(s) = &mut d.energie { s.leistung = p.clone() },
            Tat::Sperre(m) => if let Some(s) = &mut d.sicherheit { s.sperre = *m }, Tat::Werbeschutz(an) => if let Some(w) = d.sicherheit.as_mut().and_then(|s| s.werbung.as_mut()) { w.an = *an }, Tat::ZeitAuto(an) => if let Some(z) = &mut d.zeit { z.auto = *an }, Tat::StartAn(n, an) => if let Some(a) = &mut d.apps { for s in a.start.iter_mut().filter(|s| s.datei == *n) { s.an = *an } },
            Tat::Dunkler { akku, min } | Tat::Aus { akku, min } | Tat::Standby { akku, min } => if let Some(z) = d.energie.as_mut().and_then(|s| if *akku { s.akku.as_mut() } else { Some(&mut s.netz) }) { *(match tat { Tat::Dunkler { .. } => &mut z.dunkler, Tat::Aus { .. } => &mut z.aus, _ => &mut z.standby }) = *min },
            Tat::Einschalttaste(w) => if let Some(s) = &mut d.energie { s.taste = *w }, Tat::Deckel { akku, was } => if let Some(x) = d.energie.as_mut().and_then(|s| s.deckel.as_mut()) { *(if *akku { &mut x.1 } else { &mut x.0 }) = *was }, Tat::DeckelWach(an) => if let Some(s) = &mut d.energie { s.deckel_wach = *an },
            Tat::AkkuNiedrig(p) => if let Some(s) = &mut d.energie { s.niedrig = *p }, Tat::AkkuKritisch(w) => if let Some(s) = &mut d.energie { s.kritisch = *w }, Tat::AkkuSchonen(an) => if let Some(x) = d.energie.as_mut().and_then(|s| s.schonen.as_mut()) { x.0 = *an }, Tat::Blockieren(an) => if let Some(s) = &mut d.energie { s.blockiert = Some(*an) },
            _ => {}
        }
    }
    fn wechseln(&mut self, s: Seite) -> Task<Message> {
        self.suche.clear(); self.wahl = None; (self.text_neu, self.hoehe_text) = (None, None); if s == self.seite { return Task::none() } let alt = std::mem::replace(&mut self.seite, s); if !s.netz() { self.netzi.zurueck = None } (self.netzi.proxy, self.netzi.gleich, self.netzi.proxyfehler) = (None, None, None); (self.seite_seit, self.jetzt) = (Instant::now(), Instant::now());
        Task::batch([self.verlassen(alt), self.betreten(s), self.vorschauen(), operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y: 0.0 })])
    }
    /// Alles auf der offenen Seite neu lesen, wie beim ersten Öffnen: Geräte suchen, Bilder, Schriften, Angaben. Ein offener Dialog bleibt, wie er ist.
    fn auffrischen(&mut self) -> Task<Message> {
        if self.dialog.is_some() || self.wahl.is_some() { return Task::none() } dienste::sicherheit::schluessel_neu(); self.runde = self.runde.wrapping_add(1); let jetzt = Instant::now(); (self.seite_seit, self.jetzt) = (jetzt, jetzt); self.gesichter.clear(); self.schriftarten = &[]; self.bilder.clear(); let s = self.seite; Task::batch([self.betreten(s), self.vorschauen()])
    }
    /// Das Fenster bleibt gleich gross, sein Inhalt wird grösser: Breite und Höhe neu rechnen, denn dafür kommt kein Ereignis
    fn vergroessern(&mut self, prozent: u32) { let alt = self.faktor(); self.text = prozent.clamp(90, 200); let k = alt / self.faktor(); self.breite *= k; self.hoehe *= k }
    /// Fehlende Bilder der offenen Seite im Hintergrund lesen, höchstens drei zugleich: Hintergründe, Benutzerbilder, Symbole der Apps
    fn vorschauen(&mut self) -> Task<Message> {
        static PLATZ: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3); if self.trocken { return Task::none() } let v = self.bildwuensche();
        Task::batch(v.into_iter().map(|p| { self.bilder.insert(p.clone(), None); let q = p.clone(); Task::perform(async move { let _platz = PLATZ.acquire().await; tokio::task::spawn_blocking(move || if q.starts_with("app ") { dienste::symbole::bild(&q) } else if q.starts_with("gesicht ") { crate::gesicht::aus_schluessel(&q) } else { dienste::hintergrund::vorschau(&q) }).await.ok().flatten() }, move |h| Message::Vorschau(p.clone(), h)) }))
    }
    /// Welche Bilder die offene Seite braucht und noch nicht hat
    pub fn bildwuensche(&self) -> Vec<String> {
        let app = |s: &String| dienste::symbole::schluessel(s, self.f.dunkel); let mut v: Vec<String> = match self.seite {
            Seite::Aussehen => self.d.aussehen.iter().flat_map(|a| a.designbilder.iter().map(|b| b[a.dunkel as usize].clone()).chain(a.bilder.iter().map(|h| h.vorschau(a.dunkel).to_string())).chain([a.bild.clone(), a.bild_dunkel.clone()]).chain(a.bilder.iter().flat_map(|h| [h.vorschau(false).to_string(), h.vorschau(true).to_string()]))).collect(),
            Seite::Apps => self.d.apps.iter().flat_map(|a| a.standard.iter().flat_map(|s| s.1.iter().chain(&s.0).map(|w| app(&w.symbol))).chain(a.start.iter().map(|s| app(&s.symbol))).chain(a.weitere.iter().map(|w| app(&w.symbol)))).collect(),
            Seite::Ton => self.d.ton.iter().flat_map(|t| t.apps.iter().map(|a| app(&a.symbol))).collect(), Seite::Sicherheit => self.d.sicherheit.iter().flat_map(|s| s.bild.iter().cloned().chain(crate::schutzzeilen::symbole(s).map(|s| app(&s)))).collect(), Seite::Benutzer => self.d.benutzer.iter().flat_map(|x| x.leute.iter().filter_map(|p| p.bild.clone())).collect(), _ => vec![],
        }; let mut da = std::collections::HashSet::new(); v.retain(|p| !p.is_empty() && !self.bilder.contains_key(p) && da.insert(p.clone())); v
    }
    pub(crate) fn sagen(&mut self, s: &'static str, gut: bool) { self.meldung = Some((s, gut, Instant::now())) }
    pub(crate) fn dialog(&mut self, d: Dialog) -> Task<Message> { let feld = matches!(d, Dialog::Passwort { .. } | Dialog::SchluesselPin { .. } | Dialog::Name { .. } | Dialog::StandNeu { .. } | Dialog::Wlan { .. } | Dialog::Uhr { .. } | Dialog::DruckerName { .. } | Dialog::DruckerNeu { fund: None, .. } | Dialog::Regel { .. } | Dialog::Hotspot { .. }) || matches!(&d, Dialog::Verbindung(f) if f.pfad.is_none()) || matches!(&d, Dialog::Benutzer(f) if !matches!(f.art, benutzerseite::Art::Bild | benutzerseite::Art::Weg)); (self.dialog, self.wahl, self.dialog_seit, self.jetzt) = (Some(d), None, Instant::now(), Instant::now()); if feld { operation::focus(EINGABE) } else if matches!(self.dialog, Some(Dialog::Finger { .. })) { Task::none() } else { operation::focus_next() } }

    // ------------------------------------------------------------------ Regler: Nur der letzte Wert zählt, solange einer unterwegs ist
    fn regler(&mut self, r: Regler, v: f32) -> Task<Message> {
        let s = self.seite; let d = &mut self.d;
        match r {
            // Erst „Anwenden“ gilt, sonst liefe der Regler unter dem Zeiger davon
            Regler::Bildgroesse => { self.benutzer_zoom(v); return Task::none() }
            Regler::Leistenhoehe => { self.hoehe_text = None; if let Some(a) = &mut d.aussehen { a.leistenhoehe = v.round() as u32 } }
            Regler::Titelhoehe => { self.hoehe_text = None; if let Some(a) = &mut d.aussehen { a.titelhoehe = v.round() as u32 } }
            Regler::Text => { self.text_neu = Some((v / 5.0).round() as u32 * 5); return Task::none() }
            Regler::Hell => if let Some(x) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(self.schirm)) { x.hell = Some(v as f64) },
            Regler::Nits => if let Some(x) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(self.schirm)) { x.nits = Some((v / 10.0).round() as i64 * 10) }, Regler::Kraft => if let Some(x) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(self.schirm)) { x.kraft = Some(v as f64) }, Regler::Schaerfe => if let Some(x) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(self.schirm)) { x.schaerfe = Some(v as f64) },
            Regler::Scharf => if let Some(m) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(self.schirm)).and_then(|s| s.scharf.as_mut()) { m.0 = (v.round() as u16).min(m.1) },
            Regler::Monitor => { let i = self.schirm; if let Some(m) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(i)).and_then(|s| s.monitor.as_mut()) { self.monitor_alt.get_or_insert((i, m.0)); m.0 = (v.round() as u16).min(m.1) } return Task::none() }
            // Ein Spiel liest die Werte ohnehin erst beim nächsten Start: Beim Loslassen genügt
            Regler::SpielHell | Regler::SpielSpitze => { if let Some(a) = d.anzeige.as_mut() { let spitze = a.schirme.get(self.schirm).and_then(|s| s.spitze); for s in a.schirme.iter_mut().filter_map(|s| s.spiele.as_mut()) { if r == Regler::SpielHell { s.hell = (v / 5.0).round() as i64 * 5 } else { s.spitze = Spiele::rasten(v, spitze) } s.eigen = true } } self.ruhe.insert(s, Instant::now() + Duration::from_millis(900)); return Task::none() }
            // Erst beim Loslassen anwenden: Danach kommt die Rückfrage
            Regler::Kontrast | Regler::Gamma => { let i = self.schirm; let hdr = d.anzeige.as_ref().and_then(|a| a.schirme.get(i)).is_some_and(|s| s.hdr == Some(true)); if let Some(f) = d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(i)).and_then(|s| s.farbe.as_mut()) { self.farbe_alt.get_or_insert((i, *f, hdr)); let w = (v / 5.0).round() as u16 * 5; if r == Regler::Kontrast { f.kontrast = w } else { f.gamma = w } } return Task::none() }
            Regler::Waerme => if let Some(a) = &mut d.anzeige { a.waerme = v as u32 },
            Regler::Laut => if let Some(t) = &mut d.ton { let id = t.ausgabe.clone(); for g in t.ausgaben.iter_mut().filter(|g| g.id == id) { g.laut = v; if v > 0.0 { g.stumm = false } } }, Regler::Mikro => if let Some(t) = &mut d.ton { let id = t.eingabe.clone(); for g in t.eingaben.iter_mut().filter(|g| g.id == id) { g.laut = v; if v > 0.0 { g.stumm = false } } },
            Regler::Balance => if let Some(t) = &mut d.ton { let id = t.ausgabe.clone(); for g in t.ausgaben.iter_mut().filter(|g| g.id == id) { g.balance = Some(v) } }, Regler::TonApp(n) => if let Some(x) = d.ton.as_mut().and_then(|t| t.apps.iter_mut().find(|x| x.nr == n)) { x.laut = v; if v > 0.0 { x.stumm = false } },
            Regler::Klang => if let Some(a) = &mut d.aussehen { a.klaenge.laut = (v * 20.0).round() as u32 * 5 },
            Regler::MausTempo => if let Some(z) = &mut d.zeiger { z.maus.tempo = Some(v as f64) }, Regler::MausRad => if let Some(z) = &mut d.zeiger { z.maus.rad = Some(v as f64) }, Regler::PadTempo => if let Some(z) = &mut d.zeiger { z.pad.tempo = Some(v as f64) }, Regler::PadRad => if let Some(z) = &mut d.zeiger { z.pad.rad = Some(v as f64) },
        }
        // Während des Ziehens nicht vom Lesen zurückspringen lassen
        self.ruhe.insert(s, Instant::now() + Duration::from_millis(900)); self.offen.insert(r, v); self.senden(r)
    }
    fn senden(&mut self, r: Regler) -> Task<Message> {
        if self.laeuft.get(&r).copied().unwrap_or(false) { return Task::none() } let Some(v) = self.offen.remove(&r) else { return Task::none() }; let w = |was, pad| Tat::Zeiger { pad, was, wert: Wert::Zahl((v as f64 * 100.0).round() / 100.0) };
        let hier = || self.d.anzeige.as_ref().and_then(|a| a.schirme.get(self.schirm)).map(|s| s.anschluss.clone());
        let tat = match r { Regler::Nits => { let Some(s) = hier() else { return Task::none() }; Tat::Nits(s, (v / 10.0).round() as i64 * 10) } Regler::Kraft => { let Some(s) = hier() else { return Task::none() }; Tat::Farbkraft(s, v as f64) } Regler::Schaerfe => { let Some(s) = hier() else { return Task::none() }; Tat::Schaerfe(s, v as f64) } Regler::Scharf => { let Some(s) = hier() else { return Task::none() }; Tat::MonitorSchaerfe(s, v.round() as u16) } Regler::Text | Regler::Kontrast | Regler::Gamma | Regler::Monitor | Regler::Bildgroesse | Regler::SpielHell | Regler::SpielSpitze => return Task::none(), Regler::Leistenhoehe => Tat::Leistenhoehe(v.round() as u32), Regler::Titelhoehe => Tat::Titelhoehe(v.round() as u32), Regler::Hell => { let Some(s) = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(self.schirm)) else { return Task::none() }; Tat::Helligkeit(s.anschluss.clone(), v as f64) } Regler::Waerme => Tat::WaermeProbe(v as u32), Regler::Laut => Tat::Laut(v), Regler::Mikro => Tat::MikroLaut(v), Regler::Balance => Tat::Balance(v), Regler::Klang => { let Some(a) = &self.d.aussehen else { return Task::none() }; Tat::Klaenge(kern::einstellungen::Klaenge { laut: (v * 20.0).round() as u32 * 5, ..a.klaenge.clone() }) } Regler::TonApp(n) => Tat::AppLaut(n, v),
            Regler::MausTempo => w("pointerAcceleration", false), Regler::MausRad => w("scrollFactor", false), Regler::PadTempo => w("pointerAcceleration", true), Regler::PadRad => w("scrollFactor", true) };
        if self.trocken { self.getan.push(tat); return Task::none() } self.laeuft.insert(r, true);
        Task::perform(async move { dienste::tun(tat).await.err().map(|e| e.to_string()) }, move |e| Message::ReglerGetan(r, e))
    }

    pub fn update(&mut self, m: Message) -> Task<Message> {
        self.jetzt = Instant::now();
        match m {
            Message::Nichts => {} Message::Benutzer(b) => return self.benutzer_tut(b), Message::Netz(m) => { self.wahl = None; return self.netz_tut(m) }
            // Gilt schon beim Tippen, sobald die Zahl geht
            Message::TitelText(s) => { let (u, o) = self.d.aussehen.as_ref().map_or(kern::einstellungen::Einstellungen::TITEL_HOEHE, |a| a.titelgrenzen()); let s = s.map(|s| s.chars().filter(char::is_ascii_digit).take(3).collect::<String>()); let n = s.as_ref().and_then(|s| s.parse::<u32>().ok()).filter(|n| (u..=o).contains(n)); let r = n.map(|n| self.regler(Regler::Titelhoehe, n as f32)); self.hoehe_text = s; if let Some(r) = r { return r } }
            Message::HoeheText(s) => { let s = s.map(|s| s.chars().filter(char::is_ascii_digit).take(3).collect::<String>()); let (u, o) = kern::einstellungen::Einstellungen::LEISTE_HOEHE; let n = s.as_ref().and_then(|s| s.parse::<u32>().ok()).filter(|n| (u..=o).contains(n)); let r = n.map(|n| self.regler(Regler::Leistenhoehe, n as f32)); self.hoehe_text = s; if let Some(r) = r { return r } }
            Message::Bild(j) => { self.jetzt = j.max(self.jetzt); if self.leuchtet().is_none() { self.hervor = None } if self.hervor.is_some() && self.hervor_offen { return iced::advanced::widget::operate(halt::hervor_zeigen(INHALT)).map(Message::HervorZeigen) } }
            Message::Uhrschlag => {
                if self.meldung.is_some_and(|m| self.jetzt.saturating_duration_since(m.2) > MELDUNG) { self.meldung = None }
                if let Some(Dialog::Behalten { bis }) = self.dialog && self.jetzt >= bis { return self.update(Message::DialogZu) }
            }
            Message::Groesse(g) => { (self.breite, self.hoehe) = (g.width, g.height); self.wahl = None }
            Message::HervorZeigen(y) => { self.hervor_offen = false; return self.update(Message::Zeigen(y)) }
            Message::Bildziel(z) => self.bildziel = z,
            Message::TextAnwenden => if let Some(n) = self.text_neu.take() && n != self.text { return self.tat(Tat::Textgroesse(n)) },
            Message::Vorschau(p, h) => { self.bilder.insert(p, h); }
            Message::Zeigen(y) => return operation::scroll_to(INHALT, operation::AbsoluteOffset { x: 0.0, y }),
            Message::Zu(s) => return self.wechseln(s), Message::Neu => return self.auffrischen(),
            Message::Nachbar(s, n) => { let b = Seite::BEREICHE; let i = b.iter().position(|x| *x == s).unwrap_or(0) as i8 + n; let Some(z) = usize::try_from(i).ok().and_then(|i| b.get(i)) else { return Task::none() }; return Task::batch([self.wechseln(*z), operation::focus(z.kennung())]) }
            Message::Zurueck => if self.seite.bereich() != self.seite { return self.wechseln(self.seite.bereich()) },
            Message::Suche(s) => { self.suche = s; self.treffer = 0; self.wahl = None }
            Message::Treffer(i) => { let Some(e) = suche::finden(&self.suche).get(i).copied() else { return Task::none() }; let w = self.wechseln(e.seite); self.suche.clear(); self.hervor = Some((e.titel, Instant::now())); self.hervor_offen = true; return w }
            Message::Wahlpfeil(n) => return self.pfeil(n),
            Message::Ereignis(e) => return self.ereignis(e),
            Message::Gelesen(s, Some(t)) => { self.nehmen(s, t); return self.vorschauen() } Message::Gelesen(_, None) => {}
            Message::Nachlesen(s) => return Self::nachlesen(s, 0),
            Message::Tat(tat) => { self.wahl = None; let heikel = Self::heikel(&tat); let a = Task::batch([self.tat(tat), self.vorschauen()]); if heikel { let d = self.dialog(Dialog::Behalten { bis: Instant::now() + Duration::from_secs(anzeige::FRIST) }); return Task::batch([a, d]) } return a }
            Message::Getan(e) => return self.getan(e),
            Message::ProfilWaehlen => { self.wahl = None; if self.trocken { return Task::none() } return Task::perform(async { anzeige::profil_waehlen().await.map_err(|e| e.to_string()) }, Message::ProfilGewaehlt) }
            Message::ProfilGewaehlt(Err(e)) => { eprintln!("Farbprofil: {e}"); self.sagen("Das ist kein Farbprofil für einen Bildschirm", false) }
            Message::ProfilGewaehlt(Ok(None)) => {}
            Message::ProfilGewaehlt(Ok(Some(d))) => { let Some(s) = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(self.schirm)) else { return Task::none() }; let Some(alt) = s.profil.clone() else { return Task::none() }; let t = Tat::Profil { anschluss: s.anschluss.clone(), neu: Profil::Datei(d), alt, hdr: s.hdr == Some(true) }; return self.update(Message::Tat(t)) }
            Message::Regler(r, v) => return self.regler(r, v),
            Message::ReglerTaste(r, v) => { let a = self.regler(r, v); if r == Regler::Text || !matches!(r, Regler::Waerme | Regler::Kontrast | Regler::Gamma | Regler::Monitor | Regler::SpielHell | Regler::SpielSpitze | Regler::Nits) { return a } let n = { let n = self.taste_nr.entry(r).or_default(); *n += 1; *n }; if self.trocken { return a } return Task::batch([a, Task::perform(tokio::time::sleep(Duration::from_millis(900)), move |_| Message::ReglerRuht(r, n))]) }
            Message::ReglerRuht(r, n) => if self.taste_nr.get(&r) == Some(&n) { return self.update(Message::ReglerLos(r)) },
            Message::ReglerLos(Regler::Kontrast | Regler::Gamma) => { let Some((i, alt, hdr)) = self.farbe_alt.take() else { return Task::none() };
                // Inzwischen HDR umgeschaltet: Der Wert gehörte zum anderen Weg, und Setzen nähme auch die HDR-Probe zurück
                if let Some(s) = self.d.anzeige.as_mut().and_then(|a| a.schirme.get_mut(i)).filter(|s| (s.hdr == Some(true)) != hdr) { s.farbe = Some(alt); return Task::none() }
                let Some((anschluss, neu)) = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(i)).and_then(|s| Some((s.anschluss.clone(), s.farbe?))) else { return Task::none() }; if neu != alt { return self.update(Message::Tat(Tat::Farbe { anschluss, neu, alt, hdr })) } }
            Message::ReglerLos(Regler::Monitor) => { let Some((i, alt)) = self.monitor_alt.take() else { return Task::none() }; let Some((anschluss, neu)) = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(i)).and_then(|s| Some((s.anschluss.clone(), s.monitor?.0))) else { return Task::none() }; if neu != alt { return self.update(Message::Tat(Tat::Monitor { anschluss, neu, alt })) } }
            // KWin rechnet Spiele im Verhältnis zum Weiss des Desktops. Damit beide getrennt bleiben, zieht dieser Wert nach, wenn sich jenes ändert
            Message::ReglerLos(Regler::SpielHell | Regler::SpielSpitze | Regler::Nits) => { if let Some((s, nits)) = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(self.schirm)).and_then(|s| Some((s.spiele?, s.nits?))) && s.eigen { return self.update(Message::Tat(Tat::Spiele { hell: s.hell, spitze: s.spitze, nits })) } }
            Message::ReglerLos(r) => { let nach = if r == Regler::Waerme && let Some(a) = &self.d.anzeige { let k = a.waerme; self.tat(Tat::Waerme(k)) } else { Task::none() }; return nach }
            Message::ReglerGetan(r, e) => { self.laeuft.insert(r, false); if let Some(e) = e { eprintln!("{r:?}: {e}"); self.offen.remove(&r); self.sagen(if r == Regler::Scharf { "Der Monitor hat die Schärfe nicht übernommen" } else { "Das hat nicht geklappt" }, false) } if self.offen.contains_key(&r) { return self.senden(r) } return Self::nachlesen(self.seite, 950) }
            Message::WahlAuf(feld, kasten) => { let alle = crate::seiten::moeglichkeiten(self, &feld); if alle.is_empty() { return Task::none() } let index = alle.iter().position(|x| x.2).unwrap_or(0); let lang = alle.len() > MIT_SUCHE; self.wahl = Some(Wahl { kasten, suche: String::new(), index, y: (index as f32 * 38.0 - 120.0).max(0.0), schlicht: if lang { alle.iter().map(|x| kern::suche::schlicht(&x.0)).collect() } else { vec![] }, symbole: crate::seiten::symbole(self, &feld), alle, feld, seit: Instant::now() });
                let rollen = operation::scroll_to(LISTE, operation::AbsoluteOffset { x: 0.0, y: (index as f32 * 38.0 - 120.0).max(0.0) }); return if lang { Task::batch([operation::focus(LISTENSUCHE), rollen]) } else { rollen } }
            Message::WahlSuche(s) => if let Some(w) = &mut self.wahl { w.suche = s; w.index = 0; w.y = 0.0; return operation::scroll_to(LISTE, operation::AbsoluteOffset { x: 0.0, y: 0.0 }) },
            Message::WahlRollt(y) => if let Some(w) = &mut self.wahl { w.y = y },
            Message::Schriftarten(v) => self.schriftarten = v,
            Message::Waehle(i) => if let Some(w) = self.wahl.take() { let Some(k) = w.treffer().get(i).copied() else { return Task::none() }; let (_, m, schon) = w.alle[k].clone(); if !schon { return self.update(m) } },
            Message::WahlZu => self.wahl = None,
            Message::FingerWahl(i) => if let Some(Dialog::Finger { finger, lage }) = &mut self.dialog && !lage.unterwegs() { (*finger, *lage) = (i, Lage::Wahl) },
            Message::DruckerAuf(k) => { self.druck_mehr = false; self.druck_offen = if self.druck_offen.as_ref() == Some(&k) { None } else { Some(k) } }
            Message::DruckerMehr => self.druck_mehr = !self.druck_mehr,
            Message::Treiberwahl(k) => if let Some(Dialog::DruckerNeu { treiber, .. }) = &mut self.dialog { *treiber = k },
            Message::Regelwahl(z, i) => if let Some(Dialog::Regel { erlaubt, hinaus, proto, .. }) = &mut self.dialog { match z { 0 => *erlaubt = i == 0, 1 => *hinaus = i == 1, _ => *proto = Protokoll::ALLE[(i as usize).min(2)] } },
            Message::Schirm(i) => self.schirm = i,
            Message::Gezogen(i, x, y) => if let Some(a) = &self.d.anzeige && i < a.schirme.len() { let neu = anzeige::anlegen(&a.schirme, i, x, y); self.schirm = i; if neu != a.schirme { return self.tat(Tat::Anordnung(neu)) } },
            Message::Kopieren => if let Some(i) = &self.d.info { let s: String = i.zeilen.iter().map(|(k, w)| format!("{}: {w}\n", t(k))).collect(); self.sagen("Kopiert", true); return iced::clipboard::write(s) },
            Message::Oeffnen(d) => { let treiber = matches!(d, Dialog::DruckerNeu { .. }) && self.treiber.is_empty(); let auf = self.dialog(d); return if treiber { let lesen = self.tat(Tat::DruckerTreiber); Task::batch([auf, lesen]) } else { auf } }
            Message::Eingabe(i, Geheim(s)) => match &mut self.dialog {
                Some(Dialog::Passwort { alt, neu, noch, fehler, laeuft: false }) => { *fehler = None; *[alt, neu, noch][i.min(2)] = Geheim(s) } Some(Dialog::SchluesselPin { pin, fehler, laeuft: false }) => { *fehler = None; *pin = Geheim(s) } Some(Dialog::Name { text }) => *text = s.chars().take(60).collect(), Some(Dialog::StandNeu { name }) => *name = s.chars().filter(|c| !c.is_control()).take(40).collect(), Some(Dialog::StandAlles { sicher }) => *sicher = !*sicher,
                Some(Dialog::Uhr { datum, zeit, fehler }) => { *fehler = false; if i == 0 { *datum = s } else { *zeit = s } } Some(Dialog::Wlan { wort, .. }) => *wort = Geheim(s), Some(Dialog::Hotspot { name, wort, .. }) => if i == 0 { *name = s.chars().take(32).collect() } else { *wort = Geheim(s) }, Some(Dialog::DruckerName { name, ort, .. }) => *if i == 0 { name } else { ort } = s.chars().take(60).collect(), Some(Dialog::DruckerNeu { adresse, .. }) => *adresse = s,
                Some(Dialog::Benutzer(_)) => self.benutzer_eingabe(i, s), Some(Dialog::Regel { ports, adresse, name, fehler, .. }) => { *fehler = None; *match i { 0 => ports, 1 => adresse, _ => name } = s.chars().take(90).collect() } _ => {}
            },
            Message::Behalten => { self.dialog = None; if !self.trocken && !anzeige::behalten() { self.sagen("Die alte Einstellung gilt wieder", false) } return Self::nachlesen(Seite::Bildschirm, 200) }
            Message::DialogOk => return self.dialog_ok(),
            Message::DialogZu => return self.dialog_zu(),
            Message::Taste(e) => return self.taste(e),
        }
        Task::none()
    }
    fn nachlesen(s: Seite, ms: u64) -> Task<Message> { Task::perform(async move { tokio::time::sleep(Duration::from_millis(ms)).await; dienste::lesen(s).await.inspect_err(|e| eprintln!("{s:?}: {e}")).ok() }, move |t| Message::Gelesen(s, t)) }
    fn nehmen(&mut self, s: Seite, t: Teil) {
        if self.ruhe.get(&s).is_some_and(|r| Instant::now() < *r) && matches!(t, Teil::Anzeige(_) | Teil::Ton(_) | Teil::Zeiger(_)) { return }
        if (self.farbe_alt.is_some() || self.monitor_alt.is_some()) && matches!(t, Teil::Anzeige(_)) { return }
        if let Teil::Aussehen(a) = &t { symbole::setzen(a.symbolwahl()); self.f = Farben::design(a.dunkel, &a.design); self.tempo = a.tempo.faktor(); self.vergroessern(a.text) }
        let hier = self.d.anzeige.as_ref().and_then(|a| a.schirme.get(self.schirm)).map(|s| s.anschluss.clone()); self.d.nimm(t);
        // Nach dem Umstecken stehen die Bildschirme in anderer Reihenfolge: bei dem bleiben, den man vor sich hatte
        if let Some(a) = &self.d.anzeige { self.schirm = hier.and_then(|h| a.schirme.iter().position(|s| s.anschluss == h)).unwrap_or(self.schirm.min(a.schirme.len().saturating_sub(1))) }
    }
    fn ereignis(&mut self, e: Ereignis) -> Task<Message> {
        match e {
            Ereignis::Teil(t) => { let s = t.seite(); // Ton meldet nur Änderungen: Was während des Ziehens verworfen wurde, danach nachholen
                let ruht = self.ruhe.get(&s).is_some_and(|r| Instant::now() < *r); self.nehmen(s, t); if ruht && s == Seite::Ton { return Self::nachlesen(s, 950) } return self.vorschauen() }
            Ereignis::DruckerEinrichten(f) => return self.drucker_einrichten(f),
            Ereignis::DruckerZeigen(k) => { if self.dialog.is_none() { self.druck_offen = Some(k); self.druck_mehr = false } }
            Ereignis::Seite(s, stelle) => { let id = Task::batch([window::latest().and_then(window::gain_focus), Task::perform(crate::vorne::vorne(), |()| Message::Nichts)]); return match s { Some(s) if self.dialog.is_none() => { let w = self.wechseln(s); self.zeigen(stelle); Task::batch([w, id]) } _ => id } }
            Ereignis::Sprache(l) => { if l.is_some() { self.warten.retain(|w| w != RECHTE) } let fertig = l.is_none(); self.d.sprachlauf = l; if fertig { return Self::nachlesen(Seite::Zeit, 200) } }
            Ereignis::Nacht => return Self::nachlesen(Seite::Bildschirm, 0),
            Ereignis::BtFrage { name, code } => return self.dialog(Dialog::Kopplung { name, code }),
            Ereignis::BtFertig => if matches!(self.dialog, Some(Dialog::Kopplung { .. })) { self.dialog = None },
            Ereignis::FingerSchritt(z) => if let Some(Dialog::Finger { lage, .. }) = &mut self.dialog { lage.weiter(&z) },
        }
        Task::none()
    }
    fn getan(&mut self, e: Ergebnis) -> Task<Message> {
        if let Some(w) = &e.warten { self.warten.retain(|x| x != w) }
        if e.passwort && let Some(Dialog::Passwort { laeuft, fehler, .. }) = &mut self.dialog { *laeuft = false; if !e.gut { *fehler = Some(e.fehler.unwrap_or("Das Passwort wurde nicht geändert")); return operation::focus(EINGABE) } }
        if e.passwort && let Some(Dialog::SchluesselPin { laeuft, fehler, pin }) = &mut self.dialog { *laeuft = false; if !e.gut { *fehler = Some(e.fehler.unwrap_or("Der Schlüssel hat nicht geantwortet")); *pin = Geheim::default(); return Task::batch([operation::focus(EINGABE), Self::nachlesen(e.seite, 60)]) } }
        if !e.gut && e.probe && matches!(self.dialog, Some(Dialog::Behalten { .. })) { self.dialog = None }
        // Auch bei den Benutzern: Der Dialog bleibt offen, bis es geklappt hat
        let meins = if matches!(&self.dialog, Some(Dialog::Benutzer(f)) if f.art == benutzerseite::Art::Bild) { "eigenes bild" } else { RECHTE }; let gezeigt = e.warten.as_deref() == Some(meins) && self.benutzer_getan(if e.gut { None } else { Some(e.fehler.unwrap_or("Das hat nicht geklappt")) });
        let gezeigt = gezeigt || e.warten.as_deref() == Some(VERBINDUNG) && self.verbindung_getan(if e.gut { None } else { Some(e.fehler.unwrap_or("Das hat nicht geklappt")) });
        // Beim Finger steht der Grund im Dialog, dort geht es auch gleich weiter
        if !e.gut && e.warten.as_deref() == Some(RECHTE) && let Some(Dialog::Finger { lage, .. }) = &mut self.dialog && lage.unterwegs() | matches!(lage, Lage::Fehler(_)) {
            if lage.unterwegs() { *lage = match e.fehler { Some(OHNE_JA) | None => Lage::Wahl, Some(f) => Lage::Fehler(f) } } return Self::nachlesen(e.seite, 60)
        }
        let mut dann = Task::none();
        match e.folge { Some(Folge::PasswortNeu(brief)) => { if matches!(self.dialog, Some(Dialog::Passwort { .. })) { self.dialog = None } self.sagen("Das Passwort ist geändert", true); if brief { dann = self.dialog(Dialog::Brieftasche) } } Some(Folge::FingerFertig) => match &mut self.dialog { Some(Dialog::Finger { lage, .. }) => *lage = Lage::Fertig, _ => self.sagen("Der Finger ist eingelernt", true) }, Some(Folge::Benutzer(x)) => { let (s, gut) = benutzerseite::erledigt(&x); self.sagen(s, gut) } Some(Folge::EigenesBild) => self.sagen("Das Bild ist gespeichert", true), Some(Folge::SchluesselFrei) => { if matches!(self.dialog, Some(Dialog::SchluesselPin { .. })) { self.dialog = None } self.sagen("Der Fingerabdruck am Schlüssel geht wieder", true) } Some(Folge::Gesagt(s)) => self.sagen(s, true), Some(Folge::SpracheNeu) => self.sagen("Die Sprache ist umgestellt", true), Some(Folge::Druckfunde(v)) => { self.druckfunde = Some(v); return dann } Some(Folge::Treiber(v)) => { self.treiber = v; return dann } Some(Folge::Testseite) => self.sagen("Die Testseite ist unterwegs", true),
            Some(Folge::Verbindung(p, a)) => { if self.seite.netz() && self.dialog.is_none() { return self.dialog(Dialog::Verbindung(Box::new(netzseite::Formular::aendern(p, *a)))) } return dann } Some(Folge::Netzdatei(x, p)) => { self.netzdatei(x, p); return dann }
            Some(Folge::VerbFertig(n)) => { self.netzi.zurueck = n; if self.netzi.zurueck.is_none() { self.sagen("Die Verbindung ist gespeichert", true) } } Some(Folge::NetzZurueck) => { self.netzi.zurueck = None; self.sagen("Die alten Angaben gelten wieder", true) }
            Some(Folge::Hotspot { name, wort, band }) => { if self.seite.netz() && self.dialog.is_none() { return self.dialog(Dialog::Hotspot { name, wort, band }) } return dann } Some(Folge::WlanWort { name, wort, versteckt }) => { if self.seite.netz() && self.dialog.is_none() { let bild = netzseite::strichbild(&crate::netz::teiltext(&name, &wort.0, versteckt)); return self.dialog(Dialog::WlanTeilen { name, wort, bild }) } return dann }
            Some(Folge::DruckerDa(k, adresse)) => { if let Some(v) = &mut self.druckfunde { v.retain(|f| f.adresse != adresse) } (self.druck_offen, self.druck_mehr) = (Some(k), false); self.sagen("Der Drucker ist eingerichtet", true) }
            Some(Folge::TreiberFehlt(f)) => if self.seite == Seite::Drucker && self.dialog.is_none() { return self.update(Message::Oeffnen(Dialog::DruckerNeu { fund: Some(f), adresse: String::new(), treiber: None })) }, _ => {} }
        if let Some(f) = e.fehler && !e.passwort && !gezeigt { self.sagen(f, false) }
        // Ein Drucker, der sich nicht einrichten liess, soll in der Liste bleiben: Während des Versuchs galt er als eingerichtet, und eine Suche zur selben Zeit liess ihn weg
        if !e.gut && e.seite == Seite::Drucker && e.warten.as_deref().is_some_and(|w| w.contains("://")) && !self.warten.iter().any(|w| w == "druckersuche") { dann = Task::batch([dann, self.tat(Tat::DruckerSuchen)]) }
        Task::batch([dann, Self::nachlesen(e.seite, 60)])
    }
    /// Ist schon etwas Gleiches unterwegs, nimmt `tat` nichts an. Dann bleibt der Dialog offen, damit das Getippte nicht weg ist.
    pub(crate) fn nimmt(&self, t: &Tat) -> bool { warten(t).is_none_or(|w| !self.warten.contains(&w)) }
    fn dialog_tat(&mut self, d: Dialog, tat: Tat) -> Task<Message> { if !self.nimmt(&tat) { self.dialog = Some(d) } self.tat(tat) }
    fn dialog_ok(&mut self) -> Task<Message> {
        let Some(mut d) = self.dialog.take() else { return Task::none() };
        match &mut d {
            Dialog::Behalten { .. } => return self.update(Message::Behalten),
            Dialog::Passwort { alt, neu, noch, laeuft, fehler } => { if *laeuft { self.dialog = Some(d); return Task::none() } *fehler = passwort_pruefen(alt, neu, noch); if fehler.is_none() { let tat = Tat::Passwort(alt.clone(), neu.clone()); *laeuft = self.nimmt(&tat); self.dialog = Some(d); return self.tat(tat) } self.dialog = Some(d) }
            Dialog::SchluesselPin { pin, laeuft, fehler } => { if !*laeuft && pin.0.chars().count() >= 4 { let tat = Tat::SchluesselFrei(pin.clone()); (*laeuft, *fehler) = (self.nimmt(&tat), None); self.dialog = Some(d); return self.tat(tat) } self.dialog = Some(d) }
            Dialog::Brieftasche => { let tat = Tat::Brieftasche; return self.dialog_tat(d, tat) },
            Dialog::Name { text } => if !dienste::system::netzname(text).is_empty() { let n = text.trim().to_string(); let tat = Tat::Name(n); return self.dialog_tat(d, tat) } else { self.dialog = Some(d) },
            Dialog::Uhr { datum, zeit: z, fehler } => match zeit::eingabe(datum, z) { Some(us) => { let tat = Tat::ZeitStellen(us); return self.dialog_tat(d, tat) }, None => { *fehler = true; self.dialog = Some(d) } },
            Dialog::Wlan { name, wort } => if wlan_wort_gut(&wort.0) { let tat = Tat::WlanVerbinden(name.clone(), Some(wort.clone())); return self.dialog_tat(d, tat) } else { self.dialog = Some(d) },
            Dialog::Kopplung { .. } => { let tat = Tat::BtAntwort(true); return self.dialog_tat(d, tat) }, Dialog::Finger { finger, lage } => match lage { Lage::Fertig => {} Lage::Wahl | Lage::Fehler(_) => { let n = *finger; if !self.warten.iter().any(|w| w == RECHTE) { *lage = Lage::Passwort } self.dialog = Some(d); return self.tat(Tat::FingerEin(n)) } _ => self.dialog = Some(d) },
            Dialog::FingerWeg(n) => { let n = *n; let tat = Tat::FingerWeg(n); return self.dialog_tat(d, tat) } Dialog::Benutzer(_) => { self.dialog = Some(d); return self.benutzer_ok() } Dialog::Abmelden => { let tat = Tat::Abmelden; return self.dialog_tat(d, tat) }, Dialog::VpnWeg { pfad, .. } => { let p = pfad.clone(); let tat = Tat::VpnWeg(p); return self.dialog_tat(d, tat) }
            Dialog::Verbindung(_) => { self.dialog = Some(d); return self.verbindung_ok() } Dialog::VerbWeg { pfad, .. } => { let p = pfad.clone(); let tat = Tat::VerbWeg(p); return self.dialog_tat(d, tat) } Dialog::Hotspot { name, wort, band } => if netzseite::hotspot_gut(name, &wort.0) { let tat = Tat::Hotspot { name: name.trim().into(), wort: wort.clone(), band: *band }; return self.dialog_tat(d, tat) } else { self.dialog = Some(d) }, Dialog::WlanTeilen { .. } => {}
            Dialog::DruckerName { kennung, name, ort } => if name.trim().is_empty() { self.dialog = Some(d) } else { let tat = Tat::DruckerName { kennung: kennung.clone(), name: name.trim().into(), ort: ort.trim().into() }; return self.dialog_tat(d, tat) }, Dialog::DruckerWeg { kennung, .. } => { let k = kennung.clone(); let tat = Tat::DruckerWeg(k); return self.dialog_tat(d, tat) }
            Dialog::DruckerNeu { fund, adresse, treiber } => match (fund.clone(), treiber.clone()) { (Some(f), Some(m)) => { let tat = Tat::DruckerNeu(f, Some(m)); return self.dialog_tat(d, tat) }, (None, m) if dienste::drucker::adresse(adresse).is_some() => { let a = adresse.trim().to_string(); let tat = Tat::DruckerAdresse(a, m); return self.dialog_tat(d, tat) } _ => self.dialog = Some(d) },
            Dialog::Regel { erlaubt, hinaus, proto, ports, adresse, name, fehler } => match crate::firewallseite::regel_pruefen(*erlaubt, *hinaus, *proto, ports, adresse, name) { Ok(a) => { let tat = Tat::Firewall(a); return self.dialog_tat(d, tat) }, Err(e) => { *fehler = Some(e); self.dialog = Some(d) } }, Dialog::FirewallAbWerk => { let tat = Tat::Firewall(crate::firewall::Auftrag::AbWerk); return self.dialog_tat(d, tat) },
            Dialog::StandNeu { name } => { let n = name.trim().to_string(); let tat = Tat::Stand(Standtat::Anlegen(n)); return self.dialog_tat(d, tat) } Dialog::StandProbe { nr, .. } => { let n = *nr; let tat = Tat::Stand(Standtat::Probe(n)); return self.dialog_tat(d, tat) } Dialog::StandWeg { nr, .. } => { let n = *nr; let tat = Tat::Stand(Standtat::Loeschen(n)); return self.dialog_tat(d, tat) }
            Dialog::StandBehalten => { let tat = Tat::Stand(Standtat::Behalten); return self.dialog_tat(d, tat) }, Dialog::StandNeustart { nochmals } => { let s = if *nochmals { Standtat::Nochmals } else { Standtat::Neustart }; let tat = Tat::Stand(s); return self.dialog_tat(d, tat) }
            Dialog::StandAlles { sicher } => if *sicher { let tat = Tat::Stand(Standtat::AllesLoeschen); return self.dialog_tat(d, tat) } else { self.dialog = Some(d) },
        }
        Task::none()
    }
    fn dialog_zu(&mut self) -> Task<Message> {
        match self.dialog.take() {
            Some(Dialog::Behalten { .. }) => { if self.trocken { return Task::none() } return Task::perform(anzeige::zuruecknehmen(), |_| Message::Nachlesen(Seite::Bildschirm)) }
            // Läuft der Wechsel schon, das Ergebnis abwarten
            Some(d @ (Dialog::Passwort { laeuft: true, .. } | Dialog::SchluesselPin { laeuft: true, .. })) | Some(d @ Dialog::Finger { lage: Lage::Passwort | Lage::Paket(..), .. }) => self.dialog = Some(d),
            Some(Dialog::Benutzer(f)) if f.laeuft => self.dialog = Some(Dialog::Benutzer(f)),
            Some(Dialog::Finger { lage: Lage::Laeuft { .. }, .. }) => dienste::sicherheit::finger_abbrechen(),
            Some(Dialog::Kopplung { .. }) => return self.tat(Tat::BtAntwort(false)), _ => {}
        }
        Task::none()
    }
    /// Pfeile und Enter in offener Liste oder in den Treffern der Suche
    fn pfeil(&mut self, n: i8) -> Task<Message> {
        if let Some(w) = &mut self.wahl { let m = w.treffer().len(); if m > 0 { w.index = (w.index as i64 + n as i64).clamp(0, m as i64 - 1) as usize; let y = (w.index as f32 * 38.0 - 140.0).max(0.0); w.y = y; return operation::scroll_to(LISTE, operation::AbsoluteOffset { x: 0.0, y }) } }
        else if !self.suche.is_empty() { let m = suche::finden(&self.suche).len(); if m > 0 { self.treffer = (self.treffer as i64 + n as i64).clamp(0, m as i64 - 1) as usize } } Task::none()
    }
    fn taste(&mut self, e: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = e else { return Task::none() }; let rollen = |d: f32| operation::scroll_by(INHALT, operation::AbsoluteOffset { x: 0.0, y: d });
        match key.as_ref() {
            Key::Named(Named::Escape) => if self.wahl.is_some() { self.wahl = None } else if self.dialog.is_some() { return self.dialog_zu() } else if !self.suche.is_empty() { self.suche.clear() } else { return self.update(Message::Zurueck) },
            Key::Named(Named::ArrowDown) if self.wahl.is_some() || !self.suche.is_empty() => return self.pfeil(1), Key::Named(Named::ArrowUp) if self.wahl.is_some() || !self.suche.is_empty() => return self.pfeil(-1),
            Key::Named(Named::Enter) if self.wahl.is_some() => return self.update(Message::Waehle(self.wahl.as_ref().map_or(0, |w| w.index))), Key::Named(Named::Enter) if self.dialog.is_some() => return self.dialog_ok(),
            Key::Named(Named::Tab) if self.wahl.is_none() => return Task::batch([if modifiers.shift() { operation::focus_previous() } else { operation::focus_next() }, iced::advanced::widget::operate(halt::fokus_zeigen(INHALT)).map(Message::Zeigen)]),
            Key::Named(Named::ArrowLeft) if modifiers.alt() && self.dialog.is_none() => return self.update(Message::Zurueck),
            Key::Named(Named::PageDown) => return rollen(self.hoehe * 0.7), Key::Named(Named::PageUp) => return rollen(-self.hoehe * 0.7), Key::Named(Named::ArrowDown) => return rollen(60.0), Key::Named(Named::ArrowUp) => return rollen(-60.0),
            Key::Character("f") if modifiers.command() && self.dialog.is_none() => return operation::focus(SUCHFELD), Key::Character("w" | "q") if modifiers.command() => return iced::exit(),
            _ => {}
        }
        Task::none()
    }
    /// Stand der Tonausgabe in Worten, für Zeilen mit Regler
    pub fn prozent(v: f32) -> String { tf("{n} %", &[("{n}", &format!("{}", (v * 100.0).round()))]) }
    pub fn zeichen_ton(stumm: bool, mikro: bool) -> &'static str { match (stumm, mikro) { (false, false) => zeichen::LAUT, (true, false) => zeichen::STUMM, (false, true) => zeichen::MIKRO, (true, true) => zeichen::MIKRO_AUS } }
}
/// Esc und Alt+Links gelten auch, wenn ein Textfeld den Fokus hat
fn taste_hoeren(e: iced::Event, s: iced::event::Status, _: window::Id) -> Option<Message> { match e { iced::Event::Keyboard(k @ keyboard::Event::KeyPressed { .. }) if s == iced::event::Status::Ignored || matches!(k, keyboard::Event::KeyPressed { key: Key::Named(Named::Escape), .. }) || matches!(k, keyboard::Event::KeyPressed { key: Key::Named(Named::ArrowLeft), modifiers, .. } if modifiers.alt()) => Some(Message::Taste(k)), _ => None } }
/// Prüfen, bevor `passwd` gefragt wird
pub fn passwort_pruefen(alt: &Geheim, neu: &Geheim, noch: &Geheim) -> Option<&'static str> {
    if alt.0.is_empty() { Some("Bitte zuerst das bisherige Passwort eingeben") } else if neu.0.chars().count() < 6 { Some("Das neue Passwort ist zu kurz") } else if neu != noch { Some("Die beiden neuen Passwörter sind nicht gleich") } else if neu == alt { Some("Das neue Passwort ist gleich wie das alte") } else { None }
}
/// WPA verlangt 8 bis 63 Zeichen oder 64 Hexziffern
pub fn wlan_wort_gut(w: &str) -> bool { (8..=63).contains(&w.len()) || w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit()) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn passwortregeln() { let g = |s: &str| Geheim(s.into()); assert!(passwort_pruefen(&g("alt"), &g("neues-Wort"), &g("neues-Wort")).is_none()); for (a, n, m) in [("", "neues-Wort", "neues-Wort"), ("alt", "kurz", "kurz"), ("alt", "neues-Wort", "neues-Wert"), ("neues-Wort", "neues-Wort", "neues-Wort")] { assert!(passwort_pruefen(&g(a), &g(n), &g(m)).is_some()) } assert!(wlan_wort_gut("12345678") && !wlan_wort_gut("1234567") && wlan_wort_gut(&"a".repeat(64)) && !wlan_wort_gut(&"z".repeat(64))); }
}
