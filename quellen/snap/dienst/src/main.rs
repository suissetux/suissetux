// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-snap – Dienst für SuisseTux Snap (Andocken).
//!
//! Läuft als Benutzerdienst auf dem Sitzungsbus unter `org.suissetux.Snap`, Objekt `/org/suissetux/Snap`,
//! Schnittstelle `org.suissetux.Snap1`. Das KWin-Skript „suissetuxsnap“ holt sich hier Einstellungen und
//! Layouts; die SuisseTux-Einstellungen schalten hier die Optionen. Andockgruppen werden nur im Speicher
//! gehalten (wie unter Windows gelten sie für die laufende Sitzung).
//!
//! Zweites Objekt `/org/suissetux/Snap/Events` (Schnittstelle `org.suissetux.SnapEvents1`): Der Fensterrahmen
//! (quellen/rahmen/kwin) meldet hier das Überfahren der Maximieren-Schaltfläche; das KWin-Skript
//! wartet mit `WaitEvent` darauf (langes Warten, höchstens 20 s, danach fragt es neu).
//!
//! Dort meldet auch die Taskleiste (suissetux-schale), über welchem Knopf die Maus ruht (`Preview`); das
//! KWin-Skript zeigt dann lebende Bilder der Fenster.
//!
//! Aufruf ohne Argumente startet den Dienst; `--layouts BREITExHÖHE` gibt die Layouts als JSON aus.

mod config;
mod layouts;

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::object_server::SignalEmitter;

const MAX_GROUPS: usize = 64;
const MAX_GROUP_SIZE: usize = 16;

/// KWin-Fenster-IDs sind UUIDs in geschweiften Klammern: {xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}
fn valid_window_id(id: &str) -> bool {
    let b = id.as_bytes();
    if b.len() != 38 || b[0] != b'{' || b[37] != b'}' {
        return false;
    }
    b[1..37].iter().enumerate().all(|(i, c)| match i {
        8 | 13 | 18 | 23 => *c == b'-',
        _ => c.is_ascii_hexdigit(),
    })
}

struct Snap {
    options: config::Options,
    /// Gruppen-ID → Fenster-IDs
    groups: HashMap<u32, Vec<String>>,
    next_group: u32,
}

#[zbus::interface(name = "org.suissetux.Snap1")]
impl Snap {
    /// Einstellungen als JSON (siehe config::Options)
    fn config(&self) -> String {
        serde_json::to_string(&self.options).unwrap_or_else(|_| "{}".into())
    }

    /// Eine Einstellung schalten. Erlaubt sind nur die bekannten Schlüssel.
    async fn set_option(
        &mut self,
        key: &str,
        value: bool,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        if !config::KEYS.contains(&key) {
            return Err(zbus::fdo::Error::InvalidArgs("unbekannte Einstellung".into()));
        }
        let mut next = self.options.clone();
        next.set(key, value);
        if next == self.options {
            return Ok(());
        }
        config::save(&next).map_err(|e| zbus::fdo::Error::IOError(format!("nicht gespeichert: {e}")))?;
        self.options = next;
        let _ = Self::changed(&emitter).await;
        Ok(())
    }

