// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bluetooth über BlueZ
use super::*;
use crate::daten::{Bluetooth, BtGeraet};
use zbus::zvariant::OwnedObjectPath;
const BZ: &str = "org.bluez";
type Baum = HashMap<OwnedObjectPath, HashMap<String, Werte>>;

async fn baum(c: &Connection) -> Result<Baum, Fehler> {
    // Dienst nur fragen, wenn er läuft; sonst würde D-Bus ihn auf Rechnern ohne Bluetooth starten
    let da: bool = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(BZ,)).await?.body().deserialize()?; if !da { return Ok(Baum::new()) }
    Ok(c.call_method(Some(BZ), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await?.body().deserialize()?)
}
async fn lesen(c: &Connection) -> Result<Bluetooth, Fehler> {
    let mut b = Bluetooth::default();
    for (p, o) in baum(c).await? {
        if let Some(a) = o.get("org.bluez.Adapter1") { b.da = true; b.an |= wert(a, "Powered").unwrap_or(false) }
        if let Some(g) = o.get("org.bluez.Device1") && wert::<bool>(g, "Paired").unwrap_or(false) { let name: String = wert(g, "Alias").unwrap_or_default(); let (icon, dienste) = (wert::<String>(g, "Icon").unwrap_or_default(), wert::<Vec<String>>(g, "UUIDs").unwrap_or_default()); let art = kern::btart::art(&kern::btart::Angaben { icon: &icon, klasse: wert(g, "Class").unwrap_or(0), erscheinung: wert(g, "Appearance").unwrap_or(0), dienste: &dienste, name: &name });
            b.geraete.push(BtGeraet { pfad: p.to_string(), name, art, verbunden: wert(g, "Connected").unwrap_or(false), akku: o.get("org.bluez.Battery1").and_then(|a| wert(a, "Percentage")) }) }
    }
    b.geraete.sort_by(|a, b| b.verbunden.cmp(&a.verbunden).then_with(|| a.name.cmp(&b.name))); Ok(b)
}
/// Gleich nach dem Ausschalten ist der Empfänger noch beschäftigt und lehnt ab, darum mehrere Versuche
pub async fn an(c: &Connection, an: bool) -> Result<(), Fehler> {
    if an { kern::funk::bluetooth_frei() }
    for (p, o) in baum(c).await? { if o.contains_key("org.bluez.Adapter1") { let mut n = 0; while let Err(e) = setzen(c, BZ, p.as_str(), "org.bluez.Adapter1", "Powered", an.into()).await { n += 1; if n > 12 { return Err(e) } tokio::time::sleep(Duration::from_millis(300)).await } } } Ok(())
}
pub async fn laufen(c: &Connection, ev: Ev, mut rx: mpsc::UnboundedReceiver<Befehl>) -> Result<(), Fehler> {
    let (atx, arx) = mpsc::unbounded_channel(); let (c2, e2) = (c.clone(), ev.clone());
    tokio::spawn(async move { while let Some(b) = rx.recv().await {
        let r = match b { Befehl::BluetoothAn(v) => an(&c2, v).await, Befehl::BluetoothVerbinden(p, v) => c2.call_method(Some(BZ), p.as_str(), Some("org.bluez.Device1"), if v { "Connect" } else { "Disconnect" }, &()).await.map(|_| ()).map_err(Into::into), _ => Ok(()) };
        if let Err(f) = r { eprintln!("Bluetooth: {f}"); let _ = e2.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } let _ = atx.send(());
    } });
    // BlueZ nennt beim Trennen den Grund; „Timeout“ heisst: ausser Reichweite, leer oder ausgeschaltet
    { let (c, ev) = (c.clone(), ev.clone()); tokio::spawn(async move { use futures_lite::StreamExt; let Ok(mut s) = zbus::MessageStream::for_match_rule("type='signal',sender='org.bluez',interface='org.bluez.Device1',member='Disconnected'", &c, Some(16)).await else { return };
        while let Some(Ok(m)) = s.next().await { if let (Some(p), Ok((g, _))) = (m.header().path().map(|p| p.to_string()), m.body().deserialize::<(String, String)>()) && g.ends_with(".Timeout") { let _ = ev.send(Ereignis::BtVerloren(p)); } } }); }
    beobachten(c, &["type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager'", "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties'", "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'"], Some(arx), || { let (c, ev) = (c.clone(), ev.clone()); async move { let _ = ev.send(Ereignis::Bluetooth(lesen(&c).await.unwrap_or_default())); } }).await
}
