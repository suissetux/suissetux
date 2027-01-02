// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alle Seiten mit Beispieldaten zeichnen und bedienen, ohne etwas am System zu ändern.
//! Bilder liegen danach in `bau/arbeit/bilder-einstellungen`.
use iced::{Size, keyboard::{self, Key, Location, Modifiers, key::{Named, Physical, NativeCode}}};
use iced_test::Simulator;
use std::{path::PathBuf, sync::Once};
use suieinstellungen::{benutzerseite::{Art, Blatt, Bm, Formular, Wie}, dienste, gesicht, kamera, finger::Lage, app::{App, Dialog, Ergebnis, Feld, Message, Regler}, daten::*, stil::{self, Farben}, t};
mod beispiel;
use beispiel::{SCHRIFTEN, beispiel, funde, mit_bildern, s};
use suieinstellungen::firewall::{Auftrag, Politik, Protokoll};

fn vor() { static E: Once = Once::new(); E.call_once(|| { unsafe { std::env::set_var("ICED_TEST_BACKEND", "tiny-skia"); std::env::set_var("XDG_CONFIG_HOME", std::env::temp_dir().join("sui-einstellungen-test")) };
    let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../schrift"); let mut v: Vec<PathBuf> = ["Regular", "Medium", "SemiBold", "Bold"].iter().map(|n| o.join(format!("Figtree-{n}.ttf"))).collect(); v.push(o.join("MonaspaceNeon-Var.ttf")); v.extend(["Sans", "SansMono", "Serif"].map(|n| format!("/usr/share/fonts/truetype/dejavu/DejaVu{n}.ttf").into()));
    { let mut z = iced::advanced::graphics::text::font_system().write().unwrap(); for p in v { if let Ok(d) = std::fs::read(p) { z.load_font(d.into()) } } } suieinstellungen::dienste::schriften::alle(); }) }
fn app(seite: Seite, dunkel: bool) -> App { vor(); let mut a = App::neu(seite); a.trocken = true; a.d = beispiel(); if let Some(x) = &mut a.d.aussehen { x.dunkel = dunkel } if seite == Seite::Aussehen { mit_bildern(&mut a) } a.schriftarten = &SCHRIFTEN; a.f = Farben::neu(dunkel); a }
fn sim(a: &App) -> Simulator<'_, Message> {
    Simulator::with_size(iced::Settings { default_font: stil::schrift(), ..Default::default() }, Size::new(a.breite, a.hoehe), a.view())
}
fn bild(a: &App, name: &str) {
    let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../arbeit/bilder-einstellungen"); std::fs::create_dir_all(&o).unwrap(); let _ = std::fs::remove_file(o.join(format!("{name}-tiny-skia.png")));
    let mut u = sim(a); assert!(u.snapshot(&a.thema()).unwrap().matches_image(o.join(format!("{name}.png"))).unwrap());
}
/// Als wäre die Passwortfrage schon beantwortet
fn beantwortet(a: &mut App) { a.warten.retain(|w| w != "rechte") }
/// Klicken und die ausgelösten Nachrichten verarbeiten
fn klick(a: &mut App, was: &str) { beantwortet(a); let m: Vec<Message> = { let mut u = sim(a); u.click(was).unwrap_or_else(|e| panic!("{was}: {e}")); u.into_messages().collect() }; assert!(!m.is_empty(), "„{was}“ tut nichts"); for m in m { let _ = a.update(m); } }
fn taste(a: &mut App, k: Named) { beantwortet(a); let _ = a.update(Message::Taste(keyboard::Event::KeyPressed { key: Key::Named(k), modified_key: Key::Named(k), physical_key: Physical::Unidentified(NativeCode::Unidentified), location: Location::Standard, modifiers: Modifiers::empty(), text: None, repeat: false })); }
fn letzte(a: &App) -> String { format!("{:?}", a.getan.last().expect("nichts getan")) }

