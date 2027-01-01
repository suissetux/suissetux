// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startdateien (.desktop) der installierten Programme: Name, Symbol und was sie starten
use crate::{Wurzel, lesen, sauber};
pub const ORDNER: [&str; 4] = ["/usr/local/share/applications", "/usr/share/applications", "/var/lib/flatpak/exports/share/applications", "/var/lib/snapd/desktop/applications"];
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Startdatei { pub kennung: String, pub pfad: String, pub name: String, pub symbol: String, pub programm: String, pub worte: String, pub versteckt: bool }

pub fn alle(w: &Wurzel) -> Vec<Startdatei> {
    let mut aus: Vec<Startdatei> = vec![];
    for o in ORDNER { let mut v: Vec<_> = std::fs::read_dir(w.p(o)).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".desktop")).collect(); v.sort(); v.truncate(8192);
        for n in v { let k = n.trim_end_matches(".desktop"); if kennung_ok(k) && !aus.iter().any(|s| s.kennung == k) && let Some(t) = lesen(&w.p(o).join(&n), 256 << 10) && let Some(s) = lesen_text(&t) { aus.push(Startdatei { kennung: k.into(), pfad: format!("{o}/{n}"), ..s }) } } }
    aus
}
/// Sie wird später gestartet: nur schlichte Namen, nie ein Schalter
fn kennung_ok(s: &str) -> bool { (1..=200).contains(&s.len()) && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b)) }
fn lesen_text(t: &str) -> Option<Startdatei> {
    let mut s = Startdatei::default(); let mut drin = false; let mut app = false;
    for z in t.lines() { let z = z.trim(); if z.starts_with('[') { drin = z == "[Desktop Entry]"; continue } if !drin { continue } let Some((k, v)) = z.split_once('=') else { continue }; let v = v.trim();
        match k.trim() { "Type" => app = v == "Application", "Name" => s.name = sauber(v, 60), "Icon" => s.symbol = if v.len() <= 512 && sauber(v, 512) == v { v.into() } else { String::new() }, "Exec" => s.programm = programm(v), "NoDisplay" | "Hidden" => s.versteckt |= v == "true",
            "Comment" | "GenericName" | "Keywords" => { s.worte.push_str(&v.to_lowercase()); s.worte.push('\n') } _ => {} } }
    (app && !s.name.is_empty()).then_some(s)
}
/// Das Programm aus der Startzeile, ohne `env NAME=wert` davor
fn programm(z: &str) -> String {
    let mut worte = vec![]; let (mut w, mut in_zeichen, mut etwas) = (String::new(), false, false); let mut c = z.chars();
    while let Some(x) = c.next() { match x { '"' => { in_zeichen = !in_zeichen; etwas = true } '\\' if in_zeichen => w.extend(c.next()), ' ' if !in_zeichen => { if etwas || !w.is_empty() { worte.push(std::mem::take(&mut w)) } etwas = false } x => w.push(x) } } if etwas || !w.is_empty() { worte.push(w) }
    worte.into_iter().find(|w| !matches!(w.as_str(), "env" | "/usr/bin/env" | "sh" | "/bin/sh" | "/usr/bin/sh" | "-c" | "pkexec" | "/usr/bin/pkexec") && !w.contains('=')).unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn eine() {
        let s = lesen_text("[Desktop Entry]\nType=Application\nName=ESET Endpoint\nName[de]=x\nIcon=/opt/eset/eea/a.png\nExec=env A=1 \"/opt/eset/eea/lib/egui\" --x %u\nKeywords=Antivirus;Scan;\n[Desktop Action a]\nName=y\nExec=z\n").unwrap();
        assert_eq!((s.name.as_str(), s.symbol.as_str(), s.programm.as_str(), s.worte.as_str(), s.versteckt), ("ESET Endpoint", "/opt/eset/eea/a.png", "/opt/eset/eea/lib/egui", "antivirus;scan;\n", false));
        assert!(lesen_text("[Desktop Entry]\nType=Link\nName=a\n").is_none()); assert!(lesen_text("").is_none()); assert_eq!(programm("\"/opt/a b/c\" %U"), "/opt/a b/c"); assert_eq!(programm(""), "");
        assert!(kennung_ok("org.kde.kate") && !kennung_ok("--x") && !kennung_ok("a b") && !kennung_ok("../a"));
    }
}
