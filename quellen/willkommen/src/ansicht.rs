// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was im Fenster steht: links die Seiten, rechts der Inhalt, unten der Weg weiter
use crate::{app::{App, Freigabe, INHALT, Message as M, Programm}, bilder::{Konfetti, Panorama, Ring, Zeitreise}, halt::{Aussehen, Halt, Zustand}, inhalt::{BLAU, Lektion, QUELLEN, SCHRITTE, Seite, TASTEN, TIPPS, VERGLEICH}, rundgang::{Buehne, Muster}, stil::{Farben, balken, deck, halbfett, misch, mittel, px, rgb, rollen, schrift, voll}, texte::t};
use iced::{Alignment::Center, Border, Color, Element, Fill, Padding, border::Radius, widget::{Canvas, Column, Row, column, container, image, mouse_area, row, scrollable, space, stack, svg, text}};
use kern::einstellungen::Lage;
type El<'a> = Element<'a, M>;
const LEISTE: f32 = 250.0; const RAND: f32 = 34.0;

/// Höhe, bei der auch die längste Karte einer Reihe ganz Platz hat: `sonst` für alles ausser dem Text, `b` seine Breite
fn hoch(v: &[&'static str], b: f32, sonst: f32) -> f32 { let z = v.iter().map(|s| (t(s).chars().count() as f32 * px(14.0) * 0.54 / b).ceil()).fold(1.0, f32::max); sonst + (z + if z > 1.0 { 0.6 } else { 0.0 }).round() * px(14.0) * 1.4 }

fn txt<'a>(s: impl text::IntoFragment<'a>, g: f32, c: Color) -> text::Text<'a> { text(s).size(px(g)).color(c).font(schrift()).line_height(1.4) }
fn fett<'a>(s: impl text::IntoFragment<'a>, g: f32, c: Color) -> text::Text<'a> { text(s).size(px(g)).color(c).font(halbfett()).line_height(1.25) }
fn bild<'a>(b: (&str, &str), g: f32, a: f32) -> El<'a> { svg::Svg::new(svg::Handle::from_memory(symbole::bild(b.0, b.1))).width(g).height(g).opacity(a).into() }
/// Das Logo, auf dunklem Grund mit hellerem Pinguin
fn logo(f: Farben) -> (&'static str, &'static str) { ("schale", if f.dunkel { "start-dunkel" } else { "start" }) }
fn karte<'a>(i: impl Into<El<'a>>, f: Farben, r: f32) -> container::Container<'a, M> { container(i).style(move |_| container::Style { background: Some(f.karte.into()), border: Border { color: f.linie, width: 1.0, radius: r.into() }, shadow: f.schatten(2.0, 8.0, 0.05), ..Default::default() }) }
fn knopf<'a>(s: &'a str, f: Farben, farbe: Option<Color>, m: Option<M>) -> El<'a> {
    let an = m.is_some(); let c = match farbe { Some(_) if an => f.auf, _ if an => f.text, _ => f.aus };
    Halt::neu(container(text(s).size(px(15.0)).font(mittel()).color(c).wrapping(text::Wrapping::None)).padding([0, 18]).center_y(38), move |z| { let g = match farbe { Some(k) if an => k, _ => f.karte }; Aussehen { grund: taste(f, g, z), linie: if farbe.is_some() && an { Color::TRANSPARENT } else { f.linie }, text: c, radius: 9.0 } }, f.akzent).druck_vielleicht(m).into()
}
fn taste(f: Farben, g: Color, z: Zustand) -> Color { if z.gedrueckt { f.drueber(g, true) } else if z.drueber { f.drueber(g, false) } else { g } }
/// Schalter mit Text; er gleitet nicht, damit er auch ohne Grafikkarte sofort stimmt
fn schalter<'a>(s: &'a str, an: bool, f: Farben, m: M) -> El<'a> {
    let griff = container(space().width(16).height(16)).style(move |_| voll(if an { f.auf } else { f.matt }, 8.0)); let bahn = container(griff).width(40).height(22).padding(3).align_x(if an { iced::alignment::Horizontal::Right } else { iced::alignment::Horizontal::Left }).style(move |_| container::Style { background: Some(if an { f.akzent } else { f.karte }.into()), border: Border { color: if an { f.akzent } else { f.matt }, width: 1.0, radius: 11.0.into() }, ..Default::default() });
    Halt::neu(container(row![bahn, txt(s, 14.0, f.text).width(Fill)].spacing(10).align_y(Center)).padding([6, 8]), move |z| Aussehen { grund: if z.drueber { f.drueber(f.karte, false) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 8.0 }, f.akzent).druck(m).breite(Fill).into()
}
/// Teil einer Seite, der weich hereinkommt
fn herein<'a>(a: f32, i: impl Into<El<'a>>) -> El<'a> { container(i).padding(Padding { top: (1.0 - a) * 16.0, ..Padding::ZERO }).width(Fill).into() }
/// Eine Taste, wie sie auf der Tastatur liegt
fn tastenbild<'a>(s: &'static str, f: Farben) -> El<'a> { container(text(t(s)).size(px(13.5)).font(halbfett()).color(f.text).wrapping(text::Wrapping::None)).padding([4, 10]).style(move |_| container::Style { background: Some(f.karte.into()), border: Border { color: misch(f.linie, f.matt, 0.35), width: 1.0, radius: 6.0.into() }, shadow: iced::Shadow { color: misch(f.linie, f.matt, 0.5), offset: iced::Vector::new(0.0, 2.0), blur_radius: 0.0 }, ..Default::default() }).into() }
fn tastenreihe<'a>(v: &'static [&'static str], f: Farben) -> El<'a> { Row::with_children(v.iter().map(|s| tastenbild(s, f))).spacing(7).into() }

pub fn fenster(a: &App) -> El<'_> {
    let f = a.f; let mut s = stack![container(row![leiste(a), container(rechts(a)).width(Fill).height(Fill)]).width(Fill).height(Fill).style(move |_| voll(f.grund, 0.0))]; if let Some(k) = a.konfetti_t() { s = s.push(Canvas::new(Konfetti { t: k }).width(Fill).height(Fill)) } s.into()
}
fn leiste(a: &App) -> El<'_> {
    let f = a.f; let mut v = Column::new().spacing(4).push(container(row![bild(logo(f), 40.0, 1.0), column![fett("SuisseTux", 19.0, f.text), txt(t("Willkommen"), 13.0, f.matt)]].spacing(12).align_y(Center)).padding(Padding { top: 6.0, bottom: 16.0, left: 8.0, right: 8.0 }));
    for s in a.seiten().iter().copied() {
        let an = s == a.seite; let c = s.farbe(&f); let i = container(row![bild(if s == Seite::Start { logo(f) } else { s.bild() }, 26.0, 1.0), txt(t(s.name()), 15.0, f.text).font(if an { halbfett() } else { schrift() }).width(Fill)].spacing(12).align_y(Center)).padding([0, 10]).center_y(44);
        v = v.push(row![container(space().width(4).height(24)).style(move |_| voll(if an { c } else { Color::TRANSPARENT }, 2.0)), Halt::neu(i, move |z| Aussehen { grund: if an { deck(c, 0.15) } else if z.gedrueckt { f.drueber(f.karte, true) } else if z.drueber { f.drueber(f.karte, false) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.text, radius: 9.0 }, f.akzent).druck(M::Seite(s)).breite(Fill)].spacing(5).align_y(Center));
    }
    let ueber = Halt::neu(container(txt(t("Über"), 14.0, f.matt)).padding([6, 10]), move |z| Aussehen { grund: if z.drueber { f.drueber(f.karte, false) } else { Color::TRANSPARENT }, linie: Color::TRANSPARENT, text: f.matt, radius: 8.0 }, f.akzent).druck(M::Ueber("suissetux-willkommen"));
    container(v.push(space().height(Fill)).push(schalter(t("Bei jeder Anmeldung zeigen"), a.stand.beim_anmelden, f, M::BeimAnmelden(!a.stand.beim_anmelden))).push(ueber)).padding(14).width(LEISTE).height(Fill).style(move |_| container::Style { background: Some(f.karte.into()), border: Border { color: f.linie, width: 0.0, radius: Radius::default() }, shadow: f.schatten(0.0, 14.0, 0.08), ..Default::default() }).into()
}
fn rechts(a: &App) -> El<'_> {
    let f = a.f; let s = a.seite; let v = a.seiten(); let i = v.iter().position(|x| *x == s).unwrap_or(0); let innen: El = match s { Seite::Start => return start(a, i), Seite::Grafik => freigabe(a), Seite::Einrichten => einrichten(a), Seite::Rundgang => rundgang(a), Seite::Programme => programme(a), Seite::Umsteigen => umsteigen(a), Seite::Sicherheit => sicherheit(a), Seite::Hilfe => hilfe(a) };
    // Kopf in der Farbe der Seite
    let c = s.farbe(&f); let b = a.blende(0); let kopf = container(row![bild(s.bild(), 58.0, b), column![fett(t(s.name()), 27.0, deck(f.text, b)), txt(t(s.satz()), 15.5, deck(misch(f.text, f.matt, 0.4), b))].spacing(3).width(Fill)].spacing(20).align_y(Center)).padding([20, 34]).width(Fill).style(move |_| voll(misch(f.grund, c, if f.dunkel { 0.20 } else { 0.14 }), 0.0));
    let rolle = scrollable(container(innen).padding(Padding { top: 22.0, bottom: 26.0, left: RAND, right: RAND })).id(INHALT).direction(balken()).style(rollen(f)).width(Fill).height(Fill); column![kopf, rolle, fuss(a, i)].into()
}
fn fuss(a: &App, i: usize) -> El<'_> {
    let f = a.f; let v = a.seiten(); let c = a.seite.farbe(&f); let punkte = Row::with_children(v.iter().enumerate().map(|(n, s)| Halt::neu(container(space().width(if n == i { 22 } else { 8 }).height(8)).style(move |_| voll(if n == i { c } else { misch(f.linie, f.matt, 0.45) }, 4.0)), |_| Aussehen { grund: Color::TRANSPARENT, linie: Color::TRANSPARENT, text: Color::BLACK, radius: 4.0 }, f.akzent).fokus(false).druck(M::Seite(*s)).rand([8, 4]).into()));
    let ende = i + 1 == v.len(); container(row![knopf(t("Zurück"), f, None, (i > 0).then_some(M::Zurueck)), container(punkte).center_x(Fill), knopf(t(if ende { "Fertig" } else { "Weiter" }), f, Some(f.akzent), Some(if ende { M::Fertig } else { M::Weiter }))].align_y(Center)).padding([14, 34]).style(move |_| container::Style { background: Some(f.karte.into()), ..Default::default() }).into()
}

