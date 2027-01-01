//! SuisseTux-Installer: Oberfläche. Läuft ohne besondere Rechte; alles Wirksame erledigt der Dienst.
// SPDX-License-Identifier: GPL-3.0-only
#![deny(unsafe_code)]
#[allow(unsafe_code, clippy::all)]
mod ui { slint::include_modules!(); }
mod dienst;
use protokoll::*;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};
use ui::*;

#[derive(Default)]
struct Zustand {
    hw: Hardware,
    netz: NetzStand,
    zonen: Vec<String>,
    zone: String,
    masse_von_hand: bool,
    zone_von_hand: bool,
    benutzer_von_hand: bool,
    rechner_von_hand: bool,
    /// Passwort, mit dem der Schlüssel eingerichtet wurde: ändert es sich, gilt die Einrichtung nicht mehr
    key_passwort: Option<Geheim>,
    key_art: SchluesselArt,
    pin_rest: i32,
    /// Konto, für das der Finger eingelernt ist: ein anderer Benutzername braucht ein neues Einlernen
    finger_fuer: Option<String>,
    /// Zählt die Versuche, damit späte Antworten eines abgebrochenen nichts mehr ändern
    finger_lauf: u32,
    beginn: Option<Instant>,
    schritt: usize,
    zusatz: [String; 7],
    ende: Option<bool>,
}
type Z = Rc<RefCell<Zustand>>;
thread_local!(static ZUSTAND: Z = Rc::default());
fn z() -> Z { ZUSTAND.with(Rc::clone) }
fn liste<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(v)) }
fn texte(v: impl IntoIterator<Item = impl Into<SharedString>>) -> ModelRc<SharedString> { liste(v.into_iter().map(Into::into).collect()) }

fn main() -> Result<(), slint::PlatformError> {
    fenster::skalieren();
    let h = Haupt::new()?;
    h.window().set_fullscreen(true);
    // Kurz warten, bis Sway die neue Auflösung selbst übernommen hat
    h.on_groesse(|| slint::Timer::single_shot(Duration::from_millis(250), fenster::skalieren));
    grundwerte(&h);
    rueckrufe(&h);
    #[cfg(not(feature = "beispiel"))] std::thread::spawn(willkommen);
    #[cfg(feature = "beispiel")] beispiel::fuellen(&h);
    #[cfg(not(feature = "beispiel"))] { erkennen(&h); let w = h.as_weak(); finger_holen(&w); wiederholen(&w); }
    h.run()
}

