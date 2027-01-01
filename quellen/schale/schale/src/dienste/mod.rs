// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Dienste im Hintergrund: Netz, Bluetooth, Strom, Mitteilungen, Infobereich, Tasten, Starten, Wetter, Suche.
//! Sie laufen in einem eigenen Faden und reden nur über `Ereignis` und `Befehl` mit der Oberfläche.
pub mod ablage; mod bluetooth; pub mod dateien; pub mod drucker; mod energie; mod geraete; mod handy; mod infobereich; mod kabel; mod kuerzel; mod laufwerk; pub mod mitteilungen; mod netz; mod rahmen; mod starten; mod strom; pub mod ton; mod uhr; pub mod updates; mod xwerte;
use crate::daten::{Befehl, Ereignis};
use calloop::channel::Sender;
use tokio::sync::mpsc;
use zbus::{Connection, zvariant::OwnedValue};
use std::{collections::HashMap, time::Duration};

pub type Ev = Sender<Ereignis>;
pub type Werte = HashMap<String, OwnedValue>;
pub type Fehler = Box<dyn std::error::Error + Send + Sync>;

pub struct Dienste { tx: mpsc::UnboundedSender<Befehl> }
impl Dienste { pub fn tun(&self, b: Befehl) { let _ = self.tx.send(b); } }

