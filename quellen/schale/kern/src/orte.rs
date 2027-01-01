// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Orte im Startmenü: dieselbe Liste wie links in Dolphin (`user-places.xbel`), dazu eingesteckte Laufwerke
use crate::laufwerk::Art;
use quick_xml::{Reader, events::Event};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ort { pub name: String, pub adresse: String, pub symbol: String }

pub fn adresse(p: &Path) -> String { use std::os::unix::ffi::OsStrExt; format!("file://{}", p.as_os_str().as_bytes().iter().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()) }
/// Nur lokale Ordner und übliche Netzwerkadressen
pub fn erlaubt(a: &str) -> bool { a.split_once(":/").is_some_and(|(s, _)| matches!(s, "file" | "smb" | "sftp" | "webdav" | "webdavs" | "nfs" | "davs" | "dav")) }
/// Eingabe des Benutzers: Adresse, voller Pfad oder `~/…`
pub fn aus_eingabe(e: &str) -> Option<String> { let e = e.trim(); if let Some(r) = e.strip_prefix('~') { return Some(adresse(&crate::heim_ordner().join(r.trim_start_matches('/')))) } if e.starts_with('/') { return Some(adresse(Path::new(e))) } (erlaubt(e) && !e.contains(char::is_whitespace)).then(|| e.to_string()) }
fn lesen(xml: &str) -> Vec<(Ort, bool)> {
    let mut r = Reader::from_str(xml); let (mut aus, mut offen, mut teil, mut weg) = (vec![], None::<Ort>, String::new(), false);
    loop { match r.read_event() {
        Ok(Event::Start(e) | Event::Empty(e)) => {
            let w = |n: &str| e.try_get_attribute(n).ok().flatten().and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()).map(|v| v.into_owned()); teil = e.local_name().as_ref().to_string();
            match teil.as_str() { "bookmark" => { offen = w("href").map(|a| Ort { adresse: a, ..Default::default() }); weg = false } "icon" => if let (Some(o), Some(n)) = (&mut offen, w("name")) { o.symbol = n }, _ => {} }
        }
        Ok(Event::Text(t)) => { let s = t.to_string(); if let Some(o) = &mut offen { if teil == "title" { o.name.push_str(&s) } else if teil == "IsHidden" { weg = s.trim() == "true" } } }
        Ok(Event::GeneralRef(g)) => if let Some(o) = &mut offen && teil == "title" { o.name.push_str(match g.to_string().as_str() { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", _ => "" }) },
        Ok(Event::End(e)) => { teil.clear(); if e.local_name().as_ref() == "bookmark" && let Some(o) = offen.take() { aus.push((o, weg)) } }
        Ok(Event::Eof) | Err(_) => break, _ => {}
    } }
    aus
}
/// Ordner in der Seitenleiste von Dolphin merken
pub fn merken(p: &Path) -> std::io::Result<()> {
    let d = crate::daten_ordner().join("user-places.xbel"); let t = std::fs::read_to_string(&d).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xbel>\n<xbel xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\">\n</xbel>\n".into()) } else { Err(e) })?;
    match ergaenzt(&t, p) { Some(n) => crate::sicher_schreiben(&d, &n), None => Ok(()) }
}
fn ergaenzt(t: &str, p: &Path) -> Option<String> {
    let a = adresse(p); if lesen(t).iter().any(|(o, _)| o.adresse.trim_end_matches('/') == a) { return None } let i = t.rfind("</xbel>")?; let fest = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"); let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
    Some(format!("{} <bookmark href=\"{}\">\n  <title>{}</title>\n  <info>\n   <metadata owner=\"http://freedesktop.org\">\n    <bookmark:icon name=\"inode-directory\"/>\n   </metadata>\n  </info>\n </bookmark>\n{}", &t[..i], fest(&a), fest(&n), &t[i..]))
}
/// KDE Connect trägt ein Handy ein, solange es verbunden ist. Geht vorher der PC aus oder der Dienst zu Ende, bliebe es für immer stehen, in Dolphin und im Startmenü. `da`: Diese sind verbunden und bleiben.
pub fn handys_weg(da: &[&str]) -> std::io::Result<()> { let d = crate::daten_ordner().join("user-places.xbel"); match std::fs::read_to_string(&d) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), r => match ohne_handys(&r?, da) { Some(n) => crate::sicher_schreiben(&d, &n), None => Ok(()) } } }
fn ohne_handys(t: &str, da: &[&str]) -> Option<String> {
    const KOPF: &str = "<bookmark href=\"kdeconnect://"; const ENDE: &str = "</bookmark>"; let (mut neu, mut rest) = (String::with_capacity(t.len()), t);
    while let Some(i) = rest.find(KOPF) {
        let k = rest[i + KOPF.len()..].split(['/', '"']).next().unwrap_or(""); let Some(e) = rest[i..].find(ENDE).map(|e| i + e + ENDE.len()) else { break };
        if da.contains(&k) { neu.push_str(&rest[..e]); rest = &rest[e..]; continue }
        // Mit der ganzen Zeile, samt Einzug und Umbruch
        neu.push_str(rest[..i].trim_end_matches([' ', '\t'])); rest = rest[e..].strip_prefix('\n').unwrap_or(&rest[e..]);
    } neu.push_str(rest); (neu != t).then_some(neu)
}
/// Ordner aus `user-dirs.dirs`, z. B. „DOWNLOAD“; nur, wenn es ihn gibt
pub fn benutzerordner(name: &str) -> Option<PathBuf> {
    let t = std::fs::read_to_string(crate::konfig_ordner().join("user-dirs.dirs")).unwrap_or_default(); let k = format!("XDG_{name}_DIR="); let w = t.lines().find_map(|z| z.trim().strip_prefix(&k))?.trim_matches('"');
    let p = match w.strip_prefix("$HOME") { Some(r) => crate::heim_ordner().join(r.trim_start_matches('/')), None => PathBuf::from(w) }; (p != crate::heim_ordner() && p.is_dir()).then_some(p)
}
/// KDE speichert seine festen Orte englisch
fn name(o: &str) -> String { crate::t(match o { "Home" => "Persönlich", "Desktop" => "Desktop", "Documents" => "Dokumente", "Downloads" => "Downloads", "Music" => "Musik", "Pictures" => "Bilder", "Videos" => "Videos", "Network" => "Netzwerk", "Trash" => "Papierkorb", _ => return o.into() }).into() }
fn vorgabe() -> Vec<Ort> {
    let o = |n: &str, a: String, s: &str| Ort { name: name(n), adresse: a, symbol: s.into() }; let mut v = vec![o("Home", adresse(&crate::heim_ordner()), "user-home")];
    for (k, n, s) in [("DESKTOP", "Desktop", "user-desktop"), ("DOCUMENTS", "Documents", "folder-documents"), ("DOWNLOAD", "Downloads", "folder-downloads"), ("PICTURES", "Pictures", "folder-pictures"), ("MUSIC", "Music", "folder-music"), ("VIDEOS", "Videos", "folder-videos")] { if let Some(p) = benutzerordner(k) { v.push(o(n, adresse(&p), s)) } }
    v.push(o("Network", "remote:/".into(), "folder-network")); v.push(o("Trash", "trash:/".into(), "user-trash")); v
}
/// Eingehängte Laufwerke unter /media und /run/media
pub fn laufwerke() -> Vec<Ort> { laufwerke_aus(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default()) }
fn entfluchtet(p: &str) -> String { p.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\") }
/// Gerät hinter einem Einhängepunkt, z. B. `/dev/sdb1`
pub fn geraet(punkt: &Path) -> Option<String> { let t = std::fs::read_to_string("/proc/self/mounts").ok()?; t.lines().filter_map(|z| { let mut w = z.split(' '); let g = w.next()?; (Path::new(&entfluchtet(w.next()?)) == punkt && g.starts_with("/dev/")).then(|| g.to_string()) }).last() }
/// Lange Kennung statt Name: So heisst der Ordner, wenn das Laufwerk keinen Namen hat
fn namenlos(n: &str) -> bool { n.chars().all(|c| c.is_ascii_hexdigit() || c == '-') && (n.len() == 36 || n.len() == 9 && n.as_bytes()[4] == b'-' || n.len() == 16) }
fn groesse(byte: u64) -> String { let g = byte as f64 / 1e9; if g >= 1000.0 { format!("{:.1} TB", g / 1000.0) } else if g >= 10.0 { format!("{g:.0} GB") } else if g >= 1.0 { format!("{g:.1} GB") } else { format!("{:.0} MB", g * 1000.0) } }
fn geraetegroesse(g: &str) -> Option<u64> { let n = std::fs::canonicalize(g).ok()?; std::fs::read_to_string(Path::new("/sys/class/block").join(n.file_name()?).join("size")).ok()?.trim().parse::<u64>().ok().map(|s| s * 512) }
fn modell(p: &Path) -> Option<String> { std::fs::read_to_string(p.join("device/model")).ok().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()) }
/// „USB-Stick“, „Externe SSD“ und so weiter, dazu der Name
fn laufwerksname(n: &str, art: Art, modell: Option<String>, byte: Option<u64>) -> String {
    match (namenlos(n), art) { (false, _) => art.benannt(n), (true, Art::Innen) => match byte { Some(b) => crate::tf("Laufwerk mit {}", &groesse(b)), None => crate::t("Laufwerk").into() }, (true, _) => art.benannt(&modell.or_else(|| byte.map(groesse)).unwrap_or_default()) }
}
/// Ein Laufwerk in „Arbeitsplatz“. Ohne `adresse` ist es noch nicht eingehängt (oder verschlüsselt); `geraet` ist sein Name beim Kern, z. B. „sdb1“
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laufwerk { pub geraet: String, pub name: String, pub symbol: String, pub adresse: Option<String>, pub angabe: String, pub byte: u64 }
/// Alle Laufwerke des Rechners, das System zuerst; was nur dem Start dient, bleibt weg
pub fn uebersicht() -> Vec<Laufwerk> {
    let o = std::process::Command::new("lsblk").args(["-J", "-b", "-l", "-o", "PATH,KNAME,PKNAME,TYPE,FSTYPE,LABEL,PARTTYPENAME,SIZE,FSAVAIL,FSSIZE,MOUNTPOINTS"]).env("LC_ALL", "C.UTF-8").output();
    uebersicht_aus(&o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(), |p| crate::laufwerk::stamm(p).map(|s| (crate::laufwerk::art(&s), modell(&s))).unwrap_or_default())
}
fn uebersicht_aus(json: &str, art: impl Fn(&str) -> (Art, Option<String>)) -> Vec<Laufwerk> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] }; let leer = vec![]; let alle = j["blockdevices"].as_array().unwrap_or(&leer); let mut aus: Vec<(u8, Laufwerk)> = vec![];
    for d in alle {
        let s = |k: &str| d[k].as_str().unwrap_or(""); let z = |k: &str| d[k].as_u64().or_else(|| d[k].as_str()?.parse().ok()); let fs = s("fstype"); let (kn, label) = (s("kname"), s("label"));
        if ["", "swap", "LVM2_member", "linux_raid_member", "zfs_member", "bcache"].contains(&fs) || label == "VTOYEFI" { continue }
        if ["EFI System", "Microsoft reserved", "Windows recovery environment", "Windows RE", "BIOS boot", "Linux swap"].contains(&s("parttypename")) { continue }
        // Ein verschlüsselter Bereich, der offen ist, steht mit seinem Inhalt in der Liste
        if fs == "crypto_LUKS" && alle.iter().any(|a| a["pkname"].as_str() == Some(kn)) { continue }
        let punkte: Vec<&str> = d["mountpoints"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).collect(); if punkte.iter().any(|p| *p == "[SWAP]" || *p == "/boot" || p.starts_with("/boot/") || p.starts_with("/snap/")) || s("type") == "loop" && punkte.is_empty() { continue }
        let system = punkte.contains(&"/"); let p = if system { Some("/") } else { punkte.iter().min_by_key(|p| p.len()).copied() }; let (a, m) = art(s("path")); let byte = z("fssize").or(z("size")).unwrap_or(0);
        let name = if system { "System".into() } else { let n = if label.is_empty() { p.and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { label.into() }; laufwerksname(&n, a, m, z("size")) };
        let angabe = match (p, z("fsavail")) { (Some(_), Some(f)) => crate::t("{} frei von {}").replacen("{}", &groesse(f), 1).replacen("{}", &groesse(byte), 1), (Some(_), None) => groesse(byte), _ => crate::tf("{}, nicht geöffnet", &groesse(byte)) };
        aus.push((if system { 0 } else if a == Art::Innen { 1 } else { 2 }, Laufwerk { geraet: kn.into(), name, symbol: if system { "drive-harddisk-root" } else { a.symbol() }.into(), adresse: p.map(|p| adresse(Path::new(p))), angabe, byte }));
    }
    aus.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name))); aus.into_iter().map(|a| a.1).collect()
}
/// So heisst ein eingehängtes Laufwerk überall in der Oberfläche
pub fn anzeigename(punkt: &Path) -> String { let a = adresse(punkt); laufwerke().into_iter().find(|l| l.adresse == a).map(|l| l.name).unwrap_or_else(|| punkt.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) }
fn laufwerke_aus(t: &str) -> Vec<Ort> {
    t.lines().filter_map(|z| {
        let mut w = z.split(' '); let g = w.next()?; let p = entfluchtet(w.next()?); if !(p.starts_with("/media/") || p.starts_with("/run/media/") || p.starts_with("/mnt/")) { return None }
        let n = Path::new(&p).file_name()?.to_string_lossy().into_owned(); if n == "VTOYEFI" { return None } // Startbereich eines Ventoy-Sticks, darin gibt es nichts zu öffnen
        let s = crate::laufwerk::stamm(g); let art = s.as_deref().map(crate::laufwerk::art).unwrap_or_default(); let n = laufwerksname(&n, art, s.as_deref().and_then(modell), geraetegroesse(g)); Some(Ort { name: n, adresse: adresse(Path::new(&p)), symbol: art.symbol().into() })
    }).collect()
}
pub fn alle() -> Vec<Ort> {
    let x = std::fs::read_to_string(crate::daten_ordner().join("user-places.xbel")).unwrap_or_default(); let mut v = gewaehlt(&x, vorgabe);
    for l in laufwerke() { if !v.iter().any(|o| o.adresse.trim_end_matches('/') == l.adresse) { v.push(l) } } v
}
/// Die üblichen Orte schreibt erst KDE hinein, wenn Dolphin zum ersten Mal läuft (erkennbar an `kde_places_version`). Bis dahin stehen dort nur unsere eigenen: Die Vorgabe kommt dazu, sonst fehlten sie beim ersten Öffnen des Startmenüs
fn gewaehlt(x: &str, vorgabe: impl Fn() -> Vec<Ort>) -> Vec<Ort> {
    let mut v: Vec<Ort> = lesen(x).into_iter().filter(|(o, weg)| !weg && !o.name.is_empty() && !["recentlyused:", "timeline:", "search:", "baloosearch:", "tags:"].iter().any(|s| o.adresse.starts_with(s))).map(|(o, _)| Ort { name: name(&o.name), ..o }).collect();
    if v.is_empty() || !x.contains("kde_places_version") { for o in vorgabe() { if !v.iter().any(|a| a.adresse.trim_end_matches('/') == o.adresse.trim_end_matches('/')) { v.push(o) } } } v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn orte_vor_dem_ersten_dolphin() {
        let o = |a: &str| Ort { name: a.into(), adresse: a.into(), symbol: String::new() }; let v = || vec![o("file:///home/a"), o("trash:/")]; let b = |a: &str| format!(" <bookmark href=\"{a}\">\n  <title>{a}</title>\n </bookmark>\n"); let n = |x: &str| gewaehlt(x, v).into_iter().map(|o| o.adresse).collect::<Vec<_>>();
        assert_eq!(n(""), ["file:///home/a", "trash:/"]); assert_eq!(n(&format!("<xbel>\n{}</xbel>", b("arbeitsplatz:/"))), ["arbeitsplatz:/", "file:///home/a", "trash:/"]);
        // KDE hat die Liste schon gefüllt: Was der Benutzer dort entfernt hat, kommt nicht zurück
        assert_eq!(n(&format!("<xbel>\n{}<kde_places_version>4</kde_places_version></xbel>", b("arbeitsplatz:/"))), ["arbeitsplatz:/"]);
    }
    #[test] fn handys_verschwinden() {
        let h = |k: &str| format!(" <bookmark href=\"kdeconnect://{k}/\">\n  <title>{k}</title>\n </bookmark>\n"); let o = " <bookmark href=\"file:///x\">\n  <title>kdeconnect://</title>\n </bookmark>\n"; let t = format!("<xbel>\n{}{o}{}</xbel>\n", h("a1"), h("b2"));
        assert_eq!(ohne_handys(&t, &[]).unwrap(), format!("<xbel>\n{o}</xbel>\n")); assert_eq!(ohne_handys(&t, &["b2"]).unwrap(), format!("<xbel>\n{o}{}</xbel>\n", h("b2"))); assert!(ohne_handys(&t, &["a1", "b2"]).is_none() && ohne_handys("<xbel>\n</xbel>\n", &[]).is_none()); assert!(ohne_handys("<bookmark href=\"kdeconnect://a1/\">", &[]).is_none(), "beschädigt: nichts tun");
    }
    #[test] fn arbeitsplatz() {
        let g = |p: &str, k: &str, pk: &str, typ: &str, fs: &str, l: &str, pt: &str, m: &str| format!(r#"{{"path":"{p}","kname":"{k}","pkname":"{pk}","type":"{typ}","fstype":"{fs}","label":"{l}","parttypename":"{pt}","size":2000000000000,"fsavail":{},"fssize":{},"mountpoints":[{m}]}}"#, if m.is_empty() { "null" } else { "\"500000000000\"" }, if m.is_empty() { "null" } else { "1900000000000" });
        let j = format!(r#"{{"blockdevices":[{}]}}"#, [g("/dev/sda", "sda", "", "disk", "", "", "", ""), g("/dev/sda1", "sda1", "sda", "part", "vfat", "", "EFI System", r#""/boot/efi""#), g("/dev/sda2", "sda2", "sda", "part", "ext4", "boot", "Linux filesystem", r#""/boot""#), g("/dev/sda3", "sda3", "sda", "part", "crypto_LUKS", "", "Linux filesystem", ""), g("/dev/mapper/wurzel", "dm-0", "sda3", "crypt", "ext4", "", "", r#""/timeshift","/""#),
            g("/dev/sdb1", "sdb1", "sdb", "part", "ntfs", "Daten", "Microsoft basic data", ""), g("/dev/sdc1", "sdc1", "sdc", "part", "crypto_LUKS", "", "Linux filesystem", ""), g("/dev/sdd1", "sdd1", "sdd", "part", "exfat", "", "", r#""/run/media/ich/A B""#), g("/dev/loop1", "loop1", "", "loop", "squashfs", "", "", r#""/snap/x/1""#), g("/dev/sde1", "sde1", "sde", "part", "swap", "", "", "")].join(","));
        let v = uebersicht_aus(&j, |p| if p == "/dev/sdd1" { (Art::Stick, None) } else { (Art::Innen, None) });
        let k: Vec<(&str, &str, Option<&str>, &str)> = v.iter().map(|l| (l.geraet.as_str(), l.name.as_str(), l.adresse.as_deref(), l.angabe.as_str())).collect();
        assert_eq!(k, [("dm-0", "System", Some("file:///"), "500 GB frei von 1.9 TB"), ("sdb1", "Daten", None, "2.0 TB, nicht geöffnet"), ("sdc1", "Laufwerk", None, "2.0 TB, nicht geöffnet"), ("sdd1", "USB-Stick A B", Some("file:///run/media/ich/A%20B"), "500 GB frei von 1.9 TB")]);
        assert!(uebersicht_aus("", |_| Default::default()).is_empty());
    }
    #[test] fn dolphin_liste() {
        let x = r#"<?xml version="1.0"?><xbel xmlns:bookmark="x"><info><metadata owner="k"><kde_places_version>4</kde_places_version></metadata></info><bookmark href="file:///home/a"><title>Home</title><info><metadata owner="http://freedesktop.org"><bookmark:icon name="user-home"/></metadata><metadata owner="http://www.kde.org"><ID>1</ID><isSystemItem>true</isSystemItem></metadata></info></bookmark><bookmark href="file:///srv"><title>A &amp; B</title><info><metadata><bookmark:icon name="folder"/></metadata><metadata><IsHidden>true</IsHidden></metadata></info></bookmark></xbel>"#;
        let v = lesen(x); assert_eq!(v, [(Ort { name: "Home".into(), adresse: "file:///home/a".into(), symbol: "user-home".into() }, false), (Ort { name: "A & B".into(), adresse: "file:///srv".into(), symbol: "folder".into() }, true)]); assert_eq!(name("Home"), "Persönlich"); assert_eq!(name("Projekte"), "Projekte");
    }
    #[test] fn seitenleiste() { let t = ergaenzt("<xbel xmlns:bookmark=\"x\">\n</xbel>\n", Path::new("/a/B & C")).unwrap(); let v = lesen(&t); assert_eq!((v[0].0.name.as_str(), v[0].0.adresse.as_str()), ("B & C", "file:///a/B%20%26%20C")); assert!(ergaenzt(&t, Path::new("/a/B & C")).is_none()); assert!(ergaenzt("kaputt", Path::new("/a")).is_none()); }
    #[test] fn adressen() { assert_eq!(adresse(Path::new("/a b/ü")), "file:///a%20b/%C3%BC"); assert_eq!(crate::zuletzt::pfad_aus_adresse(&adresse(Path::new("/a b/ü"))), Some("/a b/ü".into())); assert_eq!(aus_eingabe(" /srv "), Some("file:///srv".into())); assert_eq!(aus_eingabe("smb://nas/daten"), Some("smb://nas/daten".into())); for f in ["javascript:alert(1)", "http://x", "srv", "", "smb://a b"] { assert_eq!(aus_eingabe(f), None, "{f}") } }
    #[test] fn ohne_namen() { assert!(["99c4be68-0a51-4f0e-9d53-1c4f0f3b2a11", "1A2B-3C4D", "01D9A2B3C4D5E6F7"].iter().all(|n| namenlos(n))); assert!(["Daten", "Archiv SSD", "DEADBEEF", "2024-12", "Fotos-2024"].iter().all(|n| !namenlos(n))); assert_eq!([groesse(2_000_398_934_016), groesse(500_107_862_016), groesse(8_000_000_000), groesse(33_554_432)], ["2.0 TB", "500 GB", "8.0 GB", "34 MB"]); assert!(laufwerke_aus("/dev/sdb2 /media/a/VTOYEFI vfat rw 0 0\n").is_empty()); }
    #[test] fn namen_der_sticks() {
        let l = |n: &str, a, m: Option<&str>, b| laufwerksname(n, a, m.map(String::from), b); let ohne = "99c4be68-0a51-4f0e-9d53-1c4f0f3b2a11";
        assert_eq!([l("FOTOS", Art::Stick, Some("Ultra"), None), l("USB STICK", Art::Stick, None, None), l(ohne, Art::Ssd, Some("PSSD T5 EVO"), Some(2_000_398_934_016)), l("1A2B-3C4D", Art::Stick, None, Some(8_000_000_000)), l(ohne, Art::Festplatte, None, None), l(ohne, Art::Innen, Some("KINGSTON"), Some(2_000_398_934_016)), l("Daten", Art::Innen, None, None)], ["USB-Stick FOTOS", "USB STICK", "Externe SSD PSSD T5 EVO", "USB-Stick 8.0 GB", "Externe Festplatte", "Laufwerk mit 2.0 TB", "Daten"]);
    }
    #[test] fn sticks() { let v = laufwerke_aus("/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /media/anna/USB\\040STICK vfat rw 0 0\n"); assert_eq!(v.len(), 1); assert_eq!((v[0].name.as_str(), v[0].adresse.as_str()), ("USB STICK", "file:///media/anna/USB%20STICK")) }
}
