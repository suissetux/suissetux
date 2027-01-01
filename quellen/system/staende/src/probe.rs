// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Beim Start, noch vor der Anmeldung: Ein Stand zur Probe bekommt die Konten von heute, das normale System bekommt Passwörter zurück, die während der Probe geändert wurden.
use crate::{kern::*, konten::{DATEIEN, Konten, zurueck, zusammen}, *};
use std::os::unix::fs::PermissionsExt;

/// Das gilt immer nach dem Stand von heute, damit sich niemand aussperrt: Netz, gekoppelte Tastaturen, Tastaturbelegung, Art der Anmeldung
const MIT: [&str; 10] = [GEHEIM, "etc/NetworkManager/system-connections", "var/lib/bluetooth", "var/lib/AccountsService", "etc/default/keyboard", "etc/xdg/kxkbrc", "etc/sddm.conf.d/10-anmeldung.conf", "etc/suissetux/fingerabdruck.conf", "etc/suissetux/numlock", "etc/hostname"];
/// Mit diesem Schlüssel des Systems ist das Passwort für die Anmeldung mit Fingerabdruck versiegelt. Das Versiegelte liegt bei den Fingern, also für alle Stände gemeinsam; er entsteht erst bei der ersten Anmeldung und fehlt darum im Werkzustand
const GEHEIM: &str = "var/lib/systemd/credential.secret";
/// shadow, wie es zu Beginn der Probe war
const VORHER: &str = "etc/.suissetux-shadow-vorher";
const ALLES: &str = "alles-loeschen";
/// „Alles löschen“ gilt nur für den Neustart gleich danach. Kommt der nicht zustande, löscht ein späterer, gewöhnlicher Start nie ungefragt
const FRIST: u64 = 30 * 60;
/// Wann dieser Start begann: Das Warten auf das Laufwerkspasswort zählt so nicht mit
fn gestartet() -> u64 { jetzt().saturating_sub(fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split('.').next()?.parse().ok()).unwrap_or(0)) }
/// `ja <Zeit>`: vorgemerkt, `weiter <Kennung>`: schon begonnen
fn gilt(inhalt: &str, start: u64) -> bool { let t = inhalt.trim(); t.starts_with("weiter ") || t.strip_prefix("ja ").and_then(|z| z.parse().ok()).is_some_and(|z: u64| start.saturating_sub(z) <= FRIST && z.saturating_sub(start) <= 86400) }

