// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// startbild-ende: beendet das Startbild erst, wenn die grafische Oberfläche den Bildschirm übernommen hat. Bis dahin hält Plymouth sein letztes Bild,
// so gibt es keine schwarze Lücke. Kommt keine Oberfläche (Fehler, Start ohne Grafik), verschwindet das Startbild und die Konsole wird frei.
// SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, process::Command, thread::sleep, time::{Duration, Instant}};
/// KWin im installierten System, sway auf dem Installationsmedium
const OBERFLAECHEN: &[&str] = &["kwin_wayland", "sway"];
fn laeuft() -> bool {
    fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| fs::read_to_string(e.path().join("comm")).is_ok_and(|c| OBERFLAECHEN.contains(&c.trim())))
}
/// Mindestens einer der beiden Dienste läuft oder startet noch
fn aktiv() -> bool { ["display-manager.service", "suissetux-installer.service"].iter().any(|d| dienst(d)) }
fn dienst(d: &str) -> bool { Command::new("systemctl").args(["--quiet", "is-active", d]).status().is_ok_and(|s| s.success()) }
fn main() {
    let start = Instant::now(); let mut da = false;
    while start.elapsed() < Duration::from_secs(20) && aktiv() { if laeuft() { da = true; break } sleep(Duration::from_millis(250)); }
    // Die Oberfläche braucht nach ihrem Start noch einen Moment bis zum ersten Bild; länger warten schadet nicht
    if da { sleep(Duration::from_secs(4)); }
    let mut b = Command::new("plymouth"); b.arg("quit"); if da { b.arg("--retain-splash"); }
    let _ = b.status();
}
