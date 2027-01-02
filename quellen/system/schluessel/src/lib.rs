// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Gemeinsames für „entsperren“ (beim Start) und „suissetux-schluessel“ (Verwaltung).  SPDX-License-Identifier: GPL-3.0-or-later
pub mod fido;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

/// Ein Laufwerk aus der Kernelzeile: rd.luks.name=<UUID>=<name>, dazu rd.luks.options
#[derive(Debug, PartialEq)]
pub struct Ziel { pub uuid: String, pub optionen: String }

pub fn uuid_gueltig(u: &str) -> bool {
    u.len() == 36 && u.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}
pub fn name_gueltig(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('.') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
pub fn ziel_aus_kernelzeile(zeile: &str, name: &str) -> Option<Ziel> {
    let uuid = zeile.split_whitespace().filter_map(|w| w.strip_prefix("rd.luks.name=")?.split_once('=')).filter(|(_, n)| *n == name).map(|(u, _)| u).last()?;
    if !uuid_gueltig(uuid) { return None; }
    let (mut eigene, mut alle) = (None, None);
    for w in zeile.split_whitespace().filter_map(|w| w.strip_prefix("rd.luks.options=")) {
        match w.split_once('=') {
            Some((u, o)) if uuid_gueltig(u) => if u.eq_ignore_ascii_case(uuid) { eigene = Some(o) },
            _ => alle = Some(w),
        }
    }
    Some(Ziel { uuid: uuid.into(), optionen: eigene.or(alle).unwrap_or("").into() })
}

/// Was zum Entsperren mit einem eingerichteten Sicherheitsschlüssel nötig ist (steht offen im LUKS2-Kopf)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marke { pub kennung: Vec<u8>, pub salz: Vec<u8>, pub rp: String, pub fach: String, pub beruehren: bool, pub finger: bool, pub pin: bool }
/// Was der LUKS2-Kopf über eingerichtete Sicherheitsschlüssel sagt
#[derive(Debug, Default, PartialEq)]
pub struct Kopf { pub fido2: usize, pub finger: bool, pub pin: bool, pub passwort: usize, pub marken: Vec<Marke> }

pub fn kopf_lesen(json: &str) -> Option<Kopf> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut k = Kopf::default();
    let mut belegt: Vec<&str> = vec![];
    if let Some(marken) = v["tokens"].as_object() {
        for m in marken.values() {
            belegt.extend(m["keyslots"].as_array().into_iter().flatten().filter_map(Value::as_str));
            if m["type"] == "systemd-fido2" {
                k.fido2 += 1;
                k.finger |= m["fido2-uv-required"] == true;
                k.pin |= m["fido2-clientPin-required"] == true;
                let roh = |n: &str| m[n].as_str().and_then(|t| STANDARD.decode(t).ok()).filter(|b| !b.is_empty());
                if let (Some(kennung), Some(salz)) = (roh("fido2-credential"), roh("fido2-salt")) {
                    k.marken.push(Marke { kennung, salz, rp: m["fido2-rp"].as_str().unwrap_or("io.systemd.cryptsetup").into(), fach: m["keyslots"][0].as_str().unwrap_or("").into(), beruehren: m["fido2-up-required"] != false, finger: m["fido2-uv-required"] == true, pin: m["fido2-clientPin-required"] == true });
                }
            }
        }
    }
    // Passwort-Zugang ist jedes Schlüsselfach, das zu keiner Marke gehört
    k.passwort = v["keyslots"].as_object()?.keys().filter(|f| !belegt.contains(&f.as_str())).count();
    Some(k)
}

/// Sind Schlüssel verschiedener Art eingerichtet (einer mit Finger, einer mit PIN, einer nur zum Antippen)?
pub fn gemischt(marken: &[Marke]) -> bool { marken.windows(2).any(|w| (w[0].finger, w[0].pin) != (w[1].finger, w[1].pin)) }
/// Es zählt nur, was die eingesteckten Schlüssel verlangen, nicht alles, was für dieses Laufwerk je eingerichtet wurde. Sonst fragte der Start beim einen nach der Art des anderen.
/// `kennt[Schlüssel][Marke]`: gehört dazu, gehört nicht dazu, keine Auskunft. `None`: keiner der eingesteckten gehört zu diesem Laufwerk. Bei Unklarheit bleibt alles, wie es ist.
pub fn passend(kopf: Kopf, kennt: &[Vec<Option<bool>>]) -> Option<Kopf> {
    if kopf.marken.len() != kopf.fido2 || kennt.is_empty() { return Some(kopf) }
    let ja: Vec<bool> = (0..kopf.marken.len()).map(|i| kennt.iter().any(|k| k.get(i) == Some(&Some(true)))).collect();
    if !ja.contains(&true) { return if kennt.iter().all(|k| k.iter().all(|x| *x == Some(false))) { None } else { Some(kopf) } }
    let marken: Vec<Marke> = kopf.marken.into_iter().zip(ja).filter_map(|(m, j)| j.then_some(m)).collect();
    Some(Kopf { fido2: marken.len(), finger: marken.iter().any(|m| m.finger), pin: marken.iter().any(|m| m.pin), passwort: kopf.passwort, marken })
}

