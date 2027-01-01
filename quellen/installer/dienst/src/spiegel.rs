// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Paketserver wählen. Gemessen wird vor dem ersten Schreibzugriff; mit dem Ergebnis wird installiert, und es bleibt im fertigen System.
//! Zwei Reihenfolgen: Die Paketlisten kommen vom aktuellsten Server, die Pakete vom schnellsten. So kommen immer die neusten Treiber ins System, ohne dass ein überlasteter Hauptserver bremst. Hat der schnelle Server ein Paket noch nicht, holt apt es von selbst beim nächsten (apt-transport-mirror(1), „type“).
//! Aktuell ist, wer bei Kernel, Treibern und Mesa (main und non-free-firmware der Backports) dieselben Listen hat wie der neuste. Verglichen werden die Prüfsummen: Ein paar Stunden Abstand zählen nicht, wenn sich dort nichts geändert hat.
//! Alle Server sind offizielle Debian-Spiegel, und apt prüft jede Datei an der Signatur von Debian: Ein falscher Server könnte höchstens langsam oder veraltet sein.
use std::{cmp::Reverse, process::{Command, Stdio}};

/// Reihenfolge ohne Messung; der letzte ist der Hauptserver von Debian
pub const FEST: [&str; 3] = ["https://mirror.init7.net/debian", "https://debian.ethz.ch/debian", "https://deb.debian.org/debian"];
const PROBE: &str = "dists/trixie/main/binary-amd64/Packages.xz";
/// So viel wird höchstens geladen, höchstens drei Sekunden lang
const MENGE: &str = "0-12582911";

#[derive(Clone, Debug, PartialEq)]
pub struct Messung { pub server: String, /** Byte je Sekunde */ pub tempo: u64, /** Stand der Paketliste, Sekunden seit 1970 */ pub stand: i64, /** Prüfsummen der Listen mit Kernel, Treibern und Mesa */ pub listen: Vec<String> }