// ---- Willkommen ----
fn start(a: &App, i: usize) -> El<'_> {
    let f = a.f; let ph = (a.hoehe * 0.47).clamp(230.0, 620.0); let breit = a.breite - LEISTE; let t0 = if a.bewegt() { a.t() } else { 60.0 };
    let gruss = t(match a.stunde { 4..=10 => "Guten Morgen!", 11..=16 => "Guten Tag!", _ => "Guten Abend!" }); let pano = Panorama { t: t0, maus: a.maus, dunkel: f.dunkel, ruhig: !a.bewegt() }; let (m, g) = pano.logo(breit, ph);
    let marke = container(bild(logo(f), g, 1.0)).padding(Padding { left: m.x - g / 2.0, top: m.y - g / 2.0, ..Padding::ZERO }); let oben = mouse_area(stack![space().width(Fill).height(ph), pano.himmel(ph), marke, pano.berge(ph)].clip(true)).on_move(move |p| M::Maus((p.x / breit * 2.0 - 1.0).clamp(-1.0, 1.0)));
    let b = a.blende(2); let worte = herein(b, column![fett(t("Schön, dass Sie da sind"), 33.0, deck(f.text, b)), txt(format!("{gruss} {}", t("Herzlichen Dank, dass Sie SuisseTux benutzen. Ihr PC gehört jetzt ganz Ihnen: ohne Werbung, ohne Ausspähen, ohne Zwang. Nehmen Sie sich ein paar Minuten, wir zeigen Ihnen alles.")), 16.0, deck(misch(f.text, f.matt, 0.35), b))].spacing(8));
    let wege = [(Seite::Rundgang, "Rundgang starten", "In zwei Minuten den Desktop kennenlernen"), (Seite::Einrichten, "PC einrichten", "Aussehen, Updates, Drucker und mehr"), (Seite::Umsteigen, "Von Windows kommen", "Was hier anders heisst und wo Sie es finden")].into_iter().enumerate().map(|(n, (s, x, y))| { let b = a.blende(4 + n * 2); herein(b, weg(f, s, t(x), t(y), b)) }); let wege: El = if breit < 700.0 { Column::with_children(wege).spacing(10).into() } else { Row::with_children(wege).spacing(14).into() };
    column![container(oben).height(ph).width(Fill), scrollable(container(column![worte, wege].spacing(20)).padding(Padding { top: 22.0, bottom: 20.0, left: RAND, right: RAND })).id(INHALT).direction(balken()).style(rollen(f)).height(Fill), fuss(a, i)].into()
}
fn weg<'a>(f: Farben, s: Seite, titel: &'a str, satz: &'a str, b: f32) -> El<'a> { let c = s.farbe(&f); let g = misch(f.karte, c, if f.dunkel { 0.22 } else { 0.13 }); Halt::neu(container(row![bild(s.bild(), 40.0, b), column![fett(titel, 16.0, deck(f.text, b)), txt(satz, 13.5, deck(misch(f.text, f.matt, 0.5), b))].spacing(2).width(Fill)].spacing(14).align_y(Center)).padding(16).center_y(92), move |z| Aussehen { grund: deck(taste(f, g, z), b), linie: deck(misch(f.linie, c, 0.45), b), text: f.text, radius: 14.0 }, f.akzent).druck(M::Seite(s)).breite(Fill).into() }

