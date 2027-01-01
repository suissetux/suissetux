// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// schluessel-hilfe stand | freigeben | melden: Zustand des Sicherheitsschlüssels im laufenden System, ohne besondere Rechte (der angemeldete Benutzer darf den Schlüssel ansprechen).
//   stand      name=wert: eingerichtet (öffnet die Festplatte), schluessel (eingesteckt), finger (gesperrt | Zahl der Versuche), pin (Zahl der Versuche)
//   freigeben  liest die PIN aus der Standardeingabe und hebt damit die Sperre des Fingerabdrucks auf
//   melden     nach der Anmeldung: Hinweis, falls der Fingerabdruck beim Start gesperrt war
// Rückgabe: 0 gut, 3 kein Schlüssel, 6 anderes, 7 PIN falsch, 8 PIN gesperrt.   SPDX-License-Identifier: GPL-3.0-or-later
use schluessel::fido::{self, Fehler, Stand};
use std::{io::Read, process::{Command, ExitCode}, time::Duration};

const NOTIZ: &str = "/run/suissetux/schluessel";
fn notiz(zeile: &str) -> bool { std::fs::read_to_string(NOTIZ).is_ok_and(|t| t.lines().any(|z| z == zeile)) }
/// Bei mehreren Schlüsseln zählt der gesperrte, denn um den geht es
fn eingesteckt() -> Option<Stand> { let v: Vec<Stand> = fido::geraete().iter().map(|g| g.stand()).collect(); v.iter().find(|s| s.finger_uebrig == Some(0)).or(v.first()).copied() }
fn ausgabe(eingerichtet: bool, s: Option<Stand>) -> String {
    let mut z = vec![format!("eingerichtet={}", eingerichtet as u8), format!("schluessel={}", s.is_some() as u8)];
    if let Some(s) = s { if s.finger { z.push(match s.finger_uebrig { Some(0) => "finger=gesperrt".into(), Some(n) => format!("finger={n}"), None => "finger=ja".into() }) } if let Some(n) = s.pin_uebrig { z.push(format!("pin={n}")) } }
    z.join("\n") + "\n"
}
fn texte(l: &str) -> [&'static str; 2] { match l {
    "de" => ["Fingerabdruck am Sicherheitsschlüssel gesperrt", "Nach drei Fehlversuchen nimmt der Schlüssel keinen Finger mehr an, bis er seine PIN bekommt. Das Passwort geht weiterhin."],
    "fr" => ["Empreinte bloquée sur la clé de sécurité", "Après trois échecs, la clé n’accepte plus de doigt avant d’avoir reçu son code PIN. Le mot de passe fonctionne toujours."],
    "it" => ["Impronta bloccata sulla chiave di sicurezza", "Dopo tre tentativi falliti la chiave non accetta più il dito finché non riceve il suo PIN. La password funziona sempre."],
    _ => ["Fingerprint locked on the security key", "After three failed attempts the key accepts no finger until it gets its PIN. The password still works."],
} }
fn sprache() -> &'static str { let l = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| std::env::var(n).ok().filter(|w| !w.is_empty())).unwrap_or_default(); ["de", "fr", "it"].into_iter().find(|s| l.starts_with(s)).unwrap_or("en") }

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("stand") => { print!("{}", ausgabe(notiz("eingerichtet=1"), eingesteckt())); ExitCode::SUCCESS }
        Some("freigeben") => {
            let mut pin = zeroize::Zeroizing::new(String::new()); if std::io::stdin().take(256).read_to_string(&mut pin).is_err() { return ExitCode::from(6) }
            let v = fido::geraete(); let Some(g) = v.iter().find(|g| g.stand().finger_uebrig == Some(0)).or(v.first()) else { return ExitCode::from(3) };
            match g.freigeben(pin.trim_end_matches('\n')) { Ok(()) => ExitCode::SUCCESS, Err(Fehler::PinFalsch) => ExitCode::from(7), Err(Fehler::PinGesperrt) => ExitCode::from(8), Err(f) => { eprintln!("{f:?}"); ExitCode::from(6) } }
        }
        Some("melden") => {
            if !notiz("finger=gesperrt") { return ExitCode::SUCCESS }
            std::thread::sleep(Duration::from_secs(12));
            // Inzwischen anderswo freigegeben, oder abgezogen: dann stört der Hinweis nur
            if eingesteckt().is_none_or(|s| s.finger_uebrig != Some(0)) { return ExitCode::SUCCESS }
            // Knöpfe verbietet Debian diesem Befehl (AppArmor). Unsere Oberfläche macht aus dem Hinweis selbst einen, der zur Freigabe führt.
            let [titel, text] = texte(sprache());
            let _ = Command::new("notify-send").args(["--app-name=SuisseTux", "--icon=dialog-password", "--expire-time=0", "--hint=string:x-suissetux-seite:sicherheit", titel, text]).status();
            ExitCode::SUCCESS
        }
        _ => { eprintln!("Aufruf: schluessel-hilfe stand|freigeben|melden"); ExitCode::from(2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zeilen() {
        assert_eq!(ausgabe(true, None), "eingerichtet=1\nschluessel=0\n");
        assert_eq!(ausgabe(true, Some(Stand { finger: true, pin: true, finger_uebrig: Some(0), pin_uebrig: Some(8) })), "eingerichtet=1\nschluessel=1\nfinger=gesperrt\npin=8\n");
        assert_eq!(ausgabe(false, Some(Stand { finger: true, pin: true, finger_uebrig: Some(2), pin_uebrig: None })), "eingerichtet=0\nschluessel=1\nfinger=2\n");
        for l in ["de", "fr", "it", "en"] { assert!(texte(l).iter().all(|t| !t.is_empty())) }
    }
}
