// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Karten unten rechts für Drucker (Zustand, Toner, Aufträge) und Handy (Akku, Dateien, Klingeln)
use super::{*, schnell::{BREITE, P, akkubalken, einstellzeile, kopf}};
use crate::{aktion::Aktion, baukasten::{Farben, zeichen as zei}, daten::Handytat, dienste::drucker::{stoerung, tintenname}};
use druckstand::{Drucker, Stand, Tinte};
use kern::t;

fn gruen(f: Farben) -> Farbe { Farbe::hex(if f.dunkel { 0x4CC38A } else { 0x1E9E63 }) }
fn gelb(f: Farben) -> Farbe { Farbe::hex(if f.dunkel { 0xF5B14C } else { 0xE58A0F }) }
/// Farbe des Punkts und Zustand in Worten
fn lage(f: Farben, d: &Drucker) -> (Farbe, String) {
    match (stoerung(d), d.grund, d.stand) {
        (Some("Nicht verbunden"), ..) => (f.matt, t("Nicht verbunden").into()), (Some("Angehalten"), ..) => (gelb(f), t("Angehalten").into()), (Some(g), _, Stand::Angehalten) => (f.rot, format!("{} · {}", t("Angehalten"), t(g))), (Some(g), ..) => (f.rot, t(g).into()),
        (None, Some(g), _) => (gelb(f), t(g).into()), (None, None, Stand::Druckt) => (f.akzent, t("Druckt gerade").into()), _ => (gruen(f), t("Bereit").into()),
    }
}
/// Name und Zustand für den Hinweis in der Taskleiste
pub fn kurz(f: Farben, d: &Drucker) -> String { format!("{} · {}", d.name, lage(f, d).1) }
/// Ab 20 % gelb, ab 10 % rot
fn zahlfarbe(f: Farben, stand: u8) -> Farbe { if stand <= 10 { f.rot } else if stand <= druckstand::WENIG { gelb(f) } else { f.tinte } }
/// Drei und mehr Farben stehen als Behälter nebeneinander, eine oder zwei als Balken untereinander
fn tintenhoehe(v: &[Tinte]) -> f32 { match v.len() { 0 => 26.0, 1 | 2 => v.len() as f32 * 42.0, n => n.div_ceil(6) as f32 * 98.0 } }
fn tinten(m: &mut Maler, k: &str, v: &[Tinte], x: f32, y: f32, b: f32) {
    let f = m.f; let ton = |i: &Tinte| i.farbe.map_or(f.akzent, |[r, g, b]| Farbe::hex((r as u32) << 16 | (g as u32) << 8 | b as u32)); let rand = f.matt.deck(0.55);
    if v.is_empty() { m.l.text(t("Dieser Drucker meldet keinen Stand von Tinte oder Toner"), x, y + 10.0, &Stil::neu(12.5, 400, f.matt).breit(b)); return }
    if v.len() <= 2 { for (i, t) in v.iter().enumerate() {
        let y = y + i as f32 * 42.0; m.l.text(&tintenname(t), x, y + 9.0, &Stil::neu(13.0, 500, f.tinte).breit(b - 60.0)); m.l.text(&format!("{} %", t.stand), x + b, y + 9.0, &Stil::neu(13.5, 600, zahlfarbe(f, t.stand)).rechts());
        let r = Rechteck::neu(x, y + 21.0, b, 12.0); let w = m.weich.wert(&format!("tinte:{k}:{i}"), 0.0, t.stand as f32 / 100.0); m.l.rund(r, 6.0, f.linie); if t.stand > 0 { m.l.rund(Rechteck::neu(r.x, r.y, (r.b * w).max(12.0), r.h), 6.0, ton(t)) } m.l.rahmen(r, 6.0, 1.0, rand);
    } return }
    for (reihe, v) in v.chunks(6).enumerate() { let s = b / v.len().max(4) as f32; let x0 = x + (b - s * v.len() as f32) / 2.0; for (i, t) in v.iter().enumerate() {
        let (mx, y) = (x0 + s * (i as f32 + 0.5), y + reihe as f32 * 98.0); let r = Rechteck::neu(mx - 19.0, y + 2.0, 38.0, 62.0); let id = format!("tinte:{k}:{reihe}:{i}"); let w = m.weich.wert(&id, 0.0, t.stand as f32 / 100.0);
        m.l.rund(Rechteck::neu(mx - 9.0, y - 3.0, 18.0, 8.0), 2.5, f.matt.deck(0.5)); m.l.rund(r, 8.0, f.linie); let h = (r.h * w).max(if t.stand > 0 { 8.0 } else { 0.0 });
        // Unten gefüllt, oben gerade abgeschnitten
        if h > 0.0 { m.l.ausschnitt(Rechteck::neu(r.x, r.y + r.h - h, r.b, h), 0.0, |l| l.rund(r, 8.0, ton(t))) } m.l.rund(Rechteck::neu(r.x + 5.0, r.y + 6.0, 3.0, r.h - 12.0), 1.5, Farbe::hex(0xFFFFFF).deck(0.35)); m.l.rahmen(r, 8.0, 1.0, rand);
        m.l.text(&format!("{} %", t.stand), mx, y + 80.0, &Stil::neu(13.0, 600, zahlfarbe(f, t.stand)).mitte()); let zo = m.zone(&id, r, Aktion::Nichts); zo.hinweis = format!("{}: {} %", tintenname(t), t.stand); zo.tastatur = false;
    } }
}
/// Zeigt das Symbol in der Taskleiste: erreichbarer Drucker, sonst einer, auf den ein Auftrag wartet
pub fn drucker_in_leiste(z: &Zustand) -> Option<&Drucker> { z.drucker.iter().find(|d| d.geraet() && !d.weg && !d.offen).or_else(|| z.drucker.iter().find(|d| d.geraet() && !d.auftraege.is_empty())) }
pub fn drucker(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, hoechst: f32) {
    let f = m.f; let b = BREITE - 2.0 * P; let ns = Stil::neu(15.5, 600, f.tinte); let us = Stil::neu(13.0, 400, f.matt); let tb = b - 76.0 - 44.0;
    let mut v: Vec<&Drucker> = z.drucker.iter().collect(); v.sort_by_key(|d| d.weg && d.auftraege.is_empty());
    // Je Drucker: Kopf, Tinte und Aufträge. Wer fehlt, steht nur mit Namen da.
    let zeilen: Vec<_> = v.into_iter().map(|d| { let (farbe, s) = lage(f, d); let (nh, sh) = (m.l.mittel.absatzhoehe(&d.name, &ns, tb, 2), m.l.mittel.absatzhoehe(&s, &us, tb - 16.0, 2)); let oben = (nh + sh + 14.0).max(if d.tinte.len() > 2 { 74.0 } else { 66.0 }); let th = if d.weg { 0.0 } else { tintenhoehe(&d.tinte) + 10.0 };
        let ah = if d.weg && d.auftraege.is_empty() { 0.0 } else { 28.0 + d.auftraege.len().max(1) as f32 * if d.auftraege.is_empty() { 26.0 } else { 46.0 } }; (d, farbe, s, nh, oben, th, oben + th + ah) }).collect();
    let inhalt = (zeilen.iter().map(|z| z.6).sum::<f32>() + (zeilen.len().max(1) - 1) as f32 * 21.0).max(44.0); let sicht = inhalt.min(hoechst - 136.0); let h = 66.0 + sicht + 74.0; let k = Rechteck::neu(x0, unten - h, BREITE, h); let x = kopf(m, k, t("Drucker")); let y0 = k.y + 66.0;
    if zeilen.is_empty() { m.text(t("Kein Drucker eingerichtet"), x, y0 + 18.0, 13.5, 400, f.matt); }
    m.rollbar("druckerliste", Rechteck::neu(x, y0, b + 14.0, sicht), |m| { let mut y = y0; for (i, (d, farbe, s, nh, oben, th, hoch)) in zeilen.iter().enumerate() {
        if i > 0 { m.l.rund(Rechteck::neu(x, y + 10.0, b, 1.0), 0.0, f.linie); y += 21.0 } let k = &d.kennung; m.l.symbol_deck(":bt-drucker", x, y, 58.0, if d.weg { 0.45 } else { 1.0 }); m.l.absatz(&d.name, x + 76.0, y + 5.0, tb, 2, &ns);
        m.l.kreis(x + 80.5, y + nh + 16.5, 4.5, *farbe); m.l.absatz(s, x + 92.0, y + 8.0 + nh, tb - 16.0, 2, &us); m.strichknopf(&format!("zumdrucker:{k}"), Rechteck::neu(x + b - 34.0, y + 6.0, 34.0, 34.0), zei::AUF, 17.0, f.tinte, t("Zum Drucker"), Aktion::DruckerZeigen(k.clone()));
        if !d.weg { tinten(m, k, &d.tinte, x, y + oben + 2.0, b) } let mut ya = y + oben + th;
        if *hoch > oben + th { m.l.text(t("Druckaufträge"), x, ya + 12.0, &Stil::neu(13.0, 600, f.tinte).breit(b)); ya += 28.0; if d.auftraege.is_empty() { m.l.text(t("Keine Druckaufträge"), x, ya + 8.0, &us); }
            for a in &d.auftraege { m.l.rund(Rechteck::neu(x, ya, b, 40.0), 8.0, f.feld); m.l.strich(zei::DATEI, x + 11.0, ya + 11.0, 18.0, 2.0, f.tinte); m.l.text(&a.titel, x + 40.0, ya + 13.0, &Stil::neu(13.0, 500, f.tinte).breit(b - 84.0)); m.l.text(t(if a.laeuft && stoerung(d).is_none() { "Wird gedruckt" } else { "Wartet" }), x + 40.0, ya + 28.5, &Stil::neu(11.5, 400, f.matt).breit(b - 84.0));
                m.strichknopf(&format!("druckweg:{}", a.nr), Rechteck::neu(x + b - 36.0, ya + 4.0, 32.0, 32.0), zei::ZU, 15.0, f.tinte, t("Druck abbrechen"), Aktion::DruckAbbrechen(vec![a.nr])); ya += 46.0 } }
        y += hoch } inhalt });
    einstellzeile(m, x, k.y + h - 58.0, b, t("Drucker-Einstellungen"), "drucker");
}
pub fn handy(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, hoechst: f32) {
    let f = m.f; let b = BREITE - 2.0 * P; let ns = Stil::neu(15.5, 600, f.tinte);
    let v: Vec<_> = z.handys.iter().map(|h| { let nh = m.l.mittel.absatzhoehe(&h.name, &ns, b - 62.0, 2).max(24.0); let sicher = z.handy_weg.as_ref() == Some(&h.kennung); let mut k: Vec<(&str, &str, Aktion)> = vec![];
        if h.dateien { k.push(("Dateien", zei::ORDNER, Aktion::Befehl(vec!["dolphin".into(), format!("kdeconnect://{}/", h.kennung)]))) } if h.teilen { k.push(("Datei senden", zei::TEILEN, Aktion::HandyTun(h.kennung.clone(), Handytat::Senden(vec![])))) }
        if h.klingeln { k.push(("Klingeln lassen", zei::GLOCKE, Aktion::HandyTun(h.kennung.clone(), Handytat::Klingeln))) } k.push((if sicher { "Wirklich entkoppeln?" } else { "Entkoppeln" }, if sicher { zei::TONNE } else { zei::KETTE }, Aktion::HandyTun(h.kennung.clone(), Handytat::Trennen))); let hoch = nh + 40.0 + k.len().div_ceil(2) as f32 * 48.0; (h, nh, sicher, k, hoch) }).collect();
    let inhalt = (v.iter().map(|v| v.4).sum::<f32>() + (v.len().max(1) - 1) as f32 * 21.0).max(44.0); let sicht = inhalt.min(hoechst - 136.0); let h = 66.0 + sicht + 72.0; let k = Rechteck::neu(x0, unten - h, BREITE, h); let x = kopf(m, k, t("Handy")); let y0 = k.y + 66.0;
    if v.is_empty() { m.text(t("Kein Handy verbunden"), x, y0 + 18.0, 13.5, 400, f.matt); }
    m.rollbar("handyliste", Rechteck::neu(x, y0, b + 14.0, sicht), |m| { let mut y = y0; for (i, (h, nh, sicher, knoepfe, hoch)) in v.iter().enumerate() {
        if i > 0 { m.l.rund(Rechteck::neu(x, y + 10.0, b, 1.0), 0.0, f.linie); y += 21.0 } m.l.symbol(":bt-handy", x, y + 2.0, 46.0); m.l.absatz(&h.name, x + 62.0, y + 3.0, b - 62.0, 2, &ns); let yb = y + nh + 10.0;
        match h.akku { Some(a) => akkubalken(m, &h.kennung, a, h.laedt, x + 62.0, yb, b - 62.0), None => { m.l.text(t("Dieses Handy meldet keinen Akkustand"), x + 62.0, yb + 5.0, &Stil::neu(12.5, 400, f.matt).breit(b - 62.0)); } }
        let kb = (b - 8.0) / 2.0; for (n, (s, zeichen, a)) in knoepfe.iter().enumerate() {
            // Eine einzelne letzte Taste füllt die ganze Reihe
            let breit = if n % 2 == 0 && n + 1 == knoepfe.len() { b } else { kb }; let r = Rechteck::neu(x + (n % 2) as f32 * (kb + 8.0), y + nh + 38.0 + (n / 2) as f32 * 48.0, breit, 40.0); let farbe = if *sicher && n + 1 == knoepfe.len() { f.rot } else { f.tinte };
            m.knopf_auf(&format!("handy:{}:{n}", h.kennung), r, 8.0, f.feld, a.clone()); m.l.rahmen(r, 8.0, 1.0, if farbe == f.rot { f.rot } else { f.linie }); m.l.strich(zeichen, r.x + 13.0, r.y + 11.0, 18.0, 2.0, farbe); m.l.text(t(s), r.x + 41.0, r.y + 20.0, &Stil::neu(13.5, 500, farbe).breit(r.b - 50.0));
        } y += hoch } inhalt });
    einstellzeile(m, x, k.y + h - 58.0, b, t("Handy-Einstellungen"), "handy");
}
