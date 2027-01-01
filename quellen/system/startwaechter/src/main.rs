// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-startwaechter: merkt sich die Startdateien und warnt, wenn sie sich ausserhalb einer Aktualisierung verändert haben.
//!
//! Kernel, Startabbild und Bootmenü liegen unverschlüsselt auf dem Laufwerk. Secure Boot schützt Shim, GRUB und Kernel, bei Debian aber
//! nicht das Startabbild. Wer das Gerät in die Hand bekommt, könnte dort etwas einschleusen, das beim nächsten Start das Passwort mitliest.
//! Dieses Programm verhindert das nicht, es macht es sichtbar: Die Liste liegt im verschlüsselten System und ist von aussen nicht änderbar.
//! Es sperrt nie etwas und hält keinen Start auf.
//!
//!   pruefen    beim Start: vergleicht Dateien und TPM-Messwerte mit der Liste
//!   vorher     vor jeder Paketaktion und jeder Arbeit an den Ständen: hält einen schon bestehenden Unterschied fest, damit er nicht untergeht
//!   nachher    danach: übernimmt den neuen Stand
//!   annehmen   der Mensch hat die Änderung selbst gemacht: Stand übernehmen, Warnung löschen
//!   melden     in der Sitzung: zeigt eine offene Warnung als Benachrichtigung
// SPDX-License-Identifier: GPL-3.0-or-later
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io, os::unix::fs::{DirBuilderExt, PermissionsExt}, path::{Path, PathBuf}, process::{Command, ExitCode}};

