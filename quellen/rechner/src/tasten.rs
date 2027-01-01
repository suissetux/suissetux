// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tastenkürzel wie im Rechner von Windows. Ziffern, Rechenzeichen und Komma gehen auf jeder Belegung und auf dem Ziffernblock.
use crate::{app::{App, Karte, Message as M, Sp, WTaste, naechster_winkel}, konfig::Seite, rechenwerk::{Op1, Op2, Taste as T, Trig, Wort}, zahl::Winkel};
use iced::keyboard::{Event, Key, Modifiers, key::Named};

fn trig(f: Trig, hyp: bool, um: bool) -> M { M::Taste(T::Eins(Op1::Trig { f, hyp, um })) }
fn eins(o: Op1) -> M { M::Taste(T::Eins(o)) }
fn zwei(o: Op2) -> M { M::Taste(T::Zwei(o)) }
/// Getipptes Zeichen: auch was aus einer toten Taste entsteht (^ und Leertaste, ^ und 2 wird ²)
fn zeichen(e: &Event) -> Option<char> {
    let Event::KeyPressed { modified_key, text, .. } = e else { return None }; let aus = text.as_ref().and_then(|t| { let mut c = t.chars(); c.next().filter(|x| c.next().is_none() && !x.is_control() && !x.is_whitespace()) }); aus.or(match modified_key { Key::Character(c) => c.chars().next(), _ => None })
}
pub fn zuordnen(a: &App, e: &Event) -> M {
    let Event::KeyPressed { key, modified_key, modifiers: m, .. } = e else { return M::Nichts };
    // Der Ziffernblock heisst ohne NumLock „Entf“ und „Ende“; mit NumLock steht das Zeichen in `modified_key`
    let named = match (key, modified_key) { (Key::Named(_), Key::Character(_)) => None, (Key::Named(n), _) => Some(*n), _ => None }; let buchstabe = if let Key::Character(c) = key { c.chars().next().map(|c| c.to_ascii_lowercase()) } else { None }; let (strg, alt, umsch) = (m.control(), m.alt(), m.shift()); let s = a.k.seite;
    // Seiten und Fenster
    if alt && !strg { return match (named, buchstabe.or(zeichen(e))) { (_, Some('1')) => M::Seite(Seite::Standard), (_, Some('2')) => M::Seite(Seite::Wissenschaftlich), (_, Some('3')) => M::Seite(Seite::Grafik), (_, Some('4')) => M::Seite(Seite::Programmierer), (_, Some('5')) => M::Seite(Seite::Datum), (Some(Named::ArrowUp), _) => M::Obenauf(true), (Some(Named::ArrowDown), _) => M::Obenauf(false), _ => M::Nichts } }
    if m.logo() { return M::Nichts }
    if let Some(k) = &a.karte {
        let quer = matches!(k.art, Karte::Kalender(_)); return match named { Some(Named::Escape) => M::KarteZu, Some(Named::Tab) => M::Fokus(!umsch), Some(Named::ArrowDown) => M::KarteWeiter(if quer { 7 } else { 1 }), Some(Named::ArrowUp) => M::KarteWeiter(if quer { -7 } else { -1 }), Some(Named::ArrowLeft) if quer => M::KarteWeiter(-1), Some(Named::ArrowRight) if quer => M::KarteWeiter(1), Some(Named::PageDown) => if quer { M::Monat(if umsch { 12 } else { 1 }) } else { M::KarteWeiter(6) }, Some(Named::PageUp) => if quer { M::Monat(if umsch { -12 } else { -1 }) } else { M::KarteWeiter(-6) }, Some(Named::Enter) => M::KarteNimm, _ => M::Nichts };
    }
    match named { Some(Named::Tab) => return M::Fokus(!umsch), Some(Named::Escape) if a.menue.an => return M::Menue(false), Some(Named::Escape) if a.blatt.an => return M::Blatt(false), _ => {} } if a.menue.an { return M::Nichts }
    // Ablage; auf Seiten mit Textfeldern greift das Feld zuerst zu
    if strg && !umsch && buchstabe == Some('c') || strg && named == Some(Named::Insert) { return M::Kopieren } if strg && !umsch && buchstabe == Some('v') || umsch && named == Some(Named::Insert) { return M::Einfuegen }
    match s {
        Seite::Konverter(_) => konverter(e, named, strg), Seite::Grafik => grafik(a, e, named, strg), Seite::Datum => M::Nichts,
        Seite::Standard | Seite::Wissenschaftlich | Seite::Programmierer => { if a.blatt.an && named.is_some() { return M::Nichts } rechner(a, e, named, buchstabe, *m) }
    }
}
fn konverter(e: &Event, named: Option<Named>, strg: bool) -> M {
    match named { Some(Named::Backspace) => return M::Wandler(WTaste::Rueck), Some(Named::Delete | Named::Escape) => return M::Wandler(WTaste::Ce), Some(Named::F9) => return M::Wandler(WTaste::Vorzeichen), Some(Named::F5) => return M::KurseHolen, _ => {} }
    if strg { return M::Nichts } match zeichen(e) { Some(c @ '0'..='9') => M::Wandler(WTaste::Ziffer(c as u8 - b'0')), Some('.' | ',') => M::Wandler(WTaste::Komma), Some('-') => M::Wandler(WTaste::Vorzeichen), _ => M::Nichts }
}
fn grafik(a: &App, e: &Event, named: Option<Named>, strg: bool) -> M {
    if let Some(n) = named { return match n { Named::Home if strg => M::Zoom(0.0), Named::ArrowLeft => M::Schwenk(40.0, 0.0), Named::ArrowRight => M::Schwenk(-40.0, 0.0), Named::ArrowUp => M::Schwenk(0.0, 40.0), Named::ArrowDown => M::Schwenk(0.0, -40.0), _ => M::Nichts } }
    match zeichen(e) { Some('+') => M::Zoom(0.8), Some('-') => M::Zoom(1.25), Some('0') if strg => M::Zoom(0.0),
        // Im schmalen Fenster ist nur das Bild zu sehen: Wer losschreibt, landet in der Liste
        Some(c) if !strg && !a.graf.liste && !a.grafik_breit() => M::GrafTippen(c), _ => M::Nichts }
}
fn rechner(a: &App, e: &Event, named: Option<Named>, buchstabe: Option<char>, m: Modifiers) -> M {
    let (strg, umsch) = (m.control(), m.shift()); let (wiss, prog) = (a.k.seite == Seite::Wissenschaftlich, a.k.seite == Seite::Programmierer);
    match named { Some(Named::Enter) => return M::Taste(T::Gleich), Some(Named::Escape) if a.obenauf => return M::Obenauf(false), Some(Named::Escape) => return M::Taste(T::C), Some(Named::Delete) => return M::Taste(T::Ce), Some(Named::Backspace) => return M::Taste(T::Zurueck), Some(Named::F9) => return M::Taste(T::Vorzeichen), _ => {} }
    if wiss { match named { Some(Named::F3) => return M::Winkel(Winkel::Deg), Some(Named::F4) => return M::Winkel(Winkel::Rad), Some(Named::F5) => return M::Winkel(Winkel::Grad), _ => {} } }
    if prog { match named { Some(Named::F5) => return M::Basis(16), Some(Named::F6) => return M::Basis(10), Some(Named::F7) => return M::Basis(8), Some(Named::F8) => return M::Basis(2), Some(Named::F2) => return M::Wort(Wort::Qword), Some(Named::F3) => return M::Wort(Wort::Dword), Some(Named::F4) => return M::Wort(Wort::Word), Some(Named::F12) => return M::Wort(Wort::Byte), _ => {} } }
    if strg {
        return match buchstabe { Some('m') => M::Speicher(Sp::Ms), Some('r') => M::Speicher(Sp::Mr), Some('p') => M::Speicher(Sp::Plus), Some('q') => M::Speicher(Sp::Minus), Some('l') => M::Speicher(Sp::Mc), Some('h') => M::Reiter(false), Some('d') if umsch => M::VerlaufWeg,
            Some('y') if wiss => zwei(Op2::Wurzel), Some('g') if wiss => eins(Op1::ZehnHoch), Some('n') if wiss => eins(Op1::EHoch), Some('d') if wiss => eins(Op1::Grad), Some('s') if wiss => trig(Trig::Sin, true, umsch), Some('o') if wiss => trig(Trig::Cos, true, umsch), Some('t') if wiss => trig(Trig::Tan, true, umsch), Some('u') if wiss => trig(Trig::Sec, true, umsch), Some('i') if wiss => trig(Trig::Csc, true, umsch), Some('j') if wiss => trig(Trig::Cot, true, umsch), _ => M::Nichts };
    }
    let Some(c) = zeichen(e) else { return M::Nichts };
    match c {
        '0'..='9' => return M::Taste(T::Ziffer(c as u8 - b'0')), '+' => return zwei(Op2::Plus), '-' | '−' => return zwei(Op2::Minus), '*' | '×' => return zwei(Op2::Mal), '/' | '÷' | ':' => return zwei(Op2::Durch), '=' => return M::Taste(T::Gleich), '.' if prog => return zwei(Op2::Nand), ',' if prog => return M::Nichts, '.' | ',' => return M::Taste(T::Komma), '%' => return if wiss || prog { zwei(Op2::Mod) } else { eins(Op1::Prozent) }, _ => {}
    }
    if prog { return match c.to_ascii_lowercase() { c @ 'a'..='f' => M::Taste(T::Ziffer(c as u8 - b'a' + 10)), '(' => M::Taste(T::Auf), ')' => M::Taste(T::Zu), '&' => zwei(Op2::Und), '|' => zwei(Op2::Oder), '^' => zwei(Op2::Xor), '~' => eins(Op1::Nicht), '\\' => zwei(Op2::Nor), '<' => M::Schieben(true), '>' => M::Schieben(false), _ => M::Nichts } }
    let klein = c.to_ascii_lowercase(); match klein { 'r' if !umsch => return eins(Op1::Kehrwert), '@' => return eins(Op1::Wurzel), 'q' => return eins(Op1::Quadrat), '²' => return eins(Op1::Quadrat), _ => {} } if !wiss { return M::Nichts }
    match klein {
        '(' => M::Taste(T::Auf), ')' => M::Taste(T::Zu), '^' => zwei(Op2::Hoch), 'y' => zwei(Op2::Hoch), '#' | '³' => eins(Op1::Kubik), 'b' => eins(Op1::Wurzel3), 'g' => eins(Op1::ZweiHoch), 'l' if umsch => zwei(Op2::Log), 'l' => eins(Op1::Lg), 'n' => eins(Op1::Ln), '!' => eins(Op1::Fakultaet), 'p' | 'π' => M::Taste(T::Pi), 'e' if umsch => M::Taste(T::Euler), 'x' | 'e' => M::Taste(T::Exp), 'v' => M::Fe, 'm' => eins(Op1::Dms), 'd' => zwei(Op2::Mod), '|' => eins(Op1::Betrag), '[' => eins(Op1::Boden), ']' => eins(Op1::Decke), 'r' => M::Taste(T::Zufall),
        's' => trig(Trig::Sin, false, umsch), 'o' => trig(Trig::Cos, false, umsch), 't' => trig(Trig::Tan, false, umsch), 'u' => trig(Trig::Sec, false, umsch), 'i' => trig(Trig::Csc, false, umsch), 'j' => trig(Trig::Cot, false, umsch), 'w' => M::Winkel(naechster_winkel(a.wissen.winkel)), _ => M::Nichts,
    }
}
