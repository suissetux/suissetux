// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Sätze, die Debian nur auf Englisch mitliefert (UDisks2, Dateien als Systemverwalter, Thunderbolt), in der Sprache des Benutzers.
//! Der Name des Laufwerks bleibt erhalten. Was hier fehlt, erscheint so, wie es vom System kommt.
use crate::texte::{t, tf};
/// Anfang und Ende hinter „Authentication is required to “, dazwischen steht das Laufwerk
#[rustfmt::skip]
const LAUFWERKE: &[(&str, &str, &str)] = &[
    ("unmount ", "", "Das Laufwerk {} soll ausgehängt werden."), ("mount ", "", "Das Laufwerk {} soll eingebunden werden."), ("eject ", "", "Das Laufwerk {} soll ausgeworfen werden."), ("power off ", "", "Das Laufwerk {} soll ausgeschaltet werden."),
    ("unlock the encrypted device ", "", "Das verschlüsselte Laufwerk {} soll entsperrt werden."), ("lock the encrypted device ", "", "Das verschlüsselte Laufwerk {} soll gesperrt werden."),
    ("format a namespace on ", "", "Das Laufwerk {} soll formatiert werden. Alle Daten darauf gehen verloren."), ("format ", "", "Das Laufwerk {} soll formatiert werden. Alle Daten darauf gehen verloren."),
    ("perform a secure erase of ", "", "Das Laufwerk {} soll vollständig gelöscht werden. Alle Daten darauf gehen verloren."), ("perform a sanitize operation of ", "", "Das Laufwerk {} soll vollständig gelöscht werden. Alle Daten darauf gehen verloren."),
    ("create a partition on ", "", "Auf dem Laufwerk {} soll eine Partition angelegt werden."), ("modify the partition on device ", "", "Eine Partition auf dem Laufwerk {} soll geändert werden."), ("change the filesystem label on ", "", "Der Name des Laufwerks {} soll geändert werden."),
    ("check the filesystem on ", "", "Das Laufwerk {} soll auf Fehler geprüft werden."), ("repair the filesystem on ", "", "Das Laufwerk {} soll repariert werden."), ("resize the filesystem on ", "", "Die Grösse des Laufwerks {} soll geändert werden."), ("resize the encrypted device ", "", "Die Grösse des Laufwerks {} soll geändert werden."),
    ("open ", " for writing", "Das Laufwerk {} soll direkt beschrieben werden."), ("open ", " for reading", "Das Laufwerk {} soll direkt gelesen werden."), ("open ", " for benchmarking", "Die Geschwindigkeit des Laufwerks {} soll gemessen werden."), ("open ", "", "Das Laufwerk {} soll direkt gelesen werden."),
];
pub fn deuten(s: &str) -> Option<String> {
    if s == "Manage files as administrator" { return Some(t("Dateien sollen mit den Rechten des Systemverwalters bearbeitet werden.").into()) }
    let s = s.strip_prefix("Authentication is required to ")?.trim_end_matches('.'); if s.ends_with("thunderbolt devices") { return Some(t("Ein Thunderbolt-Gerät soll freigegeben werden.").into()) }
    let datei = |s: &str| s.ends_with("/etc/fstab file") || s.ends_with("/etc/crypttab file"); if datei(s) && !s.contains("referenced in") { return Some(t("Es soll geändert werden, welche Laufwerke beim Start eingebunden werden.").into()) }
    let s = s.trim_end_matches(" mounted by another user").trim_end_matches(" unlocked by another user").trim_end_matches(" referenced in the /etc/fstab file");
    LAUFWERKE.iter().find_map(|(a, e, de)| s.strip_prefix(a)?.strip_suffix(e).filter(|n| !n.trim().is_empty()).map(|n| tf(de, n.trim())))
}
/// Was ein Dienst des Systems ändern will, nach der Kennung der Aktion: Seine eigenen Sätze kommen in der Sprache des Systems, nicht in der des Benutzers, und sind schwer zu lesen
#[rustfmt::skip]
const DIENSTE: &[(&str, &str)] = &[
    ("hostname1.set-hostname", "Der Name dieses Computers soll geändert werden."), ("hostname1.set-static-hostname", "Der Name dieses Computers soll geändert werden."), ("hostname1.set-machine-info", "Der Name dieses Computers soll geändert werden."),
    ("NetworkManager.settings.modify.hostname", "Der Name dieses Computers soll geändert werden."),
    ("timedate1.set-time", "Datum und Uhrzeit sollen geändert werden."), ("timedate1.set-ntp", "Es soll geändert werden, ob sich die Uhr von selbst stellt."), ("timedate1.set-timezone", "Die Zeitzone soll geändert werden."), ("timedate1.set-local-rtc", "Es soll geändert werden, wie die Uhr im Computer läuft."),
    ("locale1.set-locale", "Die Sprache des Systems soll geändert werden."), ("locale1.set-keyboard", "Die Tastatur des Systems soll geändert werden."),
    ("systemd1.manage-units", "Ein Dienst des Systems soll gestartet, gestoppt oder geändert werden."), ("systemd1.manage-unit-files", "Es soll geändert werden, welche Dienste des Systems von selbst starten."), ("systemd1.reload-daemon", "Die Dienste des Systems sollen neu eingelesen werden."),
    ("NetworkManager.settings.modify.system", "Eine Netzwerkverbindung für alle Benutzer soll geändert werden."),
    ("login1.power-off-multiple-sessions", "Der Computer soll ausgeschaltet werden, obwohl noch jemand angemeldet ist."), ("login1.reboot-multiple-sessions", "Der Computer soll neu gestartet werden, obwohl noch jemand angemeldet ist."),
    ("login1.power-off-ignore-inhibit", "Der Computer soll ausgeschaltet werden, obwohl ein Programm das gerade verhindert."), ("login1.reboot-ignore-inhibit", "Der Computer soll neu gestartet werden, obwohl ein Programm das gerade verhindert."),
    ("fwupd.update-internal", "Die Firmware dieses Computers soll erneuert werden."), ("fwupd.update-hotplug", "Die Firmware eines angeschlossenen Geräts soll erneuert werden."),
];
pub fn dienst(aktion: &str) -> Option<String> { let a = aktion.strip_prefix("org.freedesktop.")?; DIENSTE.iter().find(|(n, _)| *n == a).map(|(_, de)| t(de).into()) }
/// Was eines unserer eigenen Programme mit Rechten gerade tun soll, aus seinem Aufruf gelesen. `None`: Der allgemeine Satz genügt
#[rustfmt::skip]
const EIGENE: &[(&str, &[&str], &str)] = &[
    ("staende", &["werk-alles"], "Beim nächsten Start wird SuisseTux zurückgesetzt. Alle persönlichen Dateien und alle früheren Stände werden gelöscht."),
    ("staende", &["probe"], "Beim nächsten Start läuft ein früherer Stand des Systems zur Probe."), ("staende", &["loeschen"], "Ein früherer Stand des Systems wird gelöscht."),
    ("staende", &["behalten"], "Der Stand, der zur Probe läuft, wird zum normalen System."), ("staende", &["anlegen"], "Vom heutigen Zustand des Systems wird ein Stand angelegt."),
    ("sprache-umstellen", &["--region"], "Die Schreibweise von Datum, Zahlen und Geld wird für das ganze System geändert."), ("sprache-umstellen", &["--masse"], "Die Masseinheiten werden für das ganze System geändert."),
    ("firewall", &["schalten", "aus"], "Die Firewall wird ausgeschaltet."), ("firewall", &["herein", "erlauben"], "Die Firewall lässt künftig alle Verbindungen von aussen herein."),
    ("benutzer", &["neu-verwalter"], "Ein neuer Benutzer „{}“ wird angelegt. Er darf das ganze System verändern."), ("benutzer", &["neu"], "Ein neuer Benutzer „{}“ wird angelegt."),
    ("benutzer", &["verwalter-an"], "Der Benutzer „{}“ darf künftig das ganze System verändern."), ("benutzer", &["verwalter-aus"], "Der Benutzer „{}“ verliert die Rechte als Verwalter."),
    ("benutzer", &["passwort"], "Das Passwort von „{}“ wird geändert."), ("benutzer", &["laufwerk"], "Für „{}“ wird ein eigenes Laufwerkspasswort eingerichtet."),
    ("benutzer", &["weg-alles"], "Der Benutzer „{}“ wird entfernt. Seine Dateien werden gelöscht."), ("benutzer", &["weg"], "Der Benutzer „{}“ wird entfernt. Seine Dateien kommen in Ihren persönlichen Ordner."),
    ("benutzer", &["auto-an"], "Der Benutzer „{}“ wird nach dem Start ohne Passwort angemeldet."),
];
pub fn eigener(worte: &[String]) -> Option<String> {
    let n = worte.first()?.strip_prefix("/usr/lib/suissetux/")?; let (_, was, de) = EIGENE.iter().find(|(p, was, _)| *p == n && worte.len() > was.len() && was.iter().zip(&worte[1..]).all(|(a, b)| a == b))?;
    if de.contains("{}") { let k = worte.get(1 + was.len()).filter(|k| !k.is_empty())?; Some(tf(de, &k.chars().filter(|c| !c.is_control()).take(40).collect::<String>())) } else { Some(t(de).into()) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn saetze() {
        let d = |s: &str| deuten(&format!("Authentication is required to {s}")); assert_eq!(d("unmount QEMU NVMe Ctrl (/dev/nvme0n1p1) mounted by another user").as_deref(), Some("Das Laufwerk QEMU NVMe Ctrl (/dev/nvme0n1p1) soll ausgehängt werden.")); assert_eq!(d("mount Stick (/dev/sdb1) referenced in the /etc/fstab file").as_deref(), Some("Das Laufwerk Stick (/dev/sdb1) soll eingebunden werden."));
        assert_eq!(d("open X.").as_deref(), Some("Das Laufwerk X soll direkt gelesen werden.")); assert_eq!(d("open X for writing").as_deref(), Some("Das Laufwerk X soll direkt beschrieben werden.")); assert!(d("modify the /etc/fstab file").is_some_and(|s| s.contains("beim Start"))); assert_eq!(d("cancel a job"), None); assert_eq!(d("mount "), None); assert_eq!(deuten("Bitte bestätigen"), None);
        for (_, _, de) in LAUFWERKE { assert!(crate::texte::bekannt(de), "{de}") }
    }
    #[test] fn dienste_des_systems() {
        assert_eq!(dienst("org.freedesktop.timedate1.set-timezone").as_deref(), Some("Die Zeitzone soll geändert werden.")); assert_eq!((dienst("org.freedesktop.timedate1"), dienst("timedate1.set-time")), (None, None));
        for (_, de) in DIENSTE { assert!(crate::texte::bekannt(de), "{de}") }
    }
    #[test] fn eigene_programme() {
        let e = |v: &[&str]| eigener(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()); for (_, _, de) in EIGENE { assert!(crate::texte::bekannt(de), "{de}") }
        assert!(e(&["/usr/lib/suissetux/staende", "werk-alles"]).unwrap().contains("gelöscht")); assert!(e(&["/usr/lib/suissetux/staende", "probe", "3"]).unwrap().contains("Probe")); assert!(e(&["/usr/lib/suissetux/staende", "weiter"]).is_none());
        assert_eq!(e(&["/usr/lib/suissetux/benutzer", "neu-verwalter", "mia"]).as_deref(), Some("Ein neuer Benutzer „mia“ wird angelegt. Er darf das ganze System verändern.")); assert!(e(&["/usr/lib/suissetux/benutzer", "neu"]).is_none() && e(&["/home/x/staende", "werk-alles"]).is_none() && e(&["/usr/lib/suissetux/firewall", "schalten", "an"]).is_none());
    }
}
