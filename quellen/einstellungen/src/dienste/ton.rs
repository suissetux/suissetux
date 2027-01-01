// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Ton über die PulseAudio-Schnittstelle von PipeWire, in einem eigenen Faden
use super::melden;
use crate::{daten::{Ereignis, Teil, Ton, Tonapp, Tonkarte, Tonweg}, texte::t};
use libpulse_binding::{callbacks::ListResult, channelmap::{Map, Position}, context::{Context, FlagSet, State, introspect::CardInfo, subscribe::InterestMaskSet}, mainloop::threaded::Mainloop, volume::{ChannelVolumes, Volume}};
use std::{cell::RefCell, rc::Rc, sync::{Arc, Mutex, OnceLock, mpsc}, time::{Duration, Instant}};

pub enum Wunsch { Laut(f32), Stumm(bool), Ausgabe(String), MikroLaut(f32), MikroStumm(bool), Eingabe(String), Balance(f32), Betriebsart(u32, String), AppLaut(u32, f32), AppStumm(u32, bool) }
struct Geraet { nr: u32, id: String, name: String, laut: ChannelVolumes, stumm: bool, plan: Map, karte: Option<u32> }
struct Strom { nrn: Vec<(u32, ChannelVolumes)>, name: String, symbol: String, stumm: bool }
/// Nach dem Wechsel der Betriebsart heissen die Ausgänge neu: Der passende wird wieder gewählt
struct Danach { karte: u32, profil: String, geraet: Option<String>, alt: Vec<String>, bis: Instant }
#[derive(Default)] struct Lage { aus: Vec<Geraet>, ein: Vec<Geraet>, ausgabe: String, eingabe: String, karten: Vec<Tonkarte>, apps: Vec<Strom>, danach: Option<Danach> }
static STAND: Mutex<Option<Ton>> = Mutex::new(None);
static ROHR: OnceLock<Mutex<mpsc::Sender<Wunsch>>> = OnceLock::new();
const EIGEN: &str = "SuisseTux Test";
fn anteil(v: &ChannelVolumes) -> f32 { (v.max().0 as f32 / Volume::NORMAL.0 as f32 * 100.0).round() / 100.0 }
fn kanal(p: Position) -> &'static str { match p { Position::Mono => "MONO", Position::FrontLeft => "FL", Position::FrontRight => "FR", Position::FrontCenter => "FC", Position::RearCenter => "RC", Position::RearLeft => "RL", Position::RearRight => "RR", Position::Lfe => "LFE", Position::SideLeft => "SL", Position::SideRight => "SR", Position::FrontLeftOfCenter => "FLC", Position::FrontRightOfCenter => "FRC", _ => "" } }
/// Kanäle, die sich einzeln ansprechen lassen; unbekannte (Studiogeräte) gelten als Stereo
fn kanaele(m: &Map) -> Vec<&'static str> { let v: Vec<&str> = m.get().iter().map(|p| kanal(*p)).collect(); if v.is_empty() || v.contains(&"") { vec!["FL", "FR"] } else { v } }
/// Karten ohne UCM nennen ihre Betriebsarten „output:analog-stereo+input:analog-stereo“. Die Beschreibung dazu kommt oft englisch, darum bilden wir den Namen selbst
fn zusammengesetzt(id: &str) -> Option<String> {
    let teil = |s: &str| -> Option<(String, String)> {
        let (art, rest) = [("analog-", "analog"), ("iec958-", "S/PDIF"), ("hdmi-", "HDMI")].into_iter().find_map(|(v, n)| Some((t(n), s.strip_prefix(v)?))).unwrap_or(("", s)); let (rest, nr) = match rest.rsplit_once("-extra") { Some((r, n)) => (r, n.parse::<u8>().ok()?.checked_add(1)?), None => (rest, 1) };
        let (rest, zusatz) = [("ac3-", " Dolby Digital"), ("dts-", " DTS")].into_iter().find_map(|(v, n)| Some((rest.strip_prefix(v)?, n))).unwrap_or((rest, ""));
        let k = match rest.trim_end_matches("-fallback") { "stereo" => "Stereo", "mono" => "Mono", "surround-21" => "2.1", "surround-40" => "4.0", "surround-41" => "4.1", "surround-50" => "5.0", "surround" | "surround-51" => "5.1", "surround71" | "surround-71" => "7.1", _ => return None };
        Some((format!("{k}{zusatz}"), match (art, nr) { ("", _) => String::new(), (a, 1) => format!(", {a}"), (a, n) => format!(", {a} {n}") }))
    };
    let ein = |s: &str| teil(s).map(|(k, art)| { let digital = art.starts_with(", S/PDIF"); let n = t(if digital { "digitaler Eingang" } else { "Mikrofon" }); if k == "Stereo" { n.to_string() } else { format!("{n} ({k})") } });
    if let Some(e) = id.strip_prefix("input:") { return Some(format!("{}: {}", t("Nur Aufnahme"), ein(e)?)) }
    let r = id.strip_prefix("output:")?; let (a, e) = r.split_once("+input:").map_or((r, None), |(a, e)| (a, Some(e))); let (k, art) = teil(a)?; Some(match e { Some(e) => format!("{k}{art} + {}", ein(e)?), None => format!("{k}{art}") })
}
/// Bluetooth: entweder guter Klang oder Telefonieren, dazu das Verfahren aus der Beschreibung („… codec LDAC)“)
fn bluetooth(id: &str, text: &str) -> Option<String> {
    let n = if id.starts_with("a2dp-sink") { t("Musik in bester Qualität") } else if id.starts_with("headset-head-unit") { t("Telefonieren mit Mikrofon") } else { return None };
    Some(match text.rsplit_once("codec ").map(|c| c.1.trim_end_matches(')').trim()).filter(|c| !c.is_empty() && c.len() < 16) { Some(c) => format!("{n} ({c})"), None => n.into() })
}
/// Name einer Betriebsart, so dass man ihn versteht
fn profilname(id: &str, text: &str, da: bool) -> String {
    let n = if id == "off" { t("Aus").to_string() } else if let Some(n) = zusammengesetzt(id).or_else(|| bluetooth(id, text)) { n } else { match kern::klang::anordnung(id) { Some(a) if !id.contains(':') => if a.art.is_empty() || a.art == "HiFi" { kern::klang::anordnungsname(a.kanaele).into() } else { format!("{} {}", a.art, kern::klang::anordnungsname(a.kanaele)) }, _ => if text.is_empty() { id.into() } else { text.into() } } };
    if da { n } else { format!("{n} ({})", t("nicht angeschlossen")) }
}
impl Lage {
    fn melden(&self) {
        let w = |v: &[Geraet]| v.iter().map(|g| Tonweg { id: g.id.clone(), name: g.name.clone(), laut: anteil(&g.laut), stumm: g.stumm, kanaele: kanaele(&g.plan), balance: g.plan.can_balance().then(|| (g.laut.get_balance(&g.plan) * 20.0).round() / 20.0), karte: g.karte }).collect();
        let t = Ton { ausgaben: w(&self.aus), ausgabe: self.ausgabe.clone(), eingaben: w(&self.ein), eingabe: self.eingabe.clone(), karten: self.karten.clone(), apps: self.apps.iter().map(|a| Tonapp { nr: a.nrn[0].0, name: a.name.clone(), symbol: a.symbol.clone(), laut: a.nrn.iter().map(|n| anteil(&n.1)).fold(0.0, f32::max), stumm: a.stumm }).collect() };
        let mut s = STAND.lock().unwrap_or_else(|e| e.into_inner()); if s.as_ref() != Some(&t) { *s = Some(t.clone()); melden(Ereignis::Teil(Teil::Ton(t))) }
    }
    /// Ausgang, der nach dem Wechsel gelten soll; `None`, solange die neuen noch nicht da sind
    fn nachfolger(&self, d: &Danach) -> Option<String> {
        if !self.karten.iter().any(|k| k.nr == d.karte && k.profil == d.profil) { return None } let neu: Vec<&Geraet> = self.aus.iter().filter(|g| g.karte == Some(d.karte) && !d.alt.contains(&g.id)).collect();
        neu.iter().find(|g| d.geraet.is_some() && kern::klang::knotengeraet(&g.id) == d.geraet.as_deref()).or_else(|| neu.iter().max_by_key(|g| g.plan.get().len())).map(|g| g.id.clone())
    }
}
fn faden() -> &'static Mutex<mpsc::Sender<Wunsch>> {
    ROHR.get_or_init(|| { let (tx, rx) = mpsc::channel(); std::thread::Builder::new().name("ton".into()).spawn(move || loop {
        // Fällt PipeWire aus, nach kurzer Pause neu verbinden
        if let Some(d) = Dienst::neu() { loop { match rx.recv_timeout(if d.wartet() { Duration::from_millis(120) } else { Duration::from_secs(2) }) { Ok(w) => d.tun(w), Err(mpsc::RecvTimeoutError::Disconnected) => return, Err(_) => if !d.lebt() { break } } d.nachziehen() } } std::thread::sleep(Duration::from_secs(2));
    }).expect("Faden"); Mutex::new(tx) })
}
pub fn tun(w: Wunsch) { let _ = faden().lock().unwrap_or_else(|e| e.into_inner()).send(w); }
/// Letzter Stand; der Faden meldet jede Änderung von selbst
pub fn lesen() -> Ton { faden(); STAND.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default() }