type Liste = BTreeMap<String, String>;
struct Orte { boot: PathBuf, ablage: PathBuf, tpm: PathBuf, protokoll: PathBuf, kernel: String, /** Das sichtbare Bootmenü (Btrfs) lief ab, ohne dass jemand eine Taste drückte */ ruhig: bool }
impl Orte {
    fn echt() -> Self { Orte { boot: "/boot".into(), ablage: "/var/lib/suissetux/startwaechter".into(), tpm: "/sys/class/tpm/tpm0/pcr-sha256".into(), protokoll: "/sys/kernel/security/tpm0/binary_bios_measurements".into(), kernel: fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().into(), ruhig: fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "suissetux.ruhig=1") } }
    fn liste(&self) -> PathBuf { self.ablage.join("dateien") }
    fn werte(&self) -> PathBuf { self.ablage.join("messwerte") }
    /// Für alle lesbar, damit die Sitzung sie anzeigen kann
    fn warnung(&self) -> PathBuf { self.ablage.join("warnung") }
    /// Liegt da zwischen „vorher“ und „nachher“. Bleibt nach einem Stromausfall mitten in der Arbeit übrig
    fn arbeit(&self) -> PathBuf { self.ablage.join("arbeit") }
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn summe(p: &Path) -> io::Result<String> { let mut h = Sha256::new(); io::copy(&mut fs::File::open(p)?, &mut h)?; Ok(hex(&h.finalize())) }
/// Diese Dateien ändern sich im normalen Betrieb: Gerettetes nach einem Stromausfall, Firmware-Aktualisierungen (die prüft das UEFI selbst)
fn egal(p: &str) -> bool { p == "/lost+found" || p.contains("/EFI/debian/fw/") }
/// Der Merker von GRUB ändert sich bei jedem Start. Er darf aber nur bekannte Namen enthalten: GRUB übernimmt daraus jede Variable, auch solche für die Kernelzeile
fn merker_gut(b: &[u8]) -> bool {
    const NAMEN: [&str; 8] = ["saved_entry", "next_entry", "prev_entry", "prev_saved_entry", "recordfail", "initrdfail", "initrdless_boot_fallback_triggered", "boot_once"];
    b.len() <= 4096 && b.split(|c| *c == b'\n').all(|z| z.is_empty() || z.starts_with(b"#") || std::str::from_utf8(z).ok().and_then(|z| z.split_once('=')).is_some_and(|(n, w)| NAMEN.contains(&n) && w.bytes().all(|c| c.is_ascii_alphanumeric() || c >= 0x80 || b"-_.,>() ".contains(&c))
        // Numlock beim Start, siehe Programm numlock
        || n == "suissetux_numlock" && matches!(w, "0" | "1")
        // Fehlstarts nach einem Update zählen (Btrfs), siehe menueeintraege
        || n == "sx_lauf" && matches!(w, "neu" | "eins" | "zwei")))
}
/// Alle Dateien unter /boot samt EFI. Verweise zählen mit ihrem Ziel, damit niemand sie umbiegt.
fn einlesen(wurzel: &Path) -> io::Result<Liste> {
    let (mut l, mut offen) = (Liste::new(), vec![wurzel.to_path_buf()]);
    while let Some(o) = offen.pop() {
        for e in fs::read_dir(&o)? {
            let e = e?; let (p, a) = (e.path(), e.file_type()?); let n = p.strip_prefix(wurzel).unwrap_or(&p).to_string_lossy().replace(['\n', '\r'], "?");
            if egal(&format!("/{n}")) { continue }
            if n.ends_with("grub/grubenv") && a.is_file() { let mut b = vec![]; io::Read::read_to_end(&mut io::Read::take(fs::File::open(&p)?, 5000), &mut b)?; if merker_gut(&b) { continue } }
            if a.is_dir() { offen.push(p) } else if a.is_symlink() { l.insert(n, format!("-> {}", fs::read_link(&p)?.display())); } else if a.is_file() { l.insert(n, summe(&p)?); }
        }
    }
    Ok(l)
}
fn lesen(p: &Path) -> Option<Liste> { Some(fs::read_to_string(p).ok()?.lines().filter_map(|z| z.split_once('\t').map(|(a, b)| (a.into(), b.into()))).collect()) }
/// Erst vollständig daneben schreiben, dann umbenennen: ein Stromausfall lässt nie eine halbe Liste zurück
fn schreiben(p: &Path, t: &str, rechte: u32) -> io::Result<()> {
    let neu = p.with_extension("neu"); fs::write(&neu, t)?; fs::set_permissions(&neu, fs::Permissions::from_mode(rechte))?; fs::File::open(&neu)?.sync_all()?; fs::rename(neu, p)
}
fn text(l: &Liste) -> String { l.iter().map(|(a, b)| format!("{a}\t{b}\n")).collect() }
fn unterschiede(alt: &Liste, neu: &Liste) -> Vec<String> {
    let mut u: Vec<String> = neu.iter().filter_map(|(n, s)| match alt.get(n) { None => Some(format!("neu: {n}")), Some(a) if a != s => Some(format!("verändert: {n}")), _ => None }).collect();
    u.extend(alt.keys().filter(|n| !neu.contains_key(*n)).map(|n| format!("fehlt: {n}"))); u
}
/// Nach unterbrochener eigener Arbeit an den Ständen darf nur das anders sein, was diese Arbeit selbst anfasst: Bootmenü, seine Schriftbilder und die Ablage der Stände.
/// In der Ablage heisst jede Datei wie ihre Prüfsumme, darum zählt dort nur Unversehrtes. Kernel, Startabbild, EFI und alles Übrige bleiben streng.
fn eigen(o: &Orte, z: &str) -> bool {
    let Some((art, n)) = z.split_once(": ") else { return false }; let hexzahl = |t: &str, l: usize| t.len() == l && t.bytes().all(|b| b.is_ascii_hexdigit());
    if let Some(d) = n.strip_prefix("staende/") { return art == "fehlt" && hexzahl(d, 64) || art == "neu" && (d.strip_suffix(".neu").is_some_and(|d| hexzahl(d, 64)) || hexzahl(d, 64) && summe(&o.boot.join(n)).is_ok_and(|s| s == d)) }
    if let Some(d) = n.strip_prefix("grub/themes/suissetux/icons/sx-x-") { return art != "verändert" && d.strip_suffix(".png").is_some_and(|d| hexzahl(d, 16)) }
    match n { "grub/grub.cfg" | "grub/sx-staende.cfg" => true, // Halbfertige Fassungen liest GRUB nie. Nach einem zweiten Abbruch stehen sie schon in der Liste und sind dann verändert oder weg
        "grub/grub.cfg.new" | "grub/grub.cfg.suissetux" | "grub/grub.cfg.suissetux.new" | "grub/.sx-staende.neu" => true, _ => false }
}
fn messwert(o: &Orte, n: u8) -> Option<String> {
    fs::read_to_string(o.tpm.join(n.to_string())).ok().map(|s| s.trim().to_lowercase()).filter(|x| x.len() == 64 && x.bytes().any(|b| b != b'0'))
}
#[derive(Debug, PartialEq)]
enum Start { Still(String), /** Merker, Prüfsumme über die Namen aller gelesenen Dateien, und ob das Protokoll bis zum Startabbild reicht */ Menue { merker: String, namen: String, ganz: bool } }
/// Liest aus dem Messprotokoll der Firmware, wie GRUB gestartet ist. GRUB misst jede gelesene Datei, also auch seinen Merker `grubenv` und, sobald
/// das Menü erscheint (Taste gedrückt oder letzter Start abgebrochen, auf Btrfs immer), alle Bilder des Menüs. PCR 9 ist deshalb nur zwischen gleichen Starts vergleichbar.
/// Das Protokoll ist oft voll, bevor Kernel und Startabbild darin stehen; Merker und Menü kommen vorher.
fn startart(b: &[u8]) -> Option<Start> {
    let u16_ = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize);
    let u32_ = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    // Kopf im alten Format: PCR, Art, SHA-1 (20 Bytes), Länge, Angaben
    let mut o = 32usize.checked_add(u32_(28)?)?; let (mut merker, mut menue, mut grub, mut ganz, mut namen) = (String::from("ohne"), false, false, false, Sha256::new());
    while let (Some(pcr), Some(anzahl)) = (u32_(o), u32_(o + 8)) {
        if anzahl == 0 || anzahl > 8 { break }
        let (mut q, mut sha) = (o + 12, None);
        for _ in 0..anzahl {
            let art = u16_(q)?; let n = match art { 4 => 20, 0xb | 0x12 => 32, 0xc => 48, 0xd => 64, _ => return None };
            if art == 0xb { sha = b.get(q + 2..q + 2 + n) } q += 2 + n;
        }
        let Some(ende) = u32_(q).and_then(|n| (q + 4).checked_add(n)) else { break }; let Some(daten) = b.get(q + 4..ende) else { break };
        if pcr == 9 {
            let name = String::from_utf8_lossy(daten); let name = name.trim_end_matches('\0');
            grub |= name.ends_with("/grub.cfg"); menue |= aussehen(name); if name.ends_with("/grubenv") { merker = hex(sha?) }
            ganz |= name.contains("/initrd.img-") || name.contains("/staende/"); namen.update(name.as_bytes()); namen.update([0]);
        }
        o = ende;
    }
    if !grub { None } else if menue { Some(Start::Menue { merker, namen: hex(&namen.finalize()), ganz }) } else { Some(Start::Still(merker)) }
}
/// Das Menü war zu sehen: GRUB hat sein Aussehen gelesen, theme.txt oder je nach Zahl der Zeilen theme-4.txt (system/boot/src/bin/menueeintraege.rs)
fn aussehen(name: &str) -> bool { name.ends_with(".txt") && name.rsplit_once('/').is_some_and(|(o, n)| o.ends_with("/themes/suissetux") && n.starts_with("theme")) }
/// Was bei diesem Start verglichen werden darf: PCR 4 (gestartete Programme) immer, PCR 9 (von GRUB gelesene Dateien, auch das Startabbild)
/// nur zwischen gleichen Starts: still mit demselben Merker, oder mit Menü und denselben gelesenen Dateien in derselben Reihenfolge. Hat jemand im Menü geblättert und das Protokoll
/// ist vorher voll, wissen wir nicht, was GRUB danach noch las: dann zählt PCR 9 nicht. Beide sind gemessen, bevor das Startabbild überhaupt läuft.
fn messwerte(o: &Orte) -> Vec<(String, String)> {
    let mut w: Vec<(String, String)> = messwert(o, 4).map(|x| (format!("{} programme", o.kernel), x)).into_iter().collect();
    if let (Some(x), Some(s)) = (messwert(o, 9), fs::read(&o.protokoll).ok().and_then(|b| startart(&b))) {
        match s { Start::Still(m) => w.push((format!("{} dateien {m}", o.kernel), x)), Start::Menue { merker, namen, ganz } if o.ruhig || ganz => w.push((format!("{} menü {merker} {namen}{}", o.kernel, if o.ruhig { " ruhig" } else { "" }), x)), Start::Menue { .. } => {} }
    }
    w
}