/// Die festen Server und der Landesserver von Debian zur gewählten Sprache („de_CH“ → ch)
fn bewerber(locale: &str) -> Vec<String> {
    let mut v: Vec<String> = FEST.iter().map(|s| s.to_string()).collect();
    if let Some((_, l)) = locale.split_once('_') && l.len() == 2 && l.bytes().all(|b| b.is_ascii_alphabetic()) { v.insert(0, format!("http://ftp.{}.debian.org/debian", l.to_ascii_lowercase())) } v
}
/// Unter diesem Tempo dauert die Installation Stunden; dann darf ein deutlich schnellerer Server mit etwas älterem Stand vorgehen
const LAHM: u64 = 1_000_000;
/// Reihenfolge für Listen und für Pakete
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Auswahl { pub listen: Vec<String>, pub pakete: Vec<String>, /** Bestes gemessenes Tempo, Byte je Sekunde */ pub tempo: u64, /** Listen nur noch vom schnellsten Server */ pub knapp: bool }
const SICHERHEIT: [&str; 2] = ["https://security.debian.org/debian-security", "https://deb.debian.org/debian-security"];
/// Serverliste für apt: Nummer = Reihenfolge, Typ = Listen oder Pakete
fn datei(listen: &[&str], pakete: &[&str]) -> String { [(listen, "type:index"), (pakete, "type:deb type:deb-src")].into_iter().flat_map(|(v, art)| v.iter().enumerate().map(move |(i, s)| format!("{s}\tpriority:{}\t{art}\n", i + 1))).collect() }
impl Auswahl {
    pub fn haupt(&self) -> String { datei(&self.listen.iter().map(String::as_str).collect::<Vec<_>>(), &self.pakete.iter().map(String::as_str).collect::<Vec<_>>()) }
    /// Sicherheitsupdates kommen immer direkt von Debian; die gewöhnlichen Spiegel führen sie nicht
    pub fn sicherheit(&self) -> String { datei(&SICHERHEIT, &SICHERHEIT) }
    /// So lange dürfen die Paketlisten beim ersten Anlauf dauern: das Dreifache dessen, was sie (höchstens 80 MB) mit dem gemessenen Tempo brauchen
    pub fn frist(&self) -> u64 { 60 + 240_000_000 / self.tempo.max(100_000) }
    /// Ein Server liefert die Listen zu langsam: Sie kommen dann alle vom schnellsten
    pub fn ausweichen(&mut self) { self.listen.clone_from(&self.pakete); self.knapp = true }
}
/// Die Schnellsten zuerst, fast gleich schnelle in fester Reihenfolge; wer mehr als einen Tag hinterherhinkt, ans Ende
fn nach_tempo(v: &[Messung]) -> Vec<String> {
    let mut v: Vec<&Messung> = v.iter().filter(|m| m.tempo > 0 && m.stand > 0).collect(); let Some(neu) = v.iter().max_by_key(|m| m.stand).copied() else { return vec![] };
    let alt = |m: &Messung| neu.stand - m.stand > 86_400 && !aktuell(m, neu); let schnell = v.iter().filter(|m| !alt(m)).map(|m| m.tempo).max().unwrap_or(0);
    v.sort_by_key(|m| (alt(m), Reverse(if m.tempo as f64 >= schnell as f64 * 0.85 { schnell } else { m.tempo }))); v.into_iter().map(|m| m.server.clone()).collect()
}
/// Server mit den neusten Treibern zuerst, unter ihnen der schnellste. Fast gleich schnelle (bis 15 % Abstand) behalten ihre Reihenfolge, damit der Zufall nicht entscheidet. Danach die etwas älteren, zuletzt wer mehr als einen Tag hinterherhinkt; wer gar nicht antwortet, fällt weg.
fn ordnen(v: &[Messung]) -> Vec<String> {
    let mut v: Vec<&Messung> = v.iter().filter(|m| m.tempo > 0 && m.stand > 0).collect(); let Some(neu) = v.iter().max_by_key(|m| m.stand).copied() else { return vec![] }; let best = v.iter().map(|m| m.tempo).max().unwrap_or(0);
    let rang = |m: &Messung| match () { _ if neu.stand - m.stand > 86_400 && !aktuell(m, neu) => 3, _ if !aktuell(m, neu) => 1, _ if m.tempo < LAHM && best >= m.tempo.saturating_mul(5) => 2, _ => 0 };
    let schnell = v.iter().filter(|m| rang(m) == 0).map(|m| m.tempo).max().unwrap_or(best);
    v.sort_by_key(|m| (rang(m), Reverse(if m.tempo as f64 >= schnell as f64 * 0.85 { schnell } else { m.tempo }))); v.into_iter().map(|m| m.server.clone()).collect()
}
fn aktuell(m: &Messung, neu: &Messung) -> bool { m.stand == neu.stand || !m.listen.is_empty() && m.listen == neu.listen }
/// Prüfsummen (SHA256) von main und non-free-firmware aus der Datei InRelease
fn listen(inrelease: &str) -> Vec<String> {
    let mut v: Vec<String> = inrelease.lines().skip_while(|z| z.trim_end() != "SHA256:").skip(1).take_while(|z| z.starts_with(' ')).filter_map(|z| { let w: Vec<&str> = z.split_whitespace().collect(); (w.len() == 3 && matches!(w[2], "main/binary-amd64/Packages.xz" | "non-free-firmware/binary-amd64/Packages.xz")).then(|| w[0].to_owned()) }).collect();
    v.sort(); if v.len() == 2 { v } else { vec![] }
}
fn curl(a: &[&str]) -> Option<String> { let o = Command::new("curl").args(["-sS", "-L", "--connect-timeout", "3"]).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; Some(String::from_utf8_lossy(&o.stdout).into_owned()) }
fn stand(inrelease: &str) -> Option<i64> { let d = inrelease.lines().find_map(|z| z.strip_prefix("Date:"))?.trim(); let o = Command::new("date").args(["-u", "-d", d, "+%s"]).stderr(Stdio::null()).output().ok()?; String::from_utf8(o.stdout).ok()?.trim().parse().ok() }
/// „206 73361621 12582912“: Antwort, Tempo, Menge
fn tempo(w: &str) -> u64 { let v: Vec<&str> = w.split_whitespace().collect(); if v.len() == 3 && matches!(v[0], "200" | "206") && v[2].parse::<u64>().is_ok_and(|m| m >= 65_536) { v[1].split('.').next().and_then(|t| t.parse().ok()).unwrap_or(0) } else { 0 } }
fn messen(server: String) -> Messung {
    let kopf = curl(&["--fail", "--max-time", "6", &format!("{server}/dists/trixie-backports/InRelease")]).unwrap_or_default(); let (stand, listen) = (stand(&kopf).unwrap_or(0), listen(&kopf));
    let tempo = if stand == 0 { 0 } else { curl(&["-r", MENGE, "--max-time", "3", "-o", "/dev/null", "-w", "%{http_code} %{speed_download} %{size_download}", &format!("{server}/{PROBE}")]).map_or(0, |w| tempo(&w)) }; Messung { server, tempo, stand, listen }
}
/// Misst nacheinander, sonst nähmen sich die Server gegenseitig die Leitung weg. Dauert wenige Sekunden. Beide Reihenfolgen sind nie leer und enthalten am Schluss immer die festen Server als Ausweichmöglichkeit.
pub fn suchen(locale: &str, mut melden: impl FnMut(&str)) -> Auswahl {
    let v: Vec<Messung> = bewerber(locale).into_iter().map(messen).collect(); let neu = v.iter().filter(|m| m.tempo > 0).max_by_key(|m| m.stand);
    for m in &v { melden(&format!("Paketserver {}: {}", m.server, match neu { Some(neu) if m.tempo > 0 => format!("{:.1} MB/s, {}", m.tempo as f64 / 1e6, if aktuell(m, neu) { "neuste Treiber".into() } else { format!("{} h älter", (neu.stand - m.stand).div_euclid(3600).max(1)) }), _ => "keine Antwort".into() })) }
    let voll = |mut r: Vec<String>| { for s in FEST { if !r.iter().any(|x| x == s) { r.push(s.into()) } } r };
    Auswahl { listen: voll(ordnen(&v)), pakete: voll(nach_tempo(&v)), tempo: v.iter().map(|m| m.tempo).max().unwrap_or(0), knapp: false }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn m(server: &str, tempo: u64, stand: i64) -> Messung { Messung { server: server.into(), tempo: tempo * 1_000_000, stand, listen: vec![] } }
    #[test] fn schnellster_zuerst() { assert_eq!(ordnen(&[m("a", 10, 9), m("b", 80, 9), m("c", 40, 9)]), ["b", "c", "a"]) }
    #[test] fn fast_gleich_behaelt_reihenfolge() { assert_eq!(ordnen(&[m("a", 90, 9), m("b", 100, 9), m("c", 50, 9)]), ["a", "b", "c"]) }
    #[test] fn veraltet_ans_ende_stumm_weg() { let t = 1_000_000; assert_eq!(ordnen(&[m("alt", 100, t - 200_000), m("neu", 5, t), m("stumm", 0, t), m("leer", 9, 0)]), ["neu", "alt"]); assert!(ordnen(&[]).is_empty()) }
    #[test] fn neuste_treiber_vor_tempo() {
        let l = |m: Messung, l: &str| Messung { listen: vec![l.into()], ..m }; let t = 1_000_000;
        // Der schnelle Server hat noch die alten Listen: Der neuste gewinnt. Gleiche Listen bei anderem Stand gelten als gleich neu
        assert_eq!(ordnen(&[l(m("schnell", 100, t - 7200), "alt"), l(m("haupt", 20, t), "neu"), l(m("spiegel", 60, t - 3600), "neu")]), ["spiegel", "haupt", "schnell"]);
        // Kriecht der neuste (halbes MB/s), geht ein viel schnellerer mit etwas älterem Stand vor, nie aber einer von vorgestern
        let kriecht = Messung { tempo: 500_000, ..l(m("haupt", 1, t), "neu") }; assert_eq!(ordnen(&[l(m("schnell", 100, t - 7200), "alt"), kriecht.clone()]), ["schnell", "haupt"]); assert_eq!(ordnen(&[l(m("schnell", 100, t - 200_000), "alt"), kriecht]), ["haupt", "schnell"]);
    }
    #[test] fn pakete_vom_schnellsten() {
        let l = |m: Messung, l: &str| Messung { listen: vec![l.into()], ..m }; let t = 1_000_000;
        let v = [l(m("land", 57, t - 7200), "alt"), l(m("init7", 88, t - 7200), "alt"), l(m("haupt", 27, t), "neu"), l(m("vorgestern", 200, t - 200_000), "uralt"), m("stumm", 0, t)];
        assert_eq!(nach_tempo(&v), ["init7", "land", "haupt", "vorgestern"]); assert_eq!(ordnen(&v)[0], "haupt"); assert!(nach_tempo(&[]).is_empty());
        assert_eq!(nach_tempo(&[m("a", 90, 9), m("b", 100, 9)]), ["a", "b"]);
    }
    #[test] fn serverliste() {
        let mut a = Auswahl { listen: vec!["h".into(), "s".into()], pakete: vec!["s".into(), "h".into()], tempo: 80_000_000, knapp: false };
        assert_eq!(a.haupt(), "h\tpriority:1\ttype:index\ns\tpriority:2\ttype:index\ns\tpriority:1\ttype:deb type:deb-src\nh\tpriority:2\ttype:deb type:deb-src\n");
        assert_eq!([a.frist(), Auswahl { tempo: 1_000_000, ..a.clone() }.frist(), Auswahl::default().frist()], [63, 300, 2460]);
        let erste = |t: String| t.lines().filter(|z| z.contains("priority:1\t")).map(|z| z.split('\t').next().unwrap_or("").to_string()).collect::<Vec<_>>();
