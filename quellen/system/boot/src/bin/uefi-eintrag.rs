// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// uefi-eintrag <name|start|paket|zeigen>: Im UEFI steht für SuisseTux immer genau ein Eintrag.
//   name    richtiger Name in der Datei, aus der der Ausweichstarter von Debian (fbx64.efi) fehlende Einträge anlegt. Hiesse es dort anders,
//           fände er unseren Eintrag nicht und legte einen zweiten an, sobald der PC einmal über das Laufwerk statt über den Eintrag startet.
//   start   bei jedem Start: überzählige eigene Einträge entfernen, etwa nach einem grub-install von Hand oder einem Firmware-Update.
//   paket   beides, nach jedem Paketlauf
//   zeigen  nur ansehen
// Als eigen gilt nur, was auf unsere EFI-Partition und dort auf unseren Startlader zeigt. Einträge anderer Systeme fasst es nie an. Geschrieben wird nur, wenn etwas falsch ist.
// SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, path::Path, process::{Command, ExitCode}};

const NAME: &str = "SuisseTux";
const EFI: &str = "/boot/efi"; const ORDNER: &str = "/boot/efi/EFI/debian";
const VARS: &str = "/sys/firmware/efi/efivars"; const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
const LADER: &str = r"\efi\debian\shimx64.efi";
/// Was sonst noch in unserem Ordner startet: GRUB ohne shim und das Firmware-Update von fwupd
const UNSERE: [&str; 3] = [LADER, r"\efi\debian\grubx64.efi", r"\efi\debian\fwupdx64.efi"];

#[derive(Debug, Clone, PartialEq)]
struct Eintrag { nr: u16, name: String, partition: String, datei: String }

fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn utf16(b: &[u8]) -> String { String::from_utf16_lossy(&b.chunks_exact(2).map(u16le).take_while(|c| *c != 0).collect::<Vec<_>>()) }
/// GUID wie im Partitionsverzeichnis: Die ersten drei Teile stehen verkehrt herum
fn guid(b: &[u8]) -> String { let h = |r: &[usize]| r.iter().map(|i| format!("{:02x}", b[*i])).collect::<String>(); format!("{}-{}-{}-{}-{}", h(&[3, 2, 1, 0]), h(&[5, 4]), h(&[7, 6]), h(&[8, 9]), h(&[10, 11, 12, 13, 14, 15])) }

/// Inhalt von Boot####, ohne die vier Bytes des Kernels davor
fn lesen(nr: u16, b: &[u8]) -> Option<Eintrag> {
    let laenge = u16le(b.get(4..6)?) as usize; let r = &b[6..];
    let ende = r.chunks_exact(2).position(|c| c == [0, 0])? * 2; let name = utf16(&r[..ende]);
    let mut p = r.get(ende + 2..ende + 2 + laenge)?; let (mut partition, mut datei) = (String::new(), String::new());
    while let [art, unter, a, c, ..] = *p {
        let l = u16::from_le_bytes([a, c]) as usize; if l < 4 || l > p.len() || art == 0x7f { break }
        let k = &p[4..l];
        // Festplatte mit GPT; Dateipfad, der auch aus mehreren Teilen bestehen darf
        if (art, unter) == (4, 1) && k.len() >= 38 && k[37] == 2 { partition = guid(&k[20..36]) }
        if (art, unter) == (4, 4) { let t = utf16(k); if !datei.is_empty() && !datei.ends_with('\\') && !t.starts_with('\\') { datei.push('\\') } datei.push_str(&t) }
        p = &p[l..];
    }
    Some(Eintrag { nr, name, partition, datei: datei.to_lowercase() })
}

