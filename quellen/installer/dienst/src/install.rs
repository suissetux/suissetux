// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die sieben Schritte der Installation, nach der in der VM geprüften Vorlage `grundsystem.sh`.
use crate::geraete::{Grafik, grafik, hardware, laufwerke};
use crate::lauf::{laufend, oder_leer, still};
use crate::{Erg, Kanal, fehler, finger, netz, pakete, schluessel, spiegel::{self, Auswahl}};
use protokoll::*;
use std::fs::{self, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use zeroize::Zeroizing;

const M: &str = "/mnt";
const RUN: &str = "/run/suissetux-installer";
const KRYPT: &str = "/dev/mapper/cryptroot";
/// Eigene, signierte Pakete auf dem Installationsmedium; im neuen System nur während der Installation eingehängt
const EIGENE: &str = "/opt/suissetux-repo";
const EIGENE_QUELLE: &str = "/etc/apt/sources.list.d/suissetux-medium.sources";
/// Bleibt auf dem Rechner: So lassen sich die eigenen Apps in Sui-Software entfernen und wieder installieren, auch ohne Netz
const BLEIBT: &str = "/var/lib/suissetux/paketquelle";
const BLEIBT_QUELLE: &str = "/etc/apt/sources.list.d/suissetux.sources";
const FINGER: &str = "/var/lib/fprint";
const ANMELDUNG: &str = "/etc/sddm.conf.d/10-anmeldung.conf";
const SDDM_STAND: &str = "/var/lib/sddm/state.conf";
/// Die erste, die installiert ist: zuerst das abgeschlossene KWin, das bei Bedarf selbst auf das von Debian zurückfällt
const SITZUNGEN: [&str; 2] = ["/usr/share/wayland-sessions/suissetux-neu.desktop", "/usr/share/wayland-sessions/suissetux.desktop"];
const TEILE: &str = "main contrib non-free non-free-firmware";
/// Unterlaufwerke bei Btrfs: Name, Ort, zusätzliche Optionen, Rechte. Was ausserhalb von `@` liegt, ändert sich beim Zurückkehren zu einem früheren Stand nicht:
/// persönliche Dateien, Protokolle, Zwischenablagen, gespeicherte Finger und die Liste des Startwächters (sie beschreibt /boot, und das wird nicht mitgenommen).
/// `/var/lib/dpkg` bleibt in `@`, sonst passten Paketliste und Dateien nicht mehr zusammen.
const UNTER: [(&str, &str, &str, u32); 10] = [("@", "/", "", 0o755), ("@home", "/home", "", 0o755), ("@snapshots", "/.snapshots", ",nosuid,nodev,noexec", 0o700), ("@var_log", "/var/log", ",nosuid,nodev,noexec", 0o755), ("@var_cache", "/var/cache", ",nosuid,nodev", 0o755), ("@var_tmp", "/var/tmp", ",nosuid,nodev", 0o1777),
    ("@swap", "/swap", ",nosuid,nodev,noexec", 0o700), ("@var_fprint", "/var/lib/fprint", ",nosuid,nodev,noexec", 0o700), ("@var_startwaechter", "/var/lib/suissetux/startwaechter", ",nosuid,nodev,noexec", 0o755), ("@var_libvirt", "/var/lib/libvirt/images", ",nosuid,nodev,noexec", 0o711)];
/// Leichte Kompression spart Schreiben, ohne zu bremsen. TRIM (`discard=async`) und der neue Freiplatz-Speicher sind bei diesem Kernel von selbst an
const BTRFS: &str = "noatime,compress=zstd:1";
/// Anteil der Schritte am Gesamtfortschritt in Promille (gemessen in der VM)
const ANTEIL: [(u16, u16); 7] = [(0, 20), (20, 170), (170, 240), (240, 820), (820, 940), (940, 970), (970, 1000)];

struct Bau<'a> { /** Der Treiber von NVIDIA liess sich nicht holen */ ohne_nvidia: std::sync::atomic::AtomicBool, a: &'a Auftrag, k: &'a Kanal, log: Mutex<fs::File>, spr: &'static Sprache, tas: &'static Tastatur, g: Grafik, hw: Hardware, esp: String, boot: String, sys: String, sys_uuid: String, schritt: usize, /** Paketserver für Listen und Pakete: für die Installation und danach im fertigen System */ server: Mutex<Auswahl> }

pub fn installieren(a: &Auftrag, k: &Kanal) -> Erg<()> {
    let (spr, tas) = pruefen(a)?;
    let hw = hardware();
    if hw.secureboot == SecureBoot::KeinUefi { return fehler(Kennung::Eingabe, "Der PC muss im UEFI-Modus gestartet sein") }
    // Vor dem ersten Schreibzugriff: Der vorbereitete Sicherheitsschlüssel muss zu genau diesem Passwort gehören
    if a.schluessel && !a.laufwerk_passwort.as_ref().is_some_and(schluessel::passt) { return fehler(Kennung::Eingabe, "Der Schlüssel gehört zu einem anderen Passwort") }
    if !netz::online() { return fehler(Kennung::KeinNetz, "Keine Verbindung zu den Paketservern") }
    aufraeumen();
    let nr = if a.laufwerk.ends_with(|c: char| c.is_ascii_digit()) { "p" } else { "" };
    let log = OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(format!("{RUN}/protokoll.log"))?;
    let mut b = Bau { ohne_nvidia: Default::default(), a, k, log: Mutex::new(log), spr, tas, g: grafik(), hw, esp: format!("{}{nr}1", a.laufwerk), boot: format!("{}{nr}2", a.laufwerk), sys: if a.laufwerk_passwort.is_some() { KRYPT.into() } else { format!("{}{nr}3", a.laufwerk) }, sys_uuid: String::new(), schritt: 0, server: Mutex::default() };
    let luks = format!("{}{nr}3", a.laufwerk);
    for (i, s) in Schritt::ALLE.into_iter().enumerate() {
        b.schritt = i; k.sende(&Antwort::Schritt(s)); b.fortschritt(0.0, "");
        // Vor dem ersten Schreibzugriff festlegen: Mit genau diesen Servern wird installiert, und sie bleiben im fertigen System
        if i == 0 { let s = spiegel::suchen(spr.locale, |z| b.zeile(z)); b.zeile(&format!("Paketlisten von {}, Pakete von {}", s.listen[0], s.pakete[0])); *b.server() = s; }
        let r = match s { Schritt::Laufwerk => b.laufwerk(&luks), Schritt::Grundsystem => b.grundsystem(&luks), Schritt::Treiber => b.treiber(), Schritt::Programme => b.programme(), Schritt::Bootmenue => b.bootmenue(), Schritt::Konto => b.konto(), Schritt::Pruefung => b.abschluss(&luks) };
        if let Err(e) = r { b.zeile(&format!("FEHLER: {}", e.text)); b.log_sichern(); aufraeumen(); return Err(e) }
        if i == 0 { b.sys_uuid = uuid(&b.sys)?; }
    }
    b.log_sichern(); b.aushaengen()?; schluessel::verwerfen(); finger::vergessen();
    Ok(())
}
/// Reste eines gescheiterten Laufs freigeben, sonst gilt das Laufwerk beim nächsten Versuch als „In Gebrauch“
pub fn aufraeumen() {
    for _ in 0..5 {
        if oder_leer(&["findmnt", "-nro", "TARGET", "--mountpoint", M]).trim().is_empty() { break }
        if still(&["umount", "-R", M]).is_err() { std::thread::sleep(std::time::Duration::from_secs(1)) }
    }
    if Path::new(KRYPT).exists() { let _ = still(&["cryptsetup", "close", "cryptroot"]); }
}
/// Jede Angabe nochmals prüfen: der Dienst vertraut der Oberfläche nicht
fn pruefen(a: &Auftrag) -> Erg<(&'static Sprache, &'static Tastatur)> {
    let schlecht = |was: &str| fehler(Kennung::Eingabe, format!("Unzulässige Angabe: {was}"));
    // Wer den Hinweisen zu Nutzung und Haftung nicht zugestimmt hat, bekommt keine Installation, auch nicht an der Oberfläche vorbei
    if a.hinweise != herkunft::fassung() { return schlecht("Den Hinweisen zu Nutzung und Haftung wurde nicht zugestimmt") }
    if pruefe_benutzer(&a.benutzer).is_err() { return schlecht("Benutzername") }
    if pruefe_rechner(&a.rechner).is_err() { return schlecht("Name des PCs") }
    if pruefe_anzeigename(&a.anzeigename).is_err() { return schlecht("Name") }
    if pruefe_passwort(a.passwort.lesen()).is_err() { return schlecht("Passwort") }
    if a.laufwerk_passwort.as_ref().is_some_and(|p| pruefe_laufwerkpasswort(p.lesen()).is_err()) { return schlecht("Laufwerkspasswort") }
    if a.schluessel && a.laufwerk_passwort.is_none() { return schlecht("Schlüssel ohne Verschlüsselung") }
    // Vor dem Löschen des Laufwerks: Der eingerichtete Sicherheitsschlüssel muss zu genau diesem Laufwerkspasswort gehören
    if a.schluessel && !a.laufwerk_passwort.as_ref().is_some_and(schluessel::passt) { return schlecht("Der Sicherheitsschlüssel gehört zu einem anderen Passwort") }
    if a.finger && !finger::gilt_fuer(&a.benutzer) { return schlecht("Fingerabdruck") }
    if !pruefe_zone(&a.zeitzone) || !Path::new("/usr/share/zoneinfo").join(&a.zeitzone).is_file() { return schlecht("Zeitzone") }
    match (sprache(&a.sprache), tastatur(&a.tastatur)) { (Some(s), Some(t)) => Ok((s, t)), _ => schlecht("Sprache oder Tastatur") }
}
fn schreibe(pfad: &str, text: &str) -> Erg<()> { let p = format!("{M}{pfad}"); if let Some(o) = Path::new(&p).parent() { fs::create_dir_all(o)?; } fs::write(p, text)?; Ok(()) }
fn aendere(pfad: &str, f: impl Fn(&str) -> Option<String>) -> Erg<()> {
    let p = format!("{M}{pfad}"); let t = fs::read_to_string(&p)?;
    let neu: String = t.lines().map(|z| f(z).unwrap_or_else(|| z.to_owned()) + "\n").collect();
    fs::write(p, neu)?; Ok(())
}
fn uuid(geraet: &str) -> Erg<String> {
    let u = still(&["blkid", "-c", "/dev/null", "-s", "UUID", "-o", "value", geraet])?.trim().to_owned();
    if u.is_empty() { fehler(Kennung::Laufwerk, format!("{geraet} hat keine Kennung")) } else { Ok(u) }
}
/// UEFI-Einträge, die auf eine dieser Partitionen zeigen: (Nummer, Name)
fn uefi_eintraege(liste: &str, partuuid: &[String]) -> Vec<(String, String)> {
    liste.lines().filter_map(|z| {
        let r = z.strip_prefix("Boot")?; let nr = r.get(..4)?;
        if !nr.bytes().all(|c| c.is_ascii_hexdigit()) { return None }
        let klein = z.to_lowercase();
        partuuid.iter().any(|u| u.len() == 36 && klein.contains(&format!("gpt,{},", u.to_lowercase()))).then(|| (nr.to_owned(), r[4..].trim_start_matches(['*', ' ']).split('\t').next().unwrap_or("").to_owned()))
    }).collect()
}
/// Programme, die noch auf das neue System zugreifen, und was dort noch eingehängt ist (für das Protokoll)
fn halter() -> Vec<String> {
    let mut v = vec![format!("eingehängt: {}", oder_leer(&["findmnt", "-Rnro", "TARGET", M]).split_whitespace().collect::<Vec<_>>().join(" "))];
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let p = e.path(); if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) { continue }
        let drin = |x: &Path| fs::read_link(x).is_ok_and(|z| z.starts_with(M));
        let offen = fs::read_dir(p.join("fd")).into_iter().flatten().flatten().any(|f| drin(&f.path()));
        if offen || drin(&p.join("cwd")) || drin(&p.join("root")) || drin(&p.join("exe")) { v.push(format!("{} {}", e.file_name().to_string_lossy(), fs::read_to_string(p.join("comm")).unwrap_or_default().trim())) }
    }
    v.extend(fs::read_to_string("/proc/net/unix").unwrap_or_default().lines().filter_map(|z| z.split_whitespace().nth(7)).filter(|s| s.starts_with(&format!("{M}/"))).map(|s| format!("Socket {s}")));
    v
}
/// Nur Kennungen, die auf keinem anderen Laufwerk vorkommen: Bei einem Klon gehörte der UEFI-Eintrag vielleicht dem anderen. `alle`: Zeilen „Laufwerk Kennung“
fn eindeutig(eigene: Vec<String>, alle: &str) -> Vec<String> {
    eigene.into_iter().filter(|u| alle.lines().filter_map(|z| z.split_once(' ')).filter(|(_, k)| k.trim().eq_ignore_ascii_case(u)).map(|(n, _)| n).collect::<std::collections::BTreeSet<_>>().len() <= 1).collect()
}
fn partuuids(laufwerk: &str) -> Vec<String> { oder_leer(&["lsblk", "-nro", "PARTUUID", laufwerk]).lines().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect() }