#[test] fn bilder() {
    for dunkel in [false, true] { let h = if dunkel { "dunkel" } else { "hell" };
        for (i, z) in Seite::ALLE.into_iter().enumerate() { let mut a = app(z, dunkel); a.hoehe = if z == Seite::Aussehen { 2000.0 } else { 980.0 }; bild(&a, &format!("{h}-{:02}-{z:?}", i + 1)) }
        let mut a = app(Seite::Bildschirm, dunkel); let mut z = a.d.anzeige.clone().unwrap(); let mut n = z.schirme[0].clone(); (n.anschluss, n.name, n.id, n.rang, n.x, n.massstab, n.modus) = (s("HDMI-1"), s("Beamer"), 2, 2, 2048, 1.0, s("3")); z.schirme.push(n); a.d.anzeige = Some(z); bild(&a, &format!("{h}-20-ZweiBildschirme"));
        for (n, um) in [("28-HdrAn", hdr_an as fn(&mut Schirm)), ("29-OhneHdr", |s| (s.hdr, s.vrr) = (None, None)), ("2A-KontrastGamma", |s| s.farbe = Some(Farbe { kontrast: 115, gamma: 90 })), ("2B-HdrKontrast", |s| { hdr_an(s); (s.farbe, s.kraft, s.monitor, s.schaerfe) = (Some(Farbe { kontrast: 115, gamma: 90 }), Some(0.25), Some((70, 100)), Some(0.0)) })] { let mut a = app(Seite::Bildschirm, dunkel); a.hoehe = if n == "2B-HdrKontrast" { 1500.0 } else { 980.0 }; um(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); bild(&a, &format!("{h}-{n}")) }
        let mut a = app(Seite::Zeit, dunkel); klick(&mut a, "Zürich (Europa)"); assert!(a.wahl.is_some()); bild(&a, &format!("{h}-21-Liste"));
        let mut a = app(Seite::Schriften, dunkel); let x = a.d.aussehen.as_mut().unwrap(); (x.schriften.titel.art, x.schriften.desktop, x.schriften.code.art, x.menue_schrift, x.info) = (s("DejaVu Serif"), Schrift { art: s("DejaVu Sans"), groesse: 120 }, s("DejaVu Sans Mono"), 130, Symbolgroesse::Gross); bild(&a, &format!("{h}-45-SchriftGewaehlt")); klick(&mut a, "DejaVu Serif"); bild(&a, &format!("{h}-46-Schriftliste"));
        let mut a = app(Seite::Drucker, dunkel); a.hoehe = 1500.0; a.druckfunde = Some(funde()); a.druck_offen = Some(s("HP")); bild(&a, &format!("{h}-60-DruckerOffen")); klick(&mut a, "Anzeigen"); a.warten.push(s("druckersuche")); bild(&a, &format!("{h}-61-DruckerWeitere"));
        let mut a = app(Seite::Drucker, dunkel); a.d.drucker = Some(Druckseite { dienst: true, ..Default::default() }); a.druckfunde = Some(vec![]); bild(&a, &format!("{h}-62-DruckerKeine")); let mut a = app(Seite::Firewall, dunkel); a.hoehe = 1500.0; bild(&a, &format!("{h}-63-FirewallGanz")); { let x = a.d.firewall.as_mut().unwrap(); (x.herein, x.hinaus) = (Politik::Erlauben, Politik::Abweisen) } bild(&a, &format!("{h}-64-FirewallWarnung")); a.d.firewall.as_mut().unwrap().an = false; a.hoehe = 780.0; bild(&a, &format!("{h}-65-FirewallAus"));
        let mut a = app(Seite::Energie, dunkel); a.hoehe = 1500.0; bild(&a, &format!("{h}-25-EnergieGanz")); let x = a.d.energie.as_mut().unwrap(); (x.akku, x.deckel, x.schonen, x.netz) = (None, None, None, Zeiten { dunkler: 5, aus: 10, standby: 60 }); a.hoehe = 980.0; bild(&a, &format!("{h}-26-EnergiePc"));
        let mut a = app(Seite::Ton, dunkel); a.hoehe = 1500.0; bild(&a, &format!("{h}-23-TonKlaenge")); let mut a = app(Seite::System, dunkel); a.hoehe = 1500.0; bild(&a, &format!("{h}-24-SystemGanz"));
        let mut a = app(Seite::Ton, dunkel); a.suche = s("ton"); bild(&a, &format!("{h}-22-Suche"));
        let g = Geheim::default; for (n, d) in [("DruckerName", Dialog::DruckerName { kennung: s("HP"), name: s("HP Color LaserJet M283"), ort: s("Büro") }), ("DruckerWeg", Dialog::DruckerWeg { kennung: s("HP"), name: s("HP Color LaserJet M283") }), ("DruckerAdresse", Dialog::DruckerNeu { fund: None, adresse: s("192.168.1.50"), treiber: None }), ("DruckerTreiber", Dialog::DruckerNeu { fund: funde().pop(), adresse: s(""), treiber: None }), ("Regel", Dialog::Regel { erlaubt: true, hinaus: false, proto: Protokoll::Tcp, ports: s("99999"), adresse: s(""), name: s("Mediaserver"), fehler: Some("Port bitte so eingeben: 8080 oder 5000-5010") }), ("FirewallAbWerk", Dialog::FirewallAbWerk), ("Behalten", Dialog::Behalten { bis: a.jetzt + std::time::Duration::from_secs(12) }), ("Passwort", Dialog::Passwort { alt: Geheim(s("abc")), neu: g(), noch: g(), laeuft: false, fehler: Some("Das neue Passwort ist zu kurz") }), ("Brieftasche", Dialog::Brieftasche), ("Name", Dialog::Name { text: s("Annas Büro PC") }), ("Uhr", Dialog::Uhr { datum: s("28.12.2026"), zeit: s("14:05"), fehler: false }), ("Wlan", Dialog::Wlan { name: s("Nachbar 5G"), wort: g() }), ("Kopplung", Dialog::Kopplung { name: s("Tastatur K380"), code: Some(s("482913")) }), ("Finger1Wahl", finger(Lage::Wahl)), ("Finger2Paket", finger(Lage::Paket(Schritt::Laden, 42))), ("Finger3Laeuft", finger(laeuft(5, 12))), ("Finger4Fertig", finger(Lage::Fertig)), ("Finger5Fehler", finger(Lage::Fehler("Dieser Finger ist schon gespeichert, vielleicht bei einem anderen Benutzer. Bitte einen anderen nehmen."))), ("VpnWeg", Dialog::VpnWeg { pfad: s("/v"), name: s("zuhause") })] { let mut a = app(Seite::Sicherheit, dunkel); a.dialog = Some(d); bild(&a, &format!("{h}-30-{n}")) }
    }
    for (n, x) in [("50-FingerKeinSensor", Finger::KeinSensor), ("51-FingerFehlt", Finger::Fehlt)] { let mut a = app(Seite::Sicherheit, false); a.d.sicherheit.as_mut().unwrap().finger = x; bild(&a, &format!("hell-{n}")) }
    let mut a = app(Seite::Sicherheit, false); (a.breite, a.hoehe) = (620.0, 700.0); a.dialog = Some(finger(laeuft(5, 12))); bild(&a, "hell-52-FingerSchmal"); let mut a = app(Seite::Sicherheit, false); a.dialog = Some(finger(Lage::Wahl)); klick(&mut a, "Rechter Zeigefinger"); bild(&a, "hell-53-FingerListe");
    let mut a = app(Seite::Internet, false); (a.breite, a.hoehe) = (620.0, 700.0); bild(&a, "hell-40-schmal"); let mut a = app(Seite::Wlan, false); (a.breite, a.hoehe) = (620.0, 700.0); bild(&a, "hell-40-schmalWlan"); let mut a = app(Seite::Aussehen, false); (a.breite, a.hoehe) = (620.0, 2600.0); bild(&a, "hell-41-schmal");
    let mut a = app(Seite::Schriften, false); (a.breite, a.hoehe) = (620.0, 1500.0); bild(&a, "hell-47-SchriftSchmal");
    // Textgrösse 200 % in einem gewöhnlichen Fenster: halb so viel Platz
    let mut a = app(Seite::Aussehen, false); (a.breite, a.hoehe) = (560.0, 2600.0); a.d.aussehen.as_mut().unwrap().text = 200; bild(&a, "hell-42-Text200"); let mut a = app(Seite::Bildschirm, false); (a.breite, a.hoehe) = (560.0, 1100.0); bild(&a, "hell-43-Text200");
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; let _ = a.update(Message::Regler(Regler::Text, 150.0)); let x = a.d.aussehen.as_mut().unwrap(); (x.bild, x.menue) = (concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/hintergrund/SuisseTUX-Schwung/contents/screenshot.jpg").into(), 56); mit_bildern(&mut a); bild(&a, "hell-44-EigenesBild");
}
fn finger(lage: Lage) -> Dialog { Dialog::Finger { finger: 0, lage } }
fn laeuft(nr: u32, von: u32) -> Lage { Lage::Laeuft { nr, von, hinweis: "Jetzt etwas weiter links auflegen.", seit: std::time::Instant::now() } }
fn hdr_an(s: &mut Schirm) { (s.hdr, s.nits, s.kraft, s.spitze, s.gemessen) = (Some(true), Some(200), Some(0.0), Some(800), true); s.nits_ab_werk = 200; s.spiele = Some(Spiele::ab_werk(200)) }
fn sieht(a: &App, was: &str) -> bool { sim(a).find(was).is_ok() }
/// Die drei Arten Bildschirm: HDR an, HDR aus, ohne HDR
#[test] fn hdr_zeilen() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 1500.0; let nur_hdr = ["Helligkeit normaler Inhalte", "Farbkraft normaler Inhalte", "Kalibrieren"]; assert!(nur_hdr.iter().all(|w| !sieht(&a, w)) && sieht(&a, "Kontrast") && sieht(&a, "Gamma") && !sieht(&a, "Zurücksetzen") && !sieht(&a, "Nicht verfügbar"));
    hdr_an(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); assert!(nur_hdr.iter().all(|w| sieht(&a, w)) && sieht(&a, "Kontrast") && sieht(&a, "Gamma") && !sieht(&a, "Zurücksetzen") && sieht(&a, "200 Nits") && sieht(&a, "Beim Kalibrieren eingestellt: 800 Nits"));
    klick(&mut a, "Kalibrieren"); assert_eq!(letzte(&a), r#"Kalibrieren("DP-1")"#); let _ = a.update(Message::Regler(Regler::Nits, 253.0)); assert_eq!(letzte(&a), r#"Nits("DP-1", 250)"#); let _ = a.update(Message::Regler(Regler::Kraft, 0.5)); assert_eq!(letzte(&a), r#"Farbkraft("DP-1", 0.5)"#); assert!(a.dialog.is_none());
    let s = &mut a.d.anzeige.as_mut().unwrap().schirme[0]; (s.hdr, s.nits, s.kraft, s.vrr) = (None, None, None, None); assert!(nur_hdr.iter().all(|w| !sieht(&a, w)) && sieht(&a, "Dieser Bildschirm unterstützt kein HDR") && sieht(&a, "Nicht verfügbar") && sieht(&a, "Dieser Bildschirm unterstützt keine variable Bildrate"));
}
#[test] fn kontrast_und_gamma() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 980.0; let farbe = |a: &App| a.d.anzeige.as_ref().unwrap().schirme[0].farbe.unwrap();
    // Ziehen ändert nur die Anzeige, erst das Loslassen gilt und fragt nach
    for v in [105.0, 110.0, 120.0] { let _ = a.update(Message::Regler(Regler::Gamma, v)); } assert!(a.getan.is_empty() && a.dialog.is_none()); assert_eq!(farbe(&a).gamma, 120);
    // Lesen während des Ziehens springt nicht zurück
    let alt = beispiel().anzeige.unwrap(); let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Anzeige(alt.clone())))); assert_eq!(farbe(&a).gamma, 120);
    let _ = a.update(Message::ReglerLos(Regler::Gamma)); assert_eq!(letzte(&a), r#"Farbe { anschluss: "DP-1", neu: Farbe { kontrast: 100, gamma: 120 }, alt: Farbe { kontrast: 100, gamma: 100 }, hdr: false }"#); assert!(matches!(a.dialog, Some(Dialog::Behalten { .. })));
    let _ = a.update(Message::Behalten); let n = a.getan.len(); let _ = a.update(Message::ReglerLos(Regler::Gamma)); assert_eq!(a.getan.len(), n);
    // Zurücksetzen fragt nicht
    klick(&mut a, "Zurücksetzen"); assert!(a.dialog.is_none() && farbe(&a).neutral() && !sieht(&a, "Zurücksetzen"));
    // Fremdes Farbprofil bleibt unangetastet
    let s = &mut a.d.anzeige.as_mut().unwrap().schirme[0]; (s.farbe, s.fremd) = (None, true); assert!(sieht(&a, "Eigenes Farbprofil") && !sieht(&a, "Zurücksetzen") && !sieht(&a, "Gamma"));
}
/// Bei HDR gehen dieselben Regler über den KWin-Effekt, mit Rückfrage; Zurücksetzen gilt sofort
#[test] fn kontrast_und_gamma_bei_hdr() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 1500.0; hdr_an(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); let _ = a.update(Message::Regler(Regler::Kontrast, 130.0)); assert!(a.getan.is_empty()); let _ = a.update(Message::ReglerLos(Regler::Kontrast));
    assert_eq!(letzte(&a), r#"Farbe { anschluss: "DP-1", neu: Farbe { kontrast: 130, gamma: 100 }, alt: Farbe { kontrast: 100, gamma: 100 }, hdr: true }"#); assert!(matches!(a.dialog, Some(Dialog::Behalten { .. }))); let _ = a.update(Message::Behalten); assert!(sieht(&a, "Für Desktop, Programme und Webseiten; Vollbild und HDR-Inhalte bleiben gleich")); a.hoehe = 1500.0;
    klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), r#"HdrAbWerk { anschluss: "DP-1", nits: 200, alt: Some(Farbe { kontrast: 130, gamma: 100 }) }"#); assert!(a.dialog.is_none()); assert!(!sieht(&a, "Zurücksetzen"));
    // Lädt KWin den Effekt nicht, gibt es keinen Regler, der nichts tut
    a.d.anzeige.as_mut().unwrap().schirme[0].farbe = None; assert!(!sieht(&a, "Gamma") && sieht(&a, "Wird nach einem Update im Hintergrund angepasst, danach neu anmelden"));
}
/// „Zurücksetzen“ nimmt auch Weiss und Farbkraft auf die Werte von KWin zurück
#[test] fn hdr_ab_werk() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 1500.0; let x = &mut a.d.anzeige.as_mut().unwrap().schirme[0]; hdr_an(x); (x.nits, x.kraft, x.nits_ab_werk, x.farbe) = (Some(300), Some(0.4), 350, None); klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), r#"HdrAbWerk { anschluss: "DP-1", nits: 350, alt: None }"#);
    let x = &a.d.anzeige.as_ref().unwrap().schirme[0]; assert_eq!((x.nits, x.kraft, x.farbe), (Some(350), Some(0.0), None)); assert!(!sieht(&a, "Zurücksetzen"));
}
/// Spiele haben eigene HDR-Werte: Ein Griff an ihre Regler rührt den Desktop nicht an, und umgekehrt bleibt ihre Helligkeit gleich
#[test] fn spiele_getrennt_vom_desktop() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 1500.0; let nur = ["Helligkeit in Spielen", "Helle Stellen in Spielen", "Nur Spiele mit HDR", "Nur Desktop und Programme"]; assert!(nur.iter().all(|w| !sieht(&a, w)));
    hdr_an(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); assert!(nur.iter().all(|w| sieht(&a, w)) && !sieht(&a, "Direkt am Monitor, für alles") && !sieht(&a, "Zurücksetzen"));
    // Ohne eigene Werte folgen Spiele dem Desktop: kein Schreiben
    let _ = a.update(Message::Regler(Regler::Nits, 300.0)); let n = a.getan.len(); let _ = a.update(Message::ReglerLos(Regler::Nits)); assert_eq!(a.getan.len(), n); let _ = a.update(Message::Regler(Regler::Nits, 200.0));
    let _ = a.update(Message::Regler(Regler::SpielHell, 118.0)); let n = a.getan.len(); let _ = a.update(Message::Regler(Regler::SpielHell, 131.0)); assert_eq!(a.getan.len(), n); let _ = a.update(Message::ReglerLos(Regler::SpielHell)); assert_eq!(letzte(&a), "Spiele { hell: 130, spitze: 1000, nits: 200 }"); assert!(a.dialog.is_none() && sieht(&a, "130 %"));
    let _ = a.update(Message::Regler(Regler::SpielSpitze, 620.0)); let _ = a.update(Message::ReglerLos(Regler::SpielSpitze)); assert_eq!(letzte(&a), "Spiele { hell: 130, spitze: 600, nits: 200 }");
    // Jetzt eigene Werte: Ändert sich der Desktop, wird der Bezug nachgeführt
    let _ = a.update(Message::Regler(Regler::Nits, 400.0)); let _ = a.update(Message::ReglerLos(Regler::Nits)); assert_eq!(letzte(&a), "Spiele { hell: 130, spitze: 600, nits: 400 }"); let x = &a.d.anzeige.as_ref().unwrap().schirme[0]; assert_eq!((x.nits, x.farbe.unwrap().neutral()), (Some(400), true));
    klick(&mut a, "Zurücksetzen"); assert_eq!(a.d.anzeige.as_ref().unwrap().schirme[0].spiele, Some(Spiele::ab_werk(200))); assert!(!sieht(&a, "Zurücksetzen"));
}
/// Mit den Pfeiltasten gilt derselbe Weg wie mit der Maus, und ein Regler nimmt dem andern nichts weg
#[test] fn regler_mit_tasten() {
    let mut a = app(Seite::Bildschirm, false); hdr_an(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); let _ = a.update(Message::ReglerTaste(Regler::SpielHell, 130.0)); let _ = a.update(Message::ReglerTaste(Regler::SpielSpitze, 600.0)); let n = a.getan.len();
    let _ = a.update(Message::ReglerRuht(Regler::SpielHell, 1)); assert_eq!((a.getan.len(), letzte(&a).as_str()), (n + 1, "Spiele { hell: 130, spitze: 600, nits: 200 }")); let _ = a.update(Message::ReglerRuht(Regler::SpielSpitze, 1)); assert_eq!(a.getan.len(), n + 2); let _ = a.update(Message::ReglerRuht(Regler::Nits, 1)); assert_eq!(a.getan.len(), n + 2);
}
/// Geht nebenbei etwas anderes schief, bleibt die Frage zum Bild stehen; scheitert die Änderung am Bild selbst, geht sie zu
#[test] fn behalten_nur_beim_eigenen_auftrag() {
    let mut a = app(Seite::Bildschirm, false); let _ = a.update(Message::Regler(Regler::Gamma, 120.0)); let _ = a.update(Message::ReglerLos(Regler::Gamma)); let da = |a: &App| matches!(a.dialog, Some(Dialog::Behalten { .. })); assert!(da(&a));
    for probe in [false, true] { let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Bildschirm, warten: None, folge: None, fehler: None, passwort: false, probe, gut: false })); assert_eq!(da(&a), !probe) }
}
/// Solange eine andere Passwortfrage offen ist, bleibt der Dialog mit dem Getippten stehen
#[test] fn dialog_bleibt_solange_etwas_laeuft() {
    let mut a = app(Seite::System, false); a.warten.push(s("rechte")); a.dialog = Some(Dialog::Name { text: s("werkstatt") }); let _ = a.update(Message::DialogOk); assert!(a.getan.is_empty() && matches!(&a.dialog, Some(Dialog::Name { text }) if text == "werkstatt"));
    beantwortet(&mut a); let _ = a.update(Message::DialogOk); assert!(a.dialog.is_none()); assert_eq!(letzte(&a), r#"Name("werkstatt")"#);
}
#[test] fn spiele_werte_wie_kwin() {
    // Übliche Werte, Kalibrierung (Bezug = Weiss des Desktops: das Spiel erscheint unverändert), Unsinn in der Datei. Die Spitze liest KWin als ganze Zahl
    assert_eq!(Spiele::aus(430, None, None), Spiele { hell: 212, spitze: 1000, eigen: false }); assert_eq!(Spiele::aus(430, Some("430"), Some("604")), Spiele { hell: 100, spitze: 604, eigen: true }); assert_eq!(Spiele::ab_werk(203).hell, 100);
    assert_eq!(Spiele::aus(300, Some("x"), Some("603.7")), Spiele { hell: 148, spitze: 1000, eigen: false }); assert_eq!(Spiele::aus(300, Some("0"), Some("-5")), Spiele { hell: 148, spitze: 1000, eigen: false });
    for (h, n) in [(50, 200), (100, 430), (300, 50), (55, 1000), (185, 400)] { assert_eq!(Spiele::aus(n, Some(&Spiele::bezug(h, n)), None).hell, h, "{h} {n}") }
    for (v, s, w) in [(620.0, Some(604), 604), (640.0, Some(604), 650), (980.0, None, 1000), (579.0, Some(604), 604), (570.0, Some(604), 550)] { assert_eq!(Spiele::rasten(v, s), w, "{v}") }
}
/// Regler für Monitor und Schärfe gibt es nur, wenn beide es melden; am Monitor gilt der Wert erst nach „Behalten“
#[test] fn kontrast_am_monitor_und_schaerfe() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 1500.0; assert!(!sieht(&a, "Kontrast am Monitor") && !sieht(&a, "Schärfe")); for hdr in [false, true] {
        let x = &mut a.d.anzeige.as_mut().unwrap().schirme[0]; if hdr { hdr_an(x) } (x.monitor, x.schaerfe) = (Some((70, 100)), Some(0.0)); assert!(sieht(&a, "Kontrast am Monitor") && sieht(&a, "Schärfe")); let n = a.getan.len();
        let _ = a.update(Message::Regler(Regler::Monitor, 60.0)); let _ = a.update(Message::Regler(Regler::Monitor, 55.0)); assert_eq!(a.getan.len(), n); let _ = a.update(Message::ReglerLos(Regler::Monitor)); assert_eq!(letzte(&a), r#"Monitor { anschluss: "DP-1", neu: 55, alt: 70 }"#); assert!(matches!(a.dialog, Some(Dialog::Behalten { .. }))); let _ = a.update(Message::Behalten);
        let _ = a.update(Message::Regler(Regler::Schaerfe, 0.35)); assert_eq!(letzte(&a), r#"Schaerfe("DP-1", 0.3499999940395355)"#); }
}
/// Während des Ziehens HDR eingeschaltet: Der Wert gehörte zum Farbprofil und wird verworfen
#[test] fn ziehen_und_hdr_kreuzen_sich_nicht() {
    let mut a = app(Seite::Bildschirm, false); a.hoehe = 980.0; let _ = a.update(Message::Regler(Regler::Kontrast, 120.0)); hdr_an(&mut a.d.anzeige.as_mut().unwrap().schirme[0]); let _ = a.update(Message::ReglerLos(Regler::Kontrast));
    assert!(a.getan.is_empty() && a.dialog.is_none() && a.d.anzeige.as_ref().unwrap().schirme[0].farbe.unwrap().neutral());
}
/// Der Regler zeigt nur eine Probe; erst „Anwenden“ gilt, dann gleich für dieses Fenster
#[test] fn textgroesse_wie_bei_windows() {
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; let breite = a.breite; assert!(sieht(&a, "Textgrösse") && !sieht(&a, "Zurücksetzen")); let _ = a.update(Message::Regler(Regler::Text, 148.0)); let _ = a.update(Message::ReglerLos(Regler::Text)); assert!(a.getan.is_empty() && a.faktor() == 1.0 && sieht(&a, "150 %"));
    klick(&mut a, "Anwenden"); assert_eq!(letzte(&a), "Textgroesse(150)"); assert_eq!(a.faktor(), 1.5); assert!((a.breite - breite / 1.5).abs() < 0.01); a.hoehe = 1900.0; let n = a.getan.len(); let _ = a.update(Message::TextAnwenden); assert_eq!(a.getan.len(), n);
    klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), "Textgroesse(100)"); assert!((a.breite - breite).abs() < 0.01 && a.faktor() == 1.0);
}
#[test] fn symbole_tempo_und_hintergrund() {
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; for (o, w) in [(Ort::Leiste, "Symbole(Leiste, Gross)"), (Ort::Desktop, "Symbole(Desktop, Gross)"), (Ort::Menue, "Symbole(Menue, Gross)")] { let _ = a.update(Message::Tat(Tat::Symbole(o, Symbolgroesse::Gross))); assert_eq!(letzte(&a), w) } let x = a.d.aussehen.as_ref().unwrap(); assert_eq!((x.leiste, x.desktop, x.menue), (Symbolgroesse::Gross, Symbolgroesse::Gross, 64)); a.seite = Seite::Schriften;
    a.d.aussehen.as_mut().unwrap().menue = 56; assert!(sieht(&a, "Eigene Grösse aus „Startmenü einrichten“")); a.seite = Seite::Aussehen;
    for (w, t, f) in [("Sehr schnell", "Tempo(SehrSchnell)", 0.25), ("Vollständig", "Tempo(Vollstaendig)", 1.5), ("Aus", "Tempo(Aus)", 0.0)] { klick(&mut a, w); assert_eq!(letzte(&a), t); assert_eq!(a.tempo, f) }
    // Ein Klick nimmt das helle und das dunkle Bild zusammen
    klick(&mut a, "SuisseTux Berge"); let Some(Tat::Bild { hell, dunkel }) = a.getan.last() else { panic!() }; assert!(hell.contains("SuisseTux-Berge/contents/images/") && dunkel.contains("SuisseTux-Berge/contents/images_dark/")); klick(&mut a, "Eigenes Bild auswählen"); assert_eq!(letzte(&a), "BildWaehlen(Beide)"); klick(&mut a, "Berge, gezeichnet"); assert_eq!(letzte(&a), r#"Bild { hell: "", dunkel: "" }"#);
    // Nur für den dunklen Modus: Das helle Bild bleibt, und die Zeile sagt, was wo gilt
    klick(&mut a, "SuisseTux Berge"); klick(&mut a, "Nur dunkel"); assert!(!sieht(&a, "Berge, gezeichnet")); klick(&mut a, "Eigenes Bild auswählen"); assert_eq!(letzte(&a), "BildWaehlen(Dunkel)"); let x = a.d.aussehen.as_mut().unwrap(); x.bild_dunkel = concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/hintergrund/SuisseTUX-Schwung/contents/screenshot.jpg").into(); mit_bildern(&mut a);
    assert!(sieht(&a, "Hell: SuisseTux Berge, dunkel: screenshot.jpg")); bild(&a, "hell-45-BildNurDunkel"); klick(&mut a, "Hell und dunkel"); bild(&a, "hell-46-BildBeide"); klick(&mut a, "Nur hell"); klick(&mut a, "SuisseTux Berge"); let Some(Tat::Bild { dunkel, .. }) = a.getan.last() else { panic!() }; assert!(dunkel.ends_with("screenshot.jpg"));
}
fn waehlen(a: &mut App, o: Schriftort) { let r = iced::Rectangle { x: 600.0, y: 120.0, width: 240.0, height: 38.0 }; let _ = a.update(Message::WahlAuf(Feld::Schrift(o), r)); }
#[test] fn schrift_je_bereich() {
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; klick(&mut a, "Schrift und Symbole"); assert_eq!(a.seite, Seite::Schriften); assert!(!sieht(&a, "Alles auf Standard"));
    waehlen(&mut a, Schriftort::Titel); assert!(sieht(&a, "DejaVu Serif") && !sieht(&a, "Muster 50"), "nur sichtbare Zeilen werden gebaut"); assert_eq!(a.wahl.as_ref().unwrap().alle.len(), SCHRIFTEN.len() + 1); klick(&mut a, "DejaVu Serif"); assert_eq!(letzte(&a), r#"SchriftArt(Titel, "DejaVu Serif")"#); assert!(a.wahl.is_none() && sieht(&a, "DejaVu Serif"));
    // Terminal und Code: nur Schriften mit fester Breite
    waehlen(&mut a, Schriftort::Code); assert_eq!(a.wahl.as_ref().unwrap().alle.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Standard (Monaspace Neon)", "DejaVu Sans Mono", "Monaspace Neon Var"]); let _ = a.update(Message::WahlZu);
    // Weit unten gerollt oder gesucht: Die richtigen Zeilen sind da
    waehlen(&mut a, Schriftort::Desktop); let _ = a.update(Message::WahlRollt(50.0 * 38.0)); { let mut u = sim(&a); assert!(u.find("Muster 48").is_ok() && u.find("DejaVu Sans").is_err()) } let _ = a.update(Message::WahlSuche(s("muster 5"))); assert!(sieht(&a, "Muster 50")); klick(&mut a, "Muster 50"); assert_eq!(letzte(&a), r#"SchriftArt(Desktop, "Muster 50")"#);
    // Deinstallierte Schrift: Standard
    a.schriftarten = &SCHRIFTEN[..5]; assert!(!sieht(&a, "Muster 50")); waehlen(&mut a, Schriftort::Desktop); assert!(a.wahl.as_ref().unwrap().alle[0].2); let _ = a.update(Message::WahlZu);
    klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), "SchriftenAbWerk"); assert!(a.d.aussehen.as_ref().unwrap().schriften_ab_werk() && !sieht(&a, "Alles auf Standard"));
}
#[test] fn schriftgroesse_und_symbole_je_bereich() {
    let mut a = app(Seite::Schriften, false); a.hoehe = 1100.0; let x = a.d.aussehen.as_mut().unwrap(); (x.schriften.leiste.groesse, x.menue_schrift, x.schriften.code.groesse) = (150, 105, 80); assert!(sieht(&a, "150 %") && sieht(&a, "105 %") && sieht(&a, "80 %"));
    // Plus- und Minusknopf haben keinen Text: über die Pfeiltasten des Feldes sind sie im Teil selbst geprüft, hier zählt die Wirkung
    for (o, p) in [(Schriftort::Leiste, 140), (Schriftort::Menue, 110), (Schriftort::Code, 90)] { let _ = a.update(Message::Tat(Tat::SchriftGroesse(o, p))); assert_eq!(a.d.aussehen.as_ref().unwrap().schriftgroesse(o), p) } assert_eq!(a.d.aussehen.as_ref().unwrap().schriften.menue.groesse, 100);
    for o in [Ort::Leiste, Ort::Info, Ort::Menue, Ort::Desktop, Ort::Dateien] { let _ = a.update(Message::Tat(Tat::Symbole(o, Symbolgroesse::Klein))); assert_eq!(letzte(&a), format!("Symbole({o:?}, Klein)")) } let x = a.d.aussehen.as_ref().unwrap(); assert_eq!((x.info, x.dateien, x.menue), (Symbolgroesse::Klein, Some(Symbolgroesse::Klein), 36));
    a.d.aussehen.as_mut().unwrap().dateien = None; assert!(sieht(&a, "Eigene Grösse aus dem Programm „Dateien“"));
}
/// Das Rad gleitet, ohne die Seite neu zu bauen; danach öffnet sich eine Liste direkt unter ihrem Feld
#[test] fn rollen_und_liste() {
    use iced::{Event, Point, mouse, window}; let mut a = app(Seite::Bildschirm, false); a.hoehe = 460.0; a.tempo = 0.0; let nachrichten: Vec<Message> = { let mut u = sim(&a); u.point_at(Point::new(600.0, 300.0)); let jetzt = std::time::Instant::now();
        let _ = u.simulate([Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } }), Event::Window(window::Event::RedrawRequested(jetzt))]); u.click("Normal").unwrap(); u.into_messages().collect() };
    let Some(Message::WahlAuf(Feld::Drehung, r)) = nachrichten.last() else { panic!("{nachrichten:?}") }; let unten = { let b = app(Seite::Bildschirm, false); let mut u = sim(&b); u.click("Normal").unwrap(); let m: Vec<Message> = u.into_messages().collect(); let Some(Message::WahlAuf(_, r)) = m.last() else { panic!() }; r.y };
    assert!(nachrichten.len() == 1, "Rollen darf keine Nachricht auslösen"); assert!((unten - r.y - suieinstellungen::rollen::RASTE).abs() < 1.0 || r.y < unten, "{unten} {}", r.y);
}
#[test] fn nur_eine_passwortfrage() {
    let mut a = app(Seite::Zeit, false); let _ = a.update(Message::Tat(Tat::Metrisch(false))); assert_eq!(a.getan.len(), 1); let _ = a.update(Message::Tat(Tat::Region(s("de_DE.UTF-8")))); assert_eq!(a.getan.len(), 1); assert_eq!(a.meldung.unwrap().0, "Zuerst das offene Passwortfenster beantworten");
    beantwortet(&mut a); let _ = a.update(Message::Tat(Tat::Region(s("de_DE.UTF-8")))); assert_eq!(a.getan.len(), 2);
}
#[test] fn werbeschutz() {
    const Z: &str = "Werbung und Tracker sperren"; let mut a = app(Seite::Sicherheit, false); a.hoehe = 980.0; assert!(sieht(&a, Z) && sieht(&a, "Aktualisiert am 28.12.2026. Geht eine Seite nicht, hier ausschalten"));
    let _ = a.update(Message::Tat(Tat::Werbeschutz(false))); assert_eq!(letzte(&a), "Werbeschutz(false)"); assert!(sieht(&a, "Gilt für alle Programme auf diesem PC"));
    // Fragt nach dem Passwort: keine zweite Frage daneben
    let n = a.getan.len(); let _ = a.update(Message::Tat(Tat::Werbeschutz(true))); assert_eq!(a.getan.len(), n); beantwortet(&mut a); let _ = a.update(Message::Tat(Tat::Werbeschutz(true))); assert_eq!(letzte(&a), "Werbeschutz(true)");
    let w = |a: &mut App, w| a.d.sicherheit.as_mut().unwrap().werbung = w; w(&mut a, Some(Werbeschutz { an: true, ..Default::default() })); assert!(sieht(&a, "Noch nicht aktualisiert. Geht eine Seite nicht, hier ausschalten")); w(&mut a, Some(Werbeschutz { kaputt: true, ..Default::default() })); assert!(sieht(&a, "Die Datei /etc/hosts wurde von Hand verändert")); w(&mut a, None); assert!(!sieht(&a, Z));
}
#[test] fn sprache_wechseln() {
    let mut a = app(Seite::Zeit, false); a.d.zeit.as_mut().unwrap().neu_anmelden = false; assert!(sim(&a).find("Jetzt abmelden").is_err()); klick(&mut a, "Deutsch (Schweiz)"); bild(&a, "hell-23-Sprachen"); klick(&mut a, "Français (Suisse)"); assert_eq!(letzte(&a), "Sprache(\"fr_CH\")"); let n = a.getan.len();
    // Unterwegs: Fortschritt statt Auswahl, nichts zum Abbrechen
    for (i, (s, text)) in [(Schritt::Laden, "Sprache wird heruntergeladen …"), (Schritt::Einspielen, "Sprache wird installiert …"), (Schritt::Anpassen, "Startbild und Programme werden angepasst, das dauert etwa eine Minute")].into_iter().enumerate() {
        let _ = a.update(Message::Ereignis(Ereignis::Sprache(Some(Sprachlauf { ziel: "fr_CH".into(), schritt: s, prozent: 50 })))); assert!(sim(&a).find(text).is_ok()); assert!(sim(&a).find("Deutsch (Schweiz)").is_err()); bild(&a, &format!("hell-{}-Sprachlauf", 24 + i)); }
    a.d.zeit.as_mut().unwrap().neu_anmelden = true; assert!(sim(&a).find("Jetzt abmelden").is_err()); a.d.sprachlauf = None; a.meldung = None; assert_eq!(a.getan.len(), n); bild(&a, "hell-27-Abmelden");
    klick(&mut a, "Jetzt abmelden"); assert_eq!(a.getan.len(), n); klick(&mut a, "Abmelden"); assert_eq!(letzte(&a), "Abmelden");
}
#[test] fn variable_bildrate_nur_auf_wunsch() {
    const Z: &str = "Variable Bildrate (VRR, G-Sync, FreeSync)"; let mut a = app(Seite::Bildschirm, false); a.hoehe = 1000.0; assert!(sim(&a).find(t(Z)).is_ok()); assert!(sim(&a).find("„Automatisch“ gilt für Spiele und Videos im Vollbild").is_ok());
    klick(&mut a, "Automatisch"); assert_eq!(letzte(&a), "Vrr(\"DP-1\", 2)"); assert_eq!(a.d.anzeige.as_ref().unwrap().schirme[0].vrr, Some(2)); klick(&mut a, "Immer"); assert_eq!(letzte(&a), "Vrr(\"DP-1\", 1)"); klick(&mut a, "Aus"); assert_eq!(letzte(&a), "Vrr(\"DP-1\", 0)");
    // Andere Auflösung wählen: Die Stufe bleibt, wie der Benutzer sie gewählt hat
    klick(&mut a, "Automatisch"); klick(&mut a, "2560 × 1440 (empfohlen)".trim_end_matches(" (empfohlen)")); klick(&mut a, "1920 × 1080"); assert!(matches!(a.dialog, Some(Dialog::Behalten { .. }))); let Some(Tat::Anzeige { neu, alt }) = a.getan.last() else { panic!() }; assert_eq!((neu[0].vrr, alt[0].vrr, neu[0].modus.as_str()), (Some(2), Some(2), "3"));
    // Kann der Bildschirm es nicht, steht der Grund da und kein Schalter
    a.dialog = None; a.d.anzeige.as_mut().unwrap().schirme[0].vrr = None; assert!(sieht(&a, Z) && sieht(&a, "Dieser Bildschirm unterstützt keine variable Bildrate") && !sieht(&a, "Immer"));
}
#[test] fn klicks() {
    let mut a = app(Seite::Ton, false); klick(&mut a, "Lautsprecher"); klick(&mut a, "HDMI"); assert_eq!(letzte(&a), "Ausgabe(\"b\")"); assert!(a.wahl.is_none()); klick(&mut a, "Tiefton"); assert_eq!(letzte(&a), "Testton { ziel: \"a\", kanaele: [\"FL\", \"FR\", \"FC\", \"LFE\", \"RL\", \"RR\", \"SL\", \"SR\"], nur: Some(3) }");
    let mut a = app(Seite::Ton, false); klick(&mut a, "Alle nacheinander"); assert!(letzte(&a).ends_with("nur: None }")); klick(&mut a, "5.1"); assert_eq!(letzte(&a), "Betriebsart(1, \"HiFi 5+1\")");
    let mut a = app(Seite::Ton, false); klick(&mut a, "Aufnehmen"); assert_eq!(letzte(&a), "Mikroprobe(\"m\")"); let _ = a.update(Message::Regler(Regler::TonApp(42), 0.4)); assert_eq!(letzte(&a), "AppLaut(42, 0.4)"); assert!(!a.d.ton.as_ref().unwrap().apps[1].stumm); let _ = a.update(Message::Regler(Regler::Balance, -0.5)); assert_eq!(letzte(&a), "Balance(-0.5)"); assert!(sieht(&a, "L 50"));
    // S/PDIF und Kopfhörer: 7.1 ist gewählt, die Leitung trägt aber nur zwei Kanäle
    assert!(!sieht(&a, "Dieser Ausgang überträgt nur Stereo")); { let x = a.d.ton.as_mut().unwrap(); x.ausgaben[1].karte = Some(1); x.ausgabe = s("b"); } assert!(sieht(&a, "Dieser Ausgang überträgt nur Stereo") && !sieht(&a, "Tiefton"));
    klick(&mut a, "Aussehen"); assert_eq!(a.seite, Seite::Aussehen); klick(&mut a, "Dunkel"); assert_eq!(letzte(&a), "Dunkel(true)"); assert!(a.f.dunkel); a.hoehe = 2700.0; klick(&mut a, "Sehr gross"); assert_eq!(letzte(&a), "Zeigergroesse(2)");
    klick(&mut a, "Violett"); assert_eq!(letzte(&a), "Mauszeiger(3)"); assert_eq!(a.d.aussehen.as_ref().unwrap().zeiger, Some(3));
    klick(&mut a, "Internet"); klick(&mut a, "WLAN"); assert_eq!((a.seite, letzte(&a).as_str()), (Seite::Wlan, "Mauszeiger(3)")); klick(&mut a, "Vergessen"); assert_eq!(letzte(&a), "WlanVergessen(\"Bergblick\")");
    let mut a = app(Seite::System, false); klick(&mut a, "Umbenennen"); assert!(matches!(a.dialog, Some(Dialog::Name { .. }))); let _ = a.update(Message::Eingabe(0, Geheim(s("Büro")))); let _ = a.update(Message::DialogOk); assert_eq!(letzte(&a), "Name(\"Büro\")"); klick(&mut a, "Über diesen PC"); assert_eq!(a.seite, Seite::Info); taste(&mut a, Named::Escape); assert_eq!(a.seite, Seite::System);
}
#[test] fn energie_seite() {
    let mut a = app(Seite::Energie, false); a.hoehe = 1500.0; schalten(&mut a, "Energiesparen blockieren"); assert_eq!(letzte(&a), "Blockieren(true)"); assert_eq!(a.d.energie.as_ref().unwrap().blockiert, Some(true)); klick(&mut a, "Höchste"); assert_eq!(letzte(&a), "Leistung(\"performance\")"); assert!(sieht(&a, "Firefox blockiert gerade"));
    klick(&mut a, "Nachfragen"); klick(&mut a, "Ausschalten"); assert_eq!(letzte(&a), "Einschalttaste(8)"); klick(&mut a, "2 Minuten"); klick(&mut a, "Nie"); assert_eq!(letzte(&a), "Dunkler { akku: true, min: 0 }"); schalten(&mut a, "Akku schonen"); assert_eq!(letzte(&a), "AkkuSchonen(true)");
    // Fester PC: nichts von Akku und Deckel. Ist gar nichts eingestellt, gibt es auch nichts zu blockieren
    let x = a.d.energie.as_mut().unwrap(); (x.akku, x.deckel, x.schonen, x.blockiert, x.netz) = (None, None, None, Some(false), Zeiten::default()); assert!(!["Mit Akku (82 %)", "Akku schonen", "Warnen ab", "Energiesparen blockieren", "Deckel schliessen am Netz"].iter().any(|w| sieht(&a, w))); assert!(sieht(&a, "Ein-/Aus-Taste") && sieht(&a, "Wenn niemand am PC ist"));
}
#[test] fn drucker_seite() {
    let mut a = app(Seite::Geraete, false); klick(&mut a, "HP Color LaserJet M283, Brother HL-L2350DW"); assert_eq!(a.seite, Seite::Drucker); assert_eq!(letzte(&a), "DruckerSuchen"); assert!(sieht(&a, "Suche läuft …") && sieht(&a, "Angehalten · Kein Papier · 1 Auftrag") && sieht(&a, "Druckt gerade · Büro · 1 Auftrag"));
    a.hoehe = 1500.0; a.warten.clear(); klick(&mut a, "Als Standard"); assert_eq!(letzte(&a), "DruckerStandard(\"Brother\")"); assert!(a.d.drucker.as_ref().unwrap().drucker[1].standard); klick(&mut a, "Einstellungen"); assert_eq!(a.druck_offen.as_deref(), Some("HP"));
    klick(&mut a, "A4"); klick(&mut a, "US Letter"); assert_eq!(letzte(&a), "DruckerOption { kennung: \"HP\", schluessel: \"PageSize\", wert: \"Letter\" }"); assert!(sieht(&a, "US Letter") && sieht(&a, "Bald ersetzen") && !sieht(&a, "Fixierung")); klick(&mut a, "Anzeigen"); assert!(sieht(&a, "Fixierung"));
    klick(&mut a, "Testseite drucken"); assert_eq!(letzte(&a), "Testseite(\"HP\")"); assert!(sieht(&a, "Wird gesendet …")); klick(&mut a, "Umbenennen"); let _ = a.update(Message::Eingabe(0, Geheim(s("Flur")))); taste(&mut a, Named::Enter); assert_eq!(letzte(&a), "DruckerName { kennung: \"HP\", name: \"Flur\", ort: \"Büro\" }");
    klick(&mut a, "Entfernen"); assert!(matches!(a.dialog, Some(Dialog::DruckerWeg { .. })) && !letzte(&a).starts_with("DruckerWeg")); let _ = a.update(Message::DialogOk); assert_eq!(letzte(&a), "DruckerWeg(\"HP\")"); klick(&mut a, "Abbrechen"); assert_eq!(letzte(&a), "AuftragWeg(12)");
    // Gefundenen Drucker einrichten; ohne eindeutigen Treiber fragt der Dialog danach
    let gut = |a: &mut App, w: &str, f: Folge| { let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Drucker, warten: Some(w.into()), folge: Some(f), fehler: None, passwort: false, probe: false, gut: true })); };
    // „Einrichten“ in der Mitteilung: gleich einrichten, danach ist dieser Drucker aufgeklappt; ein zweiter Klick tut nichts
    { let f = Druckfund { name: "Brother HL-L3270".into(), adresse: "dnssd://Brother%20HL-L3270._ipp._tcp.local/".into(), treiberlos: true, ..Default::default() }; let n = a.getan.len(); let _ = a.drucker_einrichten(f.clone()); let _ = a.drucker_einrichten(f.clone()); assert_eq!(a.getan.len(), n + 1); assert!(letzte(&a).starts_with("DruckerNeu(Druckfund { name: \"Brother HL-L3270\""));
      assert!(sim(&a).find("Wird eingerichtet …").is_ok() || sim(&a).find("Im Netzwerk").is_err()); let w = f.adresse.clone(); gut(&mut a, &w, Folge::DruckerDa("HP_Color_LaserJet_M283".into(), f.adresse)); assert_eq!(a.druck_offen.as_deref(), Some("HP_Color_LaserJet_M283")); }
    a.druck_offen = None; gut(&mut a, "druckersuche", Folge::Druckfunde(funde())); klick(&mut a, "Einrichten"); assert!(letzte(&a).starts_with("DruckerNeu(Druckfund { name: \"Canon TS5300 series\"") && sieht(&a, "Wird eingerichtet …")); gut(&mut a, "dnssd://Canon", Folge::DruckerDa(s("Canon"), s("dnssd://Canon"))); assert!(!sieht(&a, "Canon TS5300 series") && a.druck_offen.as_deref() == Some("Canon"));
    gut(&mut a, "usb://Samsung/ML-1640", Folge::TreiberFehlt(funde().pop().unwrap())); assert_eq!(letzte(&a), "DruckerTreiber"); assert!(sieht(&a, "Liste wird gelesen …")); let _ = a.update(Message::DialogOk); assert!(a.dialog.is_some(), "ohne Treiber geht es nicht weiter");
    // Die Liste kam nicht: Der Dialog sagt es und wartet nicht ewig
    let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Drucker, warten: Some(s("treiber")), folge: None, fehler: Some("Das hat nicht geklappt"), passwort: false, probe: false, gut: false })); assert!(a.dialog.is_some() && sieht(&a, "Keine Treiber gefunden") && !sieht(&a, "Liste wird gelesen …"));
    gut(&mut a, "treiber", Folge::Treiber((0..30).map(|i| (format!("drv:///{i}"), format!("Samsung ML-{i}"))).collect())); { let mut u = sim(&a); let _ = u.click("Auswählen"); for m in u.into_messages().collect::<Vec<_>>() { let _ = a.update(m); } } let _ = a.update(Message::WahlSuche(s("ml-17"))); taste(&mut a, Named::Enter); let _ = a.update(Message::DialogOk); assert!(letzte(&a).ends_with("Some(\"drv:///17\"))"), "{}", letzte(&a));
    a.hoehe = 1500.0; klick(&mut a, "Adresse eingeben"); let _ = a.update(Message::Eingabe(0, Geheim(s("file:///etc/passwd")))); let _ = a.update(Message::DialogOk); assert!(a.dialog.is_some()); let _ = a.update(Message::Eingabe(0, Geheim(s(" 192.168.1.50 ")))); let _ = a.update(Message::DialogOk); assert_eq!(letzte(&a), "DruckerAdresse(\"192.168.1.50\", None)");
    a.d.drucker = Some(Druckseite::default()); assert!(sieht(&a, "Der Druckdienst antwortet nicht"));
}
#[test] fn firewall_seite() {
    let mut a = app(Seite::Sicherheit, false); klick(&mut a, "Firewall"); assert_eq!(a.seite, Seite::Firewall); a.hoehe = 1500.0; taste(&mut a, Named::Escape); assert_eq!(a.seite, Seite::Sicherheit); klick(&mut a, "Firewall"); let tut = |a: &mut App, w: Auftrag| { beantwortet(a); let _ = a.update(Message::Tat(Tat::Firewall(w))); };
    assert!(sieht(&a, "Mediaserver") && sieht(&a, "Von aussen erlaubt · Port 8080 TCP · 192.168.1.0/24") && sieht(&a, "Nach aussen gesperrt · 203.0.113.9") && !sieht(&a, "Damit schützt die Firewall nicht mehr"));
    klick(&mut a, "Entfernen"); assert!(letzte(&a).contains("Mediaserver")); assert!(!sieht(&a, "Mediaserver")); klick(&mut a, "Neue Regel"); assert!(matches!(a.dialog, Some(Dialog::Regel { .. }))); let n = a.getan.len(); klick(&mut a, "Hinzufügen"); assert!(a.getan.len() == n && sieht(&a, "Bitte einen Port oder eine Adresse angeben"));
    for (i, w) in [(0, "5000-5010"), (1, "10.0.0.0/8"), (2, "Spiel")] { let _ = a.update(Message::Eingabe(i, Geheim(s(w)))); } klick(&mut a, "UDP"); klick(&mut a, "Hinzufügen"); assert_eq!(a.getan.last(), Some(&Tat::Firewall(Auftrag::Neu { erlaubt: true, hinaus: false, proto: Protokoll::Udp, ports: s("5000:5010"), adresse: s("10.0.0.0/8"), name: s("Spiel") }))); assert!(a.dialog.is_none());
    tut(&mut a, Auftrag::Dienst(s("steam"), true)); assert!(suieinstellungen::firewall::DIENSTE[1].an(a.d.firewall.as_ref().unwrap())); tut(&mut a, Auftrag::Herein(Politik::Erlauben)); assert!(sieht(&a, "Damit schützt die Firewall nicht mehr")); klick(&mut a, "Zurücksetzen"); assert!(matches!(a.dialog, Some(Dialog::FirewallAbWerk))); beantwortet(&mut a); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Firewall(Auftrag::AbWerk)));
    // Ein Schalter hinter einer eigenen Sperre sagt es
    let vor = "Ganz oder teilweise gesperrt: Eine Ihrer eigenen Regeln geht vor"; assert!(!sieht(&a, vor)); a.d.firewall.as_mut().unwrap().regeln.insert(0, suieinstellungen::firewall::lesen("ufw deny 27036/tcp").unwrap()); assert!(sieht(&a, vor));
    tut(&mut a, Auftrag::An(false)); assert!(!sieht(&a, "Grundregeln") && sieht(&a, "Ausgeschaltet: Andere Geräte im Netz erreichen diesen PC ungehindert"));
}
#[test] fn hinter_dem_dialog_geht_nichts() { let mut a = app(Seite::System, false); a.dialog = Some(Dialog::FingerWeg(None)); let mut u = sim(&a); let _ = u.click("Umbenennen"); assert_eq!(u.into_messages().count(), 0); drop(a); }
#[test] fn liste_mit_tasten() { let mut a = app(Seite::Zeit, false); klick(&mut a, "Zürich (Europa)"); let _ = a.update(Message::WahlSuche(s("ort 7"))); taste(&mut a, Named::Enter); assert_eq!(letzte(&a), "Zone(\"Test/Ort_7\")"); klick(&mut a, "Zürich (Europa)"); taste(&mut a, Named::ArrowDown); taste(&mut a, Named::Enter); assert_eq!(letzte(&a), "Zone(\"Test/Ort_41\")"); klick(&mut a, "Zürich (Europa)"); taste(&mut a, Named::Escape); assert!(a.wahl.is_none()); }
/// F5 und der Rechtsklick auf eine freie Stelle lesen die Seite neu; ein offener Dialog bleibt unberührt
#[test] fn aktualisieren() {
    let mut a = app(Seite::Drucker, false); let vorher = a.getan.len(); let mut u = sim(&a); u.tap_key(Key::Named(Named::F5)); let v: Vec<_> = u.into_messages().collect(); assert!(matches!(v[..], [Message::Neu]), "{v:?}"); for m in v { let _ = a.update(m); } assert!(a.getan.len() > vorher, "auf der Druckerseite wird auch neu gesucht");
    let mut u = sim(&a); u.point_at(iced::Point::new(a.breite - 40.0, a.hoehe - 60.0)); u.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right))]); u.point_at(iced::Point::new(a.breite - 60.0, a.hoehe - 38.0)); u.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)), iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))]); let v: Vec<_> = u.into_messages().collect(); assert!(matches!(v[..], [Message::Neu]), "{v:?}");
}
#[test] fn suche_springt_zur_zeile() { let mut a = app(Seite::Ton, false); let _ = a.update(Message::Suche(s("blaulicht"))); let _ = a.update(Message::Treffer(0)); assert_eq!((a.seite, a.hervor.map(|h| h.0)), (Seite::Bildschirm, Some("Nachtlicht"))); }
#[test] fn regler_und_fremde_aenderung() {
    let mut a = app(Seite::Ton, false); let _ = a.update(Message::Regler(Regler::Laut, 0.3)); assert_eq!(letzte(&a), "Laut(0.3)");
    // Beim Ziehen springt der Regler nicht zurück
    let mut t = a.d.ton.clone().unwrap(); t.ausgaben[0].laut = 0.9; let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Ton(t)))); assert_eq!(a.d.ton.as_ref().unwrap().ausgaben[0].laut, 0.3);
    let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Aussehen(Aussehen { dunkel: true, ..Default::default() })))); assert!(a.f.dunkel);
}
/// Jede Auswahlliste hat Einträge, und jeder tut etwas
#[test] fn listen() { let a = app(Seite::Bildschirm, false); for f in [Feld::Aufloesung, Feld::Groesse, Feld::Rate, Feld::Drehung, Feld::Ausgabe, Feld::Eingabe, Feld::Betriebsart(1), Feld::App(2), Feld::StartNeu, Feld::Sperre, Feld::Dunkler(false), Feld::Aus(true), Feld::Standby(false), Feld::Einschalttaste, Feld::Deckel(true), Feld::AkkuNiedrig, Feld::AkkuKritisch, Feld::Zone, Feld::Sprache, Feld::Region, Feld::Belegung(0), Feld::BelegungNeu] { let v = suieinstellungen::seiten::moeglichkeiten(&a, &f); assert!(!v.is_empty(), "{f:?}"); let gewaehlt = v.iter().filter(|x| x.2).count(); assert_eq!(gewaehlt, !matches!(f, Feld::StartNeu | Feld::BelegungNeu) as usize, "{f:?}") } }

