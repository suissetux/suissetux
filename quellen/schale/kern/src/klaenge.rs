// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Systemklänge: welcher Klang wann erlaubt ist und wie er für den gewählten Ausgang vorbereitet wird. Die Dateien rechnet `quellen/klang`.
use crate::einstellungen::Klaenge;
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};
pub const ORDNER: &str = "/usr/share/sounds/suissetux/stereo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Klang { Anmelden, Abmelden, Eingesteckt, Entfernt, Mitteilung, Hinweis, Warnung }
impl Klang {
    pub fn name(self) -> &'static str { match self { Self::Anmelden => "anmelden", Self::Abmelden => "abmelden", Self::Eingesteckt => "eingesteckt", Self::Entfernt => "entfernt", Self::Mitteilung => "mitteilung", Self::Hinweis => "hinweis", Self::Warnung => "warnung" } }
    pub fn erlaubt(self, k: &Klaenge) -> bool { k.an && k.laut > 0 && match self { Self::Anmelden | Self::Abmelden => k.anmelden, Self::Eingesteckt | Self::Entfernt => k.geraete, _ => k.mitteilungen } }
    /// Zu einer Mitteilung: Dringendes und alles mit Warnsymbol klingt anders, SuisseTux selbst anders als eine App
    pub fn zu_mitteilung(app: &str, symbol: &str, dringend: bool) -> Self {
        let s = symbol.to_lowercase(); if dringend || ["warning", "error", "critical", "battery-caution", "battery-low", "battery-empty"].iter().any(|w| s.contains(w)) { Self::Warnung } else if ["SuisseTux", "Sui-Software"].contains(&app) { Self::Hinweis } else { Self::Mitteilung }
    }
}
/// Kommt alles zugleich, klingt es nur einmal: Ein Laufwerk meldet sich als Gerät und kurz darauf noch als Laufwerk
#[derive(Debug, Default)]
pub struct Takt { zuletzt: Vec<(Klang, Instant)>, ruhe: Option<Instant> }
impl Takt {
    /// Für diese Zeit klingt nur noch eine Warnung, etwa gleich nach dem Standby, wenn sich alle Geräte neu melden
    pub fn ruhe(&mut self, jetzt: Instant, dauer: Duration) { let bis = jetzt + dauer; if self.ruhe.is_none_or(|r| r < bis) { self.ruhe = Some(bis) } }
    pub fn darf(&mut self, k: Klang, jetzt: Instant) -> bool {
        self.zuletzt.retain(|(_, t)| jetzt.duration_since(*t) < Duration::from_secs(4)); let warnt = k == Klang::Warnung;
        if !warnt && k != Klang::Abmelden && self.ruhe.is_some_and(|r| jetzt < r) { return false }
        let gleich = if matches!(k, Klang::Eingesteckt | Klang::Entfernt) { 3500 } else { 1200 };
        if self.zuletzt.iter().any(|(a, t)| { let her = jetzt.duration_since(*t).as_millis(); *a == k && her < gleich || !warnt && k != Klang::Abmelden && her < 350 }) { return false }
        self.zuletzt.push((k, jetzt)); true
    }
}
/// Stille vor dem Klang in Millisekunden: Ein Ausgang, der eben noch schlief, verschluckt sonst den Anfang. HDMI, S/PDIF und Bluetooth brauchen am längsten.
pub fn vorlauf(ausgang: &str) -> u32 { let a = ausgang.to_lowercase(); if ["hdmi", "displayport", "iec958", "spdif"].iter().any(|w| a.contains(w)) { 400 } else if a.starts_with("bluez") { 250 } else if a.contains(".usb-") { 180 } else { 40 } }
/// Stille am Schluss, damit der letzte Ton ganz ausklingt, bevor der Ausgang wieder schläft
const NACHLAUF: usize = 250;

