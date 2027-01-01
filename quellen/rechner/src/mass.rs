// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Masse und Umschaltpunkte des Rechners von Windows 11, abgelesen in seinem offenen Quelltext (github.com/microsoft/calculator, Ordner
//! `src/Calculator/Views`: Calculator, UnitConverter, GraphingCalculator, DateCalculator, Calculator…Operators, HistoryList; `App.xaml`).
//! Dort zählt die Titelleiste (32) zur Fensterhöhe, hier zeichnet sie KWin; deshalb rechnet alles mit der Höhe darunter plus 32.
use crate::konfig::Seite;
use iced::Size;
const TITEL: f32 = 32.0;
/// Zeile mit Menüknopf und Name der Seite
pub const KOPF: f32 = 48.0;
/// Kleinstes Fenster: 320 × 500 mit Titelleiste
pub const KLEINST: Size = Size::new(320.0, 500.0 - TITEL);
/// Ab hier stehen Verlauf und Speicher fest daneben
pub const BREIT: f32 = 560.0;
/// Ab hier hat die Grafik zwei Spalten, darunter schaltet ein Knopf zwischen Bild und Funktionen um
pub const GRAFIK_BREIT: f32 = 800.0;
/// Ab hier steht das Datum links in einer festen Spalte
pub const DATUM_BREIT: f32 = 480.0; pub const DATUM_SPALTE: f32 = 456.0;
/// Kopf der kleinen Ansicht; bei Windows sitzt der Knopf dafür in der Titelleiste
pub const MINI_KOPF: f32 = 38.0;
/// Kleine Ansicht beim ersten Mal (320 × 394 mit Titelleiste) und kleinste, die noch bedienbar ist
pub const MINI: Size = Size::new(320.0, 394.0 - TITEL + MINI_KOPF); pub const MINI_KLEINST: Size = Size::new(200.0, 200.0 + MINI_KOPF);
/// Breite einer Taste der Speicherzeile höchstens; in breiten Fenstern bleiben sie links stehen
pub const WORT_BREIT: f32 = 80.0;

/// Seitenteil: drei Siebtel des Fensters, höchstens 320
pub fn spalte(breite: f32) -> f32 { (breite * 240.0 / 560.0).min(320.0) }
/// Rechte Spalte der Grafik: ein Drittel, zwischen 300 und 420
pub fn grafikspalte(breite: f32) -> f32 { (breite / 3.0).clamp(300.0, 420.0) }
/// Umrechner: so breit wie hoch oder breiter, dann stehen die Tasten rechts
pub fn quer(g: Size) -> bool { g.width >= g.height }

/// Schriftgrösse der Tasten, in Stufen nach der Fläche des Tastenfelds
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stufe { Winzig, Klein, Mittel, Gross }
impl Stufe {
    /// Ziffern. Die kleine Stufe ist die aus dem Entwurf 07, die anderen wie bei Windows
    pub fn ziffer(self) -> f32 { [12.0, 19.0, 24.0, 38.0][self as usize] }
    pub fn funktion(self) -> f32 { [12.0, 16.0, 20.0, 34.0][self as usize] }
    pub fn zeichen(self) -> f32 { [17.0, 24.0, 30.0, 50.0][self as usize] }
    pub fn bild(self) -> f32 { [15.0, 21.0, 26.0, 42.0][self as usize] }
    pub fn wort(self) -> f32 { [12.0, 13.5, 16.0, 20.0][self as usize] }
}
fn stufe(feld: Size, mittel: (f32, f32), gross: (f32, f32)) -> Stufe { let da = |(b, h): (f32, f32)| feld.width >= b && feld.height >= h; if da(gross) { Stufe::Gross } else if da(mittel) { Stufe::Mittel } else { Stufe::Klein } }

/// Verteilt `platz` nach Anteilen. Wer dabei unter seine kleinste Höhe käme, bekommt diese; den Rest teilen sich die anderen.
pub fn zeilen<const N: usize>(platz: f32, v: [(f32, f32); N]) -> [f32; N] {
    let mut fest = [false; N]; loop {
        let rest = platz - (0..N).filter(|i| fest[*i]).map(|i| v[i].1).sum::<f32>(); let summe: f32 = (0..N).filter(|i| !fest[*i]).map(|i| v[i].0).sum(); let je = if summe > 0.0 { (rest / summe).max(0.0) } else { 0.0 };
        let mut neu = false; for i in 0..N { if !fest[i] && v[i].0 * je < v[i].1 { fest[i] = true; neu = true } } if !neu { return std::array::from_fn(|i| if fest[i] { v[i].1 } else { v[i].0 * je }) }
    }
}