fn s(p: &Path) -> &str { p.to_str().unwrap_or("") }
/// Inhalt ersetzen, Besitzer und Rechte bleiben
fn ersetzen(p: &Path, t: &str) -> Erg<()> {
    let m = fs::metadata(p).ok(); let neu = p.with_file_name(format!(".{}.suissetux", p.file_name().and_then(|n| n.to_str()).unwrap_or("x"))); schreiben(&neu, t.as_bytes(), 0o600)?;
    if let Some(m) = m { use std::os::unix::fs::{MetadataExt, chown}; chown(&neu, Some(m.uid()), Some(m.gid()))?; fs::set_permissions(&neu, fs::Permissions::from_mode(m.permissions().mode() & 0o7777))? } fs::rename(neu, p)?; if let Some(o) = p.parent() { fs::File::open(o)?.sync_all()? } Ok(())
}
/// `aktuell`: Wurzel des normalen Systems, `ziel`: Wurzel des Standes
pub fn mitnehmen(aktuell: &Path, ziel: &Path) -> Erg<bool> {
    let (a, z) = (Konten::lesen(&aktuell.join("etc")), Konten::lesen(&ziel.join("etc"))?);
    let neu = a.ok().and_then(|a| zusammen(&a, &z, |h| ziel.join(h.trim_start_matches('/')).exists()));
    if let Some(n) = &neu {
        // shadow zuerst: Bricht es danach ab, gilt für schon vorhandene Konten bereits das heutige Passwort
        for d in ["shadow", "passwd", "gshadow", "group", "subuid", "subgid"] { debug_assert!(DATEIEN.contains(&d)); if n.teil(d) != z.teil(d) { ersetzen(&ziel.join("etc").join(d), n.teil(d))? } }
        schreiben(&ziel.join(VORHER), n.shadow.as_bytes(), 0o600)?;
    }
    for m in MIT {
        let (von, nach) = (aktuell.join(m), ziel.join(m)); let da = von.symlink_metadata().is_ok(); if von.is_symlink() || nach.is_symlink() || nach.parent().is_none_or(|p| !p.is_dir()) || (m == GEHEIM && !da) { continue }
        // Ohne lesbare heutige Konten auch keine heutige Art der Anmeldung, und was dort fehlt, bleibt im Stand (Funknetze, gekoppelte Tastaturen)
        if neu.is_none() && (!da || m.contains("anmeldung") || m.contains("finger")) { continue }
        if nach.is_dir() { fs::remove_dir_all(&nach)? } else if nach.exists() { fs::remove_file(&nach)? } if da { tu(&["cp", "-a", "--reflink=auto", s(&von), s(&nach)])?; }
    } Ok(neu.is_some())
}
/// Passwörter, die während der Probe geändert wurden, zurück ins normale System
pub fn zurueckholen(probe: &Path, normal: &Path) -> Erg<bool> {
    // Entstand der Schlüssel erst während der Probe, gehört das Versiegelte zu ihm. Einen vorhandenen nie ersetzen
    let (hier, dort) = (probe.join(GEHEIM), normal.join(GEHEIM)); if hier.symlink_metadata().is_ok_and(|m| m.is_file()) && dort.symlink_metadata().is_err() && dort.parent().is_some_and(Path::is_dir) && let Err(f) = tu(&["cp", "-a", s(&hier), s(&dort)]) { eprintln!("<4>Schlüssel des Systems: {f}") }
    let l = |o: &Path, d: &str| fs::read_to_string(o.join(d)); let (Ok(v), Ok(d)) = (l(probe, VORHER), l(probe, "etc/shadow")) else { return Ok(false) };
    let Some(n) = zurueck(&v, &d, &l(normal, "etc/passwd")?, &l(normal, "etc/shadow")?) else { return Ok(false) }; ersetzen(&normal.join("etc/shadow"), &n)?;
    // Erledigt: Sonst käme dieselbe Änderung später noch einmal und überschriebe ein neueres Passwort
    schreiben(&probe.join(VORHER), d.as_bytes(), 0o600)?; Ok(true)
}
/// Eine Probe beginnt. Lief davor schon eine und seither nie das normale System, liegt ein dort geändertes Passwort noch im Stand: zuerst zurückbringen, sonst gälte wieder das alte.
pub fn beginnen(oben: &Path, nr: u32, wurzel: &Path) -> Erg<bool> {
    let normal = oben.join("@");
    for e in fs::read_dir(oben)?.flatten() {
        let Some(n) = nummer(&e.file_name().to_string_lossy()) else { continue }; let ort = if n == nr { wurzel.to_owned() } else { e.path() }; if !ort.join(VORHER).exists() { continue }
        // Gelingt es beim eigenen Stand nicht, bleibt dessen Passwort: Es ist das zuletzt gesetzte
        if let Err(f) = zurueckholen(&ort, &normal) { eprintln!("<3>Passwort: {f}"); if n == nr { return Ok(false) } }
    }
    mitnehmen(&normal, wurzel)
}