fn uebernehmen(o: &Orte) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o755).create(&o.ablage)?;
    schreiben(&o.liste(), &text(&einlesen(&o.boot)?), 0o600)?;
    // Nach einer Änderung an den Startdateien misst der nächste Start andere Werte: neu lernen
    entfernen(o, &o.werte())
}
/// Löschen und sofort festschreiben: Sonst ist die Datei nach einem Stromausfall wieder da und führt zu einer falschen Warnung
fn entfernen(o: &Orte, p: &Path) -> io::Result<()> {
    match fs::remove_file(p) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => fs::File::open(&o.ablage)?.sync_all() }
}
fn warnen(o: &Orte, was: &[String]) -> io::Result<()> {
    let mut t = fs::read_to_string(o.warnung()).unwrap_or_default();
    for z in was { if !t.lines().any(|x| x == z) { t += z; t.push('\n') } }
    schreiben(&o.warnung(), &t, 0o644)
}
/// Unterschiede zur Liste; ohne Liste wird der jetzige Stand gelernt
fn vergleichen(o: &Orte) -> io::Result<Vec<String>> {
    let Some(alt) = lesen(&o.liste()) else { uebernehmen(o)?; return Ok(vec![]) };
    Ok(unterschiede(&alt, &einlesen(&o.boot)?))
}
fn vorher(o: &Orte) -> io::Result<()> {
    let mut u = vergleichen(o)?; if o.arbeit().exists() { u.retain(|z| !eigen(o, z)) } if !u.is_empty() { warnen(o, &u)? } schreiben(&o.arbeit(), "ja\n", 0o600)
}
/// Aufruf mitten aus dem Einrichten eines Pakets, etwa wenn suissetux-boot das Menü neu schreibt. Läuft schon eine Paketaktion von apt, hat deren Haken vorher alles
/// verglichen und nimmt am Schluss alles an: Dazwischen geschieht hier nichts. Sonst fiele auf, was andere Pakete desselben Laufs gerade geändert haben (GRUB, shim), und es gäbe eine falsche Warnung.
/// Ohne apt (dpkg von Hand) gibt es keinen Haken, dann gilt der Aufruf wie sonst.
fn im_paket_vorher(o: &Orte) -> io::Result<()> { if o.arbeit().exists() { Ok(()) } else { vorher(o)?; schreiben(&o.arbeit(), PAKET, 0o600) } }
fn nachher(o: &Orte) -> io::Result<()> { uebernehmen(o).and_then(|()| entfernen(o, &o.arbeit())) }
fn im_paket_nachher(o: &Orte) -> io::Result<()> { if fs::read_to_string(o.arbeit()).is_ok_and(|t| t != PAKET) { Ok(()) } else { nachher(o) } }
const PAKET: &str = "paket\n";