/// Vom Knopf bis zum eingelernten Finger, dazu Abbruch, Fehler und fehlender Sensor
#[test] fn finger_einrichten() {
    let dabei = |a: &App| match &a.dialog { Some(Dialog::Finger { finger, lage }) => (*finger, lage.clone()), x => panic!("{x:?}") }; let zeile = |a: &mut App, z: &str| { let _ = a.update(Message::Ereignis(Ereignis::FingerSchritt(z.into()))); };
    let ende = |a: &mut App, gut: bool, fehler: Option<&'static str>| { a.warten.clear(); let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Sicherheit, warten: Some(s("rechte")), folge: gut.then_some(Folge::FingerFertig), fehler, passwort: false, probe: false, gut })); };
    let mut a = app(Seite::Sicherheit, false); klick(&mut a, "Einrichten"); assert_eq!(dabei(&a), (0, Lage::Wahl)); assert!(a.getan.is_empty());
    klick(&mut a, "Rechter Zeigefinger"); assert!(a.wahl.is_some()); klick(&mut a, "Linker Daumen"); assert_eq!(dabei(&a).0, 7); assert!(a.wahl.is_none());
    klick(&mut a, "Einlernen"); assert_eq!(letzte(&a), "FingerEin(7)"); assert_eq!(dabei(&a).1, Lage::Passwort);
    // Passwortfrage abgebrochen: zurück zur Wahl, der Finger bleibt gewählt
    ende(&mut a, false, Some("Ohne Bestätigung bleibt alles, wie es war")); assert_eq!(dabei(&a), (7, Lage::Wahl));
    klick(&mut a, "Einlernen"); zeile(&mut a, "Paket: laden 40"); assert!(sieht(&a, "Wird geladen 40 %")); taste(&mut a, Named::Escape); assert!(a.dialog.is_some(), "beim Installieren gibt es kein Abbrechen");
    for z in ["Enrolling left-thumb finger.", "Berührungen: 5", "Enroll result: enroll-stage-passed", "Enroll result: enroll-stage-passed"] { zeile(&mut a, z) } assert!(sieht(&a, "2 von 5 Berührungen") && sieht(&a, "Jetzt etwas weiter links auflegen.") && sieht(&a, "Linker Daumen"));
    ende(&mut a, true, None); assert_eq!(dabei(&a).1, Lage::Fertig); klick(&mut a, "Fertig"); assert!(a.dialog.is_none());
    // Schon gespeicherter Finger: Der Grund bleibt stehen, ein anderer Finger lässt sich gleich wählen
    klick(&mut a, "Einrichten"); klick(&mut a, "Einlernen"); zeile(&mut a, "Enrolling x"); zeile(&mut a, "Enroll result: enroll-duplicate"); ende(&mut a, false, Some("Der Finger wurde nicht eingelernt")); assert!(sieht(&a, "Dieser Finger ist schon gespeichert, vielleicht bei einem anderen Benutzer. Bitte einen anderen nehmen.")); klick(&mut a, "Noch einmal versuchen"); assert_eq!(dabei(&a).1, Lage::Passwort);
    // Abbrechen während des Einlernens; späte Zeilen öffnen nichts mehr
    zeile(&mut a, "Enrolling x"); klick(&mut a, "Abbrechen"); assert!(a.dialog.is_none()); zeile(&mut a, "Enroll result: enroll-stage-passed"); ende(&mut a, false, Some("Abgebrochen. Es bleibt beim Passwort")); assert!(a.dialog.is_none());
    for (f, l, da) in [(Finger::KeinSensor, true, false), (Finger::Fehlt, true, true), (Finger::Fehlt, false, true), (Finger::Aus, false, true), (Finger::Aus, true, true)] { let mut a = app(Seite::Sicherheit, false); let x = a.d.sicherheit.as_mut().unwrap(); (x.finger, x.laufwerk) = (f, Some(l)); assert!(sieht(&a, "Fingerabdruck")); assert_eq!(sieht(&a, "Einrichten"), da); if f == Finger::KeinSensor { assert!(sieht(&a, "Kein Fingerabdrucksensor gefunden") && sieht(&a, "Nicht verfügbar")) } }
}
/// Ohne verschlüsselte Festplatte geht alles gleich, mit einem ruhigen Hinweis zu den gespeicherten Passwörtern
#[test] fn finger_ohne_verschluesselung() {
    let hinweis = "Nach dem Einschalten meldet Sie der Finger am Desktop an. Für gespeicherte Passwörter kann einmal Ihr Anmeldepasswort nötig sein.";
    for (l, da) in [(Some(false), true), (Some(true), false), (None, false)] { let mut a = app(Seite::Sicherheit, false); a.d.sicherheit.as_mut().unwrap().laufwerk = l; klick(&mut a, "Einrichten"); assert_eq!(sieht(&a, hinweis), da); assert!(sieht(&a, "Das Passwort funktioniert immer, auch ohne Sensor.")); if da { bild(&a, "hell-54-FingerOhneVerschluesselung") } klick(&mut a, "Einlernen"); assert!(letzte(&a).starts_with("FingerEin(")) }
}
#[test] fn handyseite() {
    for dunkel in [false, true] { let mut a = app(Seite::Handy, dunkel); a.hoehe = 1500.0; bild(&a, if dunkel { "dunkel-58-Handy" } else { "hell-58-Handy" }) } let mut a = app(Seite::Handy, false); (a.breite, a.hoehe) = (620.0, 1700.0); bild(&a, "hell-59-HandySchmal");
    let mut a = app(Seite::Handy, false); a.hoehe = 1500.0; assert!(sieht(&a, "Verbunden · Akku 82 %, lädt") && sieht(&a, "4F1A09C2") && sieht(&a, "Nicht erreichbar. Ist es eingeschaltet und im gleichen Netz?"));
    for (k, t) in [("Klingeln", r#"Handy("anna", Klingeln)"#), ("Auswählen", r#"Handy("anna", Datei)"#), ("Öffnen", r#"Handy("anna", Ordner)"#), ("Ablehnen", r#"Handy("lea", Nein)"#), ("Koppeln", r#"Handy("lea", Ja)"#), ("Entkoppeln", r#"Handy("anna", Weg)"#)] { klick(&mut a, k); assert_eq!(letzte(&a), t) }
    // Während die Dateiauswahl offen ist, kommt keine zweite
    let n = a.getan.len(); { let mut u = sim(&a); let _ = u.click("Auswählen"); assert_eq!(u.into_messages().count(), 0) } assert_eq!(a.getan.len(), n);
    schalten(&mut a, "Zwischenablage teilen"); assert_eq!(letzte(&a), r#"Handy("anna", Ablage(true))"#); assert!(sieht(&a, "Alles Kopierte geht sofort ans Handy, auch kopierte Passwörter")); schalten(&mut a, "Mitteilungen vom Handy"); assert_eq!(letzte(&a), r#"Handy("anna", Mitteilungen(false))"#);
    // Hier begonnen: Zustimmen kann man nur auf dem Handy
    let h = a.d.handy.as_mut().unwrap(); h.geraete.retain(|g| g.id == "reto"); klick(&mut a, "Koppeln"); assert_eq!(letzte(&a), r#"Handy("reto", Koppeln)"#); let g = &mut a.d.handy.as_mut().unwrap().geraete[0]; (g.frage, g.code) = (Frage::Hier, s("00FFA1B2")); assert!(sieht(&a, "00FFA1B2") && !sieht(&a, "Koppeln")); klick(&mut a, "Abbrechen"); assert_eq!(letzte(&a), r#"Handy("reto", Nein)"#);
    // Die App auf dem Handy erlaubt nicht alles; noch keines da; Programm fehlt
    a.d.handy.as_mut().unwrap().geraete = vec![Telefon { id: s("x"), name: s("X"), gekoppelt: true, da: true, ..Default::default() }]; assert!(sieht(&a, "Auf dem Handy erlauben") && !sieht(&a, "Klingeln") && !sieht(&a, "Öffnen")); a.d.handy.as_mut().unwrap().geraete.clear(); assert!(sieht(&a, "Suche läuft …")); bild(&a, "hell-5A-HandyKeines"); a.d.handy = Some(Handyseite::default()); assert!(sieht(&a, "KDE Connect ist nicht installiert"));
    for w in ["Handy", "Telefon", "smartphone", "telefono", "téléphone"] { assert_eq!(suieinstellungen::suche::finden(w)[0].titel, "Handy", "{w}") } for w in ["handy", "telefon", "smartphone", "kdeconnect"] { assert_eq!(Seite::aus(w), Some(Seite::Handy)) }
}
/// Auf den Schalter klicken, der rechts in derselben Zeile steht
fn schalten(a: &mut App, zeile: &str) {
    beantwortet(a); let m: Vec<Message> = { let mut u = sim(a); let y = u.find(zeile).unwrap_or_else(|e| panic!("{zeile}: {e}")).bounds().y + 18.0; u.point_at(iced::Point::new(1036.0, y)); u.simulate(iced_test::simulator::click()); u.into_messages().collect() };
    assert!(!m.is_empty(), "Schalter „{zeile}“ tut nichts"); for m in m { let _ = a.update(m); }
}
#[test] fn systemklaenge() {
    let k = |a: &App| a.d.aussehen.as_ref().unwrap().klaenge.clone();
    let mut a = app(Seite::Ton, false); a.hoehe = 1700.0; schalten(&mut a, "Systemklänge"); assert!(!k(&a).an && letzte(&a).starts_with("Klaenge(")); assert!(sim(&a).find("Geräte anstecken und entfernen").is_err());
    schalten(&mut a, "Systemklänge"); schalten(&mut a, "Geräte anstecken und entfernen"); let x = k(&a); assert!(x.an && x.anmelden && !x.geraete && x.mitteilungen); schalten(&mut a, "Mitteilungen und Warnungen"); assert!(!k(&a).mitteilungen);
    klick(&mut a, "Anhören"); assert!(letzte(&a).starts_with("Klangprobe(Anmelden"), "{}", letzte(&a));
    let mut a = app(Seite::System, false); a.hoehe = 1700.0; schalten(&mut a, "An Updates erinnern"); assert!(!a.d.aussehen.as_ref().unwrap().erinnern); assert_eq!(letzte(&a), "Erinnern(false)");
}

// ---------------------------------------------------------------- Benutzer
const GESICHTER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../grafik/aus/benutzerbilder");
/// Seite mit gelesenen Bildern, als wäre alles im Hintergrund fertig geworden
fn benutzer(dunkel: bool) -> App {
    let mut a = app(Seite::Benutzer, dunkel); a.gesichter = gesicht::vorlagen(std::path::Path::new(GESICHTER)); assert!(a.gesichter.len() >= 12, "Bilder aus quellen/grafik fehlen");
    for (i, k) in ["a", "b"].iter().enumerate() { a.d.benutzer.as_mut().unwrap().leute[i].bild = Some(s(k)); let h = a.gesichter[i * 5 + 1].1.clone(); a.bilder.insert(s(k), Some(h)); } a
}
fn bm(a: &mut App, b: Bm) { let _ = a.update(Message::Benutzer(b)); }
/// Ein Feld im Dialog füllen: 0 Name, 1 Benutzername, dann neu, noch einmal, heutiges, eigenes, eigenes noch einmal
fn tippen(a: &mut App, v: &[(usize, &str)]) { for (i, w) in v { let _ = a.update(Message::Eingabe(*i, Geheim(s(w)))); } }
/// Der blaue Knopf im Dialog; auf der Seite dahinter steht oft das gleiche Wort
fn ja(a: &mut App) { beantwortet(a); let _ = a.update(Message::DialogOk); }
fn benutzer_ende(a: &mut App, fehler: Option<&'static str>) { a.warten.clear(); let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Benutzer, warten: Some(s("rechte")), folge: None, fehler, passwort: false, probe: false, gut: fehler.is_none() })); }
fn foto() -> std::sync::Arc<image::RgbImage> { std::sync::Arc::new(image::RgbImage::from_fn(640, 480, |x, y| image::Rgb(if (x as i32 - 320).pow(2) + (y as i32 - 200).pow(2) < 9000 { [236, 188, 150] } else if y > 330 && (x as i32 - 320).abs() < 150 { [40, 110, 170] } else { [(180 + x / 12) as u8, 214, (200 + y / 12) as u8] }))) }
#[test] fn benutzer_bilder() {
    for dunkel in [false, true] { let h = if dunkel { "dunkel" } else { "hell" }; let b = |a: &App, n: &str| bild(a, &format!("{h}-7{n}"));
        let mut a = benutzer(dunkel); b(&a, "0-Benutzer"); bm(&mut a, Bm::Aufklappen(s("reto"))); a.hoehe = 1250.0; b(&a, "1-BenutzerOffen"); a.hoehe = 980.0;
        klick(&mut a, "Hinzufügen"); b(&a, "2-Neu"); bm(&mut a, Bm::Blatt(Blatt::Bilder)); bm(&mut a, Bm::Vorlage(4)); b(&a, "3-Bilder"); bm(&mut a, Bm::Uebernehmen); tippen(&mut a, &[(0, "Zoë Müller"), (2, "geheimnis"), (3, "geheimnis")]); b(&a, "4-NeuVoll"); klick(&mut a, "Weiter"); b(&a, "5-Laufwerk"); bm(&mut a, Bm::Wie(Wie::Eigenes)); b(&a, "6-LaufwerkEigenes");
        let mut a = benutzer(dunkel); klick(&mut a, "Bild ändern"); bm(&mut a, Bm::Blatt(Blatt::Kamera)); b(&a, "7-KameraWartet"); let f = foto(); bm(&mut a, Bm::Kamera(kamera::Meldung::Bild { spiegel: gesicht::rund(&f, 480), ganz: f })); b(&a, "8-Kamera"); klick(&mut a, "Aufnehmen"); let _ = a.update(Message::Regler(Regler::Bildgroesse, 1.4)); b(&a, "9-Ausschnitt");
        for (n, art) in [("A-Weg", Art::Weg), ("B-Passwort", Art::Passwort), ("C-Laufwerk", Art::Laufwerk), ("D-Name", Art::Name)] { let mut a = benutzer(dunkel); a.dialog = Some(Dialog::Benutzer(Box::new(Formular::neu(art, "reto", "Reto Muster")))); b(&a, n) }
        let mut a = app(Seite::Sicherheit, dunkel); a.hoehe = 1250.0; let x = a.d.sicherheit.as_mut().unwrap(); (x.finger, x.fingerliste) = (Finger::An, Some(vec![0, 1, 7])); b(&a, "E-Finger"); klick(&mut a, "Löschen"); b(&a, "F-FingerWeg");
        let mut a = app(Seite::Schriften, dunkel); a.hoehe = 1500.0; a.d.aussehen.as_mut().unwrap().leistenhoehe = 72; b(&a, "G-Taskleiste");
        let mut a = app(Seite::Apps, dunkel); a.hoehe = 1150.0; for k in a.bildwuensche() { let h = dienste::symbole::bild(&k); a.bilder.insert(k, h); } b(&a, "H-Apps"); let r = iced::Rectangle { x: 700.0, y: 260.0, width: 240.0, height: 38.0 }; let _ = a.update(Message::WahlAuf(Feld::App(2), r)); b(&a, "I-AppsListe");
    }
    let mut a = benutzer(false); (a.breite, a.hoehe) = (620.0, 900.0); bild(&a, "hell-7J-schmal"); klick(&mut a, "Hinzufügen"); bild(&a, "hell-7K-schmal"); bm(&mut a, Bm::Blatt(Blatt::Bilder)); bild(&a, "hell-7L-schmal");
    // Kleinstes Fenster: Die Knöpfe bleiben erreichbar
    for (n, art, blatt) in [("M", Art::Neu, Blatt::Angaben), ("N", Art::Neu, Blatt::Laufwerk), ("O", Art::Bild, Blatt::Kamera), ("P", Art::Bild, Blatt::Bilder)] { let mut a = benutzer(false); (a.breite, a.hoehe) = (620.0, 460.0); a.dialog = Some(Dialog::Benutzer(Box::new(Formular::neu(art, "mia", "Mia")))); bm(&mut a, Bm::Blatt(blatt)); bild(&a, &format!("hell-7{n}-klein")) }
}
/// Anlegen: Benutzername folgt dem Namen, Fehler stehen im Dialog, der Auftrag trägt alles, Passwörter stehen nirgends
#[test] fn benutzer_anlegen() {
    let form = |a: &App| match &a.dialog { Some(Dialog::Benutzer(f)) => (f.blatt, f.konto.clone(), f.laeuft), x => panic!("{x:?}") }; let mut a = benutzer(false); klick(&mut a, "Hinzufügen");
    taste(&mut a, Named::Enter); assert!(sieht(&a, "Bitte einen Namen eingeben")); tippen(&mut a, &[(0, "Reto Muster")]); assert_eq!(form(&a).1, "reto2", "schon vergeben"); tippen(&mut a, &[(1, "reto"), (2, "geheimnis"), (3, "geheimnis")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Diesen Benutzernamen gibt es schon"));
    tippen(&mut a, &[(1, "root")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Diesen Benutzernamen braucht das System selbst")); tippen(&mut a, &[(1, "Zoë")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Benutzername: nur kleine Buchstaben a bis z, Ziffern und Bindestrich")); tippen(&mut a, &[(1, ""), (0, "Zoë Müller")]); assert_eq!(form(&a).1, "zoe");
    tippen(&mut a, &[(2, "kurz")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Das Passwort braucht mindestens 8 Zeichen")); tippen(&mut a, &[(2, "geheimnis-ü")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Die beiden Passwörter sind nicht gleich")); tippen(&mut a, &[(3, "geheimnis-ü")]); bm(&mut a, Bm::Verwalter); taste(&mut a, Named::Enter);
    // Umlaute gehen beim Einschalten nicht: gleich das eigene Laufwerkspasswort vorgewählt
    assert_eq!(form(&a).0, Blatt::Laufwerk); assert!(a.getan.is_empty()); taste(&mut a, Named::Enter); assert!(sieht(&a, "Das Passwort braucht mindestens 8 Zeichen")); klick(&mut a, "Mit dem gleichen Passwort"); ja(&mut a); assert!(sieht(&a, "Umlaute und Akzente gehen beim Einschalten nicht. Bitte ein eigenes Laufwerkspasswort ohne sie wählen"));
    bm(&mut a, Bm::Wie(Wie::Eigenes)); tippen(&mut a, &[(5, "laufwerk-1"), (6, "laufwerk-1")]); ja(&mut a); assert!(sieht(&a, "Bitte das heutige Laufwerkspasswort eingeben")); tippen(&mut a, &[(4, "bisheriges")]); ja(&mut a);
    let l = letzte(&a); assert!(l.contains("zoe") && l.contains("Zoë Müller") && l.contains("verwalter: true") && l.contains("bild: false") && l.contains("laufwerk: Some"), "{l}"); for w in ["geheimnis", "laufwerk-1", "bisheriges"] { assert!(!l.contains(w) && !format!("{:?}", a.dialog).contains(w), "Passwort im Protokoll") } assert!(form(&a).2);
    // Falsches Laufwerkspasswort: Dialog bleibt offen, nichts geht verloren
    taste(&mut a, Named::Escape); assert!(a.dialog.is_some()); benutzer_ende(&mut a, Some("Das heutige Laufwerkspasswort stimmt nicht")); assert!(sieht(&a, "Das heutige Laufwerkspasswort stimmt nicht")); let n = a.getan.len(); ja(&mut a); assert_eq!(a.getan.len(), n + 1); benutzer_ende(&mut a, None); assert!(a.dialog.is_none());
    // Ohne Verschlüsselung gibt es die Frage nach dem Laufwerk nicht
    let mut a = benutzer(false); a.d.benutzer.as_mut().unwrap().verschluesselt = Some(false); klick(&mut a, "Hinzufügen"); tippen(&mut a, &[(0, "Mia"), (2, "geheimnis"), (3, "geheimnis")]); taste(&mut a, Named::Enter); assert!(letzte(&a).contains("laufwerk: None"), "{}", letzte(&a));
    // Allein mit automatischer Anmeldung: der Hinweis steht da
    let mut a = benutzer(false); let x = a.d.benutzer.as_mut().unwrap(); x.leute.truncate(1); x.auto = Some(s("anna")); klick(&mut a, "Hinzufügen"); assert!(sieht(&a, "Die automatische Anmeldung wird ausgeschaltet, damit beim Start jeder sein Konto wählen kann."));
}
#[test] fn benutzer_verwalten() {
    let mut a = benutzer(false); bm(&mut a, Bm::Aufklappen(s("reto"))); a.hoehe = 1250.0; klick(&mut a, "Entfernen"); ja(&mut a); assert_eq!(letzte(&a), "Benutzer(Weg { konto: \"reto\", loeschen: false }, None)", "Vorgabe: Dateien behalten");
    // Entfernt, nur der Platz auf dem Laufwerk blieb: Der Dialog ist zu, die Meldung steht unten
    benutzer_ende(&mut a, Some("Entfernt. Das Laufwerkspasswort liess sich aber nicht löschen")); assert!(a.dialog.is_none() && a.meldung.is_some());
    klick(&mut a, "Entfernen"); klick(&mut a, "Dateien löschen"); klick(&mut a, "Entfernen und löschen"); assert!(letzte(&a).contains("loeschen: true"));
    // „Erledigt“ nur, wenn nichts mehr daliegt; sonst steht der Ort da
    for (ordner, ort, offen, satz) in [("", "/home/reto", true, "Das Konto ist entfernt. Seine Dateien liegen aber noch in /home/reto"), ("", "/home/reto", false, "Entfernt. Die Dateien gehören jetzt Ihnen und liegen in /home/reto"), ("reto", "", false, "Entfernt. Die Dateien liegen in Ihrem persönlichen Ordner"), ("", "", false, "Erledigt")] {
        let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Benutzer, warten: Some(s("rechte")), folge: Some(Folge::Benutzer(suieinstellungen::benutzer::Ergebnis { ordner: s(ordner), ort: s(ort), offen })), fehler: None, passwort: false, probe: false, gut: true })); assert_eq!(a.meldung.map(|m| (m.0, m.1)), Some((satz, !offen))); assert!(a.dialog.is_none() && sieht(&a, satz)) } a.warten.clear();
    // Das neue Laufwerkspasswort gilt schon, nur das alte blieb: kein „noch einmal versuchen“
    let mut f = Formular::neu(Art::Laufwerk, "reto", "Reto Muster"); f.laeuft = true; a.dialog = Some(Dialog::Benutzer(Box::new(f))); benutzer_ende(&mut a, Some(suieinstellungen::benutzer::Nein::AltesBleibt.text())); assert!(a.dialog.is_none()); assert_eq!(a.meldung.map(|m| m.1), Some(false)); a.meldung = None;
    klick(&mut a, "Zurücksetzen"); tippen(&mut a, &[(2, "neues-wort"), (3, "neues-wort")]); taste(&mut a, Named::Enter); assert!(letzte(&a).starts_with("Benutzer(Passwort { konto: \"reto\"") && !letzte(&a).contains("neues-wort")); benutzer_ende(&mut a, None);
    klick(&mut a, "Verwalten"); let v = suieinstellungen::seiten::moeglichkeiten(&a, &Feld::Auto); assert_eq!((v.len(), v[0].2), (4, true)); a.d.benutzer.as_mut().unwrap().finger = true; assert!(sieht(&a, "Nicht möglich"));
    // Der eigene Name: keine Zeile zum Entfernen für das eigene Konto
    let mut a = benutzer(false); assert!(!sieht(&a, "Entfernen")); klick(&mut a, "Ändern");
    tippen(&mut a, &[(0, "Anna, Meier")]); taste(&mut a, Named::Enter); assert!(sieht(&a, "Im Namen geht kein Doppelpunkt, Komma, Gleichheitszeichen oder Anführungszeichen")); tippen(&mut a, &[(0, "Anna Meier")]); taste(&mut a, Named::Enter); assert_eq!(letzte(&a), "Benutzer(Name { konto: \"anna\", name: \"Anna Meier\" }, None)");
}
/// Bild wählen, Ausschnitt verschieben, Kamera nur im eigenen Blatt
#[test] fn benutzerbild_und_kamera() {
    let blatt = |a: &App| match &a.dialog { Some(Dialog::Benutzer(f)) => f.blatt, x => panic!("{x:?}") }; let mut a = benutzer(false); klick(&mut a, "Bild ändern"); assert_eq!(blatt(&a), Blatt::Bilder); { let mut u = sim(&a); let _ = u.click("Übernehmen"); assert_eq!(u.into_messages().count(), 0, "ohne Wahl kein Übernehmen"); }
    bm(&mut a, Bm::Vorlage(2)); klick(&mut a, "Übernehmen"); assert!(letzte(&a).starts_with("EigenesBild(Some"), "{}", letzte(&a)); a.warten.clear(); let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Benutzer, warten: Some(s("eigenes bild")), folge: Some(Folge::EigenesBild), fehler: None, passwort: false, probe: false, gut: true })); assert!(a.dialog.is_none());
    klick(&mut a, "Bild ändern"); klick(&mut a, "Ohne Bild"); klick(&mut a, "Übernehmen"); assert_eq!(letzte(&a), "EigenesBild(None)"); a.warten.clear(); a.dialog = None;
    // Die Sprache wechselt gerade: Das Bild geht trotzdem los. Ihr Ende lässt den Dialog in Ruhe, erst das eigene schliesst ihn
    klick(&mut a, "Bild ändern"); bm(&mut a, Bm::Vorlage(2)); a.warten.push(s("rechte")); let _ = a.update(Message::DialogOk); assert!(letzte(&a).starts_with("EigenesBild(Some")); let ende = |a: &mut App, w: &str| { let _ = a.update(Message::Getan(Ergebnis { seite: Seite::Benutzer, warten: Some(s(w)), folge: None, fehler: None, passwort: false, probe: false, gut: true })); }; ende(&mut a, "rechte"); assert!(a.dialog.is_some()); ende(&mut a, "eigenes bild"); assert!(a.dialog.is_none());
    klick(&mut a, "Bild ändern"); klick(&mut a, "Foto aufnehmen"); assert_eq!(blatt(&a), Blatt::Kamera); { let mut u = sim(&a); let _ = u.click("Aufnehmen"); assert_eq!(u.into_messages().count(), 0, "ohne Bild kein Auslösen"); }
    let f = foto(); let m = || Bm::Kamera(kamera::Meldung::Bild { spiegel: gesicht::rund(&f, 96), ganz: f.clone() }); bm(&mut a, m()); klick(&mut a, "Aufnehmen"); assert_eq!(blatt(&a), Blatt::Ausschnitt); bm(&mut a, m()); assert_eq!(blatt(&a), Blatt::Ausschnitt, "späte Bilder ändern nichts");
    for b in [Bm::Druecken(true), Bm::Ziehen(iced::Point::new(100.0, 100.0)), Bm::Ziehen(iced::Point::new(60.0, 100.0)), Bm::Druecken(false)] { bm(&mut a, b) } klick(&mut a, "Noch einmal"); assert_eq!(blatt(&a), Blatt::Kamera); bm(&mut a, Bm::Kamera(kamera::Meldung::Fehler("Die Kamera antwortet nicht mehr"))); assert!(sieht(&a, "Die Kamera antwortet nicht mehr")); klick(&mut a, "Noch einmal versuchen"); bm(&mut a, m()); klick(&mut a, "Aufnehmen"); klick(&mut a, "Übernehmen"); assert!(letzte(&a).starts_with("EigenesBild(Some"));
    // Ohne Kamera kein Knopf dafür
    let mut a = benutzer(false); a.d.benutzer.as_mut().unwrap().kameras.clear(); klick(&mut a, "Bild ändern"); assert!(!sieht(&a, "Foto aufnehmen"));
}
/// Mehrere Finger: schon gespeicherte stehen nicht mehr zur Wahl, jedes Löschen fragt zuerst
#[test] fn mehrere_finger() {
    let mut a = app(Seite::Sicherheit, false); a.hoehe = 1250.0; let x = a.d.sicherheit.as_mut().unwrap(); (x.finger, x.fingerliste) = (Finger::An, Some(vec![0, 7])); klick(&mut a, "Einlernen"); assert!(matches!(a.dialog, Some(Dialog::Finger { finger: 1, .. })), "{:?}", a.dialog); assert_eq!(suieinstellungen::seiten::moeglichkeiten(&a, &Feld::Finger).len(), 8); let _ = a.update(Message::DialogZu);
    klick(&mut a, "Löschen"); assert!(a.getan.is_empty() && sieht(&a, "Die anderen Finger und das Passwort gelten weiterhin.")); let _ = a.update(Message::DialogOk); assert_eq!(letzte(&a), "FingerWeg(Some(0))"); a.warten.clear();
    klick(&mut a, "Alle löschen"); assert!(sieht(&a, "Danach geht die Anmeldung wieder nur mit dem Passwort.")); let _ = a.update(Message::DialogOk); assert_eq!(letzte(&a), "FingerWeg(None)"); a.warten.clear();
    // Alle zehn gespeichert: nichts mehr hinzuzufügen; der letzte Finger sagt, was danach gilt
    a.d.sicherheit.as_mut().unwrap().fingerliste = Some((0..10).collect()); a.hoehe = 1900.0; assert!(!sieht(&a, "Finger hinzufügen")); a.d.sicherheit.as_mut().unwrap().fingerliste = Some(vec![3]); assert!(!sieht(&a, "Alle löschen")); klick(&mut a, "Löschen"); assert!(sieht(&a, "Danach geht die Anmeldung wieder nur mit dem Passwort."));
}
#[test] fn taskleiste_titelleiste_numlock() {
    let mut a = app(Seite::Schriften, false); a.hoehe = 1500.0; assert!(!sieht(&a, "Zurücksetzen")); let _ = a.update(Message::Regler(Regler::Leistenhoehe, 71.6)); let _ = a.update(Message::ReglerLos(Regler::Leistenhoehe)); assert_eq!(letzte(&a), "Leistenhoehe(72)"); assert!(sieht(&a, "72") && sieht(&a, "Eigene Höhe, passend wären 56")); let _ = a.update(Message::HoeheText(Some(s("8x")))); assert!(letzte(&a) == "Leistenhoehe(72)" && a.hoehe_text.as_deref() == Some("8"), "8 ist zu niedrig, bleibt aber stehen"); let _ = a.update(Message::HoeheText(Some(s("88")))); let _ = a.update(Message::ReglerLos(Regler::Leistenhoehe)); assert_eq!(letzte(&a), "Leistenhoehe(88)"); let _ = a.update(Message::HoeheText(None)); assert!(a.hoehe_text.is_none());
    klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), "Leistenhoehe(0)");
    let _ = a.update(Message::Tat(Tat::Leistenlage(kern::einstellungen::Lage::Links))); let x = a.d.aussehen.as_ref().unwrap(); assert_eq!((x.leistenlage, x.menuelage), (kern::einstellungen::Lage::Links, kern::einstellungen::Lage::Links), "Startmenü zieht mit"); let _ = a.update(Message::Tat(Tat::Menuelage(kern::einstellungen::Lage::Rechts))); let x = a.d.aussehen.as_ref().unwrap(); assert_eq!((x.leistenlage, x.menuelage), (kern::einstellungen::Lage::Links, kern::einstellungen::Lage::Rechts));
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; schalten(&mut a, "Schwarze Titelleiste"); assert_eq!(letzte(&a), "Titelleiste(true)"); let mut a = app(Seite::Tastatur, false); schalten(&mut a, "Ziffernblock einschalten"); assert_eq!(letzte(&a), "Numlock(false)"); a.d.tastatur.as_mut().unwrap().numlock = None; assert!(!sieht(&a, "Ziffernblock einschalten"));
    let mut a = app(Seite::Apps, false); a.hoehe = 1150.0; schalten(&mut a, "Übersicht im Terminal"); assert_eq!(letzte(&a), "Uebersicht(false)");
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; schalten(&mut a, "Glas"); assert_eq!(letzte(&a), "Glas(true)"); a.d.aussehen.as_mut().unwrap().weich = false; assert!(sieht(&a, "Glas") && sieht(&a, "Diese Grafikausgabe kann nicht weichzeichnen. Bis es geht, bleibt alles deckend"), "der Schalter bleibt da");
    // Fenstertitel: die untere Grenze folgt der Titelschrift
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; assert!(!sieht(&a, "Zurücksetzen") && sieht(&a, "40")); let _ = a.update(Message::Regler(Regler::Titelhoehe, 27.6)); let _ = a.update(Message::ReglerLos(Regler::Titelhoehe)); assert_eq!(letzte(&a), "Titelhoehe(28)"); assert!(sieht(&a, "28") && sieht(&a, "Eigene Höhe, Standard wäre 40")); let _ = a.update(Message::TitelText(Some(s("23")))); assert!(letzte(&a) == "Titelhoehe(28)" && a.hoehe_text.as_deref() == Some("23")); let _ = a.update(Message::TitelText(None));
    let x = a.d.aussehen.as_mut().unwrap(); x.titelzeile = 41.0; assert_eq!((x.titelgrenzen(), x.titelhoch(28), x.titelhoch(0)), ((47, 80), 47, 55)); assert!(sieht(&a, "47") && sieht(&a, "Eigene Höhe, Standard wäre 55")); klick(&mut a, "Zurücksetzen"); assert_eq!(letzte(&a), "Titelhoehe(0)");
    // Aufruf aus der Taskleiste: gleich zur richtigen Zeile
    let mut a = app(Seite::Bildschirm, false); let _ = a.update(Message::Ereignis(Ereignis::Seite(Seite::aus("taskleiste"), Seite::stelle("taskleiste")))); assert_eq!((a.seite, a.hervor.map(|h| h.0)), (Seite::Schriften, Some("Taskleiste")));
}

