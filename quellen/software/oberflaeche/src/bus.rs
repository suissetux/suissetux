// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! D-Bus: Aufträge an den Dienst mit Administratorrechten, und nur ein Fenster je Benutzer
use iced::futures::{FutureExt, SinkExt, Stream, StreamExt, channel::mpsc};
use kern::{BUS, PFAD, SCHNITTSTELLE, auftrag::{Art, Ergebnis, Grund, Plan, Stand}, sprache::t};
use std::{sync::Mutex, time::{Duration, Instant}};
use zbus::Connection;

async fn ruf<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, m: &str, b: &B) -> Result<String, String> {
    let r = c.call_method(Some(BUS), PFAD, Some(SCHNITTSTELLE), m, b).await.map_err(|e| e.to_string())?;
    r.body().deserialize::<String>().map_err(|e| e.to_string())
}
fn kaputt(e: String) -> Ergebnis { Ergebnis { gut: false, grund: Some(Grund::Fehlgeschlagen), einzelheiten: e, quellen: Vec::new() } }

/// Was der Auftrag tun würde. Ist der Dienst gerade beschäftigt, wird gewartet.
/// Verbindung, bei der jedes Megabyte zählt (Handy als Zugangspunkt): Dann lädt nichts von selbst
pub async fn getaktet() -> bool {
    let Ok(c) = Connection::system().await else { return false }; let r = c.call_method(Some("org.freedesktop.NetworkManager"), "/org/freedesktop/NetworkManager", Some("org.freedesktop.DBus.Properties"), "Get", &("org.freedesktop.NetworkManager", "Metered")).await;
    r.ok().and_then(|m| m.body().deserialize::<zbus::zvariant::OwnedValue>().ok().and_then(|v| u32::try_from(v).ok())).is_some_and(|m| m == 1 || m == 3)
}
pub async fn planen(art: Art, pakete: Vec<String>) -> Result<Plan, Grund> {
    let c = Connection::system().await.map_err(|_| Grund::Fehlgeschlagen)?;
    for _ in 0..1200 {
        let t = ruf(&c, "Planen", &(art.name(), &pakete)).await.map_err(|e| { eprintln!("Dienst: {e}"); Grund::Fehlgeschlagen })?;
        match serde_json::from_str::<Result<Plan, Grund>>(&t).unwrap_or(Err(Grund::Fehlgeschlagen)) { Err(Grund::Beschaeftigt) => tokio::time::sleep(Duration::from_millis(700)).await, r => return r }
    }
    Err(Grund::Beschaeftigt)
}

#[derive(Clone, Debug)]
pub enum Lage { Stand(Stand), Fertig(Ergebnis) }

