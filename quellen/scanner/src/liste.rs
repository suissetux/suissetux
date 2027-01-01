// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Seitenliste mit Auswahl, Umordnen und Rückgängig (UiImageList, ListMutation, UndoStack aus NAPS2)
use crate::{speicher::Seite, umwandlung::{hinzu, Schritt}}; use std::collections::{BTreeSet, HashMap, VecDeque};
const RUECK: usize = 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Ordnen { Hoch, Runter, /** vor diese Stelle */ Nach(usize), Beidseitig { umkehren: bool }, Verschraenken, Entschraenken, AndersVerschraenken, AndersEntschraenken, AlleUmkehren, AuswahlUmkehren }
impl Ordnen { fn ohne_auswahl(self) -> bool { matches!(self, Self::Beidseitig { .. } | Self::Verschraenken | Self::Entschraenken | Self::AndersVerschraenken | Self::AndersEntschraenken) } }
/// Umordnen auf beliebigen Listen; `w` sagt, was gewählt ist
pub fn ordnen<T: Clone>(l: &mut Vec<T>, w: &dyn Fn(&T) -> bool, o: Ordnen) {
    let n = l.len(); let halb = n.div_ceil(2); let paaren = |l: &[T], hinten: bool| { let mut v = Vec::with_capacity(n); let (a, b) = l.split_at(halb); for i in 0..halb { v.push(a[i].clone()); if i < b.len() { v.push(if hinten { b[b.len() - 1 - i].clone() } else { b[i].clone() }) } } v }; let teilen = |l: &[T], hinten: bool| { let mut v: Vec<T> = l.iter().step_by(2).cloned().collect(); let mut z: Vec<T> = l.iter().skip(1).step_by(2).cloned().collect(); if hinten { z.reverse() } v.extend(z); v };
    match o {
        Ordnen::Hoch => { let mut grenze = 0; for i in 0..n { if w(&l[i]) { if i != grenze { l.swap(i - 1, i) } grenze = if i != grenze { i } else { i + 1 } } } } Ordnen::Runter => { let mut grenze = n; for i in (0..n).rev() { if w(&l[i]) { if i + 1 != grenze { l.swap(i, i + 1); grenze = i + 1 } else { grenze = i } } } }
        Ordnen::Nach(z) => { let z = z.min(n); let vor: Vec<T> = l[..z].iter().filter(|x| !w(x)).cloned().collect(); let nach: Vec<T> = l[z..].iter().filter(|x| !w(x)).cloned().collect(); let mitte: Vec<T> = l.iter().filter(|x| w(x)).cloned().collect(); *l = vor.into_iter().chain(mitte).chain(nach).collect() }
        Ordnen::Beidseitig { umkehren } => *l = paaren(l, umkehren), Ordnen::Verschraenken => *l = paaren(l, false), Ordnen::AndersVerschraenken => *l = paaren(l, true), Ordnen::Entschraenken => *l = teilen(l, false), Ordnen::AndersEntschraenken => *l = teilen(l, true), Ordnen::AlleUmkehren => l.reverse(),
        Ordnen::AuswahlUmkehren => { let i: Vec<usize> = (0..n).filter(|i| w(&l[*i])).collect(); for k in 0..i.len() / 2 { l.swap(i[k], i[i.len() - 1 - k]) } }
    }
}
#[derive(Clone)] struct Aenderung { ordnung: Option<(Vec<u64>, Vec<u64>)>, werte: Vec<(Seite, Seite)>, /** beim Teilen eingefügte Seite und die dahinter */ neu: Option<(Seite, u64)> }
type Stand = Vec<Seite>;
#[derive(Default)] pub struct Liste { pub seiten: Vec<Seite>, pub wahl: BTreeSet<u64>, rueck: VecDeque<Aenderung>, vor: Vec<Aenderung>, gespeichert: Stand, einzeln: HashMap<u64, Seite> }
fn gleich(a: &[Seite], b: &[Seite]) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.gleich(b)) }
impl Liste {
    pub fn gewaehlt(&self) -> Vec<Seite> { self.seiten.iter().filter(|s| self.wahl.contains(&s.nr)).cloned().collect() }
    pub fn stelle(&self, nr: u64) -> Option<usize> { self.seiten.iter().position(|s| s.nr == nr) }
    fn merken(&mut self, a: Aenderung) { if a.ordnung.is_none() && a.werte.is_empty() && a.neu.is_none() { return } self.vor.clear(); self.rueck.push_back(a); while self.rueck.len() > RUECK { self.rueck.pop_front(); } }
    fn mit(&mut self, f: impl FnOnce(&mut Self)) { let vorher = self.seiten.clone(); f(self); let o: (Vec<u64>, Vec<u64>) = (vorher.iter().map(|s| s.nr).collect(), self.seiten.iter().map(|s| s.nr).collect()); let gleiche = { let (mut a, mut b) = o.clone(); a.sort(); b.sort(); a == b }; let alt: HashMap<u64, &Seite> = vorher.iter().map(|s| (s.nr, s)).collect(); let werte = self.seiten.iter().filter_map(|s| { let a = *alt.get(&s.nr)?; (!a.gleich(s) || a.guete != s.guete).then(|| (a.clone(), s.clone())) }).collect(); self.merken(Aenderung { ordnung: (gleiche && o.0 != o.1).then_some(o), werte, neu: None }) }
    pub fn ordnen(&mut self, o: Ordnen) { self.mit(|s| { let w = s.wahl.clone(); ordnen(&mut s.seiten, &|x| w.contains(&x.nr), o); if o.ohne_auswahl() { s.wahl.clear() } }) }
    /// Bearbeitungsschritte an die gewählten Seiten hängen
    pub fn schritte(&mut self, ziel: &BTreeSet<u64>, neu: &[Schritt]) { self.mit(|s| for x in s.seiten.iter_mut().filter(|x| ziel.contains(&x.nr)) { for n in neu { hinzu(&mut x.schritte, n.clone()) } }) }
    /// Je Seite eigene Schritte (Geraderichten, Komprimieren)
    pub fn schritte_je(&mut self, neu: HashMap<u64, (Vec<Schritt>, Option<u8>)>) { self.mit(|s| for x in &mut s.seiten { if let Some((n, g)) = neu.get(&x.nr) { for n in n { hinzu(&mut x.schritte, n.clone()) } if let Some(g) = g { x.guete = *g; x.verlustfrei = false } } }) }
    pub fn zuruecksetzen(&mut self) { self.mit(|s| { let w = s.wahl.clone(); for x in s.seiten.iter_mut().filter(|x| w.contains(&x.nr)) { x.schritte.clear() } }) }
    pub fn loeschen(&mut self, ziel: &BTreeSet<u64>) { self.seiten.retain(|s| !ziel.contains(&s.nr)); self.wahl.retain(|n| !ziel.contains(n)); self.leer_gleich_gespeichert() }
    pub fn alles_loeschen(&mut self) { self.seiten.clear(); self.wahl.clear(); self.leer_gleich_gespeichert() }
    fn leer_gleich_gespeichert(&mut self) { if self.seiten.is_empty() { self.gespeichert.clear(); self.rueck.clear(); self.vor.clear() } }
    pub fn anhaengen(&mut self, s: Seite) { self.seiten.push(s) }
    /// Nach einer bestimmten Seite einfügen, sonst ans Ende; so bleiben mehrere Scans gleichzeitig beisammen
    pub fn einfuegen_nach(&mut self, s: Seite, nach: Option<u64>) { let i = nach.and_then(|n| self.stelle(n)).map_or(self.seiten.len(), |i| i + 1); self.seiten.insert(i, s) }
    /// Seite durch zwei Teile ersetzen: der erste kommt davor, das Original wird der zweite
    pub fn teilen(&mut self, nr: u64, erster: Vec<Schritt>, zweiter: Vec<Schritt>) { let Some(i) = self.stelle(nr) else { return }; let alt = self.seiten[i].clone(); let mut a = alt.kopie(); for s in erster { hinzu(&mut a.schritte, s) } for s in zweiter { hinzu(&mut self.seiten[i].schritte, s) } let neu = self.seiten[i].clone(); self.seiten.insert(i, a.clone()); if self.wahl.contains(&nr) { self.wahl.insert(a.nr); } self.merken(Aenderung { ordnung: None, werte: vec![(alt, neu)], neu: Some((a, nr)) }) }
    /// Zwei Seiten durch eine ersetzen
    pub fn zusammen(&mut self, a: u64, b: u64, neu: Seite) { let Some(i) = self.stelle(a).into_iter().chain(self.stelle(b)).min() else { return }; let nr = neu.nr; self.seiten.insert(i, neu); self.loeschen(&BTreeSet::from([a, b])); self.wahl = BTreeSet::from([nr]) }
    /// Inhalt austauschen (nach dem Bearbeiten in einem anderen Programm); das leert wie im Original Rückgängig
    pub fn ersetzen(&mut self, nr: u64, neu: Seite) { if let Some(i) = self.stelle(nr) { self.seiten[i] = Seite { nr, ..neu }; self.rueck.clear(); self.vor.clear() } }
    pub fn kann(&self) -> (bool, bool) { (!self.rueck.is_empty(), !self.vor.is_empty()) }
    fn wieder(&mut self, a: &Aenderung, zurueck: bool) {
        if zurueck { if let Some((s, _)) = &a.neu { self.seiten.retain(|x| x.nr != s.nr); self.wahl.remove(&s.nr); } } for (alt, neu) in &a.werte { if let Some(i) = self.stelle(alt.nr) { self.seiten[i] = if zurueck { alt.clone() } else { neu.clone() } } } if !zurueck { if let Some((s, vor)) = &a.neu { if let Some(i) = self.stelle(*vor) { self.seiten.insert(i, s.clone()) } } }
        // Seiten, die es damals gab, in die alte Reihenfolge bringen; seither dazugekommene bleiben an ihrem Platz
        if let Some((alt, neu)) = &a.ordnung { let z = if zurueck { alt } else { neu }; let da: Vec<usize> = (0..self.seiten.len()).filter(|i| z.contains(&self.seiten[*i].nr)).collect(); let mut nach: HashMap<u64, Seite> = da.iter().map(|i| (self.seiten[*i].nr, self.seiten[*i].clone())).collect(); let folge: Vec<Seite> = z.iter().filter_map(|n| nach.remove(n)).collect(); for (i, s) in da.into_iter().zip(folge) { self.seiten[i] = s } }
    }
    pub fn rueckgaengig(&mut self) { if let Some(a) = self.rueck.pop_back() { self.wieder(&a, true); self.vor.push(a) } }
    pub fn wiederholen(&mut self) { if let Some(a) = self.vor.pop() { self.wieder(&a, false); self.rueck.push_back(a) } }
    /// `stand`: Liste zu Beginn des Speicherns, `davon`: was gespeichert wurde
    pub fn als_gespeichert(&mut self, stand: Vec<Seite>, davon: &[Seite]) { self.gespeichert = stand; for s in davon { self.einzeln.insert(s.nr, s.clone()); } let da: BTreeSet<u64> = self.seiten.iter().map(|s| s.nr).collect(); self.einzeln.retain(|n, _| da.contains(n)); }
    pub fn ungespeichert(&self) -> bool { !gleich(&self.gespeichert, &self.seiten) || self.seiten.iter().any(|s| !self.einzeln.get(&s.nr).is_some_and(|g| g.gleich(s))) }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::{bild::Bild, speicher::{Sitzung, tests::SPERRE_}};
    fn lauf(n: usize, w: &[usize], o: Ordnen) -> Vec<usize> { let mut l: Vec<usize> = (1..=n).collect(); let w = w.to_vec(); ordnen(&mut l, &|x| w.contains(x), o); l }
    #[test] fn umordnen() {
        assert_eq!(lauf(5, &[1, 2, 4], Ordnen::Hoch), [1, 2, 4, 3, 5]); assert_eq!(lauf(5, &[2, 4, 5], Ordnen::Runter), [1, 3, 2, 4, 5]); assert_eq!(lauf(5, &[1, 4], Ordnen::Nach(3)), [2, 3, 1, 4, 5]); assert_eq!(lauf(5, &[1], Ordnen::Nach(9)), [2, 3, 4, 5, 1]);
        assert_eq!(lauf(5, &[], Ordnen::Beidseitig { umkehren: false }), [1, 4, 2, 5, 3]); assert_eq!(lauf(6, &[], Ordnen::Beidseitig { umkehren: true }), [1, 6, 2, 5, 3, 4]); assert_eq!(lauf(5, &[], Ordnen::Entschraenken), [1, 3, 5, 2, 4]); assert_eq!(lauf(6, &[], Ordnen::AndersVerschraenken), [1, 6, 2, 5, 3, 4]); assert_eq!(lauf(6, &[], Ordnen::AndersEntschraenken), [1, 3, 5, 6, 4, 2]); assert_eq!(lauf(4, &[], Ordnen::AlleUmkehren), [4, 3, 2, 1]); assert_eq!(lauf(5, &[1, 3, 5], Ordnen::AuswahlUmkehren), [5, 2, 3, 4, 1]);
    }
    #[test] fn rueckgaengig() {
        let _e = SPERRE_.lock().unwrap(); let s = Sitzung::neu().unwrap(); let mut l = Liste::default(); for _ in 0..4 { l.anhaengen(s.ablegen(&Bild::neu(20, 30, 3), 75, true).unwrap()) } let nr: Vec<u64> = l.seiten.iter().map(|s| s.nr).collect(); let folge = |l: &Liste| l.seiten.iter().map(|s| nr.iter().position(|n| *n == s.nr).unwrap_or(9)).collect::<Vec<_>>(); assert!(l.ungespeichert() && !l.kann().0);
        l.als_gespeichert(l.seiten.clone(), &l.seiten.clone()); assert!(!l.ungespeichert()); l.wahl = [nr[1]].into(); l.ordnen(Ordnen::Hoch); assert_eq!(folge(&l), [1, 0, 2, 3]); assert!(l.ungespeichert()); l.schritte(&l.wahl.clone(), &[Schritt::Drehung(90.)]); l.loeschen(&[nr[2]].into()); l.rueckgaengig(); assert!(l.seiten[0].schritte.is_empty()); l.rueckgaengig(); assert_eq!(folge(&l), [0, 1, 3]); l.wiederholen(); l.wiederholen(); assert_eq!(folge(&l), [1, 0, 3]); assert_eq!(l.seiten[0].schritte.len(), 1); l.rueckgaengig(); l.rueckgaengig();
        l.teilen(nr[0], vec![Schritt::Grau], vec![Schritt::Farbe]); assert_eq!(folge(&l), [9, 0, 1, 3]); assert_eq!((l.seiten[0].schritte.len(), l.seiten[1].schritte.len()), (1, 1)); l.rueckgaengig(); assert_eq!(folge(&l), [0, 1, 3]); assert!(l.seiten[0].schritte.is_empty()); l.wiederholen(); assert_eq!(folge(&l), [9, 0, 1, 3]); for i in 0..30 { l.wahl = [nr[1]].into(); l.schritte(&l.wahl.clone(), &[Schritt::Helligkeit(i + 1)]) } let mut n = 0; while l.kann().0 { l.rueckgaengig(); n += 1 } assert_eq!(n, 20); l.alles_loeschen(); assert!(!l.ungespeichert()); drop(l); s.schliessen(false)
    }
}
