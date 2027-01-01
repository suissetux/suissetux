// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Messwerk: misst in eigenen Fäden, damit das Fenster nie wartet. Wird das Fenster nicht mehr gezeichnet (minimiert, Bildschirm gesperrt), steht alles still.
use crate::{anzeige, bild::{self, Bild, Werte}, bus::Bus, distro, firmware, geraete, grafik, ipp, laufwerke, mainboard, modell::{Laufwerk, Seite}, netz, paket, programme, prozessor, smart, speicher, system, usb, vorfuehrung, wurzel::Wurzel};
use std::{sync::{Arc, Condvar, Mutex, MutexGuard, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};

pub enum Meldung { Bild(Arc<Bild>), Bericht(String), /// Die Messung der Antwortzeit ist vorbei, mit oder ohne Ergebnis
    Antwort }
struct Steuer { seite: Seite, gezeichnet: Instant, ende: bool, bericht: bool, antwort: bool, frisch: bool, /// Wie oft „Aktualisieren“ gedrückt wurde
    runde: u64, dunkel: bool, nr: u64 }
struct Geteilt { steuer: Mutex<Steuer>, wecker: Condvar, werte: Mutex<Werte>, w: Wurzel, pause: AtomicBool, senden: Box<dyn Fn(Meldung) + Send + Sync> }
/// So lange ohne ein gezeichnetes Bild, und das Fenster gilt als verdeckt. Sichtbar zeichnet es mindestens jede Sekunde.
const STILL: Duration = Duration::from_millis(3500);
fn sperre<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
#[derive(Clone)]
pub struct Werk(Arc<Geteilt>);
impl Werk {
    /// `senden` bekommt jede Sekunde ein neues Bild
    pub fn starten(w: Wurzel, seite: Seite, dunkel: bool, beispiel: bool, senden: impl Fn(Meldung) + Send + Sync + 'static) -> Self {
        let g = Arc::new(Geteilt { steuer: Mutex::new(Steuer { seite, gezeichnet: Instant::now() + Duration::from_secs(5), ende: false, bericht: false, antwort: false, frisch: false, runde: 0, dunkel, nr: 0 }), wecker: Condvar::new(), werte: Mutex::new(Werte { dunkel, ..Default::default() }), w, pause: AtomicBool::new(false), senden: Box::new(senden) });
        let los = |n: &str, f: fn(&Geteilt)| { let g = g.clone(); let _ = std::thread::Builder::new().name(n.into()).spawn(move || f(&g)); }; if beispiel { los("vorfuehrung", vorfuehren) } else { los("messen", schnell); los("lesen", langsam); los("verbrauch", verbrauch); los("module", module) } Self(g)
    }
    fn setzen(&self, f: impl FnOnce(&mut Steuer)) { let mut s = sperre(&self.0.steuer); f(&mut s); s.nr += 1; self.0.wecker.notify_all() }
    pub fn seite(&self, x: Seite) { self.setzen(|s| s.seite = x) }
    pub fn dunkel(&self, x: bool) { sperre(&self.0.werte).dunkel = x; self.setzen(|s| s.dunkel = x) }
    pub fn bericht(&self) { self.setzen(|s| s.bericht = true) }
    /// „Aktualisieren“: alles neu lesen, auch was sich sonst selten ändert
    pub fn frisch(&self) { self.setzen(|s| { s.frisch = true; s.runde += 1 }) }
    pub fn antwortzeit(&self) { self.setzen(|s| s.antwort = true) }
    /// Das Fenster wurde gerade gezeichnet
    pub fn gezeichnet(&self) { sperre(&self.0.steuer).gezeichnet = Instant::now(); if self.0.pause.swap(false, SeqCst) { self.0.wecker.notify_all() } }
    pub fn ende(&self) { self.setzen(|s| s.ende = true) }
}
enum Lauf { Weiter { pausiert: bool }, Ende }
impl Geteilt {
    /// Wartet bis zum nächsten Schritt; in der Pause, bis das Fenster wieder gezeichnet wird. Mit `nr` geht es auch bei einem Wunsch der Oberfläche weiter.
    fn warten(&self, bis: Instant, nr: Option<u64>) -> Lauf {
        let mut s = sperre(&self.steuer); let mut pausiert = false;
        loop {
            if s.ende { return Lauf::Ende } let jetzt = Instant::now(); if nr.is_some_and(|n| n != s.nr) { return Lauf::Weiter { pausiert } }
            if jetzt.saturating_duration_since(s.gezeichnet) > STILL { pausiert = true; self.pause.store(true, SeqCst); s = self.wecker.wait(s).unwrap_or_else(|e| e.into_inner()); continue }
            if jetzt >= bis || pausiert { return Lauf::Weiter { pausiert } } s = self.wecker.wait_timeout(s, bis - jetzt).unwrap_or_else(|e| e.into_inner()).0
        }
    }
    fn zeigen(&self) { let b = sperre(&self.werte).bild(); (self.senden)(Meldung::Bild(Arc::new(b))) }
}
fn vorfuehren(g: &Geteilt) { let mut i = 0; loop { let (d, b, nr) = { let mut s = sperre(&g.steuer); if std::mem::take(&mut s.antwort) { (g.senden)(Meldung::Antwort) } (s.dunkel, std::mem::take(&mut s.bericht), s.nr) }; let x = vorfuehrung::bild(i, d); if b { (g.senden)(Meldung::Bericht(bild::bericht(&x))) } (g.senden)(Meldung::Bild(Arc::new(x))); if let Lauf::Ende = g.warten(Instant::now() + Duration::from_secs(1), Some(nr)) { return } i += 1 } }

/// Jede Sekunde: Auslastung, Temperatur, Verbrauch, Netzwerk
fn schnell(g: &Geteilt) {
    let w = &g.w; { let cpu = prozessor::lesen(w); let brett = mainboard::lesen(w); let mut v = sperre(&g.werte); v.cpu = cpu; v.brett = brett }
    let mut karten = grafik::karten(w); let mut gpu = grafik::Messer::default(); let mut cpu = prozessor::Messer::neu(w); let ram = speicher::Messer::neu(w); let mut netz = netz::Messer::default(); netz.messen(w); { let mut v = sperre(&g.werte); v.ram_m = ram.messen(w); v.karten = karten.clone() } g.zeigen();
    // Was nur der Treiber weiss, braucht beim ersten Mal etwas Zeit
    for k in &mut karten { gpu.ergaenzen(w, k) } sperre(&g.werte).karten = karten.clone(); let mut gl = Some(std::thread::spawn({ let k = karten.clone(); let w = g.w.clone(); move || grafik::opengl(&w, &k) })); let mut bis = Instant::now() + Duration::from_millis(250); let mut merk = (grafik::merkmal(w), 0); let mut f = Frist::default();
    loop {
        match g.warten(bis, None) { Lauf::Ende => return, Lauf::Weiter { pausiert: true } => { cpu.messen(w); netz.messen(w); sperre(&g.werte).kurven_leeren(); bis = Instant::now() + Duration::from_millis(250); continue } _ => {} } bis = (bis + Duration::from_secs(1)).max(Instant::now() + Duration::from_millis(200));
        // Monitor umgesteckt, Karte dazugekommen oder „Aktualisieren“: die festen Angaben neu lesen
        if f.faellig(3) { let m = (grafik::merkmal(w), sperre(&g.steuer).runde); if m != merk { merk = m; karten = grafik::karten(w); for k in &mut karten { gpu.ergaenzen(w, k) } let mut v = sperre(&g.werte); if v.karten.iter().map(|k| &k.pci).ne(karten.iter().map(|k| &k.pci)) { v.karten_r.clear() } v.karten = karten.clone() } }
        let (c, r, n, gm) = (cpu.messen(w), ram.messen(w), netz.messen(w), karten.iter().map(|k| gpu.messen(w, k)).collect()); let (je, aus) = (ram.je_modul(w), speicher::auslagerungen(w)); let mut v = sperre(&g.werte); v.cpu_m = c; v.ram_m = r; v.ram_grad = je; v.auslagerung = aus; v.laufzeit = crate::system::laufzeit(w); if let Some(f) = gl.take_if(|f| f.is_finished()) { v.opengl = f.join().unwrap_or_default() } v.netz_m = n; v.karten_m = gm; v.merken(); drop(v); g.zeigen();
    }
}
/// Einmal die Profile der Speichermodule. Der Bus ist langsam, darum in einem eigenen Faden.
fn module(g: &Geteilt) { let v = crate::spd::lesen(&g.w); if !v.is_empty() { sperre(&g.werte).spd = v } }
/// Fragt den Dienst jede Sekunde nach dem Verbrauch. Fehlt er, wird nur selten nachgesehen.
fn verbrauch(g: &Geteilt) {
    let Some(b) = Bus::system().filter(|_| g.w.echt()) else { return }; let mut module = false;
    loop {
        if !module && let Some(m) = b.module() { module = true; sperre(&g.werte).module = Some(m) } let v = b.verbrauch(); let da = v.is_some(); let messbar = v.is_some_and(|v| v.prozessor >= 0); sperre(&g.werte).watt = v;
        // Ohne Zähler (etwa in einer virtuellen Maschine) muss der Dienst nicht wach bleiben
        if da && !messbar && module { return }
        if let Lauf::Ende = g.warten(Instant::now() + Duration::from_secs(if da { 1 } else { 60 }), None) { return }
    }
}
/// Wann etwas zuletzt gelesen wurde
#[derive(Default)]
struct Frist(Option<Instant>, Option<Instant>);
impl Frist { /// Nach dieser Zeit wieder, auch wenn es sonst länger ginge
    fn bald(&mut self, sek: u64) { self.1 = Some(Instant::now() + Duration::from_secs(sek)) }
    fn faellig(&mut self, sek: u64) -> bool { if self.1.is_some_and(|t| Instant::now() >= t) { *self = Self::default() } if self.0.is_some_and(|t| t.elapsed() < Duration::from_secs(sek)) { return false } self.0 = Some(Instant::now()); true } fn weg(&mut self) { self.0 = None } }
#[derive(Default)]
struct Fristen { lw: Frist, smart: Frist, netz: Frist, paket: Frist, neu: Frist, fw: Frist, druck: Frist, bild: Frist, sys: Frist, brett: Frist, ger: Frist, usb: Frist, prog: Option<Instant> }
/// Alles, was sich selten ändert, und die Seiten mit Karten
fn langsam(g: &Geteilt) {
    let w = &g.w; let system_bus = Bus::system().filter(|_| w.echt()); let sitzung = Bus::sitzung().filter(|_| w.echt()); let mut leser = laufwerke::Leser::default(); let mut prog = programme::Leser::default(); let kernel = rustix::system::uname().release().to_string_lossy().into_owned(); let fuehler = mainboard::fuehler(w);
    let mut lw: Arc<Vec<Laufwerk>> = Arc::default(); let mut merkmal = (0, 0); let mut usbs = (vec![], 0); let mut bekannt: Option<Vec<firmware::Bekannt>> = None; let mut gefragt = false; let mut stumm = 0; let mut paket_neu = None; let mut drucker = vec![]; let mut erste = true; let mut smart_fehlt = false; let mut f = Fristen::default();
    loop {
        let (seite, ganz, ping, nr) = { let mut s = sperre(&g.steuer); if std::mem::take(&mut s.frisch) { f = Fristen::default() } (s.seite, std::mem::take(&mut s.bericht), std::mem::take(&mut s.antwort), s.nr) }; let zeigt = |s: &[Seite]| ganz || s.contains(&seite); let mut anders = false;
        // Ein- und Ausstecken, Einhängen
        let m = (laufwerke::merkmal(w), usb::merkmal(w)); if m != merkmal { merkmal = m; for f in [&mut f.lw, &mut f.smart, &mut f.usb, &mut f.ger, &mut f.brett, &mut f.sys, &mut f.bild] { f.weg() } if gefragt { f.fw.weg() } }
        if f.lw.faellig(10) { let v = leser.lesen(w); if v != *lw { lw = Arc::new(v); sperre(&g.werte).laufwerke = lw.clone(); anders = true } }
        // UDisks2 fragt die Laufwerke alle zehn Minuten. Hier wird nur abgeholt, was dort schon liegt; fehlt noch etwas, etwa gleich nach dem Einstecken, bald wieder.
        if zeigt(&[Seite::Laufwerke]) && f.smart.faellig(if smart_fehlt { 10 } else { 60 }) { let m = smart::lesen(system_bus.as_ref(), &lw); smart_fehlt = m.values().any(|z| matches!(z, smart::Zustand::Wartet | smart::Zustand::Fehler)); let mut v = sperre(&g.werte); if v.smart.as_deref() != Some(&m) { v.smart = Some(Arc::new(m)); anders = true } }
        if f.netz.faellig(if zeigt(&[Seite::Uebersicht, Seite::Netzwerk, Seite::Geraete, Seite::Mainboard]) { 5 } else { 30 }) { let mut a = netz::adapter(w, &kernel); if let Some(b) = &system_bus { netz::ergaenzen(b, &mut a) } let k = netz::funk(w, system_bus.as_ref()); let mut v = sperre(&g.werte); v.adapter = a; v.funk = k; anders = true }
        if f.paket.faellig(600) { let p = paket::lesen(w); let s = system::lesen(w, &p, sitzung.as_ref()); { let mut v = sperre(&g.werte); v.pakete = p; v.system = s } g.zeigen() }
        if zeigt(&[Seite::System, Seite::Geraete]) && f.bild.faellig(30) { let b = anzeige::bildschirme(w); sperre(&g.werte).bildschirme = b }
        if f.neu.faellig(3600) && w.echt() { let p = { let v = sperre(&g.werte); if v.karten.iter().any(|k| k.treiber == "nvidia") { v.pakete.nvidia().map(|p| p.0.to_string()) } else { None } }; let n = p.and_then(|p| paket::neuste(&p)); sperre(&g.werte).treiber_neu = n; anders = true }
        if zeigt(&[Seite::Usb, Seite::Geraete, Seite::Firmware]) && f.usb.faellig(60) { usbs = usb::lesen(w, &lw); let k = bekannt.as_deref().unwrap_or(&[]); let l = usb::liste(&usbs.0, usbs.1, &|g| firmware::genauer(k, g)); sperre(&g.werte).usb_l = Arc::new(l); anders = true }
        if zeigt(&[Seite::Firmware]) && f.fw.faellig(600) {
            // Zuerst zeigen, was schon bekannt ist; fwupd braucht beim ersten Mal ein paar Sekunden
            if !gefragt && !ganz { firmwareseite(g, Some(&[]), &usbs.0, None); g.zeigen() } if let Some(b) = &system_bus { match firmware::fragen(b) { Some(v) => { bekannt = Some(v); stumm = 0 } // Beim ersten Start braucht fwupd manchmal länger als unsere Geduld; läuft es einmal, antwortet es gleich
                None if stumm < 4 => { stumm += 1; f.fw.bald(10) } None => bekannt = None } } gefragt = true; if w.echt() { paket_neu = paket::neuste(firmware::PAKET) } firmwareseite(g, bekannt.as_deref(), &usbs.0, paket_neu); anders = true
        }
        if zeigt(&[Seite::System]) && f.sys.faellig(10) { let (s, p, k, b, d, l) = { let v = sperre(&g.werte); (v.system.clone(), v.pakete.clone(), v.karten.first().cloned(), v.bildschirme.clone(), v.dunkel, v.laufwerke.clone()) }; let di = distro::liste(w, &laufwerke::platten(w), &l, &laufwerke::mounts(w)); let l = s.liste(w, &p, k.as_ref(), &b, d, di); sperre(&g.werte).system_l = Arc::new(l); anders = true }
        if zeigt(&[Seite::Mainboard]) && f.brett.faellig(2) { let mut v = sperre(&g.werte); let l = v.brett.liste(w, &fuehler, &mainboard::Umfeld { module: v.module.as_ref(), karten: &v.karten, platten: &v.laufwerke, netz: &v.adapter, funk: &v.funk }); v.mainboard_l = Arc::new(l); anders = true }
        if zeigt(&[Seite::Geraete]) && f.ger.faellig(5) { if f.druck.faellig(30) && w.echt() { drucker = ipp::drucker() } let mut v = sperre(&g.werte); let l = geraete::liste(w, &geraete::Umfeld { bild: &v.bildschirme, netz: &v.adapter, funk: &v.funk, usb: &usbs.0, drucker: &drucker }); v.geraete_l = Arc::new(l); anders = true }
        if seite == Seite::Programme { if erste || f.prog.is_none_or(|t| t.elapsed() >= Duration::from_millis(1900)) { f.prog = Some(Instant::now()); let p = prog.lesen(w); erste = p.prozesse.iter().all(|p| p.cpu.is_none()); sperre(&g.werte).programme = Arc::new(p); anders = true } } else if !erste { prog.vergessen(); erste = true }
        if ping { let z = { let v = sperre(&g.werte); v.adapter.iter().find(|a| a.geraet == v.netz_m.geraet).and_then(|a| a.messziel()) }; if let Some(a) = z.and_then(|z| { let a = netz::antwortzeit(&z[1])?; Some((z, a)) }) { sperre(&g.werte).antwort = Some(a) } (g.senden)(Meldung::Antwort); anders = true }
        if ganz { let b = sperre(&g.werte).bild(); (g.senden)(Meldung::Bericht(bild::bericht(&b))) }
        if anders { g.zeigen() }
        if let Lauf::Ende = g.warten(Instant::now() + Duration::from_millis(if seite == Seite::Programme && erste { 600 } else { 1000 }), Some(nr)) { return }
    }
}
fn firmwareseite(g: &Geteilt, bekannt: Option<&[firmware::Bekannt]>, usb: &[usb::Geraet], paket_neu: Option<bool>) { let mut v = sperre(&g.werte); let l = firmware::liste(&firmware::Umfeld { bekannt, brett: &v.brett, prozessor: &v.cpu, karten: &v.karten, platten: &v.laufwerke, netz: &v.adapter, usb, pakete: &v.pakete, paket_neu }); v.firmware_l = Arc::new(l) }