enum Bitte { Auftrag(Art, Vec<String>), Datei(std::path::PathBuf, String, bool) }
/// Führt einen Auftrag aus und meldet den Verlauf
pub fn ausfuehren(art: Art, pakete: Vec<String>, bestaetigt: Vec<String>) -> impl Stream<Item = Lage> { bitten(Bitte::Auftrag(art, pakete), bestaetigt) }
/// Installiert eine heruntergeladene Datei (`.deb` oder für Flatpak). Der Dienst bekommt den offenen Griff und die Prüfsumme dessen, was angezeigt wurde.
pub fn datei(pfad: std::path::PathBuf, abdruck: String, bestaetigt: Vec<String>, flatpak: bool) -> impl Stream<Item = Lage> { bitten(Bitte::Datei(pfad, abdruck, flatpak), bestaetigt) }
fn bitten(was: Bitte, bestaetigt: Vec<String>) -> impl Stream<Item = Lage> {
    iced::stream::channel(32, async move |mut aus: mpsc::Sender<Lage>| {
        let e = match verlauf(&was, &bestaetigt, &mut aus).await { Ok(e) => e, Err(e) => kaputt(e) };
        let _ = aus.send(Lage::Fertig(e)).await;
    })
}
/// So lange darf der Dienst schweigen. Erneuert er sich gerade selbst, ist er nach Sekunden wieder da.
const STUMM: Duration = Duration::from_secs(300);
async fn verlauf(was: &Bitte, bestaetigt: &[String], aus: &mut mpsc::Sender<Lage>) -> Result<Ergebnis, String> {
    let c = Connection::system().await.map_err(|e| e.to_string())?;
    let p = zbus::Proxy::new(&c, BUS, PFAD, SCHNITTSTELLE).await.map_err(|e| e.to_string())?;
    let mut signale = p.receive_signal("Fortschritt").await.map_err(|e| e.to_string())?;
    let nummer = loop {
        let t = match was {
            Bitte::Auftrag(art, pakete) => ruf(&c, "Ausfuehren", &(art.name(), pakete, bestaetigt)).await?,
            Bitte::Datei(p, abdruck, flatpak) => {
                let Ok(f) = std::fs::File::open(p) else { return Ok(Ergebnis { gut: false, grund: Some(Grund::Datei), einzelheiten: String::new(), quellen: Vec::new() }) };
                if *flatpak { ruf(&c, "AusfuehrenFlatpak", &(zbus::Fd::from(&f), abdruck)).await? } else { ruf(&c, "AusfuehrenDatei", &(zbus::Fd::from(&f), abdruck, bestaetigt)).await? }
            }
        };
        match serde_json::from_str::<Result<u64, Grund>>(&t).map_err(|e| e.to_string())? {
            Ok(n) => break n,
            // Ein anderer Benutzer oder ein früheres Fenster ist noch dran
            Err(Grund::Beschaeftigt) => {
                let _ = aus.send(Lage::Stand(Stand { schritt: kern::auftrag::Schritt::Warten, ..Default::default() })).await; tokio::time::sleep(Duration::from_secs(1)).await;
                // Was der andere Auftrag inzwischen meldete, gehört nicht hierher
                while signale.next().now_or_never().flatten().is_some() {}
            }
            Err(g) => return Ok(Ergebnis { gut: false, grund: Some(g), einzelheiten: String::new(), quellen: Vec::new() }),
        }
    };
    let mut gehoert = Instant::now();
    loop {
        // Signale können verloren gehen, etwa wenn sich der Dienst selbst erneuert: dazwischen nachfragen
        let text = match tokio::time::timeout(Duration::from_secs(3), signale.next()).await {
            Ok(Some(m)) => m.body().deserialize::<String>().map_err(|e| e.to_string())?,
            _ => match ruf(&c, "Stand", &()).await { Ok(t) => t, Err(_) => { if gehoert.elapsed() > STUMM { return Err(t("Der Dienst für Installationen antwortet nicht mehr.").into()) } tokio::time::sleep(Duration::from_secs(1)).await; continue } },
        };
        gehoert = Instant::now();
        let s: Stand = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        // Nachzügler eines früheren Auftrags zählen nicht: Dessen Ergebnis ist nicht das von diesem
        if s.nummer < nummer { continue }
        if s.nummer > nummer { return Err(t("Der Dienst wurde während des Auftrags beendet.").into()) }
        if let Some(e) = s.ergebnis { return Ok(e) }
        let _ = aus.send(Lage::Stand(s)).await;
    }
}
/// NVIDIA-Treiber von selbst aktuell halten, ja oder nein
pub async fn treiber_automatik(an: bool) -> Result<bool, Grund> { automatik("TreiberAutomatik", an).await }
/// Dasselbe für das abgeschlossene KWin
pub async fn kwin_automatik(an: bool) -> Result<bool, Grund> { automatik("KwinAutomatik", an).await }
async fn automatik(was: &str, an: bool) -> Result<bool, Grund> {
    let c = Connection::system().await.map_err(|_| Grund::Fehlgeschlagen)?;
    let t = ruf(&c, was, &(an,)).await.map_err(|e| { eprintln!("Dienst: {e}"); Grund::Fehlgeschlagen })?;
    serde_json::from_str(&t).unwrap_or(Err(Grund::Fehlgeschlagen))
}
pub async fn abbrechen() { if let Ok(c) = Connection::system().await { let _ = c.call_method(Some(BUS), PFAD, Some(SCHNITTSTELLE), "Abbrechen", &()).await; } }

