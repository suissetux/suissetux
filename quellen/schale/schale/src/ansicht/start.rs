// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startmenü nach der Start-Elf 1.5-3: Wetterkarte und Menü. Suche, Angeheftet, Empfohlen, Alle (Kategorie/Raster/Liste), Orte, Fusszeile
use super::*;
use crate::{aktion::Aktion, baukasten::zeichen as zei, daten::Ende, zustand::{Kategorie, Zugart, Ziel, dateisymbol, symbol}};
use kern::{t, tf, apps::{App, Gruppe}, einstellungen::{Ansicht, Lage}};

/// Lage beider Karten auf einer Fläche von `mass`; ohne Platz weicht zuerst die Breite des Menüs, dann das Wetter
pub fn karten(z: &Zustand, mass: (f32, f32), schirm: (f32, f32)) -> (Option<Rechteck>, Rechteck) {
    let (e, w) = (&z.einst.menue, &z.einst.wetter); let rand = e.rand as f32; let platz = schirm.0 - 2.0 * rand; let arbeit = schirm.1 - super::leiste::hoehe(&z.einst);
    let h = (e.hoehe as f32).min(arbeit - 2.0 * rand).max(320.0); let neben = w.breite as f32 + e.luecke as f32; let mit = w.an && platz >= neben + 460.0; let frei = platz - if mit { neben } else { 0.0 };
    let b = (e.breite as f32).min(frei).max(300.0); let ganz = b + if mit { neben } else { 0.0 };
    let x = match e.lage { Lage::Links => z.einst.kartenrand(rand), Lage::Mitte => ((mass.0 - ganz) / 2.0).round(), Lage::Rechts => mass.0 - z.einst.kartenrand(rand) - ganz }; let y = (mass.1 - rand - h).max(0.0);
    if !mit { return (None, Rechteck::neu(x, y, b, h)) } let wb = w.breite as f32;
    if w.rechts { (Some(Rechteck::neu(x + ganz - wb, y, wb, h)), Rechteck::neu(x, y, b, h)) } else { (Some(Rechteck::neu(x, y, wb, h)), Rechteck::neu(x + neben, y, b, h)) }
}
/// Nötige Fläche samt Platz für den Schatten; beim Ziehen am Rand die ganze Arbeitsfläche
pub fn masse(z: &Zustand, schirm: (f32, f32)) -> (f32, f32) {
    let arbeit = schirm.1 - super::leiste::hoehe(&z.einst); if z.start.griff.is_some() { return (schirm.0, arbeit) } let (w, k) = karten(z, schirm, schirm); let ganz = k.b + w.map(|w| w.b + z.einst.menue.luecke as f32).unwrap_or(0.0); let rand = z.einst.menue.rand as f32;
    ((ganz + if z.einst.menue.lage == Lage::Mitte { 2.0 * RAND } else { rand + RAND }).min(schirm.0), (k.h + rand + RAND).min(arbeit))
}
pub fn start(m: &mut Maler, z: &Zustand, mass: (f32, f32), schirm: (f32, f32)) {
    let (w, k) = karten(z, mass, schirm); if let Some(w) = w { wetter(m, z, w) } m.karte(k, 12.0);
    let maus = m.maus; let belegt = z.start.ordner.is_some() || z.start.frage.is_some(); if belegt || z.start.zug.is_some() || z.start.griff.is_some() { m.maus = None }
    if let Some(r) = z.start.einrichten { super::einrichten::einrichten(m, z, k, r) } else { inhalt(m, z, k); }
    if !belegt { griffe(m, z, k) }
    let s = z.einst.menue.schrift as f32 / 100.0;
    // Ordner und Nachfrage liegen darüber; darunter gilt solange nichts
    if z.start.zug.is_none() { m.maus = maus }
    let zieht = matches!(z.start.zug, Some(ref g) if g.art == Zugart::App);
    if let Some(g) = z.start.ordner.or(z.start.ordner_alt) {
        let an = z.start.ordner.is_some(); let v = m.weich.wert("ordner", 0.0, if an && !zieht { 1.0 } else { 0.0 }); if an { m.zonen.clear(); m.zone("ordner-zu", k, Aktion::Ordner(None)).tastatur = false }
        if v > 0.0 { schleier(m, k, 0.35 * v); ebene(m, k, v, 0.92 + 0.08 * v, |m| ordner(m, z, k, g, s, an)) }
    }
    if let Some(q) = z.start.frage.as_ref().or(z.start.frage_alt.as_ref()) {
        let an = z.start.frage.is_some(); let v = m.weich.wert("verschieben", 0.0, if an { 1.0 } else { 0.0 }); if an { m.zonen.clear(); m.zone("frage-zu", k, Aktion::VerschiebenNein).tastatur = false }
        if v > 0.0 { schleier(m, k, 0.4 * v); ebene(m, k, v, 0.96 + 0.04 * v, |m| nachfrage(m, z, k, q, s, an)) }
    }
    if let Some(n) = z.start.meldung.as_ref().or(z.start.meldung_alt.as_ref()) { let an = z.start.meldung.is_some(); let v = m.weich.wert("meldung", 0.0, if an { 1.0 } else { 0.0 }); if v > 0.0 { ebene(m, k, v, 1.0, |m| meldung(m, k, n, s, an)) } }
    zug(m, z, k, s); m.maus = maus;
}
fn schleier(m: &mut Maler, k: Rechteck, deck: f32) { m.l.rund(k, 12.0, Farbe::hex(0).deck(deck)) }
/// Karte über dem Menü, die weich aufgeht. Zonen gelten sofort am Endplatz.
fn ebene(m: &mut Maler, k: Rechteck, deck: f32, skala: f32, inhalt: impl FnOnce(&mut Maler)) {
    if deck >= 1.0 { return inhalt(m) } let (f, maus, gedrueckt, fokus, zo, schnitt) = (m.f, m.maus, m.gedrueckt, m.fokus, m.zo, m.schnitt); let (zonen, weich, rollen, karten, marken) = (&mut *m.zonen, &mut *m.weich, &mut *m.rollen, &mut *m.karten, &mut *m.marken);
    m.l.ebene(deck, skala, k.mitte(), |l| inhalt(&mut Maler { l, f, zonen, weich, rollen, maus, gedrueckt, fokus, zo, schnitt, karten, marken }))
}
fn griffe(m: &mut Maler, z: &Zustand, k: Rechteck) {
    let l = z.einst.menue.lage; let g = 6.0; let mut griff = |id: &str, r: Rechteck| { let zo = m.zone(id, r, Aktion::Nichts); zo.tastatur = false };
    griff("griff:oben", Rechteck::neu(k.x + 14.0, k.y, k.b - 28.0, g)); if l != Lage::Links { griff("griff:links", Rechteck::neu(k.x, k.y + 14.0, g, k.h - 28.0)) } if l != Lage::Rechts { griff("griff:rechts", Rechteck::neu(k.x + k.b - g, k.y + 14.0, g, k.h - 28.0)) }
}
fn trennlinie(m: &mut Maler, x: f32, y: f32, b: f32) { let f = m.f.linie; m.l.rund(Rechteck::neu(x, y, b, 1.0), 0.0, f) }

