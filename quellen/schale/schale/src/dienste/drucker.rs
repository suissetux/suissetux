// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Drucker in der Taskleiste: wer eingeschaltet ist, Toner und Aufträge. Steht ein Auftrag still, sagt SuisseTux, warum.
use super::{Ev, Fehler};
use crate::daten::{Druckwunsch, Ereignis, Nachricht};
use druckstand::{Drucker, Druckfund, Stand, Stoff, Tinte};
use kern::{klaenge::Klang, t, tf};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::PathBuf, time::{Duration, Instant}};
use tokio::sync::mpsc::UnboundedReceiver;

/// Warum bei diesem Drucker gerade nichts vorangeht
pub fn stoerung(d: &Drucker) -> Option<&'static str> { if d.weg { Some("Nicht verbunden") } else if d.stand == Stand::Angehalten { Some(d.grund.filter(|g| druckstand::haelt_auf(g)).unwrap_or("Angehalten")) } else { d.grund.filter(|g| druckstand::haelt_auf(g)) } }
/// Meldung zu einem Auftrag, der nicht gedruckt werden kann
fn meldung(d: &Drucker, warum: &'static str) -> Nachricht {
    let titel = match warum { "Nicht verbunden" | "Nicht erreichbar" => tf("„{}“ ist nicht verbunden", &d.name), "Angehalten" => tf("„{}“ ist angehalten", &d.name), w => format!("{}: {}", d.name, t(w)) };
    let rat = t(match warum { "Nicht verbunden" | "Nicht erreichbar" => "Bitte einschalten und das Kabel oder das Netzwerk prüfen. Danach wird von selbst gedruckt.", "Kein Papier" => "Bitte Papier einlegen. Danach wird von selbst gedruckt.", "Papierstau" => "Bitte das Papier entfernen. Danach wird von selbst gedruckt.", "Eine Klappe ist offen" => "Bitte alle Klappen schliessen. Danach wird von selbst gedruckt.", "Angehalten" => "Aufträge warten, bis es weitergeht. Das lässt sich beim Drucker einschalten.", _ => "Bitte beim Drucker nachsehen." });
    let a = &d.auftraege; let was = if a.len() == 1 { tf("„{}“ wartet.", &a[0].titel) } else { tf("{} Aufträge warten.", &a.len().to_string()) };
    let weg = a.iter().map(|a| a.nr.to_string()).collect::<Vec<_>>().join(",");
    Nachricht { kennung: format!("drucker:{}", d.kennung), titel, text: format!("{was} {rat}"), symbol: ":bt-drucker".into(), klang: Some(Klang::Warnung), aktionen: vec![("default".into(), String::new()), (format!("drucker:{}", d.kennung), t("Zum Drucker").into()), (format!("druckweg:{weg}"), t(if a.len() > 1 { "Alle abbrechen" } else { "Druck abbrechen" }).into())] }
}
/// Was gemeldet ist: je Drucker der Grund, wie oft er schon in Folge gesehen wurde und bis zu welchem Auftrag gemeldet ist
#[derive(Default)]
struct Gemeldet(HashMap<String, (&'static str, u8, bool, i32)>);
impl Gemeldet {
    /// Ob er weg ist, wurde schon doppelt geprüft. Alles andere erst beim zweiten Mal melden: Beim Aufwachen nennt sich mancher Drucker einen Augenblick „nicht erreichbar“
    fn neu(&mut self, v: &[Drucker]) -> (Vec<Nachricht>, Vec<String>) {
        let mut m = vec![]; let mut erledigt = vec![];
        for d in v { match stoerung(d).filter(|_| !d.auftraege.is_empty()) {
            Some(g) => { let s = self.0.entry(d.kennung.clone()).or_insert((g, 0, false, 0)); if s.0 != g { *s = (g, 0, false, 0) } let neuster = d.auftraege.iter().map(|a| a.nr).max().unwrap_or(0); s.1 = s.1.saturating_add(1); if (s.1 >= 2 || d.weg) && (!s.2 || /* Es kam noch einer dazu */ neuster > s.3) { (s.2, s.3) = (true, neuster); m.push(meldung(d, g)) } }
            None => if self.0.remove(&d.kennung).is_some_and(|s| s.2) { erledigt.push(format!("drucker:{}", d.kennung)) } } }
        self.0.retain(|k, s| v.iter().any(|d| &d.kennung == k) || { if s.2 { erledigt.push(format!("drucker:{k}")) } false }); (m, erledigt)
    }
}
/// Name in Worten: „Schwarz“ statt „BK“
pub fn tintenname(i: &Tinte) -> String { i.farbname().map_or_else(|| i.name.clone(), |n| t(n).into()) }
/// Bei diesen Ständen wird erinnert, je Farbe und Stufe einmal. Nach dem Wechseln beginnt es von vorn.
const STUFEN: [u8; 3] = [druckstand::WENIG, 10, 5];
fn stufe(stand: u8) -> Option<u8> { STUFEN.into_iter().rev().find(|s| stand <= *s) }
/// Was schon gemeldet ist (Drucker und Farbe → Stufe), auch über eine Abmeldung hinweg: Sonst käme dieselbe Meldung bei jedem Start
#[derive(Default)]
struct Erinnert(BTreeMap<String, u8>);
impl Erinnert {
    fn datei() -> Option<PathBuf> { std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state"))).map(|o| o.join("suissetux/toner")) }
    fn aus(t: &str) -> Self { Self(t.lines().filter_map(|z| { let (s, k) = z.split_once('\t')?; Some((k.to_string(), s.parse().ok()?)) }).collect()) }
    fn text(&self) -> String { self.0.iter().map(|(k, s)| format!("{s}\t{k}\n")).collect() }
    fn neu(&mut self, v: &[Drucker]) -> (Vec<Nachricht>, Vec<String>) {
        let (mut m, mut erledigt) = (vec![], vec![]);
        for d in v.iter().filter(|d| !d.weg) {
            let (mut faellig, mut gewechselt) = (false, false);
            for i in &d.tinte { let k = format!("{}\t{}", d.kennung, i.name.replace(['\t', '\n', '\r'], " ")); match stufe(i.stand) { Some(s) => if self.0.get(&k).is_none_or(|g| s < *g) { self.0.insert(k, s); faellig = true }, /* Manche Anzeige schwankt um ein paar Prozent; erst deutlich mehr heisst: neu */ None => if i.stand > druckstand::WENIG + 10 { gewechselt |= self.0.remove(&k).is_some() } } }
            let knapp: Vec<&Tinte> = d.tinte.iter().filter(|i| i.wenig()).collect(); if faellig { m.push(knappheit(d, &knapp)) } else if gewechselt && knapp.is_empty() { erledigt.push(format!("toner:{}", d.kennung)) }
        } (m, erledigt)
    }
}
fn knappheit(d: &Drucker, v: &[&Tinte]) -> Nachricht {
    let alle = |s: Stoff| v.iter().all(|i| i.stoff == s); let titel = if alle(Stoff::Toner) { tf("„{}“: Toner bald wechseln", &d.name) } else if alle(Stoff::Tinte) { tf("„{}“: Tinte bald wechseln", &d.name) } else { tf("„{}“: bald Nachschub nötig", &d.name) };
    let stand = v.iter().map(|i| format!("{} {} %", tintenname(i), i.stand)).collect::<Vec<_>>().join(", ");
    Nachricht { kennung: format!("toner:{}", d.kennung), titel, text: tf("Noch vorhanden: {}. Bitte rechtzeitig Ersatz besorgen und wechseln.", &stand), symbol: ":bt-drucker".into(), klang: Some(Klang::Hinweis), aktionen: vec![("default".into(), String::new()), (format!("drucker:{}", d.kennung), t("Zum Drucker").into())] }
}
// ------------------------------------------------------------------ Neue Drucker anbieten
/// Was schon angeboten wurde (Merkname des Druckers → wie oft). Ein Angebot kommt je Anmeldung einmal und nach dreien nicht mehr; „Nicht mehr anbieten“ beendet es sofort
#[derive(Default)]
struct Angeboten(BTreeMap<String, u8>);
const OFT: u8 = 3;
/// Mehr neue Drucker auf einmal gibt es im Büro oder in der Schule: dann eine einzige Mitteilung, die zur Liste führt
const EINZELN: usize = 2;
impl Angeboten {
    fn datei() -> Option<PathBuf> { Erinnert::datei().map(|p| p.with_file_name("druckerangebot")) }
    fn laden() -> Self { Self(Erinnert::aus(&Self::datei().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()).0) }
    fn sichern(&self) { if let Some(p) = Self::datei() { let _ = p.parent().map(std::fs::create_dir_all); if let Err(e) = std::fs::write(p, Erinnert(self.0.clone()).text()) { eprintln!("Druckerangebot: {e}") } } }
    /// `heute`: in dieser Sitzung schon gezeigt
    fn neu(&mut self, v: &[Druckfund], heute: &mut HashSet<String>) -> Vec<Nachricht> {
        let v: Vec<&Druckfund> = v.iter().filter(|f| !f.merkname().is_empty() && self.0.get(&f.merkname()).is_none_or(|n| *n < OFT) && heute.insert(f.merkname())).collect(); for f in &v { *self.0.entry(f.merkname()).or_default() += 1 }
        if v.len() > EINZELN { return vec![Nachricht { kennung: "neuedrucker".into(), titel: tf("{} neue Drucker gefunden", &v.len().to_string()), text: t("Sie sind noch nicht eingerichtet. In der Liste genügt ein Klick.").into(), symbol: ":bt-drucker".into(), klang: Some(Klang::Hinweis), aktionen: vec![("default".into(), String::new()), ("seite:drucker".into(), t("Drucker ansehen").into())] }] }
        v.into_iter().map(angebot).collect()
    }
    fn nie(&mut self, k: &str) { self.0.insert(k.into(), u8::MAX); }
}
fn kennung_neu(merkname: &str) -> String { format!("neuerdrucker:{merkname}") }
fn angebot(f: &Druckfund) -> Nachricht {
    // Der Name kommt vom Gerät selbst, im Netz also von irgendwem
    let name: String = f.name.chars().filter(|c| !c.is_control()).take(60).collect(); let wo = t(if f.usb { "Er ist am USB-Anschluss und noch nicht eingerichtet." } else { "Er ist im Netzwerk und noch nicht eingerichtet." });
    Nachricht { kennung: kennung_neu(&f.merkname()), titel: tf("Neuer Drucker: {}", &name), text: format!("{wo} {}", t("Ein Klick richtet ihn ein und öffnet seine Einstellungen.")), symbol: ":bt-drucker".into(), klang: Some(Klang::Hinweis), aktionen: vec![("default".into(), String::new()), (f.aufruf(), t("Einrichten").into()), (format!("druckernie:{}", f.merkname()), t("Nicht mehr anbieten").into())] }
}
fn anbieten_an() -> bool { kern::einstellungen::Einstellungen::nachlesen().is_none_or(|e| e.drucker_anbieten) }
/// Sucht kurz nach dem Anmelden und immer dann, wenn sich im Netz ein Drucker ankündigt oder etwas angesteckt wird; sonst ruht der Dienst.
/// Wer keine Drucker einrichten darf (CUPS lehnt ab), bekommt kein Angebot.
async fn anbieten(ev: Ev, mut anlass: tokio::sync::mpsc::Receiver<()>, mut nie: UnboundedReceiver<String>) -> Result<(), Fehler> {
    let mut heute = HashSet::new(); let mut offen: HashSet<String> = HashSet::new(); tokio::time::sleep(Duration::from_secs(12)).await;
    loop {
        if anbieten_an() { match druckstand::suche::neue().await {
            Ok(v) => { // Inzwischen eingerichtet oder ausgeschaltet: Das Angebot verschwindet wieder
                let da: HashSet<String> = v.iter().map(Druckfund::merkname).collect(); for k in offen.extract_if(|k| !da.contains(k)) { ev.send(Ereignis::Erledigt(kennung_neu(&k)))? }
                let mut a = Angeboten::laden(); let m = a.neu(&v, &mut heute); if !m.is_empty() { a.sichern(); offen.extend(da) } for m in m { ev.send(Ereignis::Gemeldet(m))? } }
            Err(e) => eprintln!("Druckersuche: {e}") } }
        // Nach jeder Suche etwas Ruhe: Ein Drucker kündigt sich beim Einschalten mehrmals an
        let ruhe = tokio::time::Instant::now() + Duration::from_secs(20); let mut los = false;
        loop { tokio::select! { k = nie.recv() => match k { Some(k) => { let mut a = Angeboten::laden(); a.nie(&k); a.sichern(); offen.remove(&k); } None => return Ok(()) }, a = anlass.recv(), if !los => match a { Some(()) => los = true, None => return Ok(()) }, _ = tokio::time::sleep_until(ruhe.max(tokio::time::Instant::now() + Duration::from_secs(3))), if los => break } }
        while anlass.try_recv().is_ok() {}
    }
}
async fn abbrechen(v: &[i32]) { for n in v { let _ = tokio::process::Command::new("cancel").arg(n.to_string()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().await; } }
pub async fn laufen(ev: Ev, mut rx: UnboundedReceiver<Druckwunsch>) -> Result<(), Fehler> {
    // Ein Anlass genügt; weitere, bis gesucht wird, sagen nichts Neues
    let (anlass, anlass_rx) = tokio::sync::mpsc::channel(1); let (nie, nie_rx) = tokio::sync::mpsc::unbounded_channel();
    { let e = ev.clone(); tokio::spawn(async move { if let Err(e) = anbieten(e, anlass_rx, nie_rx).await { eprintln!("Druckerangebot: {e}") } }); }
    { let a = anlass.clone(); tokio::spawn(async move { loop { if let Err(e) = druckstand::suche::ankuendigungen(a.clone()).await { eprintln!("Ankündigungen von Druckern: {e}") } if a.is_closed() { return } tokio::time::sleep(Duration::from_secs(300)).await } }); }
    let mut alt: Vec<Drucker> = vec![]; let mut wache = druckstand::wache().aenderungen(); let mut gemeldet = Gemeldet::default(); let mut eilig = Instant::now(); let merkdatei = Erinnert::datei(); let mut erinnert = Erinnert::aus(&merkdatei.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()); tokio::time::sleep(Duration::from_secs(2)).await;
    loop {
        wache.borrow_and_update();
        // Ohne Druckdienst gibt es keine Drucker; das ist kein Fehler
        let mut v = druckstand::lesen(t("Dokument")).await.unwrap_or_default(); druckstand::eintragen(&mut v).await; druckstand::direkt::ergaenzen(&mut v, Duration::from_secs(if eilig > Instant::now() { 8 } else { 4 * 3600 })); let (mut m, mut erledigt) = gemeldet.neu(&v);
        // Auch ohne knappe Farbe ansehen: So fällt auf, dass gewechselt wurde
        if v.iter().any(|d| !d.tinte.is_empty()) && kern::einstellungen::Einstellungen::nachlesen().is_none_or(|e| e.toner_erinnerung) { let alt = erinnert.0.clone(); let (n, e) = erinnert.neu(&v); m.extend(n); erledigt.extend(e); if erinnert.0 != alt && let Some(p) = &merkdatei { let _ = p.parent().map(std::fs::create_dir_all); if let Err(e) = std::fs::write(p, erinnert.text()) { eprintln!("Tonerstand: {e}") } } }
        let arbeit = v.iter().any(|d| !d.auftraege.is_empty());
        for m in m { ev.send(Ereignis::Gemeldet(m))? } for k in erledigt { ev.send(Ereignis::Erledigt(k))? } let (keiner, v_offen) = (v.is_empty(), v.iter().any(|d| d.offen)); if v != alt { alt = v.clone(); ev.send(Ereignis::Drucker(v))? }
        // Ohne eingerichteten Drucker genügt es, selten nachzusehen; mit offener Karte oder laufendem Auftrag soll alles gleich stimmen
        let takt = if eilig > Instant::now() || v_offen { 2 } else if keiner { 45 } else if arbeit { 3 } else { 6 };
        tokio::select! { w = rx.recv() => match w { None => return Ok(()), Some(Druckwunsch::Nie(k)) => { let _ = nie.send(k); } Some(Druckwunsch::Jetzt) => { let _ = anlass.try_send(()); eilig = Instant::now() + Duration::from_secs(40); /* USB: Der Kern braucht einen Augenblick */ tokio::time::sleep(Duration::from_millis(150)).await } Some(Druckwunsch::Abbrechen(n)) => { abbrechen(&n).await; eilig = Instant::now() + Duration::from_secs(8) } }, _ = wache.changed() => {} /* Eben ein- oder ausgeschaltet: sofort zeigen */ _ = warten(takt) => {} }
    }
}
/// Bis zum nächsten Nachsehen. Richtet unterdessen irgendein Programm einen Drucker ein, schreibt CUPS seine Liste neu, und es geht gleich weiter
async fn warten(takt: u64) {
    let stand = || std::fs::metadata("/etc/cups/printers.conf").ok().and_then(|m| m.modified().ok()); let vorher = stand(); let bis = Instant::now() + Duration::from_secs(takt);
    loop { let rest = bis.saturating_duration_since(Instant::now()); if rest.is_zero() { return } tokio::time::sleep(rest.min(Duration::from_secs(2))).await; if stand() != vorher { return } }
}
#[cfg(test)]
mod tests {
    use super::*; use druckstand::Auftrag;
    fn d(weg: bool, grund: Option<&'static str>, n: i32) -> Drucker { Drucker { kennung: "l".into(), name: "Laser".into(), weg, grund, auftraege: (1..=n).map(|nr| Auftrag { nr, titel: "Brief.odt".into(), laeuft: true }).collect(), ..Default::default() } }
    #[test] fn an_toner_erinnern() {
        let f = |n: &str, stand| Tinte { name: n.into(), stand, stoff: Stoff::Toner, farbe: None }; let mit = |v: Vec<Tinte>| [Drucker { tinte: v, ..d(false, None, 0) }]; let mut e = Erinnert::default(); assert!(e.neu(&mit(vec![f("BK", 21), f("C", 60)])).0.is_empty());
        let m = e.neu(&mit(vec![f("BK", 20), f("C", 14), f("M", 60)])).0; assert_eq!((m[0].titel.as_str(), m[0].text.as_str()), ("„Laser“: Toner bald wechseln", "Noch vorhanden: Schwarz 20 %, Cyan 14 %. Bitte rechtzeitig Ersatz besorgen und wechseln.")); assert_eq!(m[0].aktionen[1].0, "drucker:l");
        // Dasselbe nicht noch einmal, auch nicht nach einer Abmeldung; bei 10 % und 5 % wieder
        let mut e = Erinnert::aus(&e.text()); assert!(e.neu(&mit(vec![f("BK", 19), f("C", 11)])).0.is_empty()); assert_eq!(e.neu(&mit(vec![f("BK", 10), f("C", 11)])).0.len(), 1); assert_eq!(e.neu(&mit(vec![f("BK", 3), f("C", 11)])).0.len(), 1); assert!(e.neu(&mit(vec![f("BK", 0), f("C", 11)])).0.is_empty());
        // Gewechselt: Meldung weg, später wird wieder erinnert. Ein ausgeschalteter Drucker sagt nichts Neues.
        assert_eq!(e.neu(&mit(vec![f("BK", 100), f("C", 98)])), (vec![], vec!["toner:l".to_string()])); let weg = [Drucker { weg: true, ..mit(vec![f("BK", 8)])[0].clone() }]; assert!(e.neu(&weg).0.is_empty()); assert_eq!(e.neu(&mit(vec![f("BK", 18)])).0.len(), 1); assert!(Erinnert::aus("quatsch\n\t\nx\ty").0.is_empty());
    }
    #[test] fn neue_drucker_anbieten() {
        let f = |n: &str| Druckfund { name: n.into(), adresse: format!("dnssd://{}._ipp._tcp.local/", n.replace(' ', "%20")), treiberlos: true, ..Default::default() }; let mut a = Angeboten::default();
        for i in 0..4 { let mut heute = HashSet::new(); let m = a.neu(&[f("Canon TS5350")], &mut heute); assert_eq!(m.len(), (i < 3) as usize, "Anmeldung {i}"); assert!(a.neu(&[f("Canon TS5350")], &mut heute).is_empty());
            if let Some(m) = m.first() { assert_eq!((m.titel.as_str(), m.aktionen[1].0.as_str()), ("Neuer Drucker: Canon TS5350", "druckerneu:dnssd://Canon%20TS5350._ipp._tcp.local/\tCanon TS5350\t\t")); assert_eq!(m.aktionen[2].0, "druckernie:canonts5350") } }
        let mut h = HashSet::new(); a.nie("hpm404"); assert!(a.neu(&[f("HP M404")], &mut h).is_empty()); let m = a.neu(&[f("A1"), f("B2"), f("C3"), f("HP M404")], &mut h); assert_eq!((m.len(), m[0].titel.as_str(), m[0].aktionen[1].0.as_str()), (1, "3 neue Drucker gefunden", "seite:drucker"));
        let b = Angeboten(Erinnert::aus(&Erinnert(a.0.clone()).text()).0); assert_eq!(b.0, a.0);
    }
    #[test] fn haengender_auftrag_wird_einmal_gemeldet() {
        let mut g = Gemeldet::default(); let aus = [d(true, None, 1)]; let m = g.neu(&aus).0; assert_eq!(m[0].titel, "„Laser“ ist nicht verbunden"); assert!(m[0].text.starts_with("„Brief.odt“ wartet. ")); assert_eq!(m[0].aktionen.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["default", "drucker:l", "druckweg:1"]); assert!(g.neu(&aus).0.is_empty());
        let mehr = [d(true, None, 2)]; assert!(g.neu(&mehr).0[0].text.starts_with("2 Aufträge warten.")); assert!(g.neu(&mehr).0.is_empty()); assert!(g.neu(&aus).0.is_empty());
        // Anderer Grund: neue Meldung. Erledigt: alte weg.
        let p = [d(false, Some("Kein Papier"), 2)]; assert!(g.neu(&p).0.is_empty()); let m = g.neu(&p).0; assert_eq!(m[0].titel, "Laser: Kein Papier"); assert!(m[0].text.starts_with("2 Aufträge warten.")); assert_eq!(m[0].aktionen[2].0, "druckweg:1,2"); assert_eq!(g.neu(&[d(false, None, 0)]).1, ["drucker:l"]); assert!(g.neu(&[d(true, None, 0)]).0.is_empty());
        assert_eq!([stoerung(&d(false, Some("Tinte oder Toner geht zur Neige"), 1)), stoerung(&Drucker { stand: Stand::Angehalten, ..d(false, None, 1) })], [None, Some("Angehalten")]);
    }
}
