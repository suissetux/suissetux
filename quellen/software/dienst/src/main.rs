// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dienst von Sui-Software mit Administratorrechten auf dem System-D-Bus (`org.suissetux.Software`).
//!
//! Nimmt nur feste Aufträge und geprüfte Paketnamen an (siehe `kern::auftrag`), nie Befehle, Pfade, Optionen
//! oder Paketquellen. Einzige Ausnahme: eine heruntergeladene Datei (`.deb` oder für Flatpak) als Dateigriff samt Prüfsumme; dafür
//! gilt ein eigenes Recht, das jedes Mal nach dem Passwort fragt. Jede Änderung wird vorher simuliert; sie läuft nur, wenn alle Entfernungen bestätigt sind
//! und keine den Start, die Anmeldung oder den Desktop trifft. Ob jemand darf, entscheidet polkit.
mod arbeit;
mod werkzeug;

use kern::auftrag::{Art, Grund, Plan, Stand, pruefen};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}}, time::{Duration, Instant}};
use zbus::{Connection, message::Header, object_server::SignalEmitter};

pub struct Gemeinsam {
    pub stand: Mutex<Stand>,
    pub abbruch: AtomicBool,
    pub verbindung: tokio::sync::OnceCell<Connection>,
    /// Laufende Anfragen, zum Beispiel eine offene Passwortabfrage
    offen: AtomicUsize,
    zuletzt: Mutex<Instant>,
    /// Immer nur eine Simulation
    planen: tokio::sync::Mutex<()>,
}
impl Gemeinsam {
    pub fn stand(&self) -> Stand { self.stand.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Ändert den Stand und meldet ihn den Fenstern
    pub async fn setzen(&self, f: impl FnOnce(&mut Stand)) {
        let neu = {
            let mut s = self.stand.lock().unwrap_or_else(|e| e.into_inner());
            let alt = s.clone();
            f(&mut s);
            if *s == alt { return }
            s.clone()
        };
        if let Some(c) = self.verbindung.get() && let Ok(e) = SignalEmitter::new(c, kern::PFAD) { let _ = Dienst::fortschritt(&e, &json(&neu)).await; }
    }
}
struct Anfrage<'a>(&'a Gemeinsam);
impl<'a> Anfrage<'a> { fn neu(g: &'a Gemeinsam) -> Self { g.offen.fetch_add(1, Ordering::SeqCst); Self(g) } }
impl Drop for Anfrage<'_> { fn drop(&mut self) { *self.0.zuletzt.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now(); self.0.offen.fetch_sub(1, Ordering::SeqCst); } }

pub fn json<T: serde::Serialize>(w: &T) -> String { serde_json::to_string(w).unwrap_or_default() }

struct Dienst(Arc<Gemeinsam>);

#[zbus::interface(name = "org.suissetux.Software1")]
impl Dienst {
    /// Was der Auftrag tun würde. Ändert nichts und braucht keine Rechte. Antwort: `{"Ok": Plan}` oder `{"Err": Grund}`
    async fn planen(&self, art: String, pakete: Vec<String>) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&self.plan(&art, &pakete).await)
    }

