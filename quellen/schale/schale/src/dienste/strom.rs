// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Akku (UPower), Helligkeit (PowerDevil oder logind), Sperren, Standby, Neustart, Ausschalten (logind)
use super::*;
use crate::daten::{Akku, Ende, Erlaubnis};
const UP: &str = "org.freedesktop.UPower"; const ANZEIGE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const LG: &str = "org.freedesktop.login1"; const LGP: &str = "/org/freedesktop/login1"; const LGM: &str = "org.freedesktop.login1.Manager";
const HB: &str = "org.kde.ScreenBrightness"; const HP: &str = "/org/kde/ScreenBrightness";

pub async fn akku(c: &Connection, ev: Ev) -> Result<(), Fehler> {
    beobachten(c, &["type='signal',sender='org.freedesktop.UPower',interface='org.freedesktop.DBus.Properties',path='/org/freedesktop/UPower/devices/DisplayDevice'"], None, || { let (c, ev) = (c.clone(), ev.clone()); async move {
        let a = alle_werte(&c, UP, ANZEIGE, "org.freedesktop.UPower.Device").await.ok().filter(|w| wert(w, "IsPresent").unwrap_or(false) && wert::<u32>(w, "Type") == Some(2));
        let _ = ev.send(Ereignis::Akku(a.map(|w| Akku { prozent: wert::<f64>(&w, "Percentage").unwrap_or(0.0).round() as u8, laedt: matches!(wert::<u32>(&w, "State"), Some(1 | 4 | 5)), minuten: (wert::<i64>(&w, "TimeToEmpty").unwrap_or(0) / 60) as u32 })));
    } }).await
}
async fn schirm(c: &Connection) -> Result<(String, i32, i32), Fehler> {
    let w = alle_werte(c, HB, HP, HB).await?; let n: Vec<String> = wert(&w, "DisplaysDBusNames").ok_or("keine Anzeige")?; let mut erster = None;
    for n in n { let p = format!("{HP}/{n}"); let w = alle_werte(c, HB, &p, "org.kde.ScreenBrightness.Display").await?; let v = (p, wert(&w, "Brightness").unwrap_or(0), wert::<i32>(&w, "MaxBrightness").unwrap_or(0).max(1)); if wert(&w, "IsInternal").unwrap_or(false) { return Ok(v) } erster.get_or_insert(v); }
    erster.ok_or_else(|| "keine Anzeige".into())
}
fn hintergrundlicht() -> Option<(String, u32, u32)> { let o = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?; let z = |d: &str| std::fs::read_to_string(o.path().join(d)).ok()?.trim().parse::<u32>().ok(); Some((o.file_name().to_string_lossy().into(), z("brightness")?, z("max_brightness")?.max(1))) }
/// Damit kennzeichnet PowerDevil, was von der Helligkeitstaste kommt
const TASTE: &str = "brightness_key";
/// Bildschirm, den der Regler verstellt: Pfad und Höchstwert
type Regelbar = Option<(String, i32)>;
async fn melden(c: &Connection, ev: &Ev) -> Regelbar {
    let s = schirm(c).await.ok(); let v = s.as_ref().map(|(_, v, m)| *v as f32 / *m as f32).or_else(|| hintergrundlicht().map(|(_, v, m)| v as f32 / m as f32)); let _ = ev.send(Ereignis::Helligkeit(v, false)); s.map(|(p, _, m)| (p, m))
}
/// Wert aus `BrightnessChanged`, wenn es unser Bildschirm ist, und ob eine Taste dahinter steckt
fn geaendert(m: &zbus::Message, r: &Regelbar) -> Option<(f32, bool)> {
    if m.header().member().is_none_or(|n| n != "BrightnessChanged") { return None } let (n, w, _, zusatz) = m.body().deserialize::<(String, i32, String, String)>().ok()?;
    r.as_ref().filter(|(p, _)| p.rsplit('/').next() == Some(n.as_str())).map(|(_, max)| (w as f32 / *max as f32, zusatz == TASTE))
}
/// Zeigt und stellt die Helligkeit. `soll` kommt vom Regler; nur der letzte Wert zählt
pub async fn helligkeit(c: &Connection, s: Option<Connection>, ev: Ev, mut soll: mpsc::UnboundedReceiver<f32>) -> Result<(), Fehler> {
    use futures_lite::StreamExt; let hoeren = |r: &'static str| zbus::MessageStream::for_match_rule(r, c, Some(256));
    let mut wert = hoeren("type='signal',sender='org.kde.ScreenBrightness',interface='org.kde.ScreenBrightness'").await?; let mut dienst = hoeren("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.kde.ScreenBrightness'").await?;
    // Die Anzeige hängt am Tastendruck selbst: So kommt sie auch am Anschlag, und ohne auf den Wert zu warten
    let mut taste = hoeren("type='signal',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed',path='/component/org_kde_powerdevil'").await?;
    let kabel = super::kabel::beginnen(); let mut r = melden(c, &ev).await;
    loop {
        tokio::select! {
            v = soll.recv() => { let Some(mut v) = v else { return Ok(()) }; while let Ok(n) = soll.try_recv() { v = n } super::protokoll("Helligkeit", helligkeit_setzen(c, s.as_ref(), &r, v).await) }
            m = taste.next() => { let Some(m) = m else { return Ok(()) }; if m.ok().and_then(|m| m.body().deserialize::<(String, String, i64)>().ok()).is_some_and(|(_, was, _)| was.contains("Screen Brightness")) { let _ = ev.send(Ereignis::HelligkeitTaste); } }
            m = wert.next() => { let Some(m) = m else { return Ok(()) }; let Ok(m) = m else { continue }; let _ = kabel.send(());
                if let Some((w, taste)) = geaendert(&m, &r) { let _ = ev.send(Ereignis::Helligkeit(Some(w), taste)); } else { tokio::time::sleep(Duration::from_millis(60)).await; r = melden(c, &ev).await } }
            m = dienst.next() => { if m.is_none() { return Ok(()) } tokio::time::sleep(Duration::from_millis(120)).await; r = melden(c, &ev).await }
        }
    }
}
async fn helligkeit_setzen(c: &Connection, s: Option<&Connection>, r: &Regelbar, v: f32) -> Result<(), Fehler> {
    // Nie ganz dunkel
    let v = v.clamp(0.02, 1.0);
    if let Some((p, m)) = r { c.call_method(Some(HB), p.as_str(), Some("org.kde.ScreenBrightness.Display"), "SetBrightness", &((v * *m as f32).round() as i32, 1u32)).await?; return Ok(()) }
    let (n, _, m) = hintergrundlicht().ok_or("keine Helligkeit")?; let s = s.ok_or("kein Systembus")?; let p = sitzung(s).await?;
    s.call_method(Some(LG), p.as_str(), Some("org.freedesktop.login1.Session"), "SetBrightness", &("backlight", n.as_str(), (v * m as f32).round() as u32)).await?; Ok(())
}

