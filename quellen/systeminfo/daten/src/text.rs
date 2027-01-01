// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alles, was Geräte über sich sagen, gilt als nicht vertrauenswürdig: kurz halten, Steuerzeichen weg, nie als Befehl verwenden.

/// Eine Zeile mit höchstens `n` Zeichen, ohne Steuer- und unsichtbare Zeichen
pub fn sauber(s: &str, n: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || c.is_whitespace() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fffd}') { ' ' } else { c }).take(n * 4).collect();
    let mut a = String::new(); let mut l = 0; for w in t.split(' ').filter(|w| !w.is_empty()) { let k = w.chars().count(); if l + k + (l > 0) as usize > n { if l == 0 { a.extend(w.chars().take(n)) } break }
    if l > 0 { a.push(' '); l += 1 } a.push_str(w); l += k }
    a.trim_end_matches(':').trim().to_string()
}
/// Maskierte Zeichen aus der udev-Datenbank: `EFI\x20System`
pub fn udev(s: &str) -> String {
    let b = s.as_bytes(); let (mut v, mut i) = (vec![], 0);
    while i < b.len() { if b[i..].starts_with(b"\\x") && let Some(w) = s.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(w); i += 4 } else { v.push(b[i]); i += 1 } }
    sauber(&String::from_utf8_lossy(&v), 60)
}
/// Leere Angaben, die Hersteller stehen lassen
pub fn platzhalter(s: &str) -> bool { let k = s.trim().to_lowercase(); k.is_empty() || ["to be filled by o.e.m.", "default string", "system product name", "system version", "system manufacturer", "not specified", "not applicable", "unknown", "none", "o.e.m.", "x.x", "n/a"].contains(&k.as_str()) }

