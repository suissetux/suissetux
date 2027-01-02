// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kontrollinstanz: Läuft das System nach einem Update wirklich gut? Erst nach drei guten Tagen wird der Stand von damals zum neuen „Geprüften Stand“.
//! Alles bleibt auf dem Gerät. Antivirenprogramme und eigene Dienste des Benutzers gelten nie als Fehler des Systems.
use crate::{kern::*, *};
use std::process::{Command, Stdio};

pub const NOETIG: u32 = 3;
const ANGEHALTEN: &str = "angehalten";
/// Liegt im flüchtigen Ordner, mit jedem Start ist es weg
const GILT: &str = "/run/suissetux/staende-geprueft";

fn frage(a: &[&str]) -> Option<String> { let o = Command::new(a[0]).args(&a[1..]).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; Some(String::from_utf8_lossy(&o.stdout).into_owned()) }
fn b(was: &str, gut: bool, zusatz: impl Into<String>) -> Befund { Befund { was: was.into(), gut, zusatz: zusatz.into() } }

/// Dienste, ohne die das System nicht in Ordnung ist. Alles andere (selbst Installiertes, Antivirenprogramme) zählt nicht
const WICHTIG: [&str; 17] = ["NetworkManager.service", "systemd-resolved.service", "systemd-logind.service", "systemd-udevd.service", "systemd-journald.service", "systemd-timesyncd.service", "dbus.service", "dbus-broker.service", "polkit.service", "udisks2.service", "upower.service", "apparmor.service", "ufw.service", "sddm.service", "display-manager.service", "accounts-daemon.service", "rtkit-daemon.service"];
fn ausgefallen(liste: &str) -> Vec<String> { liste.lines().filter_map(|z| z.split_whitespace().find(|w| w.contains('.'))).filter(|d| WICHTIG.contains(d) || d.starts_with("suissetux-") || d.ends_with(".mount") && !d.starts_with("run-") && !d.starts_with("media-") && !d.starts_with("mnt-")).map(str::to_owned).collect() }
/// Meldungen des Kernels, die auf kranke Datenträger oder Treiber zeigen
fn kernfehler(t: &str) -> bool { t.lines().any(|z| ["BTRFS error", "BTRFS critical", "corrupt leaf", "Kernel panic", "BUG: ", "GPU has fallen off the bus", "critical medium error", "amdgpu: ring", "GPU HANG"].iter().any(|m| z.contains(m))) }
/// Ging der Rechner in der letzten Sitzung in den Standby und kam nicht mehr zurück?
fn nicht_aufgewacht(t: &str) -> bool { let i = t.rfind("PM: suspend entry"); i.is_some_and(|i| !t[i..].contains("PM: suspend exit")) }
/// Zeilen von heute im Protokoll von KWin, die einen Absturz oder Rückfall melden. `Der Tag steht vorne: 2027-01-05 …`
fn kwin_schlecht(t: &str, tag: &str) -> bool { t.lines().any(|z| z.starts_with(tag) && ["abgestürzt", "stürzte", "meldet sich nicht", "kam nicht hoch", "brach beim Start ab", "Probelauf gescheitert", "der Desktop nicht"].iter().any(|w| z.contains(w))) }
fn klein(p: &Path) -> String { use std::{io::Read, os::unix::fs::OpenOptionsExt}; let mut t = Vec::new(); if let Ok(f) = fs::OpenOptions::new().read(true).custom_flags(0o400000 | 0o4000).open(p) && f.metadata().is_ok_and(|m| m.is_file()) { let _ = f.take(1 << 20).read_to_end(&mut t); } String::from_utf8_lossy(&t).into_owned() }

