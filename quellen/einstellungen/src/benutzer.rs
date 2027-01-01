// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Benutzer: die zwei kleinen Programme mit Rechten und alles, was sie und die Oberfläche teilen.
//!
//! `benutzer` (mit Passwort eines Verwalters) legt an, ändert und entfernt Konten samt ihrem Platz auf dem verschlüsselten Laufwerk. `benutzer-eigen`
//! (ohne Passwort, nur für das eigene Konto) legt das eigene Bild für den Anmeldebildschirm ab und sagt, wer einen eigenen Laufwerksplatz hat.
//! Aufträge kommen als eine Zeile JSON über die Eingabe, nie über die Befehlszeile: Dort könnte jeder am PC die Passwörter mitlesen.
//! Bilder kommen als rohe Bildpunkte fester Länge. So liest kein Programm mit Rechten fremde Dateien oder fremde Bildformate.
use protokoll::{Geheim, pruefe_anzeigename, pruefe_benutzer, pruefe_laufwerkpasswort, pruefe_passwort};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::{BufRead, Read, Seek, Write}, os::{fd::AsRawFd, unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt}}, path::{Path, PathBuf}, process::{Command, ExitCode, Stdio}, time::Duration};

pub const PROGRAMM: &str = "/usr/lib/suissetux/benutzer"; pub const EIGEN: &str = "/usr/lib/suissetux/benutzer-eigen";
/// Hier sucht SDDM Bilder, die nicht im persönlichen Ordner liegen (den darf es nicht lesen)
pub const BILDER: &str = "/var/lib/AccountsService/icons";
/// Kantenlänge der Bilder und Länge der rohen Bildpunkte (RGB)
pub const KANTE: u32 = 512; pub const PUNKTE: usize = (KANTE * KANTE * 3) as usize;
/// Automatische Anmeldung ohne Finger; dieselbe Datei wie im Installer
const ANMELDUNG: &str = "/etc/sddm.conf.d/10-anmeldung.conf"; const FINGER: &str = "/usr/bin/suissetux-fingerabdruck";
/// Mitgliedschaften wie im Installer: die ersten nur für Verwalter, die übrigen für alle
const VERWALTER: [&str; 3] = ["sudo", "adm", "lpadmin"]; const ALLE: [&str; 5] = ["cdrom", "dip", "plugdev", "scanner", "gamemode"];
/// Art des LUKS2-Tokens, das einen Passwortplatz seinem Benutzer zuordnet
const TOKEN: &str = "suissetux-benutzer";

// ------------------------------------------------------------------ Konten lesen (ohne Rechte)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Konto { pub konto: String, pub name: String, pub uid: u32, pub ordner: PathBuf, pub verwalter: bool }
/// Gewöhnliche Konten, geordnet nach Alter
pub fn konten_aus(passwd: &str, group: &str) -> Vec<Konto> {
    let sudo: Vec<&str> = group.lines().find_map(|z| z.strip_prefix("sudo:")).and_then(|z| z.rsplit(':').next()).unwrap_or("").split(',').collect();
    let mut v: Vec<Konto> = passwd.lines().filter_map(|z| {
        let f: Vec<&str> = z.split(':').collect(); if f.len() < 7 || f[6].ends_with("/nologin") || f[6].ends_with("/false") { return None } let uid = f[2].parse().ok().filter(|u| (1000..60000).contains(u))?;
        let name = f[4].split(',').next().unwrap_or("").trim(); Some(Konto { konto: f[0].into(), name: if name.is_empty() { f[0].into() } else { name.into() }, uid, ordner: f[5].into(), verwalter: sudo.contains(&f[0]) })
    }).collect();
    v.sort_by_key(|k| k.uid); v
}
pub fn konten() -> Vec<Konto> { let l = |p| fs::read_to_string(p).unwrap_or_default(); konten_aus(&l("/etc/passwd"), &l("/etc/group")) }
fn autologin_aus(t: &str) -> Option<String> { let (mut hier, mut wer) = (false, ""); for z in t.lines().map(str::trim) { if z.starts_with('[') { hier = z == "[Autologin]"; } if hier && let Some(n) = z.strip_prefix("User=") { wer = n; } } (!wer.is_empty()).then(|| wer.to_owned()) }
/// Wer beim Start ohne Passwort angemeldet wird
pub fn autologin() -> Option<String> { autologin_aus(&fs::read_to_string(ANMELDUNG).unwrap_or_default()) }
/// Benutzername aus dem Namen, gleich wie im Installer; ist er vergeben, mit Zahl
pub fn vorschlag(name: &str, vergeben: &[&str]) -> String {
    let mut a = String::new();
    for c in name.split_whitespace().next().unwrap_or("").to_lowercase().chars() {
        match c { 'ä' => a.push_str("ae"), 'ö' => a.push_str("oe"), 'ü' => a.push_str("ue"), 'é' | 'è' | 'ê' | 'ë' => a.push('e'), 'à' | 'â' | 'á' => a.push('a'), 'ç' => a.push('c'), 'î' | 'ï' | 'í' => a.push('i'), 'ô' | 'ó' => a.push('o'), 'û' | 'ù' | 'ú' => a.push('u'), 'ñ' => a.push('n'), 'ß' => a.push_str("ss"), c if c.is_ascii_lowercase() || c.is_ascii_digit() => a.push(c), _ => {} }
    }
    let a: String = a.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take(28).collect(); if a.is_empty() { return a }
    std::iter::once(a.clone()).chain((2..100).map(|n| format!("{a}{n}"))).find(|n| !vergeben.contains(&n.as_str()) && pruefe_benutzer(n).is_ok()).unwrap_or(a)
}

