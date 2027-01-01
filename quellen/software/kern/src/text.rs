// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Text aus Paketdaten ist fremd: nur als reiner Text weitergeben, begrenzt und ohne Steuerzeichen.

/// Unsichtbare Zeichen, die Text umdrehen oder verstecken können
fn unsichtbar(c: char) -> bool {
    matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// Eine Zeile: Leerraum zusammengefasst, Steuerzeichen weg, höchstens `max` Zeichen (nie mitten in einem Zeichen geschnitten)
pub fn zeile(s: &str, max: usize) -> String {
    let mut aus = String::new();
    for w in s.split(|c: char| c.is_whitespace() || c.is_control()) {
        let w: String = w.chars().filter(|c| !unsichtbar(*c)).collect();
        if w.is_empty() { continue }
        if !aus.is_empty() { aus.push(' ') }
        aus.push_str(&w);
    }
    kuerzen(&aus, max)
}

pub fn kuerzen(s: &str, max: usize) -> String {
    if s.chars().count() <= max { return s.to_string() }
    let mut k: String = s.chars().take(max.saturating_sub(1)).collect();
    while k.ends_with(' ') { k.pop(); }
    k.push('…');
    k
}

/// Wie [`kuerzen`], aber am Ende eines Wortes, wenn das nicht zu viel kostet
pub fn kuerzen_wort(s: &str, max: usize) -> String {
    let k = kuerzen(s, max);
    let Some(ohne) = k.strip_suffix('…').filter(|_| k != s) else { return k };
    // Endet der Schnitt genau vor einem Leerzeichen, ist das letzte Wort ganz
    if s[ohne.len()..].starts_with(' ') { return k }
    match ohne.rfind(' ').filter(|i| ohne[..*i].chars().count() * 2 >= max) { Some(i) => format!("{} …", ohne[..i].trim_end_matches([',', ' ', '-', '–'])), None => k }
}

/// Beschreibung mit den wenigen AppStream-Auszeichnungen (p, li …) als Absätze. Unbekanntes wird entfernt, nichts ausgeführt.
pub fn absaetze(roh: &str) -> Vec<String> {
    let mut aus: Vec<String> = Vec::new();
    let (mut akt, mut punkt) = (String::new(), false);
    let fertig = |akt: &mut String, punkt: &mut bool, aus: &mut Vec<String>| {
        let z = zeile(akt, 4000);
        if !z.is_empty() && aus.len() < 60 { aus.push(if *punkt { format!("•  {z}") } else { z }) }
        akt.clear();
        *punkt = false;
    };
    let mut rest = roh;
    while let Some(i) = rest.find(['<', '&']) {
        akt.push_str(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with('<') {
            let Some(e) = rest.find('>') else { break };
            let marke = rest[1..e].trim().trim_end_matches('/').to_ascii_lowercase();
            let name: String = marke.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect();
            match name.as_str() {
                "p" | "/p" | "/li" | "ul" | "/ul" | "ol" | "/ol" | "br" => fertig(&mut akt, &mut punkt, &mut aus),
                "li" => { fertig(&mut akt, &mut punkt, &mut aus); punkt = true }
                _ => {}
            }
            rest = &rest[e + 1..];
        } else {
            let z = [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", " ")];
            let (lang, wert) = z.iter().find(|(k, _)| rest.starts_with(k)).map(|(k, w)| (k.len(), *w)).unwrap_or((1, "&"));
            akt.push_str(wert);
            rest = &rest[lang..];
        }
    }
    if !rest.starts_with('<') { akt.push_str(rest) }
    fertig(&mut akt, &mut punkt, &mut aus);
    aus
}

/// Für die Suche: klein, ohne Akzente
pub fn falten(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => aus.push('a'),
            'ö' | 'ò' | 'ó' | 'ô' | 'õ' => aus.push('o'),
            'ü' | 'ù' | 'ú' | 'û' => aus.push('u'),
            'è' | 'é' | 'ê' | 'ë' => aus.push('e'),
            'ì' | 'í' | 'î' | 'ï' => aus.push('i'),
            'ç' => aus.push('c'),
            'ñ' => aus.push('n'),
            'ß' => aus.push_str("ss"),
            _ => aus.push(c),
        }
    }
    aus
}

/// Nur Adressen, die ein Browser öffnen darf
pub fn webadresse(s: &str) -> Option<String> {
    let s = s.trim();
    let gut = (s.starts_with("https://") || s.starts_with("http://")) && s.len() < 1000 && !s.chars().any(|c| c.is_whitespace() || c.is_control() || unsichtbar(c));
    gut.then(|| s.to_string())
}

/// Dezimal wie im übrigen System (kB, MB, GB)
pub fn groesse(b: u64) -> String {
    let f = b as f64;
    let komma = |z: String| if crate::sprache::aktuell() == crate::sprache::Sprache::En { z } else { z.replace('.', ",") };
    match b {
        0 => String::new(),
        1..=999_499 => format!("{:.0} kB", (f / 1e3).max(1.0)),
        999_500..=9_949_999 => komma(format!("{:.1} MB", f / 1e6)),
        9_950_000..=999_499_999 => format!("{:.0} MB", f / 1e6),
        _ => komma(format!("{:.1} GB", f / 1e9)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auszeichnungen_werden_text() {
        let a = absaetze("<p>\n  Eins   zwei </p><ul><li>a &amp; b</li><li><em>c</em> &lt;d&gt;</li></ul><script>x</script>");
        assert_eq!(a, ["Eins zwei", "•  a & b", "•  c <d>", "x"]);
        assert_eq!(absaetze("ohne Marken & so"), ["ohne Marken & so"]);
        assert_eq!(absaetze("<p>offen <b"), ["offen"]);
        assert!(absaetze("").is_empty());
    }
    #[test]
    fn schneidet_nie_im_zeichen() {
        assert_eq!(kuerzen("ÄÖÜäöü", 4), "ÄÖÜ…");
        assert_eq!(kuerzen_wort("Digitales Malen, kreative Freiheit", 24), "Digitales Malen …");
        assert_eq!(kuerzen_wort("Fensterverwaltungsprogramm", 10), "Fensterve…");
        assert_eq!(kuerzen_wort("kurz", 10), "kurz");
        assert_eq!(kuerzen("👩‍💻👩‍💻👩‍💻", 3).chars().count(), 3);
        assert_eq!(zeile("a\u{202e}b\u{0}c\n d", 99), "ab c d");
    }
    #[test]
    fn suche_und_adressen() {
        assert_eq!(falten("Büro Éditeur"), "buro editeur");
        assert!(webadresse("https://a.ch/x").is_some() && webadresse("javascript:x").is_none() && webadresse("https://a b").is_none() && webadresse("file:///etc").is_none());
    }
    #[test]
    fn groessen() {
        assert_eq!(groesse(121_000_000), "121 MB");
        assert_eq!(groesse(1_500_000), "1,5 MB");
        assert_eq!(groesse(12_340_000_000), "12,3 GB");
        assert_eq!(groesse(300), "1 kB");
    }
}
