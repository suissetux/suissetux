// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Was Startprogramm, PAM-Modul und Verwaltung gemeinsam haben: Pfade, die einmalige Marke, die Einstellung und der Fehlerzähler.
//! Alle Funktionen arbeiten ohne Absturz: im Zweifel gilt „nein“, dann fragt die Anmeldung nach dem Passwort.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const KONF: &str = "/etc/suissetux/fingerabdruck.conf";
/// Laufzeitordner des Startdienstes (0700 root), nur hier liegt die Marke
pub const LAUF: &str = "/run/suissetux-finger";
pub const MARKE: &str = "marke";
/// SDDM-Einstellung für genau eine automatische Anmeldung; `/usr/lib/sddm/sddm.conf.d/90-fingerabdruck.conf` zeigt darauf
pub const ANMELDUNG: &str = "anmeldung.conf";
pub const FINGER: &str = "/var/lib/fprint";
/// Versiegeltes Passwort und Fehlerzähler (0700 root)
pub const ABLAGE: &str = "/var/lib/fprint/.anmeldung";
/// Sitzung, die nach dem Finger startet, wenn noch keine benutzt wurde
const SITZUNG: &str = "suissetux";
const SITZUNGEN: &str = "/usr/share/wayland-sessions";
pub const PAM_AUTO: &str = "/etc/pam.d/sddm-autologin";
pub const PAM_MODUL: &str = "/usr/lib/x86_64-linux-gnu/security/pam_suissetux_finger.so";
/// So viele Hundertstelsekunden gilt die Marke
pub const MARKE_GILT: u64 = 60 * 100;
/// Nach so vielen Fehlversuchen hintereinander hilft nur noch das Passwort
pub const SPERRE: u32 = 5;

/// Benutzername, wie ihn der Installer erlaubt. Schliesst „/“, „.“ und Leerzeichen aus.
pub fn name_gut(n: &str) -> bool {
    let b = n.as_bytes();
    matches!(b.first(), Some(b'a'..=b'z' | b'_')) && b.len() <= 32 && b.iter().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

fn ich() -> u32 { unsafe { libc::geteuid() } }

/// Für welche Konten ist der Finger eingerichtet? Je Konto eine Zeile `BENUTZER=…`. Die Datei muss uns gehören und darf für andere nicht schreibbar sein.
pub fn konten_in(datei: &Path) -> Vec<String> {
    let lesen = || -> Option<String> {
        let f = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(datei).ok()?;
        let m = f.metadata().ok()?;
        if !m.is_file() || m.uid() != ich() || m.mode() & 0o022 != 0 { return None }
        let mut t = String::new(); f.take(16384).read_to_string(&mut t).ok()?; Some(t)
    };
    let mut v: Vec<String> = vec![];
    for n in lesen().unwrap_or_default().lines().filter_map(|z| z.strip_prefix("BENUTZER=")).filter(|n| name_gut(n)) { if !v.iter().any(|x| x == n) { v.push(n.to_owned()) } }
    v
}
pub fn konten() -> Vec<String> { konten_in(Path::new(KONF)) }
pub fn eingerichtet_fuer(wer: &str) -> bool { konten().iter().any(|n| n == wer) }

/// Finger, wie fprintd sie zählt: 1 linker Daumen bis 5 linker kleiner Finger, 6 rechter Daumen bis 10 rechter kleiner Finger
pub const FINGERNAMEN: [&str; 10] = ["left-thumb", "left-index-finger", "left-middle-finger", "left-ring-finger", "left-little-finger", "right-thumb", "right-index-finger", "right-middle-finger", "right-ring-finger", "right-little-finger"];
/// Dateien der eingelernten Finger: `<ordner>/<treiber>/<sensor>/<1 bis a>`. Verweise zählen nie.
pub fn fingerdateien(ordner: &Path) -> Vec<(usize, PathBuf)> {
    let unter = |p: &Path, tief: bool| -> Vec<PathBuf> {
        fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|a| if tief { a.is_dir() } else { a.is_file() })).map(|e| e.path()).collect()
    };
    if !fs::symlink_metadata(ordner).is_ok_and(|m| m.is_dir()) { return vec![] }
    let mut v: Vec<(usize, PathBuf)> = unter(ordner, true).iter().flat_map(|t| unter(t, true)).flat_map(|s| unter(&s, false)).filter_map(|d| {
        let n = d.file_name()?.to_str()?; if n.len() != 1 { return None } let n = usize::from_str_radix(n, 16).ok().filter(|n| (1..=10).contains(n))?; Some((n - 1, d))
    }).collect();
    v.sort(); v
}
/// Namen der eingelernten Finger eines Kontos
pub fn finger_von(wer: &str) -> Vec<&'static str> {
    if !name_gut(wer) { return vec![] } let mut v: Vec<usize> = fingerdateien(&Path::new(FINGER).join(wer)).into_iter().map(|x| x.0).collect(); v.dedup(); v.into_iter().map(|n| FINGERNAMEN[n]).collect()
}
/// Ist für diesen Benutzer wirklich ein Finger eingelernt? Ein leerer Ordner genügt nicht: fprintd lässt ihn nach dem Löschen stehen.
pub fn hat_finger(wer: &str) -> bool { !finger_von(wer).is_empty() }

