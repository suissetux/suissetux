// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bedienung des Startmenüs: Ziehen, Grösse ändern, Ordner, Einrichten
use crate::{aktion::{Aktion as A, Schalter}, ansicht::start::{gefunden, karten}, baukasten::Feld, daten::*, flaeche::Art, wayland::{Schale, Spaeter}, zustand::*};
use kern::{apps::Gruppe, einstellungen::{EigenerOrt, Einstellungen, Lage}, kategorie, t, tf};
use smithay_client_toolkit::seat::pointer::CursorIcon;
use std::{sync::Arc, time::Duration};
use wayland_client::protocol::wl_output::WlOutput;

fn feld(text: &str, alles: bool) -> Feld { Feld { text: text.into(), stelle: text.len(), alles: alles && !text.is_empty(), geheim: false, bis: 0 } }
/// Setzt `id` vor einen anderen Eintrag oder ans Ende
pub fn einfuegen(liste: &mut Vec<String>, id: &str, vor: Option<&str>) { if vor == Some(id) { return } liste.retain(|x| x != id); let i = vor.and_then(|v| liste.iter().position(|x| x == v)).unwrap_or(liste.len()); liste.insert(i, id.into()) }
impl Schale {
    fn start_offen(&self) -> Option<usize> { self.fl.iter().position(|f| f.art == Art::Start && !f.zu) }
    fn start_oeffnen(&mut self, o: &WlOutput) { self.z.start = Start::default(); self.plaetze_neu(); self.benutzerbild(); self.dienste.tun(Befehl::Zuletzt); self.wetter_holen(false); self.karte(Art::Start, o, (0.0, 0.0)) }
    pub fn plaetze_neu(&mut self) {
        let e = &self.z.einst.menue; self.z.start.plaetze = kern::orte::alle().into_iter().filter(|o| !e.orte_aus.contains(&o.adresse)).chain(e.eigene_orte.iter().map(|o| kern::orte::Ort { name: o.name.clone(), adresse: o.adresse.clone(), symbol: if o.adresse.starts_with("file:") { "folder" } else { "folder-network" }.into() })).collect();
        // Der Papierkorb zeigt auch hier, ob etwas darin liegt. Der Desktop weiss es schon; hier wird nie auf ein Laufwerk gewartet
        if self.z.tisch.voll { for o in &mut self.z.start.plaetze { if o.symbol == "user-trash" { o.symbol = "user-trash-full".into() } } }
    }
    /// Bild aus der Benutzerverwaltung; nur neu lesen, wenn es sich geändert hat
    fn benutzerbild(&mut self) {
        let h = kern::heim_ordner(); let konto = std::env::var("USER").ok().filter(|u| kategorie::gueltig(u)).map(|u| std::path::Path::new("/var/lib/AccountsService/icons").join(u));
        let da = [Some(h.join(".face.icon")), Some(h.join(".face")), konto].into_iter().flatten().find_map(|p| { let m = std::fs::metadata(&p).ok()?; (m.is_file() && m.len() < 20 << 20).then(|| (p, m.modified().ok())) }); if da == self.bildstand { return }
        self.z.bilder.remove("benutzer"); if let Some(b) = da.as_ref().and_then(|d| malen::bilddatei(&d.0, 96, 96)) { self.z.bilder.insert("benutzer".into(), Arc::new(b)); } self.bildstand = da
    }
    /// Fläche an neue Masse oder Lage anpassen
    pub fn start_anpassen(&mut self) { for f in self.fl.iter_mut().filter(|f| f.art == Art::Start && !f.zu) { f.anpassen(&self.z, &mut self.mittel) } }
    fn start_schmutz(&mut self) { for f in self.fl.iter_mut().filter(|f| f.art == Art::Start) { f.fokus = None; f.neu_zeichnen() } }
    fn melden(&mut self, text: String, rueck: Option<Rueck>) { let m = Some(Meldung { text, rueck }); self.z.start.meldung = m.clone(); self.z.start.meldung_alt = m; self.meldung_nr += 1; self.spaeter(Duration::from_secs(8), Spaeter::Startmeldung(self.meldung_nr)); self.start_schmutz() }

