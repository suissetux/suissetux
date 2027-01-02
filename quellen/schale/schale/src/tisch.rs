// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bedienung der Symbole auf dem Desktop: wählen, ziehen, ablegen, umbenennen, Zwischenablage
use crate::{aktion::{Aktion as A, Tischtun as T}, ansicht::{self, RAND}, baukasten::Feld, daten::*, flaeche::Art, wayland::Schale, zustand::Punkt};
use kern::{orte::adresse, schreibtisch::{self, Art as E, Eintrag, Raster}, zuletzt::pfad_aus_adresse};
use malen::{Leinwand, PixmapMut, Rechteck};
use smithay_client_toolkit::{data_device_manager::{WritePipe, data_device::DataDeviceHandler, data_offer::{DataOfferHandler, DragOffer}, data_source::{CopyPasteSource, DataSourceHandler, DragSource}}, seat::keyboard::{KeyEvent, Keysym}, shell::WaylandSurface, shm::slot::{Buffer, SlotPool}};
use std::{collections::HashSet, io::{Read, Write}, path::PathBuf, time::{Duration, Instant}};
use wayland_client::{Connection, Proxy, QueueHandle, protocol::{wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_output::WlOutput, wl_shm, wl_surface::WlSurface}};

const EIGEN: &str = "application/x-suissetux-desktop"; const LISTE: &str = "text/uri-list"; const SCHNITT: &str = "application/x-kde-cutselection"; const GNOME: &str = "x-special/gnome-copied-files";
/// Was gerade mit der Maus auf dem Desktop geschieht
#[derive(Default)]
pub struct Tischzug {
    /// Gedrückt bei (x, y) auf diesem Eintrag; leer = Rahmen aufziehen
    druck: Option<(f32, f32, Option<String>)>, vorher: HashSet<String>, klick: Option<(String, Instant)>,
    quelle: Option<Ziehbild>, wo: (f32, f32), auf_tisch: bool, angebot: Option<DragOffer>, abgelegt: Option<((f32, f32), Option<String>)>,
    zwischen: Option<(CopyPasteSource, Vec<PathBuf>, bool)>, rueck: Vec<Zurueck>, neu: Option<PathBuf>, wort: String, wort_zeit: Option<Instant>, neu_zeit: Option<Instant>, /// Vorschau schon versucht (Name, Stand): Kaputte Dateien nicht bei jeder Änderung nochmals
    versucht: std::collections::HashMap<String, u64>, /// Hier sollen neue Dateien erscheinen (Klick- oder Ablagestelle)
    pub hin: Option<((i32, i32), Instant)>, pub fokus: Option<WlSurface>, anker: Option<String>,
}
struct Ziehbild { quelle: DragSource, flaeche: WlSurface, _pool: Option<(SlotPool, Buffer)>, dateien: Vec<PathBuf> }
impl Drop for Ziehbild { fn drop(&mut self) { self.flaeche.destroy() } }
fn uris(v: &[PathBuf]) -> String { v.iter().map(|p| adresse(p) + "\r\n").collect() }
/// Lesen, ohne die Oberfläche aufzuhalten; die Gegenseite kann beliebig langsam sein
fn lesen(mut r: impl Read) -> String { let mut b = vec![]; let _ = r.by_ref().take(4 << 20).read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() }

impl Schale {
    fn tischnr(&self) -> Option<usize> { self.fl.iter().position(|f| f.nr == self.z.tisch.nr) }
    pub fn ist_tisch(&self, i: usize) -> bool { self.fl[i].art == Art::Grund && self.fl[i].nr == self.z.tisch.nr }
    /// Nur die Streifen neu zeichnen, in denen sich etwas geändert hat
    fn tischband(&mut self, r: Rechteck) { if let Some(i) = self.tischnr() { self.fl[i].band(r.y - 3.0, r.y + r.h + 3.0) } }
    fn tischneu(&mut self, id: Option<&str>) { if let Some(r) = id.and_then(|i| self.z.tisch.feldlage(i)) { self.tischband(r) } }
    /// Freier Platz auf dem Desktop unter einem Punkt des Startmenüs (dessen Fläche bekommt die Maus, bis die Taste los ist)
    pub fn tischplatz(&self, i: usize, x: f32, y: f32) -> Option<(i32, i32)> {
        let f = &self.fl[i]; if !self.z.einst.desktop.symbole || f.auf_karte(x, y) || self.fl[self.tischnr()?].ausgabe != f.ausgabe { return None } let u = f.ursprung(&self.z); let (gx, gy) = (u.0 + x, u.1 + y); if gx < 0.0 || gy < 0.0 || gx > f.schirm.0 || gy > f.schirm.1 - ansicht::leiste::hoehe(&self.z.einst) { return None }
        let t = &self.z.tisch; let p = t.raster.platz(gx, gy); let besetzt: HashSet<(i32, i32)> = t.plaetze.iter().copied().collect(); (0..t.raster.spalten).flat_map(|a| (0..t.raster.reihen).map(move |b| (a, b))).filter(|q| !besetzt.contains(q)).min_by_key(|q| (q.0 - p.0).pow(2) + (q.1 - p.1).pow(2))
    }
    pub fn tischfeld(&mut self, p: (i32, i32)) { let r = self.z.tisch.raster; let (x, y) = r.ecke(p); self.tischband(Rechteck::neu(x, y, r.b, r.h)) }
    fn tischganz(&mut self) { self.tischband(Rechteck::neu(0.0, 0.0, 1.0, 100_000.0)) }
    fn waehle(&mut self, neu: HashSet<String>) { if neu == self.z.tisch.wahl { return } let anders: Vec<String> = neu.symmetric_difference(&self.z.tisch.wahl).cloned().collect(); self.z.tisch.wahl = neu; if anders.len() > 12 { self.tischganz() } else { for a in anders { self.tischneu(Some(&a)) } } }
    fn unter_maus(&mut self, id: Option<String>) { if self.z.tisch.maus != id { let alt = std::mem::replace(&mut self.z.tisch.maus, id.clone()); self.tischneu(alt.as_deref()); self.tischneu(id.as_deref()) } }

