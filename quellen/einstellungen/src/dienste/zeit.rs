// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Datum und Zeitzone über timedate1 (systemd fragt selbst nach dem Passwort), Sprache, Region und Masseinheiten über `umstellen`:
//! Debian verbietet jedem, auch root, das Ändern über locale1 (systemd-localed-read-only.conf). Gelesen wird weiterhin dort
use super::*;
use crate::t; use kern::sprache::kuerzel;
const TD: &str = "org.freedesktop.timedate1"; const TP: &str = "/org/freedesktop/timedate1"; const LO: &str = "org.freedesktop.locale1"; const LP: &str = "/org/freedesktop/locale1";
/// Länder, die in Zoll und Fahrenheit rechnen oder Papier im Format „Letter“ verwenden
const ZOLL: [&str; 3] = ["_US", "_LR", "_MM"];
/// Was zu „Region“ gehört: Schreibweise von Datum, Zahlen und Geld
const REGION: [&str; 7] = ["LC_TIME", "LC_NUMERIC", "LC_MONETARY", "LC_ADDRESS", "LC_TELEPHONE", "LC_NAME", "LC_COLLATE"];
const TEXTE: [&str; 3] = ["LANGUAGE", "LC_MESSAGES", "LC_CTYPE"];
const MASS: [&str; 2] = ["LC_MEASUREMENT", "LC_PAPER"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ort { pub sprache: String, pub region: String, pub metrisch: bool }
/// `de_CH.utf8` und `de_CH.UTF-8` meinen dasselbe
fn schreibweise(l: &str) -> String { l.replace(".utf8", ".UTF-8") }
fn ist_metrisch(l: &str) -> bool { !ZOLL.iter().any(|z| l.contains(z)) && !l.starts_with('C') && !l.starts_with("POSIX") }
pub fn auslesen(v: &[String]) -> Ort {
    let w = |k: &str| v.iter().find_map(|z| z.strip_prefix(k).and_then(|z| z.strip_prefix('='))).map(schreibweise);
    let sprache = w("LANG").unwrap_or_else(|| "C.UTF-8".into());
    Ort { region: w("LC_MONETARY").or_else(|| w("LC_TIME")).unwrap_or_else(|| sprache.clone()), metrisch: ist_metrisch(&w("LC_MEASUREMENT").unwrap_or_else(|| sprache.clone())), sprache }
}
fn land(l: &str) -> &str { l.split(['_', '.', '@']).nth(1).unwrap_or("") }
fn wort(l: &str) -> &str { l.split(['_', '.']).next().unwrap_or("") }
/// Wochentage und Monate stehen in LC_TIME: Sie müssen zur Sprache passen, auch wenn die Region ein anderes Land ist
fn zeitform(sprache: &str, region: &str, da: &[String]) -> String {
    if wort(sprache) == wort(region) { return region.into() } let suche = |f: &dyn Fn(&str) -> bool| da.iter().find(|l| wort(l) == wort(sprache) && f(land(l))).cloned();
    // Englisch ausserhalb der USA: Tag vor Monat
    suche(&|l| l == land(region)).or_else(|| if wort(sprache) == "en" && land(region) != "US" { suche(&|l| l == "GB") } else { None }).unwrap_or_else(|| sprache.into())
}
/// Andere Sprache, gleiches Land: Die Region bleibt, aber in der neuen Sprache geschrieben, falls es das gibt
fn mit_sprache(o: &Ort, neu: &str, da: &[String]) -> Ort { let region = if wort(&o.region) == wort(neu) { o.region.clone() } else { da.iter().find(|l| wort(l) == wort(neu) && land(l) == land(&o.region)).unwrap_or(&o.region).clone() }; Ort { sprache: neu.into(), region, metrisch: o.metrisch } }
/// Hier steht die Sprache des Systems; /etc/default/locale ist ein Verweis darauf
const DATEI: &str = "/etc/locale.conf";
/// Was eine der drei Angaben ändern soll
#[derive(Clone, Debug, PartialEq)]
pub enum Neu { Sprache(String), Region(String), Metrisch(bool) }
/// Was gleich ist wie LANG, braucht keine eigene Zeile. Leere oder fremdartige Zeilen fallen weg: Die Datei lesen auch PAM und Shell-Skripte
fn vereinfacht(v: &[String]) -> Vec<String> {
    let lang = v.iter().find_map(|z| z.strip_prefix("LANG=")).unwrap_or("C.UTF-8"); let gut = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "_.-@:".contains(c));
    std::iter::once(format!("LANG={lang}")).chain(v.iter().filter(|z| z.split_once('=').is_some_and(|(k, w)| k != "LANG" && w != lang && gut(w) && k.starts_with('L') && k.chars().all(|c| c.is_ascii_uppercase() || c == '_'))).cloned()).collect()
}
/// Läuft mit Rechten, siehe `umstellen`. Die Datei wird ganz ersetzt oder gar nicht
pub async fn setzen(neu: &Neu) -> Result<(), Fehler> {
    let alt: Vec<String> = std::fs::read_to_string(DATEI).unwrap_or_default().lines().map(|z| z.trim().replace('"', "")).filter(|z| !z.starts_with('#') && z.contains('=')).collect();
    let da: Vec<String> = umgebungen().await.into_iter().map(|x| x.0).collect(); let mut o = auslesen(&alt);
    match neu { Neu::Sprache(l) => o = mit_sprache(&o, l, &da), Neu::Region(l) => { if !da.contains(l) { return Err(format!("Diese Region gibt es hier nicht: {l}").into()) } o.region = l.clone() } Neu::Metrisch(an) => o.metrisch = *an }
    let v = vereinfacht(&zuweisen(&alt, &o, &da)); let teil = format!("{DATEI}.neu");
    { use std::{io::Write, os::unix::fs::PermissionsExt}; let mut d = std::fs::File::create(&teil)?; d.write_all((v.join("\n") + "\n").as_bytes())?; d.set_permissions(std::fs::Permissions::from_mode(0o644))?; d.sync_all()? } std::fs::rename(&teil, DATEI)?;
    // Wie systemd-localed: Auch Dienste und Anmeldungen ab jetzt kennen die neue Sprache. Nach einem Neustart gilt sie ohnehin.
    // Was beim Start in der Datei stand, lässt sich nicht wegnehmen, nur überschreiben: Darum bekommt jede Angabe ihren Wert ausdrücklich
    let weg: Vec<&str> = ["LANG"].iter().chain(&TEXTE).chain(&REGION).chain(&MASS).copied().collect();
    if let Err(e) = systembus().await?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "UnsetAndSetEnvironment", &(weg, fuer_dienste(&v))).await { eprintln!("Umgebung: {e}") } Ok(())
}
/// Wer sich gleich wieder anmeldet, trifft auf die noch laufende Benutzerverwaltung von systemd mit alten LC-Werten. Darum gilt dort schon jetzt für jede Angabe der neue Wert
fn fuer_dienste(v: &[String]) -> Vec<String> { let mut a = ausdruecklich(v); a.extend(v.iter().filter(|z| !a.contains(z)).cloned().collect::<Vec<_>>()); a }
fn ausdruecklich(v: &[String]) -> Vec<String> { let w = |k: &str| v.iter().find_map(|z| z.strip_prefix(k).and_then(|z| z.strip_prefix('='))); let Some(l) = w("LANG") else { return vec![] }; ["LANG"].iter().chain(&REGION).chain(&MASS).map(|k| format!("{k}={}", w(k).unwrap_or(l))).collect() }
pub async fn vor_dem_abmelden() {
    let v = ausdruecklich(&stand().await.unwrap_or_default()); if v.is_empty() { return } let Ok(c) = sitzung().await else { return };
    if let Err(e) = c.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "SetEnvironment", &(v,)).await { eprintln!("SetEnvironment: {e}") }
}
/// Neue Zuweisungen. systemd behält alles, was man weglässt; darum steht jede Angabe ausdrücklich da (was gleich ist wie LANG, streicht es selbst).
/// `LANGUAGE` und `LC_MESSAGES` gingen vor LANG: Wer eine Sprache wählt, meint auch sie
pub fn zuweisen(alt: &[String], o: &Ort, da: &[String]) -> Vec<String> {
    let bekannt = |z: &String| ["LANG"].iter().chain(&TEXTE).chain(&REGION).chain(&MASS).any(|k| z.split('=').next() == Some(k));
    let mut v: Vec<String> = alt.iter().filter(|z| !bekannt(z)).cloned().collect(); v.push(format!("LANG={}", o.sprache));
    v.extend(TEXTE.iter().filter(|k| alt.iter().any(|z| z.split('=').next() == Some(k))).map(|k| format!("{k}={}", o.sprache)));
    { let zeit = zeitform(&o.sprache, &o.region, da); v.extend(REGION.iter().map(|k| format!("{k}={}", if *k == "LC_TIME" { &zeit } else { &o.region }))) }
    let passt = |l: &&String| ist_metrisch(l) == o.metrisch;
    if let Some(m) = [&o.region, &o.sprache].into_iter().find(passt).or_else(|| da.iter().find(passt)) { v.extend(MASS.iter().map(|k| format!("{k}={m}"))) } v
}
/// Installierte Sprachumgebungen: Kennung und Land, in der eigenen Sprache geschrieben. Ein Sprachwechsel bringt neue dazu
async fn umgebungen() -> Vec<(String, String)> {
    static BEKANNT: std::sync::Mutex<(String, Vec<(String, String)>)> = std::sync::Mutex::new((String::new(), vec![]));
    let mut v = vec![];
    let liste = laufen(&["locale", "-a"]).await.unwrap_or_default(); { let b = BEKANNT.lock().unwrap_or_else(|e| e.into_inner()); if b.0 == liste { return b.1.clone() } }
    for l in liste.lines().filter(|l| l.contains('_') && l.ends_with(".utf8")) {
        let Ok(a) = tokio::process::Command::new("locale").arg("country_name").env("LC_ALL", l).output().await else { continue };
        let t = String::from_utf8_lossy(&a.stdout).into_owned(); let c = t.trim().to_string();
        if !c.is_empty() { v.push((schreibweise(l), c)) }
    }
    *BEKANNT.lock().unwrap_or_else(|e| e.into_inner()) = (liste, v.clone()); v
}
async fn stand() -> Result<Vec<String>, Fehler> { Ok(wert(&alle_werte(systembus().await?, LO, LP, LO).await?, "Locale").unwrap_or_default()) }
/// Je Land eine Zeile: die eingestellte Fassung, sonst die in der Sprache des Systems. Nur Länder, die der Installer kennt (dazu Liechtenstein und was schon gewählt ist), sonst bringt allein Englisch zwanzig weitere
fn laender(da: &[(String, String)], o: &Ort) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![]; let rang = |l: &str| if l == o.region { 2 } else { (wort(l) == wort(&o.sprache)) as u8 };
    for (l, n) in da { let n = match land(l) { "CH" => t("Schweiz"), "DE" => t("Deutschland"), "AT" => t("Österreich"), "FR" => t("Frankreich"), "IT" => t("Italien"), "GB" => t("Vereinigtes Königreich"), "US" => t("USA"), "LI" => "Liechtenstein", _ if land(l) == land(&o.region) => n, _ => continue };
        match v.iter_mut().find(|x| land(&x.0) == land(l)) { Some(x) => if rang(l) > rang(&x.0) { *x = (l.clone(), n.into()) }, None => v.push((l.clone(), n.into())) } }
    v.sort_by_cached_key(|r| kern::suche::schlicht(&r.1)); v
}
static ZONEN: OnceCell<Vec<(String, String)>> = OnceCell::const_new();
/// Ortsnamen in der eigenen Sprache bringt das Paket `tzdata` für seine Einrichtung mit
const ORTSNAMEN: &str = "/var/lib/dpkg/info/tzdata.templates";
/// Aus „Choices“ und „Choices-de.UTF-8“ je Gebiet Paare bilden: Kennung zu übersetztem Namen
fn ortsnamen(t: &str, sprache: &str) -> std::collections::HashMap<String, String> {
    let zeile = |b: &str, k: &str| -> Vec<String> { b.lines().find_map(|z| z.strip_prefix(k)).map(|z| z.replace("\\,", "\u{1}").split(',').map(|w| w.trim().replace('\u{1}', ",")).collect()).unwrap_or_default() };
    let uebersetzt = format!("Choices-{sprache}.UTF-8: "); let mut aus = std::collections::HashMap::new();
    for b in t.split("\n\n") {
        let Some(g) = b.lines().next().and_then(|z| z.strip_prefix("Template: tzdata/")) else { continue }; let davor = match g.strip_prefix("Zones/") { Some(g) => format!("{g}/"), None if g == "Areas" => String::new(), None => continue };
        let (a, n) = (zeile(b, "Choices: "), zeile(b, &uebersetzt)); if a.len() == n.len() { aus.extend(a.into_iter().zip(n).filter(|(_, n)| !n.is_empty()).map(|(a, n)| (format!("{davor}{a}"), n))) }
    }
    aus
}
/// „Europe/Zurich“ wird zu „Zürich (Europa)“
fn zonenname(z: &str, namen: &std::collections::HashMap<String, String>) -> String {
    let Some((gebiet, ort)) = z.split_once('/') else { return z.replace('_', " ") }; let g = namen.get(gebiet).cloned().unwrap_or_else(|| gebiet.into()); let o = namen.get(z).cloned().unwrap_or_else(|| ort.replace('_', " "));
    match o.rsplit_once('/') { Some((land, o)) => format!("{o} ({g}/{land})"), None => format!("{o} ({g})") }
}
pub async fn lesen() -> Result<Zeit, Fehler> {
    let c = systembus().await?; let w = alle_werte(c, TD, TP, TD).await?; let o = auslesen(&stand().await.unwrap_or_default()); let da = umgebungen().await;
    // Immer alle Sprachen des Installers; was fehlt, kommt beim Wechsel dazu
    let sprachen = protokoll::SPRACHEN.iter().map(|s| (s.locale.to_string(), s.name.to_string())).collect(); let regionen = laender(&da, &o);
    let zonen = ZONEN.get_or_init(|| async { let v: Result<Vec<String>, zbus::Error> = async { c.call_method(Some(TD), TP, Some(TD), "ListTimezones", &()).await?.body().deserialize() }.await; let namen = ortsnamen(&std::fs::read_to_string(ORTSNAMEN).unwrap_or_default(), kuerzel()); let mut v: Vec<(String, String)> = v.unwrap_or_default().into_iter().filter(|z| z.contains('/') && !z.starts_with("Etc/")).map(|z| { let n = zonenname(&z, &namen); (z, n) }).collect(); v.sort_by_cached_key(|z| kern::suche::schlicht(&z.1)); v }).await.clone();
    // Diese Sitzung läuft noch mit der alten Sprache
    let hier: Vec<String> = std::env::vars().filter(|(k, w)| (k == "LANG" || k.starts_with("LC_")) && !w.is_empty()).map(|(k, w)| format!("{k}={w}")).collect(); let neu_anmelden = hier.iter().any(|z| z.starts_with("LANG=")) && auslesen(&hier) != o;
    Ok(Zeit { auto: wert(&w, "NTP").unwrap_or(false), kann_auto: wert(&w, "CanNTP").unwrap_or(false), zone: wert(&w, "Timezone").unwrap_or_default(), zonen, sprache: o.sprache.trim_end_matches(".UTF-8").into(), sprachen, region: o.region, regionen, metrisch: o.metrisch, neu_anmelden })
}
pub async fn auto(an: bool) -> Result<(), Fehler> { bitten(systembus().await?, TD, TP, TD, "SetNTP", &(an, true)).await }
pub async fn zone(z: &str) -> Result<(), Fehler> { bitten(systembus().await?, TD, TP, TD, "SetTimezone", &(z, true)).await }
/// Uhr von Hand stellen, Zeit des Ortes in Mikrosekunden seit 1970
pub async fn stellen(us: i64) -> Result<(), Fehler> { bitten(systembus().await?, TD, TP, TD, "SetTime", &(us, false, true)).await }
/// Datum und Uhrzeit aus zwei Feldern: „28.12.2026“ und „14:05“
pub fn eingabe(datum: &str, zeit: &str) -> Option<i64> {
    use chrono::TimeZone;
    let d = chrono::NaiveDate::parse_from_str(datum.trim(), "%d.%m.%Y").ok().filter(|d| (2020..2100).contains(&chrono::Datelike::year(d)))?; let z = chrono::NaiveTime::parse_from_str(zeit.trim(), "%H:%M").ok()?;
    chrono::Local.from_local_datetime(&d.and_time(z)).earliest().map(|t| t.timestamp_micros())
}
#[cfg(test)]
mod tests {
    use super::*; use std::collections::BTreeSet;
    fn v(t: &[&str]) -> Vec<String> { t.iter().map(|s| s.to_string()).collect() }
    #[test] fn sprache_wechseln() {
        let da = v(&["de_CH.UTF-8", "de_DE.UTF-8", "fr_CH.UTF-8", "fr_FR.UTF-8", "en_GB.UTF-8", "en_US.UTF-8"]); let alt = auslesen(&v(&["LANG=de_CH.UTF-8", "LC_MEASUREMENT=de_CH.UTF-8"]));
        // Frankreich als Sprache, die Schweiz bleibt Region: alles auf Französisch
        let o = mit_sprache(&alt, "fr_FR.UTF-8", &da); assert_eq!(o, Ort { sprache: "fr_FR.UTF-8".into(), region: "fr_CH.UTF-8".into(), metrisch: true }); let z = zuweisen(&[], &o, &da); assert!(z.contains(&"LC_TIME=fr_CH.UTF-8".into())); assert_eq!(auslesen(&z), o);
        assert_eq!(mit_sprache(&alt, "fr_CH.UTF-8", &da).region, "fr_CH.UTF-8");
        // Englisch in der Schweiz: Franken und Meter bleiben, Wochentage sind englisch, Tag vor Monat
        let o = mit_sprache(&alt, "en_US.UTF-8", &da); let z = zuweisen(&[], &o, &da); assert!(z.contains(&"LC_TIME=en_GB.UTF-8".into()) && z.contains(&"LC_MONETARY=de_CH.UTF-8".into()) && z.contains(&"LC_MEASUREMENT=de_CH.UTF-8".into())); assert_eq!(auslesen(&z), o);
        // Und zurück: nichts Englisches bleibt übrig, weil jede Angabe ausdrücklich gesetzt wird
        let r = zuweisen(&z, &mit_sprache(&o, "de_CH.UTF-8", &da), &da); assert!(REGION.iter().chain(&MASS).all(|k| r.contains(&format!("{k}=de_CH.UTF-8"))), "{r:?}");
        assert_eq!(mit_sprache(&o, "de_CH.UTF-8", &da), alt);
    }
    /// Was in der Datei steht, liest sich wieder gleich; was gleich ist wie LANG, fehlt; nichts Fremdes kommt hinein
    #[test] fn datei_der_sprache() {
        let da = v(&["de_CH.UTF-8", "it_CH.UTF-8", "en_US.UTF-8"]); let o = Ort { sprache: "it_CH.UTF-8".into(), region: "it_CH.UTF-8".into(), metrisch: false };
        let d = vereinfacht(&zuweisen(&v(&["LANG=de_CH.UTF-8", "LANGUAGE=", "LC_ALLES=x y", "PATH=/tmp"]), &o, &da)); assert_eq!(d, v(&["LANG=it_CH.UTF-8", "LC_MEASUREMENT=en_US.UTF-8", "LC_PAPER=en_US.UTF-8"])); assert_eq!(auslesen(&d), o);
        assert_eq!(vereinfacht(&zuweisen(&d, &Ort { metrisch: true, ..o }, &da)), v(&["LANG=it_CH.UTF-8"])); assert_eq!(vereinfacht(&[]), v(&["LANG=C.UTF-8"]));
    }
    #[test] fn zurueckgestellt_gilt_ohne_neustart() { let d = fuer_dienste(&v(&["LANG=de_CH.UTF-8", "LANGUAGE=de_CH:de"])); assert!(d.contains(&"LC_MEASUREMENT=de_CH.UTF-8".into()) && d.contains(&"LANGUAGE=de_CH:de".into())); assert_eq!(d.iter().filter(|z| z.starts_with("LANG=")).count(), 1); }
    #[test] fn nichts_altes_nach_dem_abmelden() { let e = ausdruecklich(&v(&["LANG=de_CH.UTF-8", "LC_PAPER=en_US.UTF-8"])); assert_eq!(e.len(), 10); assert!(e.contains(&"LC_TIME=de_CH.UTF-8".into()) && e.contains(&"LC_PAPER=en_US.UTF-8".into())); assert!(ausdruecklich(&[]).is_empty()); }
    #[test] fn jedes_land_einmal() { let p = |l: &str, n: &str| (l.to_string(), n.to_string()); let o = Ort { sprache: "fr_FR.UTF-8".into(), region: "de_DE.UTF-8".into(), metrisch: true };
        let l = laender(&[p("de_CH.UTF-8", "Schweiz"), p("fr_CH.UTF-8", "Suisse"), p("de_DE.UTF-8", "Deutschland"), p("fr_BE.UTF-8", "Belgique")], &o); assert_eq!(l.iter().map(|x| x.0.as_str()).collect::<BTreeSet<_>>(), BTreeSet::from(["fr_CH.UTF-8", "de_DE.UTF-8"]));
        let o = Ort { region: "fr_BE.UTF-8".into(), ..o }; assert!(laender(&[p("fr_BE.UTF-8", "Belgique"), p("fr_CH.UTF-8", "Suisse")], &o).contains(&p("fr_BE.UTF-8", "Belgique"))); }
    #[test] fn zonen_in_eigener_sprache() {
        let t = "Template: tzdata/Areas\nType: select\nChoices: America, Europe\nChoices-de.UTF-8: Amerika, Europa\n\nTemplate: tzdata/Zones/Europe\nChoices: Lisbon, Zurich\nChoices-de.UTF-8: Lissabon, Zürich\nChoices-fr.UTF-8: Lisbonne\n\nTemplate: tzdata/Zones/America\nChoices: Argentina/Buenos_Aires\nChoices-de.UTF-8: Argentinien/Buenos Aires\n";
        let de = ortsnamen(t, "de"); assert_eq!(zonenname("Europe/Zurich", &de), "Zürich (Europa)"); assert_eq!(zonenname("America/Argentina/Buenos_Aires", &de), "Buenos Aires (Amerika/Argentinien)"); assert_eq!(zonenname("America/New_York", &de), "New York (Amerika)");
        // Unvollständige Übersetzung: lieber der englische Name als ein falscher
        assert_eq!(zonenname("Europe/Zurich", &ortsnamen(t, "fr")), "Zurich (Europe)"); assert_eq!(zonenname("Europe/Zurich", &ortsnamen("", "de")), "Zurich (Europe)");
    }
    #[test] fn ort_lesen_und_schreiben() {
        let da = v(&["de_CH.UTF-8", "de_DE.UTF-8", "en_US.UTF-8"]); let mut o = auslesen(&v(&["LANG=de_CH.utf8"])); assert_eq!(o, Ort { sprache: "de_CH.UTF-8".into(), region: "de_CH.UTF-8".into(), metrisch: true });
        o.sprache = "en_US.UTF-8".into(); let z = zuweisen(&v(&["LANG=de_CH.UTF-8", "LC_MESSAGES=x", "LANGUAGE=de", "LC_IDENTIFICATION=y"]), &o, &da); assert!(z.contains(&"LC_IDENTIFICATION=y".into()) && z.contains(&"LC_MESSAGES=en_US.UTF-8".into()) && z.contains(&"LC_MONETARY=de_CH.UTF-8".into()) && z.contains(&"LC_TIME=en_US.UTF-8".into()) && z.contains(&"LC_MEASUREMENT=de_CH.UTF-8".into()) && z.contains(&"LANGUAGE=en_US.UTF-8".into())); assert_eq!(auslesen(&z), o);
        // Englisch in Amerika, aber metrisch: nimmt eine vorhandene metrische Umgebung
        let o = Ort { sprache: "en_US.UTF-8".into(), region: "en_US.UTF-8".into(), metrisch: true }; assert_eq!(auslesen(&zuweisen(&[], &o, &da)), o); let o = Ort { sprache: "de_CH.UTF-8".into(), region: "de_CH.UTF-8".into(), metrisch: false }; assert_eq!(auslesen(&zuweisen(&[], &o, &da)), o);
    }
    #[test] fn uhr_von_hand() { assert!(eingabe("28.12.2026", "14:05").is_some()); for (d, z) in [("31.2.2026", "10:00"), ("1.1.1970", "10:00"), ("1.1.2027", "25:00"), ("", "")] { assert!(eingabe(d, z).is_none(), "{d} {z}") } }
}