    /// Startet einen Auftrag. `bestaetigt`: Pakete, deren Entfernung der Benutzer gesehen und erlaubt hat.
    /// Antwort: `{"Ok": Nummer}` oder `{"Err": Grund}`; das Ergebnis kommt über `Fortschritt`.
    async fn ausfuehren(&self, art: String, pakete: Vec<String>, bestaetigt: Vec<String>, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&self.start(&art, pakete, bestaetigt, kopf.sender().map(|s| s.to_string()), c).await)
    }

    /// Installiert eine heruntergeladene `.deb`-Datei. `abdruck`: SHA-256 dessen, was der Benutzer angesehen hat.
    async fn ausfuehren_datei(&self, datei: zbus::OwnedFd, abdruck: String, bestaetigt: Vec<String>, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&self.start_datei(datei.into(), abdruck, bestaetigt, false, kopf.sender().map(|s| s.to_string()), c).await)
    }

    /// Installiert eine heruntergeladene Datei für Flatpak (Bündel, Verweis oder Quelle). `abdruck` wie oben.
    async fn ausfuehren_flatpak(&self, datei: zbus::OwnedFd, abdruck: String, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&self.start_datei(datei.into(), abdruck, Vec::new(), true, kopf.sender().map(|s| s.to_string()), c).await)
    }

    /// NVIDIA-Treiber von selbst aktuell halten, ja oder nein. Antwort: `{"Ok": ja}` oder `{"Err": Grund}`
    async fn treiber_automatik(&self, an: bool, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&automatik(an, kern::treiber::AUS, "suissetux-treiber.service", kopf, c).await)
    }
    /// Dasselbe für das abgeschlossene KWin
    async fn kwin_automatik(&self, an: bool, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&automatik(an, kern::kwin::AUS, "suissetux-kwin.service", kopf, c).await)
    }

    /// Bricht ab, solange nur geladen wird. Eine laufende Einrichtung wird nie unterbrochen.
    async fn abbrechen(&self, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> bool {
        let _a = Anfrage::neu(&self.0);
        let s = self.0.stand();
        if !s.laeuft() || !s.abbrechbar { return false }
        let Some(wer) = kopf.sender() else { return false };
        if !werkzeug::darf(c, wer.as_str(), "org.suissetux.software.auffrischen", "").await { return false }
        self.0.abbruch.store(true, Ordering::SeqCst);
        true
    }

    /// Darf dieser Benutzer das Offene beim Ausschalten oder Neustarten einspielen? Fragt nach dem Passwort, solange seine Fenster noch offen sind. Antwort: `{"Ok": true}` oder `{"Err": Grund}`
    async fn ende_erlauben(&self, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&ende(None, kopf.sender().map(|s| s.to_string()), c).await)
    }
    /// Beendet die Sitzung, spielt ein, was offen ist, und schaltet danach aus (`aus`) oder startet neu (`neustart`). `sprache` wie in LANG, für die Anzeige
    async fn ende_starten(&self, art: String, sprache: String, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&ende(Some((&art, &sprache)), kopf.sender().map(|s| s.to_string()), c).await)
    }

    async fn stand(&self) -> String {
        let _a = Anfrage::neu(&self.0);
        json(&self.0.stand())
    }

    #[zbus(signal)]
    async fn fortschritt(e: &SignalEmitter<'_>, stand: &str) -> zbus::Result<()>;
}

/// `aus`: Gibt es diese Datei, bleibt alles, wie es ist. Eigenes Recht, damit die Passwortfrage vom Schalter spricht und nicht vom Installieren
async fn automatik(an: bool, aus: &str, dienst: &str, kopf: Header<'_>, c: &Connection) -> Result<bool, Grund> {
    let darf = match kopf.sender() { Some(w) => werkzeug::darf(c, w.as_str(), "org.suissetux.software.automatik", "").await, None => false };
    if !darf { return Err(Grund::KeinRecht) }
    let _ = std::fs::create_dir_all("/var/lib/suissetux-software");
    match if an { std::fs::remove_file(aus) } else { std::fs::write(aus, "") } { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(Grund::Fehlgeschlagen), _ => {} }
    // Wieder eingeschaltet: gleich nachsehen statt erst in einigen Stunden
    if an { let _ = kern::apt::befehl("systemctl").args(["start", "--no-block", dienst]).status(); }
    Ok(an)
}

