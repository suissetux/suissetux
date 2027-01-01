// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Womit Dateien und Links geöffnet werden, und was beim Anmelden startet
use super::*;
use kern::apps::App;
use std::path::PathBuf;
pub struct Aufgabe { pub name: &'static str, /// Kann die App das erste davon, ist sie eine Möglichkeit; gesetzt werden alle, die sie kennt
    arten: &'static [&'static str], gruppe: &'static [&'static str] }
pub const AUFGABEN: [Aufgabe; 6] = [
    Aufgabe { name: "Browser", arten: &["x-scheme-handler/https", "x-scheme-handler/http", "text/html", "application/xhtml+xml"], gruppe: &["WebBrowser"] },
    Aufgabe { name: "E-Mail", arten: &["x-scheme-handler/mailto", "message/rfc822"], gruppe: &["Email"] },
    Aufgabe { name: "Texteditor", arten: &["text/plain", "text/markdown", "text/csv", "text/css", "text/x-csrc", "text/x-c++src", "text/x-python", "text/x-log", "application/x-shellscript", "application/json", "application/xml", "application/x-yaml"], gruppe: &["TextEditor"] },
    Aufgabe { name: "Bilder", arten: &["image/jpeg", "image/png", "image/webp", "image/gif", "image/bmp", "image/tiff", "image/svg+xml", "image/avif", "image/heif", "image/jxl"], gruppe: &["Graphics", "Photography"] },
    Aufgabe { name: "Musik und Videos", arten: &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/mpeg", "video/x-msvideo", "video/ogg", "audio/mpeg", "audio/mp4", "audio/flac", "audio/ogg", "audio/x-wav", "audio/x-vorbis+ogg", "audio/x-opus+ogg", "audio/aac"], gruppe: &["AudioVideo", "Video"] },
    Aufgabe { name: "PDF-Dateien", arten: &["application/pdf"], gruppe: &[] },
];
fn feld(t: &str, k: &str) -> Vec<String> { kern::ini::lesen(t, "Desktop Entry", k).unwrap_or("").split(';').map(str::trim).filter(|s| !s.is_empty()).map(Into::into).collect() }
struct Kandidat { app: App, arten: Vec<String> }
/// Was die App startet; bei Flatpak die Kennung, sonst hiessen alle „flatpak“
fn programm(a: &App) -> String {
    let w = kern::apps::zerlegen(&a.exec); let p = w.iter().find(|w| *w != "env" && !w.contains('=')).map(|w| w.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_default();
    if p == "flatpak" { w.iter().skip_while(|x| *x != "run").skip(1).find(|x| !x.starts_with('-')).cloned().unwrap_or_default() } else { p }
}
/// Zu jeder Dateiart die passende Startdatei der gewählten App: Krita bringt je Bildart eine eigene. Texteditoren öffnen jede Textart, auch wenn sie nur text/plain melden
fn zuordnung(k: &[Kandidat], i: usize, id: &str) -> Option<Vec<(&'static str, String)>> {
    let ich = k.iter().find(|x| x.app.id == id)?; let p = programm(&ich.app); let kann = |x: &Kandidat, m: &str| x.arten.iter().any(|a| a == m);
    Some(AUFGABEN[i].arten.iter().filter_map(|m| if i == 2 || kann(ich, m) { Some((*m, id.to_string())) } else { k.iter().find(|x| !p.is_empty() && programm(&x.app) == p && kann(x, m)).map(|x| (*m, x.app.id.clone())) }).collect())
}
/// Öffnet eine installierte App so, wie es das Startmenü tut
pub async fn starten(id: &str) -> Result<(), Fehler> { let a = kern::apps::alle().into_iter().find(|a| a.id == id).ok_or("App fehlt")?; let b = a.befehl(&a.exec, &[]); if b.is_empty() { return Err("kein Befehl".into()) } super::system::starten(id, &b.iter().map(String::as_str).collect::<Vec<_>>()).await }
fn kandidaten() -> Vec<Kandidat> { kern::apps::alle().into_iter().map(|a| Kandidat { arten: std::fs::read(&a.datei).map(|b| feld(&String::from_utf8_lossy(&b), "MimeType")).unwrap_or_default(), app: a }).collect() }
/// Versteckte Einträge (Okular bringt je Dateiart einen eigenen) erscheinen unter dem Namen ihres sichtbaren Programms
fn moegliche(k: &[Kandidat], a: &Aufgabe) -> Vec<AppWahl> {
    let mut v: Vec<AppWahl> = vec![];
    for x in k { if !x.arten.iter().any(|m| m == a.arten[0]) || !a.gruppe.is_empty() && !x.app.kategorien.iter().any(|c| a.gruppe.contains(&c.as_str())) { continue }
        let name = if x.app.versteckt { match k.iter().find(|s| !s.app.versteckt && programm(&s.app) == programm(&x.app)) { Some(s) => s.app.name.clone(), None => continue } } else { x.app.name.clone() };
        if !v.iter().any(|w| w.name == name) { v.push(AppWahl { symbol: symbol(&x.app), id: x.app.id.clone(), name }) } }
    v
}
/// Dateien nach Vorgabe von freedesktop.org, die wichtigste zuerst
fn listen() -> Vec<PathBuf> {
    let d: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "SuisseTux:KDE".into()).split(':').map(|d| format!("{}-mimeapps.list", d.to_lowercase())).chain(["mimeapps.list".into()]).collect();
    let orte = [kern::konfig_ordner(), "/etc/xdg".into()].into_iter().chain(kern::daten_ordner_alle().into_iter().map(|o| o.join("applications"))); orte.flat_map(|o| d.iter().map(move |n| o.join(n)).collect::<Vec<_>>()).collect()
}
fn gewaehlt(art: &str, k: &[Kandidat]) -> Option<String> {
    let da = |id: &str| { let id = id.strip_suffix(".desktop").unwrap_or(id).to_string(); k.iter().any(|x| x.app.id == id).then_some(id) };
    listen().iter().filter_map(|p| std::fs::read_to_string(p).ok()).find_map(|t| kern::ini::lesen(&t, "Default Applications", art).and_then(|w| w.split(';').find_map(|i| da(i.trim()))))
        // Ohne Vorgabe gilt die erste App, welche die Art kennt (mimeinfo.cache)
        .or_else(|| kern::daten_ordner_alle().iter().filter_map(|o| std::fs::read_to_string(o.join("applications/mimeinfo.cache")).ok()).find_map(|t| kern::ini::lesen(&t, "MIME Cache", art).and_then(|w| w.split(';').find_map(|i| da(i.trim())))))
}
fn symbol(a: &App) -> String { symbole::name(&a.id, &a.symbol) }
fn startordner() -> PathBuf { kern::konfig_ordner().join("autostart") }
fn starts(k: &[Kandidat]) -> Vec<Selbststart> {
    let sprachen = kern::apps::sprachfolge(); let mut v: Vec<Selbststart> = std::fs::read_dir(startordner()).into_iter().flatten().flatten().filter_map(|e| { let d = e.file_name().to_string_lossy().into_owned(); if !d.ends_with(".desktop") { return None } let t = std::fs::read_to_string(e.path()).ok()?;
        let l = |s: &str| kern::ini::lesen(&t, "Desktop Entry", s); let name = sprachen.iter().find_map(|s| l(&format!("Name[{s}]"))).or_else(|| l("Name")).unwrap_or(&d).to_string(); let id = d.trim_end_matches(".desktop"); let symbol = k.iter().find(|x| x.app.id == id).map_or_else(|| symbole::name(id, l("Icon").unwrap_or_default()), |x| symbol(&x.app)); Some(Selbststart { symbol, an: l("Hidden") != Some("true") && l("X-GNOME-Autostart-enabled") != Some("false"), name, datei: d }) }).collect();
    v.sort_by_cached_key(|s| kern::suche::schlicht(&s.name)); v
}
pub async fn lesen() -> Apps {
    tokio::task::spawn_blocking(|| { let k = kandidaten(); let start = starts(&k);
        let standard = AUFGABEN.iter().map(|a| { let m = moegliche(&k, a); let g = gewaehlt(a.arten[0], &k).map(|id| m.iter().find(|w| w.id == id).cloned().unwrap_or_else(|| AppWahl { symbol: k.iter().find(|x| x.app.id == id).map(|x| symbol(&x.app)).unwrap_or_default(), name: k.iter().find(|x| x.app.id == id).map(|x| x.app.name.clone()).unwrap_or_default(), id })); (m, g) }).collect();
        let weitere = k.iter().filter(|x| !x.app.versteckt && !start.iter().any(|s| s.datei == format!("{}.desktop", x.app.id))).map(|x| AppWahl { id: x.app.id.clone(), name: x.app.name.clone(), symbol: symbol(&x.app) }).collect(); Apps { standard, start, weitere } }).await.unwrap_or_default()
}
pub async fn standard(i: usize, id: &str) -> Result<(), Fehler> {
    AUFGABEN.get(i).ok_or("Aufgabe")?; let id2 = id.to_string(); let wer = tokio::task::spawn_blocking(move || zuordnung(&kandidaten(), i, &id2)).await?.ok_or("App fehlt")?;
    let p = kern::konfig_ordner().join("mimeapps.list"); let mut t = kern::lesen_oder_leer(&p)?; let d = format!("{id}.desktop");
    for (m, wer) in &wer { t = kern::ini::setzen(&t, "Default Applications", m, &format!("{wer}.desktop")) } kern::sicher_schreiben(&p, &t)?;
    // Programme von KDE fragen den Browser hier ab
    if i == 0 { kde("kdeglobals", &[("General", "BrowserApplication", &d)]).await? }
    if im_pfad("kbuildsycoca6") { laufen(&["kbuildsycoca6"]).await?; } Ok(())
}
fn startdatei(d: &str) -> Result<PathBuf, Fehler> { if d.contains('/') || !d.ends_with(".desktop") { return Err("ungültiger Name".into()) } Ok(startordner().join(d)) }
pub fn start_an(d: &str, an: bool) -> Result<(), Fehler> { let p = startdatei(d)?; let t = std::fs::read_to_string(&p)?; let mut n = kern::ini::setzen(&t, "Desktop Entry", "Hidden", if an { "false" } else { "true" }); if kern::ini::lesen(&t, "Desktop Entry", "X-GNOME-Autostart-enabled").is_some() { n = kern::ini::setzen(&n, "Desktop Entry", "X-GNOME-Autostart-enabled", if an { "true" } else { "false" }) } Ok(ersetzen(&p, &n)?) }
/// Auch wenn der Starter nur ein Verweis ist, etwa auf die Datei eines Programms: Geändert wird immer die eigene Kopie, nie das Ziel
fn ersetzen(p: &std::path::Path, t: &str) -> std::io::Result<()> { if !p.is_symlink() { return kern::sicher_schreiben(p, t) } let neu = p.with_extension("eigen"); let _ = std::fs::remove_file(&neu); kern::sicher_schreiben(&neu, t)?; std::fs::rename(&neu, p) }
/// Ohne Zutaten für andere Desktops: Sonst startet die App hier vielleicht nicht
pub fn autostart(t: &str) -> String { let mut drin = false; t.lines().filter(|z| { if z.starts_with('[') { drin = z.trim() == "[Desktop Entry]" } drin && !["OnlyShowIn=", "NotShowIn=", "Hidden=", "NoDisplay=", "Actions=", "DBusActivatable="].iter().any(|k| z.starts_with(k)) }).collect::<Vec<_>>().join("\n") + "\n" }
pub fn start_neu(id: &str) -> Result<(), Fehler> { let a = kern::apps::alle().into_iter().find(|a| a.id == id).ok_or("App fehlt")?; let p = startdatei(&format!("{id}.desktop"))?; Ok(kern::sicher_schreiben(&p, &autostart(&std::fs::read_to_string(&a.datei)?))?) }
pub fn start_weg(d: &str) -> Result<(), Fehler> { Ok(std::fs::remove_file(startdatei(d)?)?) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn starter_als_verweis() {
        let o = std::env::temp_dir().join(format!("sui-start-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let (z, v) = (o.join("fremd"), o.join("a.desktop")); std::fs::write(&z, "alt").unwrap(); let _ = std::fs::remove_file(&v); std::os::unix::fs::symlink(&z, &v).unwrap();
        for t in ["neu", "neuer"] { ersetzen(&v, t).unwrap(); assert!(!v.is_symlink() && std::fs::read_to_string(&v).unwrap() == t && std::fs::read_to_string(&z).unwrap() == "alt") } assert_eq!(std::fs::read_dir(&o).unwrap().count(), 2); std::fs::remove_dir_all(&o).unwrap()
    }
    fn k(id: &str, name: &str, exec: &str, kat: &str, arten: &str, versteckt: bool) -> Kandidat { let l = |s: &str| s.split(';').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>(); Kandidat { app: App { id: id.into(), name: name.into(), exec: exec.into(), kategorien: l(kat), versteckt, ..Default::default() }, arten: l(arten) } }
    #[test] fn auswahl_je_aufgabe() {
        let v = [k("firefox", "Firefox", "firefox %u", "Network;WebBrowser", "x-scheme-handler/https;application/pdf;image/jpeg", false), k("okular_pdf", "Okular PDF", "okular %U", "", "application/pdf", true), k("org.kde.okular", "Okular", "/usr/bin/okular %U", "Office;Graphics", "application/vnd.kde.okular-archive", false), k("office", "Büro", "office", "Office", "text/plain", false), k("kate", "Kate", "kate", "TextEditor", "text/plain", false)];
        let n = |i: usize| moegliche(&v, &AUFGABEN[i]).into_iter().map(|w| w.name).collect::<Vec<_>>(); assert_eq!(n(0), ["Firefox"]); assert_eq!(n(2), ["Kate"]); assert!(n(3).is_empty()); assert_eq!(n(5), ["Firefox", "Okular"]);
    }
    #[test] fn jede_bildart_bekommt_die_passende_startdatei() {
        let v = [k("krita", "Krita", "krita %F", "Graphics", "application/x-krita", false), k("krita_jpeg", "Krita", "krita %F", "Graphics", "image/jpeg", true), k("krita_png", "Krita", "/usr/bin/krita %F", "Graphics", "image/png", true), k("org.a.Maler", "Maler", "/usr/bin/flatpak run --command=m org.a.Maler @@u %U @@", "Graphics", "image/jpeg;image/gif", false), k("org.b.Zeichner", "Zeichner", "flatpak run org.b.Zeichner", "Graphics", "image/png", false), k("kate", "Kate", "kate", "TextEditor", "text/plain", false)];
        let z = |i: usize, id: &str| zuordnung(&v, i, id).unwrap().into_iter().map(|(m, w)| format!("{m}={w}")).collect::<Vec<_>>();
        assert_eq!(z(3, "krita_jpeg"), ["image/jpeg=krita_jpeg", "image/png=krita_png"]); assert_eq!(z(3, "org.a.Maler"), ["image/jpeg=org.a.Maler", "image/gif=org.a.Maler"], "ein anderes Flatpak ist eine andere App"); assert_eq!(z(2, "kate").len(), AUFGABEN[2].arten.len()); assert!(zuordnung(&v, 3, "weg").is_none());
    }
    #[test] fn selbststart() { let t = autostart("[Desktop Entry]\nName=A\nExec=a\nNoDisplay=true\nOnlyShowIn=GNOME;\nActions=x;\n\n[Desktop Action x]\nExec=b\n"); assert_eq!(t, "[Desktop Entry]\nName=A\nExec=a\n\n"); assert!(startdatei("../x.desktop").is_err() && startdatei("x").is_err()); }
}
