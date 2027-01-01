// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Netzlaufwerk verbinden“ (`suissetux-netzlaufwerk [adresse]`): Computer im Netz mit ihren Freigaben zum Anklicken, sonst die Adresse eintippen.
//! Verbunden wird nichts am System: Dolphin und die Dateidialoge öffnen die Adresse selbst (KIO). Dieses Fenster prüft sie vorher, damit eine Fehlermeldung sagt, woran es liegt.
use crate::{baukasten::{Maler, Zonenart, zeichen}, feld::{Feld, Geheim}, fenster::{Art, Inhalt, Lage, Nachricht}, smb::{self, Adresse, Falsch, Grund}, suche::{self, Rechner}, texte::{t, tf}};
use calloop::channel::Sender;
use malen::{Mittel, Rechteck, Stil};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{os::unix::process::CommandExt, process::{Command, Stdio}};

pub const NAME: &str = "suissetux-netzlaufwerk";
const BREITE: f32 = 560.0; const RAND: f32 = 24.0; const ZEILE: f32 = 34.0; const LISTE: f32 = 6.0 * ZEILE + 8.0; const INNEN: f32 = BREITE - 2.0 * RAND;
#[derive(Debug)] pub enum Meldung { Rechner(Rechner), SucheFertig, /// Nummer des Auftrags; ältere Antworten zählen nicht mehr
    Freigaben(u32, Adresse, Result<Vec<String>, Grund>), /// Der getippte Name und der, unter dem der Computer wirklich antwortet („nas“ → „nas.local“)
    Heisst(String, String), Verbunden(u32, Adresse, Result<(), Grund>) }
#[derive(Clone, Debug, PartialEq)] enum Stand { Zu, Laedt, Da(Vec<String>), Anmelden, Fehler }
struct Geraet { r: Rechner, stand: Stand, auf: bool }
#[derive(Clone, Copy, Debug, PartialEq)] enum Zeile { Geraet(usize), Freigabe(usize, usize), /// Hinweis statt Freigaben
    Hinweis(usize) }
pub struct Netz { adresse: Feld, name: Feld, passwort: Feld, merken: bool, seite: bool, tisch: bool, geraete: Vec<Geraet>, sucht: bool, /// Läuft gerade: Nummer des Auftrags
    nr: u32, wartet: bool, /// Für diesen Computer braucht es eine Anmeldung
    anmelden: Option<String>, /// Diesen Namen kennt erst die Suche, die noch läuft
    spaeter: Option<Adresse>, /// Getippter Name → Name, unter dem der Computer antwortet
    heisst: Vec<(String, String)>, fehler: String, stelle: Option<usize>, tx: Option<Sender<Nachricht>> }
