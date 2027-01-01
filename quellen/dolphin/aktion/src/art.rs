// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was ist es für eine Datei? Schnell: Endung, sonst ein Blick in die ersten Bytes.
use std::{io::Read, os::unix::fs::PermissionsExt, path::{Path, PathBuf}};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Druck { Direkt, Bild, Text, Buero }
const DIREKT: &[&str] = &["pdf", "ps", "eps"];
const BILD: &[&str] = &["jpg", "jpeg", "jpe", "jfif", "png", "webp", "gif", "bmp", "tif", "tiff"];
const BUERO: &[&str] = &["odt", "ott", "fodt", "ods", "ots", "fods", "odp", "otp", "fodp", "doc", "dot", "docx", "dotx", "docm", "dotm", "rtf", "xls", "xlt", "xlsx", "xltx", "xlsm", "xltm", "xlsb", "csv", "tsv", "ppt", "pot", "pps", "pptx", "potx", "ppsx", "pptm", "potm", "ppsm"];
const TEXT: &[&str] = &["txt", "text", "log", "md", "ini", "conf", "cfg", "json", "toml", "yaml", "yml", "srt", "tex", "sh", "py", "rs", "c", "h", "cpp", "java", "js", "css", "sql", "diff", "patch"];
/// Diese sehen beim Hineinschauen wie Text aus, als Quelltext gedruckt nützt es aber niemandem
const KEIN_TEXT: &[&str] = &["svg", "html", "htm", "xhtml", "xml", "desktop", "eml", "ics", "vcf", "drawio"];
const ARCHIV: &[&str] = &["zip", "7z", "rar", "tar", "tgz", "tbz", "tbz2", "txz", "tzst", "tlz", "gz", "bz2", "xz", "zst", "lz", "lzma", "lz4", "cpio", "cab", "arj", "lha", "lzh"];
pub fn endung(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn druck(p: &Path) -> Option<Druck> {
    if !p.is_file() { return None } let e = endung(p); let e = e.as_str();
    if DIREKT.contains(&e) { return Some(Druck::Direkt) } if BILD.contains(&e) { return Some(Druck::Bild) } if BUERO.contains(&e) { return Some(Druck::Buero) } if TEXT.contains(&e) { return Some(Druck::Text) }
    if KEIN_TEXT.contains(&e) || ARCHIV.contains(&e) { return None }
    let k = kopf(p)?;
    if k.starts_with(b"%PDF-") { Some(Druck::Direkt) } else if k.starts_with(b"\xff\xd8\xff") || k.starts_with(b"\x89PNG\r\n") { Some(Druck::Bild) } else if ist_text(&k) { Some(Druck::Text) } else { None }
}
fn kopf(p: &Path) -> Option<Vec<u8>> { let mut v = vec![]; std::fs::File::open(p).ok()?.take(4096).read_to_end(&mut v).ok()?; Some(v) }
fn ist_text(k: &[u8]) -> bool {
    if k.is_empty() || k.contains(&0) { return false }
    // Ein am Rand zerschnittenes Zeichen ist kein Fehler
    match std::str::from_utf8(k) { Ok(_) => true, Err(e) => e.error_len().is_none() && e.valid_up_to() > 0 }
}
pub fn hintergrund(p: &Path) -> bool { p.is_file() && p.to_str().is_some() && matches!(endung(p).as_str(), "jpg" | "jpeg" | "png" | "webp") }
pub fn drehbar(p: &Path) -> bool { p.is_file() && matches!(endung(p).as_str(), "jpg" | "jpeg" | "jpe" | "jfif" | "png") && schreibbar(p) && p.parent().is_some_and(schreibbar) }
pub fn archiv(p: &Path) -> bool { p.is_file() && ARCHIV.contains(&endung(p).as_str()) }
pub fn schreibbar(p: &Path) -> bool { rustix::fs::access(p, rustix::fs::Access::WRITE_OK).is_ok() }
/// Gemeinsamer Ordner aller Dateien
pub fn ordner(d: &[PathBuf]) -> Option<&Path> { let o = d.first()?.parent()?; d.iter().all(|x| x.parent() == Some(o)).then_some(o) }
/// „Bericht.tar.gz“ -> („Bericht“, „.tar.gz“). Ein Punkt am Anfang gehört zum Namen.
pub fn stamm(name: &str) -> (&str, &str) {
    let k = name.to_lowercase(); for e in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] { if k.len() == name.len() && k.ends_with(e) && name.len() > e.len() { return name.split_at(name.len() - e.len()) } }
    match name.rfind('.') { Some(i) if i > 0 && i + 1 < name.len() && name.len() - i <= 12 && !name[i..].contains(' ') => name.split_at(i), _ => (name, "") }
}
/// Noch nicht vergebener Pfad: „Name.txt“, „Name (2).txt“ … Auch kaputte Verknüpfungen zählen als vergeben.
pub fn frei(ordner: &Path, stamm: &str, endung: &str) -> PathBuf {
    let mut n = 1u32; loop { let p = ordner.join(if n == 1 { format!("{stamm}{endung}") } else { format!("{stamm} ({n}){endung}") }); if std::fs::symlink_metadata(&p).is_err() { return p } n += 1 }
}
pub fn name(p: &Path) -> String { p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned() }
/// Eigener Ordner im Laufzeitverzeichnis, nur für den Benutzer lesbar. Verschwindet mit dem Wert.
pub struct Zwischen(pub PathBuf);
impl Zwischen {
    pub fn neu() -> std::io::Result<Self> {
        let o = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir() && schreibbar(p)).unwrap_or_else(std::env::temp_dir);
        for i in 0..100u32 {
            let p = o.join(format!("suissetux-aktion-{}-{i}", std::process::id()));
            match std::fs::DirBuilder::new().create(&p) { Ok(()) => { std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700))?; return Ok(Self(p)) } Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }
}
impl Drop for Zwischen { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn staemme() { assert_eq!(stamm("a.tar.gz"), ("a", ".tar.gz")); assert_eq!(stamm(".bashrc"), (".bashrc", "")); assert_eq!(stamm("Dr. Müller"), ("Dr. Müller", "")); assert_eq!(stamm("b.TXT"), ("b", ".TXT")); assert_eq!(stamm("x."), ("x.", "")) }
    #[test] fn arten_und_freie_namen() {
        let z = Zwischen::neu().unwrap(); let o = &z.0; let w = |n: &str, d: &[u8]| { let p = o.join(n); std::fs::write(&p, d).unwrap(); p };
        assert_eq!(druck(&w("-a b\nc.PDF", b"%PDF-1")), Some(Druck::Direkt)); assert_eq!(druck(&w("LIESMICH", "Grüezi".as_bytes())), Some(Druck::Text)); assert_eq!(druck(&w("x.bin", &[0, 1, 2])), None); assert_eq!(druck(&w("leer", b"")), None);
        assert_eq!(druck(&w("t.docx", b"PK")), Some(Druck::Buero)); assert_eq!(druck(&w("t.svg", b"<svg/>")), None); assert_eq!(druck(o), None); assert!(archiv(&w("a.tar.xz", b"")) && !archiv(o));
        assert_eq!(frei(o, "t", ".docx"), o.join("t (2).docx")); std::os::unix::fs::symlink("/gibt/es/nicht", o.join("k")).unwrap(); assert_eq!(frei(o, "k", ""), o.join("k (2)"));
        let mut lang = vec![b'a'; 4095]; lang.extend("ü".as_bytes()); assert_eq!(druck(&w("lang", &lang)), Some(Druck::Text));
        let p = o.clone(); drop(z); assert!(!p.exists());
    }
}
