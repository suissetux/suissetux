// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kontrast und Schärfe im Monitor selbst, über das Bildschirmkabel (DDC/CI). Anders als der KWin-Effekt gelten sie auch für Spiele im
//! Vollbild und HDR-Filme. Gefragt wird nur ein Monitor, bei dem KWin DDC/CI schon festgestellt und erlaubt hat; hat er nie geantwortet,
//! gibt es keinen Regler. Zuerst spricht der eigene Baustein mit dem Monitor (rund 0,2 s); findet er ihn nicht eindeutig oder kommt der
//! Wert nicht an, versucht es `ddcutil`. Ein Regler, der einmal da war, verschwindet nie wieder: Ein Fehlversuch zeigt den Wert, der gilt.
use super::*;
pub use kern::ddc::{KONTRAST, SCHAERFE};
use kern::ddc::Monitor;
use std::sync::{Arc, LazyLock};
const DU: &str = "ddcutil";
type Merker = HashMap<(String, u8), (u16, u16)>;
/// Zuletzt gelesen, je Anschluss und Merkmal: (Wert, Höchstwert). Die Abfrage läuft neben dem Lesen der Seite
static GELESEN: LazyLock<Mutex<Merker>> = LazyLock::new(Default::default);
fn merker<R>(f: impl FnOnce(&mut Merker) -> R) -> R { f(&mut GELESEN.lock().unwrap_or_else(|e| e.into_inner())) }

type Gefunden = HashMap<String, (Vec<u8>, Option<Arc<Monitor>>)>;
/// Den Anschluss am Kabel zu suchen dauert länger als das Fragen: je Monitor nur einmal
fn am_kabel(anschluss: &str) -> Option<Arc<Monitor>> {
    static DA: LazyLock<Mutex<Gefunden>> = LazyLock::new(Default::default); let e = kern::ddc::edid(anschluss)?; let mut da = DA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, m)) = da.get(anschluss).filter(|(alt, m)| *alt == e && m.is_some()) { return m.clone() } let m = Monitor::finden(anschluss).map(Arc::new); da.insert(anschluss.into(), (e, m.clone())); m
}

