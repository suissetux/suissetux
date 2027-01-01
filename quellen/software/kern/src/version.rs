// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Versionen lesbar anzeigen. Verglichen wird nie hier, das macht apt.

/// `1:3.0.21+dfsg-2ubuntu1` → `3.0.21`
pub fn kurz(v: &str) -> String {
    let v = v.split_once(':').filter(|(e, _)| e.bytes().all(|b| b.is_ascii_digit())).map_or(v, |(_, r)| r);
    let v = v.rsplit_once('-').map_or(v, |(a, _)| a);
    // „5.0+really4.9“ ist in Wahrheit 4.9
    let v = v.split_once("+really").map_or(v, |(_, r)| r);
    let mut ende = v.len();
    // Zusätze der Paketbauer weg, Vorabfassungen bleiben sichtbar
    for (i, _) in v.match_indices(['~', '+']).filter(|(i, _)| *i > 0) {
        let wort: String = v[i + 1..].chars().take_while(char::is_ascii_alphabetic).collect();
        if !wort.is_empty() && !["rc", "beta", "alpha", "pre", "b", "a", "dev", "r"].contains(&wort.as_str()) { ende = i; break }
    }
    for m in ["ubuntu", ".is."] {
        if let Some(i) = v.find(m).filter(|i| *i > 0) { ende = ende.min(i) }
    }
    crate::text::kuerzen(&v[..ende], 24)
}

/// Alt und neu so, dass man den Unterschied sieht: sind die Kurzformen gleich, die volle Angabe
pub fn paar(alt: &str, neu: &str) -> (String, String) {
    let (a, n) = (kurz(alt), kurz(neu));
    if a != n { return (a, n) }
    let ohne = |v: &str| crate::text::kuerzen(v.split_once(':').map_or(v, |(_, r)| r), 32);
    (ohne(alt), ohne(neu))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lesbar() {
        for (a, b) in [("1:3.0.21+dfsg-2ubuntu1", "3.0.21"), ("162.0.2~build1", "162.0.2"), ("7.0.0-56.56", "7.0.0"), ("1.0.202612272027", "1.0.202612272027"), ("4:26.04.1-0ubuntu2.1", "26.04.1"), ("0.1", "0.1"), ("1:6.0.1~ufsg-0ubuntu2", "6.0.1"), ("5.0+really4.9-1", "4.9"), ("2.0~rc1-1", "2.0~rc1"), ("1.2+b1", "1.2+b1"), ("ubuntu", "ubuntu"), ("", "")] {
            assert_eq!(kurz(a), b);
        }
        assert_eq!(paar("7.0.0-55.55", "7.0.0-56.56"), ("7.0.0-55.55".into(), "7.0.0-56.56".into()));
        assert_eq!(paar("1:160.0~build1", "1:162.0~build1"), ("160.0".into(), "162.0".into()));
    }
}
