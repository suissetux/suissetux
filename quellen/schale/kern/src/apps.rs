// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Programme aus .desktop-Dateien (freedesktop.org Desktop Entry)
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// Name der Datei ohne `.desktop`, z. B. `org.kde.dolphin`
    pub id: String, pub name: String, pub gattung: String, pub kommentar: String, pub exec: String, pub symbol: String,
    pub kategorien: Vec<String>, pub worte: Vec<String>, pub terminal: bool, pub fensterklasse: String, pub ordner: String,
    pub aktionen: Vec<Aktion>, pub versteckt: bool, pub datei: PathBuf,
    /// Dateiarten, die die App öffnet
    pub arten: Vec<String>,
    /// Vom Benutzer in eine andere Kategorie gelegt, im Startmenü bearbeitet oder ausgeblendet
    pub verschoben: bool, pub bearbeitet: bool, pub ausgeblendet: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aktion { pub name: String, pub exec: String }

/// Kategorien wie im KDE-Menü (applications.menu)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gruppe { Buero, SuiApps, Internet, Medien, Grafik, Spiele, Werkzeuge, System, Einstellungen, Entwicklung, Lernen, Wissenschaft, Sonstige }
impl Gruppe {
    pub const ALLE: [Gruppe; 13] = [Gruppe::Internet, Gruppe::Buero, Gruppe::SuiApps, Gruppe::Medien, Gruppe::Grafik, Gruppe::Spiele, Gruppe::Werkzeuge, Gruppe::System, Gruppe::Einstellungen, Gruppe::Entwicklung, Gruppe::Lernen, Gruppe::Wissenschaft, Gruppe::Sonstige];
    pub fn name(self) -> &'static str { crate::t(match self { Self::Internet => "Internet", Self::Buero => "Büro", Self::SuiApps => "Sui-Apps", Self::Medien => "Multimedia", Self::Grafik => "Grafik", Self::System => "System", Self::Einstellungen => "Einstellungen", Self::Werkzeuge => "Dienstprogramme", Self::Spiele => "Spiele", Self::Entwicklung => "Entwicklung", Self::Lernen => "Lernprogramme", Self::Wissenschaft => "Wissenschaft", Self::Sonstige => "Sonstige" }) }
    /// Feste Kennung für die Einstellungen, unabhängig von der Sprache
    pub fn kennung(self) -> &'static str { match self { Self::Internet => "internet", Self::Buero => "buero", Self::SuiApps => "suiapps", Self::Medien => "medien", Self::Grafik => "grafik", Self::System => "system", Self::Einstellungen => "einstellungen", Self::Werkzeuge => "werkzeuge", Self::Spiele => "spiele", Self::Entwicklung => "entwicklung", Self::Lernen => "lernen", Self::Wissenschaft => "wissenschaft", Self::Sonstige => "sonstige" } }
    pub fn aus(kennung: &str) -> Option<Self> { Self::ALLE.into_iter().find(|g| g.kennung() == kennung) }
    /// Hauptkategorie der freedesktop.org-Vorgabe, die eine App in diese Gruppe bringt
    pub fn hauptkategorie(self) -> &'static str { match self { Self::Internet => "Network", Self::Buero => "Office", Self::SuiApps => "X-SuisseTux-Apps", Self::Medien => "AudioVideo", Self::Grafik => "Graphics", Self::System => "System", Self::Einstellungen => "Settings", Self::Werkzeuge => "Utility", Self::Spiele => "Game", Self::Entwicklung => "Development", Self::Lernen => "Education", Self::Wissenschaft => "Science", Self::Sonstige => "X-SuisseTux-Other" } }
}
impl App {
    pub fn gruppe(&self) -> Gruppe {
        // Steht eine Hauptkategorie zuvorderst (vom Benutzer verschoben), gilt sie ohne Wenn und Aber
        if self.verschoben && let Some(g) = Gruppe::ALLE.into_iter().find(|g| self.kategorien.first().is_some_and(|k| k == g.hauptkategorie())) { return g }
        let k = |n: &[&str]| self.kategorien.iter().any(|x| n.contains(&x.as_str()));
        if k(&["X-SuisseTux-Apps"]) { Gruppe::SuiApps }
        else if k(&["Game"]) { Gruppe::Spiele }
        else if k(&["Settings"]) { Gruppe::Einstellungen }
        else if k(&["Development"]) { Gruppe::Entwicklung }
        else if k(&["PackageManager", "Monitor"]) { Gruppe::System }
        else if k(&["Office", "Calendar", "WordProcessor"]) { Gruppe::Buero }
        else if k(&["FileManager", "TerminalEmulator", "TextEditor", "Calculator", "Archiving"]) { Gruppe::Werkzeuge }
        else if k(&["Education"]) { if k(&["Science", "Math", "Astronomy", "Chemistry", "Physics"]) { Gruppe::Wissenschaft } else { Gruppe::Lernen } }
        else if k(&["Science"]) { Gruppe::Wissenschaft }
        else if k(&["Graphics", "Photography", "Scanning"]) { Gruppe::Grafik }
        else if k(&["Network", "WebBrowser", "Email"]) { Gruppe::Internet }
        else if k(&["AudioVideo", "Audio", "Video"]) { Gruppe::Medien }
        else if k(&["System"]) { Gruppe::System }
        else if k(&["Utility"]) { Gruppe::Werkzeuge } else { Gruppe::Sonstige }
    }
    /// Eigene Programme stehen unter „Sui-Apps“; wer dort zusätzlich `Office` nennt, etwa Sui-Scanner, ist auch unter „Büro“ zu finden
    pub fn gehoert(&self, g: Gruppe) -> bool { self.gruppe() == g || g == Gruppe::Buero && !self.verschoben && self.gruppe() == Gruppe::SuiApps && self.kategorien.iter().any(|k| k == "Office") }
    /// Befehlszeile für den Start. Dateien ersetzen %f/%F/%u/%U.
    pub fn befehl(&self, exec: &str, dateien: &[String]) -> Vec<String> {
        let mut aus = vec![];
        if self.terminal { aus.extend(["konsole".to_string(), "-e".into()]) }
        for w in zerlegen(exec) {
            match w.as_str() {
                "%F" | "%U" => aus.extend(dateien.iter().cloned()),
                "%f" | "%u" => aus.extend(dateien.first().cloned()),
                "%i" => if !self.symbol.is_empty() { aus.extend(["--icon".to_string(), self.symbol.clone()]) },
                _ => {
                    let mut s = String::new(); let mut c = w.chars();
                    while let Some(z) = c.next() {
                        if z != '%' { s.push(z); continue }
                        match c.next() { Some('%') => s.push('%'), Some('c') => s.push_str(&self.name), Some('k') => s.push_str(&self.datei.to_string_lossy()), Some('f' | 'u') => {
                            // Mitten in einem Satz für `sh -c`: Ein Dateiname wie „$(…)“ würde dort ausgeführt. Dann lieber gar nicht starten
                            let d = dateien.first().map(String::as_str).unwrap_or(""); if w.contains(char::is_whitespace) && !d.chars().all(|z| z.is_alphanumeric() || "/._-+,:@%=".contains(z)) { return vec![] } s.push_str(d)
                        }, _ => {} }
                    }
                    if !(s.is_empty() && w.starts_with('%')) { aus.push(s) }
                }
            }
        }
        aus
    }
}
/// Exec-Zeile in Wörter teilen (Anführungszeichen und \ nach Vorgabe)
pub fn zerlegen(s: &str) -> Vec<String> {
    let (mut aus, mut w, mut an, mut da) = (vec![], String::new(), None::<char>, false);
    let mut c = s.chars();
    while let Some(z) = c.next() {
        match z {
            // Einfache Anführungszeichen stehen nicht in der Vorgabe, kommen aber vor
            '"' | '\'' if an.is_none_or(|a| a == z) => { an = if an.is_some() { None } else { Some(z) }; da = true }
            '\\' if an != Some('\'') => { if let Some(n) = c.next() { w.push(n) } da = true }
            ' ' | '\t' if an.is_none() => { if da || !w.is_empty() { aus.push(std::mem::take(&mut w)) } da = false }
            _ => w.push(z),
        }
    }
    if da || !w.is_empty() { aus.push(w) }
    aus
}
fn entschluesseln(s: &str) -> String {
    if !s.contains('\\') { return s.into() }
    let mut aus = String::new(); let mut c = s.chars();
    while let Some(z) = c.next() { if z == '\\' { match c.next() { Some('s') => aus.push(' '), Some('n') => aus.push('\n'), Some('t') => aus.push('\t'), Some('\\') => aus.push('\\'), Some(x) => { aus.push('\\'); aus.push(x) } None => {} } } else { aus.push(z) } }
    aus
}
/// Sprachen in der Reihenfolge der Bevorzugung: de_CH, de
pub fn sprachfolge() -> Vec<String> {
    let mut v = vec![];
    let l = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|w| !w.is_empty()).unwrap_or_default();
    for s in std::env::var("LANGUAGE").unwrap_or_default().split(':').chain([l.as_str()]) {
        let s = s.split(['.', '@']).next().unwrap_or("");
        for x in [s, s.split('_').next().unwrap_or("")] { if !x.is_empty() && x != "C" && !v.iter().any(|y| y == x) { v.push(x.to_string()) } }
    }
    v
}
fn liste(s: Option<String>) -> Vec<String> { s.map(|s| s.split(';').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default() }

/// Liest eine .desktop-Datei; `None`, wenn sie keine sichtbare App beschreibt
pub fn lesen(text: &str, id: &str, datei: &Path, sprachen: &[String], desktop: &[String]) -> Option<App> {
    let mut gruppen: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
    let mut g = "";
    for z in text.lines() {
        let z = z.trim();
        if z.is_empty() || z.starts_with('#') { continue }
        if let Some(n) = z.strip_prefix('[').and_then(|n| n.strip_suffix(']')) { g = n; continue }
        if let Some((k, w)) = z.split_once('=') { gruppen.entry(g).or_default().entry(k.trim_end()).or_insert(w.trim_start()); }
    }
    let wert = |g: &str, k: &str| gruppen.get(g)?.get(k).map(|w| entschluesseln(w));
    let e = "Desktop Entry";
    let sprach = |g: &str, k: &str| sprachen.iter().find_map(|s| wert(g, &format!("{k}[{s}]"))).or_else(|| wert(g, k));
    let wahr = |k: &str| wert(e, k).is_some_and(|w| w == "true");
    if wert(e, "Type")? != "Application" || wahr("Hidden") { return None }
    let passt = |l: Vec<String>| l.iter().any(|x| desktop.iter().any(|d| d.eq_ignore_ascii_case(x)));
    let nur = liste(wert(e, "OnlyShowIn"));
    let fremd = (!nur.is_empty() && !passt(nur)) || passt(liste(wert(e, "NotShowIn")));
    if let Some(p) = wert(e, "TryExec") && !im_pfad(&p) { return None }
    let exec = wert(e, "Exec").unwrap_or_default();
    if exec.is_empty() { return None }
    let aktionen = liste(wert(e, "Actions")).iter().filter_map(|a| { let g = format!("Desktop Action {a}"); Some(Aktion { name: sprach(&g, "Name")?, exec: wert(&g, "Exec")? }) }).collect();
    Some(App { id: id.into(), name: sprach(e, "Name")?, gattung: sprach(e, "GenericName").unwrap_or_default(), kommentar: sprach(e, "Comment").unwrap_or_default(), exec, symbol: sprach(e, "Icon").unwrap_or_default(),
        kategorien: liste(wert(e, "Categories")), worte: liste(sprach(e, "Keywords")), terminal: wahr("Terminal"), fensterklasse: wert(e, "StartupWMClass").unwrap_or_default(), ordner: wert(e, "Path").unwrap_or_default(),
        arten: liste(wert(e, "MimeType")), aktionen, versteckt: wahr("NoDisplay") || fremd, datei: datei.into(), verschoben: wert(e, crate::kategorie::ALT).is_some(), bearbeitet: wert(e, crate::kategorie::BEARBEITET).is_some(), ausgeblendet: wahr("NoDisplay") && wert(e, crate::kategorie::BEARBEITET).is_some() })
}
pub fn im_pfad(p: &str) -> bool {
    if p.contains('/') { return Path::new(p).exists() }
    std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|o| o.join(p).is_file()))
}
fn sammeln(ordner: &Path, vor: &str, aus: &mut Vec<(String, PathBuf)>, tiefe: u8) {
    for e in std::fs::read_dir(ordner).into_iter().flatten().flatten() {
        let (n, p) = (e.file_name().to_string_lossy().into_owned(), e.path());
        if let Some(i) = n.strip_suffix(".desktop") { aus.push((format!("{vor}{i}"), p)) }
        else if tiefe < 4 && p.is_dir() { sammeln(&p, &format!("{vor}{n}-"), aus, tiefe + 1) }
    }
}
/// Alle Programme, auch versteckte (für die Zuordnung der Fenster). Eigene Dateien verdecken die des Systems.
pub fn alle() -> Vec<App> {
    let (sprachen, desktop) = (sprachfolge(), std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "SuisseTux:KDE".into()).split(':').map(str::to_string).collect::<Vec<_>>());
    let (mut gesehen, mut aus) = (HashSet::new(), vec![]);
    for o in crate::daten_ordner_alle() {
        let mut v = vec![];
        sammeln(&o.join("applications"), "", &mut v, 0);
        for (id, p) in v {
            if !gesehen.insert(id.clone()) { continue }
            if let Ok(t) = std::fs::read(&p) { aus.extend(lesen(&String::from_utf8_lossy(&t), &id, &p, &sprachen, &desktop)) }
        }
    }
    aus.sort_by_cached_key(|a| crate::suche::schlicht(&a.name));
    aus
}
/// Findet das Programm zu einem Fenster anhand der App-Kennung des Fensters
pub fn zu_fenster<'a>(apps: &'a [App], kennung: &str) -> Option<&'a App> {
    if kennung.is_empty() { return None }
    let k = kennung.strip_suffix(".desktop").unwrap_or(kennung);
    let k = k.rsplit('/').next().unwrap_or(k);
    // Spiele aus Steam melden nur ihre Nummer; eine Verknüpfung dazu startet „steam://rungameid/<Nummer>“
    if let Some(nr) = steamnummer(k) { let ende = format!("rungameid/{nr}"); return apps.iter().find(|a| a.exec.split_whitespace().any(|w| w.trim_matches(['"', '\'']).ends_with(&ende))) }
    let gleich = |a: &&App| a.id.eq_ignore_ascii_case(k);
    let eng = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>(); let ke = eng(k.strip_suffix(".exe").unwrap_or(k));
    apps.iter().find(gleich)
        .or_else(|| apps.iter().find(|a| a.fensterklasse.eq_ignore_ascii_case(k)))
        .or_else(|| apps.iter().filter(|a| !a.versteckt).find(|a| a.id.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case(k))))
        .or_else(|| apps.iter().filter(|a| !a.versteckt).find(|a| zerlegen(&a.exec).first().and_then(|e| e.rsplit('/').next()).is_some_and(|e| e.eq_ignore_ascii_case(k))))
        // Zuletzt ohne Striche, Punkte und Leerzeichen: „ONLYOFFICE Desktop Editors“, „nvidia_settings“
        .or_else(|| apps.iter().filter(|a| !a.versteckt && ke.len() > 2).find(|a| [a.id.as_str(), a.fensterklasse.as_str(), a.name.as_str()].iter().any(|s| eng(s) == ke)))
}
/// „steam_app_949230“ → „949230“
pub fn steamnummer(kennung: &str) -> Option<&str> { kennung.strip_prefix("steam_app_").filter(|n| !n.is_empty() && *n != "0" && n.bytes().all(|b| b.is_ascii_digit())) }
/// Programm hinter einem Prozess nach dem Namen seiner systemd-Einheit (`/proc/<nr>/cgroup`). Das zweite Feld: Die Kennung ist sicher (Flatpak), sonst hat die App das Fenster nur geöffnet.
pub fn aus_einheit<'a>(apps: &'a [App], cgroup: &str) -> Option<(&'a App, bool)> {
    let e = cgroup.lines().find_map(|z| z.rsplit('/').find(|t| t.starts_with("app-") && (t.ends_with(".scope") || t.ends_with(".service"))))?; let e = e.strip_suffix(".scope").or_else(|| e.strip_suffix(".service"))?;
    let klar = |t: &str| { let mut aus = vec![]; let b = t.as_bytes(); let mut i = 0; while i < b.len() { if b[i..].starts_with(b"\\x") && let Some(w) = t.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) { aus.push(w); i += 4 } else { aus.push(b[i]); i += 1 } } String::from_utf8_lossy(&aus).into_owned() };
    // app[-<Starter>]-<Kennung>-<Zahl>.scope oder app[-<Starter>]-<Kennung>[@<Zahl>].service; Striche in der Kennung stehen als „\x2d“
    let ohne = e.split('@').next().unwrap_or(e); let t: Vec<&str> = ohne.split('-').skip(1).collect(); let t = if t.len() > 1 && t.last().is_some_and(|z| z.bytes().all(|b| b.is_ascii_digit())) { &t[..t.len() - 1] } else { &t[..] };
    let id = klar(t.last()?); apps.iter().find(|a| a.id.eq_ignore_ascii_case(&id)).map(|a| (a, t.first() == Some(&"flatpak")))
}
#[cfg(test)]
mod tests {
    #[test] fn fenster_zu_apps() {
        let a = |id: &str, name: &str, exec: &str, klasse: &str| App { id: id.into(), name: name.into(), exec: exec.into(), fensterklasse: klasse.into(), ..Default::default() };
        let v = [a("Cities Skylines II", "Cities Skylines II", "steam steam://rungameid/949230", ""), a("steam", "Steam", "/usr/bin/steam %U", ""), a("onlyoffice-desktopeditors", "ONLYOFFICE Desktop Editors", "/usr/bin/onlyoffice-desktopeditors %U", "ONLYOFFICE"), a("com.vysp3r.ProtonPlus", "ProtonPlus", "flatpak run com.vysp3r.ProtonPlus", ""), a("nvidia-settings", "NVIDIA", "nvidia-settings", "")];
        let z = |k: &str| zu_fenster(&v, k).map(|a| a.id.as_str());
        assert_eq!(z("steam_app_949230"), Some("Cities Skylines II")); assert_eq!(z("steam_app_1"), None); assert_eq!(z("steam"), Some("steam")); assert_eq!(z("ONLYOFFICE Desktop Editors"), Some("onlyoffice-desktopeditors")); assert_eq!(z("Nvidia_Settings"), Some("nvidia-settings")); assert_eq!(z("protonplus"), Some("com.vysp3r.ProtonPlus")); assert_eq!(z("--"), None);
        assert_eq!((steamnummer("steam_app_949230"), steamnummer("steam_app_0"), steamnummer("steam")), (Some("949230"), None, None));
        let c = |t: &str| aus_einheit(&v, t).map(|(a, s)| (a.id.as_str(), s)); let o = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/";
        assert_eq!(c(&format!("{o}app-flatpak-com.vysp3r.ProtonPlus-4711.scope\n")), Some(("com.vysp3r.ProtonPlus", true))); assert_eq!(c(&format!("{o}app-suissetux-nvidia\\x2dsettings@1a2b.service")), Some(("nvidia-settings", false)));
        assert_eq!(c(&format!("{o}app-steam@autostart.service")), Some(("steam", false))); assert_eq!(c("0::/user.slice/session-1.scope"), None); assert_eq!(c(""), None); assert_eq!(c("0::/app-\\xzz.scope"), None);
    }
    use super::*;
    const D: &str = "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nGenericName[de]=Dateiverwaltung\nExec=dolphin %u\nIcon=system-file-manager\nCategories=Qt;KDE;System;FileManager;\nKeywords=files;folders;\nActions=neu;\nStartupWMClass=dolphin\n\n[Desktop Action neu]\nName=New\nName[de]=Neues Fenster\nExec=dolphin --new-window\n";
    fn l(t: &str) -> Option<App> { lesen(t, "org.kde.dolphin", Path::new("/x"), &["de_CH".into(), "de".into()], &["SuisseTux".into(), "KDE".into()]) }
    #[test] fn liest_uebersetzt() {
        let a = l(D).unwrap();
        assert_eq!((a.name.as_str(), a.aktionen[0].name.as_str(), a.gruppe()), ("Dateien", "Neues Fenster", Gruppe::Werkzeuge));
        assert_eq!(a.befehl(&a.exec, &[]), ["dolphin"]); assert_eq!(a.befehl(&a.exec, &["/a b".into()]), ["dolphin", "/a b"]);
    }
    #[test] fn sichtbarkeit() {
        assert!(l(&format!("{D}")).is_some_and(|a| !a.versteckt));
        assert!(l(&D.replace("Terminal", "").replace("Icon=", "OnlyShowIn=GNOME;\nIcon=")).unwrap().versteckt);
        assert!(!l(&D.replace("Icon=", "OnlyShowIn=KDE;\nIcon=")).unwrap().versteckt);
        assert!(l(&D.replace("Icon=", "Hidden=true\nIcon=")).is_none());
        assert!(l(&D.replace("Icon=", "TryExec=/gibt/es/nicht\nIcon=")).is_none());
    }
    #[test] fn exec_zeile() {
        assert_eq!(zerlegen(r#"sh -c "a \"b\" c" "" x\ y"#), ["sh", "-c", "a \"b\" c", "", "x y"]);
        let mut a = l(D).unwrap(); a.terminal = true;
        assert_eq!(a.befehl("htop --name=%c 100%%", &[]), ["konsole", "-e", "htop", "--name=Dateien", "100%"]);
    }
    #[test] fn fenster_zuordnung() {
        let v = vec![l(D).unwrap()];
        for k in ["org.kde.dolphin", "Dolphin", "org.kde.dolphin.desktop"] { assert!(zu_fenster(&v, k).is_some(), "{k}") }
        assert!(zu_fenster(&v, "").is_none() && zu_fenster(&v, "firefox").is_none());
    }
}
