// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// bootmenue: stellt Startbild (Plymouth) und Bootmenü (GRUB) auf die Systemsprache um. Als root, nach jedem Wechsel der Sprache.
// Danach braucht es neue Startabbilder und update-grub; „bootmenue --alles“ erledigt beides. „bootmenue nachziehen“ läuft einige Minuten nach jedem Start, siehe nachziehen.rs.  SPDX-License-Identifier: GPL-3.0-or-later
mod nachziehen;
mod startbild;
use std::{fs, io, path::Path, process::{Command, ExitCode}};

const TEXTE: &str = "/usr/share/suissetux/boot/texte";
const PLYMOUTH: &str = "/usr/share/plymouth/themes/suissetux";
const VORLAGE: &str = "/usr/share/suissetux/boot/grub";
const MENUE: &str = "/usr/share/suissetux/boot/menue";
const THEMA: &str = "/boot/grub/themes/suissetux";

/// Hauptsprache aus /etc/locale.conf; unbekannte Sprachen werden Englisch
fn sprache(datei: &str) -> &'static str {
    let l = datei.lines().find_map(|z| z.trim().strip_prefix("LANG=")).unwrap_or("").trim_matches(['"', '\'']);
    match l.split(['_', '.', '@']).next().unwrap_or("") { "de" => "de", "fr" => "fr", "it" => "it", _ => "en" }
}
fn kopieren(von: &Path, nach: &Path) -> io::Result<()> {
    fs::create_dir_all(nach)?;
    for e in fs::read_dir(von)? { let e = e?; if e.file_type()?.is_file() { fs::copy(e.path(), nach.join(e.file_name()))?; } }
    Ok(())
}
fn anwenden() -> io::Result<()> {
    let s = sprache(&fs::read_to_string("/etc/locale.conf").unwrap_or_default());
    kopieren(&Path::new(TEXTE).join(s), Path::new(PLYMOUTH))?;
    // Bildteile einer älteren Fassung weg: GRUB nähme sie sonst weiter dazu
    for e in fs::read_dir(THEMA).into_iter().flatten().flatten() { let n = e.file_name(); if ["kasten", "wahl_", "eng_", "frei_", "leer_", "voll_", "theme", "figtree-"].iter().any(|v| n.to_string_lossy().starts_with(v)) && !Path::new(VORLAGE).join(&n).exists() { fs::remove_file(e.path())? } }
    kopieren(Path::new(VORLAGE), Path::new(THEMA))?;
    let bilder = Path::new(MENUE).join(s);
    kopieren(&bilder, &Path::new(THEMA).join("icons"))?;
    fs::copy(bilder.join("hinweis.png"), Path::new(THEMA).join("hinweis.png"))?;
    startbild_neu(startbild::bildschirm(Path::new("/sys/class/drm")))
}
fn startbild_neu((b, h): (usize, usize)) -> io::Result<()> { startbild::speichern(&startbild::fuer_grub(startbild::zeichnen(Path::new(PLYMOUTH), b, h)?), (b, h), &Path::new(THEMA).join("start.png")) }
/// Eigene Änderungen an den Startdateien meldet dieses Programm dem Startwächter, sonst warnte er davor
fn waechter(was: &str) { let p = "/usr/lib/suissetux/startwaechter"; if Path::new("/dev/mapper/cryptroot").exists() && Path::new(p).exists() { let _ = Command::new(p).arg(was).status(); } }

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("nachziehen") { return nachziehen::lauf() }
    waechter("vorher"); let e = lauf(); waechter("nachher"); e
}
fn lauf() -> ExitCode {
    if let Err(e) = anwenden() { eprintln!("bootmenue: {e}"); return ExitCode::FAILURE; }
    if std::env::args().nth(1).as_deref() == Some("--alles") {
        for b in [&["dracut", "--force", "--regenerate-all"][..], &["update-grub"]] {
            if !Command::new(b[0]).args(&b[1..]).status().is_ok_and(|s| s.success()) { eprintln!("bootmenue: {} ist gescheitert", b[0]); return ExitCode::FAILURE; }
        }
    }
    ExitCode::SUCCESS
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sprachen() {
        for (d, s) in [("LANG=de_CH.UTF-8\n", "de"), ("LC_PAPER=x\nLANG=\"fr_CH.UTF-8\"\n", "fr"), ("LANG=it_IT", "it"), ("LANG=rm_CH.UTF-8", "en"), ("", "en")] { assert_eq!(sprache(d), s, "{d}") }
    }
}