/// Läuft bei jedem Start vor der Anmeldung
pub fn start() -> Erg<()> {
    let l = Lage::oeffnen()?; let wurzel = Path::new("/");
    if let Some(nr) = laeuft() {
        fs::create_dir_all("/run/suissetux")?;
        match beginnen(&l.oben, nr, wurzel) { Ok(true) => println!("Stand {nr} läuft zur Probe, Konten übernommen"), Ok(false) => eprintln!("<4>Stand {nr} läuft zur Probe mit seinen eigenen Konten"), Err(e) => eprintln!("<3>Konten: {e}") }
        if let Ok(t) = fs::read_to_string(l.ort().join(ALLES)) {
            if gilt(&t, gestartet()) { l.stand(nr).and_then(|st| if st.art == Art::Werk { neubeginn(&l, nr) } else { Ok(()) })? } else { eprintln!("<4>„Alles löschen“ war vorgemerkt, der Neustart kam aber nicht gleich danach: Nichts gelöscht") }
            let _ = fs::remove_file(l.ort().join(ALLES));
        }
        return Ok(())
    }
    if l.umbau_offen() { let _r = Rahmen::weiter(); l.umbau_beenden()? }
    // „Alles löschen“ wurde mittendrin unterbrochen: nur weitermachen, wenn der Werkzustand wirklich schon das System ist
    if let Some(u) = fs::read_to_string(l.ort().join(ALLES)).ok().and_then(|t| t.trim().strip_prefix("weiter ").map(str::to_owned)) && l.uuid("@")? == u { neubeginn_zwei(&l)? }
    let _ = fs::remove_file(l.ort().join(ALLES));
    let mut benutzt = vec![];
    for e in fs::read_dir(&l.oben)?.flatten() { if let Some(nr) = nummer(&e.file_name().to_string_lossy()) && e.path().join(VORHER).exists() { if let Err(f) = zurueckholen(&e.path(), wurzel) { eprintln!("<3>Passwort: {f}") } benutzt.push(nr) } }
    let _ = fs::remove_file(wurzel.join(VORHER)); l.ordnen(&benutzt)
}
/// Vormerken: Beim nächsten Start startet dieser Stand einmal
pub fn vormerken(l: &Lage, nr: u32, alles: bool) -> Erg<()> {
    let st = l.stand(nr)?; if !st.sichtbar() { return fehler("Diesen Stand gibt es nicht") } if laeuft().is_some() { return fehler("Es läuft schon ein Stand zur Probe") }
    if alles && st.art != Art::Werk { return fehler("Nur beim Werkzustand möglich") }
    let _ = fs::remove_file(l.ort().join(ALLES)); if alles { schreiben(&l.ort().join(ALLES), format!("ja {}\n", jetzt()).as_bytes(), 0o600)? }
    // Ohne den Eintrag fürs Bootmenü bliebe sonst das Löschen vorgemerkt
    merker("next_entry", Some(&format!("sx-staende>stand-{nr}"))).inspect_err(|_| { let _ = fs::remove_file(l.ort().join(ALLES)); })
}
/// Der Neustart nach dem Vormerken kam nicht zustande: Der nächste Start ist wieder ein gewöhnlicher. Was schon begonnen hat, bleibt
pub fn abbestellen(l: &Lage) -> Erg<()> {
    let p = l.ort().join(ALLES); if fs::read_to_string(&p).is_ok_and(|t| t.starts_with("ja")) { fs::remove_file(&p)? }
    if merker_lesen("next_entry").is_some_and(|w| w.starts_with("sx-staende>")) { merker("next_entry", None)? } Ok(())
}
/// „Alles löschen“: Der Werkzustand wird zum normalen System, die persönlichen Ordner beginnen leer, alle übrigen Stände verschwinden. Das Passwort von heute gilt weiter.
fn neubeginn(l: &Lage, nr: u32) -> Erg<()> {
    let _ = fs::remove_file(l.ort().join("home-getauscht")); let k = Konten::lesen(Path::new("/etc"))?; let neu = l.oben.join("@home-neu"); if neu.exists() { tu(&["btrfs", "-q", "subvolume", "delete", "-c", "-R", s(&neu)])?; } tu(&["btrfs", "-q", "subvolume", "create", s(&neu)])?;
    for z in k.passwd.lines().filter(|z| konten::menschen(&k.passwd).contains(z.split(':').next().unwrap_or(""))) {
        let f: Vec<&str> = z.split(':').collect(); let Some(n) = f[5].strip_prefix("/home/").filter(|n| !n.is_empty() && !n.contains('/') && !n.starts_with('.')) else { continue };
        let o = neu.join(n); tu(&["cp", "-a", "/etc/skel", s(&o)])?; tu(&["chown", "-R", &format!("{}:{}", f[2], f[3]), s(&o)])?; fs::set_permissions(&o, fs::Permissions::from_mode(0o750))?;
    }
    schreiben(&l.ort().join(ALLES), format!("weiter {}\n", l.uuid(&kopie(nr))?).as_bytes(), 0o600)?;
    { let _r = Rahmen::neu(); l.behalten(nr, true)? }
    neubeginn_zwei(l)
}
/// Das System ist schon neu, jetzt die persönlichen Dateien. Darf nach einem Abbruch wiederholt werden
fn neubeginn_zwei(l: &Lage) -> Erg<()> {
    // Schon vor dem Löschen: Sonst meldete der Startwächter die fehlenden Startdateien der alten Stände
    let _r = Rahmen::neu(); let neu = l.oben.join("@home-neu"); let getauscht = l.ort().join("home-getauscht");
    if neu.exists() {
        // Die Kennung des leeren Ordners steht fest, bevor getauscht wird. Nur so ist nach einem Stromausfall sicher, welcher der beiden der neue ist
        let leer = match fs::read_to_string(&getauscht).map(|t| t.trim().to_owned()) { Ok(u) if u.len() == 36 => u, Ok(u) if u == "ja" => l.uuid("@home")?, _ => { let u = l.uuid("@home-neu")?; schreiben(&getauscht, format!("{u}\n").as_bytes(), 0o600)?; u } };
        if l.uuid("@home")? != leer { use rustix::fs::{CWD, RenameFlags, renameat_with}; renameat_with(CWD, l.oben.join("@home"), CWD, &neu, RenameFlags::EXCHANGE)?; tu(&["sync", "-f", s(&l.oben)])?; let _ = tu(&["umount", "/home"]); tu(&["mount", "/home"])?; }
        tu(&["btrfs", "-q", "subvolume", "delete", "-c", "-R", s(&neu)])?;
    }
    let _ = fs::remove_file(getauscht);
    for x in l.staende() { if x.art != Art::Werk { l.loeschen(x.nr)? } }
    // Gespeicherte Finger, Funknetze und Protokolle gehören zu den persönlichen Daten. Gekoppelte Tastaturen bleiben, sonst liesse sich das Passwort nicht mehr tippen
    for o in ["@var_fprint", "@var_log", "@var_tmp", "@var_cache"] { for e in fs::read_dir(l.oben.join(o)).into_iter().flatten().flatten() { let p = e.path(); let _ = if p.is_dir() && !p.is_symlink() { leeren(&p) } else { fs::remove_file(&p) }; } }
    for d in ["/etc/suissetux/fingerabdruck.conf", "/var/lib/systemd/credential.secret"] { let _ = fs::remove_file(d); } leeren(Path::new("/etc/NetworkManager/system-connections"))?;
    menue(None)
}
/// Dateien weg, Ordner selbst bleiben: Dienste erwarten sie mit ihren Rechten
fn leeren(o: &Path) -> Erg<()> { for e in fs::read_dir(o)?.flatten() { let p = e.path(); if p.is_dir() && !p.is_symlink() { leeren(&p)? } else { fs::remove_file(&p)? } } Ok(()) }

