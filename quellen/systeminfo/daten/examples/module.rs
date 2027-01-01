// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeigt, was die Speichermodule dieses Computers über sich sagen, und was die App daraus macht. Nur zum Prüfen beim Entwickeln.
//! Ohne den Dienst (root) fehlt die Angabe des BIOS; Tempo und Spannung kommen darum von Hand: `module 6000 1100`
use daten::{speicher::{self, Messung}, spd, wurzel::Wurzel};
use dienst::{Bestueckung, Modul};
fn main() {
    let ab = std::time::Instant::now(); let v = spd::lesen(&Wurzel::default()); println!("{} Module gelesen in {:?}", v.len(), ab.elapsed()); for s in &v { println!("{} bis {} MT/s ohne Profil, {}, Ränge {}, {} {}", s.art, s.jedec, s.form, s.rang, s.hersteller, s.modell); for p in &s.profile { println!("  {}-Profil {}: {} MT/s, {} mV, {:?}", p.sorte.name(), p.nr, p.mts, p.millivolt, p.takte) } }
    let mut z = std::env::args().skip(1).filter_map(|a| a.parse::<u32>().ok()); let (Some(mts), Some(millivolt)) = (z.next(), z.next()) else { return }; let b = Bestueckung { module: v.iter().map(|s| Modul { art: s.art.into(), mb: 1024, mts, mts_max: mts, millivolt, ..Default::default() }).collect(), ..Default::default() };
    println!("Übersicht: {}", speicher::spannung(&Messung::default(), &b, &v).map_or("–".into(), |u| u.kurz())); for f in speicher::fakten(&Messung::default(), Some(&b), &v) { println!("{}: {}", f.a, f.b) }
}
