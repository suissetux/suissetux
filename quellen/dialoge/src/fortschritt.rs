// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `kdialog --progressbar`: Der Aufruf endet sofort und nennt eine Adresse am Sitzungsbus; das Fenster läuft in einem eigenen Prozess weiter.
//! Schnittstelle wie bei `kdialog_progress_helper` 25.12. Von Hand bedient, weil Skripte `Set "" value 5` mit leerem Schnittstellennamen senden.
//! Nach „Abbrechen“ ist das Fenster weg, `wasCancelled` antwortet aber noch eine Weile, damit das Skript es erfährt.
use crate::{Fehler, dialog::{Dialog, Teil, Wahl}, fenster::Nachricht, texte::t};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{BufRead, Write}, os::unix::process::CommandExt, process::{Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};
use zbus::zvariant::{OwnedValue, Value};
#[derive(Clone, Debug, PartialEq)] pub enum Fort { /// Zeile der Standardeingabe
    Zeile(String), Ende, Text(String), Stand, Zu }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] pub struct Auftrag { pub titel: String, pub text: String, pub hoechst: i32, pub symbol: String, pub breite: f32 }
/// So lange nach der letzten Frage bleibt die Auskunft „abgebrochen“ noch da
const NACHLAUF: Duration = Duration::from_secs(30 * 60);
/// Startet das Fenster und gibt die Adresse zurück
pub fn starten(a: &Auftrag) -> Result<String, Fehler> {
    let mut k = Command::new("/proc/self/exe"); k.arg("fortschritt").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()); unsafe { k.pre_exec(|| { libc::setsid(); Ok(()) }); } let mut k = k.spawn()?;
    { let mut e = k.stdin.take().ok_or("Eingabe")?; e.write_all(serde_json::to_string(a)?.as_bytes())?; e.write_all(b"\n")?; } let mut z = String::new(); std::io::BufReader::new(k.stdout.take().ok_or("Ausgabe")?).read_line(&mut z)?; let z = z.trim(); if z.starts_with("org.kde.kdialog-") { Ok(z.into()) } else { let _ = k.wait(); Err("Das Fortschrittsfenster lässt sich nicht zeigen".into()) }
}
#[derive(Clone, Debug)] struct Werte { wert: i32, hoechst: i32, selbst_zu: bool, knopf: bool, weg: Option<Instant>, /// Letzte Frage des Skripts
    gefragt: Instant, /// Vom Skript geschlossen
    fertig: bool }
type Geteilt = Arc<Mutex<Werte>>;
#[derive(Debug, PartialEq)] enum Antwort { Leer, Wahr(bool), Wert(OwnedValue), Alle(HashMap<String, OwnedValue>), Text(&'static str), Fehler(&'static str, String) }
const S: &str = "org.kde.kdialog.ProgressDialog";
const BESCHREIBUNG: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.kdialog.ProgressDialog">
    <property name="maximum" type="i" access="readwrite"/>
    <property name="value" type="i" access="readwrite"/>
    <property name="autoClose" type="b" access="readwrite"/>
    <method name="setLabelText"><arg type="s" name="label" direction="in"/></method>
    <method name="showCancelButton"><arg name="value" type="b" direction="in"/></method>
    <method name="wasCancelled"><arg type="b" direction="out"/></method>
    <method name="close"/>
  </interface>
  <interface name="org.freedesktop.DBus.Properties">
    <method name="Get"><arg name="interface_name" type="s" direction="in"/><arg name="property_name" type="s" direction="in"/><arg name="value" type="v" direction="out"/></method>
    <method name="Set"><arg name="interface_name" type="s" direction="in"/><arg name="property_name" type="s" direction="in"/><arg name="value" type="v" direction="in"/></method>
    <method name="GetAll"><arg name="interface_name" type="s" direction="in"/><arg name="values" type="a{sv}" direction="out"/></method>
  </interface>
  <interface name="org.freedesktop.DBus.Introspectable"><method name="Introspect"><arg name="xml_data" type="s" direction="out"/></method></interface>
  <interface name="org.freedesktop.DBus.Peer"><method name="Ping"/></interface>
