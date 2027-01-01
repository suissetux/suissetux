// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-aktion: Dateiaktionen für das Rechtsklick-Menü in Dolphin und auf dem Desktop.
//! `kann <dateien>` sagt, was geht; `<aktion> <dateien>` führt es aus. Kein Teil geht über eine Shell.
mod abbild; mod art; mod bild; mod drucken; mod melden; mod texte; mod vorlagen; mod ziel;
use melden::{laufen, melden, starten};
use std::{ffi::{OsStr, OsString}, io::{BufRead, BufReader, Read, Write}, os::unix::{ffi::OsStrExt, net::UnixStream}, path::{Path, PathBuf}, process::Command, time::Duration};
use texte::{fehler, fehler_aus, t, tf, zu};
const TAG: Duration = Duration::from_secs(86400);
/// ESET für Linux: Prüfprogramm der heutigen und der früheren Fassung
const ESET: [&str; 3] = ["/opt/eset/eea/bin/odscan", "/opt/eset/efs/bin/odscan", "/opt/eset/esets/sbin/esets_scan"];

fn main() {
    let a: Vec<OsString> = std::env::args_os().skip(1).collect(); let Some(was) = a.first().and_then(|w| w.to_str()) else { hilfe() };
    // „--“ vor den Dateien ist erlaubt, aber nicht nötig. Mit „--liste“ kommen sie über die Standardeingabe, durch ein Nullzeichen getrennt: Tausende hätten in der Befehlszeile nicht Platz
    let liste: Vec<OsString>; let rest = if a.len() == 2 && a[1] == "--liste" { let mut v = vec![]; let _ = std::io::stdin().lock().read_to_end(&mut v); liste = aus_liste(&v); &liste[..] } else if a.get(1).is_some_and(|x| x == "--") { &a[2..] } else { &a[1..] };
    let gut = match was {
        "vorlagen" if rest.is_empty() => { zeilen(vorlagen::liste().iter().map(|(n, p)| [n.as_bytes(), b"\t", p.as_os_str().as_bytes()].concat())); true }
        // Für den Ordner „arbeitsplatz:/“ in Dolphin: Kennung, Anzeigename, Symbol, Adresse (leer = noch nicht eingehängt), Grösse
        "arbeitsplatz" if rest.is_empty() => { zeilen([format!("\t{}\tcomputer\t\t0", kern::t("Arbeitsplatz")).into_bytes()]); zeilen(kern::orte::uebersicht().iter().map(|l| [l.geraet.as_str(), &format!("{} ({})", l.name, l.angabe), &l.symbol, l.adresse.as_deref().unwrap_or(""), &l.byte.to_string()].map(|f| f.replace(['\t', '\n'], " ")).join("\t").into_bytes())); true }
        "vorlagen-einrichten" if rest.is_empty() => vorlagen::einrichten().inspect_err(|e| eprintln!("Vorlagen: {e}")).is_ok(),
        "vorlage-name" if rest.len() == 1 => { let n = rest[0].to_string_lossy(); zeilen([vorlagen::dateiname(&n).as_bytes().to_vec()]); true }
        // Doppelklick auf eine .iso-Datei (suissetux-abbild.desktop); im Rechtsklick-Menü hat Dolphin dafür schon einen Eintrag
        "abbild" if rest.len() == 1 => { let p = Path::new(&rest[0]); match abbild::oeffnen(p).and_then(|o| if abbild::sicher(&o) { starten("dolphin", [&o], None).map_err(|e| fehler(&e)) } else { Err(fehler_aus("UDisks", "Pfad")) }) { Ok(()) => true, Err(e) => { melden("dialog-error", t("Abbild nicht geöffnet"), &zu(&art::name(p), &e)); false } } }
        "neu" if rest.len() == 2 => match vorlagen::neu(&rest[0], Path::new(&rest[1])) { Ok(p) => { zeilen([p.as_os_str().as_bytes().to_vec()]); true } Err(e) => { melden("dialog-error", t("Datei nicht erstellt"), &e); false } },
        _ if rest.is_empty() => hilfe(),
        _ => {
            // Adressen im Netz (smb://…) sind nur für „auf-den-desktop“; alles andere arbeitet mit Dateien auf diesem Computer
            let orte: Vec<ziel::Ort> = rest.iter().map(|a| ziel::Ort::neu(a)).collect(); let d: Vec<PathBuf> = orte.iter().filter_map(|o| if let ziel::Ort::Hier(p) = o { Some(p.clone()) } else { None }).collect(); let netz = d.len() < orte.len(); let desktop = ziel::desktop();
            let kann = |k: &str, d: &[PathBuf]| if k == "auf-den-desktop" { ziel::kann_auf_den_desktop(&orte, desktop.as_deref()) } else { !netz && kann(k, d) };
            if was == "kann" { zeilen(ALLE.iter().filter(|k| kann(k, &d)).map(|k| k.as_bytes().to_vec())); true } else if !ALLE.contains(&was) { hilfe() }
            else if !kann(was, &d) { eprintln!("{was}: {}", t("Das geht mit dieser Auswahl nicht.")); if was == "nextcloud" { melden("dialog-error", t("Teilen nicht möglich"), t("Nextcloud läuft nicht oder gleicht diesen Ordner nicht ab.")) } else { melden("dialog-error", &d.first().map(|p| art::name(p)).unwrap_or_default(), t("Das geht mit dieser Auswahl nicht.")) } false }
            else if was == "auf-den-desktop" { auf_den_desktop(&orte, desktop.as_deref()) } else { tun(was, &d) }
        }
    };
    std::process::exit(if gut { 0 } else { 1 })
}
fn aus_liste(v: &[u8]) -> Vec<OsString> { v.split(|b| *b == 0).filter(|z| !z.is_empty()).map(|z| OsStr::from_bytes(z).to_owned()).collect() }
fn hilfe() -> ! { eprintln!("suissetux-aktion kann <dateien>\nsuissetux-aktion {} <dateien>\nsuissetux-aktion vorlagen\nsuissetux-aktion neu <vorlage|ordner> <zielordner>", ALLE.join("|")); std::process::exit(2) }
fn zeilen(z: impl IntoIterator<Item = Vec<u8>>) { let mut o = std::io::stdout().lock(); for x in z { let _ = o.write_all(&x).and_then(|_| o.write_all(b"\n")); } let _ = o.flush(); }

