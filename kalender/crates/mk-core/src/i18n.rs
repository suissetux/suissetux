// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sprache und Schreibweise von Datum und Zeit.
//!
//! Texte stehen in `texte.rs` und werden nur über [`Tx`] angesprochen. Nirgends dient ein
//! sichtbarer Text als Schlüssel für die Programmlogik.
//!
//! Sprache: `SUICALENDAR_SPRACHE`, sonst `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`; Rückfall Englisch.
//! Schreibweise: Land aus `LC_ALL`, `LC_TIME`, `LANG`; ohne Angabe schweizerisch.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use std::cell::Cell;
use std::fmt::Display;
use std::sync::OnceLock;

pub use crate::texte::Tx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprache {
    De,
    Fr,
    It,
    En,
}

/// Schreibweise von Datum und Uhrzeit
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 24.12.2026, 18:30 (Schweiz, Deutschland, Österreich …)
    Punkt,
    /// 24/12/2026, 18:30
    Strich,
    /// 12/24/2026, 6:30 PM (USA)
    Usa,
}

static GLOBAL: OnceLock<(Sprache, Format)> = OnceLock::new();
thread_local!(static FADEN: Cell<Option<(Sprache, Format)>> = const { Cell::new(None) });

impl Sprache {
    pub const ALLE: [Sprache; 4] = [Sprache::De, Sprache::Fr, Sprache::It, Sprache::En];

    /// Erste bekannte Sprache aus einer Liste wie `rm_CH:de_CH`; `None`, wenn keine passt.
    pub fn aus(wert: &str) -> Option<Sprache> {
        wert.split(':').find_map(|w| match w.split(['_', '.', '@', '-']).next().unwrap_or("").to_ascii_lowercase().as_str() {
            "de" => Some(Sprache::De),
            "fr" => Some(Sprache::Fr),
            "it" => Some(Sprache::It),
            "en" => Some(Sprache::En),
            _ => None,
        })
    }
}

fn neutral(wert: &str) -> bool {
    matches!(wert.split('.').next().unwrap_or(""), "" | "C" | "POSIX")
}

/// Bestimmt Sprache und Schreibweise aus Umgebungsvariablen.
pub fn aus_umgebung(var: impl Fn(&str) -> Option<String>) -> (Sprache, Format) {
    let v = |k: &str| var(k).filter(|w| !w.is_empty());
    let eigene = v("SUICALENDAR_SPRACHE");
    let texte = eigene.clone().or_else(|| v("LC_ALL")).or_else(|| v("LC_MESSAGES")).or_else(|| v("LANG")).unwrap_or_default();
    let sprache = if neutral(&texte) {
        None
    } else if eigene.is_some() {
        Sprache::aus(&texte)
    } else {
        // LANGUAGE gilt wie bei gettext nur, wenn überhaupt eine Sprache gesetzt ist
        v("LANGUAGE").and_then(|l| Sprache::aus(&l)).or_else(|| Sprache::aus(&texte))
    };
    let zeit = eigene.or_else(|| v("LC_ALL")).or_else(|| v("LC_TIME")).or_else(|| v("LANG")).unwrap_or_default();
    let land = zeit.split(['.', '@']).next().unwrap_or("").split_once(['_', '-']).map(|(_, l)| l.to_ascii_uppercase());
    let format = match land.as_deref() {
        None if neutral(&zeit) || Sprache::aus(&zeit) == Some(Sprache::De) => Format::Punkt,
        Some("CH" | "DE" | "AT" | "LI" | "PL" | "CZ" | "SK" | "SI" | "NO" | "DK" | "FI" | "EE" | "LV" | "TR" | "RU" | "UA" | "RO" | "BG" | "RS" | "HR") => Format::Punkt,
        Some("US" | "PH" | "PR") => Format::Usa,
        _ => Format::Strich,
    };
    (sprache.unwrap_or(Sprache::En), format)
}

fn aktuell() -> (Sprache, Format) {
    FADEN.get().unwrap_or_else(|| *GLOBAL.get_or_init(|| aus_umgebung(|k| std::env::var(k).ok())))
}

pub fn sprache() -> Sprache {
    aktuell().0
}

pub fn format() -> Format {
    aktuell().1
}