// ------------------------------------------------------------------ Auftrag
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Laufwerk { /// öffnet das Laufwerk heute
    pub heute: Geheim, pub neu: Geheim }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Auftrag {
    /// Mit `bild` folgen nach der Zeile die Bildpunkte
    Neu { konto: String, name: String, passwort: Geheim, verwalter: bool, bild: bool, laufwerk: Option<Laufwerk> },
    Name { konto: String, name: String }, Verwalter { konto: String, an: bool }, Passwort { konto: String, passwort: Geheim },
    /// Eigenes Laufwerkspasswort nachträglich
    Laufwerk { konto: String, laufwerk: Laufwerk },
    /// Ohne `loeschen` kommen seine Dateien in den persönlichen Ordner dessen, der es entfernt
    Weg { konto: String, loeschen: bool }, Auto { konto: Option<String> },
}
/// Warum es nicht ging. Die Zahl ist der Ausgang des Programms
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Nein { Eingabe = 2, Vergeben = 3, LetzterVerwalter = 4, Eigenes = 5, Angemeldet = 6, LaufwerkFalsch = 7, LaufwerkVoll = 8, System = 9, Finger = 10, LaufwerkGleich = 11, OrdnerDa = 12, LaufwerkBleibt = 13, AltesBleibt = 14 }
impl Nein {
    const JEDES: [Nein; 13] = [Nein::Eingabe, Nein::Vergeben, Nein::LetzterVerwalter, Nein::Eigenes, Nein::Angemeldet, Nein::LaufwerkFalsch, Nein::LaufwerkVoll, Nein::System, Nein::Finger, Nein::LaufwerkGleich, Nein::OrdnerDa, Nein::LaufwerkBleibt, Nein::AltesBleibt];
    pub fn aus(code: i32) -> Option<Nein> { Self::JEDES.into_iter().find(|n| *n as i32 == code) }
    pub fn text(self) -> &'static str { match self {
        Nein::Eingabe => "Diese Angaben gehen so nicht", Nein::Vergeben => "Diesen Benutzernamen gibt es schon", Nein::LetzterVerwalter => "Es braucht mindestens einen Verwalter", Nein::Eigenes => "Das eigene Konto lässt sich hier nicht entfernen", Nein::Angemeldet => "Dieser Benutzer ist noch angemeldet. Bitte zuerst abmelden",
        Nein::LaufwerkFalsch => "Das heutige Laufwerkspasswort stimmt nicht", Nein::LaufwerkVoll => "Auf dem Laufwerk ist kein Platz für ein weiteres Passwort", Nein::System => "Das hat nicht geklappt. Bitte noch einmal versuchen", Nein::Finger => "Solange ein Fingerabdruck eingerichtet ist, meldet der Finger an",
        Nein::LaufwerkGleich => "Dieses Passwort öffnet das Laufwerk schon. Bitte ein anderes wählen", Nein::OrdnerDa => "Es gibt noch einen alten Ordner mit diesem Benutzernamen", Nein::LaufwerkBleibt => "Entfernt. Das Laufwerkspasswort liess sich aber nicht löschen", Nein::AltesBleibt => "Das neue Laufwerkspasswort gilt. Das alte liess sich aber nicht löschen und gilt vielleicht weiter",
    } }
}
type Erg<T = ()> = Result<T, Nein>;
impl Auftrag {
    fn konto(&self) -> Option<&str> { match self { Auftrag::Neu { konto, .. } | Auftrag::Name { konto, .. } | Auftrag::Verwalter { konto, .. } | Auftrag::Passwort { konto, .. } | Auftrag::Laufwerk { konto, .. } | Auftrag::Weg { konto, .. } => Some(konto), Auftrag::Auto { konto } => konto.as_deref() } }
    /// Art und Konto stehen auch im Aufruf: Nur so kann die Passwortabfrage zeigen, was geschieht. Geheimnisse nie
    pub fn worte(&self) -> Vec<String> {
        let w = match self { Auftrag::Neu { verwalter: true, .. } => "neu-verwalter", Auftrag::Neu { .. } => "neu", Auftrag::Name { .. } => "name", Auftrag::Verwalter { an: true, .. } => "verwalter-an", Auftrag::Verwalter { .. } => "verwalter-aus", Auftrag::Passwort { .. } => "passwort", Auftrag::Laufwerk { .. } => "laufwerk",
            Auftrag::Weg { loeschen: true, .. } => "weg-alles", Auftrag::Weg { .. } => "weg", Auftrag::Auto { konto: Some(_) } => "auto-an", Auftrag::Auto { .. } => "auto-aus" };
        std::iter::once(w).chain(self.konto()).map(str::to_string).collect()
    }
    /// Nur Zeichen und Längen; ob es das Konto gibt, prüft `erlaubt`
    pub fn gut(&self) -> bool {
        let laufwerk = |l: &Laufwerk| pruefe_laufwerkpasswort(l.neu.lesen()).is_ok() && !l.heute.leer() && l.heute.lesen().len() <= 512 && !l.heute.lesen().chars().any(char::is_control);
        self.konto().is_none_or(|k| pruefe_benutzer(k).is_ok() || !matches!(self, Auftrag::Neu { .. }) && !k.is_empty() && k.len() <= 32 && !k.starts_with('-') && k.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))) && match self {
            Auftrag::Neu { name, passwort, laufwerk: l, .. } => pruefe_anzeigename(name).is_ok() && pruefe_passwort(passwort.lesen()).is_ok() && l.as_ref().is_none_or(laufwerk),
            Auftrag::Name { name, .. } => pruefe_anzeigename(name).is_ok(), Auftrag::Passwort { passwort, .. } => pruefe_passwort(passwort.lesen()).is_ok(), Auftrag::Laufwerk { laufwerk: l, .. } => laufwerk(l), _ => true,
        }
    }
    /// Niemand darf sich aussperren: weder das eigene Konto noch den letzten Verwalter
    fn erlaubt(&self, konten: &[Konto], ich: u32, brauchbar: &dyn Fn(&str) -> bool) -> Erg {
        let Some(k) = self.konto() else { return Ok(()) }; let da = konten.iter().find(|x| x.konto == k);
        if let Auftrag::Neu { .. } = self { return if da.is_some() { Err(Nein::Vergeben) } else { Ok(()) } }
        let Some(da) = da else { return Err(Nein::Eingabe) };
        if matches!(self, Auftrag::Weg { .. } | Auftrag::Verwalter { an: false, .. }) {
            if da.uid == ich { return Err(Nein::Eigenes) } if !konten.iter().any(|x| x.konto != k && x.verwalter && brauchbar(&x.konto)) { return Err(Nein::LetzterVerwalter) }
        }
        // Das eigene Passwort ändert man mit dem bisherigen, nicht hier
        if matches!(self, Auftrag::Passwort { .. }) && da.uid == ich { return Err(Nein::Eigenes) } Ok(())
    }
}
/// Was nach dem Auftrag zu sagen ist
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ergebnis { /// Name des Ordners mit den behaltenen Dateien
    pub ordner: String, /// Liegen die Dateien noch am alten Ort: wo
    pub ort: String, /// … und dort weder gelöscht noch übergeben
    pub offen: bool }