/// Warum ein Versuch mit dem Schlüssel scheiterte
#[derive(Debug, PartialEq)]
pub enum Fehler { Gesperrt, FalscherFinger, Anderes }
pub fn fehler_lesen(text: &str) -> Fehler {
    if ["FIDO_ERR_UV_BLOCKED", "UV is blocked", "token is blocked"].iter().any(|t| text.contains(t)) { Fehler::Gesperrt }
    else if text.contains("FIDO_ERR_UV_INVALID") { Fehler::FalscherFinger }
    else { Fehler::Anderes }
}

/// Alle eingesteckten Schlüssel haben abgelehnt, weil keiner für dieses Laufwerk eingerichtet ist. Die zweite Meldung schreibt systemd erst, wenn es jeden gefragt hat:
/// Steckt neben einem fremden auch der richtige, kommt sie nicht. Danach fragte systemd still denselben Schlüssel noch einmal, ohne Hinweis auf das Passwort.
pub fn alle_fremd(text: &str) -> bool { text.contains("needed credentials not present") && text.contains("Security token not present for unlocking") }

/// systemd-cryptenroll legt das Geheimnis des Schlüssels als Base64-Text in das Schlüsselfach
pub fn als_passwort(geheimnis: &[u8]) -> String { STANDARD.encode(geheimnis) }

/// Bei so vielen Fingerversuchen fragt der Start den Schlüssel höchstens
pub const VERSUCHE: u32 = 3;
/// Nummer des ersten Versuchs. Ein Schlüssel mit Fingerabdruck zählt Fehlversuche auch über Neustarts hinweg: Hat er nur noch zwei übrig, beginnt die Anzeige bei „Versuch 2 von 3“.
/// `None`: gesperrt, der Schlüssel nimmt erst nach seiner PIN wieder einen Finger an.
pub fn erster_versuch(uebrig: Option<u32>) -> Option<u32> { match uebrig { Some(0) => None, Some(n) if n < VERSUCHE => Some(VERSUCHE - n + 1), _ => Some(1) } }
/// Nach acht falschen PIN ist ein Schlüssel für immer gesperrt. Der Start lässt darum immer drei Versuche übrig, dann hilft nur noch das Passwort.
pub fn pin_erlaubt(uebrig: Option<u32>) -> bool { uebrig.is_some_and(|n| n > 3) }
/// Kann die Eingabe eine PIN sein? (4 bis 63 Byte, so verlangt es FIDO2)
pub fn pin_moeglich(p: &str) -> bool { p.chars().count() >= 4 && p.len() <= 63 }

/// So viele Versuche hat ein FIDO2-Schlüssel nach jeder richtigen PIN
pub const PIN_VOLL: u32 = 8;
/// Sieht eher nach der PIN aus als nach dem Passwort der Festplatte
pub fn kurze_zahl(p: &str) -> bool { (4..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) }