impl Netz {
    fn neu(adresse: &str, tx: Option<Sender<Nachricht>>) -> Self { let mut a = Feld::default(); a.ein(adresse); Self { adresse: a, name: Feld::default(), passwort: Feld::geheim(), merken: false, seite: true, tisch: false, geraete: vec![], sucht: false, nr: 0, wartet: false, anmelden: None, spaeter: None, heisst: vec![], fehler: String::new(), stelle: None, tx } }
    fn suchen(&mut self) { let Some(tx) = self.tx.clone() else { return }; if self.sucht { return } self.sucht = true; std::thread::spawn(move || { suche::suchen(&|r| { let _ = tx.send(Nachricht::Netz(Meldung::Rechner(r))); }); let _ = tx.send(Nachricht::Netz(Meldung::SucheFertig)); }); }
    fn zeilen(&self) -> Vec<Zeile> { let mut v = vec![]; for (i, g) in self.geraete.iter().enumerate() { v.push(Zeile::Geraet(i)); if !g.auf { continue } match &g.stand { Stand::Da(f) if !f.is_empty() => v.extend((0..f.len()).map(|j| Zeile::Freigabe(i, j))), Stand::Zu | Stand::Laedt => {} _ => v.push(Zeile::Hinweis(i)) } } v }
    fn adresse_von(&self, z: Zeile) -> Option<Adresse> { let (i, pfad) = match z { Zeile::Geraet(i) | Zeile::Hinweis(i) => (i, vec![]), Zeile::Freigabe(i, j) => (i, vec![match &self.geraete[i].stand { Stand::Da(f) => f.get(j)?.clone(), _ => return None }]) }; let r = &self.geraete[i].r; Some(Adresse { schema: if r.ssh { "sftp" } else { "smb" }.into(), nutzer: String::new(), server: r.server.clone(), port: None, pfad }) }
    /// Getippter Name eines gefundenen Computers: Dann gilt, was die Suche über ihn weiss
    fn gelesen(&self) -> Result<Adresse, Falsch> {
        // Der Anzeigename darf Leerzeichen und Klammern enthalten („Annas MacBook (2)“), eine Adresse nicht: zuerst mit den gefundenen vergleichen
        let t = self.adresse.text().trim(); if let Some(r) = t.strip_prefix(r"\\").or(t.strip_prefix("//")) { let (name, pfad) = r.split_once(['\\', '/']).unwrap_or((r, "")); if let Some(g) = self.geraete.iter().find(|g| g.r.name.eq_ignore_ascii_case(name)) { return Ok(Adresse { server: g.r.server.clone(), ..Adresse::neu(&format!("//x/{pfad}"))? }) } }
        let mut a = Adresse::neu(t)?; if let Some(g) = self.geraete.iter().find(|g| g.r.name.eq_ignore_ascii_case(&a.server)) { a.server = g.r.server.clone() } else if let Some((_, zu)) = self.heisst.iter().find(|(von, _)| von.eq_ignore_ascii_case(&a.server)) { a.server = zu.clone() } Ok(a)
    }
    fn anzeige(&self, server: &str) -> String { self.geraete.iter().find(|g| g.r.server == server).map(|g| g.r.name.as_str()).or_else(|| self.heisst.iter().find(|(_, zu)| zu == server).map(|(von, _)| von.as_str())).unwrap_or(server).to_string() }
    fn auftrag(&mut self, a: Adresse) {
        let Some(tx) = self.tx.clone() else { return }; self.nr += 1; self.wartet = true; self.fehler.clear(); let nr = self.nr; let mit = self.anmelden.as_deref() == Some(a.server.as_str()) && !self.name.ist_leer(); let (nutzer, pw) = if mit { (self.name.text().to_string(), Geheim::new(self.passwort.text().to_string())) } else { (a.nutzer.clone(), Geheim::new(String::new())) }; let (merken, seite, tisch) = (self.merken, self.seite, self.tisch);
        if let Some(g) = self.geraete.iter_mut().find(|g| g.r.server == a.server) && a.pfad.is_empty() && a.schema == "smb" { g.stand = Stand::Laedt; g.auf = true }
        std::thread::spawn(move || {
            // Die Bibliothek verträgt keine zwei Anfragen zugleich
            static SPERRE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let mut a = a; let wie = a.server.clone(); let da = smb::erreichbar(&mut a); if a.server != wie { let _ = tx.send(Nachricht::Netz(Meldung::Heisst(wie, a.server.clone()))); } let smb = a.schema == "smb"; let erg = match da { Err(g) => Err(g), Ok(_) if smb => { let _s = SPERRE.lock(); smb::fragen(&a, &nutzer, &pw) } Ok(_) => Ok(vec![]) };
            if smb && a.pfad.is_empty() { let _ = tx.send(Nachricht::Netz(Meldung::Freigaben(nr, a, erg))); return }
            let erg = erg.map(|_| abschliessen(&a, mit.then_some((nutzer.as_str(), &pw)), merken, seite, tisch)); let _ = tx.send(Nachricht::Netz(Meldung::Verbunden(nr, a, erg)));
        });
    }
    fn verbinden(&mut self, l: &mut Lage) {
        if self.wartet { return } match self.gelesen() {
            Err(f) => { self.fehler = match f { Falsch::Leer => t("Wählen Sie eine Freigabe aus oder geben Sie ihre Adresse ein.").into(), Falsch::Hier => tf("Das ist ein Ordner auf diesem Computer. Gefragt ist die Adresse eines anderen, zum Beispiel {}.", t(BEISPIEL)), Falsch::Unklar => tf("Diese Adresse ist nicht verständlich. Beispiel: {}", t(BEISPIEL)) }; l.fokus = Some("adresse".into()) }
            Ok(a) => { if self.anmelden.as_ref().is_some_and(|s| *s != a.server) { self.anmelden = None } if self.anmelden.is_some() && self.name.ist_leer() { self.fehler = t("Bitte geben Sie den Benutzernamen ein.").into(); l.fokus = Some("name".into()); return } self.auftrag(a) }
        }
    }
    fn klage(&mut self, g: Grund, a: &Adresse, l: &mut Lage) {
        if g == Grund::Unbekannt && let Some(r) = self.geraete.iter().find(|g| g.r.name.eq_ignore_ascii_case(&a.server) && g.r.server != a.server) { let server = r.r.server.clone(); self.auftrag(Adresse { server, ..a.clone() }); return }
        if g == Grund::Unbekannt && self.sucht { self.spaeter = Some(a.clone()); self.wartet = true; return }
        let wer = self.anzeige(&a.server); if g == Grund::Anmeldung {
            let schon = self.anmelden.as_deref() == Some(a.server.as_str()); self.fehler = if schon { t("Benutzername oder Passwort stimmt nicht, oder dieses Konto hat hier keinen Zugriff.").into() } else { String::new() };
            if !schon { self.anmelden = Some(a.server.clone()); self.passwort.leeren(); if !a.nutzer.is_empty() { self.name.setzen(&a.nutzer) } } let feld = if self.name.ist_leer() { "name" } else { "passwort" }; l.fokus = Some(feld.into()); if let Some(f) = self.feld(feld) { f.alles() } return
        }
        self.fehler = match g { Grund::Unbekannt => tf("„{}“ ist in diesem Netzwerk nicht zu finden. Prüfen Sie den Namen oder nehmen Sie die IP-Adresse.", &wer), Grund::Stumm => tf("„{}“ antwortet nicht. Ist der Computer eingeschaltet und im gleichen Netzwerk?", &wer), Grund::Kein => tf("„{}“ ist erreichbar, gibt so aber keine Ordner frei.", &wer), Grund::Fehlt => tf("„{}“ gibt es auf dem anderen Computer nicht. Prüfen Sie die Schreibweise.", &a.pfad.join("/")), Grund::Sonst(n) => tf("Die Verbindung ist fehlgeschlagen (Fehler {}).", &n.to_string()), Grund::Anmeldung => String::new() }
    }
    fn waehlen(&mut self, z: Zeile, l: &mut Lage) {
        self.stelle = self.zeilen().iter().position(|x| *x == z); let Some(a) = self.adresse_von(z) else { return }; self.adresse.setzen(&if a.schema == "smb" && a.server == self.anzeige(&a.server) { a.lesbar() } else if a.schema == "smb" { Adresse { server: self.anzeige(&a.server), ..a.clone() }.lesbar() } else { a.url() }); self.fehler.clear(); l.fokus = Some("liste".into());
        match z { Zeile::Geraet(i) | Zeile::Hinweis(i) if !self.geraete[i].r.ssh => match &self.geraete[i].stand { Stand::Da(_) if z == Zeile::Geraet(i) => self.geraete[i].auf = !self.geraete[i].auf, Stand::Laedt => {} Stand::Anmelden if self.anmelden.as_deref() == Some(a.server.as_str()) => l.fokus = Some("name".into()), _ => { self.geraete[i].stand = Stand::Laedt; self.auftrag(a) } }, _ => {} }
    }
    fn fuss(&mut self, m: &mut Mittel) -> (bool, Vec<String>) { let st = Stil::neu(15.0, 400, malen::Farbe::hex(0)); let nebeneinander = m.textbreite(t(SEITE), &st) + m.textbreite(t(TISCH), &st) + 2.0 * 28.0 + 24.0 <= INNEN; (nebeneinander, if self.fehler.is_empty() { vec![] } else { m.umbruch(&self.fehler, &Stil::neu(13.5, 400, malen::Farbe::hex(0)), INNEN - 26.0, 3) }) }
    fn oben(m: &mut Mittel) -> Vec<String> { m.umbruch(t(EINLEITUNG), &Stil::neu(13.5, 400, malen::Farbe::hex(0)), INNEN - 64.0, 2) }
}
const BEISPIEL: &str = r"\\server\freigabe";
const SEITE: &str = "In der Seitenleiste zeigen"; const TISCH: &str = "Auf den Desktop legen"; const EINLEITUNG: &str = "Öffnen Sie Ordner, die ein anderer Computer oder ein NAS im Netzwerk freigibt.";
/// Zugang hinterlegen, ablegen, öffnen. Klappt das Hinterlegen nicht, fragt Dolphin selbst nach dem Passwort.
/// Der Benutzername gehört in die Adresse: Ohne ihn versucht KIO es zuerst mit dem Namen des angemeldeten Benutzers und fragt trotz gemerktem Passwort nochmals.
fn abschliessen(a: &Adresse, zugang: Option<(&str, &Geheim)>, merken: bool, seite: bool, tisch: bool) {
    let mut a = a.clone(); if let Some((n, p)) = zugang { match tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(crate::Fehler::from).and_then(|r| r.block_on(smb::hinterlegen(&a, n, p, merken))) { Ok(()) => {} Err(e) => eprintln!("Zugang: {e}") } a.nutzer = n.into() }
    if seite && let Err(e) = smb::anheften(&a) { eprintln!("Seitenleiste: {e}") } let url = a.url(); let los = |p: &str, w: &[&str]| { if let Err(e) = Command::new(p).args(w).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn() { eprintln!("{p}: {e}") } };
    if tisch { los("/usr/bin/suissetux-aktion", &["auf-den-desktop", "--", &url]) } los("/usr/bin/dolphin", &["--new-window", &url])
}
impl Inhalt for Netz {
    fn art(&self) -> Art { Art::Fenster { titel: t("Netzlaufwerk verbinden").into(), symbol: NAME.into(), fest: true, eltern: String::new(), kleinst: (BREITE, 300.0) } }
    fn kennung(&self) -> &str { NAME }
    fn beginn(&mut self, l: &mut Lage) { l.fokus = Some("adresse".into()); self.suchen(); if !self.adresse.ist_leer() && self.gelesen().is_ok_and(|a| a.schema == "smb" && a.pfad.is_empty()) { self.verbinden(l) } }
    fn masse(&mut self, m: &mut Mittel, _: &Lage) -> (f32, f32) {
        let (neben, f) = self.fuss(m); let e = Self::oben(m).len() as f32; (BREITE, RAND + (24.0 + e * 19.0).max(48.0) + 14.0 + 24.0 + LISTE + 14.0 + 22.0 + 42.0 + if self.anmelden.is_some() { 14.0 + 22.0 + 22.0 + 42.0 + 12.0 + 26.0 } else { 0.0 } + 14.0 + if neben { 26.0 } else { 56.0 } + if f.is_empty() { 0.0 } else { 10.0 + 19.0 * f.len() as f32 } + 18.0 + 36.0 + RAND)
    }
    fn zeichnen(&mut self, m: &mut Maler, b: f32, h: f32, l: &Lage) {
        let f = m.f; let x = RAND; let mut y = RAND; let matt = Stil::neu(13.5, 500, f.matt); let text = Stil::neu(15.0, 400, f.tinte); let (neben, fehler) = self.fuss(m.l.mittel);
        if !m.l.symbol(NAME, x, y, 48.0) { m.l.symbol("folder-remote", x, y, 48.0); } m.l.text(t("Netzlaufwerk verbinden"), x + 64.0, y + 11.0, &Stil::neu(17.0, 600, f.tinte).breit(INNEN - 64.0)); let e = Self::oben(m.l.mittel); for (i, z) in e.iter().enumerate() { m.l.text(z, x + 64.0, y + 34.0 + 19.0 * i as f32, &Stil::neu(13.5, 400, f.matt)); } y += (24.0 + e.len() as f32 * 19.0).max(48.0) + 14.0;
        // ---- Liste ----
        m.l.text(t("Im Netzwerk gefunden"), x, y + 10.0, &matt); if self.sucht { m.kreisel(b - RAND - 9.0, y + 10.0, 6.5) } else { let w = t("Neu suchen"); let wb = m.breite(w, 13.0, 500).ceil(); let r = Rechteck::neu(b - RAND - wb - 16.0, y - 3.0, wb + 16.0, 25.0); m.knopf("neu", r, 6.0); m.l.text(w, r.x + 8.0, y + 10.0, &Stil::neu(13.0, 500, f.akzent)); } y += 24.0;
        let r = Rechteck::neu(x, y, INNEN, LISTE); m.l.rund(r, 8.0, f.feld); m.l.rahmen(r, 8.0, 1.0, f.linie); let ir = Rechteck::neu(r.x + 2.0, r.y + 4.0, r.b - 4.0, r.h - 8.0); let zeilen = self.zeilen(); m.zone("liste", ir, true, Zonenart::Knopf);
        if zeilen.is_empty() { let w = if self.sucht { t("Die Suche läuft …") } else { t("Kein Computer gefunden. Geben Sie unten die Adresse ein.") }; let v = m.l.mittel.umbruch(w, &text, INNEN - 60.0, 3); let zh = text.zeile(); for (i, z) in v.iter().enumerate() { m.l.text(z, x + INNEN / 2.0, y + LISTE / 2.0 + (i as f32 - (v.len() - 1) as f32 / 2.0) * zh, &Stil { farbe: f.matt, ..text }.mitte()); } }
        let gewaehlt = self.gelesen().ok(); let (fok, ring) = (l.fokus.as_deref() == Some("liste"), l.ring);
        m.rollbar("liste", ir, zeilen.len() as f32 * ZEILE, |m, (von, bis)| for (n, z) in zeilen.iter().enumerate() {
            let zy = n as f32 * ZEILE; if zy + ZEILE < von || zy > bis { continue } let q = Rechteck::neu(ir.x + 2.0, ir.y + zy + 1.0, ir.b - 4.0, ZEILE - 2.0); let my = q.y + q.h / 2.0; let id = format!("z{n}"); let an = !matches!(z, Zeile::Hinweis(_)) && gewaehlt.is_some() && self.adresse_von(*z) == gewaehlt; if an { m.l.rund(q, 6.0, f.sanft); m.l.rund(Rechteck::neu(q.x, my - 8.0, 3.0, 16.0), 1.5, f.akzent) }
            let u = m.ueber(&id, q); m.l.rund(q, 6.0, f.sanft.deck(0.6 * u)); if fok && ring && self.stelle == Some(n) { m.l.rahmen(q, 6.0, 2.0, f.akzent) } m.zone(&id, q, false, Zonenart::Knopf);
            match *z {
                Zeile::Geraet(i) => { let g = &self.geraete[i]; if g.stand == Stand::Laedt { m.kreisel(q.x + 18.0, my, 6.0) } else if !g.r.ssh { m.l.strich(if g.auf { zeichen::AB } else { "M9 6l6 6-6 6" }, q.x + 10.0, my - 8.0, 16.0, 2.2, f.matt) } m.l.symbol(if g.r.ssh { "computer" } else { "network-server" }, q.x + 34.0, my - 11.0, 22.0);
                    let rechts = if g.r.ssh { "SSH".to_string() } else { g.r.ip.map(|i| i.to_string()).filter(|i| *i != g.r.name).unwrap_or_default() }; let rb = m.breite(&rechts, 13.0, 400); m.l.text(&rechts, q.x + q.b - 16.0, my, &Stil::neu(13.0, 400, f.matt).rechts()); m.l.text(&g.r.name, q.x + 66.0, my, &text.breit(q.b - 98.0 - rb)); }
                Zeile::Freigabe(i, j) => { m.l.symbol("folder-remote", q.x + 60.0, my - 11.0, 22.0); if let Stand::Da(v) = &self.geraete[i].stand && let Some(n) = v.get(j) { m.l.text(n, q.x + 92.0, my, &text.breit(q.b - 108.0)); } }
                Zeile::Hinweis(i) => { let w = match self.geraete[i].stand { Stand::Anmelden => t("Anmeldung nötig"), Stand::Fehler => t("Keine Antwort"), _ => t("Hier ist nichts freigegeben") }; m.l.text(w, q.x + 66.0, my, &Stil { farbe: f.matt, ..text }.breit(q.b - 80.0)); }
            }
        }); y += LISTE + 14.0;
        // ---- Adresse und Anmeldung ----
        m.l.text(t("Adresse"), x, y + 9.0, &matt); y += 22.0; m.feld("adresse", Rechteck::neu(x, y, INNEN, 42.0), &self.adresse, t(BEISPIEL), !self.wartet, !self.fehler.is_empty() && self.anmelden.is_none()); y += 42.0;
        if let Some(s) = &self.anmelden {
            y += 14.0; m.l.strich(zeichen::SCHLUESSEL, x, y + 1.0, 17.0, 2.0, f.matt); m.l.text(&tf("Anmelden bei „{}“", &self.anzeige(s)), x + 26.0, y + 10.0, &Stil::neu(15.0, 500, f.tinte).breit(INNEN - 26.0)); y += 22.0; let hb = (INNEN - 14.0) / 2.0; let x2 = x + hb + 14.0; let schlecht = !self.fehler.is_empty();
            m.l.text(t("Benutzername"), x, y + 11.0, &matt.breit(hb)); m.l.text(t("Passwort"), x2, y + 11.0, &matt.breit(hb)); y += 22.0; m.feld("name", Rechteck::neu(x, y, hb, 42.0), &self.name, "", !self.wartet, schlecht); m.feld("passwort", Rechteck::neu(x2, y, hb, 42.0), &self.passwort, "", !self.wartet, schlecht); y += 42.0 + 12.0; haken(m, "merken", x, y, INNEN, t("Passwort merken"), self.merken); y += 26.0;
        }
        y += 14.0; let hb = m.l.mittel.textbreite(t(SEITE), &text) + 28.0; haken(m, "seite", x, y, hb, t(SEITE), self.seite); if neben { let tb = m.l.mittel.textbreite(t(TISCH), &text) + 28.0; haken(m, "tisch", x + hb + 24.0, y, tb, t(TISCH), self.tisch); y += 26.0 } else { y += 30.0; haken(m, "tisch", x, y, INNEN, t(TISCH), self.tisch); y += 26.0 }
        if !fehler.is_empty() { y += 10.0; m.l.strich(zeichen::ACHTUNG, x + 1.0, y, 17.0, 2.1, f.rot); for (i, z) in fehler.iter().enumerate() { m.l.text(z, x + 26.0, y + 9.0 + 19.0 * i as f32, &Stil::neu(13.5, 400, f.rot)); } }
        let ky = h - RAND - 36.0; let w = t("Über"); let r = Rechteck::neu(x - 8.0, ky + 3.0, m.breite(w, 13.5, 500).ceil() + 40.0, 30.0); m.knopf("ueber", r, 7.0); m.l.strich(zeichen::INFO, r.x + 8.0, r.y + 7.0, 16.0, 2.0, f.matt); m.l.text(w, r.x + 31.0, r.y + 15.0, &Stil::neu(13.5, 500, f.matt)); let links = m.knopfreihe(&[("los".into(), t("Verbinden").into(), true, !self.wartet), ("ab".into(), t("Abbrechen").into(), false, true)], b - RAND, ky); if self.wartet { m.kreisel(links - 24.0, ky + 18.0, 8.0) }
    }
    fn feld(&mut self, id: &str) -> Option<&mut Feld> { if self.wartet { return None } match id { "adresse" => Some(&mut self.adresse), "name" if self.anmelden.is_some() => Some(&mut self.name), "passwort" if self.anmelden.is_some() => Some(&mut self.passwort), _ => None } }
    fn geaendert(&mut self, id: &str, _: &mut Lage) { self.fehler.clear(); if id == "adresse" && self.gelesen().ok().map(|a| a.server) != self.anmelden { self.anmelden = None } }
    fn druck(&mut self, id: &str, l: &mut Lage) {
        match id {
            "enter" => match l.fokus.as_deref() { Some("liste") => if let Some(z) = self.stelle.and_then(|i| self.zeilen().get(i).copied()) { if matches!(z, Zeile::Freigabe(..)) && self.adresse_von(z) == self.gelesen().ok() { self.verbinden(l) } else { self.waehlen(z, l) } }, Some("name") if self.passwort.ist_leer() => l.fokus = Some("passwort".into()), _ => self.verbinden(l) },
            "los" => self.verbinden(l), "ab" => l.ende = true, "ueber" => herkunft::zeigen(NAME), "neu" => self.suchen(), "merken" => self.merken = !self.merken, "seite" => self.seite = !self.seite, "tisch" => self.tisch = !self.tisch,
            _ => if let Some(z) = id.strip_prefix('z').and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.zeilen().get(i).copied()) { self.waehlen(z, l) }
        }
    }
    fn doppelt(&mut self, id: &str, l: &mut Lage) { if let Some(Zeile::Freigabe(..)) = id.strip_prefix('z').and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.zeilen().get(i).copied()) { self.verbinden(l) } else if !id.starts_with('z') { self.druck(id, l) } }
    fn taste(&mut self, k: Keysym, _: Option<&str>, l: &mut Lage) -> bool {
        use Keysym as K; if l.fokus.as_deref() != Some("liste") { return false } let v = self.zeilen(); if v.is_empty() { return false } let j = self.stelle;
        let ziel = match k { K::Down | K::KP_Down => j.map_or(0, |j| j + 1), K::Up | K::KP_Up => j.map_or(0, |j| j.saturating_sub(1)), K::Home | K::KP_Home => 0, K::End | K::KP_End => v.len(), K::Return | K::KP_Enter | K::space => { self.druck("enter", l); return true }
            K::Right | K::KP_Right | K::Left | K::KP_Left => { let auf = matches!(k, K::Right | K::KP_Right); if let Some(Zeile::Geraet(i)) = j.and_then(|j| v.get(j).copied()) && self.geraete[i].auf != auf { if matches!(self.geraete[i].stand, Stand::Zu) { self.waehlen(Zeile::Geraet(i), l) } else { self.geraete[i].auf = auf } } return true } _ => return false }.min(v.len() - 1);
        self.stelle = Some(ziel); l.ring = true; l.zeigen = Some(("liste", ziel as f32 * ZEILE, ZEILE)); true
    }
    fn schliessen(&mut self, l: &mut Lage) { l.ende = true }
    fn nachricht(&mut self, n: Nachricht, l: &mut Lage) {
        let Nachricht::Netz(n) = n else { return }; match n {
            // Viele melden sich über beide Wege; SSH zählt nur, wo es keine Freigaben gibt
            Meldung::Rechner(r) => { let gleich = |g: &Geraet| g.r.server.eq_ignore_ascii_case(&r.server) || g.r.ip.is_some() && g.r.ip == r.ip; let gewaehlt = self.stelle.and_then(|i| self.zeilen().get(i).copied()).and_then(|z| self.adresse_von(z)); if let Some(i) = self.geraete.iter().position(gleich) { if self.geraete[i].r.ssh && !r.ssh { self.geraete[i] = Geraet { r, stand: Stand::Zu, auf: false } } } else { self.geraete.push(Geraet { r, stand: Stand::Zu, auf: false }) } self.geraete.sort_by_key(|g| (g.r.ssh, g.r.name.to_lowercase())); self.stelle = gewaehlt.and_then(|a| self.zeilen().iter().position(|z| self.adresse_von(*z).as_ref() == Some(&a)));
                if let Some(a) = self.spaeter.clone() && let Some(g) = self.geraete.iter().find(|g| g.r.name.eq_ignore_ascii_case(&a.server)) { let server = g.r.server.clone(); self.spaeter = None; self.auftrag(Adresse { server, ..a }) } }
            Meldung::Heisst(von, zu) => { for g in self.geraete.iter_mut().filter(|g| g.r.server == von) { g.r.server = zu.clone() } if self.anmelden.as_deref() == Some(von.as_str()) { self.anmelden = Some(zu.clone()) } self.heisst.retain(|(v, _)| !v.eq_ignore_ascii_case(&von)); self.heisst.push((von, zu)) }
            Meldung::SucheFertig => { self.sucht = false; if let Some(a) = self.spaeter.take() { self.wartet = false; self.klage(Grund::Unbekannt, &a, l) } }
            Meldung::Freigaben(nr, a, erg) => {
                let i = self.geraete.iter().position(|g| g.r.server.eq_ignore_ascii_case(&a.server)).or_else(|| erg.is_ok().then(|| { self.geraete.push(Geraet { r: Rechner { name: a.server.clone(), server: a.server.clone(), ip: None, ssh: false }, stand: Stand::Zu, auf: true }); self.geraete.len() - 1 }));
                if let Some(i) = i { self.geraete[i].auf = true; self.geraete[i].stand = match &erg { Ok(v) => Stand::Da(v.clone()), Err(Grund::Anmeldung) => Stand::Anmelden, Err(_) => Stand::Fehler }; if nr == self.nr { self.stelle = self.zeilen().iter().position(|z| *z == Zeile::Geraet(i)); let zeilen = 1 + match &erg { Ok(v) => v.len().clamp(1, 5), Err(_) => 1 }; if let Some(s) = self.stelle { l.zeigen = Some(("liste", s as f32 * ZEILE, zeilen as f32 * ZEILE)) } } }
                if nr != self.nr { return } self.wartet = false; if self.adresse.ist_leer() || l.fokus.is_none() { l.fokus = Some("liste".into()) } if let Err(g) = erg { self.klage(g, &a, l) } else if l.fokus.as_deref().is_none_or(|f| f != "adresse") { l.fokus = Some("liste".into()) }
            }
            Meldung::Verbunden(nr, a, erg) => { if nr != self.nr { return } self.wartet = false; match erg { Ok(()) => l.ende = true, Err(g) => self.klage(g, &a, l) } }
        }
    }
}
fn haken(m: &mut Maler, id: &str, x: f32, y: f32, b: f32, text: &str, an: bool) { m.knopf(id, Rechteck::neu(x - 6.0, y - 2.0, b + 12.0, 30.0), 7.0); m.haken(id, x, y + 13.0, an, false); let f = m.f.tinte; m.l.text(text, x + 28.0, y + 13.0, &Stil::neu(15.0, 400, f).breit(b - 26.0)); }
pub fn fenster(a: &[String]) -> Result<(), crate::Fehler> { let (tx, rx) = calloop::channel::channel(); let wo = a.iter().find(|a| !a.starts_with("--")).map_or("", String::as_str); crate::fenster::laufen(Box::new(Netz::neu(wo, Some(tx))), Some(rx)).map(|_| ()) }
#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn beispiel(anmelden: bool) -> Netz {
        let mut n = Netz::neu("", None); let mut l = Lage::neu(); let r = |name: &str, server: &str, ip: &str, ssh| Meldung::Rechner(Rechner { name: name.into(), server: server.into(), ip: ip.parse().ok(), ssh }); for m in [r("BUERO-PC", "buero-pc", "192.168.1.20", false), r("Archiv", "archiv.local", "192.168.1.5", false), r("werkstatt", "werkstatt.local", "192.168.1.31", true), r("ARCHIV", "192.168.1.5", "192.168.1.5", false)] { n.nachricht(Nachricht::Netz(m), &mut l) }
        n.nr = 1; n.nachricht(Nachricht::Netz(Meldung::Freigaben(1, Adresse::neu("archiv.local").unwrap(), Ok(vec!["Buchhaltung".into(), "Daten".into(), "Fotos".into()]))), &mut l); n.druck("z2", &mut l); if anmelden { n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, Adresse::neu("archiv.local/Daten").unwrap(), Err(Grund::Anmeldung))), &mut l); assert_eq!(l.fokus.as_deref(), Some("name")); n.name.ein("anna"); n.passwort.ein("geheim"); n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, Adresse::neu("archiv.local/Daten").unwrap(), Err(Grund::Anmeldung))), &mut l); assert_eq!(l.fokus.as_deref(), Some("passwort")) } n
    }
    #[test] fn feste_texte_uebersetzt() { for x in [BEISPIEL, SEITE, TISCH, EINLEITUNG] { assert!(crate::texte::TEXTE.iter().any(|z| z[0] == x), "{x}") } }
    #[test] fn ablauf() {
        let mut n = beispiel(false); let mut l = Lage::neu(); assert_eq!(n.geraete.len(), 3); assert!(n.geraete[2].r.ssh); assert_eq!(n.zeilen().len(), 6); assert_eq!(n.adresse.text(), r"\\Archiv\Daten"); assert_eq!(n.gelesen().unwrap().url(), "smb://archiv.local/Daten");
        n.adresse.setzen("/home"); n.druck("los", &mut l); assert!(!n.fehler.is_empty() && !n.wartet); n.geaendert("adresse", &mut l); assert!(n.fehler.is_empty());
        // Alte Antworten ändern nichts mehr, Fehler nennen den Namen
        n.nachricht(Nachricht::Netz(Meldung::Verbunden(0, Adresse::neu("a/b").unwrap(), Ok(()))), &mut l); assert!(!l.ende); n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, Adresse::neu("archiv.local/x").unwrap(), Err(Grund::Stumm))), &mut l); assert!(n.fehler.contains("Archiv")); n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, Adresse::neu("a/b").unwrap(), Ok(()))), &mut l); assert!(l.ende);
        // Name, den nur die Suche kennt: erst nach ihrem Ende eine Fehlermeldung
        let mut n = beispiel(false); n.sucht = true; let wer = Adresse::neu("neuling/x").unwrap(); n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, wer.clone(), Err(Grund::Unbekannt))), &mut l); assert!(n.wartet && n.fehler.is_empty()); n.nachricht(Nachricht::Netz(Meldung::SucheFertig), &mut l); assert!(!n.wartet && n.fehler.contains("neuling"));
        n.sucht = true; n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, wer, Err(Grund::Unbekannt))), &mut l); n.nachricht(Nachricht::Netz(Meldung::Rechner(Rechner { name: "NEULING".into(), server: "10.0.0.9".into(), ip: "10.0.0.9".parse().ok(), ssh: false })), &mut l); assert!(n.spaeter.is_none());
        // „nas“ antwortet nur als „nas.local“: Nach der Anmeldung geht es mit dem gleichen Computer weiter, nicht von vorne los
        let mut n = Netz::neu(r"\\nas\daten", None); n.nr = 1; n.nachricht(Nachricht::Netz(Meldung::Heisst("nas".into(), "nas.local".into())), &mut l); n.nachricht(Nachricht::Netz(Meldung::Verbunden(1, Adresse::neu("nas.local/daten").unwrap(), Err(Grund::Anmeldung))), &mut l); assert_eq!(n.anmelden, n.gelesen().ok().map(|a| a.server)); n.geaendert("adresse", &mut l); assert!(n.anmelden.is_some()); assert_eq!(n.anzeige("nas.local"), "nas");
        // Ein Gerät, das bisher nur unter dem kurzen Namen bekannt war, bekommt die Antwort auch
        let mut n = beispiel(false); n.nachricht(Nachricht::Netz(Meldung::Heisst("buero-pc".into(), "buero-pc.local".into())), &mut l); n.nachricht(Nachricht::Netz(Meldung::Freigaben(1, Adresse::neu("buero-pc.local").unwrap(), Ok(vec!["Daten".into()]))), &mut l); assert_eq!(n.geraete.len(), 3);
        // Namen mit Leerzeichen und Klammern
        n.nachricht(Nachricht::Netz(Meldung::Rechner(Rechner { name: "Annas MacBook (2)".into(), server: "annas-macbook.local".into(), ip: None, ssh: false })), &mut l); n.adresse.setzen(r"\\annas macbook (2)\Öffentlich"); let a = n.gelesen().unwrap(); assert_eq!((a.server.as_str(), a.pfad.len()), ("annas-macbook.local", 1)); n.adresse.setzen(r"\\Annas MacBook (2)\..\x"); assert!(n.gelesen().is_err());
        let mut n = beispiel(true); assert!(!n.fehler.is_empty() && n.feld("passwort").is_some()); n.adresse.setzen("anderer/x"); n.geaendert("adresse", &mut l); assert!(n.anmelden.is_none() && n.feld("passwort").is_none());
    }
}
