// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zwischenablage mit Verlauf: was gemerkt wird, in welcher Reihenfolge und was einen Neustart überdauert
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Arc};

/// Daran erkennt der Dienst, was er selbst angeboten hat
pub const MARKE: &str = "application/x-suissetux-ablage";
/// So viele Einträge ohne Nadel bleiben im Verlauf, wie bei Windows 11
pub const ANZAHL: usize = 25;
/// Und zusammen höchstens so viele Bytes: Bilder vom Bildschirm sind gross
const SPEICHER: usize = 96 << 20;
/// Grösser wird nichts gemerkt
pub const TEXT_MAX: usize = 4 << 20; pub const BILD_MAX: usize = 48 << 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Inhalt { Text { text: Arc<str>, html: Option<Arc<str>> }, /// PNG
    Bild(Arc<[u8]>), /// Adressen `file://…`, je Zeile eine
    Dateien(Arc<str>) }
impl Inhalt {
    pub fn gleich(&self, o: &Self) -> bool { match (self, o) { (Inhalt::Text { text: a, .. }, Inhalt::Text { text: b, .. }) => a == b, _ => self == o } }
    fn bytes(&self) -> usize { match self { Inhalt::Text { text, html } => text.len() + html.as_ref().map_or(0, |h| h.len()), Inhalt::Bild(b) => b.len(), Inhalt::Dateien(d) => d.len() } }
    /// Aus gelesenem Text und Adressen den passenden Eintrag bilden; nur Leerraum zählt nicht
    pub fn aus(text: Option<String>, html: Option<String>, adressen: Option<String>, bild: Option<Vec<u8>>) -> Option<Self> {
        if let Some(a) = adressen { let v: Vec<&str> = a.lines().map(str::trim).filter(|z| !z.is_empty() && !z.starts_with('#')).collect(); if !v.is_empty() && v.iter().all(|z| z.starts_with("file:///")) { return Some(Inhalt::Dateien(v.join("\n").into())) } }
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) { return Some(Inhalt::Text { text: t.into(), html: html.filter(|h| !h.trim().is_empty()).map(Into::into) }) }
        bild.filter(|b| b.starts_with(b"\x89PNG")).map(|b| Inhalt::Bild(b.into()))
    }
    /// Pfade der kopierten Dateien
    pub fn pfade(&self) -> Vec<PathBuf> { match self { Inhalt::Dateien(d) => d.lines().filter_map(|z| z.strip_prefix("file://")).map(entziffern).collect(), _ => vec![] } }
    /// Was anderen Programmen angeboten wird: Art und Inhalt. Text gibt es unter allen Namen, nach denen auch ältere X11-Programme fragen.
    pub fn arten(&self) -> Vec<(&'static str, Arc<[u8]>)> {
        let text = |s: &str| { let b: Arc<[u8]> = s.as_bytes().into(); ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING", "STRING", "TEXT"].map(|n| (n, b.clone())) }; let mut v = vec![(MARKE, Arc::from(&b"1"[..]))];
        match self {
            Inhalt::Text { text: t, html } => { v.extend(text(t)); if let Some(h) = html { v.push(("text/html", h.as_bytes().into())) } }
            Inhalt::Bild(b) => v.push(("image/png", b.clone())),
            Inhalt::Dateien(d) => { v.push(("text/uri-list", d.lines().map(|z| format!("{z}\r\n")).collect::<String>().into_bytes().into())); v.push(("x-special/gnome-copied-files", format!("copy\n{d}").into_bytes().into())); v.extend(text(&self.pfade().iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"))) }
        } v
    }
}
fn entziffern(s: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt; let b = s.as_bytes(); let mut v = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() { if b[i] == b'%' && let Some(n) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n); i += 3 } else { v.push(b[i]); i += 1 } } std::ffi::OsString::from_vec(v).into()
}
#[derive(Clone, Debug)]
pub struct Eintrag { pub nr: u64, pub inhalt: Inhalt, pub zeit: DateTime<Local>, pub fest: bool }
#[derive(Serialize, Deserialize, Default)] #[serde(default)]
struct Gespeichert { text: Option<String>, html: Option<String>, bild: Option<String>, dateien: Option<String>, zeit: Option<DateTime<Local>> }
/// Neustes zuerst. Nur Angeheftetes kommt auf die Festplatte, und nur für den Benutzer lesbar.
pub struct Verlauf { v: Vec<Eintrag>, nr: u64, ordner: PathBuf }
impl Verlauf {
    pub fn ordner() -> PathBuf { crate::daten_ordner().join("suissetux/zwischenablage") }
    pub fn laden(ordner: PathBuf) -> Self {
        let mut s = Self { v: vec![], nr: 0, ordner }; let d = s.ordner.join("liste.json"); let Ok(t) = std::fs::read_to_string(&d) else { return s };
        let l: Vec<Gespeichert> = match serde_json::from_str(&t) { Ok(l) => l, Err(e) => { eprintln!("{}: {e}", d.display()); let _ = std::fs::rename(&d, d.with_extension("fehlerhaft")); return s } };
        for g in l { let bild = g.bild.filter(|b| !b.contains('/')).and_then(|b| std::fs::read(s.ordner.join(b)).ok()); if let Some(inhalt) = Inhalt::aus(g.text, g.html, g.dateien, bild) { s.nr += 1; s.v.push(Eintrag { nr: s.nr, inhalt, zeit: g.zeit.unwrap_or_else(Local::now), fest: true }) } } s
    }
    pub fn alle(&self) -> &[Eintrag] { &self.v }
    pub fn finden(&self, nr: u64) -> Option<&Eintrag> { self.v.iter().find(|e| e.nr == nr) }
    /// Neu Kopiertes kommt nach oben; schon Bekanntes rückt nur vor und behält seine Nadel
    pub fn aufnehmen(&mut self, inhalt: Inhalt, zeit: DateTime<Local>) -> u64 {
        if let Some(i) = self.v.iter().position(|e| e.inhalt.gleich(&inhalt)) { let mut e = self.v.remove(i); e.zeit = zeit; e.inhalt = inhalt; let nr = e.nr; self.v.insert(0, e); return nr }
        self.nr += 1; self.v.insert(0, Eintrag { nr: self.nr, inhalt, zeit, fest: false }); self.kuerzen(); self.nr
    }
    fn kuerzen(&mut self) { let (mut n, mut b) = (0, 0); self.v.retain(|e| { if e.fest { return true } n += 1; b += e.inhalt.bytes(); n == 1 || n <= ANZAHL && b <= SPEICHER }) }
    pub fn loeschen(&mut self, nr: u64) { let fest = self.finden(nr).is_some_and(|e| e.fest); self.v.retain(|e| e.nr != nr); if fest { self.speichern() } }
    /// Angeheftetes bleibt
    pub fn leeren(&mut self) { self.v.retain(|e| e.fest) }
    pub fn anheften(&mut self, nr: u64, an: bool) { if let Some(e) = self.v.iter_mut().find(|e| e.nr == nr) { e.fest = an; self.kuerzen(); self.speichern() } }
    fn speichern(&self) { if let Err(e) = self.schreiben() { eprintln!("Zwischenablage nicht gespeichert: {e}") } }
    fn schreiben(&self) -> std::io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt}; let o = &self.ordner; std::fs::DirBuilder::new().recursive(true).mode(0o700).create(o)?;
        let datei = |p: &Path, b: &[u8]| -> std::io::Result<()> { use std::io::Write; let neu = p.with_extension("neu"); let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&neu)?; f.write_all(b)?; f.sync_all()?; std::fs::rename(&neu, p) };
        let mut namen = vec![]; let mut l = vec![];
        for e in self.v.iter().filter(|e| e.fest) {
            let mut g = Gespeichert { zeit: Some(e.zeit), ..Default::default() };
            match &e.inhalt { Inhalt::Text { text, html } => { g.text = Some(text.to_string()); g.html = html.as_ref().map(|h| h.to_string()) } Inhalt::Dateien(d) => g.dateien = Some(d.to_string()), Inhalt::Bild(b) => {
                // Name nach dem Inhalt: Was schon da ist, wird nicht nochmals geschrieben
                use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); b.hash(&mut h); let n = format!("{:016x}.png", h.finish()); if !o.join(&n).exists() { datei(&o.join(&n), b)? } namen.push(n.clone()); g.bild = Some(n) } } l.push(g)
        }
        datei(&o.join("liste.json"), &serde_json::to_vec_pretty(&l)?)?;
        for f in std::fs::read_dir(o)?.flatten() { let n = f.file_name().to_string_lossy().into_owned(); if n.ends_with(".png") && !namen.contains(&n) { std::fs::remove_file(f.path())? } } Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn text(s: &str) -> Inhalt { Inhalt::aus(Some(s.into()), None, None, None).unwrap() }
    fn ordner(n: &str) -> PathBuf { let o = std::env::temp_dir().join(format!("suissetux-ablage-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); o }
    #[test] fn reihenfolge_und_grenze() {
        let o = ordner("a"); let mut v = Verlauf::laden(o.clone()); let j = Local::now(); let a = v.aufnehmen(text("eins"), j); v.anheften(a, true); for i in 0..40 { v.aufnehmen(text(&format!("t{i}")), j); }
        assert_eq!(v.alle().len(), ANZAHL + 1); assert_eq!(v.aufnehmen(text("eins"), j), a); assert!(v.alle()[0].nr == a && v.alle()[0].fest); v.leeren(); assert_eq!(v.alle().len(), 1); v.loeschen(a); assert!(v.alle().is_empty()); let _ = std::fs::remove_dir_all(o);
    }
    #[test] fn angeheftetes_bleibt() {
        use std::os::unix::fs::PermissionsExt; let o = ordner("b"); let j = Local::now(); let mut v = Verlauf::laden(o.clone()); let png = Inhalt::Bild((*b"\x89PNG123").into()); let (a, b) = (v.aufnehmen(text("Zürich"), j), v.aufnehmen(png.clone(), j)); v.aufnehmen(text("flüchtig"), j); v.anheften(a, true); v.anheften(b, true);
        let w = Verlauf::laden(o.clone()); assert_eq!(w.alle().iter().map(|e| &e.inhalt).collect::<Vec<_>>(), [&png, &text("Zürich")]); let r = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777; assert_eq!((r(&o), r(&o.join("liste.json"))), (0o700, 0o600));
        v.anheften(b, false); assert_eq!(Verlauf::laden(o.clone()).alle().len(), 1); assert_eq!(std::fs::read_dir(&o).unwrap().count(), 1); std::fs::write(o.join("liste.json"), "kaputt").unwrap(); assert!(Verlauf::laden(o.clone()).alle().is_empty()); let _ = std::fs::remove_dir_all(o);
    }
    #[test] fn inhalt_erkennen() {
        assert!(Inhalt::aus(Some(" \n".into()), None, None, None).is_none()); assert!(Inhalt::aus(None, None, None, Some(b"BM".to_vec())).is_none());
        let d = Inhalt::aus(Some("x".into()), None, Some("file:///tmp/Gr%C3%BCezi%20wohl.txt\r\nfile:///b\r\n".into()), None).unwrap(); assert_eq!(d.pfade(), [PathBuf::from("/tmp/Grüezi wohl.txt"), "/b".into()]);
        let g = |n: &str| d.arten().into_iter().find(|a| a.0 == n).map(|a| String::from_utf8(a.1.to_vec()).unwrap()).unwrap(); assert_eq!(g("text/uri-list"), "file:///tmp/Gr%C3%BCezi%20wohl.txt\r\nfile:///b\r\n"); assert_eq!(g("text/plain"), "/tmp/Grüezi wohl.txt\n/b"); assert!(g("x-special/gnome-copied-files").starts_with("copy\nfile"));
        assert!(matches!(Inhalt::aus(Some("https://x.ch".into()), None, Some("https://x.ch".into()), None), Some(Inhalt::Text { .. })));
    }
}