impl Bau<'_> {
    fn zeile(&self, z: &str) {
        let z: String = z.chars().filter(|c| !c.is_control()).collect();
        let _ = writeln!(self.log.lock().unwrap_or_else(PoisonError::into_inner), "{z}");
        self.k.sende(&Antwort::Zeile(z));
    }
    /// Fortschritt innerhalb des laufenden Schritts, 0 bis 1
    fn fortschritt(&self, teil: f64, zusatz: &str) {
        let (von, bis) = ANTEIL[self.schritt];
        self.k.sende(&Antwort::Fortschritt { promille: von + (f64::from(bis - von) * teil.clamp(0.0, 1.0)) as u16, zusatz: zusatz.into() });
    }
    fn tu_mit(&self, a: &[&str], ein: Option<&[u8]>, umgebung: &[(&str, &str)]) -> Erg<()> {
        self.zeile(&format!("$ {}", a.join(" ")));
        laufend(a, ein, umgebung, |z| self.zeile(z)).or_else(|e| fehler(Kennung::Installation, e))
    }
    fn tu(&self, a: &[&str]) -> Erg<()> { self.tu_mit(a, None, &[]) }
    /// Befehl im neuen System
    fn drin(&self, a: &[&str]) -> Erg<()> { self.tu(&[&["arch-chroot", M], a].concat()) }
    fn aushaengen(&self) -> Erg<()> {
        self.tu(&["sync"])?;
        let mut lange = 0;
        while let Err(e) = self.tu(&["umount", "-R", M]) {
            if lange == 0 { for z in halter() { self.zeile(&format!("Noch in Gebrauch: {z}")) } }
            lange += 1; if lange > 20 { return Err(e) }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if self.a.laufwerk_passwort.is_some() { self.tu(&["cryptsetup", "close", "cryptroot"])?; }
        Ok(())
    }
    fn log_sichern(&self) {
        let ziel = format!("{M}/var/log/suissetux-installation.log");
        if Path::new(&format!("{M}/var/log")).is_dir() && fs::copy(format!("{RUN}/protokoll.log"), &ziel).is_ok() { let _ = fs::set_permissions(ziel, Permissions::from_mode(0o600)); }
    }

    fn laufwerk(&self, luks: &str) -> Erg<()> {
        let a = self.a; let d = a.laufwerk.as_str();
        // Unmittelbar vor dem Löschen nochmals prüfen, dass es wirklich dieses Laufwerk ist
        match laufwerke().into_iter().find(|l| l.pfad == a.laufwerk) {
            Some(l) if l.serie == a.serie && l.bytes == a.bytes && (a.ort.is_empty() || l.ort == a.ort) && l.sperre.is_none() => {}
            _ => return fehler(Kennung::Laufwerk, "Das gewählte Laufwerk ist nicht mehr dasselbe oder in Gebrauch"),
        }
        // Alte UEFI-Einträge dieses Laufwerks entfernen, sonst entstehen doppelte. Andere Laufwerke bleiben unberührt.
        for (nr, name) in uefi_eintraege(&still(&["efibootmgr"])?, &eindeutig(partuuids(d), &oder_leer(&["lsblk", "-nro", "NAME,PARTUUID"]))) { self.zeile(&format!("Alter UEFI-Eintrag wird entfernt: {name}")); self.tu(&["efibootmgr", "-q", "-b", &nr, "-B"])?; }
        // Ende auf 1 MiB ausrichten: LUKS arbeitet mit Blöcken von 4096 Bytes
        let sektor: u64 = still(&["blockdev", "--getss", d])?.trim().parse().map_err(|_| std::io::Error::other("Sektorgrösse unlesbar"))?;
        let mib = (1 << 20) / sektor; let ende = (a.bytes / sektor / mib - 1) * mib - 1;
        self.tu(&["sgdisk", "--zap-all", d])?;
        // Festgelegt: 750 MB EFI, dazu /boot, zusammen 4 GB bei ext4 und 9 GB bei Btrfs. Ein Kernel samt Startabbild mit NVIDIA braucht rund 200 MB, bei Updates liegen kurz bis zu
        // sechs nebeneinander; bei Btrfs kommen die Kernel von bis zu neun Ständen dazu
        let start = format!("-n2:0:+{}M", a.dateisystem.start_gb() * 1024 - 750);
        self.tu(&["sgdisk", "-n1:0:+750M", "-t1:ef00", "-c1:EFI", &start, "-t2:8300", "-c2:Start", &format!("-n3:0:{ende}"), if a.laufwerk_passwort.is_some() { "-t3:8309" } else { "-t3:8304" }, "-c3:SuisseTux", d])?;
        self.tu(&["partprobe", d])?; self.tu(&["udevadm", "settle"])?;
        self.tu(&["wipefs", "-a", &self.esp, &self.boot, luks])?;
        self.tu(&["mkfs.fat", "-F32", "-n", "EFI", &self.esp])?;
        self.tu(&["mkfs.ext4", "-q", "-F", "-m", "0", "-L", "Start", &self.boot])?;
        self.fortschritt(0.3, "");
        if let Some(p) = &a.laufwerk_passwort {
            if a.schluessel { schluessel::uebertragen(luks, p)? } else { schluessel::luks_anlegen(luks, p)? }
            self.tu_mit(&["cryptsetup", "open", "--allow-discards", "--key-file", "-", luks, "cryptroot"], Some(p.lesen().as_bytes()), &[])?;
        }
        self.fortschritt(0.7, "");
        if a.dateisystem == Dateisystem::Btrfs { self.btrfs()? } else {
            self.tu(&["mkfs.ext4", "-q", "-F", "-m", "1", "-L", "SuisseTux", &self.sys])?;
            self.tu(&["mount", "-o", "noatime", &self.sys, M])?;
        }
        self.tu(&["mount", "--mkdir", "-o", "noatime", &self.boot, &format!("{M}/boot")])?;
        self.tu(&["mount", "--mkdir", "-o", "fmask=0077,dmask=0077", &self.esp, &format!("{M}/boot/efi")])?;
        if self.hw.swap_gb > 0 {
            if a.dateisystem == Dateisystem::Btrfs { self.tu(&["btrfs", "-q", "filesystem", "mkswapfile", "--size", &format!("{}g", self.hw.swap_gb), &format!("{M}{}", self.auslagerung())])? } else {
                let s = format!("{M}{}", self.auslagerung());
                self.tu(&["fallocate", "-l", &format!("{}G", self.hw.swap_gb), &s])?;
                fs::set_permissions(&s, Permissions::from_mode(0o600))?; self.tu(&["mkswap", "-q", &s])?;
            }
        }
        self.fortschritt(1.0, match (a.laufwerk_passwort.is_some(), a.dateisystem) { (true, Dateisystem::Btrfs) => "LUKS2, Btrfs", (true, _) => "LUKS2, ext4", (_, Dateisystem::Btrfs) => "Btrfs", _ => "ext4" });
        Ok(())
    }

    /// Auf Btrfs in einem eigenen Unterlaufwerk: Eine Auslagerungsdatei verträgt weder Snapshots noch Kopieren beim Schreiben
    fn auslagerung(&self) -> &'static str { if self.a.dateisystem == Dateisystem::Btrfs { "/swap/swapfile" } else { "/swapfile" } }
    /// Metadaten doppelt, Prüfsummen an (Vorgabe), Unterlaufwerke angelegt und eingehängt
    fn btrfs(&self) -> Erg<()> {
        self.tu(&["mkfs.btrfs", "-q", "-f", "-m", "dup", "-d", "single", "-L", "SuisseTux", &self.sys])?;
        self.tu(&["mount", "-o", BTRFS, &self.sys, M])?;
        for (n, _, _, rechte) in UNTER { let p = format!("{M}/{n}"); self.tu(&["btrfs", "-q", "subvolume", "create", &p])?; fs::set_permissions(&p, Permissions::from_mode(rechte))?; }
        // Platten virtueller Maschinen werden kreuz und quer beschrieben: ohne Kopieren beim Schreiben. Nur dort, denn damit fallen auch die Prüfsummen weg
        self.tu(&["chattr", "+C", &format!("{M}/@var_libvirt")])?;
        self.tu(&["umount", M])?;
        for (n, ort, mehr, _) in UNTER { self.tu(&["mount", "--mkdir", "-o", &format!("{BTRFS}{mehr},subvol={n}"), &self.sys, if ort == "/" { M.into() } else { format!("{M}{ort}") }.as_str()])?; }
        Ok(())
    }

    /// Wartet bei einem Netzausfall bis zu 15 Minuten; die Oberfläche zeigt das an. false: weiterhin kein Internet
    fn netz_abwarten(&self) -> bool {
        if netz::online() { return true }
        self.k.sende(&Antwort::NetzWarten(true)); self.zeile("Keine Internetverbindung, es wird gewartet");
        let ende = std::time::Instant::now() + std::time::Duration::from_secs(15 * 60);
        let da = loop { std::thread::sleep(std::time::Duration::from_secs(3)); if netz::online() { break true }
            if std::time::Instant::now() > ende { break false } };
        self.k.sende(&Antwort::NetzWarten(false)); if da { self.zeile("Internetverbindung ist wieder da") }
        da
    }
    /// Lädt und richtet Pakete im neuen System ein. apt meldet den Fortschritt über seine Statusleitung:
    /// „dlstatus:…:Prozent:…“ beim Laden, „pmstatus:…:Prozent:…“ beim Einrichten.
    fn pakete(&self, namen: &[&str], teil: (f64, f64)) -> Erg<()> {
        let befehl = [// Eigene Leitung für den Fortschritt: apt schliesst sie vor den Paketskripten, auf Leitung 1 fehlte denen die Ausgabe
            &["arch-chroot", M, "sh", "-c", "exec \"$0\" \"$@\" 3>&1", "apt-get", "install", "-y", "--no-install-recommends", "-o", "APT::Status-Fd=3", "-o", "Dpkg::Use-Pty=0", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "Acquire::Retries=3"], namen].concat();
        let umgebung = [("DEBIAN_FRONTEND", "noninteractive"), ("DEBCONF_NONINTERACTIVE_SEEN", "true")];
        // Paketserver sind manchmal kurz weg: bis zu drei Anläufe, schon Geladenes bleibt erhalten
        // Bei einem Netzausfall wird gewartet, das zählt nicht als Anlauf (höchstens zehnmal)
        let (mut anlauf, mut ausfaelle, mut letzter) = (1, 0, String::new());
        while anlauf <= 3 {
            self.zeile(&format!("$ {}", befehl.join(" ")));
            let mut eingerichtet = false; let mut zuletzt = 0u32;
            let r = laufend(&befehl, None, &umgebung, |z| {
                let Some((laden, prozent)) = apt_status(z) else { self.zeile(z); return };
                eingerichtet |= !laden;
                // Laden und Einrichten je zur Hälfte
                let t = prozent / 200.0 + if laden { 0.0 } else { 0.5 };
                let ganz = (t * 1000.0) as u32;
                if ganz > zuletzt { zuletzt = ganz; self.fortschritt(teil.0 + (teil.1 - teil.0) * t, &format!("{} %", (t * 100.0) as u32)); }
            });
            match r {
                Ok(()) => return Ok(()),
                Err(e) if eingerichtet => { self.zeile(&e); letzter = e; anlauf += 2; let _ = self.drin(&["dpkg", "--configure", "-a"]); }
                Err(e) => { self.zeile(&format!("Anlauf {anlauf} von 3 gescheitert")); letzter = e;
                    if !netz::online() && ausfaelle < 10 { ausfaelle += 1; if !self.netz_abwarten() { break } } else { std::thread::sleep(std::time::Duration::from_secs(5 * anlauf)); anlauf += 1; } }
            }
        }
        fehler(if netz::online() { Kennung::Installation } else { Kennung::KeinNetz }, letzter)
    }
    fn server(&self) -> std::sync::MutexGuard<'_, Auswahl> { self.server.lock().unwrap_or_else(PoisonError::into_inner) }
    fn serverliste(&self) -> Erg<()> { let (h, s) = { let s = self.server(); (s.haupt(), s.sicherheit()) }; schreibe("/etc/apt/suissetux-spiegel.txt", &h)?; schreibe("/etc/apt/suissetux-sicherheit.txt", &s) }
    fn paketlisten(&self) -> Erg<()> {
        for n in 1..=3 {
            if !self.netz_abwarten() { return fehler(Kennung::KeinNetz, "Keine Internetverbindung") }
            // Der erste Anlauf hat eine Frist: Tröpfelt der aktuellste Server, kommen die Listen vom schnellsten. Schon Geladenes bleibt.
            if n == 1 && let Some(frist) = { let s = self.server(); (!s.knapp).then(|| s.frist().to_string()) } {
                if self.drin(&["timeout", &frist, "apt-get", "update", "-o", "APT::Update::Error-Mode=any"]).is_ok() { return Ok(()) }
                self.server().ausweichen(); self.serverliste()?; self.zeile("Paketlisten kamen nicht rechtzeitig an, sie kommen jetzt vom schnellsten Server"); continue
            }
            // „any“: auch eine einzelne nicht erreichbare Quelle ist ein Fehler, sonst fehlten Programme unbemerkt
            match self.drin(&["apt-get", "update", "-o", "APT::Update::Error-Mode=any", "-o", "Acquire::Retries=3"]) { Ok(()) => return Ok(()), Err(e) if n == 3 => return Err(e), Err(_) => std::thread::sleep(std::time::Duration::from_secs(4 * n)) }
        }
        Ok(())
    }

    fn grundsystem(&self, luks: &str) -> Erg<()> {
        // Eine falsche Uhr macht gültige Signaturen ungültig
        for _ in 0..15 { if still(&["timedatectl", "show", "-p", "NTPSynchronized", "--value"]).is_ok_and(|s| s.trim() == "yes") { break } std::thread::sleep(std::time::Duration::from_secs(1)); }
        if !self.netz_abwarten() { return fehler(Kennung::KeinNetz, "Keine Internetverbindung") }
        // Das Grundsystem kommt ganz vom schnellsten Server; was es Neueres gibt, holt apt gleich danach
        let schnell = self.server().pakete[0].clone(); let schnell = schnell.as_str();
        self.fortschritt(0.02, "");
        let quelle = |s: &str, suite: &str| format!("deb [signed-by=/usr/share/keyrings/debian-archive-keyring.gpg] {s} {suite} {TEILE}");
        // Kleinster Kern des Systems. Alles Weitere richtet apt im neuen System selbst ein, dann stimmen auch die Diensteinträge.
        self.tu_mit(&["mmdebstrap", "--mode=root", "--variant=apt", "--skip=check/empty", "--include=ca-certificates,locales,tzdata,debian-archive-keyring,gpgv", "trixie", M,
            &quelle(schnell, "trixie"), &quelle(schnell, "trixie-updates")], None, &[("TMPDIR", "/run")])?;
        self.fortschritt(0.35, "");
        // Quellen: apt nimmt je für Listen und Pakete den ersten Server und bei Störungen von selbst den nächsten
        let _ = fs::remove_file(format!("{M}/etc/apt/sources.list"));
        self.serverliste()?;
        schreibe("/etc/apt/sources.list.d/debian.sources", &format!("Types: deb\nURIs: mirror+file:/etc/apt/suissetux-spiegel.txt\nSuites: trixie trixie-updates trixie-backports\nComponents: {TEILE}\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n\nTypes: deb\nURIs: mirror+file:/etc/apt/suissetux-sicherheit.txt\nSuites: trixie-security\nComponents: {TEILE}\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n"))?;
        self.tu(&["mount", "--bind", "--mkdir", "-o", "ro", EIGENE, &format!("{M}{EIGENE}")])?;
        schreibe(EIGENE_QUELLE, &format!("Types: deb\nURIs: file:{EIGENE}\nSuites: ./\nSigned-By: {EIGENE}/suissetux.gpg\n"))?;
        self.einstellungen(luks)?;
        self.drin(&["dpkg", "--add-architecture", "i386"])?;   // Steam und viele Spiele brauchen 32-Bit-Bibliotheken
        self.paketlisten()?;
        // Bringt Name, Paketregeln (was aus den Backports kommt, Firefox und Thunderbird von Mozilla) und die Schlüssel der übrigen Quellen
        self.pakete(&["suissetux-release"], (0.40, 0.42))?;
        self.paketlisten()?;
        // Das Grundsystem auf den neusten Stand bringen; meist ist nichts zu tun. Klappt es nicht, kommt es später als gewöhnliches Update.
        let auf = ["arch-chroot", M, "apt-get", "upgrade", "-y", "--with-new-pkgs", "--no-install-recommends", "-o", "Dpkg::Use-Pty=0", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"];
        if self.tu_mit(&auf, None, &[("DEBIAN_FRONTEND", "noninteractive"), ("DEBCONF_NONINTERACTIVE_SEEN", "true")]).is_err() { let _ = self.drin(&["dpkg", "--configure", "-a"]); }
        self.fortschritt(0.48, "");
        #[allow(unused_mut)] let mut p = pakete::liste(pakete::GRUND);
        #[cfg(feature = "pruefung")] p.push("openssh-server");
        self.pakete(&p, (0.48, 1.0))?;
        self.fortschritt(1.0, "SuisseTux"); Ok(())
    }

    fn einstellungen(&self, luks: &str) -> Erg<()> {
        let (a, s, t) = (self.a, self.spr, self.tas);
        let f = fstab(self.a.dateisystem, &self.sys_uuid, &uuid(&self.boot)?, &uuid(&self.esp)?, (self.hw.swap_gb > 0).then(|| self.auslagerung()));
        schreibe("/etc/fstab", &f)?;
        let ort = format!("{M}/etc/localtime"); let _ = fs::remove_file(&ort); symlink(format!("/usr/share/zoneinfo/{}", a.zeitzone), ort)?;
        schreibe("/etc/timezone", &format!("{}\n", a.zeitzone))?;
        // Einheiten unabhängig von der Sprache: Masse, Papier
        let mass = match (a.metrisch, s.locale) { (true, "en_US") => "en_GB", (true, l) => l, (false, _) => "en_US" };
        let gebiete = [s.locale, mass, "en_US"];
        aendere("/etc/locale.gen", |z| gebiete.iter().any(|g| z.trim_start_matches(['#', ' ']).starts_with(&format!("{g}.UTF-8 UTF-8"))).then(|| z.trim_start_matches(['#', ' ']).to_owned()))?;
        // /etc/default/locale und /etc/vconsole.conf sind Verweise auf diese beiden Dateien
        schreibe("/etc/locale.conf", &format!("LANG={}.UTF-8\nLC_MEASUREMENT={mass}.UTF-8\nLC_PAPER={mass}.UTF-8\n", s.locale))?;
        schreibe("/etc/default/keyboard", &format!("XKBMODEL=\"pc105\"\nXKBLAYOUT=\"{}\"\nXKBVARIANT=\"{}\"\nXKBOPTIONS=\"\"\nBACKSPACE=\"guess\"\n", t.xkb, t.variante))?;
        for (weg, ziel) in [("/etc/default/locale", "../locale.conf"), ("/etc/vconsole.conf", "default/keyboard")] {
            let p = format!("{M}{weg}"); let _ = fs::remove_file(&p); symlink(ziel, p)?;
        }
        schreibe("/etc/xdg/kxkbrc", &format!("[Layout]\nLayoutList={}\nVariantList={}\nUse=true\n", t.xkb, t.variante))?;
        schreibe("/etc/hostname", &format!("{}\n", a.rechner))?;
        schreibe("/etc/hosts", &format!("127.0.0.1 localhost\n127.0.1.1 {}\n\n::1 localhost ip6-localhost ip6-loopback\nff02::1 ip6-allnodes\nff02::2 ip6-allrouters\n", a.rechner))?;
        self.drin(&["locale-gen"])?;
        // GRUB schreibt die UEFI-Einträge nie selbst um; das macht einmalig dieser Installer. Der Ausweichweg EFI/BOOT wird mitgepflegt.
        self.tu_mit(&["arch-chroot", M, "debconf-set-selections"], Some(b"grub-efi-amd64 grub2/update_nvram boolean false\ngrub-efi-amd64 grub2/force_efi_extra_removable boolean true\n"), &[])?;
        self.startvorgaben(luks)
    }
    fn startvorgaben(&self, luks: &str) -> Erg<()> {
        // Treiber jeder eingebauten Karte schon im Startabbild laden: Das Startbild beginnt gleich darauf, ein späterer Wechsel wäre als schwarze Lücke sichtbar
        let mut module = self.g.module.clone();
        if self.g.nvidia == Nvidia::Aktuell { module.extend(["nvidia", "nvidia_modeset", "nvidia_uvm", "nvidia_drm"]) }
        // Alte NVIDIA: nouveau kommt über ein eigenes dracut-Modul (suissetux-boot) ohne die 100 MB Firmware neuerer Karten
        let mut zeilen = String::new();
        if !module.is_empty() { zeilen += &format!("force_drivers+=\" {} \"\n", module.join(" ")) }
        if self.g.nvidia == Nvidia::Alt { zeilen += "suissetux_nouveau=yes\nadd_dracutmodules+=\" suissetux-nouveau \"\n" }
        if !zeilen.is_empty() { schreibe("/etc/dracut.conf.d/60-grafik.conf", &format!("# Vom Installer: Treiber der eingebauten Grafikkarten\n{zeilen}"))?; }
        if self.g.nvidia == Nvidia::Aktuell {
            schreibe("/etc/modprobe.d/suissetux-nvidia.conf", "options nvidia_drm modeset=1 fbdev=1\noptions nvidia NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\n")?;
        }
        // password-cache=no: sonst probiert das Startbild falsche PINs sekundenlang als Passwort durch. tries=0: Nach drei falschen Passwörtern gäbe systemd sonst auf, und nur hartes Ausschalten hülfe
        #[allow(unused_mut)] let mut zeile = if self.a.laufwerk_passwort.is_some() { format!("rd.luks.name={}=cryptroot rd.luks.options=password-cache=no,tries=0,discard", uuid(luks)?) } else { String::new() };
        #[cfg(feature = "pruefung")] if std::env::var_os("PRUEF_KONSOLE").is_some() { zeile += " console=tty0 console=ttyS0,115200" }
        schreibe("/etc/default/grub.d/60-laufwerk.cfg", &format!("# Vom Installer: dieses Laufwerk beim Start entsperren\nGRUB_CMDLINE_LINUX=\"{zeile}\"\n"))
    }

    fn nvidia_fehlt(&self) -> bool { self.ohne_nvidia.load(std::sync::atomic::Ordering::Relaxed) }
    /// Secure Boot lässt das eben gebaute Kernelmodul erst zu, wenn der Mensch dessen Schlüssel beim nächsten Start einmal bestätigt. Hier wird er angemeldet; der Code dafür steht nur auf dem Bildschirm
    fn freigabe(&self) {
        let x3d = || fs::read_dir(format!("{M}/usr/lib/modules")).into_iter().flatten().flatten().any(|k| fs::read_dir(k.path().join("updates/dkms")).into_iter().flatten().flatten().any(|m| m.file_name().to_string_lossy().starts_with("amd_3d_vcache.ko")));
        if (self.g.nvidia != Nvidia::Aktuell || self.nvidia_fehlt()) && !(self.hw.x3d && x3d()) { return }
        match still(&["arch-chroot", M, "/usr/lib/suissetux/modulschluessel", "freigeben"]) {
            Ok(c) if !c.trim().is_empty() => { self.zeile("Secure Boot: Schlüssel der Kernelmodule angemeldet"); self.k.sende(&Antwort::Freigabe(Geheim::neu(c.trim()))) }
            Ok(_) => {} // Secure Boot ist aus, oder der Schlüssel gilt schon
            // Kein Grund zum Abbrechen: Es fehlt nur die Bevorzugung des Caches, oder nouveau zeigt das Bild, und nach der Anmeldung kommt die Anleitung noch einmal
            Err(e) => self.zeile(&format!("Secure Boot: Schlüssel nicht angemeldet: {}", e.text)),
        }
    }

    fn treiber(&self) -> Erg<()> {
        // Bootmenü-Aussehen und Entsperrprogramm vor dem Kernel: so ist schon das erste Startabbild richtig
        let mut p = vec!["suissetux-boot", "suissetux-schluessel"];
        // Ohne dieses Programm lässt dracut Btrfs aus dem Startabbild weg
        if self.a.dateisystem == Dateisystem::Btrfs { p.push("btrfs-progs") }
        self.pakete(&p, (0.0, 0.1))?;
        // Hauptkernel aus den Backports, daneben der Kernel von Trixie für den Notfall
        let mit_nvidia = self.g.nvidia == Nvidia::Aktuell; let mut frage = vec!["arch-chroot", M, "/usr/lib/suissetux/notkernel", "zeigen"]; if mit_nvidia || self.hw.x3d { frage.push("--kopfdateien") }
        let not = still(&frage)?; let mut p = pakete::liste(pakete::KERNEL); p.extend(not.lines()); p.extend(pakete::treiber(&self.g));
        self.pakete(&p, (0.1, if mit_nvidia { 0.4 } else { 1.0 }))?;
        if mit_nvidia {
            // Der Treiber kommt direkt von NVIDIA. Fällt deren Server aus, soll daran keine Installation scheitern: Dann zeigt nouveau das Bild, und Sui-Software holt den Treiber nach
            let p = pakete::liste(pakete::NVIDIA); let (vor, nach): (Vec<&str>, Vec<&str>) = p.into_iter().partition(|p| p.starts_with("suissetux-") || p.starts_with("linux-"));
            self.pakete(&vor, (0.4, 0.45))?;
            if let Err(e) = self.paketlisten().and_then(|()| self.pakete(&nach, (0.45, 1.0))) {
                self.zeile(&format!("NVIDIA-Treiber fehlt vorerst: {}", e.text)); self.ohne_nvidia.store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = self.drin(&["dpkg", "--configure", "-a"]); let _ = self.drin(&["apt-get", "-y", "-f", "install"]);
            }
            schreibe("/etc/environment.d/90-gaming.conf", include_str!("../dateien/gaming.conf"))?;
        }
        // Ryzen mit grossem Cache auf einem Teil der Kerne: AMDs Treiber dazu baut suissetux-boot in Sekunden, und der Dienst darin stellt ihn bei jedem Start ein. Ohne ihn läuft alles, nur etwas langsamer in Spielen
        if self.hw.x3d {
            let r = self.pakete(&["linux-headers-amd64", "dkms", "mokutil"], (1.0, 1.0)).and_then(|()| self.drin(&["/usr/lib/suissetux/x3d", "bauen"]));
            if let Err(e) = r { self.zeile(&format!("X3D-Treiber fehlt vorerst: {}", e.text)); let _ = self.drin(&["dpkg", "--configure", "-a"]); let _ = self.drin(&["apt-get", "-y", "-f", "install"]); }
        }
        // Mit Version, wie sie wirklich installiert ist
        let mesa = version("mesa-vulkan-drivers").or_else(|| version("libgl1-mesa-dri")); let mit = |n: &str, v: Option<String>| v.map_or(n.into(), |v| format!("{n} {v}")); let t = match (self.g.nvidia, self.g.amd, self.g.intel) {
            (Nvidia::Aktuell, ..) if !self.nvidia_fehlt() => mit("NVIDIA", version("nvidia-driver")), (Nvidia::Aktuell, ..) => mit("nouveau, Mesa", mesa), (Nvidia::Alt, ..) => mit("nouveau, Mesa", mesa),
            (_, true, _) => mit("AMD, Mesa", mesa), (_, _, true) => mit("Intel, Mesa", mesa), _ => mit("Mesa", mesa) };
        self.zeile(&format!("Installierter Grafiktreiber: {t}")); self.fortschritt(1.0, &t);
        Ok(())
    }

    fn programme(&self) -> Erg<()> {
        let mut p = pakete::programme(self.spr, self.a.dateisystem);
        if self.a.finger { p.extend(pakete::finger(finger::cs9711()).iter().map(|x| (*x).to_owned())) }
        self.pakete(&p.iter().map(String::as_str).collect::<Vec<_>>(), (0.0, 1.0))?;
        // Mit DVD-Laufwerk auch der Baustein für kopiergeschützte DVDs. Er wird bei VideoLAN geholt und hier gebaut; klappt das nicht, fehlt nur er
        if fs::read_dir("/sys/class/block")?.flatten().any(|e| e.file_name().to_string_lossy().starts_with("sr")) && let Err(e) = self.drin(&["/usr/lib/suissetux/dvd-einrichten"]) { eprintln!("DVD-Baustein fehlt: {}", e.text) }
        self.fortschritt(1.0, ""); Ok(())
    }

    fn bootmenue(&self) -> Erg<()> {
        // Der Ordner heisst „debian“, weil das von Debian signierte GRUB seine Einstellungen nur dort sucht
        self.drin(&["grub-install", "--target=x86_64-efi", "--efi-directory=/boot/efi", "--bootloader-id=debian", "--uefi-secure-boot", "--no-nvram", "--force-extra-removable", "--recheck"])?;
        // Kennzeichen zuerst: Ohne es fasst uefi-eintrag nichts an. Es wird im Abschluss mit den endgültigen Angaben erneuert
        schreibe(&format!("/boot/efi/EFI/debian/{}", systeme::KENNUNG), &systeme::kennung(&fs::read_to_string(format!("{M}/usr/lib/os-release"))?))?; self.drin(&["/usr/lib/suissetux/uefi-eintrag", "name"])?;
        self.fortschritt(0.3, "");
        self.tu(&["efibootmgr", "-q", "--create", "--disk", &self.a.laufwerk, "--part", "1", "--label", "SuisseTux", "--loader", "\\EFI\\debian\\shimx64.efi"])?;
        self.drin(&["/usr/lib/suissetux/bootmenue"])?;
        self.fortschritt(1.0, "GRUB"); Ok(())
    }

    fn konto(&self) -> Erg<()> {
        let a = self.a;
        // Rechtschreibung, Browser und Startbild in der gewählten Sprache; vor dem Konto, weil auch dessen Vorlage dazugehört
        self.drin(&["/usr/lib/suissetux/sprache-anwenden"])?;
        // Datengrössen in kB, MB, GB (SI, Wert 2). KDE liest das nur aus der Datei des Benutzers, darum über die Vorlage für neue Konten.
        if a.metrisch { schreibe("/etc/skel/.config/kdeglobals", "[Locale]\nBinaryUnitDialect=2\n")?; }
        self.drin(&["useradd", "--create-home", "--groups", &gruppen(&fs::read_to_string(format!("{M}/etc/group"))?), "--shell", "/bin/bash", &format!("--comment={}", a.anzeigename.trim()), &a.benutzer])?;
        let z = Zeroizing::new(format!("{}:{}\n", a.benutzer, a.passwort.lesen()));
        self.tu_mit(&["arch-chroot", M, "chpasswd"], Some(z.as_bytes()), &[])?;
        // Mit Fingerabdruck gibt es keine feste automatische Anmeldung: sie gilt nur, wenn der Finger beim Start erkannt wurde
        if a.finger { finger::uebertragen(&a.benutzer, M)?; schreibe("/etc/suissetux/fingerabdruck.conf", &format!("BENUTZER={}\n", a.benutzer))?; }
        else if a.autologin { schreibe(ANMELDUNG, &format!("[Autologin]\nUser={}\n", a.benutzer))?; }
        // Vorgewählte Sitzung beim ersten Mal, danach merkt sich SDDM die zuletzt benutzte. Auch die automatische Anmeldung richtet sich danach
        let s = SITZUNGEN.into_iter().find(|s| Path::new(&format!("{M}{s}")).is_file()).unwrap_or(SITZUNGEN[1]); schreibe(SDDM_STAND, &format!("[Last]\nSession={s}\n"))?;
        // Offen ist nur KDE Connect (Handy im eigenen Netz). Regeln werden nur geschrieben, die Firewall startet erst im neuen System
        for r in [&["ufw", "default", "deny", "incoming"][..], &["ufw", "default", "allow", "outgoing"]] { self.drin(r)?; }
        for n in HEIMNETZE { for art in ["tcp", "udp"] { self.drin(&["ufw", "allow", "from", n, "to", "any", "port", "1714:1764", "proto", art, "comment", "KDE Connect"])?; } }
        #[cfg(feature = "pruefung")] self.drin(&["ufw", "allow", "22/tcp"])?;
        aendere("/etc/ufw/ufw.conf", |z| z.starts_with("ENABLED=").then(|| "ENABLED=yes".into()))?;
        self.drin(&[&["systemctl", "enable"], pakete::DIENSTE].concat())?;
        // WLAN-Zugang übernehmen
        if Path::new(netz::WLAN_DATEI).is_file() {
            let ziel = format!("{M}/etc/NetworkManager/system-connections/wlan.nmconnection");
            fs::copy(netz::WLAN_DATEI, &ziel)?; fs::set_permissions(ziel, Permissions::from_mode(0o600))?;
        }
        #[cfg(feature = "pruefung")] { self.drin(&["systemctl", "enable", "ssh"])?; self.tu(&["install", "-Dm600", "/root/.ssh/authorized_keys", &format!("{M}/root/.ssh/authorized_keys")])?; }
        self.fortschritt(1.0, &a.benutzer); Ok(())
    }

    fn abschluss(&self, luks: &str) -> Erg<()> {
        let schlecht = |t: String| fehler(Kennung::Installation, t);
        // Startabbilder und Menü mit den endgültigen Einstellungen
        self.drin(&["dracut", "--force", "--regenerate-all"])?;
        self.drin(&["update-grub"])?;
        // Damit ein späterer Installer dieses System auch verschlüsselt erkennt, siehe systeme.rs. Nicht in einen eigenen Ordner EFI/suissetux: dorthin legte fwupd sonst seine Dateien
        let kennung = systeme::kennung(&fs::read_to_string(format!("{M}/usr/lib/os-release"))?);
        for o in ["/boot", "/boot/efi/EFI/debian"] { schreibe(&format!("{o}/{}", systeme::KENNUNG), &kennung)?; }
        // Welcher Fassung der Hinweise zugestimmt wurde. Ohne Namen; der Text dazu liegt in /usr/share/doc/suissetux
        schreibe("/var/lib/suissetux/hinweise", &format!("Den Hinweisen zu Nutzung und Haftung wurde bei der Installation zugestimmt.\nFassung: {}\nSprache: {}\nZeit: {}\n", self.a.hinweise, self.a.sprache, oder_leer(&["date", "-Iseconds"]).trim()))?;
        // Ausgangslage für den Startwächter: ab jetzt fällt jede fremde Änderung an den Startdateien auf
        self.drin(&["/usr/lib/suissetux/startwaechter", "annehmen"])?;
        self.fortschritt(0.5, "");
        // Eigene Pakete vom Medium übernehmen, danach das Medium abmelden
        self.tu(&["install", "-dm755", &format!("{M}{BLEIBT}")])?; self.tu(&["cp", "-r", "--no-preserve=ownership", &format!("{EIGENE}/."), &format!("{M}{BLEIBT}/")])?; self.tu(&["chmod", "-R", "u=rwX,go=rX", &format!("{M}{BLEIBT}")])?;
        schreibe(BLEIBT_QUELLE, &format!("Types: deb\nURIs: file:{BLEIBT}\nSuites: ./\nSigned-By: {BLEIBT}/suissetux.gpg\n"))?;
        fs::remove_file(format!("{M}{EIGENE_QUELLE}"))?; self.tu(&["umount", &format!("{M}{EIGENE}")])?; let _ = fs::remove_dir(format!("{M}{EIGENE}"));
        self.drin(&["apt-get", "update", "-o", &format!("Dir::Etc::sourcelist={BLEIBT_QUELLE}"), "-o", "Dir::Etc::sourceparts=-", "-o", "APT::Get::List-Cleanup=0"])?; self.drin(&["apt-get", "clean"])?;
        // Startdateien: beide Kernel mit je einem Startabbild
        let boot = format!("{M}/boot"); let konf = fs::read_to_string(format!("{boot}/grub/grub.cfg"))?;
        let mut kerne = vec![]; for e in fs::read_dir(&boot)? { if let Some(v) = e?.file_name().to_string_lossy().strip_prefix("vmlinuz-") { kerne.push(v.to_owned()) } }
        if kerne.len() < 2 { return schlecht(format!("Es fehlt ein Kernel, vorhanden: {}", kerne.join(", "))) }
        let kennung = if self.a.laufwerk_passwort.is_some() { format!("rd.luks.name={}=cryptroot", uuid(luks)?) } else { format!("root=UUID={}", self.sys_uuid) };
        if !konf.contains(&kennung) || !konf.contains("SuisseTux") { return schlecht("Der Eintrag im Bootmenü ist unvollständig".into()) }
        if !konf.contains("--class sx-start") || !Path::new(&format!("{boot}/grub/themes/suissetux/icons/sx-start.png")).is_file() { return schlecht("Die Beschriftung im Bootmenü fehlt".into()) }
        for d in ["debian/shimx64.efi", "debian/grubx64.efi", "debian/grub.cfg", "BOOT/BOOTX64.EFI"] { if !Path::new(&format!("{boot}/efi/EFI/{d}")).is_file() { return schlecht(format!("Startdatei {d} fehlt")) } }
        // In die Startabbilder schauen: ohne diese Teile startet das System nicht
        let btrfs = self.a.dateisystem == Dateisystem::Btrfs;
        if btrfs && konf.matches("rootflags=subvol=@ ").count() < kerne.len() { return schlecht("Im Bootmenü fehlt das Unterlaufwerk des Systems".into()) }
        let mut noetig = vec![if btrfs { "btrfs.ko" } else { "ext4.ko" }, "suissetux.script", "nvme.ko"];
        if self.a.laufwerk_passwort.is_some() { noetig.extend(["dm-crypt.ko", "systemd-cryptsetup", "suissetux/entsperren", "50-suissetux-schluessel.conf", "libfido2.so"]) }
        // Der Treiber jeder Grafikkarte muss drin sein, sonst flackert der Start
        let karten: Vec<String> = self.g.module.iter().map(|m| format!("{m}.ko")).collect(); noetig.extend(karten.iter().map(String::as_str));
        if self.g.nvidia == Nvidia::Alt { noetig.push("nouveau.ko") }
        for v in &kerne {
            if !konf.contains(&format!("vmlinuz-{v}")) { return schlecht(format!("Kernel {v} fehlt im Bootmenü")) }
            let drin = still(&["arch-chroot", M, "lsinitrd", &format!("/boot/initrd.img-{v}")])?;
            // Hat dieser Kernel ein Modul von NVIDIA, gehört es auch in sein Startabbild
            if self.g.nvidia == Nvidia::Aktuell && fs::read_dir(format!("{M}/usr/lib/modules/{v}/updates/dkms")).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("nvidia-drm.ko"))) && !drin.contains("nvidia-drm.ko") { return schlecht(format!("Im Startabbild von {v} fehlt nvidia-drm.ko")) }
            let eingebaut = fs::read_to_string(format!("{M}/usr/lib/modules/{v}/modules.builtin")).unwrap_or_default();
            if let Some(f) = noetig.iter().find(|n| !drin.contains(&format!("/{n}")) && !eingebaut.contains(&format!("/{n}"))) { return schlecht(format!("Im Startabbild {v} fehlt {f}")) }
        }
        self.drin(&["findmnt", "--verify"])?;
        // Lesbare Paketquellen: sonst gäbe es nie eine Aktualisierung
        self.drin(&["apt-cache", "policy"])?;
        // Das Passwort muss das Laufwerk öffnen, auch wenn ein Schlüssel eingerichtet ist
        if let Some(p) = &self.a.laufwerk_passwort {
            self.tu_mit(&["cryptsetup", "open", "--test-passphrase", "--disable-external-tokens", "--key-file", "-", luks], Some(p.lesen().as_bytes()), &[])?;
            let z = still(&["systemd-cryptenroll", luks])?; let hat = |t: &str| z.lines().any(|l| l.split_whitespace().nth(1) == Some(t));
            if !hat("password") || (self.a.schluessel && !hat("fido2")) { return schlecht("Zugänge des Laufwerks unvollständig".into()) }
        }
        if !still(&["arch-chroot", M, "passwd", "-S", &self.a.benutzer])?.split_whitespace().nth(1).is_some_and(|x| x == "P") { return schlecht("Das Passwort des Kontos fehlt".into()) }
        if self.a.finger {
            for p in [format!("{FINGER}/{}", self.a.benutzer).as_str(), "/etc/suissetux/fingerabdruck.conf", "/usr/lib/x86_64-linux-gnu/security/pam_suissetux_finger.so", "/etc/pam.d/sddm-autologin", "/usr/lib/suissetux/fingerabdruck-anmelden", "/usr/lib/suissetux/fingerabdruck-versiegeln", "/usr/lib/systemd/system/graphical.target.wants/suissetux-fingerabdruck.service"] {
                if !Path::new(&format!("{M}{p}")).exists() { return schlecht(format!("Für den Fingerabdruck fehlt {p}")) }
            }
            if Path::new(&format!("{M}{ANMELDUNG}")).exists() { return schlecht("Automatische Anmeldung ohne Fingerprüfung".into()) }
        }
        self.drin(&[&["systemctl", "is-enabled", "--quiet"], pakete::DIENSTE].concat())?;
        // Paketverwaltung ohne offene Punkte
        self.drin(&["apt-get", "check"])?;
        let offen = still(&["arch-chroot", M, "dpkg", "--audit"])?; if !offen.trim().is_empty() { return schlecht(format!("Unfertige Pakete: {}", offen.trim())) }
        // Namensauflösung über systemd-resolved. Während der Installation liegt hier die Datei des Live-Systems, darum kann das Paket den Verweis nicht selbst anlegen.
        let r = format!("{M}/etc/resolv.conf"); let _ = fs::remove_file(&r); symlink("../run/systemd/resolve/stub-resolv.conf", r)?;
        // Genau ein Eintrag im UEFI für dieses Laufwerk
        let e = uefi_eintraege(&still(&["efibootmgr"])?, &partuuids(&self.a.laufwerk));
        if e.len() != 1 { return schlecht(format!("Im UEFI stehen {} Einträge statt einem", e.len())) }
        // Ganz am Schluss, wenn alles stimmt: Der Werkzustand hält genau dieses System fest
        if btrfs {
            // Der Verweis oben ist fertig und soll so in den Werkzustand; arch-chroot legt sein Ziel in /run nur für diesen Aufruf an
            self.fortschritt(0.9, ""); self.tu(&["arch-chroot", M, "/usr/lib/suissetux/staende", "installation"])?; self.tu(&["arch-chroot", M, "/usr/lib/suissetux/startwaechter", "annehmen"])?;
            let k = fs::read_to_string(format!("{boot}/grub/grub.cfg"))?; let s = fs::read_to_string(format!("{boot}/grub/sx-staende.cfg"))?; if !k.contains("'sx-staende'") || !s.contains("rootflags=subvol=@stand-1 ") { return schlecht("Der Werkzustand fehlt im Bootmenü".into()) }
        }
        self.freigabe();
        self.fortschritt(1.0, ""); Ok(())
    }
}
/// Bei Btrfs steht für `/` bewusst kein Unterlaufwerk: Es kommt von der Kernelzeile. Startet ein früherer Stand zur Probe, ist es ein anderes, und das Einhängen scheiterte sonst
fn fstab(d: Dateisystem, sys: &str, boot: &str, esp: &str, auslagerung: Option<&str>) -> String {
    let mut f = match d {
        Dateisystem::Ext4 => format!("UUID={sys} / ext4 noatime,errors=remount-ro 0 1\n"),
        Dateisystem::Btrfs => UNTER.iter().map(|(n, ort, mehr, _)| if *ort == "/" { format!("UUID={sys} / btrfs {BTRFS} 0 0\n") } else { format!("UUID={sys} {ort} btrfs {BTRFS}{mehr},subvol={n} 0 0\n") }).collect(),
    };
    // Zum Starten braucht der PC diese beiden nicht mehr: Ist eine beschädigt, geht es trotzdem weiter bis zur Anmeldung, statt im Notfallmodus zu enden. Gewartet wird auf sie wie bisher
    const WEITER: &str = "nofail,x-systemd.device-timeout=15s,x-systemd.before=local-fs.target";
    f += &format!("UUID={boot} /boot ext4 noatime,nosuid,nodev,noexec,{WEITER} 0 2\nUUID={esp} /boot/efi vfat nosuid,nodev,noexec,fmask=0077,dmask=0077,utf8,{WEITER} 0 2\n");
    if let Some(a) = auslagerung { f += &format!("{a} none swap defaults 0 0\n") } f
}
/// Statuszeile von apt: (lädt gerade, Prozent)
fn apt_status(z: &str) -> Option<(bool, f64)> {
    let mut f = z.splitn(4, ':'); let art = f.next()?; if art != "dlstatus" && art != "pmstatus" { return None }
    f.next()?; let p: f64 = f.next()?.parse().ok()?; Some((art == "dlstatus", p.clamp(0.0, 100.0)))
}
/// Nur Gruppen, die es im neuen System gibt: sonst scheiterte das Anlegen des Kontos
fn gruppen(datei: &str) -> String {
    ["sudo", "adm", "cdrom", "dip", "plugdev", "lpadmin", "scanner", "gamemode"].into_iter().filter(|g| datei.lines().any(|z| z.split(':').next() == Some(g))).collect::<Vec<_>>().join(",")
}