/// Klang zur Begrüssung, einmal je Start des Mediums. PipeWire startet dabei von selbst und wählt den Ausgang; ohne Lautsprecher bleibt es einfach still, der Installer wartet nie darauf.
fn willkommen() {
    let Some(d) = std::env::var_os("XDG_RUNTIME_DIR").map(|r| std::path::PathBuf::from(r).join("suissetux-begruesst")) else { return };
    if std::fs::OpenOptions::new().write(true).create_new(true).open(d).is_err() { return }
    let start = || Command::new("pw-play").args(["--properties", "{ media.name = \"SuisseTux\", media.role = \"event\" }", "/usr/share/sounds/suissetux/stereo/willkommen.wav"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    let Ok(mut k) = start() else { return }; let seit = std::time::Instant::now();
    // Fehlt der Ausgang, wartet pw-play ewig: nach einer halben Minute aufgeben
    loop { match k.try_wait() { Ok(None) if seit.elapsed() > Duration::from_secs(30) => { let _ = k.kill(); let _ = k.wait(); return } Ok(None) => std::thread::sleep(Duration::from_millis(300)), _ => return } }
}

/// Bildschirm und Tastatur über den Fensterverwalter Sway (als normaler Benutzer)
mod fenster {
    use super::*;
    fn sway(a: &[&str]) -> Option<Vec<u8>> { let o = Command::new("swaymsg").args(a).output().ok()?; o.status.success().then_some(o.stdout) }
    /// Sway rechnet in 1/120 und rundet die Grösse des Fensters ab. Bei manchen Massstäben fehlte darum rechts und unten je eine Bildzeile und blieb schwarz;
    /// dann gilt der nächstkleinere, bei dem das Fenster den Bildschirm genau füllt.
    pub fn massstab(b: i32, h: i32) -> f32 {
        let voll = |k: i32| { let s = k as f32 / 120.0; [b, h].iter().all(|d| ((*d as f32 / s) as i32 as f32 * s).round() as i32 == *d) };
        let k = ((b as f32 / 1920.0).min(h as f32 / 1080.0).clamp(0.5, 5.0) * 120.0).round() as i32;
        (k * 93 / 100..=k).rev().find(|k| voll(*k)).unwrap_or(k) as f32 / 120.0
    }
    /// Die Oberfläche ist für 1920x1080 gezeichnet; der Massstab passt sie jedem Bildschirm an.
    pub fn skalieren() {
        let Some(o) = sway(&["-r", "-t", "get_outputs"]) else { return };
        let Ok(v) = serde_json::from_slice::<Vec<serde_json::Value>>(&o) else { return };
        for b in v {
            let m = &b["current_mode"];
            if let (Some(n), Some(br), Some(ho)) = (b["name"].as_str(), m["width"].as_f64(), m["height"].as_f64()) {
                let f = massstab(br as i32, ho as i32);
                if n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') { sway(&["output", n, "scale", &format!("{f:.4}")]); }
            }
        }
    }
    pub fn tastatur(t: &Tastatur) {
        sway(&["input", "type:keyboard", "xkb_variant", if t.variante.is_empty() { "\"\"" } else { t.variante }]);
        sway(&["input", "type:keyboard", "xkb_layout", t.xkb]);
    }
}

fn zonen_lesen() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_to_string("/usr/share/zoneinfo/tzdata.zi").unwrap_or_default().lines()
        .filter_map(|l| match l.split(' ').collect::<Vec<_>>()[..] { ["Z", n, ..] => Some(n.to_owned()), ["L", _, n] => Some(n.to_owned()), _ => None })
        .filter(|n| n.contains('/') && !n.starts_with("Etc/") && !n.starts_with("SystemV/") && pruefe_zone(n)).collect();
    v.sort(); v.dedup(); v
}
/// Häufige Zeitzonen mit übersetztem Namen, Reihenfolge wie `Texte.zone`
const ZONENNAMEN: &[&str] = &["Europe/Zurich", "Europe/Vaduz", "Europe/Vienna", "Europe/Berlin", "Europe/Paris", "Europe/Rome", "Europe/London", "Europe/Luxembourg", "America/New_York"];
/// Sprache und Ort für die Übersicht; das Land steht nur einmal da, sonst hätte „English (United Kingdom), United Kingdom, London“ keinen Platz
fn region(sprache: &str, zone: &str) -> String { match zone.split_once(", ") { Some((land, ort)) if sprache.contains(&format!("({land})")) => format!("{sprache}, {ort}"), _ => format!("{sprache}, {zone}") } }
fn zone_text(h: &Haupt, z: &str) -> String { ZONENNAMEN.iter().position(|n| *n == z).map_or_else(|| z.replace('_', " ").replace('/', ", "), |i| h.global::<Texte>().invoke_zone(i as i32).into()) }

fn grundwerte(h: &Haupt) {
    let d = h.global::<D>();
    d.set_sprachen(texte(SPRACHEN.iter().map(|s| s.name)));
    d.set_tastaturen(texte(TASTATUREN.iter().map(|t| t.name)));
    { let zu = z(); let mut b = zu.borrow_mut(); b.zonen = zonen_lesen(); b.zone = SPRACHEN[0].zone.into(); }
    sprache_setzen(h, 0);
}
fn zonen_zeigen(h: &Haupt, such: &str) {
    let s = such.to_lowercase(); let zu = z(); let b = zu.borrow();
    let mut v: Vec<String> = ZONENNAMEN.iter().map(|n| zone_text(h, n)).collect();
    v.extend(b.zonen.iter().filter(|x| !ZONENNAMEN.contains(&x.as_str())).map(|x| zone_text(h, x)));
    v.retain(|x| x.to_lowercase().contains(&s));
    h.global::<D>().set_zonen(texte(v));
}
fn sprache_setzen(h: &Haupt, i: usize) {
    let Some(s) = SPRACHEN.get(i) else { return }; let d = h.global::<D>();
    d.set_bildsprache(match s.oberflaeche { "de" => 0, "fr" => 1, "it" => 2, _ => 3 }); let _ = slint::select_bundled_translation(if s.oberflaeche == "de" { "" } else { s.oberflaeche });
    if let Some(t) = TASTATUREN.iter().position(|t| t.id == s.tastatur) { d.set_tastatur(t as i32); fenster::tastatur(&TASTATUREN[t]); }
    if !z().borrow().zone_von_hand { z().borrow_mut().zone = s.zone.into(); }
    { let zone = zone_text(h, &z().borrow().zone); d.set_zone(zone.into()); } zonen_zeigen(h, "");
    if !z().borrow().masse_von_hand { d.set_masse(i32::from(s.locale == "en_US")); }
    alles_neu(h);
}
/// Setzt alle in Rust gebildeten Texte neu, zum Beispiel nach einem Sprachwechsel
fn alles_neu(h: &Haupt) { hardware_zeigen(h); finger_zeigen(h); netz_zeigen(h); konto_pruefen(h); uebersicht(h); phasen(h); freigabe(h); }

fn erkennen(h: &Haupt) {
    dienst::frage(&h.as_weak(), Anfrage::Erkennen, |h, a| match a {
        Antwort::Hardware(hw) => {
            let alt = z().borrow().hw.laufwerke.clone(); let neu = hw.laufwerke != alt;
            z().borrow_mut().hw = hw;
            if neu { platte_vorwaehlen(h); }
            hardware_zeigen(h); uebersicht(h); freigabe(h);
        }
        Antwort::Fehler { .. } => { let t = h.global::<Texte>().invoke_dienst_fehlt(); h.global::<D>().set_cpu_info(t); }
        _ => {}
    });
}
/// Genau ein mögliches Laufwerk wird vorgewählt, bei mehreren entscheidet der Mensch
fn platte_vorwaehlen(h: &Haupt) {
    let zu = z(); let b = zu.borrow(); let frei: Vec<usize> = b.hw.laufwerke.iter().enumerate().filter(|(_, l)| l.sperre.is_none()).map(|x| x.0).collect();
    let d = h.global::<D>(); d.set_platte(if let [i] = frei[..] { i as i32 } else { -1 }); d.set_bestaetigt(false);
}
fn netz_holen(w: &Weak<Haupt>) {
    dienst::frage(w, Anfrage::Netz, |h, a| if let Antwort::Netz(n) = a {
        // Beim Tippen des Passworts die Liste nicht unter den Fingern umsortieren
        let d = h.global::<D>(); let tippt = d.get_seite() == 1 && d.get_funk_wahl() >= 0 && !n.online;
        if !tippt { z().borrow_mut().netz = n; netz_zeigen(h); freigabe(h); }
    });
}
fn schluessel_holen(w: &Weak<Haupt>) {
    dienst::frage(w, Anfrage::SchluesselStatus, |h, a| if let Antwort::Schluessel(s) = a {
        let d = h.global::<D>(); if d.get_key_lage() == Schluessellage::Fertig { return }
        if s.art != z().borrow().key_art { d.set_key_fehler("".into()); if d.get_key_lage() == Schluessellage::Fehler { d.set_key_lage(Schluessellage::Bereit); } }
        z().borrow_mut().key_art = s.art; d.set_key_pin(s.pin); d.set_key_art(key_art(s.art));
    });
}
fn key_art(a: SchluesselArt) -> Schluesselart { match a { SchluesselArt::Keiner => Schluesselart::Keiner, SchluesselArt::Finger => Schluesselart::Finger, SchluesselArt::FingerLeer => Schluesselart::FingerLeer, SchluesselArt::Pin => Schluesselart::Pin, SchluesselArt::Beruehren => Schluesselart::Beruehren, SchluesselArt::Ungeeignet => Schluesselart::Ungeeignet, SchluesselArt::Mehrere => Schluesselart::Mehrere } }
fn finger_holen(w: &Weak<Haupt>) {
    dienst::frage(w, Anfrage::FingerStatus, |h, a| if let Antwort::Finger(f) = a { let d = h.global::<D>(); if !d.get_finger_offen() { d.set_finger_da(f.sensor || finger_gilt(&d)) } });
}
fn finger_gilt(d: &D) -> bool { z().borrow().finger_fuer.as_deref() == Some(d.get_benutzer().as_str()) }
fn finger_zeigen(h: &Haupt) { let (d, t) = (h.global::<D>(), h.global::<Texte>()); d.set_finger_gilt(finger_gilt(&d)); d.set_finger_namen(texte((0..FINGER.len()).map(|i| t.invoke_finger(i as i32)))); }
/// Einlernen abbrechen, Eingelerntes löschen und zurück zur Wahl
fn finger_verwerfen(h: &Haupt) {
    let d = h.global::<D>(); let weg = { let zu = z(); let mut b = zu.borrow_mut(); b.finger_lauf += 1; b.finger_fuer.take().is_some() } || d.get_finger_lage() == Fingerlage::Laeuft;
    d.set_finger_lage(Fingerlage::Wahl); d.set_finger_nr(0); finger_zeigen(h);
    if weg { dienst::frage(&h.as_weak(), Anfrage::FingerVerwerfen, |_, _| {}); }
}
fn finger_einlernen(h: &Haupt) {
    let (d, t) = (h.global::<D>(), h.global::<Texte>()); let benutzer = d.get_benutzer().to_string(); let Some(f) = FINGER.get(d.get_finger_wahl() as usize) else { return };
    let lauf = { let zu = z(); let mut b = zu.borrow_mut(); b.finger_lauf += 1; b.finger_fuer = None; b.finger_lauf };
    d.set_finger_nr(0); d.set_finger_hinweis(t.invoke_finger_hinweis(0, 0)); d.set_finger_lage(Fingerlage::Laeuft); freigabe(h);
    dienst::frage(&h.as_weak(), Anfrage::FingerEinlernen { benutzer: benutzer.clone(), finger: (*f).into() }, move |h, a| {
        if z().borrow().finger_lauf != lauf { return }
        let (d, t) = (h.global::<D>(), h.global::<Texte>());
        match a {
            Antwort::FingerFortschritt { nr, von, hinweis } => { if von > 0 { d.set_finger_von(von.into()); } d.set_finger_nr(nr.into());
                d.set_finger_hinweis(t.invoke_finger_hinweis(match hinweis { FingerHinweis::Bereit => 0, FingerHinweis::Gut => 1, FingerHinweis::Nochmal => 2, FingerHinweis::ZuKurz => 3, FingerHinweis::Mitte => 4, FingerHinweis::Abheben => 5 }, nr.into())) }
            Antwort::Gut => { z().borrow_mut().finger_fuer = Some(benutzer.clone()); d.set_finger_lage(Fingerlage::Fertig); finger_zeigen(h); freigabe(h) }
            Antwort::Fehler { kennung, .. } => { d.set_finger_fehler(t.invoke_finger_fehler(match kennung { Kennung::KeinSensor => 1, Kennung::FingerBekannt => 2, _ => 3 })); d.set_finger_lage(Fingerlage::Fehler); freigabe(h) }
            _ => {}
        }
    });
}
/// Nach Konto und Fingerabdruck: ohne Verschlüsselung gibt es keine Seite für den Sicherheitsschlüssel
fn nach_konto(h: &Haupt) { let d = h.global::<D>(); d.set_finger_offen(false); if d.get_verschluesseln() { seite(h, 4) } else { z().borrow_mut().key_passwort = None; seite(h, 5) } }
fn finger_oeffnen(h: &Haupt) {
    let d = h.global::<D>();
    if !finger_gilt(&d) { finger_verwerfen(h) }
    d.set_finger_offen(true); seite(h, 3);
}
fn wiederholen(w: &Weak<Haupt>) {
    let uhr = Box::leak(Box::new(slint::Timer::default())); let w = w.clone(); let mut n = 0u32;
    netz_holen(&w);
    uhr.start(slint::TimerMode::Repeated, Duration::from_secs(2), move || {
        let Some(h) = w.upgrade() else { return }; let d = h.global::<D>(); n += 1;
        match d.get_seite() {
            0 | 1 if !d.get_funk_laeuft() => netz_holen(&w),
            4 if !matches!(d.get_key_lage(), Schluessellage::PinPruefen | Schluessellage::Wartet) => schluessel_holen(&w),
            6 => laufzeit(&h),
            2 | 3 | 5 if n.is_multiple_of(5) => netz_holen(&w),
            3 if !d.get_finger_offen() => finger_holen(&w),
            _ => {}
        }
        if d.get_seite() == 2 && n.is_multiple_of(3) { erkennen(&h) }
    });
}

fn zahl(v: f64, h: &Haupt) -> String {
    let t = if v < 10.0 && (v - v.round()).abs() > 0.04 { format!("{v:.1}") } else { format!("{v:.0}") };
    let l = SPRACHEN.get(h.global::<D>().get_sprache() as usize).map_or("", |s| s.locale);
    if l.ends_with("CH") || l.starts_with("en") { t } else { t.replace('.', ",") }
}
fn groesse(b: u64, h: &Haupt) -> String { let g = b as f64 / 1e9; let tb = g >= 999.5; format!("{}\u{a0}{}", zahl(if tb { g / 1000.0 } else { g }, h), h.global::<Texte>().invoke_einheit(tb)) }

fn hardware_zeigen(h: &Haupt) {
    let (d, t, zu) = (h.global::<D>(), h.global::<Texte>(), z()); let b = zu.borrow(); let hw = &b.hw;
    if hw.prozessor.is_empty() { return }
    d.set_cpu(hw.prozessor.as_str().into()); d.set_cpu_info(t.invoke_cpu_info(hw.x3d));
    d.set_gpu(hw.grafik.as_str().into()); d.set_gpu_info(t.invoke_gpu_info(match hw.nvidia { Nvidia::Keine => 0, Nvidia::Aktuell => 1, Nvidia::Alt => 2 }));
    d.set_ram(format!("{}\u{a0}{}", hw.ram_gb, t.invoke_einheit(false)).into()); d.set_ram_info(t.invoke_ram_info(hw.swap_gb as i32));
    let sb = sb_nr(hw.secureboot); d.set_boot(t.invoke_boot(sb)); d.set_boot_info(t.invoke_boot_info(sb));
    d.set_sb_text(t.invoke_sb_text(sb, hw.nvidia == Nvidia::Aktuell || hw.x3d));
    let mut nvme = 0;
    d.set_platten(liste(hw.laufwerke.iter().map(|l| {
        let art = match l.art { LaufwerkArt::Nvme | LaufwerkArt::Ssd => { nvme += 1; i32::from(nvme > 1) } LaufwerkArt::Festplatte => 2, LaufwerkArt::Usb => 3, LaufwerkArt::Extern => 4 };
        let typ = match l.art { LaufwerkArt::Nvme => "NVMe", LaufwerkArt::Ssd => "SSD", LaufwerkArt::Festplatte => "HDD", LaufwerkArt::Usb | LaufwerkArt::Extern => "USB" };
        let systeme: Vec<Fund> = l.inhalt.iter().map(|s| Fund { art: bild_nr(s.art, &s.name), name: if s.art == SystemArt::Start { t.invoke_startdateien(s.name.as_str().into()) } else if s.name.is_empty() { t.invoke_verschluesselt() } else if s.verschluesselt { t.invoke_system_zu(s.name.as_str().into()) } else { s.name.as_str().into() } }).collect();
        let namen = systeme.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
        let leer = l.inhalt.is_empty() && l.belegt.unwrap_or(0) == 0;
        let inhalt = if leer { t.invoke_leer() } else { t.invoke_daten() };
        let info = match l.sperre { Some(s) => t.invoke_sperre(match s { Sperre::Installationsmedium => 1, Sperre::ZuKlein => 2, Sperre::Schreibgeschuetzt => 3, Sperre::InGebrauch => 4 }), None => format!("{typ}, {inhalt}").into() };
        let ganz = groesse(l.bytes, h);
        // Baugleiche Laufwerke sind nur an der Seriennummer zu unterscheiden, sie steht auch auf dem Etikett
        let doppelt = !l.serie.is_empty() && hw.laufwerke.iter().filter(|x| x.modell == l.modell && x.bytes == l.bytes).count() > 1;
        // Haben sie auch dieselbe Seriennummer oder gar keine, bleibt der Name des Geräts (sda, sdb)
        let gleich = hw.laufwerke.iter().filter(|x| x.modell == l.modell && x.bytes == l.bytes && x.serie == l.serie).count() > 1;
        let modell = if gleich { format!("{} ({})", l.modell, l.pfad.trim_start_matches("/dev/")) } else if doppelt { format!("{} (S/N {})", l.modell, l.serie.chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { l.modell.clone() };
        let belegt = if l.sperre.is_some() { t.invoke_nicht_waehlbar() } else { match l.belegt { Some(x) => t.invoke_belegt(groesse(x, h).into(), ganz.clone().into()), None => t.invoke_gross(ganz.clone().into()) } };
        let gb = l.belegt.filter(|x| *x > 500_000_000).map(|x| t.invoke_gb_daten(groesse(x, h).into()));
        let warnung = if leer { SharedString::new() } else { let mut was: Vec<&str> = systeme.iter().map(|f| f.name.as_str()).collect(); was.extend(gb.as_ref().map(|g| g.as_str())); t.invoke_loeschen(was.join(", ").into(), modell.as_str().into()) };
        let mut weg = systeme.clone(); if !leer && (gb.is_some() || systeme.is_empty()) { weg.push(Fund { art: 6, name: gb.unwrap_or_else(|| t.invoke_daten()) }) }
        Platte { pfad: l.pfad.as_str().into(), name: { let n = if l.modell.contains("TB") || l.modell.contains("GB") { l.modell.clone() } else { format!("{} {ganz}", l.modell) }; format!("{n}{}", &modell[l.modell.len()..]).trim().into() }, info, belegt, anteil: l.belegt.unwrap_or(0) as f32 / l.bytes.max(1) as f32, art, waehlbar: l.sperre.is_none(), gb: (l.bytes / 1_000_000_000) as i32, warnung, bestaetigung: t.invoke_loeschen_ja(namen.into()), systeme: liste(systeme), weg: liste(weg) }
    }).collect()));
}
/// Logos in `ui/bilder/distro`, in der Reihenfolge von `Systembilder` in bausteine.slint
const LOGOS: [&str; 1] = ["debian"];
/// Logo des erkannten Systems, sonst der allgemeine Pinguin
fn bild_nr(a: SystemArt, name: &str) -> i32 { match a { SystemArt::Windows => 0, SystemArt::SuisseTux => 1, SystemArt::Linux => linux_bild(name), SystemArt::Mac => 3, SystemArt::Bereich => 4, SystemArt::Start => 5 } }
fn linux_bild(name: &str) -> i32 { distro(name).and_then(|d| LOGOS.iter().position(|l| *l == d.logo)).map_or(2, |i| i as i32 + 10) }
fn sb_nr(s: SecureBoot) -> i32 { match s { SecureBoot::KeinUefi => 0, SecureBoot::Aus => 1, SecureBoot::Einrichtbar => 2, SecureBoot::Aktiv => 3 } }

fn netz_zeigen(h: &Haupt) {
    let (d, zu) = (h.global::<D>(), z()); let b = zu.borrow(); let n = &b.netz;
    d.set_netz(if n.online { if n.kabel { Netzlage::Kabel } else { Netzlage::Funk } } else if n.wlan_geraet || n.kabel { Netzlage::Getrennt } else { Netzlage::KeinGeraet });
    d.set_netz_name(if n.kabel { h.global::<Texte>().invoke_kabel() } else { n.verbindung.as_str().into() });
    d.set_funknetze(liste(n.wlans.iter().map(|w| Funknetz { ssid: w.ssid.as_str().into(), staerke: w.staerke.into(), gesichert: w.gesichert, verbunden: w.verbunden, firma: w.firma }).collect()));
}
fn mangel(r: Result<(), Mangel>) -> i32 { match r { Ok(()) => 0, Err(Mangel::Leer) => 1, Err(Mangel::ZuKurz) => 2, Err(Mangel::ZuLang) => 3, Err(Mangel::Zeichen) => 4, Err(Mangel::Vergeben) => 5, Err(Mangel::NurAscii) => 6 } }
/// Prüft das Konto und zeigt Mängel erst, wenn schon etwas getippt wurde. Der Dienst prüft später alles nochmals selbst.
fn konto_pruefen(h: &Haupt) -> bool {
    let (d, t) = (h.global::<D>(), h.global::<Texte>());
    let (n, u, r, p, p2) = (mangel(pruefe_anzeigename(&d.get_name())), mangel(pruefe_benutzer(&d.get_benutzer())), mangel(pruefe_rechner(&d.get_rechner())), d.get_pw1(), d.get_pw2());
    d.set_fehler_name(t.invoke_mangel_anzeige(n)); d.set_fehler_benutzer(t.invoke_mangel_name(u)); d.set_fehler_rechner(t.invoke_mangel_name(r));
    let pw = mangel(pruefe_passwort(&p)); let g = i32::from(passwort_guete(&p));
    d.set_fehler_pw1(if pw == 2 && p.chars().count() < 4 { "".into() } else { t.invoke_mangel_pw(pw) }); d.set_guete(g); d.set_guete_text(t.invoke_guete(g));
    let gleich = p == p2; d.set_fehler_pw2(if !gleich && !p2.is_empty() && !p.starts_with(p2.as_str()) { t.invoke_mangel_pw(7) } else { "".into() });
    let (mut lw_ok, mut f1, mut f2) = (true, 0, 0);
    if d.get_verschluesseln() {
        if d.get_gleiches() { let m = mangel(pruefe_laufwerkpasswort(&p)); lw_ok = m == 0; if m == 6 { f1 = 6 } }
        else { let (a, b) = (d.get_lw1(), d.get_lw2()); let m = mangel(pruefe_laufwerkpasswort(&a)); lw_ok = m == 0 && a == b; f1 = m; if !b.is_empty() && !a.starts_with(b.as_str()) { f2 = 7 } }
    }
    d.set_fehler_lw1(t.invoke_mangel_pw(f1)); d.set_fehler_lw2(t.invoke_mangel_pw(f2));
    n == 0 && u == 0 && r == 0 && pw == 0 && gleich && lw_ok
}
fn laufwerk_passwort(d: &D) -> Option<Geheim> { d.get_verschluesseln().then(|| Geheim::neu(if d.get_gleiches() { d.get_pw1() } else { d.get_lw1() }.as_str())) }
fn key_gilt(d: &D) -> bool { let zu = z(); let b = zu.borrow(); b.key_passwort.is_some() && b.key_passwort == laufwerk_passwort(d) }

fn freigabe(h: &Haupt) {
    let d = h.global::<D>(); let zu = z();
    let frei = match d.get_seite() {
        0 => { let b = zu.borrow(); !b.hw.prozessor.is_empty() && b.hw.secureboot != SecureBoot::KeinUefi }
        1 => zu.borrow().netz.online,
        2 => usize::try_from(d.get_platte()).ok().and_then(|i| zu.borrow().hw.laufwerke.get(i).map(|l| l.sperre.is_none())).unwrap_or(false),
        3 if d.get_finger_offen() => matches!(d.get_finger_lage(), Fingerlage::Wahl | Fingerlage::Fertig),
        3 => { d.set_finger_gilt(finger_gilt(&d)); konto_pruefen(h) }
        4 => d.get_key_lage() == Schluessellage::Fertig,
        5 => zu.borrow().netz.online,
        _ => false,
    };
    d.set_weiter_frei(frei);
}
fn seite(h: &Haupt, n: i32) {
    let d = h.global::<D>(); d.set_seite(n);
    if n == 4 { if !key_gilt(&d) { z().borrow_mut().key_passwort = None; d.set_key_lage(Schluessellage::Bereit); d.set_key_fehler("".into()); } #[cfg(not(feature = "beispiel"))] { schluessel_holen(&h.as_weak()); if let Some(passwort) = laufwerk_passwort(&d).filter(|_| !key_gilt(&d)) { dienst::frage(&h.as_weak(), Anfrage::SchluesselVorbereiten { passwort }, |_, _| {}) } } }
    if n == 5 { d.set_bestaetigt(false); d.set_hinweise_offen(false); hinweise(&d); uebersicht(h); }
    freigabe(h);
}
/// Text der Hinweise in der gewählten Sprache. Wechselt sie, muss neu zugestimmt werden: Was jemand nicht gelesen hat, gilt nicht als angenommen
fn hinweise(d: &D) {
    let s = SPRACHEN[d.get_sprache() as usize].locale; let titel = herkunft::titel(s); if d.get_hinweise_titel() == titel { return }
    d.set_hinweise_ja(false); d.set_hinweise_titel(titel.into()); d.set_hinweise(liste(herkunft::hinweise(s).iter().map(|a| Abschnitt { titel: a.titel.into(), text: a.text.into() }).collect()));
}
fn dateisystem(d: &D) -> Dateisystem { if d.get_dateisystem() == 1 { Dateisystem::Ext4 } else { Dateisystem::Btrfs } }
fn uebersicht(h: &Haupt) {
    let (d, t, zu) = (h.global::<D>(), h.global::<Texte>(), z()); let b = zu.borrow();
    if let Some(l) = usize::try_from(d.get_platte()).ok().and_then(|i| d.get_platten().row_data(i)) { d.set_ue_platte(format!("{}, {}", l.name, if dateisystem(&d) == Dateisystem::Btrfs { "Btrfs" } else { "ext4" }).into()) }
    // Nur was nachher wirklich im Bootmenü steht: nicht das Laufwerk, das gleich gelöscht wird. Bei Btrfs ist das Menü sichtbar, da braucht es den Hinweis nicht
    let ziel = usize::try_from(d.get_platte()).ok().and_then(|i| b.hw.laufwerke.get(i)).map_or("", |l| l.pfad.as_str());
    let andere: Vec<Anderes> = if dateisystem(&d) == Dateisystem::Ext4 { b.hw.andere.iter().filter(|a| a.laufwerk != ziel).cloned().collect() } else { vec![] };
    d.set_andere(liste(eindeutig(&andere, t.invoke_system_ohne_namen().as_str()).into_iter().zip(&andere).map(|(n, a)| Fund { art: bild_nr(a.art, &a.name), name: if andere.len() == 1 { n.replace(' ', "\u{a0}").into() } else { n.into() } }).collect()));
    d.set_ue_konto(t.invoke_konto(d.get_name(), d.get_benutzer(), d.get_rechner()));
    d.set_ue_region(region(SPRACHEN.get(d.get_sprache() as usize).map_or("", |s| s.name), &d.get_zone()).into());
    d.set_ue_schutz(t.invoke_schutz(d.get_verschluesseln(), !d.get_gleiches()));
    let art = match b.key_art { SchluesselArt::Finger => 1, SchluesselArt::Pin => 2, _ => 3 };
    d.set_ue_schluessel(t.invoke_schluessel(if d.get_verschluesseln() && b.key_passwort.is_some() { art } else { 0 }));
    d.set_ue_anmeldung(t.invoke_anmeldung(if b.finger_fuer.as_deref() == Some(d.get_benutzer().as_str()) { 2 } else { i32::from(d.get_autologin()) }));
    d.set_sb_text(t.invoke_sb_text(sb_nr(b.hw.secureboot), b.hw.nvidia == Nvidia::Aktuell || b.hw.x3d));
}
fn phasen(h: &Haupt) {
    let (d, t, zu) = (h.global::<D>(), h.global::<Texte>(), z()); let b = zu.borrow(); let key = b.key_passwort.is_some();
    d.set_phasen(liste((0..7).map(|i| { let stand = match b.ende { Some(true) => 2, Some(false) if i == b.schritt => 3, _ if i < b.schritt => 2, None if i == b.schritt => 1, _ => 0 };
        Phase { name: t.invoke_schritt(i as i32, key), zusatz: b.zusatz[i].as_str().into(), stand } }).collect()));
    d.set_lauf_titel(match b.ende { Some(true) => "".into(), Some(false) => t.invoke_angehalten(), None => t.invoke_lauf(b.schritt as i32) });
}
/// Restzeit aus dem bisherigen Verlauf; erst ab 8 % aussagekräftig
fn laufzeit(h: &Haupt) {
    let (d, zu) = (h.global::<D>(), z()); let b = zu.borrow();
    if let (Some(s), None) = (b.beginn, b.ende) { let p = f64::from(d.get_prozent()); if p >= 8.0 { let m = s.elapsed().as_secs_f64() * (100.0 - p) / p / 60.0; d.set_lauf_zusatz(h.global::<Texte>().invoke_rest(m.ceil() as i32)); } }
}

fn benutzer_vorschlag(name: &str) -> String {
    let mut a = String::new();
    for c in name.split_whitespace().next().unwrap_or("").chars().flat_map(char::to_lowercase) {
        match c { 'ä' => a.push_str("ae"), 'ö' => a.push_str("oe"), 'ü' => a.push_str("ue"), 'é' | 'è' | 'ê' | 'ë' => a.push('e'), 'à' | 'â' | 'á' => a.push('a'), 'ç' => a.push('c'), 'î' | 'ï' | 'í' => a.push('i'), 'ô' | 'ó' => a.push('o'), 'û' | 'ù' | 'ú' => a.push('u'), 'ß' => a.push_str("ss"), c if c.is_ascii_alphanumeric() || c == '-' => a.push(c), _ => {} }
    }
    a.trim_matches(|c: char| c == '-' || c.is_ascii_digit()).chars().take(24).collect()
}

fn rueckrufe(h: &Haupt) {
    let d = h.global::<D>(); let w = h.as_weak();
    macro_rules! ruf { ($set:ident, |$h:ident $(, $a:ident)*| $b:expr) => {{ let w = w.clone(); d.$set(move |$($a),*| { if let Some($h) = w.upgrade() { $b } }); }} }
    ruf!(on_sprache_neu, |h, i| sprache_setzen(&h, i as usize));
    ruf!(on_tastatur_neu, |_h, i| if let Some(t) = TASTATUREN.get(i as usize) { fenster::tastatur(t) });
    ruf!(on_zone_suchen, |h, t| zonen_zeigen(&h, &t));
    ruf!(on_zone_neu, |h, t| { let zu = z(); let gef = { let b = zu.borrow(); b.zonen.iter().find(|x| zone_text(&h, x) == t.as_str()).cloned() };
        if let Some(n) = gef { let mut b = zu.borrow_mut(); b.zone = n; b.zone_von_hand = true; h.global::<D>().set_zone(t); } zonen_zeigen(&h, ""); });
    ruf!(on_platte_neu, |h, _i| { h.global::<D>().set_bestaetigt(false); freigabe(&h) });
    ruf!(on_dateisystem_neu, |h| { h.global::<D>().set_bestaetigt(false); uebersicht(&h) });
    ruf!(on_platten_suchen, |h| erkennen(&h));
    ruf!(on_netz_neu, |h| { h.global::<D>().set_netz(Netzlage::Suche); netz_holen(&h.as_weak()) });
    ruf!(on_name_neu, |h| { let d = h.global::<D>(); let zu = z(); let v = benutzer_vorschlag(&d.get_name());
        if !zu.borrow().benutzer_von_hand { d.set_benutzer(v.as_str().into()); }
        if !zu.borrow().rechner_von_hand { d.set_rechner(if v.is_empty() { "".into() } else { format!("{v}-pc").into() }); } freigabe(&h) });
    ruf!(on_benutzer_neu, |h| { let leer = h.global::<D>().get_benutzer().is_empty(); z().borrow_mut().benutzer_von_hand = !leer; freigabe(&h) });
    ruf!(on_konto_neu, |h| { let d = h.global::<D>(); let v = format!("{}-pc", benutzer_vorschlag(&d.get_name())); z().borrow_mut().rechner_von_hand = !d.get_rechner().is_empty() && d.get_rechner() != v.as_str(); freigabe(&h) });
    ruf!(on_weiter, |h| { let d = h.global::<D>(); if !d.get_weiter_frei() { return } match d.get_seite() {
        3 if !d.get_finger_offen() && d.get_finger_da() => finger_oeffnen(&h), 3 if d.get_finger_offen() && d.get_finger_lage() == Fingerlage::Wahl && d.get_finger_mit() => finger_einlernen(&h), 3 => nach_konto(&h), 5 => installieren(&h), n @ 0..=4 => seite(&h, n + 1), _ => {} } });
    ruf!(on_zurueck, |h| { let d = h.global::<D>(); match d.get_seite() {
        3 if d.get_finger_offen() => { if d.get_finger_lage() == Fingerlage::Laeuft { finger_verwerfen(&h) } else { d.set_finger_offen(false) } seite(&h, 3) }
        n @ 4..=5 if n == 4 || !d.get_verschluesseln() => if d.get_finger_da() { finger_oeffnen(&h) } else { seite(&h, 3) }, n @ 1..=5 => seite(&h, n - 1), _ => {} } });
    ruf!(on_key_ohne, |h| { let d = h.global::<D>(); z().borrow_mut().key_passwort = None; d.set_key_lage(Schluessellage::Bereit); d.set_pin("".into()); seite(&h, 5) });
    ruf!(on_finger_ohne, |h| { h.global::<D>().set_finger_mit(false); finger_verwerfen(&h); nach_konto(&h) });
    ruf!(on_finger_einlernen, |h| finger_einlernen(&h));
    ruf!(on_finger_wahl_neu, |h| freigabe(&h));
    ruf!(on_key_einrichten, |h| key_einrichten(&h));
    ruf!(on_funk_verbinden, |h| funk_verbinden(&h));
    ruf!(on_ausschalten, |h| dienst::frage(&h.as_weak(), Anfrage::Ausschalten, |_, _| {}));
    ruf!(on_neustart, |h| dienst::frage(&h.as_weak(), Anfrage::Neustart, |_, _| {}));
}
fn funk_verbinden(h: &Haupt) {
    let d = h.global::<D>(); let Some(n) = usize::try_from(d.get_funk_wahl()).ok().and_then(|i| d.get_funknetze().row_data(i)) else { return };
    d.set_funk_laeuft(true); d.set_funk_fehler("".into());
    dienst::frage(&h.as_weak(), Anfrage::WlanVerbinden { ssid: n.ssid.into(), passwort: Geheim::neu(d.get_funk_passwort().as_str()) }, |h, a| {
        let d = h.global::<D>();
        match a { Antwort::Gut => { d.set_funk_laeuft(false); d.set_funk_wahl(-1); d.set_funk_passwort("".into()); netz_holen(&h.as_weak()) }
            Antwort::Fehler { kennung, .. } => { d.set_funk_laeuft(false); d.set_funk_fehler(h.global::<Texte>().invoke_funk_fehler(kennung == Kennung::WlanPasswort)) } _ => {} }
    });
}
fn key_einrichten(h: &Haupt) {
    let d = h.global::<D>(); let Some(pw) = laufwerk_passwort(&d) else { return };
    d.set_key_lage(Schluessellage::PinPruefen); d.set_key_fehler("".into());
    z().borrow_mut().pin_rest = -1;
    let pin = Geheim::neu(d.get_pin().as_str()); let merk = pw.clone();
    dienst::frage(&h.as_weak(), Anfrage::SchluesselEinrichten { passwort: pw, pin }, move |h, a| {
        let (d, t) = (h.global::<D>(), h.global::<Texte>());
        match a {
            Antwort::Schluessel(s) => z().borrow_mut().pin_rest = s.versuche.map_or(-1, i32::from),
            Antwort::SchluesselWartet => d.set_key_lage(Schluessellage::Wartet),
            Antwort::Gut => { z().borrow_mut().key_passwort = Some(merk.clone()); d.set_pin("".into()); d.set_key_lage(Schluessellage::Fertig); freigabe(h) }
            Antwort::Fehler { kennung, .. } => { d.set_pin("".into()); d.set_key_lage(Schluessellage::Fehler);
                let rest = z().borrow().pin_rest;
                d.set_key_fehler(t.invoke_key_fehler(match kennung { Kennung::PinFalsch if rest == 0 => 7, Kennung::PinFalsch => 1, Kennung::SchluesselAbgelehnt => 2, Kennung::KeinSchluessel => 3, Kennung::SchluesselUngeeignet => 4, Kennung::PinGesperrt => 6, _ => 5 }, rest)) }
            _ => {}
        }
    });
}
fn installieren(h: &Haupt) {
    let d = h.global::<D>(); if !d.get_bestaetigt() || !d.get_hinweise_ja() { return }
    let zu = z();
    let auftrag = { let b = zu.borrow(); let Some(l) = usize::try_from(d.get_platte()).ok().and_then(|i| b.hw.laufwerke.get(i)) else { return };
        Auftrag { laufwerk: l.pfad.clone(), serie: l.serie.clone(), ort: l.ort.clone(), bytes: l.bytes, dateisystem: dateisystem(&d), laufwerk_passwort: laufwerk_passwort(&d), schluessel: key_gilt(&d),
            anzeigename: d.get_name().trim().into(), benutzer: d.get_benutzer().into(), passwort: Geheim::neu(d.get_pw1().as_str()), autologin: d.get_autologin() || finger_gilt(&d), finger: finger_gilt(&d), rechner: d.get_rechner().into(),
            sprache: SPRACHEN[d.get_sprache() as usize].locale.into(), tastatur: TASTATUREN[d.get_tastatur() as usize].id.into(), zeitzone: b.zone.clone(), metrisch: d.get_masse() == 0, hinweise: herkunft::fassung() } };
    { let mut b = zu.borrow_mut(); b.beginn = Some(Instant::now()); b.schritt = 0; b.ende = None; b.zusatz = Default::default(); }
    d.set_pw1("".into()); d.set_pw2("".into()); d.set_lw1("".into()); d.set_lw2("".into()); d.set_pin("".into());
    d.set_lauf(Lauf::Laeuft); d.set_prozent(0); seite(h, 6); phasen(h);
    let zeilen: Rc<VecModel<SharedString>> = Rc::default(); d.set_zeilen(zeilen.into());
    dienst::frage(&h.as_weak(), Anfrage::Installieren(Box::new(auftrag)), |h, a| {
        let (d, t, zu) = (h.global::<D>(), h.global::<Texte>(), z());
        match a {
            Antwort::Schritt(s) => { zu.borrow_mut().schritt = s.nr(); phasen(h) }
            Antwort::Fortschritt { promille, zusatz } => { d.set_prozent(i32::from(promille) / 10); let mut b = zu.borrow_mut(); let i = b.schritt; if b.zusatz[i] != zusatz { b.zusatz[i] = zusatz; drop(b); phasen(h) } }
            Antwort::Zeile(s) => protokoll_zeile(&d, s),
            Antwort::NetzWarten(w) => d.set_netz_warten(w),
            // Leerschlag in der Mitte: so liest und tippt es sich leichter
            Antwort::Freigabe(c) => { d.set_freigabe_nochmals(z().borrow().hw.nvidia == Nvidia::Aktuell); d.set_freigabe_code(vierer(c.lesen()).into()) }
            Antwort::Gut => { let min = { let mut b = zu.borrow_mut(); b.ende = Some(true); b.beginn.map_or(0, |s| s.elapsed().as_secs().div_ceil(60)) }; d.set_prozent(100); d.set_lauf(Lauf::Fertig); phasen(h); d.set_lauf_zusatz(t.invoke_fertig(min as i32)); neustart_zaehlen(h) }
            Antwort::Fehler { kennung, text } => { zu.borrow_mut().ende = Some(false); d.set_lauf(Lauf::Fehler); protokoll_zeile(&d, text);
                d.set_lauf_fehler(t.invoke_lauf_fehler(match kennung { Kennung::KeinNetz => 1, Kennung::Laufwerk => 2, _ => 3 })); d.set_lauf_zusatz("".into()); phasen(h) }
            _ => {}
        }
    });
}
/// Die letzten 2000 Zeilen genügen für die Anzeige; das ganze Protokoll liegt beim Dienst
fn protokoll_zeile(d: &D, s: String) {
    if let Some(m) = d.get_zeilen().as_any().downcast_ref::<VecModel<SharedString>>() { if m.row_count() >= 2000 { let v: VecDeque<_> = m.iter().skip(500).collect(); m.set_vec(Vec::from(v)); } m.push(s.into()); }
}
/// „12345678“ → „1234 5678“
fn vierer(c: &str) -> String { match c.split_at_checked(4) { Some((a, b)) if !b.is_empty() => format!("{a} {b}"), _ => c.into() } }
fn neustart_zaehlen(h: &Haupt) {
    // Mit Code gibt es etwas abzuschreiben: Dann startet nichts von selbst
    if !h.global::<D>().get_freigabe_code().is_empty() { return }
    let uhr = Box::leak(Box::new(slint::Timer::default())); let w = h.as_weak(); let mehr = h.global::<D>().get_andere().row_count() > 0; h.global::<D>().set_neustart_in(if mehr { 120 } else { 60 }); // mit dem Esc-Hinweis gibt es etwas zu lesen
    uhr.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || { let Some(h) = w.upgrade() else { return }; let d = h.global::<D>(); let n = d.get_neustart_in(); if d.get_einzelheiten() || n < 0 { d.set_neustart_in(-1); return } d.set_neustart_in(n - 1); if n == 1 { d.invoke_neustart(); } });
}

#[cfg(feature = "beispiel")]
mod beispiel {
    use super::*;
    pub fn fuellen(h: &Haupt) {
        let gb = 1_000_000_000u64; let d = h.global::<D>();
        let s = |art, n: &str, verschluesselt| System { art, name: n.into(), verschluesselt };
        z().borrow_mut().hw = Hardware { prozessor: "Ryzen 9 9900X3D".into(), x3d: true, grafik: "GeForce RTX 5080".into(), nvidia: Nvidia::Aktuell, ram_gb: 32, swap_gb: 8, secureboot: SecureBoot::Einrichtbar, laufwerke: vec![
            Laufwerk { pfad: "/dev/nvme0n1".into(), modell: "Samsung SSD 990 PRO 2TB".into(), bytes: 2000 * gb, belegt: Some(412 * gb), art: LaufwerkArt::Nvme, inhalt: vec![s(SystemArt::Windows, "Windows 11", false), s(SystemArt::Linux, "Linux Mint 27", false)], ..Default::default() },
            Laufwerk { pfad: "/dev/nvme1n1".into(), modell: "WD Black SN850X 4TB".into(), bytes: 4000 * gb, belegt: None, art: LaufwerkArt::Nvme, inhalt: vec![s(SystemArt::SuisseTux, "SuisseTux", true)], ..Default::default() },
            Laufwerk { pfad: "/dev/sda".into(), modell: "USB-Stick".into(), bytes: 32 * gb, belegt: Some(3 * gb), art: LaufwerkArt::Usb, sperre: Some(Sperre::Installationsmedium), ..Default::default() }], ..Default::default() };
        // SYSTEME=1: Laufwerke mit verschiedenen erkannten Systemen
        if std::env::var_os("SYSTEME").is_some() { let l = |n: &str, tb: u64, belegt: Option<u64>, art, inhalt| Laufwerk { pfad: format!("/dev/{n}"), modell: n.into(), bytes: tb * 1000 * gb, belegt: belegt.map(|x| x * gb), art, inhalt, ..Default::default() };
            z().borrow_mut().hw.laufwerke = vec![l("Samsung SSD 990 PRO 2TB", 2, None, LaufwerkArt::Nvme, vec![s(SystemArt::SuisseTux, "SuisseTux", true), s(SystemArt::Start, "Debian", false)]), l("WD Black SN850X 4TB", 4, None, LaufwerkArt::Nvme, vec![s(SystemArt::Windows, "Windows 11", true), s(SystemArt::Linux, "Linux Mint 27", true)]),
                l("Crucial T705", 1, None, LaufwerkArt::Nvme, vec![s(SystemArt::Linux, "Fedora Linux 44", true)]), l("Sabrent Rocket", 4, Some(900), LaufwerkArt::Nvme, vec![s(SystemArt::Windows, "Windows 11", false), s(SystemArt::Linux, "Linux Mint 27 Cinnamon", true), s(SystemArt::Linux, "openSUSE Tumbleweed", true), s(SystemArt::Start, "Debian", false)]), l("Kingston KC3000", 2, Some(318), LaufwerkArt::Ssd, vec![s(SystemArt::Linux, "openSUSE Tumbleweed", false), s(SystemArt::Linux, "Ubuntu 26.04 LTS", false)]), l("Seagate IronWolf", 8, None, LaufwerkArt::Festplatte, vec![s(SystemArt::Linux, "CachyOS", true), s(SystemArt::Linux, "Manjaro", true), s(SystemArt::Linux, "Zorin OS 18", true)]),
                l("Lexar NM790", 4, None, LaufwerkArt::Ssd, vec![s(SystemArt::Linux, "Arch Linux", true), s(SystemArt::Linux, "NixOS", true), s(SystemArt::Linux, "Pop!_OS 24.04 LTS", false)]), l("Toshiba Canvio", 2, Some(40), LaufwerkArt::Extern, vec![s(SystemArt::Linux, "Debian GNU/Linux 13", false), s(SystemArt::Linux, "elementary OS 8", false), s(SystemArt::Linux, "EndeavourOS", false)]), l("Intenso", 1, None, LaufwerkArt::Usb, vec![s(SystemArt::Bereich, "", true)])]; }
        // ANDERE=0…6: so viele andere Systeme, FS=ext4: anderes Dateisystem
        let a = |n: &str, art, m: &str, g: &str| Anderes { name: n.into(), art, laufwerk: g.into(), modell: m.into(), bitlocker: false };
        let alle = [a("Windows 11", SystemArt::Windows, "Kingston KC3000", "/dev/sdb"), a("Linux Mint 27", SystemArt::Linux, "Samsung 990 Pro", "/dev/sdc"), a("Linux Mint 27", SystemArt::Linux, "WD Blue SN580", "/dev/sdd"), a("Fedora Linux 44", SystemArt::Linux, "Crucial T705", "/dev/sde"), a("", SystemArt::Bereich, "Seagate IronWolf", "/dev/sdf"), a("Debian", SystemArt::Linux, "Lexar NM790", "/dev/sdg")];
        z().borrow_mut().hw.andere = alle[..std::env::var("ANDERE").ok().and_then(|n| n.parse().ok()).unwrap_or(0).min(6)].to_vec(); if std::env::var("FS").as_deref() == Ok("ext4") { d.set_dateisystem(1) }
        z().borrow_mut().netz = NetzStand { online: true, kabel: true, verbindung: "enp8s0".into(), ..Default::default() };
        d.set_name("Alex Muster".into()); d.set_benutzer("alex".into()); d.set_rechner("alex-pc".into()); d.set_pw1("Kuh-Berg-Mond-".into()); d.set_pw2("Kuh-Berg-Mond-".into());
        let u = |n: &str| std::env::var(n).ok();
        if let Some(n) = u("NETZ") { z().borrow_mut().netz = NetzStand { wlan_geraet: true, wlans: [("Bergblick", 88, true), ("Nachbar 5G", 61, true), ("Gast", 40, false), ("Werkstatt", 18, true), ("Muster AG", 52, true)].map(|(s, st, g)| Wlan { ssid: s.into(), staerke: st, gesichert: g, verbunden: false, firma: s == "Muster AG" }).into(), ..Default::default() }; d.set_funk_wahl(if n == "firma" { 4 } else { 0 }); }
        d.set_platte(0); z().borrow_mut().key_art = SchluesselArt::Finger; d.set_key_art(Schluesselart::Finger); d.set_key_pin(true);
        if let Some(i) = u("SPRACHE").and_then(|s| s.parse().ok()) { d.set_sprache(i); sprache_setzen(h, i as usize); }
        let s: i32 = u("SEITE").and_then(|s| s.parse().ok()).unwrap_or(0); seite(h, s); alles_neu(h);
        match u("KEY").as_deref() { Some("wartet") => d.set_key_lage(Schluessellage::Wartet), Some("fertig") => { z().borrow_mut().key_passwort = laufwerk_passwort(&d); d.set_key_lage(Schluessellage::Fertig) } Some("keiner") => d.set_key_art(Schluesselart::Keiner), Some("fehler") => { d.set_key_lage(Schluessellage::Fehler); d.set_key_fehler(h.global::<Texte>().invoke_key_fehler(1, 7)) } _ => {} }
        d.set_finger_da(true); if let Some(f) = u("FINGER") { d.set_finger_offen(true); d.set_finger_mit(f != "ohne"); if f == "unverschluesselt" { d.set_verschluesseln(false); }
            if f == "laeuft" { d.set_finger_nr(12); d.set_finger_hinweis(h.global::<Texte>().invoke_finger_hinweis(1, 12)); d.set_finger_lage(Fingerlage::Laeuft) }
            if f == "fehler" { d.set_finger_fehler(h.global::<Texte>().invoke_finger_fehler(3)); d.set_finger_lage(Fingerlage::Fehler) }
            if f == "fertig" || f == "konto" { z().borrow_mut().finger_fuer = Some("alex".into()); d.set_finger_lage(Fingerlage::Fertig); d.set_finger_offen(f == "fertig"); finger_zeigen(h) } freigabe(h) }
        if s >= 5 { z().borrow_mut().key_passwort = laufwerk_passwort(&d); uebersicht(h); }
        // HINWEISE=offen: Text am Anfang, ende: bis zum Schluss gelesen, ja: zugestimmt
        match u("HINWEISE").as_deref() { Some("offen") => d.set_hinweise_offen(true), Some("ende") => { d.set_hinweise_ende(true); d.set_hinweise_offen(true) } Some("ja") => { d.set_hinweise_ja(true); d.set_bestaetigt(true) } _ => {} }
        if let Some(i) = u("DIA").and_then(|s| s.parse().ok()) { d.set_dia(i); d.set_dia_fest(true); }
        if s == 6 { { let zu = z(); let mut b = zu.borrow_mut(); b.schritt = 3; b.zusatz = [if d.get_dateisystem() == 1 { "LUKS2, ext4" } else { "LUKS2, Btrfs" }, "312", "NVIDIA 620.57.04", "742 / 1196", "", "", ""].map(Into::into); b.beginn = Some(Instant::now()); b.ende = match u("LAUF").as_deref() { Some("fertig") => Some(true), Some("fehler") => Some(false), _ => None }; }
            d.set_prozent(62); d.set_lauf_zusatz(h.global::<Texte>().invoke_rest(6)); phasen(h);
            if u("LAUF").as_deref() == Some("fertig") { d.set_prozent(100); d.set_lauf(Lauf::Fertig); d.set_lauf_zusatz(h.global::<Texte>().invoke_fertig(14)); d.set_neustart_in(47); if let Some(c) = u("CODE") { d.set_freigabe_code(vierer(&c).into()); d.set_neustart_in(-1); } }
            if u("LAUF").as_deref() == Some("fehler") { d.set_lauf(Lauf::Fehler); d.set_lauf_fehler(h.global::<Texte>().invoke_lauf_fehler(1)); d.set_lauf_zusatz("".into()); } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vorschlag() { for (n, v) in [("Zoë Müller", "zoe"), ("Jürg", "juerg"), ("René X", "rene"), ("  ", ""), ("3PO", "po")] { assert_eq!(benutzer_vorschlag(n), v); assert!(v.is_empty() || pruefe_benutzer(v).is_ok()); } }
    fn zwischen<'a>(t: &'a str, von: &str, bis: &str) -> &'a str { let r = &t[t.find(von).unwrap_or_else(|| panic!("{von} fehlt")) + von.len()..]; &r[..r.find(bis).unwrap()] }
    /// Jedes Logo der Liste ist da, und die Oberfläche hat dieselbe Reihenfolge
    #[test] fn fenster_fuellt_den_bildschirm() {
        let k = |b, h| (fenster::massstab(b, h) * 120.0).round() as i32;
        for (b, h, soll) in [(1920, 1080, 120), (1366, 768, 85), (2560, 1440, 160), (3840, 2160, 240), (5120, 2160, 240), (1024, 768, 63), (3840, 1600, 175), (3000, 2000, 180), (800, 600, 60)] { assert_eq!(k(b, h), soll, "{b}x{h}"); }
    }
    #[test] fn land_nur_einmal() { for (s, z, e) in [("English (United Kingdom)", "United Kingdom, London", "English (United Kingdom), London"), ("Deutsch (Schweiz)", "Schweiz, Zürich", "Deutsch (Schweiz), Zürich"), ("Deutsch (Schweiz)", "Frankreich, Paris", "Deutsch (Schweiz), Frankreich, Paris"), ("English (United States)", "UTC", "English (United States), UTC")] { assert_eq!(region(s, z), e); } }
    #[test] fn logos() {
        let q = zwischen(include_str!("../ui/bausteine.slint"), "logos: [", "]"); let v: Vec<&str> = q.split("bilder/distro/").skip(1).map(|x| x.split(".svg").next().unwrap()).collect(); assert_eq!(v, LOGOS);
        for d in DISTROS { assert!(d.logo.is_empty() || LOGOS.contains(&d.logo), "{}", d.name) } for l in LOGOS { assert!(DISTROS.iter().any(|d| d.logo == l), "{l}") }
        assert_eq!((linux_bild("Linux"), linux_bild("Fedora Linux 44"), linux_bild("Ubuntu 26.04 LTS"), linux_bild("Debian GNU/Linux 13")), (2, 2, 2, 10));
    }
    /// Die Bilderschau zählt und zeigt genau die Bereiche der Einstellungen. Kommt dort einer dazu, fällt es hier auf.
    #[test] fn bereiche() {
        let e = include_str!("../../../einstellungen/src/daten.rs"); let namen = zwischen(e, "pub fn name(self)", "pub fn "); let soll: Vec<&str> = zwischen(e, "pub const BEREICHE", ";\n").split("Seite::").skip(1).map(|s| zwischen(namen, &format!("Self::{} => \"", s.trim_end_matches([',', ' ', ']'])), "\"")).collect();
        let q = include_str!("../ui/diaschau.slint"); let bild = zwischen(q, "component BildEinstellungen", "}]:"); let ist: Vec<&str> = bild.split("{ t: @tr(\"").skip(1).map(|x| x.split('"').next().unwrap()).collect(); assert_eq!(ist, soll);
        let n = soll.len() - 7; let zeile = include_str!("../sprachen/texte.txt").lines().find(|z| z.contains(" Bereiche und eine Suche.")).unwrap();
        for (t, w) in zeile.split('|').zip([["Sieben", "Acht", "Neun", "Zehn", "Elf", "Zwölf"], ["Sept", "Huit", "Neuf", "Dix", "Onze", "Douze"], ["Sette", "Otto", "Nove", "Dieci", "Undici", "Dodici"], ["Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"]]) { assert!(t.starts_with(w[n]), "{t}") } assert!(q.contains(zeile.split('|').next().unwrap()));
    }
}
