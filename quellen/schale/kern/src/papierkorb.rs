// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Papierkorb nach der freedesktop-Vorgabe, dazu Wiederherstellen. Andere Datenträger übernimmt KDE (`kioclient`).
//! Ein Datenträger kann von irgendwoher kommen: Auf ihm gilt nur ein echter Ordner, der dem Benutzer gehört, und beim Löschen wird nie einem Verweis gefolgt.
use std::{fs::File, io, os::{fd::AsRawFd, unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt}}, path::{Path, PathBuf}};
pub fn ordner() -> PathBuf { crate::daten_ordner().join("Trash") }
/// Alle Papierkörbe: der eigene und die auf anderen eingehängten Datenträgern. Gefragt werden nur richtige Laufwerke, nie das Netz oder ein Handy:
/// Antwortet dort niemand mehr, stünde sonst alles still.
pub fn alle() -> Vec<PathBuf> { let mut v = vec![ordner()]; v.extend(andere(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default(), ich())); v }
/// Eigene Benutzernummer: Ihr gehört der eigene Prozess
fn ich() -> u32 { std::fs::metadata("/proc/self").map_or(u32::MAX, |m| m.uid()) }
/// Ein richtiger Ordner (kein Verweis), der diesem Benutzer gehört
fn eigener(p: &Path, uid: u32) -> bool { std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && m.uid() == uid) }
/// Gemeinsamer Ordner `.Trash`: Nach der Vorgabe zählt er nur, wenn er kein Verweis ist und das Sticky-Bit trägt
fn gemeinsam(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && m.mode() & 0o1000 != 0) }
/// Öffnet einen Ordner fest: Was danach unter diesem Namen steht, spielt keine Rolle mehr. Ein Verweis lässt sich so nicht öffnen.
fn fest(p: &Path) -> io::Result<(File, PathBuf)> { const NUR_ORDNER: i32 = 0o200000; const KEIN_VERWEIS: i32 = 0o400000; let f = std::fs::OpenOptions::new().read(true).custom_flags(NUR_ORDNER | KEIN_VERWEIS).open(p)?; let q = PathBuf::from(format!("/proc/self/fd/{}", f.as_raw_fd())); Ok((f, q)) }
/// Einhängepunkte der richtigen Laufwerke
fn laufwerke(mounts: &str) -> Vec<PathBuf> {
    mounts.lines().filter_map(|z| {
        let mut w = z.split(' '); let (g, p, art) = (w.next()?, w.next()?, w.next()?); if !g.starts_with("/dev/") || g.starts_with("/dev/loop") || art.starts_with("fuse") && art != "fuseblk" || p == "/boot" || p.starts_with("/boot/") { return None }
        Some(PathBuf::from(p.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\")))
    }).collect()
}
/// Hier entsteht ein Papierkorb beim ersten Löschen: im Datenordner und zuoberst auf jedem Laufwerk. Vorher gibt es ihn nicht, auch nicht auf einem frischen Konto.
pub fn geburtsorte() -> Vec<PathBuf> { let mut v = vec![crate::daten_ordner()]; for p in laufwerke(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default()) { if !v.contains(&p) { v.push(p) } } v }
/// Heisst so ein Papierkorb?
pub fn heisst_so(name: &std::ffi::OsStr) -> bool { name == "Trash" || name.as_encoded_bytes().starts_with(b".Trash") }
fn andere(mounts: &str, uid: u32) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![]; for p in laufwerke(mounts) {
        let g = p.join(".Trash"); for (k, gilt) in [(p.join(format!(".Trash-{uid}")), true), (g.join(uid.to_string()), gemeinsam(&g))] { if gilt && !v.contains(&k) && eigener(&k, uid) && eigener(&k.join("files"), uid) { v.push(k) } }
    } v
}
pub fn voll() -> bool { alle().iter().any(|o| voll_in(o)) }
fn voll_in(o: &Path) -> bool { std::fs::read_dir(o.join("files")).is_ok_and(|mut d| d.next().is_some()) }
/// Legt eine Datei hinein; gibt den Namen im Papierkorb zurück. Liegt sie auf einem anderen Datenträger, kommt ein Fehler und nichts ist geschehen.
pub fn hinein(p: &Path) -> io::Result<String> { hinein_in(&ordner(), p) }
fn hinein_in(o: &Path, p: &Path) -> io::Result<String> {
    use std::io::Write; let p = std::path::absolute(p)?; std::fs::symlink_metadata(&p)?; let name = p.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
    anlegen(o)?;
    for n in 1..10_000 {
        let frei = if n == 1 { name.clone() } else { match name.rfind('.').filter(|i| *i > 0) { Some(i) => format!("{} {n}{}", &name[..i], &name[i..]), None => format!("{name} {n}") } };
        // Die Beschreibung zuerst und nur, wenn es sie noch nicht gibt: So kommen sich zwei Programme nie in die Quere
        let info = o.join("info").join(format!("{frei}.trashinfo")); let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&info) { Ok(f) => f, Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue, Err(e) => return Err(e) };
        let ziel = o.join("files").join(&frei); if std::fs::symlink_metadata(&ziel).is_ok() { let _ = std::fs::remove_file(&info); continue }
        let r = write!(f, "[Trash Info]\nPath={}\nDeletionDate={}\n", crate::orte::adresse(&p).trim_start_matches("file://"), chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")).and_then(|_| crate::umbenennen(&p, &ziel));
        return match r { Ok(()) => Ok(frei), Err(e) if e.kind() == io::ErrorKind::AlreadyExists => { let _ = std::fs::remove_file(&info); continue } Err(e) => { let _ = std::fs::remove_file(&info); Err(e) } }
    } Err(io::ErrorKind::AlreadyExists.into())
}
/// Holt einen Eintrag an seinen alten Ort zurück; ist der Name dort besetzt, unter einem freien
pub fn zurueck(name: &str) -> io::Result<PathBuf> { zurueck_in(&ordner(), name) }
fn zurueck_in(o: &Path, name: &str) -> io::Result<PathBuf> {
    let info = o.join("info").join(format!("{name}.trashinfo")); let t = std::fs::read_to_string(&info)?; let p = t.lines().find_map(|z| z.strip_prefix("Path=")).and_then(|p| crate::zuletzt::pfad_aus_adresse(&format!("file://{p}"))).ok_or(io::ErrorKind::InvalidData)?;
    let (Some(eltern), Some(n)) = (p.parent(), p.file_name()) else { return Err(io::ErrorKind::InvalidData.into()) }; std::fs::create_dir_all(eltern)?; let von = o.join("files").join(name);
    // Kommt jemand mit demselben Namen zuvor, wird nichts überschrieben, sondern der nächste freie genommen
    for _ in 0..20 { let ziel = crate::schreibtisch::freier_name(eltern, &n.to_string_lossy()); match crate::umbenennen(&von, &ziel) { Ok(()) => { let _ = std::fs::remove_file(&info); return Ok(ziel) } Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) } } Err(io::ErrorKind::AlreadyExists.into())
}
/// Alles wiederherstellen; gibt zurück, wie viele geklappt haben und wie viele nicht
pub fn alles_zurueck() -> (usize, usize) { alles_zurueck_in(&ordner()) }
fn alles_zurueck_in(o: &Path) -> (usize, usize) {
    let v: Vec<String> = std::fs::read_dir(o.join("files")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); let gut = v.iter().filter(|n| zurueck_in(o, n).is_ok()).count(); (gut, v.len() - gut)
}
fn anlegen(o: &Path) -> io::Result<()> { ["files", "info"].iter().try_for_each(|u| std::fs::DirBuilder::new().recursive(true).mode(0o700).create(o.join(u))) }
const WEG: &str = "leeren-";
/// Leeren: Zuerst wird alles auf einmal beiseitegelegt, der Papierkorb ist damit sofort leer. Gelöscht wird danach mit `beseitigen`.
/// Zurück kommen die beiseitegelegten Ordner. Geht das nicht, etwa weil kein Block mehr frei ist, ist es der Papierkorb selbst.
pub fn leeren() -> Vec<PathBuf> { alle().iter().filter_map(|o| beiseite(o)).collect() }
fn beiseite(o: &Path) -> Option<PathBuf> {
    if !voll_in(o) && std::fs::read_dir(o.join("info")).map_or(true, |mut d| d.next().is_none()) { return None }
    // Hat der Benutzer `files` selbst anderswohin verlegt, wird nichts verschoben; `beseitigen` meldet das
    if std::fs::symlink_metadata(o.join("files")).is_ok_and(|m| m.is_symlink()) { return Some(o.into()) }
    let mut ziel = None; for n in 0..1000 { let z = o.join(format!("{WEG}{}-{n}", std::process::id())); match std::fs::DirBuilder::new().mode(0o700).create(&z) { Ok(()) => { ziel = Some(z); break } Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {} Err(_) => break } }
    let Some(ziel) = ziel else { return Some(o.into()) }; if std::fs::rename(o.join("files"), ziel.join("files")).is_err() { let _ = std::fs::remove_dir(&ziel); return Some(o.into()) }
    let _ = std::fs::rename(o.join("info"), ziel.join("info")); let _ = std::fs::remove_file(o.join("directorysizes")); let _ = anlegen(o); Some(ziel)
}
/// Was beim letzten Mal nicht fertig wurde, etwa weil der PC ausging
pub fn reste() -> Vec<PathBuf> { alle().iter().flat_map(|o| reste_in(o)).collect() }
fn reste_in(o: &Path) -> Vec<PathBuf> { std::fs::read_dir(o).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(WEG) && e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect() }
/// Löscht endgültig, was `leeren` geliefert hat. Was sich nicht löschen lässt, bleibt im Papierkorb oder kommt dorthin zurück; gibt zurück, wie viele das sind.
pub fn beseitigen(o: &Path) -> usize {
    let Some(korb) = o.parent() else { return 0 }; let beiseite = o.file_name().is_some_and(|n| n.to_string_lossy().starts_with(WEG)); let mut schlecht = 0;
    // Ab hier zählen nur noch die geöffneten Ordner. `files` und `info` als Verweis nach draussen lassen sich nicht öffnen, und gelöscht wird dann nichts.
    let Ok((_o, innen)) = fest(o) else { return usize::from(voll_in(o)) }; let Ok((_f, dateien)) = fest(&innen.join("files")) else { return usize::from(!beiseite && voll_in(o)) }; let info = fest(&innen.join("info")).ok();
    for e in std::fs::read_dir(&dateien).into_iter().flatten().flatten() {
        let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned()); let i = info.as_ref().map(|i| i.1.join(format!("{n}.trashinfo"))); if entfernen(&p).is_ok() { if let Some(i) = &i { let _ = std::fs::remove_file(i); } continue } schlecht += 1; if !beiseite { continue }
        let frei = crate::schreibtisch::freier_name(&korb.join("files"), &n); if crate::umbenennen(&p, &frei).is_ok() && let Some(i) = &i { let m = frei.file_name().map(|m| m.to_string_lossy().into_owned()).unwrap_or(n); let _ = std::fs::rename(i, korb.join("info").join(format!("{m}.trashinfo"))); }
    }
    if beiseite { let _ = std::fs::remove_dir_all(innen.join("info")); let _ = std::fs::remove_dir(innen.join("files")); let _ = std::fs::remove_dir(o); let _ = anlegen(korb); }
    else if schlecht == 0 { for e in info.iter().flat_map(|i| std::fs::read_dir(&i.1)).flatten().flatten() { let _ = std::fs::remove_file(e.path()); } let _ = std::fs::remove_file(innen.join("directorysizes")); }
    schlecht
}
fn entfernen(p: &Path) -> io::Result<()> {
    let m = std::fs::symlink_metadata(p)?; if !m.is_dir() { return std::fs::remove_file(p) } match std::fs::remove_dir_all(p) { Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {} r => return r }
    // Schreibgeschützte Ordner (etwa von Entwicklerwerkzeugen) zuerst freigeben; Verknüpfungen nie folgen
    fn frei(p: &Path) { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700)); for e in std::fs::read_dir(p).into_iter().flatten().flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { frei(&e.path()) } } } frei(p); std::fs::remove_dir_all(p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wo_er_entsteht() {
        let m = "/dev/mapper/c / ext4 rw 0 0\n/dev/sda1 /run/media/a/Mein\\040Stick exfat rw 0 0\n/dev/sdb1 /boot/efi vfat rw 0 0\ntmpfs /tmp tmpfs rw 0 0\nhandy@1.2.3.4:/ /run/user/1/h fuse.sshfs rw 0 0\n"; assert_eq!(laufwerke(m), ["/", "/run/media/a/Mein Stick"].map(PathBuf::from)); assert_eq!(geburtsorte()[0], crate::daten_ordner());
        for (n, ja) in [("Trash", true), (".Trash-1000", true), (".Trash", true), ("Trashy", false), ("recently-used.xbel", false)] { assert_eq!(heisst_so(n.as_ref()), ja, "{n}") }
    }
    #[test] fn leeren_geht_sofort() {
        use std::os::unix::fs::PermissionsExt; let o = std::env::temp_dir().join(format!("sx-leer-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); let f = o.join("files"); std::fs::create_dir_all(f.join("zu/tief")).unwrap(); std::fs::create_dir_all(o.join("info")).unwrap(); std::fs::write(f.join("zu/tief/x"), "1").unwrap(); std::fs::write(f.join("a"), "1").unwrap(); std::fs::write(o.join("info/a.trashinfo"), "1").unwrap();
        for p in ["zu/tief", "zu"] { std::fs::set_permissions(f.join(p), std::fs::Permissions::from_mode(0o500)).unwrap() } let weg = beiseite(&o).unwrap(); assert!(!voll_in(&o) && f.is_dir() && o.join("info").is_dir());
        // Während gelöscht wird, kommt schon Neues hinein und bleibt
        std::fs::write(f.join("neu"), "1").unwrap(); assert_eq!(beseitigen(&weg), 0); assert!(!weg.exists() && f.join("neu").exists()); assert!(beiseite(&o).is_some()); assert!(beiseite(&o).is_none(), "leer: nichts zu tun"); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn andere_laufwerke() {
        use std::os::unix::fs::PermissionsExt; let b = std::env::temp_dir().join(format!("sx-koerbe-{}", std::process::id())); let _ = std::fs::remove_dir_all(&b); for p in ["Meine SSD/.Trash-1000/files", "stick/.Trash/1000/files", "handy/.Trash-1000/files", "fremd/.Trash-1001/files", "offen/.Trash/1000/files"] { std::fs::create_dir_all(b.join(p)).unwrap() } let s = b.display(); std::fs::set_permissions(b.join("stick/.Trash"), std::fs::Permissions::from_mode(0o1777)).unwrap(); let ich = ich(); assert_eq!(ich, 1000, "der Test rechnet mit Benutzer 1000");
        let m = format!("/dev/sdb1 {s}/Meine\\040SSD ext4 rw 0 0\n/dev/sdc1 {s}/stick fuseblk rw 0 0\nhandy@10.0.0.2:/ {s}/handy fuse.sshfs rw 0 0\n/dev/sdd1 {s}/fremd ext4 rw 0 0\n/dev/sde1 {s}/offen ext4 rw 0 0\ntmpfs /tmp tmpfs rw 0 0\n"); assert_eq!(andere(&m, 1000), [b.join("Meine SSD/.Trash-1000"), b.join("stick/.Trash/1000")]); std::fs::remove_dir_all(&b).unwrap();
    }
    /// Ein präparierter Datenträger darf nie etwas ausserhalb des Papierkorbs löschen
    #[test] fn verweise_nach_draussen() {
        use std::os::unix::fs::{PermissionsExt, symlink}; let b = std::env::temp_dir().join(format!("sx-boese-{}", std::process::id())); let _ = std::fs::remove_dir_all(&b); let opfer = b.join("home"); std::fs::create_dir_all(opfer.join("files/ordner")).unwrap(); std::fs::create_dir_all(opfer.join("info")).unwrap(); std::fs::write(opfer.join("files/wichtig"), "1").unwrap(); std::fs::write(opfer.join("files/ordner/x"), "1").unwrap(); std::fs::write(opfer.join("info/i"), "1").unwrap();
        let ganz = || { for p in ["files/wichtig", "files/ordner/x", "info/i"] { assert!(opfer.join(p).exists(), "{p} ist weg") } }; let m = |n: &str| format!("/dev/sdb1 {} ext4 rw 0 0\n", b.join(n).display()); let u = ich();
        // Reste, deren Ordner nach draussen zeigen; auch ein Rest, der selbst ein Verweis ist
        let k = b.join(format!("a/.Trash-{u}")); for p in ["files", "leeren-1", "leeren-2/files", "leeren-3"] { std::fs::create_dir_all(k.join(p)).unwrap() } symlink(&opfer, k.join("leeren-1/files")).unwrap(); symlink(opfer.join("info"), k.join("leeren-2/info")).unwrap(); symlink("/proc/self/cwd", k.join("leeren-3/files")).unwrap(); symlink(&opfer, k.join("leeren-4")).unwrap();
        assert_eq!(andere(&m("a"), u), std::slice::from_ref(&k)); let r = reste_in(&k); assert_eq!(r.len(), 3, "der Verweis zählt nicht"); for o in r.iter().chain([&k.join("leeren-4")]) { beseitigen(o); } ganz();
        // Der Papierkorb selbst, sein `files` oder der gemeinsame Ordner sind Verweise; ohne Sticky-Bit zählt der gemeinsame Ordner nicht
        for n in ["b", "c", "d"] { std::fs::create_dir_all(b.join(n)).unwrap() } symlink(&opfer, b.join(format!("b/.Trash-{u}"))).unwrap(); std::fs::create_dir_all(b.join(format!("c/.Trash-{u}"))).unwrap(); symlink(opfer.join("files"), b.join(format!("c/.Trash-{u}/files"))).unwrap(); std::fs::create_dir_all(b.join(format!("e/{u}/files"))).unwrap(); std::fs::set_permissions(b.join("e"), std::fs::Permissions::from_mode(0o1777)).unwrap(); symlink(b.join("e"), b.join("d/.Trash")).unwrap();
        for n in ["b", "c", "d"] { assert!(andere(&m(n), u).is_empty(), "{n}") }
        // Gehört der Ordner jemand anderem, zählt er nicht
        assert!(!eigener(&k, u + 1) && eigener(&k, u));
        // Auch ein direktes Leeren folgt keinem Verweis
        for n in ["b", "c"] { beseitigen(&b.join(format!("{n}/.Trash-{u}"))); } ganz(); std::fs::remove_dir_all(&b).unwrap();
    }
    /// Lässt sich nichts mehr anlegen (volle Platte), wird direkt gelöscht und Misserfolg gemeldet
    #[test] fn ohne_platz() {
        use std::os::unix::fs::PermissionsExt; let o = std::env::temp_dir().join(format!("sx-platz-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); anlegen(&o).unwrap(); let recht = |p: &Path, m| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap(); for n in ["a", "b"] { std::fs::write(o.join("files").join(n), "1").unwrap(); std::fs::write(o.join(format!("info/{n}.trashinfo")), "1").unwrap() }
        // Ein Ordner ohne Schreibrecht verhält sich wie eine volle Platte: Neues geht nicht, darunter löschen schon
        recht(&o, 0o500); let v = beiseite(&o).unwrap(); assert_eq!(v, o); recht(&o.join("files"), 0o500); assert_eq!(beseitigen(&v), 2, "Fehlschlag wird gezählt"); assert!(voll_in(&o)); recht(&o.join("files"), 0o700); assert_eq!(beseitigen(&v), 0); assert!(!voll_in(&o) && std::fs::read_dir(o.join("info")).unwrap().next().is_none() && beiseite(&o).is_none()); recht(&o, 0o700); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn hin_und_zurueck() {
        let b = std::env::temp_dir().join(format!("sx-korb-{}", std::process::id())); let _ = std::fs::remove_dir_all(&b); let (o, d) = (b.join("Trash"), b.join("Meine Dateien")); std::fs::create_dir_all(&d).unwrap(); assert!(!voll_in(&o));
        let p = d.join("Grüezi 100%.txt"); std::fs::write(&p, "1").unwrap(); let a = hinein_in(&o, &p).unwrap(); std::fs::write(&p, "2").unwrap(); let c = hinein_in(&o, &p).unwrap(); assert_eq!((a.as_str(), c.as_str()), ("Grüezi 100%.txt", "Grüezi 100% 2.txt")); assert!(voll_in(&o) && !p.exists());
        let i = std::fs::read_to_string(o.join("info/Grüezi 100%.txt.trashinfo")).unwrap(); assert!(i.contains("Meine%20Dateien/Gr%C3%BCezi%20100%25.txt"), "{i}");
        assert_eq!(zurueck_in(&o, &a).unwrap(), p); assert_eq!(zurueck_in(&o, &c).unwrap(), d.join("Grüezi 100% (2).txt")); assert_eq!(std::fs::read_to_string(&p).unwrap(), "1"); assert!(!voll_in(&o));
        // Ordner und kaputte Verknüpfungen gehen auch; der alte Ort wird neu angelegt
        std::os::unix::fs::symlink("/gibt/es/nicht", d.join("tot")).unwrap(); hinein_in(&o, &d.join("tot")).unwrap(); hinein_in(&o, &d).unwrap(); assert!(!d.exists()); assert_eq!(alles_zurueck_in(&o), (2, 0)); assert!(d.join("Grüezi 100%.txt").exists() || d.with_file_name("Meine Dateien (2)").join("Grüezi 100%.txt").exists());
        assert!(hinein_in(&o, &b.join("fehlt")).is_err()); assert!(zurueck_in(&o, "fehlt").is_err()); std::fs::remove_dir_all(&b).unwrap();
    }
}
