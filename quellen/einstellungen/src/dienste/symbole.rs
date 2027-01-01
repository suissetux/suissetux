// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbole der Apps: dieselbe Suche und dieselben Bilder wie auf dem Desktop (`quellen/schale/malen`), damit Taskleiste, Startmenü und Einstellungen gleich aussehen
use iced::widget::image::Handle;
use malen::{Leinwand, Mittel, Pixmap};
use std::{sync::{LazyLock, Mutex, mpsc}, time::{Duration, Instant}};
/// Doppelt so gross wie in der Zeile, damit es auch bei 200 % scharf bleibt
const PX: u32 = 56; const ERSATZ: &str = "application-x-executable";
/// Einige Apps tragen die Bilder aus den Entwürfen; muss gleich bleiben wie `symbol` in `quellen/schale/schale/src/zustand.rs` (ein Test vergleicht)
const EIGENE: [(&str, &str); 13] = [("org.kde.dolphin", ":files"), ("org.freedesktop.impl.portal.desktop.kde", ":files"), ("suicalendar", ":cal"), ("org.kde.merkuro.calendar", ":cal"), ("suisoftware", ":store"), ("suieinstellungen", ":set"), ("org.kde.gwenview", ":photos"), ("suicalc", ":calc"), ("org.kde.kcalc", ":calc"), ("suiscanner", ":scan"), ("org.kde.skanpage", ":scan"), ("org.kde.elisa", ":music"), ("org.kde.kamoso", ":cam")];
pub fn name(id: &str, symbol: &str) -> String { EIGENE.iter().find(|e| e.0 == id).map_or(symbol, |e| e.1).to_string() }
/// Symbol zu einem Programm, das Ton abspielt: `kennungen` nennt es in der Reihenfolge ihrer Verlässlichkeit. Die App-Liste gilt eine Minute
pub fn zu(kennungen: &[String]) -> String {
    static APPS: Mutex<Option<(Instant, Vec<kern::apps::App>)>> = Mutex::new(None); let mut a = APPS.lock().unwrap_or_else(|e| e.into_inner()); if a.as_ref().is_none_or(|a| a.0.elapsed() > Duration::from_secs(60)) { *a = Some((Instant::now(), kern::apps::alle())) }
    a.as_ref().and_then(|(_, v)| kennungen.iter().find_map(|k| kern::apps::zu_fenster(v, k))).map(|a| name(&a.id, &a.symbol)).or_else(|| kennungen.first().cloned()).unwrap_or_default()
}
/// Merkmal für `App::bilder`; ein Wechsel zwischen Hell und Dunkel, des Symbolsatzes oder der Ordnerfarbe holt die Symbole neu
pub fn schluessel(symbol: &str, dunkel: bool) -> String { format!("app {}{} {symbol}", dunkel as u8, ::symbole::wahl().thema()) }
/// Mit diesem Vorsatz bleibt das Bild leer, wenn es das Symbol nicht gibt: Wer etwas Eigenes zeigen will, merkt es so
pub fn nur_echt(symbol: &str) -> String { format!("?{symbol}") }
type Wunsch = (String, mpsc::Sender<Option<Handle>>);
/// Ein eigener Faden malt alle Symbole: Er merkt sich die Suche nach den Dateien (ganze Ordnerlisten), und `Mittel` darf den Faden nicht wechseln
static MALER: LazyLock<mpsc::Sender<Wunsch>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel::<Wunsch>(); std::thread::spawn(move || { let mut m = None; for (s, zurueck) in rx { let _ = zurueck.send(malen(&mut m, &s)); } }); tx
});
/// Fehlt das Bild, das allgemeine Zeichen für ein Programm. Braucht Zeit, darum nie im Hauptfaden
pub fn bild(schluessel: &str) -> Option<Handle> { let (tx, rx) = mpsc::channel(); MALER.send((schluessel.into(), tx)).ok()?; rx.recv().ok()? }
fn malen(m: &mut Option<(bool, Mittel)>, schluessel: &str) -> Option<Handle> {
    let (d, symbol) = schluessel.strip_prefix("app ")?.split_once(' ')?; let dunkel = d.starts_with('1');
    if m.as_ref().is_none_or(|m| m.0 != dunkel) { let mut n = Mittel::neu(); n.symbole_neu(dunkel); *m = Some((dunkel, n)) } let (_, mittel) = m.as_mut()?; let mut p = Pixmap::new(PX, PX)?;
    if let Some(s) = symbol.strip_prefix('?') { if s.is_empty() || !Leinwand::bild_neu(p.as_mut(), 1.0, mittel, (0.0, 0.0)).symbol(s, 0.0, 0.0, PX as f32) { return None } }
    else { let mut l = Leinwand::bild_neu(p.as_mut(), 1.0, mittel, (0.0, 0.0)); if symbol.is_empty() || !l.symbol(symbol, 0.0, 0.0, PX as f32) { l.symbol(ERSATZ, 0.0, 0.0, PX as f32); } }
    Some(Handle::from_rgba(PX, PX, p.pixels().iter().flat_map(|x| { let x = x.demultiply(); [x.red(), x.green(), x.blue(), x.alpha()] }).collect::<Vec<u8>>()))
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Weicht der Desktop ab, sähe dieselbe App an zwei Orten verschieden aus
    #[test] fn gleich_wie_der_desktop() {
        let q = include_str!("../../../schale/schale/src/zustand.rs"); let q = &q[q.find("pub fn symbol(a: &App)").expect("symbol")..]; let q = &q[..q.find("\n}\n").unwrap()]; let mut v = vec![]; let mut ids: Vec<&str> = vec![];
        for z in q.lines().filter(|z| !z.trim_start().starts_with("//")) { for (i, w) in z.split('"').enumerate() { if i % 2 == 0 { continue } if w.starts_with(':') { v.extend(ids.drain(..).map(|k| (k, w))) } else { ids.push(w) } } } assert_eq!(v, EIGENE);
    }
    #[test] fn bilder() {
        assert_eq!((name("org.kde.dolphin", "x"), name("firefox", "firefox")), (":files".into(), "firefox".into())); let k = |s: &str| schluessel(s, false);
        let voll = |h: Handle| { let Handle::Rgba { pixels, width, .. } = h else { panic!() }; assert_eq!(width, PX); pixels.chunks(4).filter(|p| p[3] > 200).count() }; assert!(voll(bild(&k(":set")).unwrap()) > 500); assert!(bild(&k("gibt es nicht")).is_some() && bild("anderes").is_none()); assert!(bild(&k(&nur_echt("gibt es nicht"))).is_none() && bild(&k(&nur_echt(":set"))).is_some());
    }
}
