// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fenster, Seiten und Dialoge
use kern::einstellungen::Lage as Seitenlage;
use crate::{finger::{self, Lage, NAMEN}, app::*, daten::*, farbprofil::{GAMMA, KONTRAST, SCHRITT}, dienste::{anzeige::{self, Betrieb}, ddc, apps::AUFGABEN, aussehen::MENUE}, halt::{Aussehen, Halt}, monitore, rollen, stil::{self, CODE, FIGTREE, halbfett, mittel, deck}, suche, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::{Alignment::Center, Color, Fill, Font, Length, Shrink, widget::{Column, Row, column, container, image, mouse_area, opaque, pin, row, scrollable, space, stack, text, text_input}};

const SPERRZEITEN: [u32; 6] = [1, 5, 10, 15, 30, 0]; const AUSZEITEN: [u32; 8] = [1, 2, 5, 10, 15, 30, 60, 0]; const STANDBYZEITEN: [u32; 8] = [5, 10, 15, 30, 60, 120, 240, 0];
pub const DREHUNGEN: [(i32, &str); 4] = [(1, "Normal"), (2, "Nach links"), (8, "Nach rechts"), (4, "Kopfüber")];
fn minuten(m: u32) -> String { match m { 0 => t("Nie").into(), 1 => t("1 Minute").into(), 60 => t("1 Stunde").into(), m if m % 60 == 0 => tf("{n} Stunden", &[("{n}", &(m / 60).to_string())]), m => tf("{n} Minuten", &[("{n}", &m.to_string())]) } }
fn gross(b: i32, h: i32) -> String { format!("{b} × {h}") }
fn betriebsname(v: &[Schirm], b: Betrieb) -> String { match b { Betrieb::Erweitern => t("Erweitern").into(), Betrieb::Gleich => t("Gleiches Bild auf allen").into(), Betrieb::Nur(i) => tf("Nur {n}", &[("{n}", &v[i].name)]) } }
/// Namen zu `Tempo::ALLE`
/// Kacheln mit Bild: Abstand und Dicke des Rings um die gewählte
const KACHELLUECKE: f32 = 12.0; const KACHELRING: f32 = 3.0;
const TEMPO: [&str; 5] = ["Aus", "Sehr schnell", "Schnell", "Normal", "Vollständig"];
fn drehname(d: i32) -> &'static str { t(DREHUNGEN.iter().find(|x| x.0 == d).map_or("Normal", |x| x.1)) }
/// „2,3 GB“ in Dezimalschreibweise der Sprache
fn platz(b: u64) -> String { let g = b as f64 / 1e9; let s = if g >= 1000.0 { format!("{:.1} {}", g / 1000.0, t("TB")) } else { format!("{g:.0} {}", t("GB")) }; if kern::sprache::kuerzel() == "en" { s } else { s.replace('.', ",") } }

fn werbestand(w: &Werbeschutz) -> String {
    if w.kaputt { return t("Die Datei /etc/hosts wurde von Hand verändert").into() } if !w.an { return t("Gilt für alle Programme auf diesem PC").into() }
    match chrono::DateTime::from_timestamp(w.geprueft, 0) { Some(z) if w.geprueft > 0 => tf("Aktualisiert am {n}. Geht eine Seite nicht, hier ausschalten", &[("{n}", &z.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())]), _ => t("Noch nicht aktualisiert. Geht eine Seite nicht, hier ausschalten").into() }
}

fn profilname(p: &Profil) -> String { match p { Profil::Ueblich => t("Üblich (sRGB)").into(), Profil::Monitor => t("Angaben des Monitors").into(), Profil::Datei(d) => std::path::Path::new(d).file_stem().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| t("Eigenes Farbprofil").into()) } }

/// Inhalt einer Auswahlliste: (Text, was geschieht, jetzt gewählt)
pub fn moeglichkeiten(a: &App, f: &Feld) -> Vec<(String, Message, bool)> {
    let tat = |t: Tat| Message::Tat(t); let schirme = a.d.anzeige.as_ref().map(|x| x.schirme.as_slice()).unwrap_or_default(); let i = a.schirm; let neu = |s: Schirm| tat(Tat::Anzeige { neu: anzeige::ersetzen(schirme, i, s), alt: schirme.to_vec() });
    match f {
        Feld::Betrieb => { let jetzt = anzeige::betrieb(schirme); [Betrieb::Erweitern, Betrieb::Gleich].into_iter().chain((0..schirme.len()).map(Betrieb::Nur)).map(|b| (betriebsname(schirme, b), tat(Tat::Anzeige { neu: anzeige::umstellen(schirme, b), alt: schirme.to_vec() }), jetzt == Some(b))).collect() }
        Feld::Profil => { let Some(s) = schirme.get(i) else { return vec![] }; let Some(p) = &s.profil else { return vec![] }; let hdr = s.hdr == Some(true); let w = |neu: Profil| tat(Tat::Profil { anschluss: s.anschluss.clone(), neu, alt: p.clone(), hdr });
            let mut v = vec![]; if !hdr { v.push((t("Üblich (sRGB)").to_string(), w(Profil::Ueblich), *p == Profil::Ueblich)) } v.push((t("Angaben des Monitors").to_string(), w(Profil::Monitor), *p == Profil::Monitor)); if let Profil::Datei(_) = p { v.push((profilname(p), Message::WahlZu, true)) } v.push((t("Datei auswählen …").to_string(), Message::ProfilWaehlen, false)); v }
        Feld::Aufloesung => { let Some(s) = schirme.get(i) else { return vec![] }; let j = s.jetzt().map(|m| (m.b, m.h)); let e = s.empfohlen.as_ref().and_then(|e| s.modi.iter().find(|m| m.id == *e)).map(|m| (m.b, m.h)); s.groessen().into_iter().map(|g| (if Some(g) == e { format!("{} ({})", gross(g.0, g.1), t("empfohlen")) } else { gross(g.0, g.1) }, neu(s.mit_groesse(g)), j == Some(g))).collect() }
        Feld::Groesse => { let Some(s) = schirme.get(i) else { return vec![] }; s.stufen().into_iter().map(|m| (App::prozent(m as f32), neu(Schirm { massstab: m, ..s.clone() }), (m - s.massstab).abs() < 0.01)).collect() }
        Feld::Rate => { let Some(s) = schirme.get(i) else { return vec![] }; let j = s.jetzt().map(|m| m.hz.round()); s.raten().into_iter().map(|m| (format!("{} Hz", m.hz.round()), neu(Schirm { modus: m.id.clone(), ..s.clone() }), j == Some(m.hz.round()))).collect() }
        Feld::Drehung => { let Some(s) = schirme.get(i) else { return vec![] }; DREHUNGEN.iter().map(|(d, n)| (t(n).into(), neu(Schirm { drehung: *d, ..s.clone() }), s.drehung == *d)).collect() }
        Feld::Ausgabe => a.d.ton.iter().flat_map(|x| x.ausgaben.iter().map(|g| (g.name.clone(), tat(Tat::Ausgabe(g.id.clone())), g.id == x.ausgabe))).collect(), Feld::Eingabe => a.d.ton.iter().flat_map(|x| x.eingaben.iter().map(|g| (g.name.clone(), tat(Tat::Eingabe(g.id.clone())), g.id == x.eingabe))).collect(),
        Feld::Betriebsart(n) => a.d.ton.iter().flat_map(|x| x.karten.iter().filter(|k| k.nr == *n)).flat_map(|k| k.profile.iter().map(|p| (p.1.clone(), tat(Tat::Betriebsart(k.nr, p.0.clone())), p.0 == k.profil))).collect(),
        Feld::App(n) => a.d.apps.iter().filter_map(|x| x.standard.get(*n)).flat_map(|(v, j)| v.iter().map(|w| (w.name.clone(), tat(Tat::Standard(*n, w.id.clone())), j.as_ref().is_some_and(|j| j.id == w.id)))).collect(), Feld::StartNeu => a.d.apps.iter().flat_map(|x| x.weitere.iter().map(|w| (w.name.clone(), tat(Tat::StartNeu(w.id.clone())), false))).collect(),
        Feld::Auto => a.d.benutzer.iter().flat_map(|x| std::iter::once((t("Aus").to_string(), tat(Tat::Benutzer(crate::benutzer::Auftrag::Auto { konto: None }, None)), x.auto.is_none())).chain(x.leute.iter().map(|p| (p.name.clone(), tat(Tat::Benutzer(crate::benutzer::Auftrag::Auto { konto: Some(p.konto.clone()) }, None)), x.auto.as_ref() == Some(&p.konto))))).collect(),
        Feld::Finger => { let Some(Dialog::Finger { finger, .. }) = &a.dialog else { return vec![] }; let da = a.gespeicherte_finger(); NAMEN.iter().enumerate().filter(|(i, _)| !da.contains(i)).map(|(i, n)| (t(n).into(), Message::FingerWahl(i), i == *finger)).collect() }
        Feld::Sperre => a.d.sicherheit.iter().flat_map(|s| zeiten(&SPERRZEITEN, s.sperre).into_iter().map(|m| (minuten(m), tat(Tat::Sperre(m)), s.sperre == m))).collect(),
        Feld::Dunkler(akku) => energie(a, *akku).into_iter().flat_map(|z| zeiten(&AUSZEITEN, z.dunkler).into_iter().map(move |m| (minuten(m), tat(Tat::Dunkler { akku: *akku, min: m }), z.dunkler == m))).collect(),
        Feld::Einschalttaste => a.d.energie.iter().flat_map(|x| tun_wahl(&[FRAGEN, STANDBY, AUSSCHALTEN, DUNKEL, NICHTS], x.taste, x.kann_standby).into_iter().map(|w| (tun_name(w), tat(Tat::Einschalttaste(w)), x.taste == w))).collect(),
        Feld::Deckel(akku) => a.d.energie.iter().filter_map(|x| x.deckel.map(|d| (x, if *akku { d.1 } else { d.0 }))).flat_map(|(x, j)| tun_wahl(&[STANDBY, SPERREN, DUNKEL, AUSSCHALTEN, NICHTS], j, x.kann_standby).into_iter().map(move |w| (tun_name(w), tat(Tat::Deckel { akku: *akku, was: w }), j == w))).collect(),
        Feld::AkkuNiedrig => a.d.energie.iter().flat_map(|x| { let mut v = vec![5, 10, 15, 20, 30]; if !v.contains(&x.niedrig) { v.push(x.niedrig); v.sort() } v.into_iter().map(|p| (format!("{p} %"), tat(Tat::AkkuNiedrig(p)), x.niedrig == p)) }).collect(),
        Feld::AkkuKritisch => a.d.energie.iter().flat_map(|x| tun_wahl(&[STANDBY, AUSSCHALTEN, NICHTS], x.kritisch, x.kann_standby).into_iter().map(|w| (tun_name(w), tat(Tat::AkkuKritisch(w)), x.kritisch == w))).collect(),
        Feld::Aus(akku) => energie(a, *akku).into_iter().flat_map(|z| zeiten(&AUSZEITEN, z.aus).into_iter().map(move |m| (minuten(m), tat(Tat::Aus { akku: *akku, min: m }), z.aus == m))).collect(), Feld::Standby(akku) => energie(a, *akku).into_iter().flat_map(|z| zeiten(&STANDBYZEITEN, z.standby).into_iter().map(move |m| (minuten(m), tat(Tat::Standby { akku: *akku, min: m }), z.standby == m))).collect(),
        Feld::Zone => a.d.zeit.iter().flat_map(|z| z.zonen.iter().map(|(l, n)| (n.clone(), tat(Tat::Zone(l.clone())), *l == z.zone))).collect(), Feld::Sprache => a.d.zeit.iter().flat_map(|z| z.sprachen.iter().map(|(l, n)| (n.clone(), tat(Tat::Sprache(l.clone())), *l == z.sprache))).collect(), Feld::Region => a.d.zeit.iter().flat_map(|z| z.regionen.iter().map(|(l, n)| (n.clone(), tat(Tat::Region(l.clone())), *l == z.region))).collect(),
        Feld::Belegung(n) => a.d.tastatur.iter().flat_map(|x| x.alle.iter().filter(|b| x.gewaehlt.get(*n) == Some(*b) || !x.gewaehlt.contains(b)).map(|b| { let mut v = x.gewaehlt.clone(); if let Some(p) = v.get_mut(*n) { *p = b.clone() } (b.name.clone(), tat(Tat::Belegungen(v)), x.gewaehlt.get(*n) == Some(b)) })).collect(),
        Feld::Schrift(o) => { let jetzt = a.d.aussehen.as_ref().and_then(|x| schrift_da(a, &o.aus(&x.schriften).art)); std::iter::once((tf("Standard ({n})", &[("{n}", o.standard())]), tat(Tat::SchriftArt(*o, String::new())), jetzt.is_none())).chain(a.schriftarten.iter().filter(|s| *o != Schriftort::Code || s.fest).map(|s| (s.name.clone(), tat(Tat::SchriftArt(*o, s.name.clone())), jetzt == Some(s.name.as_str())))).collect() }
        Feld::Druckoption(k, s) => a.d.drucker.iter().flat_map(|x| &x.drucker).filter(|d| d.kennung == *k).flat_map(|d| d.optionen.iter().filter(|o| o.schluessel == *s)).flat_map(|o| o.werte.iter().map(|(w, n)| (n.clone(), tat(Tat::DruckerOption { kennung: k.clone(), schluessel: s.clone(), wert: w.clone() }), *w == o.jetzt))).collect(),
        Feld::Treiber => { let Some(Dialog::DruckerNeu { fund, treiber, .. }) = &a.dialog else { return vec![] }; if a.treiber.is_empty() { return vec![] } let auto = fund.is_none().then(|| (t("Automatisch (empfohlen)").to_string(), Message::Treiberwahl(None), treiber.is_none())); auto.into_iter().chain(a.treiber.iter().map(|(k, n)| (n.clone(), Message::Treiberwahl(Some(k.clone())), treiber.as_ref() == Some(k)))).collect() }
        Feld::Netz(l) => a.netzwahl(*l),
        Feld::BelegungNeu => a.d.tastatur.iter().flat_map(|x| x.alle.iter().filter(|b| !x.gewaehlt.contains(b)).map(|b| { let mut v = x.gewaehlt.clone(); v.push(b.clone()); (b.name.clone(), tat(Tat::Belegungen(v)), false) })).collect(),
    }
}
/// Symbole zu den Einträgen einer Liste von Apps, in gleicher Reihenfolge wie `moeglichkeiten`; sonst leer
pub fn symbole(a: &App, f: &Feld) -> Vec<String> {
    let v: &[AppWahl] = match (f, &a.d.apps) { (Feld::App(n), Some(x)) => x.standard.get(*n).map_or(&[], |s| &s.0), (Feld::StartNeu, Some(x)) => &x.weitere, _ => &[] }; v.iter().map(|w| w.symbol.clone()).collect()
}
/// Gewählte Schrift, wenn es sie noch gibt; sonst gilt überall der Standard
fn schrift_da(a: &App, art: &str) -> Option<&'static str> { if art.is_empty() { return None } a.schriftarten.iter().find(|s| s.name == art).map(|s| s.name.as_str()) }
/// Übliche Zeiten, dazu die eingestellte, falls sie nicht darunter ist
fn zeiten(v: &[u32], jetzt: u32) -> Vec<u32> { let mut v = v.to_vec(); if !v.contains(&jetzt) { v.push(jetzt); v.sort_by_key(|m| if *m == 0 { u32::MAX } else { *m }) } v }
/// Was Taste, Deckel und leerer Akku tun; ein fremder Wert bleibt wählbar, Standby nur, wenn der Rechner ihn kann
fn tun_wahl(v: &[u32], jetzt: u32, standby: bool) -> Vec<u32> { let mut v: Vec<u32> = v.iter().copied().filter(|w| standby || *w != STANDBY || jetzt == STANDBY).collect(); if !v.contains(&jetzt) { v.push(jetzt) } v }
fn tun_name(w: u32) -> String { t(match w { NICHTS => "Nichts tun", STANDBY => "Standby", 2 => "Ruhezustand", AUSSCHALTEN => "Ausschalten", FRAGEN => "Nachfragen", SPERREN => "Bildschirm sperren", DUNKEL | 128 => "Bildschirm ausschalten", _ => "Andere" }).into() }
fn energie(a: &App, akku: bool) -> Option<&Zeiten> { a.d.energie.as_ref().and_then(|s| if akku { s.akku.as_ref() } else { Some(&s.netz) }) }
/// `Europe/Zurich` als „Zurich, Europe“: Der Ort steht vorne

