// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bluetooth über BlueZ: suchen, koppeln (mit Vergleich der Zahl), verbinden, vergessen
use super::*;
use std::{sync::OnceLock, time::Instant};
use tokio::sync::oneshot;
use zbus::zvariant::OwnedObjectPath;
const BZ: &str = "org.bluez"; const AGENT: &str = "/org/suissetux/Einstellungen/Bluetooth";
type Baum = HashMap<OwnedObjectPath, HashMap<String, Werte>>;
async fn baum(c: &Connection) -> Result<Baum, Fehler> { if !gibt_es(c, BZ).await { return Ok(Baum::new()) } Ok(c.call_method(Some(BZ), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await?.body().deserialize()?) }
/// Solange die Seite offen ist, soll gesucht werden. BlueZ beendet jede Suche, sobald Bluetooth ausgeht oder der Dienst neu startet, und beginnt sie nie von selbst wieder.
/// Darum steht hier der Wunsch, und jedes Lesen der Seite prüft, ob die Suche neu anzustossen ist.
struct Suche { wunsch: bool, an: bool, zuletzt: Option<Instant> }
static SUCHE: Mutex<Suche> = Mutex::new(Suche { wunsch: false, an: false, zuletzt: None });
fn suche() -> std::sync::MutexGuard<'static, Suche> { SUCHE.lock().unwrap_or_else(|e| e.into_inner()) }
impl Suche {
    /// `sucht` kann auch von einem anderen Programm kommen (KDE Connect) und genügt darum nicht als Beleg für die eigene Suche
    fn faellig(&mut self, an: bool, sucht: bool, jetzt: Instant) -> bool {
        let neu = an && !self.an; self.an = an; let ja = self.wunsch && an && (neu || self.zuletzt.is_none_or(|z| jetzt.saturating_duration_since(z) >= Duration::from_secs(if sucht { 30 } else { 3 }))); if ja { self.zuletzt = Some(jetzt) } ja
    }
}
pub async fn lesen() -> Result<Bluetooth, Fehler> {
    let mut b = Bluetooth::default();
    for (p, o) in baum(systembus().await?).await? {
        if let Some(a) = o.get("org.bluez.Adapter1") { b.da = true; b.an |= wert(a, "Powered").unwrap_or(false); b.sucht |= wert(a, "Discovering").unwrap_or(false) }
        if let Some(g) = o.get("org.bluez.Device1") {
            let name: Option<String> = wert(g, "Name"); let gekoppelt = wert(g, "Paired").unwrap_or(false);
            // Fremde Geräte ohne Namen sind nur Rauschen
            if !gekoppelt && name.is_none() { continue }
            let name = wert(g, "Alias").or(name).unwrap_or_default(); let (icon, dienste) = (wert::<String>(g, "Icon").unwrap_or_default(), wert::<Vec<String>>(g, "UUIDs").unwrap_or_default());
            let art = kern::btart::art(&kern::btart::Angaben { icon: &icon, klasse: wert(g, "Class").unwrap_or(0), erscheinung: wert(g, "Appearance").unwrap_or(0), dienste: &dienste, name: &name });
            b.geraete.push(BtGeraet { pfad: p.to_string(), name, art, gekoppelt, verbunden: wert(g, "Connected").unwrap_or(false), akku: o.get("org.bluez.Battery1").and_then(|a| wert(a, "Percentage")) })
        }
    }
    if suche().faellig(b.an, b.sucht, Instant::now()) { tokio::spawn(anstossen()); }
    // Feste Reihenfolge: Beim Trennen darf keine Zeile unter dem Mauszeiger wegspringen
    b.geraete.sort_by(|a, b| b.gekoppelt.cmp(&a.gekoppelt).then_with(|| (&a.name, &a.pfad).cmp(&(&b.name, &b.pfad)))); Ok(b)
}
/// Nur ob Bluetooth an ist, ohne eine Suche anzustossen; `None`: Dieser PC hat keines
pub async fn stand(c: &Connection) -> Option<bool> { baum(c).await.ok()?.into_values().filter_map(|o| o.get("org.bluez.Adapter1").map(|a| wert(a, "Powered").unwrap_or(false))).reduce(|a, b| a || b) }
async fn adapter(c: &Connection) -> Result<Vec<String>, Fehler> { Ok(baum(c).await?.into_iter().filter(|(_, o)| o.contains_key("org.bluez.Adapter1")).map(|(p, _)| p.to_string()).collect()) }
/// Gleich nach dem Ausschalten ist der Empfänger noch beschäftigt und lehnt ab, darum mehrere Versuche
pub async fn an(an: bool) -> Result<(), Fehler> {
    if an { kern::funk::bluetooth_frei() } let c = systembus().await?;
    for p in adapter(c).await? { let mut n = 0; while let Err(e) = setzen(c, BZ, &p, "org.bluez.Adapter1", "Powered", an.into()).await { n += 1; if n > 12 { return Err(e) } tokio::time::sleep(Duration::from_millis(300)).await } } Ok(())
}
pub async fn suchen(an: bool) -> Result<(), Fehler> { { let mut s = suche(); s.wunsch = an; s.zuletzt = an.then(Instant::now) } if an { anstossen().await } else { let c = systembus().await?; for p in adapter(c).await? { let _ = c.call_method(Some(BZ), p.as_str(), Some("org.bluez.Adapter1"), "StopDiscovery", &()).await; } } Ok(()) }
/// Suche beginnen; läuft die eigene schon, sagt BlueZ „InProgress“, und alles ist gut
async fn anstossen() {
    let Ok(c) = systembus().await else { return };
    for n in 0..6 {
        if n > 0 { tokio::time::sleep(Duration::from_millis(400)).await } if !suche().wunsch { return } let Ok(v) = adapter(c).await else { continue }; let mut gut = !v.is_empty();
        for p in v { if let Err(e) = c.call_method(Some(BZ), p.as_str(), Some("org.bluez.Adapter1"), "StartDiscovery", &()).await && !matches!(&e, zbus::Error::MethodError(n, ..) if n.as_str() == "org.bluez.Error.InProgress") { gut = false; if n == 5 { eprintln!("Bluetooth-Suche: {e}") } } }
        if gut { return }
    }
}
async fn geraet(p: &str, was: &str, frist: u64) -> Result<(), Fehler> { tokio::time::timeout(Duration::from_secs(frist), systembus().await?.call_method(Some(BZ), p, Some("org.bluez.Device1"), was, &())).await??; Ok(()) }
pub async fn verbinden(p: &str, an: bool) -> Result<(), Fehler> { geraet(p, if an { "Connect" } else { "Disconnect" }, 40).await }
pub async fn weg(p: &str) -> Result<(), Fehler> { let c = systembus().await?; for a in adapter(c).await? { if p.starts_with(&format!("{a}/")) { c.call_method(Some(BZ), a.as_str(), Some("org.bluez.Adapter1"), "RemoveDevice", &(zbus::zvariant::ObjectPath::try_from(p)?,)).await?; } } Ok(()) }

static FRAGE: Mutex<Option<oneshot::Sender<bool>>> = Mutex::new(None);
pub fn antwort(ja: bool) { if let Some(f) = FRAGE.lock().unwrap_or_else(|e| e.into_inner()).take() { let _ = f.send(ja); } }
struct Agent;
#[derive(Debug, zbus::DBusError)] #[zbus(prefix = "org.bluez.Error")] enum BtFehler { #[zbus(error)] ZBus(zbus::Error), Rejected(String), Canceled(String) }
async fn fragen(p: &OwnedObjectPath, code: Option<String>) -> Result<(), BtFehler> {
    let name = match systembus().await { Ok(c) => alle_werte(c, BZ, p.as_str(), "org.bluez.Device1").await.ok().and_then(|w| wert(&w, "Alias")), Err(_) => None }.unwrap_or_else(|| "Bluetooth".into());
    let (tx, rx) = oneshot::channel(); *FRAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx); melden(Ereignis::BtFrage { name, code });
    match tokio::time::timeout(Duration::from_secs(45), rx).await { Ok(Ok(true)) => Ok(()), Ok(_) => Err(BtFehler::Rejected("nein".into())), Err(_) => { melden(Ereignis::BtFertig); Err(BtFehler::Canceled("zu spät".into())) } }
}
#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    async fn release(&self) {}
    async fn request_confirmation(&self, device: OwnedObjectPath, passkey: u32) -> Result<(), BtFehler> { fragen(&device, Some(format!("{passkey:06}"))).await }
    async fn request_authorization(&self, device: OwnedObjectPath) -> Result<(), BtFehler> { fragen(&device, None).await }
    async fn authorize_service(&self, device: OwnedObjectPath, _uuid: String) -> Result<(), BtFehler> { fragen(&device, None).await }
    /// Tastaturen: Die Zahl wird auf dem Gerät eingetippt, hier nur gezeigt
    async fn display_passkey(&self, device: OwnedObjectPath, passkey: u32, entered: u16) { if entered == 0 { zeigen(device, format!("{passkey:06}")).await } }
    async fn display_pin_code(&self, device: OwnedObjectPath, pincode: String) -> Result<(), BtFehler> { zeigen(device, pincode).await; Ok(()) }
    async fn cancel(&self) { antwort(false); melden(Ereignis::BtFertig) }
}
/// Hier wartet BlueZ nicht auf unsere Antwort. Ein Nein muss das Koppeln darum selbst beenden.
async fn zeigen(p: OwnedObjectPath, code: String) { tokio::spawn(async move { if fragen(&p, Some(code)).await.is_err() { let _ = geraet(&p, "CancelPairing", 5).await; } }); }
static ANGEMELDET: OnceLock<()> = OnceLock::new();
pub async fn koppeln(p: &str) -> Result<(), Fehler> {
    let c = systembus().await?; let a = zbus::zvariant::ObjectPath::try_from(AGENT)?;
    if ANGEMELDET.get().is_none() { c.object_server().at(AGENT, Agent).await?; let _ = ANGEMELDET.set(()); }
    // Schon angemeldet ist recht (BlueZ kann inzwischen neu gestartet sein, darum jedes Mal)
    let _ = c.call_method(Some(BZ), "/org/bluez", Some("org.bluez.AgentManager1"), "RegisterAgent", &(&a, "KeyboardDisplay")).await;
    let r = geraet(p, "Pair", 60).await; if r.as_ref().is_err_and(|e| e.is::<tokio::time::error::Elapsed>()) { let _ = geraet(p, "CancelPairing", 5).await; } melden(Ereignis::BtFertig); let _ = c.call_method(Some(BZ), "/org/bluez", Some("org.bluez.AgentManager1"), "UnregisterAgent", &(&a,)).await; r?;
    // Vertraute Geräte verbinden sich später von selbst
    setzen(c, BZ, p, "org.bluez.Device1", "Trusted", true.into()).await?; let _ = verbinden(p, true).await; Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn suche_beginnt_wieder() {
        let t = Instant::now(); let s = |n| t + Duration::from_secs(n); let mut x = Suche { wunsch: true, an: true, zuletzt: Some(t) };
        assert!(!x.faellig(true, true, s(1))); assert!(!x.faellig(false, false, s(5))); assert!(x.faellig(true, false, s(6)), "nach dem Einschalten"); assert!(!x.faellig(true, true, s(7)));
        assert!(!x.faellig(false, false, s(8)) && x.faellig(true, true, s(9)), "auch wenn ein anderes Programm schon sucht"); assert!(x.faellig(true, false, s(13)), "von aussen beendet");
        x.wunsch = false; assert!(!x.faellig(false, false, s(20)) && !x.faellig(true, false, s(30)), "Seite verlassen");
    }
}
