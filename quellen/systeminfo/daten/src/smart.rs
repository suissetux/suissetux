// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Gesundheit der Laufwerke (SMART). Gelesen wird über UDisks2: Der Dienst läuft ohnehin, fragt die Laufwerke selbst alle zehn Minuten ab und weckt dabei keine schlafende Festplatte.
//! Diese App bittet nie um eine neue Messung, ändert nichts und braucht keine Rechte. Seriennummern holt sie gar nicht erst.
//! Beurteilt wird nur, was bei jedem Hersteller dasselbe bedeutet, und zuerst nach den Grenzen, die das Laufwerk selbst nennt.
use crate::{bus::{self, Angaben, Bus}, format, modell::{Fakt, Laufwerk, Waerme, fakt}, texte::{t, tf}};
use std::collections::BTreeMap;
use zbus::zvariant::{OwnedValue, Value};

/// Stand je Laufwerk, Schlüssel ist `Laufwerk::kennung`
pub type Gesundheiten = BTreeMap<String, Zustand>;
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Zustand { /// Das Laufwerk bietet keine Gesundheitswerte an
    #[default] Keine, /// Es könnte, aber die Überwachung ist im Laufwerk ausgeschaltet
    Aus, /// Noch nie gelesen, etwa weil die Festplatte seit dem Start schläft
    Wartet, /// UDisks2 antwortet nicht
    Fehler, Nvme(Box<Nvme>), Ata(Ata) }
/// NVMe-Protokollseite „SMART / Health Information“. Temperaturen in Kelvin; was fehlt, ist `None`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nvme { pub gelesen: u64, pub warnungen: Vec<String>, pub kelvin: Option<u64>, pub stunden: Option<u64>, pub selbsttest: String, pub reserve: Option<u64>, pub reserve_min: Option<u64>, pub verbraucht: Option<u64>, pub geschrieben: Option<u64>, pub geladen: Option<u64>, pub einschaltungen: Option<u64>, pub unsauber: Option<u64>, pub fehler: Option<u64>, pub protokoll: Option<u64>, pub taetig: Option<u64>, pub warn: Option<u64>, pub kritisch: Option<u64>, pub warn_min: Option<u64>, pub kritisch_min: Option<u64>, pub fuehler: Vec<u64> }
/// SATA-SSD oder Festplatte
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ata { pub gelesen: u64, pub modell: String, /// Mit drehenden Scheiben
    pub dreht: bool, pub gross: u64, /// Das Laufwerk sagt selbst, dass es bald ausfällt
    pub faellt: bool, pub kelvin: Option<f64>, pub sekunden: Option<u64>, pub selbsttest: String, pub werte: Vec<Attribut> }
/// Eine Zeile der ATA-Tabelle, wie UDisks2 sie liefert. `punkte`, `tiefster` und `grenze` sind die Noten des Herstellers: höher ist besser
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attribut { pub id: u8, pub name: String, /// Unterschreitet ein solcher Wert die Grenze, droht laut Hersteller ein Ausfall
    pub ausfall: bool, pub punkte: Option<u8>, pub tiefster: Option<u8>, pub grenze: Option<u8>, pub zaehler: i64, pub einheit: i32 }
/// Nummer, Name, Merkmale, Punkte, tiefster Stand, Grenze, Zähler, Einheit
pub type Zeile = (u8, String, u16, i32, i32, i32, i64, i32, Angaben);

