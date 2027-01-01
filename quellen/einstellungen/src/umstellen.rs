// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Systemsprache wechseln. Die Oberfläche ruft `/usr/lib/suissetux/sprache-umstellen de_CH` über pkexec auf; die Arbeit macht ein
//! eigener systemd-Dienst: Er läuft weiter, wenn die Einstellungen schliessen oder jemand sich abmeldet, und hält das Ausschalten auf.
//! Angenommen wird nur eine Kennung aus der Sprachliste des Installers, nie ein Paketname.
//! Region und Masseinheiten (`--region de_CH.UTF-8`, `--masse metrisch|zoll`) brauchen keine Pakete und gelten sofort.
use crate::{daten::{Schritt, Sprachlauf}, dienste::{self, Fehler, zeit}};
use protokoll::Sprache;
use std::{collections::BTreeSet, io::{BufRead, BufReader}, os::unix::process::CommandExt, process::{Command, ExitCode, Stdio}};

pub const PROGRAMM: &str = "/usr/lib/suissetux/sprache-umstellen";
const EINHEIT: &str = "suissetux-sprache"; pub const STAND: &str = "/run/suissetux-sprache/stand"; const ANWENDEN: &str = "/usr/lib/suissetux/sprache-anwenden";
/// Ausgänge des Dienstes
pub const OHNE_NETZ: i32 = 10; pub const NICHT_INSTALLIERT: i32 = 11; pub const NICHT_GESETZT: i32 = 12; pub const START_ALT: i32 = 13;

/// Was der Installer für diese Sprache einspielt. Der Test in `tests/sprachpakete.rs` vergleicht mit `programme()` im Installer.
pub fn pakete(s: &Sprache) -> Vec<String> {
    let o = s.oberflaeche; let mut p = vec![format!("tesseract-ocr-{}", s.tesseract), "tesseract-ocr-eng".into(), s.woerterbuch.into()];
    if let Some(m) = s.mozilla { p.extend([format!("firefox-l10n-{m}"), format!("thunderbird-l10n-{m}")]) } if o != "en" { p.extend(["hunspell-en-us".into(), format!("manpages-{o}")]) }
    p.extend(sprachhilfen(s.locale).iter().map(|x| (*x).to_owned())); p.sort(); p.dedup(); p
}
/// Silbentrennung, Synonyme und Wortliste wie im Installer, damit später installierte Programme wie LibreOffice sofort alles haben
fn sprachhilfen(l: &str) -> &'static [&'static str] {
    match l {
        "de_CH" => &["hyphen-de", "mythes-de-ch", "wswiss"], "de_AT" => &["hyphen-de", "mythes-de", "wogerman"], "fr_CH" | "fr_FR" => &["hyphen-fr", "mythes-fr", "wfrench"], "it_CH" | "it_IT" => &["hyphen-it", "mythes-it", "witalian"],
        "en_GB" => &["hyphen-en-gb", "mythes-en-us", "wbritish"], "en_US" => &["hyphen-en-us", "mythes-en-us", "wamerican"], _ => &["hyphen-de", "mythes-de", "wngerman"],
    }
}
/// Hat jemand Firefox, Thunderbird oder die Texterkennung entfernt, sollen sie nicht über ihre Sprachdatei zurückkommen
fn fehlende(alle: Vec<String>, da: &BTreeSet<String>) -> Vec<String> {
    alle.into_iter().filter(|p| !da.contains(p) && [("firefox-l10n-", "firefox"), ("thunderbird-l10n-", "thunderbird"), ("tesseract-ocr-", "tesseract-ocr")].iter().all(|(teil, haupt)| !p.starts_with(teil) || da.contains(*haupt))).collect()
}
pub(crate) fn installiert() -> BTreeSet<String> {
    Command::new("dpkg-query").args(["-W", "-f", "${db:Status-Abbrev} ${Package}\n"]).output().map(|a| String::from_utf8_lossy(&a.stdout).lines().filter_map(|z| z.strip_prefix("ii ").map(|p| p.trim().to_string())).collect()).unwrap_or_default()
}
/// Zeile von apt (`APT::Status-Fd`): „dlstatus:3:41.2:…“ beim Laden, „pmstatus:paket:63.1:…“ beim Einspielen. Davor kann angefangener Text von dpkg stehen
fn fortschritt(z: &str) -> Option<(Schritt, u8)> {
    let mut t = z.get(["dlstatus:", "pmstatus:"].iter().find_map(|w| z.find(w))?..)?.splitn(4, ':'); let s = match t.next()? { "dlstatus" => Schritt::Laden, "pmstatus" => Schritt::Einspielen, _ => return None }; let _ = t.next()?;
    Some((s, t.next()?.parse::<f32>().ok()?.clamp(0.0, 100.0) as u8))
}
fn melden(ziel: &str, s: Schritt, prozent: u8) { let neu = format!("{STAND}.neu"); let _ = std::fs::write(&neu, Sprachlauf { ziel: ziel.into(), schritt: s, prozent }.zeile()).and_then(|()| std::fs::rename(&neu, STAND)); }
/// Läuft gerade ein Wechsel? Das Verzeichnis verschwindet mit dem Dienst
pub fn stand() -> Option<Sprachlauf> { Sprachlauf::aus(&std::fs::read_to_string(STAND).ok()?) }