// ---- Hauptteil
fn inhalt(m: &mut Maler, z: &Zustand, k: Rechteck) {
    let e = &z.einst.menue; let s = e.schrift as f32 / 100.0; let (rand, luecke) = (18.0, 14.0); let (x, b) = (k.x + rand, k.b - 2.0 * rand); let f = m.f;
    m.feld(Rechteck::neu(x, k.y + rand, b, 40.0), &z.start.suche, t("Nach Apps, Einstellungen und Dokumenten suchen"), zei::SUCHE); m.zone("suchfeld", Rechteck::neu(x, k.y + rand, b, 40.0), Aktion::Nichts).tastatur = false;
    let oben = k.y + rand + 40.0 + luecke; let fuss = k.y + k.h - rand - 40.0; let mut unten = fuss - luecke; trennlinie(m, x, unten, b);
    if e.orte {
        let v: Vec<&kern::orte::Ort> = z.start.plaetze.iter().collect(); let g = e.ortesymbol as f32; let h = g + 10.0; let st = Stil::neu(13.5 * s, 400, f.tinte); let mut lage = vec![]; let (mut ox, mut reihe) = (0.0f32, 0usize);
        for o in &v { let ob = (g + 28.0 + m.l.mittel.textbreite(&o.name, &st)).ceil().min(b); if ox > 0.0 && ox + ob > b { ox = 0.0; reihe += 1 } lage.push((ox, reihe, ob)); ox += ob + 6.0 }
        if !v.is_empty() {
            let ganz = (reihe + 1) as f32 * (h + 6.0) - 6.0; let sicht = ganz.min(3.0 * (h + 6.0) - 6.0).min(k.h * 0.3); let y0 = unten - luecke - sicht;
            m.rollbar("orte", Rechteck::neu(x, y0, b, sicht), |m| { for (o, (ox, r, ob)) in v.iter().zip(&lage) {
                let r = Rechteck::neu(x + ox, y0 + *r as f32 * (h + 6.0), *ob, h); let id = format!("ort:{}", o.adresse); let u = m.ueber(&id, r); m.l.rund(r, h / 2.0, f.feld.misch(f.sanft, u)); m.l.rahmen(r, h / 2.0, 1.0, f.linie); if m.fokus == Some(&id) { m.l.rahmen(r, h / 2.0, 2.0, f.link) }
                gross(m, &format!("{id}#z"), &ortsymbol(o), &o.name, r.x + 9.0, r.y + 5.0, g, u, zoom(z).min(1.12), 1.0); m.l.text(&o.name, r.x + 9.0 + g + 8.0, r.y + h / 2.0, &st.breit(ob - g - 24.0)); m.zone(&id, r, Aktion::OrtOeffnen(o.adresse.clone())).rechts = Aktion::OrtMenue(o.adresse.clone());
            } ganz });
            unten = y0 - luecke; trennlinie(m, x, unten, b);
        }
    }
    fusszeile(m, z, x, fuss, b, s);
    let r = Rechteck::neu(x - 6.0, oben, b + 14.0, unten - 8.0 - oben); let wort = z.start.wort().to_string();
    if !wort.is_empty() { m.rollbar("suche", r, |m| ergebnisse(m, z, &wort, x, r.y, b, s)) } else { m.rollbar("seite", r, |m| seite(m, z, x, r.y, b, s)) }
}
fn ortsymbol(o: &kern::orte::Ort) -> String { match o.symbol.as_str() { "" => "folder".into(), s => s.into() } }
fn zoom(z: &Zustand) -> f32 { z.einst.menue.zoom as f32 / 100.0 }
/// Symbol, das beim Überfahren wächst und einen leichten Schatten bekommt
#[allow(clippy::too_many_arguments)]
fn gross(m: &mut Maler, id: &str, bild: &str, name: &str, x: f32, y: f32, g: f32, u: f32, zoom: f32, deck: f32) {
    let _ = id; let u = u * (2.0 - u); if u > 0.02 && zoom > 1.0 { let q = Rechteck::neu(x, y, g, g).innen(g * 0.1); m.l.schatten(q, g * 0.2, 3.0, 12.0, Farbe::hex(0x0A1222).deck(0.22 * u * deck)) }
    if bild.is_empty() || !m.l.symbol_zoom(bild, x, y, g, 1.0 + (zoom - 1.0) * u, deck) { appsymbol(m, "", name, x, y, g) }
}
fn kopf(m: &mut Maler, titel: &str, x: f32, y: f32, b: f32, s: f32, knopf: Option<(&str, &str, Aktion)>) -> f32 {
    let f = m.f; let h = 32.0 * s.max(1.0); m.text(titel, x + 4.0, y + h / 2.0, 15.0 * s, 600, f.tinte);
    if let Some((id, k, a)) = knopf { let kb = m.l.mittel.textbreite(k, &Stil::neu(13.0 * s, 500, f.tinte)).ceil() + 20.0; let r = Rechteck::neu(x + b - kb, y, kb, h); m.knopf(id, r, 7.0, a); m.l.text(k, r.x + kb / 2.0, y + h / 2.0, &Stil::neu(13.0 * s, 500, f.link).mitte()); }
    h + 6.0
}
fn kachelhoehe(z: &Zustand, s: f32) -> f32 { (z.einst.menue.symbol as f32 + 24.0 + 2.0 * 12.6 * 1.35 * s).round() }
/// Kachel mit Symbol und bis zu zwei Zeilen Name
fn kachel(m: &mut Maler, z: &Zustand, id: &str, a: &App, r: Rechteck, s: f32) {
    let blass = z.start.zug.as_ref().is_some_and(|g| matches!(g.art, Zugart::Angeheftet(_)) && id.starts_with("pin:") && g.id == a.id); let deck = if blass { 0.35 } else { 1.0 };
    let q = Rechteck::neu(r.x + 2.0, r.y + 1.0, r.b - 4.0, r.h - 2.0); let u = m.knopf(id, q, 8.0, Aktion::Starten(a.id.clone(), None)); m.zonen.last_mut().unwrap().rechts = Aktion::StartMenue(a.id.clone());
    let g = z.einst.menue.symbol as f32; gross(m, id, &symbol(a), &a.name, r.x + (r.b - g) / 2.0, r.y + 10.0, g, u, zoom(z), deck);
    m.l.absatz(&a.name, r.x + r.b / 2.0, r.y + 10.0 + g + 6.0, r.b - 12.0, 2, &Stil::neu(12.6 * s, 400, m.f.tinte.deck(deck)).mitte());
}
fn raster(m: &mut Maler, z: &Zustand, vor: &str, v: &[&App], spalten: usize, x: f32, y: f32, b: f32, s: f32) -> f32 {
    let (zb, zh) = (b / spalten as f32, kachelhoehe(z, s)); for (i, a) in v.iter().enumerate() { kachel(m, z, &format!("{vor}:{}", a.id), a, Rechteck::neu(x + (i % spalten) as f32 * zb, y + (i / spalten) as f32 * zh, zb, zh), s) } v.len().div_ceil(spalten) as f32 * zh
}
/// Listenzeile mit Symbol, Name und Beschreibung
#[allow(clippy::too_many_arguments)]
fn zeile(m: &mut Maler, z: &Zustand, id: &str, bild: &str, name: &str, unter: &str, r: Rechteck, g: f32, s: f32, gewaehlt: bool, a: Aktion, rechts: Aktion) {
    let f = m.f; let q = r.innen(1.0); if gewaehlt { m.l.rund(q, 6.0, f.sanft) } let u = m.knopf(id, q, 6.0, a); m.zonen.last_mut().unwrap().rechts = rechts; let my = r.y + r.h / 2.0;
    gross(m, id, bild, name, r.x + 10.0, my - g / 2.0, g, u, zoom(z), 1.0); let tx = r.x + 10.0 + g + 12.0; let tb = r.x + r.b - tx - 10.0; let zwei = !unter.is_empty() && unter != name;
    m.l.text(name, tx, if zwei { my - 8.5 * s } else { my }, &Stil::neu(14.0 * s, 400, f.tinte).breit(tb)); if zwei { m.l.text(unter, tx, my + 9.0 * s, &Stil::neu(12.0 * s, 400, f.matt).breit(tb)); }
}
fn zeilenhoehe(g: f32, s: f32) -> f32 { (g + 12.0).max(40.0 * s).round() }
fn hinweistext(m: &mut Maler, text: &str, x: f32, y: f32, b: f32, s: f32) -> f32 { let f = m.f.matt; m.l.absatz(text, x + 4.0, y + 4.0, b - 8.0, 4, &Stil::neu(13.5 * s, 400, f)) + 12.0 }

