// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dateiart aus der Endung und Apps, die sie öffnen („Öffnen mit“)
use crate::apps::App;
use std::{collections::HashMap, path::Path, sync::OnceLock};
type Tafel = Vec<(u32, String, String)>;
fn lesen(t: &str) -> Tafel { t.lines().filter(|z| !z.starts_with('#')).filter_map(|z| { let mut w = z.split(':'); Some((w.next()?.parse().ok()?, w.next()?.into(), w.next()?.to_lowercase())) }).filter(|x: &(u32, String, String)| x.1 != "__NOGLOBS__" && x.2 != "__noglobs__").collect() }
fn suchen(tafel: &[(u32, String, String)], name: &str) -> Option<String> {
    // Höchstes Gewicht zuerst, dann die längste Endung („.tar.gz“ vor „.gz“)
    let n = name.to_lowercase(); tafel.iter().filter(|(_, _, m)| match m.strip_prefix('*') { Some(e) => !e.contains(['*', '[', '?']) && n.ends_with(e), None => *m == n }).max_by_key(|(g, _, m)| (*g, m.len())).map(|x| x.1.clone())
}
/// Art einer Datei, z. B. `application/pdf`
static T: OnceLock<Tafel> = OnceLock::new();
/// Nur nach dem Namen, ohne die Datei zu öffnen (sie kann im Netz liegen)
pub fn nach_namen(n: &str) -> Option<String> { let t = T.get_or_init(|| crate::daten_ordner_alle().iter().filter_map(|o| std::fs::read_to_string(o.join("mime/globs2")).ok()).flat_map(|t| lesen(&t)).collect()); suchen(t, n) }
pub fn art(p: &Path) -> String {
    if p.is_dir() { return "inode/directory".into() }
    p.file_name().and_then(|n| nach_namen(&n.to_string_lossy())).unwrap_or_else(|| { use std::io::Read; let mut b = vec![]; let _ = std::fs::File::open(p).map(|f| f.take(2048).read_to_end(&mut b)); if !b.contains(&0) { "text/plain" } else { "application/octet-stream" }.into() })
}
/// Name des Bildes im Symbolthema
pub fn symbolname(art: &str) -> String { art.replace('/', "-") }
/// Standard-App nach `mimeapps.list`: Benutzer vor System
fn standard(texte: &[String], art: &str) -> Vec<String> {
    texte.iter().filter_map(|t| crate::ini::lesen(t, "Default Applications", art)).flat_map(|w| w.split(';').filter(|x| !x.is_empty()).map(|x| x.trim_end_matches(".desktop").to_string()).collect::<Vec<_>>()).collect()
}
/// Apps, die alle Dateien öffnen können; die Standard-App zuerst
pub fn apps_fuer<'a>(apps: &'a [App], v: &[String]) -> Vec<&'a App> {
    let texte: Vec<String> = std::iter::once(crate::konfig_ordner().join("mimeapps.list")).chain(["/etc/xdg/kde-mimeapps.list", "/etc/xdg/mimeapps.list", "/usr/share/applications/kde-mimeapps.list", "/usr/share/applications/mimeapps.list"].map(Into::into)).filter_map(|p| std::fs::read_to_string(p).ok()).collect();
    auswahl(apps, v, &v.first().map(|a| standard(&texte, a)).unwrap_or_default())
}
fn auswahl<'a>(apps: &'a [App], v: &[String], standard: &[String]) -> Vec<&'a App> {
    if v.is_empty() { return vec![] }
    // Text in jeder Form öffnet auch, wer `text/plain` kann
    let kann = |a: &App, m: &str| a.arten.iter().any(|x| x == m || (x == "text/plain" && (m.starts_with("text/") || matches!(m, "application/json" | "application/xml" | "application/x-shellscript" | "application/toml" | "application/x-yaml")))); let mut n: HashMap<&str, usize> = HashMap::new(); for (i, s) in standard.iter().enumerate() { n.entry(s).or_insert(i); }
    let mut aus: Vec<&App> = apps.iter().filter(|a| !a.versteckt && !a.arten.is_empty() && v.iter().all(|m| kann(a, m))).collect(); aus.sort_by_key(|a| (n.get(a.id.as_str()).copied().unwrap_or(usize::MAX), crate::suche::schlicht(&a.name))); aus
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn endungen() {
        let t = lesen("# x\n50:application/gzip:*.gz\n50:application/x-compressed-tar:*.tar.gz\n50:text/x-makefile:makefile\n50:application/pdf:*.pdf\n10:text/x-alt:*.pdf\n50:image/x:__NOGLOBS__\n");
        for (n, a) in [("a.TAR.GZ", Some("application/x-compressed-tar")), ("b.gz", Some("application/gzip")), ("Makefile", Some("text/x-makefile")), ("c.pdf", Some("application/pdf")), ("ohne", None)] { assert_eq!(suchen(&t, n).as_deref(), a, "{n}") } assert_eq!(symbolname("image/png"), "image-png");
    }
    #[test] fn oeffnen_mit() {
        let a = |id: &str, m: &str| crate::apps::lesen(&format!("[Desktop Entry]\nType=Application\nName={id}\nExec=x\nMimeType={m}\n"), id, Path::new("x"), &[], &[]).unwrap(); let v = [a("kate", "text/plain;"), a("okular", "application/pdf;image/png;"), a("firefox", "application/pdf;text/html;"), a("gwenview", "image/png;")];
        let n = |m: &[&str], s: &[&str]| auswahl(&v, &m.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &s.iter().map(|x| x.to_string()).collect::<Vec<_>>()).iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        assert_eq!(n(&["application/pdf"], &["okular"]), ["okular", "firefox"]); assert_eq!(n(&["application/pdf", "image/png"], &[]), ["okular"]); assert_eq!(n(&["text/x-python"], &[]), ["kate"]); assert!(n(&[], &[]).is_empty());
        assert_eq!(standard(&["[Default Applications]\nimage/png=a.desktop;b.desktop;\n".into(), "[Default Applications]\nimage/png=c.desktop\n".into()], "image/png"), ["a", "b", "c"]);
    }
}
