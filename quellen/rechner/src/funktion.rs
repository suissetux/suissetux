// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Funktionen in x für die Grafik: lesen, ausrechnen und besondere Punkte finden (Nullstellen, Schnittpunkte, Hoch- und Tiefpunkte).
//! Zum Zeichnen genügt Gleitkomma.
#[derive(Clone, Debug, PartialEq)]
enum K { Zahl(f64), X, Neg(Box<K>), Zwei(char, Box<K>, Box<K>), F(Fkt, Box<K>), Log(Box<K>, Box<K>), Wurzel(Box<K>, Box<K>) }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fkt { Sin, Cos, Tan, Sec, Csc, Cot, Asin, Acos, Atan, Sinh, Cosh, Tanh, Asinh, Acosh, Atanh, Ln, Lg, Exp, Sqrt, Cbrt, Abs, Floor, Ceil, Sgn }
const NAMEN: &[(&str, Fkt)] = { use Fkt::*; &[("arcsin", Asin), ("arccos", Acos), ("arctan", Atan), ("asinh", Asinh), ("acosh", Acosh), ("atanh", Atanh), ("asin", Asin), ("acos", Acos), ("atan", Atan), ("sinh", Sinh), ("cosh", Cosh), ("tanh", Tanh), ("sin", Sin), ("cos", Cos), ("tan", Tan), ("sec", Sec), ("csc", Csc), ("cot", Cot), ("floor", Floor), ("ceil", Ceil), ("sqrt", Sqrt), ("cbrt", Cbrt), ("abs", Abs), ("exp", Exp), ("sgn", Sgn), ("lg", Lg), ("ln", Ln)] };
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler { Leer, Unbekannt, Klammer, Unvollstaendig }
/// `winkel`: Bogenmass je Einheit, damit sin(x) auch in Grad geht
#[derive(Clone, Debug, PartialEq)]
pub struct Funktion { k: K, winkel: f64 }

