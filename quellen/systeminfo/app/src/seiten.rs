// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Seiten nach dem Entwurf `design/quelle/Main.dc.html`; Masse und Abstände stammen von dort
use crate::{app::{App, INHALT, Message}, gesundheit, halt::{Aussehen, Halt}, programmseite, raster::raster, rollen, stil::{self, Farben, innen, klein, knapp, misch}, symbole, teile::*, zeichnung::{balken, kurve_gross, kurve_klein, ring}};
use daten::{bild::waerme, format, modell::*, texte::{t, tf}};
use iced::widget::{Column, column, container, image, row, scrollable, space, stack, text::Wrapping, tooltip};
use iced::{Alignment::{Center, End}, Border, Color, Element, Length::{Fill, FillPortion, Shrink}, Padding, border::Radius};

pub fn fenster(a: &App) -> Element<'_, Message> {
    let f = a.f.mit(a.blende()); let s = a.seite; let b = &a.bild;
    let inhalt: E = match s { Seite::Uebersicht => uebersicht(a, f), Seite::Prozessor => { let mut v = vec![]; if !b.kerne.is_empty() { v.push(kerne(a, f)) } detail(a, &b.prozessor, None, v, None, f) } Seite::Grafik => grafik(a, f), Seite::Speicher => { let mut v: Vec<E> = auslagerung(a, f).into_iter().collect(); v.extend(steckplaetze(a, f)); detail(a, &b.speicher, None, v, None, f) }, Seite::Netzwerk => netzwerk(a, f), Seite::Laufwerke => laufwerke(a, f), Seite::Programme => programmseite::seite(a, f), Seite::System | Seite::Mainboard | Seite::Usb | Seite::Firmware | Seite::Geraete => liste(a, f) };
    let rand = if a.schmal() { innen(20.0, 20.0, 24.0, 20.0) } else { innen(26.0, 32.0, 32.0, 32.0) }; debug_assert!(rand.left == a.rand());
    let rolle = scrollable(container(inhalt).padding(rand).width(Fill)).id(INHALT).width(Fill).height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8).scroller_width(8).margin(3))).style(stil::rollen(a.f));
    let grund = a.f.grund; let alles = row![leiste(a), container(rollen::weich(rolle, a.tempo, a.text)).width(Fill).height(Fill).style(move |_| stil::voll(grund, 0.0))];
    let c = a.f; let ganz: E = match &a.nachfrage { Some(p) => stack![alles, programmseite::dialog(p, a.f)].into(), None => alles.into() };
    auffrischen::auffrischen(ganz, t("Aktualisieren"), auffrischen::Farben { karte: c.karte, linie: c.linie, text: c.text, matt: c.matt, sanft: c.sanft }, stil::knapp(14.0), Message::Neu)
}
fn leiste(a: &App) -> E<'_> {
    let f = a.f; let schmal = a.schmal();
    let eintrag = |art: Art, name: &'static str, an: bool, m: Message| -> E<'_> {
        let strich = container(space()).width(3).height(klein(18.0)).style(move |_| stil::voll(if an { f.akzent } else { Color::TRANSPARENT }, 2.0)); let mut r = row![strich, space().width(klein(if schmal { 7.0 } else { 9.0 })), symbol(art, 26.0, f)].align_y(Center).height(klein(46.0)); if !schmal { r = r.push(space().width(klein(13.0))).push(tx(name, 15.0, if an { stil::halbfett() } else { stil::schrift() }, f.text).wrapping(Wrapping::None)) }
        let h = Halt::neu(r, move |z| Aussehen { grund: if an { f.sanft } else if z.drueber { misch(f.karte, f.sanft, 0.6) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }, f.akzent).druck(m).breite(Fill);
        if schmal { tooltip(h, container(tx(name, 14.0, stil::schrift(), f.text)).padding([klein(5.0), klein(10.0)]).style(move |_| stil::kasten(f.karte, f.linie, 8.0)), tooltip::Position::Right).gap(klein(6.0)).into() } else { h.into() }
    };
    let oben = Column::with_children(Seite::ALLE.map(|s| eintrag(s.art(), s.name(), s == a.seite, Message::Seite(s)))).spacing(3); let unten = eintrag("theme", if f.dunkel { t("Hell anzeigen") } else { t("Dunkel anzeigen") }, false, Message::Dunkel); // Französisch und Italienisch wären mit dem Namen der App breiter als die Leiste
    let k = kern::sprache::aktuell().kuerzel(); let ueber = eintrag("info", match k { "fr" => "À propos", "it" => "Informazioni", _ => herkunft::ueber("suisysteminfo", k) }, false, Message::Ueber);
    let spalte = column![scrollable(oben).height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::hidden())), unten, ueber].spacing(3).padding([klein(16.0), klein(10.0)]);
    row![container(spalte).width(a.leiste() - 1.0).height(Fill).style(move |_| stil::voll(f.karte, 0.0)), container(space()).width(1).height(Fill).style(move |_| stil::voll(f.linie, 0.0))].into()
}
fn wird_gelesen<'a>(f: Farben) -> E<'a> { tx(t("Wird gelesen …"), 16.0, stil::schrift(), f.matt).into() }