/// Wer sich zuletzt am Anmeldebildschirm oder mit dem Finger angemeldet hat, steht zuvorderst (Kennungen, je Zeile eine)
pub const ZULETZT: &str = "zuletzt";
fn reihe_aus(t: &str) -> Vec<u32> { t.lines().filter_map(|z| z.trim().parse().ok()).take(64).collect() }
/// Schreibt nur bei einer Änderung; scheitert es, ändert das an der Anmeldung nichts
pub fn zuletzt_merken(uid: u32) {
    let d = Path::new(ABLAGE).join(ZULETZT); let mut v = reihe_aus(&fs::read_to_string(&d).unwrap_or_default()); if v.first() == Some(&uid) { return }
    v.retain(|u| *u != uid); v.insert(0, uid); let _ = schreibe(&d, &v.iter().map(|u| format!("{u}\n")).collect::<String>());
}
/// Ordnet Konten danach; wer nicht vorkommt, folgt in der bisherigen Reihenfolge
pub fn nach_zuletzt<T>(v: &mut [(T, u32)]) { let r = reihe_aus(&fs::read_to_string(Path::new(ABLAGE).join(ZULETZT)).unwrap_or_default()); ordnen(v, &r) }
fn ordnen<T>(v: &mut [(T, u32)], r: &[u32]) { v.sort_by_key(|(_, u)| r.iter().position(|x| x == u).unwrap_or(usize::MAX)); }

/// Nach dem Finger startet dieselbe Sitzung wie beim letzten Mal. Nur eigene, und nur, wenn es sie noch gibt: Sonst käme statt des Desktops eine Fehlermeldung
pub fn sitzung() -> String { letzte_sitzung(&fs::read_to_string("/var/lib/sddm/state.conf").unwrap_or_default(), |n| Path::new(SITZUNGEN).join(format!("{n}.desktop")).is_file()) }
fn letzte_sitzung(t: &str, da: impl Fn(&str) -> bool) -> String {
    let mut drin = false;
    let w = t.lines().map(str::trim).filter_map(|z| { if z.starts_with('[') { drin = z == "[Last]"; return None } z.strip_prefix("Session=").filter(|_| drin) }).next().unwrap_or("");
    let n = w.rsplit('/').next().unwrap_or("").trim_end_matches(".desktop");
    if n.starts_with(SITZUNG) && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') && da(n) { n.into() } else { SITZUNG.into() }
}

/// Zeit seit dem Start in Hundertstelsekunden, Ruhezustand eingeschlossen
pub fn seit_start() -> Option<u64> {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) } != 0 { return None }
    Some(u64::try_from(t.tv_sec).ok()?.checked_mul(100)? + u64::try_from(t.tv_nsec).ok()? / 10_000_000)
}

