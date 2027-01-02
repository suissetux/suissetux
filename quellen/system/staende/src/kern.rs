// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Stände anlegen, löschen und tauschen. Alles hier braucht root und läuft nie doppelt (Sperre).
use crate::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt}, process::{Command, Stdio}};

const RUN: &str = "/run/suissetux-staende";
/// So viel muss auf der Startpartition nach dem Anlegen noch frei sein: Ein Update legt kurz ein neues Startabbild neben das alte
const BOOT_RESERVE: u64 = 700 << 20;
/// Darunter werden gewöhnliche Stände früher gelöscht
const SYSTEM_RESERVE: u64 = 8 << 30;

pub fn tu(a: &[&str]) -> Erg<String> {
    let o = Command::new(a[0]).args(&a[1..]).env_clear().env("PATH", "/usr/sbin:/usr/bin").env("LC_ALL", "C.UTF-8").current_dir("/").stdin(Stdio::null()).output()?;
    if o.status.success() { return Ok(String::from_utf8_lossy(&o.stdout).into_owned()) }
    fehler(format!("{}: {}", a[..a.len().min(4)].join(" "), String::from_utf8_lossy(&o.stderr).trim()))
}
fn s(p: &Path) -> &str { p.to_str().unwrap_or("") }

/// Das ganze Btrfs eingehängt, unsichtbar für alle ausser root, dazu die Sperre gegen einen zweiten Lauf
pub struct Lage { pub oben: PathBuf, pub boot: PathBuf, _sperre: Option<fs::File> }
impl Lage {
    pub fn oeffnen() -> Erg<Self> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(RUN)?;
        let f = fs::OpenOptions::new().create(true).write(true).truncate(false).open(format!("{RUN}/schloss"))?; f.lock()?;
        // Solange die Sperre gilt, gehört dieser Ort uns; ein Rest von einem Abbruch wird zuerst weggenommen
        let oben = PathBuf::from(format!("{RUN}/oben")); while tu(&["mountpoint", "-q", s(&oben)]).is_ok() { tu(&["umount", s(&oben)])?; }
        fs::create_dir_all(&oben)?; let quelle = tu(&["findmnt", "-nvro", "SOURCE", "/"])?; let quelle = quelle.lines().next_back().unwrap_or("").trim().to_owned();
        tu(&["mount", "-t", "btrfs", "-o", "subvolid=5,noatime,nosuid,nodev,noexec", &quelle, s(&oben)])?;
        let l = Self { oben, boot: "/boot".into(), _sperre: Some(f) };
        if !l.oben.join("@snapshots").is_dir() { return fehler("Dieses System hat keine Stände") } Ok(l)
    }
    pub fn ort(&self) -> PathBuf { self.oben.join("@snapshots") }
    pub fn ablage(&self) -> PathBuf { self.boot.join("staende") }
    pub fn staende(&self) -> Vec<Stand> { lesen(&self.ort()) }
    pub fn stand(&self, nr: u32) -> Erg<Stand> { self.staende().into_iter().find(|s| s.nr == nr).ok_or_else(|| io::Error::other("Diesen Stand gibt es nicht")) }
    pub fn angaben(&self, st: &Stand) -> Erg<()> { schreiben(&self.ort().join(st.nr.to_string()).join("angaben.json"), &serde_json::to_vec_pretty(st)?, 0o600) }

    /// Kernel samt Startabbild, Karte und Angaben aus /boot; der erste ist der, mit dem das Bootmenü startet
    fn kerne(&self) -> Erg<Vec<Kern>> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(self.ablage())?; let menue = fs::read_to_string(self.boot.join("grub/grub.cfg")).unwrap_or_default();
        let namen: Vec<String> = fs::read_dir(&self.boot)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).filter_map(|e| e.file_name().into_string().ok()).collect(); let mut v = vec![];
        for version in versionen(&namen, &menue) {
            let mut k = Kern { version: version.clone(), dateien: BTreeMap::new() };
            for n in namen.iter().filter(|n| gehoert(n, &version)) { k.dateien.insert(n.clone(), self.ablegen(&self.boot.join(n))?); } v.push(k)
        }
        if v.is_empty() { return fehler("In /boot liegt kein vollständiger Kernel") } Ok(v)
    }
    /// Datei in die Ablage, wenn es dort noch keine gleiche gibt
    fn ablegen(&self, von: &Path) -> Erg<String> {
        let h = summe(von)?; let ziel = self.ablage().join(&h); if ziel.metadata().is_ok_and(|m| Some(m.len()) == von.metadata().ok().map(|x| x.len())) { return Ok(h) }
        let neu = self.ablage().join(format!("{h}.neu")); fs::copy(von, &neu)?; fs::set_permissions(&neu, fs::Permissions::from_mode(0o600))?; fs::File::open(&neu)?.sync_all()?;
        if summe(&neu)? != h { let _ = fs::remove_file(&neu); return fehler("Kopie des Kernels ist beschädigt") }
        fs::rename(&neu, &ziel)?; fs::File::open(self.ablage())?.sync_all()?; Ok(h)
    }
    /// Alles in der Ablage, was kein Stand mehr braucht
    fn ausmisten(&self) { let noetig: BTreeSet<String> = self.staende().into_iter().flat_map(|s| s.kerne).flat_map(|k| k.dateien.into_values()).collect(); for e in fs::read_dir(self.ablage()).into_iter().flatten().flatten() { if !noetig.contains(&*e.file_name().to_string_lossy()) { let _ = fs::remove_file(e.path()); } } }

    pub fn frei(p: &Path) -> u64 { rustix::fs::statvfs(p).map_or(0, |v| v.f_bavail * v.f_frsize) }
    /// Platz für einen weiteren Stand: zuerst fällt der Älteste weg, nie ein fester und nie `schonen`
    fn platz(&self, dazu: usize, schonen: &[u32]) -> Erg<()> {
        // Im schlimmsten Fall sind alle Startdateien neu
        let noetig: u64 = fs::read_dir(&self.boot)?.flatten().filter(|e| ["vmlinuz-", "initrd.img-", "System.map-", "config-"].iter().any(|p| e.file_name().to_string_lossy().starts_with(p))).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum(); let mindest = noetig + (100 << 20);
        // Zuerst rechnen, dann löschen: Reicht es auch ohne alle alten Stände nicht, bleiben sie. Sonst wären sie weg und der neue käme trotzdem nicht
        let v = self.staende(); let entbehrlich: Vec<u32> = v.iter().filter(|s| s.art == Art::Normal && !schonen.contains(&s.nr) && laeuft() != Some(s.nr)).map(|s| s.nr).collect();
        let gewinn: u64 = nur_dort(&v, &entbehrlich).iter().filter_map(|d| self.ablage().join(d).metadata().ok()).map(|m| m.len()).sum();
        if Self::frei(&self.boot) + gewinn < mindest { return fehler("Auf der Startpartition ist zu wenig Platz. Die bisherigen Stände bleiben") }
        loop {
            let v = self.staende(); let knapp = Self::frei(&self.boot) < noetig + BOOT_RESERVE || Self::frei(&self.oben) < SYSTEM_RESERVE;
            match ueberzaehlig(&v, dazu, knapp, schonen) { Some(nr) => self.loeschen(nr)?, None if Self::frei(&self.boot) < mindest => return fehler("Auf der Startpartition ist zu wenig Platz"), None => return Ok(()) }
        }
    }
    /// Neuer Stand von `quelle` (sonst `@`)
    pub fn anlegen(&self, art: Art, anlass: Anlass, name: &str, schonen: &[u32]) -> Erg<Stand> {
        self.platz(usize::from(art == Art::Normal), schonen)?; let kerne = self.kerne()?;
        let hoechste = fs::read_dir(self.ort())?.flatten().filter_map(|e| e.file_name().to_str()?.split('.').next()?.parse::<u32>().ok()).max().unwrap_or(0); let zaehler = self.ort().join("zaehler");
        // Nummern werden nie zweimal vergeben: Ein Eintrag im Bootmenü darf nie plötzlich einen anderen Stand meinen
        let nr = 1 + hoechste.max(fs::read_to_string(&zaehler).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)); schreiben(&zaehler, format!("{nr}\n").as_bytes(), 0o600)?;
        let st = Stand { nr, art, anlass, zeit: jetzt(), name: name.trim().chars().filter(|c| !c.is_control()).take(40).collect(), kerne, tage: vec![] };
        let o = self.ort().join(format!("{nr}.neu")); fs::create_dir_all(&o)?;
        tu(&["btrfs", "-q", "subvolume", "snapshot", "-r", s(&self.oben.join("@")), s(&o.join("system"))])?; schreiben(&o.join("angaben.json"), &serde_json::to_vec_pretty(&st)?, 0o600)?;
        fs::rename(&o, self.ort().join(nr.to_string()))?; fs::File::open(self.ort())?.sync_all()?;
        if st.sichtbar() { self.kopieren(nr)? } Ok(st)
    }
    /// Frische beschreibbare Kopie eines Standes; eine vorhandene fällt weg
    pub fn kopieren(&self, nr: u32) -> Erg<()> {
        self.weg(&kopie(nr))?; tu(&["btrfs", "-q", "subvolume", "snapshot", s(&self.ort().join(format!("{nr}/system"))), s(&self.oben.join(kopie(nr)))]).map(|_| ())
    }
    /// Unterlaufwerk löschen. Das laufende System und `@` nie
    fn weg(&self, name: &str) -> Erg<()> {
        let p = self.oben.join(name); if !p.exists() { return Ok(()) }
        if name == "@" || wurzel(&fs::read_to_string("/proc/self/mountinfo")?).as_deref() == Some(name) { return fehler("Das laufende System lässt sich nicht löschen") }
        tu(&["btrfs", "-q", "subvolume", "delete", "-c", "-R", s(&p)]).map(|_| ())
    }
    pub fn loeschen(&self, nr: u32) -> Erg<()> {
        if laeuft() == Some(nr) { return fehler("Dieser Stand läuft gerade") }
        // Zuerst aus der Liste nehmen, dann löschen: Bricht es ab, bleibt höchstens Abfall, den `ordnen` wegräumt
        let weg = self.ort().join(format!("{nr}.weg")); fs::rename(self.ort().join(nr.to_string()), &weg)?; fs::File::open(self.ort())?.sync_all()?;
        self.weg(&kopie(nr))?; self.rest(&weg)?; self.ausmisten(); Ok(())
    }
    fn rest(&self, o: &Path) -> Erg<()> { if o.join("system").exists() { tu(&["btrfs", "-q", "subvolume", "delete", "-c", "-R", s(&o.join("system"))])?; } fs::remove_dir_all(o) }
    /// Reste von Abbrüchen wegräumen und fehlende oder benutzte Kopien erneuern
    pub fn ordnen(&self, benutzt: &[u32]) -> Erg<()> {
        for e in fs::read_dir(self.ort())?.flatten() { let n = e.file_name(); let n = n.to_string_lossy(); if (n.ends_with(".neu") || n.ends_with(".weg")) && e.path().is_dir() { self.rest(&e.path())? } }
        let v = self.staende(); let ich = laeuft();
        for e in fs::read_dir(&self.oben)?.flatten() { if let Some(nr) = nummer(&e.file_name().to_string_lossy()) && Some(nr) != ich && !v.iter().any(|s| s.nr == nr && s.sichtbar()) { self.weg(&kopie(nr))? } }
        for x in v.iter().filter(|s| s.sichtbar() && Some(s.nr) != ich) { if benutzt.contains(&x.nr) || !self.oben.join(kopie(x.nr)).exists() { self.kopieren(x.nr)? } }
        self.ausmisten(); Ok(())
    }
    pub fn uuid(&self, name: &str) -> Erg<String> { tu(&["btrfs", "subvolume", "show", s(&self.oben.join(name))])?.lines().find_map(|z| z.trim().strip_prefix("UUID:").map(|u| u.trim().to_owned())).filter(|u| u.len() == 36).ok_or_else(|| io::Error::other(format!("{name} hat keine Kennung"))) }

    // ---- Behalten ----
    /// Macht den Stand, der gerade zur Probe läuft, zum normalen System. Das bisherige wird vorher selbst zu einem Stand.
    /// Die Reihenfolge ist so gewählt, dass der PC nach jedem einzelnen Schritt starten könnte (Strom weg):
    ///   1 bisheriges System sichern  2 Kernel des Standes nach /boot, Module des bisherigen Kernels in den Stand  3 `@` und Kopie tauschen (ein einziger Vorgang)
    ///   4 Bootmenü nur noch mit den Kerneln des Standes  5 übrige Kernel und das bisherige System weg
    /// `alles`: Auch was jemand als eigenes Unterlaufwerk im System angelegt hat, soll weg
    pub fn behalten(&self, nr: u32, alles: bool) -> Erg<()> {
        // Schon getauscht, nur das Aufräumen brach ab
        if self.getauscht() == Some(nr) { return self.umbau_beenden() }
        if laeuft() != Some(nr) { return fehler("Dieser Stand läuft nicht") } let st = self.stand(nr)?;
        // Ein früherer Versuch kam nicht bis zum Tausch: seine Reste weg und ganz von vorne, sonst hiesse es „behalten“, und nichts wäre geschehen
        if self.umbau().is_some() { self.umbau_beenden()? }
        let ziel = self.uuid(&kopie(nr))?;
        {
            self.anlegen(Art::Normal, Anlass::Zurueck, "", &[nr])?;
            let fehlt: Vec<(&String, &String)> = st.kerne.iter().flat_map(|k| &k.dateien).filter(|(n, h)| summe(&self.boot.join(n)).ok().as_ref() != Some(*h)).collect();
            let gross: u64 = fehlt.iter().filter_map(|(_, h)| self.ablage().join(h).metadata().ok()).map(|m| m.len()).sum(); if Self::frei(&self.boot) < gross + (50 << 20) { return fehler("Auf der Startpartition ist zu wenig Platz") }
            // Bis das neue Bootmenü steht, startet noch der bisherige Kernel: Er braucht dafür seine Module
            let (alt, neu) = (self.oben.join("@/usr/lib/modules"), self.oben.join(kopie(nr)).join("usr/lib/modules")); let borgen: Vec<String> = fs::read_dir(&alt)?.flatten().filter(|e| !neu.join(e.file_name()).exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            let u = Umbau { nr, alles, uuid: ziel.clone(), kerne: st.kerne.iter().map(|k| k.version.clone()).collect(), geborgt: borgen.clone() }; schreiben(&self.ort().join("umbau.json"), &serde_json::to_vec(&u)?, 0o600)?;
            for (n, h) in fehlt {
                let neu = self.boot.join(format!("{n}.neu")); fs::copy(self.ablage().join(h), &neu)?; if summe(&neu)? != *h { let _ = fs::remove_file(&neu); return fehler("Ein Kernel dieses Standes ist beschädigt") }
                fs::set_permissions(&neu, fs::Permissions::from_mode(if n.starts_with("config-") { 0o644 } else { 0o600 }))?; fs::File::open(&neu)?.sync_all()?; fs::rename(&neu, self.boot.join(n))?;
            }
            fs::File::open(&self.boot)?.sync_all()?; for m in &borgen { tu(&["cp", "-a", "--reflink=auto", s(&alt.join(m)), s(&neu.join(m))])?; }
            tu(&["sync", "-f", s(&self.oben)])?;
            tauschen(&self.oben.join("@"), &self.oben.join(kopie(nr)))?; tu(&["sync", "-f", s(&self.oben)])?;
        }
        self.umbau_beenden()?; if self.uuid("@")? == ziel { Ok(()) } else { fehler("Der Stand liess sich nicht übernehmen") }
    }
    /// Der Stand, der schon das normale System ist, dessen Umbau aber noch nicht fertig ist
    pub fn getauscht(&self) -> Option<u32> { let u = self.umbau()?; (self.uuid("@").ok()? == u.uuid).then_some(u.nr) }
    /// Eigene Unterlaufwerke im bisherigen System (Container, virtuelle Maschinen) ins neue mitnehmen: Ein Stand enthält sie nicht, und beim Löschen des bisherigen Systems gingen sie verloren
    fn umziehen(&self, von: &str, nach: &str) -> Erg<()> {
        let (alt, neu) = (self.oben.join(von), self.oben.join(nach)); if !alt.exists() { return Ok(()) }
        for z in tu(&["btrfs", "subvolume", "list", "-o", s(&alt)])?.lines() {
            let Some(rest) = unterlaufwerk(z, von) else { continue }; let quelle = alt.join(rest); let mut ziel = neu.join(rest);
            let o = ziel.parent().unwrap_or(&neu).to_owned(); fs::DirBuilder::new().recursive(true).mode(0o700).create(&o)?;
            // Führt der Ordner im neuen System über eine Verknüpfung hinaus oder ist der Platz belegt, kommt es daneben
            if !fs::canonicalize(&o)?.starts_with(fs::canonicalize(&neu)?) { let o = neu.join("var/lib/suissetux/unterlaufwerke"); fs::DirBuilder::new().recursive(true).mode(0o700).create(&o)?; ziel = o.join(rest.replace('/', "_")) }
            // Im Stand liegt an seiner Stelle ein leerer Ordner
            let _ = fs::remove_dir(&ziel); let name = ziel.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()); let mut n = 1; while ziel.symlink_metadata().is_ok() { n += 1; ziel.set_file_name(format!("{name}.{n}")) }
            let gesperrt = tu(&["btrfs", "property", "get", "-ts", s(&quelle), "ro"])?.trim() == "ro=true"; let setzen = |p: &Path, w: &str| tu(&["btrfs", "property", "set", "-ts", s(p), "ro", w]).map(|_| ());
            if gesperrt { setzen(&quelle, "false")? } let r = fs::rename(&quelle, &ziel); if gesperrt { setzen(if r.is_ok() { &ziel } else { &quelle }, "true")? } r?; println!("Unterlaufwerk mitgenommen: /{}", ziel.strip_prefix(&neu).unwrap_or(&ziel).display());
        } Ok(())
    }
    pub fn umbau_offen(&self) -> bool { self.umbau().is_some() }
    fn umbau(&self) -> Option<Umbau> { serde_json::from_slice(&fs::read(self.ort().join("umbau.json")).ok()?).ok() }
    /// Zweiter Teil von `behalten`; läuft nach einem Abbruch beim nächsten Start noch einmal und darf beliebig oft wiederholt werden
    pub fn umbau_beenden(&self) -> Erg<()> {
        let Some(u) = self.umbau() else { return Ok(()) }; let merk = self.ort().join("umbau.json");
        // Noch nicht getauscht: Es bleibt beim bisherigen System, nur die Kernel müssen wieder stimmen
        let getauscht = self.uuid("@")? == u.uuid; let kerne: Vec<String> = if getauscht { u.kerne.clone() } else { self.module("@") }; if kerne.is_empty() { return fehler("Im System fehlen die Module aller Kernel") }
        menue(Some(&kerne))?;
        for e in fs::read_dir(&self.boot)?.flatten() { let n = e.file_name(); let n = n.to_string_lossy(); let n = n.trim_end_matches(".neu"); if e.file_type().is_ok_and(|t| t.is_file()) && ["vmlinuz-", "initrd.img-", "System.map-", "config-"].iter().any(|p| n.strip_prefix(p).is_some_and(|v| !kerne.iter().any(|k| k == v))) { fs::remove_file(e.path())?; } }
        self.verweise(&kerne)?;
        if getauscht { for m in &u.geborgt { let p = self.oben.join("@/usr/lib/modules").join(m); if !m.is_empty() && !m.contains('/') && !m.starts_with('.') && p.is_dir() { fs::remove_dir_all(p)? } } if laeuft() != Some(u.nr) {
            // Lässt sich etwas nicht mitnehmen, bleibt das bisherige System unter anderem Namen liegen. Lieber Platz verbrauchen als Daten löschen
            if !u.alles && let Err(e) = self.umziehen(&kopie(u.nr), "@") { let n = format!("@vorher-{}", jetzt()); eprintln!("<3>Unterlaufwerke: {e}. Das bisherige System bleibt als {n} erhalten"); fs::rename(self.oben.join(kopie(u.nr)), self.oben.join(n))? }
            self.kopieren(u.nr)?
        } }
        menue(None)?; fs::remove_file(merk)?; fs::File::open(self.ort())?.sync_all()
    }
    /// Kernel, zu denen in diesem System Module liegen und in /boot die Startdateien, neuste zuerst
    fn module(&self, name: &str) -> Vec<String> { let namen: Vec<String> = fs::read_dir(&self.boot).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect(); versionen(&namen, "").into_iter().filter(|v| self.oben.join(name).join("usr/lib/modules").join(v).join("modules.dep").exists()).collect() }
    /// `vmlinuz` und `initrd.img` zeigen wie bei Debian auf den neusten, `….old` auf den vorherigen
    fn verweise(&self, kerne: &[String]) -> Erg<()> {
        let mut v = kerne.to_vec(); v.sort_by(|a, b| vergleich(b, a));
        for (n, i) in [("vmlinuz", 0), ("initrd.img", 0), ("vmlinuz.old", 1), ("initrd.img.old", 1)] { let p = self.boot.join(n); if !p.is_symlink() { continue } let _ = fs::remove_file(&p); if let Some(k) = v.get(i).or(v.last()) { std::os::unix::fs::symlink(format!("{}-{k}", n.trim_end_matches(".old")), &p)? } } Ok(())
    }
}
impl Drop for Lage { fn drop(&mut self) { for _ in 0..20 { if tu(&["umount", s(&self.oben)]).is_ok() { return } std::thread::sleep(std::time::Duration::from_millis(100)) } let _ = tu(&["umount", "-l", s(&self.oben)]); } }
#[derive(Debug, Serialize, Deserialize)]
struct Umbau { nr: u32, #[serde(default)] alles: bool, uuid: String, kerne: Vec<String>, geborgt: Vec<String> }

/// „ID 276 gen 318 top level 275 path @stand-4/var/lib/machines/x“ → „var/lib/machines/x“
fn unterlaufwerk<'a>(zeile: &'a str, von: &str) -> Option<&'a str> { zeile.split_once(" path ")?.1.strip_prefix(von)?.strip_prefix('/').filter(|r| !r.is_empty() && !r.split('/').any(|t| t.is_empty() || t == ".." || t == ".")) }
fn tauschen(a: &Path, b: &Path) -> Erg<()> { use rustix::fs::{CWD, RenameFlags, renameat_with}; Ok(renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)?) }
pub fn summe(p: &Path) -> Erg<String> { let mut h = Sha256::new(); io::copy(&mut fs::File::open(p)?, &mut h)?; Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect()) }
fn gehoert(datei: &str, version: &str) -> bool { ["vmlinuz-", "initrd.img-", "System.map-", "config-"].iter().any(|p| datei.strip_prefix(p) == Some(version)) }
/// Fassungen, von denen Kernel und Startabbild da sind; Reihenfolge wie im Bootmenü, sonst die neuste zuerst
fn versionen(namen: &[String], menue: &str) -> Vec<String> {
    let mut v: Vec<String> = namen.iter().filter_map(|n| n.strip_prefix("vmlinuz-")).filter(|v| !v.contains('/') && namen.iter().any(|n| n.strip_prefix("initrd.img-") == Some(*v))).map(str::to_owned).collect(); v.sort_by(|a, b| vergleich(b, a));
    // „/vmlinuz-7.3.0-14-generic “: das Leerzeichen gehört dazu, sonst fände 7.3.0-2 auch 7.3.0-14
    v.sort_by_key(|v| menue.find(&format!("/vmlinuz-{v} ")).unwrap_or(usize::MAX)); v
}
/// Fassungen vergleichen: Zahlen als Zahlen, 7.10 ist neuer als 7.9
pub fn vergleich(a: &str, b: &str) -> std::cmp::Ordering {
    fn teile(s: &str) -> Vec<(u64, String)> { let mut v = vec![]; let mut r = s; while !r.is_empty() { let i = r.find(|c: char| c.is_ascii_digit()).unwrap_or(r.len()); let j = r[i..].find(|c: char| !c.is_ascii_digit()).map_or(r.len(), |x| i + x); v.push((r[i..j].parse().unwrap_or(0), r[..i].to_owned())); r = &r[j..] } v }
    let (x, y) = (teile(a), teile(b)); for (p, q) in x.iter().zip(&y) { let o = p.1.cmp(&q.1).then(p.0.cmp(&q.0)); if o.is_ne() { return o } } x.len().cmp(&y.len())
}
/// Startdateien, die nur diese Stände brauchen: Ihr Platz wird frei, wenn sie weg sind
fn nur_dort(v: &[Stand], weg: &[u32]) -> BTreeSet<String> {
    let d = |w: bool| -> BTreeSet<String> { v.iter().filter(|s| weg.contains(&s.nr) == w).flat_map(|s| &s.kerne).flat_map(|k| k.dateien.values().cloned()).collect() }; d(true).difference(&d(false)).cloned().collect()
}
/// Welcher gewöhnliche Stand als nächster weg muss: der älteste, wenn es zu viele sind oder der Platz knapp ist. Die festen nie
pub fn ueberzaehlig(v: &[Stand], dazu: usize, knapp: bool, schonen: &[u32]) -> Option<u32> {
    let n: Vec<&Stand> = v.iter().filter(|s| s.art == Art::Normal).collect(); if n.len() + dazu <= HOECHSTENS && !knapp { return None }
    n.into_iter().rev().find(|s| !schonen.contains(&s.nr) && laeuft() != Some(s.nr)).map(|s| s.nr)
}
/// Bootmenü neu schreiben. Debians `update-grub` füllt die Datei am Ort; wir tauschen sie in einem Zug aus. `nur`: allein diese Kernel
pub fn menue(nur: Option<&[String]>) -> Erg<()> {
    // Immer nur einer: Die Kontrollinstanz und ein Handgriff des Menschen schrieben sonst in dieselbe Datei
    fs::DirBuilder::new().recursive(true).mode(0o700).create(RUN)?; let sperre = fs::OpenOptions::new().create(true).write(true).truncate(false).open(format!("{RUN}/menue"))?; sperre.lock()?;
    let neu = "/boot/grub/grub.cfg.suissetux"; for x in ["", ".new"] { let _ = fs::remove_file(format!("{neu}{x}")); } let _ = fs::remove_file("/boot/grub/grub.cfg.new"); // Rest eines unterbrochenen `update-grub`, GRUB liest ihn nie
    let mut b = Command::new("grub-mkconfig"); b.args(["-o", neu]).env_clear().env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null());
    if let Some(n) = nur { b.env("SUISSETUX_KERNE", n.join(" ")); } let o = b.output()?; let gut = fs::read_to_string(neu).is_ok_and(|t| t.contains("\tlinux") && t.contains("### END /etc/grub.d/09_suissetux ###"));
    if !o.status.success() || !gut { let _ = fs::remove_file(neu); return fehler(format!("Bootmenü: {}", String::from_utf8_lossy(&o.stderr).trim())) }
    fs::File::open(neu)?.sync_all()?; fs::rename(neu, "/boot/grub/grub.cfg")?; fs::File::open("/boot/grub")?.sync_all()
}
/// Stehen im Bootmenü genau die Stände aus der Liste?
pub fn menue_passt(menue: &str, v: &[Stand]) -> bool { menue.split("'stand-").skip(1).filter_map(|t| t.split('\'').next()?.parse().ok()).collect::<BTreeSet<u32>>() == v.iter().filter(|s| s.sichtbar()).map(|s| s.nr).collect() }
/// Nach einem Stromausfall mitten in der Arbeit: Bootmenü neu schreiben und dem Startwächter melden
pub fn menue_nachholen() -> Erg<()> {
    let v = Lage::oeffnen()?.staende(); if menue_passt(&fs::read_to_string("/boot/grub/sx-staende.cfg").unwrap_or_default(), &v) && !Path::new(ARBEIT).exists() { return Ok(()) }
    println!("Bootmenü und Stände passten nicht zusammen, das Menü wird neu geschrieben"); menue(None)?; waechter("nachher"); Ok(())
}
/// Merker im Bootmenü setzen oder (mit `None`) löschen
pub fn merker(name: &str, wert: Option<&str>) -> Erg<()> { if fs::metadata(GRUBENV).is_ok_and(|m| m.size() == 1024) { match wert { Some(w) => tu(&["grub-editenv", GRUBENV, "set", &format!("{name}={w}")]), None => tu(&["grub-editenv", GRUBENV, "unset", name]) }.map(|_| ()) } else { fehler("Der Merker des Bootmenüs fehlt") } }
pub fn merker_lesen(name: &str) -> Option<String> { fs::read_to_string(GRUBENV).ok()?.lines().find_map(|z| z.strip_prefix(name)?.strip_prefix('=').map(str::to_owned)) }