/// Führt `f` in einer bestimmten Sprache aus (nur dieser Faden; für Tests und Bilder).
pub fn mit_sprache<R>(s: Sprache, fo: Format, f: impl FnOnce() -> R) -> R {
    struct Zurueck(Option<(Sprache, Format)>);
    impl Drop for Zurueck {
        fn drop(&mut self) {
            FADEN.set(self.0);
        }
    }
    let _z = Zurueck(FADEN.replace(Some((s, fo))));
    f()
}

/// Text in Anführungszeichen der Sprache
pub fn zitat(s: &str) -> String {
    match sprache() {
        Sprache::De => format!("„{s}“"),
        Sprache::Fr => format!("« {s} »"),
        Sprache::It => format!("«{s}»"),
        Sprache::En => format!("“{s}”"),
    }
}

/// Setzt `{0}`, `{1}` … ein. Eingesetzte Werte werden nicht nochmals durchsucht.
pub fn fuelle(vorlage: &str, werte: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(vorlage.len() + 16 * werte.len());
    let mut rest = vorlage;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let nach = &rest[i + 1..];
        match nach.find('}').and_then(|e| nach[..e].parse::<usize>().ok().and_then(|n| werte.get(n)).map(|w| (e, w))) {
            Some((e, w)) => {
                out.push_str(&w.to_string());
                rest = &nach[e + 1..];
            }
            None => {
                out.push('{');
                rest = nach;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text mit Platzhaltern: `tf!(DeletedN, 3)`
#[macro_export]
macro_rules! tf {
    ($k:ident, $($a:expr),+ $(,)?) => {
        $crate::i18n::fuelle($crate::i18n::Tx::$k.s(), &[$(&$a as &dyn ::std::fmt::Display),+])
    };
}
pub use crate::tf;

macro_rules! texte {
    ($($k:ident: $de:literal, $fr:literal, $it:literal, $en:literal,)+) => {
        /// Schlüssel aller sichtbaren Texte
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Tx { $($k),+ }
        impl Tx {
            pub const ALLE: &'static [Tx] = &[$(Tx::$k),+];
            /// Text in allen Sprachen (Reihenfolge wie `Sprache::ALLE`)
            pub const fn alle(self) -> [&'static str; 4] {
                match self { $(Tx::$k => [$de, $fr, $it, $en]),+ }
            }
        }
    };
}
pub(crate) use texte;

impl Tx {
    pub fn in_sprache(self, s: Sprache) -> &'static str {
        self.alle()[s as usize]
    }
    /// Text in der aktuellen Sprache
    pub fn s(self) -> &'static str {
        self.in_sprache(sprache())
    }
}

impl Display for Tx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.s())
    }
}

const WT_KURZ: [[&str; 7]; 4] = [
    ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"],
    ["lun", "mar", "mer", "gio", "ven", "sab", "dom"],
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
];
const WT_LANG: [[&str; 7]; 4] = [
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
];
const MONATE: [[&str; 12]; 4] = [
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
];

