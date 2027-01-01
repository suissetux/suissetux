// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Startmenü einrichten“: Darstellung, Inhalte, Kategorien, Programme (Menü-Editor), Orte, Wetter. Alles wirkt sofort.
use super::*;
use crate::{aktion::{Aktion, Schalter, Wert}, baukasten::zeichen as zei, zustand::{Reiter, symbol}};
use kern::{t, einstellungen::{Ansicht, Lage, Tempo}};

pub const REITER: [(Reiter, &str, &str); 6] = [(Reiter::Darstellung, "Darstellung", zei::PINSEL), (Reiter::Inhalte, "Inhalte", zei::RASTER), (Reiter::Kategorien, "Kategorien", zei::ORDNER), (Reiter::Programme, "Programme", zei::STELLEN), (Reiter::Orte, "Orte", zei::ORT), (Reiter::Wetter, "Wetter", zei::SONNE)];
struct Seite { x: f32, y: f32, b: f32 }
const ZH: f32 = 52.0;
impl Seite {
    fn titel(&mut self, m: &mut Maler, s: &str) { let f = m.f.tinte; m.text(s, self.x + 2.0, self.y + 18.0, 14.5, 600, f); self.y += 36.0 }
    fn hinweis(&mut self, m: &mut Maler, s: &str) { let f = m.f.matt; self.y += m.l.absatz(s, self.x + 2.0, self.y + 2.0, self.b - 4.0, 5, &Stil::neu(12.5, 400, f)) + 14.0 }
    /// Zeile mit Grund; gibt sie samt Mitte zurück
    fn zeile(&mut self, m: &mut Maler, titel: &str, unter: &str, h: f32, platz: f32) -> Rechteck {
        let r = Rechteck::neu(self.x, self.y, self.b, h); let f = m.f; m.l.rund(r, 10.0, f.feld); m.l.rahmen(r, 10.0, 1.0, f.linie); let my = r.y + h / 2.0; let b = self.b - platz - 30.0;
        m.l.text(titel, r.x + 15.0, if unter.is_empty() { my } else { my - 9.0 }, &Stil::neu(14.0, 500, f.tinte).breit(b)); if !unter.is_empty() { m.l.text(unter, r.x + 15.0, my + 10.0, &Stil::neu(12.0, 400, f.matt).breit(b)); } self.y += h + 6.0; r
    }
    fn um(&mut self, m: &mut Maler, titel: &str, unter: &str, an: bool, s: Schalter) { let r = Rechteck::neu(self.x, self.y, self.b, ZH); let id = format!("um:{s:?}"); self.zeile(m, titel, unter, ZH, 60.0); m.knopf(&id, r, 10.0, Aktion::Um(s)); let f = m.f; let my = r.y + ZH / 2.0; let b = self.b - 90.0; m.l.text(titel, r.x + 15.0, if unter.is_empty() { my } else { my - 9.0 }, &Stil::neu(14.0, 500, f.tinte).breit(b)); if !unter.is_empty() { m.l.text(unter, r.x + 15.0, my + 10.0, &Stil::neu(12.0, 400, f.matt).breit(b)); } m.schalter(&id, r.x + r.b - 55.0, my, an) }
    fn stufe(&mut self, m: &mut Maler, z: &Zustand, titel: &str, w: Wert) {
        let r = self.zeile(m, titel, "", ZH, 170.0); let mut e = z.einst.clone(); let (v, min, max, _, einheit) = w.feld(&mut e); let v = *v; let my = r.y + ZH / 2.0; let x = r.x + r.b - 158.0; let f = m.f;
        for (i, (n, d, geht)) in [(-1, zei::MINUS, v > min), (1, zei::PLUS, v < max)].into_iter().enumerate() { let k = Rechteck::neu(x + i as f32 * 110.0, my - 17.0, 36.0, 34.0); m.l.rund(k, 8.0, f.karte); m.l.rahmen(k, 8.0, 1.0, f.linie); if geht { m.knopf(&format!("{w:?}{n}"), k, 8.0, Aktion::Stufe(w, n)); } m.l.strich(d, k.x + 10.0, k.y + 9.0, 16.0, 2.2, if geht { f.tinte } else { f.matt.deck(0.4) }) }
        let text = if w == Wert::Zoom && v == 100 { t("Aus").to_string() } else { format!("{v}{einheit}") }; m.l.text(&text, x + 73.0, my, &Stil::neu(14.0, 500, f.tinte).mitte());
    }
    fn wahl(&mut self, m: &mut Maler, titel: &str, v: &[(&str, bool, Aktion)]) {
        let st = Stil::neu(13.0, 500, m.f.tinte); let bs: Vec<f32> = v.iter().map(|x| m.l.mittel.textbreite(x.0, &st).ceil() + 24.0).collect(); let ganz: f32 = bs.iter().sum(); let r = self.zeile(m, titel, "", ZH, ganz); let f = m.f; let my = r.y + ZH / 2.0; let mut x = r.x + r.b - 12.0 - ganz; let g = Rechteck::neu(x - 2.0, my - 18.0, ganz + 4.0, 36.0); m.l.rund(g, 9.0, f.karte); m.l.rahmen(g, 9.0, 1.0, f.linie);
        for ((n, an, a), b) in v.iter().zip(bs) { let q = Rechteck::neu(x, my - 16.0, b, 32.0); if *an { m.l.rund(q, 7.0, f.akzent) } else { m.knopf(&format!("wahl:{titel}{n}"), q, 7.0, a.clone()); } m.l.text(n, x + b / 2.0, my, &Stil::neu(13.0, 500, if *an { f.auf } else { f.tinte }).mitte()); x += b }
    }
}
pub fn einrichten(m: &mut Maler, z: &Zustand, k: Rechteck, seite: Reiter) {
    let f = m.f; let (x, b) = (k.x + 18.0, k.b - 36.0); let y = k.y + 16.0; m.strichknopf("zurueck", Rechteck::neu(x - 4.0, y, 40.0, 40.0), zei::LINKS, 18.0, f.tinte, t("Zurück"), Aktion::Einrichten(None)); m.l.text(t("Startmenü einrichten"), x + 46.0, y + 20.0, &Stil::neu(18.0, 600, f.tinte).breit(b - 50.0));
    // Reiter; bei wenig Breite nur Zeichen, der gewählte immer mit Name
    let st = Stil::neu(13.5, 500, f.tinte); let namen: Vec<f32> = REITER.iter().map(|r| m.l.mittel.textbreite(t(r.1), &st).ceil()).collect(); let voll = namen.iter().sum::<f32>() + 6.0 * 46.0 + 5.0 * 4.0 <= b; let mut rx = x; let ry = y + 52.0;
    for ((r, n, d), nb) in REITER.iter().zip(namen) { let an = *r == seite; let name = voll || an; let rb = if name { nb + 46.0 } else { 40.0 }; let q = Rechteck::neu(rx, ry, rb, 38.0); if an { m.l.rund(q, 9.0, f.sanft) } m.knopf(&format!("reiter:{n}"), q, 9.0, Aktion::Einrichten(Some(*r))); if !name { m.zonen.last_mut().unwrap().hinweis = t(n).into() } let c = if an { f.link } else { f.tinte }; m.l.strich(d, rx + 12.0, ry + 10.5, 17.0, 2.0, c); if name { m.l.text(t(n), rx + 36.0, ry + 19.0, &Stil::neu(13.5, if an { 600 } else { 500 }, c)); } rx += rb + 4.0 }
    let oben = ry + 38.0 + 12.0; let r = Rechteck::neu(x, oben, b + 8.0, k.y + k.h - 14.0 - oben); let name = match seite { Reiter::Darstellung => "e:d", Reiter::Inhalte => "e:i", Reiter::Kategorien => "e:k", Reiter::Programme => "e:p", Reiter::Orte => "e:o", Reiter::Wetter => "e:w" };
    m.rollbar(name, r, |m| { let mut s = Seite { x, y: oben, b: b - 2.0 }; match seite { Reiter::Darstellung => darstellung(m, z, &mut s), Reiter::Inhalte => inhalte(m, z, &mut s), Reiter::Kategorien => kategorien(m, z, &mut s), Reiter::Programme => programme(m, z, &mut s), Reiter::Orte => orte(m, z, &mut s), Reiter::Wetter => wetter(m, z, &mut s) } s.y - oben + 4.0 });
}
fn darstellung(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    let e = &z.einst.menue; s.titel(m, t("Lage und Grösse")); s.wahl(m, t("Lage des Menüs"), &[(t("Links"), e.lage == Lage::Links, Aktion::Lage(Lage::Links)), (t("Mittig"), e.lage == Lage::Mitte, Aktion::Lage(Lage::Mitte)), (t("Rechts"), e.lage == Lage::Rechts, Aktion::Lage(Lage::Rechts))]);
    for (n, w) in [("Abstand zu Rand und Leiste", Wert::Rand), ("Abstand zwischen Wetter und Menü", Wert::Luecke), ("Breite", Wert::Breite), ("Höhe", Wert::Hoehe)] { s.stufe(m, z, t(n), w) } s.hinweis(m, t("Die Grösse lässt sich auch direkt am oberen und seitlichen Rand des offenen Menüs ziehen."));
    s.titel(m, t("Schrift und Symbole")); for (n, w) in [("Schriftgrösse", Wert::Schrift), ("Symbolgrösse der Apps", Wert::Symbol), ("Symbolgrösse in Kategorien", Wert::KatSymbol), ("Symbolgrösse der Orte", Wert::OrtSymbol), ("Kacheln je Reihe", Wert::Spalten), ("Reihen unter „Angeheftet“", Wert::Reihen), ("Vergrössern beim Überfahren", Wert::Zoom)] { s.stufe(m, z, t(n), w) }
    let tempo = z.einst.tempo(); let namen = ["Aus", "Sehr schnell", "Schnell", "Normal", "Vollständig"]; let v: Vec<(&str, bool, Aktion)> = Tempo::ALLE.into_iter().zip(namen).map(|(a, n)| (t(n), a == tempo, Aktion::Tempo(a))).collect(); s.wahl(m, t("Animationen"), &v); s.y += 8.0; s.titel(m, t("Startknopf"));
    let r = s.zeile(m, t("Text neben dem Symbol"), "", ZH, 240.0); m.wahlfeld("knopftext", Rechteck::neu(r.x + r.b - 232.0, r.y + 7.0, 222.0, 38.0), z.start.feld("knopftext"), t("leer = nur Symbol"), z.start.feld == Some("knopftext"));
    let eigen = !e.knopfsymbol.is_empty(); let r = s.zeile(m, t("Symbol"), if eigen { &e.knopfsymbol } else { "" }, ZH, 300.0); let mut x = r.x + r.b - 10.0; let st = Stil::neu(13.5, 500, m.f.tinte);
    for (id, n, a, da) in [("symbol:neu", "Bild wählen …", true, true), ("symbol:weg", "Original", false, eigen)] { if !da { continue } let b = m.l.mittel.textbreite(t(n), &st).ceil() + 26.0; x -= b; m.textknopf(id, Rechteck::neu(x, r.y + 8.0, b, 36.0), t(n), false, Aktion::Startsymbol(a)); x -= 8.0 } s.stufe(m, z, t("Symbolgrösse"), Wert::KnopfGroesse);
}
fn inhalte(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    let e = &z.einst.menue; s.titel(m, t("Bereiche")); s.um(m, t("Empfohlen"), t("Zuletzt geöffnete Dateien zeigen"), e.empfohlen, Schalter::Empfohlen); if e.empfohlen { s.stufe(m, z, t("Anzahl"), Wert::EmpfAnzahl) } s.um(m, t("Alle"), t("Bereich mit allen Apps zeigen"), e.alle, Schalter::Alle);
    if e.alle { s.wahl(m, t("Ansicht"), &[(t("Kategorie"), e.ansicht == Ansicht::Kategorie, Aktion::Ansicht(Ansicht::Kategorie)), (t("Raster"), e.ansicht == Ansicht::Raster, Aktion::Ansicht(Ansicht::Raster)), (t("Liste"), e.ansicht == Ansicht::Liste, Aktion::Ansicht(Ansicht::Liste))]) }
    s.y += 8.0; s.titel(m, t("Fusszeile")); s.um(m, t("Benutzer"), t("Name und Bild zeigen"), e.benutzer, Schalter::Benutzer); for (id, _, n, _, da) in super::start::knoepfe(z) { if da { s.um(m, t(n), "", e.knoepfe.iter().any(|k| k == id), Schalter::Knopf(id)) } }
}
fn kategorien(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    s.hinweis(m, t("Reihenfolge und Sichtbarkeit in der Ansicht „Kategorie“. Im Menü lassen sich Kategorien auch mit der Maus verschieben.")); let v = z.gruppen(); let n = v.len(); let e = &z.einst.menue;
    for (i, g) in v.into_iter().enumerate() {
        let an = !e.ausgeblendet.iter().any(|a| a == g.kennung()); let zahl = z.in_gruppe(g).len(); let r = s.zeile(m, &z.gruppenname(g), &if zahl == 1 { t("1 App").to_string() } else { kern::tf("{} Apps", &zahl.to_string()) }, ZH, 140.0); let my = r.y + ZH / 2.0; let f = m.f; let k = g.kennung(); let x = r.x + r.b - 126.0;
        for (j, (id, d, h, geht, a)) in [("hoch", zei::HOCH, "Nach vorne", i > 0, Aktion::KategorieSchieben(g, -1)), ("runter", zei::RUNTER, "Nach hinten", i + 1 < n, Aktion::KategorieSchieben(g, 1)), ("auge", if an { zei::AUGE } else { zei::AUGE_ZU }, if an { "Ausblenden" } else { "Einblenden" }, true, Aktion::KategorieZeigen(g, !an))].into_iter().enumerate() { let q = Rechteck::neu(x + j as f32 * 40.0, my - 18.0, 36.0, 36.0); if geht { m.strichknopf(&format!("{id}:{k}"), q, d, 17.0, if an { f.tinte } else { f.matt }, t(h), a) } else { m.l.strich(d, q.x + 9.5, q.y + 9.5, 17.0, 2.0, f.matt.deck(0.35)) } }
    }
    let b = m.l.mittel.textbreite(t("Reihenfolge und Namen zurücksetzen"), &Stil::neu(13.5, 500, m.f.tinte)).ceil() + 30.0; m.textknopf("kat:zurueck", Rechteck::neu(s.x, s.y + 6.0, b, 38.0), t("Reihenfolge und Namen zurücksetzen"), false, Aktion::KategorienZurueck); s.y += 52.0;
}
fn programme(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    s.hinweis(m, t("Name, Befehl, Kategorie und Sichtbarkeit jeder App. Änderungen gelten nur für Sie und lassen sich zurücknehmen.")); let f = m.f;
    for a in z.apps.iter().filter(|a| !a.versteckt || a.ausgeblendet) {
        let offen = z.start.programm.as_deref() == Some(&a.id); let h = if offen { 264.0 } else { ZH }; let r = Rechteck::neu(s.x, s.y, s.b, h); m.l.rund(r, 10.0, f.feld); m.l.rahmen(r, 10.0, 1.0, if offen { f.link } else { f.linie }); let kopf = Rechteck { h: ZH, ..r }; m.knopf(&format!("prog:{}", a.id), kopf, 10.0, Aktion::Programm(if offen { None } else { Some(a.id.clone()) }));
        let c = if a.versteckt { f.matt } else { f.tinte }; appsymbol(m, &symbol(a), &a.name, r.x + 13.0, r.y + 12.0, 28.0); let kat = z.gruppenname(a.gruppe()); let st = Stil::neu(12.5, 500, f.tinte); let kb = m.l.mittel.textbreite(&kat, &st).ceil().min(160.0) + 24.0; let q = Rechteck::neu(r.x + r.b - 12.0 - kb, r.y + 11.0, kb, 30.0); m.l.rund(q, 15.0, f.karte); m.l.rahmen(q, 15.0, 1.0, f.linie); m.knopf(&format!("progkat:{}", a.id), q, 15.0, Aktion::KategorieWahl(a.id.clone())); m.zonen.last_mut().unwrap().hinweis = t("Kategorie ändern").into(); m.l.text(&kat, q.x + kb / 2.0, q.y + 15.0, &st.mitte().breit(kb - 16.0));
        let unter = if a.versteckt { t("Ausgeblendet") } else if a.bearbeitet || a.verschoben { t("Geändert") } else { "" }; let tb = q.x - r.x - 68.0; m.l.text(&a.name, r.x + 54.0, r.y + if unter.is_empty() { 26.0 } else { 17.5 }, &Stil::neu(14.0, 500, c).breit(tb)); if !unter.is_empty() { m.l.text(unter, r.x + 54.0, r.y + 36.0, &Stil::neu(12.0, 400, f.matt).breit(tb)); }
        if offen {
            let (x, b) = (r.x + 14.0, r.b - 28.0); let lb = [t("Name"), t("Befehl"), t("Symbol")].iter().map(|n| m.l.mittel.textbreite(n, &st)).fold(50.0, f32::max).ceil() + 14.0; for (i, (n, k)) in [("Name", "progname"), ("Befehl", "progbefehl")].into_iter().enumerate() { let y = r.y + ZH + 4.0 + i as f32 * 46.0; m.l.text(t(n), x, y + 19.0, &Stil::neu(13.0, 500, f.matt)); m.wahlfeld(k, Rechteck::neu(x + lb, y, b - lb, 38.0), z.start.feld(k), "", z.start.feld == Some(k)) }
            let y = r.y + ZH + 4.0 + 92.0; let sb = m.l.mittel.textbreite(t("Bild wählen …"), &st).ceil() + 30.0; m.l.text(t("Symbol"), x, y + 19.0, &Stil::neu(13.0, 500, f.matt)); appsymbol(m, &symbol(a), &a.name, x + lb, y + 3.0, 32.0); m.textknopf("prog!bild", Rechteck::neu(x + lb + 42.0, y, sb, 38.0), t("Bild wählen …"), false, Aktion::Programmsymbol(a.id.clone()));
            let y = r.y + ZH + 4.0 + 138.0 + 8.0; let st = Stil::neu(13.5, 500, f.tinte); let mut kx = x + b; for (id, n, haupt, akt, da) in [("prog!ja", "Speichern", true, Aktion::ProgrammSichern(a.versteckt), true), ("prog!weg", if a.versteckt { "Einblenden" } else { "Ausblenden" }, false, Aktion::ProgrammSichern(!a.versteckt), true), ("prog!orig", "Original wiederherstellen", false, Aktion::ProgrammOriginal, a.bearbeitet || a.verschoben)] { if !da { continue } let kb = m.l.mittel.textbreite(t(n), &st).ceil() + 28.0; kx -= kb; m.textknopf(id, Rechteck::neu(kx, y, kb, 38.0), t(n), haupt, akt); kx -= 8.0 }
            if z.start.feld_fehler { m.l.text(t("Bitte Name und Befehl ausfüllen"), x, y + 19.0, &Stil::neu(12.5, 500, f.rot).breit((kx - x).max(0.0))); }
        }
        s.y += h + 6.0;
    }
}
fn orte(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    let e = &z.einst.menue; s.um(m, t("Orte im Menü zeigen"), "", e.orte, Schalter::Orte); if !e.orte { return } s.y += 8.0; s.titel(m, t("Erkannte Orte")); for o in kern::orte::alle() { let an = !e.orte_aus.contains(&o.adresse); let u = lesbar(&o.adresse); s.um(m, &o.name, &u, an, Schalter::Ort(o.adresse)) } s.hinweis(m, t("Fehlt ein Ort? In Dolphin einen Ordner mit Rechtsklick an die Seitenleiste anheften, dann erscheint er auch hier."));
    s.titel(m, t("Eigene Orte")); for (i, o) in e.eigene_orte.iter().enumerate() { let r = s.zeile(m, &o.name, &lesbar(&o.adresse), ZH, 50.0); let f = m.f.tinte; m.strichknopf(&format!("ortweg:{i}"), Rechteck::neu(r.x + r.b - 46.0, r.y + 8.0, 36.0, 36.0), zei::TONNE, 17.0, f, t("Entfernen"), Aktion::OrtWeg(i)) }
    let st = Stil::neu(13.5, 500, m.f.tinte); let kb = m.l.mittel.textbreite(t("Hinzufügen"), &st).ceil() + 30.0; let nb = ((s.b - kb - 16.0) * 0.36).floor(); let y = s.y + 2.0; m.wahlfeld("ortname", Rechteck::neu(s.x, y, nb, 38.0), z.start.feld("ortname"), t("Name, z. B. Backup"), z.start.feld == Some("ortname")); m.wahlfeld("ortadresse", Rechteck::neu(s.x + nb + 8.0, y, s.b - nb - kb - 16.0, 38.0), z.start.feld("ortadresse"), t("Ordner oder smb://…"), z.start.feld == Some("ortadresse")); m.textknopf("ortdazu", Rechteck::neu(s.x + s.b - kb, y, kb, 38.0), t("Hinzufügen"), true, Aktion::OrtDazu); s.y += 46.0;
    if z.start.feld_fehler { let f = m.f.rot; m.l.text(t("Erlaubt sind Ordner sowie smb, sftp, webdav, nfs und dav."), s.x + 2.0, s.y + 10.0, &Stil::neu(12.5, 500, f).breit(s.b)); s.y += 28.0 }
}
fn lesbar(a: &str) -> String { match kern::zuletzt::pfad_aus_adresse(a) { Some(p) => p.strip_prefix(kern::heim_ordner()).map(|r| format!("~/{}", r.display())).unwrap_or_else(|_| p.display().to_string()), None if matches!(a, "arbeitsplatz:/" | "remote:/" | "trash:/") => String::new(), None => a.into() } }
fn wetter(m: &mut Maler, z: &Zustand, s: &mut Seite) {
    let w = &z.einst.wetter; s.um(m, t("Wetter anzeigen"), t("Fragt Open-Meteo nur für den gewählten Ort ab."), w.an, Schalter::Wetter); if !w.an { return } s.y += 8.0; s.titel(m, t("Ort")); let f = m.f;
    if let Some(o) = &w.ort { let r = s.zeile(m, &o.name, &o.gegend, ZH, 40.0); m.l.strich(zei::ORT, r.x + r.b - 34.0, r.y + 17.0, 18.0, 2.2, f.link) }
    m.wahlfeld("wetterort", Rechteck::neu(s.x, s.y, s.b, 40.0), z.start.feld("wetterort"), t("Ort suchen, z. B. Bern"), z.start.feld == Some("wetterort")); s.y += 46.0; if let Some(e) = z.start.ort_fehler { m.text(t(e), s.x + 4.0, s.y + 10.0, 13.5, 400, f.matt); s.y += 28.0 }
    for (i, o) in z.start.orte.iter().flatten().enumerate() { let r = Rechteck::neu(s.x, s.y, s.b, 40.0); m.knopf(&format!("wort:{i}"), r, 8.0, Aktion::OrtWaehlen(o.clone())); let b = m.text(&o.name, r.x + 14.0, r.y + 20.0, 14.0, 500, f.tinte); m.l.text(&o.gegend, r.x + 24.0 + b, r.y + 20.0, &Stil::neu(13.0, 400, f.matt).breit(s.b - b - 40.0)); s.y += 42.0 }
    s.y += 8.0; s.titel(m, t("Vorschau")); s.stufe(m, z, t("Tage"), Wert::WetterTage); s.stufe(m, z, t("Neu laden alle"), Wert::WetterTakt); let fa = z.fahrenheit(); s.wahl(m, t("Einheit"), &[("°C", !fa, Aktion::Um(Schalter::Fahrenheit)), ("°F", fa, Aktion::Um(Schalter::Fahrenheit))]);
    s.y += 8.0; s.titel(m, t("Darstellung")); s.wahl(m, t("Lage der Karte"), &[(t("Links vom Menü"), !w.rechts, Aktion::Um(Schalter::WetterRechts)), (t("Rechts vom Menü"), w.rechts, Aktion::Um(Schalter::WetterRechts))]); for (n, w) in [("Breite", Wert::WetterBreite), ("Schriftgrösse", Wert::WetterSchrift), ("Symbolgrösse jetzt", Wert::WetterSymbol), ("Symbolgrösse der Tage", Wert::WetterTagSymbol)] { s.stufe(m, z, t(n), w) }
    s.hinweis(m, t("Wetterdaten von Open-Meteo.com (CC BY 4.0). Übertragen werden nur die Koordinaten des gewählten Ortes, verschlüsselt."));
}
