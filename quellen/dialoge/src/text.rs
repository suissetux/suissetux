// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Texte aus fremden Programmen: Auszeichnungen (Pango, HTML) auflösen und in Zeilen legen
use malen::{Mittel, Stil};
use std::collections::HashMap;

/// `&amp;` und Verwandte
fn entitaet(s: &str) -> Option<char> { Some(match s { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{a0}', _ => { let z = s.strip_prefix('#')?; let n = if let Some(h) = z.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok()? } else { z.parse().ok()? }; char::from_u32(n).filter(|c| !c.is_control() || *c == '\n')? } }) }
fn attribut(tag: &str, name: &str) -> Option<String> { let i = tag.to_ascii_lowercase().find(&format!("{name}="))?; let r = tag.get(i + name.len() + 1..)?; let q = r.chars().next()?; if q == '"' || q == '\'' { r[1..].split(q).next().map(String::from) } else { r.split([' ', '>', '/']).next().map(String::from) } }
/// Auszeichnungen weglassen. `html`: Zeilenumbrüche im Text zählen nicht, dafür `<br>` und Absätze.
/// `None`, wenn es kein gültiger ausgezeichneter Text ist (dann gilt er, wie er dasteht).
fn aufloesen(s: &str, html: bool) -> Option<String> {
    let mut aus = String::new(); let mut rest = s; let mut verweis: Option<(String, usize)> = None;
    while let Some(c) = rest.chars().next() {
        match c {
            '<' => { let e = rest.find('>')?; let tag = &rest[1..e]; let name = tag.trim_start_matches('/').split([' ', '/', '\n', '\t']).next().unwrap_or("").to_ascii_lowercase(); if name.is_empty() || !(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || name.starts_with('!')) { return None } rest = &rest[e + 1..]; let zu = tag.starts_with('/');
                match name.as_str() {
                    "br" => aus.push('\n'), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "tr" | "ul" | "ol" | "table" if html => if !aus.is_empty() && !aus.ends_with('\n') { aus.push('\n') }, "li" if html && !zu => { if !aus.is_empty() && !aus.ends_with('\n') { aus.push('\n') } aus.push_str("• ") } "td" | "th" if html && zu => aus.push(' '),
                    // Ziel eines Verweises anhängen, wenn es nicht schon dasteht
                    "a" if !zu => verweis = attribut(tag, "href").map(|h| (h, aus.len())), "a" => if let Some((h, a)) = verweis.take() && aus.get(a..).is_some_and(|t| !h.contains(t.trim()) || t.trim().is_empty()) { aus.push_str(&format!(" ({h})")) },
                    "style" | "script" if html && !zu => { let z = format!("</{name}"); rest = rest.to_ascii_lowercase().find(&z).map_or("", |i| &rest[i..]) } _ => {}
                } }
            '&' => { let e = rest[1..].find(';').filter(|e| *e < 10).map(|e| e + 1); match e.and_then(|e| Some((entitaet(&rest[1..e])?, e))) { Some((c, e)) => { aus.push(c); rest = &rest[e + 1..] } None if html => { aus.push('&'); rest = &rest[1..] } None => return None } }
            '\n' | '\r' if html => { if !aus.ends_with([' ', '\n']) { aus.push(' ') } rest = &rest[1..] }
            _ => { let n = rest.find(['<', '&', '\n', '\r']).filter(|n| *n > 0).unwrap_or(if matches!(c, '\n' | '\r') { 1 } else { rest.len() }); aus.push_str(&rest[..n]); rest = &rest[n..] }
        }
    }
    Some(aus)
}
/// Text von zenity: Pango-Auszeichnung; ungültige zeigt den Text, wie er ist
pub fn pango(s: &str) -> String { aufloesen(s, false).unwrap_or_else(|| s.into()) }
/// Text von KDE und Qt: Nur was nach HTML aussieht, wird so gelesen (wie `Qt::mightBeRichText`)
pub fn qt(s: &str) -> String {
    let t = s.trim_start(); let html = t.find('<').is_some_and(|_| { let k = t.to_ascii_lowercase(); ["<html", "<!doctype", "<qt", "<p>", "<p ", "<br", "<b>", "<i>", "<u>", "<a ", "<li", "<ul", "<h1", "<h2", "<h3", "<table", "<strong", "<em>", "<font", "<center", "<span", "<div", "<tt>", "<pre", "<big", "<small", "<filename", "<nobr"].iter().any(|m| k.contains(m)) }); if html { aufloesen(s, true).map(|t| t.trim().to_string()).unwrap_or_else(|| s.into()) } else { s.into() }
}
/// Rückwärtsstriche wie `g_strcompress`: `\n`, `\t`, `\"`, Oktalzahlen
pub fn g_auf(s: &str) -> String {
    let b = s.as_bytes(); let mut aus = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() { if b[i] != b'\\' || i + 1 == b.len() { aus.push(b[i]); i += 1; continue } i += 1; match b[i] {
        c @ b'0'..=b'7' => { let mut n = 0u32; let mut k = 0; let _ = c; while k < 3 && i < b.len() && (b'0'..=b'7').contains(&b[i]) { n = n * 8 + (b[i] - b'0') as u32; i += 1; k += 1 } aus.push(n as u8); continue }
        b'n' => aus.push(b'\n'), b't' => aus.push(b'\t'), b'r' => aus.push(b'\r'), b'b' => aus.push(8), b'f' => aus.push(12), b'v' => aus.push(11), c => aus.push(c) } i += 1 }
    String::from_utf8_lossy(&aus).into_owned()
}
/// `parseString` von kdialog: nur `\n` und `\\`
pub fn kd_auf(s: &str) -> String { let mut aus = String::new(); let mut z = s.chars().peekable(); while let Some(c) = z.next() { if c != '\\' { aus.push(c); continue } match z.peek() { Some('n') => { z.next(); aus.push('\n') } Some('\\') => { z.next(); aus.push('\\') } _ => aus.push('\\') } } aus }
/// Zeichen für die Tastenkürzel aus Beschriftungen nehmen: „&Ja“ (Qt) oder „_Ja“ (GTK)
pub fn ohne_kuerzel(s: &str, z: char) -> String { let mut aus = String::new(); let mut i = s.chars().peekable(); while let Some(c) = i.next() { if c == z { if i.peek() == Some(&z) { i.next(); aus.push(z) } } else { aus.push(c) } } aus }

/// Gemerkte Wortbreiten: Auch ein langer Text ist so in einem Durchgang gelegt
#[derive(Default)]
pub struct Setzer { breiten: HashMap<String, f32> }
impl Setzer {
    fn b(&mut self, m: &mut Mittel, w: &str, st: &Stil) -> f32 { if let Some(v) = self.breiten.get(w) { return *v } let v = m.textbreite(w, st); if self.breiten.len() < 20_000 { self.breiten.insert(w.into(), v); } v }
    /// Zeilen höchstens `breite` breit. Leere Zeilen bleiben, zu lange Wörter (Pfade, Adressen) werden geteilt. `genau`: Leerzeichen und Einzug bleiben, wie sie sind.
    pub fn zeilen(&mut self, m: &mut Mittel, text: &str, st: &Stil, breite: f32, genau: bool) -> Vec<String> {
        let mut aus = self.roh(m, text, st, breite, genau); while aus.len() > 1 && aus.last().is_some_and(|z| z.is_empty()) { aus.pop(); } aus
    }
    /// Wie `zeilen`, aber leere Zeilen am Ende bleiben: So lässt sich später mehr Text anhängen
    pub fn roh(&mut self, m: &mut Mittel, text: &str, st: &Stil, breite: f32, genau: bool) -> Vec<String> {
        let leer = self.b(m, "n n", st) - 2.0 * self.b(m, "n", st); let mut aus = vec![];
        for absatz in text.split('\n') {
            let absatz = absatz.trim_end_matches('\r').replace('\t', if genau { "    " } else { " " }); let absatz: String = absatz.chars().filter(|c| !c.is_control()).collect(); let (mut z, mut zb) = (String::new(), 0.0f32); let teile: Vec<&str> = if genau { absatz.split(' ').collect() } else { absatz.split(' ').filter(|w| !w.is_empty()).collect() }; let mut erstes = true;
            for w in teile {
                let mut b = self.b(m, w, st); let vor = if erstes { 0.0 } else { leer }; if !erstes && zb + vor + b > breite && !(z.is_empty() && w.is_empty()) { aus.push(std::mem::take(&mut z)); zb = 0.0 } else if !erstes { z.push(' '); zb += leer } erstes = false; let mut w = w.to_string();
                while b > breite && w.chars().count() > 1 { let mut n = 0; let mut nb = 0.0; for (i, c) in w.char_indices() { let cb = self.b(m, c.encode_utf8(&mut [0; 4]), st); if nb + cb > breite - zb && (i > 0 || zb > 0.0) { break } nb += cb; n = i + c.len_utf8() } z.push_str(&w[..n]); aus.push(std::mem::take(&mut z)); zb = 0.0; w = w[n..].to_string(); b = self.b(m, &w, st) }
                z.push_str(&w); zb += b
            }
            aus.push(z)
        } aus
    }
}
#[cfg(test)]
mod tests {
    use super::*; use malen::Farbe;
    #[test] fn auszeichnungen() {
        assert_eq!(pango("<b>Fett</b> &amp; <span size='x'>mehr</span> &#228;"), "Fett & mehr ä"); assert_eq!(pango("a < b & c"), "a < b & c"); assert_eq!(pango("Zeile\nzwei"), "Zeile\nzwei"); assert_eq!(pango("<a href=\"https://x.ch\">Hilfe</a>"), "Hilfe (https://x.ch)"); assert_eq!(pango("<a href=\"https://x.ch\">x.ch</a>"), "x.ch");
        assert_eq!(qt("1 < 2 und\n3"), "1 < 2 und\n3"); assert_eq!(qt("<p>Hallo<br>Welt</p>\n<ul><li>a</li><li>b</li></ul>"), "Hallo\nWelt\n• a\n• b"); assert_eq!(qt("<b>x</b> & y"), "x & y"); assert_eq!(qt("<qt>a&nbsp;b</qt>"), "a\u{a0}b");
    }
    #[test] fn rueckstriche() { assert_eq!(g_auf("a\\nb\\\\n \\\"x\\\" \\303\\274"), "a\nb\\n \"x\" ü"); assert_eq!(kd_auf("a\\nb\\\\n\\t"), "a\nb\\n\\t"); assert_eq!(ohne_kuerzel("&Ja && Nein", '&'), "Ja & Nein"); assert_eq!(ohne_kuerzel("_Ok a__b", '_'), "Ok a_b"); assert_eq!(g_auf("ende\\"), "ende\\") }
    /// Stück für Stück angehängt kommt dasselbe heraus wie auf einmal
    #[test] fn angehaengt() {
        let mut m = Mittel::neu(); let st = Stil::neu(15.0, 400, Farbe::hex(0)); let mut s = Setzer::default(); let ganz = "eins zwei drei vier\n\n\nfünf\n  sechs\n"; let mut v = vec![]; for z in ganz.split_inclusive('\n') { v.extend(s.roh(&mut m, z.strip_suffix('\n').unwrap(), &st, 60.0, true)) } assert_eq!(v, s.zeilen(&mut m, ganz, &st, 60.0, true)); assert!(v.len() > 5)
    }
    #[test] fn zeilen() {
        let mut m = Mittel::neu(); let st = Stil::neu(15.0, 400, Farbe::hex(0)); let mut s = Setzer::default(); let z = s.zeilen(&mut m, "eins zwei  drei\n\nvier", &st, 1000.0, false); assert_eq!(z, ["eins zwei drei", "", "vier"]);
        assert_eq!(s.zeilen(&mut m, "  eins  zwei\n", &st, 1000.0, true), ["  eins  zwei"]); let lang = "/ein/sehr/langer/pfad/ohne/leerzeichen/der/nicht/passt"; let z = s.zeilen(&mut m, &format!("Datei {lang} fehlt"), &st, 120.0, false); assert!(z.len() > 2, "{z:?}"); for l in &z { assert!(m.textbreite(l, &st) < 126.0, "{l}") } assert_eq!(z.concat().replace(' ', ""), format!("Datei{lang}fehlt"));
        let gross = "Wort und noch eins ".repeat(20_000); let t = std::time::Instant::now(); let n = s.zeilen(&mut m, &gross, &st, 400.0, false).len(); assert!(n > 1000 && t.elapsed().as_millis() < 1500, "{n} {:?}", t.elapsed());
    }
}
