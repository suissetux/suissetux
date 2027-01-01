// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Handys über KDE Connect: Akku, Dateien schicken, klingeln lassen, trennen, dazu eine Meldung, wenn eine Datei ankommt.
//! Ob ein Handy weg ist, merkt KDE Connect mit `quellen/schale/handy` nach wenigen Sekunden; hier kommen die Meldungen dazu, und es wird wieder nach ihm gerufen.
//! Gefragt wird nur, wenn der Dienst von KDE Connect schon läuft; gestartet wird er von hier aus nie.
use super::{Ev, Fehler, Werte, alle_werte, beobachten, wert};
use crate::daten::{Ereignis, Handy, Handytat, Nachricht};
use futures_lite::StreamExt;
use kern::{klaenge::Klang, orte, t, tf, zuletzt::pfad_aus_adresse};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, process::Stdio, time::{Duration, Instant}};
use tokio::sync::mpsc::UnboundedReceiver;
use zbus::Connection;
const D: &str = "org.kde.kdeconnect"; const WURZEL: &str = "/modules/kdeconnect";

async fn da(c: &Connection) -> bool { c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(D,)).await.ok().and_then(|a| a.body().deserialize::<bool>().ok()).unwrap_or(false) }
/// Kennungen kommen vom Handy; nur schlichte gelangen in einen Pfad
fn kennung(s: &str) -> bool { (1..=80).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') }
fn pfad(k: &str, teil: &str) -> String { format!("{WURZEL}/devices/{k}{teil}") }
async fn ruf<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, p: &str, teil: &str, was: &str, b: &B) -> Result<zbus::Message, Fehler> { let s = format!("{D}.device{teil}"); Ok(tokio::time::timeout(Duration::from_secs(6), c.call_method(Some(D), p, Some(s.as_str()), was, b)).await??) }
async fn liste(c: &Connection, erreichbar: bool) -> Option<Vec<String>> { tokio::time::timeout(Duration::from_secs(5), c.call_method(Some(D), WURZEL, Some("org.kde.kdeconnect.daemon"), "devices", &(erreichbar, true))).await.ok()?.ok()?.body().deserialize().ok() }
async fn lesen(c: &Connection) -> Vec<Handy> {
    // Nur gekoppelte, die gerade erreichbar sind
    let Some(v) = liste(c, true).await else { return vec![] }; let mut aus = vec![];
    for k in v.into_iter().filter(|k| kennung(k)).take(8) {
        let p = pfad(&k, ""); let Ok(w) = alle_werte(c, D, &p, "org.kde.kdeconnect.device").await else { continue }; let teile: Vec<String> = ruf(c, &p, "", "loadedPlugins", &()).await.ok().and_then(|a| a.body().deserialize().ok()).unwrap_or_default(); let hat = |n: &str| teile.iter().any(|t| t == n);
        let b: Werte = if hat("kdeconnect_battery") { alle_werte(c, D, &pfad(&k, "/battery"), "org.kde.kdeconnect.device.battery").await.unwrap_or_default() } else { Werte::new() };
        // Der Name stammt vom Handy, darum ohne Steuerzeichen und nicht endlos lang
        let name: String = wert::<String>(&w, "name").unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect();
        aus.push(Handy { name: if name.trim().is_empty() { t("Handy").into() } else { name }, akku: wert::<i32>(&b, "charge").filter(|a| (0..=100).contains(a)).map(|a| a as u8), laedt: wert::<bool>(&b, "isCharging").unwrap_or(false), dateien: hat("kdeconnect_sftp"), teilen: hat("kdeconnect_share"), klingeln: hat("kdeconnect_findmyphone"), kennung: k })
    }
    aus.sort_by_key(|h| h.name.to_lowercase()); aus
}
/// Auswahl der Dateien im gewohnten Fenster
async fn auswahl(name: &str) -> Vec<PathBuf> {
    let o = tokio::process::Command::new("kdialog").args(["--icon", "smartphone", "--title", &tf("Datei an „{}“ senden", name), "--multiple", "--separate-output", "--getopenfilename"]).arg(kern::heim_ordner()).stdin(Stdio::null()).output().await;
    o.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).lines().map(PathBuf::from).filter(|p| p.is_absolute()).collect()).unwrap_or_default()
}
async fn tun(c: &Connection, ev: &Ev, h: Handy, was: Handytat) {
    let k = &h.kennung; if !kennung(k) { return }
    let r = match was {
        Handytat::Klingeln => ruf(c, &pfad(k, "/findmyphone"), ".findmyphone", "ring", &()).await.map(|_| Some(tf("„{}“ klingelt jetzt", &h.name))),
        Handytat::Trennen => ruf(c, &pfad(k, ""), "", "unpair", &()).await.map(|_| Some(tf("„{}“ ist entkoppelt", &h.name))),
        Handytat::Senden(v) => {
            let v = if v.is_empty() { auswahl(&h.name).await } else { v }; if v.is_empty() { return } let ganz = v.len(); let v: Vec<PathBuf> = v.into_iter().filter(|p| p.is_file()).collect();
            if v.is_empty() { let _ = ev.send(Ereignis::Fehler(t("Ordner lassen sich nicht schicken. Bitte zuerst als ZIP packen.").into())); return }
            let u: Vec<String> = v.iter().map(|p| orte::adresse(p)).collect(); ruf(c, &pfad(k, "/share"), ".share", "shareUrls", &(u,)).await.map(|_| Some(if v.len() == 1 && ganz == 1 { tf("„{}“ wird gesendet", &v[0].file_name().unwrap_or_default().to_string_lossy()) } else { tf("{} Dateien werden gesendet", &v.len().to_string()) }))
        }
    };
    match r { Ok(Some(text)) => { let _ = ev.send(Ereignis::Gemeldet(Nachricht { kennung: "handy:tat".into(), titel: text, text: h.name.clone(), symbol: ":bt-handy".into(), ..Default::default() })); } Ok(None) => {} Err(e) => { eprintln!("Handy: {e}"); let _ = ev.send(Ereignis::Fehler(tf("„{}“ antwortet nicht.", &h.name))); } }
}
/// Meldung zu empfangenen Dateien
fn empfangen(v: &[PathBuf], von: Option<&str>) -> Nachricht {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let titel = match von { Some(n) => tf("Von „{}“ erhalten", n), None => t("Vom Handy erhalten").into() }; let letzte = &v[v.len() - 1]; let l = letzte.to_string_lossy();
    let mut aktionen = vec![("default".into(), String::new())]; if v.len() == 1 { aktionen.push((format!("datei:{l}"), t("Öffnen").into())) } aktionen.push((format!("zeigen:{l}"), t("Ordner zeigen").into()));
    Nachricht { /* je Datei eine, damit die vorige nicht verloren geht */ kennung: format!("handy:{l}"), titel, text: if v.len() == 1 { name(letzte) } else { tf("{} Dateien", &v.len().to_string()) }, symbol: ":bt-handy".into(), klang: Some(Klang::Hinweis), aktionen }
}
/// Was dicht hintereinander ankommt, ergibt eine Meldung
async fn empfang(c: Connection, ev: Ev) -> Result<(), Fehler> {
    let mut s = zbus::MessageStream::for_match_rule("type='signal',sender='org.kde.kdeconnect',interface='org.kde.kdeconnect.device.share',member='shareReceived'", &c, Some(64)).await?; let mut v: Vec<PathBuf> = vec![]; let mut von: Option<String> = None;
    loop {
        let m = if v.is_empty() { Some(s.next().await) } else { tokio::time::timeout(Duration::from_millis(1300), s.next()).await.ok() };
        match m {
            Some(None) => return Ok(()), None => { ev.send(Ereignis::Gemeldet(empfangen(&v, von.as_deref())))?; v.clear(); von = None }
            Some(Some(Ok(m))) => { let Some(p) = m.body().deserialize::<String>().ok().and_then(|u| pfad_aus_adresse(&u)).filter(|p| p.is_file()) else { continue }; let k = m.header().path().and_then(|p| p.as_str().strip_prefix("/modules/kdeconnect/devices/").and_then(|r| r.split('/').next()).map(String::from)); if let Some(k) = k.filter(|k| kennung(k)) { von = alle_werte(&c, D, &pfad(&k, ""), "org.kde.kdeconnect.device").await.ok().and_then(|w| wert::<String>(&w, "name")).map(|n| n.chars().filter(|c| !c.is_control()).take(60).collect()) } if !v.contains(&p) { v.push(p) } }
            Some(Some(Err(_))) => {}
        }
    }
}
// ------------------------------------------------------------------ Kommt und geht
/// So lange darf ein Handy fehlen, bevor es gemeldet wird: Ein kurzer Aussetzer im WLAN ist keine Meldung wert
const GEDULD: Duration = Duration::from_secs(5);
/// Nach so vielen Sekunden wird jeweils nach einem fehlenden Handy gerufen, danach alle fünf Minuten
const RUFE: [u64; 6] = [2, 8, 20, 45, 90, 180];
struct Fehlt { name: String, seit: Instant, gemeldet: bool, rufe: usize }
/// Weiss, welche Handys da waren, welche fehlen und was schon gemeldet ist
#[derive(Default)]
struct Verlauf { da: BTreeMap<String, String>, fehlt: HashMap<String, Fehlt> }
fn weg_meldung(k: &str, name: &str) -> Nachricht { Nachricht { kennung: format!("handy:da:{k}"), titel: tf("„{}“ ist nicht mehr verbunden", name), text: t("Es ist ausgeschaltet oder nicht im gleichen Netz. Sobald es wieder da ist, verbindet es sich von selbst.").into(), symbol: ":bt-handy".into(), ..Default::default() } }
fn da_meldung(k: &str, name: &str) -> Nachricht { Nachricht { kennung: format!("handy:da:{k}"), titel: tf("„{}“ ist wieder verbunden", name), symbol: ":bt-handy".into(), ..Default::default() } }
impl Verlauf {
    /// `netz`: Hat dieser PC selbst Netz? Ohne fehlt nicht das Handy, sondern das Netz; das zeigt schon ein anderes Symbol.
    /// Zurück kommen Meldungen, überholte Meldungen und ob jetzt nach Handys gerufen werden soll.
    fn schritt(&mut self, jetzt: Instant, da: &[Handy], gekoppelt: &[String], netz: bool) -> (Vec<Nachricht>, Vec<String>, bool) {
        let (mut m, mut alt, mut rufen) = (vec![], vec![], false); let neu: BTreeMap<String, String> = da.iter().map(|h| (h.kennung.clone(), h.name.clone())).collect();
        for (k, n) in &self.da { if !neu.contains_key(k) { self.fehlt.insert(k.clone(), Fehlt { name: n.clone(), seit: jetzt, gemeldet: false, rufe: 0 }); } }
        self.fehlt.retain(|k, f| {
            if let Some(n) = neu.get(k) { if f.gemeldet { m.push(da_meldung(k, n)) } return false }
            // Entkoppelt: Das hat der Benutzer selbst getan
            if !gekoppelt.contains(k) { if f.gemeldet { alt.push(format!("handy:da:{k}")) } return false }
            if !netz { if !f.gemeldet { f.seit = jetzt } return true } let s = jetzt.duration_since(f.seit); if s >= GEDULD && !f.gemeldet { f.gemeldet = true; m.push(weg_meldung(k, &f.name)) }
            // Ein Ruf geht an alle; ist noch ein anderes Handy verbunden, wird es damit nur kurz gestört
            let faellig = RUFE.get(f.rufe).copied().unwrap_or_else(|| RUFE[RUFE.len() - 1] + 300 * (f.rufe - RUFE.len() + 1) as u64); if s.as_secs() >= faellig { f.rufe += 1; rufen |= neu.is_empty() || f.rufe <= 2 } true
        });
        self.da = neu; (m, alt, rufen)
    }
}
/// Gibt es einen Weg ins Netz? Der Kern sagt es ohne Umweg
fn netz() -> bool { let l = |p: &str| std::fs::read_to_string(p).unwrap_or_default(); netz_in(&l("/proc/net/route"), &l("/proc/net/if_inet6")) }
fn netz_in(wege: &str, v6: &str) -> bool { wege.lines().skip(1).any(|z| z.split_whitespace().nth(3).and_then(|f| u16::from_str_radix(f, 16).ok()).is_some_and(|f| f & 1 == 1)) || v6.lines().any(|z| { let mut w = z.split_whitespace(); w.nth(3) == Some("00") }) }
async fn ruf_an_alle(c: &Connection) { let _ = tokio::time::timeout(Duration::from_secs(3), c.call_method(Some(D), WURZEL, Some("org.kde.kdeconnect.daemon"), "forceOnNetworkChange", &())).await; }
/// „Aktualisieren“: nach Handys rufen, die gekoppelt sind, aber fehlen. Wer schon verbunden ist, wird nicht gestört.
pub async fn rufen(c: &Connection) { if !da(c).await { return } let (Some(alle), Some(hier)) = (liste(c, false).await, liste(c, true).await) else { return }; if alle.len() > hier.len() { ruf_an_alle(c).await } }
pub async fn laufen(c: &Connection, ev: Ev, mut rx: UnboundedReceiver<(Handy, Handytat)>) -> Result<(), Fehler> {
    let (c2, e2) = (c.clone(), ev.clone()); tokio::spawn(async move { if let Err(e) = empfang(c2, e2).await { eprintln!("Empfang vom Handy: {e}") } });
    let (c2, e2) = (c.clone(), ev.clone()); tokio::spawn(async move { while let Some((h, w)) = rx.recv().await { let (c, e) = (c2.clone(), e2.clone()); tokio::spawn(async move { tun(&c, &e, h, w).await }); } });
    // Solange eines fehlt, wird jede Sekunde nachgesehen (für die Meldung und den nächsten Ruf), sonst nur bei einer Änderung
    let (tx, anstoss) = tokio::sync::mpsc::unbounded_channel(); let alt = std::sync::Arc::new(tokio::sync::Mutex::new((Vec::<Handy>::new(), Verlauf::default(), None::<tokio::task::JoinHandle<()>>)));
    beobachten(c, &["type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.kde.kdeconnect'", "type='signal',interface='org.kde.kdeconnect.daemon'", "type='signal',interface='org.kde.kdeconnect.device'", "type='signal',interface='org.kde.kdeconnect.device.battery'"], Some(anstoss), || { let (c, ev, alt, tx) = (c.clone(), ev.clone(), alt.clone(), tx.clone()); async move {
        let laeuft = da(&c).await; let v = if laeuft { lesen(&c).await } else { vec![] }; let mut a = alt.lock().await; if a.0 != v { a.0 = v.clone(); let _ = ev.send(Ereignis::Handys(v.clone())); }
        // Ohne den Dienst gibt es nichts zu melden
        if !laeuft { if !a.1.da.is_empty() { let _ = kern::orte::handys_weg(&[]); } a.1 = Verlauf::default(); return } let gekoppelt = if a.1.fehlt.is_empty() && a.1.da.len() == v.len() && v.iter().all(|h| a.1.da.contains_key(&h.kennung)) { vec![] } else { let Some(g) = liste(&c, false).await else { return }; g };
        let im_netz = netz(); let (m, weg, rufen) = a.1.schritt(Instant::now(), &v, &gekoppelt, im_netz); if !m.is_empty() { let _ = kern::orte::handys_weg(&v.iter().map(|h| h.kennung.as_str()).collect::<Vec<_>>()); } for m in m { let _ = ev.send(Ereignis::Gemeldet(m)); } for k in weg { let _ = ev.send(Ereignis::Erledigt(k)); }
        if rufen { ruf_an_alle(&c).await }
        // Es läuft immer nur ein Wecker. Ohne eigenes Netz eilt nichts
        if let Some(w) = a.2.take() { w.abort() } if let Some(s) = a.1.fehlt.values().map(|f| f.seit).max() { let warten = if im_netz && s.elapsed() < Duration::from_secs(30) { 1 } else { 15 }; a.2 = Some(tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(warten)).await; let _ = tx.send(()); })); }
    } }).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn kommt_und_geht() {
        let h = |k: &str| Handy { kennung: k.into(), name: format!("Handy {k}"), ..Default::default() }; let g = ["a".to_string(), "b".to_string()]; let s = Instant::now(); let nach = |n| s + Duration::from_secs(n); let titel = |m: &[Nachricht]| m.iter().map(|m| m.titel.clone()).collect::<Vec<_>>(); let mut v = Verlauf::default();
        // Schon beim Anmelden da oder nicht da: keine Meldung
        assert_eq!(v.schritt(s, &[h("a")], &g, true), (vec![], vec![], false));
        // Kurzer Aussetzer: gerufen wird, gemeldet nicht
        assert_eq!(v.schritt(nach(1), &[], &g, true), (vec![], vec![], false)); assert_eq!(v.schritt(nach(4), &[], &g, true), (vec![], vec![], true)); assert_eq!(v.schritt(nach(5), &[h("a")], &g, true), (vec![], vec![], false));
        // Wirklich weg: einmal gemeldet, danach wieder da
        v.schritt(nach(10), &[], &g, true); let (m, _, _) = v.schritt(nach(15), &[], &g, true); assert_eq!(titel(&m), ["„Handy a“ ist nicht mehr verbunden"]); assert!(v.schritt(nach(16), &[], &g, true).0.is_empty()); assert!(v.schritt(nach(700), &[], &g, true).2);
        let (n, _, _) = v.schritt(nach(800), &[h("a")], &g, true); assert_eq!(titel(&n), ["„Handy a“ ist wieder verbunden"]); assert_eq!(n[0].kennung, m[0].kennung);
        // Entkoppelt oder selbst ohne Netz: keine Meldung
        v.schritt(nach(900), &[], &g[1..], true); assert!(v.fehlt.is_empty()); v.schritt(nach(901), &[h("b")], &g, true); v.schritt(nach(902), &[], &g, false); assert!(v.schritt(nach(990), &[], &g, false).0.is_empty()); assert!(v.schritt(nach(993), &[], &g, true).0.is_empty()); assert_eq!(v.schritt(nach(996), &[], &g, true).0.len(), 1);
        // Gemeldet und dann entkoppelt: Meldung weg
        assert_eq!(v.schritt(nach(997), &[], &[], true).1, ["handy:da:b"]);
        assert!(netz_in("Iface Destination Gateway Flags\neth0 00000000 0101A8C0 0003 0\n", "") && !netz_in("Iface Destination Gateway Flags\n", "00000000000000000000000000000001 01 80 10 80 lo\nfe80 02 40 20 80 eth0\n") && netz_in("", "2a02 02 40 00 80 eth0\n"));
    }
    #[test] fn meldung_bei_empfang() {
        let m = empfangen(&["/h/Downloads/Foto 1.jpg".into()], Some("Pixel 9")); assert_eq!((m.titel.as_str(), m.text.as_str()), ("Von „Pixel 9“ erhalten", "Foto 1.jpg")); assert_eq!(m.aktionen.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["default", "datei:/h/Downloads/Foto 1.jpg", "zeigen:/h/Downloads/Foto 1.jpg"]);
        let m = empfangen(&["/h/a".into(), "/h/b".into()], None); assert_eq!((m.text.as_str(), m.aktionen.len()), ("2 Dateien", 2)); assert!(kennung("a1_b2") && !kennung("../x") && !kennung(""));
    }
}