    // ---- Ziehen
    /// Maustaste gedrückt: am Rand beginnt das Ändern der Grösse
    pub fn start_druck(&mut self, i: usize, x: f32, y: f32) {
        self.fl[i].druck = (x, y); if !self.fl[i].gedrueckt.as_deref().is_some_and(|g| g.starts_with("griff:")) { return } let f = &mut self.fl[i]; let o = f.ursprung(&self.z); let k = karten(&self.z, f.masse(), f.schirm).1;
        self.z.start.griff = Some((o.0 + x, o.1 + y, k.b as u32, k.h as u32)); f.anpassen(&self.z, &mut self.mittel)
    }
    /// Gibt `true` zurück, wenn gerade gezogen wird
    pub fn start_bewegt(&mut self, i: usize, x: f32, y: f32) -> bool {
        if let Some((x0, y0, b0, h0)) = self.z.start.griff {
            // Bis KWin die Fläche vergrössert hat, stimmt die Lage noch nicht
            let f = &mut self.fl[i]; if !f.ganz() { return true } let o = f.ursprung(&self.z); let (dx, dy) = (o.0 + x - x0, o.1 + y - y0); let e = &mut self.z.einst.menue; let mal = if e.lage == Lage::Mitte { 2.0 } else { 1.0 };
            match f.gedrueckt.as_deref() { Some("griff:oben") => e.hoehe = (h0 as f32 - dy).clamp(420.0, 1600.0) as u32, Some("griff:links") => e.breite = (b0 as f32 - dx * mal).clamp(460.0, 1600.0) as u32, Some("griff:rechts") => e.breite = (b0 as f32 + dx * mal).clamp(460.0, 1600.0) as u32, _ => {} }
            let k = karten(&self.z, f.schirm, f.schirm).1; let e = &mut self.z.einst.menue; e.breite = e.breite.min((k.b as u32).max(460)); e.hoehe = e.hoehe.min((k.h as u32).max(420)); f.neu_zeichnen(); return true
        }
        if self.z.start.zug.is_none() { let f = &self.fl[i]; let Some(g) = f.gedrueckt.clone() else { return false }; if (x - f.druck.0).hypot(y - f.druck.1) < 8.0 { return false } let Some(q) = self.zug_von(&g, (x, y)) else { return false }; self.hinweis_weg(); self.z.start.zug = Some(q); self.zeiger(CursorIcon::Grabbing) }
        if let Some(q) = &mut self.z.start.zug { q.pos = (x, y) } self.zug_ziel(i); self.blaettern(i); true
    }
    fn zug_von(&self, id: &str, pos: (f32, f32)) -> Option<Zug> {
        let (art, id) = id.split_once(':')?; let z = &self.z;
        if art == "kat" { let v = z.kategorien(); let n = v.iter().position(|k| k.gruppe.kennung() == id)?; return Some(Zug { art: Zugart::Kategorie(n), id: id.into(), name: v[n].name.clone(), symbol: String::new(), pos, ziel: Ziel::Keins }) }
        let a = z.app(id)?; let art = match art { "pin" => Zugart::Angeheftet(z.angeheftet().iter().position(|a| a.id == id)?), "app" | "mini" | "oapp" => Zugart::App, _ => return None }; Some(Zug { art, id: id.into(), name: a.name.clone(), symbol: symbol(a), pos, ziel: Ziel::Keins })
    }
    fn zug_ziel(&mut self, i: usize) {
        let Some(q) = &self.z.start.zug else { return }; let (x, y) = q.pos; let unten = if matches!(q.art, Zugart::Kategorie(_)) { None } else { self.leistenplatz(i, x, y) }; let war = matches!(q.ziel, Ziel::Leiste(_));
        let vorher = match q.ziel { Ziel::Tisch(p) => Some(p), _ => None }; let tisch = if unten.is_none() && !matches!(q.art, Zugart::Kategorie(_)) { self.tischplatz(i, x, y) } else { None }; if vorher != tisch { for p in [vorher, tisch].into_iter().flatten() { self.tischfeld(p) } }
        let Some(q) = &self.z.start.zug else { return }; let f = &self.fl[i]; let (an, kat) = (f.marke("angeheftet"), f.marke("kategorien"));
        let ziel = if let Some(n) = unten { Ziel::Leiste(n) } else if let Some(p) = tisch { Ziel::Tisch(p) } else { match q.art { Zugart::Kategorie(_) => kat.and_then(|k| k.luecke(x, y)).map(Ziel::Kategorien), _ => an.and_then(|a| a.luecke(x, y)).map(Ziel::Anheften).or_else(|| { let n = kat?.feld(x, y)?; let eigen = self.z.app(&q.id)?.gruppe(); (self.z.kategorien().get(n)?.gruppe != eigen).then_some(Ziel::In(n)) }) }.unwrap_or_default() }; if war || unten.is_some() { self.schmutz(Art::Leiste) }
        if let Some(q) = &mut self.z.start.zug { q.ziel = ziel } self.fl[i].neu_zeichnen()
    }
    /// Nahe am oberen oder unteren Rand rollt die Liste von selbst weiter
    pub fn blaettern(&mut self, i: usize) { let nr = self.fl[i].nr; if self.blaettert || self.rand(i) == 0.0 { return } self.blaettert = true; self.spaeter(Duration::from_millis(16), Spaeter::Blaettern(nr)) }
    fn rand(&self, i: usize) -> f32 { let Some(q) = &self.z.start.zug else { return 0.0 }; let Some(r) = self.fl[i].rollstand("seite") else { return 0.0 }; let (oben, unten) = (q.pos.1 - r.r.y, r.r.y + r.r.h - q.pos.1); if oben < 44.0 && r.ziel > 0.0 { -((44.0 - oben) / 44.0).clamp(0.1, 1.0) } else if unten < 44.0 && r.ziel < r.hoechst() { ((44.0 - unten) / 44.0).clamp(0.1, 1.0) } else { 0.0 } }
    pub fn blaettern_weiter(&mut self, nr: u64) { self.blaettert = false; let Some(i) = self.fl.iter().position(|f| f.nr == nr && !f.zu) else { return }; let v = self.rand(i); if v == 0.0 { return } if let Some(r) = self.fl[i].rollbar("seite") { r.ziel = (r.ziel + 12.0 * v).clamp(0.0, r.hoechst()) } self.zug_ziel(i); self.blaettern(i) }
    /// Maustaste los; `true`, wenn damit ein Ziehen endet
    pub fn start_los(&mut self) -> bool {
        if self.z.start.griff.take().is_some() { self.gespeichert(); self.start_anpassen(); return true } let Some(q) = self.z.start.zug.take() else { return false }; self.zeiger(CursorIcon::Default);
        match q.ziel {
            Ziel::Keins => {}
            Ziel::Tisch(p) => { self.tischfeld(p); self.auf_den_desktop(&q.id, Some(p)) }
            Ziel::Leiste(n) => { let neu = !self.z.einst.leiste.contains(&q.id); self.einreihen(&q.id, n); self.gespeichert(); if neu { self.melden(tf("„{}“ an die Leiste angeheftet.", &q.name), Some(Rueck::Leiste(q.id))) } }
            Ziel::Anheften(n) => { let vor = self.z.angeheftet().get(n).map(|a| a.id.clone()); let neu = !self.z.einst.start.contains(&q.id); einfuegen(&mut self.z.einst.start, &q.id, vor.as_deref()); self.z.start.ordner = None; self.gespeichert(); if neu { self.melden(tf("„{}“ angeheftet.", &q.name), Some(Rueck::Angeheftet(q.id))) } }
            Ziel::In(n) => if let Some(g) = self.z.kategorien().get(n).map(|k| k.gruppe) { let f = Some(Verschiebung { id: q.id, name: q.name, nach: g }); self.z.start.ordner = None; self.z.start.frage = f.clone(); self.z.start.frage_alt = f },
            Ziel::Kategorien(n) => { let v: Vec<Gruppe> = self.z.kategorien().iter().map(|k| k.gruppe).collect(); if let Some(g) = Gruppe::aus(&q.id) && let Some((nachbar, davor)) = v.get(n).map(|g| (*g, true)).or(v.last().map(|g| (*g, false))) { self.z.einst.menue.reihenfolge = self.z.versetzt(g, nachbar, davor); self.gespeichert() } }
        }
        self.start_schmutz(); true
    }
    /// Esc im Startmenü nimmt immer nur das Oberste zurück
    pub fn start_esc(&mut self) {
        let s = &mut self.z.start; if s.zug.take().is_some() { for f in &mut self.fl { f.gedrueckt = None } self.zeiger(CursorIcon::Default) } else if s.griff.take().is_some() { self.z.einst = Einstellungen::laden(); for f in &mut self.fl { f.gedrueckt = None } self.start_anpassen() }
        else if s.frage.is_some() { s.frage = None } else if s.umbenennen { s.umbenennen = false } else if s.ordner.is_some() { s.ordner = None } else if s.einrichten.is_some() { if s.programm.is_some() { s.programm = None; s.feld = None } else { s.einrichten = None; s.feld = None } } else if !s.suche.text.is_empty() { s.suche.leeren(); self.suche_neu() } else { return self.zu() }
        self.start_schmutz()
    }

