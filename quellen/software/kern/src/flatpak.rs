// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Flatpak: Listen lesen und die Ausgabe während der Arbeit deuten. Flatpak prüft Rechte und Signaturen selbst.
use crate::apt::{befehl, befristet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ort { #[default] System, Benutzer }
impl Ort { pub fn schalter(self) -> &'static str { match self { Ort::System => "--system", Ort::Benutzer => "--user" } } }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eintrag { pub kennung: String, pub name: String, pub version: String, pub zweig: String, pub quelle: String, pub ort: Ort, pub groesse: u64, pub laufzeit: bool }

pub fn da() -> bool { std::path::Path::new("/usr/bin/flatpak").exists() }

/// Auch eine sehr langsame Leitung schafft eine Liste in dieser Zeit
const NETZFRIST: std::time::Duration = std::time::Duration::from_secs(120);
fn zeilen(args: &[&str]) -> Result<Vec<Vec<String>>, String> {
    let o = befristet(befehl("flatpak").args(args), NETZFRIST).map_err(|e| e.to_string())?;
    if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    Ok(String::from_utf8_lossy(&o.stdout).lines().map(|z| z.split('\t').map(|f| f.trim().to_string()).collect()).collect())
}

/// „32.1 MB“, „1.2 GB“, „32,1 MB“, auch mit geschütztem Leerzeichen
pub fn bytes(s: &str) -> u64 {
    let s = s.replace(['\u{a0}', '\u{202f}'], " ").replace(',', ".").replace("< ", "");
    let mut w = s.split_whitespace();
    let zahl: f64 = w.next().and_then(|z| z.parse().ok()).unwrap_or(0.0);
    let mal = match w.next().unwrap_or("") { "kB" | "KB" => 1e3, "MB" => 1e6, "GB" => 1e9, "KiB" => 1024.0, "MiB" => 1048576.0, "GiB" => 1073741824.0, _ => 1.0 };
    (zahl * mal) as u64
}

pub fn installiert() -> Vec<Eintrag> {
    if !da() { return Vec::new() }
    let z = zeilen(&["list", "--columns=application,name,version,branch,origin,installation,size,runtime"]).unwrap_or_default();
    z.iter().filter_map(|f| eintrag(f)).collect()
}
fn eintrag(f: &[String]) -> Option<Eintrag> {
    if f.len() < 7 || !crate::namen::flatpak(&f[0]) { return None }
    Some(Eintrag { kennung: f[0].clone(), name: crate::text::zeile(&f[1], 80), version: crate::text::zeile(&f[2], 40), zweig: f[3].clone(), quelle: f[4].clone(), ort: if f[5] == "user" { Ort::Benutzer } else { Ort::System }, groesse: bytes(&f[6]), laufzeit: f.get(7).is_none_or(String::is_empty) })
}

/// Anstehende Updates (fragt das Netz) und die Quellen, die nicht antworteten. Jede Quelle wird einzeln gefragt:
/// `remote-ls` ohne Namen bricht bei der ersten unerreichbaren ganz ab, dann fehlten auch die Updates aller anderen.
pub fn updates(da: &[Eintrag]) -> (Vec<Eintrag>, Vec<String>) {
    let (mut aus, mut stumm) = (Vec::new(), Vec::new());
    for (quelle, ort) in zu_fragen(da, &quellen()) {
        match zeilen(&["remote-ls", "--updates", ort.schalter(), "--columns=application,name,version,branch,origin,download-size,runtime", &quelle]) {
            Ok(z) => aus.extend(z.iter().filter_map(|f| neu(f, ort))),
            Err(e) => { eprintln!("Flatpak, Quelle {quelle}: {e}"); stumm.push(quelle) }
        }
    }
    (aus, stumm)
}
fn neu(f: &[String], ort: Ort) -> Option<Eintrag> {
    if f.len() < 6 || !crate::namen::flatpak(&f[0]) { return None }
    Some(Eintrag { kennung: f[0].clone(), name: crate::text::zeile(&f[1], 80), version: crate::text::zeile(&f[2], 40), zweig: f[3].clone(), quelle: f[4].clone(), ort, groesse: bytes(&f[5]), laufzeit: f.get(6).is_none_or(String::is_empty) })
}
/// Quellen, aus denen etwas installiert ist. Einzelne Dateien (Bündel) hinterlassen eine Quelle ohne Adresse, dort gibt es nichts zu fragen.
fn zu_fragen(da: &[Eintrag], quellen: &[(String, String, Ort)]) -> Vec<(String, Ort)> {
    let mut v: Vec<(String, Ort)> = Vec::new();
    for e in da {
        let q = (e.quelle.clone(), e.ort);
        if !v.contains(&q) && !e.quelle.starts_with('-') && quellen.iter().any(|(n, adresse, o)| *n == e.quelle && *o == e.ort && adresse.contains("://")) { v.push(q) }
    }
    v
}
pub fn quellen() -> Vec<(String, String, Ort)> {
    if !da() { return Vec::new() }
    zeilen(&["remotes", "--columns=name,url,options"]).unwrap_or_default().into_iter().filter(|f| !f.is_empty()).map(|f| (f[0].clone(), f.get(1).cloned().unwrap_or_default(), if f.get(2).is_some_and(|o| o.contains("user")) { Ort::Benutzer } else { Ort::System })).collect()
}

/// NVIDIA braucht für Flatpak-Apps eine Grafik-Laufzeit in genau der Fassung des geladenen Treibers.
/// Nach einem Treiber-Update fehlt sie, und Flatpak führt das nicht als Update auf.
pub fn nvidia_fehlt(treiber: Option<&str>, da: &[Eintrag]) -> Option<String> {
    let v = treiber?.trim();
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit() || b == b'.') || !da.iter().any(|e| !e.laufzeit) { return None }
    let n = format!("org.freedesktop.Platform.GL.nvidia-{}", v.replace('.', "-"));
    (!da.iter().any(|e| e.kennung == n)).then_some(n)
}
/// Die fehlende Grafik-Laufzeit, sobald es sie bei Flathub gibt. Zu einem ganz neuen Treiber kommt sie erst Tage später; vorher wäre das ein Update, das immer scheitert.
pub fn nvidia_offen(da: &[Eintrag]) -> Option<String> { nvidia_fehlt(nvidia_treiber().as_deref(), da).filter(|n| befristet(befehl("flatpak").args(["remote-info", "--system", "flathub", n]), NETZFRIST).is_ok_and(|o| o.status.success())) }
pub fn nvidia_treiber() -> Option<String> { std::fs::read_to_string("/sys/module/nvidia/version").ok() }

/// Grössen, Fassung und Rechte einer App bei Flathub (fragt das Netz)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fern {
    pub version: String, pub laden: u64, pub belegt: u64, pub rechte: Rechte,
    /// Download der gemeinsamen Laufzeit, wenn sie noch fehlt
    pub grundlage: u64,
}
/// Worauf die App ausserhalb ihres Bereichs zugreift
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rechte { pub netz: bool, pub alle_dateien: bool, pub ordner: bool, pub geraete: bool }

pub fn fern(quelle: &str, kennung: &str) -> Option<Fern> {
    if !crate::namen::flatpak(kennung) || quelle.starts_with('-') { return None }
    let lauf = |zusatz: &[&str]| befehl("flatpak").args(["remote-info", "--system"]).args(zusatz).args([quelle, kennung]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let mut f = fern_aus(&lauf(&[])?);
    let meta = lauf(&["--show-metadata"]).unwrap_or_default();
    f.rechte = rechte_aus(&meta);
    if let Some(l) = laufzeit_aus(&meta) {
        let da = ["--system", "--user"].iter().any(|o| befehl("flatpak").args(["info", o, "--show-ref", &l]).output().is_ok_and(|o| o.status.success()));
        if !da { f.grundlage = befehl("flatpak").args(["remote-info", "--system", quelle, &l]).output().map_or(0, |o| fern_aus(&String::from_utf8_lossy(&o.stdout)).laden) }
    }
    Some(f)
}
/// Rechte einer installierten App, die in keinem Katalog steht
pub fn lokal(kennung: &str, ort: Ort) -> Option<Fern> {
    if !crate::namen::flatpak(kennung) { return None }
    let o = befehl("flatpak").args(["info", ort.schalter(), "--show-metadata", kennung]).output().ok().filter(|o| o.status.success())?;
    Some(Fern { rechte: rechte_aus(&String::from_utf8_lossy(&o.stdout)), ..Default::default() })
}
/// `runtime=org.kde.Platform/x86_64/6.11` → `org.kde.Platform//6.11`
fn laufzeit_aus(t: &str) -> Option<String> {
    let mut v = t.lines().find_map(|z| z.strip_prefix("runtime="))?.trim().split('/');
    let (k, _, zweig) = (v.next()?, v.next()?, v.next()?);
    (crate::namen::flatpak(k) && !zweig.is_empty() && zweig.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))).then(|| format!("{k}//{zweig}"))
}
fn fern_aus(t: &str) -> Fern {
    let w = |k: &str| t.lines().find_map(|z| z.trim().strip_prefix(k).and_then(|r| r.strip_prefix(':'))).map(str::trim).unwrap_or("").to_string();
    let inst = { let i = w("Installed"); if i.is_empty() { w("Installed Size") } else { i } };
    let lad = { let i = w("Download"); if i.is_empty() { w("Download Size") } else { i } };
    Fern { version: crate::text::zeile(&w("Version"), 40), laden: bytes(&lad), belegt: bytes(&inst), rechte: Rechte::default(), grundlage: 0 }
}
pub fn rechte_aus(t: &str) -> Rechte {
    let mut r = Rechte::default();
    let mut drin = false;
    for z in t.lines() {
        if z.starts_with('[') { drin = z.trim() == "[Context]"; continue }
        let Some((k, w)) = z.split_once('=').filter(|_| drin) else { continue };
        let hat = |x: &[&str]| w.split(';').any(|e| x.contains(&e.split(':').next().unwrap_or("")));
        match k.trim() {
            "shared" => r.netz = hat(&["network"]),
            "devices" => r.geraete = hat(&["all"]),
            "filesystems" => { r.alle_dateien = hat(&["host", "home"]); r.ordner = !r.alle_dateien && w.split(';').any(|e| !e.is_empty() && !e.starts_with("xdg-run/") && !e.starts_with("xdg-config/")) }
            _ => {}
        }
    }
    r
}