pub fn beginnen(ev: Ev) -> Dienste {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::Builder::new().name("dienste".into()).spawn(move || {
        let r = tokio::runtime::Builder::new_current_thread().enable_all().max_blocking_threads(6).thread_keep_alive(Duration::from_secs(5)).build().expect("tokio");
        r.block_on(haupt(ev, rx));
    }).expect("Faden");
    Dienste { tx }
}
/// Wert aus einer Eigenschaftenliste
pub fn wert<T: TryFrom<OwnedValue>>(w: &Werte, k: &str) -> Option<T> { w.get(k).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok()) }
pub async fn alle_werte(c: &Connection, ziel: &str, pfad: &str, schnittstelle: &str) -> Result<Werte, Fehler> {
    Ok(tokio::time::timeout(Duration::from_secs(5), c.call_method(Some(ziel), pfad, Some("org.freedesktop.DBus.Properties"), "GetAll", &(schnittstelle,))).await??.body().deserialize()?)
}
pub async fn setzen(c: &Connection, ziel: &str, pfad: &str, schnittstelle: &str, name: &str, w: zbus::zvariant::Value<'_>) -> Result<(), Fehler> { c.call_method(Some(ziel), pfad, Some("org.freedesktop.DBus.Properties"), "Set", &(schnittstelle, name, w)).await?; Ok(()) }
/// Hört auf Signale nach Regel und ruft `neu` nach kurzer Ruhe einmal auf. `anstoss` löst dasselbe von Hand aus.
pub async fn beobachten<F, Fut>(c: &Connection, regeln: &[&str], mut anstoss: Option<mpsc::UnboundedReceiver<()>>, mut neu: F) -> Result<(), Fehler> where F: FnMut() -> Fut, Fut: Future<Output = ()> {
    use futures_lite::StreamExt;
    let (tx, mut rx) = mpsc::channel::<()>(1); let mut faeden = tokio::task::JoinSet::new();
    for r in regeln { let mut s = zbus::MessageStream::for_match_rule(*r, c, Some(64)).await?; let tx = tx.clone(); faeden.spawn(async move { while s.next().await.is_some() { let _ = tx.try_send(()); } }); }
    neu().await;
    loop {
        match &mut anstoss { Some(a) => tokio::select! { _ = rx.recv() => {}, x = a.recv() => if x.is_none() { return Ok(()) } }, None => { rx.recv().await; } }
        tokio::time::sleep(Duration::from_millis(120)).await; while rx.try_recv().is_ok() {} if let Some(a) = &mut anstoss { while a.try_recv().is_ok() {} }
        neu().await;
    }
}
fn protokoll(was: &str, r: Result<(), Fehler>) { if let Err(e) = r { eprintln!("{was}: {e}") } }

async fn haupt(ev: Ev, mut rx: mpsc::UnboundedReceiver<Befehl>) {
    let sitzung = Connection::session().await.map_err(|e| eprintln!("Sitzungsbus: {e}")).ok();
    let system = Connection::system().await.map_err(|e| eprintln!("Systembus: {e}")).ok();
    let (netz, bt) = (mpsc::unbounded_channel(), mpsc::unbounded_channel()); let (netz_tx, bt_tx) = (netz.0, bt.0);
    let (mut mt, mut info, mut kraft) = (None, None, None);
    let (druck_tx, druck_rx) = mpsc::unbounded_channel(); { let e = ev.clone(); tokio::spawn(async move { protokoll("Drucker", drucker::laufen(e, druck_rx).await) }); } let (handy_tx, handy_rx) = mpsc::unbounded_channel();
    if let Some(c) = &sitzung { let (c, e) = (c.clone(), ev.clone()); tokio::spawn(async move { protokoll("Handy", handy::laufen(&c, e, handy_rx).await) }); }
    let (hell_tx, hell_rx) = mpsc::unbounded_channel();
    if let Some(c) = &sitzung {
        mt = mitteilungen::beginnen(c, ev.clone()).await.map_err(|e| eprintln!("Mitteilungsdienst: {e}")).ok();
        info = infobereich::beginnen(c, ev.clone()).await.map_err(|e| eprintln!("Infobereich: {e}")).ok();
        let c2 = c.clone(); tokio::spawn(async move { protokoll("Tablet-Modus", rahmen::tablet(&c2).await) });
        let g = energie::beginnen(c, system.as_ref(), ev.clone()); kraft = Some(g.clone()); protokoll("Fensterrahmen", rahmen::beginnen(c, g, ev.clone()).await); protokoll("Ein-/Aus-Taste", rahmen::abfrage(c, ev.clone()).await);
        let (c2, e2) = (c.clone(), ev.clone()); tokio::spawn(async move { protokoll("Tastenkürzel", kuerzel::laufen(&c2, e2).await) });
        let (c2, s2, e2) = (c.clone(), system.clone(), ev.clone()); tokio::spawn(async move { protokoll("Helligkeit", strom::helligkeit(&c2, s2, e2, hell_rx).await) });
    }
    if let Some(s) = &system {
        let (c, e) = (s.clone(), ev.clone()); tokio::spawn(async move { protokoll("Netz", netz::laufen(&c, e, netz.1).await) });
        let (c, e) = (s.clone(), ev.clone()); tokio::spawn(async move { protokoll("Bluetooth", bluetooth::laufen(&c, e, bt.1).await) });
        let (c, e) = (s.clone(), ev.clone()); tokio::spawn(async move { protokoll("Akku", strom::akku(&c, e).await) });
        let (c, e) = (s.clone(), ev.clone()); tokio::spawn(async move { protokoll("Uhr", uhr::zone(&c, e).await) });
        let (c, si, e) = (s.clone(), sitzung.clone(), ev.clone()); tokio::spawn(async move { protokoll("Laufwerke", laufwerk::einhaengen(&c, si, e).await) });
        let (c, e) = (s.clone(), ev.clone()); tokio::spawn(async move { protokoll("Anmeldedienst", strom::anmeldedienst(&c, e).await) });
    }
    { let e = ev.clone(); std::thread::Builder::new().name("uhr".into()).stack_size(128 * 1024).spawn(move || uhr::gestellt(e)).ok(); }
    std::thread::spawn(xwerte::laufen); { let e = ev.clone(); std::thread::Builder::new().name("usb".into()).stack_size(256 * 1024).spawn(move || geraete::laufen(e)).ok(); }
    tokio::spawn(updates::laufen(ev.clone(), || kern::einstellungen::Einstellungen::nachlesen().is_none_or(|e| e.update_erinnerung)));
    { let e = ev.clone(); std::thread::spawn(move || starten::apps_beobachten(e)); let e = ev.clone(); std::thread::spawn(move || starten::einstellungen_beobachten(e)); }
    let tisch_tx = { let (tx, rx) = std::sync::mpsc::channel(); let (e, t) = (ev.clone(), tx.clone()); std::thread::spawn(move || dateien::beobachten(e, rx, t)); tx };
    let suche = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    while let Some(b) = rx.recv().await {
        let (ev, si, sy) = (ev.clone(), sitzung.clone(), system.clone());
        match b {
            Befehl::WlanAn(_) | Befehl::WlanSuchen | Befehl::WlanVerbinden(..) | Befehl::WlanTrennen | Befehl::KabelAn(_) | Befehl::Flugmodus(_) | Befehl::Vpn(..) => { if let (Befehl::Flugmodus(an), Some(c)) = (&b, sy) { let an = *an; tokio::spawn(async move { protokoll("Bluetooth", bluetooth::an(&c, !an).await) }); } let _ = netz_tx.send(b); }
            Befehl::Drucker(w) => { let _ = druck_tx.send(w); } Befehl::Handy(h, w) => { let _ = handy_tx.send((h, w)); }
            Befehl::BluetoothAn(_) | Befehl::BluetoothVerbinden(..) => { let _ = bt_tx.send(b); }
            Befehl::Helligkeit(v) => { let _ = hell_tx.send(v); }
            Befehl::Blockieren(an) => if let Some(g) = kraft.clone() { tokio::spawn(async move { if let Err(e) = g.blockieren(an).await { eprintln!("Energie: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); },
            Befehl::Leistung(p) => if let Some(c) = sy { tokio::spawn(async move { if let Err(e) = energie::leistung(&c, &p).await { eprintln!("Leistung: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); },
            Befehl::MitteilungZu(id, grund) => if let Some(m) = &mt { m.zu(id, grund).await },
            Befehl::MitteilungAktion(id, a, marke) => if let Some(m) = &mt { m.aktion(id, &a, marke).await },
            Befehl::InfoKlick(..) | Befehl::InfoMitte(..) | Befehl::InfoRad(..) | Befehl::InfoMenue(_) | Befehl::InfoPunkt(..) => if let (Some(i), Some(c)) = (&info, si) { let i = i.clone(); tokio::spawn(async move { protokoll("Infobereich", i.tun(&c, b, &ev).await) }); },
            Befehl::Starten { id, befehl, ordner, marke } => { tokio::spawn(async move { if let Err(e) = starten::starten(si.as_ref(), &id, &befehl, &ordner, marke.as_deref()).await { eprintln!("{id}: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("App liess sich nicht starten").into())); } }); }
            Befehl::Sperren => { tokio::spawn(async move { protokoll("Sperren", strom::sperren(sy.as_ref(), si.as_ref()).await) }); }
            Befehl::Standby => if let Some(c) = sy { tokio::spawn(async move { if let Err(e) = strom::anmelde(&c, "Suspend", &(true,)).await { eprintln!("Standby: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); },
            Befehl::Ruhezustand => if let Some(c) = sy { tokio::spawn(async move { if let Err(e) = strom::anmelde(&c, "Hibernate", &(true,)).await { eprintln!("Ruhezustand: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); },
            Befehl::BenutzerWechseln => { tokio::spawn(async move { if let Err(e) = strom::wechseln(sy.as_ref(), si.as_ref()).await { eprintln!("Benutzer wechseln: {e}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); }
            Befehl::Kwinkuerzel(n) => if let Some(c) = si { tokio::spawn(async move { protokoll("KWin", kuerzel::kwin(&c, n).await) }); },
            Befehl::Kopieren(t) => { tokio::task::spawn_blocking(move || { use std::io::Write; if let Ok(mut k) = std::process::Command::new("wl-copy").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() { if let Some(mut e) = k.stdin.take() { let _ = e.write_all(t.as_bytes()); } let _ = k.wait(); } }); }
            Befehl::DateiKann(n, v) => { tokio::spawn(async move { let a = tokio::time::timeout(Duration::from_millis(900), tokio::process::Command::new("suissetux-aktion").arg("kann").args(&v).stdin(std::process::Stdio::null()).kill_on_drop(true).output()).await; let v = match a { Ok(Ok(o)) if o.status.success() => String::from_utf8_lossy(&o.stdout).split_whitespace().map(String::from).collect(), _ => vec![] }; let _ = ev.send(Ereignis::DateiKann(n, v)); }); }
            Befehl::AllesNeu => { let _ = netz_tx.send(Befehl::WlanSuchen); let _ = druck_tx.send(crate::daten::Druckwunsch::Jetzt); if let Some(c) = si { let c2 = c.clone(); tokio::spawn(async move { handy::rufen(&c).await }); tokio::spawn(async move { ordner_neu(&c2).await }); } let t = tisch_tx.clone(); tokio::task::spawn_blocking(move || { dateien::korb_melden(); let _ = t.send(()); }); }
            Befehl::TischNeu => { let _ = tisch_tx.send(()); } Befehl::Dateien(d) => { let t = tisch_tx.clone(); tokio::task::spawn_blocking(move || { dateien::tun(d, &ev); let _ = t.send(()); }); }
            Befehl::Vorschauen(v, px) => { tokio::task::spawn_blocking(move || for (id, p, zeit) in v { if let Some((b, h, d)) = dateien::vorschau(&p, px) && ev.send(Ereignis::Vorschau(id, zeit, b, h, d)).is_err() { return } }); }
            Befehl::Auswerfen(p) => if let Some(c) = sy { tokio::spawn(async move { laufwerk::auswerfen(&c, Err(&p), ev).await }); }, Befehl::AuswerfenGeraet(k) => if let Some(c) = sy { tokio::spawn(async move { laufwerk::auswerfen(&c, Ok(k), ev).await }); },
            b @ (Befehl::Startsymbol | Befehl::Programmsymbol(_)) => { tokio::task::spawn_blocking(move || { let o = std::process::Command::new("kdialog").args(["--icon", "gwenview", "--title", kern::t("Bild wählen …"), "--getopenfilename"]).arg(kern::heim_ordner()).arg("*.svg *.png *.jpg *.jpeg *.webp").output(); if let Ok(o) = o && o.status.success() { let p = String::from_utf8_lossy(&o.stdout).trim().to_string(); if !p.is_empty() { let _ = ev.send(if let Befehl::Programmsymbol(id) = b { Ereignis::Programmsymbol(id, p) } else { Ereignis::Startsymbol(p) }); } } }); }
            Befehl::Klang(b) => { tokio::spawn(async move { let k = tokio::process::Command::new(&b[0]).args(&b[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).status(); let _ = tokio::time::timeout(Duration::from_secs(14), k).await; }); }
            Befehl::Ende(e) => { tokio::spawn(async move { if let Err(f) = strom::ende(sy.as_ref(), si.as_ref(), e).await { eprintln!("Ende: {f}"); let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); }
            Befehl::EndeErlauben(e) => { tokio::spawn(async move { let a = match &sy { Some(c) => strom::ende_erlauben(c).await, None => crate::daten::Erlaubnis::Fehler }; let _ = ev.send(Ereignis::EndeErlaubt(e, a)); }); }
            Befehl::EndeMitUpdates(e) => { tokio::spawn(async move { let gut = match &sy { Some(c) => strom::ende_mit_updates(c, &e).await, None => crate::daten::Erlaubnis::Fehler } == crate::daten::Erlaubnis::Ja; if !gut { let _ = ev.send(Ereignis::Fehler(kern::t("Das hat nicht geklappt").into())); } }); }
            Befehl::Wetter(ort, tage) => { tokio::task::spawn_blocking(move || { let l = holen(&kern::wetter::adresse_wetter(&ort, tage)).ok().and_then(|j| kern::wetter::lage(&j, chrono::Utc::now().timestamp())); let _ = ev.send(Ereignis::Wetter(l)); }); }
            Befehl::Orte(n, wort) => { tokio::task::spawn_blocking(move || { let o = holen(&kern::wetter::adresse_ort(&wort, kern::sprache::kuerzel())).ok().map(|j| kern::wetter::orte(&j, &kern::sprache::land())); let _ = ev.send(Ereignis::Orte(n, o)); }); }
            Befehl::Suchen(n, wort) => { suche.store(n, std::sync::atomic::Ordering::Relaxed); let s = suche.clone(); tokio::spawn(async move {
                // Erst suchen, wenn das Tippen kurz ruht
                tokio::time::sleep(Duration::from_millis(140)).await; if s.load(std::sync::atomic::Ordering::Relaxed) != n { return }
                tokio::task::spawn_blocking(move || { let v = kern::suche::dateien(&kern::heim_ordner(), &wort, 8, || s.load(std::sync::atomic::Ordering::Relaxed) == n); if s.load(std::sync::atomic::Ordering::Relaxed) == n { let _ = ev.send(Ereignis::Treffer(n, v)); } });
            }); }
            Befehl::Zuletzt => { tokio::task::spawn_blocking(move || { let _ = ev.send(Ereignis::Zuletzt(kern::zuletzt::neuste(36))); }); }
            Befehl::ThemaMelden => if let Some(c) = si {
                // Laufende KDE-Programme lesen Symbole (4), Farben (0) und Stil (2) neu. Die Reihenfolge zählt: Den Namen des Symbolthemas frischt erst die 4 auf, „iconChanged“ lädt dann mit
                // diesem Namen neu, und wegen der Farben zeichnen sich die Programme zuletzt ganz neu. Käme „iconChanged“ zuerst, bliebe jedes Programm um einen Wechsel zurück
                let melden = async |a: i32| { let _ = c.emit_signal(None::<&str>, "/KGlobalSettings", "org.kde.KGlobalSettings", "notifyChange", &(a, 0i32)).await; };
                melden(4).await; let _ = c.emit_signal(None::<&str>, "/KIconLoader", "org.kde.KIconLoader", "iconChanged", &(0i32,)).await; tokio::spawn(gtk_symbole()); for a in [0, 2] { melden(a).await }
                let mut g: HashMap<&str, Vec<Vec<u8>>> = HashMap::new(); g.insert("General", vec![b"ColorScheme".to_vec()]); g.insert("Icons", vec![b"Theme".to_vec()]); let _ = c.emit_signal(None::<&str>, "/kdeglobals", "org.kde.kconfig.notify", "ConfigChanged", &(g,)).await;
                let k = c.clone(); tokio::spawn(async move { let d = kern::einstellungen::Einstellungen::laden().dunkel(); if tokio::task::spawn_blocking(move || crate::konsole::anwenden(d)).await.unwrap_or(false) { crate::konsole::offene(&k, d).await } });
                protokoll("KWin", kwin_neu(&c).await)
            },
            Befehl::Einfuegen => { tokio::task::spawn_blocking(move || {
                // Höchstens 4 KB: Eine Suche oder ein Passwort ist kurz, die Zwischenablage kann riesig sein
                use std::io::Read; let Ok(mut k) = std::process::Command::new("timeout").args(["2", "wl-paste", "--no-newline", "--type", "text"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() else { return };
                let mut b = vec![]; if let Some(o) = k.stdout.take() { let _ = o.take(4096).read_to_end(&mut b); } let gut = k.wait().is_ok_and(|s| s.success()) || b.len() == 4096;
                if gut && !b.is_empty() { let _ = ev.send(Ereignis::Einfuegen(String::from_utf8_lossy(&b).trim_end_matches('\u{fffd}').into())); }
            }); }
            Befehl::Kalender(luft) => { tokio::spawn(async move {
                // Gleich nach einem Update läuft vielleicht noch die frühere Übersicht; sie kennt die Angabe zur Luft unter der Leiste nicht
                let ruf = async |c: &zbus::Connection, m: &str, mit: bool| { let (n, p, i) = (Some("org.suissetux.Calendar"), "/org/suissetux/Calendar", Some("org.suissetux.Calendar1")); if mit { c.call_method(n, p, i, m, &(luft,)).await } else { c.call_method(n, p, i, m, &()).await } };
                let beide = async |c: &zbus::Connection| match ruf(c, "TogglePopupAbove", true).await { Err(zbus::Error::MethodError(f, ..)) if f.as_str() == "org.freedesktop.DBus.Error.UnknownMethod" => ruf(c, "TogglePopup", false).await.is_ok(), r => r.is_ok() };
                let gut = match &si { Some(c) => tokio::time::timeout(Duration::from_secs(4), beide(c)).await.unwrap_or(false), None => false };
                if !gut { let _ = ev.send(Ereignis::KalenderFehlt); }
            }); }
            Befehl::Vorschau(v) => if let Some(c) = si { tokio::spawn(async move { let r = tokio::time::timeout(Duration::from_secs(2), c.call_method(Some("org.suissetux.Snap"), "/org/suissetux/Snap/Events", Some("org.suissetux.SnapEvents1"), "Preview", &(v.as_str(),))).await; if !v.is_empty() && !matches!(&r, Ok(Ok(m)) if m.body().deserialize::<bool>().unwrap_or(false)) { let _ = ev.send(Ereignis::VorschauFehlt); } }); },
            Befehl::KwinNeu => if let Some(c) = si { protokoll("KWin", kwin_neu(&c).await) },
            Befehl::RahmenNeu => if let Some(c) = si { protokoll("Fensterrahmen", c.call_method(Some("org.kde.KWin"), "/KWin", Some("org.kde.KWin"), "reconfigure", &()).await.map(|_| ()).map_err(Into::into)) },
        }
    }
}
/// Offene Fenster von Dolphin zeigen ihren Ordner neu, wie mit F5
async fn ordner_neu(c: &Connection) {
    let Ok(a) = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "ListNames", &()).await else { return }; let v: Vec<String> = a.body().deserialize().unwrap_or_default();
    for n in v.iter().filter(|n| n.starts_with("org.kde.dolphin-")) { for i in 1..=8 { let r = tokio::time::timeout(Duration::from_secs(2), c.call_method(Some(n.as_str()), format!("/dolphin/Dolphin_{i}").as_str(), Some("org.kde.KMainWindow"), "activateAction", &("view_redisplay",))).await; if !matches!(r, Ok(Ok(_))) { break } } }
}
/// GTK-Programme unter Wayland, auch als Flatpak, holen das Symbolthema aus GSettings und wechseln sofort; die Vorgabe des Systems ist „suissetux“
async fn gtk_symbole() {
    let Some(t) = tokio::task::spawn_blocking(kern::einstellungen::Einstellungen::nachlesen).await.ok().flatten().map(|e| e.symbolwahl().thema()) else { return }; let k = ["org.gnome.desktop.interface", "icon-theme"];
    let mut b = tokio::process::Command::new("gsettings"); if t == "suissetux" { b.arg("reset").args(k) } else { b.arg("set").args(k).arg(t) }; b.stdin(std::process::Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(5), b.status()).await { Ok(Ok(s)) if s.success() => {} r => eprintln!("Symbole für GTK: {r:?}") }
}
/// Auf `Plugins` lädt oder entlädt KWin den Weichzeichner sofort; der Fensterrahmen fragt danach, ob es ihn gibt
async fn kwin_neu(c: &Connection) -> Result<(), Fehler> {
    let mut g: HashMap<&str, Vec<Vec<u8>>> = HashMap::new(); g.insert("NightColor", vec![b"Active".to_vec(), b"Mode".to_vec()]); g.insert("Plugins", vec![b"blurEnabled".to_vec()]);
    c.emit_signal(None::<&str>, "/kwinrc", "org.kde.kconfig.notify", "ConfigChanged", &(g,)).await?;
    c.call_method(Some("org.kde.KWin"), "/KWin", Some("org.kde.KWin"), "reconfigure", &()).await?; Ok(())
}
fn holen(adresse: &str) -> Result<serde_json::Value, Fehler> {
    let a: ureq::Agent = ureq::Agent::config_builder().https_only(true).timeout_global(Some(Duration::from_secs(12))).user_agent("SuisseTux").build().into();
    Ok(a.get(adresse).call()?.body_mut().read_json()?)
}