fn seite(m: &mut Maler, z: &Zustand, x: f32, y0: f32, b: f32, s: f32) -> f32 {
    let e = &z.einst.menue; let mut y = y0; let v = z.angeheftet(); let spalten = e.spalten.clamp(1, 20) as usize; let kurz = spalten * e.reihen.max(1) as usize; let mehr = z.start.mehr_angeheftet;
    y += kopf(m, t("Angeheftet"), x, y, b, s, (v.len() > kurz).then(|| ("mehr", if mehr { t("Weniger anzeigen") } else { t("Alle anzeigen ›") }, Aktion::MehrAngeheftet)));
    let n = if mehr { v.len() } else { v.len().min(kurz) }; let (zb, zh) = (b / spalten as f32, kachelhoehe(z, s)); let ziel = z.start.zug.as_ref().map(|g| g.ziel);
    if v.is_empty() {
        let r = Rechteck::neu(x + 4.0, y, b - 8.0, 76.0 * s); if matches!(ziel, Some(Ziel::Anheften(_))) { m.l.rund(r, 8.0, m.f.akzent.deck(0.12)) } m.l.rahmen(r, 8.0, 1.0, if z.start.zug.is_some() { m.f.matt } else { m.f.linie });
        let f = m.f.matt; m.l.absatz(t("Noch nichts angeheftet. Apps hierher ziehen oder mit Rechtsklick „An Start anheften“ wählen."), x + b / 2.0, r.y + r.h / 2.0 - 19.0 * s, b - 48.0, 2, &Stil::neu(13.5 * s, 400, f).mitte()); m.marke("angeheftet", r, spalten, zb, r.h, 0); y += r.h;
    } else { let h = raster(m, z, "pin", &v[..n], spalten, x, y, b, s); m.marke("angeheftet", Rechteck::neu(x, y, b, h), spalten, zb, zh, n); if let Some(Ziel::Anheften(i)) = ziel { einfuegemarke(m, i, n, spalten, x, y, zb, zh) } y += h }
    if e.empfohlen {
        y += 18.0 * s; let n = e.empfohlen_anzahl.max(1) as usize; let mehr = z.start.mehr_empfohlen; y += kopf(m, t("Empfohlen"), x, y, b, s, (z.zuletzt.len() > n).then(|| ("mehr2", if mehr { t("Weniger") } else { t("Mehr ›") }, Aktion::MehrEmpfohlen)));
        if z.zuletzt.is_empty() { y += hinweistext(m, t("Zuletzt geöffnete Dateien erscheinen hier."), x, y, b, s) }
        let h = zeilenhoehe(30.0, s); let v: Vec<_> = z.zuletzt.iter().take(if mehr { 3 * n } else { n }).collect();
        for (i, d) in v.iter().enumerate() { let r = Rechteck::neu(x + (i % 2) as f32 * b / 2.0, y + (i / 2) as f32 * h, b / 2.0, h); datei(m, z, &format!("datei:{}", d.pfad.display()), &d.pfad, &z.format.wann(&d.wann, &z.jetzt), r, s, false) } y += v.len().div_ceil(2) as f32 * h;
    }
    if !e.alle { return y - y0 + 4.0 }
    y += 18.0 * s; let hk = kopf(m, t("Alle"), x, y, b, s, None); let f = m.f;
    for (i, (id, d, n, a)) in [("ansicht:k", zei::RASTER, t("Kategorie"), Ansicht::Kategorie), ("ansicht:r", zei::KACHELN, t("Raster"), Ansicht::Raster), ("ansicht:l", zei::LISTE, t("Liste"), Ansicht::Liste)].into_iter().enumerate() { let r = Rechteck::neu(x + b - (3 - i) as f32 * 38.0, y, 36.0, 32.0); let an = e.ansicht == a; if an { m.l.rund(r, 8.0, f.sanft) } m.strichknopf(id, r, d, 18.0, if an { f.link } else { f.tinte }, n, Aktion::Ansicht(a)) }
    y += hk;
    match e.ansicht {
        Ansicht::Kategorie => {
            let v = z.kategorien(); if v.is_empty() { return y - y0 + hinweistext(m, t("Alle Kategorien sind ausgeblendet. Unter „Startmenü einrichten“ lassen sie sich wieder zeigen."), x, y, b, s) }
            let g = e.kategoriesymbol as f32; let spalten = ((b / (g * 2.0 + 80.0)) as usize).max(2); let kb = b / spalten as f32; let kh = (g * 2.0 + 30.0 + 16.0 * s + 17.0 * s + 8.0).ceil();
            for (i, k) in v.iter().enumerate() { kategorie(m, z, k, i, Rechteck::neu(x + (i % spalten) as f32 * kb, y + (i / spalten) as f32 * kh, kb, kh), g, s) }
            let h = v.len().div_ceil(spalten) as f32 * kh; m.marke("kategorien", Rechteck::neu(x, y, b, h), spalten, kb, kh, v.len()); if let Some(Ziel::Kategorien(i)) = ziel { einfuegemarke(m, i, v.len(), spalten, x, y, kb, kh) } y += h;
        }
        Ansicht::Raster => { let v: Vec<&App> = z.apps.iter().filter(|a| !a.versteckt).collect(); y += raster(m, z, "app", &v, spalten, x, y, b, s) }
        Ansicht::Liste => {
            let h = zeilenhoehe(26.0, s); let mut letzter = String::new();
            for a in z.apps.iter().filter(|a| !a.versteckt) {
                let c = kern::suche::schlicht(&a.name).chars().next().map(|c| if c.is_alphabetic() { c.to_uppercase().collect() } else { "#".to_string() }).unwrap_or_default();
                if c != letzter { m.text(&c, x + 10.0, y + 20.0 * s, 14.0 * s, 600, f.link); y += 32.0 * s; letzter = c } zeile(m, z, &format!("app:{}", a.id), &symbol(a), &a.name, "", Rechteck::neu(x, y, b, h), 26.0, s, false, Aktion::Starten(a.id.clone(), None), Aktion::StartMenue(a.id.clone())); y += h;
            }
        }
    }
    y - y0 + 4.0
}
#[allow(clippy::too_many_arguments)]
fn einfuegemarke(m: &mut Maler, i: usize, n: usize, spalten: usize, x: f32, y: f32, zb: f32, zh: f32) {
    let (s, r) = if i > 0 && i == n && i.is_multiple_of(spalten) { (spalten, i / spalten - 1) } else { (i % spalten, i / spalten) }; let f = m.f.akzent; m.l.rund(Rechteck::neu(x + s as f32 * zb - 1.5, y + r as f32 * zh + 8.0, 3.0, zh - 16.0), 1.5, f)
}
fn datei(m: &mut Maler, z: &Zustand, id: &str, p: &std::path::Path, unter: &str, r: Rechteck, s: f32, gewaehlt: bool) { let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); zeile(m, z, id, dateisymbol(p), &name, unter, r, 30.0, s, gewaehlt, Aktion::Oeffnen(p.into()), Aktion::DateiMenue(p.into())) }
/// Karte einer Kategorie: die ersten vier Apps sind eigene Knöpfe, der Rest öffnet den Ordner
fn kategorie(m: &mut Maler, z: &Zustand, k: &Kategorie, i: usize, r: Rechteck, g: f32, s: f32) {
    let f = m.f; let id = format!("kat:{}", k.gruppe.kennung()); let zug = z.start.zug.as_ref(); let blass = zug.is_some_and(|q| q.art == Zugart::Kategorie(i)); let ziel = zug.is_some_and(|q| q.ziel == Ziel::In(i)); let deck = if blass { 0.35 } else { 1.0 };
    let kb = g * 2.0 + 30.0; let q = Rechteck::neu(r.x + (r.b - kb) / 2.0, r.y + 8.0 * s, kb, kb); let u = m.ueber(&id, r); let za = m.weich.wert(&format!("{id}#ziel"), 0.0, if ziel { 1.0 } else { 0.0 });
    let wuchs = 1.0 + ((zoom(z).min(1.08) - 1.0) * u).max(0.1 * za); let d = kb * (wuchs - 1.0) / 2.0; let q2 = Rechteck::neu(q.x - d, q.y - d, kb + 2.0 * d, kb + 2.0 * d);
    if u > 0.02 { m.l.schatten(q2, 10.0, 3.0, 14.0, Farbe::hex(0x0A1222).deck(0.14 * u)) }
    m.l.rund(q2, 10.0, f.feld.misch(f.sanft, 0.75 * u).deck(deck)); m.l.rahmen(q2, 10.0, 1.0, f.linie.deck(deck)); if ziel || m.fokus == Some(&id) { m.l.rahmen(q2, 10.0, 2.0, f.link) }
    m.zone(&id, r, Aktion::Ordner(Some(k.gruppe))).rechts = Aktion::KategorieMenue(k.gruppe); let innen = (kb - 2.0 * g - 8.0) / 2.0;
    for (j, a) in k.apps.iter().take(4).enumerate() {
        let (ax, ay) = (q.x + innen + (j % 2) as f32 * (g + 8.0), q.y + innen + (j / 2) as f32 * (g + 8.0)); let id = format!("mini:{}", a.id); let r = Rechteck::neu(ax - 3.0, ay - 3.0, g + 6.0, g + 6.0); let v = m.ueber(&id, r);
        if m.fokus == Some(&id) { m.l.rahmen(r, 7.0, 2.0, f.link) } gross(m, &id, &symbol(a), &a.name, ax, ay, g, v, zoom(z), deck); let zo = m.zone(&id, r, Aktion::Starten(a.id.clone(), None)); zo.rechts = Aktion::StartMenue(a.id.clone()); zo.hinweis = a.name.clone();
    }
    m.l.text(&k.name, r.x + r.b / 2.0, q.y + kb + 8.0 * s + 8.5 * s, &Stil::neu(12.6 * s, 400, f.tinte.deck(deck)).mitte().breit(r.b - 8.0));
}
/// Knöpfe der Fusszeile in fester Reihenfolge: Kennung, Zeichen, Name, Aktion, möglich
pub fn knoepfe(z: &Zustand) -> [(&'static str, &'static str, &'static str, Aktion, bool); 7] {
    [("sperren", zei::SCHLOSS, "Sperren", Aktion::Sperren, true), ("standby", zei::MOND, "Standby", Aktion::Standby, z.kann.standby), ("ruhezustand", zei::RUHEZUSTAND, "Ruhezustand", Aktion::Ruhezustand, z.kann.ruhezustand), ("neustart", zei::NEU, "Neu starten", Aktion::Fragen(Ende::Neustart), z.kann.neustart),
     ("aus", zei::AUS, "Herunterfahren", Aktion::Fragen(Ende::Aus), z.kann.aus), ("abmelden", zei::ABMELDEN, "Abmelden", Aktion::Fragen(Ende::Abmelden), true), ("wechseln", zei::WECHSELN, "Benutzer wechseln", Aktion::BenutzerWechseln, true)]
}
/// Knöpfe links (nah am Startknopf), Benutzer rechts
fn fusszeile(m: &mut Maler, z: &Zustand, x: f32, y: f32, b: f32, s: f32) {
    let f = m.f; let mut kx = x; m.strichknopf("einrichten", Rechteck::neu(kx, y, 40.0, 40.0), zei::REGLER, 19.0, f.tinte, t("Startmenü einrichten"), Aktion::Einrichten(Some(crate::zustand::Reiter::Darstellung))); kx += 46.0;
    for (id, d, n, a, da) in knoepfe(z) { if da && z.einst.menue.knoepfe.iter().any(|k| k == id) { m.strichknopf(id, Rechteck::neu(kx, y, 40.0, 40.0), d, 19.0, f.tinte, t(n), a); kx += 46.0 } }
    if !z.einst.menue.benutzer { return } let g = 32.0; let platz = (x + b - kx - g - 34.0).max(0.0); let st = Stil::neu(14.0 * s, 400, f.tinte); let nb = m.l.mittel.textbreite(&z.benutzer, &st).min(platz).min(b * 0.4).ceil();
    let r = Rechteck::neu(x + b - g - nb - 22.0, y, g + nb + 22.0, 40.0); m.knopf("benutzer", r, 8.0, Aktion::BenutzerEinst); m.zonen.last_mut().unwrap().hinweis = t("Benutzer-Einstellungen öffnen").into(); m.l.text(&z.benutzer, r.x + 8.0, y + 20.0, &st.breit(nb + 0.5));
    let q = Rechteck::neu(x + b - g - 4.0, y + 4.0, g, g); if let Some(p) = z.bilder.get("benutzer") { m.l.foto(p, q, g / 2.0) } else { m.l.kreis(q.x + g / 2.0, q.y + g / 2.0, g / 2.0, f.akzent); let c: String = z.benutzer.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default(); m.l.text(&c, q.x + g / 2.0, q.y + g / 2.0, &Stil::neu(15.0, 600, f.auf).mitte()); }
}

// ---- Suche
/// Seiten der Einstellungen: Kennung, Name, Suchworte
const SEITEN: [(&str, &str, &str); 13] = [("wiederherstellung", "Wiederherstellung", "stand stände snapshot zurücksetzen werkzustand sicherung timeshift restauration restaurer ripristino recovery restore backup"), ("bildschirm", "Bildschirm", "anzeige auflösung skalierung monitor hz nachtlicht display ecran schermo"), ("ton", "Ton", "lautsprecher mikrofon lautstärke audio sound son suono"), ("aussehen", "Aussehen", "hintergrund farben hell dunkel schrift thema wallpaper dark apparence aspetto"), ("internet", "Internet", "wlan netzwerk wifi vpn lan kabel network reseau rete"),
    ("geraete", "Geräte", "bluetooth maus touchpad tastatur mouse keyboard"), ("drucker", "Drucker", "drucken scanner printer print imprimante stampante"), ("handy", "Handy", "telefon smartphone android iphone koppeln kde connect phone téléphone telefono"), ("firewall", "Firewall", "schutz port ufw gufw pare-feu protection protezione"), ("apps", "Apps", "standardprogramme autostart texteditor browser default"), ("energie", "Energie", "strom akku standby energiesparen leistung blockieren abdunkeln power battery sleep batterie veille batteria sospensione"), ("sicherheit", "Sicherheit", "passwort fingerabdruck yubikey benutzer password security empreinte sicurezza"), ("system", "System", "updates info speicher sprache zeit datum region language storage langue lingua")];
/// Ein Treffer der Suche in gezeigter Reihenfolge; Enter nimmt den ersten
pub struct Fund { pub gruppe: &'static str, pub name: String, pub unter: String, pub bild: String, pub tun: Aktion, pub rechts: Aktion }
pub fn gefunden(z: &Zustand, wort: &str) -> Vec<Fund> {
    let mut v = vec![]; let beliebt = |i: &str| z.einst.starts.get(i).copied().unwrap_or(0);
    if let Some(e) = kern::rechnen::rechnen(wort) { v.push(Fund { gruppe: "Rechner", name: format!("= {e}"), unter: t("Enter kopiert das Ergebnis").into(), bild: ":calc".into(), tun: Aktion::Kopieren(e), rechts: Aktion::Nichts }) }
    let (ein, apps): (Vec<&App>, Vec<&App>) = kern::suche::apps(&z.apps, wort, beliebt).into_iter().partition(|a| a.gruppe() == Gruppe::Einstellungen && a.id != "suieinstellungen");
    let app = |g: &'static str, a: &App| Fund { gruppe: g, name: a.name.clone(), unter: if a.kommentar.is_empty() { a.gattung.clone() } else { a.kommentar.clone() }, bild: symbol(a), tun: Aktion::Starten(a.id.clone(), None), rechts: Aktion::StartMenue(a.id.clone()) };
    let w = kern::suche::schlicht(wort); let mut seiten: Vec<Fund> = vec![];
    if z.app("suieinstellungen").is_some() { seiten.extend(SEITEN.iter().filter(|(_, n, k)| w.chars().count() > 1 && (kern::suche::schlicht(t(n)).starts_with(&w) || kern::suche::schlicht(k).split(' ').any(|k| k.starts_with(&w)))).map(|(id, n, _)| Fund { gruppe: "Einstellungen", name: t(n).into(), unter: t("Einstellungen").into(), bild: ":set".into(), tun: Aktion::Befehl(vec!["suieinstellungen".into(), id.to_string()]), rechts: Aktion::Nichts })) }
    // „Drucker“ und Enter soll die Druckerseite öffnen, nicht die Einstellungen allgemein: gibt es eine passende Seite, entfällt die App, ausser ihr Name ist gemeint. Heisst eine Seite oder ein Werkzeug so („Laufwerke“) und keine App, stehen sie zuoberst
    let heisst = |n: &str| kern::suche::schlicht(n).split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(&w));
    let apps: Vec<&App> = apps.into_iter().filter(|a| a.id != "suieinstellungen" || seiten.is_empty() || heisst(&a.name)).collect(); let vorn = (seiten.iter().any(|q| heisst(&q.name)) || ein.iter().take(5).any(|a| heisst(&a.name))) && !apps.iter().any(|a| heisst(&a.name));
    seiten.extend(ein.iter().take(5).map(|a| app("Einstellungen", a))); if vorn { v.append(&mut seiten) } v.extend(apps.iter().take(8).map(|a| app("Apps", a))); v.append(&mut seiten); let heim = kern::heim_ordner();
    v.extend(z.start.treffer.iter().map(|p| Fund { gruppe: "Dokumente", name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), unter: p.parent().map(|o| o.strip_prefix(&heim).map(|r| if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }).unwrap_or_else(|_| o.display().to_string())).unwrap_or_default(), bild: Some(p).filter(|p| p.is_dir()).and_then(|p| kern::schreibtisch::ordnersymbol(p)).unwrap_or_else(|| dateisymbol(p).into()), tun: Aktion::Oeffnen(p.clone()), rechts: Aktion::DateiMenue(p.clone()) })); v
}
fn ergebnisse(m: &mut Maler, z: &Zustand, wort: &str, x: f32, y0: f32, b: f32, s: f32) -> f32 {
    let v = gefunden(z, wort); if v.is_empty() { let f = m.f.matt; let r = m.schnitt.unwrap_or_default(); m.l.text(&tf("Keine Ergebnisse für „{}“", wort), x + b / 2.0, y0 + r.h / 2.0, &Stil::neu(14.0 * s, 400, f).mitte().breit(b - 20.0)); return 0.0 }
    let (mut y, mut letzte, h) = (y0, "", zeilenhoehe(28.0, s));
    for (i, q) in v.into_iter().enumerate() { if q.gruppe != letzte { let f = m.f.matt; m.text(t(q.gruppe), x + 10.0, y + 17.0 * s, 12.5 * s, 600, f); y += 30.0 * s; letzte = q.gruppe } zeile(m, z, &format!("treffer:{i}"), &q.bild, &q.name, &q.unter, Rechteck::neu(x, y, b, h), 28.0, s, i == 0 && m.fokus.is_none(), q.tun, q.rechts); y += h }
    y - y0 + 4.0
}

