// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! konsole: gibt dem Kernel die Textkonsole zurück, sobald das Startbild steht.
//!
//! Debians Kernel räumt den Bildschirm für seine Textkonsole schon beim Aufwachen schwarz, gut eine Sekunde bevor das Startbild da ist. Darum startet er mit
//! `fbcon=map:1`: Die Textkonsole wartet, und das Bild von GRUB bleibt stehen. Dieses Programm weist sie danach dem Bildschirm zu. Gebraucht wird sie für Strg+Alt+F3,
//! für die Notfallkonsole und für das Laufwerkspasswort, falls das Startbild einmal nicht läuft. Darum gilt: lieber zu früh als nie.
//! udev startet es für jeden neuen Bildspeicher (61-suissetux-startbild.rules), im Startabbild und im laufenden System: Übernimmt der richtige Treiber, ist die Zuordnung weg.
//! SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, os::fd::AsRawFd, path::Path, process::ExitCode, thread::sleep, time::{Duration, Instant}};

const KDGETMODE: libc::c_ulong = 0x4B3B; const KD_GRAPHICS: libc::c_int = 1; const FBIOPUT_CON2FBMAP: libc::c_ulong = 0x4610;
/// So lange darf das Startbild brauchen; danach kommt die Textkonsole auf jeden Fall
const LAENGSTENS: Duration = Duration::from_secs(8);
/// Kein Startbild unterwegs: nur kurz warten, es könnte eben erst anlaufen
const OHNE_BILD: Duration = Duration::from_millis(700);

fn zurueckgehalten(zeile: &str) -> bool { zeile.split_ascii_whitespace().any(|a| a == "fbcon=map:1") }
/// Kleinste Nummer unter den Bildspeichern („fb0“)
fn speicher(namen: impl Iterator<Item = String>) -> Option<u32> { namen.filter_map(|n| n.strip_prefix("fb")?.parse().ok()).min() }
fn eintraege(p: &str) -> impl Iterator<Item = String> { fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()) }
/// Ist schon eine echte Textkonsole da? „(S) dummy device“ ist die leere, die der Kernel bis dahin benutzt
fn verbunden(wurzel: &Path) -> bool {
    fs::read_dir(wurzel).into_iter().flatten().flatten().any(|e| { let l = |n: &str| fs::read_to_string(e.path().join(n)).unwrap_or_default(); l("bind").trim() == "1" && l("name").contains("frame buffer") })
}
/// Zeichnet gerade ein Programm selbst auf den Bildschirm? Dann ändert die Zuordnung nichts am Bild
fn grafik() -> bool { let mut m: libc::c_int = 0; fs::File::open("/dev/tty0").is_ok_and(|f| unsafe { libc::ioctl(f.as_raw_fd(), KDGETMODE, &mut m) } == 0) && m == KD_GRAPHICS }
/// Fertig gewartet?
fn jetzt(vergangen: Duration, grafik: bool, startbild: bool) -> bool { grafik || vergangen >= LAENGSTENS || !startbild && vergangen >= OHNE_BILD }
fn zuweisen() -> Option<()> {
    let n = speicher(eintraege("/sys/class/graphics"))?; let f = fs::File::open(format!("/dev/fb{n}")).ok()?;
    // Die erste Konsole genügt: Ist noch keine verbunden, übernimmt der Kernel alle
    let w: [u32; 2] = [1, n]; (unsafe { libc::ioctl(f.as_raw_fd(), FBIOPUT_CON2FBMAP, w.as_ptr()) } == 0).then_some(())
}
fn main() -> ExitCode {
    if !zurueckgehalten(&fs::read_to_string("/proc/cmdline").unwrap_or_default()) { return ExitCode::SUCCESS }
    let (start, vt) = (Instant::now(), Path::new("/sys/class/vtconsole"));
    // Zweimal hintereinander verbunden: Der Treiber der Grafikkarte kann den Bildspeicher gerade auswechseln
    let mut ruhig = 0;
    while start.elapsed() < LAENGSTENS * 2 {
        if verbunden(vt) { ruhig += 1; if ruhig == 2 { return ExitCode::SUCCESS } } else { ruhig = 0; if jetzt(start.elapsed(), grafik(), Path::new("/run/plymouth/pid").exists()) { let _ = zuweisen(); } }
        sleep(Duration::from_millis(if ruhig > 0 { 400 } else { 50 }));
    }
    eprintln!("Die Textkonsole liess sich keinem Bildschirm zuweisen."); ExitCode::FAILURE
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn angabe_des_kernels() { assert!(zurueckgehalten("quiet splash fbcon=map:1 x=1\n")); for z in ["quiet splash", "fbcon=map:10", "fbcon=map:0", "xfbcon=map:1", ""] { assert!(!zurueckgehalten(z), "{z}") } }
    #[test] fn bildspeicher() { let n = |l: &[&str]| speicher(l.iter().map(|s| (*s).to_owned())); assert_eq!(n(&["fbcon", "fb1", "fb0"]), Some(0)); assert_eq!(n(&["fbcon", "fb12"]), Some(12)); assert_eq!(n(&["fbcon"]), None); }
    /// Mit Startbild warten, ohne Startbild fast sofort, nach Ablauf der Zeit immer
    #[test] fn wartezeit() {
        let ms = Duration::from_millis; assert!(!jetzt(ms(0), false, false) && jetzt(ms(700), false, false)); assert!(!jetzt(ms(7900), false, true) && jetzt(ms(8000), false, true)); assert!(jetzt(ms(0), true, true));
    }
    #[test] fn konsole_erkennen() {
        let o = std::env::temp_dir().join(format!("sx-konsole-{}", std::process::id())); let _ = fs::remove_dir_all(&o); let l = |n: &str, name: &str, b: &str| { let p = o.join(n); fs::create_dir_all(&p).unwrap(); fs::write(p.join("name"), name).unwrap(); fs::write(p.join("bind"), b).unwrap() };
        assert!(!verbunden(&o)); l("vtcon0", "(S) dummy device\n", "1\n"); assert!(!verbunden(&o)); l("vtcon1", "(M) frame buffer device\n", "0\n"); assert!(!verbunden(&o)); l("vtcon1", "(M) frame buffer device\n", "1\n"); assert!(verbunden(&o)); fs::remove_dir_all(&o).unwrap();
    }
}