    // ---- Einträge und Plätze
    /// Raster und Plätze neu bestimmen; neue Einträge behalten von da an ihren Platz
    pub fn tisch_ordnen(&mut self) {
        let h = self.haupt(); let Some(i) = self.fl.iter().position(|f| f.art == Art::Grund && Some(&f.ausgabe) == h.as_ref()).or_else(|| self.fl.iter().position(|f| f.art == Art::Grund)) else { return }; let (s, nr) = (self.fl[i].schirm, self.fl[i].nr);
        // Auf einen anderen Bildschirm umgezogen: Der bisherige zeigt wieder nur sein Bild
        if nr != self.z.tisch.nr { let alt = self.z.tisch.nr; for f in self.fl.iter_mut().filter(|f| f.art == Art::Grund && (f.nr == alt || f.nr == nr)) { f.neu_zeichnen() } }
        let e = &self.z.einst.desktop; let t = &mut self.z.tisch; t.nr = nr;
        t.raster = Raster::neu(e.groesse, self.z.einst.schriften.desktop.faktor(), s.0, s.1 - ansicht::leiste::hoehe(&self.z.einst)); let alles = std::mem::take(&mut t.eintraege); let mut alles = if e.symbole { alles } else { vec![] }; alles.retain(|x| match x.art { E::Rechner => e.arbeitsplatz, E::Heim => e.heim, _ => true }); schreibtisch::sortieren(&mut alles, e.sortierung); t.eintraege = alles;
        t.plaetze = schreibtisch::verteilen(&t.eintraege, if e.anordnen { EMPTY.get_or_init(Default::default) } else { &e.plaetze }, &t.raster);
        let da: HashSet<&String> = t.eintraege.iter().map(|e| &e.id).collect(); t.wahl.retain(|w| da.contains(w)); if t.maus.as_ref().is_some_and(|m| !da.contains(m)) { t.maus = None }
        if !e.anordnen && e.symbole && !t.eintraege.is_empty() {
            // Entfernte Dateien geben ihren Platz frei, eingesteckte Laufwerke finden ihren wieder
            let mut p = e.plaetze.clone(); p.retain(|k, _| k.starts_with(':') || da.contains(k)); for (e, q) in t.eintraege.iter().zip(&t.plaetze) { p.entry(e.id.clone()).or_insert(*q); } if p != e.plaetze { self.z.einst.desktop.plaetze = p; self.z.einst.speichern() }
        } self.tischganz()
    }
    pub fn tisch_da(&mut self, v: Vec<Eintrag>, voll: bool) {
        let px = (self.z.tisch.raster.bild * self.tischnr().map(|i| self.fl[i].s).unwrap_or(1.0)).ceil() as u32;
        let bilder: Vec<(String, PathBuf, u64)> = v.iter().filter(|e| crate::dienste::dateien::mit_vorschau(e) && self.tisch.versucht.get(&e.id) != Some(&e.zeit)).map(|e| (e.id.clone(), e.pfad.clone(), e.zeit)).collect();
        self.tisch.versucht.retain(|k, _| v.iter().any(|e| &e.id == k)); self.tisch.versucht.extend(bilder.iter().map(|b| (b.0.clone(), b.2)));
        let da: HashSet<String> = v.iter().map(|e| format!("tisch:{}", e.id)).collect(); self.z.bilder.retain(|k, _| !k.starts_with("tisch:") || da.contains(k));
        if let Some((q, zeit)) = self.tisch.hin && !self.z.einst.desktop.anordnen && zeit.elapsed() < Duration::from_secs(120) {
            let besetzt: HashSet<(i32, i32)> = self.z.tisch.plaetze.iter().copied().collect(); let neu: Vec<String> = v.iter().filter(|e| e.datei() && !self.z.einst.desktop.plaetze.contains_key(&e.id)).map(|e| e.id.clone()).collect();
            if !neu.is_empty() { self.tisch.hin = None; let mut frei = (0..).map(|i| (q.0, q.1 + i)).filter(|p| !besetzt.contains(p)); for id in neu { if let Some(p) = frei.next().filter(|p| p.1 < self.z.tisch.raster.reihen) { self.z.einst.desktop.plaetze.insert(id, p); } } self.z.einst.speichern() }
        }
        self.z.tisch.eintraege = v; self.z.tisch.voll = voll; self.tisch_ordnen(); if !bilder.is_empty() { self.dienste.tun(Befehl::Vorschauen(bilder, px.max(64))) }
        // Eben erstellt: gleich den Namen eingeben lassen
        if let Some(p) = &self.tisch.neu && let Some(id) = self.z.tisch.eintraege.iter().find(|e| &e.pfad == p).map(|e| e.id.clone()) { self.tisch.neu = None; self.waehle(HashSet::from([id])); self.umbenennen() }
    }
    pub fn tisch_ereignis(&mut self, e: Ereignis) {
        match e {
            Ereignis::Tisch(v, voll) => self.tisch_da(v, voll), Ereignis::Vorlagen(v) => self.z.tisch.vorlagen = v,
            Ereignis::Vorschau(id, zeit, b, h, d) => if self.z.tisch.finden(&id).is_some_and(|e| e.zeit == zeit) && let Some(p) = malen::rgba(d, b, h) { self.z.bilder.insert(format!("tisch:{id}"), std::sync::Arc::new(p)); self.tischneu(Some(&id)) },
            Ereignis::NeuDa(p) => { self.tisch.neu = Some(p); self.dienste.tun(Befehl::TischNeu) } Ereignis::Machbar(z) => { self.tisch.rueck.push(z); if self.tisch.rueck.len() > 50 { self.tisch.rueck.remove(0); } }
            Ereignis::Eingefuegt(u, schnitt) => if !u.is_empty() && let Some(o) = schreibtisch::ordner() { self.z.tisch.schnitt.clear(); if schnitt { self.tisch.zwischen = None } self.dienste.tun(Befehl::Dateien(if schnitt { Dateitun::Verschieben(u, o) } else { Dateitun::Kopieren(u, o) })) },
            Ereignis::Abgelegt(u) => { if let Some(a) = self.tisch.angebot.take() { if !a.selected_action.is_empty() { a.finish() } a.destroy() } let Some((ort, ziel)) = self.tisch.abgelegt.take() else { return }; self.abgelegt(u, ort, ziel) }
            _ => {}
        }
    }

