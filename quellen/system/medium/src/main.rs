// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! medium-suche: läuft im Startabbild des Installationsmediums. Normalerweise findet der Kernel das Medium sofort und es gibt nichts zu tun.
//! Liegt die ISO aber als Datei auf einem Stick (Ventoy und ähnliche) und das Startprogramm macht sie nicht selbst sichtbar, sucht dieses Programm sie auf allen Laufwerken (nur lesend, ohne Journal).
//! Bleibt die Suche ohne Erfolg, steht nach 25 Sekunden eine Meldung auf dem Startbild. So wartet niemand vor einem Bild, das nichts sagt.
//! SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, thread::sleep, time::{Duration, Instant}};

const NAME: &[u8] = b"SUISSETUX";
const ZIEL: &str = "/dev/disk/by-label/SUISSETUX";
const ORT: &str = "/run/suissetux-medium";
/// Vorher nicht suchen: Ventoy richtet seinen Zugang selbst ein und braucht den Stick dafür frei
const SUCHEN_AB: Duration = Duration::from_secs(10);
const MELDEN_AB: Duration = Duration::from_secs(25);
/// Tiefer verschachtelte Ordner durchsucht auch Ventoy selten; so bleibt die Suche auf grossen Laufwerken kurz
const TIEFE: usize = 4;
const HOECHSTENS: usize = 20_000;
const MELDUNG: &str = "Das Installationsmedium wird gesucht. Bitte den Stick einstecken.\nRecherche du support d'installation. Veuillez brancher la clé USB.\nRicerca del supporto di installazione. Inserire la chiavetta USB.\nLooking for the installation medium. Please plug in the USB stick.";