/// Der Gruss beim Anmelden klingt, sobald der richtige Ausgang da ist, ohne weitere Pause. Unter Ubuntu brauchte es 1,6 s Ruhe und eine halbe bis ganze Sekunde Stille davor
/// (USB-Ton erschien erst nach dem Desktop, PipeWire leitete mitten im Klang um). Unter Debian seit dem 1.1.2027 versuchsweise ohne. Ist der Gruss wieder abgehackt: `RUHE` auf 1600 ms
#[derive(Debug, Default)]
pub struct Ausgangswache { stand: Vec<String>, seit: Option<Instant> }
impl Ausgangswache {
    /// So lange darf sich nichts mehr ändern
    const RUHE: Duration = Duration::ZERO;
    /// Fehlt der gewählte Ausgang (Lautsprecher aus, Kabel weg), geht es nach dieser Zeit mit dem vorhandenen weiter
    const GEDULD: Duration = Duration::from_secs(4);
    /// `stand`: alle Ausgänge, der aktive zuerst. `gewaehlt`: zuletzt vom Benutzer gewählter Ausgang. `offen`: Ein Tongerät ist angesteckt, aber noch nicht bereit. `her`: Zeit seit dem Start des Desktops
    pub fn bereit(&mut self, stand: Vec<String>, gewaehlt: Option<&str>, offen: bool, her: Duration, jetzt: Instant) -> bool {
        if self.seit.is_none() || self.stand != stand { self.stand = stand; self.seit = Some(jetzt) }
        let ruhig = self.seit.is_some_and(|s| jetzt.duration_since(s) >= Self::RUHE); let da = !offen && gewaehlt.is_none_or(|g| self.stand.first().is_some_and(|a| a == g)); ruhig && (da || her >= Self::GEDULD)
    }
}
/// Der gewählte Ausgang, wie ihn WirePlumber zwischen den Sitzungen behält
pub fn gewaehlter_ausgang() -> Option<String> {
    let o = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/state")))?; gewaehlt_aus(&std::fs::read_to_string(o.join("wireplumber/default-nodes")).ok()?)
}
fn gewaehlt_aus(t: &str) -> Option<String> { t.lines().find_map(|z| z.trim().strip_prefix("default.configured.audio.sink=")).map(|w| w.trim().to_string()).filter(|w| !w.is_empty()) }
/// Steckt ein USB-Tongerät, das der Kernel noch einrichtet?
pub fn usb_ton_offen() -> bool { usb_offen_in(Path::new("/sys/bus/usb/devices")) }
fn usb_offen_in(o: &Path) -> bool { std::fs::read_dir(o).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path().join("bInterfaceClass")).is_ok_and(|k| k.trim() == "01") && !e.path().join("driver").exists()) }
/// Aus einer WAV-Datei (16 Bit, Stereo, 48 kHz) eine leisere mit Stille davor
pub fn bereiten(wav: &[u8], laut: u32, stille_ms: u32) -> Option<Vec<u8>> {
    if wav.len() < 48 || &wav[..4] != b"RIFF" || &wav[36..40] != b"data" { return None }
    let g = (laut.min(100) as f32 / 100.0).powi(2); let still = stille_ms as usize * 48 * 4; let ton = &wav[44..44 + (wav.len() - 44) / 4 * 4]; let nach = NACHLAUF * 48 * 4; let n = (still + ton.len() + nach) as u32; let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(&wav[..4]); v.extend((36 + n).to_le_bytes()); v.extend(&wav[8..40]); v.extend(n.to_le_bytes()); v.resize(44 + still, 0);
    v.extend(ton.chunks_exact(2).flat_map(|b| ((i16::from_le_bytes([b[0], b[1]]) as f32 * g) as i16).to_le_bytes())); v.resize(44 + n as usize, 0); Some(v)
}
/// Legt den Klang fertig in den Laufzeitordner und nennt den Befehl dazu. `media.role=event`: So erscheint er in keiner Liste mit Lautstärken der Apps.
pub fn befehl(k: Klang, laut: u32, ausgang: &str) -> Option<Vec<String>> {
    let lauf = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("suissetux"); befehl_in(Path::new(ORDNER), &lauf, k, laut, ausgang)
}
fn befehl_in(quelle: &Path, lauf: &Path, k: Klang, laut: u32, ausgang: &str) -> Option<Vec<String>> {
    let still = vorlauf(ausgang); let ziel = lauf.join(format!("{}-{laut}-{still}.wav", k.name()));
    if !ziel.exists() { let v = bereiten(&std::fs::read(quelle.join(format!("{}.wav", k.name()))).ok()?, laut, still)?; std::fs::create_dir_all(lauf).ok()?;
        // Frühere Fassungen dieses Klangs mit anderer Lautstärke weg
        for e in std::fs::read_dir(lauf).ok()?.flatten() { if e.file_name().to_string_lossy().starts_with(&format!("{}-", k.name())) { let _ = std::fs::remove_file(e.path()); } }
        let neben = ziel.with_extension("neu"); std::fs::write(&neben, v).ok()?; std::fs::rename(neben, &ziel).ok()? }
    Some(["pw-play", "--latency", "60ms", "--properties", "{ media.name = \"SuisseTux\", media.role = \"event\", application.name = \"SuisseTux\" }"].map(String::from).into_iter().chain([ziel.to_string_lossy().into_owned()]).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn schalter() {
        let mut k = Klaenge::default(); assert!([Klang::Anmelden, Klang::Eingesteckt, Klang::Warnung].iter().all(|x| x.erlaubt(&k))); k.geraete = false; assert!(!Klang::Entfernt.erlaubt(&k) && Klang::Mitteilung.erlaubt(&k));
        k.an = false; assert!(![Klang::Anmelden, Klang::Abmelden, Klang::Warnung, Klang::Hinweis].iter().any(|x| x.erlaubt(&k))); assert!(!Klang::Warnung.erlaubt(&Klaenge { laut: 0, ..Default::default() }));
    }
    #[test] fn art_der_mitteilung() {
        let z = Klang::zu_mitteilung; assert_eq!(z("Firefox", "firefox", false), Klang::Mitteilung); assert_eq!(z("SuisseTux", "suisoftware", false), Klang::Hinweis); assert_eq!(z("Energieverwaltung", "battery-low", false), Klang::Warnung); assert_eq!(z("x", "", true), Klang::Warnung); assert_eq!(z("SuisseTux", "dialog-warning", false), Klang::Warnung);
    }
    #[test] fn nur_einmal() {
        let t0 = Instant::now(); let ms = |n| t0 + Duration::from_millis(n); let mut t = Takt::default();
        // Stick: erst als Gerät, 1,5 s später als Laufwerk; danach abziehen
        assert!(t.darf(Klang::Eingesteckt, ms(0)) && !t.darf(Klang::Eingesteckt, ms(1500)) && t.darf(Klang::Entfernt, ms(2500)) && t.darf(Klang::Eingesteckt, ms(6000)));
        // Zwei Mitteilungen auf einmal: eine; eine Warnung geht immer durch
        assert!(t.darf(Klang::Mitteilung, ms(20_000)) && !t.darf(Klang::Hinweis, ms(20_100)) && t.darf(Klang::Warnung, ms(20_150)));
        t.ruhe(ms(30_000), Duration::from_secs(8)); assert!(!t.darf(Klang::Eingesteckt, ms(33_000)) && t.darf(Klang::Warnung, ms(33_000)) && t.darf(Klang::Abmelden, ms(33_100)) && t.darf(Klang::Eingesteckt, ms(39_000)));
    }
    #[test] fn gruss_wartet_auf_den_ausgang() {
        let t0 = Instant::now(); let ms = Duration::from_millis; let v = |n: &[&str]| n.iter().map(|x| x.to_string()).collect::<Vec<_>>(); let usb = Some("alsa_output.usb-Karte");
        // Wie auf der echten Hardware: zuerst nur HDMI, nach 1,2 s kommt die USB-Karte und wird zum Ausgang. Dann klingt es sofort
        let mut w = Ausgangswache::default(); assert!(!w.bereit(v(&["hdmi"]), usb, false, ms(300), t0) && !w.bereit(v(&["hdmi"]), usb, false, ms(1100), t0 + ms(800))); let u = v(&["alsa_output.usb-Karte", "hdmi"]);
        assert!(w.bereit(u, usb, false, ms(1500), t0 + ms(1200)));
        // Beim ersten Anmelden ist noch nichts gewählt: Der vorhandene Ausgang genügt, ausser eine Karte wird noch eingerichtet
        let mut w = Ausgangswache::default(); w.bereit(v(&["hdmi"]), None, true, ms(0), t0); assert!(!w.bereit(v(&["hdmi"]), None, true, ms(2000), t0 + ms(2000)) && w.bereit(v(&["hdmi"]), None, false, ms(2000), t0 + ms(2000)));
        // Der gewählte Ausgang ist nicht da: nach vier Sekunden trotzdem
        let mut w = Ausgangswache::default(); w.bereit(v(&["hdmi"]), usb, false, ms(0), t0); assert!(!w.bereit(v(&["hdmi"]), usb, false, ms(3000), t0 + ms(3000)) && w.bereit(v(&["hdmi"]), usb, false, ms(4000), t0 + ms(4000)));
        assert_eq!(gewaehlt_aus("[default-nodes]\ndefault.configured.audio.sink=alsa_output.usb-Karte\ndefault.configured.audio.sink.0=x\n").as_deref(), usb); assert_eq!(gewaehlt_aus("default.configured.audio.sink=\n"), None);
        assert!(vorlauf("alsa_output.pci-0.hdmi-stereo") == 400 && vorlauf("alsa_output.pci-0.analog-stereo") == 40 && vorlauf("alsa_output.usb-Generic.analog-stereo") == 180);
        let o = std::env::temp_dir().join(format!("usbton-{}", std::process::id())); std::fs::create_dir_all(o.join("1-1:1.0")).unwrap(); std::fs::write(o.join("1-1:1.0/bInterfaceClass"), "01\n").unwrap(); assert!(usb_offen_in(&o)); std::fs::create_dir(o.join("1-1:1.0/driver")).unwrap(); assert!(!usb_offen_in(&o)); std::fs::remove_dir_all(o).unwrap();
    }
    #[test] fn vorbereitet() {
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0".to_vec(); w.extend([10_000i16, -10_000, 5000, 0].iter().flat_map(|x| x.to_le_bytes()));
        let v = bereiten(&w, 50, 10).unwrap(); assert_eq!(v.len(), 44 + (10 + NACHLAUF) * 192 + 8); assert_eq!(u32::from_le_bytes(v[40..44].try_into().unwrap()) as usize, v.len() - 44); assert_eq!(i16::from_le_bytes([v[44 + 1920], v[45 + 1920]]), 2500); assert!(v[44..44 + 1920].iter().all(|x| *x == 0));
        assert!(bereiten(b"kein Klang", 50, 0).is_none()); assert_eq!((vorlauf("alsa_output.pci-0000_01_00.1.hdmi-stereo"), vorlauf("alsa_output.usb-Generic_USB_Audio-00.HiFi_7_1__SPDIF__sink"), vorlauf("alsa_output.pci.analog-stereo")), (400, 400, 40));
        let o = std::env::temp_dir().join(format!("klang-{}", std::process::id())); std::fs::create_dir_all(o.join("q")).unwrap(); std::fs::write(o.join("q/hinweis.wav"), &w).unwrap(); let b = befehl_in(&o.join("q"), &o.join("l"), Klang::Hinweis, 70, "x").unwrap(); assert_eq!(b[0], "pw-play"); assert!(Path::new(b.last().unwrap()).exists());
        befehl_in(&o.join("q"), &o.join("l"), Klang::Hinweis, 30, "x").unwrap(); assert_eq!(std::fs::read_dir(o.join("l")).unwrap().count(), 1); assert!(befehl_in(&o.join("q"), &o.join("l"), Klang::Warnung, 30, "x").is_none()); std::fs::remove_dir_all(o).unwrap();
    }
}
