// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zahlen ohne die Rundungsfehler von Gleitkomma: Jede Zahl ist ein genauer Bruch. 0.1 + 0.2 ist 0.3, und 1 ÷ 3 × 3 ist 1.
//! Wurzeln, Winkel und Logarithmen gehen nicht als Bruch auf; sie werden auf 70 Stellen gerechnet. Angezeigt werden höchstens 32.
use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::sync::LazyLock;

/// Stellen in der Anzeige, Stellen für nicht aufgehende Werte, grösster Exponent
pub const STELLEN: usize = 32;
const INNEN: usize = 70;
const GROSS: i64 = 9999;
/// Bits hinter dem Komma beim Rechnen mit fester Stelle, und wie gross ein genauer Bruch werden darf
const P: u64 = 320;
const GENAU_BITS: u64 = 80_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler { DurchNull, Eingabe, Undefiniert, Ueberlauf }
pub type E = Result<Zahl, Fehler>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Winkel { #[default] Deg, Rad, Grad }

/// `genau`: Der Bruch ist der wahre Wert, nicht auf 70 Stellen gerundet
#[derive(Clone, Debug)]
pub struct Zahl { pub r: BigRational, pub genau: bool }
impl PartialEq for Zahl { fn eq(&self, o: &Self) -> bool { self.r == o.r } }
impl Default for Zahl { fn default() -> Self { Self::null() } }
impl From<i64> for Zahl { fn from(n: i64) -> Self { Self { r: BigRational::from_integer(n.into()), genau: true } } }
impl From<BigInt> for Zahl { fn from(n: BigInt) -> Self { Self { r: BigRational::from_integer(n), genau: true } } }

fn zehner(n: i64) -> BigInt { BigInt::from(10u8).pow(n.max(0) as u32) }
fn ganz(n: i64) -> BigRational { BigRational::from_integer(n.into()) }
/// Grösse als Zweierpotenz: 2^(n-1) < |r| < 2^(n+1)
fn bits(r: &BigRational) -> i64 { r.numer().bits() as i64 - r.denom().bits() as i64 }

/// Gültige Ziffern ohne Nullen am Ende und die Zahl der Stellen vor dem Komma: 0.d1d2d3… × 10^stellen
pub fn ziffern(r: &BigRational, n: usize) -> (String, i64) {
    if r.is_zero() { return (String::new(), 0) }
    let (z, q) = (r.numer().magnitude(), r.denom().magnitude());
    let mut e = (bits(r) as f64 * std::f64::consts::LOG10_2).floor() as i64 + 1;
    loop {
        let k = n as i64 - e;
        let (a, b) = if k >= 0 { (z * zehner(k).magnitude(), q.clone()) } else { (z.clone(), q * zehner(-k).magnitude()) };
        let s = ((a * 2u8 + &b) / (b * 2u8)).to_string();
        // Die Schätzung liegt höchstens um eins daneben
        if s.len() > n { e += 1; if s.len() == n + 1 && s[1..].bytes().all(|c| c == b'0') { return ("1".into(), e) } } else if s.len() < n { e -= 1 } else { return (s.trim_end_matches('0').to_owned(), e) }
    }
}
/// Auf `n` gültige Ziffern gerundet
fn runden(r: &BigRational, n: usize) -> BigRational {
    if r.is_zero() { return r.clone() }
    let (s, e) = ziffern(r, n); let m: BigInt = s.parse().unwrap(); let m = if r.is_negative() { -m } else { m }; let k = e - s.len() as i64;
    if k >= 0 { BigRational::from_integer(m * zehner(k)) } else { BigRational::new(m, zehner(-k)) }
}

// ---- Rechnen mit fester Stelle: x steht für x / 2^p ----
fn fest(r: &BigRational, p: u64) -> BigInt { (r.numer() << p).div_floor(r.denom()) }
fn bruch(x: &BigInt, p: u64) -> BigRational { BigRational::new(x.clone(), BigInt::one() << p) }
fn mal(a: &BigInt, b: &BigInt, p: u64) -> BigInt { (a * b) >> p }
/// arctan(1/n), für π
fn atan_kehr(n: u32, p: u64) -> BigInt { let q = BigInt::from(n * n); let mut t = (BigInt::one() << p) / n; let mut s = t.clone(); let mut k = 1u32; while !t.is_zero() { t = -t / &q; k += 2; s += &t / k } s }
const PK: u64 = 1200;
static PI: LazyLock<BigInt> = LazyLock::new(|| (atan_kehr(5, PK + 16) * 16 - atan_kehr(239, PK + 16) * 4) >> 16u32);
static LN2: LazyLock<BigInt> = LazyLock::new(|| atanh_reihe(&((BigInt::one() << PK) / 3), PK) * 2);
fn pi_fest(p: u64) -> BigInt { &*PI >> (PK - p) }
fn ln2_fest(p: u64) -> BigInt { &*LN2 >> (PK - p) }
fn atanh_reihe(x: &BigInt, p: u64) -> BigInt { let q = mal(x, x, p); let mut t = x.clone(); let mut s = x.clone(); let mut k = 1u32; loop { t = mal(&t, &q, p); k += 2; let d = &t / k; if d.is_zero() || d == BigInt::from(-1) { return s } s += d } }
/// ln(r) für r > 0
fn ln_fest(r: &BigRational, p: u64) -> BigInt {
    let mut k = bits(r); let mut m = if k >= 0 { r / BigRational::from_integer(BigInt::one() << k as u64) } else { r * BigRational::from_integer(BigInt::one() << (-k) as u64) };
    if m > BigRational::new(7.into(), 5.into()) { m /= ganz(2); k += 1 } else if m < BigRational::new(7.into(), 10.into()) { m *= ganz(2); k -= 1 }
    let y = (&m - ganz(1)) / (&m + ganz(1)); atanh_reihe(&fest(&y, p), p) * 2 + ln2_fest(p) * k
}
fn ln_roh(r: &BigRational) -> BigRational { let nah = bits(&(r - ganz(1))).min(0).unsigned_abs().min(800); let p = P + if bits(r).abs() <= 1 { nah } else { 0 }; bruch(&ln_fest(r, p), p) }
/// e^x als Festzahl mal 2^k
fn exp_fest(x: &BigInt, p: u64) -> (BigInt, i64) {
    let g = 24; let q = p + g; let x = x << g; let l = ln2_fest(q); let k = x.div_floor(&l); let r = (x - &k * &l) >> 8u32; let eins = BigInt::one() << q;
    let (mut t, mut s, mut n) = (eins.clone(), eins, 1u32); loop { t = mal(&t, &r, q) / n; if t.is_zero() { break } s += &t; n += 1 } for _ in 0..8 { s = mal(&s, &s, q) }
    (s >> g, k.to_i64().unwrap_or(i64::MAX / 2))
}
fn exp_roh(x: &BigRational) -> Result<BigRational, Fehler> {
    if x.is_zero() { return Ok(ganz(1)) } if bits(x) > 17 { return Err(Fehler::Ueberlauf) }
    let (m, k) = exp_fest(&fest(x, P), P); if k.abs() > 34_000 { return Err(Fehler::Ueberlauf) }
    Ok(if k >= 0 { bruch(&(m << k as u64), P) } else { bruch(&m, P + (-k) as u64) })
}
/// sin und cos für |r| ≤ π/4
fn sincos_reihe(r: &BigInt, p: u64) -> (BigInt, BigInt) {
    let q = mal(r, r, p); let reihe = |anfang: BigInt, mut n: u32| { let (mut t, mut s) = (anfang.clone(), anfang); loop { t = -(mal(&t, &q, p) / (n * (n + 1))); n += 2; if t.is_zero() || t == BigInt::from(-1) { return s } s += &t } }; (reihe(r.clone(), 2), reihe(BigInt::one() << p, 1))
}
fn sincos(x: &BigRational) -> (BigRational, BigRational) {
    let mehr = bits(x).max(0) as u64; let p = P + mehr; let h = pi_fest(p + 1) >> 2u32; let f = fest(x, p); let n = (&f + (&h >> 1u32)).div_floor(&h); let r = f - &n * &h; let (s, c) = sincos_reihe(&r, p);
    let (s, c) = match n.mod_floor(&4.into()).to_u8().unwrap() { 0 => (s, c), 1 => (c, -s), 2 => (-s, -c), _ => (-c, s) }; (bruch(&s, p), bruch(&c, p))
}
fn atan_roh(x: &BigRational) -> BigRational {
    if x.is_negative() { return -atan_roh(&-x) } if bits(x) < -100 { return x.clone() } if x > &ganz(1) { return bruch(&(pi_fest(P + 1) >> 2u32), P) - atan_roh(&x.recip()) }
    let p = P + 100; let eins = BigInt::one() << p; let mut t = fest(x, p); for _ in 0..3 { let w = ((&eins * &eins) + &t * &t).sqrt(); t = (&t << p) / (&eins + w) }
    let q = mal(&t, &t, p); let (mut u, mut s, mut k) = (t.clone(), t, 1i32); loop { u = -mal(&u, &q, p); k += 2; let d = &u / k; if d.is_zero() { break } s += d } bruch(&(s * 8), p)
}
/// Bernoulli-Zahlen B2, B4 … B80, für die Fakultät von Kommazahlen
static BERNOULLI: LazyLock<Vec<BigRational>> = LazyLock::new(|| {
    let mut b: Vec<BigRational> = vec![ganz(1)]; for m in 1..=80i64 { let mut c = BigInt::one(); let mut s = BigRational::zero(); for (k, w) in b.iter().enumerate() { s += w * BigRational::from_integer(c.clone()); c = c * (m + 1 - k as i64) / (k as i64 + 1) } b.push(-s / ganz(m + 1)) } (1..=40).map(|k| b[2 * k].clone()).collect()
});
/// Γ(z) für z > 0 über die Stirling-Reihe
fn gamma(z: &BigRational) -> Result<BigRational, Fehler> {
    let n = (ganz(90) - z).ceil().to_integer().to_i64().unwrap_or(0).max(0); let w = runden(&(z + ganz(n)), 100); let mut l = (&w - BigRational::new(1.into(), 2.into())) * bruch(&ln_fest(&w, P), P) - &w + bruch(&ln_fest(&(bruch(&pi_fest(P), P) * ganz(2)), P), P) / ganz(2);
    let q = runden(&(&w * &w).recip(), 100); let mut h = runden(&w.recip(), 100); for (i, b) in BERNOULLI.iter().enumerate() { let k = i as i64 + 1; l += runden(&(b * &h / ganz(2 * k * (2 * k - 1))), 100); h = runden(&(h * &q), 100) }
    let g = exp_roh(&l)?; let mut t = ganz(1); for i in 0..n { t = runden(&(t * (z + ganz(i))), 100) } Ok(g / t)
}

fn wurzel_genau(r: &BigRational, n: u32) -> Option<BigRational> { let w = |b: &BigUint| { let w = b.nth_root(n); (w.pow(n) == *b).then_some(w) }; if r.numer().bits() + r.denom().bits() > 20_000 { return None } Some(BigRational::new(BigInt::from_biguint(r.numer().sign(), w(r.numer().magnitude())?), w(r.denom().magnitude())?.into())) }
fn wurzel_roh(r: &BigRational) -> BigRational {
    if let Some(w) = wurzel_genau(r, 2) { return w } let mut s = 2 * P as i64 - bits(r); if s % 2 != 0 { s += 1 }
    let q = if s >= 0 { (r.numer() << s as u64) / r.denom() } else { r.numer() / (r.denom() << (-s) as u64) }; let w = q.sqrt(); if s >= 0 { bruch(&w, (s / 2) as u64) } else { BigRational::from_integer(w << (-s / 2) as u64) }
}

impl Zahl {
    pub fn null() -> Self { Self::from(0) }
    /// Prüft die Grösse, kürzt lange Brüche und räumt Rundungsreste weg: 1.99999… (70 Stellen) ist 2
    fn neu(r: BigRational, genau: bool) -> E {
        if r.is_zero() { return Ok(Self { r, genau }) } let g = bits(&r) as f64 * std::f64::consts::LOG10_2; if g > GROSS as f64 + 1.4 || g < -(GROSS as f64) - 1.0 { return Err(Fehler::Ueberlauf) }
        if g > GROSS as f64 - 1.0 && ziffern(&r, 1).1 > GROSS + 1 || g < 2.0 - GROSS as f64 && ziffern(&r, 1).1 < 1 - GROSS { return Err(Fehler::Ueberlauf) }
        if genau && r.numer().bits() + r.denom().bits() <= GENAU_BITS { return Ok(Self { r, genau }) }
        let glatt = runden(&r, 58); let stellen = ziffern(&glatt, 58).0.len(); Ok(Self { r: if stellen <= 42 { glatt } else { runden(&r, INNEN) }, genau: false })
    }
    fn rund(r: BigRational) -> E { Self::neu(r, false) }
    /// `-12.5e+3`, wie es die Tasten und die Ablage liefern
    pub fn lesen(s: &str) -> Option<Self> {
        let s = s.trim(); let (neg, s) = match s.strip_prefix(['-', '−']) { Some(r) => (true, r), None => (false, s.strip_prefix('+').unwrap_or(s)) }; let (m, e) = s.split_once(['e', 'E']).unwrap_or((s, "0")); let (g, k) = m.split_once('.').unwrap_or((m, ""));
        if g.len() + k.len() == 0 || g.len() + k.len() > 12_000 || !g.bytes().chain(k.bytes()).all(|c| c.is_ascii_digit()) { return None } let e = e.strip_prefix('+').unwrap_or(e); let e: i64 = if e.is_empty() || e == "-" { 0 } else { e.parse().ok()? }; if e.abs() > 20_000 { return None }
        let z: BigInt = format!("0{g}{k}").parse().ok()?; let e = e - k.len() as i64; let r = if e >= 0 { BigRational::from_integer(z * zehner(e)) } else { BigRational::new(z, zehner(-e)) }; Self::neu(if neg { -r } else { r }, true).ok()
    }
    pub fn pi() -> Self { Self { r: runden(&bruch(&pi_fest(P), P), INNEN), genau: false } }
    pub fn e() -> Self { Self { r: runden(&exp_roh(&ganz(1)).unwrap(), INNEN), genau: false } }
    /// Zufallszahl von 0 bis 1 mit 32 Stellen
    pub fn zufall() -> Self { use std::io::Read; let mut b = [0u8; 20]; if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() { use std::hash::{BuildHasher, Hasher}; for t in b.chunks_mut(8) { let z = std::hash::RandomState::new().build_hasher().finish().to_le_bytes(); let n = t.len(); t.copy_from_slice(&z[..n]) } } let z = zehner(32); Self { r: BigRational::new(BigInt::from_bytes_le(Sign::Plus, &b).mod_floor(&z), z), genau: true } }
    pub fn ist_null(&self) -> bool { self.r.is_zero() }
    pub fn negativ(&self) -> bool { self.r.is_negative() }
    pub fn ist_ganz(&self) -> bool { self.r.is_integer() }
    pub fn als_ganz(&self) -> BigInt { self.r.to_integer() }
    pub fn f64(&self) -> f64 { let (s, e) = ziffern(&self.r, 20); if s.is_empty() { return 0.0 } let w: f64 = format!("0.{s}e{e}").parse().unwrap_or(f64::NAN); if self.negativ() { -w } else { w } }

    // ---- Grundrechnen ----
    fn aus(&self, o: &Self, r: BigRational) -> E { Self::neu(r, self.genau && o.genau) }
    /// Beim Addieren gerundeter Zahlen bleibt sonst ein Rest wie 1e-70 stehen
    fn summe(&self, o: &Self, r: BigRational) -> E { if !(self.genau && o.genau) && !r.is_zero() && bits(&r) < bits(&self.r).max(bits(&o.r)) - 170 { return Ok(Self { r: BigRational::zero(), genau: false }) } self.aus(o, r) }
    pub fn plus(&self, o: &Self) -> E { if o.ist_null() { return Ok(self.clone()) } if self.ist_null() { return Ok(o.clone()) } self.summe(o, &self.r + &o.r) }
    pub fn minus(&self, o: &Self) -> E { self.plus(&o.neg()) }
    pub fn mal(&self, o: &Self) -> E { self.aus(o, &self.r * &o.r) }
    pub fn durch(&self, o: &Self) -> E { if o.ist_null() { return Err(if self.ist_null() { Fehler::Undefiniert } else { Fehler::DurchNull }) } self.aus(o, &self.r / &o.r) }
    /// Rest mit dem Vorzeichen des Teilers
    pub fn modulo(&self, o: &Self) -> E { if o.ist_null() { return Err(Fehler::Undefiniert) } self.aus(o, &self.r - &o.r * (&self.r / &o.r).floor()) }
    pub fn neg(&self) -> Self { Self { r: -&self.r, genau: self.genau } }
    pub fn betrag(&self) -> Self { Self { r: self.r.abs(), genau: self.genau } }
    pub fn boden(&self) -> Self { Self { r: self.r.floor(), genau: true } }
    pub fn decke(&self) -> Self { Self { r: self.r.ceil(), genau: true } }
    pub fn kehrwert(&self) -> E { if self.ist_null() { Err(Fehler::DurchNull) } else { Self::neu(self.r.recip(), self.genau) } }
    pub fn quadrat(&self) -> E { self.mal(self) }
    pub fn kubik(&self) -> E { self.quadrat()?.mal(self) }

    // ---- Wurzeln, Potenzen, Logarithmen ----
    pub fn wurzel(&self) -> E { if self.negativ() { return Err(Fehler::Eingabe) } if self.ist_null() { return Ok(self.clone()) } if self.genau && let Some(w) = wurzel_genau(&self.r, 2) { return Self::neu(w, true) } Self::rund(wurzel_roh(&self.r)) }
    pub fn wurzel3(&self) -> E { self.wurzel_n(&Self::from(3)) }
    pub fn wurzel_n(&self, n: &Self) -> E { if n.ist_null() { return Err(Fehler::DurchNull) } if self.genau && n.ist_ganz() && let Some(k) = n.als_ganz().to_u32().filter(|k| (2..=1000).contains(k)) && !self.ist_null() && (!self.negativ() || k % 2 == 1) && let Some(w) = wurzel_genau(&self.r, k) { return Self::neu(w, true) } self.hoch(&n.kehrwert()?) }
    pub fn hoch(&self, e: &Self) -> E {
        if e.ist_null() { return Ok(Self::from(1)) } if self.ist_null() { return if e.negativ() { Err(Fehler::DurchNull) } else { Ok(Self::null()) } }
        let (z, n) = (e.r.numer(), e.r.denom()); if n.is_one() && let Some(k) = z.to_i32().filter(|k| (self.r.numer().bits() + self.r.denom().bits()).saturating_mul(k.unsigned_abs() as u64) <= GENAU_BITS) { return Self::neu(self.r.pow(k), self.genau && e.genau) }
        // Aus negativen Zahlen gehen nur Wurzeln mit ungerader Zahl
        let minus = if self.negativ() { if n.is_even() || !n.is_one() && !e.genau { return Err(Fehler::Eingabe) } z.is_odd() } else { false };
        let b = self.r.abs(); let r = exp_roh(&(ln_roh(&b) * &e.r))?; Self::rund(if minus { -r } else { r })
    }
    pub fn exp(&self) -> E { Self::rund(exp_roh(&self.r)?) }
    pub fn ln(&self) -> E { if self.ist_null() || self.negativ() { return Err(Fehler::Eingabe) } if self.r.is_one() { return Ok(Self::null()) } Self::rund(ln_roh(&self.r)) }
    pub fn lg(&self) -> E { Self::rund(self.ln()?.r / bruch(&ln_fest(&ganz(10), P), P)) }
    pub fn log(&self, basis: &Self) -> E { let b = basis.ln()?; let x = self.ln()?; if b.ist_null() { return Err(Fehler::DurchNull) } Self::rund(x.r / b.r) }
    pub fn fakultaet(&self) -> E {
        if self.ist_ganz() { if self.negativ() { return Err(Fehler::Eingabe) } let n = self.als_ganz().to_u32().filter(|n| *n <= 3300).ok_or(Fehler::Ueberlauf)?; return Self::neu(BigRational::from_integer((1..=n).fold(BigInt::one(), |a, k| a * k)), true) }
        let z = &self.r + ganz(1); if self.r.abs() > ganz(3300) { return Err(Fehler::Ueberlauf) } if !z.is_negative() { return Self::rund(gamma(&z)?) }
        // Γ(z) = Γ(z + n) ÷ (z · (z+1) · …)
        let n = z.floor().to_integer().to_i64().unwrap().abs(); let g = gamma(&(&z + ganz(n)))?; let mut t = ganz(1); for i in 0..n { t = runden(&(t * (&z + ganz(i))), 100) } Self::rund(g / t)
    }

    // ---- Winkel ----
    /// Vielfache von 15° und dergleichen kommen genau heraus, weil ganze Umdrehungen vor dem Umrechnen wegfallen
    fn im_bogen(&self, w: Winkel) -> Result<(BigRational, Option<i64>), Fehler> {
        if bits(&self.r) > 332 { return Err(Fehler::Eingabe) } let voll = match w { Winkel::Rad => return Ok((self.r.clone(), None)), Winkel::Deg => 360, Winkel::Grad => 400 };
        let rest = &self.r - ganz(voll) * (&self.r / ganz(voll)).floor(); let zwoelftel = &rest * ganz(24) / ganz(voll); Ok((&rest * ganz(2) / ganz(voll) * bruch(&pi_fest(P), P), zwoelftel.is_integer().then(|| zwoelftel.to_integer().to_i64().unwrap())))
    }
    fn null_nah(x: &BigRational, r: BigRational) -> BigRational { if bits(x) > -60 && bits(&r) < -190 { BigRational::zero() } else { r } }
    pub fn sin(&self, w: Winkel) -> E {
        let (x, z) = self.im_bogen(w)?; let h = |z: i64, n: i64| Self::neu(BigRational::new(z.into(), n.into()), true);
        match z { Some(0 | 12) => return h(0, 1), Some(2 | 10) => return h(1, 2), Some(6) => return h(1, 1), Some(14 | 22) => return h(-1, 2), Some(18) => return h(-1, 1), _ => {} } if bits(&x) < -100 { return Self::rund(x) } Self::rund(Self::null_nah(&x, sincos(&x).0))
    }
    pub fn cos(&self, w: Winkel) -> E { match w { Winkel::Rad => { if bits(&self.r) > 332 { return Err(Fehler::Eingabe) } let r = sincos(&self.r).1; Self::rund(Self::null_nah(&ganz(1), r)) } Winkel::Deg => Self::from(90).minus(self)?.sin(w), Winkel::Grad => Self::from(100).minus(self)?.sin(w) } }
    pub fn tan(&self, w: Winkel) -> E { let c = self.cos(w)?; if c.ist_null() { return Err(Fehler::Eingabe) } if let (_, Some(z)) = self.im_bogen(w)? && z % 6 == 3 { return Ok(Self::from(if z % 12 == 3 { 1 } else { -1 })) } let s = self.sin(w)?; Self::rund(s.r / c.r) }
    fn aus_bogen(r: BigRational, w: Winkel) -> E { Self::rund(match w { Winkel::Rad => r, Winkel::Deg => r * ganz(180) / bruch(&pi_fest(P), P), Winkel::Grad => r * ganz(200) / bruch(&pi_fest(P), P) }) }
    pub fn asin(&self, w: Winkel) -> E { let b = self.r.abs(); if b > ganz(1) { return Err(Fehler::Eingabe) } let h = bruch(&pi_fest(P), P) / ganz(2); let r = if b.is_one() { h } else { atan_roh(&(&b / wurzel_roh(&(ganz(1) - &b * &b)))) }; Self::aus_bogen(if self.negativ() { -r } else { r }, w) }
    pub fn acos(&self, w: Winkel) -> E { let b = self.r.abs(); if b > ganz(1) { return Err(Fehler::Eingabe) } let pi = bruch(&pi_fest(P), P); let r = if self.ist_null() { &pi / ganz(2) } else { atan_roh(&(wurzel_roh(&(ganz(1) - &b * &b)) / &b)) }; Self::aus_bogen(if self.negativ() { pi - r } else { r }, w) }
    pub fn atan(&self, w: Winkel) -> E { Self::aus_bogen(atan_roh(&self.r), w) }
    pub fn acot(&self, w: Winkel) -> E { if self.ist_null() { return Self::aus_bogen(bruch(&pi_fest(P), P) / ganz(2), w) } self.kehrwert()?.atan(w) }

    // ---- Hyperbolisch ----
    pub fn sinh(&self) -> E { if bits(&self.r) < -100 || self.ist_null() { return Ok(self.clone()) } if bits(&self.r) < -1 { let p = P + 100; let x = fest(&self.r, p); let q = mal(&x, &x, p); let (mut t, mut s, mut n) = (x.clone(), x, 2u32); loop { t = mal(&t, &q, p) / (n * (n + 1)); n += 2; if t.is_zero() || t == BigInt::from(-1) { return Self::rund(bruch(&s, p)) } s += &t } } let e = exp_roh(&self.r)?; Self::rund((&e - e.recip()) / ganz(2)) }
    pub fn cosh(&self) -> E { let e = exp_roh(&self.r)?; Self::rund((&e + e.recip()) / ganz(2)) }
    pub fn tanh(&self) -> E { if bits(&self.r) > 9 { return Ok(Self::from(if self.negativ() { -1 } else { 1 })) } let (s, c) = (self.sinh()?, self.cosh()?); Self::rund(s.r / c.r) }
    pub fn asinh(&self) -> E { if bits(&self.r) < -100 || self.ist_null() { return Ok(self.clone()) } let b = self.r.abs(); let r = ln_roh(&(&b + wurzel_roh(&(&b * &b + ganz(1))))); Self::rund(if self.negativ() { -r } else { r }) }
    pub fn acosh(&self) -> E { if self.r < ganz(1) { return Err(Fehler::Eingabe) } if self.r.is_one() { return Ok(Self::null()) } Self::rund(ln_roh(&(&self.r + wurzel_roh(&(&self.r * &self.r - ganz(1)))))) }
    pub fn atanh(&self) -> E { if self.r.abs() >= ganz(1) { return Err(Fehler::Eingabe) } if bits(&self.r) < -100 || self.ist_null() { return Ok(self.clone()) } Self::rund(ln_roh(&((ganz(1) + &self.r) / (ganz(1) - &self.r))) / ganz(2)) }

    // ---- Grad, Minuten, Sekunden ----
    /// 12.5125 → 12.3045 (12° 30′ 45″)
    pub fn dms(&self) -> E { let g = self.r.trunc(); let m = (&self.r - &g) * ganz(60); let mm = m.trunc(); let s = (m - &mm) * ganz(60); Self::neu(g + mm / ganz(100) + s / ganz(10_000), self.genau) }
    /// 12.3045 → 12.5125
    pub fn grad(&self) -> E { let g = self.r.trunc(); let m = (&self.r - &g) * ganz(100); let mm = m.trunc(); let s = (m - &mm) * ganz(100); Self::neu(g + mm / ganz(60) + s / ganz(3600), self.genau) }
}

/// Auf `n` gültige Ziffern gerundet, zum Anzeigen
pub fn gerundet(z: &Zahl, n: usize) -> Zahl { Zahl { r: runden(&z.r, n), genau: false } }
/// Text ohne Tausendertrennung mit Punkt und `-`; `wissenschaftlich`: immer als 3.7e+3
pub fn text(z: &Zahl, stellen: usize, wissenschaftlich: bool) -> String {
    let (s, e) = ziffern(&z.r, stellen); let v = if z.negativ() { "-" } else { "" }; if s.is_empty() { return if wissenschaftlich { "0e+0".into() } else { "0".into() } } let n = s.len() as i64;
    let hoch = |s: &str| { let x = e - 1; let m = if s.len() > 1 { format!("{}.{}", &s[..1], &s[1..]) } else { s.to_owned() }; format!("{v}{m}e{}{}", if x < 0 { '-' } else { '+' }, x.abs()) };
    if wissenschaftlich || e > stellen as i64 { return hoch(&s) }
    // Kleine Zahlen mit vielen Ziffern: bis zwei Nullen nach dem Komma opfern Stellen, danach mit Exponent
    if n - e > stellen as i64 { if e < -2 { return hoch(&s) } let (s, f) = ziffern(&z.r, (stellen as i64 + e) as usize); return punkt(v, &s, f) }
    punkt(v, &s, e)
}
fn punkt(v: &str, s: &str, e: i64) -> String { let n = s.len() as i64; if e <= 0 { format!("{v}0.{}{s}", "0".repeat(-e as usize)) } else if n <= e { format!("{v}{s}{}", "0".repeat((e - n) as usize)) } else { format!("{v}{}.{}", &s[..e as usize], &s[e as usize..]) } }

#[cfg(test)]
mod tests { use super::*; use Winkel::*;
    fn z(s: &str) -> Zahl { Zahl::lesen(s).unwrap_or_else(|| panic!("{s}")) }
    fn t(e: E) -> String { e.map_or_else(|f| format!("{f:?}"), |z| text(&z, STELLEN, false)) }
    #[test] fn grundrechnen() {
        assert_eq!(t(z("0.1").plus(&z("0.2"))), "0.3"); assert_eq!(t(z("1").durch(&z("3")).unwrap().mal(&z("3"))), "1"); assert_eq!(t(z("1").durch(&z("3"))), "0.33333333333333333333333333333333"); assert_eq!(t(z("2").durch(&z("3"))), "0.66666666666666666666666666666667");
        assert_eq!(t(z("99999999999999999999999999999999").plus(&z("1"))), "1e+32"); assert_eq!(t(z("99999999999999999999999999999998").plus(&z("1"))), "99999999999999999999999999999999"); assert_eq!(t(z("1").durch(&z("30"))), "0.03333333333333333333333333333333"); assert_eq!(t(z("1").durch(&z("30000"))), "3.3333333333333333333333333333333e-5"); assert_eq!(t(z("0.00001").mal(&z("1"))), "0.00001");
        assert_eq!(t(z("1").durch(&z("0"))), "DurchNull"); assert_eq!(t(z("0").durch(&z("0"))), "Undefiniert"); assert_eq!(t(z("1e9999").mal(&z("10"))), "Ueberlauf"); assert_eq!(t(z("9e9999").mal(&z("1"))), "9e+9999"); assert_eq!(t(z("1e-9999").durch(&z("10"))), "Ueberlauf"); assert_eq!(t(z("1e-9999").mal(&z("1"))), "1e-9999");
        assert_eq!(t(z("-7").modulo(&z("3"))), "2"); assert_eq!(t(z("7").modulo(&z("-3"))), "-2"); assert_eq!(t(z("5.5").modulo(&z("2"))), "1.5"); assert_eq!(t(z("123456789012345678901234567890").mal(&z("987654321098765432109876543210"))), "1.2193263113702179522618503273362e+59"); assert_eq!(text(&z("3703.5"), 32, true), "3.7035e+3");
    }
    #[test] fn wurzeln_und_potenzen() {
        assert_eq!(t(z("2").wurzel()), "1.4142135623730950488016887242097"); assert_eq!(t(z("2").wurzel().unwrap().quadrat()), "2"); assert_eq!(t(z("4").wurzel().unwrap().minus(&z("2"))), "0"); assert_eq!(t(z("2").wurzel().unwrap().quadrat().unwrap().minus(&z("2"))), "0"); assert_eq!(t(z("0.25").wurzel()), "0.5"); assert_eq!(t(z("-1").wurzel()), "Eingabe"); assert_eq!(t(z("1e-9000").wurzel()), "1e-4500");
        assert_eq!(t(z("27").wurzel3()), "3"); assert_eq!(t(z("-8").wurzel3()), "-2"); assert_eq!(t(z("10").wurzel3()), "2.1544346900318837217592935665194"); assert_eq!(t(z("2").hoch(&z("0.5"))), "1.4142135623730950488016887242097"); assert_eq!(t(z("2").hoch(&z("16"))), "65536"); assert_eq!(t(z("2").hoch(&z("-2"))), "0.25"); assert_eq!(t(z("0").hoch(&z("0"))), "1"); assert_eq!(t(z("0").hoch(&z("-1"))), "DurchNull"); assert_eq!(t(z("-8").hoch(&z("1").durch(&z("3")).unwrap())), "-2"); assert_eq!(t(z("-8").hoch(&z("0.5"))), "Eingabe"); assert_eq!(t(z("-2").hoch(&z("3"))), "-8"); assert_eq!(t(z("10").hoch(&z("10000"))), "Ueberlauf"); assert_eq!(t(z("10").hoch(&z("9999"))), "1e+9999"); assert_eq!(t(z("1.0000001").hoch(&z("123456789"))), "229964.05261593017844242471105157"); assert_eq!(t(z("4").hoch(&z("1.5"))), "8");
        assert_eq!(t(z("1").exp()), "2.7182818284590452353602874713527"); assert_eq!(t(z("-1").exp()), "0.36787944117144232159552377016146"); assert_eq!(t(z("2").ln()), "0.69314718055994530941723212145818"); assert_eq!(t(z("1000").lg()), "3"); assert_eq!(t(z("2").lg()), "0.30102999566398119521373889472449"); assert_eq!(t(Zahl::e().ln()), "1"); assert_eq!(t(z("0").ln()), "Eingabe"); assert_eq!(t(z("8").log(&z("2"))), "3"); assert_eq!(t(z("8").log(&z("1"))), "DurchNull"); assert_eq!(t(z("1.0000000000000000000000000000001").ln()), "9.9999999999999999999999999999995e-32"); assert_eq!(t(z("1e-9999").ln()), "-23023.548344847462794495896555389"); assert_eq!(t(z("30000").exp()), "Ueberlauf");
    }
    #[test] fn winkel() {
        for (g, s, c, ta) in [("0", "0", "1", "0"), ("30", "0.5", "0.86602540378443864676372317075294", "0.57735026918962576450914878050196"), ("45", "0.70710678118654752440084436210485", "0.70710678118654752440084436210485", "1"), ("60", "0.86602540378443864676372317075294", "0.5", "1.7320508075688772935274463415059"), ("90", "1", "0", "Eingabe"), ("135", "0.70710678118654752440084436210485", "-0.70710678118654752440084436210485", "-1"), ("180", "0", "-1", "0"), ("270", "-1", "0", "Eingabe"), ("-30", "-0.5", "0.86602540378443864676372317075294", "-0.57735026918962576450914878050196"), ("3600000030", "0.5", "0.86602540378443864676372317075294", "0.57735026918962576450914878050196")] { assert_eq!([t(z(g).sin(Deg)), t(z(g).cos(Deg)), t(z(g).tan(Deg))], [s, c, ta], "{g}") }
        assert_eq!(t(z("1").sin(Rad)), "0.8414709848078965066525023216303"); assert_eq!(t(z("1").cos(Rad)), "0.54030230586813971740093660744298"); assert_eq!(t(z("1").tan(Rad)), "1.5574077246549022305069748074584"); assert_eq!(t(Zahl::pi().sin(Rad)), "0"); assert_eq!(t(Zahl::pi().durch(&z("2")).unwrap().cos(Rad)), "0"); assert_eq!(t(Zahl::pi().durch(&z("2")).unwrap().tan(Rad)), "Eingabe"); assert_eq!(t(z("1e22").sin(Rad)), "-0.85220084976718880177270589375303"); assert_eq!(t(z("1e200").sin(Rad)), "Eingabe"); assert_eq!(t(z("1e-50").sin(Rad)), "1e-50"); assert_eq!(t(z("50").sin(Grad)), "0.70710678118654752440084436210485"); assert_eq!(t(z("100").sin(Grad)), "1");
        assert_eq!(t(z("0.5").asin(Deg)), "30"); assert_eq!(t(z("0.5").acos(Deg)), "60"); assert_eq!(t(z("-1").acos(Deg)), "180"); assert_eq!(t(z("1").atan(Deg)), "45"); assert_eq!(t(z("2").asin(Deg)), "Eingabe"); assert_eq!(t(z("1").atan(Rad)), "0.78539816339744830961566084581988"); assert_eq!(t(z("-3").atan(Rad)), "-1.2490457723982544258299170772811"); assert_eq!(t(z("0").acot(Deg)), "90"); assert_eq!(t(Zahl::pi().plus(&z("0"))), "3.1415926535897932384626433832795");
    }
    #[test] fn hyperbolisch() {
        assert_eq!(t(z("1").sinh()), "1.1752011936438014568823818505956"); assert_eq!(t(z("1").cosh()), "1.5430806348152437784779056207571"); assert_eq!(t(z("1").tanh()), "0.76159415595576488811945828260479"); assert_eq!(t(z("0.1").sinh()), "0.10016675001984402582372938352191"); assert_eq!(t(z("1").sinh().unwrap().asinh()), "1"); assert_eq!(t(z("2").cosh().unwrap().acosh()), "2"); assert_eq!(t(z("0.5").atanh()), "0.54930614433405484569762261846126"); assert_eq!(t(z("0.5").acosh()), "Eingabe"); assert_eq!(t(z("1").atanh()), "Eingabe"); assert_eq!(t(z("1e-40").asinh()), "1e-40"); assert_eq!(t(z("5000").tanh()), "1");
    }
    #[test] fn fakultaet() {
        assert_eq!(t(z("5").fakultaet()), "120"); assert_eq!(t(z("0").fakultaet()), "1"); assert_eq!(t(z("25").fakultaet()), "15511210043330985984000000"); assert_eq!(t(z("170").fakultaet()), "7.2574156153079989673967282111293e+306"); assert_eq!(t(z("3248").fakultaet()), "1.9736342530860425312047080034031e+9997"); assert_eq!(t(z("3249").fakultaet()), "Ueberlauf"); assert_eq!(t(z("-1").fakultaet()), "Eingabe"); assert_eq!(t(z("0.5").fakultaet()), "0.88622692545275801364908374167057"); assert_eq!(t(z("-0.5").fakultaet()), "1.7724538509055160272981674833411"); assert_eq!(t(z("-1.5").fakultaet()), "-3.5449077018110320545963349666823"); assert_eq!(t(z("100.5").fakultaet()), "9.3675679196031301913908553581876e+158");
    }
    #[test] fn grad_minuten_sekunden() { assert_eq!(t(z("12.5125").dms()), "12.3045"); assert_eq!(t(z("12.3045").grad()), "12.5125"); assert_eq!(t(z("-1.5").dms()), "-1.3"); assert_eq!(t(z("0.1").dms().unwrap().grad()), "0.1"); }
    #[test] fn lesen() { assert_eq!(t(Zahl::lesen("-12.50e+3").ok_or(Fehler::Eingabe)), "-12500"); assert_eq!(t(Zahl::lesen("5.").ok_or(Fehler::Eingabe)), "5"); assert_eq!(t(Zahl::lesen(".5").ok_or(Fehler::Eingabe)), "0.5"); for s in ["", "-", ".", "abc", "1.2.3", "1e99999", "0x1f"] { assert!(Zahl::lesen(s).is_none(), "{s}") } for _ in 0..50 { let z = Zahl::zufall(); assert!(!z.negativ() && z.r < ganz(1)) } assert_eq!(z("-2.5").f64(), -2.5); assert!((Zahl::pi().f64() - std::f64::consts::PI).abs() < 1e-15); }
}
