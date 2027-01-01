// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Beispieldaten für Tests und Messlauf
use suieinstellungen::{app::App, daten::*, dienste::hintergrund};
const BILDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/hintergrund");
/// Vorschaubilder gleich lesen, denn im Test läuft nichts im Hintergrund
#[allow(dead_code)]
pub fn mit_bildern(a: &mut App) { let Some(x) = &a.d.aussehen else { return }; for p in x.designbilder.iter().map(|b| b[x.dunkel as usize].clone()).chain(x.bilder.iter().map(|h| h.vorschau(x.dunkel).to_string())).chain([x.bild.clone()]) { let h = hintergrund::vorschau(&p); a.bilder.insert(p, h); } }
pub fn s(x: &str) -> String { x.into() }
/// Soundkarte mit Raumklang, wie sie viele PCs haben
fn ton() -> Ton {
    let w = |i: &str, n: &str, l, st, k: &[&'static str], c| Tonweg { id: s(i), name: s(n), laut: l, stumm: st, kanaele: k.to_vec(), balance: (k.len() > 1).then_some(0.0), karte: Some(c) }; let p = |i: &str, n: &str, r| (s(i), s(n), r);
    Ton { ausgaben: vec![w("a", "Lautsprecher", 0.65, false, &["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR"], 1), w("b", "HDMI", 1.0, false, &["FL", "FR"], 2)], ausgabe: s("a"), eingaben: vec![w("m", "Mikrofon", 0.8, true, &["MONO"], 1)], eingabe: s("m"),
        karten: vec![Tonkarte { nr: 1, name: s("USB Audio"), profil: s("HiFi 7+1"), profile: vec![p("HiFi", "Stereo", 80), p("HiFi 5+1", "5.1", 79), p("HiFi 7+1", "7.1", 78), p("off", "Aus", 0)] }, Tonkarte { nr: 2, name: s("HDA NVidia"), profil: s("output:hdmi-stereo"), profile: vec![p("output:hdmi-stereo", "Digitales Stereo (HDMI)", 59), p("off", "Aus", 0)] }],
        apps: vec![Tonapp { nr: 41, name: s("Firefox"), laut: 0.8, stumm: false, symbol: s(":web") }, Tonapp { nr: 42, name: s("Elisa"), laut: 0.5, stumm: true, symbol: s(":music") }] }
}
fn drucker() -> Druckseite {
    let o = |k: &str, n: &str, j: &str, w: &[(&str, &str)], rang| Druckoption { schluessel: s(k), name: s(n), jetzt: s(j), werte: w.iter().map(|x| (s(x.0), s(x.1))).collect(), rang }; let i = |n: &str, f, st| Tinte { name: s(n), farbe: Some(f), stand: st, stoff: druckstand::Stoff::Toner };
    Druckseite { erinnern: true, anbieten: true, dienst: true, auftraege: vec![Druckauftrag { nr: 12, drucker: s("HP Color LaserJet M283"), titel: s("Rechnung Dezember.pdf"), laeuft: true }, Druckauftrag { nr: 13, drucker: s("Brother HL-L2350DW"), titel: s("Einkaufsliste"), laeuft: false }], drucker: vec![
        Drucker { kennung: s("HP"), name: s("HP Color LaserJet M283"), ort: s("Büro"), modell: s("HP Color LaserJet MFP M283fdw"), adresse: s("ipps://hp.local/ipp/print"), standard: true, stand: Druckstand::Druckt, grund: None, auftraege: 1, tinte: vec![i("Schwarz", [0, 0, 0], 72), i("Cyan", [0, 255, 255], 41), i("Magenta", [255, 0, 255], 8), i("Gelb", [255, 255, 0], 55)],
            optionen: vec![o("PageSize", "Papierformat", "A4", &[("A4", "A4"), ("A5", "A5"), ("Letter", "US Letter")], 1), o("Duplex", "Beidseitig drucken", "None", &[("None", "Aus"), ("DuplexNoTumble", "Lange Seite"), ("DuplexTumble", "Kurze Seite")], 2), o("ColorModel", "Farbe", "RGB", &[("Gray", "Schwarzweiss"), ("RGB", "In Farbe")], 6), o("cupsPrintQuality", "Druckqualität", "Normal", &[("Draft", "Entwurf"), ("Normal", "Normal"), ("High", "Hoch")], 11), o("HPFuser", "Fixierung", "Std", &[("Std", "Üblich"), ("Hot", "Heiss")], 0)], ..Default::default() },
        Drucker { kennung: s("Brother"), name: s("Brother HL-L2350DW"), modell: s("Brother HL-L2350DW"), adresse: s("usb://Brother/HL"), stand: Druckstand::Angehalten, grund: Some("Kein Papier"), auftraege: 1, ..Default::default() }] }
}
pub fn funde() -> Vec<Druckfund> { vec![Druckfund { name: s("Canon TS5300 series"), adresse: s("dnssd://Canon"), treiberlos: true, ..Default::default() }, Druckfund { name: s("Samsung ML-1640"), modell: s("Samsung ML-1640 Series"), adresse: s("usb://Samsung/ML-1640"), usb: true, ..Default::default() }] }
fn firewall() -> Firewall {
    use suieinstellungen::firewall::{Horcher, Offen, Politik, lesen}; let h = |port, udp, p: &str, offen| Horcher { port, udp, programm: s(p), offen };
    Firewall { an: true, hinaus: Politik::Erlauben, regeln: ["ufw allow 1714:1764/tcp", "ufw allow 1714:1764/udp", "ufw allow from 192.168.1.0/24 to any port 8080 proto tcp comment 'Mediaserver'", "ufw deny out to 203.0.113.9"].iter().filter_map(|z| lesen(z)).collect(), horcher: vec![h(1716, false, "kdeconnectd", Offen::Teils), h(5353, true, "avahi-daemon", Offen::Nein), h(8000, false, "python3", Offen::Ja)], ..Default::default() }
}
/// Bilder, wie sie auch der Desktop für diese Apps nimmt
fn symbol(n: &str) -> String { s(match n { "Firefox" => ":web", "Thunderbird" => ":mail", "Gwenview" => ":photos", "Kate" => ":edit", "VLC" => ":video", _ => "" }) }
/// Kennungen und Adressen sind erfunden: 02:… ist nie eine echte Karte
fn netz() -> Netz {
    use suieinstellungen::{dienste::proxy::Proxy, netz::Art}; let v = |p: &str, n: &str, art, an, auto| Verbindung { pfad: s(p), name: s(n), art, an, auto, ssid: if art == Art::Wlan { s(n) } else { String::new() }, zuletzt: 0 };
    Netz { da: true, an: true, internet: 4, wlan_an: true, wlan_gesperrt: false, mobil_an: false, flug: Some(false), netze: vec![],
        kabel: vec![Netzgeraet { pfad: s("/k"), name: s("eno1"), stand: Netzstand::Verbunden, tempo: 1000, mac: s("02:12:34:56:78:9A"), v4: vec![s("192.168.1.20/24")], v6: vec![s("2001:db8:1::20/64"), s("fe80::20/64")], gateway: vec![s("192.168.1.1"), s("fe80::1")], dns: vec![s("192.168.1.1")], daten: Some((1_240_000_000, 310_000_000)), verb: s("/kabel"), ..Default::default() }],
        wlan: vec![Netzgeraet { pfad: s("/w"), name: s("wlp3s0"), stand: Netzstand::Verbunden, tempo: 866, mac: s("02:12:34:56:78:9B"), v4: vec![s("192.168.1.23/24")], gateway: vec![s("192.168.1.1")], dns: vec![s("192.168.1.1")], daten: Some((52_000_000, 8_100_000)), verb: s("/berg"), ssid: s("Bergblick"), signal: 88, mhz: 5180, bssid: s("02:AA:BB:CC:DD:EE"), ..Default::default() }], mobil: vec![],
        verbindungen: vec![v("/berg", "Bergblick", Art::Wlan, true, true), v("/ferien", "Ferienhaus", Art::Wlan, false, true), v("/labor", "Labor", Art::Kabel, false, false), v("/kabel", "Netzwerk zu Hause", Art::Kabel, true, true), v("/v", "zuhause", Art::WireGuard, false, false)],
        fremdvpn: vec![], kann_hotspot: true, hotspot: None, proxy: Proxy::default(), rechner: s("Annas PC") }
}
pub fn person(konto: &str, name: &str, verwalter: bool, ich: bool, laufwerk: bool) -> Person { Person { konto: s(konto), name: s(name), verwalter, ich, bild: None, laufwerk } }
fn benutzer() -> Benutzerseite { Benutzerseite { leute: vec![person("anna", "Anna Muster", true, true, false), person("reto", "Reto Muster", false, false, true), person("lea", "Lea", false, false, false)], auto: None, finger: false, verschluesselt: Some(true), kameras: vec![(s("/dev/video-test"), s("Testkamera"))] } }
fn handy() -> Handyseite {
    let t = |id: &str, n: &str, art, gekoppelt, da| Telefon { id: s(id), name: s(n), art, gekoppelt, da, ..Default::default() };
    Handyseite { da: true, pc: s("Annas PC"), geraete: vec![Telefon { akku: Some(82), laedt: true, mitteilungen: true, senden: true, klingeln: true, ordner: true, ..t("anna", "Annas Handy", Telefonart::Handy, true, true) }, t("tablet", "Tablet Stube", Telefonart::Tablet, true, false),
        Telefon { frage: Frage::Dort, code: s("4F1A09C2"), ..t("lea", "Leas Handy", Telefonart::Handy, false, true) }, t("reto", "Retos Handy", Telefonart::Handy, false, true)] }
}
/// Zeiten im Sommer und Winter fest, damit die Bilder gleich bleiben
pub fn schutz(programme: Vec<schutzstand::Programm>) -> schutzstand::Bericht { use schutzstand::{Apparmor, Bericht, Grund, Lage}; Bericht { fassung: 1, vollstaendig: true, apparmor: Apparmor { lage: Lage::Aktiv, grund: Grund::Keiner, durchgesetzt: 119, nur_melden: 2 }, programme } }
pub fn staende() -> staende::Uebersicht {
    use staende::{Befund, Eintrag, Uebersicht}; let e = |nr, art: &str, anlass: &str, zeit, name: &str| Eintrag { nr, art: s(art), anlass: s(anlass), zeit, name: s(name), kern: s("7.3.0-14-generic") };
    Uebersicht { staende: vec![e(12, "geprueft", "pruefung", 1_800_000_000, ""), e(14, "normal", "update", 1_800_600_000, ""), e(13, "normal", "hand", 1_800_300_000, "Vor dem neuen Grafiktreiber"), e(10, "normal", "zurueck", 1_799_300_000, ""), e(1, "werk", "installation", 1_798_800_000, "")], probe: None, automatisch: false, angehalten: false, tage: 2, noetig: 3, geprueft_am: 1_800_700_000,
        befunde: ["dienste", "anmeldung", "pakete"].map(|w| Befund { was: s(w), gut: true, zusatz: String::new() }).into(), frei: 1_600_000_000_000, frei_start: 6_000_000_000 }
}
pub fn beispiel() -> Daten {
    let m = |i: &str, b, h, hz| Modus { id: s(i), b, h, hz }; let w = |n: &str, st, g, f, b, a| Wlan { name: s(n), staerke: st, gesichert: g, firma: f, bekannt: b, aktiv: a }; let aw = |i: &str, n: &str| AppWahl { id: s(i), name: s(n), symbol: symbol(n) };
    let bt = |p: &str, n: &str, a: &str, k, v, ak| BtGeraet { pfad: s(p), name: s(n), art: kern::btart::art(&kern::btart::Angaben { icon: a, name: n, ..Default::default() }), gekoppelt: k, verbunden: v, akku: ak }; let ch = Belegung { art: s("ch"), form: s(""), name: s("Deutsch (Schweiz)") }; let us = Belegung { art: s("us"), form: s(""), name: s("Englisch (USA)") }; let fr = Belegung { art: s("ch"), form: s("fr"), name: s("Französisch (Schweiz)") };
    let eins = |v: &[(&str, &str)]| (v.iter().map(|x| aw(x.0, x.1)).collect::<Vec<_>>(), Some(aw(v[0].0, v[0].1)));
    Daten { sprachlauf: None, drucker: Some(drucker()), firewall: Some(firewall()),
        anzeige: Some(Anzeige { schirme: vec![Schirm { anschluss: s("DP-1"), name: s("Dell U2720Q"), an: true, rang: 1, massstab: 1.25, drehung: 1, modus: s("1"), empfohlen: Some(s("1")), modi: vec![m("1", 2560, 1440, 144.0), m("2", 2560, 1440, 60.0), m("3", 1920, 1080, 144.0)], hell: Some(0.8), hdr: Some(false), vrr: Some(0), farbe: Some(Farbe::default()), id: 1, ..Default::default() }], nacht: true, waerme: 4500}),
        ton: Some(ton()),
        aussehen: Some(Aussehen { titelhoehe: 0, titelzeile: 16.0, glas: false, weich: true, symbolsatz: s("kiesel"), ordnerfarbe: s("design"), leistenhoehe: 0, schwebend: false, leistenlage: kern::einstellungen::Lage::Mitte, menuelage: kern::einstellungen::Lage::Mitte, titelleiste: false, uebersicht: true, dunkel: false, design: s("suissetux"), design_bild: true, designbilder: kern::designs::ALLE.iter().map(|d| kern::hintergrund::klein(std::path::Path::new(if d.grund() { BILDER } else { concat!(env!("CARGO_MANIFEST_DIR"), "/../designs/hintergrund") }), d.id)).collect(), klaenge: Default::default(), erinnern: true, bild: format!("{BILDER}/SuisseTux-Berge/contents/images/5120x2880.jpg"), bild_dunkel: format!("{BILDER}/SuisseTux-Berge/contents/images_dark/5120x2880.jpg"), bilder: hintergrund::sammeln(std::path::Path::new(BILDER), "de"), text: 100, tempo: Tempo::Normal, leiste: Symbolgroesse::Mittel, desktop: Symbolgroesse::Mittel, menue: 48, info: Symbolgroesse::Mittel, dateien: Some(Symbolgroesse::Mittel), schriften: Schriften::default(), menue_schrift: 100, zeiger: Some(0), zeigergroesse: 0 }),
        netz: Some(Netz { netze: vec![w("Bergblick", 90, true, false, true, true), w("Nachbar 5G", 60, true, false, false, false), w("Hotel Gast", 35, false, false, false, false), w("Firma", 70, true, true, false, false)], ..netz() }),
        geraete: Some(Geraete { bluetooth: Some(true), verbunden: vec![s("Kopfhörer")], drucker: Some(vec![s("HP Color LaserJet M283"), s("Brother HL-L2350DW")]), belegung: s("Deutsch (Schweiz)"), handys: vec![s("Annas Handy")] }),
        bluetooth: Some(Bluetooth { da: true, an: true, sucht: true, geraete: vec![bt("/1", "Kopfhörer", "audio-headset", true, true, Some(70)), bt("/2", "Maus M720", "input-mouse", true, false, None), bt("/4", "Xbox Wireless Controller", "input-gaming", true, true, Some(85)), bt("/3", "Tastatur K380", "input-keyboard", false, false, None)] }),
        zeiger: Some(Zeiger2 { maus: Zeiger { da: true, tempo: Some(0.0), rad: Some(1.0), links: Some(false), natuerlich: Some(false), ..Default::default() }, pad: Zeiger { da: true, tempo: Some(0.2), rad: Some(1.0), links: None, natuerlich: Some(true), tippen: Some(true), ruhe: Some(true) } }),
        tastatur: Some(Tastatur { alle: vec![ch.clone(), us.clone(), fr], gewaehlt: vec![ch, us], tempo: 1, numlock: Some(true) }),
        zeit: Some(Zeit { auto: true, kann_auto: true, zone: s("Europe/Zurich"), zonen: (0..60).map(|i| if i == 40 { (s("Europe/Zurich"), s("Zürich (Europa)")) } else { (format!("Test/Ort_{i}"), format!("Ort {i} (Test)")) }).collect(), sprache: s("de_CH"), sprachen: protokoll::SPRACHEN.iter().map(|x| (s(x.locale), s(x.name))).collect(), region: s("de_CH.UTF-8"), regionen: vec![(s("de_CH.UTF-8"), s("Schweiz (Deutsch)"))], metrisch: true, neu_anmelden: true }),
        apps: Some(Apps { standard: vec![eins(&[("f", "Firefox")]), eins(&[("t", "Thunderbird")]), eins(&[("k", "Kate"), ("o", "ONLYOFFICE")]), eins(&[("g", "Gwenview")]), eins(&[("v", "VLC")]), eins(&[("ok", "Okular")])], start: vec![Selbststart { datei: s("a.desktop"), name: s("Thunderbird"), an: true, symbol: symbol("Thunderbird") }], weitere: vec![aw("f", "Firefox")] }),
        sicherheit: Some(Sicherheit { benutzer: s("anna"), name: s("Anna Muster"), sperre: 10, finger: Finger::Aus, laufwerk: Some(true), firewall: true, secureboot: Some(true), werbung: Some(Werbeschutz { an: true, kaputt: false, geprueft: 1798430911 }), schluessel: Some(Schluessel { da: true, gesperrt: true, pin_uebrig: Some(8) }), schutz: Some(schutz(vec![])), ..Default::default() }),
        benutzer: Some(benutzer()), handy: Some(handy()), staende: Some(Some(staende())),
        energie: Some(Energie { netz: Zeiten { dunkler: 5, aus: 10, standby: 15 }, akku: Some(Zeiten { dunkler: 2, aus: 5, standby: 10 }), akku_stand: Some(82), kann_standby: true, leistung: s("balanced"), leistungen: vec![s("power-saver"), s("balanced"), s("performance")], taste: FRAGEN, deckel: Some((STANDBY, STANDBY)), deckel_wach: true, niedrig: 10, kritisch: STANDBY, kritisch_ab: 5, schonen: Some((false, 80)), blockiert: Some(false), durch: vec![(s("Firefox"), s("Video wird abgespielt"))] }),
        system: Some(System { name: s("Annas PC"), modell: s("ThinkPad T14 Gen 5"), updates: true }),
        info: Some(Info { zeilen: vec![("System", s("SuisseTux 1.0")), ("Gerät", s("ThinkPad T14 Gen 5")), ("Prozessor", s("AMD Ryzen 7 PRO 8840U")), ("Grafik", s("AMD Radeon 780M")), ("Arbeitsspeicher", s("32 GB")), ("Kernel", s("7.3.0-14-generic")), ("Firmware", s("R2EET40W (1.21)"))], platz: (212_000_000_000, 1_000_000_000_000), mehr: true }),
    }
}
/// Lange Seiten für Messungen: viele Netze, Geräte und Apps
#[allow(dead_code)]
pub fn lang(d: &mut Daten) {
    let n = d.netz.as_mut().unwrap(); for i in 0..40 { let mut w = n.netze[1 + i % 3].clone(); w.name = format!("Netz {i} im Haus"); n.netze.push(w) }
    let b = d.bluetooth.as_mut().unwrap(); for i in 0..30 { let mut g = b.geraete[i % 3].clone(); g.name = format!("Gerät {i}"); g.pfad = format!("/x{i}"); b.geraete.push(g) }
    let a = d.apps.as_mut().unwrap(); for i in 0..30 { a.start.push(Selbststart { datei: format!("{i}.desktop"), name: format!("Programm {i}"), an: i % 2 == 0, symbol: s(":set") }) }
}
/// Eine feste Liste statt der Schriften dieses Rechners; die Dateien dazu lädt der Test
#[allow(dead_code)]
pub static SCHRIFTEN: std::sync::LazyLock<Vec<Schriftart>> = std::sync::LazyLock::new(|| [("DejaVu Sans", false), ("DejaVu Sans Mono", true), ("DejaVu Serif", false), ("Figtree", false), ("Monaspace Neon Var", true)].into_iter().map(|(n, fest)| Schriftart { name: s(n), fest }).chain((1..60).map(|n| Schriftart { name: format!("Muster {n:02}"), fest: false })).collect());
