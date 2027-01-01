// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Pakete, deren Verlust den Start, die Anmeldung, das Netz oder den Desktop kostet. Der Dienst entfernt sie nie.
//! Abhängigkeiten müssen hier nicht stehen: Fällt eine weg, fällt in der Simulation auch das Paket weg, das sie braucht.
use crate::auftrag::Plan;

pub use entfernbar::fest;
use entfernbar::{FEST, MIT_ERSATZ};

/// Namen der Entfernungen, die nicht sein dürfen. `kern`: Ausgabe von `uname -r`
pub fn verletzt(plan: &Plan, kern: &str) -> Vec<String> {
    let kommt = |anfang: &str| plan.neu.iter().chain(&plan.hoch).any(|p| p.name.starts_with(anfang) && !p.name.contains(':'));
    plan.weg.iter().map(|p| p.name.as_str()).filter(|n| {
        // Fremde Architektur (i386) trägt das System nicht
        if n.contains(':') { return false }
        if FEST.contains(n) || n.starts_with("suissetux-") { return true }
        if !kern.is_empty() && n.starts_with("linux-image-") && n.ends_with(kern) { return true }
        MIT_ERSATZ.iter().find(|a| n.starts_with(**a)).is_some_and(|a| !kommt(a))
    }).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auftrag::Posten;
    fn p(n: &str) -> Posten { Posten { name: n.into(), ..Default::default() } }
    fn plan(weg: &[&str], neu: &[&str]) -> Plan { Plan { weg: weg.iter().map(|n| p(n)).collect(), neu: neu.iter().map(|n| p(n)).collect(), ..Default::default() } }
    const K: &str = "7.3.8+deb13-amd64";
    #[test]
    fn start_anmeldung_desktop() {
        for n in ["sddm", "kwin-wayland", "suissetux-desktop", "grub-efi-amd64", "linux-image-7.3.8+deb13-amd64", "sudo", "nvidia-driver", "nvidia-open", "linux-image-amd64"] { assert_eq!(verletzt(&plan(&[n], &[]), K), [n]); }
        assert!(verletzt(&plan(&["vlc", "suicalendar", "libc6:i386", "linux-image-6.12.107+deb13-amd64", "linux-headers-6.12.107+deb13-amd64", "firefox"], &[]), K).is_empty());
    }
    #[test]
    fn mit_nachfolger() {
        assert!(verletzt(&plan(&["nvidia-kernel-open-dkms"], &["nvidia-kernel-dkms"]), K).is_empty());
        assert_eq!(verletzt(&plan(&["nvidia-driver"], &["nvidia-settings"]), K).len(), 1);
    }
}
