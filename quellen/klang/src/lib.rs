// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Systemklänge von SuisseTux, vollständig gerechnet: keine Aufnahme, keine fremde Datei, jeder Bau ergibt dieselben Bytes.
//! Alles gehört zusammen: Glocke, Holz und Alphorn, immer in D-Dur, mit demselben Raum.
use std::f32::consts::TAU;
pub const RATE: u32 = 48_000;
const R: f32 = RATE as f32;

/// Tonhöhe nach Taste (69 = a1 mit 440 Hz)
pub fn hz(taste: f32) -> f32 { 440.0 * 2f32.powf((taste - 69.0) / 12.0) }
/// Zufall mit festem Anfang: für Anschlag und Atem
struct Zufall(u32);
impl Zufall { fn naechste(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0 } }

/// Zwei Spuren, links und rechts; `raum` geht zusätzlich in den Hall
pub struct Bild { pub l: Vec<f32>, pub r: Vec<f32>, raum: Vec<f32> }
#[derive(Clone, Copy)]
pub enum Art { /// Weiche Glocke wie ein Glockenspiel mit Filzschlägel
    Glocke, /// Holzstab, kurz und warm
    Holz, /// Alphorn: Naturtöne, weich angeblasen
    Horn, /// Ruhige Fläche im Hintergrund
    Flaeche }
#[derive(Clone, Copy)]
pub struct Ton { pub art: Art, pub taste: f32, pub ab: f32, pub dauer: f32, pub laut: f32, /// -1 links, 1 rechts
    pub seite: f32, /// Anteil im Raum
    pub hall: f32 }

