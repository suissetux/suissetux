// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Drucker lesen und feststellen, ob sie wirklich da sind. CUPS allein genügt dafür nicht: Es nennt einen Drucker „bereit“, bis der nächste Auftrag scheitert.
//! Nur lesen. Geprüft wird so sanft, dass kein Drucker aus dem Schlaf geholt wird: am USB über das, was der Kern schon weiss, im Netz zuerst mit einem Ping.
pub mod direkt;
pub mod erreichbar;
pub mod ipp;
pub mod suche;
use ipp::Gruppe;
pub use erreichbar::{eintragen, eintragen_in, erreichbar, wache};
pub use suche::Druckfund;
pub type Fehler = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand { #[default] Bereit, Druckt, Angehalten }
/// Tinte oder Toner; `farbe` fehlt bei mehrfarbigen Patronen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tinte { pub name: String, pub farbe: Option<[u8; 3]>, pub stand: u8, pub stoff: Stoff }
/// Was da zur Neige geht; `Anderes` ist zum Beispiel die Trommel
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stoff { Toner, Tinte, #[default] Anderes }
/// Ab diesem Stand soll man an Ersatz denken
pub const WENIG: u8 = 20;
impl Tinte {
    pub fn wenig(&self) -> bool { self.stand <= WENIG }
    /// „BK“ oder „Black Toner“ sagt nicht jedem etwas. Steht eine Bestellnummer dabei, bleibt der Name, wie er ist.
    pub fn farbname(&self) -> Option<&'static str> {
        const FARBEN: [(&str, &[&str]); 4] = [("Schwarz", &["black", "bk", "k", "schwarz", "noir", "nero"]), ("Cyan", &["cyan", "c"]), ("Magenta", &["magenta", "m"]), ("Gelb", &["yellow", "y", "gelb", "jaune", "giallo"])];
        if self.stoff == Stoff::Anderes || self.name.bytes().any(|b| b.is_ascii_digit()) { return None } let n = self.name.to_lowercase(); let worte: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).collect(); let mut v = FARBEN.iter().filter(|f| f.1.iter().any(|w| worte.contains(w))); let f = v.next()?; v.next().is_none().then_some(f.0)
    }
}
/// `geaendert`: Stand der Beschreibung (PPD); `weg`: eingerichtet, aber gerade ausgeschaltet oder abgesteckt; `offen`: Das wird gerade zum ersten Mal geprüft
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drucker { pub kennung: String, pub name: String, pub ort: String, pub modell: String, pub adresse: String, pub standard: bool, pub stand: Stand, pub grund: Option<&'static str>, pub tinte: Vec<Tinte>, pub auftraege: Vec<Auftrag>, pub geaendert: i32, pub weg: bool, pub offen: bool }
impl Drucker { /// Ein richtiges Gerät, keine Ausgabe in eine Datei
    pub fn geraet(&self) -> bool { !["cups-pdf:", "file:"].iter().any(|s| self.adresse.starts_with(s)) } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auftrag { pub nr: i32, pub titel: String, pub laeuft: bool }

/// Bekannte Gründe von CUPS, der wichtigste zuerst
pub const GRUENDE: [(&str, &str); 13] = [("connecting-to-device", "Nicht erreichbar"), ("offline", "Nicht erreichbar"), ("timed-out", "Nicht erreichbar"), ("media-jam", "Papierstau"), ("cover-open", "Eine Klappe ist offen"), ("door-open", "Eine Klappe ist offen"), ("media-empty", "Kein Papier"), ("media-needed", "Kein Papier"),
    ("marker-supply-empty", "Tinte oder Toner ist leer"), ("toner-empty", "Tinte oder Toner ist leer"), ("missing-filter", "Der Treiber ist unvollständig"), ("marker-supply-low", "Tinte oder Toner geht zur Neige"), ("toner-low", "Tinte oder Toner geht zur Neige")];
pub fn grund(v: &[String]) -> Option<&'static str> { GRUENDE.iter().find(|(k, _)| v.iter().any(|g| g.contains(k))).map(|x| x.1) }
/// Damit steht ein Auftrag still, bis jemand etwas tut
pub fn haelt_auf(grund: &str) -> bool { ["Nicht erreichbar", "Papierstau", "Eine Klappe ist offen", "Kein Papier", "Tinte oder Toner ist leer", "Der Treiber ist unvollständig"].contains(&grund) }
/// „#00FFFF“; mehrfarbige Patronen nennen mehrere, dann gilt keine
fn farbe(s: &str) -> Option<[u8; 3]> { let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?; let k = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok(); Some([k(0)?, k(2)?, k(4)?]) }
/// Was ein Gerät im Netz meldet, kann beliebig sein: höchstens 16 Farben mit kurzen, lesbaren Namen
pub(crate) fn begrenzt(v: impl Iterator<Item = Tinte>) -> Vec<Tinte> { v.take(16).map(|t| Tinte { name: t.name.chars().filter(|c| !c.is_control()).take(60).collect(), ..t }).collect() }
pub(crate) fn tinte(g: &Gruppe) -> Vec<Tinte> {
    let (n, f, s, a) = (g.texte("marker-names"), g.texte("marker-colors"), g.zahlen("marker-levels"), g.texte("marker-types"));
    // Resttintenbehälter füllen sich, statt leer zu werden
    begrenzt(n.into_iter().enumerate().filter_map(|(i, name)| { let stand = *s.get(i)?; if !(0..=100).contains(&stand) || a.get(i).is_some_and(|a| a.starts_with("waste")) { return None } let art = a.get(i).map_or("", |a| a.as_str()); let stoff = if art.starts_with("toner") { Stoff::Toner } else if art.starts_with("ink") { Stoff::Tinte } else { Stoff::Anderes }; Some(Tinte { name, farbe: f.get(i).and_then(|f| farbe(f)), stand: stand as u8, stoff }) }))
}
/// Von Hand oder von Programmen angelegte Drucker heissen oft wie ihre Kennung: „Brother_MFC_L2960DW“
pub fn anzeigename(info: &str, kennung: &str) -> String { let n = if info.trim().is_empty() { kennung } else { info.trim() }; if n.contains(' ') { n.into() } else { n.replace('_', " ") } }
fn drucker_aus(g: &Gruppe, vorgabe: &str) -> Option<Drucker> {
    let kennung = g.text("printer-name"); if kennung.is_empty() { return None }
    let stand = match g.zahl("printer-state") { Some(5) => Stand::Angehalten, _ if g.ja("printer-is-accepting-jobs") == Some(false) => Stand::Angehalten, Some(4) => Stand::Druckt, _ => Stand::Bereit };
    Some(Drucker { name: anzeigename(&g.text("printer-info"), &kennung), ort: g.text("printer-location"), modell: g.text("printer-make-and-model"), adresse: g.text("device-uri"), standard: kennung == vorgabe, stand, grund: grund(&g.texte("printer-state-reasons")), tinte: tinte(g), auftraege: vec![], geaendert: g.zahl("printer-config-change-time").unwrap_or(0), weg: false, offen: false, kennung })
}
/// Alle eingerichteten Drucker mit den wartenden Aufträgen, der Standarddrucker zuerst. `ohne_titel` heisst ein Auftrag ohne Namen.
pub async fn lesen(ohne_titel: &str) -> Result<Vec<Drucker>, Fehler> {
    const FELDER: [&str; 14] = ["printer-name", "printer-info", "printer-location", "printer-make-and-model", "printer-state", "printer-state-reasons", "printer-is-accepting-jobs", "queued-job-count", "device-uri", "printer-config-change-time", "marker-names", "marker-colors", "marker-levels", "marker-types"];
    let v = ipp::fragen(ipp::DRUCKER, &[], &FELDER, 4).await?; if v.is_empty() { return Ok(vec![]) }
    let vorgabe = ipp::fragen(ipp::VORGABE, &[], &["printer-name"], 4).await.ok().and_then(|v| v.first().map(|g| g.text("printer-name"))).unwrap_or_default();
    let mut aus: Vec<Drucker> = v.iter().filter_map(|g| drucker_aus(g, &vorgabe)).collect(); aus.sort_by_key(|d| (!d.standard, d.name.to_lowercase()));
    // Die Zahl beim Drucker zählt auch, was längst fertig ist oder hängen blieb; die Liste stimmt immer
    if v.iter().any(|g| g.zahl("queued-job-count").unwrap_or(0) > 0) {
        // Den Namen eines Auftrags nennt CUPS nur dem, der ihn aufgegeben hat
        let ich = ["USER", "LOGNAME"].iter().find_map(|k| std::env::var(k).ok().filter(|n| !n.is_empty())); let mut was = vec![(0x45, "printer-uri", "ipp://localhost/")]; if let Some(i) = &ich { was.push((0x42, "requesting-user-name", i.as_str())) } was.push((0x44, "which-jobs", "not-completed"));
        for g in ipp::fragen(ipp::AUFTRAEGE, &was, &["job-id", "job-name", "job-state", "job-printer-uri"], 2).await.unwrap_or_default() {
            let k = g.text("job-printer-uri"); let k = k.rsplit('/').next().unwrap_or(""); let titel = g.text("job-name"); if let (Some(d), Some(nr)) = (aus.iter_mut().find(|d| d.kennung == k), g.zahl("job-id")) { d.auftraege.push(Auftrag { nr, titel: if titel.is_empty() { ohne_titel.into() } else { titel }, laeuft: g.zahl("job-state") == Some(5) }) }
        }
    } Ok(aus)
}
#[cfg(test)]
mod tests {
    use super::*; use ipp::Wert::*;
    fn g(v: &[(&str, Vec<ipp::Wert>)]) -> Gruppe { Gruppe(v.iter().map(|(k, w)| (k.to_string(), w.clone())).collect()) }
    #[test] fn drucker_aus_den_angaben() {
        let t = |s: &str| Text(s.into()); let v = g(&[("printer-name", vec![t("Brother_MFC_L2960DW")]), ("printer-info", vec![t("Brother_MFC_L2960DW")]), ("printer-state", vec![Zahl(3)]), ("printer-state-reasons", vec![t("toner-low-warning"), t("media-empty-error")]), ("marker-names", vec![t("Schwarz"), t("Rest")]), ("marker-colors", vec![t("#000000"), t("none")]), ("marker-levels", vec![Zahl(60), Zahl(20)]), ("marker-types", vec![t("toner"), t("waste-toner")])]);
        let d = drucker_aus(&v, "Brother_MFC_L2960DW").unwrap(); assert_eq!((d.name.as_str(), d.standard, d.stand, d.grund), ("Brother MFC L2960DW", true, Stand::Bereit, Some("Kein Papier"))); assert_eq!(d.tinte, [Tinte { name: "Schwarz".into(), farbe: Some([0, 0, 0]), stand: 60, stoff: Stoff::Toner }]);
        assert!(drucker_aus(&g(&[]), "").is_none()); assert_eq!(drucker_aus(&g(&[("printer-name", vec![t("a")]), ("printer-state", vec![Zahl(5)])]), "").unwrap().stand, Stand::Angehalten);
    }
    #[test] fn farben_beim_namen() {
        let n = |n: &str, stoff| Tinte { name: n.into(), stoff, ..Default::default() }.farbname(); assert_eq!([n("BK", Stoff::Toner), n("Black Toner Cartridge", Stoff::Toner), n("Yellow ink", Stoff::Tinte), n("C", Stoff::Tinte)], [Some("Schwarz"), Some("Schwarz"), Some("Gelb"), Some("Cyan")]);
        assert_eq!([n("Black Cartridge HP CF259A", Stoff::Toner), n("Cyan/Magenta/Yellow", Stoff::Tinte), n("Black Drum", Stoff::Anderes), n("Patrone", Stoff::Tinte)], [None; 4]); assert!(Tinte { stand: 20, ..Default::default() }.wenig() && !Tinte { stand: 21, ..Default::default() }.wenig());
    }
    #[test] fn namen() { assert_eq!([anzeigename("", "HP_Laser"), anzeigename("Büro_1 oben", "x"), anzeigename("Laser_im_Flur", "x")], ["HP Laser", "Büro_1 oben", "Laser im Flur"]); assert!(haelt_auf("Kein Papier") && !haelt_auf("Tinte oder Toner geht zur Neige")); for (_, g) in GRUENDE { let _ = haelt_auf(g); } }
}
