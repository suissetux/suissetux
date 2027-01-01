// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bekannte Linux-Systeme: wie sie heissen, woran man sie erkennt und welches Logo dazugehört. Der Dienst erkennt damit, was auf einem Laufwerk liegt,
//! die Oberfläche wählt damit das Logo. Ein neues System braucht nur eine Zeile in `ALLE`.

#[derive(Debug, PartialEq, Eq)]
pub struct Distro {
    pub name: &'static str,
    /// Wortanfänge in Kleinbuchstaben, so wie `glatt` sie liefert: Name, `ID` aus os-release, Ordner auf der EFI-Partition
    pub kennungen: &'static [&'static str],
    /// Datei in `oberflaeche/ui/bilder/distro` ohne Endung; leer: Es gibt kein Logo, das wir weitergeben dürfen, dann erscheint der allgemeine Pinguin
    pub logo: &'static str,
    /// Systeme, unter deren Namen auch dieses seine Startdateien ablegt
    pub erbt: &'static [&'static str],
}
const fn d(name: &'static str, kennungen: &'static [&'static str], logo: &'static str, erbt: &'static [&'static str]) -> Distro { Distro { name, kennungen, logo, erbt } }
const U: &[&str] = &["Ubuntu"];
const DU: &[&str] = &["Debian", "Ubuntu"];
const F: &[&str] = &["Fedora Linux"];
const RH: &[&str] = &["Red Hat Enterprise Linux", "CentOS"];
const A: &[&str] = &["Arch Linux"];