pub fn untersuchen() -> Vec<Befund> {
    let mut v = vec![]; let leer = |t: Option<String>| t.is_some_and(|t| t.trim().is_empty());
    let a = ausgefallen(&frage(&["systemctl", "list-units", "--state=failed", "--plain", "--no-legend", "--no-pager"]).unwrap_or_default()); v.push(b("dienste", a.is_empty(), a.join(", ")));
    v.push(b("anmeldung", konten::Konten::lesen(Path::new("/etc")).is_ok_and(|k| konten::anmeldbar(&k)) && frage(&["systemctl", "is-active", "display-manager.service"]).is_some_and(|t| t.trim() == "active"), ""));
    let tag = frage(&["date", "+%Y-%m-%d"]).unwrap_or_default(); let tag = tag.trim(); let heime: Vec<PathBuf> = fs::read_to_string("/etc/passwd").unwrap_or_default().lines().map(|z| z.split(':').collect::<Vec<_>>()).filter(|f| f.len() == 7 && f[2].parse::<u32>().is_ok_and(|n| (1000..60000).contains(&n))).map(|f| f[5].into()).collect();
    v.push(b("oberflaeche", !tag.is_empty() && !heime.iter().any(|h| kwin_schlecht(&klein(&h.join(".local/state/suissetux/kwin.log")), tag)), ""));
    // „simpledrm“ heisst: Der richtige Treiber der Grafikkarte kam nicht; ebenso nouveau, wo der Treiber von NVIDIA eingerichtet ist
    let nvidia = Path::new("/usr/lib/suissetux/nvidia").exists();
    let karten: Vec<String> = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter(|e| { let n = e.file_name(); let n = n.to_string_lossy(); n.starts_with("card") && n[4..].bytes().all(|c| c.is_ascii_digit()) }).filter_map(|e| Some(fs::read_link(e.path().join("device/driver")).ok()?.file_name()?.to_string_lossy().into_owned())).collect();
    v.push(b("grafik", wie_vorher(Path::new(MERKER), "hatte-grafik", karten.iter().any(|k| !k.contains("simple") && !(nvidia && k == "nouveau"))), karten.join(", ")));
    // Nur fest eingebauter Ton zählt: Ein Kopfhörer mit USB darf fehlen
    let ton = fs::read_dir("/sys/class/sound").into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().strip_prefix("card").is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit())) && fs::canonicalize(e.path()).is_ok_and(|p| eingebaut(&p.to_string_lossy())));
    v.push(b("ton", wie_vorher(Path::new(MERKER), "hatte-ton", ton), ""));
    v.push(b("kern", !kernfehler(&frage(&["journalctl", "-b", "-k", "-q", "--no-pager", "-o", "cat"]).unwrap_or_default()), ""));
    v.push(b("standby", !nicht_aufgewacht(&frage(&["journalctl", "-b", "-1", "-k", "-q", "--no-pager", "-o", "cat"]).unwrap_or_default()), ""));
    v.push(b("pakete", leer(frage(&["dpkg", "--audit"])) && leer(frage(&["sh", "-c", "dpkg -V libc6 systemd suissetux-desktop suissetux-staende suissetux-boot suissetux-anmeldung | grep -v ' c '"])), ""));
    let btrfs = Command::new("btrfs").args(["device", "stats", "--check", "/"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()); v.push(b("dateisystem", btrfs, ""));
    let platten = frage(&["busctl", "--json=short", "call", "org.freedesktop.UDisks2", "/org/freedesktop/UDisks2", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]).and_then(|t| serde_json::from_str(&t).ok()).is_none_or(|j| !krank(&j)); v.push(b("laufwerk", platten, "")); v
}
fn eingebaut(p: &str) -> bool { p.contains("/pci") && !p.contains("/usb") }
/// Gut, solange es nicht schlechter ist als früher: Was auf diesem PC noch nie ging, liegt nicht am letzten Update und darf den geprüften Stand nicht für immer verhindern
fn wie_vorher(ort: &Path, name: &str, da: bool) -> bool { let p = ort.join(name); if da && !p.exists() { let _ = schreiben(&p, b"ja\n", 0o644); } da || !p.exists() }
/// Meldet ein Laufwerk selbst, dass es am Ende ist?
fn krank(j: &serde_json::Value) -> bool { match j { serde_json::Value::Object(o) => o.iter().any(|(k, w)| match k.as_str() { "SmartFailing" => w["data"].as_bool() == Some(true), "SmartCriticalWarning" => w["data"].as_array().is_some_and(|a| !a.is_empty()), _ => krank(w) }), serde_json::Value::Array(a) => a.iter().any(krank), _ => false } }