#[derive(Debug, PartialEq, Default)]
struct Plan { weg: Vec<u16>, anlegen: bool, reihe: Option<Vec<u16>> }
/// `naechster`: für den nächsten Start vorgemerkt (Firmware-Update), der bleibt
fn planen(alle: &[Eintrag], partition: &str, reihe: &[u16], naechster: Option<u16>) -> Plan {
    let unser: Vec<&Eintrag> = alle.iter().filter(|e| !partition.is_empty() && e.partition == partition && UNSERE.contains(&e.datei.as_str())).collect();
    let rang = |n: u16| reihe.iter().position(|x| *x == n).unwrap_or(usize::MAX);
    // Ohne eigenen Eintrag hat das UEFI ihn vergessen und der Ausweichstarter kümmert sich darum
    if unser.is_empty() { return Plan::default() }
    let gut = unser.iter().filter(|e| e.name == NAME && e.datei == LADER).min_by_key(|e| (rang(e.nr), e.nr)).map(|e| e.nr);
    let weg: Vec<u16> = unser.iter().map(|e| e.nr).filter(|n| Some(*n) != gut && Some(*n) != naechster).collect();
    // Nur ein vorgemerktes Firmware-Update da: nichts anfassen
    if gut.is_none() && weg.is_empty() { return Plan::default() }
    // Der verbleibende Eintrag nimmt den vordersten Platz ein, den bisher einer von uns hatte. Sonst startete plötzlich ein anderes System
    let neu = gut.and_then(|g| {
        if weg.is_empty() { return None }
        let vorn = reihe.iter().position(|n| *n == g || weg.contains(n))?;
        let mut r: Vec<u16> = reihe[..vorn].to_vec(); r.push(g); r.extend(reihe[vorn..].iter().filter(|n| **n != g && !weg.contains(n)));
        Some(r)
    });
    Plan { weg, anlegen: gut.is_none(), reihe: neu }
}

/// Datei des Ausweichstarters mit unserem Namen; `None`, wenn schon alles stimmt oder sie anders aussieht als erwartet. Aufbau je Zeile: Datei,Name,Zusatz,Beschreibung in UTF-16
fn csv(b: &[u8]) -> Option<Vec<u8>> {
    let (marke, r) = if b.starts_with(&[0xff, 0xfe]) { b.split_at(2) } else { b.split_at(0) };
    if r.is_empty() || !r.len().is_multiple_of(2) { return None }
    let t = String::from_utf16(&r.chunks_exact(2).map(u16le).collect::<Vec<_>>()).ok()?;
    let neu: String = t.split_inclusive('\n').map(|z| { let mut f: Vec<&str> = z.trim_end_matches(['\n', '\0']).splitn(4, ',').collect(); let ende = &z[z.trim_end_matches(['\n', '\0']).len()..]; if f.len() == 4 && f[0].to_lowercase().ends_with(".efi") { f[1] = NAME; f[3] = "This is the boot entry for SuisseTux" } f.join(",") + ende }).collect();
    (neu != t && neu.contains(NAME)).then(|| marke.iter().copied().chain(neu.encode_utf16().flat_map(u16::to_le_bytes)).collect())
}

fn var(name: &str) -> Option<Vec<u8>> { fs::read(format!("{VARS}/{name}-{GLOBAL}")).ok().filter(|b| b.len() > 4).map(|b| b[4..].to_vec()) }
fn alle() -> Vec<Eintrag> {
    let ende = format!("-{GLOBAL}");
    let mut v: Vec<Eintrag> = fs::read_dir(VARS).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; let h = n.strip_prefix("Boot")?.strip_suffix(&ende)?; if h.len() != 4 { return None } lesen(u16::from_str_radix(h, 16).ok()?, &var(&format!("Boot{h}"))?) }).collect();
    v.sort_by_key(|e| e.nr); v
}
fn ruf(p: &str, a: &[&str]) -> Result<String, String> { let o = Command::new(p).args(a).output().map_err(|e| format!("{p}: {e}"))?; if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned()) } else { Err(format!("{p} {}: {}", a.join(" "), String::from_utf8_lossy(&o.stderr).trim())) } }

