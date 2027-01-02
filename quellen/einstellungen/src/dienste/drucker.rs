// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Drucker: Stand und Aufträge über IPP lesen, Drucker suchen, einrichten und einstellen mit den Programmen von CUPS.
//! Kein Zugang mit Rechten nötig: Wer in der Gruppe `lpadmin` ist (das erste Konto), darf es, sonst lehnt CUPS ab.
use super::*;
use crate::t;
use druckstand::{ipp, suche::{funde_aus, treiberlos}};
const VORSPANN: &str = "/usr/share/cups/data"; const NICHT_DA: Hinweis = Hinweis("Der Drucker antwortet nicht. Ist er eingeschaltet?"); const OHNE_TREIBER: &str = "Kein passender Treiber gefunden. Bitte von Hand wählen.";

/// Programm von CUPS mit englischer Ausgabe; Werte stehen nie vorne, wo sie als Schalter gälten
async fn cups(sekunden: u64, befehl: &[&str]) -> Result<String, Fehler> {
    let a = tokio::time::timeout(Duration::from_secs(sekunden), tokio::process::Command::new(befehl[0]).args(&befehl[1..]).env("LC_ALL", "C.UTF-8").env_remove("LANGUAGE").env_remove("CUPS_SERVER").stdin(std::process::Stdio::null()).kill_on_drop(true).output()).await??;
    if a.status.success() { return Ok(String::from_utf8_lossy(&a.stdout).into_owned()) } let f = String::from_utf8_lossy(&a.stderr); let f = f.trim();
    if ["Forbidden", "Unauthorized", "not authorized"].iter().any(|w| f.contains(w)) { return Err(Hinweis("Drucker einrichten darf nur, wer diesen PC verwaltet").into()) } Err(format!("{}: {f}", befehl[0]).into())
}

