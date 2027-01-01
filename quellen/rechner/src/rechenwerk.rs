// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was die Tasten bewirken. Der Ablauf folgt dem Rechner von Windows (Verhalten von microsoft/calculator, MIT, siehe daten/copyright):
//! Standard rechnet der Reihe nach, Wissenschaftlich und Programmierer nach Rangfolge; „=“ wiederholt den letzten Schritt.
use crate::zahl::{E, Fehler, STELLEN, Winkel, Zahl, text};
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Art { #[default] Standard, Wissenschaftlich, Programmierer }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op2 { Plus, Minus, Mal, Durch, Mod, Hoch, Wurzel, Log, Und, Oder, Xor, Nand, Nor, Links, Rechts, RechtsLogisch }
impl Op2 {
    fn rang(self) -> u8 { use Op2::*; match self { Oder | Xor => 0, Und | Nand | Nor => 1, Plus | Minus => 2, Links | Rechts | RechtsLogisch | Mod | Durch | Mal => 3, Hoch | Wurzel | Log => 4 } }
    pub fn zeichen(self) -> &'static str { use Op2::*; match self { Plus => "+", Minus => "−", Mal => "×", Durch => "÷", Mod => "mod", Hoch => "^", Wurzel => "yroot", Log => crate::texte::t("log Basis"), Und => "AND", Oder => "OR", Xor => "XOR", Nand => "NAND", Nor => "NOR", Links => "<<", Rechts | RechtsLogisch => ">>" } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trig { Sin, Cos, Tan, Sec, Csc, Cot }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op1 { Prozent, Kehrwert, Quadrat, Kubik, Wurzel, Wurzel3, ZehnHoch, ZweiHoch, EHoch, Lg, Ln, Fakultaet, Betrag, Boden, Decke, Dms, Grad, Vorzeichen, Trig { f: Trig, hyp: bool, um: bool }, Nicht, RolL, RolR, RolUeL, RolUeR }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wort { #[default] Qword, Dword, Word, Byte }
impl Wort { pub const ALLE: [Wort; 4] = [Wort::Qword, Wort::Dword, Wort::Word, Wort::Byte]; pub fn bits(self) -> u32 { match self { Wort::Qword => 64, Wort::Dword => 32, Wort::Word => 16, Wort::Byte => 8 } } pub fn name(self) -> &'static str { match self { Wort::Qword => "QWORD", Wort::Dword => "DWORD", Wort::Word => "WORD", Wort::Byte => "BYTE" } } }
#[derive(Clone, Debug, PartialEq)]
pub enum Taste { Ziffer(u8), Komma, Exp, Vorzeichen, Zurueck, C, Ce, Gleich, Auf, Zu, Zwei(Op2), Eins(Op1), Pi, Euler, Zufall, /** Speicher abrufen oder Verlauf übernehmen */ Wert(Zahl), /** ein Bit umschalten */ Bit(u8) }

/// Teile der Zeile über der Anzeige. Eine Funktion umschliesst ihren Wert mit `Vor` und `Nach`.
#[derive(Clone, Debug, PartialEq)]
pub enum Stueck { Wert(Zahl), Op(Op2), Auf, Zu, Vor(Op1, Winkel), Nach, Gleich }
#[derive(Clone, Debug, PartialEq)]
pub struct Eintrag { pub zeile: Vec<Stueck>, pub wert: Zahl, wieder: Option<(Op2, Zahl)>, pub basis: u32 }

/// Die Zahl, die gerade getippt wird
#[derive(Clone, Debug, Default, PartialEq)]
struct Eingabe { neg: bool, z: String, exp: Option<(bool, String)> }
impl Eingabe {
    fn text(&self) -> String { let mut s = String::new(); if self.neg { s.push('-') } s += if self.z.is_empty() { "0" } else { &self.z }; if let Some((n, e)) = &self.exp { s.push('e'); s.push(if *n { '-' } else { '+' }); s += if e.is_empty() { "0" } else { e } } s }
    fn null(&self) -> bool { self.z.bytes().all(|c| c == b'0' || c == b'.') }
    fn ziffer(&mut self, n: u8) -> bool {
        let c = (b'0' + n) as char; if let Some((_, e)) = &mut self.exp { if e == "0" { e.clear() } if e.len() >= 4 { return false } e.push(c); return true }
        if self.z == "0" || self.z.is_empty() { self.z = c.to_string(); return true } if self.z.bytes().filter(u8::is_ascii_digit).count() >= STELLEN + usize::from(self.z.starts_with("0.")) { return false } self.z.push(c); true
    }
    fn komma(&mut self) -> bool { if self.exp.is_some() || self.z.contains('.') { return false } if self.z.is_empty() { self.z.push('0') } self.z.push('.'); true }
    fn zurueck(&mut self) { match &mut self.exp { Some((_, e)) if !e.is_empty() => { e.pop(); } Some(_) => self.exp = None, None => { self.z.pop(); if self.z.is_empty() || self.z == "0" { self.neg = false } } } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kom { #[default] Nichts, Ziffer, Komma, Zwei, Eins, Vorzeichen, Zu, Anderes }

/// Sammelt die Zeile über der Anzeige
#[derive(Clone, Debug, Default)]
struct Zeile { v: Vec<Stueck>, /** Anfang des letzten Werts, solange noch kein Rechenzeichen folgt */ wert: Option<usize>, geklammert: bool, op: Option<usize>, starts: Vec<Option<usize>> }
impl Zeile {
    fn da(&self) -> bool { self.wert.is_some() }
    fn wert(&mut self, z: &Zahl) { self.wert = Some(self.v.len()); self.geklammert = false; self.v.push(Stueck::Wert(z.clone())) }
    fn weg(&mut self) { if let Some(i) = self.wert.take() { self.v.truncate(i) } }
    fn op(&mut self, o: Op2) { self.op = Some(self.v.len()); self.v.push(Stueck::Op(o)); self.wert = None }
    fn op_tauschen(&mut self, o: Op2, klammern: bool) { if let Some(i) = self.op { self.v.truncate(i) } if klammern { self.einklammern() } self.op(o) }
    fn eins(&mut self, o: Op1, w: Winkel) { let i = self.wert.unwrap_or(0); self.v.insert(i, Stueck::Vor(o, w)); self.v.push(Stueck::Nach); self.geklammert = false }
    fn auf(&mut self) { self.starts.push(Some(self.v.len())); self.v.push(Stueck::Auf); self.wert = None }
    fn zu(&mut self) { self.v.push(Stueck::Zu); self.wert = self.starts.pop().flatten(); self.geklammert = true }
    fn merken(&mut self) { self.starts.push(self.wert) }
    fn holen(&mut self) { self.wert = self.starts.pop().flatten() }
    /// Rangwechsel mitten in der Rechnung: 1 + 2, dann × statt + ergibt (1 + 2) ×
    fn einklammern(&mut self) { let i = self.starts.last().copied().flatten().unwrap_or(0); self.v.insert(i, Stueck::Auf); self.v.push(Stueck::Zu) }
}

#[derive(Clone, Debug)]
pub struct Werk {
    pub art: Art, aufnahme: bool, eingabe: Eingabe, wert: Zahl, letzter: Zahl, gehalten: Zahl, op: Option<Op2>, vorher: Option<Op2>, kette: bool, /** noch kein „=“ seit dem letzten Rechenzeichen */ offen: bool, pub fehler: Option<Fehler>,
    klammern: Vec<(Zahl, Option<Op2>)>, rang: Vec<Option<(Op2, Zahl)>>, zuletzt: Kom, jetzt: Kom, zeile: Zeile, /** Zeile nach „=“, bis wieder etwas geschieht */ fertig: Vec<Stueck>,
    pub verlauf: Vec<Eintrag>, pub winkel: Winkel, pub fe: bool, pub basis: u32, pub wort: Wort, uebertrag: bool,
}
const TIEFE: usize = 25; const VERLAUF: usize = 60;
impl Werk {
    pub fn neu(art: Art) -> Self { Self { art, aufnahme: false, eingabe: Eingabe::default(), wert: Zahl::null(), letzter: Zahl::null(), gehalten: Zahl::null(), op: None, vorher: None, kette: false, offen: true, fehler: None, klammern: vec![], rang: vec![], zuletzt: Kom::Nichts, jetzt: Kom::Nichts, zeile: Zeile::default(), fertig: vec![], verlauf: vec![], winkel: Winkel::Deg, fe: false, basis: 10, wort: Wort::Qword, uebertrag: false } }
    fn ganz(&self) -> bool { self.art == Art::Programmierer }
    /// Punkt vor Strich
    fn rangfolge(&self) -> bool { self.art != Art::Standard }

    // ---- Anzeige ----
    pub fn wert(&self) -> Zahl { if self.aufnahme { self.getippt() } else { self.wert.clone() } }
    fn getippt(&self) -> Zahl { if self.ganz() { let n = BigInt::parse_bytes(self.eingabe.z.as_bytes(), self.basis).unwrap_or_default(); return self.kuerzen(if self.eingabe.neg { -n } else { n }) } Zahl::lesen(&self.eingabe.text()).unwrap_or_default() }
    /// Innerer Text der Anzeige: ohne Trennung, mit Punkt und `-`
    pub fn anzeige(&self) -> String { if self.aufnahme { return if self.ganz() { let s = if self.eingabe.z.is_empty() { "0" } else { &self.eingabe.z }; if self.eingabe.neg { format!("-{s}") } else { s.to_owned() } } else { self.eingabe.text() } } if self.ganz() { self.in_basis(&self.wert, self.basis) } else { text(&self.wert, STELLEN, self.fe) } }
    pub fn in_basis(&self, z: &Zahl, basis: u32) -> String { let n = z.als_ganz(); if basis == 10 { n.to_string() } else { self.ohne_vorzeichen(&n).to_str_radix(basis).to_uppercase() } }
    /// Zeile über der Anzeige
    pub fn oben(&self) -> &[Stueck] { if self.zeile.v.is_empty() { &self.fertig } else { &self.zeile.v } }
    pub fn offene_klammern(&self) -> usize { self.klammern.len() }
    pub fn bit(&self, i: u8) -> bool { !(self.ohne_vorzeichen(&self.wert().als_ganz()) >> i as u32 & BigInt::one()).is_zero() }
    pub fn leer(&self) -> bool { !self.aufnahme && self.wert.ist_null() || self.aufnahme && self.eingabe.z.is_empty() }

    // ---- Ganze Zahlen mit fester Breite ----
    fn kuerzen(&self, n: BigInt) -> Zahl { let b = self.wort.bits(); let m = BigInt::one() << b; let r = n.mod_floor(&m); Zahl::from(if (&r >> (b - 1)).is_one() { r - m } else { r }) }
    fn ohne_vorzeichen(&self, n: &BigInt) -> BigInt { n.mod_floor(&(BigInt::one() << self.wort.bits())) }

    pub fn basis_setzen(&mut self, b: u32) { self.uebernehmen(); self.basis = b }
    pub fn wort_setzen(&mut self, w: Wort) { self.uebernehmen(); self.wort = w; self.wert = self.kuerzen(self.wert.als_ganz()); self.letzter = self.kuerzen(self.letzter.als_ganz()) }
    /// Getipptes wird zum Wert, die nächste Ziffer beginnt eine neue Zahl
    pub fn uebernehmen(&mut self) { if self.aufnahme { self.wert = self.getippt(); self.aufnahme = false } }

    fn rechne(&self, o: Op2, a: &Zahl, b: &Zahl) -> E {
        use Op2::*; if !self.ganz() { return match o { Plus => a.plus(b), Minus => a.minus(b), Mal => a.mal(b), Durch => a.durch(b), Mod => a.modulo(b), Hoch => a.hoch(b), Wurzel => a.wurzel_n(b), Log => a.log(b), _ => Err(Fehler::Eingabe) } }
        let (x, y) = (a.als_ganz(), b.als_ganz()); let (ux, uy) = (self.ohne_vorzeichen(&x), self.ohne_vorzeichen(&y)); let maske: BigInt = (BigInt::one() << self.wort.bits()) - 1;
        let weite = || uy.to_u32().filter(|n| *n < self.wort.bits()).ok_or(Fehler::Undefiniert);
        Ok(self.kuerzen(match o { Plus => x + y, Minus => x - y, Mal => x * y, Durch => { if y.is_zero() { return Err(if x.is_zero() { Fehler::Undefiniert } else { Fehler::DurchNull }) } x / y } Mod => { if y.is_zero() { return Err(Fehler::Undefiniert) } x % y } Und => ux & uy, Oder => ux | uy, Xor => ux ^ uy, Nand => maske ^ (ux & uy), Nor => maske ^ (ux | uy), Links => ux << weite()?, Rechts => x >> weite()?, RechtsLogisch => ux >> weite()?, _ => return Err(Fehler::Eingabe) }))
    }
    fn eins(&mut self, o: Op1, x: &Zahl) -> E {
        use Op1::*; let w = self.winkel;
        if self.ganz() {
            let b = self.wort.bits(); let u = self.ohne_vorzeichen(&x.als_ganz()); let hoch = |n: &BigInt| !(n >> (b - 1) & BigInt::one()).is_zero(); let tief = |n: &BigInt| n.is_odd();
            return Ok(match o { Nicht => self.kuerzen(-x.als_ganz() - 1), Vorzeichen => self.kuerzen(-x.als_ganz()), RolL => self.kuerzen((&u << 1u32) + i32::from(hoch(&u))), RolR => self.kuerzen((&u >> 1u32) + if tief(&u) { BigInt::one() << (b - 1) } else { BigInt::zero() }), RolUeL => { let c = i32::from(self.uebertrag); self.uebertrag = hoch(&u); self.kuerzen((&u << 1u32) + c) } RolUeR => { let c = if self.uebertrag { BigInt::one() << (b - 1) } else { BigInt::zero() }; self.uebertrag = tief(&u); self.kuerzen((&u >> 1u32) + c) } _ => return Err(Fehler::Eingabe) });
        }
        match o {
            Prozent => if matches!(self.op, Some(Op2::Mal | Op2::Durch)) { x.durch(&Zahl::from(100)) } else { x.mal(&self.letzter)?.durch(&Zahl::from(100)) },
            Kehrwert => x.kehrwert(), Quadrat => x.quadrat(), Kubik => x.kubik(), Wurzel => x.wurzel(), Wurzel3 => x.wurzel3(), ZehnHoch => Zahl::from(10).hoch(x), ZweiHoch => Zahl::from(2).hoch(x), EHoch => x.exp(), Lg => x.lg(), Ln => x.ln(), Fakultaet => x.fakultaet(), Betrag => Ok(x.betrag()), Boden => Ok(x.boden()), Decke => Ok(x.decke()), Dms => x.dms(), Grad => x.grad(), Vorzeichen => Ok(x.neg()),
            Trig { f, hyp: false, um: false } => match f { self::Trig::Sin => x.sin(w), self::Trig::Cos => x.cos(w), self::Trig::Tan => x.tan(w), self::Trig::Sec => kehr(x.cos(w)), self::Trig::Csc => kehr(x.sin(w)), self::Trig::Cot => { let s = x.sin(w)?; if s.ist_null() { Err(Fehler::Eingabe) } else { x.cos(w)?.durch(&s) } } },
            Trig { f, hyp: false, um: true } => match f { self::Trig::Sin => x.asin(w), self::Trig::Cos => x.acos(w), self::Trig::Tan => x.atan(w), self::Trig::Sec => kehr(Ok(x.clone()))?.acos(w), self::Trig::Csc => kehr(Ok(x.clone()))?.asin(w), self::Trig::Cot => x.acot(w) },
            Trig { f, hyp: true, um: false } => match f { self::Trig::Sin => x.sinh(), self::Trig::Cos => x.cosh(), self::Trig::Tan => x.tanh(), self::Trig::Sec => kehr(x.cosh()), self::Trig::Csc => kehr(x.sinh()), self::Trig::Cot => kehr(x.tanh()) },
            Trig { f, hyp: true, um: true } => match f { self::Trig::Sin => x.asinh(), self::Trig::Cos => x.acosh(), self::Trig::Tan => x.atanh(), self::Trig::Sec => kehr(Ok(x.clone()))?.acosh(), self::Trig::Csc => kehr(Ok(x.clone()))?.asinh(), self::Trig::Cot => kehr(Ok(x.clone()))?.atanh() },
            _ => Err(Fehler::Eingabe),
        }
    }

    // ---- Tasten ----
    fn scheitern(&mut self, f: Fehler) { self.fehler = Some(f); self.aufnahme = false }
    fn setzen(&mut self, e: E) -> bool { match e { Ok(z) => { self.wert = z; true } Err(f) => { self.scheitern(f); false } } }
    fn ablegen(&mut self) { if !self.zeile.da() { let w = self.wert.clone(); self.zeile.wert(&w) } }
    fn eintragen(&mut self, gleich: bool) {
        let mut v = std::mem::take(&mut self.zeile).v; if gleich { v.push(Stueck::Gleich) } if v.is_empty() { return } let wieder = if gleich { self.op.map(|o| (o, self.gehalten.clone())) } else { None };
        if gleich { self.fertig = v.clone() } else { v.push(Stueck::Gleich) } self.verlauf.insert(0, Eintrag { zeile: v, wert: self.wert.clone(), wieder, basis: self.basis }); self.verlauf.truncate(VERLAUF)
    }
    /// Ein neuer Wert beginnt: Was noch in der Zeile steht, ohne dass ein Rechenzeichen folgte, wird ersetzt oder abgeschlossen
    fn neuer_wert(&mut self, abschliessen: bool) {
        if !self.zeile.da() || self.fehler.is_some() { return } if self.kette { return self.zeile.weg() }
        if matches!(self.zuletzt, Kom::Eins | Kom::Vorzeichen | Kom::Zu) && self.klammern.is_empty() { if abschliessen { self.eintragen(false) } } else { self.zeile.weg() }
    }
    fn alles_leer(&mut self) { let alt = std::mem::replace(self, Self::neu(self.art)); (self.verlauf, self.winkel, self.fe, self.basis, self.wort) = (alt.verlauf, alt.winkel, alt.fe, alt.basis, alt.wort) }
    /// Letzte Rechnung ausführen; beim zweiten „=“ hintereinander noch einmal mit demselben Wert
    fn aufloesen(&mut self) {
        let Some(o) = self.op else { return }; if self.offen { self.gehalten = self.wert.clone() } else { self.wert = self.gehalten.clone(); self.zeile.op(o); let w = self.wert.clone(); self.zeile.wert(&w) }
        let r = self.rechne(o, &self.letzter, &self.wert); if self.setzen(r) { self.vorher = Some(o); self.letzter = self.wert.clone() } self.offen = false
    }
    /// Darf die Taste nach einem Fehler gleich weitermachen?
    fn beginnt(t: &Taste) -> bool { matches!(t, Taste::Ziffer(_) | Taste::Komma | Taste::Auf | Taste::Pi | Taste::Euler | Taste::Zufall | Taste::Wert(_)) }
    pub fn taste(&mut self, t: Taste) {
        if self.fehler.is_some() { self.alles_leer(); if !Self::beginnt(&t) { return } }
        let gui = matches!(t, Taste::Exp | Taste::Zurueck); if !gui { self.zuletzt = self.jetzt; self.jetzt = match t { Taste::Ziffer(_) => Kom::Ziffer, Taste::Komma => Kom::Komma, Taste::Zwei(_) => Kom::Zwei, Taste::Eins(Op1::Vorzeichen) | Taste::Vorzeichen => Kom::Vorzeichen, Taste::Eins(_) => Kom::Eins, Taste::Zu => Kom::Zu, _ => Kom::Anderes } }
        // Nach „=“ verschwindet die Zeile, sobald etwas Neues geschieht
        if !self.offen || !matches!(t, Taste::Gleich) { self.fertig.clear() }
        let tippt = matches!(t, Taste::Ziffer(_) | Taste::Komma); if self.aufnahme { if !(tippt || gui || matches!(t, Taste::C | Taste::Ce) || t == Taste::Vorzeichen && (!self.ganz() || self.basis == 10)) { self.uebernehmen() } } else if tippt { self.eingabe = Eingabe::default(); self.aufnahme = true; self.neuer_wert(true) }
        match t {
            Taste::Ziffer(n) => { if n as u32 >= if self.ganz() { self.basis } else { 10 } { return } if self.ganz() { self.ziffer_ganz(n) } else { self.eingabe.ziffer(n); } }
            Taste::Komma => if !self.ganz() { self.eingabe.komma(); }, Taste::Exp => if self.aufnahme && !self.ganz() && self.eingabe.exp.is_none() { if self.eingabe.z.is_empty() { self.eingabe.z.push('0') } self.eingabe.exp = Some((false, String::new())) }, Taste::Zurueck => if self.aufnahme { self.eingabe.zurueck() },
            Taste::Vorzeichen if self.aufnahme => { if let Some((n, _)) = &mut self.eingabe.exp { *n = !*n } else if !self.eingabe.null() { self.eingabe.neg = !self.eingabe.neg } }
            Taste::Zwei(o) => self.zwei(o), Taste::Vorzeichen => self.funktion(Op1::Vorzeichen), Taste::Eins(o) => self.funktion(o),
            Taste::C => { if !self.kette { self.neuer_wert(false) } self.alles_leer() } Taste::Ce => { self.eingabe = Eingabe::default(); self.aufnahme = true; self.wert = Zahl::null(); if self.zeile.da() { if self.kette { self.zeile.weg() } else { self.zeile = Zeile::default() } } }
            Taste::Gleich => self.gleich(), Taste::Auf => self.klammer_auf(), Taste::Zu => self.klammer_zu(),
            Taste::Pi | Taste::Euler | Taste::Zufall | Taste::Wert(_) => { self.neuer_wert(true); self.wert = match t { Taste::Pi => Zahl::pi(), Taste::Euler => Zahl::e(), Taste::Zufall => Zahl::zufall(), Taste::Wert(z) => z, _ => unreachable!() }; if self.ganz() { self.wert = self.kuerzen(self.wert.als_ganz()) } }
            Taste::Bit(i) => { if self.zuletzt == Kom::Zwei { self.wert = self.letzter.clone() } self.neuer_wert(true); if (i as u32) < self.wort.bits() { let n = self.ohne_vorzeichen(&self.wert.als_ganz()) ^ (BigInt::one() << i as u32); self.wert = self.kuerzen(n) } }
        }
    }
    fn ziffer_ganz(&mut self, n: u8) {
        let e = &mut self.eingabe; let c = char::from_digit(n as u32, 16).unwrap().to_ascii_uppercase(); let mut z = if e.z == "0" { String::new() } else { e.z.clone() }; z.push(c);
        let w = BigInt::parse_bytes(z.as_bytes(), self.basis).unwrap(); let b = self.wort.bits(); let grenze = if self.basis == 10 { (BigInt::one() << (b - 1)) - i32::from(!e.neg) } else { (BigInt::one() << b) - 1 }; if w <= grenze { e.z = z }
    }
    fn zwei(&mut self, o: Op2) {
        if self.zuletzt == Kom::Zwei {
            let mut klammern = false; if self.rangfolge() && let (Some(v), Some(alt)) = (self.vorher, self.op) && alt.rang() <= v.rang() && o.rang() > v.rang() { klammern = true; self.vorher = None } self.op = Some(o); return self.zeile.op_tauschen(o, klammern)
        }
        self.ablegen();
        if self.kette { loop {
            let alt = self.op.unwrap_or(Op2::Plus);
            if self.rangfolge() && o.rang() > alt.rang() { if self.rang.len() < TIEFE { self.rang.push(Some((alt, self.letzter.clone()))); self.zeile.merken() } break }
            let r = self.rechne(alt, &self.letzter, &self.wert); if !self.setzen(r) { return } self.vorher = Some(alt);
            // Standard: Zwischenergebnis abschliessen und damit weiterrechnen
            if !self.rangfolge() { self.gehalten = Zahl::null(); let op = self.op.take(); self.eintragen(true); self.op = op; self.fertig.clear(); let w = self.wert.clone(); self.zeile.wert(&w) }
            match self.rang.last() { Some(Some(_)) => { let (p, w) = self.rang.pop().flatten().unwrap(); if alt.rang() <= p.rang() { self.zeile.einklammern() } self.zeile.holen(); self.op = Some(p); self.letzter = w } _ => break }
        } }
        self.letzter = self.wert.clone(); self.op = Some(o); self.zeile.op(o); self.offen = true; self.kette = true
    }
    fn funktion(&mut self, o: Op1) {
        if self.zuletzt == Kom::Zwei { self.wert = self.letzter.clone() } if o != Op1::Prozent { self.ablegen(); self.zeile.eins(o, self.winkel) }
        let x = self.wert.clone(); let r = self.eins(o, &x); if !self.setzen(r) { return } if o == Op1::Prozent { self.neuer_wert(true); let w = self.wert.clone(); self.zeile.wert(&w) }
    }
    fn gleich(&mut self) {
        while !self.klammern.is_empty() { self.klammer_zu(); if self.fehler.is_some() { return } self.zuletzt = Kom::Zu }
        if !self.offen { self.letzter = self.wert.clone() } if self.zuletzt == Kom::Zwei { self.wert = self.letzter.clone() } self.ablegen(); self.aufloesen();
        while self.fehler.is_none() && self.rangfolge() && let Some(p) = self.rang.pop() { let Some((o, w)) = p else { continue }; if self.vorher.is_some_and(|v| v.rang() <= o.rang()) { self.zeile.einklammern() } self.zeile.holen(); self.op = Some(o); self.letzter = w; self.offen = true; self.aufloesen() }
        if self.fehler.is_none() { self.eintragen(true) } self.kette = false; self.vorher = None
    }
    fn klammer_auf(&mut self) {
        if self.klammern.len() >= TIEFE || self.rang.len() >= TIEFE { return } let mut frisch = self.zuletzt == Kom::Zwei;
        // Fehlendes Malzeichen: 5(3 ist 5 × (3
        if matches!(self.zuletzt, Kom::Ziffer | Kom::Komma | Kom::Eins | Kom::Zu) || self.zuletzt == Kom::Anderes && self.kette && !self.wert.ist_null() { self.zwei(Op2::Mal); if self.fehler.is_some() { return } frisch = true }
        self.neuer_wert(true); self.zeile.auf(); self.klammern.push((self.letzter.clone(), if self.kette { self.op } else { None })); self.rang.push(None); self.letzter = Zahl::null(); if frisch { self.wert = Zahl::null() } self.jetzt = Kom::Nichts; self.op = None; self.kette = false
    }
    fn klammer_zu(&mut self) {
        if self.klammern.is_empty() { return } if self.zuletzt == Kom::Zwei { self.wert = self.letzter.clone() } self.ablegen();
        if let Some(o) = self.op { let r = self.rechne(o, &self.letzter, &self.wert); if !self.setzen(r) { return } } self.vorher = self.op;
        while let Some(Some((o, w))) = self.rang.pop() { if self.vorher.is_some_and(|v| v.rang() <= o.rang()) { self.zeile.einklammern() } self.zeile.holen(); let r = self.rechne(o, &w, &self.wert); if !self.setzen(r) { return } self.vorher = Some(o) }
        self.zeile.zu(); let (l, o) = self.klammern.pop().unwrap(); self.letzter = l; self.op = o; self.kette = o.is_some()
    }

    /// Eintrag aus dem Verlauf wieder in die Anzeige holen
    pub fn holen(&mut self, e: &Eintrag) { self.alles_leer(); self.fertig = e.zeile.clone(); self.wert = if self.ganz() { self.kuerzen(e.wert.als_ganz()) } else { e.wert.clone() }; self.letzter = self.wert.clone(); if let Some((o, w)) = &e.wieder { self.op = Some(*o); self.gehalten = w.clone(); self.offen = false } }
}
fn kehr(e: E) -> E { let x = e?; if x.ist_null() { Err(Fehler::Eingabe) } else { x.kehrwert() } }

/// Zeile als Text; `z` schreibt eine Zahl
pub fn zeilentext(v: &[Stueck], z: &dyn Fn(&Zahl) -> String) -> String {
    let mut s = String::new(); let mut i = 0;
    while i < v.len() { match &v[i] {
        Stueck::Wert(w) => s += &z(w), Stueck::Op(o) => { s.push(' '); s += o.zeichen(); s.push(' ') } Stueck::Auf => s.push('('), Stueck::Zu => s.push(')'), Stueck::Gleich => s += " =", Stueck::Nach => {}
        Stueck::Vor(o, w) => { let mut t = 0; let e = (i..v.len()).find(|j| { match v[*j] { Stueck::Vor(..) => t += 1, Stueck::Nach => t -= 1, _ => {} } t == 0 }).unwrap_or(v.len()); s += &funktionstext(*o, *w, &v[i + 1..e], z); i = e }
    } i += 1 } s
}
fn umklammert(v: &[Stueck]) -> bool { let mut t = 0; v.first() == Some(&Stueck::Auf) && v.iter().position(|s| { match s { Stueck::Auf => t += 1, Stueck::Zu => t -= 1, _ => {} } t == 0 }) == Some(v.len() - 1) }
fn funktionstext(o: Op1, w: Winkel, v: &[Stueck], z: &dyn Fn(&Zahl) -> String) -> String {
    use Op1::*; let einfach = matches!(v, [Stueck::Wert(x)] if !x.negativ()); let schon = umklammert(v); let innen = zeilentext(if schon { &v[1..v.len() - 1] } else { v }, z); let k = format!("({innen})"); let nach = |t: &str| if einfach { format!("{innen}{t}") } else { format!("{k}{t}") };
    match o {
        Quadrat => nach("²"), Kubik => nach("³"), Fakultaet => nach("!"), Kehrwert => format!("1/{k}"), Wurzel => format!("√{k}"), Wurzel3 => format!("³√{k}"), ZehnHoch => format!("10^{k}"), ZweiHoch => format!("2^{k}"), EHoch => format!("e^{k}"), Lg => format!("log{k}"), Ln => format!("ln{k}"), Betrag => format!("|{innen}|"), Boden => format!("⌊{innen}⌋"), Decke => format!("⌈{innen}⌉"), Dms => format!("dms{k}"), Grad => format!("deg{k}"), Vorzeichen => format!("−{k}"), Prozent => innen,
        Nicht => format!("NOT{k}"), RolL | RolUeL => format!("RoL{k}"), RolR | RolUeR => format!("RoR{k}"),
        Trig { f, hyp, um } => { let n = trigname(f, hyp, um); if hyp || um { return format!("{n}{k}") } let g = match w { Winkel::Deg => "°", Winkel::Rad => return format!("{n}{k}"), Winkel::Grad => " gon" }; if einfach { format!("{n}({innen}{g})") } else { format!("{n}({k}{g})") } }
    }
}
pub fn trigname(f: Trig, hyp: bool, um: bool) -> String { format!("{}{}{}", match f { Trig::Sin => "sin", Trig::Cos => "cos", Trig::Tan => "tan", Trig::Sec => "sec", Trig::Csc => "csc", Trig::Cot => "cot" }, if hyp { "h" } else { "" }, if um { "⁻¹" } else { "" }) }

/// Eingefügten Text (schon mit Punkt, ohne Trennung) in Tasten zerlegen. `None`, wenn etwas darin keine Rechnung ist.
pub fn tasten(s: &str, art: Art, basis: u32) -> Option<Vec<Taste>> {
    if s.is_empty() || s.len() > 2000 { return None } let c: Vec<char> = s.chars().collect(); let mut v: Vec<Taste> = vec![]; let mut i = 0; let mut minus = false;
    while i < c.len() {
        let zahl = matches!(v.last(), Some(Taste::Ziffer(_) | Taste::Komma | Taste::Zu | Taste::Pi | Taste::Eins(_) | Taste::Vorzeichen));
        match c[i] {
            z if z.is_digit(if art == Art::Programmierer { basis } else { 10 }) => { v.push(Taste::Ziffer(z.to_digit(16)? as u8)); while let Some(z) = c.get(i + 1).and_then(|z| z.to_digit(if art == Art::Programmierer { basis } else { 10 })) { v.push(Taste::Ziffer(z as u8)); i += 1 }
                if art != Art::Programmierer { if c.get(i + 1) == Some(&'.') { v.push(Taste::Komma); i += 1; while let Some(z) = c.get(i + 1).and_then(|z| z.to_digit(10)) { v.push(Taste::Ziffer(z as u8)); i += 1 } }
                    if matches!(c.get(i + 1), Some('e' | 'E')) { let m = matches!(c.get(i + 2), Some('-' | '−')); let ab = i + 2 + usize::from(m || c.get(i + 2) == Some(&'+')); if c.get(ab).is_some_and(char::is_ascii_digit) { v.push(Taste::Exp); if m { v.push(Taste::Vorzeichen) } i = ab - 1; while let Some(z) = c.get(i + 1).and_then(|z| z.to_digit(10)) { v.push(Taste::Ziffer(z as u8)); i += 1 } if minus { return None } } } }
                if minus { v.push(Taste::Vorzeichen); minus = false } }
            '.' if art != Art::Programmierer => { v.push(Taste::Komma); while let Some(z) = c.get(i + 1).and_then(|z| z.to_digit(10)) { v.push(Taste::Ziffer(z as u8)); i += 1 } if minus { v.push(Taste::Vorzeichen); minus = false } }
            '+' if zahl => v.push(Taste::Zwei(Op2::Plus)), '+' => {} '-' | '−' | '–' if zahl => v.push(Taste::Zwei(Op2::Minus)), '-' | '−' | '–' => minus = !minus,
            '*' | '×' | '·' | '⋅' if zahl => v.push(Taste::Zwei(Op2::Mal)), '/' | '÷' | ':' if zahl => v.push(Taste::Zwei(Op2::Durch)), '%' if zahl => v.push(if art == Art::Standard { Taste::Eins(Op1::Prozent) } else { Taste::Zwei(Op2::Mod) }), '^' if zahl && art == Art::Wissenschaftlich => v.push(Taste::Zwei(Op2::Hoch)), '!' if zahl && art == Art::Wissenschaftlich => v.push(Taste::Eins(Op1::Fakultaet)), 'π' if art == Art::Wissenschaftlich => v.push(Taste::Pi),
            '(' if art != Art::Standard && !minus => v.push(Taste::Auf), ')' if art != Art::Standard && zahl => v.push(Taste::Zu), '=' if i + 1 == c.len() && zahl => v.push(Taste::Gleich), _ => return None,
        } i += 1
    } (!minus && v.iter().any(|t| matches!(t, Taste::Ziffer(_) | Taste::Pi))).then_some(v)
}

#[cfg(test)]
mod tests { use super::*; use Op1 as F; use Op2::*;
    /// Tastenfolge als Text: `s`: √, `q`: x², `r`: 1/x, `n`: ±, `<`: ⌫, `C`, `E`: CE, `%`, `^`, `m`: mod, `!`, `X`: exp, `S`: sin, `L`: ln, `p`: π, `a`: |x|
    fn tippen(w: &mut Werk, s: &str) { for c in s.chars() { let t = match c { ' ' => continue, '0'..='9' => Taste::Ziffer(c as u8 - b'0'), '.' => Taste::Komma, '+' => Taste::Zwei(Plus), '-' => Taste::Zwei(Minus), '*' => Taste::Zwei(Mal), '/' => Taste::Zwei(Durch), '^' => Taste::Zwei(Hoch), 'm' => Taste::Zwei(Mod), 'y' => Taste::Zwei(Wurzel), 'l' => Taste::Zwei(Log), '=' => Taste::Gleich, '(' => Taste::Auf, ')' => Taste::Zu, 's' => Taste::Eins(F::Wurzel), 'q' => Taste::Eins(F::Quadrat), 'r' => Taste::Eins(F::Kehrwert), 'n' => Taste::Vorzeichen, '<' => Taste::Zurueck, 'C' => Taste::C, 'E' => Taste::Ce, '%' => Taste::Eins(F::Prozent), '!' => Taste::Eins(F::Fakultaet), 'X' => Taste::Exp, 'S' => Taste::Eins(F::Trig { f: Trig::Sin, hyp: false, um: false }), 'L' => Taste::Eins(F::Ln), 'p' => Taste::Pi, 'a' => Taste::Eins(F::Betrag), '&' => Taste::Zwei(Und), '|' => Taste::Zwei(Oder), 'x' => Taste::Zwei(Xor), '~' => Taste::Eins(F::Nicht), '{' => Taste::Zwei(Links), '}' => Taste::Zwei(Rechts), _ => panic!("{c}") }; w.taste(t) } }
    fn z(w: &Werk) -> String { zeilentext(w.oben(), &|x| if w.art == Art::Programmierer { w.in_basis(x, w.basis) } else { text(x, 32, false) }) }
    fn a(w: &Werk) -> String { w.fehler.map_or_else(|| w.anzeige(), |f| format!("{f:?}")) }
    fn p(art: Art, s: &str) -> (String, String) { let mut w = Werk::neu(art); tippen(&mut w, s); (z(&w), a(&w)) }
    #[test] fn standard_der_reihe_nach() {
        for (s, oben, wert) in [
            ("1234.5*3=", "1234.5 × 3 =", "3703.5"), ("0.1+0.2=", "0.1 + 0.2 =", "0.3"), ("1+2*3=", "3 × 3 =", "9"), ("1+2*", "3 ×", "3"), ("5+=", "5 + 5 =", "10"), ("5+==", "10 + 5 =", "15"), ("2*3===", "18 × 3 =", "54"), ("3+4=5=", "5 + 4 =", "9"), ("10-3=*2=", "7 × 2 =", "14"), ("5+*3=", "5 × 3 =", "15"),
            ("200+10%", "200 + 20", "20"), ("200+10%=", "200 + 20 =", "220"), ("200*10%=", "200 × 0.1 =", "20"), ("200/10%=", "200 ÷ 0.1 =", "2000"), ("5%", "0", "0"), ("100-15%=", "100 − 15 =", "85"),
            ("9s", "√(9)", "3"), ("9s=", "√(9) =", "3"), ("16+9s=", "16 + √(9) =", "19"), ("16+9s4=", "16 + 4 =", "20"), ("9ss", "√(√(9))", "1.7320508075688772935274463415059"), ("5q", "5²", "25"), ("5nq", "(−5)²", "25"), ("4r", "1/(4)", "0.25"), ("5+r", "5 + 1/(5)", "0.2"), ("7n", "", "-7"), ("3+4=n", "−(7)", "-7"), ("0n", "", "0"), ("5+3n=", "5 + −3 =", "2"),
            ("1/0=", "1 ÷ 0", "DurchNull"), ("0/0=", "0 ÷ 0", "Undefiniert"), ("1/0+", "1 ÷ 0", "DurchNull"), ("1/0=5", "", "5"), ("1/0==", "", "0"), ("1/0=C", "", "0"), ("9ns", "√(−9)", "Eingabe"), ("0r", "1/(0)", "DurchNull"),
            ("12+34E5=", "12 + 5 =", "17"), ("12+34E", "12 +", "0"), ("12+34C", "", "0"), ("123<<", "", "1"), ("1<", "", "0"), ("1<<", "", "0"), ("1.5<<", "", "1"), ("3+4=<", "", "7"), ("007", "", "7"), ("0.0050", "", "0.0050"), ("1..5", "", "1.5"), (".5+.5=", "0.5 + 0.5 =", "1"), ("1/3*3=", "0.33333333333333333333333333333333 × 3 =", "1"), ("5=", "5 =", "5"), ("3+4==", "7 + 4 =", "11"), ("50+50=%", "100", "100"), ("2+3-", "5 −", "5"),
        ] { let (o, w) = p(Art::Standard, s); assert_eq!((o.trim_end().replace("-", "−"), w.as_str()), (oben.to_owned(), wert), "{s}") }
        // Höchstens 32 Ziffern
        let mut w = Werk::neu(Art::Standard); tippen(&mut w, &"9".repeat(40)); assert_eq!(a(&w).len(), 32); tippen(&mut w, "+1="); assert_eq!(a(&w), "1e+32");
    }
    #[test] fn wissenschaftlich_nach_rang() {
        for (s, oben, wert) in [
            ("1+2*3=", "1 + 2 × 3 =", "7"), ("2*3+4*5=", "2 × 3 + 4 × 5 =", "26"), ("2+3*4^2=", "2 + 3 × 4 ^ 2 =", "50"), ("2^16=", "2 ^ 16 =", "65536"), ("2^3^2=", "2 ^ 3 ^ 2 =", "64"), ("(1+2)*3=", "(1 + 2) × 3 =", "9"), ("2*(3+4", "2 × (3 +", "4"), ("2*(3+4=", "2 × (3 + 4) =", "14"), ("2*(3+(4*5", "2 × (3 + (4 ×", "5"), ("2*(3+(4*5=", "2 × (3 + (4 × 5)) =", "46"), ("5(3)=", "5 × (3) =", "15"), ("(2)(3)=", "(2) × (3) =", "6"),
            ("1+2*3-4=", "1 + 2 × 3 − 4 =", "3"), ("10-2-3=", "10 − 2 − 3 =", "5"), ("100/5/2=", "100 ÷ 5 ÷ 2 =", "10"), ("1+2+^2=", "(1 + 2) ^ 2 =", "9"), ("30S", "sin(30°)", "0.5"), ("(10+20)S", "sin((10 + 20)°)", "0.5"), ("5!", "5!", "120"), ("(2+3)q", "(2 + 3)²", "25"), ("3na", "|−3|", "3"), ("7m3=", "7 mod 3 =", "1"), ("7nm3=", "−7 mod 3 =", "2"), ("27y3=", "27 yroot 3 =", "3"),
            ("5X3=", "5000 =", "5000"), ("5X3n=", "0.005 =", "0.005"), ("5X", "", "5e+0"), ("5X12", "", "5e+12"), ("5X12<<<", "", "5"), ("1+2*3==", "7 + 6 =", "13"), (")", "", "0"), ("2)+3=", "2 + 3 =", "5"), ("1L", "ln(1)", "0"), ("p*2=", "3.1415926535897932384626433832795 × 2 =", "6.283185307179586476925286766559"), ("2p", "", "3.1415926535897932384626433832795"), ("1+(", "1 + (", "0"), ("1+()", "1 + (0)", "0"), ("1+(2)=", "1 + (2) =", "3"), ("(1/0)", "(1 ÷ 0", "DurchNull"), ("2+3*4+", "2 + 3 × 4 +", "14"), ("9s4", "", "4"),
        ] { let (o, w) = p(Art::Wissenschaftlich, s); assert_eq!((o.trim_end().replace("-", "−"), w.as_str()), (oben.to_owned(), wert), "{s}") }
    }
    #[test] fn programmierer() {
        let mut w = Werk::neu(Art::Programmierer); tippen(&mut w, "2026"); let g = |w: &Werk, b| w.in_basis(&w.wert(), b); assert_eq!([g(&w, 16), g(&w, 10), g(&w, 8), g(&w, 2)], ["7EA", "2026", "3752", "11111101010"]);
        for (s, wert) in [("7/2=", "3"), ("7n/2=", "-3"), ("7nm3=", "-1"), ("12&10=", "8"), ("12|3=", "15"), ("12x10=", "6"), ("0~", "-1"), ("1{4=", "16"), ("256}4=", "16"), ("16n}2=", "-4"), ("1{64=", "Undefiniert"), ("1|2&3=", "3"), ("5/0=", "DurchNull"), ("9223372036854775807+1=", "-9223372036854775808"), ("99999999999999999999", "999999999999999999"), ("2+3*4=", "14"), ("(2+3)*4=", "20"), ("3.5", "35")] { assert_eq!(p(Art::Programmierer, s).1, wert, "{s}") }
        w.basis_setzen(16); w.taste(Taste::C); for z in [15, 15] { w.taste(Taste::Ziffer(z)) } assert_eq!(w.anzeige(), "FF"); w.wort_setzen(Wort::Byte); assert_eq!(g(&w, 10), "-1"); assert_eq!(g(&w, 2), "11111111"); w.taste(Taste::Bit(0)); assert_eq!(w.anzeige(), "FE"); assert!(!w.bit(0) && w.bit(7) && !w.bit(8)); w.taste(Taste::Bit(40)); assert_eq!(w.anzeige(), "FE");
        w.taste(Taste::Eins(F::RolL)); assert_eq!(w.anzeige(), "FD"); w.taste(Taste::Eins(F::RolR)); assert_eq!(w.anzeige(), "FE"); w.taste(Taste::Eins(F::RolUeL)); assert_eq!(w.anzeige(), "FC"); w.taste(Taste::Eins(F::RolUeL)); assert_eq!(w.anzeige(), "F9"); w.taste(Taste::Zwei(Nand)); w.taste(Taste::Ziffer(15)); w.taste(Taste::Gleich); assert_eq!(w.anzeige(), "F6"); w.taste(Taste::Zwei(RechtsLogisch)); w.taste(Taste::Ziffer(1)); w.taste(Taste::Gleich); assert_eq!(w.anzeige(), "7B");
        w.basis_setzen(2); w.taste(Taste::C); for _ in 0..12 { w.taste(Taste::Ziffer(1)) } assert_eq!(w.anzeige(), "11111111"); w.taste(Taste::Ziffer(5)); assert_eq!(w.anzeige(), "11111111");
    }
    #[test] fn verlauf() {
        let mut w = Werk::neu(Art::Standard); tippen(&mut w, "1+2*3="); assert_eq!(w.verlauf.len(), 2); assert_eq!(zeilentext(&w.verlauf[1].zeile, &|x| text(x, 32, false)), "1 + 2 ="); assert_eq!(text(&w.verlauf[1].wert, 32, false), "3"); let e = w.verlauf[0].clone(); tippen(&mut w, "C48/6="); assert_eq!(w.verlauf.len(), 3); w.holen(&e); assert_eq!((z(&w), a(&w)), ("3 × 3 =".into(), "9".into())); tippen(&mut w, "="); assert_eq!(a(&w), "27"); w.holen(&e); tippen(&mut w, "+1="); assert_eq!(a(&w), "10"); w.holen(&e); tippen(&mut w, "5"); assert_eq!((z(&w), a(&w)), (String::new(), "5".into()));
        let mut w = Werk::neu(Art::Wissenschaftlich); tippen(&mut w, "9s4+1="); assert_eq!(w.verlauf.len(), 2); assert_eq!(zeilentext(&w.verlauf[1].zeile, &|x| text(x, 32, false)), "√(9) =");
    }
    #[test] fn speicher_und_bits() { let mut w = Werk::neu(Art::Wissenschaftlich); tippen(&mut w, "5+"); w.taste(Taste::Wert(Zahl::from(7))); assert_eq!(a(&w), "7"); tippen(&mut w, "="); assert_eq!(a(&w), "12"); w.fe = true; assert_eq!(a(&w), "1.2e+1"); }
    #[test] fn einfuegen() {
        for (art, s, wert) in [(Art::Standard, "1234.5*3=", "3703.5"), (Art::Standard, "-5+3=", "-2"), (Art::Standard, "2*-3=", "-6"), (Art::Standard, "1.5e3", "1.5e+3"), (Art::Standard, "1.5e-3+1=", "1.0015"), (Art::Wissenschaftlich, "(3+4)×5=", "35"), (Art::Wissenschaftlich, "2^10=", "1024"), (Art::Standard, "7:2=", "3.5"), (Art::Programmierer, "12", "12"), (Art::Standard, ".5", "0.5")] { let mut w = Werk::neu(art); for t in tasten(s, art, 10).unwrap_or_else(|| panic!("{s}")) { w.taste(t) } assert_eq!(a(&w), wert, "{s}") }
        for s in ["", "abc", "1+a", "(1+2)", "=", "+", "1+-", "rm-rf"] { assert!(tasten(s, Art::Standard, 10).is_none(), "{s}") } assert!(tasten("7EA", Art::Programmierer, 16).is_some()); assert!(tasten("7EA", Art::Programmierer, 10).is_none());
    }
    /// Zufällige Tastenfolgen bringen nichts zum Absturz und das Ergebnis der Rangfolge stimmt mit einer unabhängigen Rechnung überein
    #[test] fn zufall() {
        let mut s = 42u64; let mut n = |m: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s % m }; let alle: Vec<char> = "0123456789.+-*/^m=()sqrn<CE%!XSLpal&|x~{}".chars().collect();
        for _ in 0..3000 { let f: String = (0..25).map(|_| alle[n(alle.len() as u64) as usize]).filter(|c| *c != '!' && *c != '^' && *c != 'X').collect(); for art in [Art::Standard, Art::Wissenschaftlich, Art::Programmierer] { p(art, &f); } }
        for _ in 0..500 { let mut f = String::new(); let mut werte = vec![]; let mut ops = vec![]; for i in 0..6 { let v = 1 + n(99) as i64; if i > 0 { let o = ['+', '-', '*'][n(3) as usize]; ops.push(o); f.push(o) } f += &v.to_string(); werte.push(v) } let (mut summe, mut glied, mut vz) = (0i64, werte[0], 1); for (o, v) in ops.iter().zip(&werte[1..]) { if *o == '*' { glied *= v } else { summe += vz * glied; glied = *v; vz = if *o == '+' { 1 } else { -1 } } } summe += vz * glied; f.push('='); assert_eq!(p(Art::Wissenschaftlich, &f).1, summe.to_string(), "{f}") }
    } }
