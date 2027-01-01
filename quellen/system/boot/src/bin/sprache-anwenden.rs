// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! sprache-anwenden: überträgt die Systemsprache (LANG in /etc/locale.conf) auf Rechtschreibung, Firefox, Thunderbird, Startbild und Bootmenü.
//! Läuft bei der Installation; nach einem Wechsel der Systemsprache als root mit „--alles“ aufrufen: Dann entstehen auch Startabbilder und Bootmenü neu.
// SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, path::Path, process::ExitCode};

/// „de_CH“ aus einer Zeile wie LANG="de_CH.UTF-8"; alles Unerwartete ergibt en_US
fn gebiet(text: &str) -> String {
    let w = text.lines().find_map(|z| z.strip_prefix("LANG=")).unwrap_or("").trim_matches('"').split('.').next().unwrap_or("");
    let gut = w.split_once('_').is_some_and(|(s, l)| (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()) && l.len() == 2 && l.bytes().all(|b| b.is_ascii_uppercase()));
    if gut { w.into() } else { "en_US".into() }
}
/// KDE-Programme. Die Spracherkennung kennt nur die Hauptvariante und hielte „Strasse“ für falsch; wo sich die Schreibweise unterscheidet, gilt darum fest die gewählte Sprache.
fn sonnet(l: &str) -> String {
    let liste = if l.starts_with("en_") { l.to_owned() } else { format!("{l},en_US") };
    format!("[General]\nautodetectLanguage={}\ncheckerEnabledByDefault=true\ndefaultLanguage={l}\npreferredLanguages={liste}\n", !["de_CH", "de_AT", "en_GB"].contains(&l))
}
/// Firefox und Thunderbird: Wörterbücher des Systems, mehrere gleichzeitig. Die Vorgabe dieser Einstellung muss als data:-Adresse dastehen.
fn mozilla(l: &str) -> String {
    let b = l.replace('_', "-"); let liste = if l.starts_with("en_") { b } else { format!("{b},en-US") };
    format!("// SuisseTux: Rechtschreibung\npref(\"spellchecker.dictionary_path\", \"/usr/share/hunspell\");\npref(\"spellchecker.dictionary\", \"data:text/plain,spellchecker.dictionary={liste}\");\n")
}
fn schreibe(p: &str, t: &str) -> std::io::Result<()> { if let Some(o) = Path::new(p).parent() { fs::create_dir_all(o)? } fs::write(p, t) }

fn main() -> ExitCode {
    let l = gebiet(&fs::read_to_string("/etc/locale.conf").unwrap_or_default());
    let r = schreibe("/etc/xdg/KDE/Sonnet.conf", &sonnet(&l))
        .and_then(|()| schreibe("/etc/firefox/defaults/pref/suissetux.js", &mozilla(&l))).and_then(|()| schreibe("/etc/thunderbird/defaults/pref/suissetux.js", &mozilla(&l)));
    if let Err(e) = r { eprintln!("sprache-anwenden: {e} (als root aufrufen)"); return ExitCode::FAILURE }
    match std::process::Command::new("/usr/lib/suissetux/bootmenue").args(std::env::args().skip(1).filter(|a| a == "--alles")).status() { Ok(s) if s.success() => ExitCode::SUCCESS, a => { eprintln!("sprache-anwenden: Bootmenü: {a:?}"); ExitCode::FAILURE } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sprachen() {
        assert_eq!(gebiet("LANG=\"de_CH.UTF-8\"\nLC_TIME=x"), "de_CH"); assert_eq!(gebiet("LANG=fr_FR.UTF-8"), "fr_FR"); assert_eq!(gebiet("LANG=C.UTF-8"), "en_US"); assert_eq!(gebiet("LANG=\"a\"b\";x_CH"), "en_US"); assert_eq!(gebiet(""), "en_US");
        assert!(sonnet("de_CH").contains("autodetectLanguage=false") && sonnet("de_CH").contains("=de_CH,en_US\n")); assert!(sonnet("en_US").ends_with("preferredLanguages=en_US\n"));
        assert!(mozilla("de_CH").contains("=de-CH,en-US\")") && mozilla("en_GB").contains("dictionary=en-GB\")"));
    }
}