// ---------------------------------------------------------------- Design
/// Ein Klick stellt Farben und Bild sofort um; bedienbar mit Maus und Tastatur, zu finden über die Suche
#[test] fn design() {
    let zeigen = |id: &'static str, dunkel: bool| { let mut a = app(Seite::Aussehen, dunkel); a.hoehe = 780.0; let _ = a.update(Message::Tat(Tat::Design(id))); mit_bildern(&mut a); a };
    for d in &kern::designs::ALLE { for dunkel in [false, true] { bild(&zeigen(d.id, dunkel), &format!("design-{}-{}", d.id, if dunkel { "dunkel" } else { "hell" })) } }
    let mut a = zeigen("indigo", false); (a.breite, a.hoehe) = (620.0, 1100.0); bild(&a, "design-schmal"); let mut a = zeigen("kupfer", true); a.seite = Seite::Ton; a.hoehe = 1100.0; bild(&a, "design-ton-kupfer");
    let mut a = app(Seite::Aussehen, false); a.hoehe = 2700.0; for n in ["SuisseTux", "Indigo", "Smaragd", "Rosé", "Kupfer", "Graphit", "Arena"] { assert!(sieht(&a, n), "{n}") } klick(&mut a, "Kupfer"); assert_eq!(letzte(&a), "Design(\"kupfer\")"); assert_eq!((a.f, a.d.aussehen.as_ref().unwrap().design.as_str()), (Farben::design(false, "kupfer"), "kupfer"));
    klick(&mut a, "Dunkel"); assert_eq!(letzte(&a), "Dunkel(true)"); assert_eq!(a.f, Farben::design(true, "kupfer")); schalten(&mut a, "Hintergrundbild mitwechseln"); assert_eq!(letzte(&a), "DesignBild(false)"); assert!(!a.d.aussehen.as_ref().unwrap().design_bild); klick(&mut a, "SuisseTux"); assert_eq!(a.f, Farben::neu(true), "Grunddesign wie bisher");
    // Was der Desktop meldet, gilt sofort: auch ein anderes Design bei gleichem Hell oder Dunkel
    let mut x = a.d.aussehen.clone().unwrap(); x.design = s("arena"); let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Aussehen(x)))); assert_eq!(a.f, Farben::design(true, "arena"));
    for w in ["design", "farben", "akzentfarbe", "kupfer", "thème"] { let mut a = app(Seite::Ton, false); let _ = a.update(Message::Suche(s(w))); let _ = a.update(Message::Treffer(0)); assert_eq!((a.seite, a.hervor.map(|h| h.0)), (Seite::Aussehen, Some("Design")), "{w}") }
}
/// Symbolsatz und Ordnerfarbe: sofort umgestellt, das Design bestimmt die Farbe mit, eine eigene Wahl überlebt den Wechsel
#[test] fn symbole_und_ordnerfarbe() {
    let bereit = |dunkel| { let mut a = app(Seite::Aussehen, dunkel); a.hoehe = 2400.0; a }; let thema = |a: &App| a.d.aussehen.as_ref().unwrap().symbolwahl().thema();
    let mut a = bereit(false); assert_eq!(thema(&a), "suissetux"); for n in ["Kiesel", "Klassisch Modern", "Passend zum Design", "Türkis", "Gelb"] { assert!(sieht(&a, n), "{n}") } assert!(!sieht(&a, "Je nach Art"));
    klick(&mut a, "Kupfer"); assert_eq!(thema(&a), "suissetux-kupfer", "zieht mit dem Design"); klick(&mut a, "Gelb"); assert_eq!((letzte(&a).as_str(), thema(&a)), ("Ordnerfarbe(Some(Gelb))", "suissetux-gelb")); klick(&mut a, "Arena"); assert_eq!(thema(&a), "suissetux-gelb", "eigene Wahl bleibt");
    klick(&mut a, "Klassisch Modern"); assert_eq!((letzte(&a).as_str(), thema(&a)), ("Symbolsatz(Klassisch)", "suissetux-klassisch")); assert!(sieht(&a, "Je nach Art") && !sieht(&a, "Passend zum Design") && !sieht(&a, "Türkis"));
    klick(&mut a, "Kiesel"); assert_eq!(thema(&a), "suissetux-gelb", "nichts vergessen"); klick(&mut a, "Passend zum Design"); assert_eq!((letzte(&a).as_str(), thema(&a)), ("Ordnerfarbe(None)", "suissetux-tuerkis"));
    for (w, ziel) in [("symbolsatz", "Symbole"), ("ordnerfarbe", "Ordnerfarbe"), ("folder colour", "Ordnerfarbe"), ("icônes", "Symbole")] { let mut a = app(Seite::Ton, false); let _ = a.update(Message::Suche(s(w))); let _ = a.update(Message::Treffer(0)); assert_eq!((a.seite, a.hervor.map(|h| h.0)), (Seite::Aussehen, Some(ziel)), "{w}") }
    for (n, satz, farbe, design, dunkel, breit) in [("kiesel", "kiesel", "design", "suissetux", false, 1120.0), ("kiesel-rose", "kiesel", "design", "rose", true, 1120.0), ("gelb", "kiesel", "gelb", "graphit", false, 1120.0), ("klassisch", "klassisch", "design", "suissetux", false, 1120.0), ("schmal", "kiesel", "smaragd", "smaragd", true, 620.0)] {
        let mut a = bereit(dunkel); a.breite = breit; let mut x = a.d.aussehen.clone().unwrap(); (x.symbolsatz, x.ordnerfarbe, x.design) = (s(satz), s(farbe), s(design)); let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Aussehen(x)))); mit_bildern(&mut a); bild(&a, &format!("symbole-{n}"));
    }
}
/// Die Vorschaubilder sind klein: Auch alle zusammen sind sofort da
#[test] fn designbilder_sind_klein() { let a = app(Seite::Aussehen, true); let x = a.d.aussehen.as_ref().unwrap(); assert_eq!(x.designbilder.len(), 7); for p in x.designbilder.iter().flatten() { assert!(std::fs::metadata(p).unwrap_or_else(|e| panic!("{p}: {e}")).len() < 80_000, "{p}") } }

