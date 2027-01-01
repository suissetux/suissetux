// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Passwortkarte: nur Aussehen und Grössen. Was die Eingaben bedeuten, steht in `polkit.rs` (Systemrechte) und `pin.rs` (GnuPG, SSH).
use crate::{baukasten::{Maler, zeichen}, feld::Feld, fenster::RAND, helfer::Zeichen, text::Setzer, texte::t};
use malen::{Farbe, Mittel, Pixmap, Rechteck, Stil};
use std::sync::Arc;

pub const BREITE: f32 = 440.0;
const INNEN: f32 = 26.0;
#[derive(Clone, Debug, PartialEq)] pub enum Stand { Eingabe, /// Antwort ist unterwegs
    Prueft, /// Nur noch lesen und schliessen
    Schluss }
#[derive(Clone, Default)] pub struct Person { pub uid: u32, pub konto: String, pub name: String, pub bild: Option<Arc<Pixmap>> }
pub struct Bild {
    pub symbol: String, pub titel: String, pub von: String, pub text: String, /// Befehl oder Schlüssel, eine Zeile
    pub zusatz: String, pub personen: Vec<Person>, pub person: usize, pub wahl_offen: bool,
    pub leer: String, pub mit_feld: bool, pub feld: Feld, pub wieder: Option<Feld>, pub hinweise: Vec<(Zeichen, String)>, pub fehler: String, pub stand: Stand, pub details: Vec<(String, String)>, pub details_auf: bool, pub ok: String, pub ab: String, pub nein: String, pub setzer: Setzer, pub klein: Setzer,
}
impl Default for Bild { fn default() -> Self { Self { symbol: String::new(), titel: String::new(), von: String::new(), text: String::new(), zusatz: String::new(), personen: vec![], person: 0, wahl_offen: false, leer: t("Passwort").into(), mit_feld: true, feld: Feld::geheim(), wieder: None, hinweise: vec![], fehler: String::new(), stand: Stand::Eingabe, details: vec![], details_auf: false, ok: t("Bestätigen").into(), ab: t("Abbrechen").into(), nein: String::new(), setzer: Setzer::default(), klein: Setzer::default() } } }
const GRAU: Farbe = Farbe::hex(0);
fn st_text() -> Stil { Stil::neu(14.5, 400, GRAU) } fn st_klein() -> Stil { Stil::neu(13.0, 400, GRAU) }
impl Bild {
    fn zeilen(&mut self, m: &mut Mittel) -> (Vec<String>, Vec<Vec<String>>, Vec<String>) {
        let b = BREITE - 2.0 * INNEN; let text = if self.text.is_empty() { vec![] } else { let mut v = self.setzer.zeilen(m, &self.text, &st_text(), b, false); if v.len() > 12 { v.truncate(12); v[11].push('…') } v };
        let hin = self.hinweise.iter().map(|h| { let mut v = self.klein.zeilen(m, &h.1, &st_klein(), b - 26.0, false); v.truncate(4); v }).collect(); let fehler = if self.fehler.is_empty() { vec![] } else { let mut v = self.klein.zeilen(m, &self.fehler, &st_klein(), b - 26.0, false); v.truncate(5); v }; (text, hin, fehler)
    }
    fn detailzeilen(&mut self, m: &mut Mittel) -> Vec<(String, Vec<String>)> { if !self.details_auf { return vec![] } let b = BREITE - 2.0 * INNEN - 24.0 - 96.0; self.details.iter().map(|(n, w)| { let mut v = self.klein.zeilen(m, w, &st_klein(), b, false); if v.len() > 6 { v.truncate(6); v[5].push('…') } (n.clone(), v) }).collect() }
    /// Zeichnet und misst in einem: ohne Maler nur die Höhe. Mehr als `hoechst` hat auf dem Bildschirm nicht Platz; die Details sind dann rollbar
    fn lauf(&mut self, mut m: Option<&mut Maler>, mittel: Option<&mut Mittel>, fest: bool, hoechst: f32) -> f32 {
        let (text, hin, fehler, det) = { let mi: &mut Mittel = match (&mut m, mittel) { (Some(m), _) => m.l.mittel, (_, Some(x)) => x, _ => return 0.0 }; let (a, b, c) = self.zeilen(mi); let d = self.detailzeilen(mi); (a, b, c, d) }; let (x, b) = (RAND + INNEN, BREITE - 2.0 * INNEN); let mut y = RAND + INNEN; let hz = st_text().zeile(); let kz = st_klein().zeile() + 1.0; let prueft = self.stand == Stand::Prueft;
        if let Some(m) = &mut m {
            if !m.l.symbol(&self.symbol, x, y, 48.0) { m.l.symbol("dialog-password", x, y, 48.0); } let f = m.f; let kopf = y + if self.von.is_empty() { 24.0 } else { 14.0 }; m.l.text(&self.titel, x + 64.0, kopf, &Stil::neu(18.0, 600, f.tinte).breit(b - 64.0)); if !self.von.is_empty() { m.l.text(&self.von, x + 64.0, y + 37.0, &Stil::neu(13.5, 400, f.matt).breit(b - 64.0)); }
        }
        y += 48.0; if !text.is_empty() { y += 18.0; for z in &text { if let Some(m) = &mut m { let f = m.f.tinte; m.l.text(z, x, y + hz / 2.0, &Stil { farbe: f, ..st_text() }); } y += hz } }
        if !self.zusatz.is_empty() { y += 6.0; for z in self.zusatz.lines() { if let Some(m) = &mut m { let f = m.f.matt; m.l.text(z, x, y + kz / 2.0, &Stil { farbe: f, ..st_klein() }.breit(b)); } y += kz } }
        if !self.personen.is_empty() {
            y += 16.0; let mehrere = self.personen.len() > 1; let zeigen: Vec<usize> = if self.wahl_offen { (0..self.personen.len()).collect() } else { vec![self.person] };
            for i in zeigen { if let Some(m) = &mut m { let p = &self.personen[i]; let r = Rechteck::neu(x - 8.0, y, b + 16.0, 40.0); if mehrere && !prueft { m.knopf(&if self.wahl_offen { format!("person:{i}") } else { "personen".into() }, r, 8.0) }
                let (mx, my) = (x + 15.0, y + 20.0); if let Some(b) = &p.bild { m.l.foto(b, Rechteck::neu(x, y + 5.0, 30.0, 30.0), 15.0) } else { let (flaeche, schrift) = (m.f.akzent, m.f.auf); m.l.kreis(mx, my, 15.0, flaeche); m.l.text(&p.name.chars().next().unwrap_or('?').to_uppercase().to_string(), mx, my, &Stil::neu(15.0, 600, schrift).mitte()); }
                let f = m.f; let n = m.l.text(&p.name, x + 42.0, my, &Stil::neu(14.5, 500, f.tinte).breit(b * 0.6)); if p.konto != p.name { m.l.text(&p.konto, x + 42.0 + n + 8.0, my, &Stil::neu(13.0, 400, f.matt).breit(b - 90.0 - n)); }
                if mehrere { m.l.strich(if self.wahl_offen { if i == self.person { zeichen::HAKEN } else { "" } } else { zeichen::AB }, x + b - 20.0, my - 8.0, 16.0, 2.2, f.matt) } } y += 40.0 }
        }
        if self.mit_feld && self.stand != Stand::Schluss { y += if self.personen.is_empty() { 18.0 } else { 8.0 }; if let Some(m) = &mut m { m.feld("feld", Rechteck::neu(x, y, b, 42.0), &self.feld, &self.leer, !prueft, !self.fehler.is_empty()) } y += 42.0; if let Some(w) = &self.wieder { y += 10.0; if let Some(m) = &mut m { m.feld("wieder", Rechteck::neu(x, y, b, 42.0), w, t("Nochmals eingeben"), !prueft, !self.fehler.is_empty()) } y += 42.0 } }
        let mut zeile = |m: &mut Option<&mut Maler>, d: &str, rot: u8, v: &[String]| { y += 10.0; if let Some(m) = m { let f = match rot { 2 => m.f.rot, 1 => m.f.gelb, _ => m.f.matt }; let s = if rot == 0 { m.f.akzent } else { f }; m.l.strich(d, x + 1.0, y + kz / 2.0 - 8.5, 17.0, 2.1, s); for (i, z) in v.iter().enumerate() { m.l.text(z, x + 26.0, y + kz * (i as f32 + 0.5), &Stil { farbe: f, ..st_klein() }); } } y += kz * v.len() as f32 };
        if !fehler.is_empty() { zeile(&mut m, zeichen::ACHTUNG, 2, &fehler) } if fest && self.mit_feld && self.stand != Stand::Schluss { zeile(&mut m, zeichen::FEST, 1, &[t("Die Feststelltaste ist eingeschaltet.").to_string()]) }
        for (h, z) in self.hinweise.iter().zip(&hin) { zeile(&mut m, match h.0 { Zeichen::Finger => zeichen::FINGER, Zeichen::Schluessel => zeichen::SCHLUESSEL, Zeichen::Warnung => zeichen::ACHTUNG, Zeichen::Hinweis => zeichen::INFO }, if h.0 == Zeichen::Warnung { 1 } else { 0 }, z) }
        if !det.is_empty() {
            y += 16.0; let ganz = det.iter().map(|d| d.1.len() as f32 * kz + 4.0).sum::<f32>(); let platz = (hoechst - y - 22.0 - 36.0 - INNEN - RAND - 16.0).max(3.0 * kz); let sicht = ganz.min(platz); let h = sicht + 16.0;
            if let Some(m) = &mut m {
                let f = m.f; m.l.rund(Rechteck::neu(x, y, b, h), 8.0, f.feld); m.l.rahmen(Rechteck::neu(x, y, b, h), 8.0, 1.0, f.linie); let oben = y + 8.0;
                let zeigen = |m: &mut Maler| { let mut dy = oben; for (n, v) in &det { m.l.text(n, x + 12.0, dy + kz / 2.0, &Stil { farbe: f.matt, ..st_klein() }.breit(88.0)); for z in v { m.l.text(z, x + 12.0 + 96.0, dy + kz / 2.0, &Stil { farbe: f.tinte, ..st_klein() }); dy += kz } dy += 4.0 } };
                if ganz > sicht + 1.0 { m.rollbar("einzelheiten", Rechteck::neu(x + 2.0, oben, b - 4.0, sicht), ganz, |m, _| zeigen(m)) } else { zeigen(m) }
            } y += h
        }
        y += 22.0; if let Some(m) = &mut m {
            let f = m.f; if !self.details.is_empty() { let bt = m.breite(t("Details"), 13.0, 500).ceil(); m.knopf("details", Rechteck::neu(x - 8.0, y + 3.0, bt + 40.0, 30.0), 7.0); m.l.text(t("Details"), x, y + 18.0, &Stil::neu(13.0, 500, f.matt)); m.l.strich(if self.details_auf { zeichen::HOCH } else { zeichen::AB }, x + bt + 8.0, y + 10.0, 16.0, 2.2, f.matt) }
            let mut k = vec![]; if self.stand == Stand::Schluss { k.push(("ab".to_string(), t("Schliessen").to_string(), true, true)) } else { let an = !prueft && (!self.mit_feld || !self.feld.ist_leer()); k.push(("enter".into(), self.ok.clone(), true, an)); if !self.nein.is_empty() { k.push(("nein".into(), self.nein.clone(), false, !prueft)) } if !self.ab.is_empty() { k.push(("ab".into(), self.ab.clone(), false, true)) } }
            let links = m.knopfreihe(&k, x + b, y); if prueft { m.kreisel(links - 24.0, y + 18.0, 8.0) }
        } y + 36.0 + INNEN - RAND
    }
    /// Grösse der Fläche samt Platz für den Schatten
    pub fn masse(&mut self, m: &mut Mittel, fest: bool, hoechst: f32) -> (f32, f32) { (BREITE + 2.0 * RAND, self.lauf(None, Some(m), fest, hoechst) + 2.0 * RAND) }
    pub fn zeichnen(&mut self, m: &mut Maler, h: f32, fest: bool) { m.schwebekarte(Rechteck::neu(RAND, RAND, BREITE, h - 2.0 * RAND), 16.0); self.lauf(Some(m), None, fest, h + 0.5); }
    pub fn feld(&mut self, id: &str) -> Option<&mut Feld> { if self.stand != Stand::Eingabe || !self.mit_feld { return None } match id { "feld" => Some(&mut self.feld), "wieder" => self.wieder.as_mut(), _ => None } }
}