/// Fortschritt aus der Terminalausgabe: (Schritt, von, Anteil 0..1)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lauf { pub schritt: u32, pub von: u32, pub anteil: Option<f32>, pub fehler: Vec<String> }
impl Lauf {
    pub fn zeile(&mut self, roh: &str) {
        let z = ohne_steuerung(roh);
        if let Some(f) = z.trim().strip_prefix("error: ").or_else(|| z.trim().strip_prefix("Error: ")) { self.fehler.push(crate::text::zeile(f, 300)); }
        if let Some((a, b)) = z.split_whitespace().find_map(|w| { let (a, b) = w.trim_end_matches('…').split_once('/')?; Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)) }).filter(|(a, b)| *a >= 1 && a <= b && *b < 1000) { if a != self.schritt { self.anteil = None } self.schritt = a; self.von = b; }
        if let Some(p) = z.match_indices('%').filter_map(|(i, _)| z[..i].rsplit(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()).next_back().filter(|p| *p <= 100) { self.anteil = Some(p as f32 / 100.0) }
    }
    pub fn gesamt(&self) -> Option<f32> {
        if self.von == 0 { return self.anteil }
        Some(((self.schritt.max(1) - 1) as f32 + self.anteil.unwrap_or(0.0)) / self.von as f32)
    }
}
fn ohne_steuerung(s: &str) -> String {
    let (mut aus, mut z) = (String::new(), s.chars().peekable());
    while let Some(c) = z.next() {
        if c == '\u{1b}' {
            if z.next_if_eq(&'[').is_some() { for d in z.by_ref() { if ('@'..='~').contains(&d) { break } } }
            else if z.next_if_eq(&']').is_some() { for d in z.by_ref() { if d == '\u{7}' || d == '\\' { break } } }
        } else if !c.is_control() { aus.push(c) }
    }
    aus
}

