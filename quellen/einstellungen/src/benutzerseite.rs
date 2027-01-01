// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Benutzer“: eigenes Konto, weitere Konten, Bilder und Kamera, dazu alle Dialoge davon
use crate::{app::*, benutzer::{Auftrag, Ergebnis as Danach, Laufwerk, Nein, vorschlag}, daten::*, gesicht::{self, Gesicht, Quelle}, halt::{Aussehen, Halt}, kamera, stil::{self, halbfett, mittel}, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::{Alignment::Center, Color, Fill, Subscription, Task, widget::{Column, Row, column, container, image, mouse_area, operation, row, scrollable, space, text, text_input}, widget::image::Handle};
use protokoll::{pruefe_anzeigename, pruefe_benutzer, pruefe_laufwerkpasswort, pruefe_passwort};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art { Neu, Bild, Name, Passwort, Laufwerk, Weg }
/// Was ein Dialog gerade zeigt; nur beim Anlegen und beim Bild gibt es mehrere
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blatt { Angaben, Laufwerk, Bilder, Ausschnitt, Kamera }
/// Womit der neue Benutzer das Laufwerk öffnet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wie { Gleich, Eigenes, Spaeter }
#[derive(Clone, Debug)]
pub struct Formular {
    pub art: Art, pub blatt: Blatt, pub konto: String, pub name: String, /// Benutzername von Hand geändert: Er folgt dem Namen nicht mehr
    selbst: bool, worte: [Geheim; 5], verwalter: bool, loeschen: bool, wie: Wie,
    bild: Option<Gesicht>, rund: Option<Handle>, vorlage: Option<usize>, ohne: bool, quelle: Option<Quelle>, probe: Option<Handle>, zieht: Option<iced::Point>, aus_kamera: bool, live: Option<Live>, kamera: usize,
    pub laeuft: bool, fehler: Option<&'static str>,
}
#[derive(Clone)] struct Live { ganz: Arc<::image::RgbImage>, spiegel: Handle }
impl std::fmt::Debug for Live { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.debug_struct("live").finish() } }
// Stellen in `worte`
const NEU: usize = 0; const NOCH: usize = 1; const HEUTE: usize = 2; const EIGENES: usize = 3; const EIGENES_NOCH: usize = 4;
impl Formular {
    pub fn neu(art: Art, konto: &str, name: &str) -> Self { Self { art, blatt: if art == Art::Bild { Blatt::Bilder } else { Blatt::Angaben }, konto: konto.into(), name: name.into(), selbst: false, worte: Default::default(), verwalter: false, loeschen: false, wie: Wie::Gleich, bild: None, rund: None, vorlage: None, ohne: false, quelle: None, probe: None, zieht: None, aus_kamera: false, live: None, kamera: 0, laeuft: false, fehler: None } }
    pub fn breit(&self) -> bool { self.art == Art::Neu || self.art == Art::Bild }
    /// Höhe des Dialogs samt Rand, grosszügig geschätzt; das Raster der Bilder rollt für sich
    pub fn hoch(&self, breite: f32) -> f32 { match (self.art, self.blatt) { (_, Blatt::Bilder) => 0.0, (_, Blatt::Ausschnitt | Blatt::Kamera) => 560.0, (Art::Neu, Blatt::Angaben) => if breite < 720.0 { 820.0 } else { 500.0 }, (Art::Neu, _) => if self.wie == Wie::Eigenes { 640.0 } else { 560.0 }, _ => 470.0 } }
    fn geheim(&self, i: usize) -> protokoll::Geheim { protokoll::Geheim::neu(self.worte[i].0.as_str()) }
    fn quelle(&mut self, q: Quelle, aus_kamera: bool) { (self.probe, self.quelle, self.aus_kamera, self.blatt, self.fehler, self.live) = (Some(q.probe(PROBE)), Some(q), aus_kamera, Blatt::Ausschnitt, None, None) }
    fn passwort_gut(&self, a: usize, b: usize) -> Result<(), &'static str> {
        let (p, q) = (&self.worte[a].0, &self.worte[b].0); if p.chars().count() < 8 { return Err("Das Passwort braucht mindestens 8 Zeichen") } if pruefe_passwort(p).is_err() { return Err("Dieses Passwort geht so nicht") } if p != q { return Err("Die beiden Passwörter sind nicht gleich") } Ok(())
    }
    fn laufwerk(&self) -> Result<Option<Laufwerk>, &'static str> {
        let neu = match self.wie { Wie::Spaeter => return Ok(None), Wie::Gleich => NEU, Wie::Eigenes => { self.passwort_gut(EIGENES, EIGENES_NOCH)?; EIGENES } };
        if pruefe_laufwerkpasswort(&self.worte[neu].0).is_err() { return Err("Umlaute und Akzente gehen beim Einschalten nicht. Bitte ein eigenes Laufwerkspasswort ohne sie wählen") } if self.worte[HEUTE].0.is_empty() { return Err("Bitte das heutige Laufwerkspasswort eingeben") }
        Ok(Some(Laufwerk { heute: self.geheim(HEUTE), neu: self.geheim(neu) }))
    }
}
#[derive(Clone, Debug)]
pub enum Bm { Aufklappen(String), Blatt(Blatt), Vorlagen(Vec<(PathBuf, Handle)>), Vorlage(usize), OhneBild, Datei, Quelle(Quelle), Schlecht(&'static str), Druecken(bool), Ziehen(iced::Point), Uebernehmen, Kamera(kamera::Meldung), Ausloesen, AndereKamera, Verwalter, Wie(Wie), Loeschen(bool) }
/// Kante der grossen Bilder in Punkten des Fensters und der Vorschau
const GROSS: f32 = 260.0; const PROBE: u32 = 520;
fn m(b: Bm) -> Message { Message::Benutzer(b) }
fn auf(f: Formular) -> Message { Message::Oeffnen(Dialog::Benutzer(Box::new(f))) }
/// Farben für den Kreis mit dem Anfangsbuchstaben: hell genug für jede Seite, dunkel genug für weisse Schrift
/// Rundes Bild oder der Anfangsbuchstabe
pub fn kopf<'a>(b: &Bau, bild: Option<&Handle>, name: &str, konto: &str, px: f32) -> El<'a> {
    if let Some(h) = bild { return image(h.clone()).width(px).height(px).opacity(b.f.da).into() }
    if name.trim().is_empty() && konto.is_empty() { let f = b.f; return container(zeichen::linie(zeichen::PERSON, px * 0.5, f.matt)).center(px).style(move |_| stil::voll(f.sanft, px / 2.0)).into() }
    let c: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default(); let (f, auf, da) = (b.f.akzent, b.f.auf, b.f.da);
    container(text(c).size(stil::px(px * 0.42)).font(halbfett()).color(Color { a: da, ..auf })).center(px).style(move |_| stil::voll(Color { a: da, ..f }, px / 2.0)).into()
}

impl App {
    /// Rundes Bild zu einem Konto, sobald es gelesen ist
    pub(crate) fn gesicht(&self, bild: &Option<String>) -> Option<&Handle> { bild.as_ref().and_then(|k| self.bilder.get(k)).and_then(Option::as_ref) }
    pub(crate) fn benutzer<'a>(&'a self, b: Bau, x: &'a Benutzerseite) -> Vec<El<'a>> {
        let verschluesselt = x.verschluesselt == Some(true); let art = |p: &Person| if p.verwalter { format!("{} · {}", p.konto, t("Verwalter")) } else { p.konto.clone() }; let mut aus = vec![];
        if let Some(p) = x.leute.iter().find(|p| p.ich) {
            let bild = Halt::neu(kopf(&b, self.gesicht(&p.bild), &p.name, &p.konto, 72.0), move |z| Aussehen { grund: Color::TRANSPARENT, linie: if z.drueber { b.f.akzent } else { Color::TRANSPARENT }, text: b.f.text, radius: 40.0 }, b.f.akzent).fokus(b.an).druck(auf(Formular::neu(Art::Bild, &p.konto, &p.name))).rand(3);
            let oben = row![bild, column![b.txt(p.name.as_str(), 19.0).font(halbfett()), b.matt(art(p), 13.5)].spacing(3).width(Fill), b.knopf("Bild ändern", auf(Formular::neu(Art::Bild, &p.konto, &p.name)))].spacing(16).align_y(Center);
            let mut z: Vec<El> = vec![container(oben).padding([16, 20]).width(Fill).into(), b.zeile("Name", t("So steht er im Startmenü und bei der Anmeldung"), b.knopf("Ändern", auf(Formular::neu(Art::Name, &p.konto, &p.name)))), b.zeile("Passwort", t("Für Anmeldung, Sperrbildschirm und Änderungen am System"), b.knopf("Passwort ändern", Message::Oeffnen(Dialog::Passwort { alt: Geheim::default(), neu: Geheim::default(), noch: Geheim::default(), laeuft: false, fehler: None })))];
            // Wer kein eigenes hat, benutzt das aus der Installation; daran rührt diese Seite nie
            if verschluesselt && p.laufwerk { z.push(b.zeile("Laufwerkspasswort", t("Ihr eigenes, für die erste Frage beim Einschalten"), b.knopf("Ändern", auf(Formular::neu(Art::Laufwerk, &p.konto, &p.name))))) } aus.push(b.karte(z));
        }
        let mut z: Vec<El> = vec![];
        for p in x.leute.iter().filter(|p| !p.ich) {
            let offen = self.person_offen.as_ref() == Some(&p.konto); let knopf = b.knopf_mit("Verwalten", if offen { zeichen::OBEN } else { zeichen::UNTEN }, m(Bm::Aufklappen(p.konto.clone())));
            z.push(container(row![kopf(&b, self.gesicht(&p.bild), &p.name, &p.konto, 42.0), column![b.txt(p.name.as_str(), 15.0).font(mittel()), b.matt(art(p), 13.0)].spacing(2).width(Fill), knopf].spacing(14).align_y(Center)).padding([10, 20]).width(Fill).into());
            if !offen { continue } let mut u: Vec<El> = vec![]; let form = |a: Art| auf(Formular::neu(a, &p.konto, &p.name));
            u.push(b.zeile_mit(None, t("Verwalter"), t("Darf Programme installieren und Einstellungen für alle ändern"), b.schalter(p.verwalter, Message::Tat(Tat::Benutzer(Auftrag::Verwalter { konto: p.konto.clone(), an: !p.verwalter }, None))), None));
            u.push(b.zeile_mit(None, t("Name"), t("So steht er im Startmenü und bei der Anmeldung"), b.knopf("Ändern", form(Art::Name)), None)); u.push(b.zeile_mit(None, t("Passwort"), t("Wenn es vergessen wurde"), b.knopf("Zurücksetzen", form(Art::Passwort)), None));
            if verschluesselt { u.push(b.zeile_mit(None, t("Laufwerkspasswort"), t(if p.laufwerk { "Hat ein eigenes für die erste Frage beim Einschalten" } else { "Hat noch keines und kann den PC nicht selbst einschalten" }), b.knopf(if p.laufwerk { "Ändern" } else { "Festlegen" }, form(Art::Laufwerk)), None)) }
            u.push(b.zeile_mit(None, t("Benutzer entfernen"), t("Die Dateien bleiben auf Wunsch erhalten"), b.gefahr("Entfernen", form(Art::Weg)), None));
            z.push(b.eingerueckt(u));
        }
        let mut neu = Formular::neu(Art::Neu, "", ""); if !verschluesselt { neu.wie = Wie::Spaeter }
        z.push(b.zeile("Benutzer hinzufügen", t("Jeder hat eigene Dateien, Einstellungen und ein eigenes Passwort"), b.haupt("Hinzufügen", Some(auf(neu))))); aus.push(column![b.ueberschrift("Weitere Benutzer"), b.karte(z)].spacing(8).into());
        let name = |k: &str| x.leute.iter().find(|p| p.konto == k).map_or(k.to_string(), |p| p.name.clone());
        aus.push(b.karte(vec![if x.finger { b.zeile("Beim Start automatisch anmelden", t("Geht nicht zusammen mit dem Fingerabdruck: Er meldet Sie selbst an"), b.stand(false, t("Nicht möglich"))) } else { b.zeile("Beim Start automatisch anmelden", t(match (&x.auto, verschluesselt) { (None, _) if x.leute.len() > 1 => "Aus: Beim Start wählt jeder sein Konto", (None, _) => "Aus: Beim Start wird nach dem Passwort gefragt", (_, true) => "Nur das Laufwerkspasswort wird noch gefragt", _ => "Wer den PC einschaltet, ist ohne Passwort angemeldet" }), b.wahl(Feld::Auto, x.auto.as_deref().map_or(t("Aus").to_string(), name))) }])); aus
    }

    // ------------------------------------------------------------------ Ablauf der Dialoge
    fn formular(&mut self) -> Option<&mut Formular> { match &mut self.dialog { Some(Dialog::Benutzer(f)) => Some(f), _ => None } }
    /// Die Kamera läuft genau so lange, wie das Blatt mit dem Livebild offen ist
    pub(crate) fn kameralauf(&self) -> Option<Subscription<Message>> {
        let Some(Dialog::Benutzer(f)) = &self.dialog else { return None }; if self.trocken || f.blatt != Blatt::Kamera || f.fehler.is_some() { return None }
        let k = self.d.benutzer.as_ref()?.kameras.get(f.kamera)?; Some(Subscription::run_with(k.0.clone(), kamera::live).map(|x| m(Bm::Kamera(x))))
    }
    pub(crate) fn benutzer_eingabe(&mut self, i: usize, s: String) {
        let vergeben: Vec<String> = self.d.benutzer.iter().flat_map(|x| x.leute.iter().map(|p| p.konto.clone())).collect(); let Some(f) = self.formular().filter(|f| !f.laeuft) else { return }; f.fehler = None;
        match i {
            0 => { f.name = s.chars().take(64).collect(); if f.art == Art::Neu && !f.selbst { f.konto = vorschlag(&f.name, &vergeben.iter().map(String::as_str).collect::<Vec<_>>()) } }
            1 => { f.konto = s.trim().chars().take(32).collect(); f.selbst = !f.konto.is_empty() } _ => if let Some(w) = f.worte.get_mut(i - 2) { *w = Geheim(s) }
        }
    }
    pub(crate) fn benutzer_zoom(&mut self, v: f32) { if let Some(f) = self.formular() && let Some(q) = &mut f.quelle { q.zoomen(v); f.probe = Some(q.probe(PROBE)) } }
    pub(crate) fn benutzer_tut(&mut self, b: Bm) -> Task<Message> {
        match b {
            Bm::Aufklappen(k) => { self.person_offen = if self.person_offen.as_ref() == Some(&k) { None } else { Some(k) }; return Task::none() } Bm::Vorlagen(v) => { self.gesichter = v; return Task::none() }
            Bm::Datei => { if self.trocken { return Task::none() } return Task::perform(crate::dienste::benutzer::datei(), |r| match r { Ok(Some(q)) => m(Bm::Quelle(q)), Ok(None) => Message::Nichts, Err(e) => { eprintln!("Bild: {e}"); m(Bm::Schlecht("Dieses Bild lässt sich nicht öffnen")) } }) }
            _ => {}
        }
        let vorlage = if let Bm::Vorlage(i) = b { self.gesichter.get(i).and_then(|g| Some((gesicht::vorlage(&g.0)?, g.1.clone()))) } else { None }; let anzahl = self.d.benutzer.as_ref().map_or(0, |x| x.kameras.len()); let Some(f) = self.formular().filter(|f| !f.laeuft) else { return Task::none() };
        match b {
            Bm::Blatt(s) => { (f.blatt, f.fehler, f.live) = (s, None, None); if s == Blatt::Angaben { return operation::focus(EINGABE) } }
            Bm::Vorlage(i) => match vorlage { Some((g, h)) => (f.bild, f.rund, f.vorlage, f.ohne, f.fehler) = (Some(g), Some(h), Some(i), false, None), None => f.fehler = Some("Dieses Bild lässt sich nicht öffnen") },
            Bm::OhneBild => (f.bild, f.rund, f.vorlage, f.ohne, f.fehler) = (None, None, None, true, None),
            Bm::Quelle(q) => f.quelle(q, false), Bm::Schlecht(e) => f.fehler = Some(e),
            Bm::Druecken(an) => f.zieht = an.then_some(iced::Point::new(-1.0, -1.0)),
            // Der erste Punkt nach dem Drücken ist nur der Anfang
            Bm::Ziehen(p) => if let Some(alt) = f.zieht { if alt.x >= 0.0 && let Some(q) = &mut f.quelle { q.schieben((p.x - alt.x) / GROSS, (p.y - alt.y) / GROSS); f.probe = Some(q.probe(PROBE)) } f.zieht = Some(p) },
            Bm::Kamera(kamera::Meldung::Bild { ganz, spiegel }) => if f.blatt == Blatt::Kamera { f.live = Some(Live { ganz, spiegel }) }, Bm::Kamera(kamera::Meldung::Fehler(e)) => if f.blatt == Blatt::Kamera { (f.live, f.fehler) = (None, Some(e)) },
            Bm::Ausloesen => if let Some(q) = f.live.take().and_then(|l| Quelle::neu(l.ganz)) { f.quelle(q, true) }, Bm::AndereKamera => (f.kamera, f.live, f.fehler) = ((f.kamera + 1) % anzahl.max(1), None, None),
            Bm::Verwalter => f.verwalter = !f.verwalter, Bm::Wie(w) => (f.wie, f.fehler) = (w, None), Bm::Loeschen(an) => f.loeschen = an,
            Bm::Uebernehmen => return self.benutzer_ok(), Bm::Aufklappen(_) | Bm::Vorlagen(_) | Bm::Datei => {}
        }
        Task::none()
    }
    /// Enter oder der blaue Knopf
    pub(crate) fn benutzer_ok(&mut self) -> Task<Message> {
        let leute: Vec<String> = self.d.benutzer.iter().flat_map(|x| x.leute.iter().map(|p| p.konto.clone())).collect(); let verschluesselt = self.d.benutzer.as_ref().is_some_and(|x| x.verschluesselt == Some(true)); let Some(f) = self.formular().filter(|f| !f.laeuft) else { return Task::none() }; f.fehler = None;
        if f.blatt == Blatt::Kamera { return self.benutzer_tut(Bm::Ausloesen) }
        if f.blatt == Blatt::Ausschnitt { let Some(q) = f.quelle.take() else { return Task::none() }; let g = q.fertig(); (f.rund, f.bild, f.vorlage, f.ohne) = (g.rund(PROBE), Some(g), None, false); if f.art != Art::Bild { f.blatt = Blatt::Angaben; return Task::none() } }
        if f.art == Art::Bild { if f.bild.is_none() && !f.ohne { return Task::none() } f.laeuft = true; let b = f.bild.clone(); return self.tat_los(Tat::EigenesBild(b)) }
        if f.blatt == Blatt::Bilder { f.blatt = Blatt::Angaben; return operation::focus(EINGABE) }
        let r: Result<Auftrag, &'static str> = (|| Ok(match f.art {
            Art::Neu => {
                if pruefe_anzeigename(&f.name).is_err() { return Err(if f.name.trim().is_empty() { "Bitte einen Namen eingeben" } else { "Im Namen geht kein Doppelpunkt, Komma, Gleichheitszeichen oder Anführungszeichen" }) }
                match pruefe_benutzer(&f.konto) { _ if leute.contains(&f.konto) => return Err(Nein::Vergeben.text()), Ok(()) => {} Err(protokoll::Mangel::Vergeben) => return Err("Diesen Benutzernamen braucht das System selbst"), Err(_) => return Err("Benutzername: nur kleine Buchstaben a bis z, Ziffern und Bindestrich") } f.passwort_gut(NEU, NOCH)?;
                if verschluesselt && f.blatt == Blatt::Angaben { if pruefe_laufwerkpasswort(&f.worte[NEU].0).is_err() && f.wie == Wie::Gleich { f.wie = Wie::Eigenes } f.blatt = Blatt::Laufwerk; return Err("") }
                Auftrag::Neu { konto: f.konto.clone(), name: f.name.trim().into(), passwort: f.geheim(NEU), verwalter: f.verwalter, bild: f.bild.is_some(), laufwerk: f.laufwerk()? } }
            Art::Name => { if pruefe_anzeigename(&f.name).is_err() { return Err(if f.name.trim().is_empty() { "Bitte einen Namen eingeben" } else { "Im Namen geht kein Doppelpunkt, Komma, Gleichheitszeichen oder Anführungszeichen" }) } Auftrag::Name { konto: f.konto.clone(), name: f.name.trim().into() } }
            Art::Passwort => { f.passwort_gut(NEU, NOCH)?; Auftrag::Passwort { konto: f.konto.clone(), passwort: f.geheim(NEU) } }
            Art::Laufwerk => { f.wie = Wie::Eigenes; Auftrag::Laufwerk { konto: f.konto.clone(), laufwerk: f.laufwerk()?.ok_or("")? } }
            Art::Weg | Art::Bild => Auftrag::Weg { konto: f.konto.clone(), loeschen: f.loeschen },
        }))();
        match r { Ok(a) => { f.laeuft = true; let b = if f.art == Art::Neu { f.bild.clone() } else { None }; self.tat_los(Tat::Benutzer(a, b)) } Err("") => operation::focus(EINGABE), Err(e) => { f.fehler = Some(e); Task::none() } }
    }
    /// Wartet gerade eine andere Passwortfrage, geht dieser Auftrag nicht los; der Dialog bleibt bedienbar. Das eigene Bild braucht keine und läuft trotzdem
    fn tat_los(&mut self, t: Tat) -> Task<Message> { let los = self.nimmt(&t); let r = self.tat(t); if !los && let Some(f) = self.formular() { f.laeuft = false } r }
    /// Ergebnis eines Auftrags. `true`: Der Dialog hat es gezeigt
    pub(crate) fn benutzer_getan(&mut self, fehler: Option<&'static str>) -> bool {
        let Some(f) = self.formular().filter(|f| f.laeuft) else { return false }; f.laeuft = false; let Some(e) = fehler else { self.dialog = None; return false };
        // Das Konto ist weg oder das neue Laufwerkspasswort gilt, nur der alte Platz auf dem Laufwerk blieb
        if [Nein::LaufwerkBleibt.text(), Nein::AltesBleibt.text()].contains(&e) { self.dialog = None; return false } if f.blatt == Blatt::Laufwerk && [Nein::Vergeben.text(), Nein::OrdnerDa.text()].contains(&e) { f.blatt = Blatt::Angaben } f.fehler = Some(e); true
    }

    // ------------------------------------------------------------------ Dialoge zeichnen
    pub(crate) fn benutzerdialog<'a>(&'a self, d: &'a Formular, b: Bau) -> (String, El<'a>, Vec<El<'a>>) {
        let f = b.f; let zu = || b.knopf("Abbrechen", Message::DialogZu); let weiter = |s: &'static str| b.haupt(if d.laeuft { "Einen Augenblick …" } else { s }, (!d.laeuft).then_some(Message::DialogOk));
        let feld = |i: usize, name: &'static str, w: &'a str, erst: bool| -> El<'a> { let e = text_input("", w).on_input(move |s| Message::Eingabe(i, Geheim(s))).on_submit(Message::DialogOk).secure(i > 1).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); column![b.matt(t(name), 13.0), if erst { e.id(EINGABE) } else { e }].spacing(5).width(Fill).into() };
        let wort = |i: usize, name: &'static str, erst: bool| feld(i + 2, name, &d.worte[i].0, erst); let klein = |s: String| -> El<'a> { b.matt(s, 13.0).into() }; let wer = if d.name.trim().is_empty() { d.konto.as_str() } else { d.name.trim() };
        let mit_fehler = |s: Column<'a, Message>| -> El<'a> { match d.fehler { Some(e) => s.push(text(t(e)).size(stil::px(14.0)).color(f.gefahr)).into(), None => s.into() } };
        // Eine von mehreren Möglichkeiten, ganze Zeile zum Anklicken
        let wahl = |an: bool, titel: &'static str, unter: String, msg: Bm| -> El<'a> {
            let punkt = container(container(space().width(8).height(8)).style(move |_| stil::voll(if an { f.auf } else { Color::TRANSPARENT }, 4.0))).center(20).style(move |_| container::Style { background: Some(if an { f.akzent } else { f.feld }.into()), border: iced::Border { color: if an { f.akzent } else { stil::misch(f.linie, f.matt, 0.5) }, width: 1.5, radius: 10.0.into() }, ..Default::default() });
            Halt::neu(row![punkt, column![b.txt(t(titel), 15.0).font(mittel()), b.matt(unter, 13.0)].spacing(2).width(Fill)].spacing(12).align_y(Center), move |z| Aussehen { grund: if an { stil::deck(f.sanft, 0.7) } else if z.drueber { stil::deck(f.sanft, 0.4) } else { Color::TRANSPARENT }, linie: if an { f.akzent } else { f.linie }, text: f.text, radius: 11.0 }, f.akzent).fokus(b.an).druck(m(msg)).breite(Fill).rand([10, 14]).into()
        };
        match (d.art, d.blatt) {
            (_, Blatt::Bilder) => self.bilderblatt(d, b), (_, Blatt::Ausschnitt) => {
                let bild: El = match &d.probe { Some(h) => mouse_area(image(h.clone()).width(GROSS).height(GROSS)).on_press(m(Bm::Druecken(true))).on_release(m(Bm::Druecken(false))).on_exit(m(Bm::Druecken(false))).on_move(|p| m(Bm::Ziehen(p))).interaction(iced::mouse::Interaction::Grab).into(), None => space().width(GROSS).height(GROSS).into() };
                let z = d.quelle.as_ref().map_or(1.0, |q| q.zoom); let s = column![bild, b.matt(t("Mit der Maus verschieben, bis es passt"), 13.0), row![b.txt(t("Grösse"), 14.5), b.regler(Regler::Bildgroesse, Quelle::ZOOM.0..=Quelle::ZOOM.1, 0.05, z, App::prozent(z))].spacing(14).align_y(Center)].spacing(14).align_x(Center).width(Fill);
                (t("Ausschnitt wählen").into(), mit_fehler(s), vec![if d.aus_kamera { b.knopf("Noch einmal", m(Bm::Blatt(Blatt::Kamera))) } else { b.knopf("Zurück", m(Bm::Blatt(Blatt::Bilder))) }, weiter("Übernehmen")]) }
            (_, Blatt::Kamera) => {
                let kameras = self.d.benutzer.as_ref().map(|x| x.kameras.as_slice()).unwrap_or_default(); let bild: El = match &d.live { Some(l) => image(l.spiegel.clone()).width(GROSS).height(GROSS).into(), None => container(zeichen::linie(zeichen::KAMERA, 56.0, f.matt)).center(GROSS).style(move |_| stil::voll(f.sanft, GROSS / 2.0)).into() };
                let s = column![bild, b.matt(t("Die Kamera ist nur an, solange Sie sich hier sehen. Gespeichert wird nur, was Sie übernehmen."), 13.0)].spacing(14).align_x(Center).width(Fill); let mut k = vec![b.knopf("Zurück", m(Bm::Blatt(Blatt::Bilder)))];
                if kameras.len() > 1 { k.push(b.knopf("Andere Kamera", m(Bm::AndereKamera))) } if d.fehler.is_some() { k.push(b.haupt("Noch einmal versuchen", Some(m(Bm::Blatt(Blatt::Kamera))))) } else { k.push(b.haupt("Aufnehmen", d.live.is_some().then_some(m(Bm::Ausloesen)))) } (t("Foto aufnehmen").into(), mit_fehler(s), k) }
            (Art::Neu, Blatt::Angaben) => {
                let bild = column![kopf(&b, d.rund.as_ref(), wer, &d.konto, 116.0), b.knopf(if d.rund.is_some() { "Bild ändern" } else { "Bild wählen" }, m(Bm::Blatt(Blatt::Bilder)))].spacing(14).align_x(Center).width(150);
                let namen = [feld(0, "Name", &d.name, true), feld(1, "Benutzername", &d.konto, false)]; let worte = [wort(NEU, "Passwort", false), wort(NOCH, "Passwort wiederholen", false)]; let zwei = |v: [El<'a>; 2]| -> El<'a> { if self.breite < 720.0 { Column::with_children(v).spacing(12).into() } else { Row::with_children(v).spacing(14).into() } };
                let recht = row![column![b.txt(t("Verwalter"), 15.0).font(mittel()), b.matt(t("Darf Programme installieren und Einstellungen für alle ändern"), 13.0)].spacing(2).width(Fill), b.schalter(d.verwalter, m(Bm::Verwalter))].spacing(14).align_y(Center);
                let mut s = column![zwei(namen), zwei(worte), klein(t("Mindestens 8 Zeichen. Der Benutzername ist der Name des persönlichen Ordners und bleibt immer gleich.").into()), recht].spacing(14).width(Fill);
                // Ehrlich sagen, was sich dadurch ändert
                if let Some(x) = &self.d.benutzer && x.leute.len() == 1 && x.auto.is_some() { s = s.push(klein(t("Die automatische Anmeldung wird ausgeschaltet, damit beim Start jeder sein Konto wählen kann.").into())) }
                let mitte: El = if self.breite < 720.0 { column![container(bild).center_x(Fill), mit_fehler(s)].spacing(18).into() } else { row![bild, mit_fehler(s)].spacing(24).into() }; (t("Benutzer hinzufügen").into(), mitte, vec![zu(), weiter(if d.wie == Wie::Spaeter && self.d.benutzer.as_ref().is_none_or(|x| x.verschluesselt != Some(true)) { "Hinzufügen" } else { "Weiter" })]) }
            (Art::Neu, Blatt::Laufwerk) => {
                let mut s = column![b.matt(tf("Beim Einschalten fragt der PC zuerst nach dem Laufwerkspasswort, erst danach nach dem Benutzer. Womit soll {n} das Laufwerk öffnen?", &[("{n}", wer)]), 14.5), column![wahl(d.wie == Wie::Gleich, "Mit dem gleichen Passwort", t("Dasselbe wie für die Anmeldung").into(), Bm::Wie(Wie::Gleich)), wahl(d.wie == Wie::Eigenes, "Mit einem eigenen Laufwerkspasswort", t("Ohne Umlaute, mindestens 8 Zeichen").into(), Bm::Wie(Wie::Eigenes)), wahl(d.wie == Wie::Spaeter, "Nicht jetzt", t("Dann muss jemand anderes den PC einschalten. Geht später auf dieser Seite.").into(), Bm::Wie(Wie::Spaeter))].spacing(8)].spacing(16);
                if d.wie == Wie::Eigenes { s = s.push(row![wort(EIGENES, "Laufwerkspasswort", false), wort(EIGENES_NOCH, "Laufwerkspasswort wiederholen", false)].spacing(14)) }
                if d.wie != Wie::Spaeter { s = s.push(wort(HEUTE, "Heutiges Laufwerkspasswort", true)).push(klein(t("Nur damit lässt sich ein weiteres eintragen. Alle bisherigen bleiben gültig.").into())) } (tf("Laufwerk für {n}", &[("{n}", wer)]), mit_fehler(s), vec![b.knopf("Zurück", m(Bm::Blatt(Blatt::Angaben))), weiter("Hinzufügen")]) }
            (Art::Name, _) => (t("Name ändern").into(), mit_fehler(column![feld(0, "Name", &d.name, true), klein(tf("Der Benutzername „{n}“ bleibt gleich.", &[("{n}", &d.konto)]))].spacing(10)), vec![zu(), weiter("Ändern")]),
            (Art::Passwort, _) => (tf("Neues Passwort für {n}", &[("{n}", wer)]), mit_fehler(column![wort(NEU, "Neues Passwort", true), wort(NOCH, "Neues Passwort wiederholen", false), klein(t("Gespeicherte Passwörter (WLAN, Apps) bleiben mit dem alten Passwort verschlossen. Das Laufwerkspasswort ändert sich nicht.").into())].spacing(14)), vec![zu(), weiter("Zurücksetzen")]),
            (Art::Laufwerk, _) => (tf("Laufwerkspasswort für {n}", &[("{n}", wer)]), mit_fehler(column![wort(EIGENES, "Neues Laufwerkspasswort", true), wort(EIGENES_NOCH, "Laufwerkspasswort wiederholen", false), wort(HEUTE, "Heutiges Laufwerkspasswort", false), klein(t("Ohne Umlaute, mindestens 8 Zeichen. Die Laufwerkspasswörter der anderen bleiben gültig.").into())].spacing(14)), vec![zu(), weiter("Speichern")]),
            (Art::Weg | Art::Bild, _) => (tf("{n} entfernen?", &[("{n}", wer)]), mit_fehler(column![b.matt(t("Konto, Fingerabdrücke und Laufwerkspasswort dieses Benutzers werden entfernt."), 14.5), column![wahl(!d.loeschen, "Dateien behalten", tf("Sie kommen als Ordner „{n}“ in Ihren persönlichen Ordner", &[("{n}", &d.konto)]), Bm::Loeschen(false)), wahl(d.loeschen, "Dateien löschen", t("Der ganze persönliche Ordner geht für immer verloren").into(), Bm::Loeschen(true))].spacing(8)].spacing(16)), vec![zu(), if d.laeuft { b.still("Einen Augenblick …") } else { b.gefahr(if d.loeschen { "Entfernen und löschen" } else { "Entfernen" }, Message::DialogOk) }]),
        }
    }
    /// Raster mit den mitgelieferten Bildern, darunter eigene Datei und Kamera
    fn bilderblatt<'a>(&'a self, d: &'a Formular, b: Bau) -> (String, El<'a>, Vec<El<'a>>) {
        const PX: f32 = 92.0; const LUECKE: f32 = 14.0; let f = b.f; let platz = (self.breite - 40.0).min(660.0) - 52.0 - 12.0; let n = (((platz + LUECKE) / (PX + 8.0 + LUECKE)) as usize).clamp(2, 6); let quer = (platz - n as f32 * (PX + 8.0)) / (n as f32 - 1.0); let mut c = Column::new().spacing(LUECKE);
        let kreis = |i: usize, h: &Handle| -> El<'a> { let an = d.vorlage == Some(i); Halt::neu(image(h.clone()).width(PX).height(PX).opacity(f.da), move |z| Aussehen { grund: Color::TRANSPARENT, linie: if an { f.akzent } else if z.drueber { stil::misch(f.linie, f.akzent, 0.6) } else { Color::TRANSPARENT }, text: f.text, radius: PX / 2.0 + 4.0 }, f.akzent).fokus(b.an).druck(m(Bm::Vorlage(i))).rand(4).into() };
        let mut v = self.gesichter.iter().enumerate().map(|(i, g)| kreis(i, &g.1)).peekable(); while v.peek().is_some() { c = c.push(Row::with_children(v.by_ref().take(n)).spacing(quer)) }
        let jetzt = if d.ohne || d.rund.is_some() || d.art == Art::Neu { d.rund.as_ref() } else { self.d.benutzer.as_ref().and_then(|x| x.leute.iter().find(|p| p.ich)).and_then(|p| self.gesicht(&p.bild)) }; let name = if d.name.trim().is_empty() { &d.konto } else { &d.name };
        let mut k = vec![b.knopf("Eigenes Bild", m(Bm::Datei))]; if self.d.benutzer.as_ref().is_some_and(|x| !x.kameras.is_empty()) { k.push(b.knopf("Foto aufnehmen", m(Bm::Blatt(Blatt::Kamera)))) } if jetzt.is_some() { k.push(b.knopf("Ohne Bild", m(Bm::OhneBild))) }
        let oben = row![kopf(&b, jetzt, name, &d.konto, 84.0), column![b.matt(t("Zu sehen im Startmenü, bei der Anmeldung und auf dem Sperrbildschirm"), 13.5), if platz < 480.0 { Column::with_children(k).spacing(8).into() } else { b.knoepfe(k) }].spacing(12)].spacing(20).align_y(Center);
        let zeilen = self.gesichter.len().div_ceil(n) as f32; let hoch = (zeilen * (PX + 8.0 + LUECKE)).min((self.hoehe - 316.0).max(110.0)); let mut s = Column::new().spacing(18).push(oben); if !self.gesichter.is_empty() { s = s.push(scrollable(container(c).width(Fill)).style(stil::rollen(f)).height(hoch).width(Fill)) } if let Some(e) = d.fehler { s = s.push(text(t(e)).size(stil::px(14.0)).color(f.gefahr)) }
        let neu = d.art == Art::Neu; let geht = !d.laeuft && (neu || d.bild.is_some() || d.ohne); (t("Bild wählen").into(), s.into(), vec![if neu { b.knopf("Zurück", m(Bm::Blatt(Blatt::Angaben))) } else { b.knopf("Abbrechen", Message::DialogZu) }, b.haupt(if d.laeuft { "Einen Augenblick …" } else { "Übernehmen" }, geht.then_some(m(Bm::Uebernehmen)))])
    }
}
/// Texte aus den Meldungen des Programms, für die Prüfung der Übersetzungen
/// Was nach einem Auftrag zu sagen ist, und ob es gut ist. Ein Satz mit Ort entsteht erst hier; das kommt so selten vor, dass er im Speicher bleiben darf
pub(crate) fn erledigt(x: &Danach) -> (&'static str, bool) {
    if x.ort.is_empty() { return (if x.ordner.is_empty() { "Erledigt" } else { "Entfernt. Die Dateien liegen in Ihrem persönlichen Ordner" }, true) }
    (tf(if x.offen { "Das Konto ist entfernt. Seine Dateien liegen aber noch in {n}" } else { "Entfernt. Die Dateien gehören jetzt Ihnen und liegen in {n}" }, &[("{n}", &x.ort)]).leak(), !x.offen)
}
pub fn texte() -> impl Iterator<Item = &'static str> { (2..=14).filter_map(|c| Nein::aus(c).map(Nein::text)) }
