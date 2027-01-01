// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `.desktop`-Dateien lesen und daraus einen Startbefehl machen (ohne Shell)
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eintrag { pub kennung: String, pub name: String, pub kurz: String, pub symbol: String, pub befehl: String, pub terminal: bool, pub sichtbar: bool, pub kategorien: Vec<String>, pub datei: PathBuf }

pub fn lesen(datei: &Path, sprache: &str) -> Option<Eintrag> {
    let t = std::fs::read_to_string(datei).ok()?;
    let mut e = aus_text(&t, sprache)?;
    e.kennung = datei.file_stem()?.to_string_lossy().into_owned();
    e.datei = datei.into();
    Some(e)
}

pub fn aus_text(t: &str, sprache: &str) -> Option<Eintrag> {
    let mut e = Eintrag { sichtbar: true, ..Default::default() };
    let (mut drin, mut name_l, mut kurz_l, mut allg, mut allg_l) = (false, None, None, None, None);
    for z in t.lines() {
        if z.starts_with('[') { drin = z.trim() == "[Desktop Entry]"; continue }
        if !drin { continue }
        let Some((k, w)) = z.split_once('=') else { continue };
        let (k, w) = (k.trim(), w.trim());
        let eigen = |a: &str| k.strip_prefix(a).and_then(|r| r.strip_prefix('[')).is_some_and(|r| r.trim_end_matches(']') == sprache);
        match k {
            "Name" => e.name = crate::text::zeile(w, 80),
            "Comment" => e.kurz = crate::text::zeile(w, 160),
            "GenericName" => allg = Some(crate::text::zeile(w, 160)),
            "Icon" => e.symbol = w.into(),
            "Exec" => e.befehl = w.into(),
            "Terminal" => e.terminal = w == "true",
            "Type" if w != "Application" => return None,
            "NoDisplay" | "Hidden" if w == "true" => e.sichtbar = false,
            "OnlyShowIn" if !w.split(';').any(|d| d == "KDE") => e.sichtbar = false,
            "NotShowIn" if w.split(';').any(|d| d == "KDE") => e.sichtbar = false,
            "Categories" => e.kategorien = w.split(';').filter(|s| !s.is_empty()).map(str::to_string).collect(),
            _ if eigen("Name") => name_l = Some(crate::text::zeile(w, 80)),
            _ if eigen("Comment") => kurz_l = Some(crate::text::zeile(w, 160)),
            _ if eigen("GenericName") => allg_l = Some(crate::text::zeile(w, 160)),
            _ => {}
        }
    }
    if let Some(n) = name_l { e.name = n }
    if let Some(k) = kurz_l.or(allg_l) { e.kurz = k } else if e.kurz.is_empty() { e.kurz = allg.unwrap_or_default() }
    (!e.name.is_empty()).then_some(e)
}

/// `Exec` in Programm und Angaben zerlegen; Platzhalter (%u …) fallen weg
pub fn zerlegen(exec: &str) -> Vec<String> {
    let (mut aus, mut wort, mut da, mut zitat) = (Vec::new(), String::new(), false, None::<char>);
    let mut z = exec.chars();
    while let Some(c) = z.next() {
        match c {
            '"' | '\'' if zitat.is_none_or(|a| a == c) => { zitat = if zitat.is_some() { None } else { Some(c) }; da = true }
            '\\' if zitat == Some('"') => if let Some(n) = z.next() { wort.push(n) },
            '%' => if z.next() == Some('%') { wort.push('%'); da = true },
            c if c.is_whitespace() && zitat.is_none() => { if da { aus.push(std::mem::take(&mut wort)); da = false } }
            c => { wort.push(c); da = true }
        }
    }
    if da { aus.push(wort) }
    aus.retain(|w| !w.is_empty() && w != "@@" && w != "@@u");
    aus
}

pub fn ordner() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/usr/share/applications"), "/usr/local/share/applications".into(), "/var/lib/flatpak/exports/share/applications".into()];
    if let Some(h) = std::env::var_os("HOME") { v.push(PathBuf::from(h).join(".local/share/flatpak/exports/share/applications")) }
    v
}
pub fn finden(kennung: &str) -> Option<PathBuf> {
    if kennung.contains('/') || kennung.starts_with('.') { return None }
    ordner().into_iter().map(|o| o.join(format!("{kennung}.desktop"))).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprache_und_sichtbarkeit() {
        let t = "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nName[de_CH]=x\nComment=c\nGenericName[de]=Verwaltung\nExec=a %u\nCategories=System;Utility;\n[Desktop Action x]\nName=falsch\n";
        let e = aus_text(t, "de").unwrap();
        assert_eq!((e.name.as_str(), e.kurz.as_str(), e.sichtbar), ("Dateien", "Verwaltung", true));
        assert_eq!(e.kategorien, ["System", "Utility"]);
        assert!(!aus_text("[Desktop Entry]\nName=a\nNoDisplay=true\n", "de").unwrap().sichtbar);
        assert!(!aus_text("[Desktop Entry]\nName=a\nOnlyShowIn=GNOME;\n", "de").unwrap().sichtbar);
        assert!(aus_text("[Desktop Entry]\nType=Link\nName=a\n", "de").is_none() && aus_text("", "de").is_none());
    }
    #[test]
    fn befehle() {
        assert_eq!(zerlegen("/usr/bin/a --x \"b c\" %U"), ["/usr/bin/a", "--x", "b c"]);
        assert_eq!(zerlegen("flatpak run --file-forwarding org.x @@u %U @@"), ["flatpak", "run", "--file-forwarding", "org.x"]);
        assert_eq!(zerlegen("a 100%% \"q\\\"r\""), ["a", "100%", "q\"r"]);
        assert!(finden("../../etc/x").is_none());
    }
}