// ---- Darüberliegendes
fn ordner(m: &mut Maler, z: &Zustand, k: Rechteck, g: Gruppe, s: f32, an: bool) {
    let f = m.f; let e = &z.einst.menue; let apps = z.in_gruppe(g); let sym = e.symbol as f32; let spalten = (((k.b - 60.0) / (sym + 70.0)) as usize).min(e.spalten as usize).max(3); let zb = sym + 70.0 * s; let b = (spalten as f32 * zb + 40.0).min(k.b - 40.0); let zh = kachelhoehe(z, s); let ganz = apps.len().div_ceil(spalten) as f32 * zh;
    let h = (16.0 + 38.0 + 14.0 + ganz + 20.0).min(k.h - 60.0).max(160.0); let r = Rechteck::neu(k.x + ((k.b - b) / 2.0).round(), k.y + ((k.h - h) / 2.0).round(), b, h); karte(m, r); if an { m.zone("ordner", r, Aktion::Nichts).tastatur = false }
    let (x, y, bi) = (r.x + 20.0, r.y + 16.0, b - 40.0); let name = z.gruppenname(g); let knopf = |m: &mut Maler, i: usize, id: &str, d: &'static str, n: &'static str, a: Aktion| m.strichknopf(id, Rechteck::neu(x + bi - (i + 1) as f32 * 38.0, y, 36.0, 38.0), d, 18.0, m.f.tinte, t(n), a);
    knopf(m, 0, "o:zu", zei::ZU, "Schliessen", Aktion::Ordner(None)); knopf(m, 1, "o:programme", zei::STELLEN, "Programme bearbeiten", Aktion::Einrichten(Some(crate::zustand::Reiter::Programme)));
    if z.start.umbenennen { knopf(m, 2, "o:ja", zei::HAKEN, "Übernehmen", Aktion::Umbenennen(false)); m.feld(Rechteck::neu(x, y, bi - 126.0, 38.0), z.start.feld("ordnername"), g.name(), "") }
    else { knopf(m, 2, "o:name", zei::NAME, "Umbenennen", Aktion::Umbenennen(true)); let tb = m.l.mittel.textbreite(&name, &Stil::neu(17.0 * s, 600, f.tinte)).min(bi - 126.0).ceil(); m.knopf("o:titel", Rechteck::neu(x - 8.0, y, tb + 16.0, 38.0), 7.0, Aktion::Umbenennen(true)); let zo = m.zonen.last_mut().unwrap(); zo.hinweis = t("Zum Umbenennen anklicken").into(); m.l.text(&name, x, y + 19.0, &Stil::neu(17.0 * s, 600, f.tinte).breit(bi - 126.0)); }
    let oben = y + 38.0 + 14.0; m.rollbar("ordner", Rechteck::neu(x, oben, bi, r.y + h - 20.0 - oben), |m| raster(m, z, "oapp", &apps, spalten, x, oben, bi, s)); if !an { m.zonen.retain(|z| !(z.id.starts_with("o:") || z.id.starts_with("oapp:"))) }
}
fn karte(m: &mut Maler, r: Rechteck) { let f = m.f; m.l.schatten(r, 12.0, 6.0, 34.0, Farbe::hex(0x0A1222).deck(0.42)); m.l.rund(r, 12.0, f.voll); m.l.rahmen(r, 12.0, f.dick, f.rand) }
fn nachfrage(m: &mut Maler, z: &Zustand, k: Rechteck, q: &crate::zustand::Verschiebung, s: f32, an: bool) {
    let f = m.f; let b = (420.0 * s).min(k.b - 48.0); let (text, klein) = (tf("„{}“ verschieben?", &q.name) + " " + &tf("Neue Kategorie: „{}“.", &z.gruppenname(q.nach)), t("Das gilt für das ganze Menü, wie im Menü-Editor, und lässt sich rückgängig machen."));
    let (s1, s2) = (Stil::neu(14.0 * s, 400, f.tinte), Stil::neu(12.5 * s, 400, f.matt)); let (h1, h2) = (m.l.mittel.absatzhoehe(&text, &s1, b - 40.0, 4), m.l.mittel.absatzhoehe(klein, &s2, b - 40.0, 3)); let h = 20.0 + 24.0 + 12.0 + h1 + 10.0 + h2 + 18.0 + 38.0 + 20.0;
    let r = Rechteck::neu(k.x + ((k.b - b) / 2.0).round(), k.y + ((k.h - h) / 2.0).round(), b, h); karte(m, r); m.text(t("Programm verschieben"), r.x + 20.0, r.y + 32.0, 16.5 * s, 600, f.tinte); m.l.absatz(&text, r.x + 20.0, r.y + 56.0, b - 40.0, 4, &s1); m.l.absatz(klein, r.x + 20.0, r.y + 66.0 + h1, b - 40.0, 3, &s2);
    if !an { return } m.zone("frage", r, Aktion::Nichts).tastatur = false; let (ja, nein) = (t("Ja, verschieben"), t("Nein")); let st = Stil::neu(13.5, 500, f.tinte); let bj = m.l.mittel.textbreite(ja, &st).ceil() + 36.0; let bn = m.l.mittel.textbreite(nein, &st).ceil() + 36.0; let y = r.y + h - 58.0;
    m.textknopf("v:ja", Rechteck::neu(r.x + b - 20.0 - bn - 10.0 - bj, y, bj, 38.0), ja, true, Aktion::Verschieben(q.id.clone(), q.nach)); m.textknopf("v:nein", Rechteck::neu(r.x + b - 20.0 - bn, y, bn, 38.0), nein, false, Aktion::VerschiebenNein);
}
fn meldung(m: &mut Maler, k: Rechteck, n: &crate::zustand::Meldung, s: f32, an: bool) {
    let f = m.f; let st = Stil::neu(13.5 * s, 400, f.tinte); let kb = if n.rueck.is_some() { m.l.mittel.textbreite(t("Rückgängig"), &Stil::neu(13.5, 500, f.tinte)).ceil() + 28.0 } else { 0.0 }; let platz = k.b - 40.0 - 28.0 - if kb > 0.0 { kb + 12.0 } else { 0.0 };
    let tb = m.l.mittel.textbreite(&n.text, &st).ceil().min(platz); let th = m.l.mittel.absatzhoehe(&n.text, &st, tb + 1.0, 3); let h = (th + 18.0).max(50.0); let b = tb + 28.0 + if kb > 0.0 { kb + 12.0 } else { 0.0 }; let r = Rechteck::neu(k.x + ((k.b - b) / 2.0).round(), k.y + k.h - 74.0 - h, b, h);
    m.l.schatten(r, 10.0, 4.0, 22.0, Farbe::hex(0x0A1222).deck(0.3)); m.l.rund(r, 10.0, f.voll); m.l.rahmen(r, 10.0, 1.0, f.linie); m.l.absatz(&n.text, r.x + 14.0, r.y + (h - th) / 2.0, tb + 1.0, 3, &st); if !an { return } m.zone("meldung", r, Aktion::Nichts).tastatur = false; if kb > 0.0 { m.textknopf("meldung:zurueck", Rechteck::neu(r.x + b - 8.0 - kb, r.y + (h - 34.0) / 2.0, kb, 34.0), t("Rückgängig"), false, Aktion::Rueckgaengig) }
}
/// Symbol an der Maus samt Hinweis, was beim Loslassen geschieht
fn zug(m: &mut Maler, z: &Zustand, k: Rechteck, s: f32) {
    let Some(q) = &z.start.zug else { return }; let f = m.f; let g = (z.einst.menue.symbol as f32 * 1.15).round(); let (x, y) = (q.pos.0 - g / 2.0, q.pos.1 - g / 2.0);
    m.l.schatten(Rechteck::neu(x, y, g, g).innen(g * 0.1), g * 0.2, 5.0, 18.0, Farbe::hex(0x0A1222).deck(0.35)); if matches!(q.art, Zugart::Kategorie(_)) { m.l.rund(Rechteck::neu(x, y, g, g), 10.0, f.sanft); m.l.rahmen(Rechteck::neu(x, y, g, g), 10.0, 1.0, f.linie); m.l.strich(zei::RASTER, x + g * 0.25, y + g * 0.25, g * 0.5, 2.0, f.link) } else if q.symbol.is_empty() || !m.l.symbol_deck(&q.symbol, x, y, g, 0.92) { appsymbol(m, "", &q.name, x, y, g) }
    let text = match q.ziel { Ziel::Keins => return, Ziel::Anheften(_) => if matches!(q.art, Zugart::Angeheftet(_)) { t("Hier ablegen").to_string() } else { t("Anheften").into() }, Ziel::Leiste(_) => t("An die Leiste anheften").into(), Ziel::Tisch(_) => t("Auf den Desktop").into(), Ziel::Kategorien(_) => t("Kategorie hierhin").into(), Ziel::In(i) => match z.kategorien().get(i) { Some(k) => tf("In „{}“ verschieben …", &k.name), None => return } };
    let st = Stil::neu(12.5 * s, 500, f.auf); let b = m.l.mittel.textbreite(&text, &st).ceil() + 16.0; let hx = (q.pos.0 + g / 2.0 + 6.0).min(k.x + k.b - b - 4.0); let hy = q.pos.1 + g / 2.0 - 4.0; m.l.rund(Rechteck::neu(hx, hy, b, 25.0), 6.0, f.akzent); m.l.text(&text, hx + 8.0, hy + 12.5, &st);
}

