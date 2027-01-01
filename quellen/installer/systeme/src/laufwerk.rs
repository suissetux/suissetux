// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Laufwerke ansehen: was darauf liegt und welche anderen Systeme sich vom Bootmenü aus starten lassen. Hängt nur lesend ein und schreibt nichts.
use crate::{Spur, drin, endung};
use protokoll::{Anderes, Distro, System, SystemArt, distro};
use serde_json::Value;
use std::process::{Command, Stdio};

/// Belegter Platz (falls lesbar) und Systeme eines Laufwerks
pub type Merk = (Option<u64>, Vec<System>);

/// Programm mit festen Argumenten, leerer Umgebung und ohne Shell; `None`, wenn es scheitert
fn lauf(a: &[&str]) -> Option<String> {
    let o = Command::new(a[0]).args(&a[1..]).env_clear().env("PATH", "/usr/sbin:/usr/bin").env("LC_ALL", "C.UTF-8").current_dir("/").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
pub fn kinder(v: &Value) -> &[Value] { v["children"].as_array().map_or(&[], Vec::as_slice) }
pub fn zahl(v: &Value, n: &str) -> u64 { v[n].as_u64().or_else(|| v[n].as_str()?.parse().ok()).unwrap_or(0) }
pub fn text(v: &Value, n: &str) -> String { v[n].as_str().unwrap_or("").trim().to_owned() }
/// Sieht nach, was auf dem Laufwerk liegt. Hängt streng nur lesend ein, ohne das Journal nachzuspielen.
pub fn untersuche(d: &Value) -> Merk {
    let mut belegt = 0; let mut unklar = false; let mut spuren = vec![]; let mut teile = vec![]; blaetter(d, &mut teile);
    for t in teile {
        let pfad = text(t, "path"); let wurzel = text(t, "parttype").eq_ignore_ascii_case(LINUX_WURZEL);
        match text(t, "fstype").as_str() {
            "crypto_LUKS" => { if text(t, "partlabel") == "SuisseTux" { spuren.push(Spur::Kennung("SuisseTux".into())) } spuren.push(Spur::Luks { wurzel }); unklar = true }
            "BitLocker" => { spuren.push(Spur::BitLocker); unklar = true }
            "LVM2_member" => { spuren.push(Spur::Verbund); spuren.extend(crate::lvm(&pfad)); unklar = true }
            "linux_raid_member" | "zfs_member" => { spuren.push(Spur::Verbund); unklar = true }
            "apfs" | "hfsplus" => { spuren.push(Spur::Mac); unklar = true }
            fs @ ("ext2" | "ext3" | "ext4" | "btrfs" | "xfs" | "ntfs" | "vfat" | "exfat" | "f2fs") => match nachsehen(&pfad, fs) { Some((b, s)) => { belegt += b; spuren.extend(s) } None => unklar = true },
            _ => {}
        }
    }
    (if unklar { None } else { Some(belegt) }, crate::zuordnen(&spuren))
}
/// Art einer Partition, die ein Linux-System (und nicht nur Daten) enthält
const LINUX_WURZEL: &str = "4f68bce3-e8cd-4db1-96e7-fbcaf984b709";
/// Das Laufwerk selbst, seine Partitionen und was in einem geöffneten LVM- oder RAID-Verbund liegt. In Entschlüsseltes schauen wir nicht.
pub fn blaetter<'a>(v: &'a Value, aus: &mut Vec<&'a Value>) {
    let k = kinder(v); if k.is_empty() || text(v, "fstype") == "crypto_LUKS" { aus.push(v) } else { for k in k { blaetter(k, aus) } }
}
/// Partition lesend einhängen, `f` hineinschauen lassen, wieder aushängen
pub fn eingehaengt<T>(pfad: &str, fs: &str, f: impl FnOnce(&str) -> T) -> Option<T> {
    let ort = format!("/run/suissetux-blick-{}", std::process::id()); std::fs::create_dir_all(&ort).ok()?;
    let sicher = match fs { "ext3" | "ext4" => ",noload", "xfs" => ",norecovery", "btrfs" => ",rescue=nologreplay", "f2fs" => ",norecovery", _ => "" };
    // Der Treiber für NTFS hiess bis Linux 7.0 „ntfs3“, seither „ntfs“. `-i`: nur der Kernel, nie ein Hilfsprogramm aus dem Benutzerbereich
    let arten: &[&str] = if fs == "ntfs" { &["ntfs", "ntfs3"] } else { &[fs] };
    let r = arten.iter().find_map(|art| lauf(&["mount", "-i", "-t", art, "-o", &format!("ro,nosuid,nodev,noexec,nosymfollow{sicher}"), pfad, &ort])).map(|_| { let r = f(&ort); let _ = lauf(&["umount", &ort]); r });
    let _ = std::fs::remove_dir(&ort); r
}
fn nachsehen(pfad: &str, fs: &str) -> Option<(u64, Vec<Spur>)> {
    eingehaengt(pfad, fs, |o| (lauf(&["findmnt", "-bnro", "USED", "--mountpoint", o]).unwrap_or_default().trim().parse().unwrap_or(0), crate::spuren(o)))
}

