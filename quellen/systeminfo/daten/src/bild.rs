// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alles, was die Oberfläche gerade zeigt. Es entsteht aus den Messwerten oder im Vorführmodus aus Beispieldaten; die Seiten merken den Unterschied nicht.
use crate::{anzeige::Bildschirm, format, grafik, mainboard::Brett, modell::*, netz, paket::Pakete, programme::Programme, prozessor, speicher, smart::{self, Gesundheiten}, system::System, texte::{t, tf}};
use dienst::{Bestueckung, Verbrauch};
use std::{collections::VecDeque, sync::Arc};

pub const PUNKTE: usize = 40;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kartenseite { pub detail: Detail, pub treiber: Treiberfeld, pub ruht: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bild {
    pub uebersicht: Uebersicht, pub prozessor: Detail, pub kerne: Vec<f32>, pub kerne_titel: String, pub grafik: Vec<Kartenseite>, pub speicher: Detail, pub plaetze: Vec<Platz>, pub auslagerung: Vec<speicher::Auslagerung>, pub netz: Detail, pub netztreiber: Treiberfeld, pub adapter: Vec<Adapterkarte>, /// Es gibt ein Gateway, dessen Antwortzeit man messen kann
    pub gateway: bool, pub laufwerke: Arc<Vec<Laufwerk>>, /// Gesundheit der Laufwerke; `None`, solange noch nichts gelesen ist
    pub smart: Option<Arc<Gesundheiten>>, pub system: Arc<Liste>, pub mainboard: Arc<Liste>, pub usb: Arc<Liste>, pub firmware: Arc<Liste>, pub geraete: Arc<Liste>, pub programme: Arc<Programme>, pub vorfuehrung: bool }
impl Bild { pub fn liste(&self, s: Seite) -> Option<&Arc<Liste>> { Some(match s { Seite::System => &self.system, Seite::Mainboard => &self.mainboard, Seite::Usb => &self.usb, Seite::Firmware => &self.firmware, Seite::Geraete => &self.geraete, _ => return None }) } }

/// Die letzten 40 Werte
#[derive(Clone, Debug, Default)]
pub struct Reihe(VecDeque<Option<f32>>);
impl Reihe {
    pub fn dazu(&mut self, x: Option<f32>) { if self.0.len() >= PUNKTE { self.0.pop_front(); } self.0.push_back(x) }
    pub fn verlauf(&self) -> Verlauf { let mut v = vec![None; PUNKTE - self.0.len().min(PUNKTE)]; v.extend(&self.0); v }
    fn max(&self) -> f32 { self.0.iter().flatten().fold(0.0, |a: f32, b| a.max(*b)) }
}
/// Je drei Kurven: Auslastung, Temperatur, Verbrauch (beim Netzwerk: Auslastung, Download, Upload)
pub type Drei = [Reihe; 3];
/// Kleinste runde Obergrenze, unter der alles Platz hat
pub fn grenze(max: f32, stufen: &[f32]) -> f32 { stufen.iter().copied().find(|s| max * 1.08 <= *s).unwrap_or_else(|| stufen.last().copied().unwrap_or(1.0).max(max)) }
const PROZENT: &[f32] = &[20.0, 40.0, 60.0, 80.0, 100.0]; const NETZ: &[f32] = &[2.0, 5.0, 10.0, 25.0, 50.0, 100.0]; const WATT: &[f32] = &[20.0, 45.0, 65.0, 100.0, 170.0, 250.0, 400.0, 600.0]; const MBIT: &[f32] = &[1.0, 5.0, 10.0, 50.0, 120.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10_000.0, 25_000.0, 100_000.0];

/// Alle gemessenen Werte
#[derive(Default)]
pub struct Werte {
    pub cpu: prozessor::Prozessor, pub cpu_m: prozessor::Messung, pub watt: Option<Verbrauch>, pub cpu_r: Drei, pub karten: Vec<grafik::Karte>, pub karten_m: Vec<grafik::Messung>, pub karten_r: Vec<Drei>, pub ram_m: speicher::Messung, pub ram_r: Drei, pub ram_grad: Vec<Option<f32>>, pub opengl: Vec<(String, String)>, pub laufzeit: String, pub auslagerung: Vec<speicher::Auslagerung>, pub module: Option<Bestueckung>, pub spd: Vec<crate::spd::Spd>,
    pub netz_m: netz::Messung, pub netz_r: Drei, pub adapter: Vec<netz::Adapter>, pub funk: netz::Funk, /// Gemessene Antwortzeit und wozu sie gehört
    pub antwort: Option<([String; 3], netz::Antwort)>, pub laufwerke: Arc<Vec<Laufwerk>>, pub smart: Option<Arc<Gesundheiten>>, pub system: System, pub pakete: Pakete, pub brett: Brett, pub bildschirme: Vec<Bildschirm>, /// Grafiktreiber ist laut Paketverwaltung der neuste
    pub treiber_neu: Option<bool>, pub dunkel: bool, pub system_l: Arc<Liste>, pub mainboard_l: Arc<Liste>, pub usb_l: Arc<Liste>, pub firmware_l: Arc<Liste>, pub geraete_l: Arc<Liste>, pub programme: Arc<Programme> }
fn nicht() -> String { t("Nicht messbar").into() }
fn sensor() -> String { t("kein Sensor").into() }
fn skala(wert: String) -> String { tf("Skala bis {w}", &[("{w}", &wert)]) }
fn dia(art: Art, name: &str, wert: String, r: &Reihe, max: f32, oben: String, farbe: Farbe) -> Diagramm { Diagramm { art, name: name.into(), wert, dazu: String::new(), skala: if r.0.iter().any(Option::is_some) { skala(oben) } else { String::new() }, werte: r.verlauf(), max, farbe } }
fn warm(g: Option<f32>, r: &Reihe, max: f32) -> Diagramm { dia("temp", t("Temperatur"), g.map_or_else(sensor, format::grad), r, max, format::grad(max), Farbe::Warm) }
fn strom(w: Option<f32>, r: &Reihe, max: f32) -> Diagramm { dia("bolt", t("Stromverbrauch"), w.map_or_else(nicht, watt), r, max, watt(max), Farbe::Strom) }
fn watt(w: f32) -> String { format!("{} W", format::zahl(w as f64, 0)) }
fn anteil(x: Option<f32>, max: f32) -> Option<f32> { x.map(|x| (x / max).clamp(0.0, 1.0)) }
impl Werte {
    fn cpu_watt(&self) -> Option<f32> { self.watt.map(|w| w.prozessor).filter(|w| *w >= 0).map(|w| w as f32) }
    fn ram_gemessen(&self) -> Option<f32> { self.watt.map(|w| w.speicher).filter(|w| *w >= 0).map(|w| w as f32) }
    fn ram_watt(&self) -> Option<f32> { self.ram_gemessen().or_else(|| speicher::schaetzung(self.module.as_ref()?, self.cpu_m.last?, self.ram_volt().map(|u| u.mitte()))) }
    fn ram_volt(&self) -> Option<speicher::Spannung> { speicher::spannung(&self.ram_m, self.module.as_ref()?, &self.spd) }
    /// Neue Messwerte ans Ende der Kurven
    pub fn merken(&mut self) {
        let (c, r) = (self.cpu_watt(), self.ram_watt()); for (k, x) in self.cpu_r.iter_mut().zip([self.cpu_m.last, self.cpu_m.grad, c]) { k.dazu(x) } for (k, x) in self.ram_r.iter_mut().zip([self.ram_m.anteil(), self.ram_m.grad, r]) { k.dazu(x) }
        self.karten_r.resize_with(self.karten.len(), Default::default); for (d, m) in self.karten_r.iter_mut().zip(&self.karten_m) { for (k, x) in d.iter_mut().zip([m.last, m.grad, m.watt]) { k.dazu(x) } }
        for (k, x) in self.netz_r.iter_mut().zip([self.netz_m.last(), self.netz_m.ab.map(|b| (b / 1e6) as f32), self.netz_m.auf.map(|b| (b / 1e6) as f32)]) { k.dazu(x) }
    }
    /// Nach einer Pause stimmt „vor 40 s“ nicht mehr
    pub fn kurven_leeren(&mut self) { self.cpu_r = Default::default(); self.ram_r = Default::default(); self.netz_r = Default::default(); self.karten_r.clear() }
    /// „NVIDIA 610.47“: Marke, Fassung und was dazu bekannt ist
    fn treiber(&self, k: &grafik::Karte) -> Treiberfeld {
        let eigene = !k.fassung.is_empty(); let modul = if k.modul == "nvidia-open" { t("Offene Kernelmodule") } else if eigene { t("Kernelmodul des Herstellers") } else { t("Im Kernel") }; let neu = eigene && self.treiber_neu == Some(true);
        Treiberfeld { marke: k.hersteller.clone(), fassung: if eigene { k.fassung.clone() } else if k.treiber.is_empty() { t("Kein Treiber").into() } else { k.treiber.clone() }, stand: if neu { t("Neuste Version").into() } else if self.treiber_neu == Some(false) && eigene { t("Neuere Version verfügbar").into() } else { modul.into() }, ton: if neu { Ton::Gut } else if self.treiber_neu == Some(false) && eigene { Ton::Neu } else { Ton::Matt }, modul: if neu { tf("{m}, aktuell", &[("{m}", modul)]) } else { modul.into() } }
    }
    fn hauptadapter(&self) -> Option<&netz::Adapter> { self.adapter.iter().find(|a| a.geraet == self.netz_m.geraet).or(self.adapter.first()) }
    pub fn uebersicht(&self) -> Uebersicht {
        let s = &self.system; let k0 = self.karten.first(); let mut live = vec![]; let bereit = |x: Option<f32>, f: fn(f32) -> String, fehlt: fn() -> String| x.map_or_else(fehlt, f);
        let kopf = self.cpu.kopf(); let g = grenze(self.cpu_r[0].max(), PROZENT); let w = self.cpu_watt(); live.push(Livekarte { art: "cpu", name: t("Prozessor").into(), modell: self.cpu.name.clone(), marke: kopf.marke, wort: t("Auslastung").into(), farbe: Farbe::Blau, last: self.cpu_m.last, grad: (bereit(self.cpu_m.grad, format::grad, sensor), anteil(self.cpu_m.grad, 100.0)), watt: (bereit(w, watt, nicht), anteil(w, grenze(self.cpu_r[2].max(), WATT).max(170.0))), watt_wort: t("Verbrauch").into(), mengen: [self.cpu_m.mhz.map(|m| fakt(t("Takt"), format::takt_von(m, Some(self.cpu.max_mhz)))), (self.cpu.kerne > 0).then(|| fakt(t("Kerne"), format!("{} / {}", self.cpu.kerne, self.cpu.threads))), self.cpu_m.volt.map(|u| fakt(t("Spannung"), format::volt(u)))].into_iter().flatten().collect(), verlauf: self.cpu_r[0].verlauf(), max: g });
        if let Some(k) = k0 {
            let m = self.karten_m.first().cloned().unwrap_or_default(); let r = self.karten_r.first(); let max = m.watt_max.unwrap_or_else(|| grenze(r.map_or(0.0, |r| r[2].max()), WATT)); let ruht = || t("Ruht").to_string();
            live.push(Livekarte { art: "gpu", name: t("Grafikkarte").into(), modell: k.name.clone(), marke: k.marke(), wort: if m.schlaeft { ruht() } else { t("Auslastung").into() }, farbe: Farbe::Violett, last: m.last, grad: (if m.schlaeft { ruht() } else { bereit(m.grad, format::grad, sensor) }, anteil(m.grad, 100.0)), watt: (if m.schlaeft { ruht() } else { bereit(m.watt, watt, nicht) }, anteil(m.watt, max)), watt_wort: t("Verbrauch").into(), mengen: [m.vram.map(|(b, g)| fakt(t("Grafikspeicher"), format::speicher_von(b, g))), m.mhz.map(|x| fakt(t("Takt"), format::takt_von(x, m.mhz_max))), Some(&k.pcie).filter(|p| !p.is_empty()).map(|p| fakt(t("Anbindung"), p.as_str()))].into_iter().flatten().collect(), verlauf: r.map(|r| r[0].verlauf()).unwrap_or_default(), max: grenze(r.map_or(0.0, |r| r[0].max()), PROZENT) })
        }
        let w = self.ram_watt(); live.push(Livekarte { art: "ram", name: t("Arbeitsspeicher").into(), modell: speicher::modell(&self.ram_m, self.module.as_ref()), marke: None, wort: t("belegt").into(), farbe: Farbe::Tuerkis, last: self.ram_m.anteil(), grad: (bereit(self.ram_m.grad, format::grad, sensor), anteil(self.ram_m.grad, 100.0)), watt: (bereit(w, watt, nicht), anteil(w, 20.0)), watt_wort: t(if w.is_some() && self.ram_gemessen().is_none() { "Geschätzt" } else { "Verbrauch" }).into(), mengen: [Some(self.ram_m.menge()).filter(|m| !m.is_empty()).map(|m| fakt(t("Belegt"), m)), self.ram_m.ausgelagert().map(|m| fakt(t("Auslagerung"), m)), self.ram_volt().map(|u| fakt(t("Spannung"), u.kurz()))].into_iter().flatten().collect(), verlauf: self.ram_r[0].verlauf(), max: grenze(self.ram_r[0].max(), PROZENT) });
        let mut kurz = vec![fakt(t("Kernel"), &*s.kernel), fakt(t("Fenstermanager"), s.verwalter()), fakt(t("Oberfläche"), s.oberflaeche()), fakt(t("Theme"), s.theme(self.dunkel)), fakt(t("Pakete"), self.pakete.alle().to_string())]; if let Some(k) = k0 { kurz.push(fakt(t("Grafiktreiber"), k.treibertext(&s.kernel))) }
        let b = &self.brett; let (titel, unter) = b.schutz(); let n = self.hauptadapter(); let tempo = |x: Option<f64>| x.map_or_else(|| "–".to_string(), format::tempo);
        Uebersicht { name: s.titel(), basis: s.unterzeile(), kurz, live, treiber: k0.map(|k| self.treiber(k)).unwrap_or_default(), brett: Zeile { art: "board", titel: b.kopf().titel, unter: [b.hersteller.clone(), if b.bios.is_empty() { String::new() } else { format!("BIOS {}", b.bios) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), marke: b.kopf().marke }, schutz: Zeile { art: if b.secure_boot == Some(true) { "shield" } else { "shield-aus" }, titel, unter, marke: None },
            netz: Zeile { art: n.map_or("lan", |n| n.art()), titel: t("Netzwerk").into(), unter: match n { Some(n) => { let mut v = vec![if n.sorte == netz::Sorte::Kabel { t("Kabel").to_string() } else { n.gattung().into() }]; if !n.verbunden { v.push(t("nicht verbunden").into()) } else if let Some(m) = n.mbit.or(self.netz_m.mbit) { v.push(format::leitung(m)) }
            if !n.treiber.is_empty() { v.push(tf("Treiber {t}", &[("{t}", &n.treiber)])) } v.join(", ") } None => t("Kein Netzwerkadapter gefunden").into() }, marke: None }, ab: tempo(self.netz_m.ab), auf: tempo(self.netz_m.auf) }
    }
    pub fn bild(&self) -> Bild {
        let c = &self.cpu_m; let r = &self.cpu_r; let p = |x: Option<f32>| x.map_or_else(|| "–".into(), format::prozent); let g = grenze(r[0].max(), PROZENT); let gw = grenze(r[2].max(), WATT);
        let prozessor = Detail { kopf: self.cpu.kopf(), diagramme: vec![dia("cpu", t("Auslastung"), p(c.last), &r[0], g, format::prozent(g), Farbe::Blau), warm(c.grad, &r[1], 95.0_f32.max(r[1].max())), strom(self.cpu_watt(), &r[2], gw)], jetzt: self.cpu.jetzt(c, self.laufzeit.clone()), fakten: self.cpu.fakten() };
        let leer: Drei = Default::default(); let grafik = self.karten.iter().enumerate().map(|(i, k)| { let m = self.karten_m.get(i).cloned().unwrap_or_default(); let r = self.karten_r.get(i).unwrap_or(&leer); let gw = m.watt_max.filter(|w| *w >= r[2].max()).unwrap_or_else(|| grenze(r[2].max(), WATT)); let mut d = vec![dia("gpu", t("Auslastung"), p(m.last), &r[0], 100.0, format::prozent(100.0), Farbe::Violett), warm(m.grad, &r[1], 90.0_f32.max(r[1].max())), Diagramm { dazu: m.watt.and(m.watt_max).map(|x| tf("von {x}", &[("{x}", &watt(x))])).unwrap_or_default(), ..strom(m.watt, &r[2], gw) }]; if m.last.is_none() { d[0].wert = nicht() }
        if m.schlaeft { for d in &mut d { d.wert = t("Ruht").into() } } Kartenseite { detail: Detail { kopf: k.kopf(), diagramme: d, jetzt: if m.schlaeft { vec![] } else { k.jetzt(&m) }, fakten: k.fakten(&m, &self.opengl) }, treiber: self.treiber(k), ruht: m.schlaeft } }).collect();
        let r = &self.ram_r; let b = self.module.as_ref(); let g = grenze(r[0].max(), PROZENT); let speicher = Detail { kopf: speicher::kopf(&self.ram_m, b), diagramme: vec![Diagramm { dazu: self.ram_m.menge(), ..dia("ram", t("Belegung"), p(self.ram_m.anteil()), &r[0], g, format::prozent(g), Farbe::Tuerkis) }, warm(self.ram_m.grad, &r[1], 85.0_f32.max(r[1].max())), Diagramm { name: t(if self.ram_watt().is_some() && self.ram_gemessen().is_none() { "Stromverbrauch (geschätzt)" } else { "Stromverbrauch" }).into(), ..strom(self.ram_watt(), &r[2], 20.0_f32.max(r[2].max())) }], jetzt: speicher::jetzt(&self.ram_m), fakten: speicher::fakten(&self.ram_m, b, &self.spd) };
        let plaetze = b.map(|b| speicher::plaetze(b, &self.ram_grad)).unwrap_or_default().into_iter().map(|(name, was, werte, belegt)| Platz { name, was, werte, belegt }).collect();
        let (r, m) = (&self.netz_r, &self.netz_m); let g = grenze(r[0].max(), NETZ); let gm = grenze(r[1].max().max(1.0), MBIT); let gu = grenze(r[2].max().max(1.0), MBIT); let tempo = |x: Option<f64>| x.map_or_else(|| "–".to_string(), format::tempo); let n = self.hauptadapter(); let mb = |g: f32| format!("{} Mb/s", format::zahl(g as f64, 0));
        let netz = Detail { kopf: n.map(|n| n.kopf()).unwrap_or(Kopf { art: "lan", titel: t("Netzwerk").into(), unter: t("Kein Netzwerkadapter gefunden").into(), marke: None }), diagramme: vec![dia("lan", t("Auslastung"), m.last().map_or_else(|| "–".into(), |l| format!("{} %", if l < 9.95 { format::knapp(l as f64, 1) } else { format::zahl(l as f64, 0) })), &r[0], g, format::prozent(g), Farbe::Violett), dia("down", t("Download"), tempo(m.ab), &r[1], gm, mb(gm), Farbe::Blau), dia("up", t("Upload"), tempo(m.auf), &r[2], gu, mb(gu), Farbe::Tuerkis)], jetzt: vec![], fakten: n.map(|n| n.fakten(m, self.antwort.as_ref().filter(|a| n.messziel().as_ref() == Some(&a.0)).map(|a| &a.1))).unwrap_or_default() };
        let mut adapter: Vec<Adapterkarte> = self.adapter.iter().map(|a| a.karte()).collect(); if self.funk.da { adapter.push(self.funk.karte(&self.system.kernel)) }
        Bild { uebersicht: self.uebersicht(), prozessor, kerne: c.kerne.clone(), kerne_titel: self.cpu.kerne_text(), grafik, speicher, plaetze, auslagerung: self.auslagerung.clone(), netz, netztreiber: n.map(|n| Treiberfeld { marke: String::new(), fassung: n.treiber.clone(), modul: n.fassung.clone(), stand: if n.im_kernel { t("Im Kernel") } else { t("Eigenes Kernelmodul") }.into(), ton: if n.im_kernel { Ton::Gut } else { Ton::Matt } }).unwrap_or_default(), adapter, gateway: n.is_some_and(|n| n.messziel().is_some()), laufwerke: self.laufwerke.clone(), smart: self.smart.clone(), system: self.system_l.clone(), mainboard: self.mainboard_l.clone(), usb: self.usb_l.clone(), firmware: self.firmware_l.clone(), geraete: self.geraete_l.clone(), programme: self.programme.clone(), vorfuehrung: false }
    }
}
/// Textbericht für die Zwischenablage: ohne Rechnername, Adressen und Seriennummern
pub fn bericht(b: &Bild) -> String {
    use std::fmt::Write; let mut s = String::new(); let u = &b.uebersicht; let _ = writeln!(s, "Sui-Systeminfo\n{}, {}", u.name, u.basis); let titel = |s: &mut String, n: &str| { let _ = write!(s, "\n{n}\n{}\n", "-".repeat(n.chars().count())); }; let zeile = |s: &mut String, a: &str, v: &[&str]| { let v: Vec<&str> = v.iter().copied().filter(|x| !x.is_empty()).collect(); if !v.is_empty() { let _ = writeln!(s, "{a}: {}", v.join(", ")); } };
    titel(&mut s, Seite::Uebersicht.name()); for f in u.kurz.iter().filter(|f| !f.privat) { zeile(&mut s, &f.a, &[&f.b]) } zeile(&mut s, "Secure Boot", &[&u.schutz.titel, &u.schutz.unter]);
    let detail = |s: &mut String, seite: Seite, d: &Detail| { titel(s, seite.name()); zeile(s, &d.kopf.titel, &[&d.kopf.unter]); for k in &d.diagramme { zeile(s, &k.name, &[&k.wert, &k.dazu]) } for f in d.jetzt.iter().chain(&d.fakten).filter(|f| !f.privat) { zeile(s, &f.a, &[&f.b]) } };
    detail(&mut s, Seite::Prozessor, &b.prozessor); for k in &b.grafik { detail(&mut s, Seite::Grafik, &k.detail); zeile(&mut s, t("Grafiktreiber"), &[&k.treiber.fassung, &k.treiber.modul]) } detail(&mut s, Seite::Speicher, &b.speicher); for p in &b.plaetze { zeile(&mut s, &p.name, &[&p.was, &p.werte]) }
    // Namen von Partitionen stammen vom Benutzer und bleiben weg
    titel(&mut s, Seite::Laufwerke.name()); for l in b.laufwerke.iter() { zeile(&mut s, &l.name, &[&l.typ, &format::platz(l.gross), &waerme(l.waerme), &if let Some(x) = l.belegt() { tf("{a} belegt", &[("{a}", &format::platz(x))]) } else { String::new() }]); if let Some(g) = b.smart.as_ref().and_then(|m| m.get(&l.kennung)?.befund(l.waerme)) { zeile(&mut s, &format!("{}, {}", l.name, t("Gesundheit")), &[&smart::zeile(&g)]) } }
    detail(&mut s, Seite::Netzwerk, &b.netz); for a in &b.adapter { zeile(&mut s, &a.name, &[&a.stand, &a.werte.iter().filter(|w| !w.privat).map(|w| format!("{} {}", w.a, w.b)).collect::<Vec<_>>().join(", ")]) }
    for seite in [Seite::System, Seite::Mainboard, Seite::Usb, Seite::Firmware, Seite::Geraete] { let Some(l) = b.liste(seite) else { continue }; if l.gruppen.is_empty() { continue } titel(&mut s, seite.name()); if seite == Seite::Mainboard { zeile(&mut s, &l.kopf.titel, &[&l.kopf.unter]) } for d in &l.distros { zeile(&mut s, &d.name, &[&d.version, &d.stand]) } for e in l.gruppen.iter().flat_map(|g| &g.eintraege) { if e.privat { zeile(&mut s, &e.a, &[&e.c]) } else { zeile(&mut s, &e.a, &[&e.b, &e.c]) } } }
    s
}
pub fn waerme(w: Waerme) -> String { match w { Waerme::Grad(g) => format::grad(g), Waerme::Ruht => t("Ruht").into(), Waerme::KeinSensor => sensor() } }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn skalen() { assert_eq!([grenze(0.0, PROZENT), grenze(19.0, PROZENT), grenze(50.0, PROZENT), grenze(100.0, PROZENT), grenze(700.0, WATT)], [20.0, 40.0, 60.0, 100.0, 700.0]); let mut r = Reihe::default(); assert_eq!(r.verlauf().len(), PUNKTE); for i in 0..100 { r.dazu(Some(i as f32)) } let v = r.verlauf(); assert_eq!((v.len(), v[0], v[39]), (40, Some(60.0), Some(99.0))) }
    #[test] fn ohne_alles() { let b = Werte::default().bild(); assert_eq!(b.uebersicht.live.len(), 2); assert!(b.grafik.is_empty() && !b.gateway); assert!(bericht(&b).contains("Sui-Systeminfo")); assert_eq!(b.prozessor.diagramme[2].wert, "Nicht messbar"); }
    /// Übersicht und Seite „Arbeitsspeicher“ nennen dieselbe Spannung, auch wenn das BIOS den Grundwert meldet
    #[test] fn speicherprofil_kommt_an() {
        let m = dienst::Modul { platz: "DIMM_A2".into(), art: "DDR5".into(), mb: 16 << 10, mts: 6000, mts_max: 6000, millivolt: 1100, ..Default::default() }; let mut w = Werte { module: Some(Bestueckung { module: vec![m], ..Default::default() }), ..Default::default() }; let zeigt = |w: &Werte| { let b = w.bild(); let f = |v: &[Fakt]| v.iter().find(|f| f.a == "Spannung").map(|f| f.b.clone()); (f(&b.uebersicht.live.last().unwrap().mengen), f(&b.speicher.fakten)) };
        assert_eq!(zeigt(&w), (None, Some("Nicht messbar".into()))); w.spd = crate::spd::beispiel::von(&crate::spd::beispiel::ddr5(2, 416, &[], &[(1, 333, 1400, 30)])).into_iter().collect(); assert_eq!(zeigt(&w), (Some("1,40 V (EXPO)".into()), Some("1,40 V laut EXPO-Profil 1".into())));
    }
}