// ---- Wetter
fn wetter(m: &mut Maler, z: &Zustand, k: Rechteck) {
    let (f, w) = (m.f, &z.einst.wetter); let s = w.schrift as f32 / 100.0; m.karte(k, 12.0); m.zone("wetter", k, Aktion::WetterKlick).hinweis = String::new(); if m.fokus == Some("wetter") { m.l.rahmen(k, 12.0, 2.0, f.link) } let r = 18.0; let (x, b) = (k.x + r, k.b - 2.0 * r); let mut y = k.y + r;
    m.l.text(w.ort.as_ref().map(|o| o.name.as_str()).unwrap_or(t("Wetter")), x, y + 10.0 * s, &Stil::neu(15.0 * s, 600, f.tinte).breit(b)); y += 20.0 * s + 8.0;
    if let Some(l) = &z.wetter {
        let g = (w.symbol as f32).min(b * 0.5); let h = g.max(52.0 * s); let einheit = if z.fahrenheit() { "F" } else { "C" }; let grad = z.grad(l.jetzt) + einheit; m.l.text(&grad, x, y + h / 2.0, &Stil::neu(40.0 * s, 400, f.tinte).sperren(-0.03).breit(b - g)); m.l.symbol(&format!(":{}", kern::wetter::bild(l.jetzt_code, l.tag)), x + b - g, y + (h - g) / 2.0, g); y += h + 6.0;
        m.l.text(t(kern::wetter::art(l.jetzt_code).1), x, y + 9.5 * s, &Stil::neu(14.0 * s, 500, f.tinte).breit(b)); y += 19.0 * s + 6.0;
    }
    y += m.l.absatz(&z.format.datum_lang(z.jetzt.date_naive()), x, y, b, 2, &Stil::neu(13.5 * s, 400, f.matt)) + 4.0; m.text(&z.format.uhr(&z.jetzt), x, y + 13.0 * s, 19.0 * s, 600, f.tinte); y += 26.0 * s + 8.0;
    let unten = k.y + k.h - r - 15.0 * s; let quelle = match &z.wetter { Some(l) if l.stand > 0 => format!("Open-Meteo · {}", chrono::DateTime::from_timestamp(l.stand, 0).map(|d| z.format.uhr(&d.with_timezone(&chrono::Local))).unwrap_or_default()), _ => t("Wetterdaten: Open-Meteo").to_string() }; m.l.text(&quelle, x, unten + 7.5 * s, &Stil::neu(12.0 * s, 400, if f.glas.is_some() { f.matt } else { f.matt.deck(0.85) }).breit(b));
    let Some(l) = &z.wetter else { let text = if w.ort.is_none() { "Anklicken, um einen Ort zu wählen." } else if z.wetter_fehler { "Das Wetter ist gerade nicht erreichbar. Zum Wiederholen anklicken." } else { "Wird geladen …" }; m.l.absatz(t(text), x, y + 6.0, b, 5, &Stil::neu(13.5 * s, 400, f.matt)); return };
    trennlinie(m, x, y + 2.0, b); y += 10.0; let heute = z.jetzt.date_naive(); let tage: Vec<_> = l.tage.iter().filter(|d| d.datum > heute).take(w.tage as usize).collect(); let g = w.tagsymbol as f32; let mind = g.max(35.0 * s) + 4.0; let n = tage.len().min(((unten - 8.0 - y) / mind).max(0.0) as usize); if n == 0 { return } let h = ((unten - 8.0 - y) / n as f32).min(mind + 22.0);
    for (i, d) in tage.into_iter().take(n).enumerate() {
        let my = y + h * (i as f32 + 0.5); m.text(&z.format.wochentag_kurz(d.datum), x, my - 8.0 * s, 14.5 * s, 600, f.tinte); m.text(&z.format.tag_monat(d.datum), x, my + 9.0 * s, 12.0 * s, 400, f.matt); let (bild, text) = kern::wetter::art(d.code); m.l.symbol(&format!(":{bild}"), x + 52.0 * s, my - g / 2.0, g); let _ = text;
        m.l.text(&z.grad(d.hoch), x + b - 40.0 * s, my, &Stil::neu(14.5 * s, 500, f.tinte).rechts()); m.l.text(&z.grad(d.tief), x + b, my, &Stil::neu(14.5 * s, 400, f.matt).rechts()); if i + 1 < n { trennlinie(m, x, y + h * (i as f32 + 1.0) - 0.5, b) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lage_der_karten() {
        let mut z = Zustand::neu(); z.einst = Default::default(); let s = (1920.0, 1080.0); let g = masse(&z, s); let (w, k) = karten(&z, g, s); let w = w.unwrap(); assert_eq!((k.b, k.h, w.b, w.h, k.x - w.x - w.b), (742.0, 819.0, 240.0, 819.0, 12.0)); assert_eq!((w.x - 48.0, g.1 - k.y - k.h), (0.0, 12.0));
        z.einst.menue.lage = Lage::Links; assert_eq!(karten(&z, masse(&z, s), s).0.unwrap().x, 12.0); z.einst.menue.lage = Lage::Rechts; let g = masse(&z, s); let k = karten(&z, g, s).1; assert_eq!(k.x + k.b, g.0 - 12.0); z.einst.wetter.rechts = true; let (w, k) = karten(&z, g, s); assert!(w.unwrap().x > k.x);
        // Kleine Schirme: alles bleibt sichtbar
        for s in [(1366.0, 768.0), (1024.0, 600.0), (800.0, 600.0), (640.0, 480.0)] { for l in [Lage::Links, Lage::Mitte, Lage::Rechts] { z.einst.menue.lage = l; let g = masse(&z, s); let (w, k) = karten(&z, g, s); for r in [Some(k), w].into_iter().flatten() { assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.b <= g.0 + 0.5 && r.y + r.h <= g.1 + 0.5, "{s:?} {l:?} {r:?}") } } }
    }
    #[test] fn seiten_uebersetzt() { for (_, n, _) in SEITEN { assert!(kern::sprache::TEXTE.iter().any(|z| z[0] == n), "{n}") } for g in ["Rechner", "Apps", "Einstellungen", "Dokumente"] { assert!(kern::sprache::TEXTE.iter().any(|z| z[0] == g), "{g}") } }
    #[test] fn seite_vor_einstellungen() {
        let a = |id: &str, name: &str, worte: &[&str], kat: &str| App { id: id.into(), name: name.into(), worte: worte.iter().map(|w| w.to_string()).collect(), kategorien: vec![kat.into()], ..Default::default() };
        let mut z = Zustand::neu(); z.apps = vec![a("suieinstellungen", "Einstellungen", &["Drucker", "Firewall", "WLAN"], "Settings"), a("scan", "Sui-Scanner", &["scannen"], "Office"), a("suisysteminfo", "Sui-Systeminfo", &["Systemmonitor", "Taskmanager"], "System")];
        let n = |w: &str| gefunden(&z, w).into_iter().map(|q| q.name).collect::<Vec<_>>();
        for (w, erstes) in [("Drucker", "Drucker"), ("druck", "Drucker"), ("Firewall", "Firewall"), ("wlan", "Internet"), ("Einst", "Einstellungen"), ("standby", "Energie"), ("scan", "Sui-Scanner"), ("sys", "Sui-Systeminfo"), ("taskman", "Sui-Systeminfo")] { assert_eq!(n(w)[0], erstes, "{w}") }
        assert!(!n("Drucker").contains(&"Einstellungen".to_string())); assert_eq!(n("scan"), ["Sui-Scanner", "Drucker"]);
    }
}