pub(crate) fn apt(args: &[&str], melden: &mut dyn FnMut(Schritt, u8)) -> bool {
    // Ohne Shell: Die Schutzprofile erlauben keine. Der Fortschritt kommt darum im selben Strom wie der übrige Text, und der geht weiter ins Protokoll
    let fest = ["-o", "APT::Status-Fd=1", "-o", "Dpkg::Use-Pty=0", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "Acquire::Retries=2", "-o", "Acquire::http::Timeout=20", "-o", "Acquire::https::Timeout=20", "-o", "DPkg::Lock::Timeout=600"];
    let k = Command::new("apt-get").args(args).args(fest).env("DEBIAN_FRONTEND", "noninteractive").env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::piped()).spawn();
    let Ok(mut k) = k else { return false }; let mut alt = None;
    if let Some(a) = k.stdout.take() { for z in BufReader::new(a).split(b'\n').map_while(Result::ok) { let z = String::from_utf8_lossy(&z); for z in z.split('\r').filter(|z| !z.trim().is_empty()) { match fortschritt(z) { Some(f) => if args[0] == "install" && alt != Some(f) { melden(f.0, f.1); alt = Some(f) }, None => eprintln!("{z}") } } } }
    k.wait().is_ok_and(|s| s.success())
}
/// Ohne Verbindung meldet NetworkManager etwas anderes als „full“. Weiss er es nicht, entscheidet das Ergebnis von apt; bei bestehender Verbindung ist nur eine Quelle gestört
pub(crate) fn ohne_netz(listen: bool) -> bool { netz_fehlt(&Command::new("nmcli").args(["-t", "-g", "CONNECTIVITY", "general"]).env("LC_ALL", "C").output().map(|a| String::from_utf8_lossy(&a.stdout).into_owned()).unwrap_or_default(), listen) }
fn netz_fehlt(nm: &str, listen: bool) -> bool { match nm.trim() { "full" => false, "none" | "limited" | "portal" => true, _ => !listen } }

/// Zeile „fr_CH.UTF-8 UTF-8“ einschalten; `None`, wenn sie schon gilt
fn gebiet_ein(t: &str, l: &str) -> Option<String> {
    let soll = format!("{l}.UTF-8 UTF-8"); if t.lines().any(|z| z.trim() == soll) { return None } let mut da = false;
    let mut v: Vec<String> = t.lines().map(|z| if !da && z.trim_start_matches(['#', ' ']).trim_end() == soll { da = true; soll.clone() } else { z.into() }).collect(); if !da { v.push(soll) } Some(v.join("\n") + "\n")
}
fn sprachumgebung(l: &str) -> Result<(), Fehler> {
    let da = || Command::new("locale").arg("-a").output().is_ok_and(|a| String::from_utf8_lossy(&a.stdout).lines().any(|z| z == format!("{l}.utf8")));
    if let Some(n) = gebiet_ein(&std::fs::read_to_string("/etc/locale.gen").unwrap_or_default(), l) { std::fs::write("/etc/locale.gen.neu", n)?; std::fs::rename("/etc/locale.gen.neu", "/etc/locale.gen")? } else if da() { return Ok(()) }
    let _ = Command::new("locale-gen").stdin(Stdio::null()).status(); if da() { Ok(()) } else { Err(format!("{l} liess sich nicht erzeugen").into()) }
}

