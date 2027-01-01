// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Links öffnen über das Portal des Desktops. Der Browser ist so kein Kind unseres Programms und erbt weder dessen Schutzprofil
//! noch die Sperren seines Dienstes (NoNewPrivileges), die ihn sonst behindern würden.

use std::process::{Command, Stdio};

fn portal(url: &str) -> Command {
    let mut c = Command::new("busctl");
    c.args(["--user", "--quiet", "--timeout=5", "call", "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop"]);
    c.args(["org.freedesktop.portal.OpenURI", "OpenURI", "ssa{sv}", "", url, "0"]);
    c
}

/// Der Desktop von SuisseTux startet Programme auch selbst, wenn das Portal gerade nicht antwortet.
fn desktop(url: &str) -> Command {
    let mut c = Command::new("busctl");
    c.args(["--user", "--quiet", "--timeout=5", "call", "org.suissetux.Desktop", "/Desktop", "org.suissetux.Desktop", "Oeffnen", "s", url]);
    c
}

/// Öffnet einen schon geprüften Link im Standardprogramm. Wartet nicht; auf einem anderen Desktop ohne Portal geht es über `xdg-open`.
pub fn link(url: &str) {
    let url = url.to_owned();
    std::thread::spawn(move || {
        let still = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !still(&mut portal(&url)) && !still(&mut desktop(&url)) && !still(Command::new("xdg-open").arg(&url)) {
            tracing::warn!("Link liess sich nicht öffnen");
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn link_ist_ein_einziges_argument() {
        let c = super::portal("https://example.org/?q=a b&c=--x");
        let a: Vec<_> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(a[a.len() - 4..], ["ssa{sv}", "", "https://example.org/?q=a b&c=--x", "0"]);
        let c = super::desktop("https://example.org/?q=a b&c=--x");
        assert_eq!(c.get_args().last().unwrap(), "https://example.org/?q=a b&c=--x");
    }
}