#[cfg(test)]
mod tests {
    use super::*; use crate::hilfe::ordner;
    fn system(o: &Path, pw: &str) { for d in ["etc/NetworkManager/system-connections", "etc/default", "etc/sddm.conf.d", "etc/suissetux", "var/lib/bluetooth", "bin"] { fs::create_dir_all(o.join(d)).unwrap() } fs::write(o.join("bin/bash"), "").unwrap(); for (d, t) in [("passwd", "root:x:0:0:root:/root:/bin/bash\nanna:x:1000:1000::/home/anna:/bin/bash\n".to_owned()), ("shadow", format!("root:*:1::::::\nanna:$y${pw}:1::::::\n")), ("group", "root:x:0:\nsudo:x:27:anna\nanna:x:1000:\n".into()), ("gshadow", "root:*::\nsudo:*::anna\nanna:!::\n".into())] { fs::write(o.join("etc").join(d), t).unwrap() } }
    #[test] fn probe_und_zurueck() {
        let o = ordner("probe"); let (n, p) = (o.join("normal"), o.join("probe")); system(&n, "heute"); system(&p, "damals"); fs::set_permissions(p.join("etc/shadow"), fs::Permissions::from_mode(0o640)).unwrap();
        fs::write(n.join("etc/NetworkManager/system-connections/heim"), "psk").unwrap(); fs::write(p.join("etc/NetworkManager/system-connections/alt"), "x").unwrap(); fs::write(p.join("etc/sddm.conf.d/10-anmeldung.conf"), "[Autologin]").unwrap(); fs::write(n.join("etc/suissetux/numlock"), "an").unwrap();
        assert!(mitnehmen(&n, &p).unwrap()); let sh = fs::read_to_string(p.join("etc/shadow")).unwrap(); assert!(sh.contains("$y$heute")); assert_eq!(fs::metadata(p.join("etc/shadow")).unwrap().permissions().mode() & 0o777, 0o640);
        assert!(p.join("etc/NetworkManager/system-connections/heim").exists() && !p.join("etc/NetworkManager/system-connections/alt").exists() && !p.join("etc/sddm.conf.d/10-anmeldung.conf").exists() && p.join("etc/suissetux/numlock").exists());
        assert!(!zurueckholen(&p, &n).unwrap()); fs::write(p.join("etc/shadow"), sh.replace("heute", "waehrend")).unwrap(); assert!(zurueckholen(&p, &n).unwrap()); assert!(fs::read_to_string(n.join("etc/shadow")).unwrap().contains("$y$waehrend"));
        // Unlesbares normales System: Der Stand behält Passwort und Art der Anmeldung
        system(&p, "damals"); fs::write(p.join("etc/sddm.conf.d/10-anmeldung.conf"), "x").unwrap(); fs::write(n.join("etc/shadow"), "\0\0").unwrap(); assert!(!mitnehmen(&n, &p).unwrap()); assert!(fs::read_to_string(p.join("etc/shadow")).unwrap().contains("damals") && p.join("etc/sddm.conf.d/10-anmeldung.conf").exists()); fs::remove_dir_all(o).unwrap();
    }
    /// Der Neustart scheiterte, Stunden später startet der PC aus einem anderen Grund neu: Die Dateien bleiben
    #[test] fn alles_loeschen_nur_gleich_danach() {
        let j = 1_800_000_000; let ja = format!("ja {j}\n"); assert!(gilt(&ja, j + 20) && gilt(&ja, j + FRIST)); assert!(!gilt(&ja, j + FRIST + 1) && !gilt("ja\n", j) && !gilt("", j) && !gilt("ja x", j));
        // Die Uhr des PCs geht etwas nach: kein Grund, den Auftrag zu verweigern. Ist sie ganz verstellt, wird lieber nicht gelöscht. Ein begonnenes Löschen wird immer beendet
        assert!(gilt(&ja, j - 9999) && !gilt(&ja, 946_684_800) && gilt("weiter 3f2a\n", j)); assert!(gestartet() <= jetzt() && gestartet() > 1_600_000_000);
    }
    /// Zwei Proben hintereinander, dazwischen nie das normale System: Das in der ersten geänderte Passwort gilt weiter
    #[test] fn zweimal_probe() {
        let o = ordner("probe2"); let (n, vier, zwei) = (o.join("@"), o.join("@stand-4"), o.join("@stand-2")); system(&n, "heute"); system(&vier, "damals"); system(&zwei, "frueher"); let sh = |p: &Path| fs::read_to_string(p.join("etc/shadow")).unwrap(); let setzen = |p: &Path, a: &str, b: &str| { assert!(sh(p).contains(a), "{}", sh(p)); fs::write(p.join("etc/shadow"), sh(p).replace(a, b)).unwrap() };
        assert!(beginnen(&o, 4, &vier).unwrap()); setzen(&vier, "$y$heute", "$y$neu1"); assert!(beginnen(&o, 4, &vier).unwrap()); assert!(sh(&vier).contains("$y$neu1") && sh(&n).contains("$y$neu1"));
        // Ein anderer Stand danach kennt es auch, und ein noch neueres wird vom alten nicht mehr überschrieben
        setzen(&vier, "$y$neu1", "$y$neu2"); assert!(beginnen(&o, 2, &zwei).unwrap()); assert!(sh(&zwei).contains("$y$neu2") && sh(&n).contains("$y$neu2")); setzen(&zwei, "$y$neu2", "$y$neu3"); assert!(beginnen(&o, 4, &vier).unwrap()); assert!(sh(&vier).contains("$y$neu3") && sh(&n).contains("$y$neu3"));
        setzen(&n, "$y$neu3", "$y$neu4"); for p in [&zwei, &vier] { assert!(!zurueckholen(p, &n).unwrap()) } assert!(sh(&n).contains("$y$neu4"));
        // Normales System zerstört: Der Stand behält sein letztes Passwort und seine Funknetze
        setzen(&vier, "$y$neu3", "$y$neu5"); fs::write(vier.join("etc/NetworkManager/system-connections/heim"), "psk").unwrap(); fs::remove_dir_all(&n).unwrap(); fs::create_dir(&n).unwrap(); assert!(!beginnen(&o, 4, &vier).unwrap()); assert!(sh(&vier).contains("$y$neu5") && vier.join("etc/NetworkManager/system-connections/heim").exists()); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn schluessel_des_systems() {
        let o = ordner("geheim"); let (n, werk) = (o.join("@"), o.join("@stand-1")); for p in [&n, &werk] { system(p, "heute"); fs::create_dir_all(p.join("var/lib/systemd")).unwrap() } let g = |p: &Path| fs::read_to_string(p.join(GEHEIM)).ok();
        // Fehlt er im normalen System, bleibt der des Standes und kommt zurück; einen vorhandenen ersetzt das nie
        fs::write(werk.join(GEHEIM), "werk").unwrap(); mitnehmen(&n, &werk).unwrap(); assert_eq!(g(&werk).as_deref(), Some("werk")); zurueckholen(&werk, &n).unwrap(); assert_eq!(g(&n).as_deref(), Some("werk"));
        fs::write(n.join(GEHEIM), "normal").unwrap(); fs::set_permissions(n.join(GEHEIM), fs::Permissions::from_mode(0o400)).unwrap(); zurueckholen(&werk, &n).unwrap(); assert_eq!(g(&n).as_deref(), Some("normal"));
        mitnehmen(&n, &werk).unwrap(); assert_eq!(g(&werk).as_deref(), Some("normal")); assert_eq!(fs::metadata(werk.join(GEHEIM)).unwrap().permissions().mode() & 0o777, 0o400); fs::remove_dir_all(o).unwrap();
    }
}
