// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Anbindung an das System: Thema, Schrift, Browser, Pfade.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use iced::Font;

fn gsettings(schema: &str, key: &str) -> Option<String> {
    let out = Command::new("gsettings").args(["get", schema, key]).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string())
}

/// Dunkles Aussehen, wenn der SuisseTux-Desktop nichts vorgibt (Rückfall: hell)
pub fn system_dark() -> bool {
    gsettings("org.gnome.desktop.interface", "color-scheme").is_some_and(|s| s.contains("dark"))
}

/// Hausschrift; fehlende Zeichen ergänzt die Schriftsuche (Noto Sans).
pub const SCHRIFT: &str = "Figtree";

/// Schrift für die Oberfläche: eigene Einstellung, sonst die der Programme (Einstellungen, Schrift und Symbole), sonst Hausschrift.
pub fn font_for(name: &str) -> Font {
    let name = name.trim();
    let name = if name.is_empty() { mk_core::desktop::schriftart().filter(|a| installiert(a)).unwrap_or_else(|| SCHRIFT.into()) } else { name.into() };
    Font::with_name(intern(name))
}

/// Ohne diese Prüfung nähme die Schriftsuche für eine entfernte Schrift irgendeine andere
fn installiert(art: &str) -> bool {
    std::process::Command::new("fc-list").arg(format!(":family={}", art.chars().flat_map(|c| ":,-\\=".contains(c).then_some('\\').into_iter().chain([c])).collect::<String>())).arg("family").output().is_ok_and(|o| !o.stdout.is_empty())
}

/// Schriftnamen müssen für iced `'static` sein; jeder Name wird einmal abgelegt.
fn intern(s: String) -> &'static str {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static NAMES: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut g = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let set = g.get_or_insert_with(HashSet::new);
    if let Some(x) = set.get(s.as_str()) {
        return x;
    }
    let leaked: &'static str = Box::leak(s.into_boxed_str());
    set.insert(leaked);
    leaked
}

/// Öffnet einen (geprüften) Link im Standardprogramm.
pub fn open_url(url: &str) {
    if !crate::fmt::safe_link(url) {
        return;
    }
    mk_core::oeffnen::link(url);
}

pub fn documents_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    if let Ok(out) = Command::new("xdg-user-dir").arg("DOCUMENTS").output() {
        let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        if p.is_absolute() && p.is_dir() {
            return p;
        }
    }
    home
}

/// `file:///pfad%20mit%20leer.ics` → `/pfad mit leer.ics`
pub fn path_from_uri(u: &str) -> String {
    let Some(rest) = u.strip_prefix("file://") else { return u.to_string() };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len()
            && b[i + 1..i + 3].iter().all(u8::is_ascii_hexdigit)
            && let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sicherer Dateiname aus einem Titel.
pub fn file_name(title: &str, fallback: &str) -> String {
    let n: String = title.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).take(60).collect();
    let n = n.trim_matches('_').to_string();
    if n.is_empty() { fallback.to_string() } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uris() {
        assert_eq!(path_from_uri("file:///home/a/Mein%20Kalender.ics"), "/home/a/Mein Kalender.ics");
        for u in ["file:///a%ä.ics", "file:///a%2ä", "file:///%€", "file:///a%", "file:///a%2"] {
            assert_eq!(path_from_uri(u), &u[7..], "ungültige Kodierung bleibt stehen");
        }
        assert_eq!(path_from_uri("file:///M%C3%BCll%2f"), "/Müll/");
        assert_eq!(path_from_uri("/x.ics"), "/x.ics");
        assert_eq!(file_name("../../etc/passwd", "t"), "etc_passwd");
    }
}