// ---- Übersicht ----
fn uebersicht(a: &App, f: Farben) -> E<'_> {
    let u = &a.bild.uebersicht; let breit = a.platz() >= 860.0; let bericht = if a.holt.is_some() { t("Wird erstellt …") } else if a.kopiert.is_some() { t("Bericht kopiert") } else { t("Bericht kopieren") };
    let name = column![tx(u.name.as_str(), 36.0, stil::fett(), f.text).line_height(1.15), container(tx(u.basis.as_str(), 16.0, stil::schrift(), f.matt)).padding(innen(6.0, 0.0, 16.0, 0.0)), knopf(bericht, a.holt.is_none().then_some(Message::BerichtHolen), f)].width(FillPortion(8));
    let mut links = column![].spacing(klein(9.0)); let mut rechts = column![].spacing(klein(9.0)).width(Fill).clip(true); for k in &u.kurz { links = links.push(tx(k.a.as_str(), 15.0, stil::schrift(), f.matt).wrapping(Wrapping::None)); rechts = rechts.push(wichtig(k.b.as_str(), 15.0, f).wrapping(Wrapping::None)) } let kurz = row![links, rechts].spacing(klein(22.0)).width(FillPortion(11));
    let kopf: E = if breit { row![titelbild(f), name, kurz].spacing(klein(34.0)).align_y(Center).into() } else { column![row![titelbild(f), name].spacing(klein(34.0)).align_y(Center), kurz].spacing(klein(16.0)).into() };
    let live = raster(u.live.iter().map(|k| livekarte(k, f)).collect(), 290.0, (14.0, 14.0));
    let paar = raster(vec![hauptlaufwerke(a, f), treiber_und_brett(a, f)], if a.platz() >= 754.0 { 300.0 } else { 9999.0 }, (14.0, 14.0)).anteile(&[613.0, 449.0]);
    column![container(kopf).padding(innen(4.0, 0.0, 8.0, 0.0)), live, paar, netzstreifen(a, f)].spacing(klein(18.0)).into()
}
fn livekarte<'a>(k: &'a Livekarte, f: Farben) -> E<'a> {
    let farbe = f.diagramm(k.farbe); let seite = match k.art { "cpu" => Seite::Prozessor, "gpu" => Seite::Grafik, _ => Seite::Speicher };
    let mut kopf = row![symbol(k.art, 40.0, f), column![wichtig(k.name.as_str(), 16.0, f), matt(k.modell.as_str(), f)].width(Fill)].spacing(klein(12.0)).align_y(Center); if let Some(l) = logo_klein(&k.marke, 70.0, f) { kopf = kopf.push(l) }
    let mitte = stack![ring(k.last.map(|l| l / 100.0), farbe, f, 112.0), container(column![zahl(&k.last.map_or("–".into(), format::prozent), 26.0, stil::fett(), f.text), tx(k.wort.as_str(), 13.0, stil::schrift(), f.matt)].align_x(Center)).center(klein(112.0))];
    let wert = |name: &'a str, (text, anteil): &'a (String, Option<f32>), c: Color| { let zeigt: E = if anteil.is_some() { zahl(text, 18.0, stil::halbfett(), f.text) } else { tx(text.as_str(), 14.0, stil::mittel(), f.matt).into() }; column![row![matt(name, f).width(Fill), zeigt].spacing(klein(8.0)).align_y(End).height(knapp(25.0)), balken(anteil.iter().map(|a| (*a, c)).collect(), 7.0, 0.0, f.sanft, true)].spacing(klein(6.0)) };
    let werte = column![wert(t("Temperatur"), &k.grad, f.warm), wert(&k.watt_wort, &k.watt, f.strom)].spacing(klein(14.0)).width(Fill);
    let mengen = container(Column::with_children(k.mengen.iter().map(|m| row![matt(m.a.as_str(), f).width(Fill), zahl(&m.b, 14.0, stil::halbfett(), f.text)].spacing(klein(8.0)).into())).spacing(klein(4.0))).padding(innen(0.0, 18.0, if k.mengen.is_empty() { 0.0 } else { 10.0 }, 18.0));
    karte_offen(column![container(kopf).padding(innen(16.0, 18.0, 4.0, 18.0)), container(row![mitte, werte].spacing(klein(20.0)).align_y(Center)).padding(innen(10.0, 18.0, 12.0, 18.0)), mengen, space().height(Fill), kurve_klein(&k.verlauf, k.max, farbe)], 1, Message::Seite(seite), f).into()
}
/// Belegung in Worten, auch wenn sie nicht zu messen ist
fn belegung(l: &Laufwerk) -> String {
    let gross = format::platz(l.gross); if l.leer { return t("Kein Medium").into() }
    if let Some(b) = l.belegt() { return tf("{b} von {g}", &[("{b}", &format::platz(b)), ("{g}", &gross)]) }
    tf(if l.teile.iter().any(|t| t.verschluesselt) { "{g}, gesperrt" } else { "{g}, nicht eingehängt" }, &[("{g}", &gross)])
}
fn farbe_von(nr: usize, l: &Laufwerk, i: usize, f: Farben) -> Color { let teil = &l.teile[i]; if teil.belegt.is_none() { f.diagramm(Farbe::Grau) } else { f.diagramm(FOLGE[(nr + l.teile.len() - 1 - i) % FOLGE.len()]) } }
fn hauptlaufwerke(a: &App, f: Farben) -> E<'_> {
    // Die eingebauten; ohne solche (etwa vom USB-Stick gestartet) alle
    let v = &a.bild.laufwerke; let fest: Vec<&Laufwerk> = v.iter().filter(|l| matches!(l.art, "nvme" | "ssd" | "hdd")).collect(); let fest = if fest.is_empty() { v.iter().collect() } else { fest }; let zeigt = fest.len().min(4); let mut kopf = row![titel(t("Laufwerke"), f).width(Fill)].align_y(Center); if v.len() > zeigt { kopf = kopf.push(matt(match v.len() - zeigt { 1 => t("1 weiteres").to_string(), n => tf("{n} weitere", &[("{n}", &n.to_string())]) }, f)) } let mut s = column![].spacing(klein(13.0));
    for (i, l) in fest.into_iter().take(zeigt).enumerate() {
        let c = f.diagramm(FOLGE[i % FOLGE.len()]); let teil = l.belegt().map(|b| (b as f32 / l.gross.max(1) as f32, c)); let grad = if let Waerme::Grad(g) = l.waerme { format::grad(g) } else { "–".into() };
        s = s.push(row![symbol(l.art, 38.0, f), column![row![wichtig(l.name.as_str(), 15.0, f).width(Fill), matt(belegung(l), f)].spacing(klein(12.0)), balken(teil.into_iter().collect(), 9.0, 0.0, f.sanft, false)].spacing(klein(6.0)).width(Fill), container(zahl(&grad, 15.0, stil::halbfett(), f.text)).width(knapp(52.0)).align_x(End)].spacing(klein(14.0)).align_y(Center))
    }
    if v.is_empty() { s = s.push(matt(t("Keine Laufwerke gefunden"), f)) } karte_offen(column![kopf, s].spacing(klein(12.0)), innen(16.0, 20.0, 18.0, 20.0), Message::Seite(Seite::Laufwerke), f).into()
}
fn treiber_und_brett(a: &App, f: Farben) -> E<'_> {
    let u = &a.bild.uebersicht; let tr = &u.treiber; let hat = !tr.fassung.is_empty(); let mut s = column![titel(if hat { t("Grafiktreiber und Mainboard") } else { "Mainboard" }, f)].spacing(klein(14.0));
    if hat { let mut r = row![].spacing(klein(16.0)).align_y(Center); if !tr.marke.is_empty() { r = r.push(marke(&tr.marke, (124.0, 66.0), 16.0, 8.0, f)) } s = s.push(Halt::neu(r.push(column![tx(tf("Treiber {t}", &[("{t}", &tr.fassung)]), 20.0, stil::fett(), f.text), matt(tr.modul.as_str(), f)].width(Fill)), move |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }, f.akzent).druck(Message::Seite(Seite::Grafik)).breite(Fill)) }
    for z in [&u.brett, &u.schutz] { if z.titel.is_empty() { continue } let mut r = row![symbol(z.art, 38.0, f), column![wichtig(z.titel.as_str(), 15.0, f), matt(z.unter.as_str(), f)].width(Fill)].spacing(klein(14.0)).align_y(Center); if let Some(l) = logo_klein(&z.marke, 70.0, f) { r = r.push(l) } s = s.push(Halt::neu(r, move |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }, f.akzent).druck(Message::Seite(Seite::Mainboard)).breite(Fill)) }
    karte(s, innen(16.0, 20.0, 18.0, 20.0), f).into()
}
fn netzstreifen(a: &App, f: Farben) -> E<'_> {
    let u = &a.bild.uebersicht; let n = &u.netz; let wert = |art, name: &'static str, w: &str| row![symbol(art, 30.0, f), matt(name, f), zahl(w, 18.0, stil::halbfett(), f.text)].spacing(klein(12.0)).align_y(Center);
    let links = row![symbol(n.art, 40.0, f), column![wichtig(n.titel.as_str(), 16.0, f), matt(n.unter.as_str(), f)].width(Fill)].spacing(klein(14.0)).align_y(Center); let (ab, auf) = (wert("down", t("Download"), &u.ab), wert("up", t("Upload"), &u.auf));
    let inhalt: E = if a.platz() >= 720.0 { row![links.width(FillPortion(4)), ab.width(FillPortion(3)), auf.width(FillPortion(3))].spacing(klein(28.0)).align_y(Center).into() } else { column![links, row![ab, auf].spacing(klein(28.0))].spacing(klein(12.0)).into() }; karte_offen(inhalt, [klein(14.0), klein(20.0)], Message::Seite(Seite::Netzwerk), f).into()
}