pub fn marke_schreiben(uid: u32, zeit: u64) -> String { format!("{uid} {zeit}\n") }
/// Genau „<uid> <zeit>\n“, nur Ziffern: richtiger Benutzer, nicht aus der Zukunft, nicht älter als 60 Sekunden
pub fn marke_gut(inhalt: &[u8], uid: u32, jetzt: u64) -> bool {
    let zahl = |t: &str, stellen: usize| -> Option<u64> { if t.is_empty() || t.len() > stellen || !t.bytes().all(|c| c.is_ascii_digit()) { None } else { t.parse().ok() } };
    let Some((u, z)) = std::str::from_utf8(inhalt).ok().and_then(|t| t.strip_suffix('\n')).and_then(|t| t.split_once(' ')) else { return false };
    let (Some(u), Some(z)) = (zahl(u, 10), zahl(z, 18)) else { return false };
    // 2 Hundertstel Spielraum für die Rundung
    let Some(jetzt) = jetzt.checked_add(2) else { return false };
    u == u64::from(uid) && jetzt.checked_sub(z).is_some_and(|alt| alt <= MARKE_GILT)
}

pub fn siegel(uid: u32) -> PathBuf { Path::new(ABLAGE).join(format!("{uid}.cred")) }
/// Merker „für dieses Konto liegt bewusst kein Passwort hier“: Der Finger meldet an, gespeicherte Passwörter öffnet erst das Passwort. Siehe `tresor`.
pub fn ohne(uid: u32) -> PathBuf { Path::new(ABLAGE).join(format!("{uid}.ohne")) }
/// Liegen Finger und versiegeltes Passwort auf einem verschlüsselten Laufwerk? Im Zweifel nein.
pub fn verschluesselt() -> bool {
    use std::os::unix::fs::FileTypeExt;
    let Some((knoten, quelle)) = fs::read_to_string("/proc/self/mountinfo").ok().and_then(|t| eingehaengt(&t, Path::new(ABLAGE))) else { return false };
    // btrfs nennt eine erfundene Nummer: dann gilt die Gerätedatei
    let knoten = match fs::metadata(&quelle) { Ok(m) if m.file_type().is_block_device() => format!("{}:{}", libc::major(m.rdev()), libc::minor(m.rdev())), _ => knoten };
    fs::canonicalize(Path::new("/sys/dev/block").join(knoten)).is_ok_and(|p| krypt(&p, 0))
}
/// Gerätenummer und Gerätedatei des Dateisystems, in dem `pfad` liegt: der längste passende Ort, bei gleichen der zuletzt eingehängte
fn eingehaengt(liste: &str, pfad: &Path) -> Option<(String, String)> {
    liste.lines().filter_map(|z| { let (a, b) = z.split_once(" - ")?; let a: Vec<&str> = a.split(' ').collect(); let ort = a.get(4)?.replace("\\040", " "); pfad.starts_with(&ort).then(|| Some((ort.len(), a[2].to_owned(), b.split(' ').nth(1)?.to_owned())))? }).max_by_key(|x| x.0).map(|x| (x.1, x.2))
}
/// Verschlüsselt ist ein Gerät, wenn es selbst von dm-crypt kommt oder alles, worauf es liegt (LVM, RAID, Partition)
fn krypt(geraet: &Path, tiefe: u8) -> bool {
    if tiefe > 8 { return false } if fs::read_to_string(geraet.join("dm/uuid")).is_ok_and(|u| u.starts_with("CRYPT-")) { return true }
    let unten: Vec<PathBuf> = fs::read_dir(geraet.join("slaves")).into_iter().flatten().flatten().filter_map(|e| fs::canonicalize(e.path()).ok()).collect();
    if !unten.is_empty() { return unten.iter().all(|u| krypt(u, tiefe + 1)) }
    geraet.join("partition").exists() && geraet.parent().is_some_and(|p| krypt(p, tiefe + 1))
}
pub fn zaehler(uid: u32) -> PathBuf { Path::new(ABLAGE).join(format!("{uid}.fehl")) }
/// Fehlversuche hintereinander. Fehlt die Datei: 0. Ist sie beschädigt: gesperrt, die Anmeldung mit Passwort setzt sie zurück.
pub fn fehlversuche(datei: &Path) -> u32 {
    match fs::read(datei) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
        Err(_) => SPERRE,
        Ok(t) => std::str::from_utf8(&t).ok().map(str::trim).filter(|t| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit())).and_then(|t| t.parse().ok()).unwrap_or(SPERRE),
    }
}
/// Schreibt eine kleine Datei (0600) in einem Zug: entweder ganz oder gar nicht
pub fn schreibe(ziel: &Path, inhalt: &str) -> io::Result<()> {
    let mut neu = ziel.as_os_str().to_owned(); neu.push(".neu"); let neu = PathBuf::from(neu);
    let _ = fs::remove_file(&neu);
    let r = OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&neu)
        .and_then(|mut f: File| { f.write_all(inhalt.as_bytes())?; f.sync_all() }).and_then(|()| fs::rename(&neu, ziel));
    if r.is_err() { let _ = fs::remove_file(&neu); }
    r
}