/// `was`: Art und Sprache, oder nur nachfragen. Die Arbeit macht `suissetux-ende` als eigener Dienst: Dieser hier erneuert sich unterwegs vielleicht selbst
async fn ende(was: Option<(&str, &str)>, wer: Option<String>, c: &Connection) -> Result<bool, Grund> {
    if kern::auftrag::zur_probe() { return Err(Grund::Probe) }
    // Nie im Live-System des Installationsmediums
    if std::path::Path::new("/usr/bin/suissetux-installd").exists() { return Err(Grund::Geschuetzt) }
    let einheit = match was { None => "", Some(("neustart", _)) => "suissetux-ende@reboot.service", Some(("aus", _)) => "suissetux-ende@poweroff.service", Some(_) => return Err(Grund::Ungueltig) };
    let wer = wer.ok_or(Grund::KeinRecht)?;
    let uid: u32 = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetConnectionUnixUser", &(wer.as_str(),)).await.ok().and_then(|m| m.body().deserialize().ok()).ok_or(Grund::KeinRecht)?;
    // Mit der Anmeldung endete auch die Sitzung aller anderen: Solange jemand sonst angemeldet ist, geht es nicht
    if werkzeug::andere_angemeldet(c, uid).await { return Err(Grund::Beschaeftigt) }
    if !werkzeug::darf(c, &wer, "org.suissetux.software.aktualisieren", "").await { return Err(Grund::KeinRecht) }
    let Some((_, sprache)) = was else { return Ok(true) };
    let sprache: String = sprache.chars().filter(|z| z.is_ascii_alphanumeric() || "_-.@:".contains(*z)).take(60).collect();
    let schreiben = || { use std::{io::Write, os::unix::fs::OpenOptionsExt}; std::fs::create_dir_all(werkzeug::LAUF)?; let _ = std::fs::remove_file(kern::ende::AUFTRAG); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(kern::ende::AUFTRAG)?.write_all(json(&kern::ende::Auftrag { uid, sprache }).as_bytes()) };
    schreiben().map_err(|e| { eprintln!("Auftrag fürs Ausschalten: {e}"); Grund::Fehlgeschlagen })?;
    let (gut, t) = werkzeug::ausgabe("systemctl", &["start", "--no-block", einheit]).await;
    if gut { Ok(true) } else { eprintln!("{einheit}: {t}"); Err(Grund::Fehlgeschlagen) }
}

impl Dienst {
    async fn plan(&self, art: &str, pakete: &[String]) -> Result<Plan, Grund> {
        let art = Art::aus(art).ok_or(Grund::Ungueltig)?;
        pruefen(art, pakete)?;
        // Eine Vorschau dauert Sekunden. Wer viele auf einmal verlangt, hält damit niemanden länger auf
        let Ok(_p) = tokio::time::timeout(Duration::from_secs(20), self.0.planen.lock()).await else { return Err(Grund::Beschaeftigt) };
        if self.0.stand().laeuft() { return Err(Grund::Beschaeftigt) }
        arbeit::simulieren(art, pakete).await.map(|(p, _)| p)
    }