fn pruefen(o: &Orte) -> io::Result<Vec<String>> {
    let mut u = vergleichen(o)?; let arbeit = o.arbeit().exists(); let alle = u.len(); if arbeit { u.retain(|z| !eigen(o, z)) } let unterbrochen = u.len() < alle;
    // Das Bootmenü schreibt suissetux-staende nach der Anmeldung neu und ruft danach „nachher“ auf
    if unterbrochen { println!("Arbeit am Bootmenü wurde unterbrochen, sie wird fertig gemacht") } else if arbeit { entfernen(o, &o.arbeit())? }
    if u.is_empty() {
        let mut w = lesen(&o.werte()).unwrap_or_default(); let mut gelernt = false;
        for (name, jetzt) in messwerte(o) {
            if unterbrochen && !name.ends_with(" programme") { continue }
            match w.get(&name) {
                // Dateien gleich, Messung anders: Beim Start lief etwas anderes, als jetzt auf dem Laufwerk liegt
                Some(alt) if *alt != jetzt => { let z = format!("Messung beim Start weicht ab (Kernel {})", o.kernel); if !u.contains(&z) { u.push(z) } }
                Some(_) => {}
                None => { w.insert(name, jetzt); gelernt = true }
            }
        }
        if gelernt && u.is_empty() { schreiben(&o.werte(), &text(&w), 0o600)? }
    }
    if !u.is_empty() { warnen(o, &u)? }
    Ok(u)
}

fn sprache() -> &'static str { let l = std::env::var("LC_ALL").or_else(|_| std::env::var("LC_MESSAGES")).or_else(|_| std::env::var("LANG")).unwrap_or_default(); ["de", "fr", "it"].into_iter().find(|s| l.starts_with(s)).unwrap_or("en") }
fn meldung(s: &str) -> (&'static str, &'static str) {
    match s {
        "de" => ("Startdateien wurden verändert", "Seit der letzten Aktualisierung hat sich etwas an den Startdateien geändert. Waren Sie das nicht selbst, geben Sie das Laufwerk-Passwort vorerst nicht mehr ein und lassen Sie den PC prüfen."),
        "fr" => ("Fichiers de démarrage modifiés", "Les fichiers de démarrage ont changé depuis la dernière mise à jour. Si ce n’était pas vous, ne saisissez plus le mot de passe du disque et faites vérifier le PC."),
        "it" => ("File di avvio modificati", "I file di avvio sono cambiati dall’ultimo aggiornamento. Se non è stato Lei, non inserisca più la password del disco e faccia controllare il PC."),
        _ => ("Boot files were changed", "The boot files have changed since the last update. If this was not you, stop entering the drive password and have the PC checked."),
    }
}

