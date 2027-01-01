// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Mitteilungsdienst nach org.freedesktop.Notifications 1.3
use super::*;
use crate::daten::Mitteilung;
use std::sync::{Arc, atomic::{AtomicU32, Ordering}};
use zbus::zvariant::{OwnedValue, Structure};
const PFAD: &str = "/org/freedesktop/Notifications"; const NAME: &str = "org.freedesktop.Notifications";

/// Ab hier zählen die Meldungen des Desktops selbst. Eine App darf sie weder ersetzen noch schliessen, sonst könnte sie sich als SuisseTux ausgeben.
pub const EIGENE: u32 = 0x5000_0000;
fn nummer(ersetzt: u32, naechste: impl FnOnce() -> u32) -> u32 { if (1..EIGENE).contains(&ersetzt) { ersetzt } else { naechste() % EIGENE } }
struct Dienst { ev: Ev, zahl: AtomicU32 }
#[derive(Clone)] pub struct Griff { c: Connection }
/// Jede App darf Mitteilungen schicken: Übergrosse Texte würden den Desktop bremsen
fn kurz(mut s: String, n: usize) -> String { if let Some((i, _)) = s.char_indices().nth(n) { s.truncate(i); s.push('…') } s }
/// Einfache Auszeichnung (<b>, <a>, &amp;) in lesbaren Text wandeln
pub fn ohne_auszeichnung(s: &str) -> String {
    let mut aus = String::new(); let mut r = s;
    while let Some(i) = r.find('<') { aus.push_str(&r[..i]); let e = r[i..].find('>'); let ist = r[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/'); match e { Some(e) if ist => { if r[i..].starts_with("<br") { aus.push('\n') } r = &r[i + e + 1..] } _ => { aus.push('<'); r = &r[i + 1..] } } }
    aus.push_str(r); for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&nbsp;", " "), ("&amp;", "&")] { if aus.contains(a) { aus = aus.replace(a, b) } } aus.trim().into()
}
/// Bilddaten (Breite, Höhe, Zeilenlänge, Alpha, Bits, Kanäle, Daten) in RGBA wandeln
pub fn bild(b: i32, h: i32, zeile: i32, bits: i32, k: i32, d: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bits != 8 || !(3..=4).contains(&k) || b <= 0 || h <= 0 || b > 2048 || h > 2048 || zeile < b * k { return None }
    let (b, h, zeile, k) = (b as usize, h as usize, zeile as usize, k as usize); let mut v = Vec::with_capacity(b * h * 4);
    for y in 0..h { for x in 0..b { let p = d.get(y * zeile + x * k..y * zeile + x * k + k)?; v.extend_from_slice(&[p[0], p[1], p[2], if k == 4 { p[3] } else { 255 }]) } } Some((b as u32, h as u32, v))
}
fn bild_wert(v: &OwnedValue) -> Option<(u32, u32, Vec<u8>)> { let (b, h, z, _, bits, k, d) = <(i32, i32, i32, bool, i32, i32, Vec<u8>)>::try_from(Structure::try_from(v.try_clone().ok()?).ok()?).ok()?; bild(b, h, z, bits, k, &d) }

/// „Neu starten“ und „Später“; ein Klick auf die Mitteilung selbst führt auch zur Nachfrage
pub const NEUSTART: &str = "neustart:";
pub fn neustart_knoepfe() -> Vec<(String, String)> { vec![("default".into(), String::new()), (NEUSTART.into(), kern::sprache::t("Neu starten").into()), ("spaeter:".into(), kern::sprache::t("Später").into())] }

/// Aktion, die eine Seite der Einstellungen öffnet; nur ein einfaches Wort, nie ein Schalter oder Pfad
pub fn seite(s: &str) -> Option<String> { ((1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase())).then(|| format!("seite:{s}")) }

/// Aktion, die Sui-Software auf der Seite einer App öffnet; nur eine schlichte Kennung, nie ein Schalter oder Pfad
pub fn app(s: &str) -> Option<String> { ((1..=200).contains(&s.len()) && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))).then(|| format!("app:{s}")) }

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Dienst {
    #[allow(clippy::too_many_arguments)]
    fn notify(&self, app_name: String, replaces_id: u32, app_icon: String, summary: String, body: String, actions: Vec<String>, hints: Werte, expire_timeout: i32) -> u32 {
        let (app_name, summary, body) = (kurz(app_name, 100), kurz(summary, 300), kurz(body, 4000));
        let id = nummer(replaces_id, || self.zahl.fetch_add(1, Ordering::Relaxed));
        let s = |k: &str| wert::<String>(&hints, k).unwrap_or_default(); let mut symbol = s("image-path"); if symbol.is_empty() { symbol = s("image_path") } if symbol.is_empty() { symbol = app_icon } if symbol.is_empty() { symbol = s("desktop-entry") }
        if let Some(p) = symbol.strip_prefix("file://") { symbol = p.into() }
        let bild = ["image-data", "image_data", "icon_data"].iter().find_map(|k| hints.get(*k)).and_then(bild_wert).map(Arc::new);
        // Eigene Hinweise nennen eine Seite der Einstellungen: `notify-send` darf unter Debian (AppArmor) keine Knöpfe mitgeben
        let mut aktionen: Vec<_> = actions.chunks_exact(2).take(6).map(|a| (a[0].clone(), kurz(a[1].clone(), 100))).collect();
        if aktionen.is_empty() && let Some(a) = seite(&s("x-suissetux-seite")).or_else(|| app(&s("x-suissetux-app"))) { aktionen = vec![("default".into(), String::new()), (a, kern::sprache::t("Ansehen").into())] }
        // Was installiert wurde, wirkt erst nach einem Neustart: Die Knöpfe setzt der Desktop. Mehr als die übliche Nachfrage kann eine App damit nicht auslösen
        let neustart = wert::<bool>(&hints, "x-suissetux-neustart").unwrap_or(false); if neustart { aktionen = neustart_knoepfe() }
        let _ = self.ev.send(Ereignis::Mitteilung(Mitteilung { id, app: app_name, symbol, bild, titel: summary, text: ohne_auszeichnung(&body), aktionen, dringend: wert::<u8>(&hints, "urgency") == Some(2), fluechtig: wert::<bool>(&hints, "transient").unwrap_or(false), dauer: if neustart { 30_000 } else { expire_timeout }, zeit: Some(chrono::Local::now()), klang: None, still: wert::<bool>(&hints, "suppress-sound").unwrap_or(false) })); id
    }
    async fn close_notification(&self, id: u32, #[zbus(signal_emitter)] e: zbus::object_server::SignalEmitter<'_>) { if id >= EIGENE { return } let _ = self.ev.send(Ereignis::MitteilungWeg(id)); let _ = Self::notification_closed(&e, id, 3).await; }
    fn get_capabilities(&self) -> Vec<&'static str> { vec!["actions", "body", "body-markup", "icon-static", "persistence"] }
    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) { ("SuisseTux", "SuisseTux", env!("CARGO_PKG_VERSION"), "1.2") }
    #[zbus(signal)] async fn notification_closed(e: &zbus::object_server::SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
    #[zbus(signal)] async fn action_invoked(e: &zbus::object_server::SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;
    #[zbus(signal)] async fn activation_token(e: &zbus::object_server::SignalEmitter<'_>, id: u32, activation_token: &str) -> zbus::Result<()>;
}
pub async fn beginnen(c: &Connection, ev: Ev) -> Result<Griff, Fehler> {
    c.object_server().at(PFAD, Dienst { ev, zahl: AtomicU32::new(1) }).await?;
    c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::ReplaceExisting | zbus::fdo::RequestNameFlags::AllowReplacement).await?; Ok(Griff { c: c.clone() })
}
impl Griff {
    pub async fn zu(&self, id: u32, grund: u32) { if let Ok(e) = zbus::object_server::SignalEmitter::new(&self.c, PFAD) { let _ = Dienst::notification_closed(&e, id, grund).await; } }
    pub async fn aktion(&self, id: u32, a: &str, marke: Option<String>) { if let Ok(e) = zbus::object_server::SignalEmitter::new(&self.c, PFAD) { if let Some(m) = marke { let _ = Dienst::activation_token(&e, id, &m).await; } let _ = Dienst::action_invoked(&e, id, a).await; let _ = Dienst::notification_closed(&e, id, 2).await; } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn text_ohne_marken() { assert_eq!(ohne_auszeichnung("<b>Neu</b> &amp; <a href=\"x\">gut</a> 3 < 4<br/>Ende"), "Neu & gut 3 < 4\nEnde"); assert_eq!(ohne_auszeichnung("a <"), "a <"); }
    #[test] fn seiten() { assert_eq!(seite("sicherheit").as_deref(), Some("seite:sicherheit")); for s in ["", "--hilfe", "a b", "../x", "Sicherheit", "abcdefghijklmnopqrstu"] { assert!(seite(s).is_none(), "{s}") } }
    #[test] fn apps() { for s in ["org.kde.krita", "firefox", "libstdc++6", "updates"] { assert_eq!(app(s), Some(format!("app:{s}"))) } for s in ["", "--updates", "a b", "../x", "/etc", ".x", "a;b"] { assert!(app(s).is_none(), "{s}") } }
    #[test] fn fremde_nummern() { assert_eq!(nummer(0, || 7), 7); assert_eq!(nummer(3, || 7), 3); for n in [EIGENE, 0x6FFF_0001, u32::MAX] { assert_eq!(nummer(n, || 7), 7) } }
    #[test] fn gekuerzt() { assert_eq!(kurz("äöü".into(), 2), "äö…"); assert_eq!(kurz("äöü".into(), 3), "äöü"); }
    #[test] fn bilddaten() { assert_eq!(bild(1, 2, 4, 8, 3, &[1, 2, 3, 0, 4, 5, 6, 0]).unwrap().2, [1, 2, 3, 255, 4, 5, 6, 255]); assert!(bild(10, 10, 40, 8, 4, &[0; 10]).is_none()); assert!(bild(-1, 1, 4, 8, 4, &[]).is_none()); }
}
