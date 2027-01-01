// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// notkernel [zeigen]: hält den Notkernel aktuell. Hauptkernel ist der aus den Backports; daneben bleibt immer der Kernel von Trixie installiert, falls der neue nicht startet.
// Debian hat für ihn kein mitlaufendes Paket, sobald `linux-image-amd64` aus den Backports kommt. Darum steht sein Name hier nirgends fest: Er kommt aus der Paketliste.
//   zeigen   nennt nur die Pakete (für den Installer)
//   (nichts) richtet sie ein, wenn sie fehlen, und entfernt danach den vorherigen Notkernel. Aufruf durch Sui-Software und nach den nächtlichen Sicherheitsupdates
// Es bleibt immer genau einer: Zwei nebeneinander ergäben im Bootmenü zweimal „mit älterem Kernel“. Entfernt wird der vorherige erst, wenn der neue startklar ist.
use std::{path::Path, process::{Command, ExitCode}};

fn text(p: &str, a: &[&str]) -> String { Command::new(p).args(a).env("LC_ALL", "C.UTF-8").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
fn zahlen(v: &str) -> Vec<u64> { v.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect() }
/// Aus `apt-cache show linux-image-amd64`: der neuste Kernel, der nicht aus den Backports stammt („6.12.117+deb13-amd64“)
fn stabil(t: &str) -> Option<String> {
    t.split("\n\n").filter_map(|e| {
        let feld = |n: &str| e.lines().find_map(|z| z.strip_prefix(n)); let v = feld("Version: ")?; if v.contains("~bpo") { return None }
        let k = feld("Depends: ")?.split(',').find_map(|d| d.split_whitespace().next()?.strip_prefix("linux-image-").filter(|k| k.starts_with(|c: char| c.is_ascii_digit())))?; Some((zahlen(v), k.to_owned()))
    }).max().map(|(_, k)| k)
}
/// Installierte Kernel: „7.3.8+deb13-amd64“
fn installiert(t: &str) -> Vec<String> { t.lines().filter_map(|z| z.strip_prefix("ii ")).filter_map(|n| n.trim().split(':').next()?.strip_prefix("linux-image-").filter(|k| k.starts_with(|c: char| c.is_ascii_digit())).map(str::to_owned)).collect() }
/// Frühere Notkernel: dieselbe Reihe (6.12) wie der neue, aber nicht der neue selbst und nicht der laufende
fn ueberholt<'a>(da: &'a [String], neu: &str, laeuft: &str) -> Vec<&'a String> { let r = |k: &str| zahlen(k).into_iter().take(2).collect::<Vec<_>>(); da.iter().filter(|k| k.as_str() != neu && k.as_str() != laeuft && r(k) == r(neu)).collect() }
/// Was apt beim Entfernen dieser Fassung mitnähme (`apt-get -s`). Gehört etwas davon nicht dazu, bleibt alles, wie es ist
fn nur_diese(simuliert: &str, fassung: &str) -> bool {
    let weg: Vec<&str> = simuliert.lines().filter_map(|z| z.strip_prefix("Remv ").or_else(|| z.strip_prefix("Purg "))).map(|z| z.split(' ').next().unwrap_or("")).collect();
    !weg.is_empty() && weg.iter().all(|p| p.starts_with("linux-") && p.contains(&format!("-{fassung}"))) && !simuliert.lines().any(|z| z.starts_with("Inst "))
}
/// Liegt alles da, was er zum Starten braucht, und steht er im Bootmenü? Mit NVIDIA-Karte gehört auch deren Modul dazu, wenn der bisherige es hatte
fn startklar(boot: &Path, module: &Path, neu: &str, alt: &str) -> bool {
    let da = |d: &str| boot.join(format!("{d}-{neu}")).metadata().is_ok_and(|m| m.len() > 1 << 20); let nvidia = |k: &str| std::fs::read_dir(module.join(k).join("updates/dkms")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("nvidia.ko"));
    da("vmlinuz") && da("initrd.img") && std::fs::read_to_string(boot.join("grub/grub.cfg")).is_ok_and(|t| t.contains(&format!("vmlinuz-{neu} "))) && (nvidia(neu) || !nvidia(alt))
}
fn entfernen(k: &str) {
    let da = text("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}${Package}\n", "linux-*"]); let gleich = k.trim_end_matches(|c: char| c != '-').trim_end_matches('-');
    // Kopfdateien und Bauhilfen derselben Fassung gehen mit, sonst sammeln sie sich an
    let p: Vec<String> = da.lines().filter_map(|z| z.strip_prefix("ii ")).map(|n| n.trim().split(':').next().unwrap_or("").to_owned()).filter(|n| n.ends_with(k) || n.ends_with(&format!("{gleich}-common")) || *n == format!("linux-kbuild-{gleich}")).collect(); if p.is_empty() { return }
    let s = Command::new("apt-get").args(["-s", "-q", "purge", "--"]).args(&p).env("LC_ALL", "C.UTF-8").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    if !nur_diese(&s, gleich) { eprintln!("Vorheriger Notkernel {k} bleibt: apt nähme noch anderes mit"); return }
    let r = Command::new("apt-get").args(["-y", "-q", "-o", "DPkg::Lock::Timeout=900", "purge", "--"]).args(&p).env("DEBIAN_FRONTEND", "noninteractive").env("LC_ALL", "C.UTF-8").stdin(std::process::Stdio::null()).status();
    if r.is_ok_and(|s| s.success()) { println!("Vorheriger Notkernel {k} entfernt") } else { eprintln!("Vorheriger Notkernel {k} liess sich nicht entfernen") }
}
/// Hat jemand Winetricks schon benutzt? Dann liegt sein Zwischenlager im persönlichen Ordner
fn benutzt(heime: &Path) -> bool { std::fs::read_dir(heime).into_iter().flatten().flatten().any(|h| [".cache/winetricks", ".local/share/wineprefixes"].iter().any(|o| h.path().join(o).exists())) }
/// Bis zur dreizehnten ISO kam Winetricks mit. Steam und Proton brauchen es nicht, darum geht es einmal weg, ausser jemand verwendet es. Wer es später selbst installiert, behält es
fn winetricks() {
    let merk = Path::new("/var/lib/suissetux/winetricks-geprueft"); if merk.exists() { return }
    if text("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}", "winetricks"]).trim() == "ii" && !benutzt(Path::new("/home")) && !Command::new("apt-get").args(["-y", "-q", "-o", "DPkg::Lock::Timeout=900", "remove", "--", "winetricks"]).env("DEBIAN_FRONTEND", "noninteractive").stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) { return }
    let _ = std::fs::create_dir_all("/var/lib/suissetux").and_then(|()| std::fs::write(merk, ""));
}

