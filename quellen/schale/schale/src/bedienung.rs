// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was bei Klick, Taste und Meldung geschieht
use crate::{aktion::{Aktion as A, Seite}, baukasten::Zone, daten::*, dienste::{ablage::Tun, mitteilungen::{NEUSTART, neustart_knoepfe}}, flaeche::Art, menues::{infopunkte, ist_neues_fenster}, thema, wayland::{Schale, Spaeter}, zustand::*};
use kern::{einstellungen::{Einstellungen, Thema}, klaenge::Klang, sprache::tf, t, wetter::Lage};
use smithay_client_toolkit::{activation::RequestData, seat::{keyboard::{KeyEvent, Keysym}, pointer::CursorIcon}, shell::WaylandSurface};
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window_management::State;
const LINKS: u32 = 0x110; const RECHTS: u32 = 0x111; const MITTE: u32 = 0x112;

/// Feste Kennung: Es gibt immer nur eine Mitteilung über Updates
const UPDATES: u32 = 0x6FFF_0001;
/// Titel, Text und die passenden Knöpfe; `None`, wenn alles erledigt ist. Fehlt ein Neustart, steht er zuerst.
fn updatetext(s: &Updatestand) -> Option<(String, String, Vec<(String, String)>)> {
    let bereit = || if s.zahl == 1 { t("1 Update bereit").to_string() } else { tf("{} Updates bereit", &s.zahl.to_string()) };
    if s.neustart { let satz = t("Updates sind installiert und wirken nach dem nächsten Start."); return Some((t("Neustart nötig").into(), if s.zahl == 0 { satz.into() } else { format!("{satz} {}{}{}", bereit(), kern::sprache::doppelpunkt(), s.kurz()) }, neustart_knoepfe())) }
    (s.zahl > 0).then(|| (bereit(), s.kurz(), vec![("default".into(), String::new()), ("updates".into(), t("Ansehen").into()), ("spaeter:".into(), t("Später").into())]))
}
/// Was `suissetux-ende` beim letzten Mal erledigt hat und was liegen blieb
pub fn berichttext(zahl: usize, probleme: &[String]) -> Nachricht {
    let (titel, text) = if probleme.is_empty() { (t("Updates sind eingespielt").to_string(), if zahl == 1 { t("Eine Aktualisierung ist erledigt. SuisseTux ist auf dem neusten Stand.").into() } else { tf("{} Aktualisierungen sind erledigt. SuisseTux ist auf dem neusten Stand.", &zahl.to_string()) }) }
        else { let was = probleme.iter().map(|p| match p.as_str() { "system" => t("System"), "firmware" => t("Firmware"), _ => t("Apps") }).collect::<Vec<_>>().join(", "); (t("Nicht alle Updates sind eingespielt").into(), tf("Offen geblieben: {}. In Sui-Software können Sie es nochmals versuchen.", &was)) };
    Nachricht { kennung: "updates-ende".into(), titel, text, symbol: "suisoftware".into(), klang: Some(Klang::Hinweis), aktionen: vec![("default".into(), String::new()), ("app:updates".into(), t("Ansehen").into())] }
}

