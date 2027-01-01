// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ganze Erkennung gegen einen nachgebauten Baum: /proc, Paketdatenbank, Startdateien, Kernmodule
use schutzstand::{Bericht, Echtzeit, Grund, Lage, Programm, Stand, Wurzel, erkennen::{self, Dienst, Dienste}, liste::Liste, roh};
use std::{fs, os::unix::fs::symlink, path::PathBuf};

const JETZT: i64 = 1_798_600_000;
struct Pc { o: PathBuf, dienste: Dienste, pid: u32, da: Vec<String> }
impl Pc {
    fn neu(name: &str) -> Self {
        let o = std::env::temp_dir().join(format!("schutzstand-{}-{name}", std::process::id())); let _ = fs::remove_dir_all(&o); let mut p = Pc { o, dienste: Dienste::new(), pid: 100, da: vec![] };
        p.datei("/usr/share/suissetux/schutzprogramme.toml", include_str!("../daten/schutzprogramme.toml")); p.datei("/sys/module/apparmor/parameters/enabled", "Y\n"); p.datei("/sys/module/apparmor/parameters/mode", "enforce\n"); p.datei("/sys/kernel/security/apparmor/profiles", "firefox (enforce)\nsteam (unconfined)\nalt (complain)\n"); p.datei("/proc/modules", "ext4 1 0 - Live 0x0\n");
        p.datei("/var/lib/dpkg/status", ""); fs::create_dir_all(p.o.join("var/lib/dpkg/info")).unwrap(); p.dienst("apparmor.service", true, ""); p.prozess("/usr/lib/systemd/systemd", "", None); p.prozess("/usr/bin/bash", "", None); p
    }
    fn datei(&self, p: &str, t: &str) { let p = self.o.join(&p[1..]); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap() }
    fn dienst(&mut self, n: &str, laeuft: bool, b: &str) { self.dienste.insert(n.into(), Dienst { da: true, laeuft, gescheitert: false, beschreibung: b.into() }); }
    fn paket(&mut self, n: &str, bereich: &str, b: &str, dateien: &[&str]) { self.da.push(format!("Package: {n}\nStatus: install ok installed\nSection: {bereich}\nArchitecture: amd64\nDescription: {b}\n lang\n")); self.datei("/var/lib/dpkg/status", &self.da.join("\n")); self.datei(&format!("/var/lib/dpkg/info/{n}.list"), &format!("/.\n{}\n", dateien.join("\n"))); for d in dateien { if !self.o.join(&d[1..]).exists() { self.datei(d, "") } } }
    fn prozess(&mut self, exe: &str, dienst: &str, marken: Option<&str>) {
        self.pid += 1; let p = format!("/proc/{}", self.pid); self.datei(&format!("{p}/cgroup"), &if dienst.is_empty() { "0::/user.slice/user-1000.slice/session-2.scope\n".to_string() } else { format!("0::/system.slice/{dienst}\n") }); fs::create_dir_all(self.o.join(&p[1..]).join("fd")).unwrap(); symlink(exe, self.o.join(&p[1..]).join("exe")).unwrap(); symlink("/dev/null", self.o.join(&p[1..]).join("fd/0")).unwrap();
        if let Some(m) = marken { symlink("anon_inode:[fanotify]", self.o.join(&p[1..]).join("fd/3")).unwrap(); self.datei(&format!("{p}/fdinfo/3"), &format!("pos:\t0\nflags:\t02004002\nmnt_id:\t16\nino:\t1\nfanotify flags:4 event-flags:8000\n{m}\n")) }
    }
    /// Der letzte Prozess läuft als root, etwa mit sudo gestartet
    fn uid0(&self) { self.datei(&format!("/proc/{}/status", self.pid), "Name:\tx\nUid:\t0\t0\t0\t0\n") }
    fn app(&self, k: &str, name: &str, exec: &str, dazu: &str) { self.datei(&format!("/usr/share/applications/{k}.desktop"), &format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon={k}\n{dazu}\n")) }
    fn ohne_rechte(&self) -> Bericht { let w = Wurzel::neu(&self.o); erkennen::beurteilen(erkennen::suchen(&w, &Liste::laden(&w), None, JETZT), Some(&self.dienste)) }
    fn b(&self) -> Bericht { let w = Wurzel::neu(&self.o); let l = Liste::laden(&w); let r = roh::alles(&w, &l, JETZT); erkennen::beurteilen(erkennen::suchen(&w, &l, Some(r), JETZT), Some(&self.dienste)) }
    fn eines(&self) -> Programm { let b = self.b(); assert_eq!(b.programme.len(), 1, "{:?}", b.programme); b.programme[0].clone() }
}
impl Drop for Pc { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.o); } }
const LAUFWERK: &str = "fanotify sdev:fd00001 mflags:0 mask:10020 ignored_mask:0"; const ORDNER: &str = "fanotify ino:2a sdev:fd00001 mflags:0 mask:8000028 ignored_mask:0"; const NAMEN: &str = "fanotify sdev:fd00001 mflags:0 mask:400003c0 ignored_mask:0";