fn setzen(n: &zeit::Neu) -> Result<(), Fehler> { tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(zeit::setzen(n)) }
/// Ort und Masse aus dem Aufruf. Ob es die Region hier gibt, prüft `zeit::setzen`
fn angabe(was: &str, wert: &str) -> Option<zeit::Neu> {
    match (was, wert) { ("--region", l) if l.len() < 24 && l.ends_with(".UTF-8") && l.chars().all(|c| c.is_ascii_alphanumeric() || "_.-@".contains(c)) => Some(zeit::Neu::Region(l.into())), ("--masse", "metrisch") => Some(zeit::Neu::Metrisch(true)), ("--masse", "zoll") => Some(zeit::Neu::Metrisch(false)), _ => None }
}

fn dienst(s: &Sprache) -> i32 {
    let l = s.locale; melden(l, Schritt::Laden, 0); let fehlt = fehlende(pakete(s), &installiert());
    if !fehlt.is_empty() {
        eprintln!("installiere {}", fehlt.join(" ")); let listen = apt(&["update", "-o", "APT::Update::Error-Mode=any"], &mut |_, _| {});
        let mut a = vec!["install", "-y", "--no-install-recommends"]; a.extend(fehlt.iter().map(String::as_str));
        if !apt(&a, &mut |s, p| melden(l, s, p)) { return if ohne_netz(listen) { OHNE_NETZ } else { NICHT_INSTALLIERT } }
    }
    melden(l, Schritt::Einspielen, 100); if let Err(e) = sprachumgebung(l) { eprintln!("{e}"); return NICHT_INSTALLIERT }
    if let Err(e) = setzen(&zeit::Neu::Sprache(format!("{l}.UTF-8"))) { eprintln!("Sprache: {e}"); return NICHT_GESETZT }
    // Rechtschreibung, Firefox und Thunderbird, Startbild und Bootmenü (Paket suissetux-boot); dauert mit zwei Kerneln etwa eine Minute
    melden(l, Schritt::Anpassen, 0); match Command::new(ANWENDEN).arg("--alles").stdin(Stdio::null()).status() { Ok(s) if s.success() => 0, a => { eprintln!("{ANWENDEN}: {a:?}"); START_ALT } }
}

/// Aufruf als root: `sprache-umstellen fr_CH` startet den Dienst und wartet auf sein Ergebnis
pub fn haupt(a: &[String]) -> ExitCode {
    if let [was, w] = a && let Some(n) = angabe(was, w) {
        if !rustix::process::geteuid().is_root() { eprintln!("sprache-umstellen: nur als root"); return ExitCode::from(2) }
        return match setzen(&n) { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("sprache-umstellen: {e}"); ExitCode::from(NICHT_GESETZT as u8) } }
    }
    let (im_dienst, l) = match a { [d, l] if d == "--dienst" => (true, l), [l] => (false, l), _ => { eprintln!("sprache-umstellen: genau eine Sprache angeben, zum Beispiel de_CH"); return ExitCode::from(2) } };
    let Some(s) = protokoll::sprache(l) else { eprintln!("sprache-umstellen: unbekannte Sprache"); return ExitCode::from(2) };
    if !rustix::process::geteuid().is_root() { eprintln!("sprache-umstellen: nur als root"); return ExitCode::from(2) }
    if im_dienst { return ExitCode::from(dienst(s) as u8) }
    let e = Command::new("systemd-run").args(["--quiet", "--collect", "--wait", "--service-type=exec", &format!("--unit={EINHEIT}"), "--description=SuisseTux: Sprache wechseln", &format!("--property=RuntimeDirectory={EINHEIT}"), "--",
        "systemd-inhibit", "--what=shutdown:sleep", "--mode=block", "--who=SuisseTux", "--why=Die Sprache wird umgestellt", PROGRAMM, "--dienst", s.locale]).exec();
    eprintln!("sprache-umstellen: {e}"); ExitCode::from(NICHT_INSTALLIERT as u8)
}

