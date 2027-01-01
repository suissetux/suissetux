// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Laufwerke über UDisks einhängen, melden und sicher auswerfen
use super::*;
use crate::daten::{Nachricht, Stick};
use std::{collections::{BTreeMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex as Sperre}, time::Instant};
use kern::{klaenge::Klang, laufwerk::Art, t, tf};
use zbus::zvariant::{OwnedObjectPath, Value};
const U: &str = "org.freedesktop.UDisks2"; const BLOCK: &str = "org.freedesktop.UDisks2.Block"; const DATEIEN: &str = "org.freedesktop.UDisks2.Filesystem"; const TRESOR: &str = "org.freedesktop.UDisks2.Encrypted"; const GERAET: &str = "org.freedesktop.UDisks2.Drive";
type Baum = HashMap<OwnedObjectPath, HashMap<String, Werte>>;
/// Sicher ausgeworfene Geräte, denen der Strom weggenommen wurde: Sie verschwinden dabei von selbst, das ist kein Herausziehen
static AUSGEWORFEN: Sperre<Option<HashSet<String>>> = Sperre::new(None);
fn ausgeworfen(l: &str, dazu: bool) -> bool { let mut a = AUSGEWORFEN.lock().unwrap_or_else(|e| e.into_inner()); let a = a.get_or_insert_default(); if dazu { a.insert(l.into()) } else { a.remove(l) } }

/// Bereiche, die eben ordentlich ausgehängt wurden. Dolphin nimmt dem Laufwerk gleich danach den Strom weg: So nah beisammen kommt der Zustand dazwischen hier nie an, und es sähe nach Herausziehen aus.
static AUSGEHAENGT: Sperre<Option<HashMap<String, Instant>>> = Sperre::new(None);
fn eben_ausgehaengt(bereich: &str) -> bool { AUSGEHAENGT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|a| a.get(bereich)).is_some_and(|z| z.elapsed() < Duration::from_secs(3)) }
/// Lässt sich vom Bereich noch lesen? Nach dem Herausziehen räumt UDisks auch auf; dann gibt es das Gerät (oder das unter einem Tresor) nicht mehr, oder es ist leer.
fn lesbar(sys: &Path, name: &str) -> bool { std::fs::read_to_string(sys.join(name).join("size")).is_ok_and(|g| g.trim().parse::<u64>().is_ok_and(|g| g > 0)) && std::fs::read_dir(sys.join(name).join("slaves")).into_iter().flatten().flatten().all(|e| lesbar(sys, &e.file_name().to_string_lossy())) }
/// Kernname aus dem Pfad bei UDisks: `…/block_devices/dm_2d0` ist `dm-0`
fn kernname(p: &str) -> String { let n = p.rsplit('/').next().unwrap_or(p); let mut t = n.split('_'); let mut s = t.next().unwrap_or("").to_string(); for x in t { match x.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) { Some(b) => { s.push(b as char); s.push_str(&x[2..]) } None => { s.push('_'); s.push_str(x) } } } s }
async fn mithoeren(c: &Connection) -> Result<(), Fehler> {
    use futures_lite::StreamExt; let mut s = zbus::MessageStream::for_match_rule("type='signal',sender='org.freedesktop.UDisks2',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.UDisks2.Filesystem'", c, Some(64)).await?;
    while let Some(m) = s.next().await {
        let Ok(m) = m else { continue }; let Some(p) = m.header().path().map(|p| p.to_string()) else { continue }; let Ok((_, w, _)) = m.body().deserialize::<(String, Werte, Vec<String>)>() else { continue };
        if wert::<Vec<Vec<u8>>>(&w, "MountPoints").is_some_and(|v| v.is_empty()) && lesbar(Path::new("/sys/class/block"), &kernname(&p)) { let mut a = AUSGEHAENGT.lock().unwrap_or_else(|e| e.into_inner()); let a = a.get_or_insert_default(); a.retain(|_, z| z.elapsed() < Duration::from_secs(3)); a.insert(p, Instant::now()); }
    } Ok(())
}