    // ---- Maus
    pub fn tisch_bewegt(&mut self, x: f32, y: f32) {
        self.tisch.wo = (x, y);
        if let Some((a, b, wer)) = self.tisch.druck.clone() {
            if (x - a).hypot(y - b) < 6.0 && self.z.tisch.band.is_none() { return }
            match wer { Some(id) => { self.tisch.druck = None; if !self.z.tisch.wahl.contains(&id) { self.waehle(HashSet::from([id])) } self.ziehen_an() }
                None => { let r = Rechteck::neu(a.min(x), b.min(y), (x - a).abs(), (y - b).abs()); if let Some(alt) = self.z.tisch.band.replace(r) { self.tischband(alt) } self.tischband(r); let t = &self.z.tisch; let mut neu = self.tisch.vorher.clone(); for (e, p) in t.eintraege.iter().zip(&t.plaetze) { let (ex, ey) = t.raster.ecke(*p); if !Rechteck::neu(ex + 10.0, ey + 8.0, t.raster.b - 20.0, t.raster.h - 16.0).schnitt(&r).leer() { neu.insert(e.id.clone()); } } self.waehle(neu) } }
            return
        }
        let id = self.z.tisch.treffer(x, y).map(|e| e.id.clone()); self.unter_maus(id)
    }
    pub fn tisch_verlassen(&mut self) { if self.z.tisch.band.is_none() { self.tisch.druck = None } self.unter_maus(None) }
    pub fn tisch_druck(&mut self, x: f32, y: f32) {
        let id = self.z.tisch.treffer(x, y).map(|e| e.id.clone()); let viele = self.mods.ctrl || self.mods.shift; self.tisch.druck = Some((x, y, id.clone())); self.tisch.vorher = if viele { self.z.tisch.wahl.clone() } else { HashSet::new() };
        match id {
            Some(id) => {
                if !viele && self.tisch.klick.as_ref().is_some_and(|(k, t)| *k == id && t.elapsed() < Duration::from_millis(450)) { self.tisch.klick = None; self.tisch.druck = None; self.waehle(HashSet::from([id])); return self.tisch_tun(T::Oeffnen) } self.tisch.klick = Some((id.clone(), Instant::now())); self.tisch.anker = Some(id.clone());
                if viele { let mut w = self.z.tisch.wahl.clone(); if !w.remove(&id) { w.insert(id); } self.waehle(w) } else if !self.z.tisch.wahl.contains(&id) { self.waehle(HashSet::from([id])) }
            }
            None => { self.tisch.klick = None; if !viele { self.waehle(HashSet::new()) } }
        }
    }
    pub fn tisch_los(&mut self) {
        let d = self.tisch.druck.take(); if let Some(b) = self.z.tisch.band.take() { return self.tischband(b) }
        // Klick ohne Ziehen auf einen von mehreren gewählten: nur noch diesen wählen
        if let Some((_, _, Some(id))) = d && !(self.mods.ctrl || self.mods.shift) { self.waehle(HashSet::from([id])) }
    }
    pub fn tisch_rechts(&mut self, x: f32, y: f32, o: &WlOutput) {
        self.tisch.druck = None; let Some(e) = self.z.tisch.treffer(x, y).cloned() else { self.waehle(HashSet::new()); self.tisch.hin = Some((self.z.tisch.raster.platz(x, y), Instant::now())); let p = self.tischmenue(); return self.kontext(p, o, (x, y)) };
        if !self.z.tisch.wahl.contains(&e.id) { self.waehle(HashSet::from([e.id.clone()])) } self.tisch.anker = Some(e.id.clone()); self.tisch_eintragmenue(&e, o, (x, y))
    }
    fn tisch_eintragmenue(&mut self, e: &Eintrag, o: &WlOutput, ort: (f32, f32)) {
        match e.art { E::Papierkorb if self.z.tisch.wahl.len() == 1 => { let p = self.korbmenue(); self.kontext(p, o, ort) } E::Laufwerk if self.z.tisch.wahl.len() == 1 => { let p = self.laufwerkmenue(e); self.kontext(p, o, ort) } E::Rechner | E::Heim if self.z.tisch.wahl.len() == 1 => { let p = self.festmenue(e); self.kontext(p, o, ort) } _ => { let v = self.gewaehlte_dateien(); if !v.is_empty() { self.dateimenue(v, o, ort, true) } } }
    }
    pub fn gewaehlte_dateien(&self) -> Vec<PathBuf> { self.z.tisch.gewaehlt().into_iter().filter(|e| e.datei()).map(|e| e.pfad.clone()).collect() }