/// Seite „Wiederherstellung“: Bilder aller Lagen und jeder Weg, den ein Mensch dort gehen kann
#[test] fn wiederherstellung_bilder() {
    for dunkel in [false, true] { let h = if dunkel { "dunkel" } else { "hell" };
        let mut a = app(Seite::Wiederherstellung, dunkel); a.hoehe = 1150.0; bild(&a, &format!("{h}-70-Wiederherstellung"));
        let u = a.d.staende.as_mut().unwrap().as_mut().unwrap(); (u.probe, u.automatisch) = (Some(12), true); u.befunde.push(::staende::Befund { was: s("dienste"), gut: false, zusatz: s("NetworkManager.service") }); bild(&a, &format!("{h}-71-StandAutomatisch"));
        let u = a.d.staende.as_mut().unwrap().as_mut().unwrap(); (u.probe, u.automatisch) = (Some(14), false); bild(&a, &format!("{h}-72-StandProbe"));
        a.d.staende = Some(None); a.hoehe = 500.0; bild(&a, &format!("{h}-73-OhneBtrfs"));
        let mut a = app(Seite::Wiederherstellung, dunkel); for (n, d) in [("74-StandNeu", Dialog::StandNeu { name: s("Vor dem neuen Grafiktreiber") }), ("75-StandAusprobieren", Dialog::StandProbe { nr: 14, name: s("22.01.2027, 14:40") }), ("76-StandBehalten", Dialog::StandBehalten), ("77-AllesLoeschen", Dialog::StandAlles { sicher: true })] { a.dialog = Some(d); bild(&a, &format!("{h}-{n}")) } }
}
#[test] fn wiederherstellung_bedienen() {
    use suieinstellungen::standseite::Standtat as St; let neu = || { let mut a = app(Seite::Wiederherstellung, false); a.hoehe = 1500.0; a };
    let mut a = neu(); klick(&mut a, "Erstellen"); assert!(matches!(a.dialog, Some(Dialog::StandNeu { .. }))); let _ = a.update(Message::Eingabe(0, Geheim(s("  Vor\nUmbau  ")))); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Anlegen(s("VorUmbau")))));
    // Ohne Bestätigung geschieht nichts
    let mut a = neu(); klick(&mut a, "Ausprobieren"); assert!(a.getan.is_empty()); let _ = a.update(Message::DialogZu); assert!(a.getan.is_empty()); klick(&mut a, "Ausprobieren"); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Probe(12))));
    // Löschen gibt es nur bei gewöhnlichen Ständen: Der erste Knopf gehört dem neusten davon
    let mut a = neu(); klick(&mut a, "Löschen"); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Loeschen(14))));
    let mut a = neu(); a.d.staende.as_mut().unwrap().as_mut().unwrap().staende.retain(|e| e.art != "normal"); { let mut u = sim(&a); assert!(u.click("Löschen").is_err()) }
    // Alles löschen verlangt zuerst den Schalter
    let mut a = neu(); klick(&mut a, "Alles löschen"); let _ = a.update(Message::DialogOk); assert!(a.getan.is_empty() && a.dialog.is_some()); let _ = a.update(Message::Eingabe(0, Geheim::default())); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::AllesLoeschen)));
    let mut a = neu(); klick(&mut a, "Etwas stimmt nicht"); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Anhalten(true))));
    // Während der Probe: behalten oder zurück, sonst nichts
    let mut a = neu(); a.d.staende.as_mut().unwrap().as_mut().unwrap().probe = Some(14); for x in ["Erstellen", "Ausprobieren", "Löschen", "Alles löschen"] { assert!(sim(&a).click(x).is_err(), "{x}") } klick(&mut a, "Diesen Stand behalten"); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Behalten)));
    beantwortet(&mut a); klick(&mut a, "Zurück zum bisherigen System"); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Neustart)));
    let mut a = neu(); let u = a.d.staende.as_mut().unwrap().as_mut().unwrap(); (u.probe, u.automatisch) = (Some(12), true); klick(&mut a, "Update nochmals versuchen"); let _ = a.update(Message::DialogOk); assert_eq!(a.getan.last(), Some(&Tat::Stand(St::Nochmals)));
}
/// AppArmor und Antivirenprogramme: jede Lage in Worten, Knopf nur mit Oberfläche, nie ein Ausschalter
#[test] fn schutzstand_anzeigen() {
    use schutzstand::{Apparmor, Echtzeit, Grund, Lage, Programm, Stand}; const AA: &str = "Schutz vor schädlichen Programmen (AppArmor)";
    let p = |name: &str, stand, echtzeit, nur_ordner, liste, oeffnen: Option<&str>| Programm { kennung: name.to_lowercase(), name: s(name), bekannt: true, stand, echtzeit, nur_ordner, liste, oeffnen: oeffnen.map(s), symbol: oeffnen.map(s), dienste: vec![] }; let datum = Some(1_798_430_911);
    let faelle: Vec<(&str, Vec<Programm>, Vec<&str>)> = vec![
        ("Ohne", vec![], vec!["Kein Antivirenprogramm installiert", "Wird eines installiert, erscheint es hier von selbst"]),
        ("EsetAktiv", vec![p("ESET", Stand::Aktiv, Echtzeit::Geladen, false, datum, Some("eset"))], vec!["ESET", "Echtzeitschutz geladen, Einzelheiten im Programm · Virenliste vom 28.12.2026"]),
        ("ClamOhneEchtzeit", vec![p("ClamAV", Stand::Aktiv, Echtzeit::Aus, false, datum, None)], vec!["Echtzeitschutz aus · Virenliste vom 28.12.2026"]),
        ("ClamEchtzeit", vec![p("ClamAV", Stand::Aktiv, Echtzeit::Blockiert, true, datum, Some("clamtk"))], vec!["Echtzeitschutz aktiv für ausgewählte Ordner · Virenliste vom 28.12.2026"]),
        ("NichtAktiv", vec![p("Bitdefender", Stand::NichtAktiv, Echtzeit::Aus, false, None, None)], vec!["Installiert, aber nicht aktiv", "Echtzeitschutz aus · Alter der Virenliste nicht feststellbar"]),
        ("Mehrere", vec![p("ESET", Stand::Aktiv, Echtzeit::Blockiert, false, datum, Some("eset")), p("Hausschutz Muster", Stand::Unbekannt, Echtzeit::Unbekannt, false, None, None)], vec!["Echtzeitschutz aktiv · Virenliste vom 28.12.2026", "Hausschutz Muster", "Echtzeitschutz nicht feststellbar · Alter der Virenliste nicht feststellbar", "Nicht feststellbar"]),
    ];
    for dunkel in [false, true] { for (n, v, worte) in &faelle {
        let mut a = app(Seite::Sicherheit, dunkel); a.hoehe = 1150.0; let x = a.d.sicherheit.as_mut().unwrap(); x.schutz = Some(beispiel::schutz(v.clone())); x.schluessel = None; for w in worte.iter().chain(&[AA, "Begrenzt, worauf Programme zugreifen dürfen", "Aktiv"]) { assert!(sieht(&a, w), "{n}: {w}") }
        assert_eq!(sieht(&a, "Öffnen"), v.iter().any(|p| p.oeffnen.is_some()), "{n}"); bild(&a, &format!("{}-75-Schutz-{n}", if dunkel { "dunkel" } else { "hell" }));
    } }
    for (lage, grund, wort, satz) in [(Lage::Eingeschraenkt, Grund::Dienst, "Eingeschränkt", "Nicht alle Schutzregeln sind geladen. Starten Sie den PC neu."), (Lage::Eingeschraenkt, Grund::NurMeldung, "Eingeschränkt", "Verstösse werden nur aufgeschrieben, nicht verhindert. Das wurde von Hand so eingestellt."), (Lage::Aus, Grund::Kernel, "Aus", "Programme werden nicht begrenzt. Starten Sie den PC neu. Bleibt es dabei, ist der Schutz in den Startoptionen ausgeschaltet."), (Lage::Unbekannt, Grund::NichtLesbar, "Nicht feststellbar", "Begrenzt, worauf Programme zugreifen dürfen")] {
        let mut a = app(Seite::Sicherheit, false); a.hoehe = 1150.0; let b = a.d.sicherheit.as_mut().unwrap().schutz.as_mut().unwrap(); b.apparmor = Apparmor { lage, grund, ..Default::default() }; b.vollstaendig = lage != Lage::Unbekannt; assert!(sieht(&a, wort) && sieht(&a, satz), "{satz}"); assert_eq!(sieht(&a, "Kein Antivirenprogramm gefunden"), lage == Lage::Unbekannt); bild(&a, &format!("hell-76-AppArmor-{grund:?}"));
    }
    let mut a = app(Seite::Sicherheit, false); (a.breite, a.hoehe) = (620.0, 1500.0); a.d.sicherheit.as_mut().unwrap().schutz = Some(beispiel::schutz(faelle[3].1.clone())); bild(&a, "hell-77-Schutz-schmal"); klick(&mut a, "Öffnen"); assert_eq!(letzte(&a), "AppStarten(\"clamtk\")");
    let mut a = app(Seite::Sicherheit, false); a.hoehe = 1150.0; a.d.sicherheit.as_mut().unwrap().schutz = None; assert!(!sieht(&a, AA)); assert_eq!((Seite::aus("apparmor"), Seite::stelle("antivirus")), (Some(Seite::Sicherheit), Some("Antivirenprogramm")));
    for w in ["apparmor", "virenschutz", "antivirus", "eset", "malware"] { let f = suieinstellungen::suche::finden(w); assert!(f.iter().any(|e| e.seite == Seite::Sicherheit && (e.titel == AA || e.titel == "Antivirenprogramm")), "{w}: {f:?}") }
}
