// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Eingerichtete AppImages: Datei im Ordner „AppImages“, Startdatei, Logo und ein kleines Verzeichnis darüber.
use crate::{Fehler, finden, lesen::{self, Inhalt}, netz::Netz, quelle::{self, Befund, Herkunft, Neu, Quelle}, unterschrift};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashSet, fs, io::Write, os::unix::fs::{OpenOptionsExt, PermissionsExt}, path::{Path, PathBuf}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eintrag {
    /// Name der Startdatei ohne Endung, beginnt mit `appimage-`
    pub id: String,
    pub name: String, pub urname: String, pub kurz: String, pub kennung: String, pub version: String, pub hersteller: String, pub lizenz: String, pub webseite: String,
    pub datei: PathBuf, pub bild: Option<PathBuf>, pub bereich: String,
    pub sha256: String, pub groesse: u64,
    pub quelle: Option<Quelle>, pub herkunft: Herkunft, pub nummer: u64, pub stand: String,
    /// Arten von Quellen, die frühere Fassungen nicht kennen, stehen in der Datei hier statt unter `quelle`: Wer das System zurücknimmt, behält so sein Verzeichnis
    #[serde(skip_serializing_if = "Option::is_none")] pub quelle_neu: Option<Quelle>,
    /// Name, unter dem die Datei geladen wurde, und wann zuletzt von selbst nach einer Quelle gesucht wurde
    pub urdatei: String, pub gesucht: u64,
    /// Fingerabdruck der Unterschrift; gibt es einen, muss jede neue Fassung denselben haben
    pub schluessel: Option<String>,
    /// Von selbst erneuern
    pub auto: bool,
    /// Die Quelle wurde nur über den Namen gefunden, und der Benutzer hat ihr noch nicht zugestimmt: nichts von dort holen
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub nur_name: bool,
    pub neu: Option<Neu>, pub problem: Option<String>, pub geprueft: u64,
    pub vorher: Option<Vorher>,
    /// Diese Fassung hat der Benutzer zurückgenommen: nicht nochmals anbieten
    pub abgelehnt: String,
    /// So heisst die neuste Fassung des Herstellers, wenn er sie nicht als AppImage anbietet
    #[serde(skip_serializing_if = "String::is_empty")] pub ohne: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vorher { pub datei: PathBuf, pub version: String, pub sha256: String, pub stand: String }
/// Wahl des Benutzers beim Einrichten
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wahl { /// Hauptgruppe im Startmenü, zum Beispiel `Office`
    pub bereich: String, pub schreibtisch: bool, pub auto: bool }

/// Wo alles liegt; für Tests austauschbar
#[derive(Clone, Debug, PartialEq)]
pub struct Buch { pub ordner: PathBuf, pub daten: PathBuf, pub starter: PathBuf, pub schreibtisch: Option<PathBuf> }

/// So viele Sekunden, bis eine vergebliche Suche nach der Quelle wiederholt wird
const SUCHPAUSE: u64 = 7 * 86_400;
pub const GRUPPEN: &[&str] = &["Network", "Office", "Graphics", "AudioVideo", "Game", "Development", "Education", "System", "Utility"];
fn jetzt() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn schreiben(p: &Path, b: &[u8], rechte: u32) -> std::io::Result<()> {
    let o = p.parent().ok_or(std::io::ErrorKind::InvalidInput)?; fs::create_dir_all(o)?; let t = o.join(format!(".{}.neu", p.file_name().unwrap_or_default().to_string_lossy())); let _ = fs::remove_file(&t);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(rechte).open(&t)?; f.write_all(b)?; f.sync_all()?; fs::rename(&t, p)
}

impl Buch {
    pub fn hier() -> Option<Buch> {
        let heim = PathBuf::from(std::env::var_os("HOME")?); if !heim.is_absolute() { return None }
        let daten = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| heim.join(".local/share"));
        Some(Buch { ordner: heim.join("AppImages"), starter: daten.join("applications"), daten: daten.join("suissetux/appimages"), schreibtisch: schreibtisch(&heim) })
    }
    fn verzeichnis(&self) -> PathBuf { self.daten.join("verzeichnis.json") }
    pub fn lesen(&self) -> Vec<Eintrag> { let mut v: Vec<Eintrag> = fs::read(self.verzeichnis()).ok().and_then(|b| serde_json::from_slice(&b).map_err(|e| eprintln!("AppImages: {e}")).ok()).unwrap_or_default(); for e in &mut v { if let Some(q) = e.quelle_neu.take() { e.quelle = Some(q) } } v }
    /// Zeitgeber und Fenster arbeiten am selben Verzeichnis: immer nur einer, und jeder sieht den neusten Stand
    pub fn aendern<T>(&self, f: impl FnOnce(&mut Vec<Eintrag>) -> Result<T, Fehler>) -> Result<T, Fehler> {
        fs::create_dir_all(&self.daten)?; let s = fs::OpenOptions::new().create(true).truncate(false).write(true).open(self.daten.join("sperre"))?;
        rustix::fs::flock(&s, rustix::fs::FlockOperation::LockExclusive).map_err(std::io::Error::from)?;
        // Ein unlesbares Verzeichnis nie überschreiben, sondern zur Seite legen
        let d = self.verzeichnis(); if d.exists() && fs::read(&d).ok().and_then(|b| serde_json::from_slice::<Vec<Eintrag>>(&b).ok()).is_none() { let _ = fs::rename(&d, self.daten.join(format!("verzeichnis-kaputt-{}.json", jetzt()))); }
        let mut v = self.lesen(); let alt = v.clone(); let r = f(&mut v)?;
        if v != alt { for e in &mut v { if matches!(e.quelle, Some(Quelle::Electron { .. } | Quelle::Seite { .. } | Quelle::Datei { .. })) { e.quelle_neu = e.quelle.take() } } schreiben(&d, &serde_json::to_vec_pretty(&v).map_err(|_| Fehler::Datei)?, 0o600)? }
        Ok(r)
    }
    pub fn eintrag(&self, id: &str) -> Option<Eintrag> { self.lesen().into_iter().find(|e| e.id == id) }
    /// Ordner anlegen, mit eigenem Symbol
    pub fn ordner_da(&self) -> std::io::Result<()> { let neu = !self.ordner.exists(); fs::create_dir_all(&self.ordner)?; if neu { schreiben(&self.ordner.join(".directory"), b"[Desktop Entry]\nIcon=folder-appimage\n", 0o644)? } Ok(()) }
    fn ablage(&self) -> PathBuf { self.ordner.join(".vorher") }

    /// Schon eingerichtet? Dieselbe Datei oder dieselbe App
    pub fn bekannt(&self, i: &Inhalt) -> Option<Eintrag> { let v = self.lesen(); v.iter().find(|e| e.sha256 == i.sha256).or_else(|| v.iter().find(|e| e.kennung == i.kennung && e.urname == i.urname)).cloned() }
    pub fn mit_datei(&self, p: &Path) -> Option<Eintrag> { let p = fs::canonicalize(p).ok()?; self.lesen().into_iter().find(|e| fs::canonicalize(&e.datei).is_ok_and(|d| d == p)) }

    /// Einrichten: Die Datei zieht in den Ordner „AppImages“, das Programm erscheint im Startmenü. `abdruck` ist die Prüfsumme der Datei, die
    /// der Benutzer gesehen und bestätigt hat.
    pub fn einrichten(&self, quelle: &Path, abdruck: &str, w: &Wahl, b: &Befund) -> Result<Eintrag, Fehler> {
        self.ordner_da()?; let i = lesen::lesen(quelle)?; if i.sha256 != abdruck { return Err(Fehler::Pruefsumme) }
        let schluessel = unterschrift::schluessel(quelle); let name = quelle.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.aendern(|v| {
            let alt = v.iter().position(|e| e.kennung == i.kennung && e.urname == i.urname);
            // Eine unterschriebene App darf keine Datei ohne diese Unterschrift ablösen
            if let Some(a) = alt && v[a].schluessel.is_some() && v[a].schluessel != schluessel { return Err(Fehler::Unterschrift) }
            let id = match alt { Some(a) => v[a].id.clone(), None => frei(&kurzname(&i.kennung), |x| v.iter().any(|e| e.id == x) || self.starter.join(format!("{x}.desktop")).exists()) };
            let ziel = match alt { Some(a) => v[a].datei.clone(), None => { let n = dateiname(&i.name); let mut p = self.ordner.join(format!("{n}.AppImage")); let mut k = 2; while p.exists() && !gleich(&p, quelle) { p = self.ordner.join(format!("{n} {k}.AppImage")); k += 1 } p } };
            let mut e = alt.map(|a| v[a].clone()).unwrap_or_default();
            if alt.is_some() && !gleich(&ziel, quelle) { self.weglegen(&mut e)? }
            umziehen(quelle, &ziel)?;
            e.id = id; e.datei = ziel; e.bereich = if GRUPPEN.contains(&w.bereich.as_str()) { w.bereich.clone() } else { "Utility".into() }; self.angaben(&mut e, &i)?;
            e.schluessel = schluessel; (e.neu, e.problem, e.abgelehnt) = (None, None, String::new()); if !gleich(quelle, &e.datei) || e.urdatei.is_empty() { e.urdatei = name }
            if b.herkunft != Herkunft::Unbekannt || alt.is_none() { (e.quelle, e.herkunft, e.nummer, e.stand) = (b.quelle.clone().filter(|_| b.herkunft != Herkunft::Unbekannt), b.herkunft, b.nummer, b.stand.clone()) }
            if !b.version.is_empty() && e.version.is_empty() { e.version = b.version.clone() }
            // Das gesetzte Häkchen neben dem sichtbaren Ort ist die Zustimmung
            e.nur_name = b.nur_name && !w.auto; e.auto = w.auto && e.darf_auto();
            if w.schreibtisch { self.auf_schreibtisch(&e) }
            match alt { Some(a) => v[a] = e.clone(), None => v.push(e.clone()) }
            Ok(e)
        })
    }
    /// Angaben, Logo und Startdatei zur Datei, die jetzt am Platz liegt
    fn angaben(&self, e: &mut Eintrag, i: &Inhalt) -> Result<(), Fehler> {
        (e.name, e.urname, e.kurz, e.kennung, e.version, e.hersteller, e.lizenz, e.sha256, e.groesse) = (i.name.clone(), i.urname.clone(), i.kurz.clone(), i.kennung.clone(), i.version.clone(), i.hersteller.clone(), i.lizenz.clone(), i.sha256.clone(), i.groesse);
        e.webseite = i.adressen.first().cloned().unwrap_or_default();
        fs::set_permissions(&e.datei, fs::Permissions::from_mode(0o755))?;
        let alt = e.bild.take();
        if let Some(b) = &i.bild { let p = self.daten.join(format!("{}-{}.{}", e.id, &i.sha256[..8], if b.svg { "svg" } else { "png" })); schreiben(&p, &b.daten, 0o644)?; e.bild = Some(p) }
        if let Some(a) = alt.filter(|a| Some(a) != e.bild.as_ref() && a.starts_with(&self.daten)) { let _ = fs::remove_file(a); }
        schreiben(&self.starter.join(format!("{}.desktop", e.id)), starter(e, i.starter.as_deref().unwrap_or("")).as_bytes(), 0o644)?;
        Ok(())
    }
    /// Die heutige Fassung aufheben, damit man zurück kann. Es bleibt immer nur eine.
    fn weglegen(&self, e: &mut Eintrag) -> Result<(), Fehler> {
        fs::create_dir_all(self.ablage())?; let p = self.ablage().join(format!("{}.AppImage", e.id)); let _ = fs::remove_file(&p);
        // Ein zweiter Name auf dieselbe Datei: Am Platz liegt so in jedem Augenblick eine ganze Fassung
        if fs::hard_link(&e.datei, &p).is_err() { fs::copy(&e.datei, &p)?; }
        e.vorher = Some(Vorher { datei: p, version: e.version.clone(), sha256: e.sha256.clone(), stand: e.stand.clone() }); Ok(())
    }
    fn auf_schreibtisch(&self, e: &Eintrag) { if let Some(s) = &self.schreibtisch { let z = s.join(format!("{}.desktop", e.id)); let _ = fs::remove_file(&z); if let Err(f) = std::os::unix::fs::symlink(self.starter.join(format!("{}.desktop", e.id)), z) { eprintln!("Desktop: {f}") } } }

    pub fn entfernen(&self, id: &str) -> Result<Eintrag, Fehler> {
        self.aendern(|v| {
            let Some(i) = v.iter().position(|e| e.id == id) else { return Err(Fehler::NichtDa) }; let e = v.remove(i);
            self.spuren_weg(&e); if e.datei.starts_with(&self.ordner) { match fs::remove_file(&e.datei) { Err(f) if f.kind() != std::io::ErrorKind::NotFound => return Err(f.into()), _ => {} } }
            Ok(e)
        })
    }
    fn spuren_weg(&self, e: &Eintrag) {
        let mut weg = vec![self.starter.join(format!("{}.desktop", e.id))]; weg.extend(e.bild.clone().filter(|b| b.starts_with(&self.daten))); weg.extend(e.vorher.as_ref().map(|x| x.datei.clone()).filter(|d| d.starts_with(self.ablage())));
        // Nur ein Verweis auf unsere Startdatei, nie etwas Eigenes des Benutzers
        if let Some(s) = &self.schreibtisch { let z = s.join(format!("{}.desktop", e.id)); if z.is_symlink() { weg.push(z) } }
        for w in weg { let _ = fs::remove_file(w); }
    }
    /// Von Hand gelöschte Dateien austragen; hat sich eine App selbst erneuert, ihre Angaben neu lesen. Gibt die ausgetragenen zurück
    pub fn abgleichen(&self) -> Result<Vec<String>, Fehler> {
        if self.lesen().is_empty() { return Ok(Vec::new()) }
        self.aendern(|v| {
            let mut weg = Vec::new();
            // Ist der ganze Ordner fort, hängt vielleicht nur ein Laufwerk nicht: nichts anrühren
            if self.ordner.is_dir() { v.retain(|e| { let da = e.datei.exists(); if !da { self.spuren_weg(e); weg.push(e.id.clone()) } da }) }
            for e in v.iter_mut() {
                if fs::metadata(&e.datei).is_ok_and(|m| m.len() == e.groesse) && self.starter.join(format!("{}.desktop", e.id)).exists() { continue }
                if let Ok(i) = lesen::lesen(&e.datei) && i.kennung == e.kennung { if i.sha256 != e.sha256 { (e.neu, e.stand) = (None, String::new()) } self.angaben(e, &i)?; }
            }
            Ok(weg)
        })
    }
    /// AppImages im Ordner, die noch nicht eingerichtet sind
    pub fn lose(&self) -> Vec<PathBuf> {
        let da: HashSet<PathBuf> = self.lesen().into_iter().map(|e| e.datei).collect();
        let mut v: Vec<PathBuf> = fs::read_dir(&self.ordner).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !da.contains(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) && lesen::ist(p)).take(50).collect(); v.sort(); v
    }

    /// Am Original-Ort nachsehen. Trägt das Ergebnis ein und gibt die neue Fassung zurück
    pub fn pruefen(&self, n: &dyn Netz, id: &str) -> Result<Option<Neu>, Fehler> {
        let e = self.eintrag(id).ok_or(Fehler::NichtDa)?; let r = neuere(n, &e);
        self.aendern(|v| { if let Some(x) = v.iter_mut().find(|x| x.id == id) { x.geprueft = jetzt(); match &r { Ok((a, ohne)) => (x.neu, x.problem, x.ohne) = (a.clone(), None, ohne.clone()), Err(Fehler::Netz) => {} Err(f) => (x.neu, x.problem) = (None, Some(f.satz().into())) } } Ok(()) })?;
        r.map(|x| x.0)
    }
    /// Neue Fassung laden, prüfen und an den Platz der alten setzen. Bis zum letzten Schritt bleibt die alte unberührt
    pub fn aktualisieren(&self, n: &dyn Netz, id: &str, melde: &mut dyn FnMut(f32) -> bool) -> Result<Eintrag, Fehler> {
        let e = self.eintrag(id).ok_or(Fehler::NichtDa)?; let q = e.quelle.clone().ok_or(Fehler::NichtDa)?;
        let x = match self.pruefen(n, id)? { Some(x) => x, None => return Ok(e) };
        fs::create_dir_all(self.ablage())?; let teil = self.ablage().join(format!(".{id}-{}.teil", std::process::id()));
        let r = quelle::laden(n, &q, &x, &teil, melde).and_then(|()| {
            let i = lesen::lesen(&teil)?; gleiche_app(&e, &i)?;
            // Derselbe Inhalt unter neuem Datum: nur den Zeitpunkt merken
            if i.sha256 == e.sha256 { return self.aendern(|v| { let e = v.iter_mut().find(|y| y.id == id).ok_or(Fehler::NichtDa)?; (e.neu, e.problem, e.stand) = (None, None, x.stand.clone()); Ok(e.clone()) }) } if e.schluessel.is_some() && unterschrift::schluessel(&teil) != e.schluessel { return Err(Fehler::Unterschrift) }
            self.aendern(|v| {
                let e = v.iter_mut().find(|y| y.id == id).ok_or(Fehler::NichtDa)?; self.weglegen(e)?; fs::set_permissions(&teil, fs::Permissions::from_mode(0o755))?; fs::rename(&teil, &e.datei)?;
                self.angaben(e, &i)?; if e.version.is_empty() || !e.version.contains(|c: char| c.is_ascii_digit()) { e.version = x.version.clone() }
                e.urdatei = x.datei.clone(); if let Some(Quelle::Datei { adresse }) = &mut e.quelle { adresse.clone_from(&x.adresse) }
                (e.neu, e.problem, e.herkunft, e.stand) = (None, None, Herkunft::Bestaetigt, x.stand.clone()); Ok(e.clone())
            })
        });
        let _ = fs::remove_file(&teil);
        if let Err(f) = &r && !matches!(f, Fehler::Netz | Fehler::Abgebrochen) { let _ = self.aendern(|v| { if let Some(e) = v.iter_mut().find(|y| y.id == id) { e.problem = Some(f.satz().into()) } Ok(()) }); }
        r
    }
    /// Zur vorherigen Fassung zurück; die zurückgenommene wird nicht wieder angeboten
    pub fn zurueck(&self, id: &str) -> Result<Eintrag, Fehler> {
        self.aendern(|v| {
            let e = v.iter_mut().find(|e| e.id == id).ok_or(Fehler::NichtDa)?; let a = e.vorher.take().filter(|a| a.datei.starts_with(self.ablage())).ok_or(Fehler::NichtDa)?;
            let i = lesen::lesen(&a.datei)?; if i.sha256 != a.sha256 { return Err(Fehler::Pruefsumme) }
            e.abgelehnt = e.sha256.clone(); fs::rename(&a.datei, &e.datei)?; self.angaben(e, &i)?; (e.stand, e.neu, e.problem) = (a.stand, None, None); if e.version.is_empty() { e.version = a.version } Ok(e.clone())
        })
    }
    pub fn auto(&self, id: &str, an: bool) -> Result<(), Fehler> { self.aendern(|v| { if let Some(e) = v.iter_mut().find(|e| e.id == id) { if an && e.hat_ort() { e.nur_name = false } e.auto = an && e.darf_auto() } Ok(()) }) }
    /// Inhalt der eingerichteten Datei und der Name, unter dem sie geladen wurde
    fn inhalt(e: &Eintrag) -> Result<(Inhalt, String), Fehler> { let mut i = lesen::lesen(&e.datei)?; if !i.version.contains(|c: char| c.is_ascii_digit()) { i.version.clone_from(&e.version) } let n = if e.urdatei.is_empty() { e.datei.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { e.urdatei.clone() }; Ok((i, n)) }
    /// `auto`: Der Benutzer hat eben selbst danach gefragt. Was nur über den Namen gefunden wurde, bleibt trotzdem aus, bis er den Ort gesehen hat
    fn uebernehmen(&self, id: &str, b: Befund, auto: bool) -> Result<Eintrag, Fehler> { self.aendern(|v| { let e = v.iter_mut().find(|e| e.id == id).ok_or(Fehler::NichtDa)?; (e.quelle, e.herkunft, e.nummer, e.stand, e.auto, e.nur_name, e.problem, e.neu) = (b.quelle, b.herkunft, b.nummer, b.stand, auto && !b.nur_name, b.nur_name, None, None); Ok(e.clone()) }) }
    /// Vom Benutzer genannte Adresse: Projektseite, Seite des Herstellers oder Verweis auf die Datei. Liegt dort nur eine andere Fassung derselben App, gilt sie auch.
    /// Liegt dort gar keine (viele Projekte zeigen auf GitHub nur ihren Quelltext), sucht Sui-Software selbst weiter
    pub fn quelle_nennen(&self, n: &dyn Netz, id: &str, adresse: &str) -> Result<Eintrag, Fehler> {
        let e = self.eintrag(id).ok_or(Fehler::NichtDa)?; let (i, name) = Self::inhalt(&e)?; let v = finden::aus_eingabe(n, adresse, &i, &name)?;
        let mut b = quelle::beweisen(n, &v, &i, &name, &e.datei); if b.herkunft == Herkunft::Abweichend { return Err(Fehler::Veraendert) }
        if b.herkunft == Herkunft::Unbekannt { if b.offen { return Err(Fehler::Netz) } b = finden::suchen(n, &e.datei, &i, &name, Instant::now() + Duration::from_secs(60), true); if !matches!(b.herkunft, Herkunft::Bestaetigt | Herkunft::Genannt) { return Err(if b.offen { Fehler::Netz } else { Fehler::KeinAppImage }) } }
        self.uebernehmen(id, b, true)
    }
    /// Quelle suchen. Findet sich keine, steht das im Verzeichnis, und der Zeitgeber versucht es erst nach einer Woche wieder.
    /// `gefragt`: Der Benutzer hat darum gebeten. Ohne ihn sucht der Zeitgeber nur dort, wo die Datei selbst hinzeigt, und schaltet keine Updates ein
    pub fn quelle_suchen(&self, n: &dyn Netz, id: &str, gefragt: bool) -> Result<Eintrag, Fehler> {
        let e = self.eintrag(id).ok_or(Fehler::NichtDa)?; let (i, name) = Self::inhalt(&e)?; let b = finden::suchen(n, &e.datei, &i, &name, Instant::now() + Duration::from_secs(90), gefragt);
        if matches!(b.herkunft, Herkunft::Bestaetigt | Herkunft::Genannt) && b.quelle.is_some() { return self.uebernehmen(id, b, gefragt) } if b.offen { return Err(Fehler::Netz) }
        self.aendern(|v| { if let Some(e) = v.iter_mut().find(|e| e.id == id) { e.gesucht = jetzt() } Ok(()) })?; Err(Fehler::KeinAppImage)
    }
    /// Apps ohne Quelle, für die eine Suche wieder ansteht
    pub fn ohne_quelle(&self) -> Vec<Eintrag> { let j = jetzt(); self.lesen().into_iter().filter(|e| !e.hat_ort() && e.herkunft != Herkunft::Abweichend && j.saturating_sub(e.gesucht) > SUCHPAUSE).collect() }
}
impl Eintrag {
    /// Ein Original-Ort ist bekannt, vielleicht aber erst als Vorschlag
    pub fn hat_ort(&self) -> bool { self.quelle.is_some() && matches!(self.herkunft, Herkunft::Bestaetigt | Herkunft::Genannt) }
    /// Von selbst nur aus einer Quelle, die bewiesen ist oder in der Datei selbst steht, oder der der Benutzer zugestimmt hat
    pub fn darf_auto(&self) -> bool { self.hat_ort() && !self.nur_name }
}
fn gleiche_app(e: &Eintrag, i: &Inhalt) -> Result<(), Fehler> {
    if i.kennung != e.kennung && i.urname != e.urname { return Err(Fehler::AndereApp) }
    if vergleich(&i.version, &e.version) == Some(Ordering::Less) { return Err(Fehler::Aelter) } Ok(())
}
fn vergleich(a: &str, b: &str) -> Option<Ordering> { quelle::vergleichen(a, b) }
/// Gibt es am Original-Ort etwas Neueres als die eigene Fassung? Dazu die neuste Fassung, die es nicht als AppImage gibt
fn neuere(n: &dyn Netz, e: &Eintrag) -> Result<(Option<Neu>, String), Fehler> {
    let Some(q) = e.quelle.as_ref().filter(|_| e.herkunft != Herkunft::Abweichend && !e.nur_name) else { return Ok(Default::default()) };
    // Wer ein aufgegebenes Projekt übernimmt oder nachahmt, bekommt eine andere Nummer
    let nr = quelle::nummer(n, q)?; if e.nummer != 0 && nr != e.nummer { return Err(Fehler::AndererBesitzer) }
    let x = quelle::aktuelle(n, q)?; let ohne = if vergleich(&x.ohne, &e.version) == Some(Ordering::Greater) { x.ohne.clone() } else { String::new() }; Ok((angebot(e, q, x), ohne))
}
fn angebot(e: &Eintrag, q: &Quelle, x: Neu) -> Option<Neu> {
    if !x.sha256.is_empty() && (x.sha256 == e.sha256 || x.sha256 == e.abgelehnt) { return None }
    if !x.sha1.is_empty() { return (x.sha1 != quelle::sha1_von(&e.datei) && vergleich(&x.version, &e.version) != Some(Ordering::Less)).then_some(x) }
    // Feste Adressen und Seiten nennen zu jeder Nummer nur eine Datei. Ihr Datum wechselt auch, wenn ein Server sie bloss neu ablegt
    if let Quelle::Seite { .. } | Quelle::Datei { .. } = q { match vergleich(&x.version, &e.version) { Some(Ordering::Greater) => return Some(x), Some(_) => return None, None if x.groesse == e.groesse && (e.stand.is_empty() || x.stand == e.stand) => return None, None => {} } }
    let neu = match vergleich(&x.version, &e.version) { Some(Ordering::Greater) => true, Some(Ordering::Less) => false, // Gleiche oder keine Nummer: Dann zählt der Zeitpunkt der Veröffentlichung
        _ => !e.stand.is_empty() && x.stand > e.stand };
    neu.then_some(x)
}
fn gleich(a: &Path, b: &Path) -> bool { use std::os::unix::fs::MetadataExt; matches!((fs::metadata(a), fs::metadata(b)), (Ok(x), Ok(y)) if (x.dev(), x.ino()) == (y.dev(), y.ino())) }
/// Auf demselben Laufwerk umbenennen, sonst kopieren; das Original auf einem Stick bleibt dann dort
fn umziehen(von: &Path, nach: &Path) -> Result<(), Fehler> {
    if gleich(von, nach) { return Ok(()) } if fs::rename(von, nach).is_ok() { return Ok(()) }
    let t = nach.with_extension("teil"); let r = fs::copy(von, &t).and_then(|_| fs::File::open(&t)?.sync_all()).and_then(|()| fs::rename(&t, nach)); if r.is_err() { let _ = fs::remove_file(&t); } r?;
    // Gleiches Laufwerk, aber das Schutzprofil lässt eine Datei ohne die Endung .AppImage nicht verschieben: Das Original kommt in den Papierkorb, dort bleibt es auffindbar
    use std::os::unix::fs::MetadataExt; if let (Ok(a), Ok(b)) = (fs::metadata(von), fs::metadata(nach)) && a.dev() == b.dev() { let _ = std::process::Command::new("gio").args(["trash", "--"]).arg(von).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }
    Ok(())
}
/// `org.kde.krita` → `appimage-org.kde.krita`
fn kurzname(k: &str) -> String { let s: String = k.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c.to_ascii_lowercase() } else { '-' }).take(80).collect(); let s = s.trim_matches(['-', '.']); format!("appimage-{}", if s.is_empty() { "app" } else { s }) }
fn frei(n: &str, belegt: impl Fn(&str) -> bool) -> String { std::iter::once(n.to_string()).chain((2..).map(|i| format!("{n}-{i}"))).find(|x| !belegt(x)).unwrap_or_default() }
fn dateiname(n: &str) -> String { let s: String = n.chars().filter(|c| c.is_alphanumeric() || " -_.+".contains(*c)).take(60).collect(); let s = s.trim_matches(['.', ' ', '-']); if s.is_empty() { "App".into() } else { s.into() } }
/// Vorgeschlagene Gruppe aus der Startdatei
pub fn gruppe(starter: &str) -> &'static str { let w = lesen::wert(starter, "Categories"); let v: Vec<&str> = w.split(';').collect(); GRUPPEN.iter().copied().find(|g| v.contains(g) || *g == "AudioVideo" && v.iter().any(|x| matches!(*x, "Audio" | "Video"))).unwrap_or("Utility") }