pub fn angehalten() -> bool { Path::new(MERKER).join(ANGEHALTEN).exists() }
/// „Etwas stimmt nicht“: Der jetzige Stand wird nicht befördert, bis der Mensch es aufhebt. Die guten Tage beginnen danach neu
pub fn anhalten(an: bool) -> Erg<()> {
    let p = Path::new(MERKER).join(ANGEHALTEN); if an { schreiben(&p, b"ja\n", 0o644)?; let l = Lage::oeffnen()?; for mut s in l.staende() { if s.art == Art::Anwaerter { s.tage.clear(); l.angaben(&s)? } } } else { let _ = fs::remove_file(p); } Ok(())
}
/// Was nach einer Prüfung mit dem Anwärter geschieht
#[derive(Debug, PartialEq)]
pub enum Folge { Nichts, Tag(Vec<u32>), Befoerdern(Vec<u32>), Zurueck }
pub fn folge(tage: &[u32], heute: u32, gut: bool, halt: bool) -> Folge {
    if halt { return Folge::Nichts } if !gut { return if tage.is_empty() { Folge::Nichts } else { Folge::Zurueck } }
    let mut t = tage.to_vec(); if !t.contains(&heute) { t.push(heute) } if t.len() as u32 >= NOETIG { Folge::Befoerdern(t) } else if t.len() == tage.len() { Folge::Nichts } else { Folge::Tag(t) }
}
/// Nur untersuchen und das Ergebnis zeigen: gleich nach dem Start, nach einem Update und beim Öffnen der Seite. Gute Tage zählt allein `pruefen`, es läuft erst, wenn das System eine Weile in Gebrauch ist
pub fn ansehen() -> Erg<Vec<Befund>> {
    let v = untersuchen(); fs::create_dir_all(MERKER)?; schreiben(&Path::new(MERKER).join("befund.json"), &serde_json::to_vec(&v)?, 0o644)?; fs::create_dir_all("/run/suissetux")?; fs::write(GILT, b"ja\n")?; Ok(v)
}
/// Gilt der Befund noch? Einer von vor dem letzten Start oder dem letzten Update sagt nichts über das System von jetzt
pub fn gilt() -> bool { Path::new(GILT).exists() }
pub fn veraltet() { let _ = fs::remove_file(GILT); }
/// Gestartetes Update? Dann nichts anfassen: Kernel und Paketliste passten sonst nicht zusammen. Die Sperre gilt, solange der Rückgabewert lebt
pub fn frei_von_paketen() -> Erg<fs::File> { let f = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open("/var/lib/dpkg/lock-frontend")?; rustix::fs::fcntl_lock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive).map_err(|_| std::io::Error::other("Gerade läuft eine Installation oder ein Update"))?; Ok(f) }
/// Untersuchen, Tag eintragen und bei genug guten Tagen befördern
pub fn pruefen() -> Erg<Vec<Befund>> {
    let v = ansehen()?; if laeuft().is_some() { return Ok(v) }
    // Läuft gerade ein Update, kommt die nächste Prüfung in ein paar Stunden
    let Ok(paketsperre) = frei_von_paketen() else { return Ok(v) };
    let l = Lage::oeffnen()?; let Some(mut a) = l.staende().into_iter().find(|s| s.art == Art::Anwaerter) else { drop(l); drop(paketsperre); anwaerter()?; return Ok(v) };
    match folge(&a.tage, (jetzt() / 86400) as u32, v.iter().all(|b| b.gut), angehalten()) {
        Folge::Nichts => {} Folge::Tag(t) => { a.tage = t; l.angaben(&a)? } Folge::Zurueck => { a.tage.clear(); l.angaben(&a)? }
        Folge::Befoerdern(t) => {
            let _r = Rahmen::neu(); let alt: Vec<u32> = l.staende().iter().filter(|s| s.art == Art::Geprueft).map(|s| s.nr).collect();
            // Der neue muss vollständig dastehen, bevor der alte geht
            a.tage = t; l.kopieren(a.nr)?; a.art = Art::Geprueft; l.angaben(&a)?; menue(None)?; for n in alt { l.loeschen(n)? } menue(None)?; println!("Stand {} ist jetzt der geprüfte Stand", a.nr);
        }
    } Ok(v)
}
/// Sind Pakete halb eingerichtet, etwa nach einem Stromausfall mitten im Update? Im Zweifel ja
pub fn halb() -> bool { !frage(&["dpkg", "--audit"]).is_some_and(|t| t.trim().is_empty()) }
/// Stand gleich nach einem Update festhalten; ein früherer Anwärter fällt weg.
/// Nie mitten in einer Paketaktion und nie mit halb eingerichteten Paketen: Aus so einem Stand würde sonst nach drei Tagen der „Geprüfte“. Er bleibt dann fällig
pub fn anwaerter() -> Erg<()> {
    if laeuft().is_some() { return Ok(()) }
    let Ok(_s) = frei_von_paketen() else { let _ = Command::new("systemctl").args(["restart", "--no-block", "suissetux-staende-anwaerter.timer"]).stdin(Stdio::null()).status(); return Ok(()) };
    if halb() { eprintln!("<4>Nicht alle Pakete sind fertig eingerichtet, darum noch kein neuer Stand"); return Ok(()) }
    let l = Lage::oeffnen()?; let _r = Rahmen::neu(); let alt: Vec<u32> = l.staende().iter().filter(|s| s.art == Art::Anwaerter).map(|s| s.nr).collect();
    l.anlegen(Art::Anwaerter, Anlass::Pruefung, "", &[])?; for n in alt { l.loeschen(n)? } let _ = fs::remove_file(Path::new(MERKER).join("faellig")); Ok(())
}

