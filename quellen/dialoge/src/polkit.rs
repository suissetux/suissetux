// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Passwortabfrage für Systemrechte (polkit). Zwei Prozesse:
//! * der **Agent** (`suidialog agent`) hängt am Systembus und nimmt Anfragen an. Er sieht nie ein Passwort.
//! * die **Karte** (`suidialog karte`) zeigt eine einzige Anfrage, spricht selbst mit dem Prüfprogramm von polkit und endet danach. Mit ihr verschwindet alles, was getippt wurde.
//!
//! Eine Karte steht immer schon bereit (Schriften geladen, mit KWin verbunden), darum ist sie bei einer Anfrage sofort da. Stürzt sie ab, zeigt der Agent die gleiche Anfrage nochmals.
//! Geht auch das nicht, beendet er sich mit einem Fehler; systemd startet dann den Agenten von KDE (`suissetux-polkit.service`, `OnFailure=`).
use crate::{Fehler, feld::Feld, fenster::{Art, Inhalt, Lage, Nachricht}, helfer::{self, Helfer, Pam, Zeichen}, karte::{Bild, Stand}, texte::{t, tf}, wer};
use malen::Mittel;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, io::{BufRead, Write}, process::Stdio, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio::{io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines}, process::{Child, ChildStdin, ChildStdout, Command}, sync::{Notify, OwnedMutexGuard}, time::timeout};
use zbus::{Connection, message::Header, zvariant::{OwnedValue, Value}};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Anfrage { pub aktion: String, pub text: String, pub symbol: String, pub details: BTreeMap<String, String>, pub kennung: String, pub konten: Vec<u32> }

// ---------------------------------------------------------------- Karte
const RUHE: Duration = Duration::from_secs(300);
const VERSUCHE: u32 = 3;
pub struct Karte { anfrage: Option<Anfrage>, bild: Bild, tx: calloop::channel::Sender<Nachricht>, helfer: Option<Helfer>, nr: u32, offen: bool, /// Eingabetaste gedrückt, bevor PAM gefragt hat
    vorgemerkt: bool, beantwortet: bool, versuche: u32, meldung: String, letzte: Instant, gemeldet: bool }
