// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zahlen so schreiben, wie es die Region verlangt (LC_NUMERIC): Schweiz 1’234.5, Deutschland 1.234,5, Frankreich 1 234,5
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region { pub komma: char, pub gruppe: char }
impl Region {
    pub fn system() -> Self { Self::aus(&["LC_ALL", "LC_NUMERIC", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default()) }
    pub fn aus(l: &str) -> Self {
        let l = l.split(['.', '@']).next().unwrap_or(""); let (s, land) = l.split_once('_').unwrap_or((l, "")); let r = |komma, gruppe| Self { komma, gruppe };
        match (s, land) {
            ("fr", _) => r(',', '\u{202f}'), (_, "CH" | "LI") | ("" | "C" | "POSIX", _) => r('.', '’'), ("es", "MX" | "US" | "GT" | "HN" | "NI" | "PA" | "PE" | "PR" | "SV" | "DO") | ("en" | "zh" | "ja" | "ko" | "th" | "he" | "hi" | "ms", _) => r('.', ','),
            ("de", "AT") | ("pt", "PT") | ("sv" | "nb" | "nn" | "no" | "fi" | "pl" | "cs" | "sk" | "hu" | "bg" | "uk" | "ru" | "be" | "et" | "lv" | "lt" | "hy" | "kk", _) => r(',', '\u{202f}'), _ => r(',', '.'),
        }
    }
    /// Aus dem inneren Text (Punkt, `-`, keine Trennung) wird, was am Bildschirm steht
    pub fn zeigen(&self, roh: &str) -> String {
        let (neg, s) = roh.strip_prefix('-').map_or((false, roh), |r| (true, r)); let (m, e) = s.split_once('e').map_or((s, None), |(m, e)| (m, Some(e))); let (g, k) = m.split_once('.').map_or((m, None), |(g, k)| (g, Some(k)));
        let mut a = String::with_capacity(s.len() + 16); if neg { a.push('−') } a += &gruppen(g, 3, self.gruppe); if let Some(k) = k { a.push(self.komma); a += k } if let Some(e) = e { a.push('e'); a += &e.replace('-', "−") } a
    }
    /// Für die Ablage: ohne Trennung, mit dem Komma der Region
    pub fn kopieren(&self, roh: &str) -> String { if roh.contains('.') { roh.replace('.', &self.komma.to_string()) } else { roh.to_owned() } }
    /// Eingefügten Text in Tasten übersetzbar machen: Trennzeichen weg, Komma wird Punkt. Steht nur ein Zeichen da, entscheidet die Region.
    pub fn einfuegen(&self, s: &str) -> String {
        let s: String = s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '’' | '\'' | '_' | '\u{202f}' | '\u{a0}' | '\u{2009}')).collect(); let mut aus = String::new(); let mut z = String::new();
        for c in s.chars().chain(['\0']) { if c.is_ascii_digit() || c == '.' || c == ',' { z.push(c) } else { if !z.is_empty() { aus += &self.eine(&z); z.clear() } if c != '\0' { aus.push(c) } } } aus
    }
    fn eine(&self, z: &str) -> String {
        let (p, k) = (z.matches('.').count(), z.matches(',').count()); let dreier = |c: char| { let mut t = z.split(c); t.next().is_some_and(|a| (1..=3).contains(&a.len())) && t.all(|x| x.len() == 3) };
        let komma = match (p, k) { (0, 0) => return z.into(), (1.., 1..) => if z.rfind('.') > z.rfind(',') { '.' } else { ',' }, (1, 0) => if self.gruppe == '.' && dreier('.') { ' ' } else { '.' }, (0, 1) => if self.gruppe == ',' && dreier(',') { ' ' } else { ',' }, _ => ' ' };
        z.chars().filter(|c| c.is_ascii_digit() || *c == komma).map(|c| if c == komma { '.' } else { c }).collect()
    }
}
/// Ziffern von rechts her in Gruppen
pub fn gruppen(s: &str, n: usize, trenner: char) -> String { let l = s.chars().count(); let mut a = String::with_capacity(l * 2); for (i, c) in s.chars().enumerate() { if i > 0 && (l - i) % n == 0 { a.push(trenner) } a.push(c) } a }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn regionen() {
        let (ch, de, fr, en) = (Region::aus("de_CH.UTF-8"), Region::aus("de_DE.UTF-8"), Region::aus("fr_CH.UTF-8"), Region::aus("en_US.UTF-8"));
        assert_eq!([ch, de, fr, en].map(|r| r.zeigen("-1234567.5")), ["−1’234’567.5", "−1.234.567,5", "−1\u{202f}234\u{202f}567,5", "−1,234,567.5"]); assert_eq!(ch.zeigen("3.7035e-12"), "3.7035e−12"); assert_eq!(ch.zeigen("5."), "5."); assert_eq!(ch.zeigen("100"), "100"); assert_eq!(de.kopieren("1234.5"), "1234,5"); assert_eq!(gruppen("11111101010", 4, ' '), "111 1110 1010");
    }
    #[test] fn einfuegen() {
        let (ch, de, en) = (Region::aus("de_CH"), Region::aus("de_DE"), Region::aus("en_US"));
        for (r, a, b) in [(ch, "1’234.50", "1234.50"), (ch, "1'234,5", "1234.5"), (ch, "1.234", "1.234"), (ch, "0,5 + 2", "0.5+2"), (de, "1.234", "1234"), (de, "1.234,56", "1234.56"), (de, "1.5", "1.5"), (en, "1,234", "1234"), (en, "1,234,567.8", "1234567.8"), (en, "1,5", "1.5"), (ch, "1.234.567", "1234567"), (ch, "(3 + 4) × 5 =", "(3+4)×5=")] { assert_eq!(r.einfuegen(a), b, "{a}") }
    } }
