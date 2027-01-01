// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! notfall: Auswahl auf der Textkonsole, wenn der Start stecken bleibt (Notfallmodus von systemd).
//!
//! Debian verlangt dort das Passwort von root. Bei SuisseTux hat root absichtlich keines, und der Bildschirm wäre eine Sackgasse. Darum: trotzdem starten, neu starten,
//! ausschalten oder mit dem eigenen Passwort in die Reparatur-Konsole. Das Passwort prüft allein sudo, ohne kommt niemand hinein.
//! Hat root ein Passwort oder gibt es keinen Verwalter, bleibt alles wie bei Debian.
//! Aufruf: `notfall emergency|rescue` (emergency.service, rescue.service), `notfall boot` (vor jeder Paketaktion: Ist die Startpartition wirklich eingehängt?)
//! und `notfall schrift <tty>` (vor jeder Textanmeldung: grosse Schrift auf sehr feinen Bildschirmen).
//! SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io::{BufRead, IsTerminal, Write}, os::{fd::AsRawFd, unix::{fs::OpenOptionsExt, process::CommandExt}}, path::Path, process::{Command, ExitCode, Stdio}};

const ZIEL: &str = "local-fs.target"; const ERSATZ: &str = "/run/systemd/system/local-fs.target";

fn sprache(texte: &[String]) -> usize {
    let s = texte.iter().flat_map(|t| t.lines()).find_map(|z| z.trim().strip_prefix("LANG=")).unwrap_or("de").trim_matches('"'); ["de", "fr", "it"].iter().position(|k| s.starts_with(k)).unwrap_or(3)
}
/// Gültiges Passwort: weder gesperrt („!“, „*“) noch leer
fn hat_passwort(shadow: &str, wer: &str) -> bool { shadow.lines().map(|z| z.split(':').collect::<Vec<_>>()).any(|f| f.len() > 2 && f[0] == wer && f[1].starts_with('$')) }
/// Wer darf verwalten (Gruppe sudo) und hat ein Passwort?
fn verwalter(group: &str, shadow: &str) -> Vec<String> {
    let schlicht = |n: &str| !n.is_empty() && !n.starts_with('-') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    group.lines().find_map(|z| z.strip_prefix("sudo:")).and_then(|z| z.rsplit(':').next()).unwrap_or("").split(',').filter(|n| schlicht(n) && *n != "root" && hat_passwort(shadow, n)).map(str::to_owned).collect()
}
/// Orte, die sich nicht einhängen liessen, aus `systemctl list-units --type=mount --state=failed --plain --no-legend`
fn fehlende(liste: &str) -> Vec<String> { liste.lines().filter_map(|z| z.split_whitespace().next()?.strip_suffix(".mount")).map(|e| if e == "-" { "/".into() } else { format!("/{}", e.replace('-', "/").replace("\\x2d", "-")) }).collect() }
/// Verlangte Orte aus der Liste der Laufwerke, die nicht eingehängt sind. Fehlt das Laufwerk ganz, gilt sein Ort bei systemd nicht als gescheitert und stünde oben nicht
fn nicht_da(fstab: &str, mounts: &str) -> Vec<String> {
    fstab.lines().map(|z| z.split_whitespace().collect::<Vec<_>>()).filter(|f| f.len() >= 4 && !f[0].starts_with('#') && f[1].starts_with('/') && f[2] != "swap" && !f[3].split(',').any(|o| o == "noauto" || o == "nofail") && !mounts.lines().any(|m| m.split(' ').nth(1) == Some(f[1]))).map(|f| f[1].replace("\\040", " ")).collect()
}
/// Kennzahlen des Benutzers aus passwd: Benutzer und Hauptgruppe
fn kennzahlen(passwd: &str, wer: &str) -> Option<(u32, u32)> { passwd.lines().map(|z| z.split(':').collect::<Vec<_>>()).find(|f| f.len() > 3 && f[0] == wer).and_then(|f| Some((f[2].parse().ok()?, f[3].parse().ok()?))) }
/// Dasselbe Ziel ohne den Sprung in den Notfallmodus. Ein Zusatz genügt nicht: `OnFailure` lässt sich dort nicht leeren
fn ohne_sprung(t: &str) -> String { t.lines().filter(|z| !z.trim_start().starts_with("OnFailure")).map(|z| format!("{z}\n")).collect() }
/// Steht `ort` in der Liste der Laufwerke, ist aber nicht eingehängt?
fn fehlt(fstab: &str, mounts: &str, ort: &str) -> bool {
    let soll = fstab.lines().map(|z| z.split_whitespace().collect::<Vec<_>>()).any(|f| f.len() >= 4 && !f[0].starts_with('#') && f[1] == ort && !f[3].split(',').any(|o| o == "noauto")); soll && !mounts.lines().any(|z| z.split(' ').nth(1) == Some(ort))
}