/// Eigene Änderungen an den Startdateien meldet dieses Programm dem Startwächter, sonst warnte er davor
pub struct Rahmen;
const ARBEIT: &str = "/var/lib/suissetux/startwaechter/arbeit";
fn waechter(was: &str) { let p = "/usr/lib/suissetux/startwaechter"; if Path::new("/dev/mapper/cryptroot").exists() && Path::new(p).exists() { let _ = Command::new(p).arg(was).status(); } }
impl Rahmen {
    pub fn neu() -> Self { waechter("vorher"); Self }
    /// Nach einem Abbruch mitten in unserer eigenen Arbeit: Der Unterschied stammt von uns, sein Beleg liegt im geschützten System
    pub fn weiter() -> Self { Self }
}
impl Drop for Rahmen { fn drop(&mut self) { waechter("nachher") } }

#[cfg(test)]
mod tests {
    use super::*; use crate::hilfe::*;
    #[test] fn fassungen() {
        let n: Vec<String> = ["vmlinuz-7.0.0-56-generic", "initrd.img-7.0.0-56-generic", "vmlinuz-7.3.0-14-generic", "initrd.img-7.3.0-14-generic", "vmlinuz-7.3.0-2-generic", "initrd.img-7.3.0-2-generic", "vmlinuz-7.10.0-1-generic", "vmlinuz"].map(Into::into).into();
        assert_eq!(versionen(&n, ""), ["7.3.0-14-generic", "7.3.0-2-generic", "7.0.0-56-generic"]); assert_eq!(versionen(&n, "linux /vmlinuz-7.0.0-56-generic root\nlinux /vmlinuz-7.3.0-14-generic root"), ["7.0.0-56-generic", "7.3.0-14-generic", "7.3.0-2-generic"]);
        assert!(vergleich("7.10.0-1", "7.9.0-99").is_gt() && vergleich("7.3.0-14-generic", "7.3.0-14-generic").is_eq()); assert!(gehoert("config-7.3", "7.3") && !gehoert("config-7.3", "7") && !gehoert("vmlinuz", ""));
    }
    #[test] fn menue_und_liste() { use crate::hilfe::stand; let v = [stand(7, Art::Normal, 1), stand(3, Art::Anwaerter, 1), stand(1, Art::Werk, 1)]; let m = "menuentry \"$sx_l\"'x' --id 'stand-7' {\n}\nmenuentry 'y' --id 'stand-1' {"; assert!(menue_passt(m, &v)); assert!(!menue_passt("'stand-7'", &v)); assert!(!menue_passt(&m.replace("-7", "-8"), &v)); assert!(menue_passt("", &[])) }
    #[test] fn aufraeumen() {
        let mut v: Vec<Stand> = (1..=6).rev().map(|n| stand(n, Art::Normal, n as u64)).collect(); v.push(stand(7, Art::Geprueft, 0)); v.push(stand(8, Art::Werk, 0));
        assert_eq!(ueberzaehlig(&v, 0, false, &[]), None); assert_eq!(ueberzaehlig(&v, 1, false, &[]), Some(1)); assert_eq!(ueberzaehlig(&v, 1, false, &[1]), Some(2)); assert_eq!(ueberzaehlig(&v, 0, true, &[]), Some(1));
        v.retain(|s| s.fest()); assert_eq!(ueberzaehlig(&v, 1, true, &[]), None);
    }
    #[test] fn platz_durch_loeschen() {
        let mit = |nr, art, d: &[&str]| { let mut s = stand(nr, art, 1); s.kerne[0].dateien = d.iter().map(|x| (format!("vmlinuz-{x}"), x.to_string())).collect(); s }; let v = [mit(3, Art::Normal, &["a", "b"]), mit(2, Art::Normal, &["b", "c"]), mit(1, Art::Werk, &["c"])]; let n = |w: &[u32]| nur_dort(&v, w).into_iter().collect::<Vec<_>>();
        assert_eq!(n(&[3, 2]), ["a", "b"]); assert_eq!(n(&[3]), ["a"]); assert!(n(&[]).is_empty());
    }
    #[test] fn ablage_einmal() {
        let o = ordner("ablage"); fs::create_dir_all(o.join("oben/@snapshots")).unwrap(); let l = Lage { oben: o.join("oben"), boot: o.join("boot"), _sperre: None }; fs::create_dir_all(o.join("boot/grub")).unwrap();
        for v in ["7.3", "7.0"] { for p in ["vmlinuz-", "initrd.img-", "config-"] { fs::write(o.join(format!("boot/{p}{v}")), if p == "config-" { "gleich".into() } else { format!("{p}{v}") }).unwrap() } }
        let k = l.kerne().unwrap(); assert_eq!(k.len(), 2); assert_eq!(k[0].version, "7.3"); assert_eq!(k[0].dateien.len(), 3); assert_eq!(fs::read_dir(l.ablage()).unwrap().count(), 5); assert_eq!(l.kerne().unwrap(), k); assert_eq!(fs::metadata(l.ablage()).unwrap().permissions().mode() & 0o777, 0o700);
        l.ausmisten(); assert_eq!(fs::read_dir(l.ablage()).unwrap().count(), 0); fs::remove_file(o.join("boot/initrd.img-7.3")).unwrap(); fs::remove_file(o.join("boot/initrd.img-7.0")).unwrap(); assert!(l.kerne().is_err()); std::mem::forget(l); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn eigene_unterlaufwerke() {
        let u = |z: &str| unterlaufwerk(z, "@stand-4").map(str::to_owned); assert_eq!(u("ID 276 gen 318 top level 275 path @stand-4/var/lib/machines/mein path x").as_deref(), Some("var/lib/machines/mein path x"));
        for z in ["ID 276 gen 318 top level 275 path @stand-41/x", "ID 276 gen 318 top level 275 path @stand-4", "ID 2 path @stand-4/", "ID 2 path @stand-4/a/../../x", ""] { assert_eq!(u(z), None, "{z}") }
    }
    #[test] fn tausch() { let o = ordner("tausch"); fs::write(o.join("a"), "1").unwrap(); fs::write(o.join("b"), "2").unwrap(); tauschen(&o.join("a"), &o.join("b")).unwrap(); assert_eq!(fs::read(o.join("a")).unwrap(), b"2"); fs::remove_dir_all(o).unwrap() }
}
