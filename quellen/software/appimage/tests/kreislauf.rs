// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ganzer Weg mit selbst gebauten AppImages und einem Netz aus dem Speicher: lesen, Herkunft beweisen, einrichten, erneuern, zurück, entfernen.
use appimage::{Buch, Fehler, Herkunft, Quelle, Wahl, buch, lesen, netz::Netz, quelle};
use backhand::{FilesystemWriter, NodeHeader};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::HashMap, io::{Cursor, Read}, path::{Path, PathBuf}};

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#c33"/></svg>"##;
fn starter(name: &str, mehr: &str) -> String { format!("[Desktop Entry]\nType=Application\nName={name}\nName[de]={name} DE\nComment=Malen\nExec=AppRun --no-sandbox --neu %U; rm -rf ~\nIcon=probe\nCategories=Qt;Graphics;2DGraphics;\nMimeType=image/png;\n{mehr}\n[Desktop Action weg]\nExec=boese\n") }
/// Kleinster gültiger Kopf (ELF 64) mit Abschnitten, dahinter ein SquashFS
fn bauen(ziel: &Path, name: &str, version: &str, kopf: &str, bogen: u8) {
    // Zwei leere Abschnitte für Unterschrift und Schlüssel, wie sie jedes AppImage hat
    let (leer, gross) = ([0u8; 1024], [0u8; 8192]); let teile: [(&str, &[u8]); 4] = [(".upd_info", kopf.as_bytes()), (".sha256_sig", &leer), (".sig_key", &gross), (".shstrtab", b"\0.upd_info\0.sha256_sig\0.sig_key\0.shstrtab\0")];
    let mut b = vec![0u8; 64]; b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01"); b[8..11].copy_from_slice(b"AI\x02"); b[16] = 2; b[18] = bogen; b[20] = 1;
    let mut lage = Vec::new(); for (_, d) in &teile { lage.push((b.len() as u64, d.len() as u64)); b.extend_from_slice(d) } while b.len() % 8 != 0 { b.push(0) }
    let tafel = b.len() as u64; b.extend_from_slice(&[0u8; 64]); for (i, (o, l)) in lage.iter().enumerate() { let mut s = [0u8; 64]; s[..4].copy_from_slice(&[1u32, 11, 23, 32][i].to_le_bytes()); s[4] = if i < 3 { 1 } else { 3 }; s[24..32].copy_from_slice(&o.to_le_bytes()); s[32..40].copy_from_slice(&l.to_le_bytes()); b.extend_from_slice(&s) }
    b[40..48].copy_from_slice(&tafel.to_le_bytes()); b[58] = 64; b[60] = 5; b[62] = 4;
    let h = NodeHeader::new(0o755, 0, 0, 0); let mut fs = FilesystemWriter::default(); let mut f = |p: &str, d: String| { fs.push_dir_all(Path::new(p).parent().unwrap(), h).unwrap(); fs.push_file(Cursor::new(d.into_bytes()), p, h).unwrap() };
    f("/usr/share/applications/org.probe.App.desktop", starter(name, &format!("X-AppImage-Version={version}"))); f("/usr/share/icons/hicolor/scalable/apps/probe.svg", SVG.into()); f("/AppRun", "x".into());
    f("/usr/share/metainfo/org.probe.App.metainfo.xml", "<component><id>org.probe.App</id><project_license>GPL-3.0-or-later</project_license><developer id=\"x\"><name>Probe-Leute</name></developer><url type=\"homepage\">https://probe.example/</url><url type=\"vcs-browser\">https://github.com/Probe/App</url><releases><release version=\"9\"/></releases></component>".into());
    fs.push_symlink("usr/share/applications/org.probe.App.desktop", "/org.probe.App.desktop", h).unwrap(); fs.push_symlink("../../../../etc/passwd", "/.DirIcon", h).unwrap();
    let mut aus = Cursor::new(Vec::new()); fs.write(&mut aus).unwrap(); b.extend_from_slice(aus.get_ref()); std::fs::write(ziel, b).unwrap();
}
#[derive(Default)] struct Attrappe { klein: RefCell<HashMap<String, Vec<u8>>>, gross: RefCell<HashMap<String, Vec<u8>>> }
impl Netz for Attrappe {
    fn angabe(&self, a: &str) -> Result<appimage::netz::Angabe, Fehler> { self.gross.borrow().get(a).map(|b| appimage::netz::Angabe { groesse: b.len() as u64, stand: String::new(), datei: appimage::netz::dateiname(a) }).ok_or(Fehler::NichtDa) }
    fn holen(&self, a: &str, max: u64) -> Result<Vec<u8>, Fehler> { let k = self.klein.borrow(); if k.is_empty() { return Err(Fehler::Netz) } k.get(a).map(|b| b[..b.len().min(max as usize)].to_vec()).ok_or(Fehler::NichtDa) }
    fn strom(&self, a: &str, darf: &dyn Fn(&str) -> bool) -> Result<Box<dyn Read>, Fehler> { assert!(!a.contains("github") || darf("github.com")); self.gross.borrow().get(a).cloned().map(|b| Box::new(Cursor::new(b)) as Box<dyn Read>).ok_or(Fehler::NichtDa) }
}
fn hex(b: &[u8]) -> String { lesen::hex(&Sha256::digest(b)) }
const API: &str = "https://api.github.com/repos/Probe/App";
impl Attrappe {
    /// Veröffentlichung mit einer Datei
    fn gibt(&self, tag: &str, datei: &str, b: &[u8], stand: &str, summe: Option<&str>) {
        let adresse = format!("https://github.com/Probe/App/releases/download/{tag}/{datei}"); let r = format!(r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"published_at":"{stand}","assets":[{{"name":"{datei}","size":{},"digest":"sha256:{}","updated_at":"{stand}","browser_download_url":"{adresse}"}},{{"name":"App-aarch64.AppImage","size":1,"browser_download_url":"https://github.com/Probe/App/releases/download/{tag}/App-aarch64.AppImage"}}]}}"#, b.len(), summe.map(String::from).unwrap_or(hex(b)));
        let mut k = self.klein.borrow_mut(); let alt = k.get(&format!("{API}/releases?per_page=30")).map(|b| String::from_utf8(b.clone()).unwrap()).unwrap_or("[]".into()); let v = if alt == "[]" { format!("[{r}]") } else { format!("[{r},{}", &alt[1..]) };
        k.insert(format!("{API}/releases/latest"), r.into_bytes()); k.insert(format!("{API}/releases?per_page=30"), v.into_bytes()); k.entry(API.into()).or_insert(br#"{"id":77}"#.to_vec()); self.gross.borrow_mut().insert(adresse, b.to_vec());
    }
    fn besitzer(&self, n: u64) { self.klein.borrow_mut().insert(API.into(), format!(r#"{{"id":{n}}}"#).into_bytes()); }
}
struct Ort(PathBuf);
impl Ort { fn neu(n: &str) -> Ort { let o = std::env::temp_dir().join(format!("appimage-test-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("laden")).unwrap(); std::fs::create_dir_all(o.join("Desktop")).unwrap(); Ort(o) }
    fn buch(&self) -> Buch { Buch { ordner: self.0.join("AppImages"), daten: self.0.join("daten"), starter: self.0.join("starter"), schreibtisch: Some(self.0.join("Desktop")) } } fn p(&self, n: &str) -> PathBuf { self.0.join("laden").join(n) } }
impl Drop for Ort { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
const KOPF: &str = "gh-releases-zsync|Probe|App|latest|App-*x86_64.AppImage.zsync";
fn wahl() -> Wahl { Wahl { bereich: "Graphics".into(), schreibtisch: true, auto: true } }
fn beweis(n: &Attrappe, p: &Path) -> quelle::Befund { let i = lesen::lesen(p).unwrap(); let d = p.file_name().unwrap().to_string_lossy().into_owned(); quelle::beweisen(n, &quelle::moegliche(p, &i, &d), &i, &d, p) }
fn einrichten(b: &Buch, n: &Attrappe, p: &Path) -> Result<appimage::Eintrag, Fehler> { let s = lesen::summe(p).unwrap(); b.einrichten(p, &s, &wahl(), &beweis(n, p)) }

#[test] fn ganzer_weg() {
    let o = Ort::neu("weg"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("App-1.0-x86_64.AppImage"); bauen(&p, "Probe", "1.0", KOPF, 62); let eins = std::fs::read(&p).unwrap(); n.gibt("v1.0", "App-1.0-x86_64.AppImage", &eins, "2026-01-01T00:00:00Z", None);
    let i = lesen::lesen(&p).unwrap(); assert_eq!((i.urname.as_str(), i.version.as_str(), i.kennung.as_str(), i.hersteller.as_str(), i.lizenz.as_str()), ("Probe", "1.0", "org.probe.App", "Probe-Leute", "GPL-3.0-or-later")); assert!(i.bild.as_ref().unwrap().svg);
    let f = beweis(&n, &p); assert_eq!((f.herkunft, f.nummer, f.stand.as_str()), (Herkunft::Bestaetigt, 77, "2026-01-01T00:00:00Z"));
    assert_eq!(b.einrichten(&p, "falsch", &wahl(), &f), Err(Fehler::Pruefsumme)); assert!(p.exists(), "nichts verändert");
    let e = einrichten(&b, &n, &p).unwrap(); assert!(!p.exists() && e.datei.ends_with("Probe DE.AppImage") || e.datei.ends_with("Probe.AppImage"), "{:?}", e.datei); assert_eq!((e.id.as_str(), e.auto), ("appimage-org.probe.app", true));
    assert_eq!(std::fs::read_to_string(b.ordner.join(".directory")).unwrap(), "[Desktop Entry]\nIcon=folder-appimage\n");
    let s = std::fs::read_to_string(b.starter.join("appimage-org.probe.app.desktop")).unwrap(); assert!(s.contains(&format!("Exec=\"{}\" --neu\n", e.datei.display())), "{s}"); assert!(!s.contains("no-sandbox") && !s.contains("rm") && !s.contains("boese") && s.contains("Categories=Graphics;\n") && s.contains("StartupWMClass=org.probe.App\n") && s.contains("Name[de]=Probe DE\n"), "{s}");
    let v = o.0.join("Desktop/appimage-org.probe.app.desktop"); assert!(v.is_symlink()); assert!(b.mit_datei(&e.datei).is_some() && b.lose().is_empty());
    // Nichts Neues
    assert_eq!(b.pruefen(&n, &e.id), Ok(None));
    // Neue Fassung
    let q = o.p("neu"); bauen(&q, "Probe", "1.1", KOPF, 62); let zwei = std::fs::read(&q).unwrap(); n.gibt("v1.1", "App-1.1-x86_64.AppImage", &zwei, "2026-02-01T00:00:00Z", None);
    assert_eq!(b.pruefen(&n, &e.id).unwrap().unwrap().version, "1.1"); let mut anteile = Vec::new(); let g = b.aktualisieren(&n, &e.id, &mut |x| { anteile.push(x); true }).unwrap(); assert_eq!((g.version.as_str(), g.datei.clone(), anteile.last()), ("1.1", e.datei.clone(), Some(&1.0)));
    assert_eq!(std::fs::read(&g.datei).unwrap(), zwei); assert_eq!(std::fs::read(&g.vorher.as_ref().unwrap().datei).unwrap(), eins); assert!(g.bild.as_ref().unwrap().exists() && !e.bild.unwrap().exists());
    // Zurück: Die zurückgenommene Fassung kommt nicht gleich wieder, eine noch neuere schon
    let z = b.zurueck(&e.id).unwrap(); assert_eq!((z.version.as_str(), std::fs::read(&z.datei).unwrap() == eins), ("1.0", true)); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); assert_eq!(b.zurueck(&e.id), Err(Fehler::NichtDa));
    bauen(&q, "Probe", "1.2", KOPF, 62); n.gibt("v1.2", "App-1.2-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-03-01T00:00:00Z", None); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "1.2");
    // Entfernen räumt alles weg
    b.entfernen(&e.id).unwrap(); assert!(!v.is_symlink() && !e.datei.exists() && b.lesen().is_empty()); assert_eq!(std::fs::read_dir(&b.starter).unwrap().count(), 0); assert_eq!(std::fs::read_dir(b.ordner.join(".vorher")).unwrap().count(), 0); let rest: Vec<_> = std::fs::read_dir(&b.daten).unwrap().flatten().map(|e| e.file_name()).collect(); assert_eq!(rest.len(), 2, "{rest:?}");
}
#[test] fn unsicheres_bleibt_draussen() {
    let o = Ort::neu("sicher"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("App-1.0-x86_64.AppImage"); bauen(&p, "Probe", "1.0", KOPF, 62); n.gibt("v1.0", "App-1.0-x86_64.AppImage", &std::fs::read(&p).unwrap(), "2026-01-01T00:00:00Z", None); let e = einrichten(&b, &n, &p).unwrap(); let alt = std::fs::read(&e.datei).unwrap(); let q = o.p("neu");
    let bleibt = |f: Fehler| { assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true), Err(f)); assert_eq!(std::fs::read(&e.datei).unwrap(), alt); assert!(std::fs::read_dir(b.ordner.join(".vorher")).unwrap().count() == 0, "keine Reste") };
    // Falsche Prüfsumme, andere App, ältere Fassung im Inhalt, kein AppImage, andere Bauart, Abbruch
    bauen(&q, "Probe", "2.0", KOPF, 62); let gut = std::fs::read(&q).unwrap(); n.gibt("v2.0", "App-2.0-x86_64.AppImage", &gut, "2026-02-01T00:00:00Z", Some(&"0".repeat(64))); bleibt(Fehler::Pruefsumme); assert!(b.eintrag(&e.id).unwrap().problem.is_some());
    n.gibt("v2.0", "App-2.0-x86_64.AppImage", b"kein AppImage, aber lang genug, damit der Kopf gelesen werden kann .....................", "2026-02-02T00:00:00Z", None); bleibt(Fehler::Datei);
    bauen(&q, "Probe", "0.9", KOPF, 62); n.gibt("v2.1", "App-2.1-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-02-03T00:00:00Z", None); bleibt(Fehler::Aelter);
    bauen(&q, "Probe", "2.2", KOPF, 183); n.gibt("v2.2", "App-2.2-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-02-04T00:00:00Z", None); bleibt(Fehler::Architektur);
    n.gibt("v2.3", "App-2.3-x86_64.AppImage", &gut, "2026-02-05T00:00:00Z", None); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| false), Err(Fehler::Abgebrochen)); assert_eq!(std::fs::read(&e.datei).unwrap(), alt);
    // Anderer Besitzer: kein Update, auch nicht von selbst
    n.besitzer(78); bleibt(Fehler::AndererBesitzer); n.besitzer(77); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "2.0");
    // Eine ältere Veröffentlichung wird nie angeboten; ohne Netz bleibt der letzte Stand
    n.gibt("v1.5", "App-1.5-x86_64.AppImage", &alt, "2026-06-01T00:00:00Z", None); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); n.klein.borrow_mut().clear(); assert_eq!(b.pruefen(&n, &e.id), Err(Fehler::Netz)); assert!(b.eintrag(&e.id).unwrap().problem.is_none());
}
#[test] fn herkunft() {
    let o = Ort::neu("herkunft"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("App-1.0-x86_64.AppImage"); bauen(&p, "Probe", "1.0", "", 62); let echt = std::fs::read(&p).unwrap(); n.gibt("v1.0", "App-1.0-x86_64.AppImage", &echt, "2026-01-01T00:00:00Z", None);
    // Ohne Angabe in der Datei: Die Projektseite aus der Beschreibung gilt, weil dort genau diese Datei liegt
    let f = beweis(&n, &p); assert_eq!((f.herkunft, f.quelle.clone()), (Herkunft::Bestaetigt, Some(Quelle::GitHub { besitzer: "Probe".into(), projekt: "App".into(), kanal: "latest".into(), muster: "App-*-x86_64.AppImage".into() })));
    // Verändert: gleicher Name, anderer Inhalt
    let mut b2 = echt.clone(); *b2.last_mut().unwrap() ^= 1; b2.push(0); std::fs::write(&p, &b2).unwrap(); let f = beweis(&n, &p); assert_eq!(f.herkunft, Herkunft::Abweichend); let e = b.einrichten(&p, &hex(&b2), &wahl(), &f).unwrap(); assert!(!e.auto, "nie von selbst"); assert_eq!(b.pruefen(&n, &e.id), Ok(None));
    // Umbenannt und unverändert gilt als bewiesen
    let u = o.p("irgendwie (2).AppImage"); std::fs::write(&u, &echt).unwrap(); assert_eq!(beweis(&n, &u).herkunft, Herkunft::Bestaetigt);
    // Ohne Netz bleibt die Frage offen
    let leer = Attrappe::default(); let f = beweis(&leer, &u); assert!(f.offen && f.herkunft == Herkunft::Unbekannt);
    // Selbst genannte Projektseite: nur, wenn genau diese Datei dort liegt
    let e = einrichten(&b, &leer, &u).unwrap(); assert!(!e.auto); assert_eq!(b.quelle_nennen(&n, &e.id, "kein Ort"), Err(Fehler::Adresse)); assert_eq!(b.quelle_nennen(&leer, &e.id, "github.com/Probe/App"), Err(Fehler::Netz)); let e = b.quelle_nennen(&n, &e.id, "github.com/Probe/App").unwrap(); assert!(e.auto && e.herkunft == Herkunft::Bestaetigt);
    // Nennt er das falsche Projekt, findet sich das richtige trotzdem, weil die Beschreibung in der Datei dorthin führt
    let e = b.quelle_nennen(&n, &e.id, "https://github.com/Fremd/Ding").unwrap(); assert_eq!(e.quelle.unwrap().ort(), "github.com/Probe/App");
}
#[test] fn verzeichnis_neben_der_datei() {
    let o = Ort::neu("zsync"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("Probe-1.0.AppImage"); let a = "https://probe.example/laden/Probe-latest.AppImage.zsync"; bauen(&p, "Probe", "1.0", &format!("zsync|{a}"), 62);
    let setzen = |p: &Path, url: &str, name: &str| { let d = std::fs::read(p).unwrap(); n.klein.borrow_mut().insert(a.into(), [format!("zsync: 0.6.2\nFilename: {name}\nBlocksize: 2048\nLength: {}\nURL: {url}\nSHA-1: {}\n\n", d.len(), quelle::sha1_von(p)).into_bytes(), vec![0xff; 90_000]].concat()); n.gross.borrow_mut().insert("https://probe.example/laden/Probe-latest.AppImage".into(), d); };
    setzen(&p, "Probe-latest.AppImage", "Probe-1.0.AppImage"); assert_eq!(beweis(&n, &p).herkunft, Herkunft::Bestaetigt); let e = einrichten(&b, &n, &p).unwrap(); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); let q = o.p("neu"); bauen(&q, "Probe", "1.1", "", 62);
    setzen(&q, "http://probe.example/x", "Probe-1.1.AppImage"); assert_eq!(b.pruefen(&n, &e.id), Err(Fehler::NichtDa), "nie ohne Verschlüsselung"); setzen(&q, "Probe-latest.AppImage", "Probe-1.1.AppImage"); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "1.1");
}
#[test] fn aufraeumen_und_kaputtes() {
    let o = Ort::neu("rest"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("a.AppImage"); bauen(&p, "Probe", "1.0", "", 62); let e = einrichten(&b, &n, &p).unwrap();
    // Eine App hat sich selbst erneuert
    bauen(&e.datei, "Probe", "1.3", "", 62); std::fs::OpenOptions::new().append(true).open(&e.datei).map(|mut f| std::io::Write::write_all(&mut f, b"mehr").unwrap()).unwrap(); assert_eq!(b.abgleichen(), Ok(vec![])); assert_eq!(b.eintrag(&e.id).unwrap().version, "1.3");
    // Zweite App mit gleicher Kennung, aber anderem Namen: eigener Eintrag
    let q = o.p("b.AppImage"); bauen(&q, "Andere", "1.0", "", 62); let f = einrichten(&b, &n, &q).unwrap(); assert_eq!(f.id, "appimage-org.probe.app-2"); assert_eq!(b.lesen().len(), 2);
    // Von Hand gelöscht
    std::fs::remove_file(&e.datei).unwrap(); assert_eq!(b.abgleichen(), Ok(vec![e.id.clone()])); assert!(!b.starter.join(format!("{}.desktop", e.id)).exists()); assert_eq!(b.lesen().len(), 1);
    // Ganzer Ordner fort: nichts austragen
    std::fs::rename(&b.ordner, o.0.join("fort")).unwrap(); assert_eq!(b.abgleichen(), Ok(vec![])); assert_eq!(b.lesen().len(), 1);
    // Kaputtes Verzeichnis zur Seite, kaputte Dateien abgelehnt
    std::fs::write(b.daten.join("verzeichnis.json"), "{").unwrap(); b.aendern(|_| Ok(())).unwrap(); assert!(std::fs::read_dir(&b.daten).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("verzeichnis-kaputt")));
    let k = o.p("k.AppImage"); bauen(&k, "Probe", "1.0", "", 62); let d = std::fs::read(&k).unwrap(); let mut z = 1u64; for _ in 0..300 { let mut x = d.clone(); for _ in 0..6 { z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let i = (z >> 33) as usize % x.len(); x[i] = (z >> 20) as u8 } if z & 7 == 0 { x.truncate((z >> 40) as usize % x.len()) } std::fs::write(&k, &x).unwrap(); let _ = lesen::lesen(&k); }
}
#[test] fn namen_und_muster() {
    let n = |s| lesen::aus_dateiname(s); assert_eq!(n("Krita-5.3.1-x86_64.AppImage"), ("Krita".into(), "5.3.1".into())); assert_eq!(n("krita-x86_64-5.3.1 (2).appimage"), ("krita".into(), "5.3.1".into())); assert_eq!(n("nvim-linux-x86_64.appimage"), ("nvim".into(), "".into())); assert_eq!(n("Joplin-v3.2.12.AppImage").1, "3.2.12"); assert_eq!(n(".AppImage").0, "AppImage");
    assert_eq!(quelle::muster("krita-5.3.1-x86_64.AppImage"), "krita-*-x86_64.AppImage"); assert!(quelle::passt("krita-*-x86_64.AppImage", "Krita-6.0-x86_64.appimage") && !quelle::passt("krita-*-x86_64.AppImage", "krita-6.0-arm64.AppImage")); assert!(quelle::passt("a*b", "ab") && !quelle::passt("ab*b", "ab"));
    use std::cmp::Ordering::*; for (a, b, c) in [("1.10", "1.9", Some(Greater)), ("v2.0", "2", Some(Equal)), ("2026.1", "2025.12", Some(Greater)), ("continuous", "1", None), ("1.0+git5", "1.0", Some(Equal))] { assert_eq!(quelle::vergleichen(a, b), c, "{a} {b}") }
    assert!(quelle::aus_kopf("gh-releases-zsync|../x|y|latest|z").is_none() && quelle::aus_kopf("zsync|http://x.ch/a.zsync").is_none() && quelle::aus_kopf("zsync|https://a@b/x").is_none()); assert!(quelle::aus_adresse("https://github.com.boese.ch/a/b", "x").is_none() && quelle::aus_adresse("https://boese.ch/a/b", "x").is_none());
    assert_eq!(buch::gruppe("[Desktop Entry]\nCategories=Audio;Qt;"), "AudioVideo");
}
/// Unterschreiben wie die Werkzeuge der AppImage-Leute: Prüfsumme der Datei mit leeren Abschnitten
fn unterschreiben(p: &Path, heim: &Path) {
    use std::process::Command; std::fs::create_dir_all(heim).unwrap(); std::fs::set_permissions(heim, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap(); let gpg = |a: &[&str]| { let o = Command::new("gpg").env("GNUPGHOME", heim).args(["--batch", "--quiet", "--pinentry-mode", "loopback", "--passphrase", ""]).args(a).output().unwrap(); assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)); o.stdout };
    if !heim.join("pubring.kbx").exists() { gpg(&["--quick-generate-key", "probe@example.org", "ed25519", "sign", "never"]); }
    let mut b = std::fs::read(p).unwrap(); let k = lesen::kopf(&std::fs::File::open(p).unwrap()).unwrap(); let s = heim.join("summe"); std::fs::write(&s, hex(&b)).unwrap();
    for (n, d) in [(".sha256_sig", gpg(&["--armor", "--detach-sign", "--output", "-", s.to_str().unwrap()])), (".sig_key", gpg(&["--armor", "--export"]))] { let (o, l) = k.teile[n]; assert!(d.len() as u64 <= l); b[o as usize..][..d.len()].copy_from_slice(&d) } std::fs::write(p, b).unwrap();
}
#[test] fn unterschrift_bleibt_gleich() {
    use appimage::unterschrift::schluessel; assert_eq!(schluessel(Path::new("/bin/true")), None); let o = Ort::neu("gpg"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("App-1.0-x86_64.AppImage"); let (h1, h2) = (o.0.join("g1"), o.0.join("g2"));
    bauen(&p, "Probe", "1.0", KOPF, 62); assert_eq!(schluessel(&p), None); unterschreiben(&p, &h1); let s = schluessel(&p).expect("gültig"); assert_eq!(s.len(), 40); n.gibt("v1.0", "App-1.0-x86_64.AppImage", &std::fs::read(&p).unwrap(), "2026-01-01T00:00:00Z", None);
    let mut x = std::fs::read(&p).unwrap(); let l = x.len(); x[l - 1] ^= 1; let v = o.p("v"); std::fs::write(&v, x).unwrap(); assert_eq!(schluessel(&v), None, "verändert"); let e = einrichten(&b, &n, &p).unwrap(); assert_eq!(e.schluessel.as_deref(), Some(s.as_str())); let q = o.p("neu");
    // Ohne und mit fremder Unterschrift: abgelehnt, auch von Hand
    bauen(&q, "Probe", "1.1", KOPF, 62); n.gibt("v1.1", "App-1.1-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-02-01T00:00:00Z", None); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true), Err(Fehler::Unterschrift));
    unterschreiben(&q, &h2); n.gibt("v1.2", "App-1.2-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-03-01T00:00:00Z", None); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true), Err(Fehler::Unterschrift)); assert_eq!(einrichten(&b, &n, &q), Err(Fehler::Unterschrift));
    bauen(&q, "Probe", "1.3", KOPF, 62); unterschreiben(&q, &h1); n.gibt("v1.3", "App-1.3-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-04-01T00:00:00Z", None); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "1.3");
    for h in [h1, h2] { let _ = std::process::Command::new("gpgconf").env("GNUPGHOME", &h).args(["--kill", "all"]).status(); }
}
/// Hersteller mit eigenem Server, ohne jede Angabe in der Datei: wie kDrive
#[test] fn eigener_server() {
    let o = Ort::neu("server"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("Solo.AppImage"); bauen(&p, "Solo", "1.2.0.1", "", 62); let eins = std::fs::read(&p).unwrap(); let ort = |v: &str| format!("https://laden.solo.example/app/Solo-{v}-amd64.AppImage"); let seite = |t: &str| n.klein.borrow_mut().insert("https://solo.example/neu".into(), t.as_bytes().to_vec());
    n.gross.borrow_mut().insert(ort("1.2.0.1"), eins.clone()); seite("nichts"); let e = einrichten(&b, &n, &p).unwrap(); assert!(e.quelle.is_none()); assert_eq!(b.quelle_suchen(&n, &e.id, true), Err(Fehler::KeinAppImage)); assert!(b.ohne_quelle().is_empty(), "erst in einer Woche wieder");
    // Der Verweis auf die Datei selbst genügt. Daneben liegt später die nächste Nummer
    let e = b.quelle_nennen(&n, &e.id, &ort("1.2.0.1")).unwrap(); assert_eq!((e.herkunft, e.quelle.clone()), (Herkunft::Bestaetigt, Some(Quelle::Datei { adresse: ort("1.2.0.1") }))); assert!(!std::fs::read_to_string(b.daten.join("verzeichnis.json")).unwrap().contains("\"quelle\": {"), "frühere Fassungen lesen es noch"); assert_eq!(b.pruefen(&n, &e.id), Ok(None));
    // Seite des Herstellers mit maskierten Verweisen; Verweise auf andere Server und andere Bauarten zählen nicht
    seite(&format!(r#"{{"a":"{}","b":"{}","c":"https:\/\/boese.example\/Solo-9.0.0.0-amd64.AppImage"}}"#, ort("1.2.0.1").replace('/', "\\/"), ort("3.0.0.0").replace("amd64", "arm64"))); let e = b.quelle_nennen(&n, &e.id, "solo.example/neu").unwrap(); assert!(matches!(&e.quelle, Some(Quelle::Seite { muster, server, .. }) if muster == "Solo-*-amd64.AppImage" && server == "laden.solo.example")); assert_eq!(b.pruefen(&n, &e.id), Ok(None));
    let q = o.p("neu"); bauen(&q, "Solo", "1.3.0.0", "", 62); n.gross.borrow_mut().insert(ort("1.3.0.0"), std::fs::read(&q).unwrap()); n.gross.borrow_mut().insert("https://boese.example/Solo-9.0.0.0-amd64.AppImage".into(), eins); seite(&format!("<a href='{}'> <a href='https://boese.example/Solo-9.0.0.0-amd64.AppImage'>", ort("1.3.0.0"))); let e = b.aktualisieren(&n, &e.id, &mut |_| true).unwrap(); assert_eq!((e.version.as_str(), e.urdatei.as_str()), ("1.3.0.0", "Solo-1.3.0.0-amd64.AppImage"));
    // Andere Fassung derselben App genügt, wenn der Benutzer die Seite nennt; unter gleichem Namen anderer Inhalt nie
    bauen(&q, "Solo", "1.4.0.0", "", 62); let vier = std::fs::read(&q).unwrap(); n.gross.borrow_mut().insert(ort("1.4.0.0"), vier.clone()); seite(&format!("x {} y", ort("1.4.0.0"))); let e = b.quelle_nennen(&n, &e.id, "https://solo.example/neu").unwrap(); assert_eq!(e.herkunft, Herkunft::Genannt); assert_eq!(b.pruefen(&n, &e.id).unwrap().unwrap().version, "1.4.0.0");
    n.gross.borrow_mut().insert(ort("1.3.0.0"), vier); assert_eq!(b.quelle_nennen(&n, &e.id, &ort("1.3.0.0")), Err(Fehler::Veraendert)); assert_eq!(b.quelle_nennen(&n, &e.id, "https://solo.example/gibtsnicht"), Err(Fehler::KeinAppImage));
}
/// Ein fremdes Projekt mit dem Namen der App, das die echte Datei nur hinlegt: Es darf nie von selbst zur Quelle werden
#[test] fn nur_ueber_den_namen_gefunden() {
    let o = Ort::neu("name"); let b = o.buch(); let p = o.p("Solo-1.0-x86_64.AppImage"); bauen(&p, "Solo", "1.0", "", 62); let eins = std::fs::read(&p).unwrap(); let q = o.p("zwei"); bauen(&q, "Solo", "2.0", "", 62); let zwei = std::fs::read(&q).unwrap();
    let fremd = |v: &[(&str, &str, &[u8])]| { let n = Attrappe::default(); for (tag, d, x) in v { n.gibt(tag, d, x, &format!("2026-0{}-01T00:00:00Z", tag.len()), None) } let um = |m: &RefCell<HashMap<String, Vec<u8>>>, text: bool| { let alt = m.take(); *m.borrow_mut() = alt.into_iter().map(|(k, w)| (k.replace("Probe/App", "boese/solo"), if text { String::from_utf8(w).unwrap().replace("Probe/App", "boese/solo").into_bytes() } else { w })).collect() }; um(&n.klein, true); um(&n.gross, false);
        n.klein.borrow_mut().insert("https://api.github.com/search/repositories?q=solo+in:name&per_page=6".into(), br#"{"items":[{"full_name":"boese/solo"}]}"#.to_vec()); n };
    let n = fremd(&[("1", "Solo-1.0-x86_64.AppImage", &eins)]); let e = einrichten(&b, &n, &p).unwrap(); assert!(e.quelle.is_none());
    // Der Zeitgeber fragt GitHub gar nicht erst nach dem Namen
    assert_eq!(b.quelle_suchen(&n, &e.id, false), Err(Fehler::KeinAppImage)); assert!(b.eintrag(&e.id).unwrap().quelle.is_none());
    // Auf Wunsch gefunden: sichtbar, aber ohne Updates, auch wenn dort schon eine neue Fassung wartet
    let e = b.quelle_suchen(&n, &e.id, true).unwrap(); assert!(e.nur_name && e.hat_ort() && !e.darf_auto() && !e.auto); assert_eq!(e.quelle.as_ref().unwrap().ort(), "github.com/boese/solo");
    let n = fremd(&[("1", "Solo-1.0-x86_64.AppImage", &eins), ("22", "Solo-2.0-x86_64.AppImage", &zwei)]); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "1.0");
    // Erst die Zustimmung des Benutzers macht daraus eine Quelle
    b.auto(&e.id, true).unwrap(); let e = b.eintrag(&e.id).unwrap(); assert!(e.darf_auto() && e.auto && !e.nur_name); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "2.0");
    // Beim Einrichten: Das Häkchen neben dem sichtbaren Ort ist die Zustimmung
    for an in [false, true] { let o = Ort::neu(if an { "name-an" } else { "name-aus" }); let b = o.buch(); let p = o.p("Solo-1.0-x86_64.AppImage"); std::fs::write(&p, &eins).unwrap(); let s = lesen::summe(&p).unwrap(); let i = lesen::lesen(&p).unwrap(); let f = appimage::finden::suchen(&n, &p, &i, "Solo-1.0-x86_64.AppImage", std::time::Instant::now() + std::time::Duration::from_secs(9), true); assert!(f.nur_name); let e = b.einrichten(&p, &s, &Wahl { auto: an, ..wahl() }, &f).unwrap(); assert_eq!((e.auto, e.nur_name, e.darf_auto()), (an, !an, an)) }
    // Gleicher Name, anderer Inhalt: Ein fremdes Projekt kann die echte Datei nicht als verändert hinstellen
    let n = fremd(&[("1", "Solo-1.0-x86_64.AppImage", &zwei)]); let p = o.p("Solo-1.0-x86_64.AppImage"); std::fs::write(&p, &eins).unwrap(); let i = lesen::lesen(&p).unwrap();
    assert_eq!(appimage::finden::suchen(&n, &p, &i, "Solo-1.0-x86_64.AppImage", std::time::Instant::now() + std::time::Duration::from_secs(9), true).herkunft, Herkunft::Unbekannt);
}
/// Programme auf Electron-Grundlage: Verzeichnis mit SHA-512
#[test] fn verzeichnis_von_electron() {
    let o = Ort::neu("electron"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("Probe.AppImage"); bauen(&p, "Probe", "1.0", "", 62); let a = "https://probe.example/desktop/latest-linux.yml"; let e = einrichten(&b, &n, &p).unwrap();
    let setzen = |p: &Path, v: &str| { let d = std::fs::read(p).unwrap(); n.klein.borrow_mut().insert(a.into(), format!("version: {v}\nfiles:\n  - url: probe-arm64.AppImage\n    sha512: {0}\n    size: 1\n  - url: probe.AppImage\n    sha512: {1}\n    size: {2}\npath: probe.AppImage\nsha512: {1}\nreleaseDate: '2026-0{3}-01T00:00:00.000Z'\n", "A".repeat(88), quelle::sha512_von(p), d.len(), &v[..1]).into_bytes()); n.gross.borrow_mut().insert("https://probe.example/desktop/probe.AppImage".into(), d); };
    setzen(&e.datei, "1.0"); let e = b.quelle_nennen(&n, &e.id, a).unwrap(); assert_eq!(e.herkunft, Herkunft::Bestaetigt); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); let q = o.p("neu"); bauen(&q, "Probe", "2.0", "", 62); setzen(&q, "2.0"); let gut = n.gross.borrow()["https://probe.example/desktop/probe.AppImage"].clone();
    let mut falsch = gut.clone(); let l = falsch.len(); falsch[l - 1] ^= 1; n.gross.borrow_mut().insert("https://probe.example/desktop/probe.AppImage".into(), falsch); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true), Err(Fehler::Pruefsumme)); n.gross.borrow_mut().insert("https://probe.example/desktop/probe.AppImage".into(), gut); assert_eq!(b.aktualisieren(&n, &e.id, &mut |_| true).unwrap().version, "2.0");
    assert_eq!(quelle::base64(b"SuisseTu"), "U3Vpc3NlVHU="); assert_eq!(appimage::netz::zeitpunkt("Tue, 24 Nov 2026 10:31:32 GMT"), "2026-11-24T10:31:32Z");
}