/// Suche nach dem Schlüssel beenden: am USB tut sich seit 0,8 s nichts mehr und der Kernel läuft schon 2 s, spätestens aber nach 4 s.
/// `offen`: Ein Gerät ist schon da, aber noch nicht benutzbar. Dann gilt Stille nicht als Ende, und die Suche dauert höchstens 6 s.
pub fn warten_vorbei(gesucht: std::time::Duration, ruhig: std::time::Duration, seit_start_s: u64, offen: bool) -> bool { gesucht.as_millis() >= if offen { 6000 } else { 4000 } || (!offen && ruhig.as_millis() >= 800 && seit_start_s >= 2) }
/// Was am USB hängt, und ob der Kernel noch mit einem Gerät beschäftigt ist, das ein Schlüssel sein könnte. `sys` ist /sys.
/// Hängen viele Geräte am PC, liegen zwischen dem Erkennen eines Schlüssels und seiner Gerätedatei (hidraw) gut zwei Sekunden, in denen sich an den Namen nichts ändert.
/// Nie `bConfigurationValue` lesen: Das wartet, bis der Kernel mit dem Gerät fertig ist, und hielte die ganze Suche an.
pub fn usb_stand(sys: &std::path::Path) -> (Vec<String>, bool) {
    let namen = |o: &std::path::Path| std::fs::read_dir(o).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    let ort = sys.join("bus/usb/devices"); let mut g = namen(&ort);
    let ist = |n: &str, datei: &str, soll: &str| std::fs::read_to_string(ort.join(n).join(datei)).is_ok_and(|w| w.trim() == soll);
    let offen = g.iter().filter(|n| n.contains('-')).any(|n| if n.contains(':') {
        // Eingabegerät, aber weder Tastatur noch Maus: So melden sich Sicherheitsschlüssel. Die Gerätedatei liegt unter <Anschluss>/0003:…/hidraw
        ist(n, "bInterfaceClass", "03") && ist(n, "bInterfaceSubClass", "00") && ist(n, "bInterfaceProtocol", "00") && !namen(&ort.join(n)).iter().any(|k| !namen(&ort.join(n).join(k).join("hidraw")).is_empty())
    } else { let vor = format!("{n}:"); !g.iter().any(|a| a.starts_with(&vor)) });
    g.extend(namen(&sys.join("class/hidraw"))); g.sort(); (g, offen)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zahl_oder_passwort() { assert!(kurze_zahl("1234") && kurze_zahl("12345678")); assert!(!kurze_zahl("123") && !kurze_zahl("123456789") && !kurze_zahl("12a4") && !kurze_zahl("") && !kurze_zahl("１２３４")) }
    const U: &str = "1b4e28ba-2fa1-11d2-883f-0016d3cca427";
    #[test] fn kernelzeile() {
        let z = format!("quiet rd.luks.name={U}=cryptroot rd.luks.options=password-cache=no,tries=0,discard root=/dev/mapper/cryptroot");
        assert_eq!(ziel_aus_kernelzeile(&z, "cryptroot"), Some(Ziel { uuid: U.into(), optionen: "password-cache=no,tries=0,discard".into() }));
        assert_eq!(ziel_aus_kernelzeile(&z, "root"), None);
        let z = format!("rd.luks.name={U}=a rd.luks.options=discard rd.luks.options={U}=x=1,y");
        assert_eq!(ziel_aus_kernelzeile(&z, "a").unwrap().optionen, "x=1,y");
        assert_eq!(ziel_aus_kernelzeile("rd.luks.name=../../x=a", "a"), None);
        assert_eq!(ziel_aus_kernelzeile("", "a"), None);
    }
    #[test] fn warten() {
        let ms = std::time::Duration::from_millis; let v = |g, r, s| warten_vorbei(ms(g), ms(r), s, false); let o = |g, r, s| warten_vorbei(ms(g), ms(r), s, true);
        assert!(!v(700, 700, 5) && !v(900, 900, 1) && v(900, 800, 2) && !v(3900, 100, 9) && v(4000, 0, 9));
        // Ein erkanntes, noch nicht bereites Gerät hält die Suche offen, aber nie ewig
        assert!(!o(900, 800, 2) && !o(4000, 3000, 9) && !o(5900, 5900, 9) && o(6000, 0, 9));
    }
    /// Ein Schlüssel ist erkannt, lange bevor man ihn benutzen kann. Genau dort gab der Start früher auf
    #[test] fn erkannt_aber_noch_nicht_bereit() {
        let t = std::env::temp_dir().join(format!("usb-stand-{}", std::process::id())); let _ = std::fs::remove_dir_all(&t); let u = t.join("bus/usb/devices");
        let anschluss = |n: &str, k: &str, s: &str, p: &str| { let o = u.join(n); std::fs::create_dir_all(&o).unwrap(); for (d, w) in [("bInterfaceClass", k), ("bInterfaceSubClass", s), ("bInterfaceProtocol", p)] { std::fs::write(o.join(d), format!("{w}\n")).unwrap() } };
        std::fs::create_dir_all(u.join("usb5")).unwrap(); anschluss("5-0:1.0", "09", "00", "00"); assert!(!usb_stand(&t).1, "nur der Anschluss selbst");
        std::fs::create_dir_all(u.join("5-3")).unwrap(); anschluss("5-3:1.0", "03", "01", "02"); assert!(!usb_stand(&t).1, "auf eine Maus wartet niemand");
        std::fs::create_dir_all(u.join("5-1")).unwrap(); assert!(usb_stand(&t).1, "Gerät ohne Anschlüsse: der Kernel ist noch dabei");
        anschluss("5-1:1.0", "03", "00", "00"); anschluss("5-1:1.1", "0b", "00", "00"); let vorher = usb_stand(&t); assert!(vorher.1, "erkannt, aber noch ohne Gerätedatei");
        std::fs::create_dir_all(u.join("5-1:1.0/0003:1234:5678.0001/hidraw/hidraw0")).unwrap(); std::fs::create_dir_all(t.join("class/hidraw/hidraw0")).unwrap();
        let nachher = usb_stand(&t); assert!(!nachher.1 && nachher.0 != vorher.0, "bereit"); let _ = std::fs::remove_dir_all(&t);
    }
    #[test] fn namen() { assert!(name_gueltig("cryptroot")); for n in ["", "a/b", "../x", ".", "a b", "ä"] { assert!(!name_gueltig(n), "{n}"); } }
    #[test] fn kopf() {
        let j = r#"{"keyslots":{"0":{},"1":{}},"tokens":{"0":{"type":"systemd-fido2","keyslots":["1"],"fido2-uv-required":true,"fido2-clientPin-required":false}}}"#;
        assert_eq!(kopf_lesen(j), Some(Kopf { fido2: 1, finger: true, pin: false, passwort: 1, marken: vec![] }));
        let j = r#"{"keyslots":{"1":{}},"tokens":{"0":{"type":"systemd-fido2","keyslots":["1"]}}}"#;
        assert_eq!(kopf_lesen(j).unwrap().passwort, 0);
        assert_eq!(kopf_lesen("kaputt"), None);
    }
    #[test] fn marke() {
        let j = r#"{"keyslots":{"0":{},"1":{}},"tokens":{"0":{"type":"systemd-fido2","keyslots":["1"],"fido2-credential":"AQID","fido2-salt":"BAU=","fido2-rp":"io.systemd.cryptsetup","fido2-uv-required":true,"fido2-up-required":true}}}"#;
        assert_eq!(kopf_lesen(j).unwrap().marken, vec![Marke { kennung: vec![1, 2, 3], salz: vec![4, 5], rp: "io.systemd.cryptsetup".into(), fach: "1".into(), beruehren: true, finger: true, pin: false }]);
        assert_eq!(als_passwort(&[1, 2, 3, 4]), "AQIDBA==");
    }
    #[test] fn nur_der_eingesteckte_zaehlt() {
        let m = |n: u8, finger, pin| Marke { kennung: vec![n], salz: vec![n], rp: "r".into(), fach: n.to_string(), beruehren: true, finger, pin }; let marken = vec![m(1, true, false), m(2, false, true), m(3, false, false)];
        let k = || Kopf { fido2: 3, finger: true, pin: true, passwort: 1, marken: marken.clone() }; let (j, n) = (Some(true), Some(false)); let art = |k: Option<Kopf>| k.map(|k| (k.finger, k.pin, k.marken.len()));
        assert!(gemischt(&marken) && !gemischt(&marken[..1]) && !gemischt(&[]) && !gemischt(&[m(1, false, true), m(2, false, true)]));
        assert_eq!([vec![vec![j, n, n]], vec![vec![n, j, n]], vec![vec![n, n, j]], vec![vec![n, n, n]], vec![vec![n, n, n], vec![n, j, n]], vec![vec![j, n, n], vec![n, j, n]], vec![vec![None, j, n]], vec![vec![None, n, n]], vec![]].map(|x| art(passend(k(), &x))),
            [Some((true, false, 1)), Some((false, true, 1)), Some((false, false, 1)), None, Some((false, true, 1)), Some((true, true, 2)), Some((false, true, 1)), Some((true, true, 3)), Some((true, true, 3))]);
        assert_eq!(art(passend(Kopf { fido2: 4, ..k() }, &[vec![n, n, n]])), Some((true, true, 3)));
    }
    #[test] fn zaehler() {
        assert_eq!([None, Some(8), Some(3), Some(2), Some(1), Some(0)].map(erster_versuch), [Some(1), Some(1), Some(1), Some(2), Some(3), None]);
        assert_eq!([None, Some(8), Some(4), Some(3), Some(0)].map(pin_erlaubt), [false, true, true, false, false]);
        assert!(pin_moeglich("1234") && !pin_moeglich("123") && !pin_moeglich(&"a".repeat(64)));
    }
    #[test] fn fehler() {
        assert_eq!(fehler_lesen("Failed: FIDO_ERR_UV_INVALID"), Fehler::FalscherFinger);
        assert_eq!(fehler_lesen("Verification of security token is blocked, please remove/reinsert token.\nFailed to unlock LUKS volume with FIDO2 token: Owner died"), Fehler::Gesperrt);
        assert_eq!(fehler_lesen(""), Fehler::Anderes);
        let erster = "Please verify user on security token to unlock.\nWrong security token; needed credentials not present on token.\n";
        assert!(!alle_fremd(erster) && !alle_fremd("") && !alle_fremd("Security token not present for unlocking volume X, please plug it in."));
        assert!(alle_fremd(&format!("{erster}Security token not present for unlocking volume SuisseTux (cryptroot), please plug it in.\n")));
    }
}
