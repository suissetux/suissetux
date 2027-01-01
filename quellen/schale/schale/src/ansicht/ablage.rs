// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zwischenablage mit Verlauf (Windows-Taste + V): anklicken fügt ein, Nadel und Papierkorb stehen offen bei jedem Eintrag
use super::*;
use crate::{aktion::Aktion, baukasten::zeichen as zei, daten::{Ablageart, Ablagezeile}};
use kern::{t, tf};
pub const BREITE: f32 = 420.0; pub const HOEHE: f32 = 640.0;
const P: f32 = 18.0; const KNOEPFE: f32 = 40.0; const BILD: f32 = 132.0;
const TEXT: f32 = BREITE - 2.0 * P - 30.0 - KNOEPFE;
/// Masse eines Bildes in der Karte: nie grösser als das Original, nie höher als `BILD`
fn bildmass(b: f32, h: f32) -> (f32, f32) { let m = (TEXT / b.max(1.0)).min(BILD / h.max(1.0)).min(1.0); ((b * m).max(12.0), (h * m).max(12.0)) }
fn stil(f: Farbe) -> Stil { Stil::neu(14.0, 400, f) }
fn hoehe(m: &mut Maler, z: &Zustand, e: &Ablagezeile) -> f32 {
    let i = match &e.art { Ablageart::Text(s) => m.l.mittel.absatzhoehe(s, &stil(m.f.tinte), TEXT, 3), Ablageart::Bild => z.ablage_bilder.get(&e.nr).map_or(BILD, |b| bildmass(b.0.0 as f32, b.0.1 as f32).1), Ablageart::Dateien(v) => 22.0 * v.len().min(3) as f32 }; (i + 44.0).max(76.0)
}
fn eintrag(m: &mut Maler, z: &Zustand, e: &Ablagezeile, r: Rechteck) {
    let f = m.f; let id = format!("ab:{}", e.nr); let u = m.ueber(&id, r); let druck = if m.gedrueckt == Some(&id) { 0.12 } else { 0.0 };
    m.l.rund(r, 12.0, f.karte.misch(f.sanft, u).misch(f.akzent, druck)); if m.fokus == Some(&id) { m.l.rahmen(r, 12.0, 2.0, f.link) } else { m.l.rahmen(r, 12.0, 1.0, f.linie) } m.zone(&id, r, Aktion::AblageNehmen(e.nr));
    let (x, y) = (r.x + 15.0, r.y + 13.0); let unten = r.y + r.h - 17.0;
    let was = match &e.art {
        Ablageart::Text(s) => { m.l.absatz(s, x, y, TEXT, 3, &stil(f.tinte)); String::new() }
        Ablageart::Bild => { if let Some((g, b)) = z.ablage_bilder.get(&e.nr) { let (bb, bh) = bildmass(g.0 as f32, g.1 as f32); let q = Rechteck::neu(x, y, bb, bh); m.l.foto(b, q, 6.0); m.l.rahmen(q, 6.0, 1.0, f.linie); format!("{} × {}", g.0, g.1) } else { t("Bild").to_string() } }
        Ablageart::Dateien(v) => { for (i, n) in v.iter().take(3).enumerate() { let my = y + 11.0 + i as f32 * 22.0; m.l.strich(zei::DATEI, x, my - 8.0, 16.0, 1.8, f.link); let mehr = if i == 2 && v.len() > 3 { format!("{n}  …") } else { n.clone() }; m.l.text(&mehr, x + 24.0, my, &stil(f.tinte).breit(TEXT - 24.0)); } if v.len() == 1 { t("1 Datei").to_string() } else { tf("{} Dateien", &v.len().to_string()) } }
    };
    let zeit = if e.zeit.date_naive() == z.jetzt.date_naive() { z.format.uhr(&e.zeit) } else { z.format.datum(e.zeit.date_naive()) }; m.l.text(&if was.is_empty() { zeit } else { format!("{was} · {zeit}") }, x, unten, &Stil::neu(12.0, 400, f.matt).breit(TEXT));
    let kx = r.x + r.b - KNOEPFE - 2.0; let g = 32.0; let nadel = Rechteck::neu(kx + 2.0, r.y + 5.0, g, g);
    if e.fest { m.l.rund(nadel, 8.0, f.sanft) } m.strichknopf(&format!("{id}#n"), nadel, zei::NADEL, 17.0, if e.fest { f.link } else { f.matt }, "", Aktion::AblageAnheften(e.nr, !e.fest));
    m.strichknopf(&format!("{id}#w"), Rechteck::neu(kx + 2.0, r.y + r.h - 5.0 - g, g, g), zei::TONNE, 17.0, f.matt, "", Aktion::AblageLoeschen(e.nr));
}
pub fn ablage(m: &mut Maler, z: &Zustand, b: f32, h: f32) {
    let f = m.f; let an = z.einst.ablage_verlauf; let ib = BREITE - 2.0 * P; let (fest, neu): (Vec<_>, Vec<_>) = z.ablage.iter().partition(|e| e.fest);
    let mut teile: Vec<(Option<&str>, &Ablagezeile, f32)> = vec![];
    for (titel, v) in [(t("Angeheftet"), &fest), (t("Zuletzt kopiert"), &neu)] { for (i, e) in v.iter().enumerate() { let eh = hoehe(m, z, e); teile.push(((i == 0 && !fest.is_empty()).then_some(titel), e, eh)) } }
    let inhalt: f32 = teile.iter().map(|(t, _, h)| h + 8.0 + if t.is_some() { 30.0 } else { 0.0 }).sum(); let (kopf, fuss) = (62.0, 66.0); let platz = (h - LUFT - RAND.min(h * 0.05).max(LUFT)).min(HOEHE) - kopf - fuss; let mitte = if teile.is_empty() { 168.0 } else { inhalt.min(platz) };
    let kh = kopf + mitte + fuss; let k = Rechteck::neu(b - z.einst.kartenrand(LUFT) - BREITE, h - LUFT - kh, BREITE, kh); m.karte(k, 16.0); m.grundieren(k, 16.0); let x = k.x + P;
    m.l.strich(zei::EINFUEGEN, x, k.y + 20.0, 20.0, 2.0, f.link); m.text(t("Zwischenablage"), x + 30.0, k.y + 30.0, 16.0, 600, f.tinte);
    if !neu.is_empty() || z.ablage_da { let s = t("Alle löschen"); let st = Stil::neu(13.5, 500, f.link); let kb = m.l.mittel.textbreite(s, &st).ceil() + 20.0; let r = Rechteck::neu(k.x + k.b - 8.0 - kb, k.y + 15.0, kb, 30.0); m.knopf("ableeren", r, 7.0, Aktion::AblageLeeren); m.l.text(s, r.x + kb / 2.0, k.y + 30.0, &st.mitte()); }
    let y = k.y + kopf;
    if teile.is_empty() {
        let mx = k.x + k.b / 2.0; m.l.kreis(mx, y + 38.0, 30.0, f.sanft); m.l.strich(zei::KOPIE, mx - 14.0, y + 24.0, 28.0, 2.0, f.link);
        let (a, c) = if an && z.ablage_da { ("Nicht im Verlauf", "Das zuletzt Kopierte ist geschützt, zu gross oder von unbekannter Art. Einfügen lässt es sich trotzdem.") } else if an { ("Noch nichts kopiert", "Kopierte Texte, Bilder und Dateien erscheinen hier. Ein Klick fügt sie wieder ein.") } else { ("Der Verlauf ist aus", "Es bleibt nur das zuletzt Kopierte. Schalten Sie den Verlauf unten ein, um mehr zu behalten.") };
        m.l.text(t(a), mx, y + 90.0, &Stil::neu(15.0, 600, f.tinte).mitte().breit(ib)); let st = Stil::neu(13.0, 400, f.matt); let v = m.l.mittel.umbruch(t(c), &st, ib - 40.0, 3); for (i, s) in v.iter().enumerate() { m.l.text(s, mx, y + 114.0 + i as f32 * st.zeile(), &st.mitte().breit(ib)); }
    } else {
        m.rollbar("ablage", Rechteck::neu(k.x + P - 4.0, y, ib + 8.0, mitte), |m| { let mut yy = y; for (titel, e, eh) in &teile { if let Some(s) = titel { m.text(s, x + 2.0, yy + 11.0, 12.5, 600, f.matt); yy += 30.0 } eintrag(m, z, e, Rechteck::neu(x, yy, ib, *eh)); yy += eh + 8.0 } yy - y });
    }
    let fy = k.y + kh - fuss; m.l.rund(Rechteck::neu(k.x + 1.0, fy, k.b - 2.0, 1.0), 0.0, f.linie); let r = Rechteck::neu(k.x + 8.0, fy + 8.0, k.b - 16.0, fuss - 16.0); let my = r.y + r.h / 2.0; m.knopf("abmerken", r, 10.0, Aktion::AblageMerken);
    m.l.text(t("Verlauf merken"), x, my - 9.0, &Stil::neu(14.0, 500, f.tinte).breit(ib - 60.0)); m.l.text(t("Nur Angeheftetes bleibt nach dem Abmelden"), x, my + 10.0, &Stil::neu(12.0, 400, f.matt).breit(ib - 60.0)); m.schalter("abmerken", k.x + k.b - P - 40.0, my, an);
}