/// Version eines Pakets im neuen System, ohne den Anhang der Distribution: „620.70.10-1“ → „620.70.10“
fn version(paket: &str) -> Option<String> {
    let o = std::process::Command::new("dpkg-query").args([&format!("--admindir={M}/var/lib/dpkg"), "-W", "-f", "${Version}\n", paket]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?; nur_version(String::from_utf8_lossy(&o.stdout).lines().next()?)
}
fn nur_version(v: &str) -> Option<String> { let v = v.split_once(':').map_or(v, |(_, v)| v); let v = v.split(['-', '~', '+']).next()?.trim(); (!v.is_empty()).then(|| v.to_owned()) }
#[cfg(test)]
mod tests {
    use super::*;
    // Was im Installer neben den Schritten steht, nennt nie die Marke eines anderen Systems (Wissen/05)
    #[test] fn fortschritt_ohne_fremde_marke() { for z in include_str!("install.rs").lines().filter(|z| z.contains("fortschritt(") && !z.contains("fn ")) { assert!(!z.contains(concat!("Ubu", "ntu")) && !z.contains("Canonical"), "{z}"); } }
    #[test] fn versionen() { assert_eq!(nur_version("620.70.10-1").as_deref(), Some("620.70.10")); assert_eq!(nur_version("1:26.2.4~rc1-1~bpo13+1").as_deref(), Some("26.2.4")); assert_eq!(nur_version(""), None); }
    #[test] fn uefi() {
        let l = "BootCurrent: 0001\nBootOrder: 0003,0001\nBoot0001* Windows Boot Manager\tHD(1,GPT,aaaaaaaa-0000-0000-0000-000000000001,0x800,0x32000)/\\EFI\\X\nBoot0003* Limine\tHD(1,GPT,BBBBBBBB-0000-0000-0000-000000000002,0x800,0xc00000)/\\EFI\\limine\nBoot0004  Alt\tHD(1,GPT,bbbbbbbb-0000-0000-0000-000000000002,0x800,0xc00000)/\\x\n";
        let u = ["bbbbbbbb-0000-0000-0000-000000000002".to_owned()];
        assert_eq!(uefi_eintraege(l, &u), [("0003".into(), "Limine".into()), ("0004".into(), "Alt".into())]);
        assert!(uefi_eintraege(l, &[]).is_empty() && uefi_eintraege(l, &[String::new()]).is_empty());
    }
    fn auftrag() -> Auftrag { Auftrag { laufwerk: "/dev/x".into(), benutzer: "alex".into(), anzeigename: "Alex".into(), passwort: Geheim::neu("test12345"), rechner: "alex-pc".into(), sprache: "de_CH".into(), tastatur: "ch".into(), zeitzone: "Europe/Zurich".into(), hinweise: herkunft::fassung(), ..Default::default() } }
    /// Ohne Zustimmung zu genau diesem Text gibt es keine Installation
    #[test] fn nur_mit_zustimmung() {
        assert!(pruefen(&auftrag()).is_ok()); for h in ["", "ja", "0000000000000000"] { let e = pruefen(&Auftrag { hinweise: h.into(), ..auftrag() }).err().expect(h); assert!(e.text.contains("Nutzung und Haftung"), "{h}") }
    }
    #[test] fn apt() {
        assert_eq!(apt_status("dlstatus:3:12.5:Lade 3 von 10"), Some((true, 12.5))); assert_eq!(apt_status("pmstatus:libc6:100.0000:Installiert"), Some((false, 100.0)));
        for z in ["Setting up x ...", "pmerror:x:1:y", "dlstatus:x", ""] { assert_eq!(apt_status(z), None, "{z}") }
    }
    #[test] fn fstab_je_dateisystem() {
        let b = fstab(Dateisystem::Btrfs, "S", "B", "E", Some("/swap/swapfile")); assert!(b.starts_with("UUID=S / btrfs noatime,compress=zstd:1 0 0\nUUID=S /home btrfs noatime,compress=zstd:1,subvol=@home 0 0\n")); assert!(b.contains("UUID=S /.snapshots btrfs noatime,compress=zstd:1,nosuid,nodev,noexec,subvol=@snapshots 0 0\n") && b.ends_with("/swap/swapfile none swap defaults 0 0\n") && !b.contains("subvolid") && !b.contains("subvol=@ "));
        assert_eq!(b.lines().count(), UNTER.len() + 3); assert!(b.lines().all(|z| z.split(' ').count() == 6)); assert!(UNTER.windows(2).all(|w| w[0].1 != w[1].1));
        assert_eq!(fstab(Dateisystem::Ext4, "S", "B", "E", None), "UUID=S / ext4 noatime,errors=remount-ro 0 1\nUUID=B /boot ext4 noatime,nosuid,nodev,noexec,nofail,x-systemd.device-timeout=15s,x-systemd.before=local-fs.target 0 2\nUUID=E /boot/efi vfat nosuid,nodev,noexec,fmask=0077,dmask=0077,utf8,nofail,x-systemd.device-timeout=15s,x-systemd.before=local-fs.target 0 2\n");
    }
    #[test] fn geklontes_laufwerk() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>(); let alle = "sda \nsda1 aa-1\nsda2 bb-2\nsdb1 AA-1\nsdb2 cc-3\n";
        assert_eq!(eindeutig(v(&["aa-1", "bb-2"]), alle), ["bb-2"]); assert_eq!(eindeutig(v(&["aa-1"]), ""), ["aa-1"]);
    }
    #[test] fn gruppen_vorhanden() { assert_eq!(gruppen("root:x:0:\nsudo:x:27:\nadm:x:4:\nsudoers:x:9:\n"), "sudo,adm"); }
    #[test] fn angaben() {
        assert!(pruefen(&auftrag()).is_ok());
        for f in [(|a| a.benutzer = "root".into()) as fn(&mut Auftrag), |a| a.zeitzone = "../../etc/passwd".into(), |a| a.sprache = "xx".into(), |a| a.schluessel = true, |a| { a.laufwerk_passwort = Some(Geheim::neu("Beispiel-yz-26")); a.schluessel = true }, |a| a.rechner = "a b".into(), |a| a.anzeigename = "a:0:0".into(), |a| a.laufwerk_passwort = Some(Geheim::neu("kurz"))] { let mut a = auftrag(); f(&mut a); assert!(pruefen(&a).is_err(), "{a:?}") }
    }
}
