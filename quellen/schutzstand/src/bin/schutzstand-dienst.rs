// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `schutzstand-dienst`: liest als root, was sonst niemand sehen darf: wie viele AppArmor-Profile gelten, welche Programme dem Kernel
//! beim Öffnen von Dateien zusehen, und wie alt Virenlisten sind. Startet über D-Bus, endet nach 30 Sekunden Ruhe.
//! Eine einzige Methode ohne Angaben: keine Pfade, keine Befehle, nichts wird geschrieben. Ob jemand darf, entscheidet polkit (nur die aktive Sitzung vor Ort).
#![forbid(unsafe_code)]
use schutzstand::{Wurzel, bus::{BUS, PFAD, RECHT, jetzt}, liste::Liste, roh::{self, Roh}};
use std::{collections::HashMap, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering::SeqCst}}, time::{Duration, Instant}};
use zbus::{Connection, fdo, message::Header, zvariant::Value};

const RUHE: Duration = Duration::from_secs(30);
/// So lange gilt eine Antwort von polkit für denselben Absender
const GILT: Duration = Duration::from_secs(5);
/// So lange gilt ein Ergebnis: Auch wer ständig fragt, lässt den Dienst nicht ständig suchen
const FRISCH: Duration = Duration::from_millis(400);
struct Stand { offen: AtomicU32, zuletzt: Mutex<Instant>, erlaubt: Mutex<HashMap<String, Instant>>, ergebnis: tokio::sync::Mutex<Option<(Instant, Roh)>> }
struct Anfrage(Arc<Stand>);
impl Anfrage { fn neu(s: &Arc<Stand>) -> Self { s.offen.fetch_add(1, SeqCst); Self(s.clone()) } }
impl Drop for Anfrage { fn drop(&mut self) { *sperre(&self.0.zuletzt) = Instant::now(); self.0.offen.fetch_sub(1, SeqCst); } }
fn sperre<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

struct Dienst(Arc<Stand>);
impl Dienst {
    async fn pruefen(&self, kopf: &Header<'_>, c: &Connection) -> fdo::Result<()> {
        let nein = || fdo::Error::AccessDenied("nur für die aktive Sitzung".into()); let wer = kopf.sender().ok_or_else(nein)?.to_string();
        { let mut e = sperre(&self.0.erlaubt); e.retain(|_, t| t.elapsed() < GILT); if e.contains_key(&wer) { return Ok(()) } }
        let wen = ("system-bus-name", HashMap::from([("name", Value::from(wer.as_str()))])); let leer: HashMap<&str, &str> = HashMap::new();
        let r = c.call_method(Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "CheckAuthorization", &(wen, RECHT, leer, 0u32, "")).await.map_err(|_| nein())?;
        let (ja, _, _): (bool, bool, HashMap<String, String>) = r.body().deserialize().map_err(|_| nein())?; if !ja { return Err(nein()) } sperre(&self.0.erlaubt).insert(wer, Instant::now()); Ok(())
    }
}
#[zbus::interface(name = "org.suissetux.Schutzstand1")]
impl Dienst {
    async fn lesen(&self, #[zbus(header)] kopf: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<Roh> {
        let _a = Anfrage::neu(&self.0); self.pruefen(&kopf, c).await?;
        // Wer währenddessen fragt, wartet und bekommt dasselbe Ergebnis
        let mut e = self.0.ergebnis.lock().await; if let Some((z, r)) = &*e && z.elapsed() < FRISCH { return Ok(r.clone()) }
        let r = tokio::task::spawn_blocking(|| { let w = Wurzel::default(); roh::alles(&w, &Liste::laden(&w), jetzt()) }).await.map_err(|_| fdo::Error::Failed("Lesen".into()))?; *e = Some((Instant::now(), r.clone())); Ok(r)
    }
}

fn main() {
    if std::env::args().len() > 1 { eprintln!("schutzstand-dienst: startet über D-Bus und nimmt keine Angaben an"); std::process::exit(2) }
    let r = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(zbus::Error::from).and_then(|l| l.block_on(laufen())); if let Err(e) = r { eprintln!("schutzstand-dienst: {e}"); std::process::exit(1) }
}
async fn laufen() -> zbus::Result<()> {
    let s = Arc::new(Stand { offen: AtomicU32::new(0), zuletzt: Mutex::new(Instant::now()), erlaubt: Mutex::default(), ergebnis: tokio::sync::Mutex::new(None) });
    let c = zbus::connection::Builder::system()?.serve_at(PFAD, Dienst(s.clone()))?.name(BUS)?.build().await?;
    let ruhig = |d: Duration| s.offen.load(SeqCst) == 0 && sperre(&s.zuletzt).elapsed() >= d;
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await; if !ruhig(RUHE) { continue }
        // Zuerst den Namen abgeben: Eine Anfrage, die gerade noch kam, wird beantwortet; die nächste startet den Dienst neu
        c.release_name(BUS).await?; tokio::time::sleep(Duration::from_millis(300)).await; while !ruhig(Duration::from_millis(200)) { tokio::time::sleep(Duration::from_millis(100)).await } return Ok(())
    }
}
