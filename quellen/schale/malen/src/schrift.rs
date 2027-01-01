// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Schrift: Figtree für die Oberfläche, fehlende Zeichen aus Noto Sans
use crate::{Farbe, Leinwand, plan::{Art, Feld}};
use cosmic_text::{Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, SwashImage, Weight, Wrap};
use std::{collections::HashMap, rc::Rc, sync::{Arc, OnceLock}};
use tiny_skia::PixmapMut;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ausrichtung { Links, Mitte, Rechts }
#[derive(Clone, Copy, Debug)]
pub struct Stil { pub groesse: f32, pub gewicht: u16, pub farbe: Farbe, pub ausrichtung: Ausrichtung,
    /// Verfügbare Breite; längerer Text endet mit „…“
    pub breite: f32, pub zeilenhoehe: f32, pub sperren: f32 }
/// Grundschrift 10 Punkt: Die Masse aus den Entwürfen galten für 11. Kleines bleibt lesbar und schrumpft höchstens bis 11 Pixel
const fn auf_zehn(px: f32) -> f32 { let k = px * 10.0 / 11.0; if px <= 11.0 { px } else if k < 11.0 { 11.0 } else { k } }
impl Stil {
    pub const fn neu(groesse: f32, gewicht: u16, farbe: Farbe) -> Self { Self { groesse: auf_zehn(groesse), gewicht, farbe, ausrichtung: Ausrichtung::Links, breite: f32::INFINITY, zeilenhoehe: 1.35, sperren: 0.0 } }
    pub const fn mitte(self) -> Self { Self { ausrichtung: Ausrichtung::Mitte, ..self } }
    pub const fn rechts(self) -> Self { Self { ausrichtung: Ausrichtung::Rechts, ..self } }
    pub const fn breit(self, breite: f32) -> Self { Self { breite, ..self } }
    pub const fn sperren(self, sperren: f32) -> Self { Self { sperren, ..self } }
    pub fn zeile(&self) -> f32 { self.groesse * self.zeilenhoehe }
}
pub(crate) struct Satz { zeichen: Vec<(CacheKey, i32, i32)>, pub breite: f32, bild: OnceLock<Arc<Fertig>> }
/// Eine Zeile als fertige Zeichenbilder, Lage gegenüber dem Anfang der Grundlinie
pub(crate) struct Fertig { zeichen: Vec<(Arc<SwashImage>, i32, i32)>, pub feld: Feld }
impl Fertig {
    pub fn malen(&self, pm: &mut PixmapMut, ox: i32, oy: i32, f: Farbe) {
        let (b, h) = (pm.width() as i32, pm.height() as i32); let d = pm.data_mut(); let fa = (f.a * 255.0).round() as u32;
        for (bild, zx, zy) in &self.zeichen {
            let (gx, gy) = (ox + zx, oy + zy); let (gb, gh) = (bild.placement.width as i32, bild.placement.height as i32); let (c0, c1) = (0.max(-gx), gb.min(b - gx)); if c1 <= c0 { continue }
            for r in 0.max(-gy)..gh.min(h - gy) {
                let z0 = (((gy + r) * b + gx + c0) * 4) as usize; let ziel = &mut d[z0..z0 + (c1 - c0) as usize * 4]; let i0 = (r * gb + c0) as usize; let n = (c1 - c0) as usize;
                match bild.content {
                    SwashContent::Mask => for (z, a) in ziel.chunks_exact_mut(4).zip(&bild.data[i0..i0 + n]) { if *a == 0 { continue } let sa = *a as u32 * fa / 255; if sa == 0 { continue } let u = 255 - sa; for (z, k) in z.iter_mut().zip([f.r as u32, f.g as u32, f.b as u32, 255]) { *z = (k * sa / 255 + *z as u32 * u / 255).min(255) as u8 } },
                    SwashContent::Color => for (z, p) in ziel.chunks_exact_mut(4).zip(bild.data[i0 * 4..(i0 + n) * 4].chunks_exact(4)) { let sa = p[3] as u32 * fa / 255; if sa == 0 { continue } let u = 255 - sa; for (z, k) in z.iter_mut().zip([p[0] as u32, p[1] as u32, p[2] as u32, 255]) { *z = (k * sa / 255 + *z as u32 * u / 255).min(255) as u8 } },
                    SwashContent::SubpixelMask => {}
                }
            }
        }
    }
}
pub(crate) struct Schrift { fs: FontSystem, swash: SwashCache, bilder: HashMap<CacheKey, Option<Arc<SwashImage>>>, saetze: HashMap<(String, [u32; 5]), Rc<Satz>>,
    /// Gewählte Schriftarten; 0 ist der Standard
    familien: Vec<String>, jetzt: usize }

