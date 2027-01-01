// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fragen an apt und dpkg, die nichts ändern und keine Rechte brauchen.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path, process::{Command, Stdio}};

pub fn befehl(prog: &str) -> Command {
    let mut c = Command::new(prog);
    c.env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null());
    c
}
/// Wie `output`, aber mit Frist: Ein Werkzeug, das nie antwortet, hielte sonst die ganze Anzeige auf
pub fn befristet(c: &mut Command, frist: std::time::Duration) -> std::io::Result<std::process::Output> {
    use std::{io::Read, thread, time::{Duration, Instant}};
    fn leser(q: Option<impl Read + Send + 'static>) -> Option<thread::JoinHandle<Vec<u8>>> { q.map(|mut q| thread::spawn(move || { let mut v = Vec::new(); let _ = q.read_to_end(&mut v); v })) }
    let mut k = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (a, b, bis) = (leser(k.stdout.take()), leser(k.stderr.take()), Instant::now() + frist);
    let status = loop {
        if let Some(s) = k.try_wait()? { break s }
        if Instant::now() >= bis { let _ = k.kill(); let _ = k.wait(); return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, format!("{}: keine Antwort in {} s", c.get_program().to_string_lossy(), frist.as_secs()))) }
        thread::sleep(Duration::from_millis(10));
    };
    let holen = |l: Option<thread::JoinHandle<Vec<u8>>>| l.and_then(|l| l.join().ok()).unwrap_or_default();
    Ok(std::process::Output { status, stdout: holen(a), stderr: holen(b) })
}
fn text(c: &mut Command) -> String { c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Angaben { pub version: String, pub laden: u64, pub belegt: u64, pub webseite: String, pub kurz: String }

/// Felder eines Eintrags aus `apt-cache show` oder `Packages`; Fortsetzungszeilen zählen nicht
fn felder(eintrag: &str) -> impl Iterator<Item = (&str, &str)> {
    eintrag.lines().filter(|z| !z.starts_with(' ')).filter_map(|z| z.split_once(':')).map(|(k, w)| (k, w.trim()))
}

pub fn eintraege(t: &str) -> HashMap<String, Angaben> {
    let mut aus = HashMap::new();
    for e in t.split("\n\n") {
        let (mut name, mut a) = (String::new(), Angaben::default());
        for (k, w) in felder(e) {
            match k {
                "Package" => name = w.into(),
                "Version" => a.version = w.into(),
                "Size" => a.laden = w.parse().unwrap_or(0),
                "Installed-Size" => a.belegt = w.parse::<u64>().unwrap_or(0).saturating_mul(1024),
                "Homepage" => a.webseite = w.into(),
                "Description" | "Description-en" => a.kurz = crate::text::zeile(w, 160),
                _ => {}
            }
        }
        if !name.is_empty() { aus.entry(name).or_insert(a); }
    }
    aus
}

/// Fassung, die apt installieren würde (mit allen Vorrang-Regeln)
pub fn zeigen(namen: &[String]) -> HashMap<String, Angaben> {
    let mut aus = HashMap::new();
    for teil in namen.chunks(1500) {
        aus.extend(eintraege(&text(befehl("apt-cache").args(["show", "--no-all-versions", "--"]).args(teil))));
    }
    aus
}

/// Installierte Pakete dieser Architektur mit Fassung
pub fn installiert() -> HashMap<String, String> {
    let t = text(befehl("dpkg-query").args(["-W", "-f", "${Package}\t${Architecture}\t${db:Status-Status}\t${Version}\n"]));
    installiert_aus(&t)
}
fn installiert_aus(t: &str) -> HashMap<String, String> {
    t.lines().filter_map(|z| {
        let mut f = z.split('\t');
        let (n, a, s, v) = (f.next()?, f.next()?, f.next()?, f.next()?);
        (a != "i386" && s == "installed").then(|| (n.to_string(), v.to_string()))
    }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Liste { pub datei: String, pub herkunft: String, pub teil: String, pub ort: String, pub suite: String, pub vertraut: bool }

/// Liegt zur Liste ein unterschriebenes Verzeichnis? Mit `Trusted: yes` nimmt apt auch Quellen ohne Unterschrift und nennt sie vertraut.
/// `namen`: Dateien im Ordner der Listen; `None`, wenn er sich nicht lesen lässt
pub fn unterschrieben(datei: &str, namen: Option<&[String]>) -> bool {
    let Some(v) = namen else { return true }; let n = datei.rsplit('/').next().unwrap_or(datei);
    v.iter().filter_map(|f| f.strip_suffix("InRelease").or_else(|| f.strip_suffix("Release.gpg"))).any(|anfang| !anfang.is_empty() && n.starts_with(anfang))
}
/// Dateinamen im Ordner der Listen
pub fn listennamen() -> Option<Vec<String>> { Some(std::fs::read_dir("/var/lib/apt/lists").ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()) }

/// Heruntergeladene Listen einer Sorte (`Packages`, `DEP-11`) mit ihrer Herkunft
pub fn listen(sorte: &str) -> Vec<Liste> {
    let t = text(befehl("apt-get").args(["indextargets", "--format", "$(FILENAME)\t$(ORIGIN)\t$(COMPONENT)\t$(SITE)\t$(SUITE)\t$(TRUSTED)\t$(ARCHITECTURE)", &format!("Created-By: {sorte}")]));
    listen_aus(&t)
}
fn listen_aus(t: &str) -> Vec<Liste> {
    t.lines().filter_map(|z| {
        let f: Vec<&str> = z.split('\t').collect();
        // Fehlt eine Angabe, lässt apt den Platzhalter stehen
        let w = |i: usize| if f[i].starts_with("$(") { String::new() } else { f[i].to_string() };
        (f.len() >= 7 && f[6] != "i386").then(|| Liste { datei: w(0), herkunft: w(1), teil: w(2), ort: w(3).trim_end_matches('/').into(), suite: w(4), vertraut: f[5] == "yes" })
    }).collect()
}

/// Inhalt einer Liste, auch wenn apt sie gepackt ablegt
pub fn inhalt(datei: &str) -> String {
    match std::fs::read(datei) {
        Ok(b) if datei.ends_with(".gz") => gz(&b),
        Ok(b) if !datei.ends_with(".lz4") && !datei.ends_with(".xz") && !datei.ends_with(".zst") => String::from_utf8_lossy(&b).into_owned(),
        _ => text(befehl("/usr/lib/apt/apt-helper").args(["cat-file", datei])),
    }
}
pub fn gz(b: &[u8]) -> String {
    use std::io::Read;
    let mut v = Vec::new();
    // Obergrenze gegen gepackte Bomben
    let _ = flate2::read::GzDecoder::new(b).take(400 << 20).read_to_end(&mut v);
    String::from_utf8_lossy(&v).into_owned()
}

/// Woher die Fassung kommt, die apt nehmen würde: (Herausgeber, Rechnername).
/// Beides leer: Sie steht in keiner Quelle, wurde also von Hand aus einer Datei installiert.
pub fn quelle(paket: &str) -> Option<(String, String)> {
    let t = text(befehl("apt-cache").args(["policy", "--", paket]));
    let Some(ort) = ort_aus(&t) else { return nur_hier(&t).then(Default::default) };
    let l = listen("Packages").into_iter().find(|l| l.ort == ort);
    Some((l.map(|l| l.herkunft).unwrap_or_default(), rechner(&ort)))
}
/// Lesbarer Name einer Quelle. Manche Anbieter tragen dort nur technische Angaben ein.
pub fn anbieter(herkunft: &str, rechner: &str) -> String {
    match rechner { "packages.mozilla.org" => "Mozilla".into(), "download.onlyoffice.com" => "ONLYOFFICE".into(), "repo.steampowered.com" => "Valve".into(), "downloads.claude.ai" => "Anthropic".into(), _ if herkunft.is_empty() => rechner.into(), _ => crate::text::zeile(herkunft, 60) }
}
/// `https://packages.mozilla.org/apt` → `packages.mozilla.org`
pub fn rechner(ort: &str) -> String {
    match ort.split_once("://") { Some((_, r)) => r.split('/').next().unwrap_or(r).to_string(), None => ort.split_once(':').map_or(ort, |(_, r)| r).to_string() }
}
fn nur_hier(t: &str) -> bool { ort_aus(t).is_none() && t.contains("/var/lib/dpkg/status") }
fn ort_aus(t: &str) -> Option<String> {
    let k = t.lines().find_map(|z| z.trim().strip_prefix("Candidate: "))?;
    let mut z = t.lines().skip_while(|z| !z.trim_start_matches([' ', '*']).starts_with(&format!("{k} ")));
    z.next()?;
    let adresse = z.map(str::trim).take_while(|z| z.contains("Packages") || z.contains("/var/lib/dpkg/status")).find(|z| z.contains("Packages"))?;
    Some(adresse.split_whitespace().nth(1)?.trim_end_matches('/').to_string())
}

const SPERREN: &[&str] = &["/var/lib/dpkg/lock-frontend", "/var/lib/dpkg/lock", "/var/lib/apt/lists/lock", "/var/cache/apt/archives/lock"];
/// Richtet gerade ein anderes Programm Pakete ein? (nur als Administrator zuverlässig)
pub fn gesperrt() -> bool {
    use rustix::process::{Flock, FlockType, fcntl_getlk};
    SPERREN.iter().any(|p| std::fs::File::open(p).is_ok_and(|f| fcntl_getlk(&f, &Flock::from(FlockType::WriteLock)).is_ok_and(|b| b.is_some())))
}

/// Hat ein Abbruch (Absturz, Strom weg) etwas halb fertig zurückgelassen?
pub fn unterbrochen() -> bool { unterbrochen_in(Path::new("/var/lib/dpkg")) }
pub fn unterbrochen_in(d: &Path) -> bool {
    let reste = std::fs::read_dir(d.join("updates")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()));
    reste || std::fs::read_to_string(d.join("status")).is_ok_and(|s| s.lines().filter_map(|z| z.strip_prefix("Status: ")).any(|z| {
        let mut w = z.split(' ').skip(1);
        let (fehler, stand) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        fehler != "ok" || matches!(stand, "half-installed" | "unpacked" | "half-configured" | "triggers-awaited" | "triggers-pending")
    }))
}

/// Entpackt, aber nicht eingerichtet (gleiche Ausgabe mit [`HALBE`]): Das Skript des Pakets ist gescheitert
pub fn uneingerichtet(t: &str) -> Vec<String> {
    t.lines().filter_map(|z| match z.split(' ').collect::<Vec<_>>()[..] { [n, "install", "ok", "unpacked" | "half-configured"] => Some(n.strip_suffix(":amd64").unwrap_or(n)), _ => None }).filter(|n| crate::namen::paket(n.strip_suffix(":i386").unwrap_or(n))).map(String::from).collect()
}

/// Halb entpackte Pakete aus `dpkg-query -W -f` mit [`HALBE`]. Weder dpkg noch `apt-get -f` stellen sie von selbst fertig.
/// Erste Liste: neu einspielen. Zweite Liste: Das Entfernen war schon beschlossen und wird zu Ende geführt.
pub const HALBE: &str = "${binary:Package} ${db:Status-Want} ${db:Status-Eflag} ${db:Status-Status}\\n";
pub fn halbe(t: &str) -> (Vec<String>, Vec<String>) {
    let (mut neu, mut weg) = (Vec::new(), Vec::new());
    for z in t.lines() {
        let v: Vec<&str> = z.split(' ').collect();
        let [name, will, fehler, stand] = v[..] else { continue };
        // Die eigene Architektur weglassen, damit der Schutz wichtiger Pakete den Namen erkennt
        let name = name.strip_suffix(":amd64").unwrap_or(name);
        if (fehler == "ok" && stand != "half-installed") || !crate::namen::paket(name.strip_suffix(":i386").unwrap_or(name)) { continue }
        if matches!(will, "deinstall" | "purge") { weg.push(name.into()) } else { neu.push(name.into()) }
    }
    (neu, weg)
}

/// Pakete aus unserer eigenen Quelle, die eine App sind (Teile des Systems heissen `suissetux-…`)
/// Eigene Apps heissen „Sui…“. Der Rest der Paketquelle sind Teile des Systems und fremde Treiber wie `nvidia-vaapi-driver`
fn eigene_app(paket: &str) -> bool { paket.starts_with("sui") && !paket.starts_with("suissetux-") && crate::namen::paket(paket) }
pub fn sui_pakete() -> Vec<String> {
    let mut v: Vec<String> = listen("Packages").iter().filter(|l| l.herkunft == "SuisseTux").flat_map(|l| {
        inhalt(&l.datei).lines().filter_map(|z| z.strip_prefix("Package: ")).map(str::to_string).collect::<Vec<_>>()
    }).filter(|n| eigene_app(n)).collect();
    v.sort();
    v.dedup();
    v
}

/// Zuletzt nach Updates gesucht
pub fn zuletzt_geprueft() -> Option<std::time::SystemTime> {
    ["/var/lib/suissetux-software/geprueft", "/var/lib/apt/periodic/update-success-stamp", "/var/lib/apt/lists/partial"].iter().filter_map(|p| std::fs::metadata(p).ok()?.modified().ok()).max()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_mit_unterschrift() {
        let v: Vec<String> = ["a.ch_debian_dists_trixie_InRelease", "b.ch_x_Release.gpg", "b.ch_x_Release", "127.0.0.1_._Packages"].map(String::from).into();
        assert!(unterschrieben("/var/lib/apt/lists/a.ch_debian_dists_trixie_main_binary-amd64_Packages", Some(&v)) && unterschrieben("/var/lib/apt/lists/b.ch_x_Packages", Some(&v)));
        assert!(!unterschrieben("/var/lib/apt/lists/127.0.0.1_._Packages", Some(&v)) && !unterschrieben("/var/lib/apt/lists/a.ch_debian_dists_sid_main_binary-amd64_Packages", Some(&v)));
        assert!(unterschrieben("x", None) && !unterschrieben("x", Some(&["InRelease".into()])));
    }
    /// Ein stummes Werkzeug hält nichts auf, und lange Ausgaben kommen ganz an
    #[test]
    fn frist() {
        let d = std::time::Duration::from_millis(300); let ab = std::time::Instant::now();
        assert_eq!(befristet(befehl("sleep").arg("20"), d).unwrap_err().kind(), std::io::ErrorKind::TimedOut); assert!(ab.elapsed().as_secs() < 5);
        let o = befristet(befehl("sh").args(["-c", "head -c 300000 /dev/zero; echo weh >&2; exit 3"]), d * 30).unwrap(); assert_eq!((o.status.code(), o.stdout.len(), o.stderr.as_slice()), (Some(3), 300_000, &b"weh\n"[..]));
    }
    #[test]
    fn nur_eigene_apps() {
        for (n, da) in [("suicalendar", true), ("suineu", true), ("suissetux-klang", false), ("nvidia-vaapi-driver", false), ("sui calc", false)] { assert_eq!(eigene_app(n), da, "{n}") }
    }
    #[test]
    fn eintrag() {
        let m = eintraege("Package: vlc\nVersion: 3.0.21-1\nInstalled-Size: 10\nSize: 2000\nDepends: libc6 (>= 2), a | b\nDescription: Spieler\n Package: falsch\n\nPackage: chromium-x\nPre-Depends: debconf, snapd\nVersion: 1\n");
        assert_eq!(m["vlc"], Angaben { version: "3.0.21-1".into(), laden: 2000, belegt: 10240, kurz: "Spieler".into(), ..Default::default() });
        assert!(m.len() == 2);
    }
    #[test]
    fn installierte() {
        let m = installiert_aus("a\tamd64\tinstalled\t1\nb\ti386\tinstalled\t1\nc\tall\tconfig-files\t1\nd\tall\tinstalled\t2-1\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m["d"], "2-1");
    }
    #[test]
    fn herkunft() {
        let t = "firefox:\n  Installed: 161\n  Candidate: 162~b\n  Version table:\n     162~b 1001\n       1001 https://packages.mozilla.org/apt mozilla/main amd64 Packages\n *** 161 100\n        100 /var/lib/dpkg/status\n";
        assert_eq!(ort_aus(t).as_deref(), Some("https://packages.mozilla.org/apt"));
        assert_eq!(rechner("https://packages.mozilla.org/apt"), "packages.mozilla.org");
        assert_eq!(ort_aus("x:\n  Candidate: 1\n  Version table:\n *** 1 500\n        500 file:/opt/suissetux-repo ./ Packages\n        100 /var/lib/dpkg/status\n").as_deref(), Some("file:/opt/suissetux-repo"));
        assert_eq!(rechner("file:/opt/suissetux-repo"), "/opt/suissetux-repo");
        assert_eq!(ort_aus("x:\n  Candidate: (none)\n"), None);
        assert!(nur_hier("demoapp:\n  Installed: 1.2.3-1\n  Candidate: 1.2.3-1\n  Version table:\n *** 1.2.3-1 100\n        100 /var/lib/dpkg/status\n"));
        // Von Hand eine neuere Fassung installiert, als die Quelle hat
        assert!(nur_hier("vlc:\n  Installed: 9\n  Candidate: 9\n  Version table:\n *** 9 100\n        100 /var/lib/dpkg/status\n     3 500\n        500 http://archive.ubuntu.com/ubuntu resolute/universe amd64 Packages\n"));
        assert!(!nur_hier(t) && !nur_hier("x:\n  Candidate: (none)\n"));
    }
    #[test]
    fn abbruch_erkennen() {
        let d = std::env::temp_dir().join(format!("suisoftware-dpkg-{}", std::process::id()));
        std::fs::create_dir_all(d.join("updates")).unwrap();
        let s = |t: &str| std::fs::write(d.join("status"), t).unwrap();
        s("Package: a\nStatus: install ok installed\n\nPackage: b\nStatus: deinstall ok config-files\n");
        assert!(!unterbrochen_in(&d));
        s("Package: a\nStatus: install ok unpacked\n");
        assert!(unterbrochen_in(&d));
        s("Package: a\nStatus: install reinstreq half-installed\n");
        assert!(unterbrochen_in(&d));
        s("");
        std::fs::write(d.join("updates/0001"), "").unwrap();
        assert!(unterbrochen_in(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn halb_entpackt() {
        let (neu, weg) = halbe("libc6:amd64 install ok installed\nlibpng16-16t64:amd64 install reinstreq half-installed\nvlc deinstall ok half-installed\nx install ok unpacked\n-y install reinstreq half-installed\nkaputt\n");
        assert_eq!((neu, weg), (vec!["libpng16-16t64".to_string()], vec!["vlc".to_string()]));
        assert_eq!(uneingerichtet("libc6:amd64 install ok installed\naa:amd64 install ok half-configured\nbb:i386 install ok unpacked\ncc hold ok unpacked\nvlc deinstall ok half-configured\n-y install ok unpacked\nd install reinstreq half-installed\n"), ["aa", "bb:i386"]);
    }
    #[test]
    fn listenzeilen() {
        let l = listen_aus("/x/P\tUbuntu\tmain\tmirror\tresolute\tyes\tamd64\n/x/Q\tUbuntu\tmain\tm\tresolute\tyes\ti386\nkaputt\n");
        assert_eq!(l.len(), 1);
        assert!(l[0].vertraut);
    }
}