async fn baum(c: &Connection) -> Result<Baum, Fehler> { Ok(c.call_method(Some(U), "/org/freedesktop/UDisks2", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).await?.body().deserialize()?) }
fn pfad(w: &Werte, k: &str) -> Option<String> { wert::<OwnedObjectPath>(w, k).map(|p| p.to_string()).filter(|p| p.len() > 1) }
fn finden<'a>(b: &'a Baum, p: &str) -> Option<&'a HashMap<String, Werte>> { b.iter().find(|(k, _)| k.as_str() == p).map(|x| x.1) }
/// Gerät, auf dem ein Bereich liegt, auch wenn er verschlüsselt ist
fn stamm(b: &Baum, p: &str) -> Option<String> { let mut w = finden(b, p)?.get(BLOCK)?; for _ in 0..4 { match pfad(w, "CryptoBackingDevice") { Some(u) => w = finden(b, &u)?.get(BLOCK)?, None => break } } pfad(w, "Drive") }
fn punkte(o: &HashMap<String, Werte>) -> Vec<PathBuf> { use std::os::unix::ffi::OsStringExt; o.get(DATEIEN).and_then(|f| wert::<Vec<Vec<u8>>>(f, "MountPoints")).unwrap_or_default().into_iter().map(|mut p| { while p.last() == Some(&0) { p.pop(); } std::ffi::OsString::from_vec(p).into() }).collect() }
/// Vom Benutzer eingehängt; alles andere gehört zum System (es kann selbst von einem USB-Laufwerk laufen)
fn frei(p: &Path) -> bool { ["/media", "/run/media", "/mnt"].iter().any(|o| p.starts_with(o)) }