    /// Layouts für einen Bildschirm, Grösse in logischen Pixeln als „BREITExHÖHE“, Antwort als JSON-Liste.
    /// (Text statt Zahlen, weil KWin-Skripte Zahlen nur als „variant“ senden können.)
    fn layouts(&self, size: &str) -> zbus::fdo::Result<String> {
        let (width, height) = parse_size(size).ok_or_else(|| zbus::fdo::Error::InvalidArgs("ungültige Bildschirmgrösse".into()))?;
        serde_json::to_string(&layouts::for_screen(width, height)).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Fenster, die gemeinsam angedockt wurden, als Andockgruppe merken. Ein Fenster gehört
    /// höchstens zu einer Gruppe; alte Zugehörigkeiten werden ersetzt. Gibt die Gruppen-ID zurück.
    /// `windows`: Fenster-IDs durch Komma getrennt (KWin-Skripte können keine Stringlisten senden).
    fn set_group(&mut self, windows: &str) -> zbus::fdo::Result<u32> {
        if windows.len() > MAX_GROUP_SIZE * 40 {
            return Err(zbus::fdo::Error::InvalidArgs("ungültige Fensterliste".into()));
        }
        let windows: Vec<String> = windows.split(',').map(|w| w.trim().to_string()).collect();
        if windows.len() < 2 || windows.len() > MAX_GROUP_SIZE || !windows.iter().all(|w| valid_window_id(w)) {
            return Err(zbus::fdo::Error::InvalidArgs("ungültige Fensterliste".into()));
        }
        let mut unique = windows.clone();
        unique.sort();
        unique.dedup();
        if unique.len() != windows.len() {
            return Err(zbus::fdo::Error::InvalidArgs("doppelte Fenster".into()));
        }
        for members in self.groups.values_mut() {
            members.retain(|m| !windows.contains(m));
        }
        self.groups.retain(|_, m| m.len() >= 2);
        if self.groups.len() >= MAX_GROUPS {
            // älteste Gruppe verwerfen
            if let Some(oldest) = self.groups.keys().min().copied() {
                self.groups.remove(&oldest);
            }
        }
        self.next_group = self.next_group.wrapping_add(1).max(1);
        self.groups.insert(self.next_group, windows);
        Ok(self.next_group)
    }

    /// Alle Fenster der Gruppe, zu der dieses Fenster gehört (leer, wenn keine)
    fn group_of(&self, window: &str) -> Vec<String> {
        if !valid_window_id(window) {
            return Vec::new();
        }
        self.groups.values().find(|m| m.iter().any(|w| w == window)).cloned().unwrap_or_default()
    }

    /// Fenster aus seiner Gruppe nehmen (z. B. geschlossen oder weggezogen)
    fn forget_window(&mut self, window: &str) {
        if !valid_window_id(window) {
            return;
        }
        for members in self.groups.values_mut() {
            members.retain(|m| m != window);
        }
        self.groups.retain(|_, m| m.len() >= 2);
    }

    /// Alle Gruppen als JSON: [[id, …], …]
    fn groups(&self) -> String {
        let list: Vec<&Vec<String>> = self.groups.values().collect();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    }

    #[zbus(property)]
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    /// Einstellungen haben sich geändert
    #[zbus(signal)]
    async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// Ereignisse vom Fensterrahmen an das KWin-Skript. Nur `&self`-Methoden, damit mehrere Aufrufe
/// gleichzeitig laufen können (das Warten blockiert so nichts anderes).
struct Events {
    /// Laufende Nummer und die jüngsten Ereignisse als JSON; das Skript holt sie der Reihe nach
    last: Mutex<(u64, VecDeque<(u64, String)>)>,
    /// Wartet das KWin-Skript gerade? Zeitpunkt der letzten Anfrage
    asked: Mutex<Option<std::time::Instant>>,
    event: event_listener::Event,
}

const WAIT_LIMIT: Duration = Duration::from_secs(20);

/// Lage der Schaltfläche im Fensterrahmen: endliche, sinnvolle Werte in logischen Pixeln
fn valid_rect(x: f64, y: f64, w: f64, h: f64) -> bool {
    [x, y, w, h].iter().all(|v| v.is_finite())
        && (0.0..=16384.0).contains(&x)
        && (0.0..=16384.0).contains(&y)
        && (1.0..=512.0).contains(&w)
        && (1.0..=512.0).contains(&h)
}

#[zbus::interface(name = "org.suissetux.SnapEvents1")]
impl Events {
    /// Maximieren-Schaltfläche überfahren (true) oder verlassen (false)
    fn maximize_hover(&self, hovered: bool, x: f64, y: f64, w: f64, h: f64) -> zbus::fdo::Result<()> {
        if !valid_rect(x, y, w, h) {
            return Err(zbus::fdo::Error::InvalidArgs("ungültige Lage".into()));
        }
        self.push(serde_json::json!({ "type": "maximizeHover", "hovered": hovered, "x": x, "y": y, "w": w, "h": h }));
        Ok(())
    }

    /// Vorschau der Fenster einer App über der Taskleiste zeigen; leerer Text = wegnehmen.
    /// `false`: Das KWin-Skript hört nicht zu, die Leiste zeigt dann nur den Namen.
    fn preview(&self, request: &str) -> zbus::fdo::Result<bool> {
        let request = if request.is_empty() {
            None
        } else {
            Some(Preview::parse(request).ok_or_else(|| zbus::fdo::Error::InvalidArgs("ungültige Vorschau".into()))?)
        };
        self.push(match request {
            Some(p) => serde_json::json!({ "type": "preview", "screen": p.screen, "x": p.x, "y": p.y, "w": p.w, "h": p.h,
                                           "dark": p.dark, "colors": p.colors, "windows": p.windows }),
            None => serde_json::json!({ "type": "preview", "windows": [] }),
        });
        Ok(self.asked.lock().ok().and_then(|a| *a).is_some_and(|a| a.elapsed() < WAIT_LIMIT + Duration::from_secs(2)))
    }

    /// Wartet auf ein Ereignis nach Nummer `after` (als Text, weil KWin-Skripte Zahlen als double
    /// senden). Liefert das Ereignis als JSON oder nach 20 s `{"seq":N}` ohne Typ.
    async fn wait_event(&self, after: &str) -> zbus::fdo::Result<String> {
        let after: u64 = after.parse().map_err(|_| zbus::fdo::Error::InvalidArgs("Nummer erwartet".into()))?;
        if let Ok(mut a) = self.asked.lock() {
            *a = Some(std::time::Instant::now());
        }
        let deadline = async_io::Timer::after(WAIT_LIMIT);
        let wait = async {
            loop {
                let listener = self.event.listen();
                if let Some(ev) = self.newer(after) {
                    return ev;
                }
                listener.await;
                if let Some(ev) = self.newer(after) {
                    return ev;
                }
            }
        };
        let timeout = async {
            deadline.await;
            let seq = self.last.lock().map(|l| l.0).unwrap_or(0);
            serde_json::json!({ "seq": seq }).to_string()
        };
        Ok(futures_lite::future::or(wait, timeout).await)
    }
}

impl Events {
    fn new() -> Self {
        Self { last: Mutex::new((0, VecDeque::new())), asked: Mutex::new(None), event: event_listener::Event::new() }
    }

    fn push(&self, mut event: serde_json::Value) {
        if let Ok(mut last) = self.last.lock() {
            last.0 += 1;
            let seq = last.0;
            event["seq"] = seq.into();
            last.1.push_back((seq, event.to_string()));
            while last.1.len() > 32 {
                last.1.pop_front();
            }
        }
        self.event.notify(usize::MAX);
    }

    fn newer(&self, after: u64) -> Option<String> {
        let last = self.last.lock().ok()?;
        // Nach einem Neustart des Dienstes beginnt die Zählung neu: dann sofort das aktuelle liefern
        if last.0 < after {
            return last.1.back().map(|e| e.1.clone());
        }
        last.1.iter().find(|e| e.0 > after).map(|e| e.1.clone())
    }
}

/// Anfrage der Taskleiste: Bildschirm, Lage des Knopfs darauf (logische Pixel), Farben, Fenster
#[derive(serde::Deserialize)]
struct Preview {
    screen: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    dark: bool,
    /// Farben des gewählten Designs; fehlt beim Grunddesign
    #[serde(default)]
    colors: Option<Palette>,
    windows: Vec<String>,
}

/// Jede Farbe als `#RRGGBB`
#[derive(serde::Deserialize, serde::Serialize)]
struct Palette {
    card: String,
    line: String,
    ink: String,
    soft: String,
    accent: String,
}

impl Palette {
    fn valid(&self) -> bool {
        [&self.card, &self.line, &self.ink, &self.soft, &self.accent].iter().all(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()))
    }
}

impl Preview {
    fn parse(text: &str) -> Option<Self> {
        if text.len() > 8192 {
            return None;
        }
        let mut p: Self = serde_json::from_str(text).ok()?;
        // Das Fensterprotokoll nennt die Kennung mit oder ohne Klammern
        for w in &mut p.windows {
            if !w.starts_with('{') {
                *w = format!("{{{w}}}");
            }
        }
        let gut = valid_rect(p.x, p.y, p.w, p.h) && p.screen.len() <= 128 && (1..=64).contains(&p.windows.len()) && p.windows.iter().all(|w| valid_window_id(w)) && p.colors.as_ref().is_none_or(Palette::valid);
        gut.then_some(p)
    }
}

/// „2560x1080“ → (2560, 1080), nur sinnvolle Grössen
fn parse_size(size: &str) -> Option<(u32, u32)> {
    if size.len() > 11 {
        return None;
    }
    let (w, h) = size.split_once('x')?;
    let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
    ((200..=32768).contains(&w) && (200..=32768).contains(&h)).then_some((w, h))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Der Anmeldebildschirm hat ein eigenes KWin mit denselben Skripten; dort gibt es nichts anzudocken
    if std::os::unix::fs::MetadataExt::uid(&std::fs::metadata("/proc/self").expect("/proc")) < 1000 { return }
    if args.len() == 3 && args[1] == "--layouts" {
        match parse_size(&args[2]) {
            Some((w, h)) => {
                println!("{}", serde_json::to_string_pretty(&layouts::for_screen(w, h)).unwrap_or_default());
                return;
            }
            _ => {
                eprintln!("Aufruf: suissetux-snap --layouts BREITExHÖHE");
                std::process::exit(2);
            }
        }
    }
    if args.len() > 1 {
        eprintln!("Aufruf: suissetux-snap [--layouts BREITExHÖHE]");
        std::process::exit(2);
    }

    let snap = Snap { options: config::load(), groups: HashMap::new(), next_group: 0 };
    let conn = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.serve_at("/org/suissetux/Snap", snap))
        .and_then(|b| {
            b.serve_at(
                "/org/suissetux/Snap/Events",
                Events::new(),
            )
        })
        .and_then(|b| b.build());
    let conn = match conn {
        Ok(c) => c,
        Err(e) => {
            eprintln!("suissetux-snap: Sitzungsbus nicht erreichbar: {e}");
            std::process::exit(1);
        }
    };
    // Nicht in die Warteschlange stellen: läuft schon ein Dienst, beendet sich dieser.
    match conn.request_name_with_flags("org.suissetux.Snap", RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner) | Ok(RequestNameReply::AlreadyOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => {
            eprintln!("suissetux-snap: läuft bereits");
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("suissetux-snap: Name nicht erhalten: {e}");
            std::process::exit(1);
        }
    }
    loop {
        // Die Anfragen bearbeitet zbus in seinem eigenen Thread.
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_rects() {
        assert!(valid_rect(1200.0, 4.0, 32.0, 32.0));
        assert!(!valid_rect(f64::NAN, 4.0, 32.0, 32.0));
        assert!(!valid_rect(-1.0, 4.0, 32.0, 32.0));
        assert!(!valid_rect(10.0, 4.0, 0.0, 32.0));
        assert!(!valid_rect(10.0, 4.0, 32.0, 9999.0));
    }

    #[test]
    fn events_in_order() {
        let e = Events::new();
        assert!(e.newer(0).is_none());
        for n in 0..40 {
            e.push(serde_json::json!({ "type": "t", "n": n }));
        }
        let hole = |after| serde_json::from_str::<serde_json::Value>(&e.newer(after).unwrap()).unwrap()["seq"].as_u64().unwrap();
        assert_eq!((hole(0), hole(9), hole(39)), (9, 10, 40), "älteste verfallen, sonst nichts übersprungen");
        assert!(e.newer(40).is_none());
        assert_eq!(hole(500), 40, "Dienst neu gestartet");
    }

    #[test]
    fn previews() {
        let id = "0a1b2c3d-1111-2222-3333-444455556666";
        let p = |w: &str, x: f64| format!(r#"{{"screen":"DP-1","x":{x},"y":1000,"w":48,"h":48,"dark":false,"windows":[{w}]}}"#);
        assert_eq!(Preview::parse(&p(&format!("\"{id}\""), 10.0)).unwrap().windows, [format!("{{{id}}}")]);
        assert!(Preview::parse(&p(&format!("\"{{{id}}}\""), 10.0)).is_some());
        for schlecht in [p("", 10.0), p("\"x\"", 10.0), p(&format!("\"{id}\""), -5.0), "{}".into(), "x".into()] {
            assert!(Preview::parse(&schlecht).is_none(), "{schlecht}");
        }
        let f = |c: &str| p(&format!("\"{id}\""), 10.0).replace("\"windows\"", &format!(r#""colors":{c},"windows""#));
        assert!(Preview::parse(&f("null")).unwrap().colors.is_none());
        assert_eq!(Preview::parse(&f(r##"{"card":"#2F2620","line":"#FF8530","ink":"#FAF4EF","soft":"#57392A","accent":"#FFA364"}"##)).unwrap().colors.unwrap().accent, "#FFA364");
        assert!(Preview::parse(&f(r##"{"card":"red","line":"#FF8530","ink":"#FAF4EF","soft":"#57392A","accent":"#FFA364"}"##)).is_none());
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("2560x1080"), Some((2560, 1080)));
        assert_eq!(parse_size("10x10"), None);
        assert_eq!(parse_size("2560x1080x5"), None);
        assert_eq!(parse_size("-5x100"), None);
    }

    #[test]
    fn window_ids() {
        assert!(valid_window_id("{0a1b2c3d-1111-2222-3333-444455556666}"));
        assert!(!valid_window_id("0a1b2c3d-1111-2222-3333-444455556666"));
        assert!(!valid_window_id("{0a1b2c3d-1111-2222-3333-44445555666g}"));
        assert!(!valid_window_id("{../../etc/passwd-aaaa-bbbb-cccc-dddddd}"));
    }

    #[test]
    fn groups_replace_membership() {
        let mut s = Snap { options: config::Options::default(), groups: HashMap::new(), next_group: 0 };
        let a = "{00000000-0000-0000-0000-00000000000a}".to_string();
        let b = "{00000000-0000-0000-0000-00000000000b}".to_string();
        let c = "{00000000-0000-0000-0000-00000000000c}".to_string();
        s.set_group(&format!("{a},{b}")).unwrap();
        s.set_group(&format!("{b},{c}")).unwrap();
        assert!(s.group_of(&a).is_empty(), "a ist allein und damit in keiner Gruppe mehr");
        assert_eq!(s.group_of(&c), vec![b.clone(), c.clone()]);
        assert!(s.set_group(&format!("{a},{a}")).is_err());
        assert!(s.set_group(&format!("{a}")).is_err());
        assert!(s.set_group("x,y").is_err());
        s.forget_window(&b);
        assert!(s.group_of(&c).is_empty());
    }
}
