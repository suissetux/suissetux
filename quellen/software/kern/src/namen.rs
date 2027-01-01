// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Prüfung von Namen, bevor sie an apt oder flatpak gehen.

/// Paketname nach den Regeln von Debian (ohne Architektur, Version, Archiv oder Muster).
/// Ob es das Paket gibt, prüft der Dienst zusätzlich; erst damit ist `paket-` (für apt „entfernen“) ausgeschlossen.
pub fn paket(n: &str) -> bool {
    (2..=128).contains(&n.len()) && n.as_bytes()[0].is_ascii_alphanumeric() && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-.".contains(&b))
}

/// Gehört `n` nur als Sprache oder Zusatz zur App `p`? Solche Pakete kommen einzeln aufs System und blieben sonst liegen.
pub fn zubehoer(p: &str, n: &str) -> bool {
    let stamm = p.strip_suffix("-launcher").unwrap_or(p);
    n.strip_prefix(stamm).is_some_and(|r| r == "-l10n" || ["-l10n-", "-locale-", "-plugin-", "-libs-"].iter().any(|a| r.starts_with(a)))
}

/// Kennung einer Flatpak-App, z. B. `org.videolan.VLC`
pub fn flatpak(n: &str) -> bool {
    n.len() <= 255 && n.split('.').count() >= 2 && n.split('.').all(|t| !t.is_empty() && !t.as_bytes()[0].is_ascii_digit() && !t.starts_with('-') && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pakete() {
        for g in ["vlc", "g++", "libstdc++6", "0ad", "firefox-l10n-de", "a.b"] { assert!(paket(g), "{g}") }
        for s in ["", "a", "-y", "--force-yes", "vlc:i386", "vlc=1", "vlc/sid", "vlc^", "*", "a b", "../x", "Vlc", "+a", "vlc\n", "ü1", "~nvlc", "?name(x)"] { assert!(!paket(s), "{s}") }
        assert!(!paket(&"a".repeat(200)));
    }
    #[test]
    fn flatpaks() {
        assert!(flatpak("org.videolan.VLC") && flatpak("io.github.a-b.C_d"));
        for s in ["vlc", "--user", "org..x", "org.a/b", "a.1b", "", "org.x y"] { assert!(!flatpak(s), "{s}") }
    }
    #[test]
    fn zusaetze() {
        for (p, n) in [("vlc", "vlc-l10n"), ("vlc", "vlc-plugin-base"), ("firefox", "firefox-l10n-fr"), ("thunderbird", "thunderbird-locale-de"), ("steam-launcher", "steam-libs-amd64")] { assert!(zubehoer(p, n), "{n}") }
        for (p, n) in [("vlc", "vlc-data"), ("vlc", "libvlc5"), ("kate", "kate-l10nx"), ("konsole", "konsole-kpart"), ("fire", "firefox-l10n-fr")] { assert!(!zubehoer(p, n), "{n}") }
    }
}