fn main() -> ExitCode {
    let o = Orte::echt(); let was = std::env::args().nth(1).unwrap_or_default();
    let im_paket = std::env::var_os("DPKG_MAINTSCRIPT_PACKAGE").is_some();   // setzt dpkg für die Skripte der Pakete
    let r = match was.as_str() {
        "pruefen" => pruefen(&o).map(|u| { for z in &u { eprintln!("<4>Startdateien: {z}") } if u.is_empty() { println!("Startdateien unverändert") } }),
        // Vor und nach Paketaktionen: Ein Fehler hier darf nie eine Aktualisierung aufhalten, darum endet das Programm immer gut
        "vorher" => { if let Err(e) = if im_paket { im_paket_vorher(&o) } else { vorher(&o) } { eprintln!("suissetux-startwaechter: {e}") } return ExitCode::SUCCESS }
        "nachher" => { if let Err(e) = if im_paket { im_paket_nachher(&o) } else { nachher(&o) } { eprintln!("suissetux-startwaechter: {e}") } return ExitCode::SUCCESS }
        "annehmen" => uebernehmen(&o).and_then(|()| entfernen(&o, &o.arbeit())).and_then(|()| entfernen(&o, &o.warnung())),
        "melden" => {
            if o.warnung().exists() { let (titel, t) = meldung(sprache()); let _ = Command::new("notify-send").args(["--urgency=critical", "--icon=dialog-warning", "--app-name=SuisseTux", titel, t]).status(); }
            return ExitCode::SUCCESS
        }
        _ => { eprintln!("Aufruf: suissetux-startwaechter pruefen|vorher|nachher|annehmen|melden"); return ExitCode::from(2) }
    };
    match r { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("suissetux-startwaechter: {e}"); ExitCode::FAILURE } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ort(n: &str) -> Orte {
        let w = std::env::temp_dir().join(format!("startwaechter-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&w);
        fs::create_dir_all(w.join("boot/efi/EFI/debian")).unwrap(); fs::create_dir_all(w.join("boot/grub")).unwrap(); fs::create_dir_all(w.join("tpm")).unwrap();
        for (d, t) in [("boot/initrd.img-1", "abbild"), ("boot/vmlinuz-1", "kern"), ("boot/grub/grub.cfg", "menü"), ("boot/grub/grubenv", "# GRUB Environment Block\n####"), ("boot/efi/EFI/debian/shimx64.efi", "shim")] { fs::write(w.join(d), t).unwrap() }
        std::os::unix::fs::symlink("vmlinuz-1", w.join("boot/vmlinuz")).unwrap();
        for n in [4, 9] { fs::write(w.join(format!("tpm/{n}")), format!("{}\n", "AB".repeat(32))).unwrap() }
        fs::write(w.join("protokoll"), protokoll(&[("(hd0,gpt2)/grub/grub.cfg", 1), ("(hd0,gpt2)/grub/grubenv", 2)])).unwrap();
        Orte { boot: w.join("boot"), ablage: w.join("ablage"), tpm: w.join("tpm"), protokoll: w.join("protokoll"), kernel: "1".into(), ruhig: false }
    }
    fn weg(o: &Orte) { fs::remove_dir_all(o.boot.parent().unwrap()).unwrap() }
    #[test] fn unveraendert_und_merker_von_grub() {
        let o = ort("gut"); assert!(pruefen(&o).unwrap().is_empty()); fs::write(o.boot.join("grub/grubenv"), "# GRUB Environment Block\nrecordfail=1\nsaved_entry=\n####").unwrap(); fs::create_dir_all(o.boot.join("lost+found")).unwrap(); fs::write(o.boot.join("lost+found/#12"), "x").unwrap();
        assert!(pruefen(&o).unwrap().is_empty() && !o.warnung().exists()); assert_eq!(fs::metadata(o.liste()).unwrap().permissions().mode() & 0o777, 0o600); weg(&o);
    }
    #[test] fn fremdes_im_merker_faellt_auf() {
        let o = ort("merker"); fs::write(o.boot.join("grub/grubenv"), "# GRUB Environment Block\n####").unwrap(); pruefen(&o).unwrap(); fs::write(o.boot.join("grub/grubenv"), "# GRUB Environment Block\nvt_handoff=init=/bin/sh\n####").unwrap(); assert_eq!(pruefen(&o).unwrap(), ["neu: grub/grubenv"]); weg(&o);
        assert!(!merker_gut(b"recordfail=1;x")); assert!(!merker_gut(b"recordfail=$(x)")); assert!(!merker_gut(&[b'#'; 5000])); assert!(merker_gut(b"next_entry=gnulinux-advanced>7.3.0-14\n")); assert!(merker_gut(b"suissetux_numlock=1\n")); assert!(merker_gut(b"sx_lauf=zwei\nnext_entry=sx-staende>stand-12\n")); for x in ["sx_lauf=drei", "sx_lauf=", "suissetux_numlock=init", "suissetux_numlock=", "suissetux_numlock=1 init", "sx_numlock=1"] { assert!(!merker_gut(x.as_bytes()), "{x}") }
    }
    #[test] fn jede_aenderung_faellt_auf() {
        let o = ort("alles"); pruefen(&o).unwrap();
        fs::write(o.boot.join("initrd.img-1"), "böse").unwrap(); fs::write(o.boot.join("efi/EFI/debian/neu.efi"), "x").unwrap(); fs::remove_file(o.boot.join("grub/grub.cfg")).unwrap(); fs::remove_file(o.boot.join("vmlinuz")).unwrap(); std::os::unix::fs::symlink("anders", o.boot.join("vmlinuz")).unwrap();
        let mut u = pruefen(&o).unwrap(); u.sort(); assert_eq!(u, ["fehlt: grub/grub.cfg", "neu: efi/EFI/debian/neu.efi", "verändert: initrd.img-1", "verändert: vmlinuz"]);
        // bleibt bestehen, bis der Mensch sie annimmt, und wird nicht doppelt geführt
        pruefen(&o).unwrap(); assert_eq!(fs::read_to_string(o.warnung()).unwrap().lines().count(), 4); weg(&o);
    }
    #[test] fn grub_und_startpaket_im_selben_lauf() {
        let o = ort("lauf"); pruefen(&o).unwrap(); let s = |n: &str, t: &str| fs::write(o.boot.join(n), t).unwrap();
        // apt: Haken vorher, GRUB erneuert seine Datei, danach schreibt unser Startpaket das Menü neu, zuletzt kommt das Startabbild, Haken nachher
        vorher(&o).unwrap(); s("efi/EFI/debian/neu.csv", "SuisseTux"); im_paket_vorher(&o).unwrap(); s("grub/grub.cfg", "neu"); im_paket_nachher(&o).unwrap(); assert!(o.arbeit().exists());
        s("initrd.img-1", "neu gebaut"); im_paket_vorher(&o).unwrap(); im_paket_nachher(&o).unwrap(); nachher(&o).unwrap(); assert!(pruefen(&o).unwrap().is_empty() && !o.warnung().exists() && !o.arbeit().exists());
        // dpkg von Hand, ohne Haken: Das eigene Menü ist in Ordnung, ein Eingriff davor fällt trotzdem auf
        im_paket_vorher(&o).unwrap(); s("grub/grub.cfg", "neuer"); im_paket_nachher(&o).unwrap(); assert!(pruefen(&o).unwrap().is_empty() && !o.warnung().exists() && !o.arbeit().exists());
        s("initrd.img-1", "böse"); im_paket_vorher(&o).unwrap(); im_paket_nachher(&o).unwrap(); assert_eq!(fs::read_to_string(o.warnung()).unwrap(), "verändert: initrd.img-1\n"); fs::remove_file(o.warnung()).unwrap();
        // Mit apt: Ein Eingriff vor dem Lauf fällt schon dem Haken auf
        s("initrd.img-1", "wieder böse"); vorher(&o).unwrap(); im_paket_vorher(&o).unwrap(); im_paket_nachher(&o).unwrap(); nachher(&o).unwrap(); assert!(o.warnung().exists()); weg(&o);
    }
    #[test] fn aktualisierung_ohne_warnung_aber_verdeckt_nichts() {
        let o = ort("paket"); pruefen(&o).unwrap();
        assert!(vergleichen(&o).unwrap().is_empty()); fs::write(o.boot.join("initrd.img-1"), "neu gebaut").unwrap(); uebernehmen(&o).unwrap(); assert!(pruefen(&o).unwrap().is_empty() && !o.warnung().exists());
        // Eingriff, danach Aktualisierung: „vorher“ hält ihn fest, „nachher“ löscht die Warnung nicht
        fs::write(o.boot.join("initrd.img-1"), "böse").unwrap(); let u = vergleichen(&o).unwrap(); warnen(&o, &u).unwrap(); uebernehmen(&o).unwrap(); assert!(o.warnung().exists()); weg(&o);
    }
    #[test] fn strom_weg_mitten_in_der_eigenen_arbeit() {
        let o = ort("arbeit"); pruefen(&o).unwrap(); let b = &o.boot; fs::create_dir_all(b.join("staende")).unwrap(); fs::create_dir_all(b.join("grub/themes/suissetux/icons")).unwrap(); fs::write(b.join("grub/grub.cfg"), "alt").unwrap(); uebernehmen(&o).unwrap();
        vorher(&o).unwrap(); assert!(o.arbeit().exists()); let h = hex(&Sha256::digest(b"kern")); fs::write(b.join("staende").join(&h), "kern").unwrap(); fs::write(b.join("grub/grub.cfg"), "neu").unwrap(); fs::write(b.join("grub/themes/suissetux/icons/sx-x-0123456789abcdef.png"), "bild").unwrap(); fs::write(b.join("grub/grub.cfg.suissetux.new"), "halb").unwrap(); fs::write(o.tpm.join("9"), "cd".repeat(32)).unwrap();
        assert!(pruefen(&o).unwrap().is_empty() && !o.warnung().exists() && o.arbeit().exists()); uebernehmen(&o).unwrap(); entfernen(&o, &o.arbeit()).unwrap(); assert!(pruefen(&o).unwrap().is_empty());
        // Nichts geschah: Die Marke verschwindet, danach gilt wieder alles streng
        vorher(&o).unwrap(); assert!(pruefen(&o).unwrap().is_empty() && !o.arbeit().exists()); fs::write(b.join("grub/grub.cfg"), "fremd").unwrap(); assert_eq!(pruefen(&o).unwrap(), ["verändert: grub/grub.cfg"]); fs::remove_file(o.warnung()).unwrap(); uebernehmen(&o).unwrap();
        // Auch mit Marke: falscher Inhalt in der Ablage, Startabbild und fremde Dateien fallen auf
        vorher(&o).unwrap(); fs::write(b.join("staende").join("ab".repeat(32)), "böse").unwrap(); fs::write(b.join("staende").join(&h), "böse").unwrap(); fs::write(b.join("initrd.img-1"), "böse").unwrap(); fs::write(b.join("grub/custom.cfg"), "böse").unwrap();
        let mut u = pruefen(&o).unwrap(); u.sort(); assert_eq!(u, [format!("neu: grub/custom.cfg"), format!("neu: staende/{}", "ab".repeat(32)), "verändert: initrd.img-1".into(), format!("verändert: staende/{h}")]); assert!(o.warnung().exists()); weg(&o);
    }
    #[test] fn messung_beim_start() {
        let o = ort("tpm"); pruefen(&o).unwrap(); fs::write(o.tpm.join("9"), "cd".repeat(32)).unwrap(); assert_eq!(pruefen(&o).unwrap().len(), 1);
        // anderer Kernel im Menü gewählt: eigene Werte; nach einer Aktualisierung wird neu gelernt; ohne TPM bleibt der Dateivergleich
        let p = Orte { kernel: "2".into(), boot: o.boot.clone(), ablage: o.ablage.clone(), tpm: o.tpm.clone(), protokoll: o.protokoll.clone(), ruhig: false }; assert!(pruefen(&p).unwrap().is_empty());
        uebernehmen(&o).unwrap(); assert!(pruefen(&o).unwrap().is_empty()); fs::remove_dir_all(&o.tpm).unwrap(); assert!(messwerte(&o).is_empty() && pruefen(&o).unwrap().is_empty()); weg(&o);
    }
    /// Messprotokoll wie von der Firmware: Kopf, dann je Datei ein Eintrag in PCR 9 mit SHA-256 (hier 32-mal dieselbe Zahl) und SHA-384
    fn protokoll(e: &[(&str, u8)]) -> Vec<u8> {
        let mut b = vec![0u8; 28]; b.extend(5u32.to_le_bytes()); b.extend([7; 5]);
        for (n, x) in e {
            for z in [9u32, 0xd, 2] { b.extend(z.to_le_bytes()) }
            b.extend(0xcu16.to_le_bytes()); b.extend([0; 48]); b.extend(0xbu16.to_le_bytes()); b.extend([*x; 32]);
            b.extend((n.len() as u32 + 1).to_le_bytes()); b.extend(n.as_bytes()); b.push(0);
        }
        b
    }
    #[test] fn abgebrochener_start_ist_kein_alarm() {
        let (cfg, env, bild) = ("(hd0,gpt2)/grub/grub.cfg", "(hd0,gpt2)/grub/grubenv", "(hd1,gpt2)/grub/themes/suissetux/theme.txt");
        let o = ort("abbruch"); let start = |p: Vec<u8>, w: &str| { fs::write(&o.protokoll, p).unwrap(); fs::write(o.tpm.join("9"), w.repeat(32)).unwrap(); pruefen(&o).unwrap().len() };
        // Schon der erste Start zeigt das Menü: nicht lernen. Danach still, abgebrochen (Menü), wieder still, anderer Merker: nie eine Warnung
        assert_eq!(start(protokoll(&[(cfg, 1), (env, 3), (bild, 4)]), "11"), 0); assert_eq!(start(protokoll(&[(cfg, 1), (env, 2)]), "22"), 0);
        assert_eq!(start(protokoll(&[(cfg, 1), (env, 3), (bild, 4)]), "33"), 0); assert_eq!(start(protokoll(&[(cfg, 1), (env, 2)]), "22"), 0);
        assert_eq!(start(protokoll(&[(cfg, 1), (env, 9)]), "44"), 0); assert!(!o.warnung().exists());
        // Gleicher stiller Start, andere Messung: Warnung. Andere Programme (PCR 4): Warnung auch mit Menü und ohne lesbares Protokoll
        assert_eq!(start(protokoll(&[(cfg, 1), (env, 2)]), "55"), 1); fs::write(o.tpm.join("4"), "ef".repeat(32)).unwrap();
        assert_eq!(start(protokoll(&[(cfg, 1), (bild, 4)]), "33"), 1); fs::remove_file(&o.protokoll).unwrap(); assert_eq!(pruefen(&o).unwrap().len(), 1); weg(&o);
    }
    /// Jede Fassung des Menüs gilt als gezeigtes Menü, auch das kürzere Aussehen im Untermenü; andere Dateien nicht
    #[test] fn menue_wird_erkannt() {
        for n in ["theme.txt", "theme-3.txt", "theme-7.txt"] { let p = protokoll(&[("(hd0,gpt2)/grub/grub.cfg", 1), ("(hd0,gpt2)/grub/grubenv", 2), (&format!("(hd0,gpt2)/grub/themes/suissetux/{n}"), 3)]); assert!(matches!(startart(&p), Some(Start::Menue { .. })), "{n}") }
        for n in ["themes/suissetux/start.png", "sx-staende.cfg", "themes/suissetux/icons/theme-3.png", "theme-3.txt"] { let p = protokoll(&[("(hd0,gpt2)/grub/grub.cfg", 1), ("(hd0,gpt2)/grub/grubenv", 2), (&format!("(hd0,gpt2)/grub/{n}"), 3)]); assert!(matches!(startart(&p), Some(Start::Still(_))), "{n}") }
    }
    #[test] fn sichtbares_menue_wird_verglichen() {
        let (cfg, env, bild, bild2, abbild) = ("(hd0,gpt2)/grub/grub.cfg", "(hd0,gpt2)/grub/grubenv", "(hd0,gpt2)/grub/themes/suissetux/theme.txt", "(hd0,gpt2)/grub/themes/suissetux/icons/sx-x-1.png", "(hd0,gpt2)/initrd.img-1");
        let mut o = ort("sichtbar"); let start = |o: &Orte, p: Vec<u8>, w: &str| { fs::write(&o.protokoll, p).unwrap(); fs::write(o.tpm.join("9"), w.repeat(32)).unwrap(); pruefen(o).unwrap().len() };
        // Protokoll zu kurz, niemand hat das Menü berührt: gleich starten heisst gleich messen
        o.ruhig = true; let kurz = || protokoll(&[(cfg, 1), (env, 2), (bild, 4)]); assert_eq!(start(&o, kurz(), "11"), 0); assert_eq!(start(&o, kurz(), "11"), 0);
        // Geblättert: kein Vergleich, solange unklar ist, was gelesen wurde
        o.ruhig = false; assert_eq!(start(&o, kurz(), "99"), 0); assert_eq!(start(&o, kurz(), "98"), 0);
        // Reicht das Protokoll bis zum Startabbild, zählt es auch dann, je nach gelesenen Dateien
        let lang = |m: bool| protokoll(&if m { vec![(cfg, 1), (env, 2), (bild, 4), (bild2, 5), (abbild, 6)] } else { vec![(cfg, 1), (env, 2), (bild, 4), (abbild, 6)] }); assert_eq!(start(&o, lang(false), "22"), 0); assert_eq!(start(&o, lang(true), "33"), 0); assert_eq!(start(&o, lang(false), "22"), 0); assert!(!o.warnung().exists());
        assert_eq!(start(&o, lang(false), "44"), 1); fs::remove_file(o.warnung()).unwrap(); o.ruhig = true; assert_eq!(start(&o, kurz(), "12"), 1); weg(&o);
    }
    #[test] fn protokoll_voll_oder_kaputt() {
        let p = protokoll(&[("/grub/grub.cfg", 1), ("/grub/grubenv", 2)]); assert_eq!(startart(&p), Some(Start::Still("02".repeat(32))));
        for n in 0..p.len() { let _ = startart(&p[..n]); }
        let mut q = p.clone(); q.extend([9, 0, 0, 0, 13, 0, 0, 0, 2, 0]); assert_eq!(startart(&q), Some(Start::Still("02".repeat(32))));
        q = p; q.extend([255; 64]); assert!(startart(&q).is_some()); assert_eq!(startart(&[]), None); assert_eq!(startart(&[255; 40]), None);
    }
}
