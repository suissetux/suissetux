// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einige Minuten nach dem Start, wenn er gelungen ist:
//! 1. Hat der Bildschirm gewechselt, entsteht das Bild zwischen Bootmenü und Startbild in der neuen Grösse; GRUB zöge das alte sonst in die Länge.
//! 2. Debian erneuert nach einem Update nur das Startabbild des neusten Kernels. Das ist gut so: Startet das neue nicht, bleibt der ältere Kernel mit seinem bewährten.
//!    Ist der Computer aber mit dem neuen gestartet, bekommt auch der ältere Kernel alles Neue (Entsperren, Treiber, Startbild). Sonst bliebe er für immer auf altem Stand.
use crate::{THEMA, startbild, startbild_neu, waechter};
use std::{collections::BTreeSet, fs, io, os::unix::fs::{MetadataExt, PermissionsExt}, path::Path, process::{Command, ExitCode, Stdio}};

/// Breite und Höhe aus dem Kopf einer PNG-Datei
fn png_mass(d: &[u8]) -> Option<(usize, usize)> { let z = |i: usize| d.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize); (d.get(..8)? == b"\x89PNG\r\n\x1a\n").then(|| Some((z(16)?, z(20)?)))? }
/// Kernel mit Startabbild, neuster zuerst
fn kernel(boot: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(boot).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_prefix("vmlinuz-").map(str::to_owned)).filter(|k| !k.contains("..") && boot.join(format!("initrd.img-{k}")).is_file()).collect();
    let z = |k: &str| -> Vec<u64> { k.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect() }; v.sort_by(|a, b| z(b).cmp(&z(a))); v
}
/// Welche älteren Kernel ein neues Startabbild brauchen. `start`: Zeitpunkt des Starts. Nur wenn der neuste läuft und mit seinem jetzigen Startabbild gestartet ist
fn veraltet(boot: &Path, laeuft: &str, start: i64) -> Vec<String> {
    let v = kernel(boot); let zeit = |k: &str| fs::metadata(boot.join(format!("initrd.img-{k}"))).map(|m| m.mtime()).ok(); let Some(neu) = v.first().filter(|k| *k == laeuft) else { return vec![] };
    let Some(z) = zeit(neu).filter(|z| *z < start) else { return vec![] }; v[1..].iter().filter(|k| zeit(k).is_some_and(|a| a < z)).cloned().collect()
}
/// Die Teile (Module von dracut), aus denen ein Startabbild besteht
fn teile(abbild: &Path) -> io::Result<BTreeSet<String>> {
    let a = Command::new("lsinitrd").args(["-f", "usr/lib/dracut/modules.txt"]).arg(abbild).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    let v: BTreeSet<String> = String::from_utf8_lossy(&a.stdout).split_whitespace().map(str::to_owned).collect(); if v.contains("base") { Ok(v) } else { Err(io::Error::other("die Teile des Startabbilds liessen sich nicht lesen")) }
}
/// dracut lässt ein Teil still weg, wenn es sich nicht vorbereiten lässt, und meldet trotzdem Erfolg. Ohne „console-setup“ wäre die Tastatur amerikanisch und das richtige Laufwerkspasswort falsch.
/// Was im bisherigen Startabbild und in dem des neusten Kernels steckt, muss darum auch im neuen stecken
fn fehlt(bisher: &BTreeSet<String>, neuster: &BTreeSet<String>, neu: &BTreeSet<String>) -> Vec<String> { bisher.intersection(neuster).filter(|t| !neu.contains(*t)).cloned().collect() }
/// Zuerst daneben, dann tauschen: Geht der Strom aus, bleibt das bisherige ganz
fn erneuern(boot: &Path, k: &str, neuster: &str) -> io::Result<()> {
    let ziel = boot.join(format!("initrd.img-{k}")); let neu = boot.join(format!(".initrd-{k}.neu")); let gross = fs::metadata(&ziel)?.len(); let platz = staende::kern::Lage::frei(boot);
    if platz < 3 * gross { return Err(io::Error::other("auf der Startpartition ist zu wenig Platz")) }
    let weg = |e: io::Error| { let _ = fs::remove_file(&neu); e }; let _ = fs::remove_file(&neu);
    if !Command::new("dracut").args(["--force", "--quiet", "--kver", k]).arg(&neu).stdin(Stdio::null()).status()?.success() { return Err(weg(io::Error::other("dracut ist gescheitert"))) }
    // Ein Startabbild ist nie plötzlich viel kleiner; dann fehlte etwas
    if fs::metadata(&neu).map_err(weg)?.len() < gross / 2 { return Err(weg(io::Error::other("das neue Startabbild ist zu klein"))) }
    let f = (|| Ok(fehlt(&teile(&ziel)?, &teile(&boot.join(format!("initrd.img-{neuster}")))?, &teile(&neu)?)))().map_err(weg)?; if !f.is_empty() { return Err(weg(io::Error::other(format!("im neuen Startabbild fehlt: {}", f.join(", "))))) }
    (|| { fs::set_permissions(&neu, fs::Permissions::from_mode(0o600))?; fs::File::open(&neu)?.sync_all()?; fs::rename(&neu, &ziel)?; fs::File::open(boot)?.sync_all() })().map_err(weg)
}
pub fn lauf() -> ExitCode {
    // Dieselbe Sperre wie apt und dpkg; sie gilt, bis dieses Programm endet
    let Ok(_sperre) = staende::kontrolle::frei_von_paketen() else { println!("Gerade werden Pakete eingerichtet, beim nächsten Start wieder"); return ExitCode::SUCCESS };
    let bild = Path::new(THEMA).join("start.png"); let schirm = startbild::angeschlossen(Path::new("/sys/class/drm")); let ist = fs::read(&bild).ok().and_then(|d| png_mass(&d));
    let neues_bild = schirm.filter(|s| ist.is_some_and(|i| i != *s)); let boot = Path::new("/boot");
    let text = |p: &str| fs::read_to_string(p).unwrap_or_default(); let start = text("/proc/stat").lines().find_map(|z| z.strip_prefix("btime ")?.trim().parse().ok()).unwrap_or(0);
    let laeuft = text("/proc/sys/kernel/osrelease"); let alte = veraltet(boot, laeuft.trim(), start); if neues_bild.is_none() && alte.is_empty() { return ExitCode::SUCCESS }
    waechter("vorher"); let mut gut = true;
    if let Some(s) = neues_bild { match startbild_neu(s) { Ok(()) => println!("Bild beim Start neu in {} × {}", s.0, s.1), Err(e) => { eprintln!("Bild beim Start: {e}"); gut = false } } }
    for k in &alte { match erneuern(boot, k, laeuft.trim()) { Ok(()) => println!("Startabbild von {k} nachgezogen"), Err(e) => { eprintln!("Startabbild von {k}: {e}"); gut = false } } }
    waechter("nachher"); if gut { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mass() { let d = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../boot/grub/hintergrund.png")).unwrap(); let (b, h) = png_mass(&d).unwrap(); assert!(b > 600 && h > 400 && b < 9000); assert_eq!(png_mass(b"GIF89a"), None); assert_eq!(png_mass(&d[..18]), None) }
    #[test] fn kein_teil_fehlt_still() {
        let m = |t: &str| t.split(' ').map(str::to_owned).collect::<BTreeSet<_>>(); let voll = m("base console-setup crypt plymouth"); assert!(fehlt(&voll, &voll, &voll).is_empty()); assert_eq!(fehlt(&voll, &voll, &m("base crypt plymouth")), ["console-setup"]);
        // Ein mit dem Update weggefallenes oder neues Teil hält nichts auf
        assert!(fehlt(&m("base alt crypt"), &m("base crypt neu"), &m("base crypt neu")).is_empty())
    }
    #[test] fn nur_nach_gutem_start() {
        let o = std::env::temp_dir().join(format!("sx-nach-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(&o).unwrap(); let (neu, alt) = ("7.3.8+deb13-amd64", "6.12.124+deb13-amd64");
        let setzen = |k: &str, zeit: u64| { fs::write(o.join(format!("vmlinuz-{k}")), "x").unwrap(); let d = fs::File::create(o.join(format!("initrd.img-{k}"))).unwrap(); d.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(zeit)).unwrap() };
        setzen(alt, 100); setzen(neu, 200); assert_eq!(kernel(&o), [neu, alt]);
        assert_eq!(veraltet(&o, neu, 300), [alt]); assert!(veraltet(&o, neu, 150).is_empty(), "noch nicht neu gestartet"); assert!(veraltet(&o, alt, 300).is_empty(), "der ältere läuft, das neue ist nicht bewährt");
        setzen(alt, 250); assert!(veraltet(&o, neu, 300).is_empty(), "schon nachgezogen"); fs::remove_file(o.join(format!("initrd.img-{alt}"))).unwrap(); assert_eq!(kernel(&o), [neu]); fs::remove_dir_all(&o).unwrap()
    }
}
