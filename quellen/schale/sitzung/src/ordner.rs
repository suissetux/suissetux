// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Legt bei der ersten Anmeldung die Ordner Dokumente, Bilder … in der Sprache des Benutzers an.
//! Debian liefert die Übersetzungen von xdg-user-dirs nicht mit, ohne dies hiessen sie überall „Documents“, „Pictures“ …
//! Wechselt der Benutzer später die Sprache, bekommen leere Ordner den neuen Namen. Gefüllte behalten ihren: Sonst zeigten
//! zuletzt geöffnete Dateien, Abgleiche und Verknüpfungen ins Leere. Dolphin und das Startmenü übersetzen ihren Namen ohnehin.
use std::{fs, io, path::Path};
const NAMEN: [&str; 8] = ["DESKTOP", "DOWNLOAD", "TEMPLATES", "PUBLICSHARE", "DOCUMENTS", "MUSIC", "PICTURES", "VIDEOS"];
const SPRACHEN: [(&str, [&str; 8]); 4] = [
    ("de", ["Schreibtisch", "Downloads", "Vorlagen", "Öffentlich", "Dokumente", "Musik", "Bilder", "Videos"]),
    ("fr", ["Bureau", "Téléchargements", "Modèles", "Public", "Documents", "Musique", "Images", "Vidéos"]),
    ("it", ["Scrivania", "Scaricati", "Modelli", "Pubblici", "Documenti", "Musica", "Immagini", "Video"]),
    ("en", ["Desktop", "Downloads", "Templates", "Public", "Documents", "Music", "Pictures", "Videos"]),
];
fn namen(sprache: &str) -> Option<[&'static str; 8]> { let k = sprache.get(..2)?; SPRACHEN.iter().find(|s| s.0 == k).map(|s| s.1) }
fn schreiben(d: &Path, t: &str) -> io::Result<()> { let n = d.with_extension("neu"); fs::write(&n, t)?; fs::File::open(&n)?.sync_all()?; fs::rename(&n, d) }
pub fn anlegen(heim: &Path, konfig: &Path, sprache: &str) -> io::Result<()> {
    let d = konfig.join("user-dirs.dirs"); let Some(n) = namen(sprache) else { return Ok(()) };
    if fs::symlink_metadata(&d).is_ok() { return umstellen(heim, konfig, sprache, &n) }
    fs::create_dir_all(konfig)?; let mut t = String::from("# Von SuisseTux bei der ersten Anmeldung angelegt. xdg-user-dirs-update pflegt die Datei weiter.\n");
    for (k, o) in NAMEN.iter().zip(n) { fs::create_dir_all(heim.join(o))?; t += &format!("XDG_{k}_DIR=\"$HOME/{o}\"\n"); }
    // Erst die Sprache, dann die Liste: Fehlt die Liste nach einem Abbruch, beginnt es beim nächsten Mal von vorn
    merken(konfig, sprache)?; schreiben(&d, &t)
}
fn merken(konfig: &Path, sprache: &str) -> io::Result<()> { fs::write(konfig.join("user-dirs.locale"), sprache.split('.').next().unwrap_or(sprache)) }
fn leer(p: &Path) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) && fs::read_dir(p).is_ok_and(|mut e| e.all(|e| e.is_ok_and(|e| e.file_name() == ".directory"))) }
/// Der Vorlagenordner zieht auch gefüllt um: Auf ihn verweist nichts, und die Vorlagen darin wechseln die Sprache mit
fn umstellen(heim: &Path, konfig: &Path, sprache: &str, neu: &[&str; 8]) -> io::Result<()> {
    let alt = fs::read_to_string(konfig.join("user-dirs.locale")).unwrap_or_default(); if alt.get(..2) == sprache.get(..2) { return Ok(()) }
    let d = konfig.join("user-dirs.dirs");
    for (i, k) in NAMEN.iter().enumerate() {
        // Nach jedem Ordner speichern: Bricht es dazwischen ab, stimmt die Liste trotzdem
        let t = fs::read_to_string(&d)?; let kopf = format!("XDG_{k}_DIR=\"$HOME/"); let Some(z) = t.lines().find(|z| z.starts_with(&kopf)) else { continue }; let a = z[kopf.len()..].trim_end_matches(['"', '/']);
        // Nur unsere eigenen Namen; was der Benutzer selbst gewählt hat, bleibt
        if a == neu[i] || !SPRACHEN.iter().any(|s| s.1[i] == a) { continue }
        let (von, nach) = (heim.join(a), heim.join(neu[i])); let da = fs::symlink_metadata(&nach).is_ok();
        if (leer(&von) || *k == "TEMPLATES" && von.is_dir()) && !da { fs::rename(&von, &nach)?; verweise(heim, &von, &nach) } else if von.exists() || !nach.is_dir() { continue }
        schreiben(&d, &t.replacen(z, &format!("{kopf}{}\"", neu[i]), 1))?;
    }
    merken(konfig, sprache)
}
/// Verknüpfungen auf dem Desktop, die auf den umbenannten Ordner zeigten
fn verweise(heim: &Path, von: &Path, nach: &Path) {
    for e in SPRACHEN.iter().filter_map(|s| fs::read_dir(heim.join(s.1[0])).ok()).flatten().flatten() {
        let Ok(z) = fs::read_link(e.path()) else { continue }; let Ok(rest) = z.strip_prefix(von) else { continue }; let ziel = if rest.as_os_str().is_empty() { nach.to_path_buf() } else { nach.join(rest) };
        // Erst neu anlegen, dann ersetzen: Die Verknüpfung fehlt keinen Augenblick
        let n = e.path().with_file_name(".suissetux-verweis"); let _ = fs::remove_file(&n); if std::os::unix::fs::symlink(ziel, &n).is_ok() { let _ = fs::rename(&n, e.path()); }
    }
}
/// Seitenleiste von Dolphin: Verweist ein fester Ort auf einen unserer Ordnernamen, den es nicht (mehr) gibt, bekommt er den heutigen Ordner
pub fn seitenleiste(heim: &Path, konfig: &Path, daten: &Path) -> io::Result<()> {
    let p = daten.join("user-places.xbel"); let t = match fs::read_to_string(&p) { Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()), r => r? }; let liste = fs::read_to_string(konfig.join("user-dirs.dirs"))?; let mut neu = t.clone();
    for (i, k) in NAMEN.iter().enumerate() {
        let kopf = format!("XDG_{k}_DIR=\"$HOME/"); let Some(jetzt) = liste.lines().find_map(|z| z.strip_prefix(&kopf)).map(|z| z.trim_end_matches(['"', '/'])).filter(|z| !z.is_empty() && heim.join(z).is_dir()) else { continue };
        for a in SPRACHEN.iter().map(|s| s.1[i]).filter(|a| *a != jetzt && !heim.join(a).exists()) {
            let ziel = format!("href=\"{}\"", adresse(&heim.join(jetzt)));
            for von in [adresse(&heim.join(a)), format!("file://{}", heim.join(a).display())] { neu = neu.replace(&format!("href=\"{von}\""), &ziel) }
        }
    }
    if neu != t { schreiben(&p, &neu)? } Ok(())
}
/// „Arbeitsplatz“ (alle Laufwerke) in der Sprache des Benutzers einmal in die Seitenleiste von Dolphin eintragen. Wer ihn dort entfernt, bekommt ihn nicht wieder.
pub fn arbeitsplatz(daten: &Path, sprache: &str) -> io::Result<()> {
    const T: [(&str, &str); 4] = [("de", "Arbeitsplatz"), ("fr", "Poste de travail"), ("it", "Risorse del computer"), ("en", "Computer")]; const ORT: &str = "<bookmark href=\"arbeitsplatz:/\">"; let k = sprache.get(..2).unwrap_or("en"); let titel = T.iter().find(|t| t.0 == k).unwrap_or(&T[3]).1;
    let p = daten.join("user-places.xbel"); let t = match fs::read_to_string(&p) { Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(), r => r? };
    let neu = if let Some(i) = t.find(ORT) {
        // Nur unser eigener Name wechselt mit der Sprache
        let Some((a, b)) = t[i..].find("<title>").zip(t[i..].find("</title>")).map(|(a, b)| (i + a + 7, i + b)).filter(|(a, b)| a <= b) else { return Ok(()) }; if t[a..b] == *titel || !T.iter().any(|x| x.1 == &t[a..b]) { return Ok(()) } format!("{}{titel}{}", &t[..a], &t[b..])
    } else {
        let merk = daten.join("suissetux/arbeitsplatz-eingetragen"); if merk.exists() { return Ok(()) } fs::create_dir_all(daten.join("suissetux"))?; fs::write(&merk, "")?;
        let e = format!(" {ORT}\n  <title>{titel}</title>\n  <info>\n   <metadata owner=\"http://freedesktop.org\">\n    <bookmark:icon name=\"computer\"/>\n   </metadata>\n  </info>\n </bookmark>\n");
        // Ohne Angabe der Fassung ergänzt Dolphin beim ersten Start seine üblichen Orte darunter
        if t.trim().is_empty() { format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xbel>\n<xbel xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\" xmlns:kdepriv=\"http://www.kde.org/kdepriv\" xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n{e}</xbel>\n") }
        else { let Some(i) = t.find("<bookmark ").or_else(|| t.rfind("</xbel>")) else { return Ok(()) }; let i = t[..i].rfind('\n').map_or(i, |z| z + 1); format!("{}{e}{}", &t[..i], &t[i..]) }
    }; schreiben(&p, &neu)
}
/// „Zuletzt geöffnete Dateien“ und „Zuletzt verwendete Orte“ brauchen die Aktivitäten von Plasma, die es hier nicht gibt: Sie blieben immer leer. Darum einmal aus der Seitenleiste nehmen und Dolphin sagen, dass sie schon eingetragen waren.
/// Wer sie selbst wieder einträgt oder die Aktivitäten installiert, behält sie.
pub fn ohne_zuletzt(daten: &Path) -> io::Result<()> {
    let merk = daten.join("suissetux/zuletzt-entfernt"); if merk.exists() || ["/usr/lib/x86_64-linux-gnu/libexec/kactivitymanagerd", "/usr/libexec/kactivitymanagerd"].iter().any(|p| Path::new(p).exists()) { return Ok(()) }
    let p = daten.join("user-places.xbel"); let t = match fs::read_to_string(&p) { Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()), r => r? };
    let neu = zuletzt_weg(&t); if neu != t { schreiben(&p, &neu)? } fs::create_dir_all(daten.join("suissetux"))?; fs::write(merk, "")
}
fn zuletzt_weg(t: &str) -> String {
    const ENDE: &str = "</bookmark>"; let mut neu = t.to_string();
    for ort in ["files", "locations"] { let Some(i) = neu.find(&format!("<bookmark href=\"recentlyused:/{ort}\"")) else { continue }; let Some(e) = neu[i..].find(ENDE).map(|e| i + e + ENDE.len()) else { continue }; let a = neu[..i].trim_end_matches([' ', '\t']).len(); let e = if neu[e..].starts_with('\n') { e + 1 } else { e }; neu.replace_range(a..e, "") }
    if !neu.contains("<withRecentlyUsed>") && let Some(i) = neu.rfind("</xbel>") { const DA: &str = "<withRecentlyUsed>true</withRecentlyUsed>"; match neu.find("<kde_places_version>") { Some(k) => neu.insert_str(k, DA), None => neu.insert_str(i, &format!(" <info>\n  <metadata owner=\"http://www.kde.org\">\n   {DA}\n  </metadata>\n </info>\n")) } } neu
}
fn adresse(p: &Path) -> String { p.to_string_lossy().bytes().fold("file://".into(), |s, b| if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) { s + &(b as char).to_string() } else { s + &format!("%{b:02X}") }) }
/// Sprache wie bei gettext: LC_ALL vor LC_MESSAGES vor LANG
pub fn sprache() -> String { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|w| !w.is_empty()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn arbeitsplatz_einmal() {
        let h = std::env::temp_dir().join(format!("suissetux-platz-{}", std::process::id())); let _ = fs::remove_dir_all(&h); fs::create_dir_all(&h).unwrap(); let p = h.join("user-places.xbel"); let l = || fs::read_to_string(&p).unwrap();
        arbeitsplatz(&h, "de_CH.UTF-8").unwrap(); assert!(l().contains("arbeitsplatz:/") && l().contains("<title>Arbeitsplatz</title>")); arbeitsplatz(&h, "fr_CH.UTF-8").unwrap(); assert!(l().contains("<title>Poste de travail</title>")); assert_eq!(l().matches("arbeitsplatz:/").count(), 1);
        fs::write(&p, l().replace("Poste de travail", "Mein PC")).unwrap(); arbeitsplatz(&h, "de").unwrap(); assert!(l().contains("Mein PC"));
        // Entfernt bleibt entfernt
        fs::write(&p, "<xbel>\n <bookmark href=\"file:///x\">\n </bookmark>\n</xbel>\n").unwrap(); arbeitsplatz(&h, "de").unwrap(); assert!(!l().contains("arbeitsplatz")); fs::remove_dir_all(h.join("suissetux")).unwrap();
        arbeitsplatz(&h, "").unwrap(); assert!(l().starts_with("<xbel>\n <bookmark href=\"arbeitsplatz:/\">\n  <title>Computer</title>") && l().ends_with(" </bookmark>\n <bookmark href=\"file:///x\">\n </bookmark>\n</xbel>\n")); fs::remove_dir_all(&h).unwrap();
    }
    #[test] fn zuletzt_einmal_weg() {
        let h = std::env::temp_dir().join(format!("suissetux-zuletzt-{}", std::process::id())); let _ = fs::remove_dir_all(&h); fs::create_dir_all(&h).unwrap(); let p = h.join("user-places.xbel"); let l = || fs::read_to_string(&p).unwrap();
        ohne_zuletzt(&h).unwrap(); assert!(!p.exists()); arbeitsplatz(&h, "de").unwrap(); ohne_zuletzt(&h).unwrap(); assert!(l().contains("arbeitsplatz:/") && l().contains("<withRecentlyUsed>true") && l().ends_with(" </info>\n</xbel>\n")); let fertig = l(); ohne_zuletzt(&h).unwrap(); assert_eq!(l(), fertig); fs::remove_dir_all(&h).unwrap();
        let b = |o: &str| format!(" <bookmark href=\"{o}\">\n  <title>x</title>\n </bookmark>\n"); let voll = format!("<xbel>\n{}{}{}{}</xbel>\n", b("file:///a"), b("recentlyused:/files"), b("recentlyused:/locations"), " <info><withRecentlyUsed>true</withRecentlyUsed></info>\n");
        assert_eq!(zuletzt_weg(&voll), format!("<xbel>\n{} <info><withRecentlyUsed>true</withRecentlyUsed></info>\n</xbel>\n", b("file:///a"))); assert_eq!(zuletzt_weg("kaputt"), "kaputt");
    }
    #[test] fn ordner() {
        let h = std::env::temp_dir().join(format!("suissetux-ordner-{}", std::process::id())); let _ = fs::remove_dir_all(&h); let k = h.join(".config"); fs::create_dir_all(&h).unwrap();
        anlegen(&h, &k, "").unwrap(); anlegen(&h, &k, "C").unwrap(); assert!(!k.exists());
        anlegen(&h, &k, "de_CH.UTF-8").unwrap(); let t = fs::read_to_string(k.join("user-dirs.dirs")).unwrap(); assert!(t.contains("XDG_PICTURES_DIR=\"$HOME/Bilder\"") && h.join("Öffentlich").is_dir()); assert_eq!(fs::read_to_string(k.join("user-dirs.locale")).unwrap(), "de_CH");
        // Sprachwechsel: Leere und der Vorlagenordner ziehen um, gefüllte und eigene bleiben
        fs::write(h.join("Dokumente/a.txt"), "a").unwrap(); fs::write(h.join("Vorlagen/b.txt"), "b").unwrap(); fs::create_dir(h.join("Fotos")).unwrap(); let f = k.join("user-dirs.dirs"); fs::write(&f, t.replace("$HOME/Bilder", "$HOME/Fotos")).unwrap();
        let o = h.join(".local"); fs::create_dir(&o).unwrap(); let x = |n: &str| format!("<bookmark href=\"{}\">", adresse(&h.join(n))); fs::write(o.join("user-places.xbel"), ["Downloads", "Dokumente", "Videos", "Fremd"].map(x).join("\n")).unwrap();
        std::os::unix::fs::symlink(h.join("Videos"), h.join("Schreibtisch/Filme")).unwrap(); anlegen(&h, &k, "fr_CH.UTF-8").unwrap(); seitenleiste(&h, &k, &o).unwrap(); let t = fs::read_to_string(&f).unwrap();
        for (n, w) in [("DESKTOP", "Schreibtisch"), ("DOWNLOAD", "Téléchargements"), ("TEMPLATES", "Modèles"), ("DOCUMENTS", "Dokumente"), ("PICTURES", "Fotos"), ("VIDEOS", "Vidéos")] { assert!(t.contains(&format!("XDG_{n}_DIR=\"$HOME/{w}\"")) && h.join(w).is_dir(), "{n}: {t}") }
        assert!(h.join("Modèles/b.txt").is_file() && h.join("Dokumente/a.txt").is_file() && !h.join("Documents").exists()); assert_eq!(fs::read_link(h.join("Schreibtisch/Filme")).unwrap(), h.join("Vidéos")); fs::remove_file(h.join("Schreibtisch/Filme")).unwrap();
        assert_eq!(fs::read_to_string(o.join("user-places.xbel")).unwrap(), ["Téléchargements", "Dokumente", "Vidéos", "Fremd"].map(x).join("\n")); assert!(adresse(&h.join("Vidéos")).ends_with("Vid%C3%A9os"));
        // Besteht der neue Name schon, wird nichts überschrieben; ein Abbruch nach dem Umbenennen holt sich ein
        fs::create_dir(h.join("Musica")).unwrap(); fs::rename(h.join("Schreibtisch"), h.join("Scrivania")).unwrap(); anlegen(&h, &k, "it_CH.UTF-8").unwrap(); let t = fs::read_to_string(&f).unwrap(); assert!(t.contains("$HOME/Musique\"") && t.contains("$HOME/Scrivania\"") && h.join("Musique").is_dir());
        anlegen(&h, &k, "en_GB.UTF-8").unwrap(); assert!(h.join("Templates/b.txt").is_file() && h.join("Desktop").is_dir()); anlegen(&h, &k, "de_CH.UTF-8").unwrap(); assert!(h.join("Vorlagen/b.txt").is_file() && h.join("Schreibtisch").is_dir()); fs::remove_dir_all(&h).unwrap();
    }
}
