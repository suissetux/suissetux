// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Vorlagen für „Neu“: vier eigene, dazu alles, was der Benutzer selbst in seinen Vorlagenordner legt
use crate::{art, bild, texte::{fehler, t}};
use kern::sprache::{Sprache, aktuell};
use std::path::{Path, PathBuf};
/// (Endung, Name im Menü je Sprache, Name der neuen Datei je Sprache); Reihenfolge im Menü. Sprachen: de, fr, it, en
#[rustfmt::skip]
const EIGENE: [(&str, [&str; 4], [&str; 4]); 4] = [
    ("txt", ["Neue TXT-Datei erstellen", "Créer un fichier TXT", "Crea un file TXT", "Create new TXT file"], ["Neue Textdatei", "Nouveau fichier texte", "Nuovo file di testo", "New text file"]),
    ("docx", ["Neues Dokument erstellen", "Créer un document", "Crea un documento", "Create new document"], ["Neues Dokument", "Nouveau document", "Nuovo documento", "New document"]),
    ("xlsx", ["Neue Tabelle erstellen", "Créer un tableau", "Crea una tabella", "Create new spreadsheet"], ["Neue Tabelle", "Nouveau tableau", "Nuova tabella", "New spreadsheet"]),
    ("pptx", ["Neue Präsentation erstellen", "Créer une présentation", "Crea una presentazione", "Create new presentation"], ["Neue Präsentation", "Nouvelle présentation", "Nuova presentazione", "New presentation"]),
];
const LEER: &str = "/opt/onlyoffice/desktopeditors/converter/empty";
fn nummer(s: Sprache) -> usize { match s { Sprache::De => 0, Sprache::Fr => 1, Sprache::It => 2, Sprache::En => 3 } }
/// Persönlicher Vorlagenordner. Der Heimordner selbst zählt nicht (so meldet xdg-user-dirs „keiner“).
pub fn ordner() -> Option<PathBuf> { ordner_aus(&std::fs::read_to_string(kern::konfig_ordner().join("user-dirs.dirs")).unwrap_or_default(), &kern::heim_ordner()) }
fn ordner_aus(liste: &str, heim: &Path) -> Option<PathBuf> {
    let w = liste.lines().rev().find_map(|z| z.trim().strip_prefix("XDG_TEMPLATES_DIR=")).map(|w| w.trim_matches('"').to_string()); let Some(w) = w else { return Some(heim.join("Templates")) };
    let p = match w.strip_prefix("$HOME") { Some(r) => heim.join(r.trim_start_matches('/')), None => PathBuf::from(w) }; (p.is_absolute() && p != heim && p.components().ne(heim.components())).then_some(p)
}
/// Läuft bei jeder Anmeldung: legt die vier Vorlagen einmalig an und zieht sie nach, wenn die Sprache wechselt.
/// Wer sie löscht, umbenennt oder ändert, behält das so. Der Merker nennt nur Endungen, der Ordner darf also umziehen.
pub fn einrichten() -> std::io::Result<()> {
    let merk = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| kern::heim_ordner().join(".local/state")).join("suissetux/vorlagen"); let Some(o) = ordner() else { return Ok(()) };
    let us = ["LC_ALL", "LC_PAPER", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|w| !w.is_empty()).is_some_and(|w| w.starts_with("en_US")); einrichten_in(&o, &merk, Path::new(LEER), aktuell(), us)
}
fn einrichten_in(o: &Path, merk: &Path, leer: &Path, s: Sprache, us: bool) -> std::io::Result<()> {
    let alt = std::fs::read_to_string(merk).unwrap_or_default(); let mut neu = alt.clone(); std::fs::create_dir_all(o)?;
    let l = leer.join(match s { Sprache::De => "de-DE", Sprache::Fr => "fr-FR", Sprache::It => "it-IT", Sprache::En if us => "en-US", Sprache::En => "en-GB" });
    for (e, n, _) in EIGENE {
        let ziel = o.join(format!("{}.{e}", n[nummer(s)])); let merken = |neu: &mut String| if !neu.lines().any(|z| z == e) { *neu += e; neu.push('\n') };
        // Schon einmal angelegt (oder der Merker fehlt, die Datei aber nicht): nur noch der Sprache folgen
        let andere = n.iter().map(|x| o.join(format!("{x}.{e}"))).find(|p| *p != ziel && p.is_file());
        if alt.lines().any(|z| z == e) || andere.is_some() { if let Err(f) = folgen(&ziel, andere.as_deref(), leer, &l, e) { eprintln!("{}: {f}", ziel.display()) } merken(&mut neu); continue }
        let daten = if e == "txt" { vec![] } else { match std::fs::read(l.join(format!("new.{e}"))) { Ok(d) => d, Err(_) => continue } };   // OnlyOffice kommt später: dann beim nächsten Anmelden
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&ziel) { Ok(mut f) => std::io::Write::write_all(&mut f, &daten).inspect_err(|_| { let _ = std::fs::remove_file(&ziel); })?, Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => {} Err(f) => return Err(f) }
        merken(&mut neu);
    }
    if neu != alt { if let Some(m) = merk.parent() { std::fs::create_dir_all(m)? } std::fs::write(merk, neu)? } Ok(())
}
/// Vorlage auf den Namen der jetzigen Sprache bringen. Ist sie noch eine unveränderte Leervorlage, auch den Inhalt (Sprache der Rechtschreibung, Papierformat).
fn folgen(ziel: &Path, andere: Option<&Path>, leer: &Path, l: &Path, e: &str) -> std::io::Result<()> {
    if let Some(a) = andere { if std::fs::symlink_metadata(ziel).is_ok() { return Ok(()) } umbenennen(a, ziel)? }
    // Verknüpfungen zeigen auf etwas Eigenes des Benutzers, leere Textdateien haben keine Sprache
    if e == "txt" || !std::fs::symlink_metadata(ziel).is_ok_and(|m| m.is_file()) { return Ok(()) } let Ok(soll) = std::fs::read(l.join(format!("new.{e}"))) else { return Ok(()) };
    let ist = std::fs::read(ziel)?; if ist == soll { return Ok(()) }
    let unveraendert = std::fs::read_dir(leer)?.flatten().map(|d| d.path().join(format!("new.{e}"))).any(|p| p.metadata().is_ok_and(|m| m.len() == ist.len() as u64) && std::fs::read(&p).is_ok_and(|d| d == ist));
    if unveraendert { bild::ersetzen(ziel, &soll) } else { Ok(()) }
}
use kern::umbenennen;
/// Anzeigename und Datei, eigene zuerst
pub fn liste() -> Vec<(String, PathBuf)> { ordner().map(|o| liste_in(&o)).unwrap_or_default() }
fn liste_in(o: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(usize, String, PathBuf)> = std::fs::read_dir(o).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && !art::name(p).starts_with('.') && !art::name(p).contains(['\n', '\t']) && art::endung(p) != "desktop")
        .map(|p| { let n = art::name(&p); let s = art::stamm(&n).0.to_string(); (EIGENE.iter().position(|x| x.1.contains(&s.as_str())).unwrap_or(9), s, p) }).collect();
    // Liegt eine eigene in zwei Sprachen da, kommt die der jetzigen Sprache zuerst
    let fremd = |x: &(usize, String, PathBuf)| EIGENE.get(x.0).is_some_and(|e| e.1[nummer(aktuell())] != x.1); v.sort_by_key(|x| (x.0, fremd(x), x.1.to_lowercase())); v.into_iter().map(|x| (x.1, x.2)).collect()
}
/// „Neues Dokument erstellen“ -> „Neues Dokument“; andere Namen bleiben
pub fn dateiname(anzeige: &str) -> &str { EIGENE.iter().find_map(|x| x.1.iter().position(|n| *n == anzeige).map(|i| x.2[i])).unwrap_or(anzeige) }
/// Legt „ordner“ oder eine Datei nach Vorlage (Pfad oder Anzeigename) an, immer unter einem freien Namen
pub fn neu(vorlage: &std::ffi::OsStr, ziel: &Path) -> Result<PathBuf, String> {
    let ziel = std::path::absolute(ziel).map_err(|e| fehler(&e))?; let f = |e: std::io::Error| fehler(&e); if !ziel.is_dir() || !art::schreibbar(&ziel) { return Err(t("In diesem Ordner dürfen Sie nichts ablegen.").into()) }
    if vorlage == "ordner" { loop { let p = art::frei(&ziel, t("Neuer Ordner"), ""); match std::fs::create_dir(&p) { Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue, r => return r.map(|_| p).map_err(f) } } }
    let q = PathBuf::from(vorlage); let q = if q.is_absolute() && q.is_file() { q } else { let n = vorlage.to_string_lossy(); liste().into_iter().find(|x| x.0 == n || art::endung(&x.1) == n).map(|x| x.1).ok_or_else(|| t("Das geht mit dieser Auswahl nicht.").to_string())? };
    let n = art::name(&q); let (s, e) = art::stamm(&n); let d = std::fs::read(&q).map_err(f)?;
    loop { let p = art::frei(&ziel, dateiname(s), e); match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) { Ok(mut a) => return std::io::Write::write_all(&mut a, &d).map(|_| p.clone()).map_err(|e| { let _ = std::fs::remove_file(&p); fehler(&e) }), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue, Err(e) => return Err(f(e)) } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ordner_finden() { let h = Path::new("/home/a"); assert_eq!(ordner_aus("XDG_TEMPLATES_DIR=\"$HOME/Vorlagen\"\n", h), Some("/home/a/Vorlagen".into())); assert_eq!(ordner_aus("XDG_TEMPLATES_DIR=\"$HOME/\"\n", h), None); assert_eq!(ordner_aus("", h), Some("/home/a/Templates".into())); assert_eq!(ordner_aus("XDG_TEMPLATES_DIR=\"/daten/v\"", h), Some("/daten/v".into())) }
    #[test] fn einmalig_und_geordnet() {
        let z = art::Zwischen::neu().unwrap(); let (o, m, l) = (z.0.join("Vorlagen"), z.0.join("st/v"), z.0.join("leer")); std::fs::create_dir_all(l.join("de-DE")).unwrap(); for e in ["docx", "xlsx"] { std::fs::write(l.join(format!("de-DE/new.{e}")), e).unwrap() }
        let tun = || einrichten_in(&o, &m, &l, Sprache::De, false).unwrap(); tun(); std::fs::write(o.join("Brief.odt"), "b").unwrap(); let n = |o: &Path| liste_in(o).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(n(&o), ["Neue TXT-Datei erstellen", "Neues Dokument erstellen", "Neue Tabelle erstellen", "Brief"]);
        // Gelöschtes kommt nicht wieder, Fehlendes wird nachgeholt
        std::fs::remove_file(o.join("Neue TXT-Datei erstellen.txt")).unwrap(); std::fs::write(l.join("de-DE/new.pptx"), "p").unwrap(); tun(); tun(); assert_eq!(n(&o), ["Neues Dokument erstellen", "Neue Tabelle erstellen", "Neue Präsentation erstellen", "Brief"]);
        let d = z.0.join("-Ziel ü"); std::fs::create_dir(&d).unwrap(); let q = o.join("Neues Dokument erstellen.docx"); assert_eq!(neu(q.as_os_str(), &d).unwrap(), d.join("Neues Dokument.docx")); assert_eq!(neu(q.as_os_str(), &d).unwrap(), d.join("Neues Dokument (2).docx"));
        assert_eq!(neu("ordner".as_ref(), &d).unwrap(), d.join("Neuer Ordner")); assert_eq!(neu("ordner".as_ref(), &d).unwrap(), d.join("Neuer Ordner (2)")); assert!(neu("ordner".as_ref(), &z.0.join("fehlt")).is_err());
    }
    /// Leervorlagen aller Sprachen in einem Probeordner; je Sprache ein anderer Inhalt
    fn probe() -> (art::Zwischen, PathBuf, PathBuf, PathBuf) {
        let z = art::Zwischen::neu().unwrap(); let (o, m, l) = (z.0.join("Vorlagen"), z.0.join("st/v"), z.0.join("leer")); for d in ["de-DE", "fr-FR", "it-IT", "en-GB", "en-US", "es-ES"] { std::fs::create_dir_all(l.join(d)).unwrap(); for e in ["docx", "xlsx", "pptx"] { std::fs::write(l.join(d).join(format!("new.{e}")), format!("{d} {e}")).unwrap() } } (z, o, m, l)
    }
    const REIHE: [(Sprache, &str); 5] = [(Sprache::De, "de-DE"), (Sprache::Fr, "fr-FR"), (Sprache::It, "it-IT"), (Sprache::En, "en-GB"), (Sprache::De, "de-DE")];
    fn alle(o: &Path) -> Vec<String> { let mut v: Vec<_> = std::fs::read_dir(o).unwrap().flatten().map(|e| art::name(&e.path())).collect(); v.sort(); v }
    fn soll(s: Sprache, mehr: &[&str]) -> Vec<String> { let mut v: Vec<_> = EIGENE.iter().map(|x| format!("{}.{}", x.1[nummer(s)], x.0)).chain(mehr.iter().map(|x| x.to_string())).collect(); v.sort(); v }
    #[test] fn sprache_im_kreis() {
        let (z, mut o, m, l) = probe(); std::fs::create_dir(&o).unwrap(); std::fs::write(o.join("Brief.docx"), "de-DE docx").unwrap();
        for (i, (s, d)) in REIHE.into_iter().enumerate() {
            // Auch der Ordner zieht jedes Mal um
            let neu = z.0.join(format!("Ordner {i}")); std::fs::rename(&o, &neu).unwrap(); o = neu; for _ in 0..2 { einrichten_in(&o, &m, &l, s, false).unwrap() }
            assert_eq!(alle(&o), soll(s, &["Brief.docx"])); for (e, n, _) in EIGENE { assert_eq!(std::fs::read_to_string(o.join(format!("{}.{e}", n[nummer(s)]))).unwrap(), if e == "txt" { String::new() } else { format!("{d} {e}") }) }
            assert_eq!(liste_in(&o).into_iter().map(|x| x.0).collect::<Vec<_>>(), EIGENE.iter().map(|x| x.1[nummer(s)]).chain(["Brief"]).collect::<Vec<_>>());
        }
        assert_eq!(std::fs::read_to_string(o.join("Brief.docx")).unwrap(), "de-DE docx"); assert_eq!(std::fs::read_to_string(&m).unwrap(), "txt\ndocx\nxlsx\npptx\n");
        // Gleiche Sprache, anderes Papierformat; Merker verloren
        for us in [true, false] { einrichten_in(&o, &m, &l, Sprache::En, us).unwrap(); assert_eq!(std::fs::read_to_string(o.join("Create new document.docx")).unwrap(), if us { "en-US docx" } else { "en-GB docx" }) }
        std::fs::remove_file(&m).unwrap(); einrichten_in(&o, &m, &l, Sprache::Fr, false).unwrap(); assert_eq!(alle(&o), soll(Sprache::Fr, &["Brief.docx"]));
    }
    #[test] fn sprache_eigenes_bleibt() {
        let (_z, o, m, l) = probe(); let p = |s: Sprache, i: usize| o.join(format!("{}.{}", EIGENE[i].1[nummer(s)], EIGENE[i].0)); einrichten_in(&o, &m, &l, Sprache::De, false).unwrap();
        // TXT und Dokument geändert, Tabelle gelöscht, Präsentation umbenannt
        std::fs::write(p(Sprache::De, 0), "Grüezi").unwrap(); std::fs::write(p(Sprache::De, 1), "Firma").unwrap(); std::fs::remove_file(p(Sprache::De, 2)).unwrap(); std::fs::rename(p(Sprache::De, 3), o.join("Vortrag.pptx")).unwrap();
        for (s, _) in REIHE.into_iter().skip(1) {
            einrichten_in(&o, &m, &l, s, false).unwrap(); assert_eq!(std::fs::read_to_string(p(s, 0)).unwrap(), "Grüezi"); assert_eq!(std::fs::read_to_string(p(s, 1)).unwrap(), "Firma"); assert_eq!(std::fs::read_to_string(o.join("Vortrag.pptx")).unwrap(), "de-DE pptx"); assert_eq!(alle(&o).len(), 3);
        }
    }
    #[test] fn sprache_ueberschreibt_nie() {
        let (z, o, m, l) = probe(); einrichten_in(&o, &m, &l, Sprache::De, false).unwrap(); let (a, b) = (o.join("Neues Dokument erstellen.docx"), o.join("Créer un document.docx")); std::fs::write(&b, "meins").unwrap();
        // Auch eine kaputte Verknüpfung oder ein Ordner unter dem Zielnamen zählt
        let k = o.join("Créer un tableau.xlsx"); std::os::unix::fs::symlink("/gibt/es/nicht", &k).unwrap(); std::fs::create_dir(o.join("Créer une présentation.pptx")).unwrap();
        einrichten_in(&o, &m, &l, Sprache::Fr, false).unwrap(); assert_eq!((std::fs::read_to_string(&a).unwrap(), std::fs::read_to_string(&b).unwrap()), ("de-DE docx".into(), "meins".into()));
        assert!(std::fs::symlink_metadata(&k).unwrap().is_symlink() && o.join("Neue Tabelle erstellen.xlsx").is_file() && o.join("Neue Präsentation erstellen.pptx").is_file() && o.join("Créer un fichier TXT.txt").is_file());
        assert_eq!(liste_in(&o)[1].0, EIGENE[1].1[nummer(aktuell())]);
        assert_eq!(umbenennen(&a, &b).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        // Eigene Verknüpfung statt Vorlage: Name folgt, das Ziel bleibt unberührt
        let f = z.0.join("firma.docx"); std::fs::write(&f, "de-DE docx").unwrap(); std::fs::remove_file(&a).unwrap(); std::fs::remove_file(&b).unwrap(); std::os::unix::fs::symlink(&f, &a).unwrap(); einrichten_in(&o, &m, &l, Sprache::It, false).unwrap();
        assert!(std::fs::symlink_metadata(o.join("Crea un documento.docx")).unwrap().is_symlink()); assert_eq!(std::fs::read_to_string(&f).unwrap(), "de-DE docx");
    }
}