/// Hängt das Laufwerk am USB, am Kartenleser oder an Thunderbolt, oder ist es eine Scheibe? Dann gehört es als Ganzes ausgeworfen.
fn aussen(b: &Baum, l: Option<&str>, art: Art) -> bool { let bus = l.and_then(|l| finden(b, l)).and_then(|o| o.get(GERAET)).and_then(|d| wert::<String>(d, "ConnectionBus")).unwrap_or_default(); l.is_some() && (["usb", "sdio", "ieee1394"].contains(&bus.as_str()) || art != Art::Innen) }
fn art_des_bereichs(b: &Baum, l: Option<&str>, w: &Werte) -> Art {
    let d = l.and_then(|l| finden(b, l)).and_then(|o| o.get(GERAET)); if d.is_some_and(|d| wert::<bool>(d, "Optical") == Some(true)) || l.is_none() && ["iso9660", "udf"].contains(&wert::<String>(w, "IdType").unwrap_or_default().as_str()) { return Art::Scheibe }
    match geraet(w).map(|g| kern::laufwerk::art_von(&g)).unwrap_or_default() { Art::Innen if d.is_some_and(|d| wert::<String>(d, "ConnectionBus").as_deref() == Some("usb")) => Art::Stick, a => a }
}
/// Bereich hinter einem Ordner
async fn bereich(c: &Connection, punkt: &Path) -> Result<String, Fehler> {
    let geraet = kern::orte::geraet(punkt).ok_or("nicht eingehängt")?;
    let v: Vec<OwnedObjectPath> = c.call_method(Some(U), "/org/freedesktop/UDisks2/Manager", Some("org.freedesktop.UDisks2.Manager"), "ResolveDevice", &(HashMap::from([("path", Value::from(geraet.as_str()))]), HashMap::<&str, Value>::new())).await?.body().deserialize()?; Ok(v.first().ok_or("Laufwerk unbekannt")?.to_string())
}
/// Wirft aus und meldet, wie es ausging. Dauert es, weil noch Daten geschrieben werden, steht das sofort da: Genau dann ziehen viele den Stick zu früh ab.
pub async fn auswerfen(c: &Connection, was: Result<String, &Path>, ev: Ev) {
    let b = match baum(c).await { Ok(b) => b, Err(e) => return eprintln!("Auswerfen: {e}") };
    let p = match was { Ok(k) => k, Err(o) => match bereich(c, o).await { Ok(p) => p, Err(e) => return eprintln!("Auswerfen: {e}") } }; let e = alle(&b); let l = stamm(&b, &p);
    let Some((k, e)) = e.get_key_value(&p).or_else(|| e.get_key_value(l.as_ref()?)) else { return eprintln!("Auswerfen: {p} ist nicht mehr da") };
    // Eine Kennung kann das ganze Laufwerk meinen: Dann genügt irgendein Bereich darauf
    let p = if finden(&b, &p).is_some_and(|o| o.contains_key(BLOCK)) { p } else { match b.iter().filter(|(q, o)| (o.contains_key(DATEIEN) || o.contains_key(TRESOR)) && stamm(&b, q.as_str()).as_ref() == Some(&p)).map(|x| x.0.to_string()).min() { Some(p) => p, None => return } };
    let name = e.anzeige(); let meldung = |titel: String, text: &str, klang| Ereignis::Gemeldet(Nachricht { kennung: k.clone(), titel, text: text.into(), symbol: e.art.symbol().into(), klang, aktionen: vec![] });
    let lauf = tun(c, &b, &p, e.aussen); tokio::pin!(lauf);
    let r = tokio::select! { r = &mut lauf => r, _ = tokio::time::sleep(Duration::from_millis(900)), if e.aussen => { let _ = ev.send(meldung(tf("„{}“ wird ausgeworfen …", &name), t("Bitte noch nicht abziehen, es werden noch Daten geschrieben."), None)); lauf.await } };
    let _ = ev.send(match r {
        Ok(()) if e.aussen => meldung(tf("„{}“ kann jetzt entfernt werden.", &name), "", Some(Klang::Entfernt)), Ok(()) => meldung(tf("„{}“ ist ausgehängt.", &name), "", Some(Klang::Entfernt)),
        Err(f) => { eprintln!("Auswerfen: {f}"); let o = e.punkte.clone(); let wer = tokio::task::spawn_blocking(move || benutzt_von(&o)).await.unwrap_or_default();
            let Ereignis::Gemeldet(m) = meldung(tf("„{}“ wird noch benutzt.", &name), "", Some(Klang::Warnung)) else { return };
            Ereignis::Gemeldet(Nachricht { text: if wer.is_empty() { t("Bitte offene Dateien und Fenster dieses Laufwerks schliessen.").into() } else { tf("Offen in: {}. Bitte dort schliessen.", &wer.join(", ")) }, aktionen: vec![(format!("auswerfen:{k}"), t("Nochmals versuchen").into())], ..m }) }
    });
}
/// Programme des Benutzers, die auf dem Laufwerk noch etwas offen haben
fn benutzt_von(punkte: &[PathBuf]) -> Vec<String> {
    let mut v = vec![]; for p in std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).map(|e| e.path()) {
        let auf = |q: PathBuf| std::fs::read_link(q).is_ok_and(|z| punkte.iter().any(|o| z.starts_with(o))); let dateien = std::fs::read_dir(p.join("fd")).into_iter().flatten().flatten().any(|f| auf(f.path()));
        if (dateien || auf(p.join("cwd"))) && let Ok(n) = std::fs::read_to_string(p.join("comm")) { let n = n.trim().to_string(); if !n.is_empty() && !v.contains(&n) { v.push(n) } }
    } v.truncate(4); v
}
async fn tun(c: &Connection, b: &Baum, p: &str, aussen: bool) -> Result<(), Fehler> {
    let ohne = HashMap::<&str, Value>::new; let l = stamm(b, p); let g = l.clone(); let ja = |k: &str| g.as_deref().and_then(|l| finden(b, l)).and_then(|o| o.get(GERAET)).and_then(|d| wert::<bool>(d, k)).unwrap_or(false);
    let auf_geraet: Vec<(String, &HashMap<String, Werte>)> = b.iter().filter(|(q, _)| l.is_some() && stamm(b, q.as_str()) == l).map(|(q, o)| (q.to_string(), o)).collect();
    // Ein Stick kann mehrere Bereiche haben: Erst wenn alle ausgehängt sind, darf er heraus. Auf einem Laufwerk des Systems nur der gewählte.
    let ganz = aussen && auf_geraet.iter().flat_map(|(_, o)| punkte(o)).all(|p| frei(&p));
    let weg: Vec<&str> = if ganz { auf_geraet.iter().filter(|(_, o)| !punkte(o).is_empty()).map(|x| x.0.as_str()).collect() } else { vec![p] };
    // Was nicht der Benutzer selbst eingehängt hat, darf er mit seinem Passwort aushängen
    for q in weg { zbus::Proxy::new(c, U, q, DATEIEN).await?.call_with_flags::<_, _, ()>("Unmount", zbus::proxy::MethodFlags::AllowInteractiveAuth.into(), &(ohne(),)).await?; }
    // Eine geöffnete ISO-Datei: Das gedachte Laufwerk dahinter braucht es nicht mehr. Meist räumt es der Kern schon selbst weg.
    if finden(b, p).is_some_and(|o| o.contains_key("org.freedesktop.UDisks2.Loop")) { let _ = c.call_method(Some(U), p, Some("org.freedesktop.UDisks2.Loop"), "Delete", &(HashMap::from([("auth.no_user_interaction", Value::from(true))]),)).await; }
    let huelle = finden(b, p).and_then(|o| o.get(BLOCK)).and_then(|w| pfad(w, "CryptoBackingDevice"));
    for (q, _) in auf_geraet.iter().filter(|(q, o)| if ganz { o.get(TRESOR).is_some_and(|t| pfad(t, "CleartextDevice").is_some()) } else { huelle.as_ref() == Some(q) }) { c.call_method(Some(U), q.as_str(), Some(TRESOR), "Lock", &(ohne(),)).await?; }
    // Danach den Strom wegnehmen, wenn das Gerät es kann; sonst genügt das Aushängen
    if let Some(l) = l.filter(|_| ganz) && let Some(m) = if ja("CanPowerOff") { Some("PowerOff") } else if ja("Ejectable") { Some("Eject") } else { None } {
        if m == "PowerOff" { ausgeworfen(&l, true); } let r = c.call_method(Some(U), l.as_str(), Some(GERAET), m, &(ohne(),)).await; if r.is_err() { ausgeworfen(&l, false); } protokoll("Auswerfen", r.map(|_| ()).map_err(Into::into))
    } Ok(())
}
/// Gerätedatei eines Bereichs, z. B. `/dev/sdb1`
fn geraet(w: &Werte) -> Option<String> { let mut b: Vec<u8> = wert(w, "Device")?; while b.last() == Some(&0) { b.pop(); } String::from_utf8(b).ok() }
/// Ein Laufwerk: Name (Beschriftung, sonst Modell), eingehängte und noch geschlossene Bereiche. `leer`: Es ist noch nicht eingerichtet
#[derive(Clone, Debug, Default, PartialEq)]
struct Eintrag { name: String, punkte: Vec<PathBuf>, art: Art, aussen: bool, gesperrt: bool, zu: Vec<String>, leer: bool }
impl Eintrag { fn anzeige(&self) -> String { match self.punkte.as_slice() { [p] => kern::orte::anzeigename(p), _ => self.art.benannt(&self.name) } } }
/// Alles, was aussen angesteckt ist (je Laufwerk ein Eintrag), und im Innern jeder Bereich, den der Benutzer eingehängt hat
fn alle(b: &Baum) -> BTreeMap<String, Eintrag> {
    let mut v: BTreeMap<String, (Eintrag, bool)> = BTreeMap::new(); let mut teile: Vec<_> = b.iter().filter(|(_, o)| o.contains_key(BLOCK)).collect(); teile.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    let modell = |l: &str| finden(b, l).and_then(|o| o.get(GERAET)).and_then(|d| wert::<String>(d, "Model")).unwrap_or_default().trim().to_string();
    for (p, o) in &teile {
        let w = &o[BLOCK]; if !(o.contains_key(DATEIEN) || o.contains_key(TRESOR)) || wert::<bool>(w, "HintIgnore") == Some(true) { continue }
        let (l, orte, label) = (stamm(b, p.as_str()), punkte(o), wert::<String>(w, "IdLabel").unwrap_or_default()); let art = art_des_bereichs(b, l.as_deref(), w);
        if !aussen(b, l.as_deref(), art) { let orte: Vec<_> = orte.into_iter().filter(|p| frei(p)).collect(); if !orte.is_empty() && label != "VTOYEFI" { v.insert(p.to_string(), (Eintrag { name: if label.is_empty() { l.map(|l| modell(&l)).unwrap_or_default() } else { label }, punkte: orte, art, ..Default::default() }, true)); } continue }
        let Some(l) = l else { continue }; let e = v.entry(l.clone()).or_insert_with(|| (Eintrag { name: modell(&l), art, aussen: true, ..Default::default() }, false));
        if label == "VTOYEFI" { continue } if !label.is_empty() && !e.1 { e.0.name = label; e.1 = true }
        // Ein geöffneter Tresor steht mit seinem Inhalt da
        if o.get(TRESOR).is_some_and(|t| pfad(t, "CleartextDevice").is_some()) { continue } if orte.is_empty() { e.0.gesperrt |= o.contains_key(TRESOR); if let Some(n) = geraet(w).and_then(|g| g.rsplit('/').next().map(String::from)) { e.0.zu.push(n) } } e.0.punkte.extend(orte);
    }
    // Angesteckt, aber nichts Lesbares darauf: neu, oder von einem anderen System
    for (l, d) in b.iter().filter_map(|(l, o)| Some((l.to_string(), o.get(GERAET)?))) {
        let gross = wert::<u64>(d, "Size").unwrap_or(0) > 0 && wert::<bool>(d, "MediaAvailable") == Some(true) && wert::<bool>(d, "Optical") != Some(true); if !gross || v.contains_key(&l) { continue }
        let auf: Vec<_> = teile.iter().filter(|(_, o)| pfad(&o[BLOCK], "Drive").as_ref() == Some(&l)).map(|x| &x.1[BLOCK]).collect(); let Some(w) = auf.first() else { continue }; let art = art_des_bereichs(b, Some(&l), w);
        if aussen(b, Some(&l), art) && auf.iter().all(|w| wert::<String>(w, "IdUsage").unwrap_or_default().is_empty()) { v.insert(l.clone(), (Eintrag { name: modell(&l), art, aussen: true, leer: true, ..Default::default() }, false)); }
    }
    // Läuft das System selbst davon, ist es kein Laufwerk des Benutzers
    v.into_iter().filter(|(_, u)| u.0.punkte.iter().all(|p| frei(p))).map(|(l, u)| (l, u.0)).collect()
}
/// Was sich geändert hat: neu Eingestecktes und Entferntes (mit: war es noch eingehängt?)
fn wechsel(alt: &BTreeMap<String, Eintrag>, neu: &BTreeMap<String, Eintrag>) -> (Vec<String>, Vec<(String, Eintrag)>) { (neu.keys().filter(|k| !alt.contains_key(*k)).cloned().collect(), alt.iter().filter(|(k, _)| !neu.contains_key(*k)).map(|(k, u)| (k.clone(), u.clone())).collect()) }