fn main() -> ExitCode {
    let Some(k) = stabil(&text("apt-cache", &["show", "--", "linux-image-amd64"])) else { eprintln!("Notkernel: in den Paketlisten nicht gefunden"); return ExitCode::from(2) };
    let liste = || text("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}${Package}\n", "linux-image-*", "linux-headers-*", "dkms"]);
    // Kopfdateien nur, wenn auf diesem Computer Kernelmodule entstehen (NVIDIA)
    let da = liste(); let dkms = da.lines().any(|z| z == "ii dkms"); let mut p = vec![format!("linux-image-{k}")]; if dkms || std::env::args().any(|a| a == "--kopfdateien") { p.push(format!("linux-headers-{k}")) }
    if std::env::args().nth(1).as_deref() == Some("zeigen") { println!("{}", p.join("\n")); return ExitCode::SUCCESS }
    if p.iter().any(|x| !da.lines().any(|z| z == format!("ii {x}"))) {
        let r = Command::new("apt-get").args(["-y", "-q", "-o", "DPkg::Lock::Timeout=900", "-o", "APT::Install-Recommends=false", "-o", "APT::Get::Remove=false", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "install", "--"]).args(&p).env("DEBIAN_FRONTEND", "noninteractive").env("LC_ALL", "C.UTF-8").status();
        if !r.is_ok_and(|s| s.success()) { eprintln!("Notkernel {k} liess sich nicht einrichten"); return ExitCode::FAILURE } println!("Notkernel {k} eingerichtet");
    }
    let laeuft = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default(); let da = installiert(&liste());
    for alt in ueberholt(&da, &k, laeuft.trim()) { if startklar(Path::new("/boot"), Path::new("/usr/lib/modules"), &k, alt) { entfernen(alt) } else { eprintln!("Vorheriger Notkernel {alt} bleibt: Der neue ist noch nicht startklar") } }
    winetricks();
    ExitCode::SUCCESS
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn aus_der_paketliste() {
        let t = "Package: linux-image-amd64\nVersion: 7.3.8-1~bpo13+1\nDepends: linux-base-amd64 (= 7.3.8-1~bpo13+1), linux-image-7.3.8+deb13-amd64 (= 7.3.8-1~bpo13+1)\n\nPackage: linux-image-amd64\nVersion: 6.12.107-1\nDepends: linux-image-6.12.107+deb13-amd64 (= 6.12.107-1)\n\nPackage: linux-image-amd64\nVersion: 6.12.117-1\nDepends: linux-image-6.12.117+deb13-amd64 (= 6.12.117-1)\n";
        assert_eq!(stabil(t).as_deref(), Some("6.12.117+deb13-amd64")); assert_eq!(stabil(""), None);
    }
    #[test] fn winetricks_nur_unbenutzt() { let o = std::env::temp_dir().join(format!("sx-wt-{}", std::process::id())); std::fs::create_dir_all(o.join("a/.cache")).unwrap(); assert!(!benutzt(&o) && !benutzt(&o.join("nichts"))); std::fs::create_dir(o.join("a/.cache/winetricks")).unwrap(); assert!(benutzt(&o)); std::fs::remove_dir_all(&o).unwrap() }
    #[test] fn vorherige() {
        let da = installiert("ii linux-image-6.12.107+deb13-amd64\nii linux-image-6.12.117+deb13-amd64\nii linux-image-7.3.8+deb13-amd64\nii linux-image-amd64\nrc linux-image-6.12.90+deb13-amd64\n"); assert_eq!(da.len(), 3);
        assert_eq!(ueberholt(&da, "6.12.117+deb13-amd64", "7.3.8+deb13-amd64"), ["6.12.107+deb13-amd64"]); assert!(ueberholt(&da, "6.12.117+deb13-amd64", "6.12.107+deb13-amd64").is_empty());
    }
    #[test] fn nur_diese_fassung() {
        let g = "Purg linux-headers-6.12.123+deb13-amd64 [6.12.123-1]\nPurg linux-headers-6.12.123+deb13-common [6.12.123-1]\nPurg linux-image-6.12.123+deb13-amd64 [6.12.123-1]\nPurg linux-kbuild-6.12.123+deb13 [6.12.123-1]\n";
        assert!(nur_diese(g, "6.12.123+deb13") && !nur_diese(g, "6.12.124+deb13") && !nur_diese("", "6.12.123+deb13")); for z in ["Remv linux-image-amd64 [7.3.8]\n", "Purg nvidia-open [1]\n", "Inst linux-image-6.12.123+deb13-amd64 (1)\n"] { assert!(!nur_diese(&format!("{g}{z}"), "6.12.123+deb13"), "{z}") }
    }
    #[test] fn erst_wenn_der_neue_startet() {
        let o = std::env::temp_dir().join(format!("sx-nk-{}", std::process::id())); let (b, m) = (o.join("boot"), o.join("module")); let (neu, alt) = ("6.12.124+deb13-amd64", "6.12.123+deb13-amd64"); std::fs::create_dir_all(b.join("grub")).unwrap(); let gross = vec![1u8; (1 << 20) + 1];
        assert!(!startklar(&b, &m, neu, alt)); std::fs::write(b.join(format!("vmlinuz-{neu}")), &gross).unwrap(); std::fs::write(b.join(format!("initrd.img-{neu}")), "halb").unwrap(); std::fs::write(b.join("grub/grub.cfg"), format!("\tlinux\t/vmlinuz-{neu} root=x\n")).unwrap(); assert!(!startklar(&b, &m, neu, alt));
        std::fs::write(b.join(format!("initrd.img-{neu}")), &gross).unwrap(); assert!(startklar(&b, &m, neu, alt)); for k in [alt, neu] { assert_eq!(startklar(&b, &m, neu, alt), k == alt); let d = m.join(k).join("updates/dkms"); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("nvidia.ko.xz"), "").unwrap(); } assert!(startklar(&b, &m, neu, alt)); std::fs::write(b.join("grub/grub.cfg"), "").unwrap(); assert!(!startklar(&b, &m, neu, alt)); std::fs::remove_dir_all(&o).unwrap();
    }
}
