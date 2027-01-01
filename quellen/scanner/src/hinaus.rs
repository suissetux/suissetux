// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! Weitergeben: drucken, per E-Mail senden, in einem anderen Programm bearbeiten (ScannedImagePrinter, ThunderbirdEmailProvider, OpenWith und ExternalEditorSession aus NAPS2)
use crate::{ablage::{self, Zwischen}, bild::Bild, dienste::desktop, konfig::Postart, speicher::Seite, texte::t}; use std::{path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex, time::SystemTime};
fn los(c: &mut Command) -> Result<(), String> { let mut k = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?; std::thread::spawn(move || { let _ = k.wait(); }); Ok(()) }

/// Seite „Firewall“ der Einstellungen
pub fn firewall() { std::thread::spawn(|| if !desktop("Einstellungen", "firewall") { let _ = los(Command::new("suieinstellungen").arg("firewall")); }); }

// ---- Drucken ----
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Seiten2 { #[default] Eins, Lang, Kurz }
impl Seiten2 { pub const ALLE: [Self; 3] = [Self::Eins, Self::Lang, Self::Kurz]; }
#[derive(Clone, Debug, Default)] pub struct Druck { pub drucker: String, pub kopien: u32, pub grau: bool, pub seiten: Seiten2 }
/// Eingerichtete Drucker und der Standarddrucker
pub fn drucker() -> (Vec<String>, Option<String>) { let f = |a: &str| Command::new("lpstat").arg(a).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); (f("-e").lines().map(|z| z.trim().to_owned()).filter(|z| !z.is_empty()).collect(), f("-d").split_once(": ").map(|z| z.1.trim().to_owned())) }
fn lp(d: &Druck, pdf: &Path) -> Vec<String> { let mut a: Vec<String> = ["-d", &d.drucker, "-n", &d.kopien.clamp(1, 999).to_string(), "-t", "Sui-Scanner", "-o", "print-scaling=fit", "-o", match d.seiten { Seiten2::Eins => "sides=one-sided", Seiten2::Lang => "sides=two-sided-long-edge", Seiten2::Kurz => "sides=two-sided-short-edge" }].map(Into::into).into(); if d.grau { a.extend(["-o".into(), "print-color-mode=monochrome".into()]) } a.extend(["--".into(), pdf.display().to_string()]); a }
/// Jede Seite wird eingepasst; CUPS dreht sie passend zum Papier
pub fn drucken(d: &Druck, pdf: &[u8]) -> Result<(), String> { let z = Zwischen::neu("druck")?; let p = z.pfad().join("seiten.pdf"); ablage::schreiben(&p, pdf)?; let o = Command::new("lp").args(lp(d, &p)).stdin(Stdio::null()).output().map_err(|e| e.to_string())?; if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()) } }

