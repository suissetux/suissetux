// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Über …“: ein Fenster für alle eigenen Programme. Es zeigt Name, Version, Herkunft, Lizenz und Hinweise. Der Herkunftsvermerk muss nach LIZENZ-ZUSATZ.md sichtbar bleiben.
use crate::{baukasten::Maler, fenster::{Art, Inhalt, Lage}, texte::{t, tf}};
use herkunft::App;
use kern::sprache::aktuell;
use malen::{Farbe, Mittel, Rechteck, Stil};
use std::{path::Path, process::{Command, Stdio}};
const BREITE: f32 = 620.0; const RAND: f32 = 28.0; const INNEN: f32 = BREITE - 2.0 * RAND; const KASTEN: f32 = 300.0; const PLATZ: f32 = 18.0;
const LIZENZTEXT: &str = "/usr/share/common-licenses/GPL-3"; const ROLLE: &str = "text";
pub struct Ueber { app: &'static App, version: String, dritte: Option<String> }
fn sprache() -> &'static str { aktuell().kuerzel() }
/// Paketfassung „1.0.202612310601“ in lesbarer Form: „1.0 (31.12.2026)“
fn lesbar(v: &str) -> String {
    match v.trim().rsplit_once('.') { Some((vorn, z)) if z.len() == 12 && z.bytes().all(|b| b.is_ascii_digit()) => format!("{vorn} ({}.{}.{})", &z[6..8], &z[4..6], &z[..4]), _ => v.trim().to_string() }
}
fn paketfassung(paket: &str) -> String { Command::new("/usr/bin/dpkg-query").args(["-W", "-f", "${Version}", paket]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| lesbar(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default() }
fn oeffnen(was: &str) { if let Err(e) = Command::new("/usr/bin/xdg-open").arg(was).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { eprintln!("suidialog: {was}: {e}") } }
struct Absatz { zeilen: Vec<String>, titel: bool, y: f32 }
impl Ueber {
    fn neu(app: &'static App) -> Self { let d = format!("/usr/share/doc/{}/DRITTE.txt", app.paket); Self { app, version: paketfassung(app.paket), dritte: Path::new(&d).exists().then_some(d) } }
    fn abschnitte(&self) -> Vec<(String, String)> {
        let s = sprache(); let mut v = vec![(t("Herkunft").to_string(), format!("{}\n{}", herkunft::VERMERK, herkunft::URHEBER))]; if let Some(g) = self.app.grundlage(s) { v.push((t("Grundlage").into(), g.into())) }
        v.push((t("Lizenz").into(), t("Freie Software unter der GNU General Public License, Version 3 oder neuer. Sie dürfen sie verwenden, weitergeben, verändern und eigene Fassungen daraus machen. Der Vermerk auf die Originalquelle muss dabei immer erhalten bleiben, und veränderte Fassungen sind als solche zu kennzeichnen.").into()));
        // Beim System selbst stehen die ganzen Hinweise da, denen der Benutzer bei der Installation zugestimmt hat
        if self.app.kennung == "suissetux" { v.extend(herkunft::hinweise(s).iter().map(|a| (a.titel.to_string(), a.text.to_string()))) } else {
            v.push((t("Keine Gewähr").into(), t("SuisseTux ist ein Hobby-Projekt. Sie verwenden es auf eigene Gefahr, ohne jede Gewähr und, soweit es das Gesetz erlaubt, ohne Haftung.").into()));
            v.push((t("Marken").into(), t("Alle Namen und Marken gehören ihren Inhabern. Sie stehen nur da, um Geräte, Programme und Systeme zu bezeichnen. SuisseTux ist mit keinem dieser Unternehmen verbunden.").into())) } v
    }
    fn satz(&self, m: &mut Mittel) -> (Vec<Absatz>, f32) {
        let (fett, normal) = (Stil::neu(14.0, 600, Farbe::hex(0)), Stil::neu(13.5, 400, Farbe::hex(0))); let b = INNEN - 2.0 * PLATZ - 8.0; let mut y = PLATZ - 4.0; let mut v = vec![];
        for (i, (titel, text)) in self.abschnitte().iter().enumerate() { if i > 0 { y += 14.0 } let mut dazu = |s: &str, st: &Stil, titel: bool, h: f32, y: &mut f32| { let zeilen = m.umbruch(s, st, b, 60); let n = zeilen.len() as f32; v.push(Absatz { zeilen, titel, y: *y }); *y += n * h }; dazu(titel, &fett, true, 21.0, &mut y); y += 2.0; for z in text.lines() { dazu(z, &normal, false, 19.5, &mut y); y += 3.0 } }
        (v, y + PLATZ - 6.0)
    }
    fn verweise(&self) -> Vec<(&'static str, &'static str)> { let mut v = vec![("quelle", t("Quelltext")), ("lizenz", t("Lizenztext"))]; if self.dritte.is_some() { v.push(("dritte", t("Fremde Bausteine"))) } v }
}
impl Inhalt for Ueber {
    fn art(&self) -> Art { Art::Fenster { titel: self.app.ueber(sprache()).into(), symbol: self.app.symbol.into(), fest: true, eltern: String::new(), kleinst: (BREITE, 300.0) } }
    /// Das Fenster gehört in der Taskleiste zum Programm, das es geöffnet hat
    fn kennung(&self) -> &str { if self.app.kennung == "suissetux" { "suieinstellungen" } else { self.app.kennung } }
    fn beginn(&mut self, l: &mut Lage) { l.fokus = Some("zu".into()) }
    fn masse(&mut self, m: &mut Mittel, _: &Lage) -> (f32, f32) { let h = self.satz(m).1.min(KASTEN); (BREITE, RAND + 72.0 + 20.0 + h + 16.0 + 30.0 + 18.0 + 36.0 + RAND - 4.0) }
    fn zeichnen(&mut self, m: &mut Maler, b: f32, h: f32, _: &Lage) {
        let f = m.f; let x = RAND; let mut y = RAND; let s = sprache(); m.l.symbol(self.app.symbol, x, y, 72.0); let tx = x + 92.0; let tb = INNEN - 92.0;
        m.l.text(self.app.name(s), tx, y + 15.0, &Stil::neu(22.0, 600, f.tinte).breit(tb)); m.l.text(self.app.zweck(s), tx, y + 40.0, &Stil::neu(14.5, 400, f.tinte).breit(tb)); if !self.version.is_empty() { m.l.text(&tf("Version {}", &self.version), tx, y + 61.0, &Stil::neu(13.0, 400, f.matt).breit(tb)); } y += 92.0;
        let (absaetze, ganz) = self.satz(m.l.mittel); let kh = ganz.min(KASTEN); let r = Rechteck::neu(x, y, INNEN, kh); m.l.rund(r, 10.0, f.feld); m.l.rahmen(r, 10.0, 1.0, f.linie); let ir = Rechteck::neu(r.x + 2.0, r.y + 2.0, r.b - 4.0, r.h - 4.0);
        m.rollbar(ROLLE, ir, ganz - 4.0, |m, (von, bis)| for a in &absaetze { let (zh, st) = if a.titel { (21.0, Stil::neu(14.0, 600, f.tinte)) } else { (19.5, Stil::neu(13.5, 400, f.tinte.misch(f.matt, 0.35))) }; for (i, z) in a.zeilen.iter().enumerate() { let zy = a.y + i as f32 * zh; if zy + zh < von || zy > bis { continue } m.l.text(z, ir.x + PLATZ, ir.y + zy + zh / 2.0, &st); } });
        y += kh + 16.0; let mut lx = x - 8.0; for (id, w) in self.verweise() { let wb = m.breite(w, 13.5, 500).ceil(); let r = Rechteck::neu(lx, y, wb + 16.0, 30.0); m.knopf(id, r, 7.0); m.l.text(w, r.x + 8.0, y + 15.0, &Stil::neu(13.5, 500, f.akzent)); lx += wb + 22.0 }
        m.knopfreihe(&[("zu".into(), t("Schliessen").into(), true, true)], b - RAND, h - RAND + 4.0 - 36.0);
    }
    fn druck(&mut self, id: &str, l: &mut Lage) { match id { "quelle" => oeffnen(herkunft::QUELLE), "lizenz" => oeffnen(LIZENZTEXT), "dritte" => if let Some(d) = &self.dritte { oeffnen(d) }, "zu" | "enter" => l.ende = true, _ => {} } }
    fn schliessen(&mut self, l: &mut Lage) { l.ende = true }
}
pub fn zeigen(kennung: &str) -> i32 {
    let Some(app) = herkunft::finden(kennung) else { eprintln!("suidialog: „{kennung}“ ist kein Programm von SuisseTux"); return 2 };
    // Ohne Bildschirm steht das Wichtigste im Terminal
    if !crate::kann_zeigen() { crate::ausgeben(&format!("{}\n{}\n{}, {}\n", app.name(sprache()), herkunft::VERMERK, herkunft::URHEBER, herkunft::LIZENZ)); return 0 }
    match crate::fenster::laufen(Box::new(Ueber::neu(app)), None) { Ok(_) => 0, Err(e) => { eprintln!("suidialog: {e}"); 1 } }
}
#[cfg(test)]
pub mod tests { use super::*;
    pub fn beispiel(k: &str) -> Ueber { Ueber { app: herkunft::finden(k).unwrap(), version: lesbar("1.0.202612310601"), dritte: Some("/x".into()) } }
    #[test] fn fassung() { assert_eq!(lesbar("1.0.202612310601\n"), "1.0 (31.12.2026)"); assert_eq!(lesbar("2.1"), "2.1"); assert_eq!(lesbar(""), "") }
    #[test] fn ueberall_vermerk_und_lizenz() {
        let mut m = Mittel::neu(); for a in herkunft::APPS { let u = beispiel(a.kennung); let v = u.abschnitte(); assert!(v[0].1.contains(herkunft::VERMERK), "{}", a.kennung); assert!(v.iter().any(|x| x.1.contains("GNU General Public License"))); assert_eq!(v.len() > 9, a.kennung == "suissetux"); let (s, h) = u.satz(&mut m); assert!(h > 200.0 && s.iter().all(|a| !a.zeilen.is_empty()), "{}", a.kennung) }
    }
    /// Die Verweise und der Knopf haben in jeder Sprache Platz
    #[test] fn verweise_passen() { let mut m = Mittel::neu(); for s in 0..4 { let b: f32 = ["Quelltext", "Lizenztext", "Fremde Bausteine"].iter().map(|w| { let z = crate::texte::TEXTE.iter().find(|z| z[0] == *w).unwrap(); m.textbreite(z[s], &Stil::neu(13.5, 500, Farbe::hex(0))).ceil() + 22.0 }).sum(); assert!(b < INNEN, "{s}: {b}") } }
}