/// Befehle von aussen an das offene Fenster
#[derive(Clone, Debug, PartialEq)]
pub enum Ruf { Zeigen, Updates, App(String), Suche(String), Datei(String), Entfernen(String) }
impl Ruf {
    /// `suisoftware [--updates | --app <id> | --suche <text> | --entfernen <starter> | appstream:<id> | <Paketdatei>]`
    pub fn aus(args: &[String]) -> Ruf {
        let w = |i: usize| args.get(i).map(|s| kern::text::zeile(s, 200)).filter(|s| !s.is_empty());
        match args.first().map(String::as_str) {
            Some("--updates") => Ruf::Updates,
            Some("--app") => w(1).map_or(Ruf::Zeigen, Ruf::App),
            Some("--suche") => w(1).map_or(Ruf::Zeigen, Ruf::Suche),
            Some("--entfernen") => w(1).map_or(Ruf::Zeigen, Ruf::Entfernen),
            Some(a) if kern::datei::ort(a).is_some() => kern::datei::ort(a).map_or(Ruf::Zeigen, Ruf::Datei),
            Some(a) => a.strip_prefix("appstream:").map(|r| r.trim_start_matches('/').split(['?', '#']).next().unwrap_or("").to_string()).filter(|r| !r.is_empty()).map_or(Ruf::Zeigen, |r| Ruf::App(kern::text::zeile(&r, 200))),
            None => Ruf::Zeigen,
        }
    }
    fn text(&self) -> (&'static str, &str) { match self { Ruf::Zeigen => ("zeigen", ""), Ruf::Updates => ("updates", ""), Ruf::App(a) => ("app", a), Ruf::Suche(s) => ("suche", s), Ruf::Datei(p) => ("datei", p), Ruf::Entfernen(i) => ("entfernen", i) } }
}
const NAME: &str = "org.suissetux.Software.Fenster";
const ORT: &str = "/org/suissetux/Software/Fenster";
static EMPFANG: Mutex<Option<mpsc::UnboundedReceiver<Ruf>>> = Mutex::new(None);
struct Fenster(mpsc::UnboundedSender<Ruf>);
#[zbus::interface(name = "org.suissetux.Software.Fenster1")]
impl Fenster {
    async fn rufen(&self, was: &str, wert: &str) {
        if was == "datei" { let _ = self.0.unbounded_send(kern::datei::ort(wert).map_or(Ruf::Zeigen, Ruf::Datei)); return }
        let wert = kern::text::zeile(wert, 200);
        let r = match was { "updates" => Ruf::Updates, "app" => Ruf::App(wert), "suche" => Ruf::Suche(wert), "entfernen" => Ruf::Entfernen(wert), _ => Ruf::Zeigen };
        let _ = self.0.unbounded_send(r);
    }
}
pub fn rufe() -> impl Stream<Item = Ruf> {
    match EMPFANG.lock().unwrap_or_else(|e| e.into_inner()).take() { Some(r) => r.boxed(), None => iced::futures::stream::pending().boxed() }
}
/// Meldet dieses Fenster an oder reicht den Ruf an das laufende weiter. `false`: Ein anderes hat übernommen.
pub fn erstes(r: &Ruf) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    let r = r.clone();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { let _ = tx.send(true); return };
        rt.block_on(async move {
            let (sender, empfang) = mpsc::unbounded();
            let bau = async { zbus::connection::Builder::session().serve_at(ORT, Fenster(sender)).build().await };
            let Ok(c) = bau.await else { let _ = tx.send(true); return };
            for _ in 0..3 {
                let frei = c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE).await;
                if !matches!(frei, Err(zbus::Error::NameTaken)) {
                    *EMPFANG.lock().unwrap_or_else(|e| e.into_inner()) = Some(empfang);
                    let _ = tx.send(true);
                    return std::future::pending().await;
                }
                let (w, t) = r.text();
                if c.call_method(Some(NAME), ORT, Some("org.suissetux.Software.Fenster1"), "Rufen", &(w, t)).await.is_ok() { let _ = tx.send(false); return }
            }
            let _ = tx.send(false);
        });
    });
    rx.recv().unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(v: &[&str]) -> Ruf { Ruf::aus(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()) }
    #[test]
    fn argumente() {
        assert_eq!(r(&[]), Ruf::Zeigen);
        assert_eq!(r(&["--updates"]), Ruf::Updates);
        assert_eq!(r(&["appstream://org.kde.krita.desktop?x"]), Ruf::App("org.kde.krita.desktop".into()));
        assert_eq!(r(&["appstream:"]), Ruf::Zeigen);
        assert_eq!(r(&["file:///home/a/x%20y.flatpakref"]), Ruf::Datei("/home/a/x y.flatpakref".into()));
        assert_eq!(r(&["/a/b.deb"]), Ruf::Datei("/a/b.deb".into()));
        assert_eq!(r(&["http://boese.ch/x.deb"]), Ruf::Zeigen);
        assert_eq!((r(&["--entfernen", "vlc"]), r(&["--entfernen"])), (Ruf::Entfernen("vlc".into()), Ruf::Zeigen));
        assert_eq!(r(&["--app"]), Ruf::Zeigen);
        assert_eq!(r(&["--unsinn"]), Ruf::Zeigen);
    }
}