struct Leser<'a> { s: &'a [char], i: usize, tiefe: usize }
impl Leser<'_> {
    fn da(&self) -> Option<char> { self.s.get(self.i).copied() }
    fn nimm(&mut self, c: char) -> bool { let j = self.da() == Some(c); if j { self.i += 1 } j }
    fn wort(&mut self, w: &str) -> bool { let n = w.chars().count(); let j = self.s[self.i..].iter().take(n).copied().eq(w.chars()); if j { self.i += n } j }
    fn summe(&mut self) -> Result<K, Fehler> { self.tiefe += 1; if self.tiefe > 60 { return Err(Fehler::Klammer) } let mut a = self.produkt()?; loop { let c = match self.da() { Some(c @ ('+' | '-')) => c, _ => break }; self.i += 1; a = K::Zwei(c, a.into(), self.produkt()?.into()) } self.tiefe -= 1; Ok(a) }
    fn produkt(&mut self) -> Result<K, Fehler> {
        let mut a = self.vorzeichen()?; loop { match self.da() { Some(c @ ('*' | '/')) => { self.i += 1; a = K::Zwei(c, a.into(), self.vorzeichen()?.into()) } Some('%') => { self.i += 1; a = K::Zwei('%', a.into(), self.vorzeichen()?.into()) } Some('m') if self.wort("mod") => a = K::Zwei('%', a.into(), self.vorzeichen()?.into()),
            // 2x, 3sin(x), (x+1)(x-1): fehlendes Malzeichen
            Some(c) if c.is_alphanumeric() || matches!(c, '(' | '√' | '∛' | '⌊' | '⌈') => a = K::Zwei('*', a.into(), self.hoch()?.into()), _ => return Ok(a) } }
    }
    fn vorzeichen(&mut self) -> Result<K, Fehler> { let mut neg = false; loop { if self.nimm('-') { neg = !neg } else if !self.nimm('+') { break } } let k = self.hoch()?; Ok(if neg { K::Neg(k.into()) } else { k }) }
    fn hoch(&mut self) -> Result<K, Fehler> { let mut a = self.atom()?; loop { match self.da() { Some('²') => { self.i += 1; a = K::Zwei('^', a.into(), K::Zahl(2.0).into()) } Some('³') => { self.i += 1; a = K::Zwei('^', a.into(), K::Zahl(3.0).into()) } Some('^') => { self.i += 1; self.tiefe += 1; if self.tiefe > 60 { return Err(Fehler::Klammer) } let b = self.vorzeichen()?; self.tiefe -= 1; return Ok(K::Zwei('^', a.into(), b.into())) } _ => return Ok(a) } } }
    fn klammer(&mut self, zu: char) -> Result<K, Fehler> { let k = self.summe()?; if self.nimm(zu) || self.da().is_none() && zu == ')' { Ok(k) } else { Err(Fehler::Klammer) } }
    /// Wert einer Funktion: `sin(x)`, aber auch `sin x` und `sin 2x`
    fn wert(&mut self) -> Result<K, Fehler> { if self.nimm('(') { return self.klammer(')') } let mut a = self.hoch()?; while matches!(self.da(), Some('x')) || self.da().is_some_and(|c| c.is_ascii_digit()) { a = K::Zwei('*', a.into(), self.hoch()?.into()) } Ok(a) }
    fn atom(&mut self) -> Result<K, Fehler> {
        let Some(c) = self.da() else { return Err(if self.i == 0 { Fehler::Leer } else { Fehler::Unvollstaendig }) };
        if c.is_ascii_digit() || c == '.' { let a = self.i; while self.da().is_some_and(|c| c.is_ascii_digit() || c == '.') { self.i += 1 } let s: String = self.s[a..self.i].iter().collect(); return s.parse().map(K::Zahl).map_err(|_| Fehler::Unbekannt) }
        if self.nimm('(') { return self.klammer(')') } if self.nimm('|') { let k = self.klammer('|')?; return Ok(K::F(Fkt::Abs, k.into())) } if self.nimm('⌊') { let k = self.klammer('⌋')?; return Ok(K::F(Fkt::Floor, k.into())) } if self.nimm('⌈') { let k = self.klammer('⌉')?; return Ok(K::F(Fkt::Ceil, k.into())) }
        if self.nimm('√') { return Ok(K::F(Fkt::Sqrt, self.wert()?.into())) } if self.nimm('∛') { return Ok(K::F(Fkt::Cbrt, self.wert()?.into())) } if self.nimm('π') || self.wort("pi") { return Ok(K::Zahl(std::f64::consts::PI)) }
        if self.wort("log") || self.wort("root") { let wurzel = self.s[self.i - 1] == 't'; if !self.nimm('(') { return if wurzel { Err(Fehler::Klammer) } else { Ok(K::F(Fkt::Lg, self.wert()?.into())) } } let a = self.summe()?; if self.nimm(';') { let b = self.klammer(')')?; return Ok(if wurzel { K::Wurzel(a.into(), b.into()) } else { K::Log(a.into(), b.into()) }) } if !self.nimm(')') && self.da().is_some() { return Err(Fehler::Klammer) } return Ok(K::F(if wurzel { Fkt::Sqrt } else { Fkt::Lg }, a.into())) }
        for (n, f) in NAMEN { if self.wort(n) { let um = self.wort("⁻¹") || self.wort("^-1") || self.wort("^(-1)"); let f = if um { match f { Fkt::Sin => Fkt::Asin, Fkt::Cos => Fkt::Acos, Fkt::Tan => Fkt::Atan, Fkt::Sinh => Fkt::Asinh, Fkt::Cosh => Fkt::Acosh, Fkt::Tanh => Fkt::Atanh, _ => return Err(Fehler::Unbekannt) } } else { *f }; let quadrat = !um && (self.wort("²") || self.wort("^2")); let k = K::F(f, self.wert()?.into()); return Ok(if quadrat { K::Zwei('^', k.into(), K::Zahl(2.0).into()) } else { k }) } }
        if self.nimm('x') { return Ok(K::X) } if self.nimm('e') { return Ok(K::Zahl(std::f64::consts::E)) } Err(if matches!(c, ')' | '|') { Fehler::Klammer } else if matches!(c, '+' | '-' | '*' | '/' | '^' | ';' | '%') { Fehler::Unvollstaendig } else { Fehler::Unbekannt })
    }
}
impl Funktion {
    /// Liest `y = x² − 2`, `f(x)=2x`, `sin(x)/x`, `|x|`, `log(x; 2)`; Komma oder Punkt als Dezimalzeichen
    pub fn lesen(s: &str) -> Result<Self, Fehler> {
        let mut c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).map(|c| match c { '×' | '·' | '⋅' => '*', '÷' | ':' => '/', '−' | '–' => '-', ',' => '.', _ => c }).collect(); if c.len() > 400 { return Err(Fehler::Unbekannt) }
        for a in ["y=", "f(x)="] { let n = a.len(); if c.len() >= n && c[..n].iter().copied().eq(a.chars()) { c.drain(..n); break } }
        let mut l = Leser { s: &c, i: 0, tiefe: 0 }; let k = l.summe()?; if l.i < c.len() { return Err(if matches!(c[l.i], ')' | '|' | '⌋' | '⌉') { Fehler::Klammer } else { Fehler::Unbekannt }) } Ok(Self { k, winkel: 1.0 })
    }
    pub fn mit_winkel(self, w: crate::zahl::Winkel) -> Self { use crate::zahl::Winkel::*; let winkel = match w { Rad => 1.0, Deg => std::f64::consts::PI / 180.0, Grad => std::f64::consts::PI / 200.0 }; Self { winkel, ..self } }
    pub fn wert(&self, x: f64) -> f64 { rechne(&self.k, x, self.winkel) }
}
fn hoch(a: f64, k: &K, x: f64, w: f64) -> f64 {
    // x^(1/3) geht auch für negative x
    if a < 0.0 && let K::Zwei('/', z, n) = k { let (z, n) = (rechne(z, x, w), rechne(n, x, w)); if n.rem_euclid(2.0) == 1.0 && z.fract() == 0.0 { let b = (-a).powf(z / n); return if z.rem_euclid(2.0) == 1.0 { -b } else { b } } } a.powf(rechne(k, x, w))
}
fn rechne(k: &K, x: f64, w: f64) -> f64 {
    match k { K::Zahl(z) => *z, K::X => x, K::Neg(a) => -rechne(a, x, w), K::Zwei('^', a, b) => hoch(rechne(a, x, w), b, x, w), K::Zwei(o, a, b) => { let (a, b) = (rechne(a, x, w), rechne(b, x, w)); match o { '+' => a + b, '-' => a - b, '*' => a * b, '/' => a / b, _ => a - b * (a / b).floor() } }
        K::Log(a, b) => rechne(a, x, w).ln() / rechne(b, x, w).ln(), K::Wurzel(a, n) => { let (a, n) = (rechne(a, x, w), rechne(n, x, w)); if a < 0.0 && n.rem_euclid(2.0) == 1.0 { -(-a).powf(1.0 / n) } else { a.powf(1.0 / n) } }
        K::F(f, a) => { let a = rechne(a, x, w); use Fkt::*; match f { Sin => (a * w).sin(), Cos => (a * w).cos(), Tan => (a * w).tan(), Sec => 1.0 / (a * w).cos(), Csc => 1.0 / (a * w).sin(), Cot => 1.0 / (a * w).tan(), Asin => a.asin() / w, Acos => a.acos() / w, Atan => a.atan() / w, Sinh => a.sinh(), Cosh => a.cosh(), Tanh => a.tanh(), Asinh => a.asinh(), Acosh => a.acosh(), Atanh => a.atanh(), Ln => a.ln(), Lg => a.log10(), Exp => a.exp(), Sqrt => a.sqrt(), Cbrt => a.cbrt(), Abs => a.abs(), Floor => a.floor(), Ceil => a.ceil(), Sgn => if a == 0.0 { 0.0 } else { a.signum() } } } }
}