/// Zeilen der Seiten Standard, Wissenschaftlich, Programmierer
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rechner { pub formel: f32, pub anzeige: f32, /** Winkel und Karten oder HEX bis BIN */ pub extra: f32, pub speicher: f32, pub tasten: f32, /** grösste Schrift der Anzeige */ pub schrift: f32, pub stufe: Stufe, /** Reihe mit 1/x, x² und √x, dazu % */ pub funktionen: bool }
/// `g`: Platz der Seite ohne Seitenteil
pub fn rechner(seite: Seite, g: Size, mini: bool) -> Rechner {
    if mini {
        let platz = (g.height - MINI_KOPF).max(0.0); let fenster = platz + TITEL; let hoch = fenster >= 260.0; let [anzeige, tasten] = zeilen(platz, [(72.0, if hoch { 54.0 } else { 20.0 }), (308.0, 0.0)]);
        return Rechner { formel: 0.0, anzeige, extra: 0.0, speicher: 0.0, tasten, schrift: if hoch { 40.0 } else { 18.0 }, stufe: if hoch { Stufe::Klein } else { Stufe::Winzig }, funktionen: fenster >= 394.0 };
    }
    // Ab welcher Höhe die mittlere Schrift gilt, hängt von der Seite ab; Standard hat sie immer
    let fenster = g.height + TITEL; let mitte = match seite { Seite::Programmierer => 640.0, Seite::Wissenschaftlich => 544.0, _ => 0.0 }; let (schrift, stern, mindest) = if fenster >= 800.0 { (80.0, 72.0, 108.0) } else if fenster >= mitte { (52.0, 72.0, 72.0) } else { (30.0, 42.0, 42.0) };
    let (e, em, t) = match seite { Seite::Wissenschaftlich => (32.0, 32.0, 276.0), Seite::Programmierer => (96.0, 96.0, 268.0), _ => (0.0, 0.0, 308.0) }; let [formel, anzeige, extra, speicher, tasten] = zeilen(g.height - KOPF, [(20.0, 0.0), (stern, mindest), (e, em), (32.0, 0.0), (t, 0.0)]);
    let feld = Size::new(g.width - 6.0, tasten - 3.0); let stufe = match seite { Seite::Wissenschaftlich => stufe(feld, (527.0, 523.0), (878.0, 851.0)), Seite::Programmierer => stufe(feld, (630.0, 437.0), (1053.0, 729.0)), _ => stufe(feld, (468.0, 500.0), (780.0, 814.0)) };
    Rechner { formel, anzeige, extra, speicher, tasten, schrift, stufe, funktionen: true }
}

/// Zeilen der Umrechner; quer stehen die Tasten rechts neben den Werten und sind so hoch wie alle zusammen
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Umrechner { pub quer: bool, pub wert: f32, pub einheit: f32, pub unten: f32, pub tasten: f32, pub schrift: f32, pub ziffer: f32, pub funktion: f32 }
/// `unten`: Höhe der Zeile „Ungefähr gleich“ oder der Angaben zum Kurs
pub fn umrechner(g: Size, unten: f32) -> Umrechner {
    let platz = g.height - KOPF; let (schrift, ziffer, funktion) = if g.width >= 1280.0 && g.height + TITEL >= 768.0 { (52.0, 46.0, 24.0) } else if g.width >= 640.0 { (52.0, 28.0, 20.0) } else { (46.0, 19.0, 16.0) };
    if quer(g) { let [w, e, _, _, u] = zeilen(platz, [(4.0, 0.0), (2.0, 32.0), (4.0, 0.0), (2.0, 32.0), (2.0, unten)]); return Umrechner { quer: true, wert: w, einheit: e, unten: u, tasten: platz, schrift, ziffer, funktion } }
    let [w, e, _, _, t] = zeilen(platz - unten, [(56.0, 56.0), (32.0, 32.0), (56.0, 56.0), (32.0, 32.0), (272.0, 0.0)]); Umrechner { quer: false, wert: w, einheit: e, unten, tasten: t, schrift, ziffer, funktion }
}