</node>
"#;
const WURZEL: &str = "<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">\n<node><node name=\"ProgressDialog\"/></node>\n";
/// Skripte schicken Zahlen auch als Text oder Gleitkommazahl
fn ganz(v: &Value) -> Option<i32> { match v { Value::I32(n) => Some(*n), Value::U32(n) => i32::try_from(*n).ok(), Value::I64(n) => i32::try_from(*n).ok(), Value::U64(n) => i32::try_from(*n).ok(), Value::I16(n) => Some(*n as i32), Value::U16(n) => Some(*n as i32), Value::U8(n) => Some(*n as i32), Value::F64(n) => Some(*n as i32), Value::Str(s) => s.trim().parse::<f64>().ok().map(|n| n as i32), Value::Value(v) => ganz(v), _ => None } }
fn wahr(v: &Value) -> Option<bool> { match v { Value::Bool(b) => Some(*b), Value::Str(s) => match s.trim().to_lowercase().as_str() { "true" | "1" => Some(true), "false" | "0" => Some(false), _ => None }, Value::Value(v) => wahr(v), v => ganz(v).map(|n| n != 0) } }
fn eigenschaft(w: &Werte, n: &str) -> Option<OwnedValue> { match n { "maximum" => Some(w.hoechst.into()), "value" => Some(w.wert.into()), "autoClose" => Some(w.selbst_zu.into()), _ => None } }
fn aufruf(w: &Geteilt, pfad: &str, schnitt: &str, was: &str, m: &zbus::message::Body, melden: &dyn Fn(Fort)) -> Antwort {
    let unbekannt = || Antwort::Fehler("org.freedesktop.DBus.Error.UnknownMethod", format!("No such method '{was}'")); let falsch = || Antwort::Fehler("org.freedesktop.DBus.Error.InvalidArgs", "Invalid arguments".into()); if was == "Introspect" { return Antwort::Text(if pfad == "/ProgressDialog" { BESCHREIBUNG } else { WURZEL }) } if was == "Ping" { return Antwort::Leer } if pfad != "/ProgressDialog" { return Antwort::Fehler("org.freedesktop.DBus.Error.UnknownObject", format!("No such object path '{pfad}'")) }
    let mut g = w.lock().unwrap(); g.gefragt = Instant::now(); if g.weg.is_some() && was != "wasCancelled" && was != "close" { return Antwort::Fehler("org.kde.kdialog.Error.Cancelled", "The dialog was cancelled".into()) }
    match (schnitt, was) {
        ("" | S, "setLabelText") => match m.deserialize::<String>() { Ok(s) => { melden(Fort::Text(s)); Antwort::Leer } Err(_) => falsch() }, ("" | S, "showCancelButton") => match m.deserialize::<bool>() { Ok(b) => { g.knopf = b; melden(Fort::Stand); Antwort::Leer } Err(_) => falsch() },
        ("" | S, "wasCancelled") => Antwort::Wahr(g.weg.is_some()), ("" | S, "close") => { g.fertig = true; melden(Fort::Zu); Antwort::Leer }
        ("" | "org.freedesktop.DBus.Properties", "Get") => match m.deserialize::<(String, String)>() { Ok((_, n)) => eigenschaft(&g, &n).map_or_else(falsch, Antwort::Wert), Err(_) => falsch() },
        ("" | "org.freedesktop.DBus.Properties", "GetAll") => Antwort::Alle(["maximum", "value", "autoClose"].iter().filter_map(|n| Some((n.to_string(), eigenschaft(&g, n)?))).collect()),
        ("" | "org.freedesktop.DBus.Properties", "Set") => { let Ok((_, n, v)) = m.deserialize::<(String, String, Value)>() else { return falsch() }; match n.as_str() { "maximum" => match ganz(&v) { Some(z) => g.hoechst = z.max(0), None => return falsch() }, "value" => match ganz(&v) { Some(z) => g.wert = z.clamp(0, g.hoechst.max(0)), None => return falsch() }, "autoClose" => match wahr(&v) { Some(b) => g.selbst_zu = b, None => return falsch() }, _ => return falsch() } melden(Fort::Stand); Antwort::Leer }
        _ => unbekannt()
    }
}
/// Dienst am Sitzungsbus, in einem eigenen Faden. `name` erhält die Adresse, sobald Aufrufe ankommen können.
fn dienst(w: Geteilt, tx: calloop::channel::Sender<Nachricht>, name: std::sync::mpsc::Sender<Result<String, String>>) {
    let r: Result<(), Fehler> = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(Into::into).and_then(|rt| rt.block_on(async {
        let c = zbus::connection::Builder::session()?.build().await?; let mut s = zbus::MessageStream::from(&c); let n = format!("org.kde.kdialog-{}", std::process::id()); c.request_name(n.as_str()).await?; let _ = name.send(Ok(n));
        while let Some(m) = crate::polkit::naechste(&mut s).await { let m = m?; if m.message_type() != zbus::message::Type::MethodCall { continue } let h = m.header(); let a = aufruf(&w, h.path().map_or("", |p| p.as_str()), h.interface().map_or("", |i| i.as_str()), h.member().map_or("", |m| m.as_str()), &m.body(), &|f| { let _ = tx.send(Nachricht::Fort(f)); });
            let r = match a { Antwort::Leer => c.reply(&h, &()).await, Antwort::Wahr(b) => c.reply(&h, &b).await, Antwort::Wert(v) => c.reply(&h, &v).await, Antwort::Alle(v) => c.reply(&h, &v).await, Antwort::Text(t) => c.reply(&h, &t).await, Antwort::Fehler(n, t) => c.reply_error(&h, n, &t).await }; if let Err(e) = r { eprintln!("Antwort: {e}") } } Ok(())
    })); if let Err(e) = r { let _ = name.send(Err(e.to_string())); }
}
fn dialog(a: Auftrag, w: Geteilt) -> Dialog {
    let mut d = Dialog { titel: if a.titel.is_empty() { t("Fortschritt").into() } else { a.titel }, text: a.text, fenstersymbol: a.symbol, breite: a.breite, vorgabe: Wahl::Abbruch, teile: vec![Teil::Balken { anteil: Some(0.0), prozent: true, rest: false, seit: Instant::now() }], ..Default::default() }.knopf(Wahl::Abbruch, t("Abbrechen")); anpassen(&mut d, &w.lock().unwrap());
    d.folge = Some(Box::new(move |d, f, l| match f { Fort::Text(s) => d.text = crate::text::qt(&s), Fort::Stand => { let g = w.lock().unwrap(); anpassen(d, &g); if g.selbst_zu && g.hoechst > 0 && g.wert >= g.hoechst { d.wahl = Some(Wahl::Ok); l.ende = true } } Fort::Zu => { d.wahl = Some(Wahl::Ok); l.ende = true } _ => {} })); d
}
fn anpassen(d: &mut Dialog, w: &Werte) { for t in &mut d.teile { if let Teil::Balken { anteil, .. } = t { *anteil = (w.hoechst > 0).then(|| w.wert as f32 / w.hoechst as f32) } } if w.knopf != !d.knoepfe.is_empty() { d.knoepfe.clear(); if w.knopf { d.knoepfe.push(crate::dialog::Knopf { wahl: Wahl::Abbruch, text: t("Abbrechen").into() }) } } }
/// `suidialog fortschritt`: Auftrag auf der Standardeingabe
pub fn fenster() -> Result<(), Fehler> {
    let mut z = String::new(); std::io::stdin().lock().read_line(&mut z)?; let a: Auftrag = serde_json::from_str(&z)?; let w: Geteilt = Arc::new(Mutex::new(Werte { wert: 0, hoechst: a.hoechst.max(0), selbst_zu: false, knopf: true, weg: None, gefragt: Instant::now(), fertig: false })); let (tx, rx) = calloop::channel::channel(); let (n, name) = std::sync::mpsc::channel(); let g = w.clone(); std::thread::spawn(move || dienst(g, tx, n));
    if !crate::kann_zeigen() { return Err("Keine Anzeige".into()) } let name = name.recv_timeout(Duration::from_secs(5))??; println!("{name} /ProgressDialog"); std::io::stdout().flush()?; unsafe { let n = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR); if n >= 0 { for i in 0..3 { libc::dup2(n, i); } if n > 2 { libc::close(n); } } }
    let d = dialog(a, w.clone()).zeigen(Some(rx))?; if d.wahl != Some(Wahl::Ok) {
        // Ein Skript fragt oft erst nach dem nächsten grossen Schritt, ob abgebrochen wurde
        { let mut g = w.lock().unwrap(); g.weg = Some(Instant::now()); g.gefragt = Instant::now() } loop { { let g = w.lock().unwrap(); if g.fertig || g.gefragt.elapsed() > NACHLAUF { break } } std::thread::sleep(Duration::from_millis(200)) }
    } std::thread::sleep(Duration::from_millis(50)); Ok(())
}
#[cfg(test)]
mod tests {
    use super::*; use std::cell::RefCell;
    fn fragen<B: serde::Serialize + zbus::zvariant::DynamicType>(w: &Geteilt, schnitt: &str, was: &str, b: &B) -> (Antwort, Vec<Fort>) { let m = zbus::Message::method_call("/ProgressDialog", "X").unwrap().build(b).unwrap(); let v = RefCell::new(vec![]); let a = aufruf(w, "/ProgressDialog", schnitt, was, &m.body(), &|f| v.borrow_mut().push(f)); (a, v.into_inner()) }
    #[test] fn schnittstelle() {
        let w: Geteilt = Arc::new(Mutex::new(Werte { wert: 0, hoechst: 100, selbst_zu: false, knopf: true, weg: None, gefragt: Instant::now(), fertig: false })); let p = "org.freedesktop.DBus.Properties";
        // So sendet es `qdbus … Set "" value 42`, auch mit Text statt Zahl
        assert_eq!(fragen(&w, p, "Set", &("", "value", Value::from(42i32))), (Antwort::Leer, vec![Fort::Stand])); assert_eq!(w.lock().unwrap().wert, 42); fragen(&w, p, "Set", &(S, "value", Value::from("43"))); assert_eq!(fragen(&w, p, "Get", &("", "value")).0, Antwort::Wert(43i32.into())); fragen(&w, p, "Set", &(S, "maximum", Value::from(200i32))); fragen(&w, p, "Set", &(S, "value", Value::from(500i32))); let g = w.lock().unwrap().clone(); assert_eq!((g.hoechst, g.wert), (200, 200)); fragen(&w, p, "Set", &(S, "autoClose", Value::from(true))); assert!(w.lock().unwrap().selbst_zu);
        assert!(matches!(fragen(&w, p, "Set", &(S, "quatsch", Value::from(1i32))).0, Antwort::Fehler(..))); assert_eq!(fragen(&w, S, "setLabelText", &"Hallo").1, vec![Fort::Text("Hallo".into())]); assert_eq!(fragen(&w, "", "wasCancelled", &()).0, Antwort::Wahr(false)); w.lock().unwrap().weg = Some(Instant::now()); assert_eq!(fragen(&w, S, "wasCancelled", &()).0, Antwort::Wahr(true)); assert!(matches!(fragen(&w, S, "setLabelText", &"x").0, Antwort::Fehler(..))); assert_eq!(fragen(&w, S, "close", &()), (Antwort::Leer, vec![Fort::Zu])); assert!(w.lock().unwrap().fertig);
        assert!(matches!(fragen(&w, "org.freedesktop.DBus.Introspectable", "Introspect", &()).0, Antwort::Text(t) if t.contains("wasCancelled"))); assert!(matches!(fragen(&w, S, "unfug", &()).0, Antwort::Fehler(..)));
    }
}
