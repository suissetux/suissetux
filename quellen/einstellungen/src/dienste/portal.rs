// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Datei auswählen über das XDG-Portal, passend zum Desktop
use super::*;
const ZIEL: &str = "org.freedesktop.portal.Desktop"; const PFAD: &str = "/org/freedesktop/portal/desktop";
/// `None` = abgebrochen
pub async fn datei(titel: &'static str, art: &'static str, muster: &[&str], ordner: &str) -> Result<Option<String>, Fehler> {
    let c = sitzung().await?; let marke = format!("suieinstellungen_{}_{}", std::process::id(), chrono::Utc::now().timestamp_millis());
    let ich = c.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // Vor dem Aufruf zuhören, sonst kann die Antwort verloren gehen
    let anfrage = zbus::Proxy::new(c, ZIEL, format!("{PFAD}/request/{ich}/{marke}"), "org.freedesktop.portal.Request").await?; let mut antwort = anfrage.receive_signal("Response").await?;
    // Stürzt das Portal ab, kommt nie eine Antwort
    let mut weg = anfrage.receive_owner_changed().await?;
    let filter: Vec<(&str, Vec<(u32, &str)>)> = vec![(crate::t(art), muster.iter().map(|m| (0, *m)).collect())]; let o: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(marke.as_str())), ("filters", Value::from(filter)), ("current_folder", Value::from([nutzerordner(ordner).as_bytes(), &[0]].concat()))]);
    c.call_method(Some(ZIEL), PFAD, Some("org.freedesktop.portal.FileChooser"), "OpenFile", &("", crate::t(titel), o)).await?;
    let m = loop { tokio::select! { biased; m = antwort.next() => match m { Some(m) => break m, None => return Ok(None) }, w = weg.next() => if !matches!(w, Some(Some(_))) { return Err("Das Portal hat sich beendet".into()) } } }; let (code, w): (u32, Werte) = m.body().deserialize()?; if code != 0 { return Ok(None) }
    Ok(wert::<Vec<String>>(&w, "uris").and_then(|u| u.first().and_then(|u| pfad(u))))
}
/// Ordner des Benutzers wie `PICTURES`, so wie er ihn benannt hat
fn nutzerordner(art: &str) -> String { let heim = kern::heim_ordner(); let d = std::fs::read_to_string(kern::konfig_ordner().join("user-dirs.dirs")).unwrap_or_default(); ordner_aus(&d, art, &heim.to_string_lossy()) }
fn ordner_aus(datei: &str, art: &str, heim: &str) -> String { datei.lines().find_map(|z| z.trim().strip_prefix(&format!("XDG_{art}_DIR="))).map(|w| w.trim_matches('"').replace("$HOME", heim)).filter(|p| std::path::Path::new(p).is_dir()).unwrap_or_else(|| heim.into()) }
/// `file:///a%20b` wird zu `/a b`
pub fn pfad(uri: &str) -> Option<String> {
    let b = uri.strip_prefix("file://")?.as_bytes(); let mut aus = vec![]; let mut i = 0;
    while i < b.len() { if b[i] == b'%' && let Some(z) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { aus.push(z); i += 3 } else { aus.push(b[i]); i += 1 } }
    String::from_utf8(aus).ok()
}
#[cfg(test)]
mod tests { #[test] fn adressen() { assert_eq!(super::pfad("file:///home/a/Z%C3%BCrich%20See.jpg").as_deref(), Some("/home/a/Zürich See.jpg")); assert_eq!(super::pfad("file:///a%2"), Some("/a%2".into())); assert_eq!(super::pfad("https://x"), None); }
    #[test] fn ordner() { assert_eq!(super::ordner_aus("# x\nXDG_PICTURES_DIR=\"$HOME\"\n", "PICTURES", "/tmp"), "/tmp"); assert_eq!(super::ordner_aus("", "DOWNLOAD", "/tmp"), "/tmp"); } }