// ---- Erste Schritte ----
fn einrichten(a: &App) -> El<'_> {
    let f = a.f; let c = a.seite.farbe(&f); let b = a.blende(1); let muster = |d: bool| -> El { let an = a.dunkel == d; Halt::neu(column![Canvas::new(Muster { dunkel: d, an }).width(168).height(98), container(txt(t(if d { "Dunkel" } else { "Hell" }), 14.0, deck(f.text, b)).font(if an { halbfett() } else { schrift() })).center_x(168)].spacing(6), move |z| Aussehen { grund: if an { deck(c, 0.16) } else if z.drueber { f.drueber(f.karte, false) } else { Color::TRANSPARENT }, linie: if an { c } else { Color::TRANSPARENT }, text: f.text, radius: 11.0 }, f.akzent).druck(M::Dunkel(d)).rand(8).into() };
    let wahl = |s: &'static str, an: bool, m: M| -> El { Halt::neu(container(txt(t(s), 14.0, if an { f.auf } else { f.text }).font(mittel()).wrapping(text::Wrapping::None)).padding([0, 16]).center_y(34), move |z| Aussehen { grund: taste(f, if an { f.akzent } else { f.grund }, z), linie: if an { Color::TRANSPARENT } else { f.linie }, text: f.text, radius: 8.0 }, f.akzent).druck(m).into() };
    let links = column![fett(t("Wie soll es aussehen?"), 18.0, deck(f.text, b)), txt(t("Ihre Wahl gilt sofort für den ganzen Desktop."), 14.0, deck(f.matt, b)), space().height(8), txt(t("Taskleiste"), 14.0, deck(f.text, b)).font(mittel()), row![wahl("Mitte", a.lage != Lage::Links, M::Leiste(Lage::Mitte)), wahl("Links", a.lage == Lage::Links, M::Leiste(Lage::Links))].spacing(8), container(schalter(t("Schwebend"), a.schwebend, f, M::Schweben(!a.schwebend))).width(190)].spacing(6).width(Fill);
    let oben = karte(row![links, muster(false), muster(true)].spacing(10).align_y(Center), f, 14.0).padding(18).width(Fill);
    let n = a.anzahl(); let m = SCHRITTE.len(); let stand = row![Canvas::new(Ring { anteil: n as f32 / m as f32, f, farbe: c }).width(44).height(44), fett(if n == m { t("Alles erledigt. Viel Freude mit SuisseTux!").to_string() } else { t("{n} von {m} erledigt").replace("{n}", &n.to_string()).replace("{m}", &m.to_string()) }, 16.0, f.text)].spacing(14).align_y(Center);
    let mut v = Column::new().spacing(12).push(herein(b, oben)).push(stand);
    for (i, s) in SCHRITTE.iter().enumerate() {
        let b = a.blende(2 + i); let da = a.erledigt(i); let hk = Halt::neu(container(if da { Element::from(strich("M5 12.500l4.500 4.500L19 7.500", 17.0, f.auf)) } else { space().into() }).center(26), move |z| Aussehen { grund: if da { c } else if z.drueber { f.sanft } else { f.karte }, linie: if da { c } else { f.matt }, text: f.auf, radius: 13.0 }, f.akzent).druck(M::Haken(i));
        v = v.push(herein(b, karte(row![hk, bild(s.bild, 40.0, b), column![fett(t(s.titel), 15.5, deck(f.text, b)), txt(t(s.text), 14.0, deck(f.matt, b))].spacing(1).width(Fill), knopf(t(s.knopf), f, None, Some(M::Schritt(i)))].spacing(16).align_y(Center), f, 12.0).padding([12, 18])))
    } v.into()
}
fn strich<'a>(d: &str, g: f32, c: Color) -> El<'a> { svg::Svg::new(svg::Handle::from_memory(format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="#000" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"##).into_bytes())).width(g).height(g).style(move |_: &iced::Theme, _| svg::Style { color: Some(c) }).into() }

// ---- Rundgang ----
fn rundgang(a: &App) -> El<'_> {
    let f = a.f; let c = a.seite.farbe(&f); let l = a.lektion; let b = a.blende(1); let breit = a.breite - LEISTE - 2.0 * RAND; let spalte = 214.0; let bb = breit - spalte - 20.0; let bh = (bb * 0.60).clamp(260.0, (a.hoehe - 330.0).max(260.0));
    let liste = Column::with_children(Lektion::ALLE.map(|x| { let an = x == l; Halt::neu(container(txt(t(x.name()), 15.0, deck(f.text, b)).font(if an { halbfett() } else { schrift() })).padding([0, 14]).center_y(42), move |z| Aussehen { grund: if an { misch(f.karte, c, if f.dunkel { 0.30 } else { 0.18 }) } else { taste(f, f.karte, z) }, linie: if an { c } else { f.linie }, text: f.text, radius: 10.0 }, f.akzent).druck(M::Lektion(x)).breite(Fill).into() })).spacing(8).width(spalte);
    let buehne = container(Canvas::new(Buehne { t: a.lt(), was: l, f, ruhig: !a.bewegt(), links: a.lage == Lage::Links }).width(Fill).height(bh)).padding(7).style(move |_| container::Style { background: Some(rgb(if f.dunkel { 0x0d0f13 } else { 0x2a3242 }).into()), border: Border { color: rgb(0x4a5568), width: 1.0, radius: 12.0.into() }, shadow: f.schatten(8.0, 24.0, 0.18), ..Default::default() });
    let mut selbst = Row::new().spacing(14).align_y(Center).push(txt(t(l.selbst()), 15.0, f.text).font(mittel())); if !l.tasten().is_empty() { selbst = selbst.push(tastenreihe(l.tasten(), f)) }
    column![row![liste, buehne].spacing(20), container(column![fett(t(l.name()), 19.0, f.text), txt(t(l.text()), 15.5, misch(f.text, f.matt, 0.35)), space().height(2), selbst].spacing(6)).padding(Padding { left: spalte + 24.0, ..Padding::ZERO })].spacing(18).into()
}

// ---- Programme ----
/// Symbol eines Programms, wie es im Startmenü steht
fn appbild<'a>(a: &App, p: &Programm, g: f32, b: f32) -> El<'a> { match a.symbole.get(&a.wunsch(p)) { Some(Some(h)) => image(h.clone()).width(g).height(g).opacity(b).into(), _ => space().width(g).height(g).into() } }
fn programme(a: &App) -> El<'_> {
    let f = a.f; let je = if a.breite - LEISTE > 1060.0 { 4 } else if a.breite - LEISTE > 760.0 { 3 } else { 2 }; let mut v = Column::new().spacing(12);
    for (r, z) in a.apps.chunks(je).enumerate() {
        let mut reihe = Row::new().spacing(12); for (n, p) in z.iter().enumerate() { let b = a.blende(1 + r + n); let s = appbild(a, p, 40.0, b);
            reihe = reihe.push(Halt::neu(container(row![s, column![fett(p.name.as_str(), 15.0, deck(f.text, b)).wrapping(text::Wrapping::WordOrGlyph), txt(t(p.text), 13.5, deck(f.matt, b))].spacing(1).width(Fill)].spacing(14).align_y(Center)).padding([10, 14]).center_y(76), move |z| Aussehen { grund: deck(taste(f, f.karte, z), b), linie: deck(f.linie, b), text: f.text, radius: 12.0 }, f.akzent).druck(M::Programm(r * je + n)).breite(Fill)) }
        for _ in z.len()..je { reihe = reihe.push(space().width(Fill)) } v = v.push(reihe)
    }
    let kb = (a.breite - LEISTE - 2.0 * RAND - 24.0) / 3.0 - 32.0; let kh = hoch(&QUELLEN.map(|q| q.3), kb, 118.0);
    let quellen = Row::with_children(QUELLEN.iter().map(|(g, n, x, y)| karte(column![bild((g, n), 42.0, 1.0), fett(t(x), 15.5, f.text), txt(t(y), 14.0, f.matt)].spacing(7), f, 12.0).padding(16).width(Fill).height(kh).into())).spacing(12);
    v.push(container(fett(t("So kommen neue Programme auf den PC"), 18.0, f.text)).padding(Padding { top: 12.0, ..Padding::ZERO })).push(quellen).push(row![knopf(t("Sui-Software öffnen"), f, Some(f.akzent), Some(M::Starten(&["suisoftware"])))]).into()
}

// ---- Umsteigen ----
fn umsteigen(a: &App) -> El<'_> {
    let f = a.f; let c = a.seite.farbe(&f); let mut v = Column::new().spacing(9).push(row![container(txt(t("Unter Windows"), 13.5, f.matt).font(mittel())).width(210).padding([0, 14]), space().width(26), txt(t("Hier"), 13.5, f.matt).font(mittel())].spacing(12));
    for (i, (alt, neu, satz, b, was)) in VERGLEICH.iter().enumerate() {
        let k = a.blende(1 + i); let l = container(txt(t(alt), 15.0, deck(f.matt, k))).width(210).padding([0, 14]).center_y(58).style(move |_| voll(deck(misch(f.grund, f.linie, 0.55), k), 12.0));
        let r = Halt::neu(container(row![match a.apps.iter().find(|p| b.0 == "app" && p.id == b.1) { Some(p) => appbild(a, p, 36.0, k), None if b.0 == "app" => space().width(36).height(36).into(), None => bild(*b, 36.0, k) }, column![fett(t(neu), 15.5, deck(f.text, k)), txt(t(satz), 13.5, deck(f.matt, k))].width(Fill)].spacing(14).align_y(Center)).padding([0, 14]).center_y(58), move |z| Aussehen { grund: deck(taste(f, misch(f.karte, c, if f.dunkel { 0.14 } else { 0.07 }), z), k), linie: deck(misch(f.linie, c, 0.4), k), text: f.text, radius: 12.0 }, f.akzent).druck(M::Starten(was)).breite(Fill);
        v = v.push(row![l, strich("M4 12h15M13 6l6 6-6 6", 26.0, deck(c, k)), container(r).width(Fill).padding(Padding { left: (1.0 - k) * 26.0, ..Padding::ZERO })].spacing(12).align_y(Center))
    }
    let kh = hoch(&TIPPS.map(|x| x.1), (a.breite - LEISTE - 2.0 * RAND - 24.0) / 3.0 - 32.0, 66.0);
    v.push(space().height(6)).push(Row::with_children(TIPPS.iter().map(|(x, y)| karte(column![fett(t(x), 15.5, f.text), txt(t(y), 14.0, f.matt)].spacing(5), f, 12.0).padding(16).width(Fill).height(kh).into())).spacing(12)).into()
}