#[cfg(test)]
mod tests { use super::*;
    fn summe(r: &Rechner) -> f32 { r.formel + r.anzeige + r.extra + r.speicher + r.tasten }
    #[test] fn anteile() { assert_eq!(zeilen(100.0, [(1.0, 0.0), (3.0, 0.0)]), [25.0, 75.0]); assert_eq!(zeilen(100.0, [(1.0, 40.0), (3.0, 0.0), (1.0, 0.0)]), [40.0, 45.0, 15.0]); assert_eq!(zeilen(10.0, [(1.0, 40.0), (3.0, 0.0)]), [40.0, 0.0]); assert_eq!(zeilen(100.0, [(0.0, 0.0), (1.0, 60.0), (1.0, 50.0)]), [0.0, 60.0, 50.0]); }
    #[test] fn seitenteil() { assert_eq!([spalte(560.0), spalte(700.0), spalte(747.0), spalte(5120.0)], [240.0, 300.0, 320.0, 320.0]); assert_eq!([grafikspalte(800.0), grafikspalte(1100.0), grafikspalte(1500.0)], [300.0, 1100.0 / 3.0, 420.0]); assert!(quer(Size::new(500.0, 500.0)) && !quer(Size::new(499.0, 500.0))); }
    #[test] fn schrift_der_anzeige() {
        let s = |x, h: f32| rechner(x, Size::new(400.0, h - TITEL), false).schrift; let mut soll = vec![(Seite::Standard, 500.0, 52.0), (Seite::Standard, 799.0, 52.0), (Seite::Standard, 800.0, 80.0)]; soll.extend([(Seite::Wissenschaftlich, 543.0, 30.0), (Seite::Wissenschaftlich, 544.0, 52.0), (Seite::Programmierer, 639.0, 30.0), (Seite::Programmierer, 640.0, 52.0), (Seite::Programmierer, 800.0, 80.0)]); for (x, h, soll) in soll { assert_eq!(s(x, h), soll, "{x:?} {h}") }
    }
    #[test] fn schrift_der_tasten() {
        let s = |x, b, h| rechner(x, Size::new(b, h), false).stufe; assert_eq!([s(Seite::Standard, 472.0, 710.0), s(Seite::Standard, 474.0, 760.0), s(Seite::Standard, 473.0, 760.0), s(Seite::Standard, 2240.0, 1000.0), s(Seite::Standard, 3000.0, 1392.0)], [Stufe::Klein, Stufe::Mittel, Stufe::Klein, Stufe::Mittel, Stufe::Gross]);
        assert_eq!([s(Seite::Wissenschaftlich, 2240.0, 1000.0), s(Seite::Wissenschaftlich, 500.0, 1000.0), s(Seite::Programmierer, 700.0, 900.0), s(Seite::Programmierer, 3000.0, 1392.0)], [Stufe::Mittel, Stufe::Klein, Stufe::Mittel, Stufe::Gross]);
    }
    #[test] fn mini() { let m = |h: f32| rechner(Seite::Standard, Size::new(320.0, h - TITEL + MINI_KOPF), true); assert!(m(394.0).funktionen && !m(393.0).funktionen); assert_eq!([m(394.0).stufe, m(260.0).stufe, m(259.0).stufe], [Stufe::Klein, Stufe::Klein, Stufe::Winzig]); assert_eq!([m(260.0).schrift, m(259.0).schrift], [40.0, 18.0]); }
    /// Alles zusammen füllt das Fenster immer genau, und die Tasten bleiben brauchbar
    #[test] fn passt_immer() {
        for h in (468..2200).step_by(7) { for x in [Seite::Standard, Seite::Wissenschaftlich, Seite::Programmierer] { let g = Size::new(320.0, h as f32); let r = rechner(x, g, false); assert!((summe(&r) + KOPF - g.height).abs() < 0.01, "{x:?} {h}: {r:?}"); assert!(r.formel >= 16.0 && r.speicher >= 25.0 && r.tasten / 7.0 >= 32.0, "{x:?} {h}: {r:?}") }
            for b in [320.0, 700.0, 3000.0] { let u = umrechner(Size::new(b, h as f32), 48.0); let hoch = 2.0 * (u.wert + u.einheit) + u.unten + if u.quer { 0.0 } else { u.tasten }; assert!((hoch + KOPF - h as f32).abs() < 0.01 && u.tasten >= 190.0, "{b} {h}: {u:?}") } }
    }
}
