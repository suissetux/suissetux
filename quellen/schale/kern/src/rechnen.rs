// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleine Rechnungen direkt im Suchfeld: + - * / ^ % und Klammern
struct L<'a> { t: &'a [char], i: usize, tiefe: u8 }
impl L<'_> {
    fn sieh(&mut self) -> Option<char> { while self.t.get(self.i) == Some(&' ') { self.i += 1 } self.t.get(self.i).copied() }
    fn nimm(&mut self, c: &[char]) -> Option<char> { let z = self.sieh().filter(|z| c.contains(z))?; self.i += 1; Some(z) }
    fn summe(&mut self) -> Option<f64> { let mut v = self.produkt()?; while let Some(o) = self.nimm(&['+', '-', '−', '–']) { let w = self.produkt()?; if o == '+' { v += w } else { v -= w } } Some(v) }
    fn produkt(&mut self) -> Option<f64> { let mut v = self.vorzeichen()?; while let Some(o) = self.nimm(&['*', '×', '·', '/', '÷', ':']) { let w = self.vorzeichen()?; if "*×·".contains(o) { v *= w } else { v /= w } } Some(v) }
    fn vorzeichen(&mut self) -> Option<f64> { if self.tiefe > 60 { return None } if self.nimm(&['-', '−']).is_some() { self.tiefe += 1; let v = self.vorzeichen()?; self.tiefe -= 1; return Some(-v) } self.potenz() }
    fn potenz(&mut self) -> Option<f64> { let v = self.zahl()?; let v = if self.nimm(&['%']).is_some() { v / 100.0 } else { v }; if self.nimm(&['^']).is_some() { return Some(v.powf(self.vorzeichen()?)) } Some(v) }
    fn zahl(&mut self) -> Option<f64> {
        if self.nimm(&['(']).is_some() { self.tiefe += 1; if self.tiefe > 60 { return None } let v = self.summe()?; self.nimm(&[')'])?; self.tiefe -= 1; return Some(v) }
        self.sieh(); let a = self.i; while self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || ".,'’".contains(*c)) { self.i += 1 }
        self.t[a..self.i].iter().filter(|c| !"'’".contains(**c)).map(|c| if *c == ',' { '.' } else { *c }).collect::<String>().parse().ok()
    }
}
/// Ergebnis, wenn der Text eine Rechnung ist (mindestens ein Rechenzeichen)
pub fn rechnen(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('=').trim(); if s.len() > 200 || !s.chars().any(|c| c.is_ascii_digit()) || !s.chars().skip(1).any(|c| "+-*/^%×·÷:−–".contains(c)) { return None }
    let t: Vec<char> = s.chars().collect(); let mut l = L { t: &t, i: 0, tiefe: 0 }; let v = l.summe()?; if l.sieh().is_some() || !v.is_finite() { return None }
    let v = if v == 0.0 { 0.0 } else { v }; if v.abs() >= 1e15 || v.abs() < 1e-9 && v != 0.0 { return Some(format!("{v:e}")) } let r = format!("{v:.10}"); Some(r.trim_end_matches('0').trim_end_matches('.').to_string())
}
#[cfg(test)]
mod tests {
    #[test] fn rechnet() {
        for (a, e) in [("2+3*4", "14"), ("(2+3)*4 =", "20"), ("10/4", "2.5"), ("1'250,50 * 2", "2501"), ("2^10", "1024"), ("-3^2", "-9"), ("200*15%", "30"), ("0.1+0.2", "0.3"), ("7:2", "3.5")] { assert_eq!(super::rechnen(a).as_deref(), Some(e), "{a}") }
        for a in ["kate", "42", "2+", "1/0", "a+b", "-5", "2026-", &"(".repeat(150)] { assert_eq!(super::rechnen(a), None, "{a}") }
    }
}
