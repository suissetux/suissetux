// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Texte in Deutsch, Französisch, Italienisch und Englisch, wie im Desktop. Der deutsche Text ist zugleich der Schlüssel.
use std::{collections::HashMap, sync::{LazyLock, OnceLock}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprache { De, Fr, It, En }
static GEWAEHLT: OnceLock<Sprache> = OnceLock::new();

pub fn aus(wert: &str) -> Sprache {
    // LANGUAGE kann eine Liste sein: das erste bekannte gewinnt
    for w in wert.split(':') { match w.get(..2).unwrap_or("") { "de" => return Sprache::De, "fr" => return Sprache::Fr, "it" => return Sprache::It, "en" => return Sprache::En, _ => {} } }
    Sprache::En
}
/// Sprachangabe des Systems, z. B. `de_CH.UTF-8`
pub fn locale() -> String {
    let v = |k: &str| std::env::var(k).ok().filter(|w| !w.is_empty());
    v("LC_ALL").or_else(|| v("LC_MESSAGES")).or_else(|| v("LANG")).unwrap_or_default()
}
pub fn aktuell() -> Sprache {
    *GEWAEHLT.get_or_init(|| {
        if cfg!(test) { return Sprache::De }
        let l = locale();
        // Bei „C“ gilt LANGUAGE nicht (wie bei gettext)
        if l.is_empty() || l == "C" || l.starts_with("C.") || l.starts_with("POSIX") { return Sprache::En }
        aus(&format!("{}:{l}", std::env::var("LANGUAGE").unwrap_or_default()))
    })
}
/// Für Tests der Oberfläche; wirkt nur vor dem ersten Text
pub fn festlegen(s: Sprache) { let _ = GEWAEHLT.set(s); }
pub fn kuerzel() -> &'static str { match aktuell() { Sprache::De => "de", Sprache::Fr => "fr", Sprache::It => "it", Sprache::En => "en" } }

type Zeile = [&'static str; 4];
static TABELLE: LazyLock<HashMap<&'static str, &'static Zeile>> = LazyLock::new(|| crate::texte::TEXTE.iter().map(|z| (z[0], z)).collect());

/// Übersetzt einen deutschen Text in die Systemsprache
pub fn t(de: &'static str) -> &'static str { t_in(kuerzel(), de) }
pub fn t_in(sprache: &str, de: &'static str) -> &'static str {
    let i = match sprache { "de" => return de, "fr" => 1, "it" => 2, _ => 3 };
    TABELLE.get(de).map(|z| z[i]).unwrap_or(de)
}
/// Ein Satz, der erst zur Laufzeit feststeht; ohne Eintrag bleibt er, wie er ist
pub fn t_text(de: &str) -> String { TABELLE.get(de).map_or(de, |z| match aktuell() { Sprache::De => z[0], Sprache::Fr => z[1], Sprache::It => z[2], Sprache::En => z[3] }).to_string() }
/// Wie `t`, mit einem Platzhalter `{}`
pub fn tf(de: &'static str, wert: &str) -> String { t(de).replacen("{}", wert, 1) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wahl() {
        assert_eq!(aus("fr_CH.UTF-8"), Sprache::Fr);
        assert_eq!(aus("rm:it:de"), Sprache::It);
        assert_eq!(aus("ja_JP"), Sprache::En);
    }
}
