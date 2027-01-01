// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tongeräte: verständliche Namen und was eine Soundkarte an Lautsprecher-Anordnungen kann
use crate::{t, tf};

/// Name eines Ausgangs oder Mikrofons. `knoten` ist die Kennung in PipeWire, `anschluss` die aktive Buchse, `spitzname` bei HDMI der Name des Bildschirms.
pub fn geraetename(knoten: &str, beschreibung: &str, anschluss: &str, spitzname: &str, karte: &str) -> String {
    if !knoten.starts_with("alsa_") { return if beschreibung.is_empty() { knoten.into() } else { beschreibung.into() } }
    let ende = knoten.rsplit('.').next().unwrap_or("").to_lowercase(); let buchse = anschluss.to_lowercase(); let ein = knoten.starts_with("alsa_input"); let hat = |w: &str| ende.contains(w); let steckt = |w: &str| buchse.contains(w);
    let karte = karte.trim(); let mit = |n: &str| if karte.is_empty() || karte.eq_ignore_ascii_case(n) { n.to_string() } else { format!("{n} – {karte}") };
    if hat("hdmi") { let s = spitzname.trim(); let bild = !s.is_empty() && !s.eq_ignore_ascii_case(karte) && !["hdmi", "hda ", "displayport"].iter().any(|w| s.to_lowercase().starts_with(w)); return if bild { tf("{} (HDMI/DisplayPort)", s) } else { mit("HDMI/DisplayPort") } }
    if hat("spdif") || hat("iec958") { return mit(t(if ein { "Digitaleingang (S/PDIF)" } else { "Digital (S/PDIF)" })) }
    let analog = ende.starts_with("analog") || hat("fallback") || hat("stereo") || hat("surround");
    for (w, n) in [("headset", "Headset"), ("headphone", "Kopfhörer"), ("speaker", "Lautsprecher"), ("lineout", "Lautsprecher"), ("line", if ein { "Line-Eingang" } else { "Lautsprecher" }), ("mic", "Mikrofon")] { if hat(w) || analog && steckt(w) { return mit(t(n)) } }
    if analog { return mit(t(if ein { "Mikrofon" } else { "Lautsprecher" })) } if beschreibung.is_empty() { knoten.into() } else { beschreibung.into() }
}
/// Betriebsart einer Karte zerlegt: Art des Ausgangs, Zahl der Kanäle, Eingang dazu
#[derive(Clone, Debug, PartialEq)]
pub struct Anordnung { pub art: String, pub kanaele: u8, pub eingang: String }
pub fn anordnung(profil: &str) -> Option<Anordnung> {
    if let Some(r) = profil.strip_prefix("output:") {
        let (aus, ein) = r.split_once("+input:").unwrap_or((r, "")); let (art, kanaele) = [("surround-21", 3), ("surround-40", 4), ("surround-41", 5), ("surround-50", 5), ("surround-51", 6), ("surround-71", 8), ("surround71", 8), ("surround", 6), ("stereo", 2)].into_iter().find(|(m, _)| aus.contains(m)).map(|(m, k)| (aus.replacen(m, "*", 1), k))?;
        return Some(Anordnung { art: art.replace("-ac3", "").replace("-dts", ""), kanaele, eingang: ein.into() })
    }
    if profil == "off" || profil == "pro-audio" || profil.starts_with("input:") || profil.contains(':') { return None }
    // Profile von ALSA (UCM): „HiFi“, „HiFi 5+1“, „HiFi 7+1“, manchmal mit den Geräten in Klammern
    let (n, zusatz) = profil.split_once(" (").unwrap_or((profil, "")); let (art, kanaele) = [("5+1", 6), ("7+1", 8), ("5.1", 6), ("7.1", 8)].into_iter().find_map(|(m, k)| n.strip_suffix(m).map(|a| (a.trim_end_matches([' ', '_']), k))).unwrap_or((n, 2)); Some(Anordnung { art: art.into(), kanaele, eingang: zusatz.into() })
}
/// So heisst eine Anordnung mit so vielen Kanälen
pub fn anordnungsname(kanaele: u8) -> &'static str { match kanaele { 1 => "Mono", 2 => "Stereo", 3 => "2.1", 4 => "4.0", 5 => "5.0", 6 => "5.1", 7 => "6.1", 8 => "7.1", _ => "Stereo" } }
/// Welche Anordnungen neben der jetzigen gehen, mit dem Profil dazu. `profile`: Name und Rang. Leer, wenn es nichts zu wählen gibt.
pub fn anordnungen(profile: &[(String, u32)], jetzt: &str) -> Vec<(u8, String)> {
    let Some(a) = anordnung(jetzt) else { return vec![] }; let mut v: Vec<(u8, bool, u32, &str)> = profile.iter().filter_map(|(n, rang)| anordnung(n).filter(|x| x.art == a.art && matches!(x.kanaele, 2 | 4 | 6 | 8)).map(|x| (x.kanaele, x.eingang == a.eingang, *rang, n.as_str()))).collect();
    // Gleicher Eingang geht vor, dann der höhere Rang
    v.sort_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1)).then(y.2.cmp(&x.2))); v.dedup_by_key(|x| x.0); if v.len() < 2 { return vec![] } v.into_iter().map(|x| (x.0, if x.0 == a.kanaele { jetzt.into() } else { x.3.into() })).collect()
}
/// Gerät im Namen eines Knotens: „…HiFi_7_1__SPDIF__sink“ → „SPDIF“
pub fn knotengeraet(knoten: &str) -> Option<&str> { let v: Vec<&str> = knoten.rsplit('.').next()?.split("__").collect(); (v.len() >= 3).then(|| v[v.len() - 2]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn namen() {
        let n = |k: &str, b: &str, a: &str, s: &str, c: &str| geraetename(k, b, a, s, c); let usb = "alsa_output.usb-Generic_USB_Audio-00.";
        assert_eq!(n(&format!("{usb}iec958-stereo"), "USB Audio Digitales Stereo (IEC958)", "iec958-stereo-output", "USB Audio", "USB Audio"), "Digital (S/PDIF) – USB Audio");
        assert_eq!(n(&format!("{usb}HiFi_7_1__SPDIF__sink"), "USB Audio S/PDIF Output", "[Out] SPDIF", "", "USB Audio"), "Digital (S/PDIF) – USB Audio");
        assert_eq!(n(&format!("{usb}HiFi_7_1__Speaker__sink"), "USB Audio Speakers", "[Out] Speaker", "", "USB Audio"), "Lautsprecher – USB Audio"); assert_eq!(n(&format!("{usb}HiFi__Headphones__sink"), "USB Audio Front Headphones", "", "", "USB Audio"), "Kopfhörer – USB Audio");
        assert_eq!(n("alsa_output.pci-0000_01_00.1.hdmi-stereo", "GB203 High Definition Audio Controller Digitales Stereo (HDMI)", "hdmi-output-0", "LG ULTRAWIDE+", "HDA NVidia"), "LG ULTRAWIDE+ (HDMI/DisplayPort)"); assert_eq!(n("alsa_output.pci-0000_01_00.1.hdmi-stereo", "x", "hdmi-output-0", "HDA NVidia", "HDA NVidia"), "HDMI/DisplayPort – HDA NVidia");
        assert_eq!(n("alsa_output.pci-0000_00_1f.3.analog-stereo", "Intern", "analog-output-headphones", "", "HDA Intel PCH"), "Kopfhörer – HDA Intel PCH"); assert_eq!(n("alsa_input.usb-Cam-02.mono-fallback", "LifeCam Mono", "analog-input-mic", "", "LifeCam Cinema"), "Mikrofon – LifeCam Cinema"); assert_eq!(n("alsa_input.usb-x-00.HiFi__Line__source", "USB Audio Line Input", "", "", ""), "Line-Eingang");
        assert_eq!(n("bluez_output.AA_BB.1", "Bose QC45", "headphone-output", "", ""), "Bose QC45"); assert_eq!(n("auto_null", "Dummy-Ausgabe", "", "", ""), "Dummy-Ausgabe");
    }
    #[test] fn raumklang() {
        let p = |v: &[(&str, u32)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>(); let ucm = p(&[("off", 0), ("HiFi", 8000), ("HiFi 5+1", 7900), ("HiFi 7+1", 7800), ("pro-audio", 1)]);
        assert_eq!(anordnungen(&ucm, "HiFi 7+1"), [(2, "HiFi".to_string()), (6, "HiFi 5+1".into()), (8, "HiFi 7+1".into())]); assert!(anordnungen(&ucm, "off").is_empty());
        let acp = p(&[("output:analog-stereo+input:analog-stereo", 6565), ("output:analog-stereo+input:iec958-stereo", 6555), ("output:analog-stereo", 6500), ("output:iec958-stereo+input:iec958-stereo", 5555), ("output:analog-surround-21+input:analog-stereo", 1365), ("output:analog-surround-51+input:analog-stereo", 1365), ("output:analog-surround-51", 1300), ("output:analog-surround-71+input:iec958-stereo", 1255), ("output:analog-surround-71", 1200)]);
        assert_eq!(anordnungen(&acp, "output:analog-stereo+input:analog-stereo"), [(2, "output:analog-stereo+input:analog-stereo".to_string()), (6, "output:analog-surround-51+input:analog-stereo".into()), (8, "output:analog-surround-71+input:iec958-stereo".into())]); assert!(anordnungen(&acp, "output:iec958-stereo+input:iec958-stereo").is_empty());
        let hdmi = p(&[("output:hdmi-stereo", 5900), ("output:hdmi-surround", 800), ("output:hdmi-surround71", 800), ("output:hdmi-stereo-extra1", 5700), ("output:hdmi-surround71-extra1", 600)]); assert_eq!(anordnungen(&hdmi, "output:hdmi-stereo").iter().map(|x| x.0).collect::<Vec<_>>(), [2, 6, 8]); assert_eq!(anordnungen(&hdmi, "output:hdmi-stereo-extra1").iter().map(|x| x.0).collect::<Vec<_>>(), [2, 8]);
        assert_eq!(knotengeraet("alsa_output.usb-Generic_USB_Audio-00.HiFi_7_1__SPDIF__sink"), Some("SPDIF")); assert_eq!(knotengeraet("alsa_output.pci-0000_01_00.1.hdmi-stereo"), None);
    }
}