// ---- Sicherheit ----
fn sicherheit(a: &App) -> El<'_> {
    let f = a.f; let b = a.blende(1); let mut kopf = Column::new().spacing(12).width(Fill); if a.btrfs { kopf = kopf.push(Canvas::new(Zeitreise { t: a.t(), f, ruhig: !a.bewegt() }).width(Fill).height(170)) }
    let satz = t(if a.btrfs { "Vor jedem Update merkt sich SuisseTux den heutigen Stand. Macht ein Update Ärger, kehren Sie einfach zurück. Ihre eigenen Dateien bleiben dabei unberührt." } else { "Mit Timeshift legen Sie Sicherungen des Systems an. Macht ein Update Ärger, spielen Sie die letzte Sicherung zurück." });
    let oben = karte(kopf.push(row![txt(satz, 15.5, deck(f.text, b)).width(Fill), knopf(t("Wiederherstellung öffnen"), f, Some(f.akzent), Some(M::Starten(&["suieinstellungen", "wiederherstellung"])))].spacing(20).align_y(Center)), f, 14.0).padding(20).width(Fill);
    let hilfe = if a.btrfs { "Drücken Sie beim Startbild die Esc-Taste und wählen Sie im Menü „Frühere Stände“." } else { "Drücken Sie beim Startbild die Esc-Taste und wählen Sie im Menü den älteren Kernel." };
    let v = [(("thema", "dialog-password"), "Das Passwort geht immer", "Fingerabdruck und Sicherheitsschlüssel sind bequem. Klappt es einmal nicht, tippen Sie einfach Ihr Passwort ein."), (("schale", "e-firewall"), "Niemand schaut zu", "SuisseTux sendet keine Nutzungsdaten. Was auf Ihrem PC geschieht, bleibt auf Ihrem PC."), (("schale", "e-wiederherstellung"), "Startet der PC nicht richtig?", hilfe), (("schale", "store"), "Nur aus sicherer Quelle", "Sui-Software prüft die Unterschrift jedes Pakets. Geben Sie Ihr Passwort nur ein, wenn Sie selbst etwas ändern wollten.")];
    let kh = hoch(&v.map(|x| x.2), (a.breite - LEISTE - 2.0 * RAND - 12.0) / 2.0 - 94.0, 66.0);
    let k = |n: usize, g: (&'static str, &'static str), x: &'static str, y: &'static str| -> El { let b = a.blende(n); herein(b, karte(row![bild(g, 42.0, b), column![fett(t(x), 16.0, deck(f.text, b)), txt(t(y), 14.0, deck(f.matt, b))].spacing(4).width(Fill)].spacing(16), f, 12.0).padding(18).width(Fill).height(kh)) };
    let [x1, x2, x3, x4] = v; column![herein(b, oben), row![k(3, x1.0, x1.1, x1.2), k(4, x2.0, x2.1, x2.2)].spacing(12), row![k(5, x3.0, x3.1, x3.2), k(6, x4.0, x4.1, x4.2)].spacing(12)].spacing(12).into()
}

