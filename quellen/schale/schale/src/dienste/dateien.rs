// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dateien auf dem Desktop: verschieben, kopieren, wegwerfen, umbenennen. Nie wird etwas überschrieben; was geht, lässt sich rückgängig machen.
use crate::daten::{Dateitun as D, Ereignis, Zurueck};
use kern::{orte, papierkorb, schreibtisch::{self, Art, Eintrag, freier_name}, t, tf, zuletzt::pfad_aus_adresse};
use std::{path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
type Ev = super::Ev;

fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned()) }
/// Verknüpfung in `ziel` anlegen. `Ok(None)`: Dieselbe App liegt schon da
fn verknuepfen(u: &str, ziel: &Path) -> Result<Option<PathBuf>, String> {
    // Ordner aus dem Netz bekommen einen Verweis auf ihre Adresse; ein gewöhnlicher Link ginge nur bis zum Abmelden
    let p = pfad_aus_adresse(u); let netz = match &p { Some(p) => schreibtisch::dauerhaft(p), None => Some(u.to_string()) };
    if let Some(a) = netz { let (n, text) = schreibtisch::netzverweis(&a).ok_or_else(|| a.clone())?; let d = freier_name(ziel, &format!("{n}.desktop")); return std::fs::write(&d, text).map(|_| Some(d)).map_err(|_| n) }
    let Some(p) = p else { return Err(u.into()) }; let n = ziel.join(name(&p)); if p.extension().is_some_and(|e| e == "desktop") && (n == p || std::fs::read_link(&n).is_ok_and(|z| z == p)) { return Ok(None) }
    let n = freier_name(ziel, &name(&p)); std::os::unix::fs::symlink(&p, &n).map(|_| Some(n)).map_err(|_| name(&p))
}
/// Neuer Inhalt in einem Zug: Bei einem Stromausfall steht die alte oder die neue Datei da, nie eine leere. Die Zwischendatei ist verborgen, damit auf dem Desktop nichts aufblitzt
fn ersetzen(p: &Path, inhalt: &str) -> std::io::Result<()> {
    use std::io::Write; let neu = p.with_file_name(format!(".{}.neu{}", name(p), std::process::id())); let recht = std::fs::metadata(p)?.permissions(); let mut f = std::fs::File::create(&neu)?;
    (|| { f.set_permissions(recht)?; f.write_all(inhalt.as_bytes())?; f.sync_all()?; std::fs::rename(&neu, p) })().inspect_err(|_| { let _ = std::fs::remove_file(&neu); })
}
/// Auch der Name in der Datei wird geändert, denn ihn zeigt der Desktop; Verknüpfungen auf das System bleiben, wie sie sind. Zurück kommt dann der frühere Inhalt
fn umbenennen(alt: &Path, neu: &Path) -> std::io::Result<Option<String>> {
    kern::umbenennen(alt, neu)?; let m = std::fs::symlink_metadata(neu)?; if !m.is_file() || m.len() > 262_144 || neu.extension().is_none_or(|e| e != "desktop") { return Ok(None) }
    if let (Ok(t), Some(s)) = (std::fs::read_to_string(neu), neu.file_stem()) { let n = schreibtisch::umbenannt(&t, &s.to_string_lossy()); if n != t { ersetzen(neu, &n)?; return Ok(Some(t)) } } Ok(None)
}
/// KDE übernimmt andere Datenträger, das Netz und grosse Mengen und zeigt dabei den Fortschritt
fn kio(a: &[&str]) -> bool { Command::new("kioclient").args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn verschieben(uris: &[String], ziel: &Path) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
    let (mut gut, mut schlecht) = (vec![], vec![]);
    for u in uris {
        let Some(p) = pfad_aus_adresse(u) else { if !kio(&["move", u, &orte::adresse(ziel)]) { schlecht.push(u.clone()) } continue };
        // Ein Ordner passt nicht in sich selbst; am selben Ort ist nichts zu tun
        if ziel.starts_with(&p) { schlecht.push(name(&p)); continue } if p.parent() == Some(ziel) { continue } let mut neu = freier_name(ziel, &name(&p));
        // Entsteht dort gerade etwas mit demselben Namen, zählt der nächste freie
        let mut r = kern::umbenennen(&p, &neu); for _ in 0..20 { if !r.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists) { break } neu = freier_name(ziel, &name(&p)); r = kern::umbenennen(&p, &neu) }
        if r.is_ok() || kio(&["move", u, &orte::adresse(&neu)]) && !p.exists() { gut.push((p, neu)) } else { schlecht.push(name(&p)) }
    } (gut, schlecht)
}
fn kopieren(uris: &[String], ziel: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let (mut gut, mut schlecht) = (vec![], vec![]);
    for u in uris { let n = pfad_aus_adresse(u).map(|p| name(&p)).or_else(|| u.trim_end_matches('/').rsplit('/').next().map(|n| pfad_aus_adresse(&format!("file:///{n}")).map(|p| name(&p)).unwrap_or_else(|| n.into()))).unwrap_or_default(); if pfad_aus_adresse(u).is_some_and(|p| ziel.starts_with(&p)) { schlecht.push(n); continue } let neu = freier_name(ziel, &n); if kio(&["copy", u, &orte::adresse(&neu)]) && std::fs::symlink_metadata(&neu).is_ok() { gut.push(neu) } else { schlecht.push(n) } } (gut, schlecht)
}
fn wegwerfen(v: &[PathBuf]) -> (Vec<String>, Vec<String>) { let (mut gut, mut schlecht) = (vec![], vec![]); for p in v { match papierkorb::hinein(p) { Ok(n) => gut.push(n), Err(_) => if !kio(&["move", &orte::adresse(p), "trash:/"]) { schlecht.push(name(p)) } } } (gut, schlecht) }
/// Steht für KDE das Falsche da? Kommt oder geht ein Laufwerk mit gelöschten Dateien, führt es das nicht selbst nach.
fn korb_veraltet(trashrc: &str, voll: bool) -> bool { (kern::ini::lesen(trashrc, "Status", "Empty") == Some("false")) != voll }
/// Gibt zurück, ob etwas darin liegt. Dolphin erfährt so, dass sich im Papierkorb etwas geändert hat. Der eigene Dienst von KDE (`ktrash6`) sähe dafür auf jedem Laufwerk nach, auch auf einem Handy, das nicht mehr antwortet.
pub fn korb_melden() -> bool {
    let voll = papierkorb::voll();
    let p = kern::konfig_ordner().join("trashrc"); let alt = std::fs::read_to_string(&p).unwrap_or_default(); let neu = kern::ini::setzen(&alt, "Status", "Empty", if voll { "false" } else { "true" }); if neu != alt && let Err(e) = kern::sicher_schreiben(&p, &neu) { eprintln!("{}: {e}", p.display()) }
    let _ = Command::new("busctl").args(["--user", "--timeout=3", "emit", "/", "org.kde.KDirNotify", "FilesAdded", "s", "trash:/"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); voll
}
fn aktion(a: &[&std::ffi::OsStr]) -> Option<String> { let o = Command::new("suissetux-aktion").args(a).stdin(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string()).filter(|s| !s.is_empty()) }
fn rueck(z: Zurueck) -> Vec<String> {
    match z {
        Zurueck::Korb(v) => v.into_iter().filter(|n| papierkorb::zurueck(n).is_err()).collect(),
        Zurueck::Verschoben(v) => v.into_iter().rev().filter(|(von, nach)| std::fs::symlink_metadata(von).is_ok() || kern::umbenennen(nach, von).is_err() && !(kio(&["move", &orte::adresse(nach), &orte::adresse(von)]) && von.exists())).map(|(_, n)| name(&n)).collect(),
        Zurueck::Umbenannt(von, nach, inhalt) => if kern::umbenennen(&nach, &von).is_err() || inhalt.is_some_and(|t| ersetzen(&von, &t).is_err()) { vec![name(&nach)] } else { vec![] },
        Zurueck::Neu(v) => wegwerfen(&v).1,
    }
}
pub fn tun(d: D, ev: &Ev) {
    let (zurueck, schlecht): (Option<Zurueck>, Vec<String>) = match d {
        D::Wegwerfen(v) => { let (g, s) = wegwerfen(&v); korb_melden(); ((!g.is_empty()).then_some(Zurueck::Korb(g)), s) }
        D::Verschieben(u, z) => { let (g, s) = verschieben(&u, &z); ((!g.is_empty()).then_some(Zurueck::Verschoben(g)), s) }
        D::Kopieren(u, z) => { let (g, s) = kopieren(&u, &z); ((!g.is_empty()).then_some(Zurueck::Neu(g)), s) }
        D::Verknuepfen(u, z) => { let (mut g, mut s) = (vec![], vec![]); for u in &u { match verknuepfen(u, &z) { Ok(Some(n)) => g.push(n), Ok(None) => {} Err(n) => s.push(n) } } ((!g.is_empty()).then_some(Zurueck::Neu(g)), s) }
        D::Umbenennen(p, n) => { let neu = p.with_file_name(&n); if std::fs::symlink_metadata(&neu).is_ok() { let _ = ev.send(Ereignis::Fehler(tf("„{}“ gibt es hier schon.", &n))); return } match umbenennen(&p, &neu) { Ok(t) => (Some(Zurueck::Umbenannt(p, neu, t)), vec![]), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => { let _ = ev.send(Ereignis::Fehler(tf("„{}“ gibt es hier schon.", &n))); return } Err(_) => (None, vec![name(&p)]) } }
        D::Neu(v, z) => match aktion(&["neu".as_ref(), v.as_ref(), z.as_os_str()]) { Some(p) => { let p = PathBuf::from(p); let _ = ev.send(Ereignis::NeuDa(p.clone())); (Some(Zurueck::Neu(vec![p])), vec![]) } None => return },
        D::VerknuepfungWaehlen(z) => { let o = Command::new("kdialog").args(["--icon", "system-file-manager", "--title", t("Verknüpfung"), "--getopenfilename"]).arg(kern::heim_ordner()).output(); let Some(p) = o.ok().filter(|o| o.status.success()).map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string())).filter(|p| p.is_absolute()) else { return }; return tun(D::Verknuepfen(vec![orte::adresse(&p)], z), ev) }
        D::Rueck(z) => { let s = rueck(z); korb_melden(); (None, s) } D::KorbZurueck => { let (_, s) = papierkorb::alles_zurueck(); korb_melden(); (None, vec![t("Papierkorb").to_string(); s.min(1)]) }
        // Sofort als leer melden, dann löschen. Blieb etwas zurück oder ging es nur direkt, stimmt die erste Meldung nicht mehr
        D::KorbLeeren => { let v = papierkorb::leeren(); let voll = korb_melden(); let n = v.iter().map(|o| papierkorb::beseitigen(o)).sum::<usize>(); if voll || n > 0 { korb_melden(); } (None, vec![t("Papierkorb").to_string(); n.min(1)]) }
        D::Seitenleiste(p) => (None, if orte::merken(&p).is_ok() { vec![] } else { vec![name(&p)] }),
    };
    if let Some(z) = zurueck { let _ = ev.send(Ereignis::Machbar(z)); } if let Some(n) = schlecht.first() { let _ = ev.send(Ereignis::Fehler(if schlecht.len() == 1 { tf("Mit „{}“ hat das nicht geklappt.", n) } else { tf("Mit {} Dateien hat das nicht geklappt.", &schlecht.len().to_string()) })); }
}
/// Bild für eine Datei: eigenes Bild, wenn es eines gibt, sonst das der Dateiart
fn bild(e: &Eintrag) -> String { let n = crate::zustand::dateisymbol(&e.pfad); if matches!(n, ":photos" | ":files" | ":cal" | ":mail") { return n.into() } let a = kern::arten::art(&e.pfad); if a == "application/octet-stream" { "unknown".into() } else { kern::arten::symbolname(&a) } }
pub fn lesen() -> Vec<Eintrag> {
    let fest = |id: String, name: String, pfad: PathBuf, symbol: &str, art| Eintrag { id, name, pfad, symbol: symbol.into(), art, groesse: 0, zeit: 0, verknuepft: false };
    let mut v = schreibtisch::ordner().map(|o| schreibtisch::lesen(&o)).unwrap_or_default(); for e in &mut v { if e.symbol.is_empty() { e.symbol = bild(e) } }
    v.push(fest(":arbeitsplatz".into(), t("Arbeitsplatz").into(), PathBuf::from("arbeitsplatz:/"), "computer", Art::Rechner)); v.push(fest(":heim".into(), t("Persönlicher Ordner").into(), kern::heim_ordner(), "user-home", Art::Heim));
    v.push(fest(":papierkorb".into(), t("Papierkorb").into(), PathBuf::from("trash:/"), "user-trash", Art::Papierkorb)); for l in orte::laufwerke() { if let Some(p) = pfad_aus_adresse(&l.adresse).filter(|p| !p.starts_with("/mnt")) { v.push(fest(format!(":{}", p.display()), l.name, p, &l.symbol, Art::Laufwerk)) } } v
}
/// Meldet Änderungen im Ordner des Desktops, im Papierkorb und bei Laufwerken. Auch ohne Ordner läuft alles weiter.
pub fn beobachten(ev: Ev, anstoss: std::sync::mpsc::Receiver<()>, tx: std::sync::mpsc::Sender<()>) {
    use notify::{RecursiveMode, Watcher}; let tx2 = tx.clone(); let t2 = tx.clone(); let mut w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access()) { let _ = t2.send(()); }).ok();
    // Der Kern meldet jede Änderung der Einhängepunkte
    std::thread::spawn(move || { use rustix::event::{PollFd, PollFlags, poll}; let Ok(f) = std::fs::File::open("/proc/self/mounts") else { return }; loop { let mut p = [PollFd::new(&f, PollFlags::PRI | PollFlags::ERR)]; if poll(&mut p, None).is_err() || tx.send(()).is_err() { return } std::thread::sleep(Duration::from_millis(300)) } });
    // Farbe oder Symbol eines Ordners steht in seiner `.directory`; alles andere darin (etwa ein laufender Download) geht den Desktop nichts an.
    // Ebenso, wo ein Papierkorb erst entsteht: Dort zählt nur er
    let t3 = tx2; let mut w2 = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access() && e.paths.iter().any(|p| p.file_name().is_some_and(|n| n == ".directory" || papierkorb::heisst_so(n)))) { let _ = t3.send(()); }).ok(); let mut ordner: Vec<PathBuf> = vec![];
    let mut dabei: Vec<(PathBuf, (u64, u64))> = vec![]; let mut alt: Option<(Vec<Eintrag>, bool)> = None; let vorlagen = || aktion(&["vorlagen".as_ref()]).map(|t| t.lines().filter_map(|z| z.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string()))).collect::<Vec<_>>()).unwrap_or_default(); let mut vor: Option<Vec<(String, String)>> = None;
    // Was beim Leeren nicht mehr fertig wurde
    std::thread::spawn(|| for o in papierkorb::reste() { papierkorb::beseitigen(&o); });
    loop {
// Beim Leeren entsteht der Ordner neu, ein Stick kommt und geht: Überwacht wird darum immer genau der Ordner, der jetzt dort steht
        if let Some(w) = &mut w {
            use std::os::unix::fs::MetadataExt; let mut soll: Vec<(PathBuf, (u64, u64))> = vec![]; for o in [schreibtisch::ordner(), vorlagenordner()].into_iter().flatten().chain(papierkorb::alle().into_iter().flat_map(|o| [o.join("files"), o])) { if let Ok(m) = std::fs::metadata(&o) && m.is_dir() && !soll.iter().any(|s| s.0 == o) { soll.push((o, (m.dev(), m.ino()))) } }
            dabei.retain(|d| { let bleibt = soll.contains(d); if !bleibt { let _ = w.unwatch(&d.0); } bleibt }); for s in soll { if !dabei.contains(&s) && w.watch(&s.0, RecursiveMode::NonRecursive).is_ok() { dabei.push(s) } }
        }
        // Zuerst überwachen, dann nachsehen: So geht dazwischen nichts verloren
        if let Some(w) = &mut w2 { for o in papierkorb::geburtsorte() { if !ordner.contains(&o) && w.watch(&o, RecursiveMode::NonRecursive).is_ok() { ordner.push(o) } } }
        let neu = (lesen(), papierkorb::voll());
        if let Some(w) = &mut w2 { let jetzt: Vec<PathBuf> = neu.0.iter().filter(|e| e.art == Art::Ordner).take(200).map(|e| e.pfad.clone()).chain(papierkorb::geburtsorte().into_iter().filter(|o| ordner.contains(o))).collect(); for o in ordner.iter().filter(|o| !jetzt.contains(o)) { let _ = w.unwatch(o); } for o in jetzt.iter().filter(|o| !ordner.contains(o)) { let _ = w.watch(o, RecursiveMode::NonRecursive); } ordner = jetzt }
        let voll = neu.1; let gewechselt = alt.as_ref().is_none_or(|a| a.1 != voll); if alt.as_ref() != Some(&neu) { alt = Some(neu.clone()); if ev.send(Ereignis::Tisch(neu.0, neu.1)).is_err() { return } }
        if gewechselt && korb_veraltet(&std::fs::read_to_string(kern::konfig_ordner().join("trashrc")).unwrap_or_default(), voll) { korb_melden(); }
        let n = vorlagen(); if vor.as_ref() != Some(&n) { vor = Some(n.clone()); let _ = ev.send(Ereignis::Vorlagen(n)); }
        if anstoss.recv().is_err() { return }
        // Was dicht hintereinander kommt, wird zusammengefasst. Bei langen Vorgängen stimmt das Bild trotzdem spätestens nach 0,3 Sekunden.
        let bis = std::time::Instant::now() + Duration::from_millis(300); while std::time::Instant::now() < bis && anstoss.recv_timeout(Duration::from_millis(60)).is_ok() {}
    }
}
pub fn vorlagenordner() -> Option<PathBuf> { orte::benutzerordner("TEMPLATES") }
/// Von diesen Dateien zeigt der Desktop den Inhalt statt eines Symbols
pub fn mit_vorschau(e: &Eintrag) -> bool { e.art == Art::Datei && match crate::zustand::dateisymbol(&e.pfad) { ":photos" => e.endung() != "svg", ":pdf" => true, _ => false } }
/// Kleine Vorschau eines Bildes oder der ersten Seite eines PDFs; sehr grosse Dateien bleiben beim Symbol
pub fn vorschau(p: &Path, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    if std::fs::metadata(p).ok()?.len() > 60_000_000 { return None } if crate::zustand::dateisymbol(p) != ":pdf" { return malen::vorschau(p, px) }
    // Ein PDF kann von überall stammen: eigener Prozess mit knappem Speicher und wenig Zeit, Ausgabe in eine eigene Datei
    let o = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("suissetux"); std::fs::create_dir_all(&o).ok()?; static NR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let ziel = o.join(format!("vorschau-{}-{}", std::process::id(), NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed))); let bild = ziel.with_extension("png");
    let gut = Command::new("prlimit").args(["--cpu=8", "--as=1500000000", "--fsize=20000000", "pdftoppm", "-png", "-singlefile", "-f", "1", "-l", "1", "-scale-to"]).arg(px.to_string()).arg(p).arg(&ziel).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let b = gut.then(|| malen::vorschau(&bild, px)).flatten(); let _ = std::fs::remove_file(&bild); b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn korb_bei_kde() { for (t, voll, w) in [("", false, false), ("", true, true), ("[Status]\nEmpty=false\n", false, true), ("[Status]\nEmpty=false\n", true, false), ("[Status]\nEmpty=true\n", true, true), ("[Status]\nEmpty=true\n", false, false)] { assert_eq!(korb_veraltet(t, voll), w, "{t} {voll}") } }
    #[test] fn verknuepfungen() {
        let o = std::env::temp_dir().join(format!("sx-ver-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let (a, t) = (o.join("apps"), o.join("tisch")); for d in [&a, &t, &o.join("Daten")] { std::fs::create_dir_all(d).unwrap() } std::fs::write(a.join("org.x.desktop"), "[Desktop Entry]\nType=Application\nName=X\nExec=x\n").unwrap();
        // Eine App liegt nur einmal da, ein Ordner darf mehrmals
        let app = orte::adresse(&a.join("org.x.desktop")); assert_eq!(verknuepfen(&app, &t).unwrap().unwrap(), t.join("org.x.desktop")); assert_eq!(verknuepfen(&app, &t), Ok(None)); let d = orte::adresse(&o.join("Daten")); verknuepfen(&d, &t).unwrap(); assert_eq!(verknuepfen(&d, &t).unwrap().unwrap(), t.join("Daten (2)"));
        let n = verknuepfen("smb://nas/Daten", &t).unwrap().unwrap(); assert_eq!(n, t.join("Daten.desktop")); assert!(verknuepfen("trash:/", &t).is_err());
        let v = schreibtisch::lesen(&t); let e = v.iter().find(|e| e.pfad == n).unwrap(); assert_eq!((e.name.as_str(), e.symbol.as_str(), e.art, e.verknuepft), ("Daten", "folder-remote", Art::App, true));
        // Umbenannt heisst sie auch auf dem Desktop anders; bei der App ändert sich nur die Verknüpfung
        let vorher = std::fs::read_to_string(&n).unwrap(); { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o700)).unwrap(); let b = t.join("Büro.desktop"); let alt = umbenennen(&n, &b).unwrap(); assert_eq!(alt.as_deref(), Some(vorher.as_str())); assert_eq!(std::fs::metadata(&b).unwrap().permissions().mode() & 0o777, 0o700, "ausführbar bleibt ausführbar");
            // Rückgängig: auch der Name darin ist wieder der alte. Besetzte Namen werden nie überschrieben
            assert!(rueck(Zurueck::Umbenannt(n.clone(), b.clone(), alt)).is_empty()); assert_eq!(std::fs::read_to_string(&n).unwrap(), vorher); std::fs::write(&b, "besetzt").unwrap(); assert_eq!(umbenennen(&n, &b).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists); assert_eq!(std::fs::read_to_string(&b).unwrap(), "besetzt"); std::fs::remove_file(&b).unwrap(); }
        umbenennen(&n, &t.join("Büro.desktop")).unwrap(); umbenennen(&t.join("org.x.desktop"), &t.join("Mein X.desktop")).unwrap(); let mut v: Vec<_> = schreibtisch::lesen(&t).into_iter().filter(|e| e.art == Art::App).map(|e| e.name).collect(); v.sort(); assert_eq!(v, ["Büro", "Mein X"]); assert!(std::fs::read_to_string(a.join("org.x.desktop")).unwrap().contains("Name=X\n")); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn verschieben_und_zurueck() {
        let o = std::env::temp_dir().join(format!("sx-dat-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let (a, b) = (o.join("a"), o.join("b")); for d in [&a, &b] { std::fs::create_dir_all(d).unwrap() } std::fs::write(a.join("x y.txt"), "1").unwrap(); std::fs::write(b.join("x y.txt"), "2").unwrap();
        let (g, s) = verschieben(&[orte::adresse(&a.join("x y.txt")), orte::adresse(&b)], &b); assert_eq!(g, [(a.join("x y.txt"), b.join("x y (2).txt"))]); assert_eq!(s, ["b"]); assert_eq!(std::fs::read_to_string(b.join("x y.txt")).unwrap(), "2");
        assert!(rueck(Zurueck::Verschoben(g.clone())).is_empty()); assert_eq!(std::fs::read_to_string(a.join("x y.txt")).unwrap(), "1"); assert_eq!(rueck(Zurueck::Verschoben(g)).len(), 1); std::fs::remove_dir_all(&o).unwrap();
    }
}
