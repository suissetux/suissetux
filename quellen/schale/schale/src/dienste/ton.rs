// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Lautstärke über die PulseAudio-Schnittstelle von PipeWire
use super::Ev;
use crate::daten::{Ereignis, Ton};
use libpulse_binding::{callbacks::ListResult, context::{Context, FlagSet, State, subscribe::InterestMaskSet}, mainloop::threaded::Mainloop, volume::{ChannelVolumes, Volume}};
use std::{cell::RefCell, rc::Rc, sync::{Arc, Mutex}};

#[derive(Default)] struct Lage { ton: Ton, senke: String, quelle: String, senken: Vec<(u32, String, String, ChannelVolumes, bool)>, quellen: Vec<(String, bool)>, alt: Option<Ton> }
/// Lebt im Hauptfaden; PulseAudio ruft aus seinem eigenen Faden zurück, immer unter der Sperre der Schleife
pub struct Dienst { ml: Rc<RefCell<Mainloop>>, c: Rc<RefCell<Context>>, l: Arc<Mutex<Lage>> }
fn anteil(v: &ChannelVolumes) -> f32 { v.max().0 as f32 / Volume::NORMAL.0 as f32 }
impl Lage { fn melden(&mut self, ev: &Ev) {
    self.ton = Ton::default(); if let Some(s) = self.senken.iter().find(|s| s.1 == self.senke).or(self.senken.first()) { self.ton.da = true; self.ton.laut = (anteil(&s.3) * 100.0).round() / 100.0; self.ton.stumm = s.4 }
    self.ton.ausgaben = self.senken.iter().map(|s| (s.1.clone(), s.2.clone(), s.1 == self.senke)).collect(); if let Some(q) = self.quellen.iter().find(|q| q.0 == self.quelle) { self.ton.mikro = true; self.ton.mikro_stumm = q.1 }
    if self.alt.as_ref() != Some(&self.ton) { self.alt = Some(self.ton.clone()); let _ = ev.send(Ereignis::Ton(self.ton.clone())); }
} }
impl Dienst {
    pub fn neu(ev: Ev) -> Option<Self> {
        let ml = Rc::new(RefCell::new(Mainloop::new()?)); let c = Rc::new(RefCell::new(Context::new(&*ml.borrow(), "SuisseTux")?)); let l: Arc<Mutex<Lage>> = Default::default();
        let (c2, l2, e2) = (Rc::downgrade(&c), l.clone(), ev.clone());
        c.borrow_mut().set_state_callback(Some(Box::new(move || { let Some(c) = c2.upgrade() else { return };
            // Während connect() ist der Kontext noch ausgeliehen; dann kommt ohnehin noch ein Wechsel
            let z = match c.try_borrow() { Ok(c) => c.get_state(), Err(_) => return };
            match z { State::Ready => { let (c3, l3, e3) = (c2.clone(), l2.clone(), e2.clone()); let mut b = c.borrow_mut();
                b.set_subscribe_callback(Some(Box::new(move |_, _, _| if let Some(c) = c3.upgrade() { abfragen(&c.borrow(), &l3, &e3) }))); b.subscribe(InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SERVER, |_| {}); abfragen(&b, &l2, &e2) }
                State::Failed | State::Terminated => { let mut l = l2.lock().unwrap(); l.senken.clear(); l.quellen.clear(); l.melden(&e2) } _ => {} } })));
        ml.borrow_mut().lock(); let r = c.borrow_mut().connect(None, FlagSet::NOFLAGS, None).is_ok() && ml.borrow_mut().start().is_ok(); ml.borrow_mut().unlock(); let d = Self { ml, c, l }; r.then_some(d)
    }
    fn gesperrt<R>(&self, f: impl FnOnce(&Context) -> R) -> R { self.ml.borrow_mut().lock(); let r = f(&self.c.borrow()); self.ml.borrow_mut().unlock(); r }
    pub fn lebt(&self) -> bool { self.gesperrt(|c| !matches!(c.get_state(), State::Failed | State::Terminated)) }
    pub fn laut(&self, v: f32) { let l = self.l.lock().unwrap(); let Some(s) = l.senken.iter().find(|s| s.1 == l.senke) else { return }; let (i, mut cv, stumm) = (s.0, s.3, s.4); drop(l); let ziel = Volume((v.clamp(0.0, 1.0) * Volume::NORMAL.0 as f32) as u32);
        // Verhältnis links/rechts bleibt erhalten
        if cv.avg().0 > 0 { cv.scale(ziel); } else { let n = cv.len(); cv.set(n, ziel); } self.gesperrt(|c| { let mut o = c.introspect(); o.set_sink_volume_by_index(i, &cv, None); if stumm && v > 0.0 { o.set_sink_mute_by_index(i, false, None); } }) }
    pub fn stumm(&self, an: bool) { let n = self.l.lock().unwrap().senke.clone(); self.gesperrt(|c| { c.introspect().set_sink_mute_by_name(&n, an, None); }) }
    pub fn mikro_stumm(&self, an: bool) { let n = self.l.lock().unwrap().quelle.clone(); self.gesperrt(|c| { c.introspect().set_source_mute_by_name(&n, an, None); }) }
    pub fn ausgabe(&self, n: &str) { self.ml.borrow_mut().lock(); self.c.borrow_mut().set_default_sink(n, |_| {}); self.ml.borrow_mut().unlock(); }
}
impl Drop for Dienst { fn drop(&mut self) { self.ml.borrow_mut().lock(); self.c.borrow_mut().set_state_callback(None); self.c.borrow_mut().set_subscribe_callback(None); self.c.borrow_mut().disconnect(); self.ml.borrow_mut().unlock(); self.ml.borrow_mut().stop(); } }
fn abfragen(c: &Context, l: &Arc<Mutex<Lage>>, ev: &Ev) {
    let i = c.introspect(); let l1 = l.clone(); i.get_server_info(move |s| { let mut l = l1.lock().unwrap(); l.senke = s.default_sink_name.as_deref().unwrap_or("").into(); l.quelle = s.default_source_name.as_deref().unwrap_or("").into(); });
    let (l2, neu) = (l.clone(), RefCell::new(vec![])); i.get_sink_info_list(move |r| match r { ListResult::Item(s) => { let e = |k: &str| s.proplist.get_str(k).unwrap_or_default(); let n = s.name.as_deref().unwrap_or(""); neu.borrow_mut().push((s.index, n.to_string(), kern::klang::geraetename(n, s.description.as_deref().unwrap_or(""), s.active_port.as_ref().and_then(|p| p.name.as_deref()).unwrap_or(""), &e("node.nick"), &e("alsa.card_name")), s.volume, s.mute)) }, _ => l2.lock().unwrap().senken = neu.take() });
    let (l3, e3, neu) = (l.clone(), ev.clone(), RefCell::new(vec![])); i.get_source_info_list(move |r| match r { ListResult::Item(s) => if s.monitor_of_sink.is_none() { neu.borrow_mut().push((s.name.as_deref().unwrap_or("").to_string(), s.mute)) }, _ => { let mut l = l3.lock().unwrap(); l.quellen = neu.take(); l.melden(&e3) } });
}