/// Marken mit eigenem Feld. Der Name steht im Feld, solange kein Original-Logo mitgeliefert wird.
/// (Kurzname, so beginnt der Hersteller oder das Modell in Kleinbuchstaben)
const MARKEN: &[(&str, &[&str])] = &[
    ("AMD", &["amd", "advanced micro devices", "authenticamd"]), ("NVIDIA", &["nvidia"]), ("Intel", &["intel", "genuineintel"]), ("ASUS", &["asus", "asustek"]), ("MSI", &["micro-star", "msi"]), ("Gigabyte", &["gigabyte"]), ("ASRock", &["asrock"]), ("Zotac", &["zotac"]),
    ("Corsair", &["corsair"]), ("Kingston", &["kingston"]), ("Samsung", &["samsung"]), ("Crucial", &["crucial", "ct1000", "ct2000", "ct500"]), ("Micron", &["micron"]), ("WD", &["wd ", "wdc", "wd_", "western digital"]), ("Seagate", &["seagate"]), ("SanDisk", &["sandisk"]), ("Toshiba", &["toshiba"]), ("Kioxia", &["kioxia"]), ("SK hynix", &["sk hynix", "hynix", "skhynix"]), ("Lexar", &["lexar"]), ("G.Skill", &["g skill", "g.skill", "gskill"]),
    ("MediaTek", &["mediatek"]), ("Realtek", &["realtek"]), ("Qualcomm", &["qualcomm"]), ("Broadcom", &["broadcom"]), ("LG", &["lg ", "lg electronics", "goldstar"]), ("Dell", &["dell"]), ("HP", &["hp ", "hp inc", "hewlett"]), ("Lenovo", &["lenovo"]), ("Acer", &["acer"]), ("BenQ", &["benq"]), ("Eizo", &["eizo"]), ("AOC", &["aoc"]), ("Philips", &["philips"]), ("Apple", &["apple"]),
    ("Logitech", &["logitech"]), ("Microsoft", &["microsoft"]), ("Yubico", &["yubico", "yubikey"]), ("Brother", &["brother"]), ("Canon", &["canon"]), ("Epson", &["epson", "seiko epson"]), ("Sony", &["sony"]), ("Razer", &["razer"]), ("Valve", &["valve"]), ("Synology", &["synology"]), ("KDE", &["kde", "kwin"]), ("Ubuntu", &["ubuntu"]), ("Noctua", &["noctua"]), ("Framework", &["framework"]), ("Medion", &["medion"]), ("HyperX", &["hyperx"]), ("Elgato", &["elgato"]), ("Cooler Master", &["cooler master"]), ("NZXT", &["nzxt"]), ("Wacom", &["wacom"]), ("TP-Link", &["tp-link", "tp link"]), ("Bose", &["bose"]), ("Sennheiser", &["sennheiser"]), ("JBL", &["jbl"]), ("QNAP", &["qnap"]),
];
/// Kurzname der Marke, wenn sie bekannt ist; sonst bleibt das Feld weg
pub fn marke(s: &str) -> Option<String> { let k = format!("{} ", s.trim().to_lowercase()); MARKEN.iter().find(|m| m.1.iter().any(|a| k.starts_with(a) && (a.ends_with([' ', '_']) || a.chars().last().is_some_and(|c| c.is_ascii_digit()) || !k[a.len()..].starts_with(|c: char| c.is_alphabetic())))).map(|m| m.0.to_string()) }
/// Hersteller kurz: „ASUSTeK COMPUTER INC.“ wird „ASUS“
pub fn hersteller(s: &str) -> String { marke(s).unwrap_or_else(|| { let mut t = s.trim(); for e in [" INC.", " Inc.", ", Inc", " Inc", " Ltd.", " Ltd", " Co.,", " Co.", " Corp.", " Corporation", " Corp", " GmbH", " AG", " LLC", ","] { t = t.strip_suffix(e).unwrap_or(t).trim_end() } t.to_string() }) }
/// Hersteller und Modell zu einem Namen, ohne Doppelungen und Warenzeichen: „Microsoft“, „Microsoft® LifeCam Cinema(TM)“ wird „Microsoft LifeCam Cinema“
/// Der Kernel setzt den Hersteller vor den Namen, auch wenn er dort schon steht: „Logitech Logitech G“
fn einmal(m: String) -> String { match m.split_once(' ') { Some((a, r)) if r.split(' ').next().is_some_and(|b| a.eq_ignore_ascii_case(b)) => r.into(), _ => m } }
pub fn geraetename(h: &str, m: &str) -> String {
    let klar = |s: &str| { let mut s = s.replace('_', " "); for w in ["(R)", "(TM)", "(r)", "(tm)", "®", "™"] { s = s.replace(w, "") } sauber(&s, 60) }; let (h, m) = (hersteller(&klar(h)), einmal(klar(m))); if m.is_empty() { return if platzhalter(&h) || h == "Generic" { String::new() } else { h } }
    // Die Marke in ihrer üblichen Schreibweise: „KINGSTON SKC3000S“ wird „Kingston SKC3000S“
    if let (Some(k), Some((a, r))) = (marke(&m), m.split_once(' ')) && a.eq_ignore_ascii_case(&k) { return format!("{k} {r}") }
    if h.is_empty() || platzhalter(&h) || ["generic", "usb", "ata"].contains(&h.to_lowercase().as_str()) || h.starts_with("0x") || h.starts_with("Linux ") || m.to_lowercase().starts_with(&h.to_lowercase()) || h.to_lowercase().split(' ').next().is_some_and(|a| m.to_lowercase().starts_with(&format!("{a} "))) { m } else { format!("{h} {m}") }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn geraete() { for (h, m, n) in [("Microsoft", "Microsoft® LifeCam Cinema(TM)", "Microsoft LifeCam Cinema"), ("", "KINGSTON SKC3000S", "Kingston SKC3000S"), ("Logitech", "USB Receiver", "Logitech USB Receiver"), ("Generic", "USB Audio", "USB Audio"), ("AsusTek Computer Inc.", "Laser Mouse", "ASUS Laser Mouse"), ("Yubico", "YubiKey OTP+FIDO+CCID", "Yubico YubiKey OTP+FIDO+CCID"), ("SanDisk", "", "SanDisk"), ("", "QEMU QEMU USB Tablet", "QEMU USB Tablet"), ("", "", "")] { assert_eq!(geraetename(h, m), n) } }
    #[test] fn saeubern() {
        assert_eq!(sauber("  Böser\u{1b}[31m\nName\t\u{202e}x\0 ", 40), "Böser [31m Name x"); assert_eq!(sauber(&"ä".repeat(5000), 10), "ä".repeat(10)); assert_eq!(sauber("ein zwei drei", 9), "ein zwei"); assert_eq!(sauber("\0\0", 5), ""); assert_eq!(sauber("LifeCam:", 20), "LifeCam");
        assert_eq!(udev("EFI\\x20System\\x20Partition"), "EFI System Partition"); assert_eq!(udev("a\\xzz\\x"), "a\\xzz\\x"); assert_eq!(udev("Büro\\xc3"), "Büro");
    }
    #[test] fn marken() {
        for (s, m) in [("ASUSTeK COMPUTER INC.", Some("ASUS")), ("Corsair MP600 CORE", Some("Corsair")), ("KINGSTON SKC3000S", Some("Kingston")), ("NVIDIA GeForce RTX 5080", Some("NVIDIA")), ("LG", Some("LG")), ("WDC WD40", Some("WD")), ("CT1000P3SSD8", Some("Crucial")), ("Intelligent Devices", None), ("Irgendwas", None), ("", None)] { assert_eq!(marke(s).as_deref(), m, "{s}") }
        assert_eq!(hersteller("Muster Technik GmbH"), "Muster Technik"); assert_eq!(hersteller("Micro-Star International Co., Ltd."), "MSI"); assert!(platzhalter("Default string") && !platzhalter("B650"));
    }
}