// ---- Lesen ----
const UDISKS: &str = "org.freedesktop.UDisks2"; const BLOCK: &str = "org.freedesktop.UDisks2.Block"; const DRIVE: &str = "org.freedesktop.UDisks2.Drive"; const ATA: &str = "org.freedesktop.UDisks2.Drive.Ata"; const NVME: &str = "org.freedesktop.UDisks2.NVMe.Controller";
pub fn lesen(b: Option<&Bus>, v: &[Laufwerk]) -> Gesundheiten {
    // Hängt der Dienst, wird nicht für jedes Laufwerk von neuem gewartet
    let mut stumm = b.is_none(); v.iter().map(|l| { let z = match b { Some(b) if !stumm => eines(b, l).unwrap_or_else(|gibt_es_nicht| if gibt_es_nicht { Zustand::Keine } else { stumm = true; Zustand::Fehler }), _ => Zustand::Fehler }; (l.kennung.clone(), z) }).collect()
}
/// Verweigert ein einzelnes Laufwerk die Auskunft, sind die anderen trotzdem dran. Nur ein stummer Dienst betrifft alle.
fn nur_dieses<T>(r: Result<T, bool>, f: impl FnOnce(T) -> Zustand) -> Result<Zustand, bool> { match r { Ok(w) => Ok(f(w)), Err(true) => Ok(Zustand::Fehler), Err(false) => Err(false) } }
/// `Err(true)`: Das Laufwerk bietet nichts an; `Err(false)`: keine Antwort. Geholt wird nur, was die Seite braucht.
fn eines(b: &Bus, l: &Laufwerk) -> Result<Zustand, bool> {
    if l.kennung.is_empty() || !l.kennung.bytes().all(|b| b.is_ascii_alphanumeric()) { return Err(true) }
    let p = match &*b.eigenschaft(UDISKS, &format!("/org/freedesktop/UDisks2/block_devices/{}", l.kennung), BLOCK, "Drive")? { Value::ObjectPath(p) if p.as_str() != "/" => p.to_string(), _ => return Err(true) };
    let hole = |s: &str, n: &str| b.eigenschaft(UDISKS, &p, s, n);
    match hole(NVME, "SmartUpdated") {
        Ok(g) => { let g = zahl(&g).unwrap_or(0); if g == 0 { return Ok(Zustand::Wartet) } let mut e = Angaben::new(); for n in ["SmartCriticalWarning", "SmartTemperature", "SmartPowerOnHours", "SmartSelftestStatus"] { if let Ok(v) = hole(NVME, n) { e.insert(n.into(), v); } } return nur_dieses(b.smart_nvme(&p), |w| Zustand::Nvme(Nvme::aus(g, &e, &w).into())) }
        Err(false) => return Err(false), Err(true) => {}
    }
    if !ja(&hole(ATA, "SmartSupported")?) { return Err(true) }
    if !ja(&hole(ATA, "SmartEnabled")?) { return Ok(Zustand::Aus) } let g = zahl(&hole(ATA, "SmartUpdated")?).unwrap_or(0); if g == 0 { return Ok(Zustand::Wartet) }
    let mut e = Angaben::new(); for (s, n) in [(DRIVE, "Model"), (DRIVE, "RotationRate"), (ATA, "SmartFailing"), (ATA, "SmartTemperature"), (ATA, "SmartPowerOnSeconds"), (ATA, "SmartSelftestStatus")] { if let Ok(v) = hole(s, n) { e.insert(n.into(), v); } }
    nur_dieses(b.smart_ata(&p), |w| Zustand::Ata(Ata::aus(g, l.gross, &e, w)))
}
fn zahl(v: &OwnedValue) -> Option<u64> { match &**v { Value::U64(z) => Some(*z), Value::U32(z) => Some(*z as u64), _ => None } }
fn ja(v: &OwnedValue) -> bool { matches!(&**v, Value::Bool(true)) }
fn liste<T>(a: &Angaben, k: &str, f: impl Fn(&Value<'_>) -> Option<T>) -> Vec<T> { match a.get(k).map(|v| &**v) { Some(Value::Array(v)) => v.iter().filter_map(f).collect(), _ => vec![] } }
impl Nvme {
    /// `e`: Eigenschaften der Schnittstelle, `a`: Antwort von `SmartGetAttributes`
    pub fn aus(gelesen: u64, e: &Angaben, a: &Angaben) -> Self {
        let z = |k| bus::zahl(a, k); let da = |x: Option<u64>| x.filter(|x| *x > 0);
        Self { gelesen, warnungen: liste(e, "SmartCriticalWarning", |v| if let Value::Str(s) = v { Some(s.to_string()) } else { None }), kelvin: da(bus::zahl(e, "SmartTemperature")), stunden: bus::zahl(e, "SmartPowerOnHours"), selbsttest: bus::text(e, "SmartSelftestStatus").unwrap_or_default(), reserve: z("avail_spare"), reserve_min: da(z("spare_thresh")), verbraucht: z("percent_used"), geschrieben: z("total_data_written"), geladen: z("total_data_read"), einschaltungen: z("power_cycles"), unsauber: z("unsafe_shutdowns"), fehler: z("media_errors"), protokoll: z("num_err_log_entries"), taetig: z("ctrl_busy_time"), warn: da(z("wctemp")), kritisch: da(z("cctemp")), warn_min: z("warning_temp_time"), kritisch_min: z("critical_temp_time"), fuehler: liste(a, "temp_sensors", |v| if let Value::U16(k) = v { Some(*k as u64) } else { None }) }
    }
}
impl Ata {
    pub fn aus(gelesen: u64, gross: u64, e: &Angaben, v: Vec<Zeile>) -> Self {
        let note = |x: i32| u8::try_from(x).ok(); Self { gelesen, gross, modell: bus::text(e, "Model").unwrap_or_default(), dreht: !matches!(e.get("RotationRate").map(|v| &**v), Some(Value::I32(0))), faellt: bus::ja(e, "SmartFailing") == Some(true), kelvin: match e.get("SmartTemperature").map(|v| &**v) { Some(Value::F64(k)) if *k > 0.0 => Some(*k), _ => None }, sekunden: bus::zahl(e, "SmartPowerOnSeconds").filter(|s| *s > 0), selbsttest: bus::text(e, "SmartSelftestStatus").unwrap_or_default(), werte: v.into_iter().map(|(id, name, zeichen, p, s, g, zaehler, einheit, _)| Attribut { id, name, ausfall: zeichen & 1 == 1, punkte: note(p), tiefster: note(s), grenze: note(g).filter(|g| *g > 0), zaehler, einheit }).collect() }
    }
    fn hat(&self, id: u8) -> Option<&Attribut> { self.werte.iter().find(|a| a.id == id) }
    /// Zähler, der bei jeder Marke dasselbe zählt. Nummer UND Name müssen passen: Kennt UDisks2 für dieses Modell eine andere Bedeutung, heisst der Wert nur „attribute-5“.
    fn zaehler(&self, id: u8) -> Option<u64> { let (_, name, max) = *SICHER.iter().find(|s| s.0 == id)?; self.hat(id).filter(|a| a.name == name && a.einheit != 0).and_then(|a| u64::try_from(a.zaehler).ok()).filter(|z| *z <= max) }
    fn marke(&self) -> Option<Marke> { let m = self.modell.as_str(); if self.dreht { None } else if m.starts_with("Samsung SSD") { Some(Marke::Samsung) } else if m.starts_with("CT") && m[2..].starts_with(|c: char| c.is_ascii_digit()) || m.starts_with("Crucial_CT") || m.starts_with("Micron_") { Some(Marke::Crucial) } else if m.starts_with("KINGSTON S") { Some(Marke::Kingston) } else if m.starts_with("INTEL SSD") { Some(Marke::Intel) } else { None } }
    /// Verbrauchte Lebensdauer in Prozent. Jede Marke führt sie an anderer Stelle (Quelle: Laufwerksliste von smartmontools); bei unbekannten Marken steht hier nichts.
    fn verbraucht(&self) -> Option<u64> { let id = match self.marke()? { Marke::Samsung => 177, Marke::Crucial => 202, Marke::Kingston => 231, Marke::Intel if self.hat(202).is_none() => 233, Marke::Intel => return None }; self.hat(id)?.punkte.filter(|p| (1..=100).contains(p)).map(|p| 100 - p as u64) }
    /// Geschriebene Bytes. UDisks2 rechnet Wert 241 immer in Schritten von 32 MiB um; hier wird das zurückgerechnet und mit der Einheit der Marke gezählt.
    fn geschrieben(&self) -> Option<u64> {
        const SCHRITT: u128 = 32 << 20; const MB: i32 = 7; let a = self.hat(241).filter(|a| a.name == "total-lbas-written" && a.einheit == MB && a.zaehler > 0)?; let roh = (a.zaehler as u128 * 1_000_000).div_ceil(SCHRITT);
        let b = match self.marke()? {
            // Sektoren zu 512 Byte. Ab 281 TB läuft die Rechnung in UDisks2 über; darum nur, wenn auch die Löschzyklen klar weniger ergeben.
            Marke::Samsung => { let z = self.hat(177).filter(|a| a.einheit == 1)?.zaehler; if z < 0 || self.gross == 0 || (z as u128 + 1) * self.gross as u128 * 2 > 281_000_000_000_000 { return None } roh * 512 }
            Marke::Kingston => roh << 30, Marke::Intel => roh * SCHRITT, Marke::Crucial => return None,
        }; u64::try_from(b).ok()
    }
}
enum Marke { Samsung, Crucial, Kingston, Intel }
/// Attribute, deren Zähler bei allen Marken dasselbe bedeuten: Nummer, Name bei UDisks2 und die grösste glaubwürdige Zahl.
/// Einzelne Modelle packen mehrere Zahlen in ein Feld (Samsung HD501LJ meldet bei 187 „65536“, Toshiba bei 199 „42899987“): Solche Werte gelten als unbekannt.
const SICHER: [(u8, &str, u64); 9] = [(4, "start-stop-count", 10_000_000), (5, "reallocated-sector-count", u32::MAX as u64), (9, "power-on-hours", u64::MAX), (12, "power-cycle-count", 1_000_000), (187, "reported-uncorrect", 65_535), (193, "load-cycle-count", 100_000_000), (197, "current-pending-sector", u32::MAX as u64), (198, "offline-uncorrectable", 65_535), (199, "udma-crc-error-count", 65_535)];

// ---- Beurteilen ----
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urteil { #[default] Gut, Beobachten, Ersetzen }
impl Urteil { pub fn name(self) -> &'static str { match self { Self::Gut => t("Gut"), Self::Beobachten => t("Beobachten"), Self::Ersetzen => t("Bald ersetzen") } } }
/// Ein wichtiger Wert mit Erklärung. Ohne `urteil` ist er nur eine Auskunft, weder gut noch schlecht
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wert { pub name: &'static str, pub wert: String, pub dazu: String, pub erklaerung: String, pub urteil: Option<Urteil>, /// Für den Balken, 0 bis 1
    pub anteil: Option<f32> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Befund { pub urteil: Urteil, /// Das Schlimmste zuerst, nie leer
    pub gruende: Vec<&'static str>, pub wichtig: Vec<Wert>, pub uebrige: Vec<Fakt>, /// Lesehilfe zu den übrigen Werten
    pub hilfe: &'static str, /// Unix-Zeit der Messung
    pub gelesen: u64 }

/// Verbrauchte Lebensdauer: Bei 100 % ist die Schreibmenge erreicht, für die der Hersteller geradesteht. Ab 80 % bleibt Zeit, in Ruhe Ersatz zu planen.
pub const LEBEN_BEOBACHTEN: u64 = 80; pub const LEBEN_ENDE: u64 = 100;
/// Reserve höchstens so viele Punkte über der Grenze des Herstellers: beobachten
pub const RESERVE_NAHE: u64 = 10;
/// ATA-Laufwerke nennen keine Grenze. Datenblätter: Festplatten bis 60 °C, SSDs bis 70 °C
pub const HEISS_PLATTE: f32 = 60.0; pub const HEISS_SSD: f32 = 70.0;

#[derive(Default)]
struct Sammler { gruende: Vec<(Urteil, &'static str)>, wichtig: Vec<Wert> }
impl Sammler {
    /// Merkt den Grund und gibt das Urteil für das Feld zurück
    fn wenn(&mut self, zu: bool, u: Urteil, grund: &'static str) -> Option<Urteil> { if zu && !self.gruende.iter().any(|g| g.1 == grund) { self.gruende.push((u, grund)) } zu.then_some(u) }
    fn dazu(&mut self, w: Wert) { self.wichtig.push(w) }
    fn fertig(mut self, uebrige: Vec<Fakt>, hilfe: &'static str, gelesen: u64) -> Befund { self.gruende.sort_by_key(|g| std::cmp::Reverse(g.0)); let urteil = self.gruende.first().map_or(Urteil::Gut, |g| g.0); let mut gruende: Vec<_> = self.gruende.into_iter().map(|g| g.1).collect(); if gruende.is_empty() { gruende.push(t("Das Laufwerk meldet keine Auffälligkeiten.")) } Befund { urteil, gruende, wichtig: self.wichtig, uebrige, hilfe, gelesen } }
    /// Felder, in denen 0 stehen sollte
    fn null(&mut self, name: &'static str, n: u64, erklaerung: &'static str, grund: Option<&'static str>) { let u = match grund { Some(g) => Some(self.wenn(n > 0, Urteil::Beobachten, g).unwrap_or(Urteil::Gut)), None => (n == 0).then_some(Urteil::Gut) }; self.dazu(Wert { name, wert: format::anzahl(n), erklaerung: erklaerung.into(), urteil: u, ..Default::default() }) }
    fn leben(&mut self, p: u64) { let u = self.wenn(p >= LEBEN_ENDE, Urteil::Ersetzen, t("Die vorgesehene Lebensdauer ist aufgebraucht. Planen Sie den Ersatz.")).or_else(|| self.wenn(p >= LEBEN_BEOBACHTEN, Urteil::Beobachten, t("Die vorgesehene Lebensdauer ist zum grössten Teil aufgebraucht."))); self.dazu(Wert { name: t("Lebensdauer verbraucht"), wert: format::prozent(p as f32), erklaerung: t("Wie viel der vom Hersteller vorgesehenen Schreibmenge verbraucht ist. Tief ist gut, bei 100 % sollten Sie den Ersatz planen.").into(), urteil: Some(u.unwrap_or(Urteil::Gut)), anteil: Some((p as f32 / 100.0).min(1.0)), ..Default::default() }) }
    fn geschrieben(&mut self, b: u64) { self.dazu(Wert { name: t("Geschriebene Daten"), wert: format::platz(b), erklaerung: t("Alles, was je auf das Laufwerk geschrieben wurde. Mehr heisst mehr Abnutzung, für sich allein ist die Zahl weder gut noch schlecht.").into(), ..Default::default() }) }
    fn stunden(&mut self, h: u64) { self.dazu(Wert { name: t("Betriebsstunden"), wert: tf("{n} Std.", &[("{n}", &format::anzahl(h))]), dazu: alter(h), erklaerung: t("Wie lange das Laufwerk insgesamt eingeschaltet war. Viele Stunden sind kein Fehler, mit dem Alter steigt aber das Risiko.").into(), ..Default::default() }) }
    fn einschaltungen(&mut self, n: u64, dreht: bool) { self.dazu(Wert { name: t("Einschaltungen"), wert: format::anzahl(n), erklaerung: if dreht { t("Wie oft das Laufwerk eingeschaltet wurde. Jeder Start beansprucht eine Festplatte ein wenig.") } else { t("Wie oft das Laufwerk eingeschaltet wurde. Für eine SSD spielt das keine Rolle.") }.into(), ..Default::default() }) }
    fn selbsttest(&mut self, s: &str) { let kaputt = s.starts_with("error") || s.starts_with("fatal") || s.ends_with("_seg_fail"); self.wenn(kaputt, Urteil::Beobachten, t("Der letzte Selbsttest hat einen Fehler gefunden. Sichern Sie Ihre Daten.")); }
}
/// Betriebsstunden in Tagen oder Jahren
fn alter(h: u64) -> String { if h >= 8766 { tf("rund {n} Jahre", &[("{n}", &format::zahl(h as f64 / 8766.0, 1))]) } else if h >= 48 { tf("rund {n} Tage", &[("{n}", &(h / 24).to_string())]) } else { String::new() } }
fn selbsttest(s: &str) -> Option<&'static str> { Some(match s { "" => return None, "success" => t("Ohne Fehler oder nie ausgeführt"), "inprogress" => t("Wird gerade ausgeführt"), s if s.starts_with("error") || s.starts_with("fatal") || s.ends_with("_seg_fail") => t("Fehler gefunden"), _ => t("Abgebrochen") }) }
/// „vor 4 Min. gelesen“
pub fn stand(gelesen: u64, jetzt: u64) -> String { match jetzt.saturating_sub(gelesen) { 0..60 => t("Gerade gelesen").into(), s => tf("Gelesen vor {a}", &[("{a}", &format::dauer(s))]) } }
/// Unix-Zeit
pub fn jetzt() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// Das Laufwerk misst seine Temperatur laufend, UDisks2 fragt nur alle zehn Minuten: Der frische Wert geht vor
fn grad(live: Waerme, smart: Option<f32>) -> Option<f32> { match live { Waerme::Grad(g) => Some(g), Waerme::Ruht => None, Waerme::KeinSensor => smart }.filter(|g| (-40.0..150.0).contains(g)) }

impl Zustand {
    /// Urteil und Werte; `None`, wenn es keine gibt
    pub fn befund(&self, live: Waerme) -> Option<Befund> { match self { Self::Nvme(n) => Some(n.befund(live)), Self::Ata(a) => Some(a.befund(live)), _ => None } }
    /// Temperatur der letzten Messung in °C, falls der Kernel keinen Fühler kennt
    pub fn grad(&self) -> Option<f32> { grad(Waerme::KeinSensor, match self { Self::Nvme(n) => n.kelvin.map(|k| k as f32 - 273.0), Self::Ata(a) => a.kelvin.map(|k| (k - 273.15).round() as f32), _ => None }) }
    pub fn gelesen(&self) -> Option<u64> { match self { Self::Nvme(n) => Some(n.gelesen), Self::Ata(a) => Some(a.gelesen), _ => None } }
    /// Warum es keine Werte gibt
    pub fn fehlt(&self) -> Option<&'static str> { Some(match self { Self::Keine => t("Bietet keine Gesundheitswerte an"), Self::Aus => t("Die Selbstüberwachung ist in diesem Laufwerk ausgeschaltet"), Self::Wartet => t("Noch keine Gesundheitswerte gelesen"), Self::Fehler => t("Gesundheit nicht messbar"), Self::Nvme(_) | Self::Ata(_) => return None }) }
}
impl Nvme {
    fn befund(&self, live: Waerme) -> Befund {
        use Urteil::*; let mut s = Sammler::default(); let c = |k: u64| k as f32 - 273.0; let g = grad(live, self.kelvin.map(c));
        // Was das Laufwerk selbst als kritisch meldet, geht allem vor
        for w in &self.warnungen { let (u, grund) = match w.as_str() { "spare" => (Ersetzen, t("Die Reserve ist aufgebraucht. Sichern Sie Ihre Daten.")), "degraded" => (Ersetzen, t("Das Laufwerk arbeitet nicht mehr zuverlässig. Sichern Sie Ihre Daten.")), "readonly" | "pmr_readonly" => (Ersetzen, t("Das Laufwerk lässt sich nur noch lesen. Sichern Sie Ihre Daten.")), "volatile_mem" => (Ersetzen, t("Der Schutz bei Stromausfall ist defekt. Sichern Sie Ihre Daten.")), "temperature" => continue, _ => (Beobachten, t("Das Laufwerk meldet eine Warnung.")) }; s.wenn(true, u, grund); }
        let heiss = self.warnungen.iter().any(|w| w == "temperature") || g.zip(self.warn.or(self.kritisch)).is_some_and(|(g, w)| g >= c(w)); let u = s.wenn(heiss, Beobachten, t("Das Laufwerk ist zu warm. Sorgen Sie für mehr Kühlung."));
        if g.is_some() || heiss { s.dazu(Wert { name: t("Temperatur"), wert: g.map_or_else(|| t("Nicht messbar").into(), format::grad), dazu: self.warn.map(|w| tf("Warnstufe ab {g}", &[("{g}", &format::grad(c(w)))])).unwrap_or_default(), erklaerung: t("Wie warm das Laufwerk ist. Kühler ist besser; ab der Warnstufe wird es langsamer, um sich zu schützen.").into(), urteil: u.or((g.is_some() && self.warn.is_some()).then_some(Gut)), anteil: g.zip(self.kritisch.or(self.warn)).map(|(g, w)| (g / c(w).max(1.0)).clamp(0.0, 1.0)) }) }
        if let Some(p) = self.verbraucht { s.leben(p) }
        // Ein Laufwerk, das weder Reserve noch Grenze kennt, meldet zweimal 0: Das ist keine Angabe und nicht „aufgebraucht“
        if let Some(r) = self.reserve.filter(|r| *r > 0 || self.reserve_min.is_some() || self.warnungen.iter().any(|w| w == "spare")) {
            let min = self.reserve_min; let u = s.wenn(min.is_some_and(|m| r < m), Ersetzen, t("Die Reserve ist aufgebraucht. Sichern Sie Ihre Daten.")).or_else(|| s.wenn(min.is_some_and(|m| r < 100 && r <= m + RESERVE_NAHE), Beobachten, t("Die Reserve liegt nahe an der Grenze des Herstellers.")));
            s.dazu(Wert { name: t("Reserve"), wert: format::prozent(r as f32), dazu: min.map(|m| tf("Grenze {g}", &[("{g}", &format::prozent(m as f32))])).unwrap_or_default(), erklaerung: t("Ersatzspeicher für abgenutzte Stellen. 100 % ist am besten, unter der Grenze wird es kritisch.").into(), urteil: Some(u.unwrap_or(Gut)), anteil: Some((r as f32 / 100.0).min(1.0)) })
        }
        if let Some(n) = self.fehler { s.null(t("Datenfehler"), n, t("So oft konnte das Laufwerk Daten nicht mehr richtig lesen. Hier sollte 0 stehen."), Some(t("Einzelne Daten liessen sich nicht mehr richtig lesen. Sichern Sie Ihre Daten."))) }
        if let Some(b) = self.geschrieben { s.geschrieben(b) }
        if let Some(h) = self.stunden { s.stunden(h) }
        if let Some(n) = self.einschaltungen { s.einschaltungen(n, false) }
        if let Some(n) = self.unsauber { s.dazu(Wert { name: t("Unsaubere Abschaltungen"), wert: format::anzahl(n), erklaerung: t("So oft fiel der Strom weg, bevor sich das Laufwerk abmelden konnte. Weniger ist besser; manche Laufwerke zählen auch Standby und Neustart mit.").into(), ..Default::default() }) }
        s.selbsttest(&self.selbsttest); let mut v = vec![]; let min = |m: u64| format::dauer(m.saturating_mul(60));
        if let Some(b) = self.geladen { v.push(fakt(t("Gelesene Daten"), format::platz(b))) }
        if let Some(m) = self.taetig { v.push(fakt(t("Zeit mit Lesen und Schreiben"), min(m))) }
        if let Some(k) = self.warn { v.push(fakt(t("Warnstufe der Temperatur"), format::grad(c(k)))) }
        if let Some(k) = self.kritisch { v.push(fakt(t("Kritische Temperatur"), format::grad(c(k)))) }
        if let Some(m) = self.warn_min { v.push(fakt(t("Zeit über der Warnstufe"), min(m))) }
        if let Some(m) = self.kritisch_min { v.push(fakt(t("Zeit über der kritischen Temperatur"), min(m))) } for (i, k) in self.fuehler.iter().enumerate().filter(|f| *f.1 > 0) { v.push(fakt(&tf("Temperatursensor {n}", &[("{n}", &(i + 1).to_string())]), format::grad(c(*k)))) }
        if let Some(n) = self.protokoll { v.push(fakt(t("Einträge im Fehlerprotokoll"), format::anzahl(n))) }
        if let Some(x) = selbsttest(&self.selbsttest) { v.push(fakt(t("Letzter Selbsttest"), x)) }
        s.fertig(v, t("Im Fehlerprotokoll stehen auch harmlose Meldungen, etwa abgelehnte Anfragen. Eine hohe Zahl allein ist kein schlechtes Zeichen."), self.gelesen)
    }
}
impl Ata {
    fn befund(&self, live: Waerme) -> Befund {
        use Urteil::*; let mut s = Sammler::default(); let g = grad(live, self.kelvin.map(|k| (k - 273.15).round() as f32)); let warm = |a: &Attribut| matches!(a.id, 190 | 194);
        s.wenn(self.faellt, Ersetzen, t("Das Laufwerk meldet selbst einen baldigen Ausfall. Sichern Sie Ihre Daten jetzt."));
        // Noten gegen die Grenze des Herstellers. Der Rohwert spielt hier keine Rolle, er ist je Marke anders verpackt.
        let schlecht = |x: Option<u8>, a: &Attribut| x.zip(a.grenze).is_some_and(|(x, g)| x > 0 && x <= g); for a in self.werte.iter().filter(|a| !warm(a)) { let jetzt = schlecht(a.punkte, a); s.wenn(jetzt && a.ausfall, Ersetzen, t("Ein wichtiger Wert hat die Grenze des Herstellers erreicht. Sichern Sie Ihre Daten.")); s.wenn(jetzt && !a.ausfall, Beobachten, t("Ein Alterungswert hat die Grenze des Herstellers erreicht.")); s.wenn(!jetzt && a.ausfall && schlecht(a.tiefster, a), Beobachten, t("Ein wichtiger Wert war früher schon einmal zu schlecht.")); }
        let grenze = if self.dreht { HEISS_PLATTE } else { HEISS_SSD }; let heiss = g.is_some_and(|g| g >= grenze); let u = s.wenn(heiss, Beobachten, t("Das Laufwerk ist zu warm. Sorgen Sie für mehr Kühlung."));
        if g.is_some() || live == Waerme::Ruht { s.dazu(Wert { name: t("Temperatur"), wert: g.map_or_else(|| t("Ruht").into(), format::grad), dazu: tf("Zu warm ab {g}", &[("{g}", &format::grad(grenze))]), erklaerung: t("Wie warm das Laufwerk ist. Dauernde Hitze verkürzt die Lebensdauer.").into(), urteil: u.or(g.map(|_| Gut)), anteil: g.map(|g| (g / grenze).clamp(0.0, 1.0)) }) }
        if let Some(p) = self.verbraucht() { s.leben(p) }
        // Was Daten kostet, steht vor dem, was schon ersetzt ist
        if self.dreht && let Some(n) = self.zaehler(197) { s.null(t("Schwebende Sektoren"), n, t("Stellen, die sich schlecht lesen lassen und noch geprüft werden. Hier sollte 0 stehen."), Some(t("Einige Sektoren lassen sich nicht sicher lesen. Sichern Sie Ihre Daten."))) }
        if let Some(n) = self.zaehler(198) { s.null(t("Unkorrigierbare Sektoren"), n, t("Stellen, deren Daten sich nicht mehr retten liessen. Hier sollte 0 stehen."), Some(t("Einige Daten liessen sich nicht mehr lesen. Sichern Sie Ihre Daten."))) }
        if let Some(n) = self.zaehler(187) { s.null(t("Gemeldete Lesefehler"), n, t("Lesefehler, die das Laufwerk nicht selbst beheben konnte. Hier sollte 0 stehen."), Some(t("Einige Daten liessen sich nicht mehr lesen. Sichern Sie Ihre Daten."))) }
        if self.dreht {
            if let Some(n) = self.zaehler(5) { s.null(t("Ersetzte Sektoren"), n, t("Defekte Stellen, die das Laufwerk durch Reserve ersetzt hat. 0 ist am besten; steigt die Zahl weiter, sollten Sie es ersetzen."), Some(t("Defekte Sektoren wurden ersetzt. Steigt die Zahl weiter, sollten Sie die Festplatte ersetzen."))) }
        } else if let Some(n) = self.zaehler(5) { s.dazu(Wert { name: t("Ersetzte Blöcke"), wert: format::anzahl(n), erklaerung: t("Abgenutzte Stellen, die durch Reserve ersetzt wurden. Bei einer SSD sind einzelne normal.").into(), urteil: (n == 0).then_some(Gut), ..Default::default() }) }
        if let Some(b) = self.geschrieben() { s.geschrieben(b) }
        if let Some(x) = self.sekunden { s.stunden(x / 3600) }
        if let Some(n) = self.zaehler(12) { s.einschaltungen(n, self.dreht) }
        if let Some(n) = self.zaehler(199) { s.null(t("Übertragungsfehler"), n, t("Fehler auf dem Weg zum PC, meist wegen des Kabels. Die Zahl geht nie zurück; schlecht ist nur, wenn sie weiter steigt."), None) }
        s.selbsttest(&self.selbsttest); let mut v: Vec<Fakt> = self.werte.iter().map(|a| fakt(&a.titel(), a.text(self.zaehler(a.id)))).collect(); if let Some(x) = selbsttest(&self.selbsttest) { v.push(fakt(t("Letzter Selbsttest"), x)) }
        s.fertig(v, t("Punkte vergibt das Laufwerk selbst: Mehr ist besser, an der Grenze gilt ein Wert als schlecht. Wie viele üblich sind, ist je nach Hersteller verschieden."), self.gelesen)
    }
}
impl Attribut {
    fn titel(&self) -> String {
        match self.name.as_str() {
            "raw-read-error-rate" => t("Lesefehlerrate"), "throughput-performance" => t("Durchsatz"), "spin-up-time" => t("Anlaufzeit"), "start-stop-count" => t("Starts und Stopps"), "reallocated-sector-count" => t("Ersetzte Sektoren"), "seek-error-rate" => t("Suchfehlerrate"), "power-on-hours" => t("Betriebsstunden"), "spin-retry-count" => t("Wiederholte Anläufe"), "power-cycle-count" => t("Einschaltungen"), "end-to-end-error" => t("Fehler im Datenweg"), "reported-uncorrect" => t("Gemeldete Lesefehler"), "command-timeout" => t("Zeitüberschreitungen"),
            "airflow-temperature-celsius" | "temperature-celsius-2" => t("Temperatur"), "g-sense-error-rate" => t("Erschütterungen"), "load-cycle-count" => t("Köpfe geparkt"), "reallocated-event-count" => t("Ersetzungen"), "current-pending-sector" => t("Schwebende Sektoren"), "offline-uncorrectable" => t("Unkorrigierbare Sektoren"), "udma-crc-error-count" => t("Übertragungsfehler"), "head-flying-hours" => t("Betriebszeit der Köpfe"),
            // Was der Hersteller hier meint, ist nicht sicher bekannt: nur die Nummer
            _ => return tf("Wert {n}", &[("{n}", &self.id.to_string())]),
        }.into()
    }
    /// „0 (100 Punkte, Grenze 36)“; der Zähler steht nur, wo er bei allen Marken dasselbe bedeutet
    fn text(&self, zaehler: Option<u64>) -> String {
        let note = self.punkte.map(|p| match self.grenze { Some(g) => tf("{p} Punkte, Grenze {g}", &[("{p}", &p.to_string()), ("{g}", &g.to_string())]), None => tf("{p} Punkte", &[("{p}", &p.to_string())]) }); let z = zaehler.map(|z| if self.id == 9 { tf("{n} Std.", &[("{n}", &format::anzahl(z / 3_600_000))]) } else { format::anzahl(z) });
        match (z, note) { (Some(z), Some(n)) => format!("{z} ({n})"), (Some(x), None) | (None, Some(x)) => x, (None, None) => t("Nicht messbar").into() }
    }
}
/// Für den Bericht: Urteil, Gründe und die wichtigen Werte in einer Zeile
pub fn zeile(b: &Befund) -> String { std::iter::once(b.urteil.name().to_string()).chain(b.gruende.iter().filter(|_| b.urteil != Urteil::Gut).map(|g| g.trim_end_matches('.').to_string())).chain(b.wichtig.iter().map(|w| format!("{} {}", w.name, w.wert))).collect::<Vec<_>>().join(", ") }

#[cfg(test)]
mod tests {
    //! Nachgestellte Antworten von UDisks2: Den Rohblock von 512 Byte wertet der Dienst selbst aus, hier kommt nur dessen Ergebnis an.
    use super::*; use Urteil::*;
    fn w<'a, T: Into<Value<'a>>>(x: T) -> OwnedValue { OwnedValue::try_from(x.into()).unwrap() }
    fn angaben(v: Vec<(&str, OwnedValue)>) -> Angaben { v.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
    /// (Reserve, Grenze, verbraucht, Datenfehler, Kelvin, Warnungen)
    fn nvme(r: u8, m: u8, p: u8, f: u64, k: u16, warn: &[&str]) -> Zustand {
        let e = angaben(vec![("SmartCriticalWarning", w(warn.iter().map(|s| s.to_string()).collect::<Vec<_>>())), ("SmartTemperature", w(k)), ("SmartPowerOnHours", w(9000u64)), ("SmartSelftestStatus", w("success"))]);
        let a = angaben(vec![("avail_spare", w(r)), ("spare_thresh", w(m)), ("percent_used", w(p)), ("total_data_read", w(80_000_000_000_000u64)), ("total_data_written", w(61_500_000_000_000u64)), ("ctrl_busy_time", w(900u64)), ("power_cycles", w(1200u64)), ("unsafe_shutdowns", w(435u64)), ("media_errors", w(f)), ("num_err_log_entries", w(43_091u64)), ("temp_sensors", w(vec![k, 0u16, k + 9])), ("wctemp", w(360u16)), ("cctemp", w(362u16)), ("warning_temp_time", w(0u32)), ("critical_temp_time", w(0u32))]); Zustand::Nvme(Nvme::aus(1000, &e, &a).into())
    }
    fn z(id: u8, name: &str, ausfall: bool, note: (i32, i32, i32), zaehler: i64, einheit: i32) -> Zeile { (id, name.into(), if ausfall { 0x33 } else { 0x32 }, note.0, note.1, note.2, zaehler, einheit, Angaben::new()) }
    fn ata(modell: &str, umdrehung: i32, faellt: bool, celsius: f64, werte: Vec<Zeile>) -> Zustand { Zustand::Ata(Ata::aus(1000, 1_000_204_886_016, &angaben(vec![("Model", w(modell)), ("RotationRate", w(umdrehung)), ("SmartFailing", w(faellt)), ("SmartTemperature", w(celsius + 273.15)), ("SmartPowerOnSeconds", w(12_345u64 * 3600)), ("SmartSelftestStatus", w("success"))]), werte)) }
    /// Seagate-Festplatte: riesige Rohwerte bei 1 und 7 sind dort normal
    fn platte(ersetzt: i64, schwebend: i64, verloren: i64) -> Zustand { ata("ST8000DM004-2CX188", 5425, false, 34.0, vec![z(1, "raw-read-error-rate", true, (82, 64, 6), 148_231_776, 1), z(5, "reallocated-sector-count", true, (100, 100, 10), ersetzt, 3), z(7, "seek-error-rate", true, (87, 60, 45), 512_884_301, 1), z(12, "power-cycle-count", false, (100, 100, 20), 398, 1), z(188, "command-timeout", false, (100, 96, 0), 47_245_361_163, 1), z(190, "airflow-temperature-celsius", false, (66, 44, 45), 307_150, 4), z(197, "current-pending-sector", false, (100, 100, 0), schwebend, 3), z(198, "offline-uncorrectable", false, (100, 100, 0), verloren, 3), z(199, "udma-crc-error-count", false, (200, 200, 0), 3, 1), z(241, "total-lbas-written", false, (100, 253, 0), 2_000_000_000, 7)]) }
    /// SATA-SSD von Samsung; `leben`: Punkte von Wert 177
    fn ssd(leben: i32, zyklen: i64, ersetzt: i64) -> Zustand { ata("Samsung SSD 870 EVO 1TB", 0, false, 31.0, vec![z(5, "reallocated-sector-count", true, (100, 100, 10), ersetzt, 3), z(12, "power-cycle-count", false, (99, 99, 0), 402, 1), z(177, "wear-leveling-count", true, (leben, leben, 0), zyklen, 1), z(187, "reported-uncorrect", false, (100, 100, 0), 0, 3), z(199, "udma-crc-error-count", false, (100, 100, 0), 0, 1), z(241, "total-lbas-written", false, (99, 99, 0), geschrieben_mb(60_000_000_000), 7)]) }
    /// So rechnet libatasmart die Zahl der Sektoren um
    fn geschrieben_mb(roh: u64) -> i64 { (roh * 65536 * 512 / 1_000_000) as i64 }
    fn u(z: &Zustand) -> Urteil { z.befund(Waerme::KeinSensor).unwrap().urteil }
    fn wert(z: &Zustand, n: &str) -> Option<Wert> { z.befund(Waerme::KeinSensor).unwrap().wichtig.into_iter().find(|w| w.name == n) }
    fn grund(z: &Zustand) -> &'static str { z.befund(Waerme::KeinSensor).unwrap().gruende[0] }

    #[test] fn gesundes_nvme() {
        let x = nvme(100, 10, 18, 0, 312, &[]); let b = x.befund(Waerme::KeinSensor).unwrap(); assert_eq!((b.urteil, b.gruende.as_slice()), (Gut, &["Das Laufwerk meldet keine Auffälligkeiten."][..]));
        // Viele Einträge im Fehlerprotokoll und unsaubere Abschaltungen haben auch gesunde Laufwerke: kein Urteil daraus
        assert_eq!(b.wichtig.iter().map(|w| (w.name, w.wert.as_str(), w.urteil)).collect::<Vec<_>>(), [("Temperatur", "39 °C", Some(Gut)), ("Lebensdauer verbraucht", "18 %", Some(Gut)), ("Reserve", "100 %", Some(Gut)), ("Datenfehler", "0", Some(Gut)), ("Geschriebene Daten", "61,5 TB", None), ("Betriebsstunden", "9000 Std.", None), ("Einschaltungen", "1200", None), ("Unsaubere Abschaltungen", "435", None)]);
        assert_eq!((b.wichtig[0].dazu.as_str(), b.wichtig[2].dazu.as_str(), b.wichtig[5].dazu.as_str()), ("Warnstufe ab 87 °C", "Grenze 10 %", "rund 1,0 Jahre")); assert!(b.wichtig.iter().all(|w| w.erklaerung.len() > 30));
        let f = |n: &str| b.uebrige.iter().find(|f| f.a == n).map(|f| f.b.as_str()); assert_eq!((f("Einträge im Fehlerprotokoll"), f("Temperatursensor 1"), f("Temperatursensor 2"), f("Temperatursensor 3"), f("Zeit mit Lesen und Schreiben"), f("Letzter Selbsttest")), (Some("43’091"), Some("39 °C"), None, Some("48 °C"), Some("15 Std. 0 Min."), Some("Ohne Fehler oder nie ausgeführt")));
    }
    /// Die Grenzen selbst: gerade noch gut, gerade nicht mehr
    #[test] fn grenzen_nvme() {
        assert_eq!([79, 80, 99, 100, 255].map(|p| u(&nvme(100, 10, p, 0, 312, &[]))), [Gut, Beobachten, Beobachten, Ersetzen, Ersetzen]);
        // Laut NVMe-Norm zählt „unter der Grenze“, nicht „an der Grenze“
        assert_eq!([100, 21, 20, 10, 9].map(|r| u(&nvme(r, 10, 5, 0, 312, &[]))), [Gut, Gut, Beobachten, Beobachten, Ersetzen]); assert_eq!((u(&nvme(100, 99, 5, 0, 312, &[])), u(&nvme(0, 0, 5, 0, 312, &[]))), (Gut, Gut));
        assert_eq!([359, 360, 370].map(|k| u(&nvme(100, 10, 5, 0, k, &[]))), [Gut, Beobachten, Beobachten]); assert_eq!((u(&nvme(100, 10, 5, 1, 312, &[])), wert(&nvme(100, 10, 5, 1, 312, &[]), "Datenfehler").unwrap().urteil), (Beobachten, Some(Beobachten)));
    }
    #[test] fn warnungen_nvme() {
        assert!(wert(&nvme(0, 0, 5, 0, 312, &[]), "Reserve").is_none(), "keine Angabe"); assert_eq!((u(&nvme(0, 10, 5, 0, 312, &[])), u(&nvme(0, 0, 5, 0, 312, &["spare"]))), (Ersetzen, Ersetzen));
        for (n, e) in [("spare", Ersetzen), ("degraded", Ersetzen), ("readonly", Ersetzen), ("volatile_mem", Ersetzen), ("temperature", Beobachten), ("etwas-neues", Beobachten)] { assert_eq!(u(&nvme(100, 10, 5, 0, 312, &[n])), e, "{n}") }
        // Das Schlimmste steht zuoberst, nichts doppelt
        let b = nvme(5, 10, 85, 3, 365, &["spare", "temperature"]).befund(Waerme::KeinSensor).unwrap(); assert_eq!((b.urteil, b.gruende.len(), b.gruende[0]), (Ersetzen, 4, "Die Reserve ist aufgebraucht. Sichern Sie Ihre Daten."));
    }
    /// Der Fühler des Kernels ist frischer als die letzte Messung des Dienstes
    #[test] fn frische_temperatur() { let x = nvme(100, 10, 5, 0, 370, &[]); assert_eq!((x.befund(Waerme::Grad(41.0)).unwrap().urteil, x.befund(Waerme::Grad(88.0)).unwrap().urteil, x.grad()), (Gut, Beobachten, Some(97.0))); let r = platte(0, 0, 0).befund(Waerme::Ruht).unwrap(); assert_eq!((r.wichtig[0].wert.as_str(), r.wichtig[0].urteil, r.urteil), ("Ruht", None, Gut)); }
    #[test] fn was_fehlt_bleibt_weg() {
        let b = Nvme::aus(1, &Angaben::new(), &Angaben::new()); let b = Zustand::Nvme(b.into()).befund(Waerme::KeinSensor).unwrap(); assert!(b.urteil == Gut && b.wichtig.is_empty() && b.uebrige.is_empty()); let b = Zustand::Ata(Ata::aus(1, 0, &Angaben::new(), vec![])).befund(Waerme::KeinSensor).unwrap(); assert!(b.wichtig.is_empty() && b.uebrige.is_empty());
        for x in [Zustand::Keine, Zustand::Aus, Zustand::Wartet, Zustand::Fehler] { assert!(x.befund(Waerme::Grad(40.0)).is_none() && x.fehlt().is_some()) } assert!(nvme(100, 10, 5, 0, 312, &[]).fehlt().is_none());
    }
    #[test] fn festplatten() {
        let g = platte(0, 0, 0); assert_eq!((u(&g), wert(&g, "Temperatur").unwrap().wert.as_str(), wert(&g, "Betriebsstunden").unwrap().dazu.as_str()), (Gut, "34 °C", "rund 1,4 Jahre"));
        // Übertragungsfehler deuten auf das Kabel, nicht auf die Festplatte
        assert_eq!(wert(&g, "Übertragungsfehler").map(|w| (w.wert, w.urteil)), Some(("3".into(), None))); assert_eq!((wert(&g, "Geschriebene Daten"), wert(&g, "Lebensdauer verbraucht")), (None, None));
        assert_eq!((u(&platte(0, 8, 0)), grund(&platte(0, 8, 0))), (Beobachten, "Einige Sektoren lassen sich nicht sicher lesen. Sichern Sie Ihre Daten.")); assert_eq!([u(&platte(24, 0, 0)), u(&platte(0, 0, 1))], [Beobachten, Beobachten]);
        // Rohwerte, die je Marke anders verpackt sind, zeigt die Liste gar nicht erst
        let b = g.befund(Waerme::KeinSensor).unwrap(); let f = |n: &str| b.uebrige.iter().find(|f| f.a == n).map(|f| f.b.as_str()); assert_eq!((f("Lesefehlerrate"), f("Suchfehlerrate"), f("Zeitüberschreitungen"), f("Ersetzte Sektoren"), f("Wert 241")), (Some("82 Punkte, Grenze 6"), Some("87 Punkte, Grenze 45"), Some("100 Punkte"), Some("0 (100 Punkte, Grenze 10)"), Some("100 Punkte")));
        // Heiss: Festplatte ab 60 °C, SSD ab 70 °C
        assert_eq!([59.0, 60.0].map(|c| u(&ata("X", 7200, false, c, vec![]))), [Gut, Beobachten]); assert_eq!([69.0, 70.0].map(|c| u(&ata("X", 0, false, c, vec![]))), [Gut, Beobachten]);
    }
    /// Grenzen des Herstellers bei ATA: Nur die Noten zählen, und nur bei Ausfallwerten heisst es „ersetzen“
    #[test] fn grenzen_ata() {
        let a = |ausfall, note| u(&ata("X", 7200, false, 30.0, vec![z(3, "spin-up-time", ausfall, note, 0, 2)])); assert_eq!([a(true, (22, 22, 21)), a(true, (21, 21, 21)), a(false, (21, 21, 21)), a(true, (90, 20, 21)), a(false, (90, 20, 21)), a(true, (1, 1, 0)), a(true, (-1, -1, -1))], [Gut, Ersetzen, Beobachten, Beobachten, Gut, Gut, Gut]);
        assert_eq!((u(&ata("X", 7200, true, 30.0, vec![])), grund(&ata("X", 7200, true, 30.0, vec![]))), (Ersetzen, "Das Laufwerk meldet selbst einen baldigen Ausfall. Sichern Sie Ihre Daten jetzt."));
    }
    #[test] fn ssds() {
        let g = ssd(93, 71, 2); assert_eq!((u(&g), wert(&g, "Lebensdauer verbraucht").unwrap().wert.as_str(), wert(&g, "Geschriebene Daten").unwrap().wert.as_str()), (Gut, "7 %", "30,7 TB"));
        // Einzelne ersetzte Blöcke sind bei einer SSD kein Mangel
        assert_eq!(wert(&g, "Ersetzte Blöcke").map(|w| (w.wert, w.urteil)), Some(("2".into(), None))); assert_eq!([21, 20, 1].map(|p| u(&ssd(p, 71, 0))), [Gut, Beobachten, Beobachten]);
        // Viele Löschzyklen: Die Zahl der Sektoren könnte in UDisks2 übergelaufen sein, also lieber keine
        assert!(wert(&ssd(50, 900, 0), "Geschriebene Daten").is_none());
        // Andere Marken führen dieselben Nummern mit anderem Inhalt
        let x = |m: &str, id, punkte| wert(&ata(m, 0, false, 30.0, vec![z(id, &format!("attribute-{id}"), false, (punkte, punkte, 0), 0, 0)]), "Lebensdauer verbraucht").map(|w| w.wert);
        assert_eq!([x("CT1000MX500SSD1", 202, 88), x("KINGSTON SA400S37480G", 231, 95), x("INTEL SSDSC2KW480H6", 233, 97), x("Samsung SSD 860 EVO", 202, 88), x("Irgendwas", 177, 50), x("CTX", 202, 50), x("CT1000MX500SSD1", 202, 0)], [Some("12 %".into()), Some("5 %".into()), Some("3 %".into()), None, None, None, None]);
        let t = |m: &str, mb| wert(&ata(m, 0, false, 30.0, vec![z(241, "total-lbas-written", false, (100, 100, 0), mb, 7)]), "Geschriebene Daten").map(|w| w.wert); assert_eq!((t("KINGSTON SA400S37480G", geschrieben_mb(9_313)), t("INTEL SSDSC2KW480H6", geschrieben_mb(298_023)), t("CT1000MX500SSD1", 5000), t("Irgendwas", 5000)), (Some("10 TB".into()), Some("10 TB".into()), None, None));
    }
    /// Kennt UDisks2 für ein Modell eine andere Bedeutung, heisst der Wert „attribute-5“: keine Deutung
    #[test] fn fremde_bedeutung() { let x = ata("X", 7200, false, 30.0, vec![z(5, "attribute-5", true, (100, 100, 10), 900, 3), z(197, "current-pending-sector", false, (100, 100, 0), 7, 0)]); assert!(u(&x) == Gut && wert(&x, "Ersetzte Sektoren").is_none() && wert(&x, "Schwebende Sektoren").is_none()); assert_eq!(x.befund(Waerme::KeinSensor).unwrap().uebrige[0], fakt("Wert 5", "100 Punkte, Grenze 10")) }
    /// 18 echte Laufwerke: SMART-Abzüge aus der Quelle von libatasmart 0.19, ausgewertet mit derselben Bibliothek, die UDisks2 benutzt. Ohne Seriennummern.
    #[test] fn echte_proben() {
        let v: serde_json::Value = serde_json::from_str(include_str!("../tests/smart-proben.json")).unwrap(); let mut aus = vec![];
        for x in v.as_array().unwrap() {
            let werte: Vec<Zeile> = x["werte"].as_array().unwrap().iter().map(|a| { let i = |n: usize| a[n].as_i64().unwrap(); (i(0) as u8, a[1].as_str().unwrap().into(), i(2) as u16, i(3) as i32, i(4) as i32, i(5) as i32, i(6), i(7) as i32, Angaben::new()) }).collect(); let m = x["modell"].as_str().unwrap();
            let e = angaben(vec![("Model", w(m)), ("RotationRate", w(if x["dreht"] == true { 7200 } else { 0 })), ("SmartFailing", w(x["gut"] == false)), ("SmartPowerOnSeconds", w(x["stunden"].as_u64().unwrap() * 3600))]); let z = Zustand::Ata(Ata::aus(1, 80_000_000_000, &e, werte)); let b = z.befund(Waerme::KeinSensor).unwrap(); assert!(!b.uebrige.is_empty()); aus.push((m.to_string(), b.urteil, b.gruende[0])); for w in &b.wichtig { assert!(w.wert.chars().count() <= 11, "{m}: {} {}", w.name, w.wert) }
            // Gepackte Rohwerte (65536 bei Samsung, 42899987 bei Toshiba) erscheinen nicht als Zahl von Fehlern
            let hat = |n: &str| b.wichtig.iter().any(|w| w.name == n); if m == "SAMSUNG HD501LJ" { assert!(!hat("Gemeldete Lesefehler") && hat("Schwebende Sektoren")) } else if m == "TOSHIBA MK1651GSY" { assert!(!hat("Übertragungsfehler") && hat("Ersetzte Sektoren")) }
        }
        let u: Vec<_> = aus.iter().map(|a| (a.0.as_str(), a.1)).collect(); assert_eq!(u, [("FUJITSU MHY2120BH", Gut), ("FUJITSU MHY2120BH", Gut), ("FUJITSU MHY2250BH", Gut), ("FUJITSU MHZ2160BH G1", Gut), ("INTEL SSDSA2MH080G1GC", Gut), ("MCCOE64GEMPP", Gut), ("Maxtor 96147H8", Beobachten), ("Maxtor 96147H8", Ersetzen), ("SAMSUNG HD501LJ", Beobachten), ("SAMSUNG MMCQE28G8MUP", Gut), ("SAMSUNG MP0804H", Gut), ("ST320410A", Beobachten), ("ST9100821AS", Beobachten), ("ST9160821AS", Beobachten), ("TOSHIBA MK1651GSY", Beobachten), ("WDC WD2500JB", Beobachten), ("WDC WD2500JS-75NCB3", Gut), ("WDC WD5000AAKS", Beobachten)]);
        assert_eq!((aus[7].2, aus[12].2), ("Das Laufwerk meldet selbst einen baldigen Ausfall. Sichern Sie Ihre Daten jetzt.", "Ein Alterungswert hat die Grenze des Herstellers erreicht."));
    }
    #[test] fn selbsttests() { let x = |s: &str| u(&Zustand::Nvme(Nvme { selbsttest: s.into(), ..Default::default() }.into())); assert_eq!(["", "success", "aborted", "inprogress", "error_read", "fatal", "fatal_error", "known_seg_fail"].map(x), [Gut, Gut, Gut, Gut, Beobachten, Beobachten, Beobachten, Beobachten]) }
    #[test] fn alter_der_messung() { assert_eq!([stand(1000, 1030), stand(1000, 1240), stand(1000, 900)], ["Gerade gelesen", "Gelesen vor 4 Min.", "Gerade gelesen"]); assert_eq!([alter(30), alter(600), alter(17_532)], ["", "rund 25 Tage", "rund 2,0 Jahre"]) }
    #[test] fn bericht_ohne_modell() { let s = zeile(&ssd(93, 71, 0).befund(Waerme::KeinSensor).unwrap()); assert!(s.starts_with("Gut, Temperatur 31 °C") && !s.contains("870"), "{s}"); assert!(zeile(&platte(0, 8, 0).befund(Waerme::KeinSensor).unwrap()).starts_with("Beobachten, Einige Sektoren lassen sich nicht sicher lesen. Sichern Sie Ihre Daten, Temperatur")); }
    #[test] fn ohne_dienst() { let v = [Laufwerk { kennung: "sda".into(), ..Default::default() }]; assert_eq!(lesen(None, &v)["sda"], Zustand::Fehler) }
}
