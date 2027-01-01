// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! D-Bus: eigene Schnittstelle `org.suissetux.Calendar1` und Aufrufe an den Hintergrunddienst
//! `org.suissetux.Calendar.Dienst`. Beschrieben in `SCHNITTSTELLE.md`.
//!
//! Zwei Prozesse bieten dieselbe Schnittstelle an:
//! - `org.suissetux.Calendar` – die Übersicht über der Leiste (startet bei Bedarf über D-Bus und
//!   bleibt danach bereit). Sie ist die Adresse für andere Programme.
//! - `org.suissetux.Calendar.Window` – das Hauptfenster (läuft nur, solange es offen ist).
//!
//! Was der eine Prozess nicht selbst zeigt, reicht er an den anderen weiter.

use mk_core::i18n::{Tx, tf};
use std::sync::Mutex;

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use tokio::sync::OnceCell;
use zbus::Connection;

use crate::app::Remote;

pub const POPUP_NAME: &str = "org.suissetux.Calendar";
pub const WINDOW_NAME: &str = "org.suissetux.Calendar.Window";
pub const UI_PATH: &str = "/org/suissetux/Calendar";
pub const UI_IFACE: &str = "org.suissetux.Calendar1";
pub const DAEMON_NAME: &str = "org.suissetux.Calendar.Dienst";
pub const DAEMON_PATH: &str = "/org/suissetux/Calendar/Dienst";
pub const DAEMON_IFACE: &str = "org.suissetux.Calendar.Dienst1";

static SENDER: Mutex<Option<mpsc::UnboundedSender<Remote>>> = Mutex::new(None);
static RECEIVER: Mutex<Option<mpsc::UnboundedReceiver<Remote>>> = Mutex::new(None);
static CONN: OnceCell<Connection> = OnceCell::const_new();

fn send(r: Remote) {
    if let Some(s) = SENDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = s.unbounded_send(r);
    }
}

fn ensure_channel() {
    let mut s = SENDER.lock().unwrap_or_else(|e| e.into_inner());
    if s.is_none() {
        let (tx, rx) = mpsc::unbounded();
        *s = Some(tx);
        *RECEIVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(rx);
    }
}

/// Strom der Befehle von aussen (für `Subscription::run`).
pub fn remote_stream() -> impl Stream<Item = Remote> {
    ensure_channel();
    let rx = RECEIVER.lock().unwrap_or_else(|e| e.into_inner()).take();
    match rx {
        Some(rx) => iced::futures::stream::StreamExt::boxed(rx),
        None => iced::futures::stream::StreamExt::boxed(iced::futures::stream::pending()),
    }
}

struct Oberflaeche;

/// Angaben von aussen sind unsicher: Länge begrenzen, Inhalt prüft der Empfänger.
fn kurz(s: String, max: usize, f: impl FnOnce(String) -> Remote) -> zbus::fdo::Result<()> {
    if s.len() > max {
        return Err(zbus::fdo::Error::InvalidArgs(Tx::InputTooLong.s().into()));
    }
    send(f(s));
    Ok(())
}

fn tag(s: String, f: impl FnOnce(String) -> Remote) -> zbus::fdo::Result<()> {
    if chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").is_err() {
        return Err(zbus::fdo::Error::InvalidArgs(tf!(BadDate, s.chars().take(40).collect::<String>())));
    }
    send(f(s));
    Ok(())
}

#[zbus::interface(name = "org.suissetux.Calendar1")]
impl Oberflaeche {
    async fn toggle_popup(&self) {
        send(Remote::TogglePopup);
    }
    /// Wie `TogglePopup`; `free` = so viele Punkte Luft lässt die Taskleiste gerade unter sich
    async fn toggle_popup_above(&self, free: u32) {
        send(Remote::TogglePopupAbove(free.min(400)));
    }
    /// Übersicht mit diesem Tag öffnen; leer = heute
    async fn show_popup(&self, date: String) -> zbus::fdo::Result<()> {
        if date.trim().is_empty() {
            send(Remote::ShowPopup(None));
            return Ok(());
        }
        tag(date, |d| Remote::ShowPopup(Some(d)))
    }
    async fn hide_popup(&self) {
        send(Remote::HidePopup);
    }
    async fn show_main(&self) {
        send(Remote::ShowMain);
    }
    async fn show_date(&self, date: String) -> zbus::fdo::Result<()> {
        tag(date, Remote::ShowDate)
    }
    async fn show_item(&self, item_id: String) -> zbus::fdo::Result<()> {
        kurz(item_id, 256, Remote::ShowItem)
    }
    /// Ein bestimmtes Vorkommen: Beginn als RFC 3339 oder JJJJ-MM-TT
    async fn show_occurrence(&self, item_id: String, start: String) -> zbus::fdo::Result<()> {
        if start.len() > 64 {
            return Err(zbus::fdo::Error::InvalidArgs(Tx::InputTooLong.s().into()));
        }
        kurz(item_id, 256, |id| Remote::ShowOccurrence(id, start))
    }
    async fn new_event(&self) {
        send(Remote::NewEvent);
    }
    /// Neuer Termin: JJJJ-MM-TT oder JJJJ-MM-TTThh:mm
    async fn new_event_at(&self, start: String) -> zbus::fdo::Result<()> {
        kurz(start, 32, Remote::NewEventAt)
    }
    async fn new_task(&self) {
        send(Remote::NewTask);
    }
    /// Neue Aufgabe, fällig am: JJJJ-MM-TT oder JJJJ-MM-TTThh:mm
    async fn new_task_at(&self, due: String) -> zbus::fdo::Result<()> {
        kurz(due, 32, Remote::NewTaskAt)
    }
    async fn show_settings(&self) {
        send(Remote::Settings);
    }
    async fn open_uri(&self, uri: String) -> zbus::fdo::Result<()> {
        kurz(uri, 4096, Remote::OpenUri)
    }
}

