// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gewöhnliche Dialogfenster: Meldung, Frage, Eingabe, Liste, Text, Regler, Fortschritt. Beschrieben wird ein Fenster als Daten (`Dialog`);
//! wie die Antwort ausgegeben wird, bestimmt der Aufrufer (`kd.rs` für kdialog, `ze.rs` für zenity).
use crate::{Fehler, baukasten::Maler, feld::Feld, fenster::{Art, Inhalt, Lage, Nachricht}, fortschritt::Fort, text::Setzer, texte::t};
use malen::{Farbe, Mittel, Rechteck, Stil};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{any::Any, time::{Duration, Instant}};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq)] pub enum Wahl { Ok, Nein, Abbruch, /// Esc oder das Kreuz
    Zu, Extra(usize), Zeit }
#[derive(Clone, Debug)] pub struct Knopf { pub wahl: Wahl, pub text: String }
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Listenart { Einfach, Mehrfach, Haken, Radio }
#[derive(Clone, Debug, Default)] pub struct Zeile { pub werte: Vec<String>, pub an: bool }
#[derive(Clone, Debug)] pub struct Liste { pub koepfe: Vec<String>, pub kopf: bool, pub zeilen: Vec<Zeile>, pub art: Listenart, pub jetzt: Option<usize>, /// Angezeigte Spalten
    pub sichtbar: Vec<usize>, /// Suche beim Tippen
    pub suche: String, pub gesucht: Option<Instant> }
impl Liste { /// Zeile, von der die Pfeiltasten ausgehen: zuletzt benutzt, sonst die vorgewählte
    pub fn stelle(&self) -> Option<usize> { self.jetzt.or_else(|| if self.art == Listenart::Haken { None } else { self.zeilen.iter().position(|z| z.an) }) } }
pub enum Teil { Feld { id: String, name: String, feld: Feld, leer: String }, Liste(Liste), /// `code`: feste Zeichenbreite, Leerzeichen bleiben
    Text { text: String, code: bool, ende: bool }, Regler { wert: f64, min: f64, max: f64, schritt: f64, zeigen: bool, live: bool }, Balken { anteil: Option<f32>, prozent: bool, rest: bool, seit: Instant }, Haken { id: String, text: String, an: bool }, /// Wenige kurze Werte nebeneinander, einer gilt
    Wahl { name: String, werte: Vec<String>, jetzt: usize } }
/// Antwort für den Aufrufer: Standardausgabe und Rückgabewert. Darin kann ein Passwort stehen, darum wird sie überschrieben.
#[derive(Debug, Default, PartialEq)] pub struct Ausgabe { pub text: Zeroizing<String>, pub code: i32 }
impl Ausgabe { pub fn neu(text: impl Into<String>, code: i32) -> Self { Self { text: Zeroizing::new(text.into()), code } } }
/// Was mit einem Aufruf geschieht
pub enum Plan { /// `stdin`: Zeilen der Standardeingabe kommen als `Fort::Zeile`
    Zeigen { dialog: Box<Dialog>, fertig: Box<dyn FnOnce(&Dialog, Wahl) -> Ausgabe>, stdin: bool }, /// Unverändert an das Programm, dessen Namen wir tragen
    Original, Sagen { aus: String, fehler: String, code: i32 }, Fortschritt(crate::fortschritt::Auftrag), Datei(crate::portal::Wunsch) }