/// Startdatei aus der des Herstellers: Übernommen wird nur, was ungefährlich ist. Der Befehl ist immer unsere Datei
pub fn starter(e: &Eintrag, orig: &str) -> String {
    let sauber = |w: &str| w.chars().filter(|c| !c.is_control()).take(2000).collect::<String>();
    let mut t = String::from("[Desktop Entry]\nType=Application\nVersion=1.0\n"); let (mut drin, mut name) = (false, false); let mut da: HashSet<String> = HashSet::new();
    for z in orig.lines() {
        if z.starts_with('[') { drin = z.trim() == "[Desktop Entry]"; continue } if !drin { continue }
        let Some((k, w)) = z.split_once('=') else { continue }; let k = k.trim(); let grund = k.split('[').next().unwrap_or("");
        if !k.bytes().all(|b| b.is_ascii_alphanumeric() || b"[]_@.-".contains(&b)) || !["Name", "GenericName", "Comment", "Keywords", "MimeType", "StartupNotify"].contains(&grund) || !da.insert(k.into()) { continue }
        name |= k == "Name"; t += &format!("{k}={}\n", sauber(w.trim()));
    }
    if !name { t += &format!("Name={}\n", sauber(&e.name)) }
    let pfad = e.datei.to_string_lossy().replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('`', "\\\\`").replace('$', "\\\\$").replace('%', "%%");
    t += &format!("Exec=\"{pfad}\"{}\nTryExec={}\n", angaben(&lesen::wert(orig, "Exec")), e.datei.display()); if let Some(b) = &e.bild { t += &format!("Icon={}\n", b.display()) } else { t += "Icon=application-vnd.appimage\n" }
    if lesen::wert(orig, "Terminal") == "true" { t += "Terminal=true\n" }
    // Nur die gewählte Gruppe: Feinere Angaben könnten das Programm anderswo einordnen
    t += &format!("Categories={};\n", e.bereich);
    let klasse = lesen::wert(orig, "StartupWMClass"); t + &format!("StartupWMClass={}\nX-SuisseTux-AppImage={}\n", sauber(if klasse.is_empty() { &e.kennung } else { &klasse }), e.id)
}
/// Nur Platzhalter für Dateien und einfache Schalter. `--no-sandbox` fällt weg: Hier dürfen Programme ihre eigene Abschottung nutzen
fn angaben(exec: &str) -> String {
    let mut s = String::new(); let mut feld = false;
    for w in exec.split_whitespace().skip(1).take(12) {
        // Was nach einer Shell aussieht, beendet die Angaben
        if w.contains([';', '|', '&', '`', '$', '<', '>']) { break }
        if ["%f", "%F", "%u", "%U"].contains(&w) { if !feld { feld = true; s += &format!(" {w}") } }
        else if w != "--no-sandbox" && w.starts_with('-') && w.len() <= 60 && w.trim_start_matches('-').starts_with(|c: char| c.is_ascii_alphanumeric()) && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_=.,".contains(&b)) { s += &format!(" {w}") }
    }
    s
}
fn schreibtisch(heim: &Path) -> Option<PathBuf> {
    let k = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| heim.join(".config"));
    let t = fs::read_to_string(k.join("user-dirs.dirs")).unwrap_or_default(); let w = t.lines().find_map(|z| z.trim().strip_prefix("XDG_DESKTOP_DIR=")).map(|w| w.trim_matches('"').to_string());
    let p = match w { Some(w) => match w.strip_prefix("$HOME") { Some(r) => heim.join(r.trim_start_matches('/')), None => w.into() }, None => heim.join("Desktop") }; (p.is_dir() && p != heim).then_some(p)
}