// ------------------------------------------------------------------ Lesen
/// Beschreibungen nach Kennung und Stand der Einstellungen: Sie sind gross und ändern sich selten
static GEMERKT: Mutex<Option<HashMap<String, (i32, Vec<Druckoption>)>>> = Mutex::new(None);
fn gemerkt<R>(f: impl FnOnce(&mut HashMap<String, (i32, Vec<Druckoption>)>) -> R) -> R { f(GEMERKT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }
async fn optionen(kennung: &str, stand: i32) -> Vec<Druckoption> {
    if let Some(v) = gemerkt(|m| m.get(kennung).filter(|x| x.0 == stand && stand != 0).map(|x| x.1.clone())) { return v }
    let v = ipp::ppd(kennung).await.map(|p| optionen_aus(&p, kern::sprache::kuerzel())).unwrap_or_default(); gemerkt(|m| m.insert(kennung.into(), (stand, v.clone()))); v
}
/// So lange darf die Frage, ob ein Drucker eingeschaltet ist, eine Seite aufhalten. Wer im Netz da ist, antwortet viel schneller; alles andere trägt die Wache nach
const GLEICH: Duration = Duration::from_millis(150);
pub async fn lesen() -> Druckseite {
    let Ok(mut v) = druckstand::lesen(t("Dokument")).await.inspect_err(|e| eprintln!("Drucker: {e}")) else { return Druckseite::default() }; druckstand::eintragen_in(&mut v, GLEICH).await; druckstand::direkt::ergaenzen(&mut v, Duration::from_secs(60));
    let auftraege = v.iter().flat_map(|d| d.auftraege.iter().map(|a| Druckauftrag { nr: a.nr, drucker: d.name.clone(), titel: a.titel.clone(), laeuft: a.laeuft && !d.weg })).collect(); let mut drucker = vec![];
    for d in v { drucker.push(Drucker { optionen: optionen(&d.kennung, d.geaendert).await, auftraege: d.auftraege.len() as u32, kennung: d.kennung, name: d.name, ort: d.ort, modell: d.modell, adresse: d.adresse, standard: d.standard, stand: d.stand, grund: d.grund, tinte: d.tinte, weg: d.weg, offen: d.offen }) }
    Druckseite { erinnern: kern::einstellungen::Einstellungen::nachlesen().is_none_or(|e| e.toner_erinnerung), anbieten: kern::einstellungen::Einstellungen::nachlesen().is_none_or(|e| e.drucker_anbieten), dienst: true, drucker, auftraege }
}
/// Namen für die Seite „Geräte“, der Standarddrucker zuerst; wer fehlt, steht mit dabei
pub async fn namen() -> Option<Vec<String>> { let mut v = druckstand::lesen("").await.ok()?; druckstand::eintragen_in(&mut v, GLEICH).await; Some(v.into_iter().map(|d| if d.weg { format!("{} ({})", d.name, t("Nicht verbunden")) } else { d.name }).collect()) }

// ------------------------------------------------------------------ Möglichkeiten eines Druckers (PPD)
/// Was die Hersteller verschieden nennen, heisst bei uns gleich
const BEKANNT: [(&str, &str); 24] = [("PageSize", "Papierformat"), ("Duplex", "Beidseitig drucken"), ("JCLDuplex", "Beidseitig drucken"), ("EFDuplex", "Beidseitig drucken"), ("KD03Duplex", "Beidseitig drucken"), ("BRDuplex", "Beidseitig drucken"), ("ColorModel", "Farbe"), ("ColorMode", "Farbe"), ("BRMonoColor", "Farbe"), ("SelectColor", "Farbe"), ("HPColorMode", "Farbe"), ("Color", "Farbe"),
    ("cupsPrintQuality", "Druckqualität"), ("OutputMode", "Druckqualität"), ("Quality", "Druckqualität"), ("StpQuality", "Druckqualität"), ("PrintQuality", "Druckqualität"), ("Resolution", "Auflösung"), ("InputSlot", "Papierfach"), ("MediaType", "Papierart"), ("OutputBin", "Ausgabefach"), ("StapleLocation", "Heften"), ("TonerSaveMode", "Toner sparen"), ("BRTonerSaveMode", "Toner sparen")];
fn wort(name: &str, k: &str) -> Option<&'static str> {
    let s = k.to_ascii_lowercase(); let s = s.as_str();
    match name {
        "Beidseitig drucken" => match s { "none" | "off" | "false" | "simplex" => Some("Aus"), "duplexnotumble" | "longedge" => Some("Lange Seite"), "duplextumble" | "shortedge" => Some("Kurze Seite"), _ => None },
        "Farbe" => match s { "gray" | "fastgray" | "devicegray" | "kgray" | "black" | "mono" | "monochrome" | "grayscale" | "blackandwhite" | "bw" => Some("Schwarzweiss"), "rgb" | "cmyk" | "cmy" | "color" | "colour" | "fullcolor" | "devicergb" | "devicecmyk" => Some("In Farbe"), _ => None },
        _ => match s { "auto" | "automatic" | "automatically" | "autoselect" | "default" | "printerdefault" => Some("Automatisch"), "draft" | "fastdraft" => Some("Entwurf"), "normal" | "standard" => Some("Normal"), "high" | "best" => Some("Hoch"), "true" | "on" => Some("Ein"), "false" | "off" | "none" => Some("Aus"), "stationery" | "plain" => Some("Normalpapier"), _ => None },
    }
}
/// Zeichen in `<…>` stehen in PPD-Dateien als Hexzahlen
fn klartext(s: &str) -> String {
    let mut aus = String::new(); let mut r = s; while let Some((a, b)) = r.split_once('<') { aus.push_str(a); let Some((h, c)) = b.split_once('>') else { aus.push('<'); aus.push_str(b); return aus }; let z: String = h.split_whitespace().collect(); let v: Option<Vec<u8>> = (!z.is_empty() && z.len() % 2 == 0 && z.is_ascii()).then(|| (0..z.len()).step_by(2).map(|i| u8::from_str_radix(&z[i..i + 2], 16).ok()).collect()).flatten();
        match v { Some(v) => aus.push_str(&String::from_utf8_lossy(&v)), None => { aus.push('<'); aus.push_str(h); aus.push('>') } } r = c } aus.push_str(r); aus.trim().into()
}
fn teilen(s: &str) -> (&str, String) { let (k, n) = s.split_once('/').unwrap_or((s, "")); let k = k.trim(); (k, if n.trim().is_empty() { k.into() } else { klartext(n) }) }
/// Alle Einstellungen, die der Treiber kennt; bekannte zuerst und in unseren Worten
pub fn optionen_aus(ppd: &str, sprache: &str) -> Vec<Druckoption> {
    let mut v: Vec<Druckoption> = vec![]; let mut offen: Option<Druckoption> = None; let mut vorgaben: HashMap<&str, String> = HashMap::new(); let mut worte: HashMap<(String, String), String> = HashMap::new(); let mut im_text = false; let vor = format!("*{sprache}.");
    for z in ppd.lines() {
        let z = z.trim_end(); // Mehrzeilige Werte enden mit dem nächsten Anführungszeichen
        if im_text { im_text = z.matches('"').count() % 2 == 0; continue } im_text = z.matches('"').count() % 2 == 1; let Some(rest) = z.strip_prefix('*') else { continue }; if rest.starts_with('%') { im_text = false; continue }
        if let Some(r) = z.strip_prefix(&vor) { let r = r.split_once(':').map_or(r, |x| x.0); if let Some((k, w)) = r.split_once(' ') { let (w, n) = teilen(w); worte.insert(if k == "Translation" { (w.into(), String::new()) } else { (k.into(), w.into()) }, n); } continue }
        let Some((kopf, wert)) = rest.split_once(':') else { continue };
        if let Some(r) = kopf.strip_prefix("OpenUI").or_else(|| kopf.strip_prefix("JCLOpenUI")) { let (k, n) = teilen(r.trim().trim_start_matches('*')); offen = (wert.trim() != "PickMany" && !k.is_empty() && k != "PageRegion").then(|| Druckoption { schluessel: k.into(), name: n, ..Default::default() }) }
        else if kopf.starts_with("CloseUI") || kopf.starts_with("JCLCloseUI") { v.extend(offen.take()) }
        else if let Some(k) = kopf.strip_prefix("Default") { vorgaben.insert(k, wert.trim().into()); }
        else if let Some(o) = &mut offen && let Some((k, w)) = kopf.split_once(' ') && k == o.schluessel { let (w, n) = teilen(w); if !w.is_empty() && !o.werte.iter().any(|x| x.0 == w) { o.werte.push((w.into(), n)) } }
    }
    for o in &mut v {
        let k = o.schluessel.clone(); o.jetzt = vorgaben.get(k.as_str()).cloned().unwrap_or_default(); if let Some(n) = worte.get(&(k.clone(), String::new())) { o.name = n.clone() } for w in &mut o.werte { if let Some(n) = worte.get(&(k.clone(), w.0.clone())) { w.1 = n.clone() } }
        let bekannt = BEKANNT.iter().find(|b| b.0 == k).map(|b| b.1);
        // Unsere Worte nur, wenn danach keine zwei Werte gleich heissen
        let neu: Vec<String> = o.werte.iter().map(|w| wort(bekannt.unwrap_or(""), &w.0).map_or_else(|| w.1.clone(), |n| t(n).into())).collect(); if (1..neu.len()).all(|i| !neu[..i].contains(&neu[i])) { for (w, n) in o.werte.iter_mut().zip(neu) { w.1 = n } }
        if let Some(b) = bekannt { o.name = t(b).into(); o.rang = BEKANNT.iter().position(|x| x.1 == b).unwrap_or(0) as u8 + 1 }
    }
    // Heissen zwei Einstellungen gleich, bleibt die erste vorn und die andere unter „Weitere“ mit dem Wort des Herstellers
    let mut da = std::collections::HashSet::new(); for o in &mut v { if o.rang > 0 && !da.insert(o.rang) { o.rang = 0; o.name = format!("{} ({})", o.name, o.schluessel) } }
    v.retain(|o| o.werte.len() > 1); v.sort_by_key(|o| if o.rang == 0 { u8::MAX } else { o.rang }); v
}