struct Dienst { ml: Rc<RefCell<Mainloop>>, c: Rc<RefCell<Context>>, l: Arc<Mutex<Lage>> }
impl Dienst {
    fn neu() -> Option<Self> {
        let ml = Rc::new(RefCell::new(Mainloop::new()?)); let c = Rc::new(RefCell::new(Context::new(&*ml.borrow(), "SuisseTux Einstellungen")?)); let l: Arc<Mutex<Lage>> = Default::default(); let (c2, l2) = (Rc::downgrade(&c), l.clone());
        c.borrow_mut().set_state_callback(Some(Box::new(move || { let Some(c) = c2.upgrade() else { return };
            // Während connect() ist der Kontext noch ausgeliehen; dann kommt ohnehin noch ein Wechsel
            let z = match c.try_borrow() { Ok(c) => c.get_state(), Err(_) => return };
            match z { State::Ready => { let (c3, l3) = (c2.clone(), l2.clone()); let mut b = c.borrow_mut(); b.set_subscribe_callback(Some(Box::new(move |_, _, _| if let Some(c) = c3.upgrade() { abfragen(&c.borrow(), &l3) }))); b.subscribe(InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SERVER | InterestMaskSet::CARD | InterestMaskSet::SINK_INPUT, |_| {}); abfragen(&b, &l2) }
                State::Failed | State::Terminated => { let mut l = l2.lock().unwrap(); *l = Lage::default(); l.melden() } _ => {} } })));
        ml.borrow_mut().lock(); let r = c.borrow_mut().connect(None, FlagSet::NOFLAGS, None).is_ok() && ml.borrow_mut().start().is_ok(); ml.borrow_mut().unlock(); let d = Self { ml, c, l }; r.then_some(d)
    }
    fn gesperrt<R>(&self, f: impl FnOnce(&mut Context) -> R) -> R { self.ml.borrow_mut().lock(); let r = f(&mut self.c.borrow_mut()); self.ml.borrow_mut().unlock(); r }
    fn lebt(&self) -> bool { self.gesperrt(|c| !matches!(c.get_state(), State::Failed | State::Terminated)) }
    fn wartet(&self) -> bool { self.l.lock().unwrap().danach.is_some() }
    fn nachziehen(&self) {
        let ziel = { let mut l = self.l.lock().unwrap(); let Some(d) = &l.danach else { return }; let z = l.nachfolger(d); if z.is_some() || Instant::now() > d.bis { l.danach = None } z.filter(|z| *z != l.ausgabe) };
        if let Some(z) = ziel { self.gesperrt(|c| { c.set_default_sink(&z, |_| {}); }) }
    }
    fn tun(&self, w: Wunsch) {
        let finde = |ein: bool| { let l = self.l.lock().unwrap(); let (v, id) = if ein { (&l.ein, &l.eingabe) } else { (&l.aus, &l.ausgabe) }; v.iter().find(|g| g.id == *id).or(v.first()).map(|g| (g.nr, g.laut, g.stumm, g.plan)) };
        let pegel = |mut cv: ChannelVolumes, v: f32| { let z = Volume((v.clamp(0.0, 1.0) * Volume::NORMAL.0 as f32) as u32); if cv.max().0 > 0 { cv.scale(z); } else { let n = cv.len(); cv.set(n, z); } cv };
        let app = |nr: u32| self.l.lock().unwrap().apps.iter().find(|a| a.nrn.iter().any(|n| n.0 == nr)).map(|a| (a.nrn.clone(), a.stumm)).unwrap_or_default();
        match w {
            Wunsch::Laut(v) => if let Some((i, cv, st, _)) = finde(false) { let cv = pegel(cv, v); self.gesperrt(|c| { let mut o = c.introspect(); o.set_sink_volume_by_index(i, &cv, None); if st && v > 0.0 { o.set_sink_mute_by_index(i, false, None); } }) },
            Wunsch::MikroLaut(v) => if let Some((i, cv, st, _)) = finde(true) { let cv = pegel(cv, v); self.gesperrt(|c| { let mut o = c.introspect(); o.set_source_volume_by_index(i, &cv, None); if st && v > 0.0 { o.set_source_mute_by_index(i, false, None); } }) },
            Wunsch::Balance(v) => if let Some((i, mut cv, _, m)) = finde(false) { if cv.set_balance(&m, v.clamp(-1.0, 1.0)).is_some() { self.gesperrt(|c| { c.introspect().set_sink_volume_by_index(i, &cv, None); }) } },
            Wunsch::Stumm(an) => if let Some((i, ..)) = finde(false) { self.gesperrt(|c| { c.introspect().set_sink_mute_by_index(i, an, None); }) },
            Wunsch::MikroStumm(an) => if let Some((i, ..)) = finde(true) { self.gesperrt(|c| { c.introspect().set_source_mute_by_index(i, an, None); }) },
            Wunsch::Ausgabe(n) => self.gesperrt(|c| { c.set_default_sink(&n, |_| {}); }), Wunsch::Eingabe(n) => self.gesperrt(|c| { c.set_default_source(&n, |_| {}); }),
            Wunsch::Betriebsart(k, p) => {
                { let mut l = self.l.lock().unwrap(); if l.karten.iter().any(|x| x.nr == k && x.profil == p) { return } let hier = l.aus.iter().any(|g| g.id == l.ausgabe && g.karte == Some(k)); l.danach = hier.then(|| Danach { karte: k, profil: p.clone(), geraet: kern::klang::knotengeraet(&l.ausgabe).map(String::from), alt: l.aus.iter().filter(|g| g.karte == Some(k)).map(|g| g.id.clone()).collect(), bis: Instant::now() + Duration::from_secs(5) }) }
                self.gesperrt(|c| { c.introspect().set_card_profile_by_index(k, &p, None); })
            }
            Wunsch::AppLaut(n, v) => { let (nrn, st) = app(n); self.gesperrt(|c| { let mut o = c.introspect(); for (i, cv) in nrn { o.set_sink_input_volume(i, &pegel(cv, v), None); if st && v > 0.0 { o.set_sink_input_mute(i, false, None); } } }) }
            Wunsch::AppStumm(n, an) => { let (nrn, _) = app(n); self.gesperrt(|c| { let mut o = c.introspect(); for (i, _) in nrn { o.set_sink_input_mute(i, an, None); } }) }
        }
    }
}
impl Drop for Dienst { fn drop(&mut self) { self.ml.borrow_mut().lock(); self.c.borrow_mut().set_state_callback(None); self.c.borrow_mut().set_subscribe_callback(None); self.c.borrow_mut().disconnect(); self.ml.borrow_mut().unlock(); self.ml.borrow_mut().stop(); } }
fn tonkarte(k: &CardInfo) -> Tonkarte {
    let e = |n: &str| k.proplist.get_str(n).filter(|s| !s.is_empty()); let t = |s: &Option<std::borrow::Cow<str>>| s.as_deref().unwrap_or("").to_string();
    // „pro-audio“ ist für Studios und nimmt allen anderen den Ton; die feste Grundstellung bleibt sichtbar, wenn sie schon gilt
    let profil = k.active_profile.as_ref().map(|p| t(&p.name)).unwrap_or_default(); let mut v: Vec<_> = k.profiles.iter().filter(|p| p.name.as_deref() != Some("pro-audio") || profil == "pro-audio").map(|p| (t(&p.name), profilname(p.name.as_deref().unwrap_or(""), p.description.as_deref().unwrap_or(""), p.available), p.priority, p.available)).collect();
    // Angeschlossenes zuerst, „Aus“ zuletzt
    v.sort_by_key(|p| (p.0 == "off", !p.3, std::cmp::Reverse(p.2))); Tonkarte { nr: k.index, name: e("device.description").or(e("alsa.card_name")).unwrap_or_else(|| t(&k.name)), profil, profile: v.into_iter().map(|p| (p.0, p.1, p.2)).collect() }
}
fn abfragen(c: &Context, l: &Arc<Mutex<Lage>>) {
    let i = c.introspect(); let l1 = l.clone(); i.get_server_info(move |s| { let mut l = l1.lock().unwrap(); l.ausgabe = s.default_sink_name.as_deref().unwrap_or("").into(); l.eingabe = s.default_source_name.as_deref().unwrap_or("").into(); });
    macro_rules! geraet { ($s:expr) => {{ let e = |k: &str| $s.proplist.get_str(k).unwrap_or_default(); let id = $s.name.as_deref().unwrap_or("").to_string(); let name = kern::klang::geraetename(&id, $s.description.as_deref().unwrap_or(""), $s.active_port.as_ref().and_then(|p| p.name.as_deref()).unwrap_or(""), &e("node.nick"), &e("alsa.card_name")); Geraet { nr: $s.index, id, name, laut: $s.volume, stumm: $s.mute, plan: $s.channel_map, karte: $s.card } }} }
    let (l4, neu) = (l.clone(), RefCell::new(vec![])); i.get_card_info_list(move |r| match r { ListResult::Item(k) => neu.borrow_mut().push(tonkarte(k)), _ => l4.lock().unwrap().karten = neu.take() });
    let (l5, neu) = (l.clone(), RefCell::new(Vec::<Strom>::new())); i.get_sink_input_info_list(move |r| match r {
        ListResult::Item(s) => { let e = |k: &str| s.proplist.get_str(k).filter(|s| !s.is_empty()); let Some(name) = e("application.name").or_else(|| e("application.process.binary")).or_else(|| s.name.as_deref().map(String::from)) else { return };
            // Kurze Klänge des Systems und unsere eigene Probe gehören nicht in die Liste
            if !s.has_volume || !s.volume_writable || e("media.role").is_some_and(|r| r.eq_ignore_ascii_case("event")) || e("media.name").as_deref() == Some(EIGEN) { return } let mut v = neu.borrow_mut(); match v.iter_mut().find(|a| a.name == name) { Some(a) => { a.nrn.push((s.index, s.volume)); a.stumm &= s.mute } None => v.push(Strom { nrn: vec![(s.index, s.volume)], symbol: super::symbole::zu(&["pipewire.access.portal.app_id", "application.id", "application.icon_name", "application.process.binary", "application.name"].iter().filter_map(|k| e(k)).collect::<Vec<_>>()), name, stumm: s.mute }) } }
        _ => l5.lock().unwrap().apps = neu.take() });
    let (l2, neu) = (l.clone(), RefCell::new(vec![])); i.get_sink_info_list(move |r| match r { ListResult::Item(s) => neu.borrow_mut().push(geraet!(s)), _ => l2.lock().unwrap().aus = neu.take() });
    // Zuletzt gefragt, zuletzt beantwortet: Dann ist alles beisammen
    let (l3, neu) = (l.clone(), RefCell::new(vec![])); i.get_source_info_list(move |r| match r { ListResult::Item(s) => if s.monitor_of_sink.is_none() { neu.borrow_mut().push(geraet!(s)) }, _ => { let mut l = l3.lock().unwrap(); l.ein = neu.take(); l.melden() } });
}
const RATE: usize = 48000;
/// Weicher Ton nacheinander auf den gewählten Kanälen; hier gerechnet, damit keine Datei nötig ist
pub fn klang(kanaele: &[&str], nur: Option<usize>) -> Vec<u8> {
    // Der Reihe nach im Kreis um den Zuhörer, der Tieftöner zuletzt
    let mut folge: Vec<usize> = match nur { Some(n) => vec![n], None => (0..kanaele.len()).collect() }; let rang = |i: &usize| ["FL", "FC", "FR", "SR", "RR", "RC", "RL", "SL", "LFE"].iter().position(|k| *k == kanaele[*i]).unwrap_or(9); folge.sort_by_key(rang);
    let mut aus = vec![]; for i in folge { let tief = kanaele[i] == "LFE"; let rechts = kanaele[i].ends_with('R'); let (hz, laenge) = if tief { (55.0f32, 0.9f32) } else { (if rechts { 659.25 } else { 523.25 }, 0.5) }; let n = (RATE as f32 * laenge) as usize;
        for j in 0..n { let t = j as f32 / RATE as f32; let huelle = (t / 0.02).min(1.0) * (1.0 - t / laenge).powi(2); let s = ((t * hz * std::f32::consts::TAU).sin() * huelle * if tief { 20000.0 } else { 9000.0 }) as i16; for k in 0..kanaele.len() { aus.extend_from_slice(&(if k == i { s } else { 0 }).to_le_bytes()) } } }
    aus
}
fn pw(richtung: &str, ziel: &str, kanaele: &[&str]) -> tokio::process::Command {
    let mut k = tokio::process::Command::new("pw-cat"); k.args([richtung, "--raw", "--rate", "48000", "--channels", &kanaele.len().to_string(), "--channel-map", &kanaele.join(","), "--format", "s16", "--properties", &format!("{{ media.name = \"{EIGEN}\" }}")]); if !ziel.is_empty() { k.args(["--target", ziel]); } k.arg("-").stderr(std::process::Stdio::null()).kill_on_drop(true); k
}
async fn spielen(ziel: &str, kanaele: &[&str], klang: &[u8]) -> Result<(), super::Fehler> {
    use tokio::io::AsyncWriteExt; let dauer = Duration::from_secs_f32(klang.len() as f32 / (2 * kanaele.len().max(1) * RATE) as f32 + 5.0);
    let mut k = pw("--playback", ziel, kanaele).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn()?; let mut e = k.stdin.take().ok_or("Testton")?;
    let s = tokio::time::timeout(dauer, async { e.write_all(klang).await?; drop(e); k.wait().await }).await??; if s.success() { Ok(()) } else { Err("Testton".into()) }
}
pub async fn testton(ziel: &str, kanaele: &[&str], nur: Option<usize>) -> Result<(), super::Fehler> { if kanaele.is_empty() || nur.is_some_and(|n| n >= kanaele.len()) { return Err("kein Lautsprecher".into()) } spielen(ziel, kanaele, &klang(kanaele, nur)).await }
/// Drei Sekunden aufnehmen und wieder abspielen; nichts davon wird gespeichert
pub async fn mikroprobe(quelle: &str) -> Result<(), super::Fehler> {
    use tokio::io::AsyncReadExt; let mut k = pw("--record", quelle, &["MONO"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).spawn()?; let mut a = k.stdout.take().ok_or("Aufnahme")?;
    let mut v = vec![0u8; 3 * RATE * 2]; let mut n = 0; let _ = tokio::time::timeout(Duration::from_secs(5), async { while n < v.len() { match a.read(&mut v[n..]).await { Ok(0) | Err(_) => break, Ok(m) => n += m } } }).await; let _ = k.kill().await; v.truncate(n / 2 * 2);
    if v.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap_or(0) < 60 { return Err("nichts aufgenommen".into()) } spielen("", &["MONO"], &v).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn klang_nur_dort() {
        let lese = |k: Vec<u8>| k.chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>(); let s = lese(klang(&["FL", "FR"], None)); assert_eq!(s.len(), 24000 * 2 * 2); assert!(s[..48000].chunks(2).all(|p| p[1] == 0) && s[48000..].chunks(2).all(|p| p[0] == 0)); assert!(s.iter().any(|x| x.abs() > 3000));
        let acht = ["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR"]; for n in 0..8 { let s = lese(klang(&acht, Some(n))); assert!(s.chunks(8).all(|p| p.iter().enumerate().all(|(i, x)| i == n || *x == 0)) && s.iter().any(|x| x.abs() > 3000), "{n}") } assert_eq!(klang(&acht, None).len(), (7 * 24000 + 43200) * 16);
    }
    #[test] fn namen_der_betriebsarten() { assert_eq!(profilname("HiFi 7+1", "x", true), "7.1"); assert_eq!(profilname("HiFi", "x", true), "Stereo"); assert_eq!(profilname("output:unbekannt", "Besonderes", true), "Besonderes");
        for (id, soll) in [("output:iec958-stereo", "Stereo, S/PDIF"), ("output:analog-stereo+input:analog-stereo", "Stereo, analog + Mikrofon"), ("output:stereo-fallback", "Stereo"), ("output:hdmi-stereo-extra1", "Stereo, HDMI 2"), ("output:hdmi-surround71", "7.1, HDMI"), ("output:iec958-ac3-surround-51+input:iec958-stereo", "5.1 Dolby Digital, S/PDIF + digitaler Eingang"), ("input:mono-fallback", "Nur Aufnahme: Mikrofon (Mono)"), ("input:analog-stereo", "Nur Aufnahme: Mikrofon")] { assert_eq!(profilname(id, "English Name", true), soll) }
        assert_eq!(profilname("a2dp-sink", "High Fidelity Playback (A2DP Sink, codec LDAC)", true), "Musik in bester Qualität (LDAC)"); assert_eq!(profilname("headset-head-unit-cvsd", "Headset Head Unit (HSP/HFP, codec CVSD)", true), "Telefonieren mit Mikrofon (CVSD)"); assert_eq!(profilname("a2dp-sink", "", true), "Musik in bester Qualität"); assert_eq!(profilname("off", "Aus", true), t("Aus")); assert!(profilname("HiFi 5+1", "", false).starts_with("5.1 (")); }
    #[test] fn ausgang_zieht_mit() {
        let g = |id: &str, n: u8| { let mut plan = Map::default(); plan.init_extend(n, libpulse_binding::channelmap::MapDef::ALSA); Geraet { nr: 1, id: id.into(), name: String::new(), laut: ChannelVolumes::default(), stumm: false, plan, karte: Some(7) } }; let k = |p: &str| Tonkarte { nr: 7, profil: p.into(), ..Default::default() };
        let d = |g: Option<&str>| Danach { karte: 7, profil: "HiFi 7+1".into(), geraet: g.map(String::from), alt: vec!["a.HiFi__Speaker__sink".into(), "a.HiFi__SPDIF__sink".into()], bis: Instant::now() };
        let mut l = Lage { aus: vec![g("a.HiFi__Speaker__sink", 2)], karten: vec![k("HiFi")], ..Default::default() }; assert_eq!(l.nachfolger(&d(Some("SPDIF"))), None); l.karten = vec![k("HiFi 7+1")]; assert_eq!(l.nachfolger(&d(Some("SPDIF"))), None);
        l.aus = vec![g("a.HiFi_7_1__SPDIF__sink", 2), g("a.HiFi_7_1__Speaker__sink", 8)]; assert_eq!(l.nachfolger(&d(Some("SPDIF"))).as_deref(), Some("a.HiFi_7_1__SPDIF__sink")); assert_eq!(l.nachfolger(&d(None)).as_deref(), Some("a.HiFi_7_1__Speaker__sink"));
    }
}
