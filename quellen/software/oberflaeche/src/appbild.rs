// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppImages in Sui-Software: Aufträge im Hintergrund, die Frage vor dem Einrichten und der Abschnitt „Updates“ auf der Seite der App.
use crate::{ansicht::{El, knopf, punkt, schild, txt, einzeilig, zeichnung}, app::{Auftrag, Dialog, Laden, Message, Tun}, flat::Lage, stil::{self, FETT, MITTEL, SCHRIFT, sichtbar}, umgebung, zeichen};
use appimage::{Buch, Eintrag, Herkunft, Inhalt, Wahl, buch::gruppe, netz::Echt, quelle::Befund};
use iced::{Alignment, Length::Fill, Padding, Task, futures::{SinkExt, Stream, channel::mpsc}, widget::{button, checkbox, column, container, image, row, space, text_input}};
use kern::{auftrag::Grund, katalog::{Angebot, App, Bereich, Format}, sprache::{t, tf}, text::{groesse, kuerzen}};
use std::{path::PathBuf, sync::{Arc, atomic::{AtomicBool, Ordering}}};

/// Hauptgruppen im Startmenü, wie sie dort heissen
pub const GRUPPEN: [(&str, &str); 9] = [("Network", "Internet"), ("Office", "Büro"), ("AudioVideo", "Multimedia"), ("Graphics", "Grafik"), ("Game", "Spiele"), ("Utility", "Dienstprogramme"), ("System", "System"), ("Development", "Entwicklung"), ("Education", "Lernen")];

#[derive(Clone, Debug, PartialEq)]
pub enum Was { Einrichten { pfad: PathBuf, abdruck: String, wahl: Wahl, befund: Box<Befund> }, Entfernen(String), Aktualisieren(Vec<String>), Zurueck(String) }
/// Eine gelesene Datei, bevor jemand sie einrichtet
#[derive(Clone, Debug)]
pub struct Fund { pub pfad: PathBuf, pub inhalt: Arc<Inhalt>, /// `None`: Die Herkunft wird noch geprüft
    pub befund: Option<Befund>, pub da: Option<Eintrag>, pub wahl: Wahl }
