// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Taskleiste mit der Maus ordnen: Apps verschieben, durch Hochziehen lösen, aus dem Startmenü ablegen
use crate::{ansicht::leiste, flaeche::Art, startbed::einfuegen, wayland::Schale, zustand::*};
use kern::t;
use smithay_client_toolkit::seat::pointer::CursorIcon;

/// Ab hier über der Leiste gilt eine gezogene App als gelöst
const WEG: f32 = 34.0;
impl Schale {
    /// `true`, solange eine App gezogen wird
    pub fn leiste_bewegt(&mut self, i: usize, x: f32, y: f32) -> bool {
        if self.z.leistenzug.is_none() {
            let f = &self.fl[i]; let Some(id) = f.gedrueckt.as_deref().and_then(|g| g.strip_prefix("app:")).map(String::from) else { return false }; if (x - f.druck.0).hypot(y - f.druck.1) < 7.0 { return false }
            // Fenster ohne eigene App lassen sich nicht anheften, also auch nicht ordnen
            let (true, Some(r)) = (self.z.app(&id).is_some(), f.zone(&format!("app:{id}")).map(|z| z.r)) else { return false }; let zug = Leistenzug { griff: f.druck.0 - r.x, x, platz: 0, weg: false, id };
            self.hinweis_weg(); self.z.leistenzug = Some(zug); self.zeiger(CursorIcon::Grabbing)
        }
        let Some(m) = self.fl[i].marke("leiste").copied() else { return true }; let Some(q) = &mut self.z.leistenzug else { return false }; let vorher = q.weg; q.x = x; q.weg = y < -WEG && self.z.einst.leiste.contains(&q.id);
        q.platz = (((x - q.griff + m.b / 2.0 - m.r.x) / m.b).floor().max(0.0) as usize).min(m.n.saturating_sub(1)); let weg = q.weg;
        if weg != vorher { if weg { let f = &self.fl[i]; let u = f.ursprung(&self.z); let (o, ort) = (f.ausgabe.clone(), (x.clamp(80.0, f.schirm.0 - 80.0), u.1)); self.z.hinweis = t("Loslassen, um die App von der Leiste zu lösen").into(); self.oeffnen(Art::Hinweis, &o, ort); } else { self.hinweis_weg() } }
        self.schmutz(Art::Leiste); true
    }
    /// Maustaste los; `true`, wenn damit ein Ziehen endet
    pub fn leiste_los(&mut self) -> bool {
        let Some(q) = self.z.leistenzug.take() else { return false }; self.zeiger(CursorIcon::Default); self.hinweis_weg();
        if q.weg { self.z.einst.leiste.retain(|x| x != &q.id) } else { self.einreihen(&q.id, q.platz) } self.gespeichert(); true
    }
    /// App an die Stelle `platz` der sichtbaren Reihe setzen und dabei anheften
    pub fn einreihen(&mut self, id: &str, platz: usize) {
        let reihe: Vec<String> = self.z.leiste().into_iter().map(|l| l.id).filter(|x| x != id).collect(); let l = &mut self.z.einst.leiste; let vor = reihe.iter().skip(platz).find(|x| l.contains(x)).cloned(); einfuegen(l, id, vor.as_deref())
    }
    /// Stelle in der Taskleiste unter einem Punkt des Startmenüs (dessen Fläche bekommt die Maus, bis die Taste los ist)
    pub fn leistenplatz(&self, i: usize, x: f32, y: f32) -> Option<usize> {
        let f = &self.fl[i]; let u = f.ursprung(&self.z); let (gx, gy) = (u.0 + x, u.1 + y); if gy < f.schirm.1 - leiste::hoehe(&self.z.einst) + 2.0 || gy > f.schirm.1 + 40.0 { return None }
        let m = self.fl.iter().find(|l| l.art == Art::Leiste && l.ausgabe == f.ausgabe)?.marke("leiste")?; Some((((gx - m.r.x) / m.b).floor().max(0.0) as usize).min(m.n))
    }
}