#[test] fn ohne_antivirenprogramm() {
    let mut p = Pc::neu("ohne"); p.paket("libclamav12", "libs", "anti-virus utility for Unix - library", &["/usr/lib/libclamav.so.12"]); p.paket("dolphin", "kde", "file manager", &["/usr/bin/dolphin"]); p.paket("python3-virus", "python", "malware scanner bindings", &["/usr/lib/systemd/system/x.service"]); p.paket("rkhunter", "admin", "rootkit, backdoor, sniffer and exploit scanner, antivirus", &["/usr/lib/systemd/system/rkhunter.service"]); p.paket("suissetux-schutzstand", "misc", "SuisseTux: erkennt Antivirenprogramme", &["/usr/lib/systemd/system/suissetux-schutzstand.service"]);
    // Dateisuche und Freigabeliste sehen zu oder halten an, sind aber keine Antivirenprogramme
    p.prozess("/usr/bin/fsearch", "", Some(NAMEN)); p.prozess("/usr/sbin/fapolicyd", "fapolicyd.service", Some(LAUFWERK)); p.prozess("/usr/bin/tracker", "tracker.service", Some(ORDNER));
    let b = p.b(); assert!(b.programme.is_empty() && b.vollstaendig, "{b:?}"); assert_eq!((b.apparmor.lage, b.apparmor.durchgesetzt, b.apparmor.nur_melden, b.fassung), (Lage::Aktiv, 1, 1, 1));
}
#[test] fn apparmor_lagen() {
    let mut p = Pc::neu("apparmor"); let l = |p: &Pc| { let a = p.b().apparmor; (a.lage, a.grund) }; let o = p.ohne_rechte(); assert!(!o.vollstaendig); assert_eq!((o.apparmor.lage, o.apparmor.grund), (Lage::Unbekannt, Grund::NichtLesbar));
    p.datei("/sys/module/apparmor/parameters/mode", "complain\n"); assert_eq!(l(&p), (Lage::Eingeschraenkt, Grund::NurMeldung)); p.datei("/sys/module/apparmor/parameters/mode", "enforce\n");
    p.dienst("apparmor.service", false, ""); assert_eq!(l(&p), (Lage::Eingeschraenkt, Grund::Dienst)); p.dienst("apparmor.service", true, "");
    p.datei("/sys/kernel/security/apparmor/profiles", "a (complain)\n"); assert_eq!(l(&p), (Lage::Eingeschraenkt, Grund::NurMeldung)); p.datei("/sys/kernel/security/apparmor/profiles", "steam (unconfined)\n"); assert_eq!(l(&p), (Lage::Eingeschraenkt, Grund::KeineRegeln));
    p.datei("/sys/module/apparmor/parameters/enabled", "N\n"); assert_eq!(l(&p), (Lage::Aus, Grund::Kernel)); fs::remove_dir_all(p.o.join("sys")).unwrap(); assert_eq!(l(&p), (Lage::Aus, Grund::Kernel)); assert!(p.b().vollstaendig);
}
#[test] fn clamav() {
    let mut p = Pc::neu("clamav"); p.paket("clamav-daemon", "utils", "anti-virus utility for Unix - scanner daemon", &["/usr/sbin/clamd", "/usr/sbin/clamonacc", "/usr/lib/systemd/system/clamav-daemon.service"]); p.paket("clamav-freshclam", "utils", "anti-virus utility for Unix - virus database update utility", &["/usr/lib/systemd/system/clamav-freshclam.service"]);
    p.datei("/var/lib/clamav/daily.cvd", &format!("{:<512}", "ClamAV-VDB:01 Dec 2026 08-24 +0000:1:x")); p.datei("/var/lib/clamav/daily.cld", &format!("{:<512}", "ClamAV-VDB:17 Dec 2026 08-24 +0000:2:x")); p.dienst("clamav-daemon.service", false, "");
    let a = p.eines(); assert_eq!((a.name.as_str(), a.bekannt, a.stand, a.echtzeit, a.liste, a.oeffnen, a.symbol), ("ClamAV", true, Stand::NichtAktiv, Echtzeit::Aus, Some(1_797_495_840), None, None));
    // Der Scanner läuft: Das allein ist noch kein Echtzeitschutz
    p.dienst("clamav-daemon.service", true, ""); let a = p.eines(); assert_eq!((a.stand, a.echtzeit), (Stand::Aktiv, Echtzeit::Aus));
    p.dienst("clamav-clamonacc.service", true, ""); p.prozess("/usr/sbin/clamonacc", "clamav-clamonacc.service", Some(ORDNER)); let a = p.eines(); assert_eq!((a.stand, a.echtzeit, a.nur_ordner), (Stand::Aktiv, Echtzeit::Meldet, true));
    p.prozess("/usr/sbin/clamonacc", "clamav-clamonacc.service", Some(LAUFWERK)); let a = p.eines(); assert_eq!((a.echtzeit, a.nur_ordner), (Echtzeit::Blockiert, false));
    // Ohne den Teil mit Rechten keine Aussage zum Echtzeitschutz, aber zur Virenliste
    let o = p.ohne_rechte(); assert_eq!((o.programme[0].stand, o.programme[0].echtzeit, o.programme[0].liste), (Stand::Aktiv, Echtzeit::Unbekannt, Some(1_797_495_840)));
    p.paket("clamtk", "utils", "graphical front-end for ClamAV", &["/usr/share/applications/clamtk.desktop"]); p.app("clamtk", "ClamTk", "clamtk %F", "Keywords=antivirus;scan;"); let a = p.eines(); assert_eq!((a.name.as_str(), a.oeffnen.as_deref(), a.symbol.as_deref()), ("ClamAV", Some("clamtk"), Some("clamtk")));
}
#[test] fn eset_mit_kernmodul() {
    let mut p = Pc::neu("eset"); p.paket("eea", "misc", "ESET Endpoint Antivirus", &["/opt/eset/eea/sbin/startd", "/usr/lib/systemd/system/eea.service"]); p.app("ESET-Oberflaeche", "ESET Endpoint Antivirus", "/opt/eset/eea/lib/egui", "Icon=/opt/eset/eea/share/icon.png"); p.dienst("eea.service", true, "");
    let a = p.eines(); assert_eq!((a.kennung.as_str(), a.stand, a.echtzeit, a.liste, a.oeffnen.as_deref()), ("eset", Stand::Aktiv, Echtzeit::Aus, None, Some("ESET-Oberflaeche")), "Modul nicht geladen, zum Beispiel wegen Secure Boot");
    p.datei("/proc/modules", "eset_rtp 200 1 - Live 0x0\n"); assert_eq!(p.eines().echtzeit, Echtzeit::Geladen); p.dienst("eea.service", false, ""); let a = p.eines(); assert_eq!((a.stand, a.echtzeit), (Stand::NichtAktiv, Echtzeit::Aus));
}
/// Installer ohne Paket: nur Dateien unter /opt
#[test] fn sophos_ohne_paket() { let mut p = Pc::neu("sophos"); p.datei("/opt/sophos-spl/plugins/av/VERSION.ini", ""); p.dienst("sophos-spl.service", true, ""); assert_eq!((p.eines().name.as_str(), p.eines().echtzeit), ("Sophos", Echtzeit::Aus)); p.prozess("/opt/sophos-spl/plugins/av/sbin/soapd", "sophos-spl.service", Some(ORDNER)); assert_eq!(p.eines().echtzeit, Echtzeit::Meldet) }
#[test] fn unbekannte() {
    // Nur am Verhalten erkannt, mit Paket und Oberfläche
    let mut p = Pc::neu("fremd"); p.paket("musterschutz", "misc", "protects your computer", &["/opt/muster/bin/wache", "/usr/lib/systemd/system/muster.service", "/usr/share/applications/muster.desktop"]); p.app("muster", "Muster Schutz", "/opt/muster/bin/gui", ""); p.prozess("/opt/muster/bin/wache", "muster.service", Some(LAUFWERK));
    let a = p.eines(); assert_eq!((a.kennung.as_str(), a.name.as_str(), a.bekannt, a.stand, a.echtzeit, a.oeffnen.as_deref(), a.symbol.as_deref(), a.liste), ("fremd-muster", "Muster Schutz", false, Stand::Aktiv, Echtzeit::Blockiert, Some("muster"), Some("muster"), None));
    // Ohne Paket und Oberfläche nennt der Dienst den Namen
    let mut p = Pc::neu("fremd2"); p.prozess("/usr/bin/python3.14", "wache.service", Some(LAUFWERK)); p.dienst("wache.service", true, "Haus\u{202e} Wache"); assert_eq!(p.eines().name, "Haus Wache"); p.dienste.remove("wache.service"); assert_eq!(p.eines().name, "wache");
    let mut p = Pc::neu("fremd3"); p.prozess("/home/x/pruefer (deleted)", "", Some(LAUFWERK)); assert!(p.b().programme.is_empty(), "gewöhnlicher Benutzer"); p.uid0(); assert_eq!(p.eines().name, "pruefer");
    // Am Verhalten noch nichts zu sehen, aber das Paket nennt sich so
    let mut p = Pc::neu("fremd4"); p.paket("neuav", "utils", "Neu Antivirus for Linux", &["/usr/lib/systemd/system/neuav.service", "/usr/lib/systemd/system/neuav@.service"]); p.dienst("neuav.service", false, "Neu AV"); let a = p.eines(); assert_eq!((a.name.as_str(), a.stand, a.echtzeit, a.dienste.len()), ("neuav", Stand::NichtAktiv, Echtzeit::Aus, 1)); p.dienst("neuav.service", true, "Neu AV"); assert_eq!(p.eines().echtzeit, Echtzeit::Unbekannt);
    // Startdatei ohne Paket
    let p = Pc::neu("fremd5"); p.datei("/usr/local/share/applications/eigenav.desktop", "[Desktop Entry]\nType=Application\nName=Eigen AV\nExec=/usr/local/bin/eigenav\nKeywords=Virus;Antivirus;\n"); let a = p.eines(); assert_eq!((a.name.as_str(), a.stand, a.symbol), ("Eigen AV", Stand::Unbekannt, None));
}
#[test] fn eigene_liste_und_entfernt() {
    let mut p = Pc::neu("eigen"); p.datei("/etc/suissetux/schutzprogramme.d/haus.toml", "[[programm]]\nkennung = \"haus\"\nname = \"Hausschutz\"\ndateien = [\"/opt/haus/x\"]\ndienste = [\"haus.service\"]\n"); assert!(p.b().programme.is_empty()); p.datei("/opt/haus/x", ""); assert_eq!((p.eines().name.as_str(), p.eines().bekannt, p.eines().stand), ("Hausschutz", true, Stand::NichtAktiv));
    p.dienst("haus.service", true, ""); assert_eq!(p.eines().echtzeit, Echtzeit::Unbekannt); fs::remove_dir_all(p.o.join("opt")).unwrap(); assert!(p.b().programme.is_empty());
}
/// Das JSON ist die Schnittstelle für andere: Namen und Werte bleiben
#[test] fn json() {
    let mut p = Pc::neu("json"); p.paket("clamav-daemon", "utils", "x", &["/usr/sbin/clamd"]); p.dienst("clamav-daemon.service", true, ""); let b = p.b(); let t = serde_json::to_value(&b).unwrap();
    assert_eq!(t, serde_json::json!({ "fassung": 1, "vollstaendig": true, "apparmor": { "lage": "aktiv", "grund": "keiner", "durchgesetzt": 1, "nur_melden": 1 }, "programme": [{ "kennung": "clamav", "name": "ClamAV", "bekannt": true, "stand": "aktiv", "echtzeit": "aus", "nur_ordner": false, "liste": null, "oeffnen": null, "symbol": null, "dienste": ["clamav-daemon.service", "clamav-clamonacc.service"] }] }));
    assert_eq!(serde_json::from_value::<Bericht>(t).unwrap(), b); assert_eq!(serde_json::to_value(Stand::NichtAktiv).unwrap(), "nicht-aktiv"); assert_eq!(serde_json::to_value(Lage::Eingeschraenkt).unwrap(), "eingeschraenkt");
}