pub async fn anmelde<B: serde::Serialize + zbus::zvariant::DynamicType + Sync>(c: &Connection, was: &str, b: &B) -> Result<zbus::Message, Fehler> { Ok(c.call_method(Some(LG), LGP, Some(LGM), was, b).await?) }
/// Eigene Sitzung; Benutzerdienste gehören zu keiner, darum über die Kennung oder die grafische Sitzung des Benutzers
async fn sitzung(c: &Connection) -> Result<String, Fehler> {
    use zbus::zvariant::OwnedObjectPath;
    if let Ok(i) = std::env::var("XDG_SESSION_ID") && let Ok(m) = anmelde(c, "GetSession", &(i.as_str(),)).await { return Ok(m.body().deserialize::<OwnedObjectPath>()?.to_string()) }
    let u: OwnedObjectPath = anmelde(c, "GetUser", &(rustix::process::getuid().as_raw(),)).await?.body().deserialize()?; let w = alle_werte(c, LG, u.as_str(), "org.freedesktop.login1.User").await?;
    let (_, p): (String, OwnedObjectPath) = wert::<zbus::zvariant::OwnedValue>(&w, "Display").and_then(|v| <(String, OwnedObjectPath)>::try_from(v).ok()).ok_or("keine Sitzung")?; Ok(p.to_string())
}
/// Ist der Bildschirm gerade gesperrt?
pub async fn gesperrt(c: &Connection) -> bool { match sitzung(c).await { Ok(p) => alle_werte(c, LG, &p, "org.freedesktop.login1.Session").await.ok().and_then(|w| wert(&w, "LockedHint")).unwrap_or(false), Err(_) => false } }
pub async fn sperren(s: Option<&Connection>, b: Option<&Connection>) -> Result<(), Fehler> {
    if let Some(s) = s && let Ok(p) = sitzung(s).await && s.call_method(Some(LG), p.as_str(), Some("org.freedesktop.login1.Session"), "Lock", &()).await.is_ok() { return Ok(()) }
    b.ok_or("kein Bus")?.call_method(Some("org.freedesktop.ScreenSaver"), "/ScreenSaver", Some("org.freedesktop.ScreenSaver"), "Lock", &()).await?; Ok(())
}
/// Zuerst sperren, dann den Anmeldebildschirm für jemand anderes zeigen; die eigene Sitzung läuft weiter
pub async fn wechseln(s: Option<&Connection>, b: Option<&Connection>) -> Result<(), Fehler> {
    let c = s.ok_or("kein Systembus")?; sperren(s, b).await?; let sitz = std::env::var("XDG_SEAT_PATH").unwrap_or_else(|_| "/org/freedesktop/DisplayManager/Seat0".into()); tokio::time::sleep(Duration::from_millis(400)).await;
    c.call_method(Some("org.freedesktop.DisplayManager"), sitz.as_str(), Some("org.freedesktop.DisplayManager.Seat"), "SwitchToGreeter", &()).await?; Ok(())
}
pub async fn anmeldedienst(c: &Connection, ev: Ev) -> Result<(), Fehler> {
    use futures_lite::StreamExt;
    let kann = async |w: &str| anmelde(c, w, &()).await.ok().and_then(|m| m.body().deserialize::<String>().ok()).is_none_or(|a| a == "yes" || a == "challenge");
    let standby = kann("CanSuspend").await; if let Some(d) = sperrdatei() { if let Err(e) = sperrdatei_schreiben(&d, standby) { eprintln!("Sperrbildschirm: {e}") } let (c, ev) = (c.clone(), ev.clone()); tokio::spawn(async move { ruhewunsch(c, d, standby, ev).await }); }
    let _ = ev.send(Ereignis::Kann(crate::zustand::Kann { standby, ruhezustand: kann("CanHibernate").await, neustart: kann("CanReboot").await, aus: kann("CanPowerOff").await }));
    let mut s = zbus::MessageStream::for_match_rule("type='signal',sender='org.freedesktop.login1',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'", c, None).await?;
    while let Some(Ok(m)) = s.next().await { if m.body().deserialize::<bool>().is_ok_and(|v| !v) { let _ = ev.send(Ereignis::Aufgewacht); } } Ok(())
}
/// Der Sperrbildschirm von KWin ab 6.8 kennt kein Standby mehr. Über diese Datei erfährt er, ob es geht, und bittet darum (`LockScreen.qml`)
fn sperrdatei() -> Option<std::path::PathBuf> { Some(std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("suissetux/sperre.ini")) }
fn sperrdatei_schreiben(d: &std::path::Path, standby: bool) -> std::io::Result<()> { if let Some(o) = d.parent() { std::fs::create_dir_all(o)? } std::fs::write(d, format!("[General]\nstandby={standby}\n")) }
/// Steht in der Datei eine Bitte? QSettings schreibt `bitte=1798812345678`
fn gebeten(t: &str) -> bool { t.lines().any(|z| z.strip_prefix("bitte=").is_some_and(|w| w.trim_matches('"').parse::<u64>().is_ok())) }
/// Nur, solange gesperrt ist; eine alte Bitte verfällt damit von selbst
async fn ruhewunsch(c: Connection, d: std::path::PathBuf, standby: bool, ev: Ev) {
    use notify::Watcher; let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel(); let Some(ordner) = d.parent().map(std::path::Path::to_path_buf) else { return }; let name = d.file_name().map(std::ffi::OsStr::to_os_string);
    let w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| if e.is_ok_and(|e| !e.kind.is_access() && e.paths.iter().any(|p| p.file_name() == name.as_deref())) { let _ = tx.send(()); }).and_then(|mut w| w.watch(&ordner, notify::RecursiveMode::NonRecursive).map(|()| w));
    let _w = match w { Ok(w) => w, Err(e) => return eprintln!("Sperrbildschirm: {e}") };
    while rx.recv().await.is_some() {
        if !gebeten(&std::fs::read_to_string(&d).unwrap_or_default()) { continue }
        if let Err(e) = sperrdatei_schreiben(&d, standby) { eprintln!("Sperrbildschirm: {e}"); return }
        if standby && gesperrt(&c).await && let Err(e) = anmelde(&c, "Suspend", &(true,)).await { eprintln!("Standby: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); }
    }
}
/// Antwort des Dienstes von Sui-Software: `{"Ok":true}` oder `{"Err":"kein-recht"}`
pub fn erlaubnis(a: &str) -> Erlaubnis { let w: serde_json::Value = serde_json::from_str(a).unwrap_or_default(); match (w.get("Ok"), w["Err"].as_str()) { (Some(_), _) => Erlaubnis::Ja, (_, Some("kein-recht" | "abgebrochen")) => Erlaubnis::Nein, (_, Some("beschaeftigt")) => Erlaubnis::Besetzt, _ => Erlaubnis::Fehler } }
async fn software<B: serde::Serialize + zbus::zvariant::DynamicType + Sync>(c: &Connection, was: &str, b: &B) -> Erlaubnis {
    match c.call_method(Some("org.suissetux.Software"), "/org/suissetux/Software", Some("org.suissetux.Software1"), was, b).await.and_then(|m| m.body().deserialize::<String>()) { Ok(a) => { let e = erlaubnis(&a); if e != Erlaubnis::Ja { eprintln!("Updates beim Ausschalten: {a}") } e } Err(f) => { eprintln!("Updates beim Ausschalten: {f}"); Erlaubnis::Fehler } }
}
pub async fn ende_erlauben(c: &Connection) -> Erlaubnis { software(c, "EndeErlauben", &()).await }
pub async fn ende_mit_updates(c: &Connection, e: &Ende) -> Erlaubnis { software(c, "EndeStarten", &(if *e == Ende::Aus { "aus" } else { "neustart" }, kern::sprache::kuerzel())).await }
pub async fn ende(s: Option<&Connection>, b: Option<&Connection>, e: Ende) -> Result<(), Fehler> {
    match e {
        Ende::Aus => { anmelde(s.ok_or("kein Systembus")?, "PowerOff", &(true,)).await?; }
        Ende::Neustart => { anmelde(s.ok_or("kein Systembus")?, "Reboot", &(true,)).await?; }
        Ende::Papierkorb => {}
        Ende::Abmelden => { b.ok_or("kein Bus")?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StopUnit", &("suissetux-sitzung.target", "replace")).await?; }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn bitte_vom_sperrbildschirm() {
        let t = ["[General]\nbitte=1798812345678\nstandby=true\n", "[General]\nbitte=\"1798812345678\"\n", "[General]\nstandby=true\n", "bitte=\n", "bitte=ja\n"];
        assert_eq!(t.map(super::gebeten), [true, true, false, false, false]);
    }
}