/// `VCP 12 C 70 100`; andere Merkmale, Fehler und Unsinn zählen nicht
fn aus(s: &str, merkmal: u8) -> Option<(u16, u16)> { let m = format!("{merkmal:02X}"); s.lines().find_map(|z| { let w: Vec<&str> = z.split_whitespace().collect(); let ["VCP", n, "C", jetzt, max] = w[..] else { return None }; if n != m { return None } Some((jetzt.parse().ok()?, max.parse().ok()?)) }) }
/// Ein Regler lohnt sich nur mit genug Stufen; Schärfe kennen manche Monitore nur in wenigen
fn brauchbar((w, max): (u16, u16), merkmal: u8) -> bool { w <= max && max >= if merkmal == SCHAERFE { 2 } else { 10 } }
/// Kleinster Kontrast am Regler: Ganz ohne wäre das Bild bei manchen Monitoren nicht mehr zu lesen
pub fn unten(max: u16) -> u16 { max.div_ceil(10) }
/// Der Monitor wird über seine eigenen Angaben gefunden: Der Treiber von NVIDIA nennt zum Anschluss keinen i2c-Bus
async fn fragen(anschluss: &str, was: &[&str]) -> Result<String, Fehler> {
    let e = anzeige::edid(anschluss).filter(|e| e.len() >= 128).ok_or("keine Angaben des Monitors")?; let hex: String = e[..128].iter().map(|b| format!("{b:02x}")).collect(); let mut v = vec![DU]; v.extend(was); v.extend(["--brief", "--edid", &hex]); laufen(&v).await
}
pub fn stand(anschluss: &str, merkmal: u8) -> Option<(u16, u16)> { merker(|m| m.get(&(anschluss.to_string(), merkmal)).copied()) }
pub fn merken(anschluss: &str, merkmal: u8, w: u16) { merker(|m| if let Some(x) = m.get_mut(&(anschluss.to_string(), merkmal)) { x.0 = w }) }
async fn einzeln(anschluss: &str, merkmal: u8) -> Option<(u16, u16)> {
    let n = anschluss.to_string(); let direkt = tokio::task::spawn_blocking(move || am_kabel(&n).map(|m| m.lesen(merkmal))).await.ok()?;
    match direkt { Some(w) => w, None if im_pfad(DU) => aus(&fragen(anschluss, &["getvcp", &format!("{merkmal:02x}")]).await.ok()?, merkmal), None => None }.filter(|w| brauchbar(*w, merkmal))
}
/// Fragt den Monitor; `true`, wenn die Seite danach anders aussieht. Beim Umschalten auf HDR schweigt er ein paar Sekunden: dann bleibt der letzte
/// Wert stehen, und nach einer Pause kommt die nächste Frage
pub async fn lesen(anschluss: &str) -> bool {
    let mut anders = false; let mut offen = vec![KONTRAST, SCHAERFE];
    for pause in [0, 1500, 4000] {
        tokio::time::sleep(Duration::from_millis(pause)).await; let mut noch = vec![];
        for k in offen { match einzeln(anschluss, k).await { Some(w) => anders |= merker(|m| m.insert((anschluss.to_string(), k), w)) != Some(w), None => noch.push(k) } }
        // Kontrast kennt fast jeder Monitor, Schärfe nicht: Antwortet er sonst, fehlt sie ihm wirklich
        if noch.is_empty() || noch == [SCHAERFE] { break } offen = noch;
    } anders
}
/// Zurück kommt der Wert, der danach gilt
async fn schicken(anschluss: &str, merkmal: u8, w: u16) -> Result<u16, Fehler> {
    let n = anschluss.to_string(); let direkt = tokio::task::spawn_blocking(move || am_kabel(&n).map(|m| if merkmal == KONTRAST { m.setzen_und_pruefen(merkmal, w) } else { m.setzen(merkmal, w).map(|_| w) })).await?;
    match direkt { Some(Ok(w)) => return Ok(w), Some(Err(e)) if !im_pfad(DU) || GESPERRT.lock().unwrap_or_else(|e| e.into_inner()).contains(anschluss) => return Err(e.into()), Some(Err(e)) => eprintln!("Monitor am Kabel: {e}; nächster Versuch mit {DU}"), None => {} }
    fragen(anschluss, &["setvcp", &format!("{merkmal:02x}"), &w.to_string()]).await.map(|_| w).inspect_err(|_| { GESPERRT.lock().unwrap_or_else(|e| e.into_inner()).insert(anschluss.into()); })
}
/// Hier scheiterte auch `ddcutil`: Viele Monitore geben den Kontrast in manchen Bildarten und bei HDR nicht frei. Beim nächsten Mal nicht nochmals darauf warten
static GESPERRT: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
/// Eine Änderung nach der anderen: Zwei zugleich nähmen sich das Kabel weg. Kam inzwischen eine neuere, zählt nur diese
static REIHE: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);
static NEUSTE: LazyLock<Mutex<HashMap<(String, u8), u64>>> = LazyLock::new(Default::default);
fn neuste(anschluss: &str, merkmal: u8, mehr: u64) -> u64 { let mut n = NEUSTE.lock().unwrap_or_else(|e| e.into_inner()); let n = n.entry((anschluss.into(), merkmal)).or_default(); *n += mehr; *n }
pub async fn setzen(anschluss: &str, merkmal: u8, w: u16) -> Result<(), Fehler> {
    let ich = neuste(anschluss, merkmal, 1); let _dran = REIHE.lock().await; if neuste(anschluss, merkmal, 0) != ich { return Ok(()) }
    match schicken(anschluss, merkmal, w).await { Ok(w) => { merken(anschluss, merkmal, w); Ok(()) } Err(e) => {
        eprintln!("Monitor am Kabel: {e}"); if let Some((w, _)) = einzeln(anschluss, merkmal).await { merken(anschluss, merkmal, w) }
        Err(Hinweis(if merkmal == SCHAERFE { "Der Monitor hat die Schärfe nicht übernommen" } else { "Der Monitor übernimmt den Kontrast in dieser Bildart nicht" }).into())
    } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn antworten() { for (s, w) in [("VCP 12 C 70 100\n", Some((70, 100))), ("Hinweis\nVCP 12 C 0 255\n", Some((0, 255))), ("VCP 12 ERR", None), ("VCP 10 C 70 100", None), ("VCP 12 SNC x05", None), ("", None)] { assert_eq!(aus(s, KONTRAST), w, "{s}") } assert_eq!(aus("VCP 87 C 3 5", SCHAERFE), Some((3, 5))); assert_eq!((unten(100), unten(255), unten(10)), (10, 26, 1)) }
    #[test] fn die_neuste_aenderung_zaehlt() { let a = neuste("X-1", KONTRAST, 1); assert_eq!(neuste("X-1", KONTRAST, 0), a); let b = neuste("X-1", KONTRAST, 1); assert!(b > a && neuste("X-1", SCHAERFE, 0) == 0 && neuste("X-2", KONTRAST, 0) == 0) }
    #[test] fn nur_brauchbare_regler() { for (w, m, ja) in [((70, 100), KONTRAST, true), ((120, 100), KONTRAST, false), ((0, 0), KONTRAST, false), ((3, 5), KONTRAST, false), ((3, 5), SCHAERFE, true), ((1, 1), SCHAERFE, false), ((9, 5), SCHAERFE, false)] { assert_eq!(brauchbar(w, m), ja, "{w:?}") } }
}