/// Worte aus den Tabellen, für die Prüfung der Übersetzungen
pub fn texte() -> impl Iterator<Item = &'static str> { ["Schwarz", "Cyan", "Magenta", "Gelb"].into_iter().chain(druckstand::GRUENDE.iter().map(|g| g.1).chain(BEKANNT.iter().map(|b| b.1)).chain([OHNE_TREIBER, "Aus", "Lange Seite", "Kurze Seite", "Schwarzweiss", "In Farbe", "Automatisch", "Entwurf", "Normal", "Hoch", "Ein", "Normalpapier"])) }

// ------------------------------------------------------------------ Suchen und Einrichten
/// Erst nach der Suche fragen, was schon da ist: Inzwischen kann einer eingerichtet worden sein
pub async fn suchen() -> Result<Vec<Druckfund>, Fehler> {
    let t = cups(25, &["lpinfo", "--timeout", "8", "-l", "-v"]).await?; let da: Vec<String> = ipp::fragen(ipp::DRUCKER, &[], &["device-uri"], 4).await?.iter().map(|g| g.text("device-uri")).collect(); Ok(funde_aus(&t, &da))
}
/// Alle Treiber für die Auswahl von Hand: (Kennung für CUPS, Name)
pub async fn treiber() -> Result<Vec<(String, String)>, Fehler> { let mut v = treiber_aus(&cups(40, &["lpinfo", "-m"]).await?); v.sort_by_key(|x| x.1.to_lowercase()); v.dedup_by(|a, b| a.1 == b.1); Ok(v) }
fn treiber_aus(t: &str) -> Vec<(String, String)> { t.lines().filter_map(|z| z.split_once(' ')).map(|(k, n)| (k.trim().to_string(), n.trim().to_string())).filter(|x| !x.0.is_empty() && !x.0.starts_with('-') && !x.1.is_empty() && x.0 != "everywhere" && x.0 != "raw").collect() }
/// Name für CUPS: nur Buchstaben, Ziffern und `_`, noch nicht vergeben
pub fn kennung(name: &str, da: &[String]) -> String {
    let mut k = String::new(); for z in name.chars() { for c in kern::suche::schlicht(&z.to_string()).chars() { if c.is_ascii_alphanumeric() { k.push(if z.is_uppercase() { c.to_ascii_uppercase() } else { c }) } else if !k.ends_with('_') && !k.is_empty() { k.push('_') } } }
    k.truncate(60); let k = k.trim_matches('_'); let k = if k.is_empty() { "Drucker" } else { k }; let mut n = k.to_string(); let mut i = 2; while da.iter().any(|d| d.eq_ignore_ascii_case(&n)) { n = format!("{k}_{i}"); i += 1 } n
}
/// Eingetippte Adresse: Rechnername, IP oder ganze Adresse einer erlaubten Art
pub fn adresse(s: &str) -> Option<(String, bool)> {
    let s = s.trim(); if s.is_empty() || s.len() > 250 || s.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'`<>\\".contains(c)) { return None }
    if let Some((art, r)) = s.split_once("://") { return (["ipp", "ipps", "socket", "lpd", "http", "https"].contains(&art) && !r.is_empty() && !r.starts_with(['/', '-'])).then(|| (s.into(), true)) }
    (!s.starts_with(['-', '.']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:[]".contains(c))).then(|| (s.into(), false))
}
/// Manche Drucker melden sich verschlüsselt an, können es dann aber nicht (abgelaufenes oder fehlendes Zertifikat, alte Verschlüsselung).
/// Dann hilft derselbe Drucker ohne Verschlüsselung. Nur bei selbst gefundenen: Wer `ipps://` eintippt, meint es so
fn ohne_tls(uri: &str) -> Option<String> { uri.contains("._ipps._tcp").then(|| uri.replacen("ipps://", "ipp://", 1).replacen("._ipps._tcp", "._ipp._tcp", 1)) }
/// Rechnen wir hier mit A4? Nur in diesen Ländern ist „Letter“ üblich (LC_PAPER, sonst LANG)
fn a4(sprache: &str) -> bool { let land = sprache.split(['.', '@']).next().unwrap_or("").split('_').nth(1).unwrap_or(""); !["US", "CA", "MX", "PR", "PH", "CL", "CO", "VE", "GT", "CR", "PA", "SV", "NI", "DO"].contains(&land) }
/// Viele Drucker melden „Letter“ als Vorgabe, obwohl hier A4 im Fach liegt. Klappt das Umstellen nicht, bleibt der Drucker trotzdem eingerichtet
async fn papier(k: &str) {
    let l = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|w| !w.is_empty())).unwrap_or_default(); if !a4(&l) { return }
    let v = optionen(k, 0).await; if v.iter().any(|o| o.schluessel == "PageSize" && o.jetzt == "Letter" && o.werte.iter().any(|w| w.0 == "A4")) && let Err(e) = option(k, "PageSize", "A4").await { eprintln!("Papierformat: {e}") }
}
/// Neuen Drucker anlegen. `treiber`: von Hand gewählt, sonst sucht CUPS den passenden. Gibt die Kennung zurück
async fn dazu(f: &Druckfund, treiber: Option<&str>) -> Result<String, Fehler> {
    /* Was CUPS nur für den Druckdialog angelegt hat, verschwindet von selbst */ let da = ipp::fragen(ipp::DRUCKER, &[], &["printer-name", "printer-is-temporary"], 4).await?.iter().filter(|g| g.ja("printer-is-temporary") != Some(true)).map(|g| g.text("printer-name")).collect::<Vec<_>>(); let k = kennung(&f.name, &da); if f.adresse.starts_with('-') || treiber.is_some_and(|t| t.starts_with('-')) { return Err("Adresse".into()) }
    let name: String = f.name.chars().filter(|c| !c.is_control()).take(100).collect();
    let bei = async |uri: &str, m: &str| cups(60, &["lpadmin", "-p", &k, "-v", uri, "-m", m, "-D", &name, "-E"]).await; let anlegen = async |m: &str| bei(&f.adresse, m).await;
    let r = match treiber { Some(t) => anlegen(t).await, None => {
        let mut r = if f.treiberlos { match (anlegen("everywhere").await, ohne_tls(&f.adresse)) { (Err(e), Some(u)) => { eprintln!("{e}; neuer Versuch ohne Verschlüsselung"); bei(&u, "everywhere").await } (r, _) => r } } else { Err(Hinweis(OHNE_TREIBER).into()) };
        if r.is_err() && let Some(m) = vorschlag(f).await { r = anlegen(&m).await } else if r.is_err() && f.treiberlos { r = r.map_err(|e| { eprintln!("{e}"); if e.is::<Hinweis>() { e } else { NICHT_DA.into() } }) } r } };
    // Halb angelegte Drucker nicht stehen lassen
    if let Err(e) = r { let _ = cups(10, &["lpadmin", "-x", &k]).await; return Err(e) }
    papier(&k).await; if da.is_empty() && let Err(e) = standard(&k).await { eprintln!("Standarddrucker: {e}") } Ok(k)
}
pub async fn einrichten(f: Druckfund, treiber: Option<String>) -> Result<Folge, Fehler> { match dazu(&f, treiber.as_deref()).await { Ok(k) => Ok(Folge::DruckerDa(k, f.adresse)), Err(e) if treiber.is_none() && e.downcast_ref::<Hinweis>().is_some_and(|h| h.0 == OHNE_TREIBER) => Ok(Folge::TreiberFehlt(f)), Err(e) => Err(e) } }
/// Bester Treiber laut CUPS
async fn vorschlag(f: &Druckfund) -> Option<String> {
    let erster = |t: String| treiber_aus(&t).into_iter().next().map(|x| x.0);
    if !f.kennung.is_empty() && !f.kennung.starts_with('-') && let Some(m) = cups(20, &["lpinfo", "--device-id", &f.kennung, "-m"]).await.ok().and_then(erster) { return Some(m) }
    if f.modell.is_empty() || f.modell.starts_with('-') { return None } cups(20, &["lpinfo", "--make-and-model", &f.modell, "-m"]).await.ok().and_then(erster)
}
/// Von Hand mit Adresse: zuerst der Weg ohne Treiber, mit gewähltem Treiber der übliche Anschluss 9100
pub async fn von_hand(ein: &str, treiber: Option<&str>) -> Result<String, Fehler> {
    let (a, ganz) = adresse(ein).ok_or(Hinweis("Diese Adresse stimmt nicht"))?; let name = if ganz { a.split_once("://").map_or("", |x| x.1).split(['/', ':', '?']).next().unwrap_or("").to_string() } else { a.clone() };
    let uri = if ganz { a } else if treiber.is_some() { format!("socket://{a}:9100") } else { format!("ipp://{a}/ipp/print") };
    let f = Druckfund { name: format!("{} {name}", t("Drucker")), treiberlos: treiberlos(&uri), adresse: uri, ..Default::default() };
    dazu(&f, treiber).await.map_err(|e| if treiber.is_none() && !e.downcast_ref::<Hinweis>().is_some_and(|h| h.0.starts_with("Drucker einrichten")) { Hinweis("Der Drucker antwortet nicht. Ältere Drucker brauchen einen Treiber: bitte unten wählen.").into() } else { e })
}