// ---- Prozessor, Grafikkarte, Arbeitsspeicher, Netzwerk ----
fn detail<'a>(a: &'a App, d: &'a Detail, rechts: Option<E<'a>>, dazwischen: Vec<E<'a>>, knopf: Option<E<'a>>, f: Farben) -> E<'a> {
    if d.kopf.titel.is_empty() { return wird_gelesen(f) } let mut s = column![kopf(&d.kopf, 104.0, rechts, a.platz() >= 940.0, f), raster(d.diagramme.iter().map(|k| kurvenkarte(k, f)).collect(), 270.0, (14.0, 14.0))].spacing(klein(18.0));
    if !d.jetzt.is_empty() { s = s.push(faktenkarte("Aktuelle Werte", &d.jetzt, None, f)) } for x in dazwischen { s = s.push(x) } if !d.fakten.is_empty() { s = s.push(faktenkarte("Technische Daten", &d.fakten, knopf, f)) }
    s.into()
}
/// Name und Wert in Spalten
fn faktenkarte<'a>(name: &'static str, v: &'a [Fakt], knopf: Option<E<'a>>, f: Farben) -> E<'a> {
    let mut k = row![titel(t(name), f).width(Fill)].align_y(Center); if let Some(x) = knopf { k = k.push(x) } let daten = raster(v.iter().map(|x| column![matt(x.a.as_str(), f), container(wert_text(&x.b, 16.0, f)).padding(Padding::ZERO.top(klein(2.0)))].into()).collect(), 210.0, (24.0, 16.0)); karte(column![k, daten].spacing(klein(12.0)), innen(16.0, 20.0, 18.0, 20.0), f).into()
}
/// Kurze Werte mit Zahlen zittern nicht, lange dürfen umbrechen
fn wert_text<'a>(s: &'a str, g: f32, f: Farben) -> E<'a> { if s.chars().count() <= 14 { zahl(s, g, stil::halbfett(), f.text) } else { wichtig(s, g, f).into() } }
fn kurvenkarte<'a>(k: &'a Diagramm, f: Farben) -> E<'a> {
    let kopf = row![symbol(k.art, 34.0, f), column![tx(k.name.as_str(), 15.0, stil::mittel(), f.matt), row![zahl(&k.wert, 28.0, stil::fett(), f.text), container(zahl(&k.dazu, 15.0, stil::mittel(), f.matt)).padding(Padding::ZERO.bottom(klein(4.0)))].spacing(klein(10.0)).align_y(End)].width(Fill)].spacing(klein(12.0)).align_y(Center); let leer = k.werte.iter().all(Option::is_none);
    let fuss = row![tx(if leer { "" } else { t("vor 40 s") }, 13.0, stil::schrift(), f.matt).width(Fill), tx(k.skala.as_str(), 13.0, stil::schrift(), f.matt)];
    karte(column![container(kopf).padding(innen(16.0, 18.0, 8.0, 18.0)), kurve_gross(&k.werte, k.max, f.diagramm(k.farbe), f), container(fuss).padding(innen(7.0, 18.0, 11.0, 18.0))], 1, f).into()
}
fn kerne(a: &App, f: Farben) -> E<'_> {
    let c = f.diagramm(Farbe::Blau); let v = &a.bild.kerne; let spalten = if a.platz() >= 700.0 { 16 } else { 8 };
    let saeule = |(i, k): (usize, &f32)| -> E<'_> { let ganz = klein(48.0); let h = (ganz * k / 100.0).clamp(0.0, ganz).round(); let voll = container(space()).width(Fill).height(h).style(move |_| container::Style { background: Some(c.into()), border: Border { radius: Radius { bottom_left: 5.0, bottom_right: 5.0, top_left: if h > ganz - 5.0 { 5.0 } else { 0.0 }, top_right: if h > ganz - 5.0 { 5.0 } else { 0.0 } }, ..Default::default() }, ..Default::default() }); column![container(voll).width(Fill).height(ganz).align_y(End).style(move |_| stil::voll(f.sanft, 5.0)), tx((i + 1).to_string(), 13.0, stil::schrift(), f.matt)].spacing(klein(4.0)).align_x(Center).into() };
    karte(column![titel(a.bild.kerne_titel.as_str(), f), raster(v.iter().enumerate().map(saeule).collect(), 30.0, (8.0, 10.0)).spalten(spalten)].spacing(klein(14.0)), innen(16.0, 20.0, 18.0, 20.0), f).into()
}
fn grafik(a: &App, f: Farben) -> E<'_> {
    let v = &a.bild.grafik; let Some(k) = v.get(a.karte).or(v.first()) else { return if a.bild.prozessor.kopf.titel.is_empty() { wird_gelesen(f) } else { kopf(&Kopf { art: "gpu", titel: t("Grafikkarte").into(), unter: t("Keine Grafikkarte gefunden").into(), marke: None }, 104.0, None, true, f) } };
    let mut dazu = vec![]; if k.ruht { dazu.push(karte(matt(t("Die Grafikkarte ruht und spart Strom. Sui-Systeminfo weckt sie nicht."), f), [klein(14.0), klein(20.0)], f).into()) } let treiber = treiberkarte(&k.treiber, t("Grafiktreiber"), a.platz() >= 940.0, f); let d = detail(a, &k.detail, Some(treiber), dazu, None, f);
    if v.len() > 1 { column![auswahl(v.iter().enumerate().map(|(i, k)| (k.detail.kopf.titel.clone(), i == a.karte, Message::Karte(i))).collect(), f), d].spacing(klein(18.0)).into() } else { d }
}
/// Auslagerungsdatei oder -partition, falls es eine gibt
fn auslagerung(a: &App, f: Farben) -> Option<E<'_>> {
    let v = &a.bild.auslagerung; if v.is_empty() { return None } let c = f.diagramm(Farbe::Violett); let mut s = column![titel(t("Auslagerung"), f)].spacing(klein(12.0));
    for x in v { let voll = if x.belegt > 0 { vec![(x.anteil(), c)] } else { vec![] }; s = s.push(row![symbol(x.art, 38.0, f), column![row![wichtig(x.name.as_str(), 15.0, f), matt(x.ort.as_str(), f).width(Fill), zahl(&x.text(), 15.0, stil::halbfett(), f.text)].spacing(klein(10.0)), balken(voll, 9.0, 0.0, f.sanft, false)].spacing(klein(6.0)).width(Fill)].spacing(klein(14.0)).align_y(Center)) }
    Some(karte(s, innen(16.0, 20.0, 18.0, 20.0), f).into())
}
fn steckplaetze(a: &App, f: Farben) -> Vec<E<'_>> {
    let v = &a.bild.plaetze; if v.is_empty() { return vec![] }
    let karten = v.iter().map(|p| -> E<'_> { let voll = p.belegt; let text = column![wichtig(p.name.as_str(), 15.0, f), matt(p.was.as_str(), f), matt(p.werte.as_str(), f)].width(Fill); let mut r = row![].spacing(klein(14.0)).align_y(Center); if voll { r = r.push(symbol("ram", 50.0, f)) } let feld = container(r.push(text)).padding([klein(10.0), klein(14.0)]).height(Fill).align_y(Center).width(Fill); let k = container(feld).height(Shrink); if voll { k.style(move |_| stil::kasten(f.grund, f.linie, 10.0)).into() } else { stack![crate::zeichnung::gestrichelt(f), k].into() } }).collect();
    vec![karte(column![titel(t("Steckplätze"), f), raster(karten, 210.0, (12.0, 12.0)).hoehe(84.0)].spacing(klein(14.0)), innen(16.0, 20.0, 18.0, 20.0), f).into()]
}
fn netzwerk(a: &App, f: Farben) -> E<'_> {
    let b = &a.bild; let hat = !b.netztreiber.fassung.is_empty(); let karten: Vec<E> = b.adapter.iter().map(|x| adapterkarte(x, f)).collect(); let mut dazu = vec![]; if !karten.is_empty() { dazu.push(column![titel(t("Adapter und Treiber"), f), raster(karten, 310.0, (12.0, 12.0))].spacing(klein(10.0)).into()) }
    let knopf = b.gateway.then(|| knopf_leise(if a.misst.is_some() { t("Wird gemessen …") } else { t("Antwortzeit messen") }, a.misst.is_none().then_some(Message::Antwortzeit), f.text, f).into()); detail(a, &b.netz, hat.then(|| treiberkarte(&b.netztreiber, t("Netzwerktreiber"), a.platz() >= 940.0, f)), dazu, knopf, f)
}
fn adapterkarte<'a>(x: &'a Adapterkarte, f: Farben) -> E<'a> {
    let mut oben = row![symbol(x.art, 56.0, f), column![wichtig(x.name.as_str(), 16.0, f), tx(x.stand.as_str(), 14.0, stil::schrift(), f.ton(x.ton))].width(Fill)].spacing(klein(14.0)).align_y(Center); if let Some(l) = logo_klein(&x.marke, 70.0, f) { oben = oben.push(l) }
    let mut s = column![].spacing(klein(6.0)); for w in &x.werte { s = s.push(row![matt(w.a.as_str(), f).wrapping(Wrapping::None), wichtig(w.b.as_str(), 14.0, f).width(Fill).align_x(End)].spacing(klein(18.0))) } karte(column![oben, s].spacing(klein(14.0)), [klein(18.0), klein(20.0)], f).into()
}