// ------------------------------------------------------------------ Laufwerk (LUKS2)
#[derive(Debug, Default, PartialEq, Eq)]
struct Plaetze { /// Nummern der Plätze, die ein getipptes Passwort öffnet
    passwort: BTreeSet<u32>, belegt: BTreeSet<u32>, /// Tokennummer, Benutzer, Plätze
    unsere: Vec<(u32, String, BTreeSet<u32>)>, tokens: BTreeSet<u32> }
fn plaetze_aus(json: &str) -> Option<Plaetze> {
    let j: serde_json::Value = serde_json::from_str(json).ok()?; let mut p = Plaetze::default(); let zahl = |s: &str| s.parse::<u32>().ok();
    p.belegt = j["keyslots"].as_object()?.keys().filter_map(|k| zahl(k)).collect(); p.passwort = p.belegt.clone();
    for (n, t) in j["tokens"].as_object().into_iter().flatten() {
        let (Some(n), v) = (zahl(n), t["keyslots"].as_array().into_iter().flatten().filter_map(|x| zahl(x.as_str()?)).collect::<BTreeSet<_>>()) else { continue }; p.tokens.insert(n);
        if t["type"] == TOKEN { if let Some(k) = t["konto"].as_str() { p.unsere.push((n, k.into(), v)) } } else { p.passwort.retain(|x| !v.contains(x)) }
    }
    Some(p)
}
impl Plaetze {
    fn frei(&self) -> Option<u32> { (0..32).find(|n| !self.belegt.contains(n)) }
    /// Plätze dieses Benutzers, die weg dürfen: nur solche mit unserem Token, und nie die letzten, die ein getipptes Passwort öffnet
    fn von(&self, konto: &str) -> Option<Vec<(u32, Vec<u32>)>> {
        let v: Vec<(u32, Vec<u32>)> = self.unsere.iter().filter(|x| x.1 == konto).map(|x| (x.0, x.2.iter().copied().filter(|n| self.belegt.contains(n)).collect())).collect();
        self.passwort.iter().any(|n| !v.iter().any(|x| x.1.contains(n))).then_some(v)
    }
}
fn befehl(p: &str, a: &[&str]) -> Command { let mut k = Command::new(p); k.args(a).env_clear().env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").env("LC_ALL", "C.UTF-8").current_dir("/").stdin(Stdio::null()); k }
fn ausgabe(p: &str, a: &[&str]) -> Option<String> { let o = befehl(p, a).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }
fn tut(p: &str, a: &[&str]) -> bool { befehl(p, a).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) }
/// Gibt dem Programm etwas über die Eingabe
fn mit(p: &str, a: &[&str], ein: &[u8]) -> bool {
    let Ok(mut k) = befehl(p, a).stdin(Stdio::piped()).stdout(Stdio::null()).spawn() else { return false };
    let ok = k.stdin.take().is_some_and(|mut e| e.write_all(ein).is_ok()); k.wait().is_ok_and(|s| s.success()) && ok
}
/// Verschlüsseltes Gerät unter dem laufenden System
fn geraet() -> Option<String> {
    let q = ausgabe("findmnt", &["-nvo", "SOURCE", "/"])?; let l = ausgabe("lsblk", &["-nrspo", "NAME,FSTYPE", q.trim()])?;
    l.lines().find_map(|z| z.split_once(' ').filter(|(n, t)| t.trim() == "crypto_LUKS" && n.starts_with("/dev/")).map(|(n, _)| n.to_owned())).filter(|g| tut("cryptsetup", &["isLuks", "--type", "luks2", g]))
}
fn plaetze(g: &str) -> Option<Plaetze> { plaetze_aus(&ausgabe("cryptsetup", &["luksDump", "--dump-json-metadata", g])?) }
fn oeffnet(g: &str, p: &Geheim, platz: Option<u32>) -> bool { let n = platz.map(|n| n.to_string()); let mut a = vec!["open", "--test-passphrase", "--batch-mode", "--key-file", "-"]; if let Some(n) = &n { a.extend(["--key-slot", n]) } a.push(g); mit("cryptsetup", &a, p.lesen().as_bytes()) }
/// Vor jeder Änderung: Stimmt das heutige Passwort, ist das neue wirklich neu und gibt es Platz?
fn laufwerk_pruefen(l: &Laufwerk) -> Erg<(String, u32)> {
    let g = geraet().ok_or(Nein::Eingabe)?; if !oeffnet(&g, &l.heute, None) { return Err(Nein::LaufwerkFalsch) } if oeffnet(&g, &l.neu, None) { return Err(Nein::LaufwerkGleich) }
    let n = plaetze(&g).ok_or(Nein::System)?.frei().ok_or(Nein::LaufwerkVoll)?; Ok((g, n))
}
/// Zusätzlicher Platz mit denselben Werten wie im Installer. Vorhandene Plätze werden nie angefasst.
fn laufwerk_dazu(g: &str, n: u32, konto: &str, l: &Laufwerk) -> Erg {
    let ram = fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().next()?.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    // Das neue Passwort liegt nur im Arbeitsspeicher; cryptsetup erbt den Griff darauf
    let mut neu = fs::File::from(rustix::fs::memfd_create("neu", rustix::fs::MemfdFlags::empty()).map_err(|_| Nein::System)?); neu.write_all(l.neu.lesen().as_bytes()).and_then(|()| neu.rewind()).map_err(|_| Nein::System)?;
    let (platz, datei) = (n.to_string(), format!("/dev/fd/{}", neu.as_raw_fd())); let mut a = vec!["luksAddKey", "--batch-mode", "--key-file", "-", "--new-key-slot", &platz];
    if ram >= 3500 { a.extend(["--pbkdf", "argon2id", "--pbkdf-memory", "1048576", "--pbkdf-parallel", "4", "--pbkdf-force-iterations", "4"]) } a.extend([g, &datei]);
    if !mit("cryptsetup", &a, l.heute.lesen().as_bytes()) { return Err(Nein::System) }
    let token = serde_json::json!({ "type": TOKEN, "keyslots": [platz], "konto": konto }).to_string();
    if oeffnet(g, &l.neu, Some(n)) && mit("cryptsetup", &["token", "import", "--json-file", "-", g], token.as_bytes()) { return Ok(()) }
    // Ein Platz ohne Zuordnung liesse sich später nicht mehr entfernen
    tut("cryptsetup", &["luksKillSlot", "--batch-mode", g, &platz]); Err(Nein::System)
}
fn laufwerk_weg(konto: &str) -> bool { let Some(g) = geraet() else { return true }; plaetze(&g).and_then(|p| p.von(konto)).is_some_and(|v| freigeben(&g, &v)) }
fn freigeben(g: &str, v: &[(u32, Vec<u32>)]) -> bool {
    v.iter().all(|(t, p)| p.iter().all(|n| tut("cryptsetup", &["luksKillSlot", "--batch-mode", g, &n.to_string()])) && tut("cryptsetup", &["token", "remove", "--token-id", &t.to_string(), g]))
}