#[derive(Default)]
struct Stand { versucht: HashSet<OwnedObjectPath>, usb: Option<BTreeMap<String, Eintrag>>, sticks: Vec<Stick>, inhalt: Vec<(String, String, Vec<PathBuf>)>, sitzung: Option<Connection> }
/// USB-Sticks, Speicherkarten und Scheiben von selbst einhängen. Jedes Laufwerk nur einmal: Was ausgeworfen wurde, bleibt draussen, bis es neu eingesteckt wird.
pub async fn einhaengen(c: &Connection, sitzung: Option<Connection>, ev: Ev) -> Result<(), Fehler> {
    let stand = Arc::new(tokio::sync::Mutex::new(Stand { sitzung, ..Default::default() })); let c2 = c.clone(); tokio::spawn(async move { protokoll("Aushängen", mithoeren(&c2).await) });
    beobachten(c, &["type='signal',sender='org.freedesktop.UDisks2',interface='org.freedesktop.DBus.ObjectManager'", "type='signal',sender='org.freedesktop.UDisks2',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.UDisks2.Filesystem'",
        // Nach dem Entsperren nachholen
        "type='signal',sender='org.freedesktop.login1',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.login1.Session'"], None, || { let (c, s, ev) = (c.clone(), stand.clone(), ev.clone()); async move { let mut s = s.lock().await; protokoll("Laufwerke", neue(&c, &mut s, &ev).await) } }).await
}
async fn neue(c: &Connection, s: &mut Stand, ev: &Ev) -> Result<(), Fehler> {
    let b = baum(c).await?; melden(c, &b, s, ev);
    // Ein offenes „Arbeitsplatz“ in Dolphin frischt sich auf, sobald ein Laufwerk kommt, geht, geöffnet oder ausgehängt wird
    let mut i: Vec<_> = b.iter().filter(|(_, o)| o.contains_key(DATEIEN) || o.contains_key(TRESOR)).map(|(p, o)| (p.to_string(), o.get(BLOCK).and_then(|w| wert::<String>(w, "IdLabel")).unwrap_or_default(), punkte(o))).collect(); i.sort();
    if i != s.inhalt { s.inhalt = i; if let Some(si) = &s.sitzung { let _ = si.emit_signal(None::<&str>, "/", "org.kde.KDirNotify", "FilesAdded", &("arbeitsplatz:/",)).await; } }
    s.versucht.retain(|p| b.get(p).is_some_and(|o| o.contains_key(DATEIEN)));
    // Bei gesperrtem Bildschirm nichts einhängen: Ein fremder Stick könnte Fehler in den Dateisystemen ausnutzen
    if strom::gesperrt(c).await { return Ok(()) }
    for (p, o) in &b {
        let (Some(w), true) = (o.get(BLOCK), o.contains_key(DATEIEN)) else { continue }; if s.versucht.contains(p) { continue }
        let ja = |k: &str| wert::<bool>(w, k).unwrap_or(false); if !ja("HintAuto") || ja("HintIgnore") || ja("HintSystem") || wert::<String>(w, "IdLabel").as_deref() == Some("VTOYEFI") { continue } s.versucht.insert(p.clone());
        if !punkte(o).is_empty() { continue }
        // Ohne Rückfrage: ein Passwortfenster beim Einstecken wäre verwirrend, von Hand geht es in Dolphin
        let (c, p) = (c.clone(), p.clone()); tokio::spawn(async move { protokoll("Einhängen", c.call_method(Some(U), p.as_str(), Some(DATEIEN), "Mount", &(HashMap::from([("auth.no_user_interaction", Value::from(true))]),)).await.map(|_| ()).map_err(Into::into)) });
    } Ok(())
}
/// Beim Abziehen ist das Gerät im Kern schon weg, während UDisks es noch einen Augenblick nennt. Dann gilt, was vorher erkannt war.
fn art_behalten(alt: &BTreeMap<String, Eintrag>, neu: &mut BTreeMap<String, Eintrag>) { for (k, u) in neu.iter_mut().filter(|(_, u)| u.art == Art::Stick) { if let Some(a) = alt.get(k) { u.art = a.art } } }
/// Symbole in der Leiste nachführen und Ein- und Ausstecken melden
fn melden(c: &Connection, b: &Baum, s: &mut Stand, ev: &Ev) {
    let mut neu = alle(b); if let Some(alt) = &s.usb { art_behalten(alt, &mut neu) } let sticks: Vec<Stick> = neu.iter().filter(|(_, u)| !u.leer).map(|(k, u)| Stick { kennung: k.clone(), name: u.anzeige(), art: u.art, aussen: u.aussen, gesperrt: u.gesperrt, orte: u.punkte.iter().map(|p| (kern::orte::anzeigename(p), p.clone())).collect(), zu: u.zu.clone() }).collect(); if sticks != s.sticks { s.sticks = sticks.clone(); let _ = ev.send(Ereignis::Sticks(sticks)); }
    // Gemeldet wird nur, was man ein- und aussteckt. Was beim Anmelden schon steckt, ist keine Neuigkeit.
    let neu: BTreeMap<_, _> = neu.into_iter().filter(|(_, u)| u.aussen).collect(); let Some(alt) = s.usb.replace(neu.clone()) else { return }; let (dazu, weg) = wechsel(&alt, &neu);
    for (l, u) in weg {
        if ausgeworfen(&l, false) { continue } let sauber = u.punkte.iter().all(|p| s.inhalt.iter().any(|(b, _, o)| o.contains(p) && eben_ausgehaengt(b))); let m = Nachricht { kennung: l, symbol: u.art.symbol().into(), ..Default::default() };
        let _ = ev.send(Ereignis::Gemeldet(if sauber { Nachricht { titel: u.art.entfernt(&u.name), klang: Some(Klang::Entfernt), ..m } } else { Nachricht { titel: u.art.zu_frueh().into(), text: tf("„{}“ war noch in Betrieb. Bitte zuerst „Sicher auswerfen“ wählen, sonst können Dateien verloren gehen.", &u.name), klang: Some(Klang::Warnung), ..m } }));
    }
    // Die Beschriftung kommt einen Augenblick nach dem Gerät; ob wirklich nichts darauf ist, zeigt sich erst etwas später
    for l in dazu { let (c, ev) = (c.clone(), ev.clone()); tokio::spawn(async move { for warte in [700, 2600] { tokio::time::sleep(Duration::from_millis(warte)).await; let Ok(b) = baum(&c).await else { return }; let Some(u) = alle(&b).remove(&l) else { return }; if u.leer && warte < 1000 { continue } let p = platte(&b, &l); let _ = ev.send(Ereignis::Gemeldet(eingesteckt(l, &u, p))); return } }); }
}
/// Gerätedatei des ganzen Laufwerks („/dev/sdb“, nicht „/dev/sdb1“)
fn platte(b: &Baum, laufwerk: &str) -> Option<String> { b.values().filter_map(|o| o.get(BLOCK)).filter(|w| pfad(w, "Drive").is_some_and(|d| d.as_str() == laufwerk)).filter_map(geraet).min_by_key(|g| g.len()) }
/// Ein Klick auf die Nachricht führt gleich an den richtigen Ort in Dolphin; ein leeres Laufwerk ist in „Laufwerke“ schon ausgewählt
fn eingesteckt(kennung: String, u: &Eintrag, platte: Option<String>) -> Nachricht {
    let text = if u.leer { t("Noch nicht eingerichtet, oder das Format ist unbekannt.") } else if u.gesperrt && u.punkte.is_empty() { t("Verschlüsselt. Beim Öffnen fragt SuisseTux nach dem Passwort.") } else { "" }; let auf = format!("laufwerk:{kennung}");
    let aktionen = if u.leer { vec![("default".into(), String::new()), (format!("partitionen:{}", platte.unwrap_or_default()), t("Einrichten …").into())] } else { vec![("default".into(), String::new()), (auf, t("Öffnen").into()), (format!("auswerfen:{kennung}"), t("Sicher auswerfen").into())] };
    Nachricht { titel: u.art.eingesteckt(&u.name), text: text.into(), symbol: u.art.symbol().into(), klang: Some(Klang::Eingesteckt), aktionen, kennung }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn w(v: Vec<(&str, Value<'static>)>) -> Werte { v.into_iter().map(|(k, v)| (k.to_string(), v.try_to_owned().unwrap())).collect() }
    fn o(s: &str) -> Value<'static> { Value::from(zbus::zvariant::ObjectPath::try_from(s.to_string()).unwrap()) }
    fn teil(drive: &str, tresor: &str, label: &str, art: &str, ort: &[&str]) -> HashMap<String, Werte> { HashMap::from([(BLOCK.to_string(), w(vec![("Drive", o(drive)), ("CryptoBackingDevice", o(tresor)), ("IdLabel", Value::from(label.to_string()))])), (art.to_string(), w(vec![("MountPoints", Value::from(ort.iter().map(|p| [p.as_bytes(), b"\0"].concat()).collect::<Vec<Vec<u8>>>()))]))]) }
    fn geraet(bus: &str, modell: &str) -> HashMap<String, Werte> { HashMap::from([(GERAET.to_string(), w(vec![("ConnectionBus", Value::from(bus.to_string())), ("Model", Value::from(modell.to_string()))]))]) }
    #[test] fn sauber_ausgehaengt() {
        for (p, n) in [("/org/freedesktop/UDisks2/block_devices/sda1", "sda1"), ("/x/dm_2d0", "dm-0"), ("/x/mmcblk0p1", "mmcblk0p1"), ("/x/a_zz", "a_zz")] { assert_eq!(kernname(p), n) }
        let o = std::env::temp_dir().join(format!("sx-block-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); for (n, g) in [("sda1", "2048\n"), ("karte", "0\n"), ("dm-0", "2000\n"), ("dm-1", "2000\n")] { std::fs::create_dir_all(o.join(n).join("slaves")).unwrap(); std::fs::write(o.join(n).join("size"), g).unwrap() }
        std::os::unix::fs::symlink("../../sda1", o.join("dm-0/slaves/sda1")).unwrap(); std::os::unix::fs::symlink("../../weg", o.join("dm-1/slaves/weg")).unwrap(); assert_eq!(["sda1", "karte", "dm-0", "dm-1", "sdz"].map(|n| lesbar(&o, n)), [true, false, true, false, false]); std::fs::remove_dir_all(&o).unwrap();
        assert!(!eben_ausgehaengt("/x/nie")); AUSGEHAENGT.lock().unwrap().get_or_insert_default().insert("/x/eben".into(), Instant::now()); assert!(eben_ausgehaengt("/x/eben"));
    }
    #[test] fn sticks_erkennen() {
        let p = |s: &str| OwnedObjectPath::try_from(s.to_string()).unwrap(); let mut b = Baum::new();
        b.insert(p("/d/stick"), geraet("usb", "Ultra")); b.insert(p("/b/sda1"), teil("/d/stick", "/", "FOTOS", DATEIEN, &["/run/media/a/FOTOS"])); b.insert(p("/b/sda2"), teil("/d/stick", "/", "VTOYEFI", DATEIEN, &[]));
        b.insert(p("/d/ssd"), geraet("usb", "PSSD T5 EVO")); b.insert(p("/b/sdb1"), teil("/d/ssd", "/", "", TRESOR, &[])); b.insert(p("/b/dm"), teil("/", "/b/sdb1", "Geheim", DATEIEN, &["/run/media/a/Geheim"]));
        b.insert(p("/d/innen"), geraet("", "Corsair")); b.insert(p("/b/nvme"), teil("/d/innen", "/", "Daten", DATEIEN, &["/run/media/a/Daten"])); b.insert(p("/d/live"), geraet("usb", "Live")); b.insert(p("/b/sdc1"), teil("/d/live", "/", "SUISSETUX", DATEIEN, &["/run/live/medium"]));
        let u = alle(&b); assert_eq!(u.keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["/b/nvme", "/d/ssd", "/d/stick"]); let e = |n: &str, p: &str| Eintrag { name: n.into(), punkte: vec![p.into()], art: Art::Stick, aussen: true, ..Default::default() };
        // Der Tresor nennt hier seinen Inhalt nicht, darum gilt er noch als gesperrt
        assert_eq!(u["/d/stick"], e("FOTOS", "/run/media/a/FOTOS")); assert_eq!(u["/d/ssd"], Eintrag { gesperrt: true, ..e("Geheim", "/run/media/a/Geheim") }); assert_eq!(u["/b/nvme"], Eintrag { art: Art::Innen, aussen: false, ..e("Daten", "/run/media/a/Daten") });
        let mut n = u.clone(); n.remove("/d/stick"); let (dazu, weg) = wechsel(&u, &n); assert!(dazu.is_empty()); assert_eq!(weg[0].1.name, "FOTOS"); assert_eq!(wechsel(&n, &u).0, ["/d/stick"]);
    }
    #[test] fn ganzes_laufwerk_finden() {
        let p = |s: &str| OwnedObjectPath::try_from(s.to_string()).unwrap(); let g = |d: &str, n: &str| HashMap::from([(BLOCK.to_string(), w(vec![("Drive", o(d)), ("Device", Value::from([n.as_bytes(), b"\0"].concat()))]))]);
        let b = Baum::from([(p("/b/sdb1"), g("/d/x", "/dev/sdb1")), (p("/b/sdb"), g("/d/x", "/dev/sdb")), (p("/b/sda"), g("/d/y", "/dev/sda"))]); assert_eq!((platte(&b, "/d/x").as_deref(), platte(&b, "/d/z")), (Some("/dev/sdb"), None));
    }
    #[test] fn meldung_fuehrt_ans_ziel() {
        let u = Eintrag { name: "Fotos_2026".into(), punkte: vec!["/run/media/a/Fotos_2026".into()], art: Art::Ssd, aussen: true, ..Default::default() }; let m = eingesteckt("/d/t5".into(), &u, None); assert_eq!(m.titel, "Externe SSD mit dem Namen „Fotos_2026“ angeschlossen"); assert_eq!(m.symbol, "drive-harddisk-external-ssd"); assert_eq!(m.aktionen.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["default", "laufwerk:/d/t5", "auswerfen:/d/t5"]);
        let m = eingesteckt("/d/t5".into(), &Eintrag { leer: true, punkte: vec![], ..u }, Some("/dev/sdb".into())); assert_eq!(m.aktionen[1].0, "partitionen:/dev/sdb"); assert!(!m.text.is_empty());
    }
    #[test] fn art_bleibt_beim_abziehen() { let e = |art| BTreeMap::from([("/d/t9".to_string(), Eintrag { art, aussen: true, ..Default::default() })]); let mut n = e(Art::Stick); art_behalten(&e(Art::Ssd), &mut n); assert_eq!(n["/d/t9"].art, Art::Ssd); let mut n = e(Art::Ssd); art_behalten(&e(Art::Stick), &mut n); assert_eq!(n["/d/t9"].art, Art::Ssd); }
    #[test] fn leer_und_gesperrt() {
        let p = |s: &str| OwnedObjectPath::try_from(s.to_string()).unwrap(); let mut b = Baum::new(); let mut d = geraet("usb", "PSSD T7"); let w = d.get_mut(GERAET).unwrap(); w.insert("Size".into(), Value::from(1u64 << 40).try_to_owned().unwrap()); w.insert("MediaAvailable".into(), Value::from(true).try_to_owned().unwrap());
        b.insert(p("/d/neu"), d.clone()); b.insert(p("/b/sda"), HashMap::from([(BLOCK.to_string(), w_drive("/d/neu"))])); let u = alle(&b); assert!(u["/d/neu"].leer && u["/d/neu"].name == "PSSD T7");
        b.insert(p("/b/sda1"), teil("/d/neu", "/", "", TRESOR, &[])); let u = alle(&b); assert!(u["/d/neu"].gesperrt && !u["/d/neu"].leer);
    }
    fn w_drive(l: &str) -> Werte { w(vec![("Drive", o(l)), ("CryptoBackingDevice", o("/"))]) }
}