// ---- Andere Systeme starten ----
/// Ein anderes System, das sich über seinen eigenen Startlader starten lässt. So bleibt der Eintrag richtig, auch wenn jenes System seinen Kernel erneuert, und es geht auch bei verschlüsselten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starter { pub was: Anderes, /** Kennung der EFI-Partition und Pfad darauf */ pub uuid: String, pub pfad: String }
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lader { Windows(&'static str), Linux(&'static Distro), /** Startlader ohne Namen eines Systems: systemd-boot, Limine, rEFInd oder der Ausweichweg */ Allgemein }
const EFI: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
/// Name der Secure-Boot-Unterschrift von Debian unter einem EFI-Programm, etwa „2022 - grub2“. Nur das Zertifikatsfeld zählt, nicht der übrige Inhalt
fn unterschrift(pfad: &str) -> Option<Vec<u8>> {
    let d = crate::klein(pfad, 16 << 20)?; let u = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize);
    let pe = u(60)?; if d.get(pe..pe.checked_add(4)?)? != b"PE\0\0" || d.get(pe + 24..pe + 26)? != [0x0b, 2] { return None } let (o, l) = (u(pe + 168)?, u(pe + 172)?);
    let z = d.get(o..o.checked_add(l)?)?; const N: &[u8] = b"Debian Secure Boot Signer "; let a = z.windows(N.len()).position(|f| f == N)? + N.len(); let e = z[a..].iter().take(24).position(|b| !(b.is_ascii_alphanumeric() || b" -".contains(b)))?; Some(z[a..a + e].to_vec())
}
/// Debian, LMDE und andere tragen dieselbe Unterschrift wie wir. Dann ihr GRUB direkt starten statt über ihr eigenes shim: Ein zweites shim bricht ab,
/// wenn das Messprotokoll des TPM voll ist. Bei jeder anderen Unterschrift muss es das eigene shim sein, sonst sperrt Secure Boot
fn abkuerzen(ort: &str, pfad: String, eigenes_grub: &str) -> String {
    let Some(o) = pfad.strip_suffix("shimx64.efi") else { return pfad }; let grub = format!("{o}grubx64.efi");
    match unterschrift(&format!("{ort}{grub}")) { Some(a) if unterschrift(eigenes_grub).is_some_and(|b| a == b) => grub, _ => pfad }
}
/// Startlader auf einer EFI-Partition. `eigene`: Es ist unsere; dann zählen `debian` und `BOOT` nicht, dort liegt SuisseTux selbst.
fn lader(ort: &str, eigene: bool) -> Vec<(Lader, String)> {
    let mut v = vec![]; let mut allgemein = vec![];
    for d in drin(&format!("{ort}/EFI"), true) {
        let Some(n) = d.file_name().and_then(|n| n.to_str()) else { continue };
        // Der Pfad kommt in das Bootmenü: nur Zeichen, die dort nichts bedeuten
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) { continue }
        let klein = n.to_ascii_lowercase(); let dateien = drin(&d.to_string_lossy(), false);
        let finde = |namen: &[&str]| namen.iter().find_map(|w| dateien.iter().filter_map(|f| f.file_name()?.to_str()).find(|f| f.eq_ignore_ascii_case(w))).map(|f| format!("/EFI/{n}/{f}"));
        const LINUX: &[&str] = &["shimx64.efi", "shim.efi", "grubx64.efi", "grub.efi", "systemd-bootx64.efi", "limine_x64.efi", "limine.efi", "refind_x64.efi"];
        if klein == "microsoft" {
            if let Some(b) = drin(&d.to_string_lossy(), true).iter().find(|o| o.file_name().is_some_and(|x| x.eq_ignore_ascii_case("boot"))) && let Some(f) = drin(&b.to_string_lossy(), false).iter().find(|f| f.file_name().is_some_and(|x| x.eq_ignore_ascii_case("bootmgfw.efi"))) && let (Some(o), Some(x)) = (b.file_name().and_then(|o| o.to_str()), f.file_name().and_then(|x| x.to_str())) {
                v.push((Lader::Windows(crate::klein(&f.to_string_lossy(), 8 << 20).map_or("Windows", |b| crate::windows_name(&b))), format!("/EFI/{n}/{o}/{x}")))
            }
        } else if eigene && ["debian", "boot"].contains(&klein.as_str()) {
        } else if ["boot", "systemd", "limine", "refind"].contains(&klein.as_str()) {
            if let Some(p) = finde(&["bootx64.efi"]).filter(|_| klein == "boot").or_else(|| finde(LINUX)) { allgemein.push((klein != "boot", Lader::Allgemein, p)) }
        } else if let Some(d) = distro(n) && dateien.iter().any(|f| endung(f, "efi")) && let Some(p) = finde(LINUX) { v.push((Lader::Linux(d), abkuerzen(ort, p, "/boot/efi/EFI/debian/grubx64.efi"))) }
    }
    // Ein Startlader ohne Namen zählt nur, wenn sonst keiner da ist: Neben fast jedem System liegt noch der Ausweichweg EFI/BOOT
    if v.is_empty() { allgemein.sort_by_key(|a| !a.0); v.extend(allgemein.into_iter().next().map(|(_, l, p)| (l, p))) }
    v
}
/// Name dazu aus dem, was auf demselben Laufwerk liegt
fn benennen(l: Lader, da: &[System]) -> Option<(SystemArt, String)> {
    let linux = || da.iter().filter(|s| matches!(s.art, SystemArt::Linux | SystemArt::SuisseTux) && !s.name.is_empty());
    match l {
        Lader::Windows(n) => Some((SystemArt::Windows, da.iter().find(|s| s.art == SystemArt::Windows && s.name.len() > n.len()).map_or(n, |s| &s.name).to_owned())),
        Lader::Linux(d) => Some(linux().find(|s| distro(&s.name).is_some_and(|x| x == d)).or_else(|| linux().find(|s| distro(&s.name).is_some_and(|x| x.deckt(d)))).map_or_else(|| (SystemArt::Linux, d.name.to_owned()), |s| (s.art, s.name.clone()))),
        // Ohne Namen nur, wenn wirklich ein System zu sehen ist; ein vergessener Datenträger mit EFI/BOOT ist keines
        Lader::Allgemein => linux().next().map(|s| (s.art, s.name.clone())).or_else(|| da.iter().find(|s| s.verschluesselt).map(|_| (SystemArt::Bereich, String::new()))),
    }
}
/// Alle Laufwerke im PC mit ihrem Aufbau. `None`, wenn lsblk keinen Baum liefert: Dann wüssten wir nicht, was wohin gehört
pub fn alle() -> Option<Vec<Value>> {
    let mut v: Value = serde_json::from_str(&lauf(&["lsblk", "-J", "-b", "--tree", "-o", "NAME,PATH,SIZE,MODEL,SERIAL,TRAN,ROTA,RM,RO,TYPE,FSTYPE,PARTTYPE,PARTLABEL,UUID,WWN,MOUNTPOINTS"])?).ok()?;
    let d = v["blockdevices"].as_array_mut()?; if d.iter().any(|d| text(d, "type") == "part") { return None }
    for d in d.iter_mut() { ergaenzen(d, &|p| lauf(&["blkid", "-p", "-o", "export", p])) } Some(d.clone())
}
/// lsblk kennt Dateisystem, Art und Kennung einer Partition nur aus der Datenbank von udev. Im `arch-chroot` der Installation gibt es die nicht (Debian hängt dort ein leeres /run ein),
/// und jedes andere System blieb unsichtbar. Was fehlt, lesen wir darum selbst vom Laufwerk
fn ergaenzen(v: &mut Value, lies: &dyn Fn(&str) -> Option<String>) {
    if (text(v, "type") != "disk" || kinder(v).is_empty()) && ["part", "disk", "lvm", "crypt"].contains(&text(v, "type").as_str()) && zahl(v, "size") > 0 && (text(v, "fstype").is_empty() || text(v, "uuid").is_empty() || text(v, "type") == "part" && text(v, "parttype").is_empty()) && let Some(t) = lies(&text(v, "path")) {
        for z in t.lines() { if let Some((k, w)) = z.split_once('=') && let Some(f) = match k { "TYPE" => Some("fstype"), "UUID" => Some("uuid"), "PART_ENTRY_TYPE" => Some("parttype"), "PART_ENTRY_NAME" => Some("partlabel"), _ => None } && text(v, f).is_empty() {
            // `-o export` schreibt Sonderzeichen mit Gegenschrägstrich
            v[f] = Value::String(w.replace('\\', ""))
        } }
    }
    if let Some(k) = v["children"].as_array_mut() { for k in k { ergaenzen(k, lies) } }
}
/// Kennung des Dateisystems, das an einem Ort eingehängt ist; aus demselben Grund mit zweitem Weg
pub fn kennung(ort: &str) -> Option<String> {
    let f = |was: &str| lauf(&["findmnt", "-nro", was, "--mountpoint", ort]).and_then(|t| t.lines().next().map(|z| z.trim().to_owned())).filter(|t| !t.is_empty());
    f("UUID").or_else(|| lauf(&["blkid", "-p", "-s", "UUID", "-o", "value", &f("SOURCE")?]).map(|t| t.trim().to_owned())).filter(|t| !t.is_empty())
}
/// Andere startbare Systeme auf fest eingebauten Laufwerken. `eigene`: Kennung der eigenen EFI-Partition, leer während der Installation
pub fn starter(eigene: &str) -> Vec<Starter> {
    let alle = alle().unwrap_or_default(); let mut v = vec![]; let mut bitlocker = false;
    for d in alle.iter().filter(|d| text(d, "type") == "disk") {
        let mut t = vec![]; blaetter(d, &mut t); bitlocker |= t.iter().any(|t| text(t, "fstype") == "BitLocker");
        // USB-Sticks und externe Laufwerke zählen nicht: Einmal ausgesteckt, führte der Eintrag ins Leere
        if text(d, "tran") == "usb" || d["rm"].as_bool() == Some(true) { continue }
        let mut hier = vec![];
        for t in t.iter().filter(|t| text(t, "fstype") == "vfat" && text(t, "parttype").eq_ignore_ascii_case(EFI)) {
            let uuid = text(t, "uuid"); if uuid.is_empty() || !uuid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') { continue }
            let l = if uuid == eigene { lader("/boot/efi", true) } else { eingehaengt(&text(t, "path"), "vfat", |o| lader(o, false)).unwrap_or_default() }; hier.extend(l.into_iter().map(|l| (uuid.clone(), l)));
        }
        if hier.is_empty() { continue }
        let da = untersuche(d).1; let modell = { let m = text(d, "model").replace('_', " "); if m.is_empty() { text(d, "name") } else { m } };
        for (uuid, (l, pfad)) in hier { if let Some((art, name)) = benennen(l, &da) { v.push(Starter { was: Anderes { name, art, laufwerk: text(d, "path"), modell: modell.clone(), bitlocker: false }, uuid, pfad }) } }
    }
    for s in &mut v { s.was.bitlocker = bitlocker && s.was.art == SystemArt::Windows }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::teil;
    fn l(d: &[(&str, &str)], eigene: bool) -> Vec<(Lader, String)> { let t = teil(d); lader(&t.0.to_string_lossy(), eigene) }
    #[test] fn startlader() {
        let mint = distro("ubuntu").unwrap();
        assert_eq!(l(&[("EFI/Microsoft/Boot/bootmgfw.efi", "x"), ("EFI/BOOT/BOOTX64.EFI", "x")], false), [(Lader::Windows("Windows"), "/EFI/Microsoft/Boot/bootmgfw.efi".into())]);
        assert_eq!(l(&[("EFI/ubuntu/grubx64.efi", "x"), ("EFI/ubuntu/shimx64.efi", "x"), ("EFI/BOOT/BOOTX64.EFI", "x")], false), [(Lader::Linux(mint), "/EFI/ubuntu/shimx64.efi".into())]);
        // Eigene Partition: SuisseTux selbst nicht, ein später dazugekommenes Windows schon
        assert_eq!(l(&[("EFI/debian/shimx64.efi", "x"), ("EFI/BOOT/BOOTX64.EFI", "x")], true), []); assert_eq!(l(&[("EFI/debian/shimx64.efi", "x"), ("EFI/Microsoft/Boot/bootmgfw.efi", "x")], true).len(), 1);
        assert_eq!(l(&[("EFI/BOOT/BOOTX64.EFI", "x"), ("EFI/systemd/systemd-bootx64.efi", "x")], false), [(Lader::Allgemein, "/EFI/systemd/systemd-bootx64.efi".into())]);
        // Nur Firmware-Werkzeuge, leere Ordner, Namen mit Sonderzeichen: nichts
        assert_eq!(l(&[("EFI/tools/fwupx64.efi", "x"), ("EFI/debian/leer.txt", "x"), ("EFI/arch';reboot/grubx64.efi", "x")], false), []); assert_eq!(l(&[], false), []);
    }
    #[test] fn ohne_udev_vom_laufwerk() {
        let mut d = serde_json::json!({"path": "/dev/sda", "type": "disk", "size": 9, "fstype": null, "children": [{"path": "/dev/sda1", "type": "part", "size": 5, "fstype": null, "parttype": null, "uuid": null, "partlabel": null}, {"path": "/dev/sda2", "type": "part", "size": 4, "fstype": "ext4", "parttype": "x", "uuid": "u", "partlabel": null}]});
        ergaenzen(&mut d, &|p| match p { "/dev/sda1" => Some("DEVNAME=/dev/sda1\nUUID=12AB-34CD\nTYPE=vfat\nPART_ENTRY_NAME=EFI\\ System\nPART_ENTRY_TYPE=c12a7328-f81f-11d2-ba4b-00a0c93ec93b\n".into()), "/dev/sda2" => panic!("steht schon alles da"), _ => None });
        let t = &kinder(&d)[0]; assert_eq!([text(t, "fstype"), text(t, "uuid"), text(t, "partlabel"), text(t, "parttype")], ["vfat", "12AB-34CD", "EFI System", EFI]); assert_eq!(text(&d, "fstype"), "");
    }
    #[test] fn gleiche_unterschrift() {
        // Kleinstes PE32+ mit Zertifikatsfeld am Schluss
        let pe = |wer: &str| { let mut d = vec![0u8; 300]; d[60] = 64; d[64..68].copy_from_slice(b"PE\0\0"); d[88] = 0x0b; d[89] = 2; d[232..236].copy_from_slice(&300u32.to_le_bytes()); d[236..240].copy_from_slice(&(wer.len() as u32).to_le_bytes()); d.extend(wer.as_bytes()); d };
        let o = std::env::temp_dir().join(format!("sx-unterschrift-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("EFI/debian")).unwrap(); let ort = o.to_string_lossy().into_owned();
        let lege = |n: &str, d: Vec<u8>| { std::fs::write(o.join(n), d).unwrap(); format!("{ort}/{n}") }; let a = "x Debian Secure Boot Signer 2022 - grub2\u{1}"; let b = "x Debian Secure Boot Signer 2030 - grub2\u{1}"; let shim = || "/EFI/debian/shimx64.efi".to_owned();
        let eigen = lege("eigen.efi", pe(a)); assert_eq!(unterschrift(&eigen).unwrap(), b"2022 - grub2");
        lege("EFI/debian/grubx64.efi", pe(a)); assert_eq!(abkuerzen(&ort, shim(), &eigen), "/EFI/debian/grubx64.efi");
        // Anderer Schlüssel, fremde Unterschrift, Name nur im Inhalt statt im Zertifikat, kaputt, nicht da: über das eigene shim
        for d in [pe(b), pe("Fedora Secure Boot Signer"), { let mut d = pe("x"); d.splice(240..240, a.bytes()); d }, a.as_bytes().to_vec(), vec![0xff; 400], vec![]] { lege("EFI/debian/grubx64.efi", d); assert_eq!(abkuerzen(&ort, shim(), &eigen), shim()) }
        std::fs::remove_file(o.join("EFI/debian/grubx64.efi")).unwrap(); assert_eq!(abkuerzen(&ort, shim(), &eigen), shim()); lege("EFI/debian/grubx64.efi", pe(a)); assert_eq!(abkuerzen(&ort, shim(), "/gibt/es/nicht"), shim());
        assert_eq!(abkuerzen(&ort, "/EFI/arch/grubx64.efi".into(), &eigen), "/EFI/arch/grubx64.efi"); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn namen() {
        let s = |a, n: &str, v| System { art: a, name: n.into(), verschluesselt: v }; let u = Lader::Linux(distro("ubuntu").unwrap());
        assert_eq!(benennen(u, &[s(SystemArt::Linux, "Linux Mint 27", false)]).unwrap().1, "Linux Mint 27"); assert_eq!(benennen(u, &[s(SystemArt::Linux, "Linux Mint 27", false), s(SystemArt::Linux, "Ubuntu 26.04", false)]).unwrap().1, "Ubuntu 26.04");
        assert_eq!(benennen(u, &[s(SystemArt::SuisseTux, "SuisseTux", true)]).unwrap().0, SystemArt::SuisseTux); assert_eq!(benennen(u, &[]).unwrap().1, "Ubuntu"); assert_eq!(benennen(Lader::Windows("Windows"), &[s(SystemArt::Windows, "Windows 11", false)]).unwrap().1, "Windows 11");
        assert_eq!(benennen(Lader::Allgemein, &[]), None); assert_eq!(benennen(Lader::Allgemein, &[s(SystemArt::Bereich, "", true)]), Some((SystemArt::Bereich, String::new())));
    }
}
