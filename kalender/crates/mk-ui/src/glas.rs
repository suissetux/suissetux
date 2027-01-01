// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Glas hinter der Übersicht: sagt KWin, wo es weichzeichnen soll, und weiss, ob es das gerade kann.
//!
//! `iced_layershell` gibt die Wayland-Fläche nicht heraus. Darum teilen sich beide dieselbe Verbindung, und eine eigene
//! Tastatur auf dieser Verbindung meldet die Fläche: Die Übersicht bekommt beim Öffnen immer die Tastatur.
//! Der Bereich gilt ab dem nächsten Bild der Übersicht; dafür sorgt [`wechsel`], das nach jeder Änderung ein neues Bild auslöst.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use iced::Rectangle;
use iced::futures::Stream;
use tokio::sync::Notify;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_keyboard, wl_region::WlRegion, wl_registry, wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{self as em, ExtBackgroundEffectManagerV1};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols_plasma::blur::client::{org_kde_kwin_blur::OrgKdeKwinBlur, org_kde_kwin_blur_manager::OrgKdeKwinBlurManager};

const ALT: &str = "org_kde_kwin_blur_manager";

type Kasten = (i32, i32, i32, i32);

/// KWin ab 6.7 spricht das neue Protokoll, ältere das von KDE
enum Scheibe {
    Neu(ExtBackgroundEffectSurfaceV1),
    Alt(OrgKdeKwinBlur),
}

struct Werk {
    qh: QueueHandle<Horcher>,
    comp: WlCompositor,
    neu: Option<ExtBackgroundEffectManagerV1>,
    kann: bool,
    /// Das alte Protokoll gibt es nur, solange der Effekt läuft
    alt: Option<(u32, OrgKdeKwinBlurManager)>,
    flaeche: Option<WlSurface>,
    scheibe: Option<Scheibe>,
    soll: Vec<Kasten>,
}

static WECHSEL: LazyLock<Arc<Notify>> = LazyLock::new(Default::default);

impl Werk {
    fn anwenden(&mut self) {
        let Some(o) = &self.flaeche else { return };
        let bereich = (!self.soll.is_empty()).then(|| {
            let r = self.comp.create_region(&self.qh, ());
            self.soll.iter().for_each(|k| r.add(k.0, k.1, k.2, k.3));
            r
        });
        if let Some(m) = &self.neu {
            if self.scheibe.is_none() {
                self.scheibe = Some(Scheibe::Neu(m.get_background_effect(o, &self.qh, ())));
            }
            if let Some(Scheibe::Neu(s)) = &self.scheibe {
                s.set_blur_region(bereich.as_ref());
            }
        } else if let Some((_, m)) = &self.alt {
            // Ein leerer Bereich hiesse hier „die ganze Fläche“
            let neu = bereich.as_ref().map(|r| {
                let b = m.create(o, &self.qh, ());
                b.set_region(Some(r));
                b.commit();
                Scheibe::Alt(b)
            });
            if neu.is_none() {
                m.unset(o);
            }
            if let Some(Scheibe::Alt(b)) = std::mem::replace(&mut self.scheibe, neu) {
                b.release();
            }
        }
        if let Some(r) = bereich {
            r.destroy();
        }
        WECHSEL.notify_one();
    }
}

/// Griff der Übersicht; ohne Wayland oder ohne KWin bleibt er leer und alles deckend
#[derive(Clone, Default)]
pub struct Glaswerk(Option<Arc<Mutex<Werk>>>);

fn offen(m: &Mutex<Werk>) -> MutexGuard<'_, Werk> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Glaswerk {
    /// Beginnt zu horchen. `v` ist die Verbindung, die danach auch `iced_layershell` bekommt.
    pub fn neu(v: &Connection) -> Self {
        Glaswerk(Self::beginnen(v).inspect_err(|e| tracing::debug!("kein Glas: {e}")).ok())
    }

    fn beginnen(v: &Connection) -> anyhow::Result<Arc<Mutex<Werk>>> {
        let (liste, mut reihe) = registry_queue_init::<Horcher>(v)?;
        let qh = reihe.handle();
        let alt = liste.contents().with_list(|l| l.iter().find(|g| g.interface == ALT).map(|g| g.name));
        let werk = Arc::new(Mutex::new(Werk {
            comp: liste.bind(&qh, 1..=4, ())?,
            neu: liste.bind(&qh, 1..=1, ()).ok(),
            kann: false,
            alt: alt.map(|n| (n, liste.registry().bind(n, 1, &qh, ()))),
            flaeche: None,
            scheibe: None,
            soll: vec![],
            qh: qh.clone(),
        }));
        let sitz: WlSeat = liste.bind(&qh, 1..=1, ())?;
        // Auch ohne angeschlossene Tastatur erlaubt KWin die Anfrage nicht überall; darum erst nach der Meldung des Sitzes
        let mut h = Horcher { werk: werk.clone(), sitz, tastatur: None };
        reihe.roundtrip(&mut h)?;
        std::thread::Builder::new().name("glas".into()).spawn(move || while reihe.blocking_dispatch(&mut h).is_ok() {})?;
        Ok(werk)
    }

    /// Zeichnet KWin jetzt weich?
    pub fn kann(&self) -> bool {
        self.0.as_ref().is_some_and(|w| {
            let w = offen(w);
            if w.neu.is_some() { w.kann } else { w.alt.is_some() }
        })
    }

    /// Dort soll es weich werden, in Punkten der Fläche; `None` = nirgends
    pub fn setzen(&self, karte: Option<(Rectangle, f32)>) {
        let Some(w) = &self.0 else { return };
        let soll = karte.map(|(q, r)| treppe(q, r)).unwrap_or_default();
        let mut w = offen(w);
        if w.soll != soll {
            w.soll = soll;
            w.anwenden();
        }
    }

    /// Die Fläche geht gleich zu
    pub fn los(&self) {
        let Some(w) = &self.0 else { return };
        let mut w = offen(w);
        match w.scheibe.take() {
            Some(Scheibe::Neu(s)) => s.destroy(),
            Some(Scheibe::Alt(b)) => b.release(),
            None => {}
        }
        w.flaeche = None;
        w.soll.clear();
    }
}

