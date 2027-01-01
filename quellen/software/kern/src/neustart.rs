// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ist ein Neustart nötig? Ohne eigenes Merkbuch: Wurde eines dieser Pakete seit dem Start neu ausgepackt, läuft noch die alte Fassung.
//! So zählen auch Updates, die Debian im Hintergrund einspielt.
use std::{path::Path, time::{Duration, SystemTime, UNIX_EPOCH}};

const WICHTIG: &[&str] = &["libc6", "systemd", "udev", "dbus-broker", "dbus", "cryptsetup-bin", "dracut", "firmware-linux", "firmware-amd-graphics", "firmware-misc-nonfree", "amd64-microcode", "intel-microcode", "grub-efi-amd64-signed", "shim-signed", "plymouth", "libssl3t64", "sddm", "kwin-wayland", "libkwin6", "libgl1-mesa-dri", "mesa-vulkan-drivers", "suissetux-desktop", "suissetux-rahmen", "suissetux-snap", "suissetux-boot", "pipewire", "network-manager"];

pub fn braucht(paket: &str) -> bool {
    if paket.contains(':') { return false }
    WICHTIG.contains(&paket) || paket == "nvidia-driver" || paket.starts_with("nvidia-kernel-") || paket.strip_prefix("linux-image-").is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_digit))
}

/// Zeitpunkt des Systemstarts
pub fn start(stat: &str) -> Option<SystemTime> {
    stat.lines().find_map(|z| z.strip_prefix("btime ")).and_then(|s| s.trim().parse().ok()).map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

pub fn offen_in(info: &Path, seit: SystemTime) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(info).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().into_string().ok()?;
        // Pakete mit mehreren Architekturen heissen hier „name:amd64.list“
        let p = n.strip_suffix(".list")?;
        let p = p.strip_suffix(":amd64").unwrap_or(p);
        (braucht(p) && e.metadata().ok()?.modified().ok()? > seit).then(|| p.to_string())
    }).collect();
    v.sort();
    v
}

pub fn offen() -> Vec<String> {
    let Some(seit) = std::fs::read_to_string("/proc/stat").ok().as_deref().and_then(start) else { return Vec::new() };
    offen_in(Path::new("/var/lib/dpkg/info"), seit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auswahl() {
        assert!(braucht("linux-image-7.3.8+deb13-amd64") && braucht("nvidia-driver") && braucht("libc6"));
        assert!(!braucht("linux-image-amd64") && !braucht("firefox") && !braucht("libc6:i386"));
        assert_eq!(start("cpu 1\nbtime 1700000000\n"), Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000)));
    }
    #[test]
    fn nur_seit_dem_start() {
        let d = std::env::temp_dir().join(format!("suisoftware-neustart-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["libc6:amd64.list", "libc6:i386.list", "firefox.list", "linux-image-7.3.8+deb13-amd64.list"] { std::fs::write(d.join(n), "").unwrap() }
        let jetzt = SystemTime::now();
        assert_eq!(offen_in(&d, jetzt - Duration::from_secs(60)), ["libc6", "linux-image-7.3.8+deb13-amd64"]);
        assert!(offen_in(&d, jetzt + Duration::from_secs(60)).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