    // ---- Tastatur
    pub fn tisch_taste(&mut self, e: KeyEvent) {
        let Some(i) = self.tischnr() else { return }; let o = self.fl[i].ausgabe.clone(); let k = e.keysym; let (strg, umschalt) = (self.mods.ctrl, self.mods.shift); if self.mods.logo { return }
        let schritt = match k { Keysym::Left => Some((-1, 0)), Keysym::Right => Some((1, 0)), Keysym::Up => Some((0, -1)), Keysym::Down => Some((0, 1)), _ => None };
        if let Some((dx, dy)) = schritt {
            let t = &self.z.tisch; if t.eintraege.is_empty() { return } let von = self.tisch.anker.as_ref().and_then(|a| t.eintraege.iter().position(|e| &e.id == a)).filter(|_| !t.wahl.is_empty());
            let neu = match von { None => t.plaetze.iter().enumerate().min_by_key(|(_, p)| **p).map(|x| x.0), Some(v) => { let q = t.plaetze[v]; t.plaetze.iter().enumerate().filter_map(|(n, p)| { let (a, b) = (p.0 - q.0, p.1 - q.1); let vor = a * dx + b * dy; let neben = (a * dy).abs() + (b * dx).abs(); (vor > 0).then_some((vor + 3 * neben, n)) }).min().map(|x| x.1) } };
            if let Some(n) = neu { let id = t.eintraege[n].id.clone(); let mut w = if umschalt { t.wahl.clone() } else { HashSet::new() }; w.insert(id.clone()); self.tisch.anker = Some(id); self.waehle(w) } return
        }
        match k {
            Keysym::Return | Keysym::KP_Enter if self.mods.alt => { let v = self.gewaehlte_dateien(); if let Some(p) = v.first() { let a = crate::menues::eigenschaften(p); self.tun(a, &o, (0.0, 0.0)) } } Keysym::Return | Keysym::KP_Enter => self.tisch_tun(T::Oeffnen), Keysym::F2 => self.tisch_tun(T::Umbenennen), Keysym::Delete => self.tisch_tun(T::Weg), Keysym::F5 => self.alles_neu(), Keysym::Escape => { self.z.tisch.schnitt.clear(); self.waehle(HashSet::new()); self.tischganz() }
            Keysym::a if strg => { let w = self.z.tisch.eintraege.iter().map(|e| e.id.clone()).collect(); self.waehle(w) } Keysym::c if strg => self.tisch_tun(T::Kopieren), Keysym::x if strg => self.tisch_tun(T::Ausschneiden), Keysym::v if strg => self.tisch_tun(T::Einfuegen), Keysym::z if strg => self.tisch_tun(T::Rueck),
            Keysym::Menu => { let w = self.tisch.anker.clone().filter(|a| self.z.tisch.wahl.contains(a)).and_then(|a| self.z.tisch.finden(&a).cloned()); match w.and_then(|e| self.z.tisch.feldlage(&e.id).map(|r| (e, r))) { Some((e, r)) => self.tisch_eintragmenue(&e, &o, r.mitte()), None => { let p = self.tischmenue(); self.kontext(p, &o, self.tisch.wo) } } }
            _ if strg || self.mods.alt => {}
            // Tippen springt zum passenden Namen
            _ => { let Some(t) = e.utf8.filter(|t| t.chars().all(|c| !c.is_control()) && !t.is_empty()) else { return }; if self.tisch.wort_zeit.is_none_or(|z| z.elapsed() > Duration::from_millis(900)) { self.tisch.wort.clear() } self.tisch.wort_zeit = Some(Instant::now()); self.tisch.wort.push_str(&t); let w = kern::suche::schlicht(&self.tisch.wort); if let Some(id) = self.z.tisch.eintraege.iter().find(|e| kern::suche::schlicht(&e.name).starts_with(&w)).map(|e| e.id.clone()) { self.tisch.anker = Some(id.clone()); self.waehle(HashSet::from([id])) } }
        }
    }