impl Bild {
    pub fn neu(sekunden: f32) -> Self { let n = (sekunden * R) as usize; Self { l: vec![0.0; n], r: vec![0.0; n], raum: vec![0.0; n] } }
    pub fn ton(&mut self, t: Ton) -> &mut Self {
        let f = hz(t.taste); let ab = (t.ab * R) as usize; let n = ((t.dauer * R) as usize).min(self.l.len().saturating_sub(ab)); let mut z = Zufall(0x5315_5E7Au32 ^ (t.taste * 97.0) as u32 ^ ((t.ab * 1000.0) as u32) << 8);
        let w = (t.seite.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0; let (links, rechts) = (w.cos() * t.laut, w.sin() * t.laut);
        let (mut tief, mut atem) = (0.0f32, 0.0f32); let mut phase = 0.0f32;
        for i in 0..n {
            let s = i as f32 / R; let rest = (t.dauer - s).max(0.0);
            // Am Ende immer sanft auf null, sonst knackt es
            let aus = (rest / 0.03).min(1.0); let aus = aus * aus * (3.0 - 2.0 * aus);
            let w = match t.art {
                Art::Glocke => {
                    // Obertöne eines Metallstabs, die hohen verklingen zuerst
                    let v = [(1.0, 1.0, 1.0), (2.0, 0.34, 1.7), (3.01, 0.16, 2.6), (4.18, 0.09, 4.2), (6.27, 0.035, 7.0)]; let hoch = (523.0 / f).powf(0.35);
                    let k = v.iter().filter(|x| f * x.0 < 15_000.0).map(|(m, a, d)| a * (TAU * f * m * s).sin() * (-s * d * 3.1 / hoch).exp()).sum::<f32>();
                    tief += 0.22 * (z.naechste() - tief); (k + tief * 0.22 * (-s * 190.0).exp()) * (s / 0.0035).min(1.0) * 0.62
                }
                Art::Holz => {
                    let v = [(1.0, 1.0, 1.0), (3.93, 0.22, 3.4), (9.4, 0.05, 9.0)]; let k = v.iter().filter(|x| f * x.0 < 15_000.0).map(|(m, a, d)| a * (TAU * f * m * s).sin() * (-s * d * 9.0).exp()).sum::<f32>();
                    tief += 0.3 * (z.naechste() - tief); (k + tief * 0.3 * (-s * 150.0).exp()) * (s / 0.002).min(1.0) * 0.8
                }
                Art::Horn => {
                    // Der Ton setzt etwas zu tief an und wird im Klang heller, wenn er lauter wird, wie bei einem geblasenen Horn
                    let an = (s / 0.16).min(1.0); let an = an * an * (3.0 - 2.0 * an); let ab = (rest / 0.42).min(1.0); let ab = ab * ab * (3.0 - 2.0 * ab); let h = an * ab * (0.88 + 0.12 * (TAU * 0.35 * s).sin());
                    let beben = 1.0 + 0.0022 * (TAU * 4.6 * s).sin() * ((s - 0.45) / 0.5).clamp(0.0, 1.0) - 0.013 * (-s * 22.0).exp(); phase += f * beben / R; if phase > 1.0 { phase -= phase.floor() }
                    let k = (1..=12).map(|m| m as f32).filter(|m| f * m < 6000.0).map(|m| (TAU * phase * m).sin() * m.powf(-0.55) * (-(m - 1.0) * (0.95 - 0.5 * h)).exp()).sum::<f32>();
                    atem += 0.09 * (z.naechste() - atem); (k * h + atem * 0.05 * h) * 0.55
                }
                Art::Flaeche => {
                    let halb = t.dauer * 0.45; let h = ((s / halb).min(1.0) * (rest / (t.dauer - halb)).min(1.0) * TAU / 4.0).sin().powi(2);
                    [(0.9985, 0.5), (1.0, 0.5), (1.0021, 0.5), (2.001, 0.13), (3.0, 0.04)].iter().map(|(m, a)| a * (TAU * f * m * s).sin()).sum::<f32>() * h * 0.6
                }
            } * aus;
            self.l[ab + i] += w * links; self.r[ab + i] += w * rechts; self.raum[ab + i] += w * t.laut * t.hall;
        } self
    }
    /// Raum wie auf einer Alp: weicher Nachhall, dazu auf Wunsch ein leises Echo vom Berg
    fn hall(&mut self, laenge: f32, echo: f32) {
        let n = self.raum.len(); let mut ein = self.raum.clone();
        if echo > 0.0 { for (ms, a) in [(430.0, 1.0), (790.0, 0.5)] { let v = (ms * R / 1000.0) as usize; let mut t = 0.0f32; for i in v..n { t += 0.16 * (self.raum[i - v] - t); ein[i] += t * a * echo } } }
        // Acht Schlaufen mit gemischter Rückführung (Hadamard), je Seite eine andere Summe: breit, ohne Flattern
        let laengen = [1123usize, 1361, 1601, 1867, 2099, 2371, 2633, 2903]; let mut puffer: Vec<Vec<f32>> = laengen.iter().map(|l| vec![0.0; *l]).collect(); let mut dumpf = [0.0f32; 8];
        let faktor: Vec<f32> = laengen.iter().map(|l| 10f32.powf(-3.0 * *l as f32 / R / laenge)).collect();
        let vor = (0.012 * R) as usize;
        for i in 0..n {
            let mut x = [0.0f32; 8]; for k in 0..8 { let p = i % laengen[k]; dumpf[k] += 0.42 * (puffer[k][p] - dumpf[k]); x[k] = dumpf[k] * faktor[k] }
            let (mut a, mut b) = (0.0, 0.0); for k in 0..8 { let v = if k & 2 == 0 { x[k] } else { -x[k] }; if k & 1 == 0 { a += v } else { b += v } }
            self.l[i] += a * 0.36; self.r[i] += b * 0.36;
            for s in [1usize, 2, 4] { for k in 0..8 { if k & s == 0 { let (p, q) = (x[k], x[k | s]); x[k] = p + q; x[k | s] = p - q } } }
            let e = if i >= vor { ein[i - vor] } else { 0.0 }; for k in 0..8 { let p = i % laengen[k]; puffer[k][p] = x[k] * 0.353_553_4 + e * if k & 4 == 0 { 0.5 } else { -0.5 } }
        }
    }
    /// Gleichanteil weg, auf Spitze `spitze` bringen, Anfang und Ende sauber, Stille am Schluss abschneiden
    fn fertig(mut self, spitze: f32) -> Self {
        for v in [&mut self.l, &mut self.r] { let (mut x0, mut y0) = (0.0f32, 0.0f32); for s in v.iter_mut() { let y = *s - x0 + 0.9975 * y0; (x0, y0) = (*s, y); *s = y } }
        let hoch = self.l.iter().chain(&self.r).fold(0.0f32, |a, x| a.max(x.abs())).max(1e-6); let k = spitze / hoch; for x in self.l.iter_mut().chain(self.r.iter_mut()) { *x *= k }
        let still = 0.0012; let ende = (0..self.l.len()).rev().find(|i| self.l[*i].abs() > still || self.r[*i].abs() > still).map_or(self.l.len(), |i| (i + (0.05 * R) as usize).min(self.l.len())); self.l.truncate(ende); self.r.truncate(ende); self.raum.truncate(ende);
        let weich = ((0.12 * R) as usize).min(ende / 3); for i in 0..weich { let g = i as f32 / weich as f32; self.l[ende - 1 - i] *= g; self.r[ende - 1 - i] *= g } self
    }
    /// Stille davor: Bildschirme und Verstärker am HDMI brauchen einen Augenblick, bis sie etwas hören lassen
    fn vorlauf(mut self, s: f32) -> Self { let n = (s * R) as usize; for v in [&mut self.l, &mut self.r, &mut self.raum] { v.splice(0..0, std::iter::repeat_n(0.0, n)); } self }
    /// WAV, zwei Kanäle, 16 Bit; mit etwas Rauschen gerundet, damit leise Stellen nicht kratzen
    pub fn wav(&self) -> Vec<u8> {
        let n = self.l.len() as u32 * 4; let mut v = Vec::with_capacity(44 + n as usize); v.extend(b"RIFF"); v.extend((36 + n).to_le_bytes()); v.extend(b"WAVEfmt "); v.extend(16u32.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(2u16.to_le_bytes()); v.extend(RATE.to_le_bytes()); v.extend((RATE * 4).to_le_bytes()); v.extend(4u16.to_le_bytes()); v.extend(16u16.to_le_bytes()); v.extend(b"data"); v.extend(n.to_le_bytes());
        let mut z = Zufall(0x1234_5678); for (l, r) in self.l.iter().zip(&self.r) { for s in [l, r] { let x = if *s == 0.0 { 0.0 } else { s * 32767.0 + (z.naechste() + z.naechste()) * 0.5 }; v.extend((x.round().clamp(-32767.0, 32767.0) as i16).to_le_bytes()) } } v
    }
    pub fn sekunden(&self) -> f32 { self.l.len() as f32 / R }
}
fn t(art: Art, taste: f32, ab: f32, dauer: f32, laut: f32, seite: f32, hall: f32) -> Ton { Ton { art, taste, ab, dauer, laut, seite, hall } }

/// Klang nach Namen. Die Namen sind zugleich die Dateinamen; `ALIAS` ordnet ihnen die üblichen Namen für andere Programme zu.
pub const NAMEN: [&str; 9] = ["willkommen", "anmelden", "abmelden", "eingesteckt", "entfernt", "mitteilung", "hinweis", "warnung", "fertig"];
pub fn klang(name: &str) -> Option<Bild> {
    use Art::*;
    Some(match name {
        // Start des Installers: ein Alphornruf aus Naturtönen (d a d fis a), der Berg antwortet, Glocken und eine helle Fläche öffnen sich
        "willkommen" => { let mut b = Bild::neu(8.0);
            b.ton(t(Horn, 50.0, 0.0, 0.78, 0.8, -0.1, 0.55)).ton(t(Horn, 57.0, 0.62, 0.62, 0.85, -0.1, 0.55)).ton(t(Horn, 62.0, 1.1, 0.7, 0.9, -0.1, 0.55)).ton(t(Horn, 66.0, 1.66, 0.62, 0.85, -0.1, 0.6)).ton(t(Horn, 69.0, 2.12, 2.1, 0.95, -0.1, 0.65));
            for (k, a) in [(50.0, 0.34), (57.0, 0.28), (62.0, 0.24), (66.0, 0.2)] { b.ton(t(Flaeche, k, 1.5, 5.2, a, 0.25, 0.5)); }
            for (i, k) in [74.0, 78.0, 81.0, 86.0, 90.0].into_iter().enumerate() { b.ton(t(Glocke, k, 2.65 + i as f32 * 0.17, 3.0, 0.3 - i as f32 * 0.02, -0.5 + i as f32 * 0.27, 0.75)); }
            b.hall(2.6, 0.45); b.fertig(0.62).vorlauf(0.45) }
        // Willkommen am Desktop: ein weiches Horn öffnet, die Glocken steigen in zwei Wellen, zum Schluss steht der helle Akkord. Eine Sekunde länger als bis zur sechsten ISO
        "anmelden" => { let mut b = Bild::neu(5.4);
            for (k, a) in [(50.0, 0.4), (57.0, 0.32), (66.0, 0.22)] { b.ton(t(Flaeche, k, 0.0, 3.9, a, 0.0, 0.5)); }
            b.ton(t(Horn, 57.0, 0.0, 0.8, 0.16, -0.15, 0.6)).ton(t(Horn, 62.0, 0.62, 1.7, 0.2, -0.15, 0.65));
            for (i, (k, a)) in [(62.0, 0.5), (69.0, 0.52), (74.0, 0.54), (78.0, 0.48)].into_iter().enumerate() { b.ton(t(Glocke, k, 0.08 + i as f32 * 0.15, 2.6, a, -0.45 + i as f32 * 0.22, 0.55)); }
            for (i, (k, a)) in [(69.0, 0.4), (76.0, 0.4), (81.0, 0.44)].into_iter().enumerate() { b.ton(t(Glocke, k, 0.92 + i as f32 * 0.16, 2.6, a, -0.2 + i as f32 * 0.25, 0.6)); }
            for (k, a, s) in [(74.0, 0.3, -0.35), (78.0, 0.28, 0.0), (86.0, 0.3, 0.35)] { b.ton(t(Glocke, k, 1.46, 3.0, a, s, 0.7)); }
            b.hall(2.0, 0.18); b.fertig(0.55) }
        // Abschied: dieselben Töne abwärts, kürzer
        "abmelden" => { let mut b = Bild::neu(1.9);
            for (k, a) in [(50.0, 0.34), (57.0, 0.24)] { b.ton(t(Flaeche, k, 0.0, 1.2, a, 0.0, 0.4)); }
            for (i, (k, a)) in [(78.0, 0.5), (74.0, 0.52), (69.0, 0.5), (62.0, 0.54)].into_iter().enumerate() { b.ton(t(Glocke, k, i as f32 * 0.105, 1.15, a, 0.35 - i as f32 * 0.22, 0.42)); }
            b.hall(0.8, 0.0); b.fertig(0.5) }
        // Gerät kommt: zwei Töne hinauf; Gerät geht: dieselben hinunter
        "eingesteckt" => { let mut b = Bild::neu(0.95); b.ton(t(Holz, 69.0, 0.0, 0.5, 0.75, -0.15, 0.2)).ton(t(Holz, 74.0, 0.105, 0.6, 0.85, 0.15, 0.22)).ton(t(Glocke, 74.0, 0.105, 0.7, 0.26, 0.15, 0.3)); b.hall(0.5, 0.0); b.fertig(0.5) }
        "entfernt" => { let mut b = Bild::neu(0.95); b.ton(t(Holz, 74.0, 0.0, 0.5, 0.8, 0.15, 0.2)).ton(t(Holz, 69.0, 0.105, 0.6, 0.8, -0.15, 0.22)).ton(t(Glocke, 69.0, 0.105, 0.7, 0.2, -0.15, 0.3)); b.hall(0.5, 0.0); b.fertig(0.46) }
        // Mitteilung einer App: leise, ein Doppelschlag
        "mitteilung" => { let mut b = Bild::neu(1.3); b.ton(t(Glocke, 81.0, 0.0, 0.9, 0.5, -0.1, 0.32)).ton(t(Glocke, 86.0, 0.09, 1.0, 0.46, 0.1, 0.36)); b.hall(0.8, 0.0); b.fertig(0.36) }
        // Mitteilung vom System
        "hinweis" => { let mut b = Bild::neu(1.5); b.ton(t(Glocke, 74.0, 0.0, 1.0, 0.55, -0.15, 0.32)).ton(t(Glocke, 78.0, 0.1, 1.0, 0.46, 0.0, 0.34)).ton(t(Glocke, 81.0, 0.2, 1.1, 0.46, 0.15, 0.36)); b.hall(0.8, 0.0); b.fertig(0.42) }
        // Warnung: tiefer, fallend, zweimal; deutlich, aber kein Alarm
        "warnung" => { let mut b = Bild::neu(1.8); for ab in [0.0, 0.34] { b.ton(t(Holz, 65.0, ab, 0.5, 0.8, 0.0, 0.25)).ton(t(Glocke, 65.0, ab, 0.7, 0.4, 0.0, 0.3)).ton(t(Holz, 58.0, ab + 0.12, 0.6, 0.85, 0.0, 0.25)).ton(t(Glocke, 58.0, ab + 0.12, 0.9, 0.42, 0.0, 0.3)); } b.hall(0.7, 0.0); b.fertig(0.46) }
        // Etwas Längeres ist abgeschlossen
        "fertig" => { let mut b = Bild::neu(2.2); for (i, k) in [69.0, 74.0, 78.0, 86.0].into_iter().enumerate() { b.ton(t(Glocke, k, [0.0, 0.11, 0.22, 0.4][i], 1.6, 0.5 - i as f32 * 0.03, -0.3 + i as f32 * 0.2, 0.45)); } b.hall(1.2, 0.0); b.fertig(0.48) }
        _ => return None,
    })
}
/// Übliche Namen (freedesktop.org), damit auch andere Programme diese Klänge verwenden
pub const ALIAS: [(&str, &[&str]); 9] = [
    ("willkommen", &["system-bootup"]), ("anmelden", &["desktop-login", "service-login"]), ("abmelden", &["desktop-logout", "service-logout"]),
    ("eingesteckt", &["device-added", "device-added-media", "power-plug", "network-connectivity-established"]), ("entfernt", &["device-removed", "device-removed-media", "power-unplug", "network-connectivity-lost"]),
    ("mitteilung", &["message", "message-new-instant", "message-new-email", "message-attention", "window-attention"]), ("hinweis", &["dialog-information", "window-question", "dialog-question", "software-update-available"]),
    ("warnung", &["dialog-warning", "dialog-error", "battery-caution", "battery-low", "software-update-urgent", "suspend-error"]), ("fertig", &["complete", "completion-success", "trash-empty"])];

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn alle_sauber() {
        for n in NAMEN { let b = klang(n).unwrap(); let hoch = b.l.iter().chain(&b.r).fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(b.l.iter().chain(&b.r).all(|x| x.is_finite()) && hoch < 0.75 && hoch > 0.3, "{n}: Spitze {hoch}");
            // Kein Knacken: Anfang und Ende bei null, kein Gleichanteil, keine grossen Sprünge
            assert!(b.l[0].abs() < 0.01 && b.l.last().unwrap().abs() < 0.002, "{n}: {} {}", b.l[0], b.l.last().unwrap()); assert!((b.l.iter().sum::<f32>() / b.l.len() as f32).abs() < 0.002, "{n}: Gleichanteil");
            assert!(b.l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.3), "{n}: Sprung"); assert_eq!(b.wav().len(), 44 + b.l.len() * 4); }
    }
    #[test] fn kurz_genug() { for (n, max) in [("eingesteckt", 1.0), ("entfernt", 1.0), ("mitteilung", 1.4), ("hinweis", 1.6), ("warnung", 1.9), ("abmelden", 2.3), ("anmelden", 5.5), ("willkommen", 8.5)] { let s = klang(n).unwrap().sekunden(); assert!(s <= max && s > 0.3, "{n}: {s}") } }
    #[test] fn immer_gleich() { assert_eq!(klang("hinweis").unwrap().wav(), klang("hinweis").unwrap().wav()) }
    #[test] fn jeder_name_hat_einen_klang() { assert!(klang("gibt es nicht").is_none()); let mut alle: Vec<&str> = ALIAS.iter().flat_map(|a| a.1.iter().copied()).collect(); let n = alle.len(); alle.sort(); alle.dedup(); assert_eq!(alle.len(), n); assert!(ALIAS.iter().all(|a| NAMEN.contains(&a.0)) && ALIAS.len() == NAMEN.len()) }
}
