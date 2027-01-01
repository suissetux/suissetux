// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Infobereich: StatusNotifierWatcher und Anzeige in einem, dazu Menüs nach com.canonical.dbusmenu
use super::*;
use crate::daten::{Info, MenuePunkt};
use futures_lite::StreamExt;
use std::sync::{Arc, Mutex};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Structure, Value};
const WN: &str = "org.kde.StatusNotifierWatcher"; const WP: &str = "/StatusNotifierWatcher"; const EINTRAG: &str = "org.kde.StatusNotifierItem";

#[derive(Default)] struct Liste { eintraege: Vec<String>, menues: HashMap<String, String> }
struct Waechter { l: Arc<Mutex<Liste>>, tx: mpsc::UnboundedSender<()> }
#[derive(Clone)] pub struct Griff { l: Arc<Mutex<Liste>> }

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Waechter {
    async fn register_status_notifier_item(&self, service: String, #[zbus(header)] h: zbus::message::Header<'_>, #[zbus(signal_emitter)] e: zbus::object_server::SignalEmitter<'_>) {
        // Manche nennen nur den Pfad, andere nur den Namen
        let von = h.sender().map(|s| s.to_string()).unwrap_or_default(); let id = if service.starts_with('/') { format!("{von}{service}") } else { format!("{service}/StatusNotifierItem") };
        { let mut l = self.l.lock().unwrap(); if l.eintraege.contains(&id) || l.eintraege.len() > 40 { return } l.eintraege.push(id.clone()); }
        let _ = Self::status_notifier_item_registered(&e, &id).await; let _ = self.tx.send(());
    }
    fn register_status_notifier_host(&self, _service: String) {}
    #[zbus(property)] fn registered_status_notifier_items(&self) -> Vec<String> { self.l.lock().unwrap().eintraege.clone() }
    #[zbus(property)] fn is_status_notifier_host_registered(&self) -> bool { true }
    #[zbus(property)] fn protocol_version(&self) -> i32 { 0 }
    #[zbus(signal)] async fn status_notifier_item_registered(e: &zbus::object_server::SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
    #[zbus(signal)] async fn status_notifier_item_unregistered(e: &zbus::object_server::SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
    #[zbus(signal)] async fn status_notifier_host_registered(e: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
}
fn teile(id: &str) -> (&str, &str) { id.find('/').map(|i| (&id[..i], &id[i..])).unwrap_or((id, "/StatusNotifierItem")) }
/// Bild in passender Grösse aus ARGB (Netzreihenfolge) nach RGBA
fn bild(v: Option<&OwnedValue>) -> Option<(u32, u32, Vec<u8>)> {
    let l = <Vec<(i32, i32, Vec<u8>)>>::try_from(v?.try_clone().ok()?).ok()?; let (b, h, mut d) = l.iter().filter(|b| b.0 >= 22).min_by_key(|b| b.0).or_else(|| l.iter().max_by_key(|b| b.0))?.clone();
    if b <= 0 || h <= 0 || d.len() != (b as usize) * (h as usize) * 4 { return None } for p in d.chunks_exact_mut(4) { p.rotate_left(1) } Some((b as u32, h as u32, d))
}
async fn lesen(c: &Connection, l: &Arc<Mutex<Liste>>) -> Vec<Info> {
    let e = l.lock().unwrap().eintraege.clone(); let mut v = vec![];
    for id in e {
        let (n, p) = teile(&id); let Ok(w) = alle_werte(c, n, p, EINTRAG).await else { continue }; let s = |k: &str| wert::<String>(&w, k).unwrap_or_default(); if s("Status") == "Passive" { continue }
        let ruft = s("Status") == "NeedsAttention"; let mut symbol = if ruft { s("AttentionIconName") } else { String::new() }; if symbol.is_empty() { symbol = s("IconName") }
        let menue = wert::<OwnedObjectPath>(&w, "Menu").map(|p| p.to_string()).filter(|p| p.len() > 1 && p != "/NO_DBUSMENU"); if let Some(m) = &menue { l.lock().unwrap().menues.insert(id.clone(), m.clone()); }
        let mut titel = w.get("ToolTip").and_then(|t| t.try_clone().ok()).and_then(|t| Structure::try_from(t).ok()).and_then(|t| t.fields().get(2).and_then(|f| String::try_from(f.try_clone().ok()?).ok())).unwrap_or_default(); if titel.is_empty() { titel = s("Title") } if titel.is_empty() { titel = s("Id") }
        v.push(Info { bild: if symbol.is_empty() { bild(w.get("IconPixmap")).map(Arc::new) } else { None }, id, titel: super::mitteilungen::ohne_auszeichnung(&titel), symbol, ordner: s("IconThemePath"), nur_menue: wert::<bool>(&w, "ItemIsMenu").unwrap_or(false) && menue.is_some() });
    }
    v
}
pub async fn beginnen(c: &Connection, ev: Ev) -> Result<Griff, Fehler> {
    let l: Arc<Mutex<Liste>> = Default::default(); let (tx, rx) = mpsc::unbounded_channel();
    c.object_server().at(WP, Waechter { l: l.clone(), tx: tx.clone() }).await?; c.request_name_with_flags(WN, zbus::fdo::RequestNameFlags::ReplaceExisting | zbus::fdo::RequestNameFlags::AllowReplacement).await?;
    c.request_name(format!("org.kde.StatusNotifierHost-{}", std::process::id())).await?; if let Ok(e) = zbus::object_server::SignalEmitter::new(c, WP) { let _ = Waechter::status_notifier_host_registered(&e).await; }
    // Beendete Apps austragen
    let (c2, l2) = (c.clone(), l.clone());
    tokio::spawn(async move { let Ok(mut s) = zbus::MessageStream::for_match_rule("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg2=''", &c2, Some(256)).await else { return };
        while let Some(Ok(m)) = s.next().await { let Ok((n, _, _)) = m.body().deserialize::<(String, String, String)>() else { continue }; let weg: Vec<String> = { let mut l = l2.lock().unwrap(); let (a, b) = std::mem::take(&mut l.eintraege).into_iter().partition(|e| teile(e).0 == n); l.eintraege = b; for x in &a { l.menues.remove(x); } a };
            for w in &weg { if let Ok(e) = zbus::object_server::SignalEmitter::new(&c2, WP) { let _ = Waechter::status_notifier_item_unregistered(&e, w).await; } } if !weg.is_empty() { let _ = tx.send(()); } } });
    let (c2, l2) = (c.clone(), l.clone());
    tokio::spawn(async move { protokoll("Infobereich", beobachten(&c2, &["type='signal',interface='org.kde.StatusNotifierItem'"], Some(rx), || { let (c, l, ev) = (c2.clone(), l2.clone(), ev.clone()); async move { let _ = ev.send(Ereignis::Infobereich(lesen(&c, &l).await)); } }).await) });
    Ok(Griff { l })
}
type Knoten = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
fn punkt(k: Knoten, tiefe: u8) -> Option<MenuePunkt> {
    let (id, w, kinder) = k; if wert::<bool>(&w, "visible") == Some(false) { return None }
    let text = wert::<String>(&w, "label").unwrap_or_default(); let text = text.replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_");
    let haken = matches!(wert::<String>(&w, "toggle-type").as_deref(), Some("checkmark" | "radio")).then(|| wert::<i32>(&w, "toggle-state") == Some(1));
    Some(MenuePunkt { id, text, aktiv: wert::<bool>(&w, "enabled").unwrap_or(true), trenner: wert::<String>(&w, "type").as_deref() == Some("separator"), haken, unter: if tiefe > 5 { vec![] } else { kinder.into_iter().filter_map(|k| Knoten::try_from(Structure::try_from(k).ok()?).ok()).filter_map(|k| punkt(k, tiefe + 1)).collect() } })
}
impl Griff {
    pub async fn tun(&self, c: &Connection, b: Befehl, ev: &Ev) -> Result<(), Fehler> {
        const M: &str = "com.canonical.dbusmenu"; let menue = |id: &str| self.l.lock().unwrap().menues.get(id).cloned(); let zeit = 0u32;
        match b {
            Befehl::InfoKlick(id, x, y) => { let (n, p) = teile(&id); if c.call_method(Some(n), p, Some(EINTRAG), "Activate", &(x, y)).await.is_err() { Box::pin(self.tun(c, Befehl::InfoMenue(id), ev)).await? } }
            Befehl::InfoMitte(id, x, y) => { let (n, p) = teile(&id); let _ = c.call_method(Some(n), p, Some(EINTRAG), "SecondaryActivate", &(x, y)).await; }
            Befehl::InfoRad(id, d) => { let (n, p) = teile(&id); let _ = c.call_method(Some(n), p, Some(EINTRAG), "Scroll", &(d, "vertical")).await; }
            Befehl::InfoMenue(id) => { let Some(m) = menue(&id) else { let (n, p) = teile(&id); let _ = c.call_method(Some(n), p, Some(EINTRAG), "ContextMenu", &(0i32, 0i32)).await; return Ok(()) }; let n = teile(&id).0;
                let _ = tokio::time::timeout(Duration::from_millis(600), c.call_method(Some(n), m.as_str(), Some(M), "AboutToShow", &(0i32,))).await;
                let a = tokio::time::timeout(Duration::from_secs(4), c.call_method(Some(n), m.as_str(), Some(M), "GetLayout", &(0i32, -1i32, Vec::<&str>::new()))).await??; let (_, k): (u32, Knoten) = a.body().deserialize()?;
                let _ = ev.send(Ereignis::InfoMenue(id, punkt(k, 0).map(|p| p.unter).unwrap_or_default())); }
            Befehl::InfoPunkt(id, i) => if let Some(m) = menue(&id) { c.call_method(Some(teile(&id).0), m.as_str(), Some(M), "Event", &(i, "clicked", Value::from(0i32), zeit)).await?; },
            _ => {}
        } Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn adresse() { assert_eq!(teile(":1.5/StatusNotifierItem"), (":1.5", "/StatusNotifierItem")); assert_eq!(teile("org.x"), ("org.x", "/StatusNotifierItem")); }
    #[test] fn menuepunkt() { let w = |v: Value<'static>| OwnedValue::try_from(v).unwrap(); let p = punkt((3, HashMap::from([("label".into(), w("_Datei __x".into())), ("enabled".into(), w(false.into())), ("toggle-type".into(), w("checkmark".into())), ("toggle-state".into(), w(1i32.into()))]), vec![]), 0).unwrap(); assert_eq!((p.text.as_str(), p.aktiv, p.haken), ("Datei _x", false, Some(true))); }
}