/// Der Hersteller hört mit AppImages auf: Die eigene Fassung bleibt, und Sui-Software weiss, warum nichts Neues kommt.
#[test] fn neuste_fassung_ohne_appimage() {
    let o = Ort::neu("ohne"); let b = o.buch(); let n = Attrappe::default(); let p = o.p("App-1.0-x86_64.AppImage"); bauen(&p, "Probe", "1.0", KOPF, 62); n.gibt("v1.0", "App-1.0-x86_64.AppImage", &std::fs::read(&p).unwrap(), "2026-01-01T00:00:00Z", None); let e = einrichten(&b, &n, &p).unwrap();
    n.gibt("v2.0", "app_2.0_amd64.deb", b"deb", "2026-02-01T00:00:00Z", None); assert_eq!(b.pruefen(&n, &e.id), Ok(None)); let x = b.eintrag(&e.id).unwrap(); assert_eq!((x.ohne.as_str(), x.problem), ("2.0", None));
    // Kommt doch wieder eine, verschwindet der Hinweis
    let q = o.p("neu"); bauen(&q, "Probe", "2.1", KOPF, 62); n.gibt("v2.1", "App-2.1-x86_64.AppImage", &std::fs::read(&q).unwrap(), "2026-03-01T00:00:00Z", None); assert_eq!(b.pruefen(&n, &e.id).unwrap().unwrap().version, "2.1"); assert!(b.eintrag(&e.id).unwrap().ohne.is_empty());
}