fn melden(s: &str) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{s}").and_then(|_| o.flush()); }
impl Karte {
    pub fn neu(tx: calloop::channel::Sender<Nachricht>) -> Self { Self { anfrage: None, bild: Bild::default(), tx, helfer: None, nr: 0, offen: false, vorgemerkt: false, beantwortet: false, versuche: 0, meldung: String::new(), letzte: Instant::now(), gemeldet: false } }
    fn ergebnis(&mut self, s: &str) { if !self.gemeldet { self.gemeldet = true; melden(&format!("ende {s}")) } }
    fn schluss(&mut self, text: String, l: &mut Lage) { self.helfer = None; self.bild.stand = Stand::Schluss; self.bild.hinweise.clear(); self.bild.fehler = text; self.bild.feld.leeren(); l.fokus = Some("ab".into()); l.frist(Duration::from_secs(8), 2) }
    fn aufbauen(&mut self, a: Anfrage, l: &mut Lage) {
        let apps = kern::apps::alle(); let zahl = |n: &str| a.details.get(n).and_then(|v| v.parse::<u32>().ok()); let (wer, ruft) = (zahl("polkit.subject-pid"), zahl("polkit.caller-pid")); let (mut app, fremd) = match wer.map_or(wer::Wer::Offen, |p| wer::app(&apps, p)) { wer::Wer::App(n, s) => (Some((n, s)), None), wer::Wer::Fremd(p) => (None, Some(p)), wer::Wer::Offen => (None, None) }; let mut text = crate::satz::dienst(&a.aktion).or_else(|| crate::satz::deuten(a.text.trim())).unwrap_or_else(|| a.text.trim().to_string()); let mut zusatz = String::new(); let mut details = vec![(t("Aktion").to_string(), a.aktion.clone())];
        // Den Aufruf von pkexec kann nur pkexec selbst vorweisen: Es läuft als Systemverwalter
        let aufruf = ruft.filter(|p| wer::verwalter(*p)).and_then(wer::befehl).filter(|v| v.first().is_some_and(|p| wer::grundname(p) == "pkexec"));
        if a.aktion == "org.freedesktop.policykit.exec" {
            // pkexec: polkit reicht nur einen englischen Satz mit dem Pfad weiter. Den Befehl liest die Karte beim Aufrufer; er gilt nur, wenn er zu diesem Satz passt.
            if let Some((p, zeile)) = aufruf.and_then(|v| pkexec(&v)) && text.contains(&p) { text = t("Ein Programm möchte mit allen Rechten laufen und kann das ganze System verändern.").into(); if wer::fest(p.as_ref()) && let Some(b) = wer::zu_programm(&apps, &p) { app = Some((b.name.clone(), b.symbol.clone())) } details.push((t("Befehl").into(), zeile.clone())); zusatz = zeile }
        } else if let Some(v) = aufruf {
            // Eigene Programme mit Rechten: genau sagen, was geschieht, nicht nur, welcher Bereich
            if let Some((_, zeile)) = pkexec(&v) { details.push((t("Befehl").into(), zeile)) } if let Some(s) = ab(&v).and_then(|i| crate::satz::eigener(&v[i..])) { text = s }
        } else if let Some(p) = ruft.and_then(wer::programm) && ruft != wer { details.push((t("Dienst").into(), p)) }
        // Angaben eines Dienstes: welche Datei, welche Pakete. Polkit nimmt sie nur vom System an
        if let Some(z) = a.details.get("suissetux.zu").map(|z| z.trim_end_matches(" (deleted)")).filter(|z| !z.is_empty()) { zusatz = if z.starts_with('/') { wer::grundname(z).into() } else { z.into() }; details.push((t("Betrifft").into(), z.into())) }
        if let Some(p) = wer.and_then(wer::programm) { details.push((t("Programm").into(), format!("{p} ({})", wer.unwrap_or(0)))) }
        let ich = wer::uid(); let personen: Vec<_> = a.konten.iter().filter_map(|u| wer::person(*u)).collect(); let person = personen.iter().position(|p| p.uid == ich).unwrap_or(0); if let Some(p) = &fremd { app = Some((t("Unbekanntes Programm").into(), "dialog-password".into())); zusatz = [zusatz.as_str(), p.as_str()].into_iter().filter(|z| !z.is_empty()).collect::<Vec<_>>().join("\n") } let (von, symbol) = app.unwrap_or_default(); let symbol = if !symbol.is_empty() { symbol } else if !a.symbol.is_empty() { a.symbol.clone() } else { "dialog-password".into() };
        self.bild = Bild { symbol, titel: t("Bestätigung nötig").into(), von, text, zusatz, personen, person, details, ..Default::default() }; self.anfrage = Some(a); l.fokus = Some("feld".into()); self.letzte = Instant::now(); l.frist(RUHE, 1); if self.bild.personen.is_empty() { self.ergebnis("fehler"); self.schluss(t("Kein Konto darf das bestätigen.").into(), l) } else { self.pruefung(l) }
    }
    /// Neues Gespräch mit PAM; jeder Versuch ist eines
    fn pruefung(&mut self, l: &mut Lage) {
        self.nr += 1; self.offen = false; self.beantwortet = false; self.meldung.clear(); self.bild.hinweise.clear(); self.helfer = None; let (nr, tx) = (self.nr, self.tx.clone()); let konto = self.bild.personen[self.bild.person].konto.clone(); let kennung = self.anfrage.as_ref().map(|a| a.kennung.clone()).unwrap_or_default();
        match Helfer::starten(&konto, &kennung, move |p| { let _ = tx.send(Nachricht::Pam(nr, p)); }) { Ok(h) => self.helfer = Some(h), Err(e) => { eprintln!("Prüfprogramm von polkit: {e}"); self.ergebnis("fehler"); self.schluss(t("Das Passwort lässt sich gerade nicht prüfen.").into(), l) } }
    }
    fn absenden(&mut self) { self.vorgemerkt = false; self.offen = false; self.beantwortet = true; self.bild.fehler.clear(); self.bild.hinweise.retain(|h| h.0 == Zeichen::Schluessel); self.bild.stand = Stand::Prueft; let g = self.bild.feld.nehmen(); self.bild.feld.offen = false; if let Some(h) = &mut self.helfer && let Err(e) = h.antworten(&g) { eprintln!("Prüfprogramm von polkit: {e}") } }
    fn hinweis(&mut self, z: Zeichen, s: String) { if s.is_empty() { return } self.bild.hinweise.retain(|h| h.0 != z || z == Zeichen::Hinweis && h.1 != s); self.bild.hinweise.push((z, s)); if self.bild.hinweise.len() > 3 { self.bild.hinweise.remove(0); } }
    fn pam(&mut self, p: Pam, l: &mut Lage) {
        match p {
            Pam::Info(s) => { let (z, s) = helfer::uebersetzen(&s); self.hinweis(z, s) } Pam::Fehler(s) => { let (_, s) = helfer::uebersetzen(&s); if !s.is_empty() { self.meldung = s.clone(); self.hinweis(Zeichen::Warnung, s) } }
            Pam::Frage { text, sichtbar } => {
                let gewohnt = helfer::ist_passwort(&text); self.bild.leer = if gewohnt { t("Passwort").into() } else { let (_, s) = helfer::uebersetzen(text.trim().trim_end_matches(':')); s }; if sichtbar == self.bild.feld.geheim { self.bild.feld = if sichtbar { Feld::default() } else { Feld::geheim() }; self.vorgemerkt = false }
                self.offen = true; self.bild.stand = Stand::Eingabe; if l.fokus.as_deref() != Some("feld") && !self.bild.wahl_offen { l.fokus = Some("feld".into()) } if std::mem::take(&mut self.vorgemerkt) && gewohnt && !self.bild.feld.ist_leer() { self.absenden() }
            }
            Pam::Erfolg => { self.helfer = None; self.ergebnis("ok"); l.ende = true }
            Pam::Misserfolg => {
                self.versuche += 1; let (eigene, beantwortet) = (std::mem::take(&mut self.meldung), self.beantwortet); if self.versuche >= VERSUCHE { self.ergebnis("falsch"); return self.schluss(if beantwortet && eigene.is_empty() { t("Das Passwort war dreimal falsch. Es wurde nichts verändert.").into() } else if eigene.is_empty() { t("Die Prüfung ist fehlgeschlagen. Es wurde nichts verändert.").into() } else { eigene }, l) }
                let rest = VERSUCHE - self.versuche; self.bild.fehler = if !eigene.is_empty() { eigene } else if !beantwortet { t("Die Prüfung ist fehlgeschlagen. Bitte das Passwort eingeben.").into() } else if rest == 1 { t("Das Passwort stimmt nicht. Noch ein Versuch.").into() } else { tf("Das Passwort stimmt nicht. Noch {} Versuche.", &rest.to_string()) };
                self.bild.stand = Stand::Eingabe; l.wackeln = Some(Instant::now()); l.fokus = Some("feld".into()); self.pruefung(l)
            }
        }
    }
}
impl Inhalt for Karte {
    fn art(&self) -> Art { Art::Karte } fn sichtbar(&self) -> bool { self.anfrage.is_some() } fn bereit(&mut self) { melden("bereit") }
    fn masse(&mut self, m: &mut Mittel, l: &Lage) -> (f32, f32) { self.bild.masse(m, l.feststell, l.hoechst) }
    fn zeichnen(&mut self, m: &mut crate::baukasten::Maler, _: f32, h: f32, l: &Lage) { self.bild.zeichnen(m, h, l.feststell) }
    fn feld(&mut self, id: &str) -> Option<&mut Feld> { self.bild.feld(id) }
    fn geaendert(&mut self, _: &str, _: &mut Lage) { self.letzte = Instant::now(); if std::mem::take(&mut self.vorgemerkt) { self.bild.hinweise.retain(|h| h.0 != Zeichen::Hinweis) } }
    fn druck(&mut self, id: &str, l: &mut Lage) {
        self.letzte = Instant::now(); match id {
            "enter" => if self.bild.stand == Stand::Schluss { l.ende = true } else if self.bild.stand == Stand::Eingabe && !self.bild.feld.ist_leer() { if self.offen { self.absenden() } else if self.helfer.is_some() { self.vorgemerkt = true; self.hinweis(Zeichen::Hinweis, t("Das Passwort wird geprüft, sobald das System danach fragt.").into()) } },
            "ab" => self.schliessen(l), "details" => self.bild.details_auf = !self.bild.details_auf, "personen" => self.bild.wahl_offen = true,
            _ => if let Some(i) = id.strip_prefix("person:").and_then(|i| i.parse::<usize>().ok()) && i < self.bild.personen.len() { self.bild.wahl_offen = false; l.fokus = Some("feld".into()); if i != self.bild.person { self.bild.person = i; self.bild.feld.leeren(); self.bild.fehler.clear(); self.vorgemerkt = false; self.pruefung(l) } }
        }
    }
    fn schliessen(&mut self, l: &mut Lage) { if self.bild.wahl_offen { self.bild.wahl_offen = false; l.fokus = Some("feld".into()); return } self.helfer = None; self.ergebnis("abbruch"); l.ende = true }
    fn frist(&mut self, nr: u32, l: &mut Lage) { match nr { 1 if self.bild.stand != Stand::Schluss => { let r = self.letzte.elapsed(); if r >= RUHE { self.bild.wahl_offen = false; self.schliessen(l) } else { l.frist(RUHE - r, 1) } } 2 => l.ende = true, _ => {} } }
    fn nachricht(&mut self, n: Nachricht, l: &mut Lage) { match n { Nachricht::Gezeigt => melden("gezeigt"), Nachricht::Anfrage(a) => if self.anfrage.is_none() { self.aufbauen(*a, l) }, Nachricht::Weg => { self.helfer = None; l.ende = true } Nachricht::Pam(nr, p) => if nr == self.nr && self.bild.stand != Stand::Schluss { self.pam(p, l) }, _ => {} } }
}
/// Programm und ganze Befehlszeile aus einem Aufruf von pkexec, sofern es Rechte des Systemverwalters verlangt
/// Ab hier steht im Aufruf von pkexec der eigentliche Befehl
fn ab(v: &[String]) -> Option<usize> { let mut i = 1; loop { match v.get(i)?.as_str() { "--disable-internal-agent" | "--keep-cwd" => i += 1, "--user" | "-u" => { if v.get(i + 1)? != "root" { return None } i += 2 } s if s.starts_with('-') => return None, _ => return Some(i) } } }
fn pkexec(v: &[String]) -> Option<(String, String)> { let i = ab(v)?; let sauber = |s: &String| { let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect(); if s.is_empty() || s.contains(' ') { format!("'{s}'") } else { s } }; Some((v[i].clone(), v[i..].iter().map(sauber).collect::<Vec<_>>().join(" "))) }
/// `suidialog karte`: Anfrage auf der Standardeingabe, Verlauf auf der Standardausgabe
pub fn karte() -> Result<(), Fehler> {
    wer::abschotten(); let (tx, rx) = calloop::channel::channel(); let t = tx.clone();
    std::thread::spawn(move || { for z in std::io::stdin().lock().lines().map_while(Result::ok) { if z == "weg" { break } match serde_json::from_str::<Anfrage>(&z) { Ok(a) => { let _ = t.send(Nachricht::Anfrage(Box::new(a))); } Err(e) => { eprintln!("Anfrage: {e}"); break } } } let _ = t.send(Nachricht::Weg); });
    crate::fenster::laufen(Box::new(Karte::neu(tx)), Some(rx)).map(|_| ())
}