impl App {
    /// Breite der Karten auf einer Seite
    fn inhaltsbreite(&self) -> f32 { let eng = self.breite < 760.0; (self.breite - if eng { 73.0 + 40.0 } else { 263.0 + 80.0 }).clamp(200.0, 900.0) }
    fn gespeicherte_finger(&self) -> &[usize] { self.d.sicherheit.as_ref().and_then(|s| s.fingerliste.as_deref()).unwrap_or_default() }
    /// Dialog zum Einlernen, vorgewählt der erste Finger, der noch fehlt
    fn finger_dazu(&self) -> Message { let da = self.gespeicherte_finger(); Message::Oeffnen(Dialog::Finger { finger: (0..NAMEN.len()).find(|i| !da.contains(i)).unwrap_or(0), lage: Lage::Wahl }) }
    /// Symbol einer App; solange es gelesen wird, bleibt sein Platz frei
    fn appbild<'a>(&self, b: Bau, symbol: &str, px: f32) -> El<'a> { match self.bilder.get(&crate::dienste::symbole::schluessel(symbol, self.f.dunkel)) { Some(Some(h)) => image(h.clone()).width(px).height(px).opacity(b.f.da).into(), _ => space().width(px).height(px).into() } }
    fn bau(&self) -> Bau { Bau { f: self.f.mit(self.blende()), an: self.dialog.is_none() && self.wahl.is_none(), tempo: if self.trocken { 0.0 } else { self.tempo }, schmal: self.breite < 900.0, eng: self.inhaltsbreite() < 600.0, hervor: self.leuchtet() } }
    pub fn view(&self) -> El<'_> {
        let f = self.f; let eng = self.breite < 760.0; let suchen = !self.suche.trim().is_empty(); let b = self.bau();
        let inhalt = if suchen { self.trefferliste(b) } else { self.seite_bauen(b) };
        let kopf: El = if suchen { b.txt(t("Suche"), 26.0).font(halbfett()).into() } else if self.seite.bereich() != self.seite { row![b.zeichenknopf(zeichen::ZURUECK, Message::Zurueck), b.txt(t(self.seite.name()), 26.0).font(halbfett())].spacing(8).align_y(Center).into() } else { b.txt(t(self.seite.name()), 26.0).font(halbfett()).into() };
        let rand = if eng { 20.0 } else { 40.0 };
        let mut spalte = Column::new().spacing(18).max_width(900).push(container(kopf).height(40).center_y(40)); for t in inhalt { spalte = spalte.push(t) }
        let rechts = rollen::weich(scrollable(container(spalte).padding(iced::Padding { top: 24.0, right: rand, bottom: 40.0, left: rand }).width(Fill)).id(INHALT).style(stil::rollen(f)).width(Fill).height(Fill), b.tempo, self.faktor());
        let mut ebenen = stack![container(row![self.leiste(eng), rechts]).width(Fill).height(Fill).style(move |_| stil::voll(f.grund, 0.0))];
        // Die Ebene der Meldung gibt es immer: Sonst rutschte der Dialog beim Verschwinden um eine Stelle, und das Eingabefeld verlöre mitten im Tippen den Fokus
        if self.meldung.is_none() { ebenen = ebenen.push(space()) }
        if let Some((s, gut, _)) = self.meldung { let c = if gut { f.gut } else { f.gefahr }; ebenen = ebenen.push(container(container(row![zeichen::linie(if gut { zeichen::HAKEN } else { zeichen::INFO }, 18.0, c), text(t(s)).size(stil::px(14.5)).color(f.text)].spacing(10).align_y(Center)).padding([12, 18]).style(move |_| stil::schwebend(f))).width(Fill).height(Fill).align_x(Center).align_y(iced::Bottom).padding(24)) }
        if let Some(d) = &self.dialog { let x = self.dialogblende(); ebenen = ebenen.push(opaque(container(opaque(self.dialogkarte(d, f.mit(x)))).center(Fill).style(move |_| stil::voll(iced::Color { a: if f.dunkel { 0.55 } else { 0.32 } * x, ..stil::rgb(0x0a1222) }, 0.0)))) }
        // Auch ein Dialog kann eine Liste öffnen, darum liegt sie zuoberst
        if let Some(w) = &self.wahl { ebenen = ebenen.push(opaque(mouse_area(self.liste(w)).on_press(Message::WahlZu))) }
        auffrischen::auffrischen(ebenen, t("Aktualisieren"), auffrischen::Farben { karte: f.karte, linie: f.linie, text: f.text, matt: f.matt, sanft: f.sanft }, stil::px(14.0), Message::Neu)
    }
    fn leiste(&self, eng: bool) -> El<'_> {
        let f = self.f; let b = Bau { f, ..self.bau() }; let mut s = Column::new().spacing(3);
        // Unter einem Dialog ein blosses Bild des Suchfelds, damit Tab nicht hinausführt
        if !eng { let rand = move || container::Style { background: Some(f.feld.into()), border: iced::Border { color: f.linie, width: 1.0, radius: 9.0.into() }, ..Default::default() };
            let feld: El = if b.an { text_input(t("Einstellung suchen"), &self.suche).id(SUCHFELD).on_input(Message::Suche).on_submit(Message::Treffer(self.treffer)).size(stil::px(14.5)).padding([9, 0]).style(move |th, st| iced::widget::text_input::Style { background: Color::TRANSPARENT.into(), border: Default::default(), ..stil::eingabe(f)(th, st) }).into() } else { container(b.matt(if self.suche.is_empty() { t("Einstellung suchen").to_string() } else { self.suche.clone() }, 14.5)).padding([9, 0]).width(Fill).into() };
            s = s.push(container(row![zeichen::linie(zeichen::LUPE, 17.0, f.matt), feld].spacing(10).align_y(Center)).padding([0, 12]).style(move |_| rand())).push(space().height(10)) }
        let mut liste = Column::new().spacing(3);
        for z in Seite::BEREICHE { let an = self.suche.is_empty() && self.seite.bereich() == z; let mut i = Row::new().spacing(12).align_y(Center).push(b.kachel(z, 28.0)); if !eng { i = i.push(b.txt(t(z.name()), 15.0).font(if an { halbfett() } else { stil::schrift() }).wrapping(text::Wrapping::None)) }
            liste = liste.push(Halt::neu(i, move |z| Aussehen { grund: if an { f.sanft } else if z.drueber { deck(f.sanft, 0.55) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 9.0 }, f.akzent).fokus(b.an).kennung(z.kennung()).druck(Message::Zu(z)).pfeile(Some(Message::Nachbar(z, 1)), Some(Message::Nachbar(z, -1))).breite(if eng { Shrink } else { Fill }).rand([7, 10])) }
        // Auf einem niedrigen Fenster rollen die Bereiche, das Suchfeld bleibt stehen
        s = s.push(scrollable(liste.width(if eng { Shrink } else { Fill })).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4).margin(0))).style(stil::rollen(f)).height(Fill));
        row![container(s.width(if eng { Shrink } else { Fill })).padding([20, 12]).width(if eng { 72.0 } else { 262.0 }).height(Fill).style(move |_| stil::voll(f.karte, 0.0)), container(space().width(1).height(Fill)).style(move |_| stil::voll(f.linie, 0.0))].into()
    }
    fn trefferliste(&self, b: Bau) -> Vec<El<'_>> {
        let v = suche::finden(&self.suche); if v.is_empty() { return vec![b.karte(vec![b.zeile_mit(Some(zeichen::LUPE), t("Nichts gefunden"), t("Bitte ein anderes Wort versuchen, zum Beispiel „Ton“ oder „WLAN“"), space(), None)])] }
        let f = b.f; let gewaehlt = self.treffer; vec![b.karte(v.into_iter().enumerate().map(|(i, e)| { let an = i == gewaehlt; Halt::neu(row![b.kachel(e.seite, 28.0), column![b.txt(t(e.titel), 15.0).font(mittel()), b.matt(t(e.seite.name()), 13.0)].spacing(2).width(Fill), zeichen::linie(zeichen::RECHTS, 16.0, f.matt)].spacing(14).align_y(Center), move |z| Aussehen { grund: if an || z.drueber { deck(f.sanft, if an { 1.0 } else { 0.6 }) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 11.0 }, f.akzent).fokus(b.an).druck(Message::Treffer(i)).breite(Fill).rand([10, 20]).into() }).collect())]
    }
    /// Aufgeklappte Auswahl unter (oder über) ihrem Feld
    fn liste<'a>(&'a self, w: &'a Wahl) -> El<'a> {
        let f = self.f; let b = Bau { f, an: true, hervor: None, ..self.bau() }; let v = w.treffer(); let lang = w.alle.len() > MIT_SUCHE; // So breit wie der längste Eintrag, sonst wäre er abgeschnitten (0,58 der Schriftgrösse je Zeichen ist etwas mehr, als Figtree im Schnitt braucht)
        let text = w.alle.iter().map(|a| a.0.chars().count()).max().unwrap_or(0) as f32 * f32::from(stil::px(14.5)) * 0.58 + if w.symbole.is_empty() { 64.0 } else { 98.0 };
        let breite = w.kasten.width.max(if lang { 420.0 } else { 240.0 }).max(text.min(460.0)).min(self.breite - 24.0);
        let zeilen = v.len().clamp(1, if lang { 9 } else { 12 }) as f32 * 38.0; let hoehe = (zeilen + 14.0 + if lang { 52.0 } else { 0.0 }).min(self.hoehe - 24.0); let oben = w.kasten.y; let unten = oben + w.kasten.height + 6.0;
        let y = if unten + hoehe <= self.hoehe - 12.0 { unten } else if oben - 6.0 - hoehe >= 12.0 { oben - 6.0 - hoehe } else { (self.hoehe - hoehe - 12.0).max(12.0) }; let x = (w.kasten.x + w.kasten.width - breite).max(12.0);
        let mut s = Column::new(); if v.is_empty() { s = s.push(container(b.matt(t("Nichts gefunden"), 14.0)).padding([9, 12])) }
        let (menge, schriften) = (v.len(), matches!(w.feld, Feld::Schrift(_)));
        // Nur bauen, was zu sehen ist, dazu etwas Rand: Sonst müsste schon beim Öffnen jede Schrift geladen werden
        let von = ((w.y / 38.0) as usize).saturating_sub(5).min(menge); let bis = (((w.y + hoehe) / 38.0) as usize + 6).min(menge); s = s.push(space().height(von as f32 * 38.0));
        for (i, k) in v.into_iter().enumerate().take(bis).skip(von) { let (n, _, an) = &w.alle[k]; let art = if !schriften { stil::schrift() } else if let Feld::Schrift(Schriftort::Code) = w.feld && k == 0 { CODE } else { schrift_da(self, n).map_or(stil::schrift(), Font::with_name) }; let hier = i == w.index; let haken: El = if *an { zeichen::linie(zeichen::HAKEN, 17.0, f.akzent) } else { space().width(17).into() }; let bild = w.symbole.get(k).map(|s| self.appbild(b, s, 24.0));
            s = s.push(Halt::neu(row![haken].push(bild).push(b.txt(n.as_str(), 14.5).font(art).wrapping(text::Wrapping::None).width(Fill)).spacing(10).align_y(Center), move |z| Aussehen { grund: if hier || z.drueber { f.sanft } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 7.0 }, f.akzent).fokus(false).druck(Message::Waehle(i)).breite(Fill).hoehe(38.0).rand([9, 10])) }
        s = s.push(space().height((menge - bis) as f32 * 38.0));
        let mut k = Column::new().spacing(8); if lang { k = k.push(text_input(t("Suchen"), &w.suche).id(LISTENSUCHE).on_input(Message::WahlSuche).size(stil::px(14.5)).padding([9, 12]).style(stil::eingabe(f))) }
        let karte = container(k.push(rollen::weich(scrollable(s).id(LISTE).on_scroll(|v| Message::WahlRollt(v.absolute_offset().y)).style(stil::rollen(f)).height(Fill).width(Fill), b.tempo, self.faktor()))).padding(7).width(breite).height(hoehe).clip(true).style(move |_| stil::schwebend(f)); pin(opaque(karte)).x(x).y(y).width(Fill).height(Fill).into()
    }

    fn seite_bauen(&self, b: Bau) -> Vec<El<'_>> {
        match self.seite {
            Seite::Bildschirm => self.d.anzeige.as_ref().map(|x| self.bildschirm(b, x)), Seite::Ton => self.d.ton.as_ref().map(|x| self.ton(b, x)), Seite::Aussehen => self.d.aussehen.as_ref().map(|x| self.aussehen(b, x)), Seite::Internet => self.d.netz.as_ref().map(|x| self.internet(b, x)), Seite::Kabel => self.d.netz.as_ref().map(|x| self.kabel(b, x)), Seite::Wlan => self.d.netz.as_ref().map(|x| self.wlan(b, x)), Seite::Vpn => self.d.netz.as_ref().map(|x| self.vpn(b, x)), Seite::Proxy => self.d.netz.as_ref().map(|x| self.proxy(b, x)),
            Seite::Geraete => self.d.geraete.as_ref().map(|x| self.geraete(b, x)), Seite::Apps => self.d.apps.as_ref().map(|x| self.apps(b, x)), Seite::Sicherheit => self.d.sicherheit.as_ref().map(|x| self.sicherheit(b, x)), Seite::System => self.d.system.as_ref().map(|x| self.system(b, x)), Seite::Energie => self.d.energie.as_ref().map(|x| self.energie(b, x)),
            Seite::Schriften => self.d.aussehen.as_ref().map(|x| self.schriften(b, x)), Seite::Bluetooth => self.d.bluetooth.as_ref().map(|x| self.bluetooth(b, x)), Seite::Handy => self.d.handy.as_ref().map(|x| self.handy(b, x)), Seite::Maus => self.d.zeiger.as_ref().map(|x| self.maus(b, x)), Seite::Tastatur => self.d.tastatur.as_ref().map(|x| self.tastatur(b, x)), Seite::Drucker => self.d.drucker.as_ref().map(|x| self.drucker(b, x)), Seite::Firewall => self.d.firewall.as_ref().map(|x| self.firewall(b, x)), Seite::Zeit => self.d.zeit.as_ref().map(|x| self.zeit(b, x)), Seite::Info => self.d.info.as_ref().map(|x| self.info(b, x)), Seite::Benutzer => self.d.benutzer.as_ref().map(|x| self.benutzer(b, x)), Seite::Wiederherstellung => self.d.staende.as_ref().map(|x| self.wiederherstellung(b, x)),
        }.unwrap_or_default()
    }
    fn bildschirm<'a>(&'a self, b: Bau, x: &'a Anzeige) -> Vec<El<'a>> {
        let v = &x.schirme; let i = self.schirm; let mut aus: Vec<El> = vec![]; let mehrere = v.len() > 1;
        if !v.is_empty() { aus.push(monitore::bild(b.f, v, i, if self.hoehe < 640.0 { 150.0 } else { 200.0 })) }
        if mehrere { let mut z = vec![b.zeile("Mehrere Bildschirme", t("Bildschirme im Bild oben ziehen, wie sie auf dem Tisch stehen"), b.wahl(Feld::Betrieb, anzeige::betrieb(v).map(|x| betriebsname(v, x)).unwrap_or_default()))];
            if v.len() < 4 { z.push(b.zeile("Einstellungen für", "", self.schirmwahl(b, v))) } aus.push(b.karte(z)) }
        if let Some(s) = v.get(i) { let mut z: Vec<El> = vec![]; let heikel = |n: Schirm| Message::Tat(Tat::Anzeige { neu: anzeige::ersetzen(v, i, n), alt: v.clone() });
            if !s.an { z.push(b.zeile_mit(None, s.name.as_str(), t("Dieser Bildschirm ist ausgeschaltet"), space(), None)) } else {
                if let Some(h) = s.hell { z.push(b.zeile_breit("Helligkeit", "", b.regler(Regler::Hell, 0.05..=1.0, 0.01, h as f32, App::prozent(h as f32)))) }
                let empfohlen = s.empfohlen.as_ref() == Some(&s.modus) || s.empfohlen.as_ref().and_then(|e| s.modi.iter().find(|m| m.id == *e)).zip(s.jetzt()).is_some_and(|(a, b)| (a.b, a.h) == (b.b, b.h));
                z.push(b.zeile("Auflösung", if empfohlen { t("Empfohlen für diesen Bildschirm") } else { "" }, b.wahl(Feld::Aufloesung, s.jetzt().map(|m| gross(m.b, m.h)).unwrap_or_default()))); z.push(b.zeile("Anzeigegrösse", t("Text, Symbole und Fenster"), b.wahl(Feld::Groesse, App::prozent(s.massstab as f32))));
                if s.raten().len() > 1 { z.push(b.zeile("Bildrate", t("Höher wirkt flüssiger"), b.wahl(Feld::Rate, format!("{} Hz", s.jetzt().map_or(0.0, |m| m.hz.round()))))) } z.push(b.zeile("Drehung", "", b.wahl(Feld::Drehung, drehname(s.drehung))));
                if let Some(r) = s.vrr { z.push(b.zeile_breit("Variable Bildrate (VRR, G-Sync, FreeSync)", t("„Automatisch“ gilt für Spiele und Videos im Vollbild"), b.segmente(anzeige::VRR.iter().map(|(n, w)| (*w, Message::Tat(Tat::Vrr(s.anschluss.clone(), *n)))).collect(), anzeige::VRR.iter().position(|w| w.0 == r)))) } else { z.push(b.zeile("Variable Bildrate (VRR, G-Sync, FreeSync)", t("Dieser Bildschirm unterstützt keine variable Bildrate"), b.stand(false, t("Nicht verfügbar")))) }
                if mehrere && v.iter().filter(|s| s.an).count() > 1 { let haupt = v.iter().filter(|s| s.an).min_by_key(|s| s.rang).is_some_and(|h| h.id == s.id); z.push(b.zeile("Hauptbildschirm", t("Spiele starten in der Regel hier"), if haupt { b.stand(true, t("Ja")) } else { b.knopf("Zum Hauptbildschirm machen", Message::Tat(Tat::Anordnung(v.iter().enumerate().map(|(k, s)| Schirm { rang: if k == i { 0 } else { s.rang + 1 }, ..s.clone() }).collect()))) })) }
            }
            if mehrere { aus.push(b.gruppe(s.name.as_str(), z)) } else { aus.push(b.karte(z)) }
            if s.an { self.farben(b, s, &mut aus, |h| heikel(Schirm { hdr: Some(h), weit: s.weit.map(|_| h), ..s.clone() })) }
        }
        let mut z = vec![b.zeile("Nachtlicht", t("Weniger Blau, angenehmer für die Augen am Abend"), b.schalter(x.nacht, Message::Tat(Tat::Nachtlicht(!x.nacht))))]; if x.nacht { z.push(b.zeile_breit("Farbwärme", t("Links wärmer, rechts neutraler"), b.regler(Regler::Waerme, 2500.0..=6000.0, 100.0, x.waerme as f32, format!("{} K", x.waerme)))) } aus.push(b.karte(z));
        aus
    }
    /// HDR mit seinen Werten. Bei HDR steht getrennt, was nur für den Desktop, nur für Spiele und direkt im Monitor gilt
    fn farben<'a>(&'a self, b: Bau, s: &'a Schirm, aus: &mut Vec<El<'a>>, hdr: impl Fn(bool) -> Message) {
        let nits = |n: i64| tf("{n} Nits", &[("{n}", &n.to_string())]); let mut z = vec![match s.hdr { None => b.zeile("HDR", t("Dieser Bildschirm unterstützt kein HDR"), b.stand(false, t("Nicht verfügbar"))), Some(h) => b.zeile("HDR", t("Mehr Farben und Kontrast für Filme und Spiele"), b.schalter(h, hdr(!h))) }];
        let profil = |z: &mut Vec<El<'a>>| if let Some(p) = &s.profil { z.push(b.zeile("Farbprofil", t("Für genaue Farben gibt es oft eine Datei des Herstellers"), b.wahl(Feld::Profil, profilname(p)))) };
        if s.hdr != Some(true) {
            if let Some(f) = s.farbe { self.kontrast_gamma(b, s, f, false, &mut z) } else if s.fremd { z.push(b.zeile("Kontrast und Gamma", t("Ein eigenes Farbprofil ist aktiv"), b.stand(true, t("Eigenes Farbprofil")))) }
            self.am_geraet(b, s, &mut z); profil(&mut z); aus.push(b.karte(z)); return
        }
        if let Some(n) = s.nits { let oben = s.spitze.unwrap_or(1000).clamp(100, 1000).max(n) as f32; z.push(b.zeile_breit("Helligkeit normaler Inhalte", t("Weiss von Desktop und Webseiten; HDR-Inhalte richten sich danach"), b.regler(Regler::Nits, 50.0..=oben, 10.0, n as f32, nits(n)))) }
        if let Some(k) = s.kraft { z.push(b.zeile_breit("Farbkraft normaler Inhalte", t("0 % bleibt farbgetreu"), b.regler(Regler::Kraft, 0.0..=1.0, 0.01, k as f32, App::prozent(k as f32)))) }
        let stand = match s.spitze { Some(n) if s.gemessen => tf("Beim Kalibrieren eingestellt: {n}", &[("{n}", &nits(n))]), Some(n) => tf("Angabe des Bildschirms: {n}", &[("{n}", &nits(n))]), None => t("Noch nicht kalibriert").into() }; z.push(b.zeile("Spitzenhelligkeit", stand, b.knopf("Kalibrieren", Message::Tat(Tat::Kalibrieren(s.anschluss.clone())))));
        profil(&mut z);
        let werk = s.nits_ab_werk.clamp(200, 500); if s.nits.is_some_and(|n| n != werk) || s.kraft.is_some_and(|k| k > 0.004) || s.farbe.is_some_and(|f| !f.neutral()) || s.spiele.is_some_and(|x| x.eigen) { z.push(b.zeile("Übliche Werte für HDR", t("Helligkeit, Farbkraft, Kontrast, Gamma und Spiele"), b.knopf("Zurücksetzen", Message::Tat(Tat::HdrAbWerk { anschluss: s.anschluss.clone(), nits: werk, alt: s.farbe })))) }
        aus.push(b.karte(z));
        // Farbprofile ändern Kontrast und Gamma auch in Spielen, darum rechnet hier ein eigener Effekt; er passt nur zu genau seiner Fassung von KWin
        let mut z = vec![]; if let Some(f) = s.farbe { self.kontrast_gamma(b, s, f, true, &mut z) } else { z.push(b.zeile("Kontrast und Gamma", t("Wird nach einem Update im Hintergrund angepasst, danach neu anmelden"), b.stand(false, t("Nicht verfügbar")))) } aus.push(b.gruppe(t("Nur Desktop und Programme"), z));
        if let Some(x) = s.spiele {
            let passt = match s.spitze { Some(n) => tf("Wie im Spiel eingestellt; am genausten bei {n} Nits", &[("{n}", &n.to_string())]), None => t("Wie im Spiel eingestellt").to_string() }; aus.push(b.gruppe(t("Nur Spiele mit HDR"), vec![
                b.zeile_breit("Helligkeit in Spielen", t("100 % zeigt das Spiel genau so, wie es ist"), b.regler(Regler::SpielHell, 50.0_f32.min(x.hell as f32)..=300.0_f32.max(x.hell as f32), 5.0, x.hell as f32, App::prozent(x.hell as f32 / 100.0))),
                b.zeile_breit("Helle Stellen in Spielen", passt, b.regler(Regler::SpielSpitze, 300.0_f32.min(x.spitze as f32)..=2000.0_f32.max(x.spitze as f32), 1.0, x.spitze as f32, nits(x.spitze)))]));
        }
        let mut z = vec![]; self.am_geraet(b, s, &mut z); if !z.is_empty() { aus.push(b.gruppe(t("Direkt am Monitor, für alles"), z)) }
    }
    /// Was Monitor und Grafikkarte selbst können; nur, wenn sie es melden
    fn am_geraet<'a>(&self, b: Bau, s: &Schirm, z: &mut Vec<El<'a>>) {
        if let Some((w, max)) = s.monitor { z.push(b.zeile_breit("Kontrast am Monitor", t("Direkt im Gerät, auch für Spiele und HDR-Filme"), b.regler(Regler::Monitor, ddc::unten(max).min(w) as f32..=max as f32, 1.0, w as f32, w.to_string()))) }
        if let Some((w, max)) = s.scharf { z.push(b.zeile_breit("Schärfe am Monitor", t("Direkt im Gerät, auch für Spiele und HDR-Filme"), b.regler(Regler::Scharf, 0.0..=max as f32, 1.0, w as f32, w.to_string()))) }
        if let Some(k) = s.schaerfe { z.push(b.zeile_breit("Schärfe", t("0 % lässt das Bild unverändert"), b.regler(Regler::Schaerfe, 0.0..=1.0, 0.05, k as f32, App::prozent(k as f32)))) }
    }
    /// Dieselben zwei Regler mit und ohne HDR; bei HDR gelten eigene Werte
    fn kontrast_gamma<'a>(&self, b: Bau, s: &Schirm, f: Farbe, hdr: bool, z: &mut Vec<El<'a>>) {
        let mut r = |titel, unter, was, w: u16, (u, o): (u16, u16)| z.push(b.zeile_breit(titel, t(unter), b.regler(was, u as f32..=o as f32, SCHRITT as f32, w as f32, App::prozent(w as f32 / 100.0)))); r("Kontrast", if hdr { "Für Desktop, Programme und Webseiten; Vollbild und HDR-Inhalte bleiben gleich" } else { "Trennt helle und dunkle Stellen stärker" }, Regler::Kontrast, f.kontrast, KONTRAST); r("Gamma", "Hellt dunkle Stellen auf", Regler::Gamma, f.gamma, GAMMA);
        if !hdr && !f.neutral() { z.push(b.zeile("Kontrast und Gamma", t("Andere Werte als 100 % können Spiele im Vollbild etwas verzögern"), b.knopf("Zurücksetzen", Message::Tat(Tat::Farbe { anschluss: s.anschluss.clone(), neu: Farbe::default(), alt: f, hdr })))) }
    }
    fn schirmwahl<'a>(&self, b: Bau, v: &'a [Schirm]) -> El<'a> { let f = b.f; Row::with_children(v.iter().enumerate().map(|(k, s)| { let an = k == self.schirm; Halt::neu(text(format!("{}  {}", k + 1, s.name)).size(stil::px(14.0)).font(mittel()).color(if an { f.auf } else { f.text }), move |z| Aussehen { grund: if an { f.akzent } else if z.drueber { f.sanft } else { f.feld }, linie: if an { Color::TRANSPARENT } else { f.linie }, text: f.text, radius: 9.0 }, f.akzent).fokus(b.an).druck(Message::Schirm(k)).rand([8, 14]).into() })).spacing(8).into() }
    fn ton<'a>(&'a self, b: Bau, x: &'a Ton) -> Vec<El<'a>> {
        let feld = |v: &'a [Tonweg], id: &str, f: Feld| { let g = v.iter().find(|g| g.id == id).or(v.first()); (g, b.wahl(f, g.map_or("", |g| g.name.as_str()))) }; let mut aus = vec![];
        let laut = |g: &Tonweg, mikro: bool| -> El<'a> { let l = if g.stumm { 0.0 } else { g.laut }; row![b.zeichenknopf(App::zeichen_ton(g.stumm, mikro), Message::Tat(if mikro { Tat::MikroStumm(!g.stumm) } else { Tat::Stumm(!g.stumm) })), b.regler(if mikro { Regler::Mikro } else { Regler::Laut }, 0.0..=1.0, 0.01, l, App::prozent(l))].spacing(8).align_y(Center).into() };
        let (g, wahl) = feld(&x.ausgaben, &x.ausgabe, Feld::Ausgabe);
        match g { None => aus.push(b.karte(vec![b.zeile_mit(Some(zeichen::STUMM), t("Kein Lautsprecher gefunden"), t("Lautsprecher oder Kopfhörer anschliessen"), space(), None)])),
            Some(g) => {
                let mut v = vec![b.zeile("Ausgabe", t("Lautsprecher oder Kopfhörer"), wahl), b.zeile("Lautstärke", if g.stumm { t("Stumm") } else { "" }, laut(g, false))];
                if let Some(l) = g.balance { v.push(b.zeile("Balance", t("Links gegen rechts"), b.regler(Regler::Balance, -1.0..=1.0, 0.05, l, balancename(l)))) }
                if let Some(k) = x.karten.iter().find(|k| Some(k.nr) == g.karte) { let a = k.anordnungen(); if !a.is_empty() {
                    let jetzt = a.iter().position(|p| p.1 == k.profil); let viele = jetzt.map_or(2, |i| a[i].0); v.push(b.zeile_breit("Lautsprecher-Anordnung", t("Wie viele Lautsprecher angeschlossen sind"), b.segmente(a.into_iter().map(|(n, p)| (kern::klang::anordnungsname(n), Message::Tat(Tat::Betriebsart(k.nr, p)))).collect(), jetzt)));
                    // Ehrlich sagen, wenn die Leitung weniger überträgt, als gewählt ist
                    if viele as usize > g.kanaele.len() { v.push(b.zeile_mit(Some(zeichen::INFO), t("Dieser Ausgang überträgt nur Stereo"), t("Für alle Lautsprecher oben bei „Ausgabe“ die Lautsprecher-Buchsen wählen. S/PDIF und Kopfhörer haben zwei Kanäle."), space(), None)) }
                } } aus.push(b.karte(v)); aus.push(self.lautsprecher(b, g)) } }
        let (g, wahl) = feld(&x.eingaben, &x.eingabe, Feld::Eingabe);
        aus.push(match g { None => b.karte(vec![b.zeile_mit(Some(zeichen::MIKRO_AUS), t("Kein Mikrofon gefunden"), "", space(), None)]), Some(g) => b.karte(vec![b.zeile("Mikrofon", "", wahl), b.zeile("Mikrofonpegel", if g.stumm { t("Stumm") } else { "" }, laut(g, true)),
            b.zeile("Aufnahmeprobe", t("Drei Sekunden sprechen, danach hören Sie sich selbst"), if self.warten.iter().any(|w| w == "mikroprobe") { b.haupt("Läuft …", None) } else { b.knopf("Aufnehmen", Message::Tat(Tat::Mikroprobe(g.id.clone()))) })]) });
        aus.extend(self.d.aussehen.as_ref().map(|a| self.klaenge(b, &a.klaenge, &x.ausgabe)));
        let apps = if x.apps.is_empty() { vec![b.zeile_mit(None, t("Gerade spielt keine App Ton ab"), t("Sobald Musik oder ein Video läuft, erscheint die App hier"), space(), None)] } else { x.apps.iter().map(|a| { let l = if a.stumm { 0.0 } else { a.laut }; b.zeile_bild(self.appbild(b, &a.symbol, 28.0), a.name.as_str(), if a.stumm { t("Stumm") } else { "" }, row![b.zeichenknopf(App::zeichen_ton(a.stumm, false), Message::Tat(Tat::AppStumm(a.nr, !a.stumm))), b.regler(Regler::TonApp(a.nr), 0.0..=1.0, 0.01, l, App::prozent(l))].spacing(8).align_y(Center)) }).collect() };
        aus.push(column![b.ueberschrift("Lautstärke je App"), b.karte(apps)].spacing(6).into());
        if !x.karten.is_empty() { aus.push(column![b.ueberschrift("Geräte und Betriebsart"), b.karte(x.karten.iter().map(|k| b.zeile_mit(None, k.name.as_str(), "", b.wahl(Feld::Betriebsart(k.nr), k.profile.iter().find(|p| p.0 == k.profil).map_or("", |p| p.1.as_str())), None)).collect())].spacing(6).into()) }
        aus
    }
    /// Ein Schalter für alles; darunter, wer es genauer will, mit Probe zu jeder Gruppe
    fn klaenge<'a>(&'a self, b: Bau, k: &'a kern::einstellungen::Klaenge, ausgang: &str) -> El<'a> {
        use kern::{einstellungen::Klaenge, klaenge::Klang}; let um = |f: fn(&mut Klaenge)| { let mut n = k.clone(); f(&mut n); Message::Tat(Tat::Klaenge(n)) };
        let mut v = vec![b.zeile("Systemklänge", t("Kurze Klänge beim Anmelden, bei Geräten und Mitteilungen"), b.schalter(k.an, um(|k| k.an = !k.an)))];
        if k.an {
            v.push(b.zeile("Lautstärke der Klänge", t("Zusätzlich zur Lautstärke oben"), b.regler(Regler::Klang, 0.05..=1.0, 0.05, k.laut as f32 / 100.0, App::prozent(k.laut as f32 / 100.0))));
            for (titel, unter, an, m, probe) in [("Anmelden und Abmelden", "Begrüssung und Abschied", k.anmelden, um(|k| k.anmelden = !k.anmelden), Klang::Anmelden), ("Geräte anstecken und entfernen", "USB-Stick, Festplatte, Maus und alles andere am USB", k.geraete, um(|k| k.geraete = !k.geraete), Klang::Eingesteckt), ("Mitteilungen und Warnungen", "Bei „Nicht stören“ und über einem Vollbild klingen nur Warnungen", k.mitteilungen, um(|k| k.mitteilungen = !k.mitteilungen), Klang::Hinweis)] {
                v.push(b.zeile(titel, t(unter), row![b.knopf("Anhören", Message::Tat(Tat::Klangprobe(probe, ausgang.into()))), b.schalter(an, m)].spacing(14).align_y(Center)));
            }
        } b.karte(v)
    }
    /// Jeder Lautsprecher an seinem Platz im Raum, von vorne nach hinten; Klick spielt einen Ton nur dort
    fn lautsprecher<'a>(&'a self, b: Bau, g: &'a Tonweg) -> El<'a> {
        let laeuft = |w: &str| self.warten.iter().any(|x| x == w); let ton = |nur| Message::Tat(Tat::Testton { ziel: g.id.clone(), kanaele: g.kanaele.clone(), nur }); let alle = if laeuft("ton") { b.haupt("Spielt …", None) } else { b.knopf("Alle nacheinander", ton(None)) }; let mut v = vec![b.zeile("Lautsprecher testen", t("Zeigt, ob jeder am richtigen Platz steht"), alle)];
        let knopf = |k: &str| g.kanaele.iter().position(|x| *x == k).map(|i| -> El<'a> { let n = crate::daten::kanalname(k); if laeuft(&format!("ton{i}")) { b.haupt(n, None) } else { b.knopf(n, ton(Some(i))) } });
        let mut c = Column::new().spacing(8).align_x(Center); let mut da = false; for r in crate::daten::LAUTSPRECHERPLAETZE { let k: Vec<El> = r.iter().filter_map(|k| knopf(k)).collect(); if !k.is_empty() { da = true; c = c.push(b.knoepfe(k)) } } if let Some(k) = knopf(crate::daten::MONO) { da = true; c = c.push(k) }
        if da { v.push(container(c).width(Fill).center_x(Fill).padding([14, 20]).into()) } b.karte(v)
    }
    fn aussehen<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> Vec<El<'a>> {
        let neu = self.text_neu.unwrap_or(x.text); let gleich = neu == x.text; let punkt = 15.0 * neu as f32 / x.text.max(1) as f32;
        // Die Probe zeigt die Grösse, wie sie nach dem Anwenden sein wird
        let probe: El = container(b.txt(t("So gross wird der Text"), punkt).wrapping(text::Wrapping::None)).width(Fill).height(46).center_y(46).clip(true).into(); let mut k = vec![]; if x.text != 100 { k.push(b.knopf("Zurücksetzen", Message::Tat(Tat::Textgroesse(100)))) } k.push(b.haupt("Anwenden", (!gleich).then_some(Message::TextAnwenden)));
        let probe: El = if b.eng { column![probe, b.knoepfe(k)].spacing(8).into() } else { row![probe, b.knoepfe(k)].spacing(14).align_y(Center).into() };
        let schrift = vec![b.zeile_breit("Textgrösse", t("Für Desktop, Menüs und alle Programme"), b.regler(Regler::Text, 90.0..=200.0, 5.0, neu as f32, App::prozent(neu as f32 / 100.0))), container(probe).padding([8, 20]).width(Fill).into(),
            b.geht_zu("Schrift und Symbole", t("Schriftart und Grösse für jeden Bereich einzeln"), zeichen::SCHRIFT, Message::Zu(Seite::Schriften))];
        let modus = b.karte(vec![b.zeile_breit("Hell oder dunkel", t("Jedes Design gibt es hell und dunkel"), b.segmente(vec![("Hell", Message::Tat(Tat::Dunkel(false))), ("Dunkel", Message::Tat(Tat::Dunkel(true)))], Some(x.dunkel as usize))),
            b.zeile("Hintergrundbild mitwechseln", t("Zu jedem Design gehört ein Bild. Haben Sie ein eigenes ausgewählt, bleibt es immer"), b.schalter(x.design_bild, Message::Tat(Tat::DesignBild(!x.design_bild)))),
            b.zeile("Schwarze Titelleiste", t(if x.dunkel { "Der dunkle Modus hat schon dunkle Titelleisten" } else { "Nur die obere Leiste der Fenster, der Rest bleibt hell" }), b.schalter(x.titelleiste, Message::Tat(Tat::Titelleiste(!x.titelleiste)))),
            b.zeile("Glas", t(if x.weich { "Leisten, Menüs und Karten lassen den Hintergrund weich durchscheinen. Fensterinhalte bleiben deckend" } else { "Diese Grafikausgabe kann nicht weichzeichnen. Bis es geht, bleibt alles deckend" }), b.schalter(x.glas, Message::Tat(Tat::Glas(!x.glas))))]);
        // Dieselbe Rechnung wie im Fensterrahmen: nie niedriger als die Titelschrift
        let (tu, to) = x.titelgrenzen(); let th = x.titelhoch(x.titelhoehe); let hoehe = |n: u32| Message::Tat(Tat::Titelhoehe(n.clamp(tu, to)));
        let genau: El = row![b.regler(Regler::Titelhoehe, tu as f32..=to as f32, 1.0, th as f32, String::new()), b.schrittfeld(self.hoehe_text.as_deref().unwrap_or(&th.to_string()), (th > tu).then(|| hoehe(th - 1)), (th < to).then(|| hoehe(th + 1)), Message::TitelText)].spacing(14).align_y(Center).into();
        let mut titel = vec![b.zeile_breit("Höhe der Fenstertitel", if x.titelhoehe == 0 { t("Knöpfe und Symbol wachsen und schrumpfen mit").to_string() } else { tf("Eigene Höhe, Standard wäre {n}", &[("{n}", &x.titelhoch(0).to_string())]) }, genau)];
        if x.titelhoehe != 0 { titel.push(b.zeile_mit(None, t("Standardhöhe"), t("Fenstertitel wieder so hoch wie am Anfang"), b.knopf("Zurücksetzen", Message::Tat(Tat::Titelhoehe(0))), None)) }
        vec![column![b.ueberschrift("Design"), self.designs(b, x)].spacing(6).into(), modus, column![b.ueberschrift("Symbole"), self.symbolsaetze(b, x)].spacing(6).into(), column![b.ueberschrift("Ordnerfarbe"), self.ordnerfarben(b, x)].spacing(6).into(), b.karte(titel), column![b.ueberschrift("Text und Symbole"), b.karte(schrift)].spacing(6).into(), column![b.ueberschrift("Hintergrundbild"), self.galerie(b, x)].spacing(6).into(),
            b.karte(vec![b.zeile_breit("Animationen", t("Tempo in Fenstern, Menüs und Desktop"), b.segmente(TEMPO.into_iter().zip(Tempo::ALLE).map(|(s, w)| (s, Message::Tat(Tat::Tempo(w)))).collect(), Tempo::ALLE.iter().position(|w| *w == x.tempo))),
                b.zeile_breit("Mauszeiger", "", b.segmente(["Dunkel", "Weiss", "Blau", "Violett", "Orange"].into_iter().zip(0..).map(|(s, n)| (s, Message::Tat(Tat::Mauszeiger(n)))).collect(), x.zeiger.map(usize::from))),
                b.zeile_breit("Zeigergrösse", "", b.segmente(["Normal", "Gross", "Sehr gross"].into_iter().zip(0..).map(|(s, n)| (s, Message::Tat(Tat::Zeigergroesse(n)))).collect(), Some(x.zeigergroesse as usize)))])]
    }
    fn schriften<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> Vec<El<'a>> {
        let schrift = Schriftort::ALLE.into_iter().map(|o| { let art = &o.aus(&x.schriften).art; let da = schrift_da(self, art); let p = x.schriftgroesse(o); let (u, m) = o.grenzen();
            let font = Font { weight: if o == Schriftort::Titel { iced::font::Weight::Medium } else { iced::font::Weight::Normal }, ..match da { Some(n) => Font::with_name(n), None if o == Schriftort::Code => CODE, None => FIGTREE } };
            // Solange die Liste noch gelesen wird, steht der gespeicherte Name da; danach nur, was es wirklich gibt
            let name = match da { Some(n) => n.to_string(), None if self.schriftarten.is_empty() && !art.is_empty() => art.clone(), None => tf("Standard ({n})", &[("{n}", o.standard())]) };
            // Erst mit der Liste kennt der Zeichner alle Schriften richtig
            let probe: Option<El> = (!self.schriftarten.is_empty()).then(|| b.matt(t("So sieht der Text aus"), 14.0 * p as f32 / 100.0).font(font).wrapping(text::Wrapping::None).into()); let probe: El = container(probe.unwrap_or_else(|| space().into())).height(24).center_y(24).clip(true).into(); let g = |p: u32| Message::Tat(Tat::SchriftGroesse(o, p));
            let rechts: El = row![b.wahl(Feld::Schrift(o), name), b.schrittwerk(App::prozent(p as f32 / 100.0), (p > u).then(|| g(((p - 1) / 10 * 10).max(u))), (p < m).then(|| g((p / 10 * 10 + 10).min(m))))].spacing(10).align_y(Center).into();
            if b.eng { column![b.zeile_frei(None, t(o.name()), Some(probe), space(), Some(o.name())), container(rechts).padding(iced::Padding { left: 20.0, right: 20.0, bottom: 12.0, top: 0.0 })].into() } else { b.zeile_frei(None, t(o.name()), Some(probe), rechts, Some(o.name())) } }).collect();
        let stufen = |o: Ort, jetzt: Option<Symbolgroesse>| { let v = [("Klein", Symbolgroesse::Klein), ("Mittel", Symbolgroesse::Mittel), ("Gross", Symbolgroesse::Gross)]; b.segmente(v.iter().map(|(s, g)| (*s, Message::Tat(Tat::Symbole(o, *g)))).collect(), v.iter().position(|g| Some(g.1) == jetzt)) };
        let menue = MENUE.iter().find(|m| m.1 == x.menue).map(|m| m.0);
        let symbole = vec![b.zeile_breit("Symbole in der Taskleiste", "", stufen(Ort::Leiste, Some(x.leiste))), b.zeile_breit("Symbole im Infobereich", t("Kleine Symbole rechts in der Taskleiste"), stufen(Ort::Info, Some(x.info))),
            b.zeile_breit("Symbole im Startmenü", if menue.is_none() { t("Eigene Grösse aus „Startmenü einrichten“") } else { "" }, stufen(Ort::Menue, menue)), b.zeile_breit("Symbole auf dem Desktop", "", stufen(Ort::Desktop, Some(x.desktop))),
            b.zeile_breit("Symbole in Dateien", t(if x.dateien.is_none() { "Eigene Grösse aus dem Programm „Dateien“" } else { "Gilt beim nächsten Öffnen von „Dateien“" }), stufen(Ort::Dateien, x.dateien))];
        // Dieselben Grenzen und dieselbe Rechnung wie im Desktop
        let e = kern::einstellungen::Einstellungen { leiste_hoehe: x.leistenhoehe, leiste_symbole: x.leiste, ..Default::default() }; let (hu, ho) = kern::einstellungen::Einstellungen::LEISTE_HOEHE; let h = e.leiste_hoch().round() as u32; let hoehe = |n: u32| Message::Tat(Tat::Leistenhoehe(n.clamp(hu, ho)));
        let genau: El = row![b.regler(Regler::Leistenhoehe, hu as f32..=ho as f32, 1.0, h as f32, String::new()), b.schrittfeld(self.hoehe_text.as_deref().unwrap_or(&h.to_string()), (h > hu).then(|| hoehe(h - 1)), (h < ho).then(|| hoehe(h + 1)), Message::HoeheText)].spacing(14).align_y(Center).into();
        let mut leiste = vec![b.zeile_breit("Höhe der Taskleiste", if x.leistenhoehe == 0 { t("Passend zu den Symbolen").to_string() } else { tf("Eigene Höhe, passend wären {n}", &[("{n}", &e.leiste_passend().to_string())]) }, genau)];
        if x.leistenhoehe != 0 { leiste.push(b.zeile_mit(None, t("Passend zu den Symbolen"), t("Die Höhe folgt wieder der Symbolgrösse"), b.knopf("Zurücksetzen", Message::Tat(Tat::Leistenhoehe(0))), None)) }
        let wo = |v: &[(&'static str, Seitenlage)], jetzt: Seitenlage, f: fn(Seitenlage) -> Tat| b.segmente(v.iter().map(|(s, l)| (*s, Message::Tat(f(*l)))).collect(), v.iter().position(|w| w.1 == jetzt));
        leiste.push(b.zeile("Schwebende Taskleiste", t("Runde Ecken und etwas Luft zum Rand; berührt ein Fenster sie, legt sie sich an"), b.schalter(x.schwebend, Message::Tat(Tat::Schweben(!x.schwebend)))));
        leiste.push(b.zeile_breit("Symbole anordnen", t("Das Startmenü zieht mit"), wo(&[("Links", Seitenlage::Links), ("Mitte", Seitenlage::Mitte)], x.leistenlage, Tat::Leistenlage)));
        leiste.push(b.zeile_breit("Startmenü öffnen", t("Wo das Menü am Bildschirm erscheint"), wo(&[("Links", Seitenlage::Links), ("Mitte", Seitenlage::Mitte), ("Rechts", Seitenlage::Rechts)], x.menuelage, Tat::Menuelage)));
        let mut v = vec![column![b.ueberschrift("Schrift"), b.karte(schrift), b.hinweis(t("Zählt zusätzlich zur Textgrösse. Manche Programme zeigen die neue Schrift erst beim nächsten Öffnen."))].spacing(6).into(), column![b.ueberschrift("Symbolgrösse"), b.karte(symbole)].spacing(6).into(), column![b.ueberschrift("Taskleiste"), b.karte(leiste)].spacing(6).into()];
        if !x.schriften_ab_werk() { v.push(b.karte(vec![b.zeile_breit("Alles auf Standard", t("Schrift, Symbole und Taskleiste auf dieser Seite"), b.knopf("Zurücksetzen", Message::Tat(Tat::SchriftenAbWerk)))])) } v
    }
    /// Bild mit Namen darunter; der dicke Rand ist ein Kasten im Kasten, so bleiben alle vier Ecken gleich rund
    fn kachel<'a>(&self, b: Bau, breit: f32, name: &'a str, bild: El<'a>, an: bool, m: Message) -> El<'a> {
        let f = b.f; let mut zeile = row![container(b.txt(name, 13.0).font(if an { halbfett() } else { stil::schrift() }).wrapping(text::Wrapping::None)).width(Fill).clip(true)].spacing(4).align_y(Center); if an { zeile = zeile.push(zeichen::linie(zeichen::HAKEN, 16.0, f.akzent)) }
        Halt::neu(container(column![bild, container(zeile.height(18)).padding([6, 8])]).width(Fill).style(move |_| stil::voll(f.karte, 10.0)), move |z| Aussehen { grund: if an { f.akzent } else if z.drueber { stil::misch(f.linie, f.akzent, 0.5) } else { f.linie }, linie: Color::TRANSPARENT, text: f.text, radius: 13.0 }, f.akzent).fokus(b.an).druck(m).breite(breit).rand(KACHELRING).into()
    }
    /// Kleines Bild, oben rund; solange es noch gelesen wird, eine Fläche in `ersatz`
    fn foto<'a>(&'a self, p: &str, (w, h): (f32, f32), da: f32, ersatz: Color) -> El<'a> {
        match self.bilder.get(p) { Some(Some(i)) => image(i.clone()).width(w).height(h).content_fit(iced::ContentFit::Cover).opacity(da).into(), _ => container(space().width(w).height(h)).style(move |_| container::Style { background: Some(ersatz.into()), border: iced::Border { radius: iced::border::top(10), ..Default::default() }, ..Default::default() }).into() }
    }
    /// Spalten, Breite einer Kachel und Masse ihres Bildes
    fn raster(platz: f32, mindestens: f32) -> (usize, f32, (f32, f32)) {
        let n = (((platz + KACHELLUECKE) / (mindestens + KACHELLUECKE)) as usize).clamp(1, 4); let breit = ((platz - (n - 1) as f32 * KACHELLUECKE) / n as f32).floor(); let w = breit - 2.0 * KACHELRING; (n, breit, (w, (w * 9.0 / 16.0).round()))
    }
    fn reihen<'a>(v: Vec<El<'a>>, n: usize) -> Column<'a, Message> { let mut c = Column::new().spacing(KACHELLUECKE); let mut v = v.into_iter().peekable(); while v.peek().is_some() { c = c.push(Row::with_children(v.by_ref().take(n)).spacing(KACHELLUECKE)) } c }
    /// Die Designs mit echter Vorschau in ihren Farben. Ein Klick stellt sofort um
    fn designs<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> El<'a> {
        let (n, breit, mass) = Self::raster(self.inhaltsbreite(), 180.0); let bilder = kern::designs::ALLE.iter().enumerate().map(|(i, d)| {
            let s = d.satz(x.dunkel); let bild = stack![self.foto(x.designbilder.get(i).map_or("", |b| &b[x.dunkel as usize]), mass, b.f.da, stil::deck(stil::rgb(s.weich), b.f.da)), zeichen::designfenster(s, !d.grund(), mass, b.f.da)];
            self.kachel(b, breit, t(d.name), bild.into(), x.design == d.id, Message::Tat(Tat::Design(d.id))) }).collect(); Self::reihen(bilder, n).into()
    }
    /// Bunte Bilder nebeneinander auf einer ruhigen Fläche, oben rund wie die Kachel
    fn symbolfeld<'a>(b: Bau, breit: f32, grund: Color, bilder: Vec<&'static [u8]>, px: f32) -> El<'a> {
        let r = Row::with_children(bilder.into_iter().map(|d| zeichen::farbig(d, px, b.f.da))).spacing(8); container(r).width(breit - 2.0 * KACHELRING).height(px + 28.0).center_x(breit - 2.0 * KACHELRING).center_y(px + 28.0).clip(true).style(move |_| container::Style { background: Some(grund.into()), border: iced::Border { radius: iced::border::top(10), ..Default::default() }, ..Default::default() }).into()
    }
    /// Beide Symbolsätze mit echten Bildern, die Ordner schon in der Farbe, die danach gilt
    fn symbolsaetze<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> El<'a> {
        const PX: f32 = 40.0; let platz = self.inhaltsbreite(); let breit = ((platz - KACHELLUECKE) / 2.0).floor(); let n = (((breit - 16.0) / (PX + 8.0)) as usize).clamp(3, 7); let jetzt = x.symbolwahl().satz;
        Self::reihen(symbole::Satz::ALLE.into_iter().map(|s| { let w = symbole::Wahl::aus(s.id(), &x.ordnerfarbe, &x.design);
            let v = [("thema", "folder"), ("schale", "photos"), ("schale", "mail"), ("schale", "cal"), ("schale", "music"), ("schale", "set"), ("thema", "user-trash-full")].into_iter().take(n).filter_map(|(g, i)| w.suchen(g, i)).collect();
            self.kachel(b, breit, t(s.name()), Self::symbolfeld(b, breit, b.f.sanft, v, PX), s == jetzt, Message::Tat(Tat::Symbolsatz(s))) }).collect(), 2).into()
    }
    /// „Passend zum Design“ und alle Farben. Klassisch Modern kennt nur zwei Fassungen: jeder Ordner in der Farbe seiner Art, oder alle blau
    fn ordnerfarben<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> El<'a> {
        let w = x.symbolwahl(); let klassisch = w.satz == symbole::Satz::Klassisch; let n = if klassisch { 2 } else { 3 }; let breit = ((self.inhaltsbreite() - (n - 1) as f32 * KACHELLUECKE) / n as f32).floor(); let eigene = if klassisch { w.farbe } else { symbole::Farbe::finden(&x.ordnerfarbe) };
        let kachel = |name: &'static str, f: Option<symbole::Farbe>| { let v = symbole::Wahl::aus(w.satz.id(), f.map_or(symbole::PASSEND, |f| f.id()), &x.design);
            // Bei „passend“ liegt der Ton des Designs darunter
            let grund = if f.is_none() && !klassisch { stil::misch(b.f.sanft, b.f.akzent, 0.16) } else { b.f.sanft }; let namen: &[&str] = if klassisch { &["folder", "folder-music", "folder-pictures", "folder-download"] } else { &["folder", "user-home", "folder-music"] };
            let px = 44.0; let da = (((breit - 16.0) / (px + 8.0)) as usize).clamp(1, namen.len()); self.kachel(b, breit, t(name), Self::symbolfeld(b, breit, grund, namen[..da].iter().filter_map(|n| v.suchen("thema", n)).collect(), px), eigene == f, Message::Tat(Tat::Ordnerfarbe(f))) };
        let mut v = vec![kachel(if klassisch { "Je nach Art" } else { "Passend zum Design" }, None)]; v.extend(symbole::Farbe::ALLE.into_iter().filter(|f| !klassisch || *f == symbole::Farbe::Blau).map(|f| kachel(f.name(), Some(f)))); Self::reihen(v, n).into()
    }
    /// Kacheln: alle Bilder des Systems (Standard zuerst), die gezeichneten Berge, das eigene Bild. Darüber steht, wofür der nächste Klick gilt und was heute eingestellt ist
    fn galerie<'a>(&'a self, b: Bau, x: &'a crate::daten::Aussehen) -> El<'a> {
        use kern::hintergrund::{Ziel, eigenes, einsetzen, im_dunkeln}; const RAND: f32 = 14.0; let f = b.f; let ziel = self.bildziel; let (n, breit, (bb, bh)) = Self::raster(self.inhaltsbreite() - 2.0 * RAND - 2.0, 170.0);
        let kachel = |name: &'a str, bild: El<'a>, an: bool, m: Message| self.kachel(b, breit, name, bild, an, m); let foto = |p: &str| self.foto(p, (bb, bh), f.da, f.sanft); let (hell, dunkel) = (x.bild.as_str(), im_dunkeln(&x.bild, &x.bild_dunkel));
        let datei = |p: &'a str| std::path::Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p); let fremd = |p: &str| !p.is_empty() && !x.bilder.iter().any(|h| h.hell == p || h.dunkel == p);
        let name = |p: &'a str| -> &'a str { if p.is_empty() { t("Berge, gezeichnet") } else { x.bilder.iter().find(|h| h.hell == p || h.dunkel == p).map_or_else(|| datei(p), |h| h.name.as_str()) } };
        let setze = |h: &str, d: &str| { let [hell, dunkel] = einsetzen(ziel, [&x.bild, &x.bild_dunkel], h, d); Message::Tat(Tat::Bild { hell, dunkel }) };
        let hat = |h: &str, d: &str| match ziel { Ziel::Beide => hell == h && dunkel == im_dunkeln(h, d), Ziel::Hell => hell == h, Ziel::Dunkel => dunkel == im_dunkeln(h, d) };
        // Gezeigt wird, was man danach sieht: bei „Nur dunkel“ das dunkle Bild, auch wenn es draussen gerade hell ist
        let nacht = match ziel { Ziel::Beide => x.dunkel, Ziel::Hell => false, Ziel::Dunkel => true };
        let mut v: Vec<El<'a>> = x.bilder.iter().map(|h| kachel(&h.name, foto(h.vorschau(nacht)), hat(&h.hell, &h.dunkel), setze(&h.hell, &h.dunkel))).collect();
        // Die Berge zeichnet der Desktop je nach Modus selbst, die gibt es nur für beides zusammen
        if ziel == Ziel::Beide { v.push(kachel(t("Berge, gezeichnet"), zeichen::berge(f, bb, bh), hell.is_empty() && dunkel.is_empty(), setze("", ""))) }
        let leer = || -> El<'a> { container(zeichen::linie(zeichen::PLUS, 28.0, f.akzent)).width(bb).height(bh).center_x(bb).center_y(bh).style(move |_| container::Style { background: Some(f.sanft.into()), border: iced::Border { radius: iced::border::top(10), ..Default::default() }, ..Default::default() }).into() };
        let mein = [if nacht { dunkel } else { hell }, if nacht { hell } else { dunkel }].into_iter().take(if ziel == Ziel::Beide { 2 } else { 1 }).find(|p| fremd(p));
        v.push(kachel(mein.map_or(t("Eigenes Bild auswählen"), datei), mein.map_or_else(leer, foto), mein.is_some_and(|p| ziel != Ziel::Beide || hell == dunkel && p == hell), Message::Tat(Tat::BildWaehlen(ziel))));
        let heute = if name(hell) == name(dunkel) && (hell == dunkel || !eigenes(hell)) { tf("Jetzt: {bild}", &[("{bild}", name(hell))]) } else { tf("Hell: {hell}, dunkel: {dunkel}", &[("{hell}", name(hell)), ("{dunkel}", name(dunkel))]) };
        let wofuer = b.zeile_breit("Bild gilt für", heute, b.segmente([("Hell und dunkel", Ziel::Beide), ("Nur hell", Ziel::Hell), ("Nur dunkel", Ziel::Dunkel)].map(|(s, z)| (s, Message::Bildziel(z))).to_vec(), Some(ziel as usize)));
        column![b.karte(vec![wofuer]), container(Self::reihen(v, n)).padding(RAND).center_x(Fill).style(move |_| stil::karte(f))].spacing(6).into()
    }
    fn geraete<'a>(&'a self, b: Bau, x: &'a Geraete) -> Vec<El<'a>> {
        let blau: El = match x.bluetooth { Some(an) => b.geht_zu("Bluetooth", if !an { t("Aus").to_string() } else if x.verbunden.is_empty() { t("An").into() } else { x.verbunden.join(", ") }, zeichen::BLAUZAHN, Message::Zu(Seite::Bluetooth)), None => b.zeile_mit(Some(zeichen::BLAUZAHN), t("Bluetooth"), t("Dieser PC hat kein Bluetooth"), space(), Some("Bluetooth")) };
        let handy = b.geht_zu("Handy", if x.handys.is_empty() { t("Dateien senden, Mitteilungen sehen, klingeln lassen").to_string() } else { x.handys.join(", ") }, zeichen::HANDY, Message::Zu(Seite::Handy));
        let mut z = vec![blau, handy, b.geht_zu("Maus und Touchpad", t("Tempo, Haupttaste, Scrollen"), zeichen::MAUS, Message::Zu(Seite::Maus)), b.geht_zu("Tastatur", x.belegung.as_str(), zeichen::TASTEN, Message::Zu(Seite::Tastatur))];
        z.push(b.geht_zu("Drucker", match &x.drucker { None => t("Der Druckdienst antwortet nicht").to_string(), Some(d) if d.is_empty() => t("Noch kein Drucker eingerichtet").into(), Some(d) => d.join(", ") }, zeichen::DRUCKER, Message::Zu(Seite::Drucker))); vec![b.karte(z)]
    }
    fn bluetooth<'a>(&'a self, b: Bau, x: &'a Bluetooth) -> Vec<El<'a>> {
        if !x.da { return vec![b.karte(vec![b.zeile_mit(Some(zeichen::BLAUZAHN), t("Dieser PC hat kein Bluetooth"), "", space(), None)])] } let laeuft = |g: &BtGeraet| self.warten.contains(&g.pfad);
        let mut aus = vec![b.karte(vec![b.zeile("Bluetooth", if x.an { t("Kopfhörer, Mäuse, Tastaturen und Handys verbinden") } else { t("Aus") }, b.schalter(x.an, Message::Tat(Tat::BtAn(!x.an))))])]; if !x.an { return aus }
        let (alt, neu): (Vec<&BtGeraet>, Vec<&BtGeraet>) = x.geraete.iter().partition(|g| g.gekoppelt);
        if !alt.is_empty() { aus.push(b.gruppe(t("Meine Geräte"), alt.into_iter().map(|g| { let unter = if laeuft(g) { t("Einen Augenblick …").to_string() } else if g.verbunden { match g.akku { Some(p) => format!("{} · {} {p} %", t("Verbunden"), t("Akku")), None => t("Verbunden").into() } } else { t("Nicht verbunden").into() }; b.zeile_mit(Some(g.art.zeichen()), g.name.as_str(), unter, b.knoepfe(vec![b.knopf("Vergessen", Message::Tat(Tat::BtWeg(g.pfad.clone()))), if g.verbunden { b.knopf("Trennen", Message::Tat(Tat::BtVerbinden(g.pfad.clone(), false))) } else { b.haupt("Verbinden", (!laeuft(g)).then(|| Message::Tat(Tat::BtVerbinden(g.pfad.clone(), true)))) }]), None) }).collect())) }
        aus.push(b.gruppe(t("In der Nähe"), if neu.is_empty() { vec![b.zeile_mit(Some(zeichen::LUPE), t("Suche läuft …"), t("Das Gerät einschalten und in den Kopplungsmodus versetzen"), space(), None)] } else { neu.into_iter().map(|g| b.zeile_mit(Some(g.art.zeichen()), g.name.as_str(), if laeuft(g) { t("Wird gekoppelt …") } else { "" }, b.haupt("Koppeln", (!laeuft(g)).then(|| Message::Tat(Tat::BtKoppeln(g.pfad.clone())))), None)).collect() })); aus
    }
    fn handy<'a>(&'a self, b: Bau, x: &'a Handyseite) -> Vec<El<'a>> {
        static CODE: std::sync::LazyLock<Option<image::Handle>> = std::sync::LazyLock::new(|| crate::netzseite::strichbild(crate::dienste::handy::APP));
        if !x.da { return vec![b.karte(vec![b.zeile_mit(Some(zeichen::HANDY), t("KDE Connect ist nicht installiert"), t("Das Programm verbindet PC und Handy. Es steht in Sui-Software bereit"), space(), None)])] }
        let tat = |g: &Telefon, h: Handytat| Message::Tat(Tat::Handy(g.id.clone(), h)); let laeuft = |s: &str| self.warten.iter().any(|w| w == s); let bild = |g: &Telefon| match g.art { Telefonart::Handy => zeichen::HANDY, Telefonart::Tablet => zeichen::TABLET, Telefonart::Pc => zeichen::PC };
        // Der Code steht gross darunter: Man vergleicht ihn mit dem Handy in der Hand
        let frage = |g: &'a Telefon| -> El<'a> { let dort = g.frage == Frage::Dort; let mut k = vec![]; if dort { k.push(b.knopf("Ablehnen", tat(g, Handytat::Nein))); k.push(b.haupt("Koppeln", (!laeuft(&g.id)).then(|| tat(g, Handytat::Ja)))) } else { k.push(b.knopf("Abbrechen", tat(g, Handytat::Nein))) }
            let unten = row![container(b.txt(g.code.as_str(), 24.0).font(halbfett())).width(Fill), b.knoepfe(k)].spacing(14).align_y(Center);
            column![b.zeile_mit(Some(bild(g)), g.name.as_str(), t(if dort { "Möchte sich koppeln. Nur zustimmen, wenn dort derselbe Code steht" } else { "Steht auf dem Handy derselbe Code? Dann dort zustimmen" }), space(), None), container(unten).padding(iced::Padding { left: 54.0, right: 20.0, bottom: 14.0, top: 0.0 })].into() };
        let mut aus: Vec<El> = vec![]; let (eigene, neu): (Vec<&Telefon>, Vec<&Telefon>) = x.geraete.iter().partition(|g| g.gekoppelt);
        for g in eigene {
            let unter = if !g.da { t("Nicht erreichbar. Ist es eingeschaltet und im gleichen Netz?").to_string() } else { let mut s = t("Verbunden").to_string(); if let Some(p) = g.akku { s += &format!(" · {} {p} %", t("Akku")); if g.laedt { s += &format!(", {}", t("lädt")) } } s };
            let mut z = vec![b.zeile_mit(Some(bild(g)), g.name.as_str(), unter, b.gefahr("Entkoppeln", tat(g, Handytat::Weg)), None)]; let nein = || b.stand(false, t("Auf dem Handy erlauben"));
            if g.da {
                z.push(b.zeile("Datei senden", t("Liegt danach auf dem Handy bei den Downloads"), if !g.senden { nein() } else if laeuft(&format!("{} datei", g.id)) { b.still("Auswählen") } else { b.knopf("Auswählen", tat(g, Handytat::Datei)) }));
                z.push(b.zeile("Handy durchsuchen", t("Fotos und Dateien des Handys in „Dateien“ öffnen"), if !g.ordner { nein() } else if laeuft(&format!("{} ordner", g.id)) { b.still("Wird geöffnet …") } else { b.knopf("Öffnen", tat(g, Handytat::Ordner)) }));
                z.push(b.zeile("Klingeln lassen", t("Hilft beim Suchen, auch wenn es auf lautlos steht"), if g.klingeln { b.knopf("Klingeln", tat(g, Handytat::Klingeln)) } else { nein() }));
            }
            z.push(b.zeile("Mitteilungen vom Handy", t("Erscheinen auch auf diesem PC"), b.schalter(g.mitteilungen, tat(g, Handytat::Mitteilungen(!g.mitteilungen)))));
            z.push(b.zeile("Zwischenablage teilen", t(if g.ablage { "Alles Kopierte geht sofort ans Handy, auch kopierte Passwörter" } else { "Aus: Kopiertes bleibt auf diesem PC. Ein: Es geht sofort ans Handy, auch kopierte Passwörter" }), b.schalter(g.ablage, tat(g, Handytat::Ablage(!g.ablage))))); aus.push(b.karte(z));
        }
        aus.push(b.gruppe(t("In der Nähe"), if neu.is_empty() { vec![b.zeile_mit(Some(zeichen::LUPE), t("Suche läuft …"), t("Handy und PC müssen im gleichen Netz sein, auf dem Handy KDE Connect öffnen"), space(), None)] } else { neu.into_iter().map(|g| if g.frage != Frage::Keine { frage(g) } else { b.zeile_mit(Some(bild(g)), g.name.as_str(), "", b.haupt("Koppeln", (!laeuft(&g.id)).then(|| tat(g, Handytat::Koppeln))), None) }).collect() }));
        let code: El = match CODE.as_ref() { Some(h) => container(image(h.clone()).width(112).height(112).filter_method(image::FilterMethod::Nearest)).into(), None => space().into() };
        aus.push(b.gruppe(t("App fürs Handy"), vec![b.zeile_mit(None, "KDE Connect", t("Gratis für Android und iPhone. Den Code mit der Kamera des Handys scannen, oder im Play Store, bei F-Droid oder im App Store nach „KDE Connect“ suchen."), code, None)]));
        aus.push(b.hinweis(tf("Dieser PC heisst auf dem Handy „{n}“. Alles geht direkt von Gerät zu Gerät, nichts läuft übers Internet.", &[("{n}", &x.pc)]))); aus
    }
    fn maus<'a>(&'a self, b: Bau, x: &'a Zeiger2) -> Vec<El<'a>> {
        let mut aus = vec![]; let art = |pad: bool, z: &Zeiger| { let mut v: Vec<El> = vec![]; let ja = |was: &'static str, an: bool| Message::Tat(Tat::Zeiger { pad, was, wert: Wert::Ja(an) }); let (rt, rr) = if pad { (Regler::PadTempo, Regler::PadRad) } else { (Regler::MausTempo, Regler::MausRad) };
            if let Some(w) = z.tempo { v.push(b.zeile_breit("Zeigertempo", "", b.regler(rt, -1.0..=1.0, 0.05, w as f32, tempo(w)))) } if let Some(w) = z.rad { v.push(b.zeile_breit("Scrolltempo", "", b.regler(rr, 0.2..=3.0, 0.1, w as f32, format!("{w:.1}×").replace('.', if kern::sprache::kuerzel() == "en" { "." } else { "," })))) }
            if let Some(w) = z.links { v.push(b.zeile_breit("Haupttaste", t("Für Linkshänder die rechte Taste wählen"), b.segmente(vec![("Links", ja("leftHanded", false)), ("Rechts", ja("leftHanded", true))], Some(w as usize)))) }
            if let Some(w) = z.tippen { v.push(b.zeile("Tippen zum Klicken", "", b.schalter(w, ja("tapToClick", !w)))) } if let Some(w) = z.ruhe { v.push(b.zeile("Beim Schreiben sperren", t("Verhindert Klicks mit dem Handballen"), b.schalter(w, ja("disableWhileTyping", !w)))) }
            if let Some(w) = z.natuerlich { v.push(b.zeile("Natürlich scrollen", t("Der Inhalt folgt den Fingern wie am Handy"), b.schalter(w, ja("naturalScroll", !w)))) } v };
        for (pad, z, n) in [(false, &x.maus, "Maus"), (true, &x.pad, "Touchpad")] { if z.da { aus.push(b.gruppe(t(n), art(pad, z))) } } if aus.is_empty() { aus.push(b.karte(vec![b.zeile_mit(Some(zeichen::MAUS), t("Keine Maus gefunden"), "", space(), None)])) } aus
    }
    fn tastatur<'a>(&'a self, b: Bau, x: &'a Tastatur) -> Vec<El<'a>> {
        let mut z: Vec<El> = x.gewaehlt.iter().enumerate().map(|(i, g)| { let mut k = vec![b.wahl(Feld::Belegung(i), g.name.as_str())]; if x.gewaehlt.len() > 1 { let mut v = x.gewaehlt.clone(); v.remove(i); k.push(b.knopf("Entfernen", Message::Tat(Tat::Belegungen(v)))) } b.zeile_mit(None, if i == 0 { t("Belegung").to_string() } else { format!("{} {}", t("Belegung"), i + 1) }, if i == 0 && x.gewaehlt.len() > 1 { t("Wechseln mit Windows-Taste + Alt + K") } else { "" }, b.knoepfe(k), None) }).collect();
        if x.gewaehlt.len() < 4 { z.push(b.zeile("Belegung hinzufügen", t("Um zwischen mehreren Sprachen zu wechseln"), b.wahl(Feld::BelegungNeu, t("Auswählen")))) }
        let mut w = vec![]; if let Some(an) = x.numlock { w.push(b.zeile("Ziffernblock einschalten", t("Numlock ist gleich nach dem Einschalten an, auch für das Laufwerkspasswort"), b.schalter(an, Message::Tat(Tat::Numlock(!an))))) }
        w.push(b.zeile_breit("Wiederholung", t("Wenn eine Taste gedrückt bleibt"), b.segmente(vec![("Langsam", Message::Tat(Tat::Tastentempo(0))), ("Normal", Message::Tat(Tat::Tastentempo(1))), ("Schnell", Message::Tat(Tat::Tastentempo(2)))], Some(x.tempo as usize)))); vec![b.karte(z), b.karte(w), b.hinweis(t("Gilt nach der Anmeldung. Beim Start und für das Passwort der Festplatte bleibt die Belegung aus der Installation."))]
    }
    fn apps<'a>(&'a self, b: Bau, x: &'a Apps) -> Vec<El<'a>> {
        let standard = x.standard.iter().enumerate().filter(|(_, s)| !s.0.is_empty()).map(|(i, (_, j))| b.zeile(AUFGABEN[i].name, "", b.wahl_app(Feld::App(i), j.as_ref().map(|j| self.appbild(b, &j.symbol, 24.0)), j.as_ref().map_or(t("Auswählen"), |j| j.name.as_str())))).collect();
        let mut z: Vec<El> = x.start.iter().map(|s| b.zeile_bild(self.appbild(b, &s.symbol, 28.0), s.name.as_str(), "", b.knoepfe(vec![b.knopf("Entfernen", Message::Tat(Tat::StartWeg(s.datei.clone()))), b.schalter(s.an, Message::Tat(Tat::StartAn(s.datei.clone(), !s.an)))]))).collect();
        z.push(b.zeile_mit(None, t("App hinzufügen"), t("Öffnet sich nach jeder Anmeldung von selbst"), b.wahl(Feld::StartNeu, t("Auswählen")), Some("Beim Anmelden starten"))); let mut aus = vec![b.gruppe(t("Öffnen mit"), standard), b.gruppe(t("Beim Anmelden starten"), z)];
        if let Some(a) = &self.d.aussehen { aus.push(b.karte(vec![b.zeile("Übersicht im Terminal", t("Zeigt beim Öffnen Angaben zu PC und System"), b.schalter(a.uebersicht, Message::Tat(Tat::Uebersicht(!a.uebersicht))))])) } aus
    }
    fn sicherheit<'a>(&'a self, b: Bau, x: &'a Sicherheit) -> Vec<El<'a>> {
        let f = b.f; let kopf = row![crate::benutzerseite::kopf(&b, self.gesicht(&x.bild), &x.name, &x.benutzer, 56.0), column![b.txt(x.name.as_str(), 18.0).font(halbfett()), b.matt(t("Bild, Name und weitere Benutzer"), 13.5)].spacing(2).width(Fill), zeichen::linie(zeichen::RECHTS, 16.0, f.matt)].spacing(16).align_y(Center);
        let kopf = Halt::neu(kopf, move |z| Aussehen { grund: if z.gedrueckt { f.sanft } else if z.drueber { deck(f.sanft, 0.5) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 11.0 }, f.akzent).fokus(b.an).druck(Message::Zu(Seite::Benutzer)).breite(Fill).rand([16, 20]);
        let mut z: Vec<El> = vec![kopf.into(), b.zeile("Passwort", t("Für Anmeldung, Sperrbildschirm und Änderungen am System"), b.knopf("Passwort ändern", Message::Oeffnen(Dialog::Passwort { alt: Geheim::default(), neu: Geheim::default(), noch: Geheim::default(), laeuft: false, fehler: None })))]; let mut finger = None;
        match x.finger { Finger::KeinSensor => z.push(b.zeile("Fingerabdruck", t("Kein Fingerabdrucksensor gefunden"), b.stand(false, t("Nicht verfügbar")))), Finger::An => finger = Some(self.fingerzeilen(b, x)), art => z.push(b.zeile("Fingerabdruck", t(if art == Finger::Fehlt { "Sensor gefunden. Das Programm dazu wird beim Einrichten installiert" } else { "Anmelden mit dem Finger, das Passwort geht weiterhin" }), b.knopf("Einrichten", self.finger_dazu()))) }
        if let Some(s) = x.schluessel { z.push(if s.gesperrt { b.zeile("Sicherheitsschlüssel", t("Sein Fingerabdruck ist gesperrt. Die PIN gibt ihn wieder frei."), b.haupt("Freigeben", Some(Message::Oeffnen(Dialog::SchluesselPin { pin: Geheim::default(), laeuft: false, fehler: None })))) } else { b.zeile("Sicherheitsschlüssel", t("Öffnet die Festplatte beim Start, das Passwort geht weiterhin"), b.stand(s.da, t(if s.da { "Bereit" } else { "Nicht eingesteckt" }))) }) }
        z.push(b.zeile("Bildschirm sperren nach", t("Wenn niemand am PC ist"), b.wahl(Feld::Sperre, minuten(x.sperre))));
        let ja = |an: bool, ja: &'static str, nein: &'static str| b.stand(an, t(if an { ja } else { nein })); let mut s = vec![b.geht_zu("Firewall", t(if x.firewall { "Aktiv. Weist Verbindungen von aussen ab" } else { "Ausgeschaltet" }), zeichen::VPN, Message::Zu(Seite::Firewall))]; if let Some(x) = &x.schutz { s.extend(self.schutzzeilen(b, x)) } if let Some(w) = &x.werbung { s.push(b.zeile("Werbung und Tracker sperren", werbestand(w), b.schalter(w.an, Message::Tat(Tat::Werbeschutz(!w.an))))) } if let Some(l) = x.laufwerk { s.push(b.zeile("Festplatte", t("Verschlüsselt sind die Daten auch bei Diebstahl sicher"), ja(l, "Verschlüsselt", "Nicht verschlüsselt"))) } if let Some(l) = x.secureboot { s.push(b.zeile("Secure Boot", t("Beim Start läuft nur geprüfte Software"), ja(l, "Aktiv", "Aus"))) }
        let mut aus = vec![b.karte(z)]; aus.extend(finger); aus.push(column![b.ueberschrift("Schutz dieses PCs"), b.karte(s)].spacing(8).into()); aus
    }
    /// Jeder gespeicherte Finger mit eigener Zeile
    fn fingerzeilen<'a>(&'a self, b: Bau, x: &'a Sicherheit) -> El<'a> {
        let weg = |n: Option<usize>| Message::Oeffnen(Dialog::FingerWeg(n)); let mut z: Vec<El> = vec![];
        match &x.fingerliste {
            Some(v) => { for i in v { z.push(b.zeile_mit(Some(zeichen::FINGER), t(NAMEN[*i]), "", b.knopf("Löschen", weg(Some(*i))), None)) }
                if v.len() < NAMEN.len() { z.push(b.zeile("Finger hinzufügen", t("Jeder gespeicherte Finger gilt überall gleich, das Passwort geht weiterhin"), b.knopf("Einlernen", self.finger_dazu()))) } if v.len() > 1 { z.push(b.zeile("Alle Finger löschen", t("Danach geht die Anmeldung wieder nur mit dem Passwort."), b.gefahr("Alle löschen", weg(None)))) } }
            None => z.push(b.zeile_mit(Some(zeichen::FINGER), t("Eingerichtet. Das Passwort geht weiterhin."), t("Der Sensor antwortet gerade nicht"), b.gefahr("Alle löschen", weg(None)), None)),
        }
        column![b.ueberschrift("Fingerabdruck"), b.karte(z)].spacing(8).into()
    }
    fn system<'a>(&'a self, b: Bau, x: &'a System) -> Vec<El<'a>> {
        let mut aus = vec![b.karte(vec![b.zeile("Name des Geräts", x.modell.as_str(), row![b.txt(x.name.as_str(), 15.0), b.knopf("Umbenennen", Message::Oeffnen(Dialog::Name { text: x.name.clone() }))].spacing(14).align_y(Center))])];
        let mut z = vec![b.geht_zu("Datum und Sprache", t("Uhr, Zeitzone, Sprache, Region"), zeichen::UHR, Message::Zu(Seite::Zeit)), b.geht_zu("Über diesen PC", t("Hardware, Version, Speicherplatz"), zeichen::INFO, Message::Zu(Seite::Info)), b.geht_zu("Wiederherstellung", t("Zu einem früheren Zustand des Systems zurückkehren"), zeichen::NEU, Message::Zu(Seite::Wiederherstellung))]; let ueber = b.geht_zu("Über SuisseTux", t("Herkunft, Lizenz und Hinweise zur Nutzung"), zeichen::SEITE, Message::Tat(Tat::Ueber)); if x.updates { z.push(b.zeile_mit(Some(zeichen::HOCH), t("Updates"), t("System und Apps aktualisieren in Sui-Software"), b.knopf("Öffnen", Message::Tat(Tat::Updates)), Some("Updates"))); if let Some(a) = &self.d.aussehen { z.push(b.zeile_mit(Some(zeichen::GLOCKE), t("An Updates erinnern"), t(if a.erinnern { "Meldet neue Updates und fragt beim Ausschalten, ob sie gleich eingespielt werden sollen" } else { "Ausgeschaltet: Updates werden nicht gemeldet, und der PC schaltet ohne Nachfrage aus" }), b.schalter(a.erinnern, Message::Tat(Tat::Erinnern(!a.erinnern))), Some("An Updates erinnern"))) } } z.push(ueber); aus.push(b.karte(z)); aus
    }
    fn energie<'a>(&'a self, b: Bau, x: &'a Energie) -> Vec<El<'a>> {
        let mut aus = vec![]; let mut oben: Vec<El> = vec![];
        if let Some(an) = x.blockiert.filter(|an| *an || x.etwas()) { oben.push(b.zeile_mit(Some(zeichen::TASSE), t("Energiesparen blockieren"), t("Bildschirm und PC bleiben an, bis Sie es ausschalten oder sich abmelden"), b.schalter(an, Message::Tat(Tat::Blockieren(!an))), Some("Energiesparen blockieren"))) }
        for (n, g) in &x.durch { oben.push(b.zeile_mit(None, tf("{n} blockiert gerade", &[("{n}", n)]), g.as_str(), space(), None)) } if !oben.is_empty() { aus.push(b.karte(oben)) }
        let p: Vec<(&'static str, &'static str)> = [("power-saver", "Sparen"), ("balanced", "Ausgewogen"), ("performance", "Höchste")].into_iter().filter(|p| x.leistungen.iter().any(|l| l == p.0)).collect();
        if p.len() > 1 { let jetzt = p.iter().position(|p| p.0 == x.leistung); aus.push(b.karte(vec![b.zeile_breit("Leistung", t("Sparen ist leiser, die höchste schneller"), b.segmente(p.into_iter().map(|(k, n)| (n, Message::Tat(Tat::Leistung(k.into())))).collect(), jetzt))])) }
        let zeiten = |akku: bool, z: &Zeiten| { let mut v = vec![b.zeile("Bildschirm abdunkeln nach", "", b.wahl(Feld::Dunkler(akku), minuten(z.dunkler))), b.zeile("Bildschirm aus nach", "", b.wahl(Feld::Aus(akku), minuten(z.aus)))]; if x.kann_standby { v.push(b.zeile("Standby nach", t("Spart Strom, offene Apps bleiben offen"), b.wahl(Feld::Standby(akku), minuten(z.standby)))) } v };
        if let Some(z) = &x.akku { aus.push(b.gruppe(match x.akku_stand { Some(p) => format!("{} ({p} %)", t("Mit Akku")), None => t("Mit Akku").into() }, zeiten(true, z))) } aus.push(b.gruppe(if x.akku.is_some() { t("Am Netz") } else { t("Wenn niemand am PC ist") }, zeiten(false, &x.netz)));
        let mut z = vec![b.zeile("Ein-/Aus-Taste", t("Was beim kurzen Drücken geschieht"), b.wahl(Feld::Einschalttaste, tun_name(x.taste)))];
        if let Some((n, a)) = x.deckel { z.push(b.zeile("Deckel schliessen am Netz", "", b.wahl(Feld::Deckel(false), tun_name(n)))); if x.akku.is_some() { z.push(b.zeile("Deckel schliessen mit Akku", "", b.wahl(Feld::Deckel(true), tun_name(a)))) } z.push(b.zeile("Mit externem Bildschirm wach bleiben", t("Auch wenn der Deckel zu ist"), b.schalter(x.deckel_wach, Message::Tat(Tat::DeckelWach(!x.deckel_wach))))) }
        aus.push(b.gruppe(if x.deckel.is_some() { t("Taste und Deckel") } else { t("Taste am Gehäuse") }, z));
        if x.akku.is_some() { let mut z = vec![b.zeile("Warnen ab", t("Mitteilung, wenn der Akku bald leer ist"), b.wahl(Feld::AkkuNiedrig, format!("{} %", x.niedrig))), b.zeile("Bei fast leerem Akku", tf("Ab {n} %", &[("{n}", &x.kritisch_ab.to_string())]), b.wahl(Feld::AkkuKritisch, tun_name(x.kritisch)))];
            if let Some((an, p)) = x.schonen { z.push(b.zeile("Akku schonen", tf("Lädt nur bis {n} %, der Akku hält so über Jahre länger", &[("{n}", &p.to_string())]), b.schalter(an, Message::Tat(Tat::AkkuSchonen(!an))))) } aus.push(b.gruppe(t("Akku"), z)) } aus
    }
    fn zeit<'a>(&'a self, b: Bau, x: &'a Zeit) -> Vec<El<'a>> {
        let jetzt = chrono::Local::now(); let mut z = vec![]; let uhr = format!("{} · {}", jetzt.format("%d.%m.%Y"), jetzt.format("%H:%M"));
        if x.kann_auto { z.push(b.zeile("Uhr automatisch stellen", uhr.clone(), b.schalter(x.auto, Message::Tat(Tat::ZeitAuto(!x.auto))))) } if !x.auto || !x.kann_auto { z.push(b.zeile_mit(None, t("Datum und Uhrzeit"), if x.kann_auto { String::new() } else { uhr }, b.knopf("Uhr stellen", Message::Oeffnen(Dialog::Uhr { datum: jetzt.format("%d.%m.%Y").to_string(), zeit: jetzt.format("%H:%M").to_string(), fehler: false })), None)) }
        z.push(b.zeile("Zeitzone", "", b.wahl(Feld::Zone, x.zonen.iter().find(|z| z.0 == x.zone).map_or_else(|| x.zone.clone(), |z| z.1.clone())))); let name = |v: &'a [(String, String)], k: &str| v.iter().find(|s| s.0 == k).map_or(k.to_string(), |s| s.1.clone());
        let mut s = vec![self.sprachzeile(b, x), b.zeile("Region", t("Schreibweise von Datum, Zahlen und Geld"), b.wahl(Feld::Region, name(&x.regionen, &x.region))), b.zeile_breit("Masseinheiten", "", b.segmente(vec![("Meter und Celsius", Message::Tat(Tat::Metrisch(true))), ("Zoll und Fahrenheit", Message::Tat(Tat::Metrisch(false)))], Some(!x.metrisch as usize)))];
        if x.neu_anmelden && self.d.sprachlauf.is_none() { s.insert(0, b.zeile_mit(Some(zeichen::INFO), t("Gilt nach dem Abmelden"), t("Offene Arbeiten vorher speichern"), b.haupt("Jetzt abmelden", Some(Message::Oeffnen(Dialog::Abmelden))), None)) } vec![b.karte(z), b.karte(s)]
    }
    /// Während des Wechsels steht hier, wie weit er ist
    fn sprachzeile<'a>(&'a self, b: Bau, x: &'a Zeit) -> El<'a> {
        let name = |k: &str| x.sprachen.iter().find(|s| s.0 == k).map_or(k.to_string(), |s| s.1.clone()); let Some(l) = &self.d.sprachlauf else { return b.zeile("Sprache", t("Fehlende Sprachen werden aus dem Internet geholt"), b.wahl(Feld::Sprache, name(&x.sprache))) };
        let (was, p) = match l.schritt { Schritt::Laden => (t("Sprache wird heruntergeladen …"), l.prozent as f32 * 0.4), Schritt::Einspielen => (t("Sprache wird installiert …"), 40.0 + l.prozent as f32 * 0.3), Schritt::Anpassen => (t("Startbild und Programme werden angepasst, das dauert etwa eine Minute"), 85.0) }; let f = b.f;
        let balken = container(iced::widget::progress_bar(0.0..=100.0, p).girth(8).style(move |_| iced::widget::progress_bar::Style { background: stil::misch(f.linie, f.matt, 0.15).into(), bar: f.akzent.into(), border: iced::Border { radius: 4.0.into(), ..Default::default() } })).width(240);
        b.zeile("Sprache", was, column![b.txt(name(&l.ziel), 14.5), balken].spacing(8))
    }
    fn info<'a>(&'a self, b: Bau, x: &'a Info) -> Vec<El<'a>> {
        let f = b.f; let z = x.zeilen.iter().map(|(k, w)| container(row![container(b.matt(t(k), 14.5)).width(Length::FillPortion(2)), container(b.txt(w.as_str(), 14.5)).width(Length::FillPortion(5))].spacing(16)).padding([11, 20]).width(Fill).into()).collect(); let (voll, ganz) = x.platz; let p = if ganz > 0 { voll as f32 / ganz as f32 } else { 0.0 };
        let balken = iced::widget::progress_bar(0.0..=1.0, p).girth(10).style(move |_| iced::widget::progress_bar::Style { background: stil::misch(f.linie, f.matt, 0.15).into(), bar: if p > 0.92 { f.gefahr } else { f.akzent }.into(), border: iced::Border { radius: 5.0.into(), ..Default::default() } });
        vec![b.karte(z), b.karte(vec![container(column![row![container(b.txt(t("Speicherplatz"), 15.0).font(mittel())).width(Fill), b.matt(tf("{a} von {b} belegt", &[("{a}", &platz(voll)), ("{b}", &platz(ganz))]), 14.0)], balken].spacing(12)).padding([16, 20]).into()]), row![b.knopf("Angaben kopieren", Message::Kopieren)].into()].into_iter().chain(x.mehr.then(|| b.karte(vec![b.geht_zu("Alles über die Hardware", t("Temperaturen, Lüfter, Auslastung und Laufwerke in Sui-Systeminfo"), zeichen::INFO, Message::Tat(Tat::Systeminfo("uebersicht"))), b.geht_zu("Laufende Programme", t("Was gerade läuft und bremst, mit „Beenden“"), zeichen::PC, Message::Tat(Tat::Systeminfo("programme")))]))).collect()
    }

    /// Links der Sensor, der sich füllt, rechts was gerade zu tun ist; im schmalen Fenster untereinander
    fn fingerkarte<'a>(&'a self, finger: usize, lage: &'a Lage, b: &Bau) -> (String, El<'a>, Vec<El<'a>>) {
        let weiterer = self.gespeicherte_finger().iter().any(|i| *i != finger); let f = b.f; let breit = self.breite >= 720.0; let name = t(NAMEN.get(finger).copied().unwrap_or(NAMEN[0])); let zu = || b.knopf("Abbrechen", Message::DialogZu); let wahl = || -> El<'a> { column![b.txt(t("Diesen Finger einlernen"), 14.5).font(mittel()), b.wahl(Feld::Finger, name)].spacing(8).into() };
        let (titel, rechts, knoepfe): (&'static str, El, Vec<El>) = match lage {
            Lage::Wahl => (if weiterer { "Weiteren Finger einlernen" } else { "Mit dem Finger anmelden?" }, column![b.matt(t(if weiterer { "Praktisch, falls ein Finger einmal nass oder verletzt ist." } else if self.d.sicherheit.as_ref().is_some_and(|s| s.laufwerk == Some(false)) { "Nach dem Einschalten meldet Sie der Finger am Desktop an. Für gespeicherte Passwörter kann einmal Ihr Anmeldepasswort nötig sein." } else { "Beim Einschalten bleibt alles wie gewohnt. Danach öffnet der Finger den Desktop." }), 14.5), wahl(), text(t("Das Passwort funktioniert immer, auch ohne Sensor.")).size(stil::px(14.0)).font(mittel()).color(f.gut)].spacing(20).into(), vec![zu(), b.haupt("Einlernen", Some(Message::DialogOk))]),
            Lage::Passwort => ("Fingerabdruck einrichten", b.matt(t("Zuerst das Passwort im anderen Fenster bestätigen."), 14.5).into(), vec![b.haupt("Einlernen", None)]),
            Lage::Paket(s, p) => ("Fingerabdruck einrichten", column![b.txt(format!("{} {p} %", t(if *s == Schritt::Laden { "Wird geladen" } else { "Wird installiert" })), 17.0).font(halbfett()), b.matt(t("Nur beim ersten Mal nötig, dauert bis zu einer Minute."), 14.5)].spacing(8).into(), vec![b.haupt("Einlernen", None)]),
            Lage::Laeuft { nr, von, hinweis, .. } => ("Finger einlernen", column![b.matt(name, 14.5), b.txt(if *von == 0 { t("Bereit").into() } else { tf("{a} von {b} Berührungen", &[("{a}", &nr.to_string()), ("{b}", &von.to_string())]) }, 22.0).font(halbfett()), b.txt(t(hinweis), 15.5)].spacing(10).into(), vec![zu()]),
            Lage::Fertig => ("Der Finger ist eingelernt", column![b.matt(name, 14.5), b.txt(t(if weiterer { "Er gilt ab sofort gleich wie die anderen." } else { "Beim nächsten Start einmal mit dem Passwort anmelden, danach genügt der Finger." }), 15.5), text(t("Das Passwort funktioniert immer, auch ohne Sensor.")).size(stil::px(14.0)).font(mittel()).color(f.gut)].spacing(14).into(), vec![b.knopf("Weiteren Finger einlernen", self.finger_dazu()), b.haupt("Fertig", Some(Message::DialogOk))]),
            Lage::Fehler(e) => ("Das hat nicht geklappt", column![text(t(e)).size(stil::px(15.5)).color(f.gefahr), wahl()].spacing(20).into(), vec![zu(), b.haupt("Noch einmal versuchen", Some(Message::DialogOk))]),
        };
        let bild = finger::bild(f, lage, if breit { 290.0 } else { 170.0 }, self.jetzt, self.bewegt());
        (t(titel).into(), if breit { row![bild, container(rechts).width(Fill)].spacing(28).align_y(Center).into() } else { column![container(bild).center_x(Fill), rechts].spacing(18).into() }, knoepfe)
    }
    fn dialogkarte<'a>(&'a self, d: &'a Dialog, f: stil::Farben) -> El<'a> {
        let b = Bau { f, an: self.wahl.is_none(), tempo: self.tempo, schmal: true, eng: true, hervor: None }; let zu = || b.knopf("Abbrechen", Message::DialogZu);
        let feld = |i: usize, platzhalter: &'static str, w: &'a str, geheim: bool| -> El<'a> { let e = text_input("", w).on_input(move |s| Message::Eingabe(i, Geheim(s))).on_submit(Message::DialogOk).secure(geheim).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); column![b.matt(t(platzhalter), 13.0), if i == 0 { e.id(EINGABE) } else { e }].spacing(5).into() };
        let (titel, mitte, knoepfe): (String, El, Vec<El>) = match d {
            Dialog::Behalten { bis } => { let s = bis.saturating_duration_since(self.jetzt).as_secs_f32().ceil() as u32; (t("So behalten?").into(), b.matt(tf("Ohne Antwort gilt in {n} Sekunden wieder die alte Einstellung.", &[("{n}", &s.to_string())]), 14.5).into(), vec![b.knopf("Zurück zur alten", Message::DialogZu), b.haupt("Behalten", Some(Message::Behalten))]) }
            Dialog::Passwort { alt, neu, noch, laeuft, fehler } => { let mut s = Column::new().spacing(14).push(feld(0, "Bisheriges Passwort", &alt.0, true)).push(feld(1, "Neues Passwort", &neu.0, true)).push(feld(2, "Neues Passwort wiederholen", &noch.0, true)); if let Some(e) = fehler { s = s.push(text(t(e)).size(stil::px(14.0)).color(f.gefahr)) } s = s.push(b.matt(t("Das Passwort der verschlüsselten Festplatte ändert sich dadurch nicht."), 13.0));
                (t("Passwort ändern").into(), s.into(), vec![zu(), b.haupt(if *laeuft { "Wird geändert …" } else { "Ändern" }, (!laeuft).then_some(Message::DialogOk))]) }
            Dialog::SchluesselPin { pin, laeuft, fehler } => { let mut s = Column::new().spacing(14).push(feld(0, "PIN des Sicherheitsschlüssels", &pin.0, true)); if let Some(e) = fehler { s = s.push(text(t(e)).size(stil::px(14.0)).color(f.gefahr)) }
                let uebrig = self.d.sicherheit.as_ref().and_then(|x| x.schluessel).and_then(|x| x.pin_uebrig); s = s.push(b.matt(uebrig.map_or(t("Die PIN wurde beim Einrichten des Schlüssels festgelegt.").into(), |n| tf("Die PIN wurde beim Einrichten des Schlüssels festgelegt. Noch {n} Versuche, danach sperrt er sich für immer.", &[("{n}", &n.to_string())])), 13.0));
                (t("Fingerabdruck wieder freigeben").into(), s.into(), vec![zu(), b.haupt(if *laeuft { "Wird geprüft …" } else { "Freigeben" }, (!laeuft && pin.0.chars().count() >= 4).then_some(Message::DialogOk))]) }
            Dialog::Brieftasche => (t("Gespeicherte Passwörter").into(), b.matt(t("WLAN-Schlüssel und Passwörter von Apps sind noch mit dem alten Passwort verschlossen. Am besten auch dort das neue Passwort setzen, sonst wird bei der nächsten Anmeldung danach gefragt."), 14.5).into(), vec![b.knopf("Später", Message::DialogZu), b.haupt("Auch dort ändern", Some(Message::DialogOk))]),
            Dialog::Name { text } => { let n = crate::dienste::system::netzname(text); (t("Gerät umbenennen").into(), column![feld(0, "Neuer Name", text, false), b.matt(if n.is_empty() { String::new() } else { tf("Im Netzwerk sichtbar als „{n}“", &[("{n}", &n)]) }, 13.0)].spacing(10).into(), vec![zu(), b.haupt("Umbenennen", (!n.is_empty()).then_some(Message::DialogOk))]) }
            Dialog::Uhr { datum, zeit, fehler } => { let mut s = Column::new().spacing(12).push(row![feld(0, "Datum", datum, false), feld(1, "Uhrzeit", zeit, false)].spacing(12)); if *fehler { s = s.push(text(t("Bitte so eingeben: 28.12.2026 und 14:05")).size(stil::px(14.0)).color(f.gefahr)) } (t("Uhr stellen").into(), s.into(), vec![zu(), b.haupt("Stellen", Some(Message::DialogOk))]) }
            Dialog::Wlan { name, wort } => (tf("Mit „{n}“ verbinden", &[("{n}", name)]), column![feld(0, "Passwort des Netzes", &wort.0, true), b.matt(t("Mindestens 8 Zeichen, steht oft auf dem Router"), 13.0)].spacing(10).into(), vec![zu(), b.haupt("Verbinden", wlan_wort_gut(&wort.0).then_some(Message::DialogOk))]),
            Dialog::Kopplung { name, code } => (tf("„{n}“ koppeln?", &[("{n}", name)]), match code { Some(c) => column![b.matt(t("Zeigt das Gerät dieselbe Zahl? Bei Tastaturen die Zahl dort eintippen und Enter drücken."), 14.5), container(b.txt(c.as_str(), 34.0).font(halbfett())).center_x(Fill)].spacing(16).into(), None => b.matt(t("Nur zustimmen, wenn es das eigene Gerät ist."), 14.5).into() }, vec![b.knopf("Nein", Message::DialogZu), b.haupt("Ja, koppeln", Some(Message::DialogOk))]),
            Dialog::Finger { finger, lage } => self.fingerkarte(*finger, lage, &b),
            Dialog::FingerWeg(n) => { let letzter = n.is_none() || self.gespeicherte_finger().len() < 2; (n.map_or(t("Alle Finger löschen?").into(), |i| tf("„{n}“ löschen?", &[("{n}", t(NAMEN[i.min(NAMEN.len() - 1)]))])), b.matt(t(if letzter { "Danach geht die Anmeldung wieder nur mit dem Passwort." } else { "Die anderen Finger und das Passwort gelten weiterhin." }), 14.5).into(), vec![zu(), b.gefahr("Löschen", Message::DialogOk)]) }
            Dialog::Benutzer(d) => self.benutzerdialog(d, b),
            Dialog::Abmelden => (t("Jetzt abmelden?").into(), b.matt(t("Alle offenen Apps werden geschlossen. Nicht Gespeichertes geht verloren."), 14.5).into(), vec![zu(), b.haupt("Abmelden", Some(Message::DialogOk))]),
            Dialog::VpnWeg { name, .. } => (tf("VPN „{n}“ entfernen?", &[("{n}", name)]), b.matt(t("Zum Wiederherstellen braucht es die WireGuard-Datei."), 14.5).into(), vec![zu(), b.gefahr("Entfernen", Message::DialogOk)]),
            Dialog::Verbindung(_) | Dialog::VerbWeg { .. } | Dialog::Hotspot { .. } | Dialog::WlanTeilen { .. } | Dialog::DruckerName { .. } | Dialog::DruckerWeg { .. } | Dialog::DruckerNeu { .. } | Dialog::Regel { .. } | Dialog::FirewallAbWerk | Dialog::StandNeu { .. } | Dialog::StandProbe { .. } | Dialog::StandWeg { .. } | Dialog::StandBehalten | Dialog::StandNeustart { .. } | Dialog::StandAlles { .. } => self.druckdialog(d, b).or_else(|| self.firewalldialog(d, b)).or_else(|| self.standdialog(d, b)).or_else(|| self.netzdialog(d, b)).unwrap_or_else(|| (String::new(), space().into(), vec![])),
        };
        // Kleine Fenster oder grosser Text: Die Mitte rollt, die Knöpfe bleiben sichtbar
        let mitte = if let Dialog::Benutzer(x) = d && x.hoch(self.breite) > self.hoehe { container(scrollable(container(mitte).padding(iced::Padding { top: 2.0, right: 14.0, bottom: 2.0, left: 2.0 })).style(stil::rollen(f)).width(Fill)).max_height((self.hoehe - 180.0).max(140.0)).into() } else { mitte };
        let mut s = Column::new().spacing(18).push(b.txt(titel, 20.0).font(halbfett())).push(mitte); if !knoepfe.is_empty() { s = s.push(row![space().width(Fill), b.knoepfe(knoepfe)]) } container(s).padding(26).width(if matches!(d, Dialog::Finger { .. } | Dialog::Verbindung(_)) || matches!(d, Dialog::Benutzer(f) if f.breit()) { 660.0_f32 } else { 460.0 }.min(self.breite - 40.0)).style(move |_| stil::schwebend(f)).into()
    }
}
/// -1 bis 1 als leicht lesbare Stufe 1 bis 11
fn tempo(w: f64) -> String { format!("{}", ((w + 1.0) * 5.0).round() as i32 + 1) }
fn balancename(l: f32) -> String { let p = (l.abs() * 100.0).round(); if p < 1.0 { t("Mitte").into() } else { format!("{} {p:.0}", if l < 0.0 { t("L") } else { t("R") }) } }
