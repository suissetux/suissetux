// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Startet die Shell in der Konsole und zeigt davor die Übersicht über den PC (fastfetch), wenn sie in den Einstellungen eingeschaltet ist.
//! Das Profil „SuisseTux“ der Konsole ruft dieses Programm auf. Was auch immer nicht klappt: Am Schluss steht immer die Shell.
use std::{os::unix::{fs::PermissionsExt, process::CommandExt}, path::Path, process::Command, thread::sleep, time::{Duration, Instant}};

fn ausfuehrbar(p: &str) -> bool { p.starts_with('/') && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) }
/// Shell des Benutzers laut Umgebung, sonst laut Benutzerliste, sonst bash
fn shell(umgebung: Option<String>, passwd: &str, uid: u32) -> String {
    let konto = passwd.lines().map(|z| z.split(':').collect::<Vec<_>>()).find(|f| f.len() == 7 && f[2] == uid.to_string()).map(|f| f[6].to_string());
    [umgebung, konto].into_iter().flatten().find(|s| ausfuehrbar(s)).unwrap_or_else(|| if ausfuehrbar("/bin/bash") { "/bin/bash" } else { "/bin/sh" }.into())
}
/// Was in ein Fenster dieser Grösse passt: mit Logo, ohne oder gar nichts
#[derive(Debug, PartialEq)]
enum Platz { Ganz, OhneLogo, Nichts }
fn platz(spalten: u16, zeilen: u16) -> Platz { if zeilen < 30 { Platz::Nichts } else if spalten >= 104 { Platz::Ganz } else if spalten >= 64 { Platz::OhneLogo } else { Platz::Nichts } }
fn groesse() -> (u16, u16) { rustix::termios::tcgetwinsize(std::io::stdout()).map(|g| (g.ws_col, g.ws_row)).unwrap_or_default() }
/// Der Zusatz für fastfetch, wenn die Übersicht gewünscht ist und Platz hat
fn uebersicht() -> Option<&'static str> {
    if !kern::einstellungen::Einstellungen::laden().terminal_uebersicht || !Path::new("/usr/bin/fastfetch").exists() { return None }
    // Nur im eigentlichen Terminal, nicht im kleinen Feld von Dolphin oder Kate
    let eltern = rustix::process::getppid().and_then(|p| std::fs::read_to_string(format!("/proc/{}/comm", p.as_raw_nonzero())).ok()).unwrap_or_default(); if !["konsole", "yakuake"].contains(&eltern.trim()) { return None }
    // Die Konsole teilt ihre Grösse oft erst einen Augenblick nach dem Start mit
    let b = Instant::now(); let mut g = groesse(); while platz(g.0, g.1) != Platz::Ganz && b.elapsed() < Duration::from_millis(350) { sleep(Duration::from_millis(10)); g = groesse() }
    match platz(g.0, g.1) { Platz::Ganz => Some(""), Platz::OhneLogo => Some("--logo none"), Platz::Nichts => None }
}
/// Danach folgen zwei Leerzeilen, damit Bild und Eingabe nicht aneinanderkleben.
/// Die Shell zeigt zuerst die Übersicht und wird dann zur normalen Shell. So steht in der Übersicht auch die richtige Shell und das richtige Terminal.
/// `timeout`: Hängt eine Abfrage, etwa an einem Netzlaufwerk, wartet niemand darauf. `trap`: Strg+C bricht nur die Übersicht ab.
fn mit_uebersicht(shell: &str, zusatz: &str) -> Command {
    let kann = ["bash", "zsh"].contains(&shell.rsplit('/').next().unwrap_or("")); let mut c = Command::new(if kann { shell } else { "/bin/sh" });
    c.args(["-c", &format!("trap : INT; FFTS_IGNORE_PARENT=1 /usr/bin/timeout --foreground 3 /usr/bin/fastfetch {zusatz} 2>/dev/null; trap - INT; printf '\\n\\n'; exec \"$0\""), shell]); c
}
fn main() {
    let s = shell(std::env::var("SHELL").ok(), &std::fs::read_to_string("/etc/passwd").unwrap_or_default(), rustix::process::getuid().as_raw());
    if let Some(z) = uebersicht() { let _ = mit_uebersicht(&s, z).exec(); }
    let f = Command::new(&s).exec(); eprintln!("{s}: {f}"); let _ = Command::new("/bin/sh").exec(); std::process::exit(1)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn groessen() { assert_eq!((platz(120, 34), platz(80, 40), platz(120, 12), platz(40, 40), platz(0, 0)), (Platz::Ganz, Platz::OhneLogo, Platz::Nichts, Platz::Nichts, Platz::Nichts)) }
    #[test] fn immer_eine_shell() {
        let p = "root:x:0:0:root:/root:/bin/sh\na:x:1000:1000::/home/a:/gibt/es/nicht\nb:x:1001:1001::/home/b:/bin/sh\n";
        assert_eq!(shell(Some("/bin/sh".into()), p, 1000), "/bin/sh"); assert_eq!(shell(Some("bash".into()), p, 1001), "/bin/sh"); assert!(ausfuehrbar(&shell(None, p, 1000))); assert!(ausfuehrbar(&shell(Some(String::new()), "", 5))); assert!(!ausfuehrbar("/etc/passwd"));
    }
}