// ---------------------------------------------------------------- Agent
const POLKIT: &str = "org.freedesktop.PolicyKit1";
const STELLE: &str = "/org/freedesktop/PolicyKit1/AuthenticationAgent";
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
pub enum Absage { #[zbus(error)] ZBus(zbus::Error), Failed(String), Cancelled(String) }
struct Kind { kind: Child, ein: ChildStdin, aus: Lines<BufReader<ChildStdout>> }
impl Kind {
    /// Startet eine Karte und wartet, bis sie zeichnen könnte
    async fn neu() -> Result<Self, Fehler> {
        let mut kind = Command::new("/proc/self/exe").arg("karte").stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn()?; let ein = kind.stdin.take().ok_or("Eingabe")?; let mut aus = BufReader::new(kind.stdout.take().ok_or("Ausgabe")?).lines();
        match timeout(Duration::from_secs(10), aus.next_line()).await { Ok(Ok(Some(z))) if z == "bereit" => Ok(Self { kind, ein, aus }), a => Err(format!("Die Karte lässt sich nicht vorbereiten: {a:?}").into()) }
    }
}
#[derive(Debug, PartialEq)] enum Ende { Fertig, Abbruch, Abgesagt, Absturz }
/// Eine Anfrage auf einer Karte zeigen, bis sie beantwortet ist
async fn zeigen(k: &mut Kind, zeile: &str, absage: &Notify) -> Ende {
    if k.ein.write_all(zeile.as_bytes()).await.is_err() || k.ein.flush().await.is_err() { return Ende::Absturz } let mut gezeigt = false; let von = Instant::now();
    loop {
        let warten = if gezeigt { Duration::from_secs(86_400) } else { Duration::from_secs(5) };
        tokio::select! {
            z = timeout(warten, k.aus.next_line()) => match z { Ok(Ok(Some(z))) => match z.as_str() { "gezeigt" => { gezeigt = true; eprintln!("Karte nach {} ms gezeigt", von.elapsed().as_millis()) } "ende ok" | "ende falsch" | "ende fehler" => return Ende::Fertig, "ende abbruch" => return Ende::Abbruch, _ => {} }, _ => return Ende::Absturz },
            _ = absage.notified() => { let _ = k.ein.write_all(b"weg\n").await; let _ = k.ein.flush().await; return Ende::Abgesagt }
        }
    }
}
struct Innen { karte: Arc<tokio::sync::Mutex<Option<Kind>>>, laufend: Mutex<HashMap<String, Arc<Notify>>>, besitzer: Mutex<String>, kaputt: Notify }
#[derive(Clone)] struct Agent(Arc<Innen>);
/// Wartet, bis die Karte weg ist (nach drei falschen Passwörtern steht noch eine Meldung da), und legt die nächste bereit. So lange wartet die nächste Anfrage.
fn aufraeumen(a: Agent, mut platz: OwnedMutexGuard<Option<Kind>>, mut k: Kind) { tokio::spawn(async move {
    if timeout(Duration::from_secs(12), k.kind.wait()).await.is_err() { let _ = k.kind.kill().await; } drop(k); match Kind::neu().await { Ok(n) => *platz = Some(n), Err(e) => { eprintln!("{e}"); a.0.kaputt.notify_one() } }
}); }
impl Agent {
    fn erlaubt(&self, h: &Header<'_>) -> Result<(), Absage> { let b = self.0.besitzer.lock().unwrap(); if h.sender().is_some_and(|s| s.as_str() == b.as_str()) { Ok(()) } else { Err(Absage::Failed("Nur polkit darf fragen".into())) } }
    async fn fragen(&self, a: Anfrage) -> Result<(), Absage> {
        let kennung = a.kennung.clone(); let absage = Arc::new(Notify::new()); self.0.laufend.lock().unwrap().insert(kennung.clone(), absage.clone()); let r = self.fragen2(a, &absage).await; self.0.laufend.lock().unwrap().remove(&kennung); r
    }
    async fn fragen2(&self, a: Anfrage, absage: &Notify) -> Result<(), Absage> {
        let weg = || Absage::Cancelled("Abgebrochen".into()); let mut platz = tokio::select! { p = self.0.karte.clone().lock_owned() => p, _ = absage.notified() => return Err(weg()) }; let zeile = serde_json::to_string(&a).map_err(|e| Absage::Failed(e.to_string()))? + "\n";
        for _ in 0..2 {
            // Die bereitgelegte Karte kann weg sein, etwa nach einem Neustart von KWin
            let bereit = platz.take().and_then(|mut k| matches!(k.kind.try_wait(), Ok(None)).then_some(k)); let mut k = match bereit { Some(k) => k, None => match Kind::neu().await { Ok(k) => k, Err(e) => { eprintln!("{e}"); continue } } };
            match zeigen(&mut k, &zeile, absage).await { Ende::Fertig => { aufraeumen(self.clone(), platz, k); return Ok(()) } Ende::Abbruch | Ende::Abgesagt => { aufraeumen(self.clone(), platz, k); return Err(weg()) } Ende::Absturz => eprintln!("Die Karte ist abgestürzt, nächster Versuch") }
        }
        self.0.kaputt.notify_one(); Err(Absage::Failed("Die Passwortabfrage lässt sich nicht zeigen".into()))
    }
}
#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(&self, #[zbus(header)] h: Header<'_>, action_id: String, message: String, icon_name: String, details: HashMap<String, String>, cookie: String, identities: Vec<(String, HashMap<String, OwnedValue>)>) -> Result<(), Absage> {
        self.erlaubt(&h)?; self.fragen(Anfrage { aktion: action_id, text: message, symbol: icon_name, details: details.into_iter().collect(), kennung: cookie, konten: konten(&identities) }).await
    }
    async fn cancel_authentication(&self, #[zbus(header)] h: Header<'_>, cookie: String) -> Result<(), Absage> { self.erlaubt(&h)?; if let Some(n) = self.0.laufend.lock().unwrap().get(&cookie) { n.notify_one() } Ok(()) }
}
fn konten(v: &[(String, HashMap<String, OwnedValue>)]) -> Vec<u32> { v.iter().filter(|i| i.0 == "unix-user").filter_map(|i| u32::try_from(i.1.get("uid")?).ok()).collect() }
/// Kennung der grafischen Sitzung, wie `sd_uid_get_display` sie findet
async fn sitzung(c: &Connection) -> Option<String> {
    let l = "org.freedesktop.login1"; let r = c.call_method(Some(l), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"), "GetUser", &(wer::uid(),)).await.ok()?; let p: zbus::zvariant::OwnedObjectPath = r.body().deserialize().ok()?;
    let r = c.call_method(Some(l), &p, Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.login1.User", "Display")).await.ok()?; let v: OwnedValue = r.body().deserialize().ok()?; let (id, _): (String, zbus::zvariant::OwnedObjectPath) = v.try_into().ok()?; Some(id).filter(|i| !i.is_empty())
}
async fn anmelden(c: &Connection, a: &Agent) -> Result<(), Fehler> {
    let id = match sitzung(c).await { Some(i) => i, None => std::env::var("XDG_SESSION_ID")? }; let sprache = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty())).unwrap_or_else(|| "C".into());
    let wen = ("unix-session", HashMap::from([("session-id", Value::from(id.as_str()))])); c.call_method(Some(POLKIT), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "RegisterAuthenticationAgent", &(wen, sprache, STELLE)).await?;
    let r = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(POLKIT,)).await?; *a.0.besitzer.lock().unwrap() = r.body().deserialize()?; Ok(())
}
/// Meldung an systemd
fn systemd(s: &str) {
    use std::os::{linux::net::SocketAddrExt, unix::net::{SocketAddr, UnixDatagram}}; let Ok(p) = std::env::var("NOTIFY_SOCKET") else { return }; let Ok(d) = UnixDatagram::unbound() else { return }; let r = if let Some(a) = p.strip_prefix('@') { SocketAddr::from_abstract_name(a).and_then(|a| d.send_to_addr(s.as_bytes(), &a)) } else { d.send_to(s.as_bytes(), &p) }; if let Err(e) = r { eprintln!("systemd: {e}") }
}
/// `suidialog agent`. Endet nur auf Wunsch von systemd (SIGUSR1) ohne Fehler; bei allem anderen springt der Agent von KDE ein.
pub fn agent() -> Result<(), Fehler> { tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
    use tokio::signal::unix::{SignalKind, signal}; let mut ende = signal(SignalKind::user_defined1())?; let mut stopp = signal(SignalKind::terminate())?; let mut strgc = signal(SignalKind::interrupt())?; let mut auf = signal(SignalKind::hangup())?;
    let a = Agent(Arc::new(Innen { karte: Arc::new(tokio::sync::Mutex::new(Some(Kind::neu().await?))), laufend: Mutex::default(), besitzer: Mutex::default(), kaputt: Notify::new() })); let c = zbus::connection::Builder::system()?.serve_at(STELLE, a.clone())?.build().await?;
    let regel = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.freedesktop.DBus")?.interface("org.freedesktop.DBus")?.member("NameOwnerChanged")?.arg(0, POLKIT)?.build(); let mut wechsel = zbus::MessageStream::for_match_rule(regel, &c, Some(8)).await?;
    anmelden(&c, &a).await?; systemd("READY=1"); eprintln!("Passwortabfrage bereit"); let takt = std::env::var("WATCHDOG_USEC").ok().and_then(|v| v.parse::<u64>().ok()).map_or(Duration::from_secs(3600), |u| Duration::from_micros(u / 3).max(Duration::from_millis(100))); let mut takt = tokio::time::interval(takt);
    loop { tokio::select! {
        _ = ende.recv() => return Ok(()), _ = stopp.recv() => return Err("Von aussen beendet".into()), _ = strgc.recv() => return Err("Von aussen beendet".into()), _ = auf.recv() => return Err("Von aussen beendet".into()),
        _ = a.0.kaputt.notified() => return Err("Die Karte lässt sich nicht zeigen".into()), _ = takt.tick() => systemd("WATCHDOG=1"),
        m = naechste(&mut wechsel) => { let Some(m) = m else { return Err("Verbindung zum Systembus verloren".into()) }; let (_, _, neu): (String, String, String) = m?.body().deserialize()?; if neu == *a.0.besitzer.lock().unwrap() { continue }
            // polkit wurde neu gestartet: wieder anmelden. Läuft es nicht, startet die Anmeldung es.
            for n in a.0.laufend.lock().unwrap().values() { n.notify_one() } let mut gut = false; for i in 0..20 { tokio::time::sleep(Duration::from_millis(if neu.is_empty() { 400 } else { 50 + i * 50 })).await; systemd("WATCHDOG=1"); match anmelden(&c, &a).await { Ok(()) => { gut = true; break } Err(e) => eprintln!("Anmeldung bei polkit: {e}") } } if !gut { return Err("polkit nimmt die Anmeldung nicht an".into()) } }
    } }
}) }
pub async fn naechste(s: &mut zbus::MessageStream) -> Option<zbus::Result<zbus::Message>> { std::future::poll_fn(|cx| futures_core::Stream::poll_next(std::pin::Pin::new(&mut *s), cx)).await }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn befehl_von_pkexec() {
        let f = |v: &[&str]| pkexec(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()); assert_eq!(f(&["pkexec", "/usr/bin/id"]), Some(("/usr/bin/id".into(), "/usr/bin/id".into()))); assert_eq!(f(&["pkexec", "--user", "root", "--keep-cwd", "apt", "install", "a b\n"]), Some(("apt".into(), "apt install 'a b '".into()))); assert_eq!(f(&["pkexec", "--user", "anna", "id"]), None); assert_eq!(f(&["pkexec"]), None); assert_eq!(f(&["pkexec", "--version"]), None);
    }
    /// Der Ablauf einer Karte ohne Bildschirm und ohne polkit
    #[test] fn ablauf() {
        let (tx, _rx) = calloop::channel::channel(); let mut k = Karte::neu(tx); let mut l = Lage::neu(); k.gemeldet = true; k.bild.personen = vec![crate::karte::Person { uid: 1000, konto: "a\nb".into(), ..Default::default() }]; assert!(!k.sichtbar()); k.anfrage = Some(Anfrage::default());
        // Kein Prüfprogramm (ungültiger Name): sagt es, statt stumm zu bleiben
        k.pruefung(&mut l); assert_eq!(k.bild.stand, Stand::Schluss); assert!(!k.bild.fehler.is_empty()); k.bild.stand = Stand::Eingabe; k.bild.fehler.clear();
        // Zu früh getippt: wird gemerkt und beim gewöhnlichen Passwort gesendet
        k.bild.feld.setzen("x"); k.vorgemerkt = true; k.pam(Pam::Frage { text: "Password: ".into(), sichtbar: false }, &mut l); assert!(k.bild.feld.ist_leer() && k.beantwortet && k.bild.stand == Stand::Prueft);
        // Eine andere Frage (PIN) bekommt es nicht
        k.beantwortet = false; k.bild.feld.setzen("x"); k.vorgemerkt = true; k.pam(Pam::Frage { text: "PIN: ".into(), sichtbar: false }, &mut l); assert!(!k.beantwortet && k.bild.leer == "PIN" && k.offen);
        // Fünf Minuten ohne Eingabe: zu. Wer eben noch getippt hat, bekommt mehr Zeit.
        k.frist(1, &mut l); assert!(!l.ende); if let Some(v) = Instant::now().checked_sub(RUHE) { k.letzte = v; k.frist(1, &mut l); assert!(l.ende); l.ende = false }
        // Abbrechen geht immer
        k.schliessen(&mut l); assert!(l.ende);
    }
    #[test] fn nummern() { let v = |n: u32| HashMap::from([("uid".to_string(), OwnedValue::from(n))]); assert_eq!(konten(&[("unix-user".into(), v(1000)), ("unix-group".into(), v(5)), ("unix-user".into(), v(0))]), [1000, 0]) }
}