#[derive(Clone, Debug)]
pub enum Wunsch { Gelesen(Result<Box<Fund>, (kern::datei::Fehler, String)>), Geprueft(String, Befund), Gruppe(&'static str), Schreibtisch(bool), Auto(bool), Ja, Einmal, Oeffnen(String), AutoAn(String, bool), Zurueck(String), Adresse(String), Nennen(String), Genannt(Result<Box<Eintrag>, appimage::Fehler>), Suchen(String), Einrichten(PathBuf) }

static HALT: AtomicBool = AtomicBool::new(false);
pub fn abbrechen() { HALT.store(true, Ordering::Relaxed) }

/// Ein Eintrag als App, damit er überall wie jede andere erscheint
pub fn als_app(e: &Eintrag) -> App {
    let a = Angebot { version: e.version.clone(), belegt: e.groesse, start: e.id.clone(), bild: e.bild.clone(), quelle: e.quelle.as_ref().map(|q| q.ort()).unwrap_or_default(), installiert: Some(e.version.clone()), benutzer: true, ..Angebot::neu(Format::AppImage, &e.id) };
    App { id: e.id.clone(), name: e.name.clone(), kurz: e.kurz.clone(), hersteller: e.hersteller.clone(), lizenz: e.lizenz.clone(), webseite: if e.webseite.is_empty() { e.quelle.as_ref().map(|q| q.seite()).unwrap_or_default() } else { e.webseite.clone() }, bereiche: Bereich::aus(std::iter::once(e.bereich.as_str())), angebote: vec![a], ..Default::default() }
}
/// Bestand und Dateien im Ordner, die noch nicht eingerichtet sind
pub fn bestand(schnell: bool) -> (Vec<Eintrag>, Vec<PathBuf>) { let Some(b) = Buch::hier() else { return Default::default() }; if !schnell && let Err(e) = b.abgleichen() { eprintln!("AppImages: {e}") } (b.lesen(), if schnell { Vec::new() } else { b.lose() }) }
/// An allen Original-Orten nachsehen, mehrere zugleich
pub fn updates(auffrischen: bool) -> Vec<Eintrag> {
    let Some(b) = Buch::hier() else { return Vec::new() };
    if auffrischen { let v: Vec<Eintrag> = b.lesen().into_iter().filter(Eintrag::darf_auto).collect(); for t in v.chunks(6) { std::thread::scope(|s| for e in t { let b = &b; s.spawn(move || if let Err(f) = b.pruefen(&Echt::default(), &e.id) { eprintln!("{}: {f}", e.name) }); }) } }
    b.lesen().into_iter().filter(|e| e.neu.is_some()).collect()
}
fn tun(was: Was, melde: &mut dyn FnMut(f32) -> bool) -> Result<(), appimage::Fehler> {
    let b = Buch::hier().ok_or(appimage::Fehler::Datei)?;
    match was {
        Was::Einrichten { pfad, abdruck, wahl, befund } => b.einrichten(&pfad, &abdruck, &wahl, &befund).map(|_| ()), Was::Entfernen(i) => b.entfernen(&i).map(|_| ()), Was::Zurueck(i) => b.zurueck(&i).map(|_| ()),
        Was::Aktualisieren(v) => { let v = if v.is_empty() { b.lesen().into_iter().filter(|e| e.neu.is_some()).map(|e| e.id).collect() } else { v }; let (n, zahl) = (Echt::default(), v.len() as f32); let mut schlecht = None;
            // Klappt eine nicht, kommen die anderen trotzdem dran
            for (i, id) in v.iter().enumerate() { match b.aktualisieren(&n, id, &mut |a| melde((i as f32 + a) / zahl)) { Ok(_) => {} Err(appimage::Fehler::Abgebrochen) => return Err(appimage::Fehler::Abgebrochen), Err(f) => schlecht = Some(f) } }
            schlecht.map_or(Ok(()), Err) }
    }
}
pub fn ausfuehren(was: Was) -> impl Stream<Item = Lage> {
    iced::stream::channel(32, async move |mut aus: mpsc::Sender<Lage>| {
        HALT.store(false, Ordering::Relaxed); let mut melder = aus.clone();
        let r = tokio::task::spawn_blocking(move || tun(was, &mut |a| { let _ = melder.try_send(Lage::Anteil(Some(a))); !HALT.load(Ordering::Relaxed) })).await.unwrap_or(Err(appimage::Fehler::Datei));
        let _ = aus.send(Lage::Fertig(r.map_err(|f| f.satz().to_string()))).await;
    })
}
/// Grund zum Satz aus `ausfuehren`
pub fn grund(s: &str) -> Grund {
    use appimage::Fehler::*;
    for (f, g) in [(Netz, Grund::KeinNetz), (Platz, Grund::KeinPlatz), (Pruefsumme, Grund::Signatur), (Unterschrift, Grund::Signatur), (AndererBesitzer, Grund::Signatur), (AndereApp, Grund::Signatur), (Datei, Grund::Datei), (Architektur, Grund::Datei), (NichtDa, Grund::Unbekannt), (Abgebrochen, Grund::Abgebrochen)] { if f.satz() == s { return g } }
    Grund::Fehlgeschlagen
}
/// Datei lesen, wenn es ein AppImage ist
pub fn lesen(p: &std::path::Path, name: &str) -> Option<Result<Box<Fund>, (kern::datei::Fehler, String)>> {
    if !appimage::lesen::ist(p) { return None }
    Some(appimage::lesen::lesen(p).map(|i| {
        let da = Buch::hier().and_then(|b| b.bekannt(&i)); let bereich = da.as_ref().map(|e| e.bereich.clone()).unwrap_or_else(|| gruppe(i.starter.as_deref().unwrap_or("")).into());
        Box::new(Fund { pfad: p.into(), inhalt: Arc::new(i), befund: None, da, wahl: Wahl { bereich, schreibtisch: false, auto: true } })
    }).map_err(|f| (if f == appimage::Fehler::Architektur { kern::datei::Fehler::Architektur } else { kern::datei::Fehler::Unbekannt }, name.into())))
}

impl Laden {
    fn fund(&mut self) -> Option<&mut Fund> { match &mut self.dialog { Some(Dialog::AppImage(f)) => Some(f), _ => None } }
    pub fn appimage(&self, id: &str) -> Option<&Eintrag> { self.daten.appimages.iter().find(|e| e.id == id) }
    pub fn bild_auftrag(&self, id: &str, was: Was) -> Auftrag { Auftrag { tun: Tun::AppImage(was), app: Some(id.into()), titel: self.appimage(id).map(|e| e.name.clone()).unwrap_or_else(|| id.into()) } }
    pub fn appimage_wunsch(&mut self, w: Wunsch) -> Task<Message> {
        match w {
            Wunsch::Gelesen(r) => {
                if !matches!(self.dialog, Some(Dialog::DateiLiest)) { return Task::none() }
                match r {
                    Err((fehler, name)) => { self.dialog_auf(Dialog::DateiFehler { fehler, name }); Task::none() }
                    Ok(f) => {
                        self.datei_bild = f.inhalt.bild.as_ref().and_then(|b| crate::bild::aus_datei(&b.daten)); let (p, i) = (f.pfad.clone(), f.inhalt.clone()); let da = f.da.as_ref().is_some_and(|e| e.sha256 == i.sha256); self.dialog_auf(Dialog::AppImage(f)); if self.trocken || da { return Task::none() }
                        // Am Original-Ort nachsehen, ob dort genau diese Datei liegt
                        let s = i.sha256.clone(); Task::perform(async move { tokio::task::spawn_blocking(move || { let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); appimage::finden::suchen(&Echt::default(), &p, &i, &n, std::time::Instant::now() + std::time::Duration::from_secs(12), true) }).await.unwrap_or_default() }, move |b| Message::AppImage(Wunsch::Geprueft(s.clone(), b)))
                    }
                }
            }
            Wunsch::Geprueft(s, b) => { if let Some(f) = self.fund() && f.inhalt.sha256 == s { f.wahl.auto = matches!(b.herkunft, Herkunft::Bestaetigt | Herkunft::Genannt) && !b.nur_name; f.befund = Some(b) } Task::none() }
            Wunsch::Gruppe(g) => { if let Some(f) = self.fund() { f.wahl.bereich = g.into() } Task::none() }
            Wunsch::Schreibtisch(an) => { if let Some(f) = self.fund() { f.wahl.schreibtisch = an } Task::none() }
            Wunsch::Auto(an) => { if let Some(f) = self.fund() { f.wahl.auto = an } Task::none() }
            Wunsch::Ja => {
                let Some(Dialog::AppImage(f)) = self.dialog.take() else { return Task::none() }; self.nur_datei = false; let i = f.inhalt.clone();
                self.danach = Some(f.da.as_ref().map(|e| e.id.clone()).unwrap_or_else(|| i.sha256.clone()));
                self.einreihen(Auftrag { tun: Tun::AppImage(Was::Einrichten { pfad: f.pfad, abdruck: i.sha256.clone(), wahl: f.wahl, befund: Box::new(f.befund.unwrap_or_default()) }), app: Some(f.da.map(|e| e.id).unwrap_or_else(|| i.kennung.clone())), titel: i.name.clone() })
            }
            // Ausführbar machen und starten, sonst bleibt alles, wie es ist
            Wunsch::Einmal => { let Some(Dialog::AppImage(f)) = self.dialog.take() else { return Task::none() }; if self.trocken { return Task::none() } let name = f.inhalt.name.clone(); Task::perform(umgebung::einmal(f.pfad.clone(), name), |s| Message::Geoeffnet(String::new(), s)) }
            Wunsch::Oeffnen(i) => { self.dialog = None; self.verarbeiten(Message::Oeffnen(i)) }
            Wunsch::AutoAn(i, an) => { if !self.trocken && let Some(b) = Buch::hier() && let Err(e) = b.auto(&i, an) { eprintln!("{e}"); self.melden(t("Das hat nicht geklappt").into(), false); return Task::none() } if let Some(e) = Arc::make_mut(&mut self.daten).appimages.iter_mut().find(|e| e.id == i) { e.auto = an; if an { e.nur_name = false } } Task::none() }
            Wunsch::Zurueck(i) => { let a = self.bild_auftrag(&i, Was::Zurueck(i.clone())); self.einreihen(a) }
            Wunsch::Adresse(s) => { self.adresse = s; Task::none() }
            Wunsch::Nennen(i) => { let a = self.adresse.trim().to_string(); if a.is_empty() || self.trocken || self.nennt { return Task::none() } self.nennt = true; Task::perform(async move { tokio::task::spawn_blocking(move || Buch::hier().ok_or(appimage::Fehler::Datei)?.quelle_nennen(&Echt::default(), &i, &a)).await.unwrap_or(Err(appimage::Fehler::Datei)).map(Box::new) }, |r| Message::AppImage(Wunsch::Genannt(r))) }
            Wunsch::Suchen(i) => { if self.trocken || self.nennt { return Task::none() } self.nennt = true; Task::perform(async move { tokio::task::spawn_blocking(move || Buch::hier().ok_or(appimage::Fehler::Datei)?.quelle_suchen(&Echt::default(), &i, true)).await.unwrap_or(Err(appimage::Fehler::Datei)).map(Box::new) }, |r| Message::AppImage(Wunsch::Genannt(r))) }
            Wunsch::Genannt(r) => { self.nennt = false; match r {
                Ok(e) => { self.adresse.clear(); let ort = e.quelle.as_ref().map(|q| q.ort()).unwrap_or_default(); self.melden(if e.nur_name { tf("Gleiche Datei gefunden: {}. Ist das der Hersteller, schalten Sie die Updates ein.", &ort) } else if e.herkunft == Herkunft::Bestaetigt { tf("Herkunft bestätigt: {}. Updates kommen jetzt von selbst.", &ort) } else { tf("Übernommen: {}. Dort liegt eine andere Fassung dieser App, Updates kommen jetzt von dort.", &ort) }, true); self.lesen() }
                Err(f) => { self.melden(t(f.satz()).into(), false); Task::none() } } }
            Wunsch::Einrichten(p) => self.datei_lesen(p.to_string_lossy().into_owned()),
        }
    }

    fn haken<'a>(&self, titel: &'a str, an: bool, m: Option<fn(bool) -> Message>) -> El<'a> {
        let p = self.p; let (akzent, auf, rand, karte, text) = (stil::f(p.akzent), stil::f(p.auf), stil::f(p.rand), stil::f(p.karte), stil::f(if m.is_some() { p.text } else { p.matt }));
        checkbox(an).label(titel).size(20.0).text_size(stil::px(15.0)).spacing(12.0).font(*SCHRIFT).on_toggle_maybe(m).style(move |_, s| { let an = matches!(s, checkbox::Status::Active { is_checked: true } | checkbox::Status::Hovered { is_checked: true } | checkbox::Status::Disabled { is_checked: true }); checkbox::Style { background: if an { akzent } else { karte }.into(), icon_color: auf, border: iced::Border { color: if an { akzent } else { rand }, width: 1.5, radius: 6.0.into() }, text_color: Some(text) } }).into()
    }
    /// Was über die Herkunft bekannt ist, in einem Satz
    fn herkunft_punkt<'a>(&self, b: Option<&Befund>) -> El<'a> {
        let p = self.p; let ort = b.and_then(|b| b.quelle.as_ref()).map(|q| q.ort()).unwrap_or_default();
        match b {
            None => punkt(p, None, t("Die Herkunft wird geprüft …").into(), t("Sui-Software schaut nach, ob genau diese Datei beim Hersteller liegt.").into()),
            Some(b) if b.offen => punkt(p, Some(false), t("Die Herkunft liess sich nicht prüfen").into(), t("Der Server ist gerade nicht erreichbar. Mit Internet geht es sicherer.").into()),
            Some(b) if b.nur_name => punkt(p, None, tf("Gleiche Datei gefunden: {}", &ort), t("Gefunden über den Namen der App. Prüfen Sie, ob das wirklich der Hersteller ist, und schalten Sie Updates erst dann ein.").into()),
            Some(b) => match b.herkunft {
                Herkunft::Bestaetigt => punkt(p, Some(true), tf("Herkunft bestätigt: {}", &ort), t("Genau diese Datei liegt dort, sie wurde unterwegs nicht verändert. Updates kommen vom selben Ort.").into()),
                Herkunft::Genannt => punkt(p, None, tf("Nennt als Herkunft: {}", &ort), t("Diese Fassung liegt dort nicht mehr. Neue Fassungen kommen von diesem Ort und werden geprüft.").into()),
                Herkunft::Abweichend => punkt(p, Some(false), t("Achtung: Diese Datei wurde verändert").into(), tf("Auf {} liegt unter demselben Namen eine andere Datei. Laden Sie sie dort nochmals herunter.", &ort)),
                Herkunft::Unbekannt => punkt(p, Some(false), t("Aus einer Datei, die niemand geprüft hat").into(), t("Woher sie kommt, liess sich nicht feststellen. Installieren Sie sie nur, wenn Sie sie direkt beim Hersteller geholt haben.").into()),
            },
        }
    }
    pub fn appimage_ansicht<'a>(&'a self, fd: &'a Fund) -> El<'a> {
        let p = self.p; let i = &fd.inhalt; let gleich = fd.da.as_ref().is_some_and(|e| e.sha256 == i.sha256); let schlecht = fd.befund.as_ref().is_some_and(|b| b.herkunft == Herkunft::Abweichend);
        let bild: El<'a> = match &self.datei_bild { Some(h) => image(h.clone()).width(64.0).height(64.0).content_fit(iced::ContentFit::Contain).opacity(sichtbar()).into(), None => image(crate::bild::eigenes("appimage", 64)).width(64.0).height(64.0).opacity(sichtbar()).into() };
        let titel = if gleich { tf("{} ist schon installiert", &i.name) } else if fd.da.is_some() { tf("{} ersetzen?", &i.name) } else { tf("{} installieren?", &i.name) };
        let mut kopf = column![txt(titel, 22.0, p.text, *FETT)].spacing(5).width(Fill); if !i.kurz.is_empty() { kopf = kopf.push(txt(kuerzen(&i.kurz, 110), 15.0, p.matt, *SCHRIFT)) } kopf = kopf.push(container(schild(p, Format::AppImage, &i.version, 13.0)).padding(Padding::ZERO.top(3.0)));
        let mut v: Vec<El<'a>> = Vec::new();
        if !gleich {
            v.push(self.herkunft_punkt(fd.befund.as_ref())); if !schlecht { v.push(punkt(p, None, t("Zieht in den Ordner „AppImages“ um").into(), t("Er liegt in Ihrem persönlichen Ordner. Das Programm läuft mit Ihren Rechten, ohne Abschottung.").into())) }
            let mut reihe = iced::widget::Row::new().spacing(8); for (g, n) in GRUPPEN { let an = fd.wahl.bereich == g; reihe = reihe.push(button(container(einzeilig(t(n), 14.0, if an { p.auf } else { p.text }, if an { *FETT } else { *SCHRIFT })).center_y(Fill)).height(32.0).padding([0.0, 12.0]).style(if an { stil::haupt(p) } else { stil::neben(p) }).on_press(Message::AppImage(Wunsch::Gruppe(g)))) }
            v.push(column![txt(t("Im Startmenü unter"), 14.0, p.matt, *MITTEL), reihe.wrap().vertical_spacing(8)].spacing(8).into());
            let sicher = fd.befund.as_ref().is_some_and(|b| b.quelle.is_some() && matches!(b.herkunft, Herkunft::Bestaetigt | Herkunft::Genannt));
            v.push(column![self.haken(t("Auch auf den Desktop legen"), fd.wahl.schreibtisch, Some(|a| Message::AppImage(Wunsch::Schreibtisch(a)))), self.haken(t("Updates von selbst einspielen"), fd.wahl.auto && sicher, sicher.then_some(|a| Message::AppImage(Wunsch::Auto(a))))].spacing(10).into());
        }
        let mut unten = column![txt(tf("Belegt: {}", &groesse(i.groesse)), 14.0, p.text, *MITTEL)].spacing(3); if !i.hersteller.is_empty() { unten = unten.push(txt(tf("Hersteller laut Datei: {}", &i.hersteller), 13.0, p.matt, *SCHRIFT)) }
        if let Some(n) = fd.pfad.file_name() { unten = unten.push(txt(tf("Datei: {}", &kuerzen(&kern::text::zeile(&n.to_string_lossy(), 200), 60)), 13.0, p.matt, *SCHRIFT)) } v.push(unten.into());
        let k: Vec<El<'a>> = if gleich { vec![knopf(t("Schliessen"), stil::neben(p), Some(Message::DialogZu)), knopf(t("Öffnen"), stil::haupt(p), fd.da.as_ref().map(|e| Message::AppImage(Wunsch::Oeffnen(e.id.clone()))))] }
            else if schlecht { vec![knopf(t("Trotzdem installieren"), stil::neben(p), Some(Message::AppImage(Wunsch::Ja))), knopf(t("Abbrechen"), stil::haupt(p), Some(Message::DialogZu))] }
            else { vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu)), knopf(t("Nur einmal starten"), stil::neben(p), Some(Message::AppImage(Wunsch::Einmal))), knopf(t(if fd.da.is_some() { "Ersetzen" } else { "Installieren" }), stil::haupt(p), fd.befund.is_some().then_some(Message::AppImage(Wunsch::Ja)))] };
        container(column![row![bild, kopf].spacing(20).align_y(Alignment::Center), column(v).spacing(18), row![space::horizontal(), row(k).spacing(12)]].spacing(22)).width(620.0).padding(26).style(stil::schwebend(p)).into()
    }

    /// Kopf der Karte „Sicherheit“ auf der Seite einer App aus einem AppImage
    pub fn appimage_sicher<'a>(&self, id: &str) -> El<'a> { let b = self.appimage(id).map(|e| Befund { herkunft: e.herkunft, quelle: e.quelle.clone(), nur_name: e.nur_name, ..Default::default() }).unwrap_or_default(); self.herkunft_punkt(Some(&b)) }
    /// Karte „Updates“ auf der Seite der App
    pub fn appimage_karte<'a>(&'a self, id: &'a str) -> Option<El<'a>> {
        let p = self.p; let e = self.appimage(id)?; let mut c = column![txt(t("Updates"), 18.0, p.text, *FETT)].spacing(14);
        if let Some(q) = e.quelle.as_ref().filter(|_| e.hat_ort()) {
            let lage = match (&e.problem, &e.neu) { _ if e.nur_name => self.appimage_sicher(id), (Some(s), _) => punkt(p, Some(false), t("Das letzte Update ging nicht").into(), appimage_satz(s)), (_, Some(n)) => punkt(p, None, tf("Version {} ist da", &n.version), t("Sie finden sie auf der Seite „Updates“.").into()), _ if !e.ohne.is_empty() => punkt(p, None, tf("Version {} gibt es nicht als AppImage", &e.ohne), tf("Ihre Fassung ist die neuste AppImage und läuft weiter. Was der Hersteller sonst anbietet, steht auf {}.", &q.ort())), _ if e.geprueft > 0 => punkt(p, Some(true), t("Aktuell").into(), { let z = crate::seiten::zeitpunkt(Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(e.geprueft))); let mut c = z.chars(); c.next().map(|a| a.to_uppercase().chain(c).collect()).unwrap_or_default() }), _ => punkt(p, None, t("Wird bald zum ersten Mal geprüft").into(), String::new()) };
            c = c.push(lage).push(row![column![txt(t("Von selbst aktuell halten"), 15.0, p.text, *MITTEL), txt(tf("Einmal täglich direkt von {}", &q.ort()), 13.0, p.matt, *SCHRIFT)].spacing(2).width(Fill), self.schalter_mit(e.auto, move |an| Message::AppImage(Wunsch::AutoAn(id.into(), an)))].spacing(14).align_y(Alignment::Center));
        } else {
            c = c.push(txt(t("Für diese App ist kein Original-Ort bekannt, darum gibt es keine Updates. Sui-Software kann ihn suchen. Oder Sie geben eine Adresse ein: die Projektseite, die Download-Seite des Herstellers oder den Link zur Datei."), 14.0, p.matt, *SCHRIFT));
            let feld = text_input(t("Adresse, zum Beispiel github.com/…"), &self.adresse).on_input(|s| Message::AppImage(Wunsch::Adresse(s))).on_submit(Message::AppImage(Wunsch::Nennen(id.into()))).size(stil::px(15.0)).padding([10.0, 0.0]).style(stil::eingabe(p)).width(Fill);
            c = c.push(row![container(feld).padding([0.0, 14.0]).width(Fill).style(stil::flaeche(p.grund, 9.0)), if self.nennt || !self.adresse.trim().is_empty() { knopf(t(if self.nennt { "Prüft …" } else { "Prüfen" }), stil::neben(p), (!self.nennt).then(|| Message::AppImage(Wunsch::Nennen(id.into())))) } else { knopf(t("Automatisch suchen"), stil::neben(p), Some(Message::AppImage(Wunsch::Suchen(id.into())))) }].spacing(12).align_y(Alignment::Center));
        }
        if let Some(v) = &e.vorher { c = c.push(button(row![zeichnung(zeichen::ZURUECK, p.akzent, 17, 2.2), txt(if v.version.is_empty() { t("Zur vorherigen Fassung zurück").to_string() } else { tf("Zurück zu Version {}", &v.version) }, 15.0, p.akzent, *FETT)].spacing(9).align_y(Alignment::Center)).padding(0).style(stil::unsichtbar()).on_press_maybe(self.laeuft.is_none().then(|| Message::AppImage(Wunsch::Zurueck(id.into()))))) }
        Some(container(c).padding(24).width(Fill).style(stil::karte(p)).into())
    }
    /// Im Ordner „AppImages“, aber nicht im Startmenü
    pub fn appimage_lose<'a>(&'a self) -> Option<El<'a>> {
        let p = self.p; if self.daten.lose.is_empty() { return None }
        let v = self.daten.lose.iter().map(|d| container(row![image(crate::bild::eigenes("appimage", 40)).width(40.0).height(40.0).opacity(sichtbar()), container(einzeilig(kuerzen(&d.file_name().map(|n| kern::text::zeile(&n.to_string_lossy(), 90)).unwrap_or_default(), 50), 15.0, p.text, *FETT)).width(Fill).clip(true), crate::ansicht::klein(t("Einrichten"), stil::neben(p), Message::AppImage(Wunsch::Einrichten(d.clone())))].spacing(18).align_y(Alignment::Center)).padding([12.0, 20.0]).into()).collect();
        Some(column![txt(t("Im Ordner „AppImages“, noch nicht eingerichtet"), 16.0, p.text, *FETT), crate::ansicht::block(p, v)].spacing(10).into())
    }
}
/// Gemerkte Sätze in der heutigen Sprache
fn appimage_satz(s: &str) -> String { use appimage::Fehler::*; [Netz, NichtDa, AndererBesitzer, Pruefsumme, AndereApp, Unterschrift, Aelter, Platz, Datei, Architektur, Adresse, KeinAppImage, Veraendert].into_iter().find(|f| f.satz() == s).map(|f| t(f.satz()).to_string()).unwrap_or_else(|| s.into()) }
