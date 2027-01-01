// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-worte: Schweizer Schreibweise und eigene Worte in den Texten der KDE-Programme.
//!
//! An den Dateien von Debian ändert sich nichts. gettext, KDE und Qt fragen für „Deutsch (Schweiz)“ zuerst nach `de_CH` und erst dann nach `de`. Genau dort legt dieses
//! Programm Kataloge ab: bei gettext und KDE nur mit den Texten, die anders lauten (alles Übrige kommt weiter aus `de`), bei Qt mit der ganzen Datei.
//! Das Paket ruft es beim Einbau auf und dpkg nach jedem Update eines Programms mit deutschen Texten (`DEBIAN/triggers`). Die Kataloge sind dadurch immer aktuell.
//!
//!   suissetux-worte            Kataloge neu erzeugen, überzählige löschen
//!   suissetux-worte weg        alle wieder löschen
//!   --wurzel <ordner>          anderes System als das laufende
mod laufwerke; mod mo; mod qm; mod worte;
use std::{collections::{BTreeMap, BTreeSet}, io, path::{Path, PathBuf}};
use worte::{GEBIETE, SPRACHEN, WORTE, Wort, schweizer};
const LISTE: &str = "var/lib/suissetux/worte.liste";

/// Alle eigenen Worte
fn worte() -> impl Iterator<Item = &'static Wort> { WORTE.iter().chain(laufwerke::LAUFWERKE) }
/// Dateien eines Ordners mit dieser Endung; kein Ordner heisst: nichts da
fn dateien(o: &Path, endung: &str) -> Vec<(String, PathBuf)> { let mut v: Vec<_> = std::fs::read_dir(o).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; Some((n.strip_suffix(endung)?.to_string(), e.path())) }).collect(); v.sort(); v }
const HAUPT: &str = "usr/share/locale";
const KAPSEL: &str = "opt/suissetux-kwin";
/// Unser KWin bringt eigene Kataloge mit und liest nur diese: je Fassung ein Ordner
fn kapseln(w: &Path) -> Vec<String> { let mut v: Vec<_> = std::fs::read_dir(w.join(KAPSEL)).into_iter().flatten().flatten().filter(|e| e.path().join("share/locale/de").is_dir()).filter_map(|e| Some(format!("{KAPSEL}/{}", e.file_name().to_str()?))).collect(); v.sort(); v }
/// Alle Kataloge, die es geben soll: Pfad unter der Wurzel und Inhalt
fn erzeugen(w: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut aus = BTreeMap::new(); let kapseln = kapseln(w);
    for k in &kapseln {
        // Namen der Tasten („Bild auf“) stehen in den Katalogen von Qt; die liefert die Kapsel nicht mit
        for s in SPRACHEN { if let Ok(b) = std::fs::read(w.join(format!("usr/share/qt6/translations/qtbase_{s}.qm"))) { aus.insert(format!("{k}/translations/qtbase_{s}.qm").into(), b); } }
        for (gebiet, _) in GEBIETE.iter().filter(|g| g.1) { let s = gebiet.split('_').next().unwrap_or_default(); if let Some(b) = std::fs::read(w.join(format!("usr/share/qt6/translations/qtbase_{s}.qm"))).ok().and_then(|b| qm::umschreiben(&b, s, gebiet, &schweizer)) { aus.insert(format!("{k}/translations/qtbase_{gebiet}.qm").into(), b); } }
    }
    for wo in std::iter::once(HAUPT.to_string()).chain(kapseln.iter().map(|k| format!("{k}/share/locale"))) { for (i, sprache) in SPRACHEN.iter().enumerate() {
        let gebiete: Vec<_> = GEBIETE.iter().filter(|g| g.0.starts_with(sprache)).collect(); let ss = gebiete.iter().any(|g| g.1); let mut kataloge: BTreeMap<String, Vec<mo::Eintrag>> = BTreeMap::new();
        for (n, p) in dateien(&w.join(&wo).join(sprache).join("LC_MESSAGES"), ".mo") {
            if !(ss || worte().any(|x| x.katalog == n)) { continue } if let Some(e) = std::fs::read(&p).ok().and_then(|b| mo::lesen(&b)) { kataloge.insert(n, e); }
        }
        if wo == HAUPT && WORTE.iter().any(|x| kataloge.contains_key(x.katalog)) { for k in [worte::FEHLT, laufwerke::KATALOG] { kataloge.entry(k.into()).or_insert_with(|| vec![(vec![], b"Content-Type: text/plain; charset=UTF-8\n".into())]); } }
        for (n, alle) in &kataloge {
            // Nur UTF-8: Alles andere wäre beim Ersetzen kein „ß“
            if !mo::kopfzeile(alle, "Content-Type").is_some_and(|c| c.to_lowercase().contains("utf-8")) { continue }
            let mehrzahl = mo::kopfzeile(alle, "Plural-Forms").unwrap_or("nplurals=2; plural=n != 1;"); let eigene: BTreeMap<Vec<u8>, Vec<u8>> = worte().filter(|x| x.katalog == *n && !x.text[i].is_empty()).map(|x| (if x.zusammenhang.is_empty() { x.schluessel.into() } else { format!("{}\u{4}{}", x.zusammenhang, x.schluessel).into_bytes() }, x.text[i].as_bytes().to_vec())).collect();
            for (gebiet, ss) in &gebiete {
                let mut neu: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
                // Steht „ß“ schon im englischen Text, ist es ein Name
                if *ss { for (k, t) in alle.iter().filter(|(k, _)| !k.is_empty()) { if let (Ok(ks), Ok(ts)) = (std::str::from_utf8(k), std::str::from_utf8(t)) && ts.contains('ß') && !ks.contains('ß') { let s = schweizer(ts); if s != ts { neu.insert(k.clone(), s.into()); } } } }
                neu.extend(eigene.iter().map(|(k, t)| (k.clone(), t.clone()))); if neu.is_empty() { continue }
                neu.insert(vec![], format!("Project-Id-Version: SuisseTux\nMIME-Version: 1.0\nContent-Type: text/plain; charset=UTF-8\nContent-Transfer-Encoding: 8bit\nLanguage: {gebiet}\nPlural-Forms: {mehrzahl}\n").into());
                aus.insert(format!("{wo}/{gebiet}/LC_MESSAGES/{n}.mo").into(), mo::schreiben(&neu.into_iter().collect::<Vec<_>>()));
            }
        }
        for (gebiet, _) in gebiete.iter().filter(|g| g.1) {
            let mut qt = |von: &Path, ziel: PathBuf| if let Some(b) = std::fs::read(von).ok().and_then(|b| qm::umschreiben(&b, sprache, gebiet, &schweizer)) { aus.insert(ziel, b); };
            for (n, p) in dateien(&w.join(&wo).join(sprache).join("LC_MESSAGES"), ".qm") { qt(&p, format!("{wo}/{gebiet}/LC_MESSAGES/{n}.qm").into()) }
            if wo != HAUPT { continue }
            for o in ["usr/share/qt6/translations", "usr/share/qt5/translations"] { for (n, p) in dateien(&w.join(o), &format!("_{sprache}.qm")) { qt(&p, format!("{o}/{n}_{gebiet}.qm").into()) } }
        }
    } }
    aus
}
fn schreiben(p: &Path, b: &[u8]) -> io::Result<()> {
    if std::fs::read(p).is_ok_and(|alt| alt == b) { return Ok(()) } let o = p.parent().ok_or(io::ErrorKind::InvalidInput)?; std::fs::create_dir_all(o)?;
    // Laufende Programme haben den alten Katalog eingeblendet: nie hineinschreiben, immer austauschen
    let z = o.join(format!(".suissetux-worte-{}", std::process::id())); std::fs::write(&z, b).and_then(|_| std::fs::rename(&z, p)).inspect_err(|_| { let _ = std::fs::remove_file(&z); })
}
fn loeschen(w: &Path, p: &str) { let kapsel = p.starts_with(KAPSEL); let p = w.join(p); let _ = std::fs::remove_file(&p); for o in p.ancestors().skip(1).take(if kapsel { 5 } else { 2 }).filter(|o| !kapsel || o.starts_with(w.join(KAPSEL)) && *o != w.join(KAPSEL)) { if std::fs::remove_dir(o).is_err() { break } } }
fn abgleichen(w: &Path, soll: BTreeMap<PathBuf, Vec<u8>>) -> io::Result<usize> {
    let alt: BTreeSet<String> = std::fs::read_to_string(w.join(LISTE)).unwrap_or_default().lines().filter(|z| (z.starts_with("usr/share/") || z.starts_with("opt/suissetux-kwin/")) && !z.contains("..")).map(String::from).collect();
    // Was ein Paket selbst mitbringt, bleibt
    let neu: BTreeMap<String, Vec<u8>> = soll.into_iter().filter_map(|(p, b)| Some((p.to_str()?.to_string(), b))).filter(|(p, _)| alt.contains(p) || !w.join(p).exists()).collect();
    // Zuerst merken, dann schreiben: Bricht etwas ab, geht trotzdem alles wieder weg
    let alle: BTreeSet<&str> = alt.iter().map(String::as_str).chain(neu.keys().map(String::as_str)).collect(); let merken = |l: &mut dyn Iterator<Item = &str>| schreiben(&w.join(LISTE), l.map(|z| format!("{z}\n")).collect::<String>().as_bytes()); merken(&mut alle.into_iter())?;
    for p in alt.iter().filter(|p| !neu.contains_key(*p)) { loeschen(w, p) } let mut fehler = None; for (p, b) in &neu { if let Err(e) = schreiben(&w.join(p), b) { fehler = Some(e) } } if let Some(e) = fehler { return Err(e) }
    if neu.is_empty() { let _ = std::fs::remove_file(w.join(LISTE)); let _ = std::fs::remove_dir(w.join(LISTE).parent().unwrap()); } else { merken(&mut neu.keys().map(String::as_str))? } Ok(neu.len())
}
fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect(); let mut wurzel = PathBuf::from("/"); if let Some(i) = a.iter().position(|x| x == "--wurzel") { if i + 1 >= a.len() { eprintln!("--wurzel <ordner>"); std::process::exit(2) } wurzel = a.remove(i + 1).into(); a.remove(i); }
    let soll = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] { [] => erzeugen(&wurzel), ["weg"] => BTreeMap::new(), _ => { eprintln!("suissetux-worte [weg] [--wurzel <ordner>]"); std::process::exit(2) } };
    match abgleichen(&wurzel, soll) { Ok(n) => println!("{n} Kataloge"), Err(e) => { eprintln!("suissetux-worte: {e}"); std::process::exit(1) } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ablauf() {
        let w = std::env::temp_dir().join(format!("suissetux-worte-{}", std::process::id())); let de = w.join("usr/share/locale/de/LC_MESSAGES"); std::fs::create_dir_all(&de).unwrap(); let kopf = "Content-Type: text/plain; charset=UTF-8\nPlural-Forms: nplurals=2; plural=(n != 1);\n";
        let kat = |l: &[(&str, &str)]| mo::schreiben(&l.iter().map(|(a, b)| (a.as_bytes().to_vec(), b.as_bytes().to_vec())).collect::<Vec<_>>());
        std::fs::write(de.join("kio6.mo"), kat(&[("", kopf), ("@item\u{4}Remote", "Fremdgerät"), ("Size", "Größe"), ("Trash", "Papierkorb"), ("by Weiß", "von Weiß"), ("x\0y", "groß\0größer")])).unwrap(); std::fs::write(de.join("leer.mo"), kat(&[("", kopf), ("a", "b")])).unwrap();
        let lies = |p: &str| mo::lesen(&std::fs::read(w.join(p)).unwrap()).unwrap().into_iter().map(|(a, b)| (String::from_utf8(a).unwrap(), String::from_utf8(b).unwrap())).collect::<BTreeMap<_, _>>();
        abgleichen(&w, erzeugen(&w)).unwrap(); let ch = lies("usr/share/locale/de_CH/LC_MESSAGES/kio6.mo"); assert_eq!(ch["Size"], "Grösse"); assert_eq!(ch["@item\u{4}Remote"], "Netzwerk"); assert_eq!(ch["x\0y"], "gross\0grösser"); assert!(!ch.contains_key("Trash") && !ch.contains_key("by Weiß")); assert!(ch[""].contains("plural=(n != 1);"));
        let d = lies("usr/share/locale/de_DE/LC_MESSAGES/kio6.mo"); assert!(!d.contains_key("Size") && d["@item\u{4}Remote"] == "Netzwerk"); assert!(!w.join("usr/share/locale/de_CH/LC_MESSAGES/leer.mo").exists());
        // Das eigene KWin liest nur seine Kataloge; geht eine Fassung, bleibt kein leerer Ordner
        let k = w.join("opt/suissetux-kwin/1-1"); let kde = k.join("share/locale/de/LC_MESSAGES"); std::fs::create_dir_all(&kde).unwrap(); std::fs::write(kde.join("kwin.mo"), kat(&[("", kopf), ("&Close", "S&chließen")])).unwrap(); abgleichen(&w, erzeugen(&w)).unwrap();
        assert_eq!(lies("opt/suissetux-kwin/1-1/share/locale/de_CH/LC_MESSAGES/kwin.mo")["&Close"], "S&chliessen"); assert!(!w.join("opt/suissetux-kwin/1-1/share/locale/de_CH/LC_MESSAGES/udisks2.mo").exists() && lies("usr/share/locale/de_CH/LC_MESSAGES/kio6.mo")["Size"] == "Grösse");
        std::fs::remove_dir_all(k.join("share/locale/de")).unwrap(); abgleichen(&w, erzeugen(&w)).unwrap(); assert!(!k.exists() && w.join("opt/suissetux-kwin").exists());
        // Debian liefert für „Laufwerke“ nichts mit: Der Katalog entsteht allein aus unseren Worten
        assert_eq!(lies("usr/share/locale/de_CH/LC_MESSAGES/udisks2.mo")["disk-hdd\u{4}Hard Disk"], "Festplatte");
        // Fremdes bleibt, Überzähliges geht, am Schluss ist alles wie zuvor
        std::fs::write(w.join("usr/share/locale/de_CH/LC_MESSAGES/fremd.mo"), "x").unwrap(); std::fs::write(de.join("fremd.mo"), kat(&[("", kopf), ("a", "Straße")])).unwrap(); std::fs::remove_file(de.join("kio6.mo")).unwrap(); abgleichen(&w, erzeugen(&w)).unwrap(); assert!(!w.join("usr/share/locale/de_DE").exists()); assert_eq!(std::fs::read(w.join("usr/share/locale/de_CH/LC_MESSAGES/fremd.mo")).unwrap(), b"x");
        abgleichen(&w, BTreeMap::new()).unwrap(); assert!(!w.join("usr/share/locale/de_LI").exists() && !w.join("var/lib/suissetux").exists() && w.join("usr/share/locale/de_CH").exists()); std::fs::remove_dir_all(&w).unwrap();
    }
}