assert_eq!(erste(a.sicherheit()), [SICHERHEIT[0], SICHERHEIT[0]]); assert_eq!(a.sicherheit().lines().count(), 4);
        a.ausweichen(); assert_eq!(erste(a.haupt()), ["s", "s"]);
    }
    #[test] fn pruefsummen() {
        let t = "Date: x\nMD5Sum:\n a 1 main/binary-amd64/Packages.xz\n b 1 non-free-firmware/binary-amd64/Packages.xz\nSHA256:\n c 1 main/binary-amd64/Packages.xz\n d 1 contrib/binary-amd64/Packages.xz\n e 1 non-free-firmware/binary-amd64/Packages.xz\nAcquire-By-Hash: yes\n";
        assert_eq!(listen(t), ["c", "e"]); assert!(listen("").is_empty() && listen("SHA256:\n c 1 main/binary-amd64/Packages.xz\n").is_empty());
    }
    #[test] fn landesserver() { assert_eq!(bewerber("de_CH")[0], "http://ftp.ch.debian.org/debian"); assert_eq!(bewerber("de_CH").len(), 4); for l in ["de", "de_C/", "x_CHE"] { assert_eq!(bewerber(l).len(), 3) } }
    #[test] #[ignore = "braucht Internet"] fn echt() { let r = suchen("de_CH", |z| println!("{z}")); println!("{r:#?}\n{}\n{}", r.haupt(), r.sicherheit()); assert_eq!((r.listen.len(), r.pakete.len()), (4, 4)) }
    #[test] fn ausgabe_von_curl() { assert_eq!([tempo("206 73361621 12582912"), tempo("200 500.7 70000"), tempo("404 900 90000"), tempo("206 900 10"), tempo("")], [73361621, 500, 0, 0, 0]); assert_eq!(stand("Origin: Debian\nDate: Sun, 27 Dec 2026  7:43:48 UTC\n"), Some(1_798_357_428)); assert_eq!(stand("nichts"), None) }
}