/// Stellen, an denen `g` im Bereich durch null geht. Sprünge und Polstellen zählen nicht.
fn wechsel(g: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> Vec<f64> {
    let s = (b - a) / n as f64; let mut v: Vec<f64> = vec![]; let mut neu = |x: f64| if v.last().is_none_or(|l| (x - l).abs() > s * 0.5) { v.push(x) }; let mut nullen = 0; let mut x0 = a; let mut y0 = g(a);
    for i in 1..=n { let x1 = a + s * i as f64; let y1 = g(x1);
        // Liegt die Kurve ein Stück weit genau auf null, ist das kein einzelner Punkt
        if y1 == 0.0 { nullen += 1; if nullen > 4 { return vec![] } neu(x1) } else { nullen = 0; if y0 != 0.0 && y0.is_finite() && y1.is_finite() && y0.signum() != y1.signum() {
            let (mut l, mut r, mut yl) = (x0, x1, y0); for _ in 0..80 { let m = (l + r) / 2.0; let y = g(m); if !y.is_finite() { break } if y == 0.0 { l = m; r = m; break } if y.signum() == yl.signum() { l = m; yl = y } else { r = m } } let m = (l + r) / 2.0; if g(m).abs() <= 1e-6 * y0.abs().max(y1.abs()).max(1e-12) { neu(m) }
        } } (x0, y0) = (x1, y1) } v
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art { Null, Schnitt, Hoch, Tief }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punkt { pub x: f64, pub y: f64, pub art: Art, pub f: usize }
/// Besondere Punkte im sichtbaren Bereich, höchstens 60 je Kurve
pub fn punkte(fs: &[(usize, &Funktion)], a: f64, b: f64) -> Vec<Punkt> {
    let n = 1601; let mut v = vec![]; let h = (b - a) * 1e-5; let glatt = |x: f64| { let r = 10f64.powf((b - a).log10().floor() - 9.0); let g = (x / r).round() * r; if g.abs() < r { 0.0 } else { g } };
    for (i, (nr, f)) in fs.iter().enumerate() {
        let ab = |x: f64| (f.wert(x + h) - f.wert(x - h)) / (2.0 * h);
        for x in wechsel(&|x| f.wert(x), a, b, n).into_iter().take(60) { v.push(Punkt { x: glatt(x), y: 0.0, art: Art::Null, f: *nr }) }
        for x in wechsel(&ab, a, b, n).into_iter().take(60) { let y = f.wert(x); let d = (b - a) / 400.0; let (l, r) = (f.wert(x - d), f.wert(x + d)); let art = if l < y && r < y { Art::Hoch } else if l > y && r > y { Art::Tief } else { continue }; let x = glatt(x); let y = glatt(f.wert(x)); if y == 0.0 { v.retain(|p| !(p.f == *nr && p.art == Art::Null && (p.x - x).abs() < d)) } v.push(Punkt { x, y, art, f: *nr }) }
        for (_, g) in &fs[i + 1..] { for x in wechsel(&|x| f.wert(x) - g.wert(x), a, b, n).into_iter().take(60) { let x = glatt(x); v.push(Punkt { x, y: glatt(f.wert(x)), art: Art::Schnitt, f: *nr }) } }
    } v
}

#[cfg(test)]
mod tests { use super::*;
    fn w(s: &str, x: f64) -> f64 { Funktion::lesen(s).unwrap_or_else(|e| panic!("{s}: {e:?}")).wert(x) }
    #[test] fn liest_und_rechnet() {
        for (s, x, soll) in [("x² − 2", 3.0, 7.0), ("y = 2x + 1", 3.0, 7.0), ("f(x)=x^2", -3.0, 9.0), ("-x^2", 3.0, -9.0), ("2^3^2", 0.0, 512.0), ("(x+1)(x-1)", 3.0, 8.0), ("3sin(x)", 0.0, 0.0), ("2x²", 3.0, 18.0), ("1/2x", 4.0, 2.0), ("0,5x", 4.0, 2.0), ("|x-3|", 1.0, 2.0), ("√(x)", 9.0, 3.0), ("√x+1", 9.0, 4.0), ("sqrt(x)", 16.0, 4.0), ("∛x", -8.0, -2.0), ("x^(1/3)", -8.0, -2.0), ("log(100)", 0.0, 2.0), ("log(8; 2)", 0.0, 3.0), ("root(27;3)", 0.0, 3.0), ("ln(e)", 0.0, 1.0), ("e^x", 0.0, 1.0), ("2πx", 1.0, std::f64::consts::TAU), ("⌊x⌋ + ⌈x⌉", 1.5, 3.0), ("sin 2x", std::f64::consts::FRAC_PI_4, 1.0), ("cos(x)²", 0.0, 1.0), ("sin²(x)+cos²(x)", 1.3, 1.0), ("sin⁻¹(x)", 1.0, std::f64::consts::FRAC_PI_2), ("7 mod 3", 0.0, 1.0), ("x×3÷2", 4.0, 6.0), ("2-3-4", 0.0, -5.0), ("--x", 2.0, 2.0), ("(x+1", 2.0, 3.0), ("exp(x)", 0.0, 1.0), ("X", 5.0, 5.0), ("xsin(x)", 0.0, 0.0), ("5", 9.0, 5.0)] { assert!((w(s, x) - soll).abs() < 1e-9, "{s} = {}", w(s, x)) }
        for (s, f) in [("", Fehler::Leer), ("x+", Fehler::Unvollstaendig), ("*x", Fehler::Unvollstaendig), ("x)", Fehler::Klammer), ("|x", Fehler::Klammer), ("abc(x)", Fehler::Unbekannt), ("x#2", Fehler::Unbekannt), ("1.2.3", Fehler::Unbekannt), ("y=", Fehler::Leer)] { assert_eq!(Funktion::lesen(s), Err(f), "{s}") } assert!(Funktion::lesen(&"(".repeat(390)).is_err()); assert!(Funktion::lesen(&"2^".repeat(190)).is_err()); assert!(Funktion::lesen(&"-".repeat(390)).is_err());
    }
    #[test] fn in_grad() { let f = |s: &str| Funktion::lesen(s).unwrap().mit_winkel(crate::zahl::Winkel::Deg); assert!((f("sin(x)").wert(30.0) - 0.5).abs() < 1e-12); assert!((f("sin⁻¹(x)").wert(0.5) - 30.0).abs() < 1e-9); assert!((f("sinh(x)").wert(1.0) - 1f64.sinh()).abs() < 1e-12); }
    #[test] fn besondere_punkte() {
        let f = |s| Funktion::lesen(s).unwrap(); let p = |v: &[&Funktion], a, b| punkte(&v.iter().copied().enumerate().collect::<Vec<_>>(), a, b); let hat = |v: &[Punkt], art, x: f64, y: f64| v.iter().any(|p| p.art == art && (p.x - x).abs() < 1e-5 && (p.y - y).abs() < 1e-5);
        let v = p(&[&f("x²-4")], -10.0, 10.0); assert_eq!(v.len(), 3, "{v:?}"); assert!(hat(&v, Art::Null, -2.0, 0.0) && hat(&v, Art::Null, 2.0, 0.0) && hat(&v, Art::Tief, 0.0, -4.0)); let v = p(&[&f("1/x")], -10.0, 10.0); assert!(v.is_empty(), "{v:?}"); let v = p(&[&f("tan(x)")], -5.0, 5.0); assert_eq!(v.len(), 3, "{v:?}"); let v = p(&[&f("0")], -5.0, 5.0); assert!(v.is_empty());
        let v = p(&[&f("x²"), &f("x+2")], -10.0, 10.0); assert!(hat(&v, Art::Schnitt, -1.0, 1.0) && hat(&v, Art::Schnitt, 2.0, 4.0), "{v:?}"); assert_eq!(v.iter().filter(|p| p.art == Art::Schnitt).count(), 2); assert!(hat(&v, Art::Tief, 0.0, 0.0)); let v = p(&[&f("sin(x)")], -10.0, 10.0); assert!(hat(&v, Art::Hoch, std::f64::consts::FRAC_PI_2, 1.0)); assert_eq!(v.iter().filter(|p| p.art == Art::Null).count(), 7); let v = p(&[&f("floor(x)")], -3.5, 3.5); assert!(v.iter().all(|p| p.art != Art::Null), "{v:?}"); assert!(p(&[&f("√x")], -4.0, -1.0).is_empty());
    } }
