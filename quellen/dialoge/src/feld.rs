// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einzeiliges Textfeld mit Auswahl. Geheime Felder wachsen nie über ihren ersten Speicher hinaus und werden am Ende überschrieben:
//! So bleibt von einem Passwort keine Kopie im Speicher liegen.
use zeroize::{Zeroize, Zeroizing};

/// So viele Bytes fasst ein geheimes Feld höchstens (PAM nimmt 512)
const PLATZ: usize = 1024;
pub type Geheim = Zeroizing<String>;
#[derive(Default)]
pub struct Feld { text: String, stelle: usize, anker: usize, pub geheim: bool,
    /// Auge offen: das Passwort ist zu lesen
    pub offen: bool }
impl Drop for Feld { fn drop(&mut self) { if self.geheim { self.text.zeroize() } } }
impl Feld {
    #[cfg(test)] pub fn neu(text: &str) -> Self { let text: String = text.chars().filter(|c| !c.is_control()).collect(); Self { stelle: text.len(), anker: 0, text, ..Default::default() } }
    pub fn geheim() -> Self { Self { text: String::with_capacity(PLATZ), geheim: true, ..Default::default() } }
    pub fn text(&self) -> &str { &self.text }
    pub fn ist_leer(&self) -> bool { self.text.is_empty() }
    pub fn stelle(&self) -> usize { self.stelle }
    /// Inhalt herausgeben; das Feld ist danach leer
    pub fn nehmen(&mut self) -> Geheim { let neu = String::with_capacity(if self.geheim { PLATZ } else { 0 }); self.stelle = 0; self.anker = 0; Zeroizing::new(std::mem::replace(&mut self.text, neu)) }
    pub fn setzen(&mut self, t: &str) { self.leeren(); self.ein(t) }
    pub fn leeren(&mut self) { if self.geheim { self.text.zeroize() } else { self.text.clear() } self.stelle = 0; self.anker = 0 }
    pub fn wahl(&self) -> (usize, usize) { (self.stelle.min(self.anker), self.stelle.max(self.anker)) }
    /// Gewählter Text zum Kopieren; Geheimes gibt das Feld nie her
    pub fn gewaehlt(&self) -> Option<&str> { let (a, b) = self.wahl(); (a < b && !self.geheim).then(|| &self.text[a..b]) }
    fn weg(&mut self) -> bool { let (a, b) = self.wahl(); self.text.replace_range(a..b, ""); self.stelle = a; self.anker = a; a < b }
    pub fn ein(&mut self, s: &str) {
        // Zwischenablage: Zeilenenden werden zu Leerzeichen, am Rand fallen sie weg
        let mut s = Zeroizing::new(s.trim_matches(['\n', '\r']).chars().filter_map(|c| if c == '\n' || c == '\t' { Some(' ') } else if c.is_control() { None } else { Some(c) }).collect::<String>()); if s.is_empty() { return }
        self.weg(); if self.geheim { let mut n = PLATZ.saturating_sub(self.text.len()).min(s.len()); while !s.is_char_boundary(n) { n -= 1 } s.truncate(n) }
        self.text.insert_str(self.stelle, &s); self.stelle += s.len(); self.anker = self.stelle
    }
    fn vor(&self, wort: bool) -> usize { let v = &self.text[..self.stelle]; if wort { if self.geheim { return 0 } /* Ein geschütztes Leerzeichen ist mehrere Bytes lang */ v.trim_end().char_indices().rfind(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8()) } else { v.char_indices().next_back().map_or(0, |x| x.0) } }
    fn nach(&self, wort: bool) -> usize { let v = &self.text[self.stelle..]; self.stelle + if wort { if self.geheim { return self.text.len() } let l = v.len() - v.trim_start().len(); v[l..].find(char::is_whitespace).map_or(v.len(), |i| i + l) } else { v.chars().next().map_or(0, char::len_utf8) } }
    pub fn rueck(&mut self, wort: bool) { if !self.weg() { self.anker = self.vor(wort); self.weg(); } }
    pub fn entfernen(&mut self, wort: bool) { if !self.weg() { self.anker = self.nach(wort); self.weg(); } }
    /// `halten`: Umschalt ist gedrückt, die Auswahl wächst
    pub fn gehen(&mut self, rechts: bool, wort: bool, halten: bool) {
        let (a, b) = self.wahl(); if a < b && !halten { self.stelle = if rechts { b } else { a } } else { self.stelle = if rechts { self.nach(wort) } else { self.vor(wort) } } if !halten { self.anker = self.stelle }
    }
    pub fn rand(&mut self, ende: bool, halten: bool) { self.stelle = if ende { self.text.len() } else { 0 }; if !halten { self.anker = self.stelle } }
    pub fn alles(&mut self) { self.anker = 0; self.stelle = self.text.len() }
    pub fn hinsetzen(&mut self, stelle: usize, halten: bool) { self.stelle = stelle.min(self.text.len()); if !halten { self.anker = self.stelle } }
    /// So steht der Text bis zu dieser Stelle auf dem Bildschirm
    pub fn sichtbar(&self, bis: usize) -> String { if self.geheim && !self.offen { "•".repeat(self.text[..bis].chars().count()) } else { self.text[..bis].to_string() } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bearbeiten() {
        let mut f = Feld::neu(""); f.ein("grüezi wohl"); f.rueck(true); assert_eq!(f.text(), "grüezi "); f.rueck(false); f.gehen(false, false, false); f.entfernen(false); assert_eq!(f.text(), "grüez");
        f.rand(false, false); for _ in 0..3 { f.gehen(true, false, false) } f.rueck(false); assert_eq!(f.text(), "grez"); f.alles(); assert_eq!(f.gewaehlt(), Some("grez")); f.ein("neu\n"); assert_eq!((f.text(), f.stelle()), ("neu", 3));
        f.gehen(false, false, true); f.gehen(false, false, true); assert_eq!(f.gewaehlt(), Some("eu")); f.ein("a\nb"); assert_eq!(f.text(), "na b");
    }
    #[test] fn breite_leerzeichen() { for l in ['\u{a0}', '\u{202f}', '\u{3000}', ' '] { let mut f = Feld::neu(""); f.ein(&format!("12{l}CHF")); f.gehen(false, true, false); assert_eq!(f.stelle(), 2 + l.len_utf8()); f.rand(true, false); f.rueck(true); assert_eq!(f.text(), format!("12{l}")); f.rueck(true); assert_eq!(f.text(), "") } }
    #[test] fn vorgabe_ist_gewaehlt() { let mut f = Feld::neu("Vorgabe"); assert_eq!(f.gewaehlt(), Some("Vorgabe")); f.ein("x"); assert_eq!(f.text(), "x") }
    #[test] fn geheimes_bleibt_an_seinem_platz() {
        let mut f = Feld::geheim(); let p = f.text.as_ptr(); for _ in 0..300 { f.ein("übung") } assert_eq!(p, f.text.as_ptr()); assert!(f.text.len() <= PLATZ && f.text.starts_with("übung")); f.alles(); assert_eq!(f.gewaehlt(), None); assert!(f.sichtbar(f.stelle()).chars().all(|c| c == '•'));
        f.offen = true; assert!(f.sichtbar(6).starts_with("übung")); f.leeren(); let roh = unsafe { std::slice::from_raw_parts(p, 64) }; assert!(roh.iter().all(|b| *b == 0));
        f.ein("Pass wort"); f.rueck(true); assert!(f.ist_leer()); f.ein("ab"); let g = f.nehmen(); assert_eq!((g.as_str(), f.text()), ("ab", "")); assert!(f.text.capacity() >= PLATZ);
    }
}