    async fn start(&self, art: &str, pakete: Vec<String>, bestaetigt: Vec<String>, wer: Option<String>, c: &Connection) -> Result<u64, Grund> {
        let art = Art::aus(art).ok_or(Grund::Ungueltig)?;
        pruefen(art, &pakete)?;
        if bestaetigt.len() > 5000 { return Err(Grund::Ungueltig) }
        if self.0.stand().laeuft() { return Err(Grund::Beschaeftigt) }
        // Gleich sagen, nicht erst nach dem Passwort. Listen auffrischen schadet nicht
        if art != Art::Auffrischen && kern::auftrag::zur_probe() { return Err(Grund::Probe) }
        let recht = match art { Art::Auffrischen => "org.suissetux.software.auffrischen", Art::Aktualisieren | Art::Reparieren | Art::Treiber | Art::Kwin => "org.suissetux.software.aktualisieren", _ => "org.suissetux.software.aendern" };
        if !werkzeug::darf(c, &wer.ok_or(Grund::KeinRecht)?, recht, &pakete.join(", ")).await { return Err(Grund::KeinRecht) }
        self.los(art, pakete, bestaetigt, None)
    }
    async fn start_datei(&self, datei: std::os::fd::OwnedFd, abdruck: String, bestaetigt: Vec<String>, flatpak: bool, wer: Option<String>, c: &Connection) -> Result<u64, Grund> {
        if bestaetigt.len() > 5000 || abdruck.len() != 64 || !abdruck.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(Grund::Ungueltig) }
        if self.0.stand().laeuft() { return Err(Grund::Beschaeftigt) }
        if kern::auftrag::zur_probe() { return Err(Grund::Probe) }
        // Nur der Name, unter dem sie offen ist: Das fragt kein Laufwerk und kann darum nicht hängen
        let name = std::fs::read_link(format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&datei))).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        if !werkzeug::darf(c, &wer.ok_or(Grund::KeinRecht)?, "org.suissetux.software.datei", &name).await { return Err(Grund::KeinRecht) }
        // Eine Leitung oder ein Gerät statt einer Datei würde den Dienst blockieren; bei einem hängenden Netzlaufwerk schon die Frage danach. Darum erst nach dem Passwort und mit Zeitgrenze
        let pruefung = tokio::task::spawn_blocking(move || rustix::fs::fstat(&datei).is_ok_and(|s| rustix::fs::FileType::from_raw_mode(s.st_mode).is_file()).then_some(datei));
        let Ok(Ok(Some(datei))) = tokio::time::timeout(std::time::Duration::from_secs(20), pruefung).await else { return Err(Grund::Datei) };
        self.los(Art::Datei, Vec::new(), bestaetigt, Some((datei.into(), abdruck, flatpak)))
    }
    fn los(&self, art: Art, pakete: Vec<String>, bestaetigt: Vec<String>, datei: Option<(std::fs::File, String, bool)>) -> Result<u64, Grund> {
        let nummer = {
            // Während der Passwortabfrage kann ein anderer Auftrag begonnen haben
            let mut s = self.0.stand.lock().unwrap_or_else(|e| e.into_inner());
            if s.laeuft() { return Err(Grund::Beschaeftigt) }
            *s = Stand { nummer: s.nummer + 1, art: Some(art), ..Default::default() };
            s.nummer
        };
        self.0.abbruch.store(false, Ordering::SeqCst);
        let g = self.0.clone();
        tokio::spawn(async move {
            let e = arbeit::ausfuehren(&g, art, &pakete, &bestaetigt, datei).await;
            eprintln!("Auftrag {nummer} {}: {}", art.name(), if e.gut { "gut".into() } else { format!("{:?}", e.grund) });
            g.setzen(|s| { s.ergebnis = Some(e); s.schritt = Default::default(); s.anteil = None; s.abbrechbar = false }).await;
            *g.zuletzt.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        });
        Ok(nummer)
    }
}

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !rustix::process::geteuid().is_root() { return Err("nur als Dienst des Systems (root)".into()) }
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
    let nummer = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let g = Arc::new(Gemeinsam { stand: Mutex::new(Stand { nummer, ..Default::default() }), abbruch: AtomicBool::new(false), verbindung: Default::default(), offen: AtomicUsize::new(0), zuletzt: Mutex::new(Instant::now()), planen: Default::default() });
    let c = zbus::connection::Builder::system().serve_at(kern::PFAD, Dienst(g.clone())).name(kern::BUS).build().await?;
    let _ = g.verbindung.set(c);
    // Nichts zu tun: beenden. D-Bus startet den Dienst beim nächsten Aufruf neu, nach einem Update gleich in der neuen Fassung.
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let ruhig = g.zuletzt.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > Duration::from_secs(90);
        if ruhig && g.offen.load(Ordering::SeqCst) == 0 && !g.stand().laeuft() {
            // Zuerst den Namen abgeben: Wer jetzt noch ruft, bekommt einen neuen Dienst. Was schon unterwegs war, wird noch beantwortet
            if let Some(c) = g.verbindung.get() { let _ = c.release_name(kern::BUS).await; }
            loop { tokio::time::sleep(Duration::from_millis(300)).await; if g.offen.load(Ordering::SeqCst) == 0 && !g.stand().laeuft() { return Ok(()) } }
        }
    }
}