/// Übersicht für die Einstellungen neu schreiben
pub fn uebersicht() -> Erg<()> {
    let v = lesen(Path::new(ORT)); let wort = |x: serde_json::Value| x.as_str().unwrap_or("").to_owned();
    let u = Uebersicht {
        probe: laeuft(), automatisch: laeuft().is_some() && merker_lesen("sx_lauf").as_deref() == Some("zwei"), angehalten: angehalten(), noetig: NOETIG, tage: v.iter().find(|s| s.art == Art::Anwaerter).map_or(0, |s| s.tage.len() as u32),
        geprueft_am: fs::metadata(Path::new(MERKER).join("befund.json")).ok().filter(|_| gilt()).ok_or_else(|| std::io::Error::other("veraltet")).and_then(|m| m.modified()).ok().and_then(|z| z.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()), befunde: fs::read(Path::new(MERKER).join("befund.json")).ok().filter(|_| gilt()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(),
        frei: Lage::frei(Path::new("/")), frei_start: Lage::frei(Path::new("/boot")),
        staende: geordnet(v).into_iter().map(|s| Eintrag { nr: s.nr, art: wort(serde_json::to_value(s.art).unwrap_or_default()), anlass: wort(serde_json::to_value(s.anlass).unwrap_or_default()), zeit: s.zeit, name: s.name, kern: s.kerne.first().map_or_else(String::new, |k| k.version.clone()) }).collect(),
    };
    fs::create_dir_all("/run/suissetux")?; schreiben(Path::new(UEBERSICHT), &serde_json::to_vec(&u)?, 0o644)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn drei_verschiedene_tage() {
        assert_eq!(folge(&[], 10, true, false), Folge::Tag(vec![10])); assert_eq!(folge(&[10], 10, true, false), Folge::Nichts); assert_eq!(folge(&[10, 12], 15, true, false), Folge::Befoerdern(vec![10, 12, 15]));
        assert_eq!(folge(&[10, 12], 15, false, false), Folge::Zurueck); assert_eq!(folge(&[], 15, false, false), Folge::Nichts); assert_eq!(folge(&[10, 12], 15, true, true), Folge::Nichts);
    }
    #[test] fn fester_ton() { assert!(eingebaut("/sys/devices/pci0000:00/0000:00:01.1/0000:01:00.1/sound/card1")); assert!(eingebaut("/sys/devices/pci0000:00/0000:00:1f.3/skl_hda_dsp_generic/sound/card0")); assert!(!eingebaut("/sys/devices/pci0000:00/0000:00:02.1/0000:0c:00.0/usb1/1-6/1-6:1.0/sound/card0")) }
    #[test] fn nur_schlechter_als_vorher() { let o = crate::hilfe::ordner("vorher"); assert!(wie_vorher(&o, "ton", false)); assert!(wie_vorher(&o, "ton", true)); assert!(!wie_vorher(&o, "ton", false)); assert!(wie_vorher(&o, "ton", true)); }
    #[test] fn nur_wichtige_dienste() { assert_eq!(ausgefallen("esets.service loaded failed failed ESET\nNetworkManager.service loaded failed failed x\nmein.service loaded failed\nsuissetux-video.service loaded failed\nrun-media-x.mount loaded failed\nhome.mount loaded failed\n"), ["NetworkManager.service", "suissetux-video.service", "home.mount"]) }
    #[test] fn protokolle() {
        assert!(kernfehler("ok\nBTRFS error (device dm-0): x")); assert!(!kernfehler("BTRFS info (device dm-0): using zstd")); assert!(nicht_aufgewacht("PM: suspend entry (deep)\nPM: suspend exit\nPM: suspend entry (deep)\n")); assert!(!nicht_aufgewacht("PM: suspend entry (deep)\nx\nPM: suspend exit\n")); assert!(!nicht_aufgewacht(""));
        let t = "2027-01-04 10:00:00 KWin 6.8.4: beim Start 2 mal abgestürzt [x]\n2027-01-05 10:00:00 KWin 6.8.4: läuft [x]\n"; assert!(kwin_schlecht(t, "2027-01-04") && !kwin_schlecht(t, "2027-01-05"));
        let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap(); assert!(krank(&j(r#"{"data":[{"/a":{"x":{"SmartFailing":{"type":"b","data":true}}}}]}"#)) && !krank(&j(r#"{"data":[{"/a":{"x":{"SmartFailing":{"type":"b","data":false},"SmartCriticalWarning":{"type":"as","data":[]}}}}]}"#)));
    }
}