// ---- Hilfe ----
fn hilfe(a: &App) -> El<'_> {
    let f = a.f; let b = a.blende(1); let haelfte = TASTEN.len().div_ceil(2); let spalte = |v: &'static [(&'static [&'static str], &'static str)]| Column::with_children(v.iter().map(|(k, w)| row![container(tastenreihe(k, f)).width(190), txt(t(w), 14.5, deck(f.text, b)).width(Fill)].align_y(Center).height(38).into())).width(Fill);
    let tasten = karte(column![fett(t("Tasten zum Merken"), 18.0, deck(f.text, b)), row![spalte(&TASTEN[..haelfte]), spalte(&TASTEN[haelfte..])].spacing(24)].spacing(10), f, 14.0).padding(20).width(Fill);
    let k = |n: usize, g: (&'static str, &'static str), x: &'static str, y: &'static str, z: &'static str, m: M| -> El { let b = a.blende(n); herein(b, karte(column![bild(g, 42.0, b), fett(t(x), 16.0, deck(f.text, b)), txt(t(y), 14.0, deck(f.matt, b)).height(Fill), knopf(t(z), f, None, Some(m))].spacing(9), f, 12.0).padding(18).width(Fill).height(230)) };
    column![herein(b, tasten), row![k(2, ("schale", "mail"), "Fragen und Fehler melden", "Schreiben Sie uns auf GitHub. Bitte keine Passwörter oder privaten Angaben mitschicken.", "GitHub öffnen", M::Netz), k(3, ("schale", "e-info"), "Bericht über den PC", "Sui-Systeminfo zeigt, was eingebaut ist. Das hilft, wenn Ihnen jemand helfen soll.", "Sui-Systeminfo öffnen", M::Starten(&["suisysteminfo"])), k(4, ("schale", "k-suissetux"), "Herkunft und Lizenz", "SuisseTux ist freie Software und ein Hobby-Projekt. Hier stehen Lizenz und Hinweise.", "Über SuisseTux", M::Ueber("suissetux"))].spacing(12)].spacing(14).into()
}

