// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Symbole der Apps und Distributionen: dieselbe Suche und dieselben Bilder wie auf dem Desktop (`quellen/schale/malen`)
use iced::widget::image::Handle;
use malen::{Leinwand, Mittel, Pixmap};
use std::sync::{LazyLock, mpsc};
const ERSATZ: &str = "application-x-executable";
/// Einige Apps tragen die Bilder aus den Entwürfen; muss gleich bleiben wie `symbol` in `quellen/schale/schale/src/zustand.rs` (ein Test vergleicht)
const EIGENE: [(&str, &str); 13] = [("org.kde.dolphin", ":files"), ("org.freedesktop.impl.portal.desktop.kde", ":files"), ("suicalendar", ":cal"), ("org.kde.merkuro.calendar", ":cal"), ("suisoftware", ":store"), ("suieinstellungen", ":set"), ("org.kde.gwenview", ":photos"), ("suicalc", ":calc"), ("org.kde.kcalc", ":calc"), ("suiscanner", ":scan"), ("org.kde.skanpage", ":scan"), ("org.kde.elisa", ":music"), ("org.kde.kamoso", ":cam")];
/// Was gemalt werden soll. `ersatz`: Fehlt das Bild, das allgemeine Zeichen für ein Programm
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wunsch { pub name: String, pub px: u32, pub ersatz: bool, pub dunkel: bool, /** Symbolsatz und Ordnerfarbe */ pub wahl: symbole::Wahl }
/// Symbol eines Programms in der Liste, doppelt so gross wie gezeigt
pub fn app(id: &str, symbol: &str, dunkel: bool) -> Wunsch { Wunsch { name: /* ein selbst gewähltes Bild geht vor */ EIGENE.iter().find(|e| e.0 == id && !symbol.starts_with('/')).map_or(symbol, |e| e.1).to_string(), px: 64, ersatz: true, dunkel, wahl: symbole::wahl() } }
/// Logo einer Distribution aus dem Symbolthema
pub fn logo(name: &str, dunkel: bool) -> Wunsch { Wunsch { name: name.into(), px: 128, ersatz: false, dunkel, wahl: symbole::wahl() } }
type Auftrag = (Wunsch, mpsc::Sender<Option<Handle>>);
/// Ein eigener Faden malt alle Symbole: Er merkt sich die Suche nach den Dateien, und `Mittel` darf den Faden nicht wechseln
static MALER: LazyLock<mpsc::Sender<Auftrag>> = LazyLock::new(|| { let (tx, rx) = mpsc::channel::<Auftrag>(); let _ = std::thread::Builder::new().name("symbole".into()).spawn(move || { let mut m = None; for (w, zurueck) in rx { let _ = zurueck.send(malen(&mut m, &w)); } }); tx });
/// Braucht Zeit, darum nie im Hauptfaden
pub fn bild(w: &Wunsch) -> Option<Handle> { let (tx, rx) = mpsc::channel(); MALER.send((w.clone(), tx)).ok()?; rx.recv().ok()? }
fn malen(m: &mut Option<(bool, Mittel)>, w: &Wunsch) -> Option<Handle> {
    if m.as_ref().is_none_or(|m| m.0 != w.dunkel) { let mut n = Mittel::neu(); n.symbole_neu(w.dunkel); *m = Some((w.dunkel, n)) } let (_, mittel) = m.as_mut()?; let mut p = Pixmap::new(w.px, w.px)?; let g = w.px as f32;
    { let mut l = Leinwand::bild_neu(p.as_mut(), 1.0, mittel, (0.0, 0.0)); if (w.name.is_empty() || !l.symbol(&w.name, 0.0, 0.0, g)) && !(w.ersatz && l.symbol(ERSATZ, 0.0, 0.0, g)) { return None } }
    Some(Handle::from_rgba(w.px, w.px, p.pixels().iter().flat_map(|x| { let x = x.demultiply(); [x.red(), x.green(), x.blue(), x.alpha()] }).collect::<Vec<u8>>()))
}
#[cfg(test)]
mod tests { use super::*;
    /// Weicht der Desktop ab, sähe dieselbe App an zwei Orten verschieden aus
    #[test] fn gleich_wie_der_desktop() {
        let q = include_str!("../../../schale/schale/src/zustand.rs"); let q = &q[q.find("pub fn symbol(a: &App)").expect("symbol")..]; let q = &q[..q.find("\n}\n").unwrap()]; let mut v = vec![]; let mut ids: Vec<&str> = vec![];
        for z in q.lines().filter(|z| !z.trim_start().starts_with("//")) { for (i, w) in z.split('"').enumerate() { if i % 2 == 0 { continue }
        if w.starts_with(':') { v.extend(ids.drain(..).map(|k| (k, w))) } else { ids.push(w) } } } assert_eq!(v, EIGENE);
    }
    #[test] fn bilder() { assert!(bild(&app("org.kde.dolphin", "", false)).is_some()); assert!(bild(&logo("gibt-es-nicht-logo", false)).is_none()); assert_eq!(app("firefox", "firefox", true).name, "firefox") }
}
