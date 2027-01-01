// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Arbeitsspeicher: Belegung aus /proc/meminfo, Temperatur und Profile von den Modulen, Bestückung über den Dienst
use crate::{format, hwmon, spd::{self, Profil, Sorte, Spd}, text::{hersteller, marke, sauber}, modell::{Fakt, Kopf, fakt}, texte::{t, tf}, wurzel::Wurzel};
use dienst::Bestueckung;

/// Auslagerung auf Datei, Partition oder komprimiert im Arbeitsspeicher
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auslagerung { pub art: &'static str, pub name: String, pub ort: String, pub gesamt: u64, pub belegt: u64 }
impl Auslagerung { pub fn anteil(&self) -> f32 { if self.gesamt == 0 { 0.0 } else { (self.belegt as f64 / self.gesamt as f64).min(1.0) as f32 } } pub fn text(&self) -> String { format::speicher_von(self.belegt.min(self.gesamt), self.gesamt) } }
/// Aus /proc/swaps; Leerzeichen im Pfad stehen dort als `\040`
pub fn auslagerungen(w: &Wurzel) -> Vec<Auslagerung> {
    w.datei("/proc/swaps").unwrap_or_default().lines().skip(1).filter_map(|z| {
        let f: Vec<&str> = z.split_whitespace().collect(); let k = |i: usize| f.get(i)?.parse::<u64>().ok().map(|k| k.saturating_mul(1024)); let (gesamt, belegt) = (k(2).filter(|g| *g > 0)?, k(3)?);
        let ort = sauber(&f[0].replace("\\040", " "), 80); let (art, name) = if ort.starts_with("/dev/zram") { ("ram", t("Komprimiert im Arbeitsspeicher")) } else if f[1] == "file" { ("ssd", t("Auslagerungsdatei")) } else { ("ssd", t("Auslagerungspartition")) }; Some(Auslagerung { art, name: name.into(), ort, gesamt, belegt })
    }).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Messung { pub gesamt: u64, pub verfuegbar: u64, pub cache: u64, pub ausl_gesamt: u64, pub ausl_frei: u64, pub grad: Option<f32>, /// Gemessene Spannung in Volt; diesen Fühler haben nur wenige Mainboards
    pub volt: Option<f32> }
impl Messung {
    pub fn belegt(&self) -> u64 { self.gesamt.saturating_sub(self.verfuegbar) }
    /// „23,4 von 93,8 GB“; leer, solange nichts gemessen ist
    pub fn menge(&self) -> String { if self.gesamt == 0 { String::new() } else { format::speicher_von(self.belegt(), self.gesamt) } }
    pub fn ausgelagert(&self) -> Option<String> { (self.ausl_gesamt > 0).then(|| format::speicher_von(self.ausl_gesamt - self.ausl_frei.min(self.ausl_gesamt), self.ausl_gesamt)) }
    pub fn anteil(&self) -> Option<f32> { (self.gesamt > 0).then(|| self.belegt() as f32 / self.gesamt as f32 * 100.0) }
}
/// Fühler auf DDR5-Modulen; DDR4 hat sie selten
pub struct Messer { fuehler: Vec<String>, spannung: Option<String> }
/// So heisst der Eingang, wenn ein Mainboard die Spannung der Module wirklich misst
const SPANNUNG: &[&str] = &["DRAM Voltage", "DIMM Voltage", "DRAM", "VDIMM", "VDRAM", "DIMM", "DRAM VDD", "VDIMM AB", "DIMM AB"];
impl Messer {
    pub fn neu(w: &Wurzel) -> Self { let chips = hwmon::chips(w); Self { spannung: chips.iter().find_map(|c| hwmon::mit_namen(w, &c.ort, "in", SPANNUNG)), fuehler: chips.into_iter().filter(|c| c.name == "spd5118" || c.name == "jc42").map(|c| format!("{}/temp1_input", c.ort)).collect() } }
    pub fn messen(&self, w: &Wurzel) -> Messung {
        let t = w.datei("/proc/meminfo").unwrap_or_default(); let z = |k: &str| t.lines().find_map(|z| z.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0).saturating_mul(1024);
        Messung { gesamt: z("MemTotal"), verfuegbar: z("MemAvailable"), cache: z("Cached").saturating_add(z("Buffers")).saturating_add(z("SReclaimable")), ausl_gesamt: z("SwapTotal"), ausl_frei: z("SwapFree"), volt: self.spannung.as_ref().and_then(|d| hwmon::volt(w, d)).filter(|v| (0.9..2.5).contains(v)), grad: self.fuehler.iter().filter_map(|d| hwmon::grad(w, d)).reduce(f32::max) }
    }
    /// Temperatur je Modul, in der Reihenfolge der Steckplätze (nach der Adresse am Bus)
    pub fn je_modul(&self, w: &Wurzel) -> Vec<Option<f32>> { let mut v: Vec<(String, Option<f32>)> = self.fuehler.iter().map(|d| (w.ziel(&format!("{}/device", d.trim_end_matches("/temp1_input"))).unwrap_or_default(), hwmon::grad(w, d))).collect(); v.sort_by(|a, b| a.0.cmp(&b.0)); v.into_iter().map(|x| x.1).collect() }
}
fn voll(b: &Bestueckung) -> impl Iterator<Item = &dienst::Modul> { b.module.iter().filter(|m| m.mb > 0) }
/// Verschiedene Werte, vom kleinsten zum grössten
fn verschieden<T: Ord>(v: impl Iterator<Item = T>) -> Vec<T> { let mut v: Vec<T> = v.collect(); v.sort(); v.dedup(); v }
/// Eingestelltes Tempo; sind Module verschieden schnell eingestellt, das kleinste und das grösste
fn tempo(b: &Bestueckung) -> Option<(u32, u32)> { let v = verschieden(voll(b).map(|m| m.mts).filter(|m| *m > 0)); Some((*v.first()?, *v.last()?)) }
fn tempotext((a, b): (u32, u32)) -> String { if a == b { format!("{a} MT/s") } else { tf("{a} bis {b}", &[("{a}", &a.to_string()), ("{b}", &format!("{b} MT/s"))]) } }
/// Bauart, wenn alle Module dieselbe haben
fn art(b: &Bestueckung) -> &str { let v = verschieden(voll(b).map(|m| m.art.as_str())); if v.len() == 1 { v[0] } else { "" } }
/// Fest aufgelötet: dann gibt es keine Steckplätze, auch wenn die Firmware welche aufzählt
pub fn verloetet(b: &Bestueckung) -> bool { voll(b).next().is_some() && voll(b).all(|m| m.form == "fest" || m.art.starts_with("LPDDR") && m.form != "CAMM2") }
/// „96 GB DDR5, 6000 MT/s“; ohne Dienst nur, was der Kernel weiss
pub fn modell(m: &Messung, b: Option<&Bestueckung>) -> String {
    let Some(b) = b.filter(|b| voll(b).next().is_some()) else { return if m.gesamt > 0 { format::speicher(m.gesamt) } else { String::new() } }; let mut s = format::speicher(voll(b).map(|m| m.mb).sum::<u64>() << 20);
    if !art(b).is_empty() { s += &format!(" {}", art(b)) }
    if let Some(x) = tempo(b) { s += &format!(", {}", tempotext(x)) } s
}
pub fn kopf(m: &Messung, b: Option<&Bestueckung>) -> Kopf {
    let unter = b.filter(|b| !b.module.is_empty()).map(|b| if verloetet(b) { t("Fest verlötet").into() } else { tf("{a} von {b} Steckplätzen belegt", &[("{a}", &voll(b).count().to_string()), ("{b}", &b.module.len().to_string())]) }).unwrap_or_default(); let s = modell(m, b);
    Kopf { art: "ram", titel: if s.is_empty() { t("Arbeitsspeicher").into() } else { s }, unter, marke: None }
}

// ---- Spannung ----
/// Woher die Spannung stammt. Kein Betriebssystem kann sie bei jedem Computer messen; darum steht immer dabei, wer sie nennt.
#[derive(Clone, Debug, PartialEq)]
pub enum Quelle { Gemessen, Bios, /// Ein einziges Profil passt, oder mehrere mit derselben Spannung (dann ohne Nummer)
    Profil(Sorte, Option<u8>), /// Mehrere Möglichkeiten, die sich nicht unterscheiden lassen
    Modul }
#[derive(Clone, Debug, PartialEq)]
pub struct Spannung { /// Kleinster und grösster möglicher Wert in Millivolt, meist gleich
    pub von: u32, pub bis: u32, /// Zwischen den beiden liegen weitere
    pub mehr: bool, pub quelle: Quelle }
impl Spannung {
    fn neu(v: &[u32], quelle: Quelle) -> Option<Self> { Some(Self { von: *v.first()?, bis: *v.last()?, mehr: v.len() > 2, quelle }) }
    pub fn mitte(&self) -> u32 { (self.von + self.bis) / 2 }
    fn wert(&self) -> String { let z = |x: u32| format::zahl(x as f64 / 1000.0, 2); let hoch = format!("{} V", z(self.bis)); if self.von == self.bis { hoch } else { tf(if self.mehr { "{a} bis {b}" } else { "{a} oder {b}" }, &[("{a}", &z(self.von)), ("{b}", &hoch)]) } }
    /// Für die Übersicht: „1,35 V (XMP)“
    pub fn kurz(&self) -> String { match &self.quelle { Quelle::Bios => format!("{} (BIOS)", self.wert()), Quelle::Profil(s, _) => format!("{} ({})", self.wert(), s.name()), Quelle::Gemessen | Quelle::Modul => self.wert() } }
    pub fn text(&self) -> String {
        let u = self.wert(); let u = u.as_str();
        match &self.quelle { Quelle::Gemessen => tf("{u}, gemessen", &[("{u}", u)]), Quelle::Bios => tf("{u} laut BIOS", &[("{u}", u)]), Quelle::Profil(s, Some(n)) => tf("{u} laut {p}-Profil {n}", &[("{u}", u), ("{p}", s.name()), ("{n}", &n.to_string())]), Quelle::Profil(s, None) => tf("{u} laut {p}-Profil", &[("{u}", u), ("{p}", s.name())]), Quelle::Modul => tf("{u} laut Modul", &[("{u}", u)]) }
    }
}
/// Je Bauart: Spannung nach JEDEC, höchstes Tempo damit, glaubwürdiger Bereich. LPDDR lässt sich nicht übertakten.
fn norm(art: &str) -> Option<(&'static [u32], u32, std::ops::RangeInclusive<u32>)> {
    Some(match art.trim_end_matches('X') { "DDR5" => (&[1100], 5600, 1000..=1800), "DDR4" => (&[1200], 3200, 1100..=1800), "DDR3" => (&[1500, 1350], 2133, 1200..=2100), "DDR2" => (&[1800], 1066, 1700..=2500), "LPDDR3" => (&[1200], u32::MAX, 1100..=1300), "LPDDR4" => (&[1100], u32::MAX, 500..=1200), "LPDDR5" => (&[1050], u32::MAX, 300..=1200), _ => return None })
}
/// Profile aller Module, die zum eingestellten Tempo passen
fn passend(spd: &[Spd], art: &str, mts: u32) -> Vec<Profil> { spd.iter().filter(|s| s.art == art).flat_map(|s| &s.profile).filter(|p| spd::gleich(p.mts, mts)).copied().collect() }
/// Zuerst zählt, was gemessen ist, dann eine Angabe des BIOS, die vom Grundwert abweicht. Den Grundwert schreiben viele Mainboards immer hin, auch bei übertaktetem Speicher:
/// Er gilt nur, wenn das Tempo ohne Übertaktung möglich ist. Sonst nennt das passende XMP- oder EXPO-Profil die Spannung. Passt keines (von Hand eingestellt), bleibt sie offen.
pub fn spannung(m: &Messung, b: &Bestueckung, spd: &[Spd]) -> Option<Spannung> {
    let a = art(b); let n = norm(a); if let Some(v) = m.volt.map(|v| (v * 1000.0).round() as u32).filter(|v| n.as_ref().is_none_or(|n| n.2.contains(v))) { return Spannung::neu(&[v], Quelle::Gemessen) }
    let (grund, grenze, bereich) = n?; let bios = verschieden(voll(b).map(|m| m.millivolt).filter(|v| bereich.contains(v))); if bios.iter().any(|v| !grund.contains(v)) { return Spannung::neu(&bios, Quelle::Bios) }
    let mts = tempo(b)?.1; let p = passend(spd, a, mts); let hier: Vec<u32> = spd.iter().filter(|s| s.art == a && s.jedec > 0).map(|s| s.jedec).collect(); let jedec = hier.iter().copied().min().unwrap_or(grenze); let ohne = mts <= jedec || spd::gleich(mts, jedec); let aus_profil = verschieden(p.iter().map(|p| p.millivolt));
    if ohne && !bios.is_empty() { let alle = verschieden(bios.iter().chain(&aus_profil).copied()); return if alle == bios { Spannung::neu(&bios, Quelle::Bios) } else { Spannung::neu(&alle, Quelle::Modul) } }
    // Ohne Angabe des BIOS bliebe bei einem Tempo nach JEDEC offen, ob das Profil überhaupt eingeschaltet ist
    if ohne { return None } let sorten = verschieden(p.iter().map(|p| p.sorte as u8)); let e = p.first()?; let nummern = verschieden(p.iter().map(|p| p.nr)); Spannung::neu(&aus_profil, if sorten.len() > 1 { Quelle::Modul } else { Quelle::Profil(e.sorte, (nummern.len() == 1).then_some(e.nr)) })
}
/// „32-38-38-80 laut XMP-Profil 2“: nur, wenn das Tempo sicher aus genau diesem Profil kommt
fn timings(b: &Bestueckung, spd: &[Spd], u: Option<&Spannung>) -> Option<String> {
    let Some(Quelle::Profil(s, Some(n))) = u.map(|u| &u.quelle) else { return None }; let v = verschieden(passend(spd, art(b), tempo(b)?.1).iter().map(|p| p.takte)); let [Some(z)] = v.as_slice() else { return None };
    Some(tf("{u} laut {p}-Profil {n}", &[("{u}", &z.map(|x| x.to_string()).join("-")), ("{p}", s.name()), ("{n}", &n.to_string())]))
}
/// Was die Module höchstens können, wenn sie gerade langsamer laufen: „6000 MT/s mit XMP-Profil 1“. Zählt das langsamste Modul.
fn moeglich(b: &Bestueckung, spd: &[Spd]) -> Option<String> {
    let jetzt = tempo(b)?.1; let schneller = |m: u32| m > jetzt && !spd::gleich(m, jetzt); let v: Vec<&Spd> = spd.iter().filter(|s| s.art == art(b)).collect();
    if v.is_empty() { return voll(b).map(|m| m.mts_max).min().filter(|m| schneller(*m)).map(|m| format!("{m} MT/s")) }
    let (m, p) = v.iter().map(|s| s.hoechst()).min_by_key(|h| h.0)?; schneller(m).then(|| match p { Some(p) => tf("{t} mit {p}-Profil {n}", &[("{t}", &format!("{m} MT/s")), ("{p}", p.sorte.name()), ("{n}", &p.nr.to_string())]), None => format!("{m} MT/s") })
}

// ---- Aufbau ----
/// Kanal eines Steckplatzes aus den Namen der Firmware: „P0 CHANNEL A“, „ChannelA-DIMM1“, „Controller1-ChannelA“, „DIMM_B2“, „CPU1_DIMM_C1“ oder „A2“
fn kanal(m: &dienst::Modul) -> Option<String> {
    let nach = |s: &str, wort: &str| -> Option<String> { let g = s.to_ascii_uppercase(); let i = g.find(wort)?; let r = g[i + wort.len()..].trim_start_matches([' ', '_', '-', '#']); let k: String = r.chars().take_while(char::is_ascii_alphanumeric).collect(); let e = k.chars().next()?; let gut = if wort == "DIMM" { ('A'..='L').contains(&e) && k.len() <= 2 && k[1..].bytes().all(|b| b.is_ascii_digit()) } else { k.len() <= 2 }; gut.then(|| format!("{}{e}", &g[..i])) };
    nach(&m.bank, "CHANNEL").or_else(|| nach(&m.platz, "CHANNEL")).or_else(|| nach(&m.platz, "DIMM")).or_else(|| { let p = m.platz.trim().to_ascii_uppercase(); let b = p.as_bytes(); (b.len() == 2 && (b'A'..=b'L').contains(&b[0]) && b[1].is_ascii_digit()).then(|| p[..1].to_string()) })
}
/// Wie viele Kanäle mit 64 Bit benutzt werden; nur, wenn die Firmware es eindeutig sagt
fn kanaele(b: &Bestueckung) -> Option<u32> {
    let v: Vec<(String, u32)> = voll(b).map(|m| Some((kanal(m)?, m.breite))).collect::<Option<_>>()?; let namen = verschieden(v.iter().map(|k| k.0.clone())).len() as u32;
    // Aufgelöteter Speicher hat viele schmale Kanäle; vergleichbar wird er über die Zahl der Leitungen
    let n = if verloetet(b) { if v.iter().any(|k| k.1 == 0 || k.1 > 64) || namen as usize != v.len() { return None } v.iter().map(|k| k.1).sum::<u32>() / 64 } else { namen }; (1..=24).contains(&n).then_some(n)
}
/// Kein PC misst den Verbrauch der Module (nur manche Server). Geschätzt aus Zahl, Art, Grösse, Spannung und Tempo der Module und der Auslastung des Prozessors, die für die Zugriffe steht.
/// Richtwerte je Modul mit 8 bis 16 GB: Ruhe gut 1 Watt, volle Last rund 3 Watt mehr. In der App steht darum immer „geschätzt“.
/// `mv`: Spannung, falls sie genauer bekannt ist als im BIOS
pub fn schaetzung(b: &Bestueckung, last: f32, mv: Option<u32>) -> Option<f32> {
    let mut summe = 0.0; for m in voll(b) { let (ruhe, zugriff, volt, mts) = match m.art.as_str() { "DDR5" => (1.3, 3.0, 1100.0, 4800.0), "DDR4" => (1.0, 3.0, 1200.0, 2666.0), "DDR3" => (1.2, 3.0, 1500.0, 1600.0), _ => return None };
        let mv = mv.unwrap_or(m.millivolt); let u = if mv > 0 { (mv as f32 / volt).clamp(0.8, 1.5) } else { 1.0 }; let tempo = if m.mts > 0 { (m.mts as f32 / mts).clamp(0.5, 2.0) } else { 1.0 }; let gross = if m.mb >= 32 << 10 { 1.5 } else { 1.0 }; summe += u * u * (ruhe * gross + zugriff * tempo * (last / 100.0).clamp(0.0, 1.0)) }
    (summe > 0.0).then_some(summe)
}
/// Laufende Werte
pub fn jetzt(m: &Messung) -> Vec<Fakt> {
    let mut v = vec![fakt(t("Belegt"), m.menge()), fakt(t("Frei"), format::speicher(m.verfuegbar)), fakt(t("Zwischenspeicher"), format::speicher(m.cache))];
    v.push(fakt(t("Auslagerung"), m.ausgelagert().unwrap_or_else(|| t("Keine").into()))); v
}
pub fn fakten(m: &Messung, b: Option<&Bestueckung>, spd: &[Spd]) -> Vec<Fakt> {
    let mut v = vec![]; let b = b.filter(|b| voll(b).next().is_some()); let gesamt = b.map(|b| voll(b).map(|m| m.mb).sum::<u64>() << 20);
    // Einen kleinen Teil behalten Firmware, Kernel und eingebaute Grafik für sich; darum ist das Total kleiner als die Module
    if let Some(e) = gesamt.filter(|e| *e > m.gesamt && m.gesamt > 0) { v.push(fakt(t("Davon nutzbar"), format::speicher_von(m.gesamt, e))) }
    let fehlt = || t("Nicht verfügbar").to_string(); let x = b.and_then(tempo); v.push(fakt(t("Geschwindigkeit"), x.map_or_else(fehlt, tempotext))); if let Some(s) = b.and_then(|b| moeglich(b, spd)) { v.push(fakt(t("Laut Modul möglich"), s)) }
    // DDR überträgt zweimal je Takt
    v.push(fakt(t("Takt"), x.map_or_else(fehlt, |(a, b)| if a == b { format!("{} MHz", a / 2) } else { tf("{a} bis {b}", &[("{a}", &(a / 2).to_string()), ("{b}", &format!("{} MHz", b / 2))]) })));
    let u = b.and_then(|b| spannung(m, b, spd)); v.push(fakt(t("Spannung"), u.as_ref().map_or_else(|| if b.is_some() { t("Nicht messbar").into() } else { fehlt() }, Spannung::text))); if let Some(s) = b.and_then(|b| timings(b, spd, u.as_ref())) { v.push(fakt(t("Timings"), s)) }
    v.push(fakt(t("Fehlerkorrektur"), match b { Some(b) if b.ecc == "ecc" => "ECC".into(), /* DDR5 korrigiert laut Norm immer im Baustein selbst */ Some(b) if art(b) == "DDR5" => "On-Die ECC".into(), Some(b) if b.ecc == "keine" => t("Keine").into(), _ => fehlt() })); let Some(b) = b else { return v };
    if let Some(n) = kanaele(b) { v.push(fakt(t("Kanäle"), match n { 1 => "Single Channel".into(), 2 => "Dual Channel".into(), 4 => "Quad Channel".into(), n => tf("{n} Kanäle", &[("{n}", &n.to_string())]) })) }
    // Bauform und Ränge weiss das Modul selbst am besten: Das BIOS unterscheidet etwa CUDIMM nicht von DIMM
    let von_modul = spd.len() == voll(b).count(); let form = verschieden(if von_modul && spd.iter().all(|s| !s.form.is_empty()) { spd.iter().map(|s| s.form).collect::<Vec<_>>() } else { voll(b).map(|m| m.form.as_str()).collect() }.into_iter()); if let [f] = form.as_slice() && !f.is_empty() { v.push(fakt(t("Bauform"), if *f == "fest" { t("Fest verlötet") } else { f })) }
    let rang = verschieden(if von_modul { spd.iter().map(|s| s.rang).collect::<Vec<_>>() } else { voll(b).map(|m| m.rang).collect() }.into_iter()); if !verloetet(b) && rang.iter().all(|r| (1..=8).contains(r)) { v.push(fakt(t("Ränge je Modul"), if let [r] = rang.as_slice() { r.to_string() } else { tf("{a} bis {b}", &[("{a}", &rang[0].to_string()), ("{b}", &rang[rang.len() - 1].to_string())]) })) }
    // Manches BIOS nennt weniger, als schon eingebaut ist
    if b.max_mb << 20 >= gesamt.unwrap_or(0) && b.max_mb > 0 { v.push(fakt(t("Höchstens möglich"), format::speicher(b.max_mb << 20))) }
    let mut namen = verschieden(voll(b).map(name).filter(|n| !n.is_empty())); if namen.is_empty() { namen = verschieden(spd.iter().map(|s| zusammen(&s.hersteller, &s.modell)).filter(|n| !n.is_empty())) }
    if !namen.is_empty() { v.push(fakt(t("Modell"), namen.join(", "))) } v
}
/// Hersteller und Modell ohne Doppelung
fn zusammen(h: &str, m: &str) -> String { let h = hersteller(h); if m.is_empty() { h } else if h.is_empty() || marke(m).is_some_and(|x| x == h) || m.to_lowercase().starts_with(&h.to_lowercase()) { m.into() } else { format!("{h} {m}") } }
fn name(m: &dienst::Modul) -> String { zusammen(&m.hersteller, &m.modell) }
/// Steckplatz: (Name, Grösse und Art, Tempo und Temperatur, belegt)
pub fn plaetze(b: &Bestueckung, grad: &[Option<f32>]) -> Vec<(String, String, String, bool)> {
    if verloetet(b) { return vec![] }
    // Zuordnen lässt sich eine Temperatur nur, wenn jedes Modul seinen Fühler hat
    let passt = voll(b).count() == grad.len(); let mut i = 0; let kurz = |m: &dienst::Modul| if m.platz.is_empty() { m.bank.clone() } else { m.platz.trim_start_matches("DIMM_").trim_start_matches("DIMM ").to_string() }; let doppelt = verschieden(b.module.iter().map(kurz)).len() < b.module.len();
    b.module.iter().map(|m| {
        // Viele Mainboards nennen zwei Plätze „DIMM 0“; erst mit dem Kanal ist klar, welcher gemeint ist
        let n = match kanal(m).and_then(|k| k.chars().last()).filter(|_| doppelt) { Some(k) => format!("{k}, {}", m.platz), None => kurz(m) }; let a = tf("Steckplatz {n}", &[("{n}", &n)]); if m.mb == 0 { return (a, t("Leer").to_string(), String::new(), false) }
        let g = if passt { grad[i] } else { None }; i += 1; let c: Vec<String> = [(m.mts > 0).then(|| format!("{} MT/s", m.mts)), g.map(format::grad)].into_iter().flatten().collect(); (a, format!("{} {}", format::speicher(m.mb << 20), m.art).trim_end().to_string(), c.join(", "), true)
    }).collect()
}
#[cfg(test)]
mod tests { use super::*; use crate::spd::beispiel; use dienst::Modul;
    fn m(art: &str, mb: u64, mts: u32, millivolt: u32) -> Modul { Modul { art: art.into(), mb, mts, mts_max: mts, millivolt, form: "DIMM".into(), breite: 64, rang: 1, ..Default::default() } }
    fn an(platz: &str, bank: &str, x: Modul) -> Modul { Modul { platz: platz.into(), bank: bank.into(), ..x } }
    fn b(module: Vec<Modul>) -> Bestueckung { Bestueckung { module, ..Default::default() } }
    fn spd(v: &[Vec<u8>]) -> Vec<Spd> { v.iter().map(|b| beispiel::von(b).expect("Beispiel ist gültig")).collect() }
    /// Spannung, wie sie in der App steht
    fn u(art: &str, mts: u32, millivolt: u32, v: &[Vec<u8>]) -> String { spannung(&Messung::default(), &b(vec![m(art, 16 << 10, mts, millivolt); v.len().max(1)]), &spd(v)).map_or("Nicht messbar".into(), |u| u.text()) }
    fn wert(v: &[Fakt], a: &str) -> String { v.iter().find(|f| f.a == a).map(|f| f.b.clone()).unwrap_or_default() }

    #[test] fn schaetzen() {
        let zwei = b(vec![m("DDR5", 48 << 10, 6000, 1400), m("DDR5", 0, 0, 0), m("DDR5", 48 << 10, 6000, 1400)]); let (ruhe, voll) = (schaetzung(&zwei, 0.0, None).unwrap(), schaetzung(&zwei, 100.0, None).unwrap()); assert!((5.0..8.0).contains(&ruhe) && (15.0..22.0).contains(&voll), "{ruhe} {voll}"); assert!(schaetzung(&zwei, 0.0, Some(1100)).unwrap() < ruhe);
        assert!(schaetzung(&b(vec![m("RAM", 8192, 0, 0)]), 10.0, None).is_none() && schaetzung(&b(vec![]), 10.0, None).is_none());
    }
    /// DDR5: Das BIOS schreibt fast immer 1,10 Volt hin, auch wenn ein Profil läuft
    #[test] fn spannung_ddr5() {
        let xmp = beispiel::ddr5(2, 416, &[(1, 312, 1400, 32), (2, 333, 1350, 30)], &[]); let expo = beispiel::ddr5(2, 416, &[], &[(1, 333, 1400, 30), (2, 357, 1250, 36)]);
        for (mts, bios, v, soll) in [
            (6000, 1100, vec![xmp.clone(), xmp.clone()], "1,35 V laut XMP-Profil 2"), (6400, 1100, vec![xmp.clone()], "1,40 V laut XMP-Profil 1"), (6000, 1100, vec![expo.clone(), expo.clone()], "1,40 V laut EXPO-Profil 1"), (5600, 1100, vec![expo.clone()], "1,25 V laut EXPO-Profil 2"), (6000, 0, vec![xmp.clone()], "1,35 V laut XMP-Profil 2"),
            (7200, 1100, vec![beispiel::ddr5(2, 357, &[(1, 277, 1400, 34)], &[])], "1,40 V laut XMP-Profil 1"), (8000, 1100, vec![beispiel::ddr5(2, 357, &[(1, 250, 1450, 38)], &[])], "1,45 V laut XMP-Profil 1"), (8400, 1100, vec![beispiel::ddr5(5, 312, &[(1, 238, 1400, 40)], &[])], "1,40 V laut XMP-Profil 1"),
            // Ohne Profil im Takt nach JEDEC: 4800 vom Profil-Speicher, 5600 vom einfachen Modul, 6400 vom CUDIMM
            (4800, 1100, vec![xmp.clone()], "1,10 V laut BIOS"), (5600, 1100, vec![beispiel::ddr5(3, 357, &[], &[])], "1,10 V laut BIOS"), (6400, 1100, vec![beispiel::ddr5(5, 312, &[], &[])], "1,10 V laut BIOS"), (5600, 1100, vec![], "1,10 V laut BIOS"),
            // Von Hand übertaktet, oder kein Zugriff auf die Module: ehrlich offen
            (6200, 1100, vec![xmp.clone(), xmp.clone()], "Nicht messbar"), (5200, 1100, vec![xmp.clone()], "Nicht messbar"), (6000, 1100, vec![], "Nicht messbar"), (6400, 0, vec![], "Nicht messbar"),
            // Ein BIOS, das die echte Einstellung kennt, hat recht; Unsinn zählt nicht
            (6000, 1380, vec![xmp.clone()], "1,38 V laut BIOS"), (6200, 1420, vec![], "1,42 V laut BIOS"), (6000, 5000, vec![xmp.clone()], "1,35 V laut XMP-Profil 2"), (6000, 1, vec![], "Nicht messbar"),
        ] { assert_eq!(u("DDR5", mts, bios, &v), soll, "{mts} MT/s, BIOS {bios} mV") }
        // Zwei Profile mit gleichem Tempo, verschiedene Module, XMP und EXPO nebeneinander
        let zwei = beispiel::ddr5(2, 416, &[(1, 333, 1350, 30), (2, 333, 1400, 28)], &[]); assert_eq!(u("DDR5", 6000, 1100, &[zwei]), "1,35 oder 1,40 V laut XMP-Profil"); assert_eq!(u("DDR5", 6000, 1100, &[xmp.clone(), expo.clone()]), "1,35 oder 1,40 V laut Modul");
        let anders = beispiel::ddr5(2, 416, &[(1, 333, 1250, 36)], &[]); assert_eq!(u("DDR5", 6000, 1100, &[xmp.clone(), anders, beispiel::ddr5(2, 416, &[(1, 333, 1450, 28)], &[])]), "1,25 bis 1,45 V laut XMP-Profil"); let gleich = beispiel::ddr5(2, 416, &[(1, 333, 1350, 36)], &[]); assert_eq!(u("DDR5", 6000, 1100, &[xmp.clone(), gleich]), "1,35 V laut XMP-Profil");
        // Prüfsumme des Profils falsch: Es zählt nicht
        let mut k = xmp; k[640 + 128 + 1] ^= 2; assert_eq!(u("DDR5", 6000, 1100, &[k]), "Nicht messbar");
    }
    #[test] fn spannung_ddr4_und_aelter() {
        let d = beispiel::ddr4(2, 750, &[(1, 555, 1350, 18), (2, 625, 1350, 16)]); let schnell = beispiel::ddr4(2, 625, &[(1, 625, 1350, 16)]);
        for (art, mts, bios, v, soll) in [
            ("DDR4", 3600, 1200, vec![d.clone(), d.clone()], "1,35 V laut XMP-Profil 1"), ("DDR4", 3200, 1200, vec![d.clone()], "1,35 V laut XMP-Profil 2"), ("DDR4", 2666, 1200, vec![d.clone()], "1,20 V laut BIOS"), ("DDR4", 3200, 1350, vec![d.clone()], "1,35 V laut BIOS"), ("DDR4", 3800, 1200, vec![d.clone()], "Nicht messbar"),
            // Das Modul kann 3200 mit und ohne XMP: Beides ist möglich
            ("DDR4", 3200, 1200, vec![schnell], "1,20 oder 1,35 V laut Modul"), ("DDR4", 3200, 1200, vec![], "1,20 V laut BIOS"), ("DDR4", 3600, 1200, vec![], "Nicht messbar"),
            ("DDR3", 2133, 1500, vec![beispiel::ddr3(8, 1650)], "1,65 V laut XMP-Profil 1"), ("DDR3", 1600, 1350, vec![], "1,35 V laut BIOS"), ("DDR3", 2400, 1500, vec![], "Nicht messbar"), ("DDR2", 800, 1800, vec![], "1,80 V laut BIOS"),
            ("LPDDR5X", 7500, 500, vec![], "0,50 V laut BIOS"), ("LPDDR5", 6400, 1050, vec![], "1,05 V laut BIOS"), ("LPDDR5X", 8533, 0, vec![], "Nicht messbar"), ("LPDDR4X", 4267, 1100, vec![], "1,10 V laut BIOS"), ("", 6000, 1100, vec![], "Nicht messbar"),
        ] { assert_eq!(u(art, mts, bios, &v), soll, "{art} {mts} MT/s, BIOS {bios} mV") }
    }
    /// Misst das Mainboard wirklich, zählt nur das; ein Wert ausserhalb des Möglichen gehört zu einem anderen Fühler
    #[test] fn gemessen_geht_vor() { let s = spd(&[beispiel::ddr5(2, 416, &[(1, 333, 1350, 30)], &[])]); let x = b(vec![m("DDR5", 16 << 10, 6000, 1100)]); let t = |v| spannung(&Messung { volt: Some(v), ..Default::default() }, &x, &s).unwrap(); assert_eq!((t(1.368).text().as_str(), t(1.368).kurz().as_str()), ("1,37 V, gemessen", "1,37 V")); assert_eq!((t(2.2).text().as_str(), t(2.2).kurz().as_str()), ("1,35 V laut XMP-Profil 1", "1,35 V (XMP)")) }
    #[test] fn technische_daten() {
        let xmp = beispiel::ddr5(2, 416, &[(1, 312, 1400, 32), (2, 333, 1350, 30)], &[]); let mut x = b(vec![an("DIMM 0", "P0 CHANNEL A", m("", 0, 0, 0)), an("DIMM 1", "P0 CHANNEL A", m("DDR5", 48 << 10, 6000, 1100)), an("DIMM 0", "P0 CHANNEL B", m("", 0, 0, 0)), an("DIMM 1", "P0 CHANNEL B", m("DDR5", 48 << 10, 6000, 1100))]); (x.max_mb, x.ecc) = (64 << 10, "keine".into()); let mess = Messung { gesamt: 94 << 30, ..Default::default() };
        let v = fakten(&mess, Some(&x), &spd(&[xmp.clone(), xmp.clone()])); for (a, soll) in [("Geschwindigkeit", "6000 MT/s"), ("Takt", "3000 MHz"), ("Laut Modul möglich", "6400 MT/s mit XMP-Profil 1"), ("Spannung", "1,35 V laut XMP-Profil 2"), ("Timings", "30-36-36-76 laut XMP-Profil 2"), ("Fehlerkorrektur", "On-Die ECC"), ("Kanäle", "Dual Channel"), ("Bauform", "DIMM"), ("Ränge je Modul", "2"), ("Modell", "G.Skill TEST-6000-32GB")] { assert_eq!(wert(&v, a), soll, "{a}") }
        assert_eq!(wert(&v, "Höchstens möglich"), "", "weniger, als eingebaut ist, kann nicht stimmen"); assert_eq!(plaetze(&x, &[Some(40.0), Some(41.0)]).iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Steckplatz A, DIMM 0", "Steckplatz A, DIMM 1", "Steckplatz B, DIMM 0", "Steckplatz B, DIMM 1"]);
        // Übertaktet von Hand: keine Timings, keine Spannung, aber auch kein „möglich“, das schon überschritten ist
        for m in &mut x.module { if m.mb > 0 { m.mts = 6600 } } let v = fakten(&mess, Some(&x), &spd(&[xmp.clone(), xmp])); assert_eq!(["Spannung", "Timings", "Laut Modul möglich"].map(|a| wert(&v, a)), ["Nicht messbar", "", ""]);
        // Ohne Dienst weiss der Kernel nur die Menge
        let v = fakten(&mess, None, &[]); assert_eq!(["Spannung", "Geschwindigkeit", "Takt"].map(|a| wert(&v, a)), ["Nicht verfügbar"; 3].map(String::from));
    }
    #[test] fn verschiedene_module() {
        let x = b(vec![Modul { hersteller: "Kingston".into(), modell: "KF436C18".into(), rang: 2, ..an("DIMM_A2", "BANK 1", m("DDR4", 16 << 10, 3200, 1200)) }, Modul { hersteller: "Corsair".into(), modell: "CMK16".into(), ..an("DIMM_B2", "BANK 3", m("DDR4", 8 << 10, 2666, 1200)) }]); let v = fakten(&Messung::default(), Some(&x), &[]);
        for (a, soll) in [("Geschwindigkeit", "2666 bis 3200 MT/s"), ("Takt", "1333 bis 1600 MHz"), ("Kanäle", "Dual Channel"), ("Ränge je Modul", "1 bis 2"), ("Modell", "Corsair CMK16, Kingston KF436C18"), ("Spannung", "1,20 V laut BIOS")] { assert_eq!(wert(&v, a), soll, "{a}") } assert_eq!(modell(&Messung::default(), Some(&x)), "24 GB DDR4, 2666 bis 3200 MT/s");
    }
    #[test] fn verloeteter_speicher() {
        let v: Vec<Modul> = "ABCDEFGH".chars().map(|c| Modul { breite: 16, form: "fest".into(), ..an("Motherboard", &format!("P0 CHANNEL {c}"), m("LPDDR5X", 4 << 10, 7500, 500)) }).collect(); let x = b(v); let f = fakten(&Messung::default(), Some(&x), &[]);
        assert_eq!(["Bauform", "Kanäle", "Ränge je Modul", "Spannung"].map(|a| wert(&f, a)), ["Fest verlötet", "Dual Channel", "", "0,50 V laut BIOS"]); assert!(plaetze(&x, &[]).is_empty()); let k = kopf(&Messung::default(), Some(&x)); assert_eq!((k.titel.as_str(), k.unter.as_str()), ("32 GB LPDDR5X, 7500 MT/s", "Fest verlötet"));
    }
    #[test] fn kanaele_nach_namen() {
        let k = |v: &[(&str, &str)]| kanaele(&b(v.iter().map(|(p, bk)| an(p, bk, m("DDR5", 8192, 5600, 1100))).collect()));
        for (v, soll) in [(vec![("ChannelA-DIMM0", "BANK 0"), ("ChannelB-DIMM0", "BANK 2")], Some(2)), (vec![("Controller0-ChannelA-DIMM1", "BANK 0"), ("Controller1-ChannelA-DIMM1", "BANK 0")], Some(2)), (vec![("DIMM_A1", ""), ("DIMM_A2", "")], Some(1)), (vec![("CPU1_DIMM_A1", ""), ("CPU1_DIMM_B1", ""), ("CPU1_DIMM_C1", ""), ("CPU1_DIMM_D1", "")], Some(4)), (vec![("A2", ""), ("B2", "")], Some(2)), (vec![("DIMM 0", "P0 CHANNEL A"), ("DIMM 0", "P0 CHANNEL B")], Some(2)),
            // Sagt die Firmware nichts Eindeutiges, steht nichts da
            (vec![("DIMM1", "BANK 0"), ("DIMM2", "BANK 1")], None), (vec![("DIMM_A2", ""), ("Slot 3", "")], None), (vec![("", "")], None)] { assert_eq!(k(&v), soll, "{v:?}") }
    }
}