// ---- Freigabe des Grafiktreibers ----
fn freigabe(a: &App) -> El<'_> {
    let f = a.f; let b = a.blende(1); let c = a.seite.farbe(&f); let hinweis = |s: &'static str, c: Color| txt(t(s), 15.0, c); let mut v = Column::new().spacing(16).push(txt(t("Beim nächsten Start erscheint einmal ein blauer Bildschirm auf Englisch. Das ist richtig so: Secure Boot fragt, ob es Ihrem Grafiktreiber vertrauen darf."), 15.5, deck(f.text, b)));
    v = v.push(match &a.freigabe {
        Freigabe::Code(k) => karte(row![column![txt(t("Ihr Code"), 15.0, f.matt), text(k.as_str()).size(46).font(iced::Font { family: iced::font::Family::Name("Monaspace Neon"), weight: iced::font::Weight::Bold, ..iced::Font::MONOSPACE }).color(f.text)], column![hinweis("Schreiben Sie den Code auf oder fotografieren Sie ihn. Ohne ihn geht es nicht.", f.text), knopf(t("Jetzt neu starten"), f, Some(f.akzent), Some(M::Neustart))].spacing(12).width(Fill)].spacing(34).align_y(Center), f, 14.0).padding(20).width(Fill).style(move |_| container::Style { background: Some(misch(f.karte, c, 0.12).into()), border: Border { color: c, width: 2.0, radius: 14.0.into() }, ..Default::default() }).into(),
        s => { let mut z = Row::new().spacing(12).align_y(Center); if *s == Freigabe::Schon { z = z.push(knopf(t("Jetzt neu starten"), f, Some(f.akzent), Some(M::Neustart))).push(hinweis("Der Treiber ist schon freigegeben. Starten Sie den PC neu.", f.text)) } else { z = z.push(knopf(t("Freigabe vorbereiten"), f, Some(f.akzent), (*s != Freigabe::Laeuft).then_some(M::Freigeben))).push(knopf(t("Nicht mehr erinnern"), f, None, Some(M::Nie))); if *s == Freigabe::Fehler { z = z.push(hinweis("Das hat nicht geklappt. Versuchen Sie es bitte noch einmal.", f.gefahr).width(Fill)) } } El::from(z) }
    });
    let blau = |i: usize| -> El { let (satz, kopf, zeilen, wahl) = BLAU[i]; let b = a.blende(2 + i); let schirm = container(Column::new().spacing(3).push(container(text(kopf).size(12).font(halbfett()).color(rgb(0xffffff))).center_x(Fill)).push(space().height(5)).extend(zeilen.iter().enumerate().map(|(n, z)| { let an = n == wahl; container(text(*z).size(12).font(if an { halbfett() } else { schrift() }).color(if an { rgb(0x0b2c8c) } else { rgb(0xd5dfff) }).wrapping(text::Wrapping::None)).padding([1, 7]).width(Fill).style(move |_| voll(if an { rgb(0xffffff) } else { Color::TRANSPARENT }, 3.0)).into() }))).padding(10).height(140).width(Fill).style(|_| voll(rgb(0x0b2c8c), 9.0)); herein(b, column![row![container(text((i + 1).to_string()).size(14).font(halbfett()).color(f.auf)).center(26).style(move |_| voll(f.akzent, 13.0)), txt(t(satz), 14.0, deck(f.text, b)).width(Fill)].spacing(9).height(62), schirm].spacing(4)) };
    let reihen = if a.breite - LEISTE > 1040.0 { vec![0..5] } else { vec![0..3, 3..5] }; for r in reihen { let n = r.len(); let mut z = Row::new().spacing(14); for i in r { z = z.push(blau(i)) } if n == 2 { z = z.push(space().width(Fill)) } v = v.push(z) }
    v.push(hinweis("Wählen mit den Pfeiltasten, bestätigen mit der Eingabetaste. Den Code tippen Sie mit den Zifferntasten der oberen Reihe, ohne Umschalttaste. Er bleibt beim Tippen unsichtbar.", f.text)).push(hinweis("Ihr PC läuft auch ohne diesen Schritt. Spiele und Videos sind dann aber langsamer.", f.matt)).into()
}