/// Warum Flatpak gescheitert ist. Die Reihenfolge zählt: In einer Meldung stehen oft mehrere Sätze, der genaueste gewinnt.
pub fn grund(e: &str) -> crate::auftrag::Grund {
    use crate::auftrag::Grund::*;
    let k = e.to_ascii_lowercase();
    let hat = |v: &[&str]| v.iter().any(|m| k.contains(m));
    if e.contains(crate::auftrag::SPERRE) { return Probe }
    if hat(&["not allowed for user", "not authorized", "authentication was canceled", "authentication canceled"]) { KeinRecht }
    else if hat(&["not enough disk space", "no space", "min-free-space", "free space, but only"]) { KeinPlatz }
    // Ein Fehler beim Holen der Unterschrift ist noch keine ungültige
    else if hat(&["server returned http", "server returned status"]) { Quelle }
    else if hat(&["while fetching", "resolve host", "could not connect", "couldn't connect", "network is unreachable", "network unreachable", "connection re", "connection timed out", "timeout was reached", "ssl connect"]) { KeinNetz }
    else if hat(&["gpg", "signature"]) { Signatur }
    else if hat(&["unable to load summary", "network", "timeout", "timed out"]) { KeinNetz }
    else if k.contains("runtime") && hat(&["was not found", "not found"]) || k.contains("later flatpak version") { Unvertraeglich }
    else if hat(&["nothing matches", "no such ref", "no remote refs found", "can't find ref", "couldn't find ref"]) { Unbekannt }
    // „Aborted due to failure“ steht am Schluss eines Fehlers, nicht eines Abbruchs
    else if hat(&["aborted by user", "cancel"]) || k.contains("aborted") && !k.contains("aborted due to failure") { Abgebrochen }
    else { Fehlgeschlagen }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sätze aus flatpak 1.16 und libostree
    #[test]
    fn gruende() {
        use crate::auftrag::Grund::*;
        for (t, g) in [
            ("Flatpak system operation Deploy not allowed for user", KeinRecht),
            ("Unable to load summary from remote flathub: While fetching https://dl.flathub.org/repo/summary.idx: [6] Could not resolve hostname", KeinNetz),
            ("While pulling app/org.kde.krita/x86_64/stable from remote flathub: While fetching https://dl.flathub.org/repo/x: [56] Failure when receiving data from the peer", KeinNetz),
            ("While fetching https://dl.flathub.org/repo/summary.idx.sig: Server returned HTTP 503", Quelle),
            ("Unable to load summary from remote flathub: While fetching https://dl.flathub.org/repo/summary.idx: Server returned HTTP 502", Quelle),
            ("Unable to load summary from remote flathub: GPG verification enabled, but no summary signatures found (use gpg-verify-summary=false in remote config to disable)", Signatur),
            ("Not enough disk space to complete this operation", KeinPlatz),
            ("The application org.x.Y/x86_64/stable requires the runtime org.kde.Platform/x86_64/6.9 which was not found", Unvertraeglich),
            ("No remote refs found for ‘org.x.Y’", Unbekannt), ("Aborted by user", Abgebrochen),
            ("Failed to install org.x.Y: Irgendwas\nAborted due to failure (Irgendwas)", Fehlgeschlagen), ("Remote \"flathub\" not found", Fehlgeschlagen), ("", Fehlgeschlagen),
        ] { assert_eq!(grund(t), g, "{t}") }
    }
    #[test]
    fn laufzeit() {
        assert_eq!(laufzeit_aus("[Application]\nname=x\nruntime=org.kde.Platform/x86_64/6.11\n").as_deref(), Some("org.kde.Platform//6.11"));
        assert!(laufzeit_aus("runtime=--user/x/y").is_none() && laufzeit_aus("").is_none());
    }
    #[test]
    fn jede_quelle_einzeln() {
        let e = |k: &str, q: &str, ort| Eintrag { kennung: k.into(), quelle: q.into(), ort, ..Default::default() };
        let q = |n: &str, a: &str, o| (n.to_string(), a.to_string(), o);
        let da = [e("a.b.C", "flathub", Ort::System), e("a.b.D", "flathub", Ort::System), e("a.b.C", "flathub", Ort::Benutzer), e("x.y.Z", "z-origin", Ort::System), e("n.n.N", "--user", Ort::System)];
        let quellen = [q("flathub", "https://dl.flathub.org/repo/", Ort::System), q("flathub", "https://dl.flathub.org/repo/", Ort::Benutzer), q("z-origin", "", Ort::System), q("--user", "https://x", Ort::System)];
        assert_eq!(zu_fragen(&da, &quellen), [("flathub".to_string(), Ort::System), ("flathub".to_string(), Ort::Benutzer)]);
        let f = |s: &str| s.split('|').map(str::to_string).collect::<Vec<_>>();
        let n = neu(&f("org.kde.krita|Krita|5.2.12|stable|flathub|120.5 MB|org.kde.Platform/x86_64/6.9"), Ort::System).unwrap();
        assert_eq!((n.version.as_str(), n.groesse, n.laufzeit), ("5.2.12", 120_500_000, false));
        assert!(neu(&f("org.kde.Platform||6.9|6.9|flathub|1 MB|"), Ort::System).unwrap().laufzeit && neu(&f("x"), Ort::System).is_none());
    }
    #[test]
    fn groessen() {
        assert_eq!(bytes("32.1 MB"), 32_100_000);
        assert_eq!(bytes("1,5\u{a0}GB"), 1_500_000_000);
        assert_eq!(bytes("< 1.0 kB"), 1000);
        assert_eq!(bytes("quatsch"), 0);
    }
    #[test]
    fn fortschritt() {
        let mut l = Lauf::default();
        l.zeile("\u{1b}[2K\rInstalling 2/5… ██████ 40%  3.2 MB/s  00:03");
        assert_eq!((l.schritt, l.von, l.anteil), (2, 5, Some(0.4)));
        assert!((l.gesamt().unwrap() - 0.28).abs() < 0.001);
        l.zeile("Installing 3/5…");
        assert!((l.gesamt().unwrap() - 0.4).abs() < 0.001);
        l.zeile("error: No space");
        assert_eq!(l.fehler, ["No space"]);
        l.zeile("ä%ü ö% 999%");
    }
    #[test]
    fn rechte() {
        assert_eq!(rechte_aus("[Application]\nname=x\n[Context]\nshared=network;ipc;\nfilesystems=xdg-download;xdg-run/pipewire-0;\ndevices=dri;\n"), Rechte { netz: true, ordner: true, ..Default::default() });
        assert_eq!(rechte_aus("[Context]\nfilesystems=home:ro;\ndevices=all;\n[Session Bus Policy]\nshared=network\n"), Rechte { alle_dateien: true, geraete: true, ..Default::default() });
    }
    #[test]
    fn nvidia() {
        let app = Eintrag { kennung: "org.a.B".into(), ..Default::default() };
        assert_eq!(nvidia_fehlt(Some("620.73.04\n"), std::slice::from_ref(&app)).as_deref(), Some("org.freedesktop.Platform.GL.nvidia-620-73-04"));
        let gl = Eintrag { kennung: "org.freedesktop.Platform.GL.nvidia-620-73-04".into(), laufzeit: true, ..Default::default() };
        assert!(nvidia_fehlt(Some("620.73.04"), &[app.clone(), gl]).is_none() && nvidia_fehlt(None, &[app]).is_none() && nvidia_fehlt(Some("620.73.04"), &[]).is_none());
    }
}