// ---- Laufwerke ----
fn laufwerke(a: &App, f: Farben) -> E<'_> {
    let v = &a.bild.laufwerke; let mut s = column![seitentitel(t("Laufwerke"), f)].spacing(klein(18.0)); if v.is_empty() { return s.push(tx(t("Keine Laufwerke gefunden"), 16.0, stil::schrift(), f.matt)).into() }
    s = s.push(raster(v.iter().enumerate().map(|(i, l)| laufwerk(a, i, l, f)).collect(), 310.0, (14.0, 14.0)).lose()); if let Some(g) = gesundheit::abschnitt(a, f) { s = s.push(g) } s.into()
}
fn laufwerk<'a>(a: &'a App, nr: usize, l: &'a Laufwerk, f: Farben) -> E<'a> {
    let (grad, wort) = match gesundheit::waerme(a, l) { Waerme::Grad(g) => (format::grad(g), t("Temperatur").to_string()), w => ("–".into(), waerme(w)) };
    let oben = row![symbol(l.art, 76.0, f), column![wichtig(l.name.as_str(), 16.0, f), matt(l.typ.as_str(), f)].width(Fill), column![zahl(&grad, 18.0, stil::fett(), f.text), tx(wort, 13.0, stil::schrift(), f.matt).wrapping(Wrapping::None)].align_x(End)].spacing(klein(14.0)).align_y(Center);
    let teile = l.teile.iter().enumerate().filter_map(|(i, t)| Some((t.belegt? as f32 / l.gross.max(1) as f32, farbe_von(nr, l, i, f)))).collect();
    let legende = row(l.teile.iter().enumerate().map(|(i, t)| { let c = farbe_von(nr, l, i, f); row![container(space()).width(klein(10.0)).height(klein(10.0)).style(move |_| stil::voll(c, 3.0)), tx(t.name.as_str(), 14.0, stil::schrift(), f.text)].spacing(klein(7.0)).align_y(Center).into() })).spacing(klein(16.0)).width(Fill).wrap().vertical_spacing(klein(4.0)); let mut mitte = row![container(legende).width(Fill), space().height(klein(32.0))].spacing(klein(12.0)).align_y(Center); if let Some(m) = logo_klein(&l.marke, 74.0, f) { mitte = mitte.push(m) }
    let links = match l.belegt() { Some(_) => tf("{x} belegt", &[("{x}", &belegung(l))]), None => belegung(l) }; let fuss = row![matt(links, f).width(Fill), matt(l.frei().map(|x| tf("{x} frei", &[("{x}", &format::platz(x))])).unwrap_or_default(), f)].spacing(klein(12.0));
    let mut s = column![oben, balken(teile, 16.0, 2.0, f.sanft, false), mitte, fuss].spacing(klein(16.0)); if let Some(g) = gesundheit::zeile(a, l, f) { s = s.push(container(g).height(Fill).align_y(End)) } karte(s, klein(20.0), f).into()
}