impl Schrift {
    pub fn neu() -> Self {
        let mut fs = FontSystem::new();
        let db = fs.db_mut();
        // Zum Entwickeln und Prüfen ohne installierte Schriften
        if let Some(o) = std::env::var_os("SUISSETUX_SCHRIFTEN") { db.load_fonts_dir(o) }
        db.set_sans_serif_family("Figtree"); db.set_monospace_family("Monaspace Neon Var");
        Self { fs, swash: SwashCache::new(), bilder: HashMap::new(), saetze: HashMap::new(), familien: vec![String::new()], jetzt: 0 }
    }
    /// Schriftart für alles, was danach gesetzt wird; unbekannte und leere Namen ergeben den Standard
    pub fn waehlen(&mut self, art: &str) {
        self.jetzt = match self.familien.iter().position(|f| f == art) { Some(i) => i, None => { if !self.fs.db().faces().any(|f| f.families.iter().any(|(n, _)| n == art)) { self.jetzt = 0; return } self.familien.push(art.into()); self.familien.len() - 1 } };
    }
    pub fn aufraeumen(&mut self) { if self.saetze.len() > 4000 { self.saetze.clear(); self.bilder.clear() } }
    /// Alles Gesetzte vergessen und den Text dabei überschreiben: Darunter war ein sichtbares Passwort
    pub fn vergessen(&mut self) { for ((t, _), _) in self.saetze.drain() { let mut b = t.into_bytes(); b.fill(0); std::hint::black_box(&b); } }
    /// Setzt eine Zeile. Masse in logischen Pixeln, Zeichen in Bildpunkten.
    pub fn satz(&mut self, text: &str, stil: &Stil, s: f32) -> Rc<Satz> {
        let k = (text.to_string(), [stil.groesse.to_bits(), stil.gewicht as u32, stil.sperren.to_bits(), s.to_bits(), self.jetzt as u32]);
        if let Some(z) = self.saetze.get(&k) { return z.clone() }
        let g = stil.groesse * s;
        let mut b = Buffer::new(&mut self.fs, Metrics::new(g, g * 1.35));
        b.set_wrap(Wrap::None); b.set_size(None, None);
        let a = Attrs::new().family(if self.jetzt == 0 { Family::SansSerif } else { Family::Name(&self.familien[self.jetzt]) }).weight(Weight(stil.gewicht)).letter_spacing(stil.sperren);
        b.set_text(text, &a, Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fs, false);
        let (mut zeichen, mut breite) = (vec![], 0f32);
        if let Some(l) = b.layout_runs().next() { breite = l.line_w; for z in l.glyphs { let p = z.physical((0.0, 0.0), 1.0); zeichen.push((p.cache_key, p.x, p.y)) } }
        let r = Rc::new(Satz { zeichen, breite: breite / s, bild: OnceLock::new() });
        self.saetze.insert(k, r.clone()); r
    }
    /// Zeichenbilder einer Zeile; erst beim Malen nötig, zum Messen nicht
    fn fertig(&mut self, s: &Satz) -> Arc<Fertig> {
        if let Some(f) = s.bild.get() { return f.clone() } let mut feld = Feld::neu(0, 0, 0, 0); let mut zeichen = Vec::with_capacity(s.zeichen.len());
        for (k, x, y) in &s.zeichen { let Some(b) = self.bilder.entry(*k).or_insert_with(|| self.swash.get_image_uncached(&mut self.fs, *k).map(Arc::new)).clone() else { continue }; let p = b.placement; if p.width == 0 || p.height == 0 { continue } let (x, y) = (x + p.left, y - p.top); feld = feld.huelle(Feld::neu(x, y, x + p.width as i32, y + p.height as i32)); zeichen.push((b, x, y)) }
        s.bild.get_or_init(|| Arc::new(Fertig { zeichen, feld })).clone()
    }
    /// Kürzt mit „…“, bis es passt
    fn kuerzen(&mut self, text: &str, stil: &Stil) -> Option<String> {
        if !stil.breite.is_finite() || self.satz(text, stil, 1.0).breite <= stil.breite + 0.5 { return None }
        let c: Vec<char> = text.chars().collect();
        let (mut u, mut o) = (0, c.len());
        while u < o { let m = (u + o).div_ceil(2); let v: String = c[..m].iter().collect::<String>().trim_end().to_string() + "…"; if self.satz(&v, stil, 1.0).breite <= stil.breite { u = m } else { o = m - 1 } }
        Some(c[..u].iter().collect::<String>().trim_end().to_string() + "…")
    }
    /// Wie viel von einem zu langen Wort in die Zeile passt: am liebsten bis nach einem Strich oder Punkt, sonst bis zum letzten Zeichen
    fn trennstelle(&mut self, w: &str, stil: &Stil, breite: f32) -> usize {
        let c: Vec<usize> = w.char_indices().map(|x| x.0).skip(1).collect(); let (mut u, mut o) = (0, c.len()); while u < o { let m = (u + o).div_ceil(2); if self.satz(&w[..c[m - 1]], stil, 1.0).breite <= breite { u = m } else { o = m - 1 } }
        let hart = c.get(u.saturating_sub(1)).copied().unwrap_or(w.len()); w[..hart].rfind(['-', '_', '.', '/', '–']).map(|i| i + w[i..].chars().next().map_or(1, char::len_utf8)).filter(|i| *i * 5 >= hart * 2 && *i < w.len()).unwrap_or(hart)
    }
    pub fn umbruch(&mut self, text: &str, stil: &Stil, breite: f32, zeilen: usize) -> Vec<String> {
        let mut aus: Vec<String> = vec![];
        for absatz in text.lines() {
            let mut z = String::new();
            for w in absatz.split_whitespace() {
                let v = if z.is_empty() { w.to_string() } else { format!("{z} {w}") };
                if z.is_empty() || self.satz(&v, stil, 1.0).breite <= breite { z = v } else { aus.push(std::mem::replace(&mut z, w.to_string())) }
                // Ein Wort, das allein zu lang ist („Rechnung-2026-Dezember.pdf“), geht auf der nächsten Zeile weiter; die letzte endet mit „…“
                while aus.len() + 1 < zeilen && self.satz(&z, stil, 1.0).breite > breite { let n = self.trennstelle(&z, stil, breite); let rest = z.split_off(n); aus.push(std::mem::replace(&mut z, rest)) }
                if aus.len() > zeilen { break }
            }
            if !z.is_empty() { aus.push(z) }
        }
        if aus.len() > zeilen { aus.truncate(zeilen); if let Some(l) = aus.last_mut() { l.push('…'); let s = Stil { breite, ..*stil }; if let Some(k) = self.kuerzen(l, &s) { *l = k } } }
        aus
    }
}
pub(crate) fn zeichnen(l: &mut Leinwand, text: &str, x: f32, y: f32, stil: &Stil) -> f32 {
    if text.is_empty() { return 0.0 }
    // Zeilenumbrüche gehören nicht in eine Zeile
    let glatt; let text = if text.contains(['\n', '\r', '\t']) { glatt = text.split_whitespace().collect::<Vec<_>>().join(" "); &glatt } else { text };
    let kurz = l.mittel.schrift.kuerzen(text, stil);
    let satz = l.mittel.schrift.satz(kurz.as_deref().unwrap_or(text), stil, l.s);
    let x = match stil.ausrichtung { Ausrichtung::Links => x, Ausrichtung::Mitte => x - satz.breite / 2.0, Ausrichtung::Rechts => x - satz.breite };
    let (x, y) = (x + l.o.0, y + l.o.1);
    // Grundlinie: Mitte der Versalhöhe (0.7 em bei Figtree) auf y
    let (ox, oy) = ((x * l.s).round() as i32, ((y + stil.groesse * 0.35) * l.s).round() as i32);
    let t = l.mittel.schrift.fertig(&satz); l.text_tun(Art::Text { t, x: ox, y: oy, f: stil.farbe });
    satz.breite
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn schriftart_je_bereich() {
        let mut s = Schrift::neu(); let st = Stil::neu(14.0, 400, Farbe::hex(0)); let b = s.satz("Wien im Winter", &st, 1.0).breite; s.waehlen("Gibt es nicht"); assert_eq!((s.jetzt, s.satz("Wien im Winter", &st, 1.0).breite), (0, b));
        let andere = s.fs.db().faces().flat_map(|f| f.families.iter().map(|(n, _)| n.clone())).find(|n| n.contains("Mono")); if let Some(n) = andere { s.waehlen(&n); assert!(s.jetzt == 1); let c = s.satz("Wien im Winter", &st, 1.0).breite; s.waehlen(""); assert_eq!(s.satz("Wien im Winter", &st, 1.0).breite, b); assert_ne!(b, c) }
    }
    #[test] fn vergisst() { let mut s = Schrift::neu(); s.satz("geheim", &Stil::neu(14.0, 400, Farbe::hex(0)), 1.0); assert_eq!(s.saetze.len(), 1); s.vergessen(); assert!(s.saetze.is_empty()) }
    #[test] fn kuerzt_und_bricht_um() {
        let mut s = Schrift::neu(); let st = Stil::neu(14.0, 400, Farbe::hex(0)).breit(80.0);
        let k = s.kuerzen("Ein sehr langer Fenstertitel mit Umlauten äöü 🎉", &st).unwrap();
        assert!(k.ends_with('…') && s.satz(&k, &st, 1.0).breite <= 80.0);
        assert!(s.kuerzen("kurz", &st).is_none());
        let u = s.umbruch("eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf", &st, 80.0, 2); assert_eq!(u.len(), 2); assert!(u[1].ends_with('…'));
        assert!(s.umbruch("", &st, 80.0, 2).is_empty());
        // Lange Namen ohne Leerzeichen
        let u = s.umbruch("Rechnung-402.pdf", &st, 80.0, 2); assert_eq!(u, ["Rechnung-", "402.pdf"]); let u = s.umbruch("Donaudampfschifffahrt", &st, 80.0, 2); assert_eq!(u.len(), 2); assert_eq!(u.concat(), "Donaudampfschifffahrt"); assert_eq!(s.umbruch("Donaudampfschifffahrt", &st, 80.0, 1).len(), 1); assert!(s.umbruch("WWW", &st, 1.0, 9).len() <= 9);
    }
}