/// Nur Zeichen, die schon die eingebaute Schrift des Kernels kennt: keine typografischen Anführungszeichen
struct Texte { titel: &'static str, ort: &'static str, ruhig: &'static str, wahl: [&'static str; 4], frage: &'static str, wer: &'static str, passwort: &'static str, falsch: &'static str, drin: &'static str }
const TEXTE: [Texte; 4] = [
    Texte { titel: "SuisseTux konnte nicht ganz starten.", ort: "Nicht gefunden oder beschädigt:", ruhig: "Ihre Dateien werden dadurch nicht verändert.", wahl: ["Trotzdem starten", "Neu starten", "Reparatur-Konsole öffnen (mit Ihrem Passwort)", "Ausschalten"], frage: "Ziffer eingeben und Enter drücken: ", wer: "Mit welchem Benutzer?", passwort: "Passwort von %u: ", falsch: "Das hat nicht geklappt.", drin: "Reparatur-Konsole. Mit exit kommen Sie zurück zur Auswahl." },
    Texte { titel: "SuisseTux n'a pas pu démarrer complètement.", ort: "Introuvable ou endommagé :", ruhig: "Vos fichiers ne sont pas modifiés.", wahl: ["Démarrer quand même", "Redémarrer", "Ouvrir la console de réparation (avec votre mot de passe)", "Éteindre"], frage: "Entrez un chiffre et appuyez sur Entrée : ", wer: "Avec quel utilisateur ?", passwort: "Mot de passe de %u : ", falsch: "Cela n'a pas fonctionné.", drin: "Console de réparation. Tapez exit pour revenir au choix." },
    Texte { titel: "SuisseTux non si è avviato completamente.", ort: "Non trovato o danneggiato:", ruhig: "I Suoi file non vengono modificati.", wahl: ["Avviare comunque", "Riavviare", "Aprire la console di riparazione (con la Sua password)", "Spegnere"], frage: "Inserisca una cifra e prema Invio: ", wer: "Con quale utente?", passwort: "Password di %u: ", falsch: "Non ha funzionato.", drin: "Console di riparazione. Con exit si torna alla scelta." },
    Texte { titel: "SuisseTux could not start completely.", ort: "Not found or damaged:", ruhig: "Your files are not changed by this.", wahl: ["Start anyway", "Restart", "Open the repair console (with your password)", "Shut down"], frage: "Type a number and press Enter: ", wer: "Which user?", passwort: "Password for %u: ", falsch: "That did not work.", drin: "Repair console. Type exit to return to this menu." },
];
/// Meldung an apt, wenn /boot fehlt: Ein neuer Kernel landete sonst am falschen Ort, und niemand merkte es
const OHNE_BOOT: [&str; 4] = ["Die Startpartition (/boot) ist nicht eingehängt. Bitte starten Sie den Computer neu, bevor Sie etwas installieren.", "La partition de démarrage (/boot) n’est pas montée. Veuillez redémarrer l’ordinateur avant d’installer quoi que ce soit.", "La partizione di avvio (/boot) non è montata. Riavvii il computer prima di installare qualcosa.", "The boot partition (/boot) is not mounted. Please restart the computer before installing anything."];