    /// Verknüpfung zu einer App auf den Desktop legen, auf Wunsch an einen bestimmten Platz
    pub fn auf_den_desktop(&mut self, id: &str, platz: Option<(i32, i32)>) {
        let Some((name, datei)) = self.z.app(id).map(|a| (a.name.clone(), a.datei.clone())) else { return }; let Some(o) = kern::schreibtisch::ordner() else { return self.melden(t("Das hat nicht geklappt").into(), None) };
        if self.z.tisch.eintraege.iter().any(|e| e.pfad.file_name() == datei.file_name()) { return self.melden(tf("„{}“ liegt schon auf dem Desktop.", &name), None) }
        if let Some(p) = platz { self.tisch.hin = Some((p, std::time::Instant::now())) } self.dienste.tun(Befehl::Dateien(Dateitun::Verknuepfen(vec![kern::orte::adresse(&datei)], o))); self.melden(tf("„{}“ liegt jetzt auf dem Desktop.", &name), None)
    }

    // ---- Textfelder
    /// Feld, in das im Startmenü getippt wird; leer = Suche
    pub fn startfeld(&self) -> Option<&'static str> { let s = &self.z.start; if s.frage.is_some() { None } else if s.einrichten.is_some() { s.feld } else if s.umbenennen { Some("ordnername") } else { Some("") } }
    pub fn start_getippt(&mut self) {
        // Die Blase gehört zu dem, was eben noch unter der Maus lag
        self.hinweis_weg();
        match self.startfeld() {
            Some("") => { self.z.start.ordner = None; self.suche_neu() } Some("knopftext") => { let v: String = self.z.start.feld("knopftext").text.chars().take(40).collect(); self.z.einst.menue.knopftext = v; self.gespeichert() }
            Some("wetterort") => {
                // Schon beim Tippen suchen: kurz warten, damit nicht jeder Buchstabe eine Abfrage auslöst. Die letzten Treffer bleiben stehen, bis neue da sind.
                self.such_nr += 1; self.z.start.ort_fehler = None; if self.ortswort().is_some() { self.spaeter(Duration::from_millis(250), Spaeter::Orte(self.such_nr)) } else { self.z.start.orte = None }
            } _ => self.z.start.feld_fehler = false,
        }
    }
    /// Suchwort für den Ort: ab zwei Zeichen
    fn ortswort(&self) -> Option<String> { let w = self.z.start.feld("wetterort").text.trim(); (w.chars().count() >= 2).then(|| w.to_string()) }
    pub fn orte_suchen(&mut self, nr: u64) {
        if nr != self.such_nr || self.startfeld() != Some("wetterort") { return } let Some(w) = self.ortswort() else { return }; if self.z.start.orte.is_none() { self.z.start.ort_fehler = Some("Wird geladen …") } self.dienste.tun(Befehl::Orte(nr, w)); self.start_schmutz()
    }
    pub fn start_eingabe(&mut self, o: &WlOutput) {
        if let Some(q) = &self.z.start.frage { let a = A::Verschieben(q.id.clone(), q.nach); return self.tun(a, o, (0.0, 0.0)) }
        match self.startfeld() {
            Some("") => { let w = self.z.start.wort().to_string(); if !w.is_empty() && let Some(f) = gefunden(&self.z, &w).into_iter().next() { self.tun(f.tun, o, (0.0, 0.0)) } }
            Some("ordnername") => self.tun(A::Umbenennen(false), o, (0.0, 0.0)), Some("progname" | "progbefehl") => { let v = self.z.start.programm.as_ref().and_then(|p| self.z.app(p)).is_some_and(|a| a.versteckt); self.tun(A::ProgrammSichern(v), o, (0.0, 0.0)) } Some("ortname" | "ortadresse") => self.tun(A::OrtDazu, o, (0.0, 0.0)),
            // Enter nimmt den ersten Treffer; ist noch keiner da, wird sofort gesucht
            Some("wetterort") => if let Some(ort) = self.ortswort().and_then(|w| self.z.start.orte.as_ref()?.first().filter(|o| kern::suche::schlicht(&o.name).starts_with(&kern::suche::schlicht(&w))).cloned()) { self.tun(A::OrtWaehlen(ort), o, (0.0, 0.0)) } else { self.such_nr += 1; self.orte_suchen(self.such_nr) },
            _ => {}
        }
    }