// ------------------------------------------------------------------ Konten ändern (mit Rechten)
/// Hat das Konto ein gültiges Passwort? Ein gesperrter Verwalter hilft niemandem
fn brauchbar(shadow: &str, konto: &str) -> bool { shadow.lines().map(|z| z.split(':').collect::<Vec<_>>()).any(|f| f.len() > 7 && f[0] == konto && f[1].starts_with('$') && f[7].is_empty()) }
fn vorhanden<'a>(namen: impl Iterator<Item = &'a str>, group: &str) -> Vec<String> { namen.filter(|n| group.lines().any(|z| z.split(':').next() == Some(n))).map(str::to_owned).collect() }
fn gruppen(verwalter: bool) -> Vec<String> { let g = fs::read_to_string("/etc/group").unwrap_or_default(); vorhanden(VERWALTER.into_iter().filter(|_| verwalter).chain(ALLE), &g) }
fn passwort_setzen(konto: &str, p: &Geheim) -> bool { let z = zeroize::Zeroizing::new(format!("{konto}:{}\n", p.lesen())); mit("chpasswd", &[], z.as_bytes()) }
/// Ohne Angabe nimmt SDDM die zuletzt benutzte Sitzung; gab es noch keine, die bisherige von SuisseTux
fn auto_text(konto: &str, zuletzt: &str) -> String { format!("[Autologin]\nUser={konto}\n{}", if zuletzt.lines().any(|z| z.trim().strip_prefix("Session=").is_some_and(|w| !w.is_empty())) { "" } else { "Session=suissetux\n" }) }
/// Gilt noch die feste automatische Anmeldung, und für wen
fn auto_setzen(konto: Option<&str>) -> Erg {
    let finger = Path::new(FINGER).exists();
    let Some(k) = konto else { let _ = fs::remove_file(ANMELDUNG); if finger { tut(FINGER, &["feste-anmeldung", "aus"]); } return if autologin().is_none() { Ok(()) } else { Err(Nein::System) } };
    if finger { match befehl(FINGER, &["feste-anmeldung", "an"]).status().ok().and_then(|s| s.code()) { Some(0) => {} Some(10) => return Err(Nein::Finger), _ => return Err(Nein::System) } }
    let _ = fs::DirBuilder::new().mode(0o755).recursive(true).create("/etc/sddm.conf.d"); schreibe(Path::new(ANMELDUNG), auto_text(k, &fs::read_to_string("/var/lib/sddm/state.conf").unwrap_or_default()).as_bytes()).map_err(|_| Nein::System)
}
/// In einem Zug: entweder ganz oder gar nicht
fn schreibe(ziel: &Path, was: &[u8]) -> std::io::Result<()> {
    let mut neu = ziel.as_os_str().to_owned(); neu.push(".neu"); let neu = PathBuf::from(neu); let _ = fs::remove_file(&neu);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32).open(&neu)?; f.write_all(was)?; f.set_permissions(fs::Permissions::from_mode(0o644))?; f.sync_all()?; fs::rename(&neu, ziel)
}
/// Bildpunkte als PNG. Neu kodiert steckt darin nichts als das Bild
pub fn png(punkte: &[u8]) -> Option<Vec<u8>> { if punkte.len() != PUNKTE { return None } let mut v = vec![]; image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut v), punkte, KANTE, KANTE, image::ExtendedColorType::Rgb8).ok()?; Some(v) }
fn bild_ablegen(konto: &str, png: &[u8]) -> bool { fs::DirBuilder::new().mode(0o755).recursive(true).create(BILDER).is_ok() && schreibe(&Path::new(BILDER).join(konto), png).is_ok() }
fn bild_weg(konto: &str) -> bool { !matches!(fs::remove_file(Path::new(BILDER).join(konto)), Err(e) if e.kind() != std::io::ErrorKind::NotFound) }
/// Was zu einem Namen gehört und nicht im persönlichen Ordner liegt. Vor dem Anlegen und beim Entfernen: Ein neues Konto erbt nie etwas vom alten
fn reste_weg(konto: &str) { bild_weg(konto); if Path::new(FINGER).exists() { tut(FINGER, &["entfernen", konto]); } let _ = fs::remove_dir_all(Path::new("/var/lib/fprint").join(konto)); let _ = fs::remove_file(Path::new("/var/lib/systemd/linger").join(konto)); }