/// Verlangt die PAM-Datei der automatischen Anmeldung wirklich die Prüfung durch unser Modul, vor allem anderen, das erlauben könnte?
/// Ohne das darf nie eine Einstellung zur automatischen Anmeldung entstehen (z. B. wenn die Originaldatei von SDDM zurückgekehrt ist).
pub fn pam_verlangt_finger(inhalt: &str) -> bool {
    let auth: Vec<Vec<&str>> = inhalt.lines().map(|z| z.split('#').next().unwrap_or("").split_whitespace().collect::<Vec<_>>()).filter(|w| matches!(w.first(), Some(&"auth" | &"-auth" | &"@include"))).collect();
    let Some(unser) = auth.iter().position(|w| w[..] == ["auth", "requisite", "pam_suissetux_finger.so", "freigeben"]) else { return false };
    // davor nur Verbote, direkt danach die echte Passwortprüfung. Dazwischen darf nur unser Modul entscheiden, dass kein Passwort da ist
    let ohne = usize::from(auth.get(unser + 1).is_some_and(|w| w[..] == ["auth", "sufficient", "pam_suissetux_finger.so", "ohne-passwort"]));
    auth[..unser].iter().all(|w| w.len() >= 3 && w[0] == "auth" && w[1] == "requisite") && auth.get(unser + 1 + ohne).is_some_and(|w| w[..] == ["auth", "requisite", "pam_unix.so", "use_first_pass"])
        // Ohne Passwort entfallen genau die Passwortprüfung und die Schlüsselbunde, nie eine weitere Prüfung
        && (ohne == 0 || auth[unser + 3..].iter().all(|w| (w.len() == 3 && w[..2] == ["-auth", "optional"]) || matches!(w[..], ["@include", "common-account" | "common-session" | "common-password"])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn ordner(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("suissetux-finger-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir(&p).unwrap(); p }

    #[test]
    fn sitzung_wie_beim_letzten_mal() {
        let s = |t: &str| letzte_sitzung(t, |n| ["suissetux", "suissetux-neu"].contains(&n));
        assert_eq!(s("[Last]\nSession=/usr/share/wayland-sessions/suissetux-neu.desktop\nUser=a\n"), "suissetux-neu");
        assert_eq!(s("[Last]\nSession=suissetux-neu.desktop\n"), "suissetux-neu");
        for x in ["", "[Last]\nUser=a\n", "[Last]\nSession=plasma.desktop\n", "[Last]\nSession=suissetux-weg.desktop\n", "[Last]\nSession=/x/../suissetux neu\n", "[Andere]\nSession=suissetux-neu\n"] { assert_eq!(s(x), "suissetux", "{x}") }
    }
    #[test] fn namen() {
        for n in ["alex", "_a", "a-b_9", &"a".repeat(32)] { assert!(name_gut(n), "{n}") }
        for n in ["", "9a", "-a", "../x", ".anmeldung", "a b", "A", "ä", "a/b", "a\n", &"a".repeat(33)] { assert!(!name_gut(n), "{n}") }
    }
    #[test] fn marke() {
        let gut = |t: &str| marke_gut(t.as_bytes(), 1000, 10_000);
        assert!(gut(&marke_schreiben(1000, 10_000)) && gut("1000 4002\n") && gut("1000 10002\n"));
        for t in ["1000 4001\n", "1000 10003\n", "1001 10000\n", "0 10000\n", "1000 10000", "1000 10000 \n", "1000  10000\n", " 1000 10000\n", "+1000 10000\n", "1000 -5\n", "1000 100.5\n", "1000 100,5\n", "1000 99999999999999999999\n",
            "1000 18446744073709551615\n", "4294968296 10000\n", "1000\n", "\n", "", "1000 10000\n\n", "1000 10000\n1000 10000\n", "1000 0x10\n", "1000 10000\0\n"] { assert!(!gut(t), "{t:?}") }
        assert!(!marke_gut(b"1000 1\xff\n", 1000, 1) && !marke_gut(b"1000 5\n", 1000, u64::MAX));
    }
    #[test] fn einstellung() {
        let o = ordner("konf"); let f = o.join("k"); let wer = |t: &str, m: u32| { fs::write(&f, t).unwrap(); fs::set_permissions(&f, fs::Permissions::from_mode(m)).unwrap(); konten_in(&f) };
        assert_eq!(wer("BENUTZER=anna\n", 0o644), ["anna"]); assert_eq!(wer("# x\nBENUTZER=anna\nBENUTZER=reto\nBENUTZER=anna", 0o600), ["anna", "reto"]);
        for (t, m) in [("BENUTZER=anna\n", 0o666), ("BENUTZER=anna\n", 0o664), ("BENUTZER=../x\n", 0o644), ("", 0o644)] { assert!(wer(t, m).is_empty(), "{t:?} {m:o}") } assert_eq!(wer("BENUTZER=../x\nBENUTZER=reto\n", 0o644), ["reto"]);
        fs::remove_file(&f).unwrap(); assert!(konten_in(&f).is_empty() && konten_in(&o).is_empty()); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn finger() {
        let o = ordner("abdruck"); let w = o.join("anna"); assert!(fingerdateien(&w).is_empty()); let d = w.join("cs9711/0"); fs::create_dir_all(&d).unwrap(); assert!(fingerdateien(&w).is_empty(), "leerer Ordner");
        for n in ["7", "a", "1", "b", "0", "11", "x"] { fs::write(d.join(n), "").unwrap() } fs::create_dir(d.join("3")).unwrap(); std::os::unix::fs::symlink(d.join("7"), d.join("2")).unwrap();
        assert_eq!(fingerdateien(&w).iter().map(|x| FINGERNAMEN[x.0]).collect::<Vec<_>>(), ["left-thumb", "right-index-finger", "right-little-finger"]);
        std::os::unix::fs::symlink(&w, o.join("reto")).unwrap(); assert!(fingerdateien(&o.join("reto")).is_empty(), "Verweis"); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn reihenfolge() {
        assert_eq!(reihe_aus("1001\nx\n 1000 \n\n-3\n"), [1001, 1000]); let mut v = [("anna", 1000), ("reto", 1001), ("mia", 1002)];
        ordnen(&mut v, &[1002, 7, 1000]); assert_eq!(v.map(|x| x.0), ["mia", "anna", "reto"]); ordnen(&mut v, &[]); assert_eq!(v.map(|x| x.0), ["mia", "anna", "reto"]);
    }
    #[test] fn laufwerk() {
        let t = "22 1 252:1 / / rw,noatime shared:1 - ext4 /dev/mapper/cryptroot rw\n30 22 0:25 / /var rw - btrfs /dev/sda2 rw\n31 22 8:9 / /var/lib/fprint/.a rw - ext4 /dev/sdb9 rw\n32 22 8:1 / /boot/efi rw - vfat /dev/sda1 rw\nkaputt\n";
        assert_eq!(eingehaengt(t, Path::new("/var/lib/fprint/.anmeldung")), Some(("0:25".into(), "/dev/sda2".into()))); assert_eq!(eingehaengt(t, Path::new("/etc/x")), Some(("252:1".into(), "/dev/mapper/cryptroot".into())));
        assert_eq!(eingehaengt(&format!("{t}40 22 7:1 / /var rw - ext4 /dev/loop1 rw\n"), Path::new("/var/lib")).unwrap().0, "7:1", "der zuletzt eingehängte"); assert_eq!(eingehaengt("", Path::new("/")), None);
        let o = ordner("block"); let g = |n: &str, uuid: Option<&str>, auf: &[&str]| { let p = o.join(n); fs::create_dir_all(p.join("slaves")).unwrap(); if let Some(u) = uuid { fs::create_dir_all(p.join("dm")).unwrap(); fs::write(p.join("dm/uuid"), u).unwrap() } for a in auf { std::os::unix::fs::symlink(o.join(a), p.join("slaves").join(a.replace('/', "-"))).unwrap() } p };
        g("sda", None, &[]); let teil = g("sda/sda1", None, &[]); fs::write(teil.join("partition"), "1").unwrap(); let c = g("dm-0", Some("CRYPT-LUKS2-abc-cryptroot\n"), &["sda/sda1"]); let v = g("dm-1", Some("LVM-xyz"), &["dm-0"]); let halb = g("dm-2", Some("LVM-xyz"), &["dm-0", "sda/sda1"]);
        assert!(krypt(&c, 0) && krypt(&v, 0)); assert!(!krypt(&teil, 0) && !krypt(&halb, 0) && !krypt(&o.join("fehlt"), 0)); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn fehlerzaehler() {
        let o = ordner("fehl"); let f = o.join("1000.fehl"); assert_eq!(fehlversuche(&f), 0);
        for (t, n) in [("0\n", 0), ("4\n", 4), ("4", 4), ("5\n", 5), ("", SPERRE), ("x", SPERRE), ("-1\n", SPERRE), ("99999999999\n", SPERRE)] { fs::write(&f, t).unwrap(); assert_eq!(fehlversuche(&f), n, "{t:?}") }
        schreibe(&f, "3\n").unwrap(); assert_eq!(fehlversuche(&f), 3); assert_eq!(fs::metadata(&f).unwrap().mode() & 0o777, 0o600); assert!(schreibe(&o.join("fehlt/x"), "1").is_err()); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn pam_datei() {
        let unsere = include_str!("../../system/sddm-autologin.pam"); assert!(pam_verlangt_finger(unsere));
        let sddm = "auth requisite pam_nologin.so\nauth required pam_permit.so\n@include common-account\n"; assert!(!pam_verlangt_finger(sddm) && !pam_verlangt_finger(""));
        assert!(!pam_verlangt_finger(&unsere.replace("pam_suissetux_finger.so", "pam_anders.so")));
        assert!(!pam_verlangt_finger(&unsere.replace("auth       requisite  pam_unix.so", "#auth       requisite  pam_unix.so")));
        assert!(!pam_verlangt_finger(&format!("auth sufficient pam_permit.so\n{unsere}")) && !pam_verlangt_finger(&format!("@include common-auth\n{unsere}")));
        assert!(!pam_verlangt_finger(&unsere.replace("auth       requisite  pam_suissetux", "auth       optional   pam_suissetux")));
        // Die Zeile ohne Passwort: nur unser Modul, nur genau so
        let zeile = "auth       sufficient pam_suissetux_finger.so ohne-passwort\n"; assert!(unsere.contains(zeile) && pam_verlangt_finger(&unsere.replace(zeile, "")), "alte Fassung");
        for x in ["auth       sufficient pam_permit.so\n", "auth       [success=3 default=ignore] pam_suissetux_finger.so ohne-passwort\n", "auth       [default=done] pam_suissetux_finger.so ohne-passwort\n", "auth       sufficient pam_suissetux_finger.so\n"] { assert!(!pam_verlangt_finger(&unsere.replace(zeile, x)), "{x}") }
        for x in ["auth       sufficient pam_permit.so", "auth       required   pam_faillock.so", "@include common-auth"] { assert!(!pam_verlangt_finger(&unsere.replace("-auth      optional   pam_kwallet5.so", x)), "{x}") } assert!(pam_verlangt_finger(&unsere.replace("-auth      optional   pam_kwallet5.so", "")));
    }
}