    // ---- Aktionen
    pub fn tisch_tun(&mut self, a: T) {
        let Some(i) = self.tischnr() else { return }; let o = self.fl[i].ausgabe.clone();
        match a {
            T::Oeffnen => { let v: Vec<Eintrag> = self.z.tisch.gewaehlt().into_iter().cloned().collect(); for e in v.into_iter().take(12) { let b = match e.art { E::Papierkorb => vec!["dolphin".into(), "trash:/".into()], E::Rechner => vec!["dolphin".into(), "arbeitsplatz:/".into()], E::Heim | E::Laufwerk | E::Ordner => vec!["dolphin".into(), e.pfad.to_string_lossy().into_owned()], E::App => vec!["kioclient".into(), "exec".into(), adresse(&e.pfad)], E::Datei => { self.tun(A::Oeffnen(e.pfad), &o, (0.0, 0.0)); continue } }; self.tun(A::Befehl(b), &o, (0.0, 0.0)) } }
            T::Umbenennen => self.umbenennen(), T::Weg => { let v = self.gewaehlte_dateien(); if !v.is_empty() { self.dienste.tun(Befehl::Dateien(Dateitun::Wegwerfen(v))) } }
            T::Kopieren | T::Ausschneiden => { let v = self.gewaehlte_dateien(); if !v.is_empty() { self.in_zwischenablage(v, a == T::Ausschneiden) } } T::Einfuegen => self.tisch_einfuegen(), T::Rueck => if let Some(z) = self.tisch.rueck.pop() { self.dienste.tun(Befehl::Dateien(Dateitun::Rueck(z))) },
            T::Groesse(g) => { self.z.einst.desktop.groesse = g; self.z.einst.desktop.plaetze.clear(); self.gespeichert(); self.z.bilder.retain(|k, _| !k.starts_with("tisch:")); self.tisch.versucht.clear(); self.tisch_ordnen(); self.neu_lesen() }
            T::Sortieren(s) => { self.z.einst.desktop.sortierung = s; self.z.einst.desktop.plaetze.clear(); self.gespeichert(); self.tisch_ordnen() }
            T::Anordnen => { let d = &mut self.z.einst.desktop; d.anordnen = !d.anordnen; if d.anordnen { d.plaetze.clear() } self.gespeichert(); self.tisch_ordnen() } T::Zeigen => { self.z.einst.desktop.symbole = !self.z.einst.desktop.symbole; self.gespeichert(); self.neu_lesen() } T::Rechner => { self.z.einst.desktop.arbeitsplatz = !self.z.einst.desktop.arbeitsplatz; self.gespeichert(); self.neu_lesen() } T::Neu => self.alles_neu(), T::Heim => { self.z.einst.desktop.heim = !self.z.einst.desktop.heim; self.gespeichert(); self.neu_lesen() }
        }
    }
    /// F5 oder „Aktualisieren“: Dateien, Vorschaubilder, Symbole, Programme, Papierkorb, Laufwerke, Netze, Geräte, Drucker, Handys, Wetter und offene Ordner in Dolphin.
    /// Die Symbole verschwinden einen Augenblick, damit man sieht, dass etwas geschehen ist.
    /// Mehr als einmal in der Sekunde wäre nur Last.
    pub fn alles_neu(&mut self) {
        if self.tisch.neu_zeit.is_some_and(|z| z.elapsed() < Duration::from_secs(1)) { return } self.tisch.neu_zeit = Some(Instant::now());
        self.z.tisch.blass = true; self.tischganz(); self.z.bilder.retain(|k, _| !k.starts_with("tisch:")); self.tisch.versucht.clear(); self.symbolversuch = 0; self.z.apps = kern::apps::alle(); self.z.zuordnen(); self.mittel.symbole_neu(self.z.einst.dunkel()); self.alles_schmutz_ohne_grund(); self.wetter_holen(true); self.dienste.tun(Befehl::AllesNeu); /* Vorschaubilder entstehen beim Lesen des Ordners */ self.neu_lesen(); self.spaeter(Duration::from_millis(110), crate::wayland::Spaeter::Tischbild);
    }
    pub fn tisch_zeigen(&mut self) { if std::mem::take(&mut self.z.tisch.blass) { self.tischganz() } }
    /// Einträge frisch holen, auch wenn sich im Ordner nichts geändert hat
    pub fn neu_lesen(&mut self) { let v = crate::dienste::dateien::lesen(); let voll = self.z.tisch.voll; self.tisch_da(v, voll) }
    pub fn kann_rueck(&self) -> bool { !self.tisch.rueck.is_empty() }

