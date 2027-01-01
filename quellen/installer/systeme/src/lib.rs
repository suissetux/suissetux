// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Welche Systeme liegen auf einem Laufwerk? Liest nur und führt nichts von dort aus. Alles hier ist fremder Inhalt: Dateien haben eine Höchstgrösse, Verweisen wird nicht gefolgt.
//! Ist das System selbst verschlüsselt, verraten die offenen Teile daneben, was es ist: Bootmenü, Ordner auf der EFI-Partition, unsere eigene Kennung.
//! Nichts wird geraten: Ohne Spur heisst es weiterhin „Verschlüsselter Bereich“.
pub mod laufwerk;
use protokoll::{Distro, System, SystemArt, distro};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Was eine einzelne Partition verrät
#[derive(Debug, Clone, PartialEq)]
pub enum Spur {
    /// Offen lesbar; dazu, worauf es aufbaut (`ID` und `ID_LIKE`)
    System(SystemArt, String, Vec<&'static Distro>),
    /// SuisseTux selbst: Kennungsdatei oder Name der Partition
    Kennung(String),
    /// Name im Bootmenü; das System selbst kann verschlüsselt sein
    Menue(String),
    /// Ordner auf der EFI-Partition, mit dem Alter der Dateien. Viele Systeme benutzen den Ordner ihrer Grundlage, und alte bleiben oft liegen: nur ein Hinweis
    Ordner(&'static Distro, u64),
    /// Name eines LVM-Verbunds, etwa „vgubuntu“
    Verbundname(&'static Distro),
    WindowsStart(&'static str),
    /// `wurzel`: Die Partition ist als Linux-System gekennzeichnet, nicht bloss als Daten
    Luks { wurzel: bool }, BitLocker,
    /// LVM, RAID oder ZFS: nicht verschlüsselt, hier aber nicht lesbar
    Verbund, Mac,
}
/// Setzt die Spuren eines Laufwerks zu Systemen zusammen
pub fn zuordnen(spuren: &[Spur]) -> Vec<System> {
    let mut l: Vec<System> = vec![]; let da = |s: &Spur| spuren.contains(s);
    let dazu = |l: &mut Vec<System>, art, name: &str, verschluesselt| { let s = System { art, name: name.into(), verschluesselt }; if !l.contains(&s) { l.push(s) } };
    // Systeme, deren Startdateien damit erklärt sind
    let mut geklaert: Vec<&Distro> = vec![];
    for s in spuren { if let Spur::System(a, n, v) = s { dazu(&mut l, *a, n, false); geklaert.extend(distro(n)); geklaert.extend(v) } }
    let gelesen: Vec<String> = l.iter().map(|s| s.name.clone()).collect();
    let offen = l.iter().any(|s| s.art == SystemArt::Windows); let start = spuren.iter().find_map(|s| if let Spur::WindowsStart(n) = s { Some(*n) } else { None });
    if da(&Spur::BitLocker) { if offen { dazu(&mut l, SystemArt::Bereich, "", true) } else { dazu(&mut l, SystemArt::Windows, start.unwrap_or("Windows"), true) } } else if let Some(n) = start && !offen { dazu(&mut l, SystemArt::Start, n, false) }
    if da(&Spur::Mac) { dazu(&mut l, SystemArt::Mac, "macOS", false) }
    // Ein Bootmenü ohne lesbares System dazu: Es gehört zum verschlüsselten Bereich oder zu LVM
    let mut stark: Vec<&str> = vec![]; let gleich = |a: &str, b: &str| match (distro(a), distro(b)) { (None, None) => a.starts_with(b) || b.starts_with(a), (x, y) => x == y };
    for n in spuren.iter().filter_map(|s| if let Spur::Kennung(n) = s { Some(n) } else { None }).chain(spuren.iter().filter_map(|s| if let Spur::Menue(n) = s { Some(n) } else { None })) {
        if !gelesen.iter().any(|g| gleich(g, n)) && !stark.iter().any(|g| gleich(g, n)) { stark.push(n) }
    }
    // Schwache Hinweise: zuerst der Verbund, dann der Ordner mit den neusten Dateien
    let mut ordner: Vec<(&'static Distro, u64)> = spuren.iter().filter_map(|s| match s { Spur::Verbundname(d) => Some((*d, u64::MAX)), Spur::Ordner(d, t) => Some((*d, *t)), _ => None }).collect(); ordner.sort_by_key(|o| std::cmp::Reverse(o.1));
    let mut stark = stark.into_iter(); let luks = spuren.iter().filter(|s| matches!(s, Spur::Luks { .. })).count();
    for n in stark.by_ref().take(luks) { dazu(&mut l, linux_art(n), n, true); geklaert.extend(distro(n)) }
    let schwach = |g: &[&Distro]| ordner.iter().map(|o| o.0).find(|d| !g.iter().any(|g| g.deckt(d)));
    if luks > 0 && !l.iter().any(|s| s.verschluesselt && matches!(s.art, SystemArt::Linux | SystemArt::SuisseTux)) {
        if let Some(d) = schwach(&geklaert) { dazu(&mut l, linux_art(d.name), d.name, true); geklaert.push(d) }
        else if da(&Spur::Luks { wurzel: true }) { dazu(&mut l, SystemArt::Linux, "Linux", true) } else { dazu(&mut l, SystemArt::Bereich, "", true) }
    }
    if da(&Spur::Verbund) {
        let n = stark.next().or_else(|| if luks == 0 { Some(schwach(&geklaert).map_or("Linux", |d| d.name)) } else { None });
        if let Some(n) = n { dazu(&mut l, linux_art(n), n, false); geklaert.extend(distro(n)) }
    }
    // Übrig sind Startdateien von Systemen auf anderen Laufwerken (oder von früher): Wer sie löscht, kann jene vielleicht nicht mehr starten
    for n in stark { dazu(&mut l, SystemArt::Start, n, false); geklaert.extend(distro(n)) }
    while let Some(d) = schwach(&geklaert) { dazu(&mut l, SystemArt::Start, d.name, false); geklaert.push(d) }
    l.sort_by_key(|s| s.art == SystemArt::Start); l
}
fn linux_art(name: &str) -> SystemArt { if name.starts_with("SuisseTux") { SystemArt::SuisseTux } else { SystemArt::Linux } }

fn sauber(s: &str) -> String { s.trim().trim_matches(['"', '\'']).chars().filter(|c| !c.is_control()).take(40).collect::<String>().trim().to_owned() }
/// Kleine Datei lesen. Verweise werden beim Einhängen abgeschaltet; sie könnten aus dem Laufwerk hinausführen
fn klein(f: &str, hoechstens: u64) -> Option<Vec<u8>> { std::fs::symlink_metadata(f).is_ok_and(|m| m.is_file() && m.len() <= hoechstens).then(|| std::fs::read(f).ok())? }
fn klein_text(f: &str, hoechstens: u64) -> Option<String> { klein(f, hoechstens).map(|b| String::from_utf8_lossy(&b).into_owned()) }
/// Einträge eines Ordners, geordnet; `ordner` wählt zwischen Ordnern und Dateien
fn drin(p: &str, ordner: bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().take(500).filter(|e| e.file_type().is_ok_and(|a| if ordner { a.is_dir() } else { a.is_file() })).map(|e| e.path()).collect(); v.sort(); v
}
fn endung(p: &Path, e: &str) -> bool { p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)) }

pub fn spuren(ort: &str) -> Vec<Spur> {
    let ist = |p: &str| Path::new(&format!("{ort}/{p}")).exists(); let pfad = |p: &str| format!("{ort}/{p}");
    if let Some(s) = system(ort) { return vec![s] }
    if ist("Windows/System32") { return vec![Spur::System(SystemArt::Windows, klein(&pfad("Windows/System32/winver.exe"), 4 << 20).map_or("Windows", |b| windows_name(&b)).into(), vec![])] }
    let mut s = vec![]; let efi = drin(&pfad("EFI"), true);
    let kennung = std::iter::once(pfad(KENNUNG)).chain(efi.iter().map(|e| format!("{}/{KENNUNG}", e.display()))).find_map(|f| os_release(&klein_text(&f, 4096)?)).map(|o| o.0).filter(|n| linux_art(n) == SystemArt::SuisseTux);
    // Vor der neunten Ausgabe gab es keine Kennung; dort verrät es das Aussehen des Bootmenüs
    if let Some(n) = kennung.or_else(|| ist("grub/themes/suissetux").then(|| "SuisseTux".into())) { s.push(Spur::Kennung(n)) }
    if ist("EFI/Microsoft/Boot") {
        // Nur eine neue Fassung sagt etwas Sicheres: Windows 11 darf einen alten Startmanager behalten haben
        let neu = klein(&pfad("EFI/Microsoft/Boot/bootmgfw.efi"), 8 << 20).is_some_and(|b| windows_name(&b) == "Windows 11"); s.push(Spur::WindowsStart(if neu { "Windows 11" } else { "Windows" }))
    } else if ist("bootmgr") && ist("Boot/BCD") && !ist("sources") { s.push(Spur::WindowsStart("Windows")) }
    s.extend(menue(ort, &efi).into_iter().map(Spur::Menue));
    for e in efi {
        let Some(d) = e.file_name().and_then(|n| distro(&n.to_string_lossy())) else { continue };
        // Ein leerer Ordner startet nichts
        let zeit = drin(&e.to_string_lossy(), false).iter().filter(|f| endung(f, "efi") || f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("vmlinuz"))).map(|f| f.metadata().and_then(|m| m.modified()).ok().and_then(|z| z.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |z| z.as_secs())).max();
        if let Some(z) = zeit { s.push(Spur::Ordner(d, z)) }
    } s
}
/// Kleine Datei neben den Startdateien: So erkennt der Installer ein verschlüsseltes SuisseTux auch in Zukunft sicher. Es steht nichts Persönliches darin.
pub const KENNUNG: &str = "suissetux-release";
/// Auszug aus `/etc/os-release` des neuen Systems: nur Name und Ausgabe
pub fn kennung(os: &str) -> String { os.lines().filter(|z| ["NAME=", "PRETTY_NAME=", "ID=", "VERSION_ID="].iter().any(|n| z.starts_with(n))).map(|z| format!("{z}\n")).collect() }

/// Ausgabe von Windows aus den Versionsangaben im Programm (VS_FIXEDFILEINFO). In der Registrierung steht auch bei Windows 11 noch „Windows 10“
fn windows_name(datei: &[u8]) -> &'static str {
    let Some(i) = datei.windows(4).position(|w| w == [0xbd, 0x04, 0xef, 0xfe]) else { return "Windows" };
    let zahl = |o: usize| datei.get(i + o..i + o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    match (zahl(10), zahl(8), zahl(14)) { (10, 0, 22000..) => "Windows 11", (10, 0, _) => "Windows 10", (6, 3, _) => "Windows 8.1", (6, 2, _) => "Windows 8", (6, 1, _) => "Windows 7", _ => "Windows" }
}

// ---- Bootmenüs ----
/// Systeme in allen Bootmenüs dieser Partition, jedes einmal. Unbekannte Namen gelten nur, wenn sonst nichts dasteht
fn menue(ort: &str, efi: &[PathBuf]) -> Vec<String> {
    let mut v: Vec<String> = vec![]; let lies = |p: &str| klein_text(&format!("{ort}/{p}"), 4 << 20);
    for p in ["grub/grub.cfg", "grub2/grub.cfg", "boot/grub/grub.cfg", "boot/grub2/grub.cfg"] { if let Some(t) = lies(p) { v.extend(grub(&t)) } }
    for e in efi { if let Some(t) = klein_text(&format!("{}/grub.cfg", e.display()), 4 << 20) { v.extend(grub(&t)) } }
    for f in drin(&format!("{ort}/loader/entries"), false).iter().filter(|f| endung(f, "conf")).take(100) { v.extend(klein_text(&f.to_string_lossy(), 65536).and_then(|t| eintrag(&t))) }
    for f in drin(&format!("{ort}/EFI/Linux"), false).iter().filter(|f| endung(f, "efi")).take(20) { v.extend(uki(f)) }
    for o in ["", "limine/", "boot/", "boot/limine/", "EFI/limine/", "EFI/BOOT/"] { for n in ["limine.conf", "limine.cfg"] { if let Some(t) = lies(&format!("{o}{n}")) { v.extend(limine(&t)) } } }
    if let Some(t) = lies("EFI/refind/refind.conf") { v.extend(refind(&t)) }
    let mut aus: Vec<String> = vec![]; let zahlen = |s: &str| -> Vec<u32> { s.split(|c: char| !c.is_ascii_digit()).filter_map(|z| z.parse().ok()).collect() };
    for n in &v { let Some(d) = distro(n) else { continue }; match aus.iter_mut().find(|a| distro(a) == Some(d)) { Some(a) => if zahlen(n) > zahlen(a) { a.clone_from(n) }, None => aus.push(n.clone()) } }
    if aus.is_empty() { aus.extend(v.into_iter().next()) } aus
}
/// Titel eines Eintrags → Name des Systems; `None` bei Werkzeugen und Windows (das erkennen wir an seinen eigenen Dateien)
fn titel(roh: &str) -> Option<String> {
    let mut s = String::new(); let mut tiefe = 0u32; for c in roh.chars() { match c { '(' => tiefe += 1, ')' => tiefe = tiefe.saturating_sub(1), _ if tiefe == 0 => s.push(c), _ => {} } }
    // „Ubuntu, with Linux 7.0“, „Ubuntu, mit Linux 7.0“
    let s = match s.split_once(", ") { Some((a, b)) if b.contains("Linux") => a, _ => &s }; let mut s = sauber(&s.split_whitespace().collect::<Vec<_>>().join(" "));
    let d = distro(&s); if !d.is_some_and(|d| ["Debian", "Devuan", "Trisquel"].contains(&d.name)) && let Some(k) = s.strip_suffix(" GNU/Linux") { s = k.to_owned() }
    let k = s.to_lowercase();
    match d {
        // Kurzformen wie „Linux Cachyos Lts“ oder „arch“ durch den richtigen Namen ersetzen; mit Nummer („LMDE 7“) bleibt die Angabe
        Some(d) => Some(if k.starts_with(&d.name.to_lowercase()) || k.contains(|c: char| c.is_ascii_digit()) { s } else { d.name.into() }),
        None => (!s.is_empty() && !s.contains('$') && !WERKZEUG.iter().any(|w| k.starts_with(w))).then_some(s),
    }
}
/// So beginnen Einträge, die kein System sind (oder kein eigener Name)
const WERKZEUG: &[&str] = &["windows", "uefi", "efi ", "firmware", "bios", "memtest", "memory", "setup", "system setup", "shell", "reboot", "restart", "system restart", "shut", "system shut", "power", "neustart", "herunterfahren", "ausschalten", "rescue", "recovery", "snapshot", "tools", "boot", "usb", "iso", "chainload", "network", "macos", "fallback", "linux"];
/// `menuentry`-Zeilen von GRUB. Was `os-prober` eingetragen hat, liegt oft auf einem anderen Laufwerk und zählt nicht.
fn grub(t: &str) -> Vec<String> {
    // Unser Bootmenü schreibt die Namen in Variablen („menuentry "$sx_1"“), siehe quellen/system/boot; die erste nicht leere Zuweisung gilt
    let wert = |v: &str| t.lines().find_map(|z| z.trim_start().strip_prefix("set ")?.strip_prefix(v)?.strip_prefix('=').map(sauber).filter(|w| !w.is_empty()));
    t.lines().filter_map(|z| z.trim_start().strip_prefix("menuentry ")).filter(|z| !z.contains("osprober")).filter_map(|r| {
        let r = r.trim_start(); let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?; let (n, rest) = r[1..].split_once(q)?;
        let n = match n.strip_prefix('$') { Some(v) => wert(v.trim_matches(['{', '}']))?, None => n.to_owned() };
        let klasse = || rest.split("--class ").skip(1).find_map(|k| distro(k.split_whitespace().next()?.trim_matches(['"', '\'']))).map(|d| d.name.to_owned());
        titel(&n).filter(|n| distro(n).is_some()).or_else(klasse).or_else(|| titel(&n))
    }).collect()
}
/// Eintrag von systemd-boot, auch von Fedora mit GRUB benutzt
fn eintrag(t: &str) -> Option<String> {
    let feld = |n: &str| t.lines().find_map(|z| z.trim_start().strip_prefix(n).filter(|r| r.starts_with([' ', '\t'])).map(|r| r.trim().trim_matches(['"', '\'']).to_owned())); let n = feld("title").and_then(|t| titel(&t));
    if n.as_deref().is_some_and(|n| distro(n).is_some()) { return n }
    ["sort-key", "grub_class"].iter().find_map(|f| distro(&feld(f)?)).map(|d| d.name.to_owned()).or(n)
}
/// Oberste Ebene von Limine: „/+CachyOS“, früher „:Arch Linux“
fn limine(t: &str) -> Vec<String> { t.lines().filter_map(|z| { let z = z.trim(); let r = z.strip_prefix('/').or_else(|| z.strip_prefix(':'))?; if r.starts_with(['/', ':']) { return None } titel(r.trim_start_matches('+')) }).collect() }
/// Von Hand geschriebene Einträge von rEFInd; die mitgelieferten Beispiele sind mit `disabled` abgeschaltet
fn refind(t: &str) -> Vec<String> { t.split("\nmenuentry ").skip(1).filter_map(|b| { let (kopf, rest) = b.split_once('{')?; let rumpf = rest.split("\n}").next().unwrap_or(rest); if rumpf.lines().any(|z| z.trim() == "disabled") { return None } titel(kopf.trim().trim_matches(['"', '\''])) }).collect() }
/// Kernel, Startabbild und os-release in einer einzigen EFI-Datei: Der Abschnitt `.osrel` nennt das System
fn uki(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?; let mut k = vec![]; f.by_ref().take(8192).read_to_end(&mut k).ok()?;
    let z4 = |o: usize| k.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])); let z2 = |o: usize| k.get(o..o + 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])));
    let pe = z4(0x3c)? as usize; if k.get(..2)? != b"MZ" || k.get(pe..pe.checked_add(4)?)? != b"PE\0\0" { return None }
    let (n, erster) = (z2(pe + 6)?, pe + 24 + z2(pe + 20)?);
    let a = (0..n.min(96)).map(|i| erster + i * 40).find(|a| k.get(*a..a + 8).is_some_and(|n| n == b".osrel\0\0"))?;
    let (gross, ort) = (z4(a + 8)?.min(z4(a + 16)?).min(65536), z4(a + 20)?); f.seek(SeekFrom::Start(ort.into())).ok()?; let mut t = vec![]; f.take(gross.into()).read_to_end(&mut t).ok()?;
    os_release(&String::from_utf8_lossy(&t)).map(|o| o.0)
}
/// Name des LVM-Verbunds aus seinen Verwaltungsdaten am Anfang der Partition. Die Programme von LVM braucht es dafür nicht, und nichts wird eingeschaltet.
pub fn lvm(geraet: &str) -> Option<Spur> { let mut b = vec![]; std::fs::File::open(geraet).ok()?.take(1 << 20).read_to_end(&mut b).ok()?; vg_distro(&vg_name(&String::from_utf8_lossy(&b))?).map(Spur::Verbundname) }
/// „vgubuntu {“, danach `id` und `seqno`. Alte Fassungen bleiben stehen, es gilt die mit der höchsten Nummer
fn vg_name(t: &str) -> Option<String> {
    let z: Vec<&str> = t.lines().collect();
    z.windows(3).filter_map(|w| { let n = w[0].rsplit('\0').next()?.strip_suffix(" {")?; let nr: u64 = w[2].strip_prefix("seqno = ")?.trim().parse().ok()?; (w[1].starts_with("id = ") && !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"+_.-".contains(&b))).then(|| (nr, n.to_owned())) }).max_by_key(|x| x.0).map(|x| x.1)
}
fn vg_distro(n: &str) -> Option<&'static Distro> { let erstes = n.split(['_', '-']).next().unwrap_or(n); match erstes { "rl" => distro("rocky"), "cs" | "cl" => distro("centos"), "ol" => distro("oracle"), _ => distro(n).or_else(|| distro(n.strip_prefix("vg")?)) } }