pub static ALLE: &[Distro] = &[
    d("SuisseTux", &["suissetux"], "", DU),
    d("Ubuntu", &["ubuntu"], "", &[]), d("Kubuntu", &["kubuntu"], "", U), d("Xubuntu", &["xubuntu"], "", U), d("Lubuntu", &["lubuntu"], "", U), d("Edubuntu", &["edubuntu"], "", U),
    d("Linux Mint", &["linux mint", "linuxmint", "mint", "lmde"], "", DU), d("Zorin OS", &["zorin"], "", U), d("elementary OS", &["elementary"], "", U), d("Pop!_OS", &["pop"], "", U),
    d("KDE neon", &["kde neon", "neon"], "", U), d("TUXEDO OS", &["tuxedo"], "", U), d("Rhino Linux", &["rhino"], "", U), d("Bodhi Linux", &["bodhi"], "", U), d("Linux Lite", &["linux lite", "linuxlite"], "", U), d("AnduinOS", &["anduinos"], "", U), d("Trisquel", &["trisquel"], "", U), d("Voyager", &["voyager"], "", DU), d("Feren OS", &["feren"], "", U),
    d("Debian", &["debian"], "debian", &[]), d("Kali Linux", &["kali"], "", &["Debian"]), d("Parrot OS", &["parrot"], "", &["Debian"]), d("MX Linux", &["mx"], "", &["Debian"]), d("antiX", &["antix"], "", &["Debian"]), d("deepin", &["deepin", "uos"], "", &["Debian"]), d("Devuan", &["devuan"], "", &["Debian"]), d("PureOS", &["pureos"], "", &["Debian"]), d("Tails", &["tails"], "", &["Debian"]),
    d("Q4OS", &["q4os"], "", &["Debian"]), d("SparkyLinux", &["sparky", "sparkylinux"], "", &["Debian"]), d("siduction", &["siduction"], "", &["Debian"]), d("PikaOS", &["pika", "pikaos"], "", &["Debian"]), d("Vanilla OS", &["vanilla", "abroot"], "", DU), d("Raspberry Pi OS", &["raspberry pi os", "raspbian"], "", &["Debian"]), d("Proxmox VE", &["proxmox"], "", &["Debian"]), d("Qubes OS", &["qubes"], "", &[]),
    d("Fedora Linux", &["fedora"], "", &[]), d("Nobara Linux", &["nobara"], "", F), d("Bazzite", &["bazzite"], "", F), d("Bluefin", &["bluefin"], "", F), d("Aurora", &["aurora"], "", F), d("Ultramarine Linux", &["ultramarine"], "", F),
    d("Red Hat Enterprise Linux", &["red hat", "redhat", "rhel"], "", &["CentOS"]), d("Rocky Linux", &["rocky"], "", RH), d("AlmaLinux", &["almalinux", "alma"], "", RH), d("CentOS", &["centos"], "", &["Red Hat Enterprise Linux"]), d("Oracle Linux", &["oracle"], "", RH),
    d("openSUSE", &["opensuse", "suse", "gecko"], "", &[]), d("SUSE Linux Enterprise", &["suse linux enterprise", "sles", "sled", "sle"], "", &["openSUSE"]),
    d("Arch Linux", &["arch", "archlinux"], "", &[]), d("Manjaro", &["manjaro"], "", A), d("CachyOS", &["cachyos", "linux cachyos"], "", A), d("EndeavourOS", &["endeavouros", "endeavour"], "", A), d("Garuda Linux", &["garuda"], "", A), d("Artix Linux", &["artix"], "", A), d("ArcoLinux", &["arcolinux"], "", A), d("BigLinux", &["biglinux"], "", &["Arch Linux", "Manjaro"]), d("SteamOS", &["steamos", "steam os"], "", A), d("BlackArch", &["blackarch"], "", A), d("Omarchy", &["omarchy"], "", A),
    d("NixOS", &["nixos"], "", &[]), d("Gentoo", &["gentoo"], "", &[]), d("Void", &["void"], "", &[]), d("Slackware", &["slackware"], "", &[]), d("Solus", &["solus", "com solus project"], "", &[]), d("Alpine Linux", &["alpine"], "", &[]), d("Mageia", &["mageia"], "", &[]), d("OpenMandriva", &["openmandriva"], "", &[]), d("PCLinuxOS", &["pclinuxos"], "", &[]), d("Clear Linux", &["clear linux", "org clearlinux"], "", &[]), d("Guix", &["guix", "gnu guix"], "", &[]), d("ALT Linux", &["alt linux", "altlinux"], "", &[]), d("Chimera Linux", &["chimera"], "", &[]), d("Calculate Linux", &["calculate"], "", &["Gentoo"]),
];
/// Klein geschrieben, Satzzeichen als Leerzeichen: „Pop!_OS-1a2b“ → „pop os 1a2b“
fn glatt(s: &str) -> String { s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") }
/// Das System, mit dessen Namen dieser Text beginnt: „Linux Mint 27“, „ubuntu“, „MX23“. Es gilt der längste Treffer.
pub fn distro(text: &str) -> Option<&'static Distro> {
    let t = glatt(text);
    ALLE.iter().flat_map(|d| d.kennungen.iter().map(move |k| (d, *k))).filter(|(_, k)| t.strip_prefix(k).is_some_and(|r| r.chars().next().is_none_or(|c| c == ' ' || c.is_ascii_digit()))).max_by_key(|(_, k)| k.len()).map(|x| x.0)
}
impl Distro {
    /// Gehört auch zu diesem System, was unter dem anderen Namen abgelegt ist?
    pub fn deckt(&self, andere: &Distro) -> bool { self == andere || self.erbt.contains(&andere.name) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn erkannt() {
        for (t, n) in [("SuisseTux 13", "SuisseTux"), ("Ubuntu 26.04 LTS", "Ubuntu"), ("Linux Mint 27", "Linux Mint"), ("LMDE 7 (gigi)", "Linux Mint"), ("Pop!_OS 24.04 LTS", "Pop!_OS"), ("Pop_OS-0a1b", "Pop!_OS"), ("Debian GNU/Linux 13 (trixie)", "Debian"), ("MX23.4", "MX Linux"), ("MX 25", "MX Linux"), ("openSUSE Tumbleweed", "openSUSE"), ("SUSE Linux Enterprise Server 16", "SUSE Linux Enterprise"), ("archlinux", "Arch Linux"), ("Arch Linux", "Arch Linux"), ("ArcoLinux", "ArcoLinux"), ("Linux Cachyos Lts", "CachyOS"), ("Red Hat Enterprise Linux 10", "Red Hat Enterprise Linux"), ("redhat", "Red Hat Enterprise Linux"), ("NixOS-boot", "NixOS"), ("com.solus-project.current", "Solus"), ("steamos", "SteamOS"), ("Bazzite 43", "Bazzite"), ("KDE neon User Edition", "KDE neon"), ("elementary OS 8", "elementary OS")] { assert_eq!(distro(t).map(|d| d.name), Some(n), "{t}") }
        for t in ["", "Linux", "GRUB", "BOOT", "Architekt", "Mintgrün", "UEFI Firmware Settings", "tools", "Windows 11", "altes Laufwerk", "popcorn"] { assert_eq!(distro(t), None, "{t}") }
    }
    #[test] fn tabelle() {
        for (i, d) in ALLE.iter().enumerate() {
            assert!(ALLE[..i].iter().all(|x| x.name != d.name), "{} doppelt", d.name); assert_eq!(distro(d.name), Some(d), "{}", d.name);
            for k in d.kennungen { assert_eq!(glatt(k), *k); assert_eq!(ALLE.iter().filter(|x| x.kennungen.contains(k)).count(), 1, "{k}") }
            for e in d.erbt { assert!(ALLE.iter().any(|x| x.name == *e), "{}: {e}", d.name) }
        }
        let n = |t| distro(t).unwrap(); assert!(n("Zorin").deckt(n("ubuntu")) && !n("ubuntu").deckt(n("Zorin")) && n("SuisseTux").deckt(n("ubuntu")) && n("SuisseTux").deckt(n("Debian")));
    }
}