    // ---- Aktionen
    fn apps_neu_lesen(&mut self) { self.z.apps = kern::apps::alle(); self.z.zuordnen(); self.alles_schmutz_ohne_grund() }
    /// Gewähltes Bild als Symbol der App übernehmen
    pub fn programmsymbol(&mut self, id: &str, bild: String) {
        // Steht die App gerade offen, gilt, was in den Feldern getippt wurde; ein leeres Feld lässt das Bisherige
        let s = &self.z.start; let getippt = |n: &'static str| (s.programm.as_deref() == Some(id)).then(|| s.feld(n).text.trim().to_string()).filter(|t| !t.is_empty());
        let Some((datei, w)) = self.z.app(id).map(|a| (a.datei.clone(), kategorie::Aenderung { name: getippt("progname").unwrap_or_else(|| a.name.clone()), exec: getippt("progbefehl").unwrap_or_else(|| a.exec.clone()), versteckt: a.versteckt, symbol: Some(bild) })) else { return };
        match kategorie::bearbeiten(id, &datei, &w) { Ok(()) => { self.apps_neu_lesen(); self.alles_schmutz() } Err(e) => eprintln!("Symbol von {id}: {e}") }
    }
    fn programm_oeffnen(&mut self, id: Option<String>) { let s = &mut self.z.start; s.feld_fehler = false; s.feld = None; s.programm = None; if let Some(a) = id.as_ref().and_then(|i| self.z.apps.iter().find(|a| &a.id == i)) { s.felder.insert("progname", feld(&a.name, false)); s.felder.insert("progbefehl", feld(&a.exec, false)); s.feld = Some("progname"); s.programm = id } self.start_schmutz() }
    pub fn start_tun(&mut self, a: A, o: &WlOutput, ort: (f32, f32)) {
        match a {
            A::Start => if self.fl.iter().any(|f| f.art == Art::Start && !f.zu && &f.ausgabe == o) { self.zu() } else { self.start_oeffnen(o) },
            A::MehrAngeheftet => { let s = &mut self.z.start; s.mehr_angeheftet = !s.mehr_angeheftet; self.start_schmutz() } A::MehrEmpfohlen => { let s = &mut self.z.start; s.mehr_empfohlen = !s.mehr_empfohlen; self.start_schmutz() }
            A::Ansicht(a) => { self.z.einst.menue.ansicht = a; self.gespeichert() }
            A::Ordner(g) => { let s = &mut self.z.start; s.ordner = g; if g.is_some() { s.ordner_alt = g; for f in &mut self.fl { f.rolle_weg("ordner"); } } s.umbenennen = false; self.start_schmutz() }
            A::KategorieName(g) => { self.start_tun(A::Ordner(Some(g)), o, ort); self.start_tun(A::Umbenennen(true), o, ort) }
            A::Umbenennen(an) => { let Some(g) = self.z.start.ordner else { return }; if an { let n = self.z.gruppenname(g); self.z.start.felder.insert("ordnername", feld(&n, true)); self.z.start.umbenennen = true } else { let n: String = self.z.start.feld("ordnername").text.trim().chars().take(60).collect(); let m = &mut self.z.einst.menue.namen; if n.is_empty() || n == g.name() { m.remove(g.kennung()); } else { m.insert(g.kennung().into(), n); } self.z.start.umbenennen = false; self.gespeichert() } self.start_schmutz() }
            A::KategorieMenue(g) => { let p = self.kategoriemenue(g); self.kontext(p, o, ort) }
            A::KategorieSchieben(g, n) => {
                let v: Vec<Gruppe> = if self.z.start.einrichten.is_some() { self.z.gruppen() } else { self.z.kategorien().iter().map(|k| k.gruppe).collect() }; let Some(p) = v.iter().position(|x| *x == g) else { return }; let q = p as i32 + n; if q < 0 || q as usize >= v.len() { return }
                self.z.einst.menue.reihenfolge = self.z.versetzt(g, v[q as usize], n < 0); self.gespeichert()
            }
            A::KategorieZeigen(g, an) => { let v = &mut self.z.einst.menue.ausgeblendet; v.retain(|x| x != g.kennung()); if !an { v.push(g.kennung().into()) } self.gespeichert() } A::KategorienZurueck => { let m = &mut self.z.einst.menue; m.reihenfolge.clear(); m.namen.clear(); self.gespeichert() }
            A::Verschieben(id, g) => { self.z.start.frage = None; let Some((name, datei)) = self.z.app(&id).map(|a| (a.name.clone(), a.datei.clone())) else { return };
                match kategorie::verschieben(&id, &datei, g) { Ok(()) => { self.apps_neu_lesen(); let ziel = self.z.gruppenname(g); self.melden(t("„{}“ ist jetzt in „{2}“.").replacen("{}", &name, 1).replacen("{2}", &ziel, 1), Some(Rueck::Verschoben(id))) } Err(e) => { eprintln!("Verschieben von {id}: {e}"); self.melden(t("Das hat nicht geklappt").into(), None) } } }
            A::VerschiebenNein => { self.z.start.frage = None; self.start_schmutz() }
            A::Rueckgaengig => { let Some(m) = self.z.start.meldung.take() else { return }; match m.rueck { Some(Rueck::Verschoben(id)) => match kategorie::zuruecksetzen(&id) { Ok(()) => { self.apps_neu_lesen(); self.melden(t("Rückgängig gemacht.").into(), None) } Err(e) => { eprintln!("Rückgängig für {id}: {e}"); self.melden(t("Das hat nicht geklappt").into(), None) } }, Some(Rueck::Angeheftet(id)) => { Einstellungen::anheften(&mut self.z.einst.start, &id, false); self.gespeichert() } Some(Rueck::Leiste(id)) => { Einstellungen::anheften(&mut self.z.einst.leiste, &id, false); self.gespeichert() } None => {} } self.start_schmutz() }
            A::Einrichten(r) => {
                if self.start_offen().is_none() { self.start_oeffnen(o) } let kein_ort = self.z.einst.wetter.ort.is_none(); let text = self.z.einst.menue.knopftext.clone(); let s = &mut self.z.start; s.suche.leeren(); s.treffer.clear(); s.ordner = None; s.umbenennen = false; s.programm = None; s.feld_fehler = false; s.orte = None; s.ort_fehler = None; s.einrichten = r; s.felder.clear(); s.felder.insert("knopftext", feld(&text, false));
                s.feld = match r { Some(Reiter::Wetter) if kein_ort => Some("wetterort"), _ => None }; self.start_schmutz()
            }
            A::OrtSuche => { self.start_tun(A::Einrichten(Some(Reiter::Wetter)), o, ort); self.z.start.feld = Some("wetterort"); self.start_schmutz() }
            A::Feld(n) => { let s = &mut self.z.start; let f = s.felder.entry(n).or_default(); f.rand(true); s.feld = Some(n); s.feld_fehler = false; self.start_schmutz() }
            A::Stufe(w, n) => { w.stufe(&mut self.z.einst, n); self.gespeichert(); self.start_anpassen() } A::Lage(l) => { self.z.einst.menue.lage = l; self.gespeichert(); self.start_anpassen() }
            A::Um(s) => {
                let f = self.z.fahrenheit(); let e = &mut self.z.einst; let m = &mut e.menue; let um = |v: &mut Vec<String>, k: &str| if v.iter().any(|x| x == k) { v.retain(|x| x != k) } else { v.push(k.into()) };
                match &s { Schalter::Wetter => e.wetter.an = !e.wetter.an, Schalter::WetterRechts => e.wetter.rechts = !e.wetter.rechts, Schalter::Fahrenheit => e.wetter.fahrenheit = Some(!f), Schalter::Empfohlen => m.empfohlen = !m.empfohlen, Schalter::Alle => m.alle = !m.alle, Schalter::Benutzer => m.benutzer = !m.benutzer, Schalter::Orte => m.orte = !m.orte, Schalter::Knopf(k) => um(&mut m.knoepfe, k), Schalter::Ort(a) => um(&mut m.orte_aus, a) }
                if s == Schalter::Wetter && !self.z.einst.wetter.an { self.wetter_weg() } self.gespeichert(); if s == Schalter::Wetter { self.wetter_holen(false) } self.plaetze_neu(); self.start_anpassen()
            }
            A::OrtWeg(i) => { let v = &mut self.z.einst.menue.eigene_orte; if i < v.len() { v.remove(i); } self.gespeichert(); self.plaetze_neu() }
            A::OrtDazu => { let s = &mut self.z.start; let name = s.feld("ortname").text.trim().to_string(); let Some(a) = kern::orte::aus_eingabe(&s.feld("ortadresse").text) else { s.feld_fehler = true; return self.start_schmutz() }; let name = if name.is_empty() { kern::zuletzt::pfad_aus_adresse(&a).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| a.clone()) } else { name };
                s.felder.remove("ortname"); s.felder.remove("ortadresse"); s.feld = None; s.feld_fehler = false; self.z.einst.menue.eigene_orte.push(EigenerOrt { name, adresse: a }); self.gespeichert(); self.plaetze_neu(); self.start_schmutz() }
            A::OrtMenue(a) => { let p = self.ortmenue(&a); self.kontext(p, o, ort) } A::DateiMenue(p) => self.dateimenue(vec![p], o, ort, false), A::KategorieWahl(id) => { let p = self.kategoriewahl(&id); self.kontext(p, o, ort) }
            A::OrtWaehlen(w) => { self.z.einst.wetter.ort = Some(w); let s = &mut self.z.start; s.orte = None; s.felder.remove("wetterort"); s.feld = None; self.z.wetter = None; self.gespeichert(); self.wetter_holen(true); self.start_schmutz() }
            A::WetterKlick => if self.z.einst.wetter.ort.is_none() { self.start_tun(A::OrtSuche, o, ort) } else { self.wetter_holen(true); self.start_schmutz() },
            A::Startsymbol(neu) => if neu { self.zu(); self.dienste.tun(Befehl::Startsymbol) } else { self.z.einst.menue.knopfsymbol.clear(); self.gespeichert() },
            A::Programm(id) => { if self.start_offen().is_none() || self.z.start.einrichten != Some(Reiter::Programme) { self.start_tun(A::Einrichten(Some(Reiter::Programme)), o, ort); if let Some(i) = id.as_ref().and_then(|id| self.z.apps.iter().filter(|a| !a.versteckt || a.ausgeblendet).position(|a| &a.id == id)) { self.spaeter(Duration::from_millis(80), Spaeter::Programmseite(i as f32 * 58.0)) } } self.programm_oeffnen(id) }
            A::Programmsymbol(id) => { self.zu(); self.dienste.tun(Befehl::Programmsymbol(id)) }
            A::ProgrammSichern(versteckt) => { let Some((id, datei)) = self.z.start.programm.as_ref().and_then(|p| self.z.app(p)).map(|a| (a.id.clone(), a.datei.clone())) else { return }; let s = &mut self.z.start; let w = kategorie::Aenderung { name: s.feld("progname").text.clone(), exec: s.feld("progbefehl").text.clone(), versteckt, symbol: None }; if w.name.trim().is_empty() || w.exec.trim().is_empty() { s.feld_fehler = true; return self.start_schmutz() }
                match kategorie::bearbeiten(&id, &datei, &w) { Ok(()) => { self.apps_neu_lesen(); self.programm_oeffnen(None) } Err(e) => { eprintln!("Bearbeiten von {id}: {e}"); self.melden(t("Das hat nicht geklappt").into(), None) } } }
            A::ProgrammOriginal => { let Some(id) = self.z.start.programm.clone() else { return }; match kategorie::original(&id) { Ok(()) => { self.apps_neu_lesen(); self.programm_oeffnen(None) } Err(e) => { eprintln!("Original von {id}: {e}"); self.melden(t("Das hat nicht geklappt").into(), None) } } }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn umsortieren() { let v = || ["a", "b", "c"].map(String::from).to_vec(); let n = |id, vor| { let mut l = v(); einfuegen(&mut l, id, vor); l.concat() }; assert_eq!([n("c", Some("a")), n("a", None), n("a", Some("b")), n("b", Some("b")), n("x", Some("c")), n("x", Some("fehlt"))], ["cab", "bca", "abc", "abc", "abxc", "abcx"]) }
}