fn neu(konto: &str, name: &str, passwort: &Geheim, verwalter: bool, bild: Option<Vec<u8>>, laufwerk: Option<&Laufwerk>) -> Erg {
    let ordner = Path::new("/home").join(konto); if fs::symlink_metadata(&ordner).is_ok() { return Err(Nein::OrdnerDa) }
    let platz = laufwerk.map(laufwerk_pruefen).transpose()?; let vorher = konten().len(); reste_weg(konto);
    let g = gruppen(verwalter).join(","); let c = format!("--comment={}", name.trim()); let mut a = vec!["--create-home", "--shell", "/bin/bash", &c]; if !g.is_empty() { a.extend(["--groups", &g]) } a.push(konto);
    if !tut("useradd", &a) { return Err(Nein::System) }
    let rest = || -> Erg {
        if !passwort_setzen(konto, passwort) { return Err(Nein::System) } let m = fs::symlink_metadata(&ordner).map_err(|_| Nein::System)?; fs::set_permissions(&ordner, fs::Permissions::from_mode(0o750)).map_err(|_| Nein::System)?;
        if let Some(p) = bild.as_deref().and_then(png) {
            bild_ablegen(konto, &p); let d = ordner.join(".face.icon");
            if fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&d).and_then(|mut f| f.write_all(&p)).is_ok() { let _ = std::os::unix::fs::symlink(".face.icon", ordner.join(".face")); for n in [".face.icon", ".face"] { let _ = std::os::unix::fs::lchown(ordner.join(n), Some(m.uid()), Some(m.gid())); } }
        }
        if let (Some((g, n)), Some(l)) = (&platz, laufwerk) { laufwerk_dazu(g, *n, konto, l)? } Ok(())
    };
    if let Err(e) = rest() { tut("userdel", &["--remove", konto]); bild_weg(konto); return Err(e) }
    // Ab dem zweiten Konto wählt man beim Start, wer sich anmeldet
    if vorher == 1 && autologin().is_some() { let _ = auto_setzen(None); } Ok(())
}
/// Übergibt behaltene Dateien. Nur was dem alten Konto gehörte, wechselt; Verweisen wird nie gefolgt
fn uebergeben(p: &Path, alt: u32, uid: u32, gid: u32) {
    let Ok(m) = fs::symlink_metadata(p) else { return };
    if m.is_dir() { for e in fs::read_dir(p).into_iter().flatten().flatten() { uebergeben(&e.path(), alt, uid, gid) } } if m.uid() == alt { let _ = std::os::unix::fs::lchown(p, Some(uid), Some(gid)); }
}
/// Die Nummer des alten Kontos bekommt vielleicht das nächste neue. Darum bleibt der Ordner nicht mit ihr liegen, sondern geht an den, der das Konto entfernt.
fn behalten(k: &Konto, ich: &Konto, gid: u32) -> Option<Ergebnis> {
    let von = &k.ordner; let m = fs::symlink_metadata(von).ok().filter(|m| m.is_dir() && m.uid() == k.uid); m?;
    std::os::unix::fs::lchown(von, Some(0), Some(0)).ok()?; fs::set_permissions(von, fs::Permissions::from_mode(0o700)).ok()?;
    for e in fs::read_dir(von).ok()?.flatten() { uebergeben(&e.path(), k.uid, ich.uid, gid) }
    let ziel = fs::File::from(rustix::fs::open(&ich.ordner, rustix::fs::OFlags::DIRECTORY | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC, rustix::fs::Mode::empty()).ok()?);
    let name = std::iter::once(k.konto.clone()).chain((2..100).map(|n| format!("{}-{n}", k.konto))).find(|n| rustix::fs::renameat_with(rustix::fs::CWD, von, &ziel, n.as_str(), rustix::fs::RenameFlags::NOREPLACE).is_ok());
    // Liegt der persönliche Ordner auf einem anderen Laufwerk, bleiben die Dateien, wo sie sind, gehören aber schon dem neuen Besitzer
    let da = name.as_ref().map_or_else(|| von.clone(), |n| ich.ordner.join(n)); let _ = std::os::unix::fs::lchown(&da, Some(ich.uid), Some(gid)); Some(match name { Some(ordner) => Ergebnis { ordner, ..Default::default() }, None => Ergebnis { ort: von.display().to_string(), ..Default::default() } })
}
/// Was aus seinen Dateien wurde, nachdem das Konto weg ist. `userdel` entfernt es auch, wenn der Ordner sich nicht löschen liess; was dann noch daliegt, gehört niemandem mehr und bleibt zu
fn dateien_danach(k: &Konto, ich: &Konto, gid: u32, loeschen: bool) -> Ergebnis {
    if !loeschen && let Some(e) = behalten(k, ich, gid) { return e } let m = fs::symlink_metadata(&k.ordner); if matches!(&m, Err(e) if e.kind() == std::io::ErrorKind::NotFound) { return Ergebnis::default() }
    if m.is_ok_and(|m| m.is_dir() && m.uid() == k.uid) && !ich.ordner.starts_with(&k.ordner) && std::os::unix::fs::lchown(&k.ordner, Some(0), Some(0)).is_ok() { let _ = fs::set_permissions(&k.ordner, fs::Permissions::from_mode(0o700)); }
    Ergebnis { ort: k.ordner.display().to_string(), offen: true, ..Default::default() }
}
fn angemeldet(konto: &str) -> bool { ausgabe("loginctl", &["show-user", konto, "-p", "State", "--value"]).is_some_and(|z| matches!(z.trim(), "active" | "online" | "opening")) }
fn weg(k: &Konto, ich: &Konto, loeschen: bool) -> Erg<Ergebnis> {
    if angemeldet(&k.konto) { return Err(Nein::Angemeldet) }
    // Reste einer beendeten Sitzung
    tut("loginctl", &["terminate-user", &k.konto]); let da = || Path::new("/run/user").join(k.uid.to_string()).exists(); for _ in 0..50 { if !da() { break } std::thread::sleep(Duration::from_millis(100)) } tut("pkill", &["-KILL", "-U", &k.uid.to_string()]);
    if autologin().as_deref() == Some(&k.konto) { auto_setzen(None)? }
    // Zuerst das Laufwerk: Scheitert später etwas, kommt dieser Benutzer wenigstens nicht mehr hinein
    let laufwerk = laufwerk_weg(&k.konto); reste_weg(&k.konto);
    let gid = fs::metadata(&ich.ordner).map(|m| m.gid()).unwrap_or(ich.uid);
    let mut w = vec![k.konto.as_str()]; if loeschen { w.insert(0, "--remove") }
    if !tut("userdel", &w) && konten().iter().any(|x| x.konto == k.konto) { return Err(Nein::System) }
    let e = dateien_danach(k, ich, gid, loeschen);
    if laufwerk { Ok(e) } else { Err(Nein::LaufwerkBleibt) }
}
fn ausfuehren(a: &Auftrag, bild: Option<Vec<u8>>, ich: u32) -> Erg<Ergebnis> {
    let v = konten(); let shadow = zeroize::Zeroizing::new(fs::read_to_string("/etc/shadow").map_err(|_| Nein::System)?); a.erlaubt(&v, ich, &|k| brauchbar(&shadow, k))?;
    let finde = |k: &str| v.iter().find(|x| x.konto == k).ok_or(Nein::Eingabe); let sonst = |ok: bool| if ok { Ok(Ergebnis::default()) } else { Err(Nein::System) };
    match a {
        Auftrag::Neu { konto, name, passwort, verwalter, laufwerk, .. } => neu(konto, name, passwort, *verwalter, bild, laufwerk.as_ref()).map(|()| Ergebnis::default()),
        Auftrag::Name { konto, name } => sonst(tut("usermod", &[&format!("--comment={}", name.trim()), konto])),
        Auftrag::Verwalter { konto, an } => sonst(vorhanden(VERWALTER.into_iter(), &fs::read_to_string("/etc/group").unwrap_or_default()).iter().all(|g| tut("gpasswd", &[if *an { "--add" } else { "--delete" }, konto, g]) || (!an && g != "sudo"))),
        Auftrag::Passwort { konto, passwort } => sonst(passwort_setzen(konto, passwort)),
        Auftrag::Laufwerk { konto, laufwerk } => { let (g, n) = laufwerk_pruefen(laufwerk)?; let alt = plaetze(&g).and_then(|p| p.von(konto)).ok_or(Nein::System)?; // Zuerst das neue: Ohne es bliebe jemand ausgesperrt, und das heutige kann das eigene alte sein
            laufwerk_dazu(&g, n, konto, laufwerk)?; if freigeben(&g, &alt) { Ok(Ergebnis::default()) } else { Err(Nein::AltesBleibt) } }
        Auftrag::Weg { konto, loeschen } => weg(finde(konto)?, v.iter().find(|x| x.uid == ich).ok_or(Nein::Eingabe)?, *loeschen),
        Auftrag::Auto { konto } => auto_setzen(konto.as_deref()).map(|()| Ergebnis::default()),
    }
}
/// Das Konto, das pkexec aufgerufen hat; nie eine Angabe von aussen
fn aufrufer() -> Option<u32> { std::env::var("PKEXEC_UID").ok()?.parse().ok().filter(|u| *u >= 1000) }
fn punkte(ein: &mut impl Read) -> Option<Vec<u8>> { let mut v = Vec::with_capacity(PUNKTE + 1); ein.take(PUNKTE as u64 + 1).read_to_end(&mut v).ok()?; (v.len() == PUNKTE).then_some(v) }
fn auftrag(ein: &mut impl BufRead) -> Option<(Auftrag, Option<Vec<u8>>)> {
    let mut z = zeroize::Zeroizing::new(Vec::with_capacity(8192)); ein.by_ref().take(8192).read_until(b'\n', &mut z).ok()?; let a: Auftrag = serde_json::from_slice(&z).ok()?; if !a.gut() { return None }
    let bild = if matches!(a, Auftrag::Neu { bild: true, .. }) { Some(punkte(ein)?) } else { None }; Some((a, bild))
}
pub fn haupt() -> ExitCode {
    let nein = |n: Nein, t: &str| { eprintln!("benutzer: {t}"); ExitCode::from(n as u8) }; if !rustix::process::geteuid().is_root() { return nein(Nein::Eingabe, "nur als root") }
    let Some(ich) = aufrufer() else { return nein(Nein::Eingabe, "nur über pkexec") }; let Some((a, bild)) = auftrag(&mut std::io::stdin().lock()) else { return nein(Nein::Eingabe, "Auftrag unzulässig") };
    // Ausgeführt wird nur, was die Passwortabfrage gezeigt hat
    if !std::env::args().skip(1).eq(a.worte()) { return nein(Nein::Eingabe, "Aufruf und Auftrag passen nicht zusammen") }
    // Nur eine Änderung aufs Mal
    let Ok(f) = fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open("/run/suissetux-benutzer.sperre") else { return nein(Nein::System, "/run nicht schreibbar") }; if f.lock().is_err() { return nein(Nein::System, "Sperre") }
    match ausfuehren(&a, bild, ich) { Ok(e) => { println!("{}", serde_json::to_string(&e).unwrap_or_default()); ExitCode::SUCCESS } Err(n) => nein(n, n.text()) }
}
/// `benutzer-eigen bild` (Bildpunkte über die Eingabe), `bild-weg`, `laufwerk` (Konten mit eigenem Laufwerkspasswort)
pub fn haupt_eigen() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect(); if !rustix::process::geteuid().is_root() || a.len() != 1 { return ExitCode::from(2) }
    let Some(k) = aufrufer().and_then(|u| konten().into_iter().find(|k| k.uid == u)) else { return ExitCode::from(2) }; let gut = |b: bool| if b { ExitCode::SUCCESS } else { ExitCode::from(Nein::System as u8) };
    match a[0].as_str() {
        "bild" => match punkte(&mut std::io::stdin().lock()).as_deref().and_then(png) { Some(p) => gut(bild_ablegen(&k.konto, &p)), None => ExitCode::from(2) }, "bild-weg" => gut(bild_weg(&k.konto)),
        "laufwerk" => { let v: Vec<String> = geraet().and_then(|g| plaetze(&g)).map(|p| p.unsere.into_iter().map(|x| x.1).collect()).unwrap_or_default(); println!("{}", serde_json::to_string(&v).unwrap_or_default()); ExitCode::SUCCESS } _ => ExitCode::from(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\nreto:x:1002:1002:Reto Frei,,,:/home/reto:/bin/bash\nanna:x:1000:1000:Anna Müller,12:/home/anna:/bin/bash\nmia:x:1001:1001::/home/mia:/bin/zsh\nsddm:x:109:112::/var/lib/sddm:/bin/false\ndienst:x:1005:1005::/srv:/usr/sbin/nologin\nnobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\nkaputt\n";
    const GROUP: &str = "root:x:0:\nadm:x:4:anna\nsudo:x:27:anna,mia\nsudoers:x:99:reto\ncdrom:x:24:\n";
    fn g(s: &str) -> Geheim { Geheim::neu(s) }
    #[test] fn konten_aus_dateien() {
        let v = konten_aus(PASSWD, GROUP); assert_eq!(v.iter().map(|k| (k.konto.as_str(), k.name.as_str(), k.verwalter)).collect::<Vec<_>>(), [("anna", "Anna Müller", true), ("mia", "mia", true), ("reto", "Reto Frei", false)]);
        for (t, w) in [("[Autologin]\nUser=anna\nSession=suissetux\n", Some("anna")), ("[Autologin]\nUser=\n", None), ("[Theme]\nUser=anna\n", None), ("", None), ("[Autologin]\nUser=anna\nUser=reto", Some("reto"))] { assert_eq!(auto_text("anna", "[Last]\nSession=x\n"), "[Autologin]\nUser=anna\n"); assert!(auto_text("anna", "[Last]\nSession=\n").ends_with("Session=suissetux\n")); assert_eq!(autologin_aus(t).as_deref(), w, "{t}") }
        assert_eq!(vorhanden(VERWALTER.into_iter().chain(ALLE), GROUP), ["sudo", "adm", "cdrom"]);
    }
    #[test] fn namen_vorschlagen() { for (n, v) in [("Zoë Müller", "zoe"), ("Jürg", "juerg"), ("  ", ""), ("3PO", "po"), ("Anna", "anna3"), ("Root", "root2"), ("Иван", "")] { assert_eq!(vorschlag(n, &["anna", "anna2"]), v, "{n}") } }
    #[test] fn nur_saubere_auftraege() {
        let l = |neu: &str| Some(Laufwerk { heute: g("altes Wort"), neu: g(neu) }); let n = |konto: &str, name: &str, p: &str, laufwerk| Auftrag::Neu { konto: konto.into(), name: name.into(), passwort: g(p), verwalter: false, bild: false, laufwerk };
        assert!(n("anna", "Anna", "langes Wort", None).gut() && n("anna", "Anna", "grüezi mitenand", l("ganz geheim 7")).gut());
        for a in [n("Anna", "Anna", "langes Wort", None), n("root", "Anna", "langes Wort", None), n("-x", "A", "langes Wort", None), n("anna", "A:0:0", "langes Wort", None), n("anna", "Anna", "kurz", None), n("anna", "Anna", "lang\ngenug:x", None), n("anna", "Anna", "langes Wort", l("grüezi mitenand")), n("anna", "Anna", "langes Wort", l("kurz")),
            Auftrag::Weg { konto: "../x".into(), loeschen: true }, Auftrag::Weg { konto: "--help".into(), loeschen: true }, Auftrag::Weg { konto: String::new(), loeschen: true }, Auftrag::Name { konto: "anna".into(), name: "a,b".into() }, Auftrag::Auto { konto: Some("a\nUser=root".into()) }] { assert!(!a.gut(), "{a:?}") }
        assert!(!format!("{:?}", n("anna", "Anna", "langes Wort", l("ganz geheim 7"))).contains("geheim 7"));
    }
    #[test] fn niemand_sperrt_sich_aus() {
        let v = konten_aus(PASSWD, GROUP); let ja = |_: &str| true; let weg = |k: &str| Auftrag::Weg { konto: k.into(), loeschen: false }; let ver = |k: &str, an| Auftrag::Verwalter { konto: k.into(), an };
        assert_eq!(weg("anna").erlaubt(&v, 1000, &ja), Err(Nein::Eigenes)); assert_eq!(ver("anna", false).erlaubt(&v, 1000, &ja), Err(Nein::Eigenes)); assert_eq!(weg("mia").erlaubt(&v, 1000, &ja), Ok(())); assert_eq!(weg("root").erlaubt(&v, 1000, &ja), Err(Nein::Eingabe)); assert_eq!(weg("sddm").erlaubt(&v, 1000, &ja), Err(Nein::Eingabe));
        // Der andere Verwalter hat kein gültiges Passwort
        assert_eq!(weg("mia").erlaubt(&v, 1002, &|k| k == "mia"), Err(Nein::LetzterVerwalter)); assert_eq!(ver("mia", false).erlaubt(&v, 1002, &|k| k == "mia"), Err(Nein::LetzterVerwalter)); assert_eq!(ver("reto", true).erlaubt(&v, 1000, &ja), Ok(()));
        assert_eq!(Auftrag::Passwort { konto: "anna".into(), passwort: g("langes Wort") }.erlaubt(&v, 1000, &ja), Err(Nein::Eigenes)); assert_eq!(Auftrag::Neu { konto: "mia".into(), name: "Mia".into(), passwort: g("langes Wort"), verwalter: false, bild: false, laufwerk: None }.erlaubt(&v, 1000, &ja), Err(Nein::Vergeben));
        let s = "anna:$y$j9T$x:20000:0:99999:7:::\nmia:!$y$x:20000:0:99999:7:::\nreto:*:20000:0:99999:7:::\nalt:$y$x:20000:0:99999:7::1:\n"; assert_eq!(["anna", "mia", "reto", "alt", "x"].map(|k| brauchbar(s, k)), [true, false, false, false, false]);
    }
    #[test] fn laufwerksplaetze() {
        let j = r#"{"keyslots":{"0":{"type":"luks2"},"1":{"type":"luks2"},"2":{"type":"luks2"},"4":{"type":"luks2"}},"tokens":{"0":{"type":"systemd-fido2","keyslots":["1"]},"1":{"type":"suissetux-benutzer","keyslots":["2"],"konto":"mia"},"3":{"type":"suissetux-benutzer","keyslots":["4"],"konto":"reto"}}}"#;
        let p = plaetze_aus(j).unwrap(); assert_eq!((p.frei(), p.passwort.iter().copied().collect::<Vec<_>>()), (Some(3), vec![0, 2, 4])); assert_eq!(p.von("mia"), Some(vec![(1, vec![2])])); assert_eq!(p.von("anna"), Some(vec![]));
        // Das Passwort aus der Installation fehlt und es gibt nur noch den Platz von Mia (und einen Schlüssel): Er bleibt
        let nur = j.replace(r#""0":{"type":"luks2"},"#, "").replace(r#","4":{"type":"luks2"}"#, ""); assert_eq!(plaetze_aus(&nur).unwrap().von("mia"), None); assert_eq!(plaetze_aus(&nur).unwrap().von("reto"), Some(vec![(3, vec![])]));
        assert_eq!(plaetze_aus("{}"), None); let voll = (0..32).map(|n| format!(r#""{n}":{{}}"#)).collect::<Vec<_>>().join(","); assert_eq!(plaetze_aus(&format!(r#"{{"keyslots":{{{voll}}}}}"#)).unwrap().frei(), None);
    }
    #[test] fn eingabe_begrenzt() {
        let zeile = |b| serde_json::to_string(&Auftrag::Neu { konto: "anna".into(), name: "Anna".into(), passwort: g("langes Wort"), verwalter: true, bild: b, laufwerk: None }).unwrap() + "\n";
        let mut e = zeile(true).into_bytes(); e.extend(vec![7; PUNKTE]); let (a, b) = auftrag(&mut &e[..]).unwrap(); assert!(matches!(a, Auftrag::Neu { verwalter: true, .. })); assert_eq!(b.unwrap().len(), PUNKTE);
        assert!(auftrag(&mut &e[..e.len() - 1]).is_none(), "zu wenig"); e.push(0); assert!(auftrag(&mut &e[..]).is_none(), "zu viel"); assert!(auftrag(&mut zeile(false).as_bytes()).unwrap().1.is_none());
        for s in ["", "x", "{}", "\"Neu\"", r#"{"Weg":{"konto":"anna","loeschen":true,"mehr":1}}"#, &" ".repeat(9000)] { assert!(auftrag(&mut s.as_bytes()).is_none(), "{s:.20}") }
        let p = png(&vec![200; PUNKTE]).unwrap(); let b = image::load_from_memory(&p).unwrap(); assert_eq!((b.width(), b.height()), (KANTE, KANTE)); assert!(png(&[1, 2]).is_none());
    }
    #[test] fn aufruf_zeigt_den_auftrag() {
        let a = Auftrag::Neu { konto: "mia".into(), name: "Mia".into(), passwort: g("langes Wort"), verwalter: true, bild: false, laufwerk: None }; assert_eq!(a.worte(), ["neu-verwalter", "mia"]); assert!(!a.worte().join(" ").contains("langes"));
        assert_eq!(Auftrag::Weg { konto: "mia".into(), loeschen: true }.worte(), ["weg-alles", "mia"]); assert_eq!(Auftrag::Auto { konto: None }.worte(), ["auto-aus"]);
    }
    #[test] fn jeder_ausgang_hat_worte() { for n in Nein::JEDES { assert_eq!(Nein::aus(n as i32), Some(n)); assert!(!n.text().is_empty()) } assert_eq!(Nein::aus(126), None); assert_eq!(haupt(), ExitCode::from(2)); assert_eq!(haupt_eigen(), ExitCode::from(2)) }
    #[test] fn dateien_bleiben_liegen() {
        let o = std::env::temp_dir().join(format!("suibenutzer-rest-{}", std::process::id())); let _ = fs::remove_dir_all(&o); let uid = rustix::process::geteuid().as_raw(); let konto = |n: &str, uid| Konto { konto: n.into(), uid, ordner: o.join(n), ..Default::default() };
        let (ich, mia) = (konto("anna", uid), konto("mia", uid)); fs::create_dir_all(mia.ordner.join("Bilder")).unwrap(); fs::create_dir_all(&ich.ordner).unwrap(); let ort = mia.ordner.display().to_string(); let offen = Ergebnis { ort: ort.clone(), offen: true, ..Default::default() };
        // Nicht gelöscht; nicht übergeben, weil der Ordner jemand anderem gehört; und wirklich weg
        assert_eq!(dateien_danach(&mia, &ich, uid, true), offen); assert!(mia.ordner.join("Bilder").exists()); assert_eq!(dateien_danach(&konto("mia", uid + 1), &ich, uid, false), offen); assert_eq!(dateien_danach(&konto("reto", uid), &ich, uid, true), Ergebnis::default()); assert_eq!(dateien_danach(&konto("reto", uid), &ich, uid, false), Ergebnis::default());
        if uid == 0 {
            // Anderes Laufwerk: übergeben, aber noch am alten Ort
            let fern = Path::new("/dev/shm").join(format!("suibenutzer-{}", std::process::id())); if fs::create_dir_all(&fern).is_ok() && fs::metadata(&fern).unwrap().dev() != fs::metadata(&o).unwrap().dev() { assert_eq!(dateien_danach(&mia, &Konto { ordner: fern.clone(), ..ich.clone() }, 0, false), Ergebnis { ort, ..Default::default() }) } let _ = fs::remove_dir_all(&fern);
            assert_eq!(dateien_danach(&mia, &ich, 0, false), Ergebnis { ordner: "mia".into(), ..Default::default() }); assert!(ich.ordner.join("mia/Bilder").exists() && !mia.ordner.exists());
        }
        fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn behaltene_dateien() {
        // Ohne Rechte prüfbar: Verweisen wird nicht gefolgt, fremde Dateien bleiben, wie sie sind
        let o = std::env::temp_dir().join(format!("suibenutzer-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir_all(o.join("a/b")).unwrap(); fs::write(o.join("a/b/x"), "1").unwrap(); std::os::unix::fs::symlink("/etc", o.join("a/etc")).unwrap();
        let m = fs::metadata(&o).unwrap(); uebergeben(&o, m.uid(), m.uid(), m.gid()); assert!(fs::symlink_metadata(o.join("a/etc")).unwrap().is_symlink()); schreibe(&o.join("y"), b"2").unwrap(); assert_eq!(fs::metadata(o.join("y")).unwrap().mode() & 0o777, 0o644); fs::remove_dir_all(&o).unwrap();
    }
}