pub(crate) async fn session() -> zbus::Result<Connection> {
    CONN.get_or_try_init(|| async { Connection::session().await }).await.cloned()
}

/// Gehört der Befehl zur Übersicht (sonst zum Hauptfenster)?
pub fn is_popup(r: &Remote) -> bool {
    matches!(r, Remote::TogglePopup | Remote::TogglePopupAbove(_) | Remote::ShowPopup(_) | Remote::HidePopup)
}

/// Methodenname und Argumente zu einem Befehl.
pub fn method_for(r: &Remote) -> (&'static str, Vec<String>) {
    match r {
        // Die Angabe zur Leiste kommt nur vom Desktop selbst
        Remote::TogglePopup | Remote::TogglePopupAbove(_) => ("TogglePopup", vec![]),
        Remote::ShowPopup(d) => ("ShowPopup", vec![d.clone().unwrap_or_default()]),
        Remote::HidePopup => ("HidePopup", vec![]),
        Remote::ShowMain => ("ShowMain", vec![]),
        Remote::ShowItem(s) => ("ShowItem", vec![s.clone()]),
        Remote::ShowOccurrence(i, s) => ("ShowOccurrence", vec![i.clone(), s.clone()]),
        Remote::ShowDate(s) => ("ShowDate", vec![s.clone()]),
        Remote::NewEvent => ("NewEvent", vec![]),
        Remote::NewEventAt(s) => ("NewEventAt", vec![s.clone()]),
        Remote::NewTask => ("NewTask", vec![]),
        Remote::NewTaskAt(s) => ("NewTaskAt", vec![s.clone()]),
        Remote::Settings => ("ShowSettings", vec![]),
        Remote::OpenUri(s) => ("OpenUri", vec![s.clone()]),
    }
}

async fn call(conn: &Connection, name: &str, r: &Remote) -> zbus::Result<()> {
    let (m, a) = method_for(r);
    match a.as_slice() {
        [] => conn.call_method(Some(name), UI_PATH, Some(UI_IFACE), m, &()).await,
        [x] => conn.call_method(Some(name), UI_PATH, Some(UI_IFACE), m, &(x,)).await,
        [x, y, ..] => conn.call_method(Some(name), UI_PATH, Some(UI_IFACE), m, &(x, y)).await,
    }
    .map(|_| ())
}

async fn owned(conn: &Connection, name: &str) -> bool {
    conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(name,))
        .await
        .ok()
        .and_then(|m| m.body().deserialize::<bool>().ok())
        .unwrap_or(false)
}

/// Ergebnis einer Weitergabe
#[derive(Debug, PartialEq)]
pub enum Forward {
    Done,
    /// Niemand ist zuständig: dieser Prozess soll die Aufgabe selbst übernehmen
    NotRunning,
    Failed(String),
}

fn unbekannt(e: &zbus::Error) -> bool {
    matches!(e, zbus::Error::MethodError(n, _, _) if n.contains("ServiceUnknown") || n.contains("NameHasNoOwner"))
}

/// Reicht Befehle an die Übersicht weiter; D-Bus startet sie bei Bedarf.
pub async fn forward_to_popup(cmds: &[Remote]) -> Forward {
    // Eigene Verbindung: der Aufruf läuft auch vor dem Start der Oberfläche in einem kurzlebigen Umfeld.
    let Ok(conn) = Connection::session().await else { return Forward::NotRunning };
    for c in cmds {
        match call(&conn, POPUP_NAME, c).await {
            Ok(()) => {}
            Err(e) if unbekannt(&e) => return Forward::NotRunning,
            Err(e) => return Forward::Failed(e.to_string()),
        }
    }
    Forward::Done
}