// ---- Offene Systeme ----
/// Name und Verwandtschaft aus os-release
fn os_release(t: &str) -> Option<(String, Vec<&'static Distro>)> {
    let wert = |n: &str| t.lines().find_map(|z| z.strip_prefix(n)?.strip_prefix('=').map(sauber)).filter(|w| !w.is_empty());
    let name = wert("PRETTY_NAME").or_else(|| wert("NAME"))?; let name = sauber(name.split(" (").next().unwrap_or(&name)); if name.is_empty() { return None }
    let mut v: Vec<&'static Distro> = wert("ID").into_iter().chain(wert("ID_LIKE").iter().flat_map(|l| l.split_whitespace().map(str::to_owned))).filter_map(|i| distro(&i)).collect(); v.dedup(); Some((name, v))
}
fn system(ort: &str) -> Option<Spur> {
    // Btrfs: Das System liegt je nach Linux in einem anderen Unterbereich
    for p in ["", "/@", "/root", "/@rootfs", "/@root", "/@system"] {
        let w = format!("{ort}{p}"); let mut orte = vec![w.clone()];
        // Unveränderliche Systeme (Silverblue, Bazzite): Das System liegt in einem Ordner je Ausgabe, der neuste gilt
        let mut o: Vec<PathBuf> = drin(&format!("{w}/ostree/deploy"), true).iter().flat_map(|s| drin(&format!("{}/deploy", s.display()), true)).collect(); o.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
        // openSUSE: Das laufende System ist ein Schnappschuss
        let mut s: Vec<PathBuf> = drin(&format!("{w}/.snapshots"), true); s.sort_by_key(|p| std::cmp::Reverse(p.file_name().and_then(|n| n.to_string_lossy().parse::<u32>().ok()))); o.extend(s.into_iter().map(|p| p.join("snapshot"))); orte.extend(o.into_iter().map(|p| p.to_string_lossy().into_owned()));
        for w in orte {
            // MX und antiX nennen sich in os-release teils „Debian“
            for d in ["mx-version", "antix-version"] { if let Some(n) = klein_text(&format!("{w}/etc/{d}"), 4096).and_then(|t| Some(sauber(&t.lines().next()?.split(['_', ' ']).next()?.replace('-', " ")))).filter(|n| distro(n).is_some()) { return Some(Spur::System(SystemArt::Linux, n, distro("debian").into_iter().collect())) } }
            if let Some((n, v)) = ["usr/share/suissetux/os-release", "etc/os-release", "usr/lib/os-release"].iter().find_map(|d| os_release(&klein_text(&format!("{w}/{d}"), 65536)?)) { return Some(Spur::System(linux_art(&n), n, v)) }
            // Bei NixOS ist os-release nur ein Verweis
            if Path::new(&format!("{w}/etc/NIXOS")).is_file() { return Some(Spur::System(SystemArt::Linux, "NixOS".into(), vec![])) }
        }
    } None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Nachgebaute Partition: Dateien mit Inhalt, wird am Ende wieder gelöscht
    pub(crate) struct Teil(pub(crate) PathBuf);
    impl Drop for Teil { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    pub(crate) fn teil(dateien: &[(&str, &str)]) -> Teil {
        static NR: AtomicU32 = AtomicU32::new(0); let o = std::env::temp_dir().join(format!("suissetux-systeme-{}-{}", std::process::id(), NR.fetch_add(1, Ordering::Relaxed))); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(&o).unwrap();
        for (d, t) in dateien { let p = o.join(d); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() } Teil(o)
    }
    fn sp(dateien: &[(&str, &str)]) -> Vec<Spur> { let t = teil(dateien); spuren(&t.0.to_string_lossy()) }
    /// Ein ganzes Laufwerk: offene Partitionen, dazu Spuren der gesperrten
    fn platte(offen: &[&[(&str, &str)]], zu: &[Spur]) -> Vec<(SystemArt, String, bool)> { let mut v: Vec<Spur> = offen.iter().flat_map(|d| sp(d)).collect(); v.extend_from_slice(zu); zuordnen(&v).into_iter().map(|s| (s.art, s.name, s.verschluesselt)).collect() }
    fn w(a: SystemArt, n: &str, v: bool) -> (SystemArt, String, bool) { (a, n.into(), v) }
    const LUKS: Spur = Spur::Luks { wurzel: false };
    use SystemArt::{Bereich, Linux, Start, SuisseTux, Windows};
    const SHIM: (&str, &str) = ("EFI/debian/shimx64.efi", "x"); const STUMMEL: (&str, &str) = ("EFI/debian/grub.cfg", "search.fs_uuid 0 root\nset prefix=($root)'/grub'\nconfigfile $prefix/grub.cfg\n");
    /// So sieht das Bootmenü von SuisseTux aus (quellen/system/boot): Der Name steht in einer Variablen, die später geleert wird
    const UNSER: &str = "set timeout=0\nset sx_1='SuisseTux (Linux 7.3.0-14-generic)'\nset sx_2='SuisseTux (Linux 7.0.0-56-generic)'\nset sx_3='UEFI Firmware Settings'\n      set sx_1=' '\nmenuentry \"$sx_1\" --class sx-start --class suissetux --class os $menuentry_id_option 'gnulinux-a' {\n\tlinux\t/vmlinuz-7.3.0-14-generic\n}\nmenuentry \"$sx_2\" --class sx-alt --class suissetux {\n}\nif x; then\n\tmenuentry \"$sx_3\" --class sx-uefi {\n\t}\nfi\n";

    #[test] fn verschluesseltes_suissetux() {
        let soll = [w(SuisseTux, "SuisseTux", true)];
        // Ausgaben 1 bis 8: ohne Kennungsdatei, so lag es auf der Platte
        assert_eq!(platte(&[&[SHIM, STUMMEL, ("EFI/BOOT/BOOTX64.EFI", "x")], &[("grub/grub.cfg", UNSER), ("grub/themes/suissetux/theme.txt", "x")]], &[LUKS]), soll);
        // Jede Spur genügt allein: Bootmenü, sein Aussehen, der Name der Partition
        assert_eq!(platte(&[&[SHIM], &[("grub/grub.cfg", UNSER)]], &[LUKS]), soll); assert_eq!(platte(&[&[SHIM], &[("grub/themes/suissetux/theme.txt", "x")]], &[LUKS]), soll); assert_eq!(platte(&[&[SHIM]], &[Spur::Kennung("SuisseTux".into()), LUKS]), soll);
        // Ab der neunten: Kennungsdatei neben dem Kernel und auf der EFI-Partition, eine genügt
        let k = kennung("NAME=\"SuisseTux\"\nPRETTY_NAME=\"SuisseTux\"\nID=suissetux\nID_LIKE=debian\nVERSION_ID=\"13\"\nLOGO=x\n"); assert_eq!(k, "NAME=\"SuisseTux\"\nPRETTY_NAME=\"SuisseTux\"\nID=suissetux\nVERSION_ID=\"13\"\n");
        assert_eq!(platte(&[&[SHIM, ("EFI/debian/suissetux-release", &k)]], &[LUKS]), soll); assert_eq!(platte(&[&[SHIM], &[("suissetux-release", &k)]], &[LUKS]), soll);
        // Eine fremde Datei dieses Namens behauptet nichts anderes
        assert_eq!(platte(&[&[("suissetux-release", "PRETTY_NAME=Anderes\n")]], &[LUKS]), [w(Bereich, "", true)]);
    }
    #[test] fn offenes_suissetux() {
        let os = ("etc/os-release", "NAME=\"SuisseTux\"\nPRETTY_NAME=\"SuisseTux\"\nID=suissetux\nID_LIKE=debian\n");
        assert_eq!(platte(&[&[SHIM, STUMMEL], &[("grub/grub.cfg", UNSER)], &[os]], &[]), [w(SuisseTux, "SuisseTux", false)]);
        // Dazu eine verschlüsselte Datenpartition: Sie heisst nicht plötzlich Ubuntu
        assert_eq!(platte(&[&[SHIM], &[os]], &[LUKS]), [w(SuisseTux, "SuisseTux", false), w(Bereich, "", true)]);
    }
    #[test] fn windows_verschluesselt() {
        let ms = ("EFI/Microsoft/Boot/bootmgfw.efi", "x"); assert_eq!(platte(&[&[ms]], &[Spur::BitLocker, Spur::BitLocker]), [w(Windows, "Windows", true)]);
        // Der Startmanager verrät Windows 11, ältere Fassungen sagen nichts Sicheres
        let t = teil(&[ms]); let p = t.0.join(ms.0); let zu = |b: Vec<u8>| { std::fs::write(&p, b).unwrap(); let mut s = spuren(&t.0.to_string_lossy()); s.push(Spur::BitLocker); zuordnen(&s).into_iter().map(|s| (s.art, s.name, s.verschluesselt)).collect::<Vec<_>>() };
        assert_eq!(zu(fassung(10, 0, 26100)), [w(Windows, "Windows 11", true)]); assert_eq!(zu(fassung(10, 0, 19041)), [w(Windows, "Windows", true)]);
        // Neben offenem Windows ist BitLocker nur eine Datenpartition
        let offen = Spur::System(Windows, "Windows 11".into(), vec![]); assert_eq!(platte(&[&[ms]], std::slice::from_ref(&offen)), [w(Windows, "Windows 11", false)]); assert_eq!(platte(&[&[ms]], &[offen, Spur::BitLocker]), [w(Windows, "Windows 11", false), w(Bereich, "", true)]);
        // Zwei Systeme auf einer EFI-Partition, beide verschlüsselt
        assert_eq!(platte(&[&[ms, SHIM], &[("grub/grub.cfg", "menuentry 'Linux Mint 27 Cinnamon' --class linuxmint {\n}\nmenuentry 'Windows Boot Manager (on /dev/sda1)' --class windows --class os $menuentry_id_option 'osprober-efi-A' {\n}\n")]], &[Spur::BitLocker, LUKS]), [w(Windows, "Windows", true), w(Linux, "Linux Mint 27 Cinnamon", true)]);
        // BIOS-Start von früher; ein Stick zum Installieren von Windows ist keiner
        assert_eq!(platte(&[&[("bootmgr", "x"), ("Boot/BCD", "x")]], &[]), [w(Start, "Windows", false)]); assert_eq!(platte(&[&[("bootmgr", "x"), ("Boot/BCD", "x"), ("sources/boot.wim", "x")]], &[]), []);
    }
    #[test] fn windows_startet_von_hier() {
        // Windows liegt auf einem anderen Laufwerk, startet aber von hier
        assert_eq!(platte(&[&[("EFI/Microsoft/Boot/BCD", "x"), ("EFI/debian/grubx64.efi", "x")], &[("etc/os-release", "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nID=debian\n")]], &[]), [w(Linux, "Debian GNU/Linux 13", false), w(Start, "Windows", false)]);
        assert_eq!(platte(&[&[("EFI/Microsoft/Boot/BCD", "x")]], &[Spur::System(Windows, "Windows 11".into(), vec![]), Spur::System(Linux, "Ubuntu 26.04 LTS".into(), vec![])]), [w(Windows, "Windows 11", false), w(Linux, "Ubuntu 26.04 LTS", false)]);
    }
    #[test] fn verschluesselte_distros() {
        // EFI-Partition, dazu die offene Startpartition (falls es eine gibt), und was dastehen soll
        for (efi, start, name) in [
            (vec![("EFI/ubuntu/shimx64.efi", "x")], vec![("grub/grub.cfg", "if x; then\n  menuentry 'Ubuntu' --class ubuntu --class gnu-linux $menuentry_id_option 'gnulinux-simple-a' {\n}\nsubmenu 'Advanced options for Ubuntu' {\n\tmenuentry 'Ubuntu, with Linux 7.0.0-56-generic' --class ubuntu {\n}\n}\nmenuentry 'UEFI Firmware Settings' {\n}\n")], "Ubuntu"),
            (vec![("EFI/ubuntu/shimx64.efi", "x"), STUMMEL], vec![("grub/grub.cfg", "menuentry 'Zorin OS GNU/Linux' --class zorin {\n}\n")], "Zorin OS"),
            (vec![("EFI/ubuntu/shimx64.efi", "x"), STUMMEL], vec![("grub/grub.cfg", "menuentry 'elementary GNU/Linux, mit Linux 6.14' --class elementary {\n}\n")], "elementary OS"),
            (vec![("EFI/debian/shimx64.efi", "x")], vec![("grub/grub.cfg", "menuentry 'Debian GNU/Linux' --class debian --class gnu-linux {\n}\n")], "Debian GNU/Linux"),
            (vec![("EFI/kali/grubx64.efi", "x")], vec![("grub/grub.cfg", "menuentry 'Kali GNU/Linux' --class kali {\n}\n")], "Kali Linux"),
            (vec![("EFI/MX23/grubx64.efi", "x")], vec![("grub/grub.cfg", "menuentry 'MX 23.4 Libretto' --class mx {\n}\n")], "MX 23.4 Libretto"),
            // Fedora: In grub.cfg steht nur das Werkzeug, die Systeme liegen in einzelnen Dateien; das neuste zählt
            (vec![("EFI/fedora/shimx64.efi", "x"), ("EFI/fedora/grub.cfg", "configfile x\n")], vec![("grub2/grub.cfg", "blscfg\nmenuentry 'UEFI Firmware Settings' $menuentry_id_option 'uefi-firmware' {\n}\n"), ("loader/entries/a-6.9.1.conf", "title Fedora Linux (6.9.1-200.fc43.x86_64) 43 (Workstation Edition)\ngrub_class fedora\n"), ("loader/entries/a-6.11.0.conf", "title Fedora Linux (6.11.0-200.fc44.x86_64) 44 (Workstation Edition)\ngrub_class fedora\n")], "Fedora Linux 44"),
            (vec![("EFI/fedora/shimx64.efi", "x")], vec![("loader/entries/ostree-1.conf", "title Bazzite 43 (FROM Fedora Kinoite) (ostree:0)\n")], "Bazzite 43"),
            (vec![("EFI/redhat/shimx64.efi", "x")], vec![("loader/entries/a.conf", "title Red Hat Enterprise Linux (6.12.0-55.el10.x86_64) 10.0 (Coughlan)\n")], "Red Hat Enterprise Linux 10.0"),
            (vec![("EFI/rocky/shimx64.efi", "x")], vec![("loader/entries/a.conf", "title Rocky Linux (6.12.0) 10.1 (Red Quartz)\n")], "Rocky Linux 10.1"),
            // Alles verschlüsselt bis auf die EFI-Partition: Nur der Ordner bleibt
            (vec![("EFI/opensuse/grubx64.efi", "x"), ("EFI/opensuse/grub.cfg", "cryptomount -u a\nset prefix=x\n")], vec![], "openSUSE"), (vec![("EFI/Manjaro/grubx64.efi", "x")], vec![], "Manjaro"), (vec![("EFI/endeavouros-3344/grubx64.efi", "x")], vec![], "EndeavourOS"), (vec![("EFI/Garuda/grubx64.efi", "x")], vec![], "Garuda Linux"), (vec![("EFI/void_grub/grubx64.efi", "x")], vec![], "Void"),
            // systemd-boot
            (vec![("loader/entries/arch.conf", "title   Arch Linux\nlinux   /vmlinuz-linux\n"), ("EFI/systemd/systemd-bootx64.efi", "x")], vec![], "Arch Linux"), (vec![("loader/entries/linux-cachyos.conf", "title Linux Cachyos\n")], vec![], "CachyOS"), (vec![("loader/entries/Pop_OS-current.conf", "title Pop!_OS\n"), ("EFI/Pop_OS-0a/vmlinuz.efi", "x")], vec![], "Pop!_OS"), (vec![("loader/entries/nixos-generation-7.conf", "title NixOS\nversion Generation 7\n")], vec![], "NixOS"), (vec![("loader/entries/x.conf", "title Linux 7.1\nsort-key endeavouros\n")], vec![], "EndeavourOS"),
            // Limine und rEFInd
            (vec![("limine.conf", "timeout: 5\n\n/+CachyOS\n//linux-cachyos\nprotocol: linux\n\n/Windows\n    protocol: efi\n")], vec![], "CachyOS"), (vec![("EFI/limine/limine.cfg", "TIMEOUT=5\n:Arch Linux\nPROTOCOL=linux\n")], vec![], "Arch Linux"),
            (vec![("EFI/refind/refind.conf", "timeout 20\n#menuentry x\nmenuentry \"Ubuntu\" {\n    loader x\n    disabled\n}\n\nmenuentry \"Artix Linux\" {\n    loader /vmlinuz\n    submenuentry \"a\" {\n    }\n}\n")], vec![], "Artix Linux"),
            // Unbekannt, aber mit Namen im Menü
            (vec![], vec![("grub/grub.cfg", "menuentry 'Hausmarke 3' --class gnu-linux {\n}\n")], "Hausmarke 3"),
        ] { assert_eq!(platte(&[&efi, &start], &[LUKS]), [w(Linux, name, true)], "{name}") }
        assert_eq!(platte(&[], &[LUKS]), [w(Bereich, "", true)]); assert_eq!(platte(&[], &[Spur::Luks { wurzel: true }]), [w(Linux, "Linux", true)]);
    }
    #[test] fn mehrere() {
        // Zwei verschlüsselte Systeme mit eigener Startpartition
        assert_eq!(platte(&[&[SHIM, ("EFI/fedora/shimx64.efi", "x")], &[("grub/grub.cfg", UNSER)], &[("loader/entries/a.conf", "title Fedora Linux (6.9) 43 (KDE)\n")]], &[LUKS, LUKS]), [w(SuisseTux, "SuisseTux", true), w(Linux, "Fedora Linux 43", true)]);
        // Der Rest eines früheren Systems gilt nicht als verschlüsseltes zweites
        assert_eq!(platte(&[&[("EFI/opensuse/grubx64.efi", "x"), SHIM], &[("grub/grub.cfg", UNSER)]], &[LUKS]), [w(SuisseTux, "SuisseTux", true), w(Start, "openSUSE", false)]);
        // Linux Mint legt seine Startdateien unter „ubuntu“ ab
        assert_eq!(platte(&[&[("EFI/ubuntu/shimx64.efi", "x")], &[("etc/os-release", "PRETTY_NAME=\"Linux Mint 27\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n")]], &[]), [w(Linux, "Linux Mint 27", false)]);
        // Unbekannter Abkömmling: ID_LIKE erklärt den Ordner
        assert_eq!(platte(&[&[("EFI/arch/grubx64.efi", "x")], &[("etc/os-release", "PRETTY_NAME=\"Eigenbau\"\nID=eigenbau\nID_LIKE=arch\n")]], &[]), [w(Linux, "Eigenbau", false)]);
        // Zwei Ordner, kein Menü: Es gilt der mit den neueren Dateien
        let t = teil(&[("EFI/debian/grubx64.efi", "x"), ("EFI/Manjaro/grubx64.efi", "x")]); std::fs::File::open(t.0.join("EFI/debian/grubx64.efi")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap(); let mut s = spuren(&t.0.to_string_lossy()); s.push(LUKS);
        assert_eq!(zuordnen(&s).iter().map(|s| (s.name.as_str(), s.verschluesselt)).collect::<Vec<_>>(), [("Manjaro", true), ("Debian", false)]);
        // Leere Ordner starten nichts
        assert_eq!(platte(&[&[("EFI/fedora/fonts/x.pf2", "x")]], &[]), []); assert_eq!(platte(&[], &[Spur::Mac]), [w(SystemArt::Mac, "macOS", false)]);
    }
    #[test] fn verbund() {
        assert_eq!(platte(&[&[("EFI/fedora/shimx64.efi", "x")], &[("loader/entries/a.conf", "title Fedora Linux (6.19) 44\n")]], &[Spur::Verbund]), [w(Linux, "Fedora Linux 44", false)]);
        assert_eq!(platte(&[&[SHIM]], &[Spur::Verbund]), [w(Linux, "Debian", false)]); assert_eq!(platte(&[], &[Spur::Verbund]), [w(Linux, "Linux", false)]); assert_eq!(platte(&[], &[Spur::Verbund, Spur::Verbundname(distro("rocky").unwrap())]), [w(Linux, "Rocky Linux", false)]);
        let t = "\0\0 LVM2 x[5A%r0N*>\0\0vgalt {\nid = \"a\"\nseqno = 1\nphysical_volumes {\n\npv0 {\nid = \"b\"\ndevice = \"/dev/sda3\"\n}\n}\n}\n\0\0\0vgubuntu {\nid = \"a\"\nseqno = 3\nformat = \"lvm2\"\n}\n\0";
        assert_eq!(vg_name(t).as_deref(), Some("vgubuntu")); assert_eq!(vg_name("pv0 {\nid = \"x\"\ndevice = 3\n"), None);
        for (n, d) in [("vgubuntu", Some("Ubuntu")), ("ubuntu-vg", Some("Ubuntu")), ("vgkubuntu", Some("Kubuntu")), ("vgmint", Some("Linux Mint")), ("fedora_pc", Some("Fedora Linux")), ("rl", Some("Rocky Linux")), ("rl_pc", Some("Rocky Linux")), ("cs-x", Some("CentOS")), ("almalinux", Some("AlmaLinux")), ("system", None), ("vg0", None), ("daten", None)] { assert_eq!(vg_distro(n).map(|d| d.name), d, "{n}") }
    }
    #[test] fn unterbereiche() {
        let os = |p: &str, n: &str| vec![(format!("{p}/os-release"), format!("PRETTY_NAME=\"{n}\"\n"))]; let ein = |v: Vec<(String, String)>| { let v: Vec<(&str, &str)> = v.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect(); platte(&[&v], &[]) };
        for (p, n, soll) in [("etc", "Arch Linux", "Arch Linux"), ("@/etc", "Linux Mint 27", "Linux Mint 27"), ("root/usr/lib", "Fedora Linux 44 (KDE Plasma)", "Fedora Linux 44"), ("@rootfs/usr/lib", "Debian GNU/Linux 13 (trixie)", "Debian GNU/Linux 13"), ("@/.snapshots/12/snapshot/usr/lib", "openSUSE Tumbleweed", "openSUSE Tumbleweed"), ("root/ostree/deploy/fedora/deploy/ab12.0/usr/lib", "Fedora Linux 44.20261201.0 (Silverblue)", "Fedora Linux 44.20261201.0"), ("ostree/deploy/default/deploy/cd.1/usr/lib", "Bazzite 43 (FROM Fedora Kinoite)", "Bazzite 43"), ("usr/lib", "SteamOS", "SteamOS")] { assert_eq!(ein(os(p, n)), [w(Linux, soll, false)], "{p}") }
        assert_eq!(platte(&[&[("etc/NIXOS", ""), ("nix/store/x/etc/os-release", "x")]], &[]), [w(Linux, "NixOS", false)]);
        assert_eq!(platte(&[&[("etc/mx-version", "MX-23.4_x64 Libretto September 15, 2024\n"), ("etc/os-release", "PRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\n")]], &[]), [w(Linux, "MX 23.4", false)]);
    }
    #[test] fn eine_efi_datei() {
        let osrel = b"NAME=Fedora\nPRETTY_NAME=\"Fedora Linux 44 (Workstation Edition)\"\nID=fedora\n"; let mut b = vec![0u8; 1024]; b[..2].copy_from_slice(b"MZ"); b[0x3c] = 0x80; b[0x80..0x84].copy_from_slice(b"PE\0\0"); b[0x86] = 2; b[0x94] = 16;
        let a = 0x80 + 24 + 16; b[a..a + 5].copy_from_slice(b".text"); let a = a + 40; b[a..a + 6].copy_from_slice(b".osrel"); b[a + 8..a + 12].copy_from_slice(&(osrel.len() as u32).to_le_bytes()); b[a + 16..a + 20].copy_from_slice(&512u32.to_le_bytes()); b[a + 20..a + 24].copy_from_slice(&1024u32.to_le_bytes()); b.extend_from_slice(osrel); b.resize(1536, 0);
        let t = teil(&[("EFI/Linux/a.efi", "")]); let p = t.0.join("EFI/Linux/a.efi"); std::fs::write(&p, &b).unwrap(); assert_eq!(uki(&p).as_deref(), Some("Fedora Linux 44")); let mut s = spuren(&t.0.to_string_lossy()); s.push(LUKS); assert_eq!(zuordnen(&s)[0].name, "Fedora Linux 44");
        // Verstümmeltes darf nie abstürzen
        for n in (0..b.len()).step_by(7) { std::fs::write(&p, &b[..n]).unwrap(); uki(&p); } let mut z = 0x1234_5678_9abc_def1u64; for _ in 0..3000 { let mut k = b.clone(); for _ in 0..6 { z ^= z << 13; z ^= z >> 7; z ^= z << 17; let i = z as usize % 300; k[i] = (z >> 32) as u8 } std::fs::write(&p, &k).unwrap(); uki(&p); }
    }
    fn fassung(a: u16, b: u16, bau: u16) -> Vec<u8> { let mut v = vec![7u8; 30]; v.extend([0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0]); for x in [b, a, 1, bau] { v.extend(x.to_le_bytes()) } v }
    #[test] fn windows() { for (v, n) in [(fassung(10, 0, 26100), "Windows 11"), (fassung(10, 0, 19045), "Windows 10"), (fassung(6, 1, 7601), "Windows 7"), (vec![0xbd, 0x04, 0xef, 0xfe], "Windows"), (vec![], "Windows")] { assert_eq!(windows_name(&v), n) } }
    #[test] fn namen() { for (a, b) in [("SuisseTux GNU/Linux, with Linux 7.3.0-14-generic", Some("SuisseTux")), ("Ubuntu, mit Linux 7.0", Some("Ubuntu")), ("arch", Some("Arch Linux")), ("Parrot GNU/Linux", Some("Parrot OS")), ("LMDE 7 Gigi", Some("LMDE 7 Gigi")), ("Windows Boot Manager", None), ("System setup", None), ("Memory test (memtest86+x64.efi)", None), ("$name", None), ("", None), ("Linux", None)] { assert_eq!(titel(a).as_deref(), b, "{a}") } }
}