fn name() -> Result<(), String> {
    for e in fs::read_dir(ORDNER).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().to_uppercase(); if !(n.starts_with("BOOT") && n.ends_with(".CSV")) { continue }
        let p = e.path(); let Some(neu) = fs::read(&p).ok().and_then(|b| csv(&b)) else { continue };
        // Zuerst daneben und auf die Platte, dann tauschen: Bei Stromausfall bleibt die alte Datei ganz
        let t = p.with_extension("neu"); let f = |e: std::io::Error| format!("{}: {e}", p.display());
        fs::write(&t, neu).map_err(f)?; fs::File::open(&t).and_then(|d| d.sync_all()).map_err(f)?; fs::rename(&t, &p).map_err(f)?;
        eprintln!("Ausweichstarter: Name berichtigt");
    }
    Ok(())
}
/// Ausgabe „Name Kennung“ je Zeile; dieselbe Partition kann mehrmals vorkommen (RAID)
fn mehrfach(liste: &str, kennung: &str) -> bool { liste.lines().filter_map(|z| z.split_once(' ')).filter(|(_, k)| k.trim().eq_ignore_ascii_case(kennung)).map(|(n, _)| n).collect::<std::collections::BTreeSet<_>>().len() > 1 }
fn start(nur_zeigen: bool) -> Result<(), String> {
    let geraet = ruf("findmnt", &["-nro", "SOURCE", EFI])?; let teil = ruf("lsblk", &["-dnro", "PARTUUID,PKNAME,PARTN", &geraet])?;
    let [partition, platte, nummer] = teil.split(' ').collect::<Vec<_>>()[..] else { return Err(format!("EFI-Partition unklar: {teil}")) };
    let reihe: Vec<u16> = var("BootOrder").unwrap_or_default().chunks_exact(2).map(u16le).collect(); let naechster = var("BootNext").filter(|b| b.len() >= 2).map(|b| u16le(&b));
    let alle = alle(); let p = planen(&alle, &partition.to_lowercase(), &reihe, naechster);
    // Ein Klon dieses Laufwerks hat dieselbe Kennung: Dann lässt sich nicht sagen, wem ein Eintrag gehört, und es bleibt alles, wie es ist
    if mehrfach(&ruf("lsblk", &["-nro", "NAME,PARTUUID"])?, partition) { return Err("Zwei Laufwerke haben dieselbe Kennung, die Einträge bleiben unverändert".into()) }
    if nur_zeigen { for e in &alle { println!("{:04X} {} {} {}", e.nr, e.name, e.partition, e.datei) } println!("{p:?}"); return Ok(()) }
    // Erst anlegen, dann entfernen: Es gibt immer mindestens einen Weg ins System
    if p.anlegen { ruf("efibootmgr", &["-q", "--create", "--disk", &format!("/dev/{platte}"), "--part", nummer, "--label", NAME, "--loader", r"\EFI\debian\shimx64.efi"])?; eprintln!("UEFI: Eintrag {NAME} angelegt") }
    for n in &p.weg { ruf("efibootmgr", &["-q", "-b", &format!("{n:04X}"), "-B"])?; eprintln!("UEFI: überzähliger eigener Eintrag {n:04X} entfernt ({})", alle.iter().find(|e| e.nr == *n).map_or("", |e| &e.name)) }
    if let Some(r) = p.reihe { let jetzt: Vec<u16> = var("BootOrder").unwrap_or_default().chunks_exact(2).map(u16le).collect(); if jetzt != r { ruf("efibootmgr", &["-q", "-o", &r.iter().map(|n| format!("{n:04X}")).collect::<Vec<_>>().join(",")])?; } }
    Ok(())
}