fn wetterdatei() -> PathBuf { kern::zwischen_ordner().join("suissetux/wetter.json") }
pub fn wetter_gespeichert(z: &Zustand) -> Option<Lage> { if !z.einst.wetter.an { return None } let l: Lage = serde_json::from_str(&std::fs::read_to_string(wetterdatei()).ok()?).ok()?; (l.tage.first()?.datum == z.jetzt.date_naive()).then_some(l) }
/// Nächste Zone in Pfeilrichtung: zuerst nah in der Richtung, dann wenig daneben
pub fn nachbar<'a>(zonen: &'a [Zone], von: Option<&str>, dx: f32, dy: f32) -> Option<&'a Zone> {
    let da = |z: &&Zone| z.tastatur && (z.links != A::Nichts || z.regler.is_some()); let Some(v) = von.and_then(|v| zonen.iter().rev().find(|z| z.id == v)) else { return zonen.iter().find(da) }; let (x, y) = v.voll.mitte();
    zonen.iter().filter(da).filter(|z| z.id != v.id).filter_map(|z| { let (a, b) = z.voll.mitte(); let (vor, neben) = if dx != 0.0 { ((a - x) * dx, (b - y).abs()) } else { ((b - y) * dy, (a - x).abs()) }; (vor > 4.0).then_some((vor + 2.5 * neben, z)) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}
impl Schale {
    // ---- Maus
    pub fn maus_bewegt(&mut self, i: usize, x: f32, y: f32) {
        if self.ist_tisch(i) { return self.tisch_bewegt(x, y) }
        let f = &mut self.fl[i]; if f.zu { return } let alt = f.maus.and_then(|(a, b)| f.treffer(a, b)).map(|z| z.id.clone()); f.maus = Some((x, y));
        if let Some(g) = f.gedrueckt.clone() && let Some((r, v)) = f.zone(&g).and_then(|z| z.regler.map(|r| (r, (x - z.voll.x - 9.0) / (z.voll.b - 18.0)))) { self.regler(r, v); return }
        if f.art == Art::Start && self.start_bewegt(i, x, y) || self.fl[i].art == Art::Leiste && self.leiste_bewegt(i, x, y) { return }
        let f = &mut self.fl[i]; let zone = f.treffer(x, y); let bild = match zone { Some(z) if z.id == "griff:oben" => CursorIcon::NsResize, Some(z) if z.id.starts_with("griff:") => CursorIcon::EwResize, Some(z) if z.id == "suchfeld" || matches!(z.links, A::Feld(_)) => CursorIcon::Text, _ => CursorIcon::Default };
        let neu = zone.map(|z| z.id.clone()); if matches!(f.art, Art::Grund | Art::Faenger) || neu == alt { return } f.neu_zeichnen(); let (nr, art) = (f.nr, f.art); self.zeiger(bild);
        if let Some(v) = &mut self.vorschau && alt.as_deref() == Some(v.0.as_str()) { v.1 = Instant::now() }
        self.hinweis_weg(); if let Some(id) = neu { let gleich = art == Art::Leiste && id.starts_with("app:") && self.vorschau.as_ref().is_some_and(|v| v.1.elapsed() < Duration::from_millis(400)); match art { Art::Leiste | Art::Start => self.spaeter(Duration::from_millis(if gleich { 40 } else { 550 }), Spaeter::Hinweis(nr, id)), Art::Kontext if id.starts_with("k:") => self.spaeter(Duration::from_millis(110), Spaeter::Unter(nr, id)), _ => {} } }
    }
    fn kontext_offen(&self) -> bool { self.fl.iter().any(|f| f.art == Art::Kontext && !f.zu) }
    pub fn maus_druck(&mut self, i: usize, x: f32, y: f32, taste: u32) {
        self.hinweis_weg(); self.vorschau_weg(); if self.fl[i].art == Art::Leiste { self.leiste_gedrueckt = Some(Instant::now()) } if self.fl[i].zu { return }
        if self.fl[i].art == Art::Faenger { if self.z.frage.is_none() { if self.z.tisch.name.is_some() { return self.name_uebernehmen(false) } let a = self.fl[i].ausgabe.clone(); self.tisch.hin = None; self.zu(); if taste == RECHTS && let Some(i) = self.fl.iter().position(|f| f.art == Art::Grund && f.ausgabe == a) { self.maus_druck(i, x, y, taste) } } return }
        if self.ist_tisch(i) { if taste == LINKS { self.tisch_druck(x, y) } else if taste == RECHTS { let o = self.fl[i].ausgabe.clone(); self.tisch_rechts(x, y, &o) } return }
        // Ein Klick neben das Rechtsklick-Menü schliesst nur dieses
        if self.fl[i].art == Art::Start && self.kontext_offen() { self.kontext_zu(); if taste == LINKS { return } }
        let f = &mut self.fl[i]; f.fokus = None; let z = f.treffer(x, y).cloned();
        if taste == LINKS { f.gedrueckt = z.as_ref().map(|z| z.id.clone()); f.neu_zeichnen(); if let Some((r, v)) = z.and_then(|z| z.regler.map(|r| (r, (x - z.voll.x - 9.0) / (z.voll.b - 18.0)))) { self.regler(r, v) } else if self.fl[i].art == Art::Start { self.start_druck(i, x, y) } else { self.fl[i].druck = (x, y) } return }
        // Rechtsklick wirkt beim Drücken, wie überall
        if taste == RECHTS && self.z.start.zug.is_none() && let Some(z) = z && z.rechts != A::Nichts { let o = self.fl[i].ursprung(&self.z); let leiste = self.fl[i].art == Art::Leiste; let ort = if leiste && !z.id.starts_with("leer") { (o.0 + z.r.x, o.1 - 8.0) } else if leiste { (o.0 + x, o.1 - 8.0) } else { (o.0 + x, o.1 + y) }; let a = self.fl[i].ausgabe.clone(); self.tun(z.rechts, &a, ort) }
    }
    pub fn maus_los(&mut self, i: usize, x: f32, y: f32, taste: u32) {
        if self.ist_tisch(i) { if taste == LINKS { self.tisch_los() } return }
        let f = &mut self.fl[i]; if f.art == Art::Faenger || f.zu { return } let z = f.treffer(x, y).cloned(); let g = f.gedrueckt.clone(); if taste == LINKS { f.neu_zeichnen(); let art = f.art; if art == Art::Start && self.start_los() || art == Art::Leiste && self.leiste_los() { self.fl[i].gedrueckt = None; return } self.fl[i].gedrueckt = None } let f = &self.fl[i]; let o = f.ursprung(&self.z); let a = f.ausgabe.clone(); let art = f.art;
        let Some(z) = z else { if art == Art::Grund { self.zu() } return }; let ort = if art == Art::Leiste { (o.0 + z.r.x, o.1 - 8.0) } else if art == Art::Kontext { /* Was daraus aufgeht, kommt an dieselbe Stelle */ f.ort } else { (o.0 + x, o.1 + y) }; let grund = matches!(art, Art::Grund | Art::Leiste);
        if taste == LINKS && g.as_deref() == Some(&z.id) { if z.links == A::Nichts && grund { self.zu() } else { self.waehlen(art, z.links, &a, ort) } } else if taste == MITTE { self.tun(z.mitte, &a, ort) }
    }
    /// Klick oder Enter; aus einem Rechtsklick-Menü heraus geht dieses zuerst zu
    fn waehlen(&mut self, art: Art, a: A, o: &WlOutput, ort: (f32, f32)) { if art == Art::Kontext && !matches!(a, A::Unter(_) | A::Nichts) { self.kontext_zu() } self.tun(a, o, ort) }
    pub fn rad(&mut self, i: usize, x: f32, y: f32, n: f32) {
        let f = &mut self.fl[i]; let zone = f.treffer(x, y).map(|z| (z.id.clone(), z.regler));
        if f.art == Art::Kalender { self.tun(A::Monat(n.signum() as i32), &self.fl[i].ausgabe.clone(), (0.0, 0.0)); return }
        if let Some((id, r)) = zone { if f.art == Art::Leiste && id == "zustand" { return self.lauter(-n.signum() * 0.05) } if let Some(k) = id.strip_prefix("info:") { return self.dienste.tun(Befehl::InfoRad(k.into(), (-n * 120.0) as i32)) } if let Some(r) = r { let v = match r { crate::baukasten::Regler::Ton => self.z.ton.laut, _ => self.z.hell.unwrap_or(0.5) }; return self.regler(r, v - n * 0.05) } }
        if let Some(r) = f.rolle(x, y) { let neu = (r.ziel + n * 72.0).clamp(0.0, r.hoechst()); if neu != r.ziel { r.ziel = neu; f.neu_zeichnen() } }
    }
    // ---- Tastatur
    pub fn taste(&mut self, e: KeyEvent) {
        let Some(i) = self.fl.iter().rposition(|f| f.art.karte() && !f.zu) else { if self.fl.iter().any(|f| f.art == Art::Grund && Some(f.layer.wl_surface()) == self.tisch.fokus.as_ref()) { self.tisch_taste(e) } return }; let art = self.fl[i].art; let ausgabe = self.fl[i].ausgabe.clone(); let strg = self.mods.ctrl; let k = e.keysym;
        if k == Keysym::Escape { return match art { Art::Kontext => if self.z.kontext.offen.is_empty() { self.tisch.hin = None; self.kontext_zu() } else { self.kontext_taste(i, Keysym::Left) }, Art::Start => self.start_esc(), Art::Schnell if self.z.seite != Seite::Haupt && !self.z.direkt => self.tun(A::Schnell(Seite::Haupt), &ausgabe, (0.0, 0.0)), _ => self.zu() } }
        if art == Art::Kontext && matches!(k, Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down | Keysym::Home | Keysym::End) { return self.kontext_taste(i, k) }
        let feld = self.feld().is_some(); let pfeil = match k { Keysym::Left => Some((-1.0, 0.0)), Keysym::Right => Some((1.0, 0.0)), Keysym::Up => Some((0.0, -1.0)), Keysym::Down => Some((0.0, 1.0)), _ => None };
        // Im Textfeld gehören links/rechts dem Schreibzeichen, solange kein Knopf gewählt ist
        if let Some((dx, dy)) = pfeil && !(feld && dx != 0.0 && self.fl[i].fokus.is_none() && self.feld().is_some_and(|f| !f.text.is_empty())) {
            if let Some(id) = &self.fl[i].fokus && dx != 0.0 && let Some(r) = self.fl[i].zone(id).and_then(|z| z.regler) { let v = match r { crate::baukasten::Regler::Ton => self.z.ton.laut, _ => self.z.hell.unwrap_or(0.5) }; return self.regler(r, v + dx * 0.05) }
            let f = &self.fl[i]; let von = f.fokus.clone().or_else(|| if art != Art::Start { None } else { match self.startfeld() { Some("") if !self.z.start.wort().is_empty() => Some("treffer:0".into()), Some(n) if !n.is_empty() => Some(n.into()), _ => None } });
            // Aus dem leeren Suchfeld geht es zuerst zu den angehefteten Apps
            if art == Art::Start && von.is_none() && dy > 0.0 && let Some(z) = f.zonen().iter().find(|z| z.id.starts_with("pin:")) { let id = z.id.clone(); return self.fokus(i, Some(id)) }
            if let Some(z) = nachbar(f.zonen(), von.as_deref(), dx, dy) { let id = z.id.clone(); self.fokus(i, Some(id)) } else if feld && dy < 0.0 { self.fokus(i, None) } return
        }
        if k == Keysym::Tab || k == Keysym::ISO_Left_Tab {
            let f = &self.fl[i]; let v: Vec<&Zone> = f.zonen().iter().filter(|z| z.tastatur && (z.links != A::Nichts || z.regler.is_some())).collect(); if v.is_empty() { return } let n = v.len();
            /* Aus dem Feld, in das gerade getippt wird, geht es zum nächsten */ let von = f.fokus.clone().or_else(|| if art == Art::Start { self.startfeld().filter(|n| !n.is_empty()).map(String::from) } else { None }); let p = von.and_then(|id| v.iter().position(|z| z.id == id)); let j = if k == Keysym::ISO_Left_Tab || self.mods.shift { p.map(|p| (p + n - 1) % n).unwrap_or(n - 1) } else { p.map(|p| (p + 1) % n).unwrap_or(0) }; let (id, ziel) = (v[j].id.clone(), v[j].links.clone()); if art == Art::Start && let A::Feld(n) = ziel { self.z.start.feld = Some(n); return self.fokus(i, None) } return self.fokus(i, Some(id));
        }
        if k == Keysym::Return || k == Keysym::KP_Enter || (k == Keysym::space && self.fl[i].fokus.is_some()) {
            if let Some(z) = self.fl[i].fokus.clone().and_then(|id| self.fl[i].zone(&id).cloned()) { let o = self.fl[i].ursprung(&self.z); let (x, y) = z.voll.mitte(); if let A::Unter(w) = &z.links { let w = w.clone(); return self.unter_auf(i, w) } let ort = if art == Art::Kontext { self.fl[i].ort } else { (o.0 + x, o.1 + y) }; return self.waehlen(art, z.links, &ausgabe, ort) } if art == Art::Kontext { return } return self.eingabe(art, &ausgabe);
        }
        if k == Keysym::Menu && let Some(z) = self.fl[i].fokus.clone().and_then(|id| self.fl[i].zone(&id).cloned()) { let o = self.fl[i].ursprung(&self.z); let (x, y) = z.voll.mitte(); return self.tun(z.rechts, &ausgabe, (o.0 + x, o.1 + y)) }
        // Entf löscht den gewählten Eintrag; der nächste rückt nach
        if art == Art::Ablage { if k == Keysym::Delete && let Some(nr) = self.fl[i].fokus.as_deref().and_then(|f| f.strip_prefix("ab:")).and_then(|f| f.split('#').next()).and_then(|n| n.parse::<u64>().ok()) { let mut v: Vec<u64> = self.z.ablage.iter().filter(|e| e.fest).map(|e| e.nr).collect(); v.extend(self.z.ablage.iter().filter(|e| !e.fest).map(|e| e.nr)); let p = v.iter().position(|n| *n == nr).unwrap_or(0); let neu = v.get(p + 1).or_else(|| p.checked_sub(1).and_then(|p| v.get(p))).map(|n| format!("ab:{n}")); self.fokus(i, neu); self.ablage.tun(Tun::Loeschen(nr)) } return }
        if art == Art::Kalender { if k == Keysym::Page_Down { self.tun(A::Monat(1), &ausgabe, (0.0, 0.0)) } else if k == Keysym::Page_Up { self.tun(A::Monat(-1), &ausgabe, (0.0, 0.0)) } return }
        if art == Art::Start && let Some(A::Feld(n)) = self.fl[i].fokus.clone().and_then(|id| self.fl[i].zone(&id).map(|z| z.links.clone())) { self.z.start.feld = Some(n) }
        let Some(f) = self.feld() else { return }; let vorher = f.text.clone();
        match k {
            Keysym::BackSpace => f.rueck(strg), Keysym::Delete => f.entfernen(strg), Keysym::Left => f.gehen(false, strg), Keysym::Right => f.gehen(true, strg), Keysym::Home => f.rand(false), Keysym::End => f.rand(true), Keysym::a if strg => f.alles_waehlen(), Keysym::v if strg => return self.dienste.tun(Befehl::Einfuegen), Keysym::Insert if self.mods.shift => return self.dienste.tun(Befehl::Einfuegen), _ if strg || self.mods.alt || self.mods.logo => return,
            _ => { let Some(t) = &e.utf8 else { return }; let Some(f) = self.feld() else { return }; f.ein(t) }
        }
        let anders = self.feld().is_some_and(|f| f.text != vorher); self.fl[i].fokus = None; self.fl[i].neu_zeichnen(); if anders && art == Art::Start { self.start_getippt() }
    }
    fn fokus(&mut self, i: usize, id: Option<String>) {
        let f = &mut self.fl[i]; if let Some((v, nr)) = id.as_ref().and_then(|id| f.zone(id)).map(|z| (z.voll, z.rolle)) && let Some(r) = f.rolle_nr(nr) {
            // Gewähltes in den sichtbaren Bereich rollen
            if v.y < r.r.y { r.ziel = (r.ziel - (r.r.y - v.y) - 8.0).max(0.0) } else if v.y + v.h > r.r.y + r.r.h { r.ziel = (r.ziel + v.y + v.h - r.r.y - r.r.h + 8.0).min(r.hoechst()) } }
        f.fokus = id; f.neu_zeichnen()
    }
    /// Textfeld, in das gerade getippt wird
    fn feld(&mut self) -> Option<&mut crate::baukasten::Feld> {
        let f = self.fl.iter().rfind(|f| f.art.karte() && !f.zu)?.art;
        match f { Art::Start => match self.startfeld()? { "" => Some(&mut self.z.start.suche), n => Some(self.z.start.felder.entry(n).or_default()) }, Art::Schnell if self.z.seite == Seite::Wlan && self.z.wlan_wahl.is_some() => Some(&mut self.z.wlan_wort), Art::Name => { self.z.tisch.fehler = false; Some(&mut self.z.tisch.feld) } _ => None }
    }
    // ---- Rechtsklick-Menü mit der Tastatur
    fn unter_auf(&mut self, i: usize, mut w: Vec<usize>) { let k = self.z.kontext.ebene(&w); let erster = k.iter().position(|p| p.aktiv).unwrap_or(0); self.z.kontext.offen = w.clone(); w.push(erster); self.fokus(i, Some(kennung(&w))) }
    fn kontext_taste(&mut self, i: usize, k: Keysym) {
        let fokus = self.fl[i].fokus.clone(); let schnell: Vec<usize> = (0..self.z.kontext.schnell.len()).filter(|i| self.z.kontext.schnell[*i].aktiv).collect(); let weg = fokus.as_deref().and_then(weg_aus); let ebene = weg.as_ref().map(|w| w[..w.len() - 1].to_vec()).unwrap_or_else(|| self.z.kontext.offen.clone());
        let v: Vec<usize> = self.z.kontext.ebene(&ebene).iter().enumerate().filter(|(_, p)| p.aktiv && !p.trenner && !p.titel).map(|x| x.0).collect(); let p = weg.as_ref().and_then(|w| v.iter().position(|x| Some(x) == w.last()));
        if let Some(n) = fokus.as_deref().and_then(|f| f.strip_prefix("ks:")).and_then(|n| n.parse::<usize>().ok()) { let p = schnell.iter().position(|x| *x == n).unwrap_or(0); let l = schnell.len(); match k { Keysym::Left => return self.fokus(i, Some(format!("ks:{}", schnell[(p + l - 1) % l]))), Keysym::Right => return self.fokus(i, Some(format!("ks:{}", schnell[(p + 1) % l]))), _ => {} } }
        let hin = |n: usize| { let mut w = ebene.clone(); w.push(n); Some(kennung(&w)) };
        match k {
            Keysym::Right => if let Some(w) = weg && self.z.kontext.ebene(&w).iter().any(|p| p.aktiv) { self.unter_auf(i, w) }, Keysym::Left => if !ebene.is_empty() { self.z.kontext.offen = ebene[..ebene.len() - 1].to_vec(); self.fokus(i, Some(kennung(&ebene))) } else if self.z.kontext.offen.pop().is_some() { self.schmutz(Art::Kontext) },
            _ if v.is_empty() => {}
            _ => { self.z.kontext.offen = ebene.clone(); let l = v.len(); let ziel = match (k, p) { (Keysym::Home, _) => hin(v[0]), (Keysym::End, _) => hin(v[l - 1]), (Keysym::Up, Some(0)) if ebene.is_empty() && !schnell.is_empty() => Some(format!("ks:{}", schnell[0])), (Keysym::Up, p) => hin(v[(p.unwrap_or(0) + l - 1) % l]), (_, p) => hin(v[p.map(|p| (p + 1) % l).unwrap_or(0)]) }; self.fokus(i, ziel) }
        }
    }
    fn eingabe(&mut self, art: Art, o: &WlOutput) {
        match art {
            Art::Start => self.start_eingabe(o), Art::Name => self.name_uebernehmen(true),
            Art::Schnell => if let Some(n) = self.z.wlan_wahl.clone() && self.z.wlan_wort.text.chars().count() >= 8 { let w = std::mem::take(&mut self.z.wlan_wort.text); self.z.wlan_wort.leeren(); self.z.netz_fehler = t("Verbindet …").into(); self.dienste.tun(Befehl::WlanVerbinden(n, Some(w))); self.schmutz(Art::Schnell) },
            Art::Frage => if let Some(q) = &self.z.frage && !q.laeuft && q.offen.is_empty() { let (e, mit) = (q.ende.clone(), q.updates.is_some()); self.tun(if mit { A::MitUpdates(e) } else { A::Ausfuehren(e) }, o, (0.0, 0.0)) },
            _ => {}
        }
    }
    pub fn suche_neu(&mut self) { self.such_nr += 1; let w = self.z.start.suche.text.trim().to_string(); if w.chars().count() >= 2 { self.dienste.tun(Befehl::Suchen(self.such_nr, w)) } else { self.z.start.treffer.clear() } for f in self.fl.iter_mut().filter(|f| f.art == Art::Start) { f.fokus = None; f.rolle_weg("suche"); } self.schmutz(Art::Start) }

    // ---- Karten öffnen und schliessen
    /// Alles zu, sofort ohne Übergang (Bildschirm ändert sich)
    pub fn karten_weg(&mut self) { self.fl.retain(|f| !(f.art.karte() || matches!(f.art, Art::Faenger | Art::Hinweis | Art::Anzeige | Art::Meldungen))); self.z.offen = None; if !self.z.meldungen.is_empty() { self.meldungen_zeigen() } }
    pub fn zu(&mut self) { if self.z.start.griff.take().is_some() { self.z.einst = Einstellungen::laden() } self.z.start.zug = None; self.dateimenue = None; for f in self.fl.iter_mut().filter(|f| f.art.karte() || f.art == Art::Faenger) { f.schliessen(&self.comp) } self.z.offen = None; self.z.frage = None; self.z.tisch.name = None; self.frage_nr += 1; self.z.wlan_wahl = None; self.z.wlan_wort.leeren(); self.schmutz(Art::Leiste) }
    fn kontext_zu(&mut self) { self.dateimenue = None; for f in self.fl.iter_mut().filter(|f| f.art == Art::Kontext) { f.schliessen(&self.comp) } if self.z.offen == Some(Art::Kontext) || self.z.offen.is_none() { self.zu() } else if let Some(f) = self.fl.iter().rfind(|f| f.art.karte() && !f.zu) { f.tastatur_holen() } }
    fn faenger(&mut self) { let v: Vec<WlOutput> = self.ausgaben.outputs().collect(); for o in v { self.oeffnen(Art::Faenger, &o, (0.0, 0.0)); } }
    pub fn karte(&mut self, art: Art, o: &WlOutput, ort: (f32, f32)) { let frage = self.z.frage.take(); self.zu(); self.z.frage = frage; self.hinweis_weg(); self.faenger(); self.oeffnen(art, o, ort); self.z.offen = Some(art); self.z.offen_auf = Some(o.clone()); self.schmutz(Art::Leiste) }
    /// Kontextmenü; im Startmenü bleibt dieses darunter offen
    pub fn kontext(&mut self, p: Vec<Punkt>, o: &WlOutput, ort: (f32, f32)) { self.kontext_mit(vec![], p, o, ort) }
    pub fn kontext_mit(&mut self, schnell: Vec<Punkt>, p: Vec<Punkt>, o: &WlOutput, ort: (f32, f32)) {
        if p.is_empty() { return } let nach_unten = ort.1 < self.schirmmass(o).1 - crate::ansicht::leiste::hoehe(&self.z.einst) - 9.0; self.z.kontext = Kontext { schnell, punkte: p, offen: vec![], nach_unten }; let unten = self.z.offen == Some(Art::Start) && self.fl.iter().any(|f| f.art == Art::Start && !f.zu);
        if unten || self.fl.iter().any(|f| f.art == Art::Kontext && !f.zu) { self.fl.retain(|f| f.art != Art::Kontext); self.oeffnen(Art::Kontext, o, ort); } else { self.karte(Art::Kontext, o, ort) }
    }
    fn umschalten(&mut self, art: Art, o: &WlOutput) -> bool { let offen = self.fl.iter().any(|f| f.art == art && !f.zu && &f.ausgabe == o); if offen { self.zu() } else { self.karte(art, o, (0.0, 0.0)) } !offen }
    /// Bildschirm für Tastenkürzel: der mit der Maus, sonst der erste
    fn hier(&self) -> Option<WlOutput> { self.fl.iter().find(|f| f.maus.is_some()).map(|f| f.ausgabe.clone()).or_else(|| self.haupt()) }
    /// Vorschau der Fenster wegnehmen (Klick, Menü, Ziehen)
    pub fn vorschau_weg(&mut self) { if self.vorschau.take().is_some() { self.dienste.tun(Befehl::Vorschau(String::new())) } }
    /// Lebende Bilder der Fenster zeigt das KWin-Skript; hier steht nur, wo und welche
    fn vorschau_zeigen(&mut self, id: &str, o: &WlOutput, r: malen::Rechteck, t: f32) -> bool {
        let Some(l) = id.strip_prefix("app:").and_then(|i| self.z.leiste().into_iter().find(|l| l.id == i)).filter(|l| !l.fenster.is_empty()) else { return false };
        let k = |v: f32| (v * t).max(0.0) as f64; let j = serde_json::json!({ "screen": self.ausgabename(o), "x": k(r.x), "y": k(r.y), "w": k(r.b), "h": k(r.h), "dark": self.z.einst.dunkel(), "colors": self.z.einst.farbsatz().map(|s| { let c = |v: u32| format!("#{v:06X}"); serde_json::json!({ "card": c(s.karte), "line": c(s.rahmen), "ink": c(s.text), "soft": c(s.weich), "accent": c(s.akzent) }) }), "windows": l.fenster.iter().take(24).collect::<Vec<_>>() });
        self.vorschau = Some((id.into(), Instant::now())); self.dienste.tun(Befehl::Vorschau(j.to_string())); true
    }
    pub fn hinweis_weg(&mut self) { for f in self.fl.iter_mut().filter(|f| f.art == Art::Hinweis) { f.schliessen(&self.comp) } }
    /// Ohne Mitteilung gibt es auch keine Fläche dafür: Eine leere läge unsichtbar über den Fenstern
    pub fn meldungen_zeigen(&mut self) { if self.z.meldungen.is_empty() { return self.fl.retain(|f| f.art != Art::Meldungen) } if let Some(f) = self.fl.iter_mut().find(|f| f.art == Art::Meldungen) { f.neu_zeichnen(); return } if let Some(o) = self.haupt() { self.oeffnen(Art::Meldungen, &o, (0.0, 0.0)); } }
    /// Bilder nur so lange behalten, wie ihre Mitteilung sichtbar ist oder im Verlauf steht
    fn mitteilungsbilder(&mut self) { let z = &mut self.z; let (v, m) = (&z.verlauf, &z.meldungen); z.bilder.retain(|k, _| k.strip_prefix("mt:").is_none_or(|k| k.parse().is_ok_and(|k: u32| v.iter().any(|m| m.id == k) || m.iter().any(|m| m.0.id == k)))) }
    fn meldung_weg(&mut self, id: u32) { self.z.meldungen.retain(|m| m.0.id != id); self.mitteilungsbilder(); if self.z.meldungen.is_empty() { self.fl.retain(|f| f.art != Art::Meldungen) } else { self.schmutz(Art::Meldungen) } }
    fn anzeige(&mut self, was: Anzeige) {
        if self.fl.iter().any(|f| f.art == Art::Schnell && !f.zu) { return } self.z.anzeige = was; self.anzeige_nr += 1; self.spaeter(Duration::from_millis(1500), Spaeter::Anzeige(self.anzeige_nr));
        if self.fl.iter().any(|f| f.art == Art::Anzeige && !f.zu) { self.schmutz(Art::Anzeige) } else if let Some(o) = self.hier() { self.oeffnen(Art::Anzeige, &o, (0.0, 0.0)); }
    }
    fn lauter(&mut self, d: f32) { if !self.z.ton.da { return } let v = ((self.z.ton.laut + d) * 20.0).round() / 20.0; self.regler(crate::baukasten::Regler::Ton, v); self.anzeige(Anzeige::Ton) }

    // ---- Aktionen
    pub fn tun(&mut self, a: A, o: &WlOutput, ort: (f32, f32)) {
        match a {
            A::Nichts => {} A::Zu => if self.z.offen == Some(Art::Frage) || self.z.frage.is_some() { self.zu() } else { self.kontext_zu() },
            A::Schnell(s) => { let offen = self.fl.iter().any(|f| f.art == Art::Schnell && !f.zu); self.z.direkt = s != Seite::Haupt && (!offen || self.z.direkt); self.z.seite = s; self.z.wlan_wahl = None; self.z.netz_fehler.clear(); self.z.ungelesen = false; if s == Seite::Wlan { self.dienste.tun(Befehl::WlanSuchen) } if s == Seite::Drucker { self.dienste.tun(Befehl::Drucker(Druckwunsch::Jetzt)) } self.z.handy_weg = None;
                if offen && ort.0 >= 0.0 && !self.aus_leiste(ort) { for f in self.fl.iter_mut().filter(|f| f.art == Art::Schnell) { f.fokus = None; f.neu_zeichnen() } } else { while let Some((m, _)) = self.z.meldungen.first() { let id = m.id; self.meldung_weg(id) } self.umschalten(Art::Schnell, o); } }
            A::Kalender => if self.z.offen == Some(Art::Kalender) { self.zu() } else { self.zu(); self.kalender_auf = Some(o.clone()); let an = self.fl.iter().any(|f| f.art == Art::Leiste && f.ausgabe == *o && f.angelegt); self.dienste.tun(Befehl::Kalender((self.z.einst.leiste_luft(an) * self.z.einst.text()).round() as u32)) }, A::Monat(n) => { self.z.monat = if n == 0 { 0 } else { (self.z.monat + n).clamp(-1200, 1200) }; self.schmutz(Art::Kalender) }
            A::LeisteKlick(id) => self.leiste_klick(&id, o, ort),
            A::Starten(..) | A::NeuesFenster(_) | A::Oeffnen(_) | A::Befehl(_) | A::MitApp(..) => { self.zu(); self.marke_holen(a) }
            A::OrtOeffnen(a) => { self.zu(); self.marke_holen(A::Befehl(vec![if a.starts_with("file:") { "xdg-open" } else { "dolphin" }.into(), a])) } A::BenutzerEinst => self.tun(A::Befehl(vec!["suieinstellungen".into(), "benutzer".into()]), o, ort),
            A::FensterZeigen(u) => { self.zu(); self.fensterzustand(&u, State::Active, true) } A::FensterMini(u) => { self.zu(); self.fensterzustand(&u, State::Minimized, true) } A::FensterZu(u) => { self.zu(); for u in u.split(' ') { if let Some(p) = self.proxys.get(u) { p.close() } } }
            A::FensterBit(u, b) => { self.zu(); if let Some(f) = self.z.fenster.iter().find(|f| f.uuid == u) && let Some(p) = self.proxys.get(&u) { let an = if b == 4 { f.gross } else { f.vorne }; p.set_state(b, if an { 0 } else { b }) } }
            // KWin wendet seine Kürzel auf das aktive Fenster an, darum zuerst nach vorne holen
            A::FensterKwin(u, k) => { self.zu(); self.fensterzustand(&u, State::Active, true); self.spaeter(Duration::from_millis(90), Spaeter::Kwin(u, k)) }
            A::Kopieren(t) => { self.zu(); self.dienste.tun(Befehl::Kopieren(t)) } A::Auswerfen(p) => { self.zu(); self.dienste.tun(Befehl::Auswerfen(p)) } A::AuswerfenGeraet(k) => { self.zu(); self.dienste.tun(Befehl::AuswerfenGeraet(k)) } A::Laufwerk(k) => { let p = self.stickmenue(&k); let id = format!("lw:{k}"); let Some((o, ort)) = self.fl.iter().filter(|f| f.art == Art::Leiste).find_map(|f| { f.maus?; let z = f.zone(&id)?; let u = f.ursprung(&self.z); Some((f.ausgabe.clone(), (u.0 + z.r.x, u.1 - 8.0))) }) else { return }; self.kontext(p, &o, ort) } A::Unter(w) => { self.z.kontext.offen = w; self.schmutz(Art::Kontext) }
            A::LeisteRest(v) => { let p = self.restmenue(&v); self.kontext(p, o, ort) }
            A::LeisteMenue(id) => { let p = self.leistenmenue(&id); self.kontext(p, o, ort) } A::StartMenue(id) => { let p = self.startmenue(&id); self.kontext(p, o, ort) }
            A::Tisch(t) => { if self.kontext_offen() { self.kontext_zu() } self.tisch_tun(t) } A::Dateien(d) => { self.zu(); self.dienste.tun(Befehl::Dateien(d)) } A::GrundMenue => { let p = self.tischmenue(); self.kontext(p, o, ort) }
            A::LeerMenue => { let p = self.leermenue(); self.kontext(p, o, ort) } A::StartknopfMenue => { let p = self.startknopfmenue(); self.kontext(p, o, ort) }
            A::LeisteAnheften(id, an) => { Einstellungen::anheften(&mut self.z.einst.leiste, &id, an); self.gespeichert(); self.kontext_zu() } A::AufDesktop(id) => { self.kontext_zu(); self.auf_den_desktop(&id, None) } A::StartAnheften(id, an) => { Einstellungen::anheften(&mut self.z.einst.start, &id, an); self.gespeichert(); self.kontext_zu() }
            A::Fragen(e) => { self.z.frage = Some(Frage { updates: self.mitnehmen(&e), ..Frage::neu(e) }); self.karte(Art::Frage, o, (0.0, 0.0)) }
            // Die Karte muss weg: Das Fenster mit der Passwortfrage läge sonst darunter
            A::MitUpdates(e) => { self.zu(); self.dienste.tun(Befehl::EndeErlauben(e)) }
            A::Ausfuehren(Ende::Papierkorb) => { self.zu(); self.dienste.tun(Befehl::Dateien(Dateitun::KorbLeeren)) }
            A::Ausfuehren(e) => { self.frage_nr += 1; let mit = self.z.frage.as_ref().and_then(|q| q.mit); self.z.frage = Some(Frage { laeuft: true, mit, ..Frage::neu(e.clone()) }); let v = self.echte_fenster(); if v.is_empty() { self.enden(e) } else { for (u, _) in &v { if let Some(p) = self.proxys.get(u) { p.close() } } self.spaeter(Duration::from_millis(300), Spaeter::EndeWarten(self.frage_nr, 0)) } self.schmutz(Art::Frage) }
            A::Erzwingen(e) => { if let Some(q) = &mut self.z.frage { q.laeuft = true; q.offen.clear() } self.schmutz(Art::Frage); self.enden(e) }
            // Die Karte zeigt den Inhalt; der gewählte Eintrag geht an das Fenster, das vorher vorne war
            A::Ablage => { let auf = self.fl.iter().any(|f| f.art == Art::Ablage && !f.zu); if auf { self.zu() } else { self.karte(Art::Ablage, o, (0.0, 0.0)); if let Some(e) = self.z.ablage.iter().find(|e| e.fest).or(self.z.ablage.first()) { let id = format!("ab:{}", e.nr); if let Some(f) = self.fl.iter_mut().rfind(|f| f.art == Art::Ablage) { f.fokus = Some(id) } } } }
            A::AblageNehmen(nr) => { self.zu(); self.ablage.tun(Tun::Nehmen(nr)) } A::AblageLoeschen(nr) => self.ablage.tun(Tun::Loeschen(nr)), A::AblageAnheften(nr, an) => self.ablage.tun(Tun::Anheften(nr, an)), A::AblageLeeren => self.ablage.tun(Tun::Leeren),
            A::AblageMerken => { self.z.einst.ablage_verlauf = !self.z.einst.ablage_verlauf; self.ablage.tun(Tun::Merken(self.z.einst.ablage_verlauf)); self.gespeichert() }
            A::Sperren => { self.zu(); self.dienste.tun(Befehl::Sperren) } A::Standby => { self.zu(); self.dienste.tun(Befehl::Standby) } A::Ruhezustand => { self.zu(); self.dienste.tun(Befehl::Ruhezustand) } A::BenutzerWechseln => { self.zu(); self.dienste.tun(Befehl::BenutzerWechseln) }
            A::DunkelUm => { let e = &mut self.z.einst; e.thema = if e.dunkel() { Thema::Hell } else { Thema::Dunkel }; self.gespeichert(); let d = self.z.einst.dunkel(); self.mittel.symbole_neu(d); self.alles_schmutz(); thema::anwenden(&self.z.einst); self.dienste.tun(Befehl::ThemaMelden); if self.fl.iter().any(|f| f.art == Art::Kontext && !f.zu) { self.kontext_zu() } self.bald_vorwaermen() }
            A::Tempo(t) => { self.z.einst.tempo_setzen(t); self.gespeichert(); thema::tempo(t); self.dienste.tun(Befehl::ThemaMelden); self.dienste.tun(Befehl::KwinNeu) }
            A::NachtUm => { self.z.einst.nachtlicht = !self.z.einst.nachtlicht; self.gespeichert(); thema::anwenden(&self.z.einst); self.dienste.tun(Befehl::KwinNeu) }
            A::RuheUm => { self.z.einst.nicht_stoeren = !self.z.einst.nicht_stoeren; self.gespeichert() }
            A::KabelUm => { let n = &mut self.z.netz; let an = !(n.kabel || n.kabel_verbindet);
                if an && !n.kabel_steckt && !n.aus { self.eigene_meldung(t("Kein Netzwerkkabel eingesteckt"), t("Bitte das Kabel am PC und am Router prüfen."), ":usb-netz", false) } else { n.kabel = false; n.kabel_verbindet = an; self.dienste.tun(Befehl::KabelAn(an)) } self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
            A::WlanUm => { let v = !self.z.netz.wlan_an; self.z.netz.wlan_an = v; self.dienste.tun(Befehl::WlanAn(v)); if v { self.dienste.tun(Befehl::WlanSuchen) } self.schmutz(Art::Schnell) } A::BluetoothUm => { let v = !self.z.bt.an; self.z.bt.an = v; self.dienste.tun(Befehl::BluetoothAn(v)); self.schmutz(Art::Schnell) }
            A::FlugUm => { let an = !self.z.flug().unwrap_or(false); (self.z.netz.wlan_an, self.z.bt.an) = (!an, !an); self.dienste.tun(Befehl::Flugmodus(an)); self.schmutz(Art::Schnell) }
            A::StummUm => { let v = !self.z.ton.stumm; self.z.ton.stumm = v; if let Some(t) = &self.ton { t.stumm(v) } self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) } A::MikroUm => { let v = !self.z.ton.mikro_stumm; if let Some(t) = &self.ton { t.mikro_stumm(v) } }
            A::Ausgabe(n) => if let Some(t) = &self.ton { t.ausgabe(&n) },
            A::Blockieren => { let v = !self.z.energie.blockiert; self.z.energie.blockiert = v; self.dienste.tun(Befehl::Blockieren(v)); self.schmutz(Art::Leiste); self.schmutz(Art::Schnell) } A::Leistung(p) => { self.z.energie.leistung = p.clone(); self.dienste.tun(Befehl::Leistung(p)); self.schmutz(Art::Schnell) }
            A::WlanWahl(n) => { let w = self.z.netz.netze.iter().find(|w| w.name == n).cloned().unwrap_or_default(); self.z.netz_fehler.clear(); self.z.wlan_wort.leeren(); let schon = self.z.wlan_wahl.as_deref() == Some(&n);
                if schon { self.z.wlan_wahl = None } else { self.z.wlan_wahl = Some(n.clone()); if w.firma && !w.bekannt { self.z.netz_fehler = t("Firmennetz mit Benutzername: hier nicht möglich").into() } else if w.bekannt || !w.gesichert { self.z.netz_fehler = t("Verbindet …").into(); self.dienste.tun(Befehl::WlanVerbinden(n, None)) } } self.schmutz(Art::Schnell) }
            A::DruckerZeigen(k) => self.tun(A::Befehl(vec!["suieinstellungen".into(), format!("drucker:{k}")]), o, ort), A::DruckAbbrechen(v) => { for d in &mut self.z.drucker { d.auftraege.retain(|a| !v.contains(&a.nr)) } self.dienste.tun(Befehl::Drucker(Druckwunsch::Abbrechen(v))); self.schmutz(Art::Schnell) }
            // Gekoppelt wird mit Zutun am Handy; darum trennt erst der zweite Klick
            A::HandyTun(k, Handytat::Trennen) if self.z.handy_weg.as_ref() != Some(&k) => { self.z.handy_weg = Some(k); self.schmutz(Art::Schnell) }
            A::HandyTun(k, w) => { let Some(h) = self.z.handys.iter().find(|h| h.kennung == k).cloned() else { return }; self.z.handy_weg = None; if w == Handytat::Klingeln { self.schmutz(Art::Schnell) } else { self.zu() } self.dienste.tun(Befehl::Handy(h, w)) }
            A::Teilen(v) => { let p = self.teilmenue(v); self.kontext(p, o, ort) }
            A::WlanTrennen => self.dienste.tun(Befehl::WlanTrennen), A::BtVerbinden(p, v) => self.dienste.tun(Befehl::BluetoothVerbinden(p, v)),
            A::Vpn(k, an) => self.vpn(&k, an),
            // Läuft eines, trennt die Kachel; mit genau einem eingerichteten verbindet sie; sonst wählt man auf der Karte
            A::VpnUm => { let v: Vec<(String, bool, bool)> = self.z.netz.vpn.iter().map(|v| (v.schluessel().to_string(), v.stand != kern::vpn::Stand::Aus, v.trennbar())).collect(); let laeuft: Vec<_> = v.iter().filter(|v| v.1).collect();
                if laeuft.iter().any(|v| v.2) { for v in laeuft.into_iter().filter(|v| v.2) { self.vpn(&v.0, false) } } else if let ([], [v]) = (laeuft.as_slice(), v.as_slice()) { self.vpn(&v.0, true) } else { self.tun(A::Schnell(Seite::Vpn), o, ort) } }
            A::MitteilungZu(id) => { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.dienste.tun(Befehl::MitteilungZu(id, 2)); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
            A::MitteilungAktion(UPDATES, k) => self.updateaktion(&k),
            // Die Mitteilung bleibt, bis wirklich neu gestartet wird
            A::MitteilungAktion(id, k) if self.neustartmeldung(id) => { self.meldung_weg(id); self.schmutz(Art::Schnell); if k != "spaeter:" { self.tun(A::Fragen(Ende::Neustart), o, (0.0, 0.0)) } }
            A::MitteilungAktion(id, k) if id >= crate::dienste::mitteilungen::EIGENE && k.starts_with("auswerfen:") => { self.meldung_weg(id); self.zu(); self.dienste.tun(Befehl::AuswerfenGeraet(k["auswerfen:".len()..].into())); self.schmutz(Art::Schnell) }
            A::MitteilungAktion(id, k) if id >= crate::dienste::mitteilungen::EIGENE && k.starts_with("druckweg:") => { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); let v = k["druckweg:".len()..].split(',').filter_map(|n| n.parse().ok()).collect(); self.tun(A::DruckAbbrechen(v), o, ort); self.schmutz(Art::Schnell) }
            A::MitteilungAktion(id, k) if id >= crate::dienste::mitteilungen::EIGENE && k.starts_with("druckernie:") => { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.dienste.tun(Befehl::Drucker(Druckwunsch::Nie(k["druckernie:".len()..].into()))); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
            A::MitteilungAktion(id, k) if (k == "default" || ZIELE.iter().any(|z| k.starts_with(z))) && self.ziel_zu(id).is_some() => { let s = self.ziel_zu(id).unwrap_or_default(); self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.zu(); self.tun(A::Befehl(s), o, (0.0, 0.0)) }
            A::MitteilungAktion(id, k) => { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.zu(); self.marke_holen(A::MitteilungAktion(id, k)) }
            A::MitteilungenLeeren => { for m in std::mem::take(&mut self.z.verlauf) { self.dienste.tun(Befehl::MitteilungZu(m.id, 2)) } self.mitteilungsbilder(); self.z.ungelesen = false; self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
            A::InfoKlick(id) => { self.zu(); self.dienste.tun(Befehl::InfoKlick(id, ort.0 as i32, ort.1 as i32)) } A::InfoMitte(id) => self.dienste.tun(Befehl::InfoMitte(id, ort.0 as i32, ort.1 as i32)), A::InfoMenue(id) => { self.zu(); self.dienste.tun(Befehl::InfoMenue(id)) }
            A::InfoPunkt(id, i) => { self.zu(); self.dienste.tun(Befehl::InfoPunkt(id, i)) }
            A::DesktopZeigen => { self.zu(); if let Some(v) = &self.fenster_verw { v.show_desktop(1) } }
            a => self.start_tun(a, o, ort),
        }
    }
    fn aus_leiste(&self, ort: (f32, f32)) -> bool { self.fl.iter().any(|f| f.art == Art::Leiste && f.maus.is_some() && (ort.1 - (f.ursprung(&self.z).1 - 8.0)).abs() < 1.0) }
    pub fn gespeichert(&mut self) { self.z.einst.speichern(); self.alles_schmutz_ohne_grund() }
    pub fn alles_schmutz_ohne_grund(&mut self) { for f in self.fl.iter_mut().filter(|f| f.art != Art::Grund) { f.neu_zeichnen() } }
    fn echte_fenster(&self) -> Vec<(String, String)> { self.z.fenster.iter().filter(|f| !f.verborgen && f.schliessbar).map(|f| (f.uuid.clone(), f.titel.clone())).collect() }
    fn fensterzustand(&self, u: &str, s: State, an: bool) { if let Some(p) = self.proxys.get(u) { p.set_state(s as u32, if an { s as u32 } else { 0 }) } }
    fn leiste_klick(&mut self, id: &str, o: &WlOutput, ort: (f32, f32)) {
        let Some(l) = self.z.leiste().into_iter().find(|l| l.id == id) else { return }; if l.fenster.is_empty() { self.zu(); return self.marke_holen(A::Starten(id.into(), None)) }
        if l.fenster.len() == 1 { let u = l.fenster[0].clone(); self.zu(); let f = self.z.fenster.iter().find(|f| f.uuid == u); let aktiv = f.is_some_and(|f| f.aktiv && !f.minimiert); return self.fensterzustand(&u, if aktiv { State::Minimized } else { State::Active }, true) }
        let p: Vec<Punkt> = l.fenster.iter().filter_map(|u| self.z.fenster.iter().find(|f| &f.uuid == u)).map(|f| Punkt::neu(f.titel.clone(), "", A::FensterZeigen(f.uuid.clone())).wahl(f.aktiv)).collect(); self.kontext(p, o, ort)
    }
    /// Dateien mit einer App öffnen; nimmt sie nur eine auf einmal, startet sie für jede
    fn app_mit_dateien(&mut self, id: String, dateien: &[String]) {
        let Some(p) = self.z.app(&id).cloned() else { return eprintln!("{id} ist nicht installiert") }; let einzeln = !p.exec.contains("%F") && !p.exec.contains("%U");
        for g in dateien.chunks(if einzeln { 1 } else { dateien.len().max(1) }) { let befehl = p.befehl(&p.exec, g); if !befehl.is_empty() { self.dienste.tun(Befehl::Starten { id: id.clone(), befehl, ordner: p.ordner.clone(), marke: None }) } }
    }
    // ---- Starten, mit Marke, damit das neue Fenster vorne erscheint
    fn marke_holen(&mut self, a: A) {
        let (Some(v), Some(s)) = (&self.aktivierung, &self.sitz) else { return self.starten_mit(a, None) }; let Some(f) = self.fl.iter().find(|f| f.art == Art::Leiste) else { return self.starten_mit(a, None) };
        self.nr += 1; let n = self.nr; v.request_token(&self.qh, RequestData { app_id: Some("suissetux-schale".into()), seat_and_serial: Some((s.clone(), self.serie)), surface: Some(f.layer.wl_surface().clone()), udata: n }); self.aktion_marke.insert(n, a);
    }
    pub fn starten_mit(&mut self, a: A, marke: Option<String>) {
        let (id, befehl, ordner) = match a {
            A::MitteilungAktion(id, k) => return self.dienste.tun(Befehl::MitteilungAktion(id, k, marke)), A::Befehl(b) => (b.first().cloned().unwrap_or_default(), b, String::new()), A::MitApp(id, d) => { let Some(p) = self.z.app(&id) else { return }; (id, p.befehl(&p.exec, &[d.to_string_lossy().into_owned()]), p.ordner.clone()) } A::Oeffnen(p) => ("xdg-open".into(), vec!["xdg-open".into(), p.to_string_lossy().into_owned()], String::new()),
            A::Starten(id, n) => { let Some(p) = self.z.app(&id) else { return }; let e = n.and_then(|n| p.aktionen.get(n)).map(|a| &a.exec).unwrap_or(&p.exec); let b = p.befehl(e, &[]); let o = p.ordner.clone(); *self.z.einst.starts.entry(id.clone()).or_default() += 1; *self.z.gestartet.entry(id.clone()).or_default() += 1; self.z.einst.speichern(); (id, b, o) }
            A::NeuesFenster(id) => { let Some(p) = self.z.app(&id) else { return }; let e = p.aktionen.iter().find(|a| ist_neues_fenster(a)).map(|a| &a.exec).unwrap_or(&p.exec); let b = p.befehl(e, &[]); let o = p.ordner.clone(); *self.z.gestartet.entry(id.clone()).or_default() += 1; (id, b, o) } _ => return,
        };
        self.schmutz(Art::Leiste); self.dienste.tun(Befehl::Starten { id, befehl, ordner, marke })
    }
    // ---- Wetter: ohne Einschalten und Ort nie eine Anfrage
    pub fn wetter_holen(&mut self, jetzt: bool) { let w = &self.z.einst.wetter; if !w.an { return } let Some(o) = &w.ort else { return }; if !jetzt && self.z.wetter.is_some() && self.wetter_stand.is_some_and(|s| s.elapsed() < Duration::from_secs(w.takt.max(5) as u64 * 60)) { return } self.wetter_stand = Some(Instant::now()); self.z.wetter_fehler = false; self.dienste.tun(Befehl::Wetter(o.clone(), 8)) }
    pub fn wetter_weg(&mut self) { self.z.wetter = None; let _ = std::fs::remove_file(wetterdatei()); }
    // ---- Meldungen der Dienste
    pub fn ereignis(&mut self, e: Ereignis) {
        match e {
            Ereignis::Drucker(v) => { self.z.drucker = v; self.schmutz(Art::Leiste); self.schmutz(Art::Schnell) } Ereignis::Handys(v) => { if self.z.handy_weg.as_ref().is_some_and(|k| !v.iter().any(|h| &h.kennung == k)) { self.z.handy_weg = None } self.z.handys = v; self.schmutz(Art::Leiste); self.schmutz(Art::Schnell) }
            Ereignis::Erledigt(k) => { let id = nachrichtnummer(&k); if self.z.verlauf.iter().any(|m| m.id == id) { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) } }
            Ereignis::Netz(n) => { if n.wlan.is_some() { self.z.netz_fehler.clear(); if self.z.wlan_wahl == n.wlan.as_ref().map(|w| w.0.clone()) { self.z.wlan_wahl = None } } self.z.netz = n; self.schmutz(Art::Leiste); self.schmutz(Art::Schnell) }
            Ereignis::VpnFehler(n) => self.eigene_meldung(&tf("VPN „{}“ liess sich nicht schalten", &n), t("Bitte in den Einstellungen oder im Programm des Anbieters nachsehen."), ":vpn", false),
            Ereignis::NetzFehler(f) => { self.z.netz_fehler = f; self.schmutz(Art::Schnell) } Ereignis::Bluetooth(b) => self.bluetooth(b), Ereignis::BtVerloren(p) => { self.bt_verloren.insert(p); }
            Ereignis::Energie(e) => if e != self.z.energie { self.z.energie = e; self.schmutz(Art::Leiste); self.schmutz(Art::Schnell) },
            Ereignis::Akku(a) => if a != self.z.akku { let leer = |a: &Option<Akku>| a.as_ref().is_some_and(|a| a.prozent <= 10 && !a.laedt); let neu = leer(&a) && !leer(&self.z.akku); self.z.akku = a; self.schmutz(Art::Leiste); self.schmutz(Art::Schnell); if neu { self.eigene_meldung(t("Akku fast leer"), t("Bitte das Netzteil anschliessen."), "battery-caution", true) } },
            // Nur die Taste zeigt die Anzeige; wer am Regler zieht, sieht den Wert schon dort
            Ereignis::Helligkeit(v, taste) => { if !taste && self.ton_gezogen.is_some_and(|t| t.elapsed() < Duration::from_millis(700)) { return } if v != self.z.hell { self.z.hell = v; self.schmutz(Art::Schnell); self.schmutz(Art::Anzeige) } if taste { self.anzeige(Anzeige::Helligkeit) } }
            Ereignis::HelligkeitTaste => if self.z.hell.is_some() { self.anzeige(Anzeige::Helligkeit) },
            Ereignis::Ton(t) => { let gezogen = self.ton_gezogen.is_some_and(|t| t.elapsed() < Duration::from_millis(400)); let laut = self.z.ton.laut; if !t.da { self.spaeter(Duration::from_secs(4), Spaeter::TonNeu) } self.z.ton = t; if gezogen { self.z.ton.laut = laut } if self.gruss.is_some() { self.spaeter(Duration::from_millis(100), Spaeter::Begruessen) } self.schmutz(Art::Leiste); self.schmutz(Art::Schnell); self.schmutz(Art::Anzeige) }
            Ereignis::Ablage(v, da) => { self.z.ablage_bilder.retain(|n, _| v.iter().any(|e| e.nr == *n)); let vorher = self.z.ablage_da || !self.z.ablage.is_empty(); let jetzt = da || !v.is_empty(); self.z.ablage = v; self.z.ablage_da = da;
                if let Some(f) = self.fl.iter_mut().find(|f| f.art == Art::Ablage) { if f.fokus.as_deref().and_then(|i| i.strip_prefix("ab:")).is_some_and(|i| !self.z.ablage.iter().any(|e| i.split('#').next() == Some(e.nr.to_string().as_str()))) { f.fokus = None } f.neu_zeichnen() } if vorher != jetzt { self.schmutz(Art::Leiste) } }
            Ereignis::Ablagebild(nr, g, k, d) => if let Some(p) = malen::rgba(d, k.0, k.1) { self.z.ablage_bilder.insert(nr, (g, Arc::new(p))); self.schmutz(Art::Ablage) }, Ereignis::AblageBereit => self.spaeter(Duration::from_millis(20), Spaeter::AblageWarten(40)),
            Ereignis::Uhr => self.uhr_gestellt(),
            Ereignis::Mitteilung(m) => self.mitteilung(m), Ereignis::MitteilungWeg(id) => { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste) }
            Ereignis::Infobereich(v) => { self.z.bilder.retain(|k, _| !k.starts_with("info:")); for i in &v { if let Some(b) = &i.bild && let Some(p) = malen::rgba(b.2.clone(), b.0, b.1) { self.z.bilder.insert(format!("info:{}", i.id), Arc::new(p)); } } self.z.infos = v; self.schmutz(Art::Leiste) }
            Ereignis::InfoMenue(id, m) => { let Some((o, ort)) = self.fl.iter().filter(|f| f.art == Art::Leiste).find_map(|f| { f.maus?; let z = f.zone(&format!("info:{id}"))?; let u = f.ursprung(&self.z); Some((f.ausgabe.clone(), (u.0 + z.r.x, u.1 - 8.0))) }).or_else(|| { let f = self.fl.iter().find(|f| f.art == Art::Leiste)?; let z = f.zone(&format!("info:{id}"))?; let u = f.ursprung(&self.z); Some((f.ausgabe.clone(), (u.0 + z.r.x, u.1 - 8.0))) }) else { return }; let p = infopunkte(&id, &m); self.kontext(p, &o, ort) }
            Ereignis::Taste(t) => { let Some(o) = self.hier() else { return }; match t.as_str() { "start" | "suchen" => self.tun(A::Start, &o, (-1.0, 0.0)), "dateien" => self.tun(A::NeuesFenster("org.kde.dolphin".into()), &o, (0.0, 0.0)), "einstellungen" => self.tun(A::Starten("suieinstellungen".into(), None), &o, (0.0, 0.0)), "systemmonitor" => self.tun(A::Befehl(vec!["suisysteminfo".into(), "programme".into()]), &o, (0.0, 0.0)), "rechner" => self.tun(A::NeuesFenster("suicalc".into()), &o, (0.0, 0.0)), "schnell" | "mitteilungen" => { if self.fl.iter().any(|f| f.art == Art::Schnell && !f.zu) { self.zu() } else { self.tun(A::Schnell(Seite::Haupt), &o, (-1.0, 0.0)) } } "zwischenablage" => self.tun(A::Ablage, &o, (0.0, 0.0)), "ende" => self.tun(A::Fragen(Ende::Abmelden), &o, (0.0, 0.0)), "ausschalten" => self.tun(A::Fragen(Ende::Aus), &o, (0.0, 0.0)), "neustart" => self.tun(A::Fragen(Ende::Neustart), &o, (0.0, 0.0)), "lauter" => self.lauter(0.05), "leiser" => self.lauter(-0.05), "stumm" => { self.tun(A::StummUm, &o, (0.0, 0.0)); self.anzeige(Anzeige::Ton) } "mikrofon" => self.tun(A::MikroUm, &o, (0.0, 0.0)), _ => {} } }
            Ereignis::Fensterbild(u, b) => if self.z.fenster.iter().any(|f| f.uuid == u) { self.z.bilder.insert(format!("fen:{u}"), std::sync::Arc::new(b)); self.schmutz(Art::Leiste) }
            Ereignis::AppsNeu => { self.symbolversuch = 0; std::thread::spawn(kern::entfernbar::Bestand::jetzt); self.z.apps = kern::apps::alle(); self.z.zuordnen(); self.mittel.symbole_neu(self.z.einst.dunkel()); self.alles_schmutz_ohne_grund() } Ereignis::Zuletzt(v) => if v != self.z.zuletzt { self.z.zuletzt = v; self.schmutz(Art::Start) },
            Ereignis::Wetter(l) => { match l { Some(l) => { if let Ok(t) = serde_json::to_string(&l) { let _ = kern::sicher_schreiben(&wetterdatei(), &t); } self.z.wetter = Some(l); self.z.wetter_fehler = false } None => { self.z.wetter_fehler = true; self.wetter_stand = None } } if !self.z.einst.wetter.an { self.z.wetter = None } self.schmutz(Art::Start) }
            Ereignis::Orte(n, v) => if n == self.such_nr { let s = &mut self.z.start; s.ort_fehler = match &v { None => Some("Keine Verbindung"), Some(v) if v.is_empty() => Some("Kein Ort gefunden"), _ => None }; s.orte = v; self.schmutz(Art::Start) }, Ereignis::Treffer(n, v) => if n == self.such_nr { self.z.start.treffer = v; self.schmutz(Art::Start) },
            Ereignis::Kann(k) => { self.z.kann = k; self.schmutz(Art::Start) } Ereignis::Aufgewacht => { self.takt.ruhe(Instant::now(), Duration::from_secs(10)); self.minute(); self.wetter_stand = None }
            // Zu früh abgezogen? Das zeigt sich einen Augenblick später, dann klingt nur die Warnung
            Ereignis::Geraet(an) if { self.dienste.tun(Befehl::Drucker(Druckwunsch::Jetzt)); false } => { let _ = an; }
            Ereignis::Geraet(true) => if self.darf_stoeren() { self.klingen(Klang::Eingesteckt) }, Ereignis::Geraet(false) => self.spaeter(Duration::from_millis(280), Spaeter::GeraetWeg),
            Ereignis::Updates(s, spur, frisch) => { self.offene = Some((s.clone(), spur)); if frisch { self.updates(s) } }
            Ereignis::EndeErlaubt(e, a) => { let Some(o) = self.hier() else { return }; match a {
                Erlaubnis::Ja => { self.z.frage = Some(Frage { laeuft: true, mit: Some(Instant::now()), ..Frage::neu(e.clone()) }); self.karte(Art::Frage, &o, (0.0, 0.0)); self.tun(A::Ausfuehren(e), &o, (0.0, 0.0)) }
                // Passwort abgebrochen: zurück zur Frage
                Erlaubnis::Nein => self.tun(A::Fragen(e), &o, (0.0, 0.0)),
                Erlaubnis::Besetzt => self.eigene_meldung(t("Noch jemand ist angemeldet"), t("Updates beim Ausschalten gehen erst, wenn sonst niemand mehr angemeldet ist."), "suisoftware", false),
                Erlaubnis::Fehler => self.eigene_meldung(t("Das hat nicht geklappt"), t("Die Updates lassen sich jederzeit in Sui-Software einspielen."), "suisoftware", false) } }
            Ereignis::Einfuegen(t) => { let Some(i) = self.fl.iter().rposition(|f| f.art.karte() && !f.zu) else { return }; let art = self.fl[i].art; let Some(f) = self.feld() else { return }; f.ein(&t.trim_end_matches(['\r', '\n']).replace("\r\n", " ").replace(['\r', '\n', '\t'], " ")); self.fl[i].fokus = None; self.fl[i].neu_zeichnen(); if art == Art::Start { self.start_getippt() } }
            Ereignis::Befehl(b) => self.starten_mit(A::Befehl(b), None), Ereignis::MitApp(id, d) => self.app_mit_dateien(id, &d), Ereignis::Startsymbol(p) => { self.z.einst.menue.knopfsymbol = p; self.gespeichert() } Ereignis::Programmsymbol(id, p) => self.programmsymbol(&id, p), Ereignis::EinstNeu => self.einst_neu(), Ereignis::DateiKann(n, v) => self.datei_kann(n, v), Ereignis::Titelmenue(u, x, y) => self.titelmenue(&u, x, y), Ereignis::Gemeldet(m) => self.merken(m), Ereignis::Sticks(v) => { self.z.sticks = v; self.schmutz(Art::Leiste) }
            Ereignis::VorschauFehlt => if let Some((id, _)) = self.vorschau.take() && let Some(nr) = self.fl.iter().find(|f| f.art == Art::Leiste && f.maus.is_some()).map(|f| f.nr) { self.frist(Spaeter::Hinweis(nr, format!("!{id}"))) },
            e @ (Ereignis::Tisch(..) | Ereignis::Vorlagen(_) | Ereignis::Vorschau(..) | Ereignis::NeuDa(_) | Ereignis::Machbar(_) | Ereignis::Abgelegt(_) | Ereignis::Eingefuegt(..)) => self.tisch_ereignis(e),
            // SuiCalendar ist nicht installiert oder antwortet nicht: eigenes Kalenderblatt zeigen
            Ereignis::KalenderFehlt => if let Some(o) = self.kalender_auf.take().or_else(|| self.hier()) { self.z.monat = 0; self.umschalten(Art::Kalender, &o); },
            Ereignis::Fehler(f) => { if let Some(q) = &self.z.frage && q.laeuft { self.zu() } self.eigene_meldung(&f, "", "dialog-warning", false) }
        }
    }
    /// Eine andere App hat `desktop.toml` geschrieben
    fn einst_neu(&mut self) {
        if self.z.start.griff.is_some() || self.z.leistenzug.is_some() { return } let Some(n) = Einstellungen::nachlesen() else { return }; if n == self.z.einst { return } let alt = std::mem::replace(&mut self.z.einst, n); let e = &self.z.einst; let (d, l, ort) = (e.dunkel(), e.nachtlicht, e.wetter.ort != alt.wetter.ort || e.wetter.an != alt.wetter.an);
        let farben = d != alt.dunkel() || e.design != alt.design; let symbole = kern::symbole::setzen(e.symbolwahl()); if d != alt.dunkel() { self.mittel.symbole_neu(d) } if farben || symbole || l != alt.nachtlicht || e.titelleiste_schwarz != alt.titelleiste_schwarz || e.glas != alt.glas || e.titel_hoehe != alt.titel_hoehe { thema::anwenden(e); self.dienste.tun(Befehl::ThemaMelden); self.dienste.tun(Befehl::KwinNeu) } self.ablage.tun(Tun::Merken(self.z.einst.ablage_verlauf)); if ort { self.z.wetter = None; self.wetter_holen(true) } if self.z.einst.desktop != alt.desktop { self.neu_lesen() } if self.z.einst.schriften.desktop != alt.schriften.desktop { self.tisch_ordnen(); self.schmutz(Art::Grund) } if farben || symbole || self.z.einst.hintergrund != alt.hintergrund || self.z.einst.hintergrund_dunkel != alt.hintergrund_dunkel { self.schmutz(Art::Grund) } if self.z.einst.text() != alt.text() || self.z.einst.leiste_symbole != alt.leiste_symbole || /* auch das Schweben ändert den Streifen, den die Leiste belegt */ self.z.einst.leiste_streifen() != alt.leiste_streifen() { self.groesse_neu() } self.alles_schmutz_ohne_grund(); self.start_anpassen(); self.bald_vorwaermen()
    }
    fn vpn(&mut self, k: &str, an: bool) {
        let Some(v) = self.z.netz.vpn.iter_mut().find(|v| v.schluessel() == k) else { return }; let alt = v.clone(); if an { v.stand = kern::vpn::Stand::Verbindet }
        self.dienste.tun(Befehl::Vpn(Box::new(alt), an)); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste)
    }
    fn eigene_meldung(&mut self, titel: &str, text: &str, symbol: &str, dringend: bool) { self.nr += 1; self.mitteilung(Mitteilung { id: 0x7000_0000 + self.nr as u32, app: "SuisseTux".into(), symbol: symbol.into(), titel: titel.into(), text: text.into(), dringend, fluechtig: !dringend, dauer: -1, zeit: Some(chrono::Local::now()), ..Default::default() }) }
    fn voll(&self) -> bool { self.z.fenster.iter().any(|f| f.aktiv && f.voll && !f.minimiert) }
    fn darf_stoeren(&self) -> bool { !self.z.einst.nicht_stoeren && !self.voll() }
    /// Der gewählte Ausgang, sofern man ihn hören kann. `auto_null` ist der Platzhalter von PipeWire, bis ein Gerät bereit ist.
    fn ausgang(&self) -> Option<&str> { let t = &self.z.ton; if !t.da || t.stumm || t.laut <= 0.0 { return None } t.ausgaben.iter().find(|a| a.2).map(|a| a.0.as_str()).filter(|a| !a.starts_with("auto_null")) }
    fn klangbefehl(&mut self, k: Klang) -> Option<Vec<String>> { let e = &self.z.einst.klaenge; if !k.erlaubt(e) { return None } let (laut, aus) = (e.laut, self.ausgang()?.to_string()); if !self.takt.darf(k, Instant::now()) { return None } kern::klaenge::befehl(k, laut, &aus) }
    pub fn klingen(&mut self, k: Klang) { if let Some(b) = self.klangbefehl(k) { self.dienste.tun(Befehl::Klang(b)) } }
    /// Zuerst fertig klingen lassen: Mit dem Ende der Sitzung gehört die Soundkarte sofort nicht mehr diesem Benutzer. „Abbrechen“ gilt bis zuletzt.
    fn enden(&mut self, e: Ende) {
        let vor = self.ausgang().map_or(0, kern::klaenge::vorlauf) as u64; let Some(b) = self.klangbefehl(Klang::Abmelden) else { return self.schluss(e) };
        self.dienste.tun(Befehl::Klang(b)); self.spaeter(Duration::from_millis(vor + 1350), Spaeter::Enden(self.frage_nr))
    }
    fn schluss(&mut self, e: Ende) {
        let Some(seit) = self.z.frage.as_ref().and_then(|q| q.mit) else { return self.dienste.tun(Befehl::Ende(e)) };
        // Das Passwort gilt fünf Minuten. Hat das Schliessen der Apps länger gedauert, wird nochmals danach gefragt, und das Fenster dafür läge unter der Karte
        if seit.elapsed() > Duration::from_secs(270) { self.zu() } self.dienste.tun(Befehl::EndeMitUpdates(e))
    }
    /// Offene Updates, die sich beim Ausschalten oder Neustarten gleich mitnehmen lassen. Wurde seit dem Zählen etwas eingespielt, ist der Stand überholt: Dann lieber nicht fragen.
    fn mitnehmen(&self, e: &Ende) -> Option<Updatestand> { let (s, spur) = self.offene.as_ref().filter(|_| matches!(e, Ende::Aus | Ende::Neustart))?; (mitnehmbar(s, self.z.akku.as_ref(), &self.z.netz) && *spur == crate::dienste::updates::spur()).then(|| s.clone()) }
    fn neustartmeldung(&self, id: u32) -> bool { id != UPDATES && self.z.verlauf.iter().chain(self.z.meldungen.iter().map(|m| &m.0)).any(|m| m.id == id && m.aktionen.iter().any(|a| a.0 == NEUSTART)) }
    /// Einmal je Anmeldung, sobald der Ausgang feststeht; nicht nach einem Neustart der Oberfläche und nicht mehr, wenn man längst arbeitet
    fn begruessen(&mut self) {
        let Some(seit) = self.gruss else { return }; let her = seit.elapsed();
        if her < Duration::from_secs(25) {
            // Jede Änderung meldet sich hier wieder; dazwischen fragt die Frist nach
            let Some(jetzt) = self.ausgang().map(str::to_string) else { return self.gruss_nochmals() }; let mut stand: Vec<String> = self.z.ton.ausgaben.iter().filter(|a| !a.2).map(|a| a.0.clone()).collect(); stand.sort(); stand.insert(0, jetzt);
            if !self.wache.bereit(stand, kern::klaenge::gewaehlter_ausgang().as_deref(), kern::klaenge::usb_ton_offen(), her, Instant::now()) { return self.gruss_nochmals() }
        }
        self.gruss = None; let nr = std::env::var("XDG_SESSION_ID").unwrap_or_default(); let Some(d) = std::env::var_os("XDG_RUNTIME_DIR").map(|r| std::path::PathBuf::from(r).join("suissetux/begruesst")) else { return };
        if std::fs::read_to_string(&d).is_ok_and(|a| a == nr) { return } let _ = kern::sicher_schreiben(&d, &nr);
        if seit.elapsed() < Duration::from_secs(25) { self.klingen(Klang::Anmelden); self.takt.ruhe(Instant::now(), Duration::from_millis(5500)) }
    }
    /// Vergebens gesuchte Symbole nochmals suchen
    fn symbole_nochmals(&mut self) { self.symbol_wartet = false; self.mittel.fehlende_neu(self.z.einst.dunkel()); self.alles_schmutz_ohne_grund() }
    fn gruss_nochmals(&mut self) { if !self.gruss_wartet { self.gruss_wartet = true; self.spaeter(Duration::from_millis(100), Spaeter::Grusswarten) } }
    /// Wartende Updates stehen in der Mitteilungszentrale, bis sie eingespielt sind. Aufgeklappt wird die Erinnerung nach dem Anmelden, dann alle vier Stunden.
    fn updates(&mut self, s: Updatestand) {
        let (alt, zuletzt) = self.updates.take().unwrap_or_default(); let da = self.z.verlauf.iter().any(|m| m.id == UPDATES);
        let Some((titel, text, aktionen)) = updatetext(&s) else { self.updates = Some((s, None)); for id in self.z.verlauf.iter().filter(|m| m.id == UPDATES || m.aktionen.iter().any(|a| a.0 == NEUSTART)).map(|m| m.id).collect::<Vec<_>>() { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id) } self.schmutz(Art::Schnell); return self.schmutz(Art::Leiste) };
        let erinnern = zuletzt.is_none_or(|z| z.elapsed().map_or(true, |d| d + Duration::from_secs(300) >= crate::dienste::updates::ALLE)); let erinnern = erinnern || neues_dabei(&alt, &s); if !erinnern && (s == alt || !da) { self.updates = Some((s, zuletzt)); return }
        // Die Meldung von Sui-Software, dass ein Neustart fehlt, sagt dasselbe: nie beide nebeneinander
        for id in self.z.verlauf.iter().filter(|m| m.id != UPDATES && m.aktionen.iter().any(|a| a.0 == NEUSTART)).map(|m| m.id).collect::<Vec<_>>() { self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id) }
        let m = Mitteilung { id: UPDATES, app: "Sui-Software".into(), symbol: "suisoftware".into(), titel, text, aktionen, dauer: 12_000, zeit: Some(chrono::Local::now()), klang: Some(Klang::Hinweis), ..Default::default() };
        self.updates = Some((s, if erinnern { Some(std::time::SystemTime::now()) } else { zuletzt }));
        // Sonst nur den Text nachführen, ohne nochmals aufzuklappen
        if erinnern { /* wie neu, sonst bliebe sie beim zweiten Mal stumm */ self.z.verlauf.retain(|x| x.id != UPDATES); self.mitteilung(m) } else if let Some(x) = self.z.verlauf.iter_mut().find(|x| x.id == UPDATES) { *x = Mitteilung { zeit: x.zeit, ..m.clone() }; if let Some(x) = self.z.meldungen.iter_mut().find(|x| x.0.id == UPDATES) { x.0 = m } self.schmutz(Art::Schnell); self.meldungen_zeigen() }
    }
    /// Neuer Stand der Bluetooth-Geräte. Gemeldet wird erst nach kurzer Ruhe: Viele Geräte verbinden sich beim Aufwachen zweimal, und der Akkustand kommt einen Augenblick später.
    fn bluetooth(&mut self, b: Bluetooth) {
        if b == self.z.bt { return } let erst = !std::mem::replace(&mut self.bt_gelesen, true); let alt = std::mem::replace(&mut self.z.bt, b); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste);
        for g in self.z.bt.geraete.clone() { if erst { self.bt_gemeldet.insert(g.pfad, g.verbunden); } else if alt.geraete.iter().find(|a| a.pfad == g.pfad).is_some_and(|a| a.verbunden) != g.verbunden { self.spaeter(Duration::from_millis(1500), Spaeter::BtMelden(g.pfad)) } }
    }
    fn bt_melden(&mut self, pfad: &str) {
        let Some(g) = self.z.bt.geraete.iter().find(|g| g.pfad == pfad).cloned() else { self.bt_gemeldet.remove(pfad); return }; let verloren = self.bt_verloren.remove(pfad); if !bt_anders(&mut self.bt_gemeldet, &g.pfad, g.verbunden) { return }
        // Je Gerät eine Meldung: Die neue ersetzt die alte, sonst füllt ein Wackelkontakt den Verlauf
        let id = btnummer(pfad); self.z.verlauf.retain(|m| m.id != id); self.meldung_weg(id);
        self.mitteilung(Mitteilung { id, app: "Bluetooth".into(), symbol: g.art.bild().into(), titel: g.name.clone(), text: bttext(&g, verloren), aktionen: vec![("default".into(), String::new()), ("seite:bluetooth".into(), t("Ansehen").into())], dauer: -1, zeit: Some(chrono::Local::now()), klang: Some(if g.verbunden { Klang::Eingesteckt } else { Klang::Entfernt }), ..Default::default() });
    }
    /// Seite der Einstellungen, zu der ein eigener Hinweis führt
    /// Was ein Klick auf eine eigene Mitteilung startet: eine Seite der Einstellungen oder eine App in Sui-Software
    fn ziel_zu(&self, id: u32) -> Option<Vec<String>> { self.z.verlauf.iter().chain(self.z.meldungen.iter().map(|m| &m.0)).find(|m| m.id == id)?.aktionen.iter().find_map(|a| match a.0.strip_prefix("laufwerk:") { Some(k) if id >= crate::dienste::mitteilungen::EIGENE => Some(self.z.sticks.iter().find(|s| s.kennung == k).map(|s| s.oeffnen()).unwrap_or_else(|| vec!["dolphin".into(), "arbeitsplatz:/".into()])), Some(_) => None, None => ziel(&a.0).filter(|_| id >= crate::dienste::mitteilungen::EIGENE || !NUR_EIGENE.iter().any(|z| a.0.starts_with(z))) }) }
    fn updateaktion(&mut self, k: &str) {
        self.meldung_weg(UPDATES); if k == "spaeter:" { return self.schmutz(Art::Schnell) } self.zu(); let Some(o) = self.hier() else { return };
        // „Neustart nötig“ bleibt, bis wirklich neu gestartet wird; wer die Updates ansieht, hat die Erinnerung erledigt
        if self.updates.as_ref().is_some_and(|u| u.0.neustart) { self.tun(A::Fragen(Ende::Neustart), &o, (0.0, 0.0)) } else { self.z.verlauf.retain(|m| m.id != UPDATES); self.schmutz(Art::Schnell); self.schmutz(Art::Leiste); self.tun(A::Befehl(vec!["suisoftware".into(), "--updates".into()]), &o, (0.0, 0.0)) }
    }
    /// Wie `eigene_meldung`, bleibt aber in der Mitteilungszentrale stehen. Je Gerät eine: Die neue ersetzt die alte, sonst füllt ein Wackelkontakt den Verlauf.
    fn merken(&mut self, m: Nachricht) {
        let id = if m.kennung.is_empty() { self.nr += 1; 0x7000_0000 + self.nr as u32 } else { nachrichtnummer(&m.kennung) }; self.z.verlauf.retain(|x| x.id != id); self.meldung_weg(id);
        self.mitteilung(Mitteilung { id, app: "SuisseTux".into(), symbol: m.symbol, titel: m.titel, text: m.text, aktionen: m.aktionen, dauer: -1, zeit: Some(chrono::Local::now()), still: m.klang.is_none(), klang: m.klang, ..Default::default() })
    }
    fn mitteilung(&mut self, mut m: Mitteilung) {
        // Gerade erst erinnert: Die eigene Erinnerung daran ist damit erledigt
        if m.id != UPDATES && m.aktionen.iter().any(|a| a.0 == NEUSTART) { let alt: Vec<u32> = self.z.verlauf.iter().filter(|x| x.id != m.id && (x.id == UPDATES || x.aktionen.iter().any(|a| a.0 == NEUSTART))).map(|x| x.id).collect(); for id in alt { self.z.verlauf.retain(|x| x.id != id); self.meldung_weg(id) } let s = self.updates.take().map(|u| u.0).unwrap_or_default(); self.updates = Some((s, Some(std::time::SystemTime::now()))) }
        // Symbol der App, wenn die Meldung keines nennt oder nur die Kennung
        if m.bild.is_none() { let such = if m.symbol.is_empty() { m.app.clone() } else { m.symbol.clone() }; if let Some(a) = kern::apps::zu_fenster(&self.z.apps, &such) && !self.mittel.gibt_es(&m.symbol) { m.symbol = symbol(a) } }
        if let Some(b) = m.bild.as_ref().and_then(|b| malen::rgba(b.2.clone(), b.0, b.1)) { self.z.bilder.insert(format!("mt:{}", m.id), Arc::new(b)); }
        // Eine laufende Anzeige (Herunterladen, Kopieren) erneuert sich dauernd unter derselben Kennung: nur beim ersten Mal
        let neu = !self.z.verlauf.iter().any(|x| x.id == m.id) && !self.z.meldungen.iter().any(|x| x.0.id == m.id);
        if !m.fluechtig { self.z.verlauf.retain(|x| x.id != m.id); self.z.verlauf.insert(0, m.clone()); self.z.verlauf.truncate(50); self.z.ungelesen = true }
        let offen = self.fl.iter().any(|f| f.art == Art::Schnell && !f.zu); if offen { self.z.ungelesen = false }
        // Über einem Vollbild (Spiel, Film) erscheint nur Dringendes und auch das nur kurz: Jede Fläche darüber zwingt KWin zum Zusammensetzen und bringt Verzögerung. Alles andere wartet im Verlauf.
        let voll = self.voll(); if neu && !m.still && (self.darf_stoeren() || m.dringend) { self.klingen(m.klang.unwrap_or_else(|| Klang::zu_mitteilung(&m.app, &m.symbol, m.dringend))) }
        if !offen && (!self.z.einst.nicht_stoeren && !voll || m.dringend) { let bis = if voll { Some(Instant::now() + Duration::from_secs(8)) } else if m.dringend || m.dauer == 0 { None } else { Some(Instant::now() + Duration::from_millis(if m.dauer > 0 { (m.dauer as u64).clamp(3000, 30_000) } else { 6500 })) }; let id = m.id; self.z.meldungen.retain(|x| x.0.id != id); self.z.meldungen.push((m, bis)); while self.z.meldungen.len() > 4 { self.z.meldungen.remove(0); } if let Some(b) = bis { self.spaeter(b - Instant::now(), Spaeter::Meldung(id)) } self.meldungen_zeigen() } self.mitteilungsbilder();
        self.schmutz(Art::Leiste); self.schmutz(Art::Schnell)
    }
    // ---- Zeit
    pub fn minute(&mut self) { let alt = self.z.jetzt.date_naive(); self.z.jetzt = chrono::Local::now(); self.schmutz(Art::Leiste); self.schmutz(Art::Kalender); self.schmutz(Art::Start); if alt != self.z.jetzt.date_naive() { self.wetter_stand = None } if self.z.offen == Some(Art::Start) { self.wetter_holen(false) } }
    pub fn frist(&mut self, w: Spaeter) {
        match w {
            Spaeter::Meldung(id) => { let Some((_, Some(b))) = self.z.meldungen.iter().find(|m| m.0.id == id).cloned() else { return }; if b > Instant::now() + Duration::from_millis(30) { return }
                // Unter der Maus bleibt sie stehen
                if self.fl.iter().any(|f| f.art == Art::Meldungen && f.maus.is_some()) { if let Some(m) = self.z.meldungen.iter_mut().find(|m| m.0.id == id) { m.1 = Some(Instant::now() + Duration::from_secs(2)) } return self.spaeter(Duration::from_secs(2), Spaeter::Meldung(id)) } let fluechtig = !self.z.verlauf.iter().any(|m| m.id == id); self.meldung_weg(id); if fluechtig { self.dienste.tun(Befehl::MitteilungZu(id, 1)) } }
            Spaeter::Anzeige(n) => if n == self.anzeige_nr { for f in self.fl.iter_mut().filter(|f| f.art == Art::Anzeige) { f.schliessen(&self.comp) } },
            Spaeter::Hinweis(nr, id) => { let ohne = id.starts_with('!'); let id = id.trim_start_matches('!').to_string(); if self.kontext_offen() || self.z.start.zug.is_some() || self.z.leistenzug.is_some() { return } let Some(f) = self.fl.iter().find(|f| f.nr == nr && !f.zu) else { return }; if f.art == Art::Leiste && (self.z.offen.is_some() || self.leiste_gedrueckt.is_some_and(|t| t.elapsed() < Duration::from_millis(560))) { return } let Some(z) = f.maus.and_then(|(x, y)| f.treffer(x, y)) else { return }; if z.id != id || z.hinweis.is_empty() || self.fl.iter().any(|f| f.art == Art::Hinweis && !f.zu) { return } let u = f.ursprung(&self.z); if f.art == Art::Leiste && !ohne { let (r, o, t) = (malen::Rechteck::neu(u.0 + z.r.x, u.1 + z.r.y, z.r.b, z.r.h), f.ausgabe.clone(), f.t); if self.vorschau_zeigen(&id, &o, r, t) { return } } let Some(f) = self.fl.iter().find(|f| f.nr == nr) else { return }; let Some(z) = f.zone(&id) else { return }; let (ort, o, s) = ((u.0 + z.r.mitte().0, if f.art == Art::Leiste { u.1 } else { u.1 + z.r.y }), f.ausgabe.clone(), z.hinweis.clone()); self.z.hinweis = s; self.oeffnen(Art::Hinweis, &o, ort); }
            Spaeter::EndeWarten(n, runde) => {
                // Bis zu fünf Sekunden warten, bis alle Fenster zu sind; danach zeigen, was noch offen ist
                let e = self.echte_fenster(); let Some(q) = self.z.frage.as_mut().filter(|q| q.laeuft && n == self.frage_nr) else { return };
                if e.is_empty() { let e = q.ende.clone(); self.enden(e) } else if runde >= 16 { q.laeuft = false; q.offen = e.into_iter().map(|x| x.1).collect(); self.schmutz(Art::Frage) } else { self.spaeter(Duration::from_millis(300), Spaeter::EndeWarten(n, runde + 1)) }
            }
            Spaeter::Startmeldung(n) => if n == self.meldung_nr { self.z.start.meldung = None; self.schmutz(Art::Start) }, Spaeter::Blaettern(nr) => self.blaettern_weiter(nr),
            Spaeter::Unter(nr, id) => { if !self.fl.iter().any(|f| f.nr == nr && !f.zu && f.maus.and_then(|(x, y)| f.treffer(x, y)).is_some_and(|z| z.id == id)) { return } let Some(mut w) = weg_aus(&id) else { return }; if self.z.kontext.ebene(&w).is_empty() { w.pop(); } if w != self.z.kontext.offen { self.z.kontext.offen = w; self.schmutz(Art::Kontext) } }
            Spaeter::Programmseite(y) => { for f in self.fl.iter_mut().filter(|f| f.art == Art::Start) { if let Some(r) = f.rollbar("e:p") { r.ziel = y.min(r.hoechst()) } } self.schmutz(Art::Start) }
            Spaeter::Kwin(u, k) => if self.z.fenster.iter().any(|f| f.uuid == u && f.aktiv) { self.dienste.tun(Befehl::Kwinkuerzel(k)) },
            // Nach dem Schliessen der Karte ist das Fenster erst nach rund 120 ms wieder aktiv. X11-Programme wie Steam nehmen Tasten nochmals bis zu 60 ms später an (gemessen); 150 ms lassen Reserve.
            Spaeter::AblageWarten(n) => if self.fl.iter().any(|f| f.art.karte() && !f.zu) {} else if self.z.fenster.iter().any(|f| f.aktiv && !f.minimiert) { self.spaeter(Duration::from_millis(150), Spaeter::AblageTippen) } else if n > 0 { self.spaeter(Duration::from_millis(20), Spaeter::AblageWarten(n - 1)) },
            Spaeter::AblageTippen => if !self.fl.iter().any(|f| f.art.karte() && !f.zu) { self.einfuegen_tippen() },
            Spaeter::BtMelden(p) => self.bt_melden(&p), Spaeter::Vorwaermen(n) => self.vorwaermen(n), Spaeter::Begruessen => self.begruessen(), Spaeter::Orte(n) => self.orte_suchen(n), Spaeter::SymboleFehlen => self.symbole_nochmals(), Spaeter::Tischbild => self.tisch_zeigen(), Spaeter::Grusswarten => { self.gruss_wartet = false; self.begruessen() } Spaeter::Enden(n) => if n == self.frage_nr && let Some(q) = &self.z.frage && q.laeuft { let e = q.ende.clone(); self.schluss(e) }, Spaeter::GeraetWeg => if self.darf_stoeren() { self.klingen(Klang::Entfernt) },
            Spaeter::TonNeu => if !self.ton.as_ref().is_some_and(|t| t.lebt()) { self.ton = None; self.ton = crate::dienste::ton::Dienst::neu(self.ev.clone()) },
        }
    }
}
/// Feste Nummer einer Bluetooth-Meldung, je Gerät eine (FNV); eigener Bereich, damit sie keiner anderen Meldung in die Quere kommt
fn btnummer(pfad: &str) -> u32 { 0x6000_0000 | (pfad.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) & 0x0fff_ffff) }
/// Nummer einer eigenen Nachricht mit fester Kennung
fn nachrichtnummer(k: &str) -> u32 { 0x5000_0000 | (btnummer(k) & 0x0fff_ffff) }
fn bttext(g: &BtGeraet, verloren: bool) -> String { if g.verbunden { match g.akku { Some(a) => format!("{} · {}", t("Verbunden"), tf("Akku {} %", &a.to_string())), None => t("Verbunden").into() } } else { t(if verloren { "Verbindung unterbrochen" } else { "Getrennt" }).into() } }
/// `k:2.5` ist der sechste Eintrag im Untermenü des dritten
fn kennung(w: &[usize]) -> String { format!("k:{}", w.iter().map(usize::to_string).collect::<Vec<_>>().join(".")) }
fn weg_aus(id: &str) -> Option<Vec<usize>> { id.strip_prefix("k:")?.split('.').map(|n| n.parse().ok()).collect() }
/// Am Akku nur mit genug Vorrat und nie, wenn bloss Firmware wartet (die braucht das Netzteil); ohne Netz nur, was nichts mehr lädt
/// Kommt ein Update dazu, wird es gleich gemeldet, auch wenn jemand die letzte Erinnerung eben weggeklickt hat
fn neues_dabei(alt: &Updatestand, neu: &Updatestand) -> bool { neu.zahl > 0 && !neu.neustart && neu.namen.iter().any(|n| !alt.namen.contains(n)) }
fn mitnehmbar(s: &Updatestand, akku: Option<&Akku>, netz: &Netz) -> bool { s.zahl > 0 && s.sofort && akku.is_none_or(|a| a.laedt || a.prozent >= 30 && !s.nur_firmware) && (s.laden == 0 || !netz.da || netz.kabel || netz.wlan.is_some()) }
/// Womit eine Mitteilung an einen Ort führt. Die in `NUR_EIGENE` gelten nur für Meldungen von SuisseTux selbst (Kennung ab 0x5000_0000), nie für die einer App.
const ZIELE: [&str; 9] = ["druckerneu:", "seite:", "app:", "laufwerk:", "ort:", "partitionen:", "drucker:", "datei:", "zeigen:"];
const NUR_EIGENE: [&str; 6] = ["druckerneu:", "ort:", "partitionen:", "drucker:", "datei:", "zeigen:"];
fn ziel(a: &str) -> Option<Vec<String>> {
    if let Some(o) = a.strip_prefix("ort:") { return Some(vec!["dolphin".into(), o.into()]) } if let Some(p) = a.strip_prefix("partitionen:") { let mut v = vec!["gnome-disks".to_string()]; if p.starts_with("/dev/") { v.extend(["--block-device".into(), p.into()]) } return Some(v) }
    if a.starts_with("drucker:") || a.starts_with(druckstand::suche::AUFRUF) { return Some(vec!["suieinstellungen".into(), a.into()]) } if let Some(p) = a.strip_prefix("datei:").filter(|p| p.starts_with('/')) { return Some(vec!["xdg-open".into(), p.into()]) } if let Some(p) = a.strip_prefix("zeigen:").filter(|p| p.starts_with('/')) { return Some(vec!["dolphin".into(), "--select".into(), p.into()]) }
    // Eine App kann die Aktion selbst so nennen: nur schlichte Namen, nie ein Schalter
    use crate::dienste::mitteilungen as m; if let Some(s) = a.strip_prefix("seite:") { m::seite(s)?; return Some(vec!["suieinstellungen".into(), s.into()]) }
    match a.strip_prefix("app:").filter(|s| m::app(s).is_some())? { "updates" => Some(vec!["suisoftware".into(), "--updates".into()]), s => Some(vec!["suisoftware".into(), "--app".into(), s.into()]) }
}
/// Merkt den Stand nach der Ruhezeit. `false`: Es ist wieder wie zuletzt gemeldet, also nur ein kurzer Aussetzer
fn bt_anders(gemeldet: &mut std::collections::HashMap<String, bool>, pfad: &str, verbunden: bool) -> bool { gemeldet.insert(pfad.into(), verbunden).unwrap_or(false) != verbunden }
#[cfg(test)]
mod tests {
    use super::*;
    /// Kurz weg und wieder da meldet nichts, ein echter Wechsel genau einmal
    #[test] fn bluetooth_aussetzer() {
        let mut g = std::collections::HashMap::from([("/kopf".to_string(), true)]); assert!(!bt_anders(&mut g, "/kopf", true)); assert!(!bt_anders(&mut g, "/kopf", true));
        assert!(bt_anders(&mut g, "/kopf", false)); assert!(!bt_anders(&mut g, "/kopf", false)); assert!(bt_anders(&mut g, "/kopf", true)); assert!(!bt_anders(&mut g, "/neu", false)); assert!(bt_anders(&mut g, "/neu", true));
    }
    #[test] fn neues_update_meldet_sich_gleich() {
        let s = |n: &[&str]| Updatestand { zahl: n.len() as u32, namen: n.iter().map(|x| x.to_string()).collect(), ..Default::default() };
        assert!(neues_dabei(&s(&[]), &s(&["SuisseTux"])) && neues_dabei(&s(&["Firefox"]), &s(&["Firefox", "SuisseTux"])) && !neues_dabei(&s(&["Firefox", "Kate"]), &s(&["Kate"])) && !neues_dabei(&s(&["Kate"]), &s(&[])));
    }
    #[test] fn updates_in_worten() {
        let s = |zahl, n: &[&str], neustart| updatetext(&Updatestand { zahl, namen: n.iter().map(|x| x.to_string()).collect(), neustart, ..Default::default() }); assert!(s(0, &[], false).is_none());
        let a = s(1, &["Firefox"], false).unwrap(); assert_eq!((a.0.as_str(), a.1.as_str(), a.2[1].0.as_str()), ("1 Update bereit", "Firefox", "updates")); let n = s(0, &[], true).unwrap(); assert_eq!((n.0.as_str(), n.2[1].0.as_str()), ("Neustart nötig", NEUSTART));
        let n = s(1, &["Firmware"], true).unwrap(); assert_eq!((n.1.as_str(), n.2[1].0.as_str()), ("Updates sind installiert und wirken nach dem nächsten Start. 1 Update bereit: Firmware", NEUSTART));
        let b = |n, p: &[&str]| berichttext(n, &p.iter().map(|x| x.to_string()).collect::<Vec<_>>()); assert!(b(1, &[]).text.starts_with("Eine Aktualisierung")); assert!(b(7, &[]).text.starts_with("7 Aktualisierungen")); assert!(b(7, &["system", "firmware"]).text.starts_with("Offen geblieben: System, Firmware."));
    }
    #[test] fn beim_ausschalten() {
        let s = Updatestand { zahl: 3, sofort: true, laden: 1000, ..Default::default() }; let netz = Netz { da: true, kabel: true, ..Default::default() }; let ohne = Netz { da: true, ..Default::default() }; let akku = |prozent, laedt| Akku { prozent, laedt, minuten: 0 };
        assert!(mitnehmbar(&s, None, &netz)); assert!(mitnehmbar(&s, Some(&akku(80, false)), &netz)); assert!(!mitnehmbar(&s, Some(&akku(20, false)), &netz)); assert!(mitnehmbar(&s, Some(&akku(20, true)), &netz)); assert!(!mitnehmbar(&s, None, &ohne));
        assert!(mitnehmbar(&Updatestand { laden: 0, ..s.clone() }, None, &ohne)); assert!(!mitnehmbar(&Updatestand { sofort: false, ..s.clone() }, None, &netz)); assert!(!mitnehmbar(&Updatestand { nur_firmware: true, ..s.clone() }, Some(&akku(80, false)), &netz)); assert!(!mitnehmbar(&Updatestand::default(), None, &netz));
    }
    #[test] fn updates_mit_namen() {
        let s = |zahl, n: &[&str], neustart| updatetext(&Updatestand { zahl, namen: n.iter().map(|x| x.to_string()).collect(), neustart, ..Default::default() });
        let v = s(5, &["Linux-Kernel", "Firefox", "VLC", "GIMP", "Kate"], false).unwrap(); assert_eq!((v.0.as_str(), v.1.as_str()), ("5 Updates bereit", "Linux-Kernel, Firefox, VLC und weitere")); assert_eq!(s(2, &[], false).unwrap().1, "");
    } use malen::Rechteck;
    fn z(id: &str, x: f32, y: f32) -> Zone { let r = Rechteck::neu(x, y, 10.0, 10.0); Zone { id: id.into(), r, voll: r, links: A::Zu, rechts: A::Nichts, mitte: A::Nichts, regler: None, hinweis: String::new(), tastatur: true, rolle: 0 } }
    #[test] fn klick_auf_mitteilung() { assert_eq!(ziel("seite:bluetooth").unwrap(), ["suieinstellungen", "bluetooth"]); assert_eq!(ziel("app:org.kde.krita").unwrap(), ["suisoftware", "--app", "org.kde.krita"]); assert_eq!(ziel("app:updates").unwrap(), ["suisoftware", "--updates"]); assert!(ziel("default").is_none()); for a in ["seite:--hilfe", "seite:", "app:--entfernen", "app:", "app:a b"] { assert!(ziel(a).is_none(), "{a}") } }
    #[test] fn bluetooth_in_worten() { let g = |verbunden, akku| BtGeraet { verbunden, akku, ..Default::default() }; assert_eq!([bttext(&g(true, Some(82)), false), bttext(&g(true, None), true), bttext(&g(false, None), false), bttext(&g(false, Some(5)), true)], ["Verbunden · Akku 82 %", "Verbunden", "Getrennt", "Verbindung unterbrochen"]); let (a, b) = (btnummer("/org/bluez/hci0/dev_1"), btnummer("/org/bluez/hci0/dev_2")); assert!(a != b && a >> 28 == 6 && a != UPDATES) }
    #[test] fn wege() { assert_eq!(weg_aus(&kennung(&[2, 5])), Some(vec![2, 5])); assert_eq!((weg_aus("k"), weg_aus("ks:1"), weg_aus("k:")), (None, None, None)) }
    #[test] fn pfeile() { let v = [z("a", 0.0, 0.0), z("b", 20.0, 0.0), z("c", 0.0, 20.0), z("d", 20.0, 20.0)]; let n = |von, x, y| nachbar(&v, von, x, y).map(|z| z.id.as_str()); assert_eq!(n(None, 0.0, 1.0), Some("a")); assert_eq!(n(Some("a"), 1.0, 0.0), Some("b")); assert_eq!(n(Some("a"), 0.0, 1.0), Some("c")); assert_eq!(n(Some("d"), -1.0, 0.0), Some("c")); assert_eq!(n(Some("d"), 1.0, 0.0), None); }
}