// ---- System, Mainboard, USB, Firmware, Weitere Geräte ----
fn liste(a: &App, f: Farben) -> E<'_> {
    let Some(l) = a.bild.liste(a.seite).filter(|l| !l.kopf.titel.is_empty()) else { return column![kopf(&Kopf { art: a.seite.art(), titel: a.seite.name().into(), unter: t("Wird gelesen …").into(), marke: None }, 84.0, None, true, f)].into() };
    let neu = a.seite == Seite::Firmware && l.gruppen.iter().flat_map(|g| &g.eintraege).any(|e| e.ton == Ton::Neu); let mut s = column![kopf(&l.kopf, 84.0, neu.then(|| knopf(t("Updates öffnen"), Some(Message::Updates), f).into()), a.platz() >= 620.0, f)].spacing(klein(18.0));
    if !l.distros.is_empty() { s = s.push(column![titel(t("Installierte Distributionen"), f), raster(l.distros.iter().map(|d| distro(a, d, f)).collect(), if a.platz() >= 852.0 { 420.0 } else { 310.0 }, (12.0, 12.0))].spacing(klein(10.0))) }
    for g in &l.gruppen { if g.eintraege.is_empty() { continue } s = s.push(column![titel(g.name.as_str(), f), raster(g.eintraege.iter().map(|e| eintrag(e, f)).collect(), 310.0, (12.0, 12.0)).lose().hoehe(112.0)].spacing(klein(10.0))) } s.into()
}
fn eintrag<'a>(e: &'a Eintrag, f: Farben) -> E<'a> {
    let mut t = column![].width(Fill); if !e.a.is_empty() { t = t.push(matt(e.a.as_str(), f)) } t = t.push(wichtig(e.b.as_str(), 16.0, f)); if !e.c.is_empty() { t = t.push(tx(e.c.as_str(), 14.0, stil::schrift(), f.ton(e.ton))) }
    let mut r = row![symbol(e.art, 64.0, f), t].spacing(klein(15.0)).align_y(Center); if let Some(m) = logo_klein(&e.marke, 68.0, f) { r = r.push(m) } karte(r, [klein(16.0), klein(18.0)], f).align_y(Center).into()
}
fn distro<'a>(a: &'a App, d: &'a Distro, f: Farben) -> E<'a> {
    // Das Original aus dem Symbolthema; fehlt es, steht der Name im Feld
    let bild: E = match a.symbole.get(&symbole::logo(&d.logo, false)).and_then(Option::as_ref) { Some(h) => container(image(h.clone()).width(klein(64.0)).height(klein(64.0)).opacity(f.da)).center_x(klein(104.0)).center_y(klein(84.0)).style(move |_| stil::kasten(f.weiss, f.linie, 9.0)).into(), None => marke(&d.name, (104.0, 84.0), 15.0, 9.0, f) };
    let kopf = row![tx(d.name.as_str(), 18.0, stil::fett(), f.text).width(Fill), tx(d.stand.as_str(), 14.0, stil::halbfett(), if d.laeuft { f.gut } else { f.matt }).wrapping(Wrapping::None)].spacing(klein(12.0)).align_y(Center); let mut t = column![kopf].width(Fill); if !d.version.is_empty() { t = t.push(matt(d.version.as_str(), f)) }
    if !d.ort.is_empty() { t = t.push(container(row![symbol(d.art, 30.0, f), tx(d.ort.as_str(), 14.0, stil::schrift(), f.text).width(Fill)].spacing(klein(10.0)).align_y(Center)).padding(Padding::ZERO.top(klein(8.0)))) } karte(row![bild, t].spacing(klein(18.0)).align_y(Center), [klein(16.0), klein(18.0)], f).align_y(Center).into()
}