fn main() -> ExitCode {
    // Nur auf einem fertig installierten SuisseTux; das Kennzeichen legt der Installer ab
    if !Path::new(ORDNER).join(systeme::KENNUNG).exists() { return ExitCode::SUCCESS }
    let e = match std::env::args().nth(1).as_deref() { Some("name") => name(), Some("start") => start(false), Some("paket") => name().and(start(false)), Some("zeigen") => start(true), _ => { eprintln!("uefi-eintrag <name|start|paket|zeigen>"); return ExitCode::from(2) } };
    // Ein Fehler hier darf weder ein Update noch den Start aufhalten
    if let Err(t) = e { eprintln!("UEFI: {t}") } ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: &str = "bc20c39a-0311-4c64-9f7f-e9e97304e5eb";
    fn roh(name: &str, partition: [u8; 16], datei: &str) -> Vec<u8> {
        let z = |t: &str| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let mut hd = vec![4, 1, 42, 0, 1, 0, 0, 0]; hd.extend([0; 16]); hd.extend(partition); hd.extend([2, 2]);
        let d = z(datei); let mut pfad = vec![4, 4]; pfad.extend(((d.len() + 4) as u16).to_le_bytes()); pfad.extend(d); pfad.extend([0x7f, 0xff, 4, 0]);
        let mut b = vec![1, 0, 0, 0]; b.extend(((hd.len() + pfad.len()) as u16).to_le_bytes()); b.extend(z(name)); b.extend(hd); b.extend(pfad); b
    }
    fn e(nr: u16, name: &str, partition: &str, datei: &str) -> Eintrag { Eintrag { nr, name: name.into(), partition: partition.into(), datei: datei.into() } }
    #[test]
    fn eintrag_lesen() {
        let g = [0x9a, 0xc3, 0x20, 0xbc, 0x11, 3, 0x64, 0x4c, 0x9f, 0x7f, 0xe9, 0xe9, 0x73, 4, 0xe5, 0xeb];
        let b = roh("SuisseTux", g, r"\EFI\debian\shimx64.efi"); assert_eq!(lesen(3, &b), Some(e(3, NAME, P, LADER)));
        // Abgeschnitten oder Unsinn: nie ein Absturz
        for n in 0..b.len() { let _ = lesen(3, &b[..n]); } let _ = lesen(0, &[0xff; 64]);
    }
    #[test]
    fn nur_eigene_doppelte() {
        let andere = [e(0, "Windows Boot Manager", "aaaa", r"\efi\microsoft\boot\bootmgfw.efi"), e(1, "Ubuntu", "bbbb", LADER), e(2, "Fedora", P, r"\efi\fedora\shimx64.efi"), e(9, "UEFI OS", P, r"\efi\boot\bootx64.efi"), e(10, "UEFI NVMe", "", "")];
        let mit = |v: &[Eintrag]| andere.iter().chain(v).cloned().collect::<Vec<_>>();
        // Alles gut, oder von uns gar nichts da: nichts tun
        assert_eq!(planen(&mit(&[e(3, NAME, P, LADER)]), P, &[3, 0, 1], None), Plan::default());
        assert_eq!(planen(&andere, P, &[0, 1], None), Plan::default());
        assert_eq!(planen(&mit(&[e(3, NAME, P, LADER)]), "", &[3], None), Plan::default());
        // Zweiter Eintrag vom Ausweichstarter: weg damit, der gute rückt an dessen Platz
        assert_eq!(planen(&mit(&[e(3, NAME, P, LADER), e(8, "Debian", P, LADER)]), P, &[8, 0, 3, 1], None), Plan { weg: vec![8], anlegen: false, reihe: Some(vec![3, 0, 1]) });
        // Zweimal der richtige Name: Der vordere bleibt
        assert_eq!(planen(&mit(&[e(3, NAME, P, LADER), e(4, NAME, P, LADER)]), P, &[0, 4, 3], None), Plan { weg: vec![3], anlegen: false, reihe: Some(vec![0, 4]) });
        // Nur einer mit falschem Namen: neu anlegen, dann entfernen
        assert_eq!(planen(&mit(&[e(8, "debian", P, LADER)]), P, &[8, 0], None), Plan { weg: vec![8], anlegen: true, reihe: None });
        // Firmware-Update: vorgemerkt bleibt es, danach verschwindet es
        let f = mit(&[e(3, NAME, P, LADER), e(5, "Linux Firmware Updater", P, LADER)]);
        assert_eq!(planen(&f, P, &[3, 5], Some(5)), Plan::default()); assert_eq!(planen(&f, P, &[3, 5], None), Plan { weg: vec![5], anlegen: false, reihe: Some(vec![3]) });
        assert_eq!(planen(&mit(&[e(5, "Linux Firmware Updater", P, LADER)]), P, &[5], Some(5)), Plan::default());
    }
    #[test]
    fn geklontes_laufwerk() { assert!(!mehrfach(&format!("sda \nsda1 {P}\nsda1 {P}\nsdb1 x\n"), P)); assert!(mehrfach(&format!("sda1 {P}\nsdb1 {}\n", P.to_uppercase()), P)); assert!(!mehrfach("", P)) }
    #[test]
    fn name_im_ausweichstarter() {
        let u = |t: &str| t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let gut = u("shimx64.efi,SuisseTux,,This is the boot entry for SuisseTux\n");
        assert_eq!(csv(&u("shimx64.efi,Debian,,This is the boot entry for Debian\n")), Some(gut.clone())); assert_eq!(csv(&gut), None);
        let m = |b: Vec<u8>| [vec![0xff, 0xfe], b].concat(); assert_eq!(csv(&m(u("shimx64.efi,debian,,x\n"))), Some(m(gut)));
        for nein in [vec![], vec![0xff, 0xfe], vec![1, 2, 3], u("etwas anderes")] { assert_eq!(csv(&nein), None) }
    }
}
