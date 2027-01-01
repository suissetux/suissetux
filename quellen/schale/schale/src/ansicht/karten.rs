// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleine Karten: Kalenderblatt, Kontextmenü, Nachfrage, Mitteilungen, Anzeige für Ton und Helligkeit, Hinweis
use super::*;
use crate::{aktion::Aktion, baukasten::zeichen as zei, daten::{Ende, Updatestand}, zustand::{Anzeige, Kontext, Punkt}};
use chrono::Datelike;
use kern::{sprache::tf, t};

pub const KALENDER: (f32, f32) = (348.0, 420.0);
pub fn kalender(m: &mut Maler, z: &Zustand, rb: f32, h: f32) {
    let f = m.f; let k = Rechteck::neu(rb - z.einst.kartenrand(LUFT) - KALENDER.0, h - LUFT - KALENDER.1, KALENDER.0, KALENDER.1); m.karte(k, 16.0);
    // Auf Glas ist der Nebentext schon so blass, wie er noch lesbar ist
    let blass = |a: f32| if f.glas.is_some() { 1.0 } else { a }; let heute = z.jetzt.date_naive(); let bl = kern::kalender::blatt(heute, z.monat, z.format.erster); let x = k.x + 20.0; let b = k.b - 40.0;
    m.l.text(&z.format.uhr(&z.jetzt), x, k.y + 38.0, &Stil::neu(30.0, 600, f.tinte).sperren(-0.02)); m.l.text(&z.format.datum_lang(heute), x, k.y + 66.0, &Stil::neu(13.5, 400, f.matt).breit(b)); m.l.rund(Rechteck::neu(x, k.y + 86.0, b, 1.0), 0.0, f.linie);
    let y = k.y + 98.0; m.text(&z.format.monat(bl.monat), x, y + 16.0, 15.0, 600, f.tinte);
    m.strichknopf("monat+", Rechteck::neu(x + b - 28.0, y, 32.0, 32.0), zei::RECHTS, 15.0, f.tinte, "", Aktion::Monat(1)); m.strichknopf("monat-", Rechteck::neu(x + b - 62.0, y, 32.0, 32.0), zei::LINKS, 15.0, f.tinte, "", Aktion::Monat(-1));
    if z.monat != 0 { let s = t("Heute"); let kb = m.l.mittel.textbreite(s, &Stil::neu(13.0, 500, f.link)).ceil() + 18.0; let r = Rechteck::neu(x + b - 66.0 - kb, y, kb, 32.0); m.knopf("monat0", r, 7.0, Aktion::Monat(0)); m.l.text(s, r.x + kb / 2.0, y + 16.0, &Stil::neu(13.0, 500, f.link).mitte()); }
    let (kw, y) = (30.0, y + 42.0); let zb = (b - kw) / 7.0;
    for i in 0..7 { m.l.text(&z.format.wochentag_kurz(bl.tage[i]), x + kw + zb * (i as f32 + 0.5), y + 12.0, &Stil::neu(12.0, 500, f.matt).mitte()); }
    for (i, d) in bl.tage.iter().enumerate() {
        let (cx, cy) = (x + kw + zb * ((i % 7) as f32 + 0.5), y + 44.0 + (i / 7) as f32 * 38.0);
        if i % 7 == 0 { m.l.text(&kern::kalender::woche(*d).to_string(), x + 10.0, cy, &Stil::neu(11.0, 400, f.matt.deck(blass(0.75))).mitte()); }
        let ist = *d == heute; let drin = d.month() == bl.monat.month(); let r = Rechteck::neu(cx - 16.0, cy - 16.0, 32.0, 32.0);
        if ist { m.l.kreis(cx, cy, 16.0, f.akzent) } else { let u = m.ueber(&format!("d{i}"), r); m.l.kreis(cx, cy, 16.0, f.sanft.deck(u)) }
        m.l.text(&d.day().to_string(), cx, cy, &Stil::neu(13.5, if ist { 600 } else { 400 }, if ist { f.auf } else if drin { f.tinte } else { f.matt.deck(blass(0.55)) }).mitte());
    }
}
/// Rechtsklick-Menü (Entwurf 11): Breite 324, Untermenü 236, Zeile 34, Innenrand 6, Radius 12
const MZ: f32 = 34.0; const SCHNELL: f32 = 66.0;
fn punkthoehe(p: &Punkt) -> f32 { if p.trenner { 9.0 } else if p.titel { 28.0 } else { MZ } }
fn kartenmass(m: &mut malen::Mittel, k: &Kontext, weg: &[usize]) -> (f32, f32) {
    let v = k.ebene(weg); let st = Stil::neu(14.0, 400, Farbe::hex(0)); let kl = Stil::neu(12.0, 400, Farbe::hex(0)); let zeichen = v.iter().any(hat_zeichen);
    let b = v.iter().map(|p| m.textbreite(&p.text, &if p.fett { Stil::neu(14.0, 600, Farbe::hex(0)) } else { st }) + if p.kuerzel.is_empty() { 0.0 } else { m.textbreite(t(p.kuerzel), &kl) + 14.0 } + if p.kinder.is_empty() { 0.0 } else { 24.0 }).fold(0.0, f32::max).ceil() + 34.0 + if zeichen { 30.0 } else { 24.0 };
    (b.clamp(if weg.is_empty() { if k.schnell.is_empty() { 324.0 } else { 372.0 } } else { 236.0 }, 420.0), 12.0 + v.iter().map(punkthoehe).sum::<f32>() + if weg.is_empty() && !k.schnell.is_empty() { SCHNELL } else { 0.0 })
}
fn hat_zeichen(p: &Punkt) -> bool { !p.zeichen.is_empty() || !p.symbol.is_empty() }
/// Lage einer Ebene auf dem Schirm. `ort` ist die Ecke, an der das Menü aufgeht.
pub fn ebenenlage(m: &mut malen::Mittel, k: &Kontext, weg: &[usize], schirm: (f32, f32), ort: (f32, f32)) -> Rechteck {
    let (b, h) = kartenmass(m, k, weg); let h = h.min(schirm.1 - 2.0 * LUFT);
    let Some((i, vor)) = weg.split_last() else {
        let x = ort.0.min(schirm.0 - b - LUFT).max(LUFT); let y = if k.nach_unten { if ort.1 + h <= schirm.1 - LUFT { ort.1 } else { ort.1 - h } } else if ort.1 - h >= LUFT { ort.1 - h } else { ort.1 };
        return Rechteck::neu(x.round(), y.clamp(LUFT, (schirm.1 - LUFT - h).max(LUFT)).round(), b, h)
    };
    let e = ebenenlage(m, k, vor, schirm, ort); let oben = if vor.is_empty() && !k.schnell.is_empty() { SCHNELL } else { 0.0 } + 6.0 + k.ebene(vor)[..*i].iter().map(punkthoehe).sum::<f32>();
    let x = if e.x + e.b - 4.0 + b <= schirm.0 - 4.0 { e.x + e.b - 4.0 } else { (e.x - b + 4.0).max(4.0) }; Rechteck::neu(x, (e.y + oben - 7.0).clamp(LUFT, (schirm.1 - LUFT - h).max(LUFT)).round(), b, h)
}
/// Fläche, in der jedes Untermenü Platz hat, samt Schatten
pub fn kontextflaeche(m: &mut malen::Mittel, k: &Kontext, schirm: (f32, f32), ort: (f32, f32)) -> Rechteck {
    fn dazu(m: &mut malen::Mittel, k: &Kontext, weg: &mut Vec<usize>, s: (f32, f32), o: (f32, f32), r: &mut [f32; 4]) { let e = ebenenlage(m, k, weg, s, o); *r = [r[0].min(e.x), r[1].min(e.y), r[2].max(e.x + e.b), r[3].max(e.y + e.h)]; for i in 0..k.ebene(weg).len() { if !k.ebene(weg)[i].kinder.is_empty() { weg.push(i); dazu(m, k, weg, s, o, r); weg.pop(); } } }
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN]; dazu(m, k, &mut vec![], schirm, ort, &mut r); Rechteck::neu(r[0] - RAND, r[1] - RAND, r[2] - r[0] + 2.0 * RAND, r[3] - r[1] + 2.0 * RAND)
}
pub fn kontext(m: &mut Maler, z: &Zustand, schirm: (f32, f32), ort: (f32, f32)) {
    let k = &z.kontext; let u = kontextflaeche(m.l.mittel, k, schirm, ort); let f = m.f; let rot = if f.glas.is_some() { f.rot } else if f.dunkel { Farbe::hex(0xFF9A92) } else { Farbe::hex(0xB3261E) };
    for tiefe in 0..=k.offen.len() {
        let weg = &k.offen[..tiefe]; let v = k.ebene(weg); if v.is_empty() && !(tiefe == 0 && !k.schnell.is_empty()) { break } let e = ebenenlage(m.l.mittel, k, weg, schirm, ort); let r = Rechteck::neu(e.x - u.x, e.y - u.y, e.b, e.h); let pfad = weg.iter().map(|i| format!("{i}.")).collect::<String>();
        let deck = m.weich.wert(&format!("e{pfad}"), if tiefe == 0 { 1.0 } else { 0.0 }, 1.0); let s = Farbe::hex(0x0A1222); m.l.schatten(r, 12.0, 14.0, 40.0, s.deck(if f.dunkel { 0.45 } else { 0.26 } * deck)); m.scheibe(r, 12.0, f.karte); m.karten.push(r); m.zone("k", r, Aktion::Nichts).tastatur = false;
        let mut oben = r.y + 6.0;
        if tiefe == 0 && !k.schnell.is_empty() {
            let n = k.schnell.len() as f32; let zb = (r.b - 12.0) / n; let c = |p: &Punkt| if !p.aktiv { f.matt.deck(0.45) } else if p.rot { rot } else { f.tinte };
            for (i, p) in k.schnell.iter().enumerate() { let q = Rechteck::neu(r.x + 6.0 + i as f32 * zb, oben, zb, 54.0); if p.aktiv { m.knopf(&format!("ks:{i}"), q, 8.0, p.aktion.clone()); } let mx = q.x + zb / 2.0; m.l.strich(p.zeichen, mx - 10.0, oben + 9.0, 20.0, 1.8, c(p)); m.l.text(&p.text, mx, oben + 42.0, &Stil::neu(11.0, 500, c(p)).mitte().breit(zb - 2.0)); }
            m.l.rund(Rechteck::neu(r.x + 6.0, oben + 60.0, r.b - 12.0, 1.0), 0.0, f.linie); oben += SCHNELL;
        }
        let zeichen = v.iter().any(hat_zeichen); let innen = Rechteck::neu(r.x + 1.0, oben, r.b - 2.0, r.y + r.h - 6.0 - oben);
        m.rollbar(&format!("k{pfad}"), innen, |m| { let mut y = oben; for (i, p) in v.iter().enumerate() {
            let h = punkthoehe(p); if p.trenner { m.l.rund(Rechteck::neu(r.x + 14.0, y + 4.0, r.b - 28.0, 1.0), 0.0, f.linie); y += h; continue } if p.titel { m.l.text(&p.text, r.x + 16.0, y + 15.0, &Stil::neu(12.0, 600, f.matt).breit(r.b - 32.0)); y += h; continue }
            let q = Rechteck::neu(r.x + 6.0, y, r.b - 12.0, h); let id = format!("k:{pfad}{i}"); let auf = k.offen.get(tiefe) == Some(&i); if auf { m.l.rund(q, 7.0, f.sanft) } let c = if !p.aktiv { f.matt.deck(0.5) } else if p.rot { rot } else { f.tinte };
            if p.aktiv { let mut w = weg.to_vec(); w.push(i); m.knopf(&id, q, 7.0, if p.kinder.is_empty() { p.aktion.clone() } else { Aktion::Unter(w) }); }
            let my = y + h / 2.0; let tx = if zeichen { if !p.symbol.is_empty() { appsymbol(m, &p.symbol, &p.text, q.x + 9.0, my - 10.0, 20.0) } else if !p.zeichen.is_empty() { m.l.strich(p.zeichen, q.x + 10.0, my - 9.0, 18.0, 1.8, c) } else if p.gewaehlt { m.l.strich(zei::HAKEN, q.x + 11.0, my - 8.0, 16.0, 2.4, f.link) } q.x + 40.0 } else { if p.gewaehlt { m.l.strich(zei::HAKEN, q.x + 9.0, my - 8.0, 16.0, 2.4, f.link) } q.x + 34.0 };
            let mut rechts = q.x + q.b - 10.0; if !p.kinder.is_empty() { m.l.strich(zei::RECHTS, rechts - 14.0, my - 7.0, 14.0, 2.0, if p.aktiv { f.matt } else { c }); rechts -= 24.0 } if !p.kuerzel.is_empty() { let kb = m.l.text(t(p.kuerzel), rechts, my, &Stil::neu(12.0, 400, f.matt).rechts()); rechts -= kb + 12.0 }
            m.l.text(&p.text, tx, my, &Stil::neu(14.0, if p.fett || p.gewaehlt && zeichen { 600 } else { 400 }, c).breit(rechts - tx)); y += h
        } y - oben });
    }
}
pub const FRAGE: (f32, f32) = (440.0, 380.0);
pub fn frage(m: &mut Maler, z: &Zustand, b: f32, h: f32) {
    let Some(q) = &z.frage else { return }; let f = m.f; if let Some(u) = q.updates.as_ref().filter(|_| !q.laeuft && q.offen.is_empty()) { return updates_mitnehmen(m, &q.ende, u, b, h) }
    let (titel, knopf, d) = match q.ende { Ende::Aus => ("Jetzt ausschalten?", "Ausschalten", zei::AUS), Ende::Neustart => ("Jetzt neu starten?", "Neu starten", zei::NEU), Ende::Abmelden => ("Jetzt abmelden?", "Abmelden", zei::ABMELDEN), Ende::Papierkorb => ("Papierkorb leeren?", "Leeren", zei::TONNE) };
    let st = Stil::neu(14.0, 400, f.matt); let kb = FRAGE.0; let text = if q.ende == Ende::Papierkorb { "Die Dateien werden endgültig gelöscht. Das lässt sich nicht rückgängig machen." } else if q.laeuft && q.mit.is_some() { "Apps schliessen, dann beginnen die Updates …" } else if q.laeuft { "Apps werden geschlossen …" } else if q.offen.is_empty() { "Offene Apps werden zuerst geschlossen." } else { "Diese Fenster sind noch offen. Ungespeichertes geht sonst verloren." };
    let th = m.l.mittel.absatzhoehe(t(text), &st, kb - 108.0, 4); let lh = q.offen.len().min(3) as f32 * 22.0 + if q.offen.is_empty() { 0.0 } else { 8.0 };
    let kh = 24.0 + 26.0 + th + lh + 24.0 + 38.0 + 22.0; let k = Rechteck::neu((b - kb) / 2.0, (h - kh) / 2.0, kb, kh); m.karte(k, 16.0);
    m.l.kreis(k.x + 46.0, k.y + 46.0, 22.0, f.sanft); m.l.strich(d, k.x + 35.0, k.y + 35.0, 22.0, 2.2, f.link);
    let x = k.x + 84.0; m.text(t(titel), x, k.y + 34.0, 17.0, 600, f.tinte); m.l.absatz(t(text), x, k.y + 48.0, kb - 108.0, 4, &st);
    for (i, s) in q.offen.iter().take(3).enumerate() { m.l.text(&format!("· {s}"), x, k.y + 48.0 + th + 16.0 + i as f32 * 22.0, &Stil::neu(13.5, 500, f.tinte).breit(kb - 108.0)); }
    let ky = k.y + kh - 60.0; let ja = if q.offen.is_empty() { knopf } else { "Trotzdem fortfahren" }; let bj = m.l.mittel.textbreite(t(ja), &Stil::neu(13.5, 500, f.auf)).ceil() + 36.0; let bn = m.l.mittel.textbreite(t("Abbrechen"), &Stil::neu(13.5, 500, f.auf)).ceil() + 36.0;
    if !q.laeuft { m.textknopf("ja", Rechteck::neu(k.x + kb - 22.0 - bj, ky, bj, 38.0), t(ja), true, if q.offen.is_empty() { Aktion::Ausfuehren(q.ende.clone()) } else { Aktion::Erzwingen(q.ende.clone()) }); }
    m.textknopf("nein", Rechteck::neu(k.x + kb - 22.0 - if q.laeuft { 0.0 } else { bj + 10.0 } - bn, ky, bn, 38.0), t("Abbrechen"), false, Aktion::Zu);
}
/// Vor dem Ausschalten oder Neustarten: Was offen ist, lässt sich gleich mitnehmen. Mit Zeit und Umfang, damit man weiss, worauf man sich einlässt.
fn updates_mitnehmen(m: &mut Maler, ende: &Ende, u: &Updatestand, b: f32, h: f32) {
    let f = m.f; let kb = FRAGE.0; let innen = kb - 108.0; let (st, kl) = (Stil::neu(14.0, 400, f.matt), Stil::neu(13.0, 400, f.matt)); let aus = *ende == Ende::Aus;
    let zahl = if u.zahl == 1 { t("Eine Aktualisierung ist offen").to_string() } else { tf("{} Aktualisierungen sind offen", &u.zahl.to_string()) }; let namen = u.kurz(); let satz = if namen.is_empty() { format!("{zahl}.") } else { format!("{zahl}{}{namen}.", kern::sprache::doppelpunkt()) };
    let danach = t(if aus { "Danach schaltet sich der Computer von selbst aus." } else { "Danach startet der Computer von selbst neu." }); let wort = t("Der nächste Start fragt danach vielleicht einmal nach dem Passwort für die Verschlüsselung.");
    let (th, dh) = (m.l.mittel.absatzhoehe(&satz, &st, innen, 3), m.l.mittel.absatzhoehe(danach, &kl, innen - 50.0, 2)); let ph = if u.passwort { m.l.mittel.absatzhoehe(wort, &kl, innen, 3) + 12.0 } else { 0.0 }; let zh = 30.0 + dh + 14.0;
    let kh = 50.0 + th + 16.0 + zh + ph + 20.0 + 38.0 + 22.0; let k = Rechteck::neu((b - kb) / 2.0, (h - kh) / 2.0, kb, kh); m.karte(k, 16.0);
    m.l.symbol("suisoftware", k.x + 22.0, k.y + 22.0, 46.0); let x = k.x + 84.0; m.text(t(if aus { "Vor dem Ausschalten aktualisieren?" } else { "Vor dem Neustart aktualisieren?" }), x, k.y + 34.0, 17.0, 600, f.tinte); let mut y = k.y + 50.0; y += m.l.absatz(&satz, x, y, innen, 3, &st) + 16.0;
    // Zeit und Umfang
    let r = Rechteck::neu(x, y, innen, zh); m.l.rund(r, 12.0, f.sanft); m.l.strich(zei::UHR, r.x + 14.0, r.y + zh / 2.0 - 11.0, 22.0, 2.0, f.link);
    let rest = if u.umfang.is_empty() { 0.0 } else { let s = Stil::neu(13.0, 400, f.matt); let w = m.l.mittel.textbreite(&u.umfang, &s).ceil(); m.l.text(&u.umfang, r.x + r.b - 14.0, r.y + 21.0, &s.rechts()); w + 10.0 };
    m.l.text(&tf("Dauert {}", &u.dauer), r.x + 50.0, r.y + 21.0, &Stil::neu(14.5, 600, f.tinte).breit(innen - 64.0 - rest)); m.l.absatz(danach, r.x + 50.0, r.y + 30.0, innen - 50.0, 2, &kl); y += zh;
    if u.passwort { m.l.absatz(wort, x, y + 12.0, innen, 3, &kl); }
    let ky = k.y + kh - 60.0; let mut breite = |s: &str| (m.l.mittel.textbreite(s, &Stil::neu(13.5, 500, f.auf)).ceil() + 36.0).max(84.0); let (bj, bn, ba) = (breite(t("Ja")), breite(t("Nein")), breite(t("Abbrechen")));
    m.textknopf("ja", Rechteck::neu(k.x + kb - 22.0 - bj, ky, bj, 38.0), t("Ja"), true, Aktion::MitUpdates(ende.clone())); let zo = m.zonen.last_mut().unwrap(); zo.hinweis = t(if aus { "Aktualisieren und ausschalten" } else { "Aktualisieren und neu starten" }).into();
    m.textknopf("nein", Rechteck::neu(k.x + kb - 22.0 - bj - 10.0 - bn, ky, bn, 38.0), t("Nein"), false, Aktion::Ausfuehren(ende.clone())); let zo = m.zonen.last_mut().unwrap(); zo.hinweis = t(if aus { "Ohne Updates ausschalten" } else { "Ohne Updates neu starten" }).into();
    m.textknopf("abbrechen", Rechteck::neu(k.x + 22.0, ky, ba, 38.0), t("Abbrechen"), false, Aktion::Zu);
}
pub const MELDUNG: f32 = 372.0;
pub fn meldungen(m: &mut Maler, z: &Zustand, b: f32, h: f32) {
    // Neuste unten, ältere darüber; jede gleitet von rechts herein
    let mut y = h - LUFT; let mut lage = vec![];
    for (n, _) in z.meldungen.iter().rev() {
        let mh = super::schnell::mitteilungshoehe(m, z, n, MELDUNG, false); y -= mh; if y < LUFT { break }
        let v = m.weich.wert(&format!("ein{}", n.id), 0.0, 1.0); let yy = m.weich.wert(&format!("y{}", n.id), y, y);
        let r = Rechteck::neu(b - z.einst.kartenrand(LUFT) - MELDUNG + 40.0 * (1.0 - v), yy, MELDUNG, mh); lage.push((n, r)); y -= 10.0;
    }
    for (_, r) in &lage { m.kartenschatten(*r, 14.0) }
    for (n, r) in lage { m.kartenflaeche(r, 14.0); super::schnell::mitteilung(m, z, n, r, false) }
}
pub const ANZEIGE: (f32, f32) = (280.0, 52.0);
pub fn anzeige(m: &mut Maler, z: &Zustand) {
    let f = m.f; let k = Rechteck::neu(RAND, RAND, ANZEIGE.0, ANZEIGE.1); m.karte(k, 14.0); let my = k.y + 26.0;
    let (d, w, matt) = match z.anzeige { Anzeige::Ton => (tonzeichen(z), z.ton.laut, z.ton.stumm), Anzeige::Helligkeit => (zei::SONNE, z.hell.unwrap_or(0.0), false) };
    m.l.strich(d, k.x + 18.0, my - 10.0, 20.0, 2.0, f.tinte); let v = m.weich.wert("osd", w, w).clamp(0.0, 1.0); let b = k.b - 52.0 - 62.0;
    m.l.rund(Rechteck::neu(k.x + 52.0, my - 3.0, b, 6.0), 3.0, f.linie.misch(f.matt, 0.12)); m.l.rund(Rechteck::neu(k.x + 52.0, my - 3.0, b * v, 6.0), 3.0, if matt { f.matt } else { f.link });
    m.l.text(&if matt && z.anzeige == Anzeige::Ton { t("Stumm").to_string() } else { format!("{} %", (w * 100.0).round()) }, k.x + k.b - 16.0, my, &Stil::neu(13.0, 500, f.tinte).rechts().breit(48.0));
}
pub fn hinweismasse(m: &mut malen::Mittel, s: &str) -> (f32, f32) { (m.textbreite(s, &Stil::neu(12.5, 500, Farbe::hex(0))).min(320.0).ceil() + 24.0 + 2.0 * 16.0, 30.0 + 2.0 * 16.0) }
pub fn hinweis(m: &mut Maler, z: &Zustand, b: f32, h: f32) {
    let f = m.f; let r = Rechteck::neu(16.0, 16.0, b - 32.0, h - 32.0); m.l.schatten(r, 7.0, 3.0, 12.0, Farbe::hex(0x0A1222).deck(0.22)); m.l.rund(r, 7.0, f.karte); m.l.rahmen(r, 7.0, 1.0, f.linie);
    m.l.text(&z.hinweis, b / 2.0, h / 2.0, &Stil::neu(12.5, 500, f.tinte).mitte().breit(324.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn menue_bleibt_im_schirm() {
        let mut m = malen::Mittel::neu(); let p = |n: usize| (0..n).map(|i| Punkt::neu(format!("Punkt {i}"), "", Aktion::Zu)).collect::<Vec<_>>(); let mut v = p(6); v[5].kinder = p(8); v[5].kinder[7].kinder = p(4); let mut k = Kontext { punkte: v, ..Default::default() }; let s = (1280.0, 720.0);
        for unten in [false, true] { k.nach_unten = unten; for o in [(0.0, 0.0), (1279.0, 719.0), (640.0, 700.0), (1000.0, 20.0), (5.0, 400.0)] { for weg in [&[][..], &[5], &[5, 7]] { let r = ebenenlage(&mut m, &k, weg, s, o); assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.b <= s.0 && r.y + r.h <= s.1, "{o:?} {weg:?} {r:?}"); let f = kontextflaeche(&mut m, &k, s, o); assert!(f.x <= r.x && f.y <= r.y && f.x + f.b >= r.x + r.b) } } }
        k.nach_unten = true; assert_eq!(ebenenlage(&mut m, &k, &[], s, (100.0, 100.0)), Rechteck::neu(100.0, 100.0, 324.0, 216.0)); k.punkte = p(60); assert!(ebenenlage(&mut m, &k, &[], s, (0.0, 0.0)).h <= 696.0);
    }
}