/// Aufruf aus der Oberfläche; polkit fragt nach dem Passwort
pub async fn wechseln(l: &str) -> Result<(), Fehler> {
    use dienste::Hinweis;
    let a = tokio::process::Command::new("pkexec").args([PROGRAMM, l]).stdin(Stdio::null()).output().await?;
    match a.status.code() {
        Some(0) => Ok(()), Some(126 | 127) => Err("abgebrochen".into()), Some(OHNE_NETZ) => Err(Hinweis("Keine Verbindung zum Internet. Die Sprache bleibt, wie sie war").into()), Some(START_ALT) => Err(Hinweis("Die Sprache ist umgestellt, nur das Startbild nicht").into()),
        _ => { eprintln!("{}", String::from_utf8_lossy(&a.stderr).trim()); Err(Hinweis("Die Sprache liess sich nicht installieren. Es bleibt alles, wie es war").into()) }
    }
}
pub async fn ort(was: &str, wert: &str) -> Result<(), Fehler> {
    let a = tokio::process::Command::new("pkexec").args([PROGRAMM, was, wert]).stdin(Stdio::null()).output().await?;
    match a.status.code() { Some(0) => Ok(()), Some(126 | 127) => Err("abgebrochen".into()), _ => Err(String::from_utf8_lossy(&a.stderr).trim().to_string().into()) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn region_und_masse() { assert_eq!(angabe("--region", "fr_CH.UTF-8"), Some(zeit::Neu::Region("fr_CH.UTF-8".into()))); assert_eq!(angabe("--masse", "zoll"), Some(zeit::Neu::Metrisch(false))); for (a, b) in [("--region", "fr_CH"), ("--region", "x y.UTF-8"), ("--region", "../a\n.UTF-8"), ("--masse", "ja"), ("--dienst", "de_CH")] { assert_eq!(angabe(a, b), None, "{a} {b}") } }
    #[test] fn nur_feste_kennungen() { for a in [vec!["firefox"], vec!["fr_CH", "vim"], vec!["fr_CH.UTF-8"], vec!["--dienst", "../x"], vec!["-o"], vec![]] { let a: Vec<String> = a.into_iter().map(String::from).collect(); assert_eq!(format!("{:?}", haupt(&a)), format!("{:?}", ExitCode::from(2)), "{a:?}") } }
    #[test] fn nur_was_fehlt() {
        let s = protokoll::sprache("fr_CH").unwrap(); let da: BTreeSet<String> = ["firefox", "tesseract-ocr", "tesseract-ocr-eng", "hunspell-en-us"].map(String::from).into(); let f = fehlende(pakete(s), &da);
        assert_eq!(f, ["firefox-l10n-fr", "hunspell-fr-comprehensive", "hyphen-fr", "manpages-fr", "mythes-fr", "tesseract-ocr-fra", "wfrench"]);
    }
    #[test] fn netz_oder_quelle() { assert!(netz_fehlt("none\n", true) && netz_fehlt("portal", false) && netz_fehlt("", false) && netz_fehlt("unknown", false)); assert!(!netz_fehlt("full\n", false) && !netz_fehlt("unknown", true), "nur eine Quelle gestört"); }
    #[test] fn meldungen_von_apt() { assert_eq!(fortschritt("(Reading database ... pmstatus:fprintd:20.5:Installing"), Some((Schritt::Einspielen, 20))); assert_eq!(fortschritt("Get:1 https://deb.debian.org trixie InRelease"), None); assert_eq!(fortschritt("dlstatus:3:41.27:Hole Datei"), Some((Schritt::Laden, 41))); assert_eq!(fortschritt("pmstatus:firefox-l10n-fr:63.5:Unpacking: x"), Some((Schritt::Einspielen, 63))); assert_eq!(fortschritt("pmerror:x:1:y"), None); assert_eq!(fortschritt("Get:1 http"), None) }
    #[test] fn sprachumgebung_einschalten() {
        assert_eq!(gebiet_ein("# x\n# fr_CH ISO-8859-1\n# fr_CH.UTF-8 UTF-8\nde_CH.UTF-8 UTF-8\n", "fr_CH").unwrap(), "# x\n# fr_CH ISO-8859-1\nfr_CH.UTF-8 UTF-8\nde_CH.UTF-8 UTF-8\n"); assert_eq!(gebiet_ein("de_CH.UTF-8 UTF-8\n", "de_CH"), None); assert_eq!(gebiet_ein("a\n", "it_IT").unwrap(), "a\nit_IT.UTF-8 UTF-8\n");
    }
    #[test] fn stand_hin_und_zurueck() { for s in [Schritt::Laden, Schritt::Einspielen, Schritt::Anpassen] { let l = Sprachlauf { ziel: "it_CH".into(), schritt: s, prozent: 7 }; assert_eq!(Sprachlauf::aus(&l.zeile()), Some(l)) } assert_eq!(Sprachlauf::aus("x"), None) }
}
