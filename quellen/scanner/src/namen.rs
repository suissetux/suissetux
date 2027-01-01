// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Platzhalter und Nummern in Dateinamen (NameManager, Numbering, SaveParams aus NAPS2)
use chrono::{DateTime, Local}; use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};
pub const DATUM: [(&str, &str); 7] = [("$(YYYY)", "%Y"), ("$(YY)", "%y"), ("$(MM)", "%m"), ("$(DD)", "%d"), ("$(hh)", "%H"), ("$(mm)", "%M"), ("$(ss)", "%S")];
pub const ZAHLEN: [&str; 4] = ["$(nnnn)", "$(nnn)", "$(nn)", "$(n)"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Zaehlung { Keine, Platzhalter, BeiKonflikt, ImmerAusserDatum, Immer }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Modus { /** fragen, wenn es die Datei gibt */ #[default] Fragen, /** nie überschreiben, weiterzählen */ Nie, /** immer überschreiben */ Immer, /** im Dialog schon bestätigt */ Bestaetigt }
/// Wie gespeichert wird: eine einzelne Datei oder Teil einer Reihe
#[derive(Clone, Copy, Debug)] pub struct Lauf { pub modus: Modus, pub zahl: Option<usize>, pub index: Option<usize>, pub offen: bool, pub zeit: DateTime<Local> }
impl Lauf {
    pub fn neu(modus: Modus) -> Self { Self { modus, zahl: None, index: None, offen: false, zeit: Local::now() } }
    fn zaehlung(&self) -> Zaehlung { if self.zahl.is_some_and(|z| z > 1) { Zaehlung::Immer } else if self.offen { Zaehlung::ImmerAusserDatum } else if self.modus == Modus::Nie { Zaehlung::BeiKonflikt } else { Zaehlung::Platzhalter } }
}
/// Vergebene Namen, damit gleichzeitige Vorgänge sich nicht in die Quere kommen
#[derive(Default)] pub struct Namen(Mutex<HashMap<PathBuf, usize>>);
pub struct Vergabe<'a> { namen: &'a Namen, pub pfad: PathBuf }
impl Drop for Vergabe<'_> { fn drop(&mut self) { let mut v = self.namen.0.lock().unwrap(); if let Some(n) = v.get_mut(&self.pfad) { *n -= 1; if *n == 0 { v.remove(&self.pfad); } } } }

/// `~` und `$NAME`/`${NAME}` ersetzen; Platzhalter `$(…)` bleiben stehen
pub fn umgebung(t: &str) -> String {
    let mut o = String::new(); let mut r = t; if let Some(x) = t.strip_prefix("~/") { o = format!("{}/", kern::heim_ordner().display()); r = x }
    while let Some(i) = r.find('$') { o.push_str(&r[..i]); let n = &r[i + 1..]; let (name, rest) = if let Some(k) = n.strip_prefix('{') { match k.split_once('}') { Some((a, b)) => (a, b), None => ("", n) } } else { let e = n.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(n.len()); (&n[..e], &n[e..]) }; match std::env::var(name).ok().filter(|_| !name.is_empty()) { Some(v) => { o.push_str(&v); r = rest } None => { o.push('$'); r = n } } } o + r
}
pub fn hat_datum(t: &str) -> bool { DATUM.iter().any(|(p, _)| t.contains(p)) }
fn datum(t: &str, z: DateTime<Local>) -> String { let mut t = t.to_owned(); for (p, f) in DATUM { if t.contains(p) { t = t.replace(p, &z.format(f).to_string()) } } t }
/// Erste Fundstelle `$(n…)`: Anfang, Länge
fn zahl(t: &str) -> Option<(usize, usize)> { let mut ab = 0; while let Some(i) = t[ab..].find("$(") { let i = ab + i; let r = &t[i + 2..]; let n = r.bytes().take_while(|b| *b == b'n').count(); if n > 0 && r[n..].starts_with(')') { return Some((i, n + 3)) } ab = i + 2 } None }
fn mit_zahl(t: &str, zahl_der: Option<usize>, n: usize) -> String {
    if let Some((i, l)) = zahl(t) { let mut rest = t[i + l..].to_owned(); while let Some((i, l)) = zahl(&rest) { rest.replace_range(i..i + l, "") } return format!("{}{n:0w$}{rest}", &t[..i], w = l - 3) }
    let e = Path::new(t).extension().map_or(0, |e| e.len() + 1); let w = zahl_der.filter(|z| *z > 0).map_or(1, |z| z.ilog10() as usize + 1); format!("{}.{n:0w$}{}", &t[..t.len() - e], &t[t.len() - e..])
}
/// Für Angaben, die keine Dateinamen sind (PDF-Titel, Anhangname)
pub fn text(t: &str, l: &Lauf) -> String { let t = datum(t, l.zeit); if zahl(&t).is_some() || l.zaehlung() == Zaehlung::Immer { mit_zahl(&t, l.zahl, l.index.unwrap_or(0) + 1) } else { t } }
impl Namen {
    fn finden(&self, muster: &str, l: &Lauf, vergeben: bool) -> PathBuf {
        let roh = umgebung(muster); let mut z = l.zaehlung(); if z == Zaehlung::ImmerAusserDatum { z = if hat_datum(&roh) { Zaehlung::BeiKonflikt } else { Zaehlung::Immer } } let t = datum(&roh, l.zeit); let mut v = self.0.lock().unwrap(); let voll = |t: &str| std::path::absolute(t).unwrap_or_else(|_| t.into()); let platz = zahl(&t).is_some(); let zahl_der = if l.offen { None } else { l.zahl };
        let belegt = |p: &Path, v: &HashMap<PathBuf, usize>| v.contains_key(p) || l.modus != Modus::Immer && p.is_file(); let p = if !platz && z != Zaehlung::Immer && (z != Zaehlung::BeiKonflikt || !belegt(&voll(&t), &v)) { voll(&t) } else { let mut n = l.index.unwrap_or(0); loop { n += 1; let p = voll(&mit_zahl(&t, zahl_der, n)); if !belegt(&p, &v) { break p } } }; if vergeben { *v.entry(p.clone()).or_default() += 1 } p
    }
    pub fn pfad(&self, muster: &str, l: &Lauf) -> PathBuf { self.finden(muster, l, false) }
    pub fn vergeben(&self, muster: &str, l: &Lauf) -> Vergabe<'_> { Vergabe { pfad: self.finden(muster, l, true), namen: self } }
}
#[cfg(test)]
mod tests {
    use super::*; use chrono::TimeZone;
    #[test] fn namen() {
        let o = crate::ablage::Zwischen::neu("test").unwrap(); let d = o.pfad().display().to_string(); let zeit = Local.with_ymd_and_hms(2026, 3, 4, 5, 6, 7).unwrap(); let n = Namen::default(); let l = |modus| Lauf { zeit, ..Lauf::neu(modus) }; let p = |m: &str, l: &Lauf| n.pfad(&format!("{d}/{m}"), l).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(p("$(YYYY)-$(MM)-$(DD) $(hh)_$(mm)_$(ss) $(YY).pdf", &l(Modus::Fragen)), "2026-03-04 05_06_07 26.pdf"); assert_eq!(p("a$(nnn)b$(n).pdf", &l(Modus::Fragen)), "a001b.pdf"); std::fs::write(format!("{d}/a001b.pdf"), "").unwrap(); assert_eq!(p("a$(nnn)b.pdf", &l(Modus::Fragen)), "a002b.pdf"); assert_eq!(p("a$(nnn)b.pdf", &l(Modus::Immer)), "a001b.pdf");
        std::fs::write(format!("{d}/x.pdf"), "").unwrap(); assert_eq!(p("x.pdf", &l(Modus::Fragen)), "x.pdf"); assert_eq!(p("x.pdf", &l(Modus::Nie)), "x.1.pdf"); assert_eq!(p("y.pdf", &l(Modus::Nie)), "y.pdf"); assert_eq!(p("y.jpg", &Lauf { zahl: Some(12), index: Some(4), ..l(Modus::Fragen) }), "y.05.jpg");
        assert_eq!(p("y.jpg", &Lauf { offen: true, ..l(Modus::Nie) }), "y.1.jpg"); assert_eq!(p("$(YYYY).jpg", &Lauf { offen: true, ..l(Modus::Nie) }), "2026.jpg"); let a = n.vergeben(&format!("{d}/y$(n).pdf"), &l(Modus::Fragen)); assert!(a.pfad.ends_with("y1.pdf")); assert_eq!(p("y$(n).pdf", &l(Modus::Immer)), "y2.pdf"); drop(a); assert_eq!(p("y$(n).pdf", &l(Modus::Immer)), "y1.pdf");
        assert_eq!(text("Scan $(YYYY) Nr. $(nn)", &l(Modus::Fragen)), "Scan 2026 Nr. 01"); assert_eq!(text("Scan.pdf", &l(Modus::Fragen)), "Scan.pdf"); assert_eq!(umgebung("${NIE_DA}$(n)$"), "${NIE_DA}$(n)$"); assert!(!umgebung("~/x$HOME").contains(['~', '$']));
    }
}