/// Name eines ISO-Abbilds (Primary Volume Descriptor in Sektor 16)
fn ist_medium(f: &mut (impl Read + Seek)) -> bool {
    let mut b = [0u8; 72];
    f.seek(SeekFrom::Start(16 * 2048)).is_ok() && f.read_exact(&mut b).is_ok() && &b[..6] == b"\x01CD001" && b[40..72].trim_ascii_end() == NAME
}
/// Einhängeoptionen je Dateisystem: ausschliesslich lesend, das Journal bleibt unberührt. Alles andere wird nicht angefasst.
fn optionen(art: &str) -> Option<(&'static str, &'static str)> {
    Some(match art { "exfat" => ("exfat", "ro,nosuid,nodev,noexec"), "vfat" => ("vfat", "ro,nosuid,nodev,noexec"), "ntfs" => ("ntfs", "ro,nosuid,nodev,noexec"), "ext2" | "ext3" | "ext4" => ("ext4", "ro,nosuid,nodev,noexec,noload"), "xfs" => ("xfs", "ro,nosuid,nodev,noexec,norecovery"), "btrfs" => ("btrfs", "ro,nosuid,nodev,noexec,rescue=nologreplay"), _ => return None })
}
fn namen(typ: &'static str) -> Vec<&'static str> { if typ == "ntfs" { vec!["ntfs", "ntfs3"] } else { vec![typ] } }
fn finde(o: &Path, tiefe: usize, rest: &mut usize) -> Option<PathBuf> {
    let mut ordner = vec![];
    for e in fs::read_dir(o).ok()?.flatten() {
        if *rest == 0 { return None } *rest -= 1;
        let (Ok(t), p) = (e.file_type(), e.path()) else { continue };
        if t.is_dir() { ordner.push(p) } else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")) && fs::File::open(&p).is_ok_and(|mut f| ist_medium(&mut f)) { return Some(p) }
    }
    if tiefe == 0 { return None }
    ordner.iter().find_map(|p| finde(p, tiefe - 1, rest))
}
/// Laufwerke und Partitionen; virtuelle Geräte (auch Ventoys eigene) bleiben draussen
fn geraete(t: &str) -> Vec<String> {
    t.lines().skip(2).filter_map(|z| z.split_whitespace().nth(3)).filter(|n| !["loop", "ram", "zram", "dm-", "md", "sr", "fd"].iter().any(|v| n.starts_with(v))).map(|n| format!("/dev/{n}")).collect()
}
fn tu(b: &[&str]) -> bool { Command::new(b[0]).args(&b[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn art(g: &str) -> Option<String> { let a = Command::new("blkid").args(["-p", "-s", "TYPE", "-o", "value", g]).stderr(Stdio::null()).output().ok()?; Some(String::from_utf8(a.stdout).ok()?.trim().into()) }

fn suche() -> bool {
    let _ = fs::create_dir_all(ORT);
    for g in geraete(&fs::read_to_string("/proc/partitions").unwrap_or_default()) {
        if da() { return true }
        let Some((typ, wie)) = art(&g).as_deref().and_then(optionen) else { continue };
        // Der Treiber für NTFS hiess bis Linux 7.0 „ntfs3“, seither „ntfs“. `-i`: nur der Kernel, nie ein Hilfsprogramm
        if !namen(typ).iter().any(|t| { let _ = tu(&["modprobe", t]); tu(&["mount", "-i", "-n", "-t", t, "-o", wie, &g, ORT]) }) { continue }
        if let Some(p) = finde(Path::new(ORT), TIEFE, &mut HOECHSTENS.clone()) {
            println!("medium-suche: ISO gefunden: {} auf {g}", p.display());
            let _ = tu(&["modprobe", "loop"]);
            // bleibt eingehängt: Das Live-System liest davon
            if tu(&["losetup", "--read-only", "--find", &p.to_string_lossy()]) { let _ = tu(&["udevadm", "trigger", "--action=add", "--subsystem-match=block"]); let _ = tu(&["udevadm", "settle", "--timeout=10"]); return true }
        }
        let _ = tu(&["umount", ORT]);
    }
    false
}
fn da() -> bool { Path::new(ZIEL).exists() }
/// Plymouth nimmt höchstens 255 Bytes an; der Text in vier Sprachen ist darum ein Bild im Startbild (medium-fehlt.png)
fn melden(an: bool) {
    const TEXT: &str = "--text=SuisseTux: Medium fehlt";
    if tu(&["plymouth", "--ping"]) && tu(&["plymouth", if an { "display-message" } else { "hide-message" }, TEXT]) { return }
    if an && let Ok(mut k) = fs::OpenOptions::new().write(true).open("/dev/console") { let _ = writeln!(k, "\n{MELDUNG}\n"); }
}
fn main() {
    let start = Instant::now(); let (mut gemeldet, mut gefunden) = (false, false);
    while !da() {
        let t = start.elapsed();
        if t >= SUCHEN_AB && !gefunden { gefunden = suche(); }
        if t >= MELDEN_AB && !gemeldet && !da() { melden(true); gemeldet = true; }
        sleep(Duration::from_millis(if t < SUCHEN_AB { 500 } else { 3000 }));
    }
    if gemeldet { melden(false) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn iso(name: &str) -> Vec<u8> { let mut b = vec![0u8; 40_000]; b[32768..32774].copy_from_slice(b"\x01CD001"); b[32808..32840].fill(b' '); b[32808..32808 + name.len()].copy_from_slice(name.as_bytes()); b }
    #[test] fn erkennt_nur_unsere() {
        let g = |b: Vec<u8>| ist_medium(&mut std::io::Cursor::new(b));
        assert!(g(iso("SUISSETUX"))); for n in ["SUISSETUX2", "UBUNTU", ""] { assert!(!g(iso(n)), "{n}") } assert!(!g(vec![0; 40_000])); assert!(!g(vec![])); assert!(!g(iso("SUISSETUX")[..32800].to_vec()));
    }
    #[test] fn sucht_in_ordnern() {
        let o = std::env::temp_dir().join(format!("medium-suche-{}", std::process::id())); let _ = fs::remove_dir_all(&o); let t = o.join("a/b c/d"); fs::create_dir_all(&t).unwrap();
        fs::write(o.join("ubuntu.iso"), iso("Ubuntu")).unwrap(); fs::write(o.join("leer.iso"), "").unwrap(); let f = |t, mut n| finde(&o, t, &mut n);
        assert_eq!(f(4, 100), None); let z = t.join("Suisse Tux.ISO"); fs::write(&z, iso("SUISSETUX")).unwrap(); assert_eq!(f(4, 100), Some(z)); assert_eq!(f(2, 100), None); assert_eq!(f(4, 2), None); fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn nur_lesend() { assert_eq!((namen("ntfs"), namen("vfat")), (vec!["ntfs", "ntfs3"], vec!["vfat"])); assert!(optionen("btrfs").unwrap().1.contains("nologreplay") && optionen("ext4").unwrap().1.contains("noload") && optionen("xfs").unwrap().1.contains("norecovery")); for a in ["exfat", "vfat", "ntfs", "ext4", "xfs", "btrfs"] { assert!(optionen(a).unwrap().1.starts_with("ro")) } for a in ["crypto_LUKS", "swap", "", "iso9660"] { assert!(optionen(a).is_none()) } }
    #[test] fn geraeteliste() { assert_eq!(geraete("major minor  #blocks  name\n\n   8        0  1 sda\n   8        1  1 sda1\n   7        0  1 loop0\n 252        0  1 dm-0\n 259        0  1 nvme0n1p2\n  11        0  1 sr0\n"), ["/dev/sda", "/dev/sda1", "/dev/nvme0n1p2"]) }
}