fn still(a: &[&str]) -> bool { Command::new(a[0]).args(&a[1..]).stdin(Stdio::null()).status().is_ok_and(|s| s.success()) }
/// Eine Zeile; `None` bei Strg+D oder wenn die Konsole weg ist
fn zeile() -> Option<String> { let mut z = String::new(); match std::io::stdin().lock().read_line(&mut z) { Ok(0) | Err(_) => None, Ok(_) => Some(z.trim().to_owned()) } }
fn waehlen(von: &[String], t: &Texte) -> Option<String> {
    if von.len() < 2 { return von.first().cloned() } println!("\n{}", t.wer); for (i, n) in von.iter().enumerate() { println!("  {}  {n}", i + 1) } print!("{}", t.frage); let _ = std::io::stdout().flush();
    zeile()?.parse::<usize>().ok().and_then(|n| von.get(n.checked_sub(1)?)).cloned()
}
/// Das wirkliche Gerät hinter /dev/console, aus /proc/self/stat (7. Angabe: Nummer des Terminals). Sonst hält sudo Ein- und Ausgabe für ein fremdes Terminal, und in der Konsole ginge Strg+C nicht
fn konsole(stat: &str) -> Option<String> { let n: u32 = stat.rsplit_once(')')?.1.split_whitespace().nth(4)?.parse().ok()?; (n >> 8 == 4 && (1..64).contains(&(n & 255))).then(|| format!("/dev/tty{}", n & 255)) }
/// Auf einem 4K- oder 5K-Bildschirm wäre die übliche Schrift mit 16 Bildpunkten kaum zu lesen. Ab 80 Zeilen gilt die doppelt so grosse, sonst und bei jedem Fehler bleibt alles, wie es ist
fn schrift(tty: &str) {
    let Ok(t) = fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(tty) else { return }; let mut g: libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { libc::ioctl(t.as_raw_fd(), libc::TIOCGWINSZ, &mut g) } == 0 && g.ws_row >= 80 { still(&["/usr/bin/setfont", "-C", tty, "Uni2-Terminus32x16"]); }
}
extern "C" fn nichts(_: libc::c_int) {}
/// Wie bei Debian: Passwort von root, sonst eine Erklärung von systemd
fn wie_debian(art: &str) -> ExitCode { let e = Command::new("/usr/lib/systemd/systemd-sulogin-shell").arg(art).exec(); eprintln!("{e}"); ExitCode::FAILURE }