/// Wochentag kurz, 0 = Montag
pub fn wochentag_kurz(i: usize) -> &'static str {
    WT_KURZ[sprache() as usize][i % 7]
}
/// Wochentag lang, 0 = Montag
pub fn wochentag_lang(i: usize) -> &'static str {
    WT_LANG[sprache() as usize][i % 7]
}
/// Monatsname, 1 = Januar
pub fn monat(m: u32) -> &'static str {
    MONATE[sprache() as usize][(m as usize).clamp(1, 12) - 1]
}
/// Erster Buchstabe gross (für Titel wie „Décembre 2026“)
pub fn gross(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|a| a.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// „22. Dezember“, „22 décembre“, „1º dicembre“, „22 December“, „December 22“
pub fn tag_monat(d: NaiveDate) -> String {
    let (t, m) = (d.day(), monat(d.month()));
    match sprache() {
        Sprache::De => format!("{t}. {m}"),
        Sprache::Fr if t == 1 => format!("1er {m}"),
        Sprache::It if t == 1 => format!("1º {m}"),
        Sprache::En if format() == Format::Usa => format!("{m} {t}"),
        _ => format!("{t} {m}"),
    }
}

/// „22.12.2026“
pub fn datum(d: NaiveDate) -> String {
    match format() {
        Format::Punkt => d.format("%d.%m.%Y"),
        Format::Strich => d.format("%d/%m/%Y"),
        Format::Usa => d.format("%m/%d/%Y"),
    }
    .to_string()
}

/// „22.12.“ ohne Jahr
pub fn datum_ohne_jahr(d: NaiveDate) -> String {
    match format() {
        Format::Punkt => d.format("%d.%m."),
        Format::Strich => d.format("%d/%m"),
        Format::Usa => d.format("%m/%d"),
    }
    .to_string()
}

/// „18:30“ bzw. „6:30 PM“
pub fn zeit(t: NaiveTime) -> String {
    if format() == Format::Usa {
        let (pm, h) = t.hour12();
        format!("{h}:{:02} {}", t.minute(), if pm { "PM" } else { "AM" })
    } else {
        format!("{:02}:{:02}", t.hour(), t.minute())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platzhalter(t: &str) -> Vec<String> {
        let mut v: Vec<String> = t.split('{').skip(1).filter_map(|r| r.split_once('}')).map(|(n, _)| n.to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn alle_sprachen_haben_alle_texte() {
        assert!(Tx::ALLE.len() > 600);
        for k in Tx::ALLE {
            let a = k.alle();
            for (s, t) in Sprache::ALLE.iter().zip(a) {
                assert!(!t.trim().is_empty(), "{k:?} fehlt in {s:?}");
                assert_eq!(platzhalter(a[0]), platzhalter(t), "{k:?}: Platzhalter in {s:?}");
                assert_eq!(a[0].starts_with(' '), t.starts_with(' '), "{k:?}: Leerzeichen am Anfang in {s:?}");
            }
            assert!(!a[0].contains('ß'), "{k:?}: Schweizer Schreibweise");
        }
    }

    #[test]
    fn sprache_aus_umgebung() {
        let u = |p: &[(&str, &str)]| {
            let p: Vec<(String, String)> = p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
            aus_umgebung(move |k| p.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone()))
        };
        assert_eq!(u(&[]), (Sprache::En, Format::Punkt));
        assert_eq!(u(&[("LANG", "de_CH.UTF-8")]), (Sprache::De, Format::Punkt));
        assert_eq!(u(&[("LANG", "fr_CH.UTF-8")]), (Sprache::Fr, Format::Punkt));
        assert_eq!(u(&[("LANG", "it_IT.UTF-8")]), (Sprache::It, Format::Strich));
        assert_eq!(u(&[("LANG", "en_US.UTF-8")]), (Sprache::En, Format::Usa));
        assert_eq!(u(&[("LANG", "en_US.UTF-8"), ("LC_TIME", "de_CH.UTF-8")]), (Sprache::En, Format::Punkt));
        assert_eq!(u(&[("LANG", "ja_JP.UTF-8")]).0, Sprache::En);
        assert_eq!(u(&[("LANG", "rm_CH.UTF-8"), ("LANGUAGE", "rm:it")]), (Sprache::It, Format::Punkt));
        assert_eq!(u(&[("LC_ALL", "C.UTF-8"), ("LANGUAGE", "de")]).0, Sprache::En);
        assert_eq!(u(&[("LANG", "en_US.UTF-8"), ("SUICALENDAR_SPRACHE", "fr_CH")]), (Sprache::Fr, Format::Punkt));
    }

    #[test]
    fn formate_je_land() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let t = NaiveTime::from_hms_opt(18, 5, 0).unwrap();
        mit_sprache(Sprache::Fr, Format::Punkt, || {
            assert_eq!((tag_monat(d), datum(d), zeit(t)), ("1er décembre".into(), "01.12.2026".into(), "18:05".into()));
        });
        mit_sprache(Sprache::En, Format::Usa, || {
            assert_eq!((tag_monat(d), datum(d), zeit(t)), ("December 1".into(), "12/01/2026".into(), "6:05 PM".into()));
            assert_eq!(zeit(NaiveTime::MIN), "12:00 AM");
        });
    }

    #[test]
    fn platzhalter_werden_einmal_ersetzt() {
        assert_eq!(fuelle("{0} – {1} {x}", &[&"{1}", &2]), "{1} – 2 {x}");
    }
}