// ---- E-Mail ----
#[derive(Clone, Debug, Default)] pub struct Nachricht { pub betreff: String, pub text: String, pub an: Vec<String>, pub kopie: Vec<String>, pub blind: Vec<String> }
pub fn postarten() -> Vec<Postart> { [(Postart::Thunderbird, "thunderbird"), (Postart::Standard, "xdg-email")].into_iter().filter(|(_, p)| kern::apps::im_pfad(p)).map(|p| p.0).collect() }
pub fn uri(p: &Path) -> String { use std::os::unix::ffi::OsStrExt; p.as_os_str().as_bytes().iter().fold("file://".into(), |mut o, b| { if b.is_ascii_alphanumeric() || b"/-_.~".contains(b) { o.push(*b as char) } else { o.push_str(&format!("%{b:02X}")) } o }) }
static ANHAENGE: Mutex<Vec<Zwischen>> = Mutex::new(vec![]);
/// Am Ende die Anhänge liegen lassen: Das Mailprogramm liest sie erst beim Senden. Nach einer Woche räumt ein Start sie weg (`ablage::aufraeumen`)
pub fn behalten() { for z in ANHAENGE.lock().unwrap().drain(..) { std::mem::forget(z) } }
pub fn anhang(name: &str, d: &[u8]) -> Result<PathBuf, String> { let z = Zwischen::neu("mail")?; let p = z.pfad().join(name.replace(['/', '\0'], "_")); ablage::schreiben(&p, d)?; ANHAENGE.lock().unwrap().push(z); Ok(p) }
fn verfassen(n: &Nachricht, dateien: &[PathBuf], text: Option<&Path>) -> String { let q = |t: &str| t.replace('\'', "’").replace(['\n', '\r'], " "); let mut v = vec![format!("attachment='{}'", dateien.iter().map(|p| uri(p)).collect::<Vec<_>>().join(","))]; if !n.betreff.is_empty() { v.push(format!("subject='{}'", q(&n.betreff))) } for (k, l) in [("to", &n.an), ("cc", &n.kopie), ("bcc", &n.blind)] { if !l.is_empty() { v.push(format!("{k}='{}'", q(&l.join(",")))) } } if let Some(p) = text { v.push(format!("message='{}'", q(&p.display().to_string()))) } v.join(",") }
/// Öffnet ein neues E-Mail mit Anhang; gesendet wird im Mailprogramm
pub fn mail(art: Postart, n: &Nachricht, dateien: &[PathBuf]) -> Result<(), String> { match art { Postart::Thunderbird => { let text = if n.text.is_empty() { None } else { Some(anhang("text.txt", n.text.as_bytes())?) }; post("thunderbird", vec!["-compose".into(), verfassen(n, dateien, text.as_deref())]) } Postart::Standard => post("xdg-email", standard(n, dateien)) } }
fn post(programm: &'static str, a: Vec<String>) -> Result<(), String> { if desktop("Verfassen", (programm, a.clone())) { Ok(()) } else { los(Command::new(programm).args(a)) } }
fn standard(n: &Nachricht, dateien: &[PathBuf]) -> Vec<String> {
    let mut c = vec!["--utf8".to_owned()]; for (k, v) in [("--subject", &n.betreff), ("--body", &n.text)] { if !v.is_empty() { c.extend([k.to_owned(), v.clone()]) } } for (k, l) in [("--cc", &n.kopie), ("--bcc", &n.blind)] { for a in l { c.extend([k.to_owned(), a.clone()]) } }
    for p in dateien { c.extend(["--attach".into(), p.display().to_string()]) } c.extend(n.an.iter().filter(|a| !a.starts_with('-') && !a.is_empty()).cloned()); c
}

// ---- Bearbeiten mit … ----
#[derive(Clone, Debug, PartialEq)] pub struct Programm { pub id: String, pub name: String, pub symbol: String }
/// Programme, die JPEG öffnen können
pub fn programme() -> Vec<Programm> { let mut v: Vec<Programm> = kern::apps::alle().into_iter().filter(|a| !a.id.contains("suiscanner") && !a.kategorien.iter().any(|k| k == "WebBrowser") && a.arten.iter().any(|x| x == "image/jpeg")).map(|a| Programm { id: a.id, name: a.name, symbol: a.symbol }).collect(); v.sort_by_key(|p| p.name.to_lowercase()); v.dedup_by(|a, b| a.id == b.id); v }
pub fn oeffnen(id: &str, dateien: &[PathBuf]) -> Result<(), String> { let a = kern::apps::alle().into_iter().find(|a| a.id == id).ok_or_else(|| t("Dieses Programm ist nicht mehr installiert.").to_owned())?; let d: Vec<String> = dateien.iter().map(|p| p.display().to_string()).collect(); if desktop("OeffnenMit", (id.to_owned(), d.clone())) { return Ok(()) } let einzeln = !a.exec.contains("%F") && !a.exec.contains("%U"); for g in d.chunks(if einzeln { 1 } else { d.len().max(1) }) { let b = a.befehl(&a.exec, g); let (p, r) = b.split_first().ok_or("leerer Befehl")?; los(Command::new(p).args(r))? } Ok(()) }
/// Seite, die gerade ausserhalb bearbeitet wird; Änderungen an der Datei kommen zurück
pub struct Bearbeitung { pub nr: u64, pub pfad: PathBuf, _ordner: Zwischen, stand: Option<(SystemTime, u64)>, neu: Option<(SystemTime, u64)> }
fn stand(p: &Path) -> Option<(SystemTime, u64)> { let m = std::fs::metadata(p).ok()?; Some((m.modified().ok()?, m.len())) }
impl Bearbeitung {
    pub fn neu(s: &Seite, stelle: usize) -> Result<Self, String> { let z = Zwischen::neu("bearbeiten")?; let b = s.bild()?; let (p, j) = (b.png()?, b.jpeg(s.guete.max(75)).unwrap_or_default()); let klein = b.sw || s.verlustfrei || j.is_empty() || p.len() <= j.len(); let pfad = z.pfad().join(format!("{}{}.{}", t("Seite"), stelle + 1, if klein { "png" } else { "jpg" })); ablage::schreiben(&pfad, if klein { &p } else { &j })?; Ok(Self { nr: s.nr, stand: stand(&pfad), neu: None, pfad, _ordner: z }) }
    /// Neues Bild, sobald die Datei seit dem letzten Mal geändert und zu Ende geschrieben ist
    pub fn geaendert(&mut self) -> Option<Bild> { let j = stand(&self.pfad); if j.is_none() || j == self.stand { return None } if self.neu != j { self.neu = j; return None } let b = Bild::datei(&self.pfad).ok()?; self.stand = j; Some(b) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn befehle() {
        let d = Druck { drucker: "Büro".into(), kopien: 0, grau: true, seiten: Seiten2::Lang }; let a = lp(&d, Path::new("/x/-a.pdf")); assert_eq!(a[a.len() - 2..], ["--", "/x/-a.pdf"]); assert!(a.contains(&"1".to_owned()) && a.contains(&"sides=two-sided-long-edge".to_owned()));
        let n = Nachricht { betreff: "L'été'\nx".into(), an: vec!["a@example.org".into()], ..Default::default() }; assert_eq!(verfassen(&n, &["/t/ä 'b.pdf".into(), "/t/c.pdf".into()], None), "attachment='file:///t/%C3%A4%20%27b.pdf,file:///t/c.pdf',subject='L’été’ x',to='a@example.org'");
        let n = Nachricht { betreff: "-x".into(), an: vec!["a@example.org".into(), "--attach".into()], kopie: vec!["c@example.org".into()], ..Default::default() }; assert_eq!(standard(&n, &["/t/c.pdf".into()]), ["--utf8", "--subject", "-x", "--cc", "c@example.org", "--attach", "/t/c.pdf", "a@example.org"]);
    }
    #[test] fn aussen_bearbeiten() { let _e = crate::speicher::tests::SPERRE_.lock().unwrap(); let si = crate::speicher::Sitzung::neu().unwrap(); let s = si.ablegen(&crate::bild::tests::seite(100, 140), 75, true).unwrap(); let mut b = Bearbeitung::neu(&s, 0).unwrap(); assert!(b.geaendert().is_none()); std::fs::write(&b.pfad, Bild::neu(50, 60, 3).png().unwrap()).unwrap(); assert!(b.geaendert().is_none()); assert_eq!(b.geaendert().unwrap().b, 50); assert!(b.geaendert().is_none()); drop(s); si.schliessen(false) }
}