// ------------------------------------------------------------------ Ändern
/// Kennungen kommen aus der Liste von CUPS; ein führender Strich gälte als Schalter
fn gut(k: &str) -> Result<&str, Fehler> { if k.is_empty() || k.starts_with('-') || k.contains(['/', '#']) || k.chars().any(|c| c.is_whitespace() || c.is_control()) { Err("Drucker".into()) } else { Ok(k) } }
pub async fn standard(k: &str) -> Result<(), Fehler> {
    cups(20, &["lpadmin", "-d", gut(k)?]).await?;
    // Eine eigene Wahl in ~/.cups/lpoptions ginge vor und machte die neue wirkungslos
    if let Some(h) = std::env::var_os("HOME") { let p = std::path::Path::new(&h).join(".cups/lpoptions"); if let Ok(t) = std::fs::read_to_string(&p) { let neu = ohne_vorgabe(&t); if neu != t { kern::sicher_schreiben(&p, &neu)? } } } Ok(())
}
fn ohne_vorgabe(t: &str) -> String { t.lines().map(|z| z.strip_prefix("Default ").map_or(z.to_string(), |r| format!("Dest {r}")) + "\n").collect() }
pub async fn option(k: &str, schluessel: &str, wert: &str) -> Result<(), Fehler> {
    // Nur, was der Treiber selbst anbietet
    let v = optionen(gut(k)?, 0).await; if !v.iter().any(|o| o.schluessel == schluessel && o.werte.iter().any(|w| w.0 == wert)) { return Err("Option".into()) }
    let r = cups(30, &["lpadmin", "-p", k, "-o", &format!("{schluessel}={wert}")]).await; gemerkt(|m| m.remove(k)); r.map(|_| ())
}
pub async fn umbenennen(k: &str, name: &str, ort: &str) -> Result<(), Fehler> { let s = |t: &str| t.chars().filter(|c| !c.is_control()).take(100).collect::<String>().trim().to_string(); let n = s(name); if n.is_empty() { return Err("Name leer".into()) } cups(20, &["lpadmin", "-p", gut(k)?, "-D", &n, "-L", &s(ort)]).await.map(|_| ()) }
pub async fn weg(k: &str) -> Result<(), Fehler> { cups(20, &["lpadmin", "-x", gut(k)?]).await.map(|_| ()) }
pub async fn anhalten(k: &str, an: bool) -> Result<(), Fehler> { let k = gut(k)?; if an { cups(20, &["cupsdisable", k]).await? } else { cups(20, &["cupsaccept", k]).await?; cups(20, &["cupsenable", k]).await? }; Ok(()) }
pub async fn abbrechen(nr: i32) -> Result<(), Fehler> { if nr <= 0 { return Err("Auftrag".into()) } match cups(20, &["cancel", &nr.to_string()]).await { Err(e) if e.to_string().contains("completed") => Ok(()), r => r.map(|_| ()) } }
pub async fn testseite(k: &str) -> Result<(), Fehler> {
    let d = ["default-testpage.pdf", "testprint"].iter().map(|n| format!("{VORSPANN}/{n}")).find(|p| std::path::Path::new(p).is_file()).ok_or(Hinweis("Die Testseite fehlt"))?; cups(30, &["lp", "-d", gut(k)?, "-t", t("Testseite"), "-o", "print-scaling=auto-fit", "--", &d]).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PPD: &str = "*PPD-Adobe: \"4.3\"\n*% OpenUI im Kommentar \" bleibt ohne Wirkung\n*OpenGroup: General/General\n*OpenUI *PageSize/Media Size: PickOne\n*DefaultPageSize: A4\n*PageSize A4/A4: \"<</PageSize[595 842]\n/ImagingBBox null>>setpagedevice\"\n*End\n*PageSize Letter/US Letter: \"x\"\n*CloseUI: *PageSize\n*OpenUI *PageRegion: PickOne\n*PageRegion A4: \"\"\n*PageRegion Letter: \"\"\n*CloseUI: *PageRegion\n*OpenUI *Duplex/2-Sided Printing: PickOne\n*DefaultDuplex: DuplexNoTumble\n*Duplex None/Off (1-Sided): \"\"\n*Duplex DuplexNoTumble/Long-Edge: \"\"\n*Duplex DuplexTumble/Short-Edge: \"\"\n*CloseUI: *Duplex\n*OpenUI *ColorModel/Output Mode: PickOne\n*DefaultColorModel: RGB\n*ColorModel Gray/Grayscale: \"\"\n*ColorModel RGB/Color: \"\"\n*CloseUI: *ColorModel\n*OpenUI *HPFuser/Fuser: PickOne\n*DefaultHPFuser: Std\n*HPFuser Std/Standard Mode: \"\"\n*HPFuser Hot/Hei<C39F>: \"\"\n*CloseUI: *HPFuser\n*OpenUI *Eins/Nur einer: PickOne\n*Eins A: \"\"\n*CloseUI: *Eins\n*de.Translation HPFuser/Fixierung: \"\"\n*de.HPFuser Std/Üblich: \"\"\n";
    #[test] fn papierformat() { assert!(a4("de_CH.UTF-8") && a4("fr_CH") && a4("en_GB.UTF-8") && a4("C") && a4("") && a4("de_DE@euro")); assert!(!a4("en_US.UTF-8") && !a4("es_MX")); }
    #[test] fn rueckfall_ohne_verschluesselung() {
        assert_eq!(ohne_tls("ipps://Canon%20TS5350._ipps._tcp.local/").as_deref(), Some("ipp://Canon%20TS5350._ipp._tcp.local/")); assert_eq!(ohne_tls("dnssd://HP._ipps._tcp.local/?uuid=1").as_deref(), Some("dnssd://HP._ipp._tcp.local/?uuid=1"));
        for u in ["ipps://drucker.example:631/ipp/print", "ipp://A._ipp._tcp.local/", "usb://HP/Laser"] { assert_eq!(ohne_tls(u), None) }
    }
    #[test] fn beschreibung_lesen() {
        let v = optionen_aus(PPD, "de"); assert_eq!(v.iter().map(|o| o.schluessel.as_str()).collect::<Vec<_>>(), ["PageSize", "Duplex", "ColorModel", "HPFuser"]); assert_eq!(v[0].jetzt, "A4"); assert_eq!(v[0].werte, [("A4".into(), "A4".into()), ("Letter".into(), "US Letter".to_string())]);
        assert_eq!(v[1].jetzt, "DuplexNoTumble"); assert_eq!(v[1].werte.len(), 3); assert!(v[2].rang > 0 && v[3].rang == 0); assert_eq!(v[3].name, "Fixierung"); assert_eq!(v[3].werte[0].1, "Üblich"); assert_eq!(v[3].werte[1].1, "Heiß"); assert!(optionen_aus("", "de").is_empty() && optionen_aus("*OpenUI *X/Y: PickOne\n*X \"", "de").is_empty());
    }
    #[test] fn kennungen_und_adressen() {
        assert_eq!(kennung("HP LaserJet (Büro)", &[]), "HP_LaserJet_Buro"); assert_eq!(kennung("HP", &["hp".into()]), "HP_2"); assert_eq!(kennung("- /#", &[]), "Drucker"); assert_eq!(kennung("プリンター", &[]), "Drucker");
        for a in ["192.168.1.50", "drucker.local", "[fe80::1]", "ipp://x/ipp/print"] { assert!(adresse(a).is_some(), "{a}") } for a in ["", "-h x", "file:///etc/passwd", "a b", "x;rm", "smb://x", "ipp://", "ipp://-x", "../x", "a\"b"] { assert!(adresse(a).is_none(), "{a}") }
        assert!(gut("-x").is_err() && gut("a b").is_err() && gut("Buero_2").is_ok()); assert_eq!(ohne_vorgabe("Default HP sides=x\nDest B\n"), "Dest HP sides=x\nDest B\n");
    }
}