pub struct Dialog {
    pub titel: String, /// Symbolname der Meldung, `:warnung` und so weiter; leer = keines
    pub symbol: String, /// Falls es das Symbol nicht gibt
    pub ersatz: &'static str, /// Lange Zeilen nicht umbrechen, solange Platz ist
    pub weit: bool, pub fenstersymbol: String, /// Fenster eines anderen Programms, über dem dieses liegt (xdg-foreign)
    pub eltern: String, pub kopf: String, pub text: String, pub teile: Vec<Teil>, /// Der erste ist die Hauptsache und steht ganz rechts
    pub knoepfe: Vec<Knopf>, /// Dieser Knopf gilt für die Eingabetaste
    pub vorgabe: Wahl, pub zeit: Option<Duration>, pub details: String, pub details_auf: bool, /// Mindestmass, das der Aufrufer wünscht (Inhalt samt Rand)
    pub breite: f32, pub hoehe: f32, /// Zweites Passwort muss gleich sein
    pub gleich: bool, pub fehler: String, pub wahl: Option<Wahl>, /// Fortschritt: am Ende von selbst schliessen
    pub selbst_zu: bool, pub ok_an: bool, /// „OK“ geht erst mit gesetztem Haken
    pub ok_haken: bool, pub ab_an: bool, pub folge: Option<Box<dyn FnMut(&mut Dialog, Fort, &mut Lage)>>, /// Vor dem Schliessen gefragt, etwa für `--auto-kill`
    pub zu: Option<Box<dyn FnMut(&Dialog, Wahl) -> bool>>, pub setzer: Setzer, pub fein: Setzer, /// Für das Textfenster, dort kann die Schrift eine andere sein
    pub feinsetzer: Setzer, pub zeilen: Option<(u32, u32, Vec<String>)>, pub stelle: f32,
}
impl Default for Dialog { fn default() -> Self { Self { titel: String::new(), symbol: String::new(), ersatz: "dialog-information", weit: false, fenstersymbol: String::new(), eltern: String::new(), kopf: String::new(), text: String::new(), teile: vec![], knoepfe: vec![], vorgabe: Wahl::Ok, zeit: None, details: String::new(), details_auf: false, breite: 0.0, hoehe: 0.0, gleich: false, fehler: String::new(), wahl: None, selbst_zu: false, ok_an: true, ok_haken: false, ab_an: true, folge: None, zu: None, setzer: Setzer::default(), fein: Setzer::default(), feinsetzer: Setzer::default(), zeilen: None, stelle: 0.0 } } }
const RAND: f32 = 24.0; const ZEILE: f32 = 34.0; const GRAU: Farbe = Farbe::hex(0);
fn st_text() -> Stil { Stil::neu(15.0, 400, GRAU) } fn st_fein() -> Stil { Stil::neu(13.5, 400, GRAU) }
/// Zahl wie im Original: ohne Nachkommastellen, wenn keine nötig sind
pub fn zahl(v: f64) -> String { if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) } else { format!("{v:.2}") } }
impl Dialog {
    pub fn knopf(mut self, wahl: Wahl, text: &str) -> Self { self.knoepfe.push(Knopf { wahl, text: text.into() }); self }
    pub fn liste(&self) -> Option<&Liste> { self.teile.iter().find_map(|t| if let Teil::Liste(l) = t { Some(l) } else { None }) } pub fn liste_mut(&mut self) -> Option<&mut Liste> { self.teile.iter_mut().find_map(|t| if let Teil::Liste(l) = t { Some(l) } else { None }) }
    pub fn felder(&self) -> impl Iterator<Item = &Feld> { self.teile.iter().filter_map(|t| if let Teil::Feld { feld, .. } = t { Some(feld) } else { None }) }
    pub fn regler_wert(&self) -> f64 { self.teile.iter().find_map(|t| if let Teil::Regler { wert, .. } = t { Some(*wert) } else { None }).unwrap_or(0.0) }
    /// Zeigen, bis eine Antwort da ist
    pub fn zeigen(self, quelle: Option<calloop::channel::Channel<Nachricht>>) -> Result<Dialog, Fehler> { let d: Box<dyn Any> = crate::fenster::laufen(Box::new(self), quelle)?; d.downcast::<Dialog>().map(|d| *d).map_err(|_| "Dialog".into()) }
    fn dehnbar(&self) -> bool { self.teile.iter().any(|t| matches!(t, Teil::Liste(_) | Teil::Text { .. })) }
    fn fertig(&mut self, w: Wahl, l: &mut Lage) {
        if w == Wahl::Ok { if !self.ok_an { return } if self.gleich { let v: Vec<&Feld> = self.felder().collect(); if v.len() == 2 && v[0].text() != v[1].text() { self.fehler = t("Die beiden Passwörter sind nicht gleich.").into(); l.wackeln = Some(Instant::now()); l.fokus = Some("feld1".into()); for t in &mut self.teile { if let Teil::Feld { id, feld, .. } = t && id == "feld1" { feld.leeren() } } return } } }
        if let Some(mut z) = self.zu.take() { let gut = z(self, w); self.zu = Some(z); if !gut { return } } self.wahl = Some(w); l.ende = true
    }
    fn breit(&mut self, m: &mut Mittel) -> f32 {
        let sym = if self.symbol.is_empty() { 0.0 } else { 64.0 }; let mut natur = 0.0f32; for z in self.text.lines().take(200) { natur = natur.max(m.textbreite(z, &st_text())) } natur = natur.max(m.textbreite(&self.kopf, &Stil::neu(17.0, 600, GRAU)));
        // Lange Texte werden breiter, damit das Fenster nicht zu hoch wird
        let hoechst = if self.weit { 860.0 } else if self.text.len() > 1200 { 640.0 } else { 460.0 }; let mut b = (natur.min(hoechst) + sym).ceil() + 1.0; let kb: f32 = self.knoepfe.iter().map(|k| (m.textbreite(&k.text, &Stil::neu(13.5, 500, GRAU)).ceil() + 36.0).max(88.0) + 10.0).sum::<f32>() + if self.details.is_empty() { 0.0 } else { 100.0 };
        for t in &self.teile { b = b.max(match t { Teil::Feld { .. } | Teil::Regler { .. } => 340.0, Teil::Balken { .. } => 360.0, Teil::Haken { text, .. } => m.textbreite(text, &st_text()) + 30.0, Teil::Wahl { werte, .. } => (werte.iter().map(|w| m.textbreite(w, &Stil::neu(13.5, 500, GRAU))).fold(56.0, f32::max) + 28.0) * werte.len() as f32, Teil::Text { code, .. } => if *code { 620.0 } else { 520.0 }, Teil::Liste(l) => self_breite(l, m).iter().sum::<f32>().clamp(320.0, 860.0) + 24.0 }) }
        (b.max(kb).max(272.0) + 2.0 * RAND).max(self.breite)
    }
    fn texthoehe(&mut self, m: &mut Mittel, b: f32) -> (Vec<String>, f32) { let sym = if self.symbol.is_empty() { 0.0 } else { 64.0 }; if self.text.is_empty() { return (vec![], 0.0) } let v = self.setzer.zeilen(m, &self.text, &st_text(), b - 2.0 * RAND - sym, false); let h = v.len() as f32 * st_text().zeile(); (v, h) }
    fn detailzeilen(&mut self, m: &mut Mittel, b: f32) -> Vec<String> { if self.details_auf { self.fein.zeilen(m, &self.details, &st_fein(), b - 2.0 * RAND - 24.0, false) } else { vec![] } }
    /// Feste Höhen: Kopf mit Text, einzelne Teile, Knöpfe; `None` für den Teil, der den Rest füllt
    fn hoehen(&mut self, m: &mut Mittel, b: f32) -> (f32, f32) {
        let (_, th) = self.texthoehe(m, b); let kopf = if self.kopf.is_empty() { 0.0 } else { 26.0 }; let mut h = (th.min(420.0) + kopf).max(if self.symbol.is_empty() { 0.0 } else { 48.0 }); let mut fuell = 0.0;
        for t in &self.teile { let vor = if h > 0.0 { 14.0 } else { 0.0 }; h += vor + match t { Teil::Feld { name, .. } => 42.0 + if name.is_empty() { 0.0 } else { 22.0 }, Teil::Wahl { name, .. } => 36.0 + if name.is_empty() { 0.0 } else { 22.0 }, Teil::Regler { .. } => 34.0, Teil::Balken { prozent, rest, .. } => 10.0 + if *prozent || *rest { 24.0 } else { 4.0 }, Teil::Haken { .. } => 26.0, Teil::Liste(l) => { fuell = (l.zeilen.len().clamp(3, 12) as f32 * ZEILE + if l.kopf { 30.0 } else { 0.0 } + 8.0).max(120.0); 0.0 } Teil::Text { .. } => { fuell = 340.0; 0.0 } } }
        if !self.fehler.is_empty() { h += 30.0 } let d = self.detailzeilen(m, b).len(); if d > 0 { h += 14.0 + (d.min(12) as f32 * st_fein().zeile()) + 20.0 } (h, fuell)
    }
    fn fokusliste(&mut self, l: &mut Lage, neu: usize) { if let Some(li) = self.liste_mut() { let n = neu.min(li.zeilen.len().saturating_sub(1)); if li.zeilen.is_empty() { return } li.jetzt = Some(n); if li.art == Listenart::Einfach { for (i, z) in li.zeilen.iter_mut().enumerate() { z.an = i == n } } l.zeigen = Some(("liste", n as f32 * ZEILE, ZEILE)) } }
    fn umschalten(&mut self, i: usize) { if let Some(l) = self.liste_mut() && i < l.zeilen.len() { l.jetzt = Some(i); match l.art { Listenart::Haken | Listenart::Mehrfach => l.zeilen[i].an ^= true, _ => for (j, z) in l.zeilen.iter_mut().enumerate() { z.an = i == j } } } }
}
/// Breite je sichtbarer Spalte, samt Platz für Kästchen
fn self_breite(l: &Liste, m: &mut Mittel) -> Vec<f32> { let st = st_text(); let mut v: Vec<f32> = l.sichtbar.iter().map(|s| if l.kopf { l.koepfe.get(*s).map_or(0.0, |k| m.textbreite(k, &Stil::neu(13.0, 600, GRAU))) } else { 0.0 }).collect(); for z in l.zeilen.iter().take(400) { for (i, s) in l.sichtbar.iter().enumerate() { if let Some(w) = z.werte.get(*s) { v[i] = v[i].max(m.textbreite(w.lines().next().unwrap_or(""), &st).min(420.0)) } } } let n = v.len(); for (i, b) in v.iter_mut().enumerate() { *b += if i + 1 < n { 22.0 } else { 10.0 } } if l.art != Listenart::Einfach { v.insert(0, 32.0) } else { v.insert(0, 4.0) } v }
impl Inhalt for Dialog {
    fn art(&self) -> Art { Art::Fenster { titel: self.titel.clone(), symbol: self.fenstersymbol.clone(), fest: !self.dehnbar(), eltern: self.eltern.clone(), kleinst: (320.0, 240.0) } }
    fn beginn(&mut self, l: &mut Lage) {
        if let Some(z) = self.zeit { l.frist(z, 1) } l.fokus = if self.felder().next().is_some() { Some("feld0".into()) } else if self.liste().is_some() { Some("liste".into()) } else { Some(format!("k{}", self.knoepfe.iter().position(|k| k.wahl == self.vorgabe).unwrap_or(0))) };
        if let Some(n) = self.liste().and_then(|l| l.jetzt.or_else(|| l.zeilen.iter().position(|z| z.an))) { l.zeigen = Some(("liste", n as f32 * ZEILE, ZEILE)) }
    }
    fn masse(&mut self, m: &mut Mittel, _: &Lage) -> (f32, f32) { let b = self.breit(m); let (h, f) = self.hoehen(m, b); (b, (h + f + 2.0 * RAND - 4.0 + if self.knoepfe.is_empty() { 0.0 } else { 56.0 }).max(self.hoehe)) }
    fn zeichnen(&mut self, m: &mut Maler, b: f32, h: f32, l: &Lage) {
        let f = m.f; let sym = if self.symbol.is_empty() { 0.0 } else { 64.0 }; let innen = b - 2.0 * RAND; let mut y = RAND - 2.0; let (zeilen, th) = self.texthoehe(m.l.mittel, b); let (fest, fuell) = self.hoehen(m.l.mittel, b); let platz = (h - 2.0 * RAND + 4.0 - if self.knoepfe.is_empty() { 0.0 } else { 56.0 } - fest).max(fuell.min(60.0)); let det = self.detailzeilen(m.l.mittel, b);
        if sym > 0.0 && !m.l.symbol(&self.symbol, RAND, y, 48.0) { m.l.symbol(self.ersatz, RAND, y, 48.0); } let oben = y; let zh = st_text().zeile(); let st = Stil { farbe: f.tinte, ..st_text() }; if !self.kopf.is_empty() { m.l.text(&self.kopf, RAND + sym, y + 11.0, &Stil::neu(17.0, 600, f.tinte).breit(innen - sym)); y += 26.0 }
        let sichth = th.min(420.0); let versatz = if self.kopf.is_empty() && sym > 0.0 && sichth < 48.0 { (48.0 - sichth) / 2.0 } else { 0.0 }; let ta = Rechteck::neu(RAND + sym, y + versatz, innen - sym, sichth);
        if th > sichth { m.rollbar("text", Rechteck { b: ta.b + 16.0, ..ta }, th, |m, (v, bis)| for (i, z) in zeilen.iter().enumerate() { let zy = i as f32 * zh; if zy + zh > v && zy < bis { m.l.text(z, ta.x, ta.y + zy + zh / 2.0, &st); } }) } else { for (i, z) in zeilen.iter().enumerate() { m.l.text(z, ta.x, ta.y + zh * (i as f32 + 0.5), &st); } }
        y = (y + sichth).max(if sym > 0.0 { oben + 48.0 } else { y }); let mut nr = 0; let mut zeilen_neu = None;
        for teil in &mut self.teile { if y > oben { y += 14.0 } match teil {
            Teil::Feld { id, name, feld, leer } => { if !name.is_empty() { m.l.text(name, RAND, y + 9.0, &Stil::neu(13.5, 500, f.matt).breit(innen)); y += 22.0 } m.feld(id, Rechteck::neu(RAND, y, innen, 42.0), feld, leer, true, !self.fehler.is_empty() && nr == 1); nr += 1; y += 42.0 }
            Teil::Wahl { name, werte, jetzt } => { if !name.is_empty() { m.l.text(name, RAND, y + 9.0, &Stil::neu(13.5, 500, f.matt).breit(innen)); y += 22.0 } let r = Rechteck::neu(RAND, y, innen, 36.0); m.l.rund(r, 8.0, f.feld); m.l.rahmen(r, 8.0, 1.0, f.linie); let wb = (innen - 6.0) / werte.len().max(1) as f32; for (i, w) in werte.iter().enumerate() { let q = Rechteck::neu(RAND + 3.0 + wb * i as f32, y + 3.0, wb, 30.0); let an = i == *jetzt; if an { m.l.rund(q, 6.0, f.akzent) } let id = format!("w{i}"); if !an { let u = m.ueber(&id, q); m.l.rund(q, 6.0, f.sanft.deck(u)) } m.knopf(&id, q, 6.0); m.l.text(w, q.x + wb / 2.0, y + 18.0, &Stil::neu(13.5, 500, if an { f.auf } else { f.tinte }).mitte().breit(wb - 12.0)); } y += 36.0 }
            Teil::Regler { wert, min, max, zeigen, .. } => { let zb = if *zeigen { 64.0 } else { 0.0 }; m.regler("regler", Rechteck::neu(RAND, y, innen - zb, 34.0), ((*wert - *min) / (*max - *min).max(1e-9)) as f32); if *zeigen { m.l.text(&zahl(*wert), RAND + innen, y + 17.0, &Stil::neu(15.0, 500, f.tinte).rechts().breit(60.0)); } y += 34.0 }
            Teil::Haken { id, text, an } => { let r = Rechteck::neu(RAND - 6.0, y - 2.0, innen + 12.0, 30.0); m.knopf(id, r, 7.0); m.haken(id, RAND, y + 13.0, *an, false); m.l.text(text, RAND + 28.0, y + 13.0, &Stil { farbe: f.tinte, ..st_text() }.breit(innen - 28.0)); y += 26.0 }
            Teil::Balken { anteil, prozent, rest, seit } => { m.balken(Rechteck::neu(RAND, y + 2.0, innen, 8.0), *anteil); y += 14.0; if *prozent || *rest { let st = Stil::neu(13.0, 400, f.matt); if let Some(v) = anteil { if *prozent { m.l.text(&format!("{} %", (*v * 100.0).round()), RAND + innen, y + 12.0, &st.rechts()); } if *rest && *v > 0.01 && *v < 1.0 && seit.elapsed() > Duration::from_secs(2) { let s = (seit.elapsed().as_secs_f32() * (1.0 - *v) / *v) as u64; m.l.text(&crate::texte::tf("Noch etwa {}", &format!("{}:{:02}", s / 60, s % 60)), RAND, y + 12.0, &st); } } y += 20.0 } }
            Teil::Text { text, code, ende } => { let r = Rechteck::neu(RAND, y, innen, platz); m.l.rund(r, 8.0, f.feld); m.l.rahmen(r, 8.0, 1.0, f.linie); let st = Stil { farbe: f.tinte, ..st_fein() }; let zb = innen - 32.0; let k = (text.len() as u32, zb as u32);
                if self.zeilen.as_ref().is_none_or(|z| (z.0, z.1) != k) {
                    if *code { m.l.mittel.schriftart("Monaspace Neon Var") }
                    // Kommt laufend Text dazu (`… | zenity --text-info`), wird nur das Neue gesetzt
                    let (ab, mut v) = match self.zeilen.take() { Some((n, b, v)) if b == k.1 && n > 0 && n < k.0 && text.as_bytes()[n as usize - 1] == b'\n' => (n as usize, v), _ => (0, vec![]) };
                    let neu = &text[ab..]; v.extend(self.feinsetzer.roh(m.l.mittel, neu.strip_suffix('\n').unwrap_or(neu), &st, zb, *code)); zeilen_neu = Some((k.0, k.1, v))
                } let v = zeilen_neu.as_ref().or(self.zeilen.as_ref()).map(|z| &z.2); if let Some(v) = v { let zh = st.zeile(); let ir = Rechteck::neu(r.x + 2.0, r.y + 8.0, r.b - 4.0, r.h - 16.0); let hoehe = v.len() as f32 * zh; if *ende && let Some(ro) = m.rollen.get_mut("inhalt") { ro.inhalt = hoehe; ro.ziel = (hoehe - ir.h).max(0.0) }
                    if *code { m.l.mittel.schriftart("Monaspace Neon Var") } m.rollbar("inhalt", ir, hoehe, |m, (a, z)| { let von = (a / zh).floor().max(0.0) as usize; for (i, t) in v.iter().enumerate().skip(von).take(((z - a) / zh) as usize + 2) { m.l.text(t, ir.x + 12.0, ir.y + zh * (i as f32 + 0.5), &st); } }); } if *code { m.l.mittel.schriftart(m.schrift) } y += platz }
            Teil::Liste(li) => {
                let r = Rechteck::neu(RAND, y, innen, platz); m.l.rund(r, 8.0, f.feld); m.l.rahmen(r, 8.0, 1.0, f.linie); let mut sp = self_breite(li, m.l.mittel); let summe: f32 = sp.iter().sum(); if summe < innen - 20.0 { if let Some(l) = sp.last_mut() { *l += innen - 20.0 - summe } } else { let k = (innen - 20.0 - sp[0]) / (summe - sp[0]); for b in sp.iter_mut().skip(1) { *b *= k } }
                let mut top = 4.0; if li.kopf { let mut x = r.x + 10.0 + sp[0]; for (i, s) in li.sichtbar.iter().enumerate() { m.l.text(li.koepfe.get(*s).map_or("", |k| k), x, y + 17.0, &Stil::neu(13.0, 600, f.matt).breit(sp[i + 1] - 8.0)); x += sp[i + 1] } m.l.rund(Rechteck::neu(r.x + 1.0, y + 31.0, r.b - 2.0, 1.0), 0.0, f.linie); top = 34.0 }
                let ir = Rechteck::neu(r.x + 2.0, y + top, r.b - 4.0, r.h - top - 4.0); let fok = l.fokus.as_deref() == Some("liste"); let ring = l.ring; m.zone("liste", ir, true, crate::baukasten::Zonenart::Knopf);
                m.rollbar("liste", ir, li.zeilen.len() as f32 * ZEILE, |m, (a, z)| for (i, ze) in li.zeilen.iter().enumerate() { let zy = i as f32 * ZEILE; if zy + ZEILE < a || zy > z { continue } let q = Rechteck::neu(ir.x + 2.0, ir.y + zy + 1.0, ir.b - 4.0, ZEILE - 2.0); let id = format!("z{i}"); let gewaehlt = ze.an && matches!(li.art, Listenart::Einfach | Listenart::Mehrfach); if gewaehlt { m.l.rund(q, 6.0, f.sanft) }
                    let u = m.ueber(&id, q); m.l.rund(q, 6.0, f.sanft.deck(0.6 * u)); if fok && ring && li.stelle() == Some(i) { m.l.rahmen(q, 6.0, 2.0, f.akzent) } m.zone(&id, q, false, crate::baukasten::Zonenart::Knopf); let my = q.y + q.h / 2.0; if li.art != Listenart::Einfach { m.haken(&id, q.x + 8.0, my, ze.an, li.art == Listenart::Radio) } else if gewaehlt { m.l.rund(Rechteck::neu(q.x, my - 8.0, 3.0, 16.0), 1.5, f.akzent) }
                    let mut x = r.x + 10.0 + sp[0]; for (k, s) in li.sichtbar.iter().enumerate() { if let Some(w) = ze.werte.get(*s) { m.l.text(w, x, my, &Stil { farbe: if k == 0 { f.tinte } else { f.matt }, ..st_text() }.breit(sp[k + 1] - 10.0)); } x += sp[k + 1] } }); y += platz }
        } } if zeilen_neu.is_some() { self.zeilen = zeilen_neu }
        if !self.fehler.is_empty() { m.l.strich(crate::baukasten::zeichen::ACHTUNG, RAND + 1.0, y + 11.0, 17.0, 2.1, f.rot); m.l.text(&self.fehler, RAND + 26.0, y + 19.0, &Stil::neu(13.5, 400, f.rot).breit(innen - 26.0)); y += 30.0 }
        if !det.is_empty() { y += 14.0; let zh = st_fein().zeile(); let hh = det.len().min(12) as f32 * zh + 20.0; let r = Rechteck::neu(RAND, y, innen, hh); m.l.rund(r, 8.0, f.feld); m.l.rahmen(r, 8.0, 1.0, f.linie); let ir = Rechteck::neu(r.x + 2.0, r.y + 10.0, r.b - 4.0, r.h - 20.0); let st = Stil { farbe: f.tinte, ..st_fein() }; m.rollbar("details", ir, det.len() as f32 * zh, |m, _| for (i, z) in det.iter().enumerate() { m.l.text(z, ir.x + 10.0, ir.y + zh * (i as f32 + 0.5), &st); }) }
        let ky = h - RAND - 34.0; if !self.details.is_empty() { let bt = m.breite(t("Details"), 13.0, 500).ceil(); m.knopf("details", Rechteck::neu(RAND - 8.0, ky + 3.0, bt + 40.0, 30.0), 7.0); m.l.text(t("Details"), RAND, ky + 18.0, &Stil::neu(13.0, 500, f.matt)); m.l.strich(if self.details_auf { crate::baukasten::zeichen::HOCH } else { crate::baukasten::zeichen::AB }, RAND + bt + 8.0, ky + 10.0, 16.0, 2.2, f.matt) }
        let ruhig = self.teile.iter().any(|t| matches!(t, Teil::Balken { .. })); let k: Vec<_> = self.knoepfe.iter().enumerate().map(|(i, k)| (format!("k{i}"), k.text.clone(), k.wahl == self.vorgabe && !(ruhig && k.wahl == Wahl::Abbruch), match k.wahl { Wahl::Ok => self.ok_an, Wahl::Abbruch => self.ab_an, _ => true })).collect(); m.knopfreihe(&k, b - RAND, ky);
    }
    fn feld(&mut self, id: &str) -> Option<&mut Feld> { self.teile.iter_mut().find_map(|t| match t { Teil::Feld { id: i, feld, .. } if i == id => Some(feld), _ => None }) }
    fn geaendert(&mut self, _: &str, _: &mut Lage) { self.fehler.clear() }
    fn druck(&mut self, id: &str, l: &mut Lage) {
        if id == "enter" { // Eingabetaste: erst das nächste Feld, dann der Hauptknopf
            let n = self.felder().count(); if let Some(i) = l.fokus.as_deref().and_then(|f| f.strip_prefix("feld")).and_then(|i| i.parse::<usize>().ok()) && i + 1 < n && self.felder().nth(i + 1).is_some_and(|f| f.ist_leer()) { l.fokus = Some(format!("feld{}", i + 1)); return } let v = self.vorgabe; return self.fertig(v, l) }
        if id == "details" { self.details_auf = !self.details_auf; return } if let Some(k) = id.strip_prefix('k').and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.knoepfe.get(i)) { let w = k.wahl; return self.fertig(w, l) }
        if let Some(i) = id.strip_prefix('z').and_then(|i| i.parse::<usize>().ok()) { self.umschalten(i); l.fokus = Some("liste".into()); return } let wahl = id.strip_prefix('w').and_then(|i| i.parse::<usize>().ok()); for t in &mut self.teile { match t { Teil::Haken { id: i, an, .. } if i == id => { *an = !*an; if self.ok_haken { self.ok_an = *an } } Teil::Wahl { jetzt, werte, .. } => if let Some(w) = wahl.filter(|w| *w < werte.len()) { *jetzt = w }, _ => {} } }
    }
    fn doppelt(&mut self, id: &str, l: &mut Lage) { match self.liste().map(|l| l.art) { Some(Listenart::Einfach | Listenart::Radio) if id.starts_with('z') => { let v = Wahl::Ok; self.fertig(v, l) } _ => self.druck(id, l) } }
    fn regler(&mut self, _: &str, v: f32, _: &mut Lage) { for t in &mut self.teile { if let Teil::Regler { wert, min, max, schritt, live, .. } = t { let roh = *min + v as f64 * (*max - *min); let s = schritt.max(1e-9); let neu = (*min + ((roh - *min) / s).round() * s).clamp(*min, *max); if neu != *wert { *wert = neu; if *live { crate::ausgeben(&format!("{}\n", zahl(neu))) } } } } }
    fn taste(&mut self, k: Keysym, text: Option<&str>, l: &mut Lage) -> bool {
        use Keysym as K; if l.fokus.as_deref() == Some("regler") && let Some((v, s, mi, ma)) = self.teile.iter().find_map(|t| if let Teil::Regler { wert, schritt, min, max, .. } = t { Some((*wert, *schritt, *min, *max)) } else { None }) { let d = match k { K::Left | K::Down => -s, K::Right | K::Up => s, K::Page_Up => 10.0 * s, K::Page_Down => -10.0 * s, _ => 0.0 }; if d != 0.0 { self.regler("", ((v + d - mi) / (ma - mi).max(1e-9)) as f32, l); return true } }
        if let Some(n) = self.zeilen.as_ref().map(|z| z.2.len()) && self.liste().is_none() {
            // Leertaste: der mit Tab gewählte Knopf, sonst der Haken zum Zustimmen, sonst blättern
            if k == K::space && l.ring && l.fokus.is_some() { return false } if k == K::space && self.ok_haken { self.druck("haken", l); return true }
            let seite = 12.0 * st_fein().zeile(); let y = match k { K::Down => self.stelle + 3.0 * st_fein().zeile(), K::Up => self.stelle - 3.0 * st_fein().zeile(), K::Page_Down | K::space => self.stelle + seite, K::Page_Up => self.stelle - seite, K::Home => 0.0, K::End => f32::MAX, _ => return false }; self.stelle = y.clamp(0.0, (n as f32 * st_fein().zeile() - seite).max(0.0)); l.zeigen = Some(("inhalt", self.stelle, seite)); return true }
        if l.fokus.as_deref() != Some("liste") { return false } let (n, j) = match self.liste() { Some(l) if !l.zeilen.is_empty() => (l.zeilen.len(), l.stelle()), _ => return false }; l.ring = true;
        match k {
            K::Down | K::KP_Down => self.fokusliste(l, j.map_or(0, |j| j + 1)), K::Up | K::KP_Up => self.fokusliste(l, j.map_or(0, |j| j.saturating_sub(1))), K::Home | K::KP_Home => self.fokusliste(l, 0), K::End | K::KP_End => self.fokusliste(l, n), K::Page_Down => self.fokusliste(l, j.unwrap_or(0) + 8), K::Page_Up => self.fokusliste(l, j.unwrap_or(0).saturating_sub(8)),
            K::space => { if let Some(j) = j { self.umschalten(j) } } K::Return | K::KP_Enter => self.druck("enter", l),
            _ => { let Some(s) = text.filter(|t| !t.chars().all(char::is_control)) else { return false }; let li = self.liste_mut().unwrap(); if li.gesucht.is_none_or(|g| g.elapsed() > Duration::from_millis(900)) { li.suche.clear() } li.suche.push_str(&s.to_lowercase()); li.gesucht = Some(Instant::now()); let such = li.suche.clone(); if let Some(i) = li.zeilen.iter().position(|z| li.sichtbar.iter().any(|s| z.werte.get(*s).is_some_and(|w| w.to_lowercase().starts_with(&such)))) { self.fokusliste(l, i) } }
        } true
    }
    fn schliessen(&mut self, l: &mut Lage) { self.fertig(Wahl::Zu, l) }
    fn frist(&mut self, _: u32, l: &mut Lage) { self.fertig(Wahl::Zeit, l) }
    fn nachricht(&mut self, n: Nachricht, l: &mut Lage) { if let Nachricht::Fort(f) = n && let Some(mut g) = self.folge.take() { g(self, f, l); if self.folge.is_none() { self.folge = Some(g) } } }
}