/// Reicht Befehle an ein offenes Hauptfenster weiter (startet keines).
pub async fn forward_to_window(cmds: &[Remote]) -> Forward {
    let Ok(conn) = Connection::session().await else { return Forward::NotRunning };
    if !owned(&conn, WINDOW_NAME).await {
        return Forward::NotRunning;
    }
    for c in cmds {
        match call(&conn, WINDOW_NAME, c).await {
            Ok(()) => {}
            Err(e) if unbekannt(&e) => return Forward::NotRunning,
            Err(e) => return Forward::Failed(e.to_string()),
        }
    }
    Forward::Done
}

/// Aus der Übersicht: Befehl ans Hauptfenster; ist keines offen, wird es gestartet.
/// D-Bus startet es als eigenen Dienst, damit es nicht am Prozess der Übersicht hängt.
pub async fn open_in_window(r: Remote) {
    let Ok(conn) = session().await else { return start_window(&r) };
    if let Err(e) = call(&conn, WINDOW_NAME, &r).await {
        tracing::info!("Hauptfenster nicht über D-Bus erreichbar ({e}), wird direkt gestartet");
        start_window(&r);
    }
}

fn start_window(r: &Remote) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "suicalendar".into());
    let mut c = std::process::Command::new(exe);
    match r {
        Remote::ShowItem(id) | Remote::ShowOccurrence(id, _) => c.args(["--item", id]),
        Remote::ShowDate(d) => c.args(["--datum", d]),
        Remote::NewEvent => c.arg("--neu"),
        Remote::NewEventAt(s) => c.args(["--neu", "--datum", s.get(..10).unwrap_or(s)]),
        Remote::NewTask => c.arg("--aufgabe"),
        Remote::NewTaskAt(s) => c.args(["--aufgabe", "--datum", s.get(..10).unwrap_or(s)]),
        Remote::Settings => c.arg("--einstellungen"),
        Remote::OpenUri(u) => c.arg(u),
        _ => &mut c,
    };
    // Der Zeichenweg der Übersicht gilt nur für sie (siehe main.rs)
    if std::env::var_os("ICED_BACKEND").is_some_and(|b| b == "tiny-skia") {
        c.env_remove("ICED_BACKEND");
    }
    match c.stdin(std::process::Stdio::null()).spawn() {
        // Beendetes Kind einsammeln, damit kein Zombie bleibt
        Ok(mut k) => {
            std::thread::spawn(move || k.wait());
        }
        Err(e) => tracing::warn!("Hauptfenster startet nicht: {e}"),
    }
}

/// Meldet diesen Prozess unter `name` an und hält die Verbindung in einem eigenen Faden offen.
/// Kehrt erst zurück, wenn der Name vergeben ist: `false` = ein anderer Prozess war schneller.
pub fn serve(name: &'static str) -> bool {
    ensure_channel();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build() else {
            let _ = tx.send(true);
            return;
        };
        rt.block_on(async {
            let b = zbus::connection::Builder::session().name(name).allow_name_replacements(false).replace_existing_names(false).serve_at(UI_PATH, Oberflaeche).build().await;
            match b {
                Ok(conn) => {
                    let _ = tx.send(true);
                    let mut strom = zbus::MessageStream::from(&conn);
                    while iced::futures::StreamExt::next(&mut strom).await.is_some() {}
                    tracing::warn!("Verbindung zum Sitzungsbus beendet");
                    if name == POPUP_NAME {
                        // Ohne Sitzungsbus kann niemand mehr die Übersicht rufen
                        std::process::exit(0);
                    }
                }
                Err(zbus::Error::NameTaken) => {
                    let _ = tx.send(false);
                }
                Err(e) => {
                    tracing::warn!("D-Bus-Name nicht verfügbar: {e}");
                    let _ = tx.send(true);
                }
            }
        });
    });
    rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap_or(true)
}

/// Ruft eine Methode des Dienstes auf; Rückgabe als Text (leer bei `()`).
pub async fn call_daemon_string<B>(method: &'static str, body: B) -> Result<String, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType + Send + Sync,
{
    let conn = session().await.map_err(|e| tf!(BusUnreachable, e))?;
    let fut = conn.call_method(Some(DAEMON_NAME), DAEMON_PATH, Some(DAEMON_IFACE), method, &body);
    let reply = tokio::time::timeout(std::time::Duration::from_secs(120), fut)
        .await
        .map_err(|_| Tx::DaemonTimeout.s().to_string())?
        .map_err(|e| {
            if unbekannt(&e) {
                return Tx::DaemonNotRunning.s().to_string();
            }
            match e {
                zbus::Error::MethodError(name, msg, _) => msg.unwrap_or_else(|| name.to_string()),
                other => other.to_string(),
            }
        })?;
    let b = reply.body();
    Ok(b.deserialize::<String>().unwrap_or_default())
}