    // ---- Umbenennen
    fn umbenennen(&mut self) {
        let v = self.z.tisch.gewaehlt(); let [e] = v[..] else { return }; if !e.datei() { return } let app = e.art == E::App; let (id, n) = (e.id.clone(), if app { e.name.clone() } else { e.pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }); let bis = if app || e.art == E::Ordner { 0 } else { n.rfind('.').filter(|i| *i > 0).unwrap_or(0) };
        let Some(r) = self.z.tisch.feldlage(&id) else { return }; let Some(i) = self.tischnr() else { return }; let (o, s) = (self.fl[i].ausgabe.clone(), self.fl[i].schirm); let (b, _) = ansicht::tisch::NAME; let x = (r.x + (r.b - b) / 2.0).clamp(4.0, s.0 - b - 4.0) - RAND; let y = r.y + self.z.tisch.raster.bild + 10.0 - RAND;
        self.z.tisch.feld = Feld { stelle: if bis > 0 { bis } else { n.len() }, text: n, alles: true, geheim: false, bis }; self.z.tisch.fehler = false; self.z.tisch.name = Some(id); let n = self.z.tisch.name.take(); self.karte(Art::Name, &o, (x, y)); self.z.tisch.name = n
    }
    /// Enter oder Klick daneben übernimmt; ein ungültiger Name bleibt mit rotem Rand stehen
    pub fn name_uebernehmen(&mut self, bleiben: bool) {
        let Some(e) = self.z.tisch.name.as_ref().and_then(|n| self.z.tisch.finden(n)).cloned() else { return self.zu() }; let n = self.z.tisch.feld.text.trim().to_string(); let app = e.art == E::App; let alt = if app { e.name.clone() } else { e.pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
        // Apps und Verweise zeigen ihren Namen ohne die Endung der Datei
        let gleich = n == alt; let n = if app && !n.is_empty() { format!("{n}.desktop") } else { n }; if gleich { self.z.tisch.name = None; return self.zu() } if !schreibtisch::name_erlaubt(&n) || std::fs::symlink_metadata(e.pfad.with_file_name(&n)).is_ok() { if bleiben { self.z.tisch.fehler = true; self.schmutz(Art::Name) } else { self.z.tisch.name = None; self.zu() } return }
        // Der neue Name übernimmt den Platz des alten
        let neu = schreibtisch::kennung(&n); if let Some(p) = self.z.einst.desktop.plaetze.get(&e.id).copied() { self.z.einst.desktop.plaetze.insert(neu.clone(), p); self.z.einst.speichern() } self.z.tisch.wahl = HashSet::from([neu.clone()]); self.tisch.anker = Some(neu); self.dienste.tun(Befehl::Dateien(Dateitun::Umbenennen(e.pfad.clone(), n))); self.z.tisch.name = None; self.zu()
    }

    // ---- Zwischenablage
    fn in_zwischenablage(&mut self, v: Vec<PathBuf>, schnitt: bool) {
        let (Some(m), Some(g)) = (&self.daten_verw, &self.daten_ger) else { return }; let mut arten = vec![LISTE, GNOME, "text/plain;charset=utf-8", "text/plain"]; if schnitt { arten.push(SCHNITT) } let q = m.create_copy_paste_source(&self.qh, arten); q.set_selection(g, self.serie);
        self.z.tisch.schnitt = if schnitt { v.iter().cloned().collect() } else { HashSet::new() }; self.tisch.zwischen = Some((q, v, schnitt)); self.tischganz()
    }
    /// Liegen Dateien in der Zwischenablage?
    pub fn dateien_da(&self) -> bool { self.daten_ger.as_ref().and_then(|g| g.data().selection_offer()).is_some_and(|a| a.with_mime_types(|m| m.iter().any(|m| m == LISTE))) }
    fn tisch_einfuegen(&mut self) {
        let Some(a) = self.daten_ger.as_ref().and_then(|g| g.data().selection_offer()) else { return }; let hat = |k: &str| a.with_mime_types(|m| m.iter().any(|m| m == k)); if !hat(LISTE) { return }
        let Ok(r) = a.receive(LISTE.into()) else { return }; let s = hat(SCHNITT).then(|| a.receive(SCHNITT.into()).ok()).flatten(); let _ = self.conn.flush(); let ev = self.ev.clone();
        std::thread::spawn(move || { let u = schreibtisch::adressen(&lesen(r)); let s = s.map(lesen).is_some_and(|s| s.starts_with('1')); let _ = ev.send(Ereignis::Eingefuegt(u, s)); });
    }

    // ---- Ziehen und Ablegen
    fn ziehen_an(&mut self) {
        let Some(i) = self.tischnr() else { return }; let (Some(m), Some(g)) = (&self.daten_verw, &self.daten_ger) else { return }; let dateien = self.gewaehlte_dateien(); let mut arten = vec![EIGEN]; if !dateien.is_empty() { arten.extend([LISTE, "text/plain;charset=utf-8"]) }
        let q = m.create_drag_and_drop_source(&self.qh, arten, DndAction::Copy | DndAction::Move); let flaeche = self.comp.create_surface(&self.qh); let s = self.fl[i].s.ceil().max(1.0); let (b, h) = (76.0, 70.0); let (pb, ph) = ((b * s) as i32, (h * s) as i32); let f = self.farben();
        let bild = SlotPool::new((pb * ph * 4) as usize, &self.shm).ok().and_then(|mut p| { let (u, c) = p.create_buffer(pb, ph, pb * 4, wl_shm::Format::Argb8888).ok()?; if let Some(pm) = PixmapMut::from_bytes(c, pb as u32, ph as u32) { ansicht::tisch::ziehbild(&mut Leinwand::bild_neu(pm, s, &mut self.mittel, (0.0, 0.0)), &self.z, f) } malen::nach_bgra(c); Some((p, u)) });
        q.start_drag(g, self.fl[i].layer.wl_surface(), Some(&flaeche), self.serie); if let Some((_, u)) = &bild { flaeche.set_buffer_scale(s as i32); if flaeche.version() >= 5 { flaeche.offset(-30, -30) } let _ = u.attach_to(&flaeche); flaeche.damage_buffer(0, 0, pb, ph); flaeche.commit() }
        self.tisch.quelle = Some(Ziehbild { quelle: q, flaeche, _pool: bild, dateien }); self.z.tisch.zieht = true; self.unter_maus(None); self.tischganz()
    }
    fn ziehen_aus(&mut self) { self.tisch.quelle = None; self.z.tisch.zieht = false; self.z.tisch.ziel = None; self.tischganz() }
    /// Ordner, Laufwerk oder Papierkorb unter der Maus, wenn er nicht selbst gezogen wird
    fn ablageziel(&self, x: f32, y: f32) -> Option<String> { let t = &self.z.tisch; t.treffer(x, y).filter(|e| matches!(e.art, E::Ordner | E::Heim | E::Laufwerk | E::Papierkorb) && !(t.zieht && t.wahl.contains(&e.id))).map(|e| e.id.clone()) }
    fn ziehen_ueber(&mut self, x: f32, y: f32) {
        self.tisch.wo = (x, y); let Some(a) = self.daten_ger.as_ref().and_then(|g| g.data().drag_offer()) else { return }; let hat = |k: &str| a.with_mime_types(|m| m.iter().any(|m| m == k)); let eigen = self.tisch.quelle.is_some() && hat(EIGEN);
        let art = if !self.tisch.auf_tisch { None } else if eigen { Some(EIGEN) } else if hat(LISTE) { Some(LISTE) } else { None }; a.accept_mime_type(a.serial, art.map(String::from)); let w = if art.is_none() { DndAction::None } else if eigen { DndAction::Move } else { DndAction::Copy }; a.set_actions(w, w);
        let ziel = if art.is_some() && (!eigen || !self.gewaehlte_dateien().is_empty()) { self.ablageziel(x, y) } else { None }; if ziel != self.z.tisch.ziel { let alt = std::mem::replace(&mut self.z.tisch.ziel, ziel.clone()); self.tischneu(alt.as_deref()); self.tischneu(ziel.as_deref()) }
    }
    fn in_ziel(&mut self, u: Vec<String>, id: &str) -> bool {
        let Some(e) = self.z.tisch.finden(id).cloned() else { return false }; let d = match e.art { E::Papierkorb => Dateitun::Wegwerfen(u.iter().filter_map(|u| pfad_aus_adresse(u)).collect()), E::Laufwerk => Dateitun::Kopieren(u, e.pfad), _ => Dateitun::Verschieben(u, e.pfad) }; self.dienste.tun(Befehl::Dateien(d)); true
    }
    /// Eigene Symbole losgelassen: in einen Ordner oder an einen neuen Platz
    fn eigene_ablegen(&mut self) {
        let dateien = self.tisch.quelle.as_ref().map(|q| q.dateien.clone()).unwrap_or_default(); if let Some(z) = self.z.tisch.ziel.take() { self.in_ziel(dateien.iter().map(|p| adresse(p)).collect(), &z); return }
        if self.z.einst.desktop.anordnen { return } let t = &self.z.tisch; let Some(von) = self.tisch.anker.as_ref().and_then(|a| t.eintraege.iter().position(|e| &e.id == a)).map(|i| t.plaetze[i]) else { return }; let nach = t.raster.platz(self.tisch.wo.0, self.tisch.wo.1);
        let neu = schreibtisch::verschieben(&t.eintraege, &t.plaetze, &t.wahl, nach.0 - von.0, nach.1 - von.1, &t.raster); let p = &mut self.z.einst.desktop.plaetze; for (e, q) in t.eintraege.iter().zip(&neu) { p.insert(e.id.clone(), *q); } self.z.tisch.plaetze = neu; self.z.einst.speichern()
    }
    /// Dateien aus einer anderen App losgelassen: fragen, was geschehen soll
    fn abgelegt(&mut self, u: Vec<String>, ort: (f32, f32), ziel: Option<String>) {
        if u.is_empty() { return } let Some(i) = self.tischnr() else { return }; let o = self.fl[i].ausgabe.clone(); let e = ziel.and_then(|z| self.z.tisch.finden(&z).cloned()); if e.as_ref().is_some_and(|e| e.art == E::Papierkorb) { self.in_ziel(u, ":papierkorb"); return }
        self.tisch.hin = e.is_none().then(|| (self.z.tisch.raster.platz(ort.0, ort.1), Instant::now())); let Some(nach) = e.map(|e| e.pfad).or_else(schreibtisch::ordner) else { return }; let p: Vec<Punkt> = self.ablegemenue(u, nach); self.kontext(p, &o, ort)
    }
}
static EMPTY: std::sync::OnceLock<std::collections::BTreeMap<String, (i32, i32)>> = std::sync::OnceLock::new();

impl DataDeviceHandler for Schale {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64, s: &WlSurface) { self.tisch.auf_tisch = self.tischnr().is_some_and(|i| self.fl[i].layer.wl_surface() == s); self.ziehen_ueber(x as f32, y as f32) }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) { self.tisch.auf_tisch = false; if let Some(z) = self.z.tisch.ziel.take() { self.tischneu(Some(&z)) } }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) { self.ziehen_ueber(x as f32, y as f32) }
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) { let da = self.dateien_da(); let mut anders = false; for p in self.z.kontext.punkte.iter_mut().filter(|p| p.aktion == A::Tisch(T::Einfuegen)) { anders |= p.aktiv != da; p.aktiv = da } if anders { self.schmutz(Art::Kontext) } }
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(a) = self.daten_ger.as_ref().and_then(|g| g.data().drag_offer()) else { return }; let hat = |k: &str| a.with_mime_types(|m| m.iter().any(|m| m == k));
        if self.tisch.quelle.is_some() && hat(EIGEN) { if self.tisch.auf_tisch { self.eigene_ablegen() } if !a.selected_action.is_empty() { a.finish() } a.destroy(); return self.ziehen_aus() }
        let ziel = self.z.tisch.ziel.take(); self.tischneu(ziel.as_deref()); if !self.tisch.auf_tisch || !hat(LISTE) { return a.destroy() } let Ok(r) = a.receive(LISTE.into()) else { return a.destroy() }; let _ = self.conn.flush();
        self.tisch.abgelegt = Some((self.tisch.wo, ziel)); self.tisch.angebot = Some(a); let ev = self.ev.clone(); std::thread::spawn(move || { let _ = ev.send(Ereignis::Abgelegt(schreibtisch::adressen(&lesen(r)))); });
    }
}
impl DataOfferHandler for Schale { fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {} fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {} }
impl DataSourceHandler for Schale {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, q: &WlDataSource, art: String, mut fd: WritePipe) {
        let (v, schnitt) = match (&self.tisch.zwischen, &self.tisch.quelle) { (Some((z, v, s)), _) if z.inner() == q => (v.clone(), *s), (_, Some(z)) if z.quelle.inner() == q => (z.dateien.clone(), false), _ => return };
        let t = match art.as_str() { LISTE => uris(&v), SCHNITT => if schnitt { "1" } else { "0" }.into(), GNOME => format!("{}\n{}", if schnitt { "cut" } else { "copy" }, v.iter().map(|p| adresse(p)).collect::<Vec<_>>().join("\n")), EIGEN => String::new(), _ => v.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n") };
        std::thread::spawn(move || { let _ = fd.write_all(t.as_bytes()); });
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, q: &WlDataSource) { if self.tisch.quelle.as_ref().is_some_and(|z| z.quelle.inner() == q) { self.ziehen_aus() } else if self.tisch.zwischen.as_ref().is_some_and(|z| z.0.inner() == q) { self.tisch.zwischen = None; self.z.tisch.schnitt.clear(); self.tischganz() } }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, q: &WlDataSource) { if self.tisch.quelle.as_ref().is_some_and(|z| z.quelle.inner() == q) { self.ziehen_aus() } }
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