fn main() -> ExitCode {
    let lies = |p: &str| fs::read_to_string(p).unwrap_or_default(); let s = sprache(&["/etc/default/locale", "/etc/locale.conf"].map(&lies)); let art = std::env::args().nth(1).unwrap_or_default();
    if art == "boot" {
        // Nur im laufenden System; während der Installation und beim Bau der ISO gibt es nichts zu prüfen
        if Path::new("/run/systemd/system").is_dir() && fehlt(&lies("/etc/fstab"), &lies("/proc/self/mounts"), "/boot") { eprintln!("SuisseTux: {}", OHNE_BOOT[s]); return ExitCode::FAILURE } return ExitCode::SUCCESS
    }
    if art == "schrift" {
        // Nur die Textkonsolen, nichts anderes
        let n = std::env::args().nth(2).unwrap_or_default(); if n.strip_prefix("tty").is_some_and(|z| !z.is_empty() && z.len() < 3 && z.bytes().all(|b| b.is_ascii_digit())) { schrift(&format!("/dev/{n}")) } return ExitCode::SUCCESS
    }
    if art != "emergency" && art != "rescue" { eprintln!("notfall <emergency|rescue|boot|schrift tty1>"); return ExitCode::from(2) }
    let shadow = lies("/etc/shadow"); let wer = verwalter(&lies("/etc/group"), &shadow); if hat_passwort(&shadow, "root") || wer.is_empty() || !std::io::stdin().is_terminal() { return wie_debian(&art) }
    // Strg+C und Strg+Z beenden die Auswahl nicht; ein eigener Umgang damit gilt, anders als „ignorieren“, nicht auch für die Programme in der Konsole
    for z in [libc::SIGINT, libc::SIGQUIT, libc::SIGTSTP] { unsafe { libc::signal(z, nichts as *const () as libc::sighandler_t); } }
    let geraet = konsole(&lies("/proc/self/stat")); if let Some(g) = &geraet { schrift(g) } let t = &TEXTE[s]; let mut orte = fehlende(&Command::new("systemctl").args(["list-units", "--type=mount", "--state=failed", "--plain", "--no-legend", "--no-pager"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default());
    for o in nicht_da(&lies("/etc/fstab"), &lies("/proc/self/mounts")) { if !orte.contains(&o) { orte.push(o) } }
    let mut leer = 0;
    loop {
        // Cursor zeigen (beim Start ist er ausgeblendet), Schirm leeren
        print!("\x1b[?25h\x1b[0m\x1b[2J\x1b[H\n  {}\n", t.titel); if !orte.is_empty() { println!("  {} {}", t.ort, orte.join(", ")) } println!("  {}\n", t.ruhig);
        for (i, w) in t.wahl.iter().enumerate() { println!("    {}  {w}", i + 1) } print!("\n  {}", t.frage); let _ = std::io::stdout().flush();
        let Some(z) = zeile() else { leer += 1; if leer > 50 { return wie_debian(&art) } std::thread::sleep(std::time::Duration::from_millis(300)); continue }; leer = 0;
        match z.as_str() {
            "1" => {
                if let Ok(u) = fs::read_to_string(format!("/usr/lib/systemd/system/{ZIEL}")) { let _ = fs::create_dir_all("/run/systemd/system").and_then(|()| fs::write(ERSATZ, ohne_sprung(&u))); }
                still(&["systemctl", "daemon-reload"]); still(&["systemctl", "--no-block", "isolate", "default.target"]); return ExitCode::SUCCESS
            }
            "2" => { still(&["systemctl", "--no-block", "reboot"]); return ExitCode::SUCCESS }
            "3" => {
                let Some(n) = waehlen(&wer, t) else { continue }; let lang = ["de_CH.UTF-8", "fr_CH.UTF-8", "it_CH.UTF-8", "en_US.UTF-8"][s]; println!("\n  {}", t.drin);
                // setpriv wechselt zum Benutzer, sudo prüft dessen Passwort. `-k`: eine frühere Anmeldung zählt nicht. runuser löste die Konsole vom Bildschirm, dann ginge Strg+C darin nicht
                let Some((u, g)) = kennzahlen(&lies("/etc/passwd"), &n) else { return wie_debian(&art) };
                let auf = || geraet.as_ref().and_then(|g| fs::OpenOptions::new().read(true).write(true).open(g).ok()).map_or_else(Stdio::inherit, Stdio::from);
                let gut = Command::new("/usr/bin/setpriv").stdin(auf()).stdout(auf()).stderr(auf()).args(["--reuid", &u.to_string(), "--regid", &g.to_string(), "--init-groups", "--", "/usr/bin/sudo", "-k", "-p", &format!("  {}", t.passwort), "-i"]).env("LANG", lang).env("TERM", "linux").current_dir("/").status().is_ok_and(|s| s.success());
                if !gut { println!("\n  {}", t.falsch); std::thread::sleep(std::time::Duration::from_secs(2)) }
            }
            "4" => { still(&["systemctl", "--no-block", "poweroff"]); return ExitCode::SUCCESS }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wer_darf() {
        let sh = "root:*:1::::::\nanna:$y$j9T$x:1::::::\nbert:!:1::::::\n-x:$6$a:1::::::\ncarl:$6$a:1::::::\n"; assert_eq!(verwalter("root:x:0:\nsudo:x:27:anna,bert,-x,root\nsudoers:x:9:carl\n", sh), ["anna"]); assert!(verwalter("sudo:x:27:\n", sh).is_empty() && verwalter("", "").is_empty());
        assert!(!hat_passwort(sh, "root") && hat_passwort(sh, "anna") && !hat_passwort("root::1::::::\n", "root") && hat_passwort("root:$y$z:1::::::\n", "root"));
    }
    #[test] fn was_fehlt() {
        assert_eq!(fehlende("boot-efi.mount loaded failed failed /boot/efi\n-.mount loaded failed failed /\nvar-lib-mein\\x2dordner.mount loaded failed failed x\n"), ["/boot/efi", "/", "/var/lib/mein-ordner"]); assert!(fehlende("").is_empty());
        let (f, m) = ("UUID=a / ext4 x 0 1\nUUID=b /boot ext4 noatime,nofail 0 2\n#UUID=c /weg ext4 x 0 2\nUUID=d /hand ext4 noauto,x 0 2\n", "/dev/a / ext4 rw 0 0\n/dev/x /boot/efi vfat rw 0 0\n");
        assert!(fehlt(f, m, "/boot") && !fehlt(f, "/dev/b /boot ext4 rw 0 0\n", "/boot") && !fehlt(f, m, "/weg") && !fehlt(f, m, "/hand") && !fehlt("", m, "/boot"));
    }
    #[test] fn fehlendes_laufwerk() {
        let f = "UUID=a / btrfs x 0 0\nUUID=b /boot ext4 noatime,nofail 0 2\n# x\nUUID=c /mein\\040archiv ext4 defaults 0 2\nUUID=d /hand ext4 noauto 0 0\n/swap/swapfile none swap defaults 0 0\nUUID=e /home btrfs x 0 0\n";
        assert_eq!(nicht_da(f, "/dev/a / btrfs rw 0 0\n/dev/e /home btrfs rw 0 0\n"), ["/mein archiv"]); assert!(nicht_da("", "").is_empty());
        assert_eq!(kennzahlen("root:x:0:0:r:/root:/bin/bash\nanna:x:1000:1001:A:/home/anna:/bin/bash\n", "anna"), Some((1000, 1001))); assert_eq!(kennzahlen("anna:x:1000\n", "anna"), None);
    }
    #[test] fn bildschirm() {
        assert_eq!(konsole("1160 (not fall) x) S 1 1160 1160 1025 1160 4194560 1 2").as_deref(), Some("/dev/tty1")); assert_eq!(konsole("1 (a) S 0 1 1 1088 1 4"), None); assert_eq!(konsole("1 (a) S 0 1 1 0 -1 4"), None); assert_eq!(konsole(""), None);
    }
    #[test] fn weiterstarten() { assert_eq!(ohne_sprung("[Unit]\nAfter=x\nOnFailure=emergency.target\nOnFailureJobMode=replace-irreversibly\n"), "[Unit]\nAfter=x\n") }
    #[test] fn texte() {
        for t in &TEXTE { for z in [t.titel, t.ort, t.ruhig, t.frage, t.wer, t.passwort, t.falsch, t.drin].into_iter().chain(t.wahl) { assert!(!z.is_empty() && z.chars().count() < 70 && !z.contains('ß') && !z.contains(['„', '“', '”', '’', '«', '»', '…', '–']), "{z}") } assert!(t.passwort.contains("%u")) }
        assert_eq!(["LANG=fr_CH.UTF-8", "LANG=\"it_IT\"", "LANG=de_AT", "LANG=ja_JP", ""].map(|t| sprache(&[t.into()])), [1, 2, 0, 3, 0]);
    }
}