const ALLE: [&str; 18] = ["drucken", "hintergrund", "drehen", "zip", "7z", "zip-passwort", "auspacken", "entpacken-nach", "pfad", "verknuepfen", "auf-den-desktop", "pruefsumme", "nextcloud", "eset", "freigeben", "terminal", "email", "deinstallieren"];
/// Wirkt die Aktion hier wirklich? Ohne Nebenwirkung und schnell.
fn kann(was: &str, d: &[PathBuf]) -> bool {
    if d.is_empty() || d.iter().any(|p| std::fs::symlink_metadata(p).is_err()) { return false }
    let eins = d.len() == 1; let packen = || melden::da("7z") && art::ordner(d).is_some_and(art::schreibbar); let dateien = || d.iter().all(|p| p.is_file());
    match was {
        "drucken" => melden::da("lp") && d.iter().all(|p| art::druck(p).is_some()), "hintergrund" => eins && art::hintergrund(&d[0]), "drehen" => d.iter().all(|p| art::drehbar(p)),
        "zip" | "7z" => packen(), "zip-passwort" => packen() && melden::da("kdialog"), "auspacken" => melden::da("ark") && d.iter().all(|p| art::archiv(p) && p.parent().is_some_and(art::schreibbar)),
        "entpacken-nach" => melden::da("ark") && d.iter().all(|p| art::archiv(p)), "pfad" => melden::da("wl-copy"), "verknuepfen" => d.iter().all(|p| p.parent().is_some_and(art::schreibbar)), "pruefsumme" => dateien(),
        "nextcloud" => eins && nextcloud(&d[0]).is_some(), "eset" => eset().is_some(), "freigeben" => eins && d[0].is_dir() && freigabe(), "terminal" => eins && d[0].is_dir() && melden::da("konsole"),
        "email" => dateien() && melden::da("thunderbird"),
        // Nur für Symbole von Programmen; eigene Startdateien löscht man wie jede andere Datei
        "deinstallieren" => eins && melden::da("suisoftware") && kern::entfernbar::von_datei(&d[0]).and_then(|i| kern::entfernbar::art(&i)).is_some_and(|a| !matches!(a, kern::entfernbar::Art::Eigen(_))),
        _ => false,
    }
}
fn tun(was: &str, d: &[PathBuf]) -> bool {
    let schlecht = |titel: &'static str, e: &str| { melden("dialog-error", t(titel), e); false };
    match was {
        "drucken" => drucken::drucken(d),
        "hintergrund" => match bild::hintergrund(&d[0]) { Ok(()) => { melden("preferences-desktop-wallpaper", t("Hintergrund geändert"), &art::name(&d[0])); true } Err(e) => schlecht("Hintergrund nicht geändert", &e) },
        "drehen" => { let f: Vec<String> = d.iter().filter_map(|p| bild::drehen(p).err().map(|e| zu(&art::name(p), &e))).collect(); f.is_empty() || schlecht("Bild nicht gedreht", &f.join("\n")) }
        "zip" | "7z" | "zip-passwort" => packen(was, d),
        // Ark fragt selbst nach Passwörtern, legt bei Bedarf einen Ordner an und überschreibt nichts ungefragt
        "auspacken" => entpacken(d, None),
        "entpacken-nach" => match ziel::waehlen(&if let [p] = d { tf("„{}“ entpacken nach", &art::name(p)) } else { tf("{} Archive entpacken nach", &d.len().to_string()) }, t("Entpacken"), d[0].parent()) { Ok(Some(z)) => entpacken(d, Some(&z)), Ok(None) => true, Err(e) => schlecht("Nicht entpackt", &fehler(&e)) },
        "pfad" => { let x = d.iter().map(|p| p.as_os_str().as_bytes()).collect::<Vec<_>>().join(&b"\n"[..]); match melden::kopieren(&x) { Ok(()) => { melden("edit-copy", t("Pfad kopiert"), &String::from_utf8_lossy(&x)); true } Err(e) => schlecht("Kopieren nicht möglich", &fehler(&e)) } }
        "verknuepfen" => { let f: Vec<String> = d.iter().filter_map(|p| verknuepfen(p).err().map(|e| zu(&art::name(p), &fehler(&e)))).collect(); f.is_empty() || schlecht("Verknüpfung nicht erstellt", &f.join("\n")) }
        "pruefsumme" => pruefsumme(d),
        "nextcloud" => match nextcloud(&d[0]).map(|mut s| s.write_all(&[b"SHARE:", d[0].as_os_str().as_bytes(), b"\n"].concat()).and_then(|_| s.flush()).inspect(|_| std::thread::sleep(Duration::from_millis(300)))) { Some(Ok(())) => true, _ => schlecht("Teilen nicht möglich", t("Nextcloud läuft nicht oder gleicht diesen Ordner nicht ab.")) },
        "eset" => pruefen(d),
        // KDE zeigt die Freigabe als Reiter im Eigenschaften-Fenster
        "freigeben" => zbus::blocking::Connection::session().and_then(|c| c.call_method(Some("org.freedesktop.FileManager1"), "/org/freedesktop/FileManager1", Some("org.freedesktop.FileManager1"), "ShowItemProperties", &(vec![adresse(&d[0])], ""))).map(|_| ()).map_or_else(|e| schlecht("Teilen nicht möglich", &fehler_aus("Dolphin", &e.to_string())), |_| true),
        "terminal" => match starten("konsole", [OsStr::new("--workdir"), d[0].as_os_str()], Some(&d[0])) { Ok(()) => true, Err(e) => schlecht("Terminal nicht geöffnet", &fehler(&e)) },
        // Kommas trennen bei Thunderbird die Anhänge, die Adressen sind darum ganz umgeschrieben
        "email" => { let l = d.iter().map(|p| adresse(p)).collect::<Vec<_>>().join(","); match starten("thunderbird", ["-compose".to_string(), format!("attachment='{l}'")], None) { Ok(()) => true, Err(e) => schlecht("Teilen nicht möglich", &fehler(&e)) } }
        "deinstallieren" => { let Some(i) = kern::entfernbar::von_datei(&d[0]) else { return false }; match starten("suisoftware", ["--entfernen".to_string(), i], None) { Ok(()) => true, Err(e) => schlecht("Deinstallieren nicht möglich", &fehler(&e)) } }
        _ => false,
    }
}
/// Ohne `ziel` neben das Archiv; ein gewählter Ordner geht danach auf
fn entpacken(d: &[PathBuf], ziel: Option<&Path>) -> bool {
    let schlecht = |e: &str| { melden("dialog-error", t("Nicht entpackt"), e); false }; let mut k = Command::new("ark"); k.args(["--batch", "--autosubfolder"]);
    match ziel { Some(z) if !art::schreibbar(z) => return schlecht(t("In diesem Ordner dürfen Sie nichts ablegen.")), Some(z) => { k.arg("--opendestination").arg("--destination").arg(z); } None => { k.arg("--autodestination"); } }
    match laufen(k.arg("--").args(d), None, TAG, None) { Ok(a) if a.gut => true, Ok(_) => schlecht(&namen(d)), Err(e) => schlecht(&fehler(&e)) }
}
fn auf_den_desktop(o: &[ziel::Ort], desktop: Option<&Path>) -> bool {
    let Some(d) = desktop else { return false }; let (mut gut, mut f) = (vec![], vec![]);
    for o in o { match ziel::auf_den_desktop(o, d) { Ok(n) => gut.push(n), Err(e) => f.push(match o { ziel::Ort::Hier(p) => zu(&art::name(p), &e), ziel::Ort::Netz(a) => zu(a, &e) }) } }
    if f.is_empty() { melden("user-desktop", t("Verknüpfung liegt auf dem Desktop"), &gut.join("\n")); true } else { melden("dialog-error", t("Verknüpfung nicht erstellt"), &f.join("\n")); false }
}
fn namen(d: &[PathBuf]) -> String { d.iter().map(|p| art::name(p)).collect::<Vec<_>>().join("\n") }
/// file://-Adresse; alles ausser Buchstaben, Ziffern und / - _ . wird umgeschrieben
fn adresse(p: &Path) -> String { let mut s = String::from("file://"); for &b in p.as_os_str().as_bytes() { if b.is_ascii_alphanumeric() || b"/-_.".contains(&b) { s.push(b as char) } else { s += &format!("%{b:02X}") } } s }
fn packen(was: &str, d: &[PathBuf]) -> bool {
    let schlecht = |e: &str| { melden("dialog-error", t("Archiv nicht erstellt"), e); false }; let Some(o) = art::ordner(d) else { return schlecht(t("Das geht mit dieser Auswahl nicht.")) };
    let e = if was == "7z" { ".7z" } else { ".zip" }; let n = if d.len() == 1 { art::name(&d[0]) } else { art::name(o) }; let s = if d.len() == 1 && d[0].is_file() { art::stamm(&n).0 } else { &n }; let ziel = art::frei(o, s, e); let zn = art::name(&ziel);
    let geheim = if was == "zip-passwort" {
        let frage = format!("{}\n{}", tf("Passwort für „{}“", &zn), t("Ohne dieses Passwort lässt sich das Archiv nicht mehr öffnen."));
        // Abgebrochen ist kein Fehler
        match laufen(Command::new("kdialog").args(["--icon", "ark", "--title", t("ZIP mit Passwort"), "--newpassword", &frage]), None, TAG, None) { Ok(a) if a.gut && !a.aus.trim_end_matches('\n').is_empty() => Some(a.aus.trim_end_matches('\n').to_string()), Ok(_) => return true, Err(e) => return schlecht(&fehler(&e)) }
    } else { None };
    // Erst unter einem Zwischennamen, damit nie ein halbes Archiv wie ein fertiges aussieht
    let halb = o.join(format!(".suissetux-{}{e}", std::process::id())); let mut k = Command::new("7z"); k.current_dir(o).args(["a", "-bd", "-y", "-spd", "-ssw", "-snl-", if e == ".7z" { "-t7z" } else { "-tzip" }]); if e == ".zip" { k.arg("-mcu=on"); }
    // Das Passwort geht über die Eingabe, in der Prozessliste wäre es für alle sichtbar
    if geheim.is_some() { k.args(["-p", "-mem=AES256"]); } k.arg("--").arg(&halb).args(d.iter().filter_map(|p| p.file_name())); let ein = geheim.map(|g| format!("{g}\n{g}\n").into_bytes());
    let r = laufen(&mut k, ein.as_deref(), TAG, Some(("ark", t("Wird komprimiert"), &zn)));
    match r {
        Ok(a) if a.gut && halb.is_file() => { let ziel = art::frei(o, s, e); match std::fs::hard_link(&halb, &ziel).and_then(|_| std::fs::remove_file(&halb)).or_else(|_| if ziel.exists() { Err(std::io::ErrorKind::AlreadyExists.into()) } else { std::fs::rename(&halb, &ziel) }) { Ok(()) => { melden("ark", t("Archiv erstellt"), &art::name(&ziel)); true } Err(e) => schlecht(&fehler(&e)) } }
        Ok(a) => { let _ = std::fs::remove_file(&halb); schlecht(&format!("{zn}\n{}", fehler_aus("7z", &a.aus))) } Err(e) => { let _ = std::fs::remove_file(&halb); schlecht(&fehler(&e)) }
    }
}
fn verknuepfen(p: &Path) -> std::io::Result<()> {
    let o = p.parent().ok_or(std::io::ErrorKind::InvalidInput)?; let n = art::name(p); let (s, e) = if p.is_dir() { (n.as_str(), "") } else { art::stamm(&n) };
    loop { let z = art::frei(o, &tf("Verknüpfung mit {}", s), e); match std::os::unix::fs::symlink(p, z) { Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue, r => return r } }
}
fn summe(p: &Path) -> std::io::Result<String> { use sha2::Digest; let mut f = std::fs::File::open(p)?; let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 1 << 20]; loop { let n = f.read(&mut b)?; if n == 0 { break } h.update(&b[..n]) } Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect()) }
fn pruefsumme(d: &[PathBuf]) -> bool {
    if d.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum::<u64>() > 1 << 30 { melden("dialog-information", t("Prüfsumme wird berechnet"), &namen(d)) }
    let mut v = vec![]; for p in d { match summe(p) { Ok(s) => v.push((s, art::name(p))), Err(e) => { melden("dialog-error", t("Prüfsumme nicht berechnet"), &zu(&art::name(p), &fehler(&e))); return false } } }
    let kopie = if let [x] = &v[..] { x.0.clone() } else { v.iter().map(|(s, n)| format!("{s}  {n}")).collect::<Vec<_>>().join("\n") }; let h = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('\n', " ");
    let will = if melden::da("kdialog") {
        let text = format!("<html>{}<p>{}</p></html>", v.iter().take(12).map(|(s, n)| format!("<p><b>{}</b><br/><code>{s}</code></p>", h(n))).collect::<String>(), t("Stimmt sie mit der Angabe des Anbieters überein, ist die Datei unverändert."));
        laufen(Command::new("kdialog").args(["--icon", "dialog-information", "--title", t("Prüfsumme (SHA-256)"), "--yes-label", t("Kopieren"), "--no-label", t("Schliessen"), "--yesno", &text]), None, TAG, None).is_ok_and(|a| a.gut)
    } else { melden::melden_knopf("dialog-information", t("Prüfsumme (SHA-256)"), &kopie, t("Kopieren")) };
    !will || melden::kopieren(kopie.as_bytes()).inspect_err(|e| melden("dialog-error", t("Kopieren nicht möglich"), &fehler(&e))).is_ok()
}
/// Verbindung zum laufenden Nextcloud-Programm, falls es diesen Pfad abgleicht. Es meldet beim Verbinden von sich aus seine Ordner.
/// Ein Zeilenumbruch im Pfad wäre für Nextcloud ein zweiter Befehl
fn nextcloud(p: &Path) -> Option<UnixStream> { if p.as_os_str().as_bytes().contains(&b'\n') { return None } nextcloud_in(Path::new(&std::env::var_os("XDG_RUNTIME_DIR")?), p) }
fn nextcloud_in(lauf: &Path, p: &Path) -> Option<UnixStream> {
    let s = UnixStream::connect(lauf.join("Nextcloud/socket")).ok()?; s.set_read_timeout(Some(Duration::from_millis(12))).ok()?; let mut l = BufReader::new(s.try_clone().ok()?);
    for _ in 0..20 { let mut z = vec![]; if l.read_until(b'\n', &mut z).ok()? == 0 { return None } if let Some(o) = z.strip_prefix(b"REGISTER_PATH:") { if p.starts_with(OsStr::from_bytes(o.trim_ascii_end())) { return Some(s) } } } None
}
fn eset() -> Option<&'static Path> { ESET.iter().map(Path::new).find(|p| melden::ausfuehrbar(p)) }
fn pruefen(d: &[PathBuf]) -> bool {
    let Some(e) = eset() else { return false }; let n = namen(d); melden("edit-find", t("ESET prüft"), &n); let mut k = Command::new(e); if e.ends_with("odscan") { k.args(["--scan", "--profile=@Smart scan"]); }
    // 0 sauber, 1 bereinigt, 10 nicht alles lesbar, 50 Bedrohung, 100 Fehler
    let c = laufen(k.args(d), None, TAG, None).map(|a| a.code).unwrap_or(100); let (s, x) = match c { 0 => ("security-high", "Keine Bedrohung gefunden"), 1 | 50 => ("security-low", "ESET hat eine Bedrohung gefunden"), _ => ("dialog-warning", "ESET konnte nicht alles prüfen") }; melden(s, t(x), &n); c == 0
}
/// Freigeben geht nur, wenn Samba läuft und der Benutzer Freigaben anlegen darf
fn freigabe() -> bool { Path::new("/usr/sbin/smbd").is_file() && art::schreibbar(Path::new("/var/lib/samba/usershares")) && Path::new("/usr/lib/x86_64-linux-gnu/qt6/plugins/kf6/propertiesdialog/sambausershareplugin.so").is_file() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lange_liste() { assert_eq!(aus_liste(b"/a b\0/c\nd\0\0-x\0"), ["/a b", "/c\nd", "-x"]); assert!(aus_liste(b"").is_empty()) }
    #[test] fn adressen() { assert_eq!(adresse(Path::new("/a b/ü,'x\n")), "file:///a%20b/%C3%BC%2C%27x%0A") }
    #[test] fn packen_und_verknuepfen() {
        let z = art::Zwischen::neu().unwrap(); let o = &z.0; let l = ["-a ü.txt", "@liste\nzwei.txt", "* stern"].map(|n| { let p = o.join(n); std::fs::write(&p, n).unwrap(); p }); std::fs::create_dir(o.join("Ordner")).unwrap(); std::fs::write(o.join("Ordner/i.txt"), "i").unwrap();
        for p in &l { verknuepfen(p).unwrap() } verknuepfen(&l[0]).unwrap(); assert_eq!(std::fs::read_to_string(o.join(format!("{} (2).txt", tf("Verknüpfung mit {}", "-a ü")))).unwrap(), "-a ü.txt");
        if !melden::da("7z") { return }
        let mut d = l.to_vec(); d.push(o.join("Ordner")); for (w, e) in [("zip", "zip"), ("7z", "7z")] { for i in ["", " (2)"] { assert!(packen(w, &d)); let a = o.join(format!("{}{i}.{e}", art::name(o))); let aus = o.join(format!("aus{e}{i}")); assert!(Command::new("7z").arg("x").arg(format!("-o{}", aus.display())).arg(&a).output().unwrap().status.success()); for p in &l { assert_eq!(std::fs::read_to_string(aus.join(p.file_name().unwrap())).unwrap(), art::name(p)) } assert!(aus.join("Ordner/i.txt").is_file()) } }
        assert!(packen("zip", &l[..1]) && o.join("-a ü.zip").is_file()); assert!(std::fs::read_dir(o).unwrap().flatten().all(|e| !art::name(&e.path()).starts_with(".suissetux")));
    }
    #[test] fn nextcloud_nur_im_ordner() {
        let z = art::Zwischen::neu().unwrap(); std::fs::create_dir(z.0.join("Nextcloud")).unwrap(); let l = std::os::unix::net::UnixListener::bind(z.0.join("Nextcloud/socket")).unwrap();
        std::thread::spawn(move || { let mut offen = vec![]; for s in l.incoming() { let mut s = s.unwrap(); let _ = s.write_all(b"REGISTER_PATH:/home/a/Nextcloud\n"); offen.push(s) } });
        assert!(nextcloud(Path::new("/home/a/Nextcloud/x\nDELETE_ITEM:/home/a/y")).is_none());
        assert!(nextcloud_in(&z.0, Path::new("/home/a/Nextcloud/x")).is_some()); assert!(nextcloud_in(&z.0, Path::new("/home/a/Nextcloud2/x")).is_none());
    }
}