/// Meldet jede Änderung, damit ein neues Bild den Bereich gültig macht
pub fn wechsel() -> impl Stream<Item = ()> {
    iced::futures::stream::unfold((), |()| async {
        WECHSEL.notified().await;
        Some(((), ()))
    })
}

/// Ein rundes Rechteck als ganze Rechtecke; so beschreibt Wayland einen Bereich
fn treppe(q: Rectangle, r: f32) -> Vec<Kasten> {
    let (x0, y0) = (q.x.round() as i32, q.y.round() as i32);
    let (b, h) = ((q.x + q.width).round() as i32 - x0, (q.y + q.height).round() as i32 - y0);
    if b <= 0 || h <= 0 {
        return vec![];
    }
    let r = r.clamp(0.0, b.min(h) as f32 / 2.0);
    let ein = |i: i32| {
        let v = r - i.min(h - 1 - i) as f32 - 0.5;
        if v <= 0.0 { 0 } else { (r - (r * r - v * v).max(0.0).sqrt()).round() as i32 }
    };
    let mut v: Vec<Kasten> = vec![];
    for i in 0..h {
        let e = ein(i);
        match v.last_mut() {
            Some(l) if l.0 == x0 + e => l.3 += 1,
            _ if b > 2 * e => v.push((x0 + e, y0 + i, b - 2 * e, 1)),
            _ => {}
        }
    }
    v
}

struct Horcher {
    werk: Arc<Mutex<Werk>>,
    sitz: WlSeat,
    tastatur: Option<wl_keyboard::WlKeyboard>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Horcher {
    fn event(s: &mut Self, r: &wl_registry::WlRegistry, e: wl_registry::Event, _: &GlobalListContents, _: &Connection, qh: &QueueHandle<Self>) {
        let mut w = offen(&s.werk);
        match e {
            wl_registry::Event::Global { name, interface, .. } if interface == ALT => w.alt = Some((name, r.bind(name, 1, qh, ()))),
            wl_registry::Event::GlobalRemove { name } if w.alt.as_ref().is_some_and(|a| a.0 == name) => w.alt = None,
            _ => return,
        }
        WECHSEL.notify_one();
    }
}
impl Dispatch<ExtBackgroundEffectManagerV1, ()> for Horcher {
    fn event(s: &mut Self, _: &ExtBackgroundEffectManagerV1, e: em::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let em::Event::Capabilities { flags } = e {
            offen(&s.werk).kann = matches!(flags, WEnum::Value(f) if f.contains(em::Capability::Blur));
            WECHSEL.notify_one();
        }
    }
}
impl Dispatch<WlSeat, ()> for Horcher {
    fn event(s: &mut Self, _: &WlSeat, e: wayland_client::protocol::wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        use wayland_client::protocol::wl_seat::{Capability, Event};
        if let Event::Capabilities { capabilities: WEnum::Value(c) } = e {
            // Verschwindet die Tastatur und kommt wieder, braucht es ein neues Objekt
            s.tastatur = c.contains(Capability::Keyboard).then(|| s.tastatur.take().unwrap_or_else(|| s.sitz.get_keyboard(qh, ())));
        }
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for Horcher {
    fn event(s: &mut Self, _: &wl_keyboard::WlKeyboard, e: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // Schlüssel und Tasten bleiben hier unbeachtet, es geht nur um die Fläche
        if let wl_keyboard::Event::Enter { surface, .. } = e {
            let mut w = offen(&s.werk);
            if w.flaeche.as_ref() != Some(&surface) {
                w.flaeche = Some(surface);
                w.scheibe = None;
                w.anwenden();
            }
        }
    }
}
delegate_noop!(Horcher: WlCompositor);
delegate_noop!(Horcher: WlRegion);
delegate_noop!(Horcher: ignore ExtBackgroundEffectSurfaceV1);
delegate_noop!(Horcher: OrgKdeKwinBlurManager);
delegate_noop!(Horcher: OrgKdeKwinBlur);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn treppe_deckt_die_karte_ohne_ecken() {
        let v = treppe(Rectangle { x: 10.0, y: 20.0, width: 200.0, height: 100.0 }, 18.0);
        assert_eq!(v.iter().map(|k| k.3).sum::<i32>(), 100);
        assert_eq!(v.iter().map(|k| k.2).max(), Some(200));
        assert!(v[0].0 > 14 && v[0].2 < 192, "oben links ist rund: {:?}", v[0]);
        assert!(v.iter().all(|k| k.0 >= 10 && k.0 + k.2 <= 210));
        assert!(treppe(Rectangle { x: 0.0, y: 0.0, width: 0.0, height: 5.0 }, 3.0).is_empty());
    }
}
