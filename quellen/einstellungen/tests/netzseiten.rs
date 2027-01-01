// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seiten rund ums Netz bedienen und zeichnen, ohne etwas am System zu ändern; Bilder in `bau/arbeit/bilder-einstellungen`
use iced::Size;
use iced_test::Simulator;
use std::{path::PathBuf, sync::Once};
use suieinstellungen::{app::{App, Dialog, Ergebnis, Feld, Message}, daten::*, dienste::proxy::{Art as Proxyart, Proxy}, netz::{Angaben, Art, Blatt, Eap, Pruefung, Schutz, Weg}, netzseite::{Datei, Liste, Nm, VERBINDUNG, Zeile}, stil::{self, Farben}};
#[allow(dead_code)] mod beispiel;
use beispiel::{beispiel, s};

fn vor() { static E: Once = Once::new(); E.call_once(|| { unsafe { std::env::set_var("ICED_TEST_BACKEND", "tiny-skia"); std::env::set_var("XDG_CONFIG_HOME", std::env::temp_dir().join("sui-einstellungen-netztest")) };
    let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../schrift"); let mut z = iced::advanced::graphics::text::font_system().write().unwrap(); for n in ["Figtree-Regular.ttf", "Figtree-Medium.ttf", "Figtree-SemiBold.ttf", "Figtree-Bold.ttf", "MonaspaceNeon-Var.ttf"] { z.load_font(std::fs::read(o.join(n)).unwrap().into()) } }) }
fn app(seite: Seite, dunkel: bool) -> App { vor(); let mut a = App::neu(seite); a.trocken = true; a.d = beispiel(); a.f = Farben::neu(dunkel); a.hoehe = 980.0; a }
fn sim(a: &App) -> Simulator<'_, Message> { Simulator::with_size(iced::Settings { default_font: stil::schrift(), ..Default::default() }, Size::new(a.breite, a.hoehe), a.view()) }
fn bild(a: &App, name: &str) { let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../arbeit/bilder-einstellungen"); std::fs::create_dir_all(&o).unwrap(); let _ = std::fs::remove_file(o.join(format!("{name}-tiny-skia.png"))); assert!(sim(a).snapshot(&a.thema()).unwrap().matches_image(o.join(format!("{name}.png"))).unwrap()) }
fn sieht(a: &App, was: &str) -> bool { sim(a).find(was).is_ok() }
fn klick(a: &mut App, was: &str) { let m: Vec<Message> = { let mut u = sim(a); u.click(was).unwrap_or_else(|e| panic!("{was}: {e}")); u.into_messages().collect() }; assert!(!m.is_empty(), "„{was}“ tut nichts"); for m in m { let _ = a.update(m); } }
/// Letzter Schalter der Zeile mit diesem Titel
fn schalten(a: &mut App, zeile: &str) { let y = { let mut u = sim(a); u.find(zeile).unwrap_or_else(|e| panic!("{zeile}: {e}")).bounds().y + 18.0 }; let breite = a.breite; let m: Vec<Message> = { let mut u = sim(a); for x in (0..90).map(|i| breite - 45.0 - i as f32 * 4.0) { u.point_at(iced::Point::new(x, y)); let _ = u.simulate(iced_test::simulator::click()); if x < breite - 130.0 { break } } u.into_messages().collect() }; let m = m.into_iter().find(|m| matches!(m, Message::Tat(_) | Message::Netz(_))).unwrap_or_else(|| panic!("kein Schalter bei „{zeile}“")); let _ = a.update(m); }
/// Enter im Dialog; seine Knöpfe heissen manchmal wie einer auf der Seite dahinter
fn los(a: &mut App) { let _ = a.update(Message::DialogOk); }
fn letzte(a: &App) -> &Tat { a.getan.last().expect("nichts getan") }
fn tippen(a: &mut App, z: Zeile, w: &str) { let _ = a.update(Message::Netz(Nm::Text(z, Geheim(s(w))))); }
fn getan(a: &mut App, w: Option<&str>, folge: Option<Folge>, fehler: Option<&'static str>) { a.warten.clear(); let _ = a.update(Message::Getan(Ergebnis { seite: a.seite, warten: w.map(s), gut: fehler.is_none(), folge, fehler, passwort: false, probe: false })); }
fn waehlen(a: &mut App, l: Liste, was: &str) { let v = suieinstellungen::seiten::moeglichkeiten(a, &Feld::Netz(l)); let m = v.iter().find(|x| x.0 == was).unwrap_or_else(|| panic!("{l:?}: {was} fehlt in {:?}", v.iter().map(|x| &x.0).collect::<Vec<_>>())).1.clone(); let _ = a.update(m); }
fn formular(a: &App) -> &suieinstellungen::netzseite::Formular { match &a.dialog { Some(Dialog::Verbindung(d)) => d, d => panic!("{d:?}") } }
fn kabelangaben() -> Angaben { Angaben { name: s("Netzwerk zu Hause"), ..Angaben::leer(Art::Kabel) } }
fn bearbeiten(a: &mut App, v: Angaben) { getan(a, None, Some(Folge::Verbindung(s("/kabel"), Box::new(v))), None) }

/// VPN, die die App eines Anbieters aufgebaut hat: sichtbar und zu trennen, aber nicht zu bearbeiten
#[test] fn fremde_vpn() {
    use kern::vpn::{Stand, Vpn}; let v = |name: &str, schnitt: &str, lauf: &str| Vpn { name: s(name), stand: Stand::An, schnitt: s(schnitt), verbindung: if lauf.is_empty() { s("") } else { s("/c/9") }, lauf: s(lauf) };
    let mut a = app(Seite::Internet, false); let proton = v("ProtonVPN CH#12", "proton0", "/a/9"); a.d.netz.as_mut().unwrap().fremdvpn = vec![Fremdvpn { vpn: proton.clone(), app: Some((s("com.protonvpn.www"), s("Proton VPN"))) }];
    assert!(sieht(&a, "Verbunden mit ProtonVPN CH#12") && !sieht(&a, "Noch nicht eingerichtet")); klick(&mut a, "VPN"); assert_eq!(a.seite, Seite::Vpn);
    assert!(sieht(&a, "Von anderen Programmen") && sieht(&a, "ProtonVPN CH#12") && sieht(&a, "Verbunden · Proton VPN")); klick(&mut a, "Öffnen"); assert_eq!(letzte(&a), &Tat::AppStarten(s("com.protonvpn.www")));
    klick(&mut a, "Trennen"); assert_eq!(letzte(&a), &Tat::FremdvpnAus(Box::new(proton))); a.warten.clear();
    // Ein Tunnel, den wir nicht selbst trennen können, sagt das auch
    a.d.netz.as_mut().unwrap().fremdvpn = vec![Fremdvpn { vpn: v("VPN (tun0)", "tun0", ""), app: None }]; assert!(sieht(&a, "VPN (tun0)") && sieht(&a, "Verbunden · Trennen geht nur in dem Programm, das es verbunden hat") && !sieht(&a, "Trennen") && !sieht(&a, "Öffnen"));
}
#[test] fn uebersicht() {
    let mut a = app(Seite::Internet, false); assert!(sieht(&a, "Mit dem Internet verbunden") && sieht(&a, "Verbunden · 192.168.1.20 · 1 Gbit/s"));
    schalten(&mut a, "Kabel"); assert_eq!(letzte(&a), &Tat::GeraetAn(s("/k"), false)); assert_eq!(a.d.netz.as_ref().unwrap().kabel[0].stand, Netzstand::Getrennt); a.warten.clear(); assert!(sieht(&a, "Getrennt")); schalten(&mut a, "Kabel"); assert_eq!(letzte(&a), &Tat::GeraetAn(s("/k"), true)); a.warten.clear();
    schalten(&mut a, "WLAN"); assert_eq!(letzte(&a), &Tat::WlanAn(false)); schalten(&mut a, "VPN"); assert_eq!(letzte(&a), &Tat::VpnAn(s("/v"), true)); schalten(&mut a, "Flugmodus"); assert_eq!(letzte(&a), &Tat::Flugmodus(true)); schalten(&mut a, "Hotspot"); assert_eq!(letzte(&a), &Tat::HotspotLesen, "ohne eingerichteten Hotspot fragt der Dialog zuerst");
    klick(&mut a, "Kabel"); assert_eq!(a.seite, Seite::Kabel); let _ = a.update(Message::Zurueck); assert_eq!(a.seite, Seite::Internet); klick(&mut a, "Proxy"); assert_eq!(a.seite, Seite::Proxy); let _ = a.update(Message::Zurueck);
    a.warten.clear(); schalten(&mut a, "Netzwerk"); assert_eq!(letzte(&a), &Tat::NetzAn(false)); assert!(sieht(&a, "Alles ist aus: Kabel, WLAN, VPN und Hotspot") && !sieht(&a, "Kabel") && !sieht(&a, "Hotspot")); a.warten.clear(); schalten(&mut a, "Netzwerk"); assert_eq!(letzte(&a), &Tat::NetzAn(true));
    a.d.netz.as_mut().unwrap().internet = 2; klick(&mut a, "Öffnen"); assert_eq!(letzte(&a), &Tat::Anmeldeseite); a.d.netz = Some(Netz { rechner: s("pc"), ..Default::default() }); assert!(sieht(&a, "Der Netzwerkdienst antwortet nicht")); for z in [Seite::Kabel, Seite::Wlan, Seite::Vpn] { a.seite = z; assert!(sieht(&a, "Der Netzwerkdienst antwortet nicht")) }
    // Ohne Kabel eingesteckt gibt es nichts zu schalten; ein PC ohne Funk hat weder Hotspot noch Flugmodus
    let mut a = app(Seite::Internet, false); let n = a.d.netz.as_mut().unwrap(); n.kabel[0] = Netzgeraet { pfad: s("/k"), stand: Netzstand::KeinKabel, ..Default::default() }; (n.wlan, n.kann_hotspot, n.flug) = (vec![], false, None); assert!(sieht(&a, "Kein Kabel eingesteckt") && !["WLAN", "Hotspot", "Flugmodus", "Mobilfunk"].iter().any(|w| sieht(&a, w)));
    // Änderungen von aussen (Schnelleinstellungen, Taste am Gerät) kommen sofort an
    let mut n = beispiel().netz.unwrap(); n.wlan_an = false; n.kabel[0].stand = Netzstand::Getrennt; let _ = a.update(Message::Ereignis(Ereignis::Teil(Teil::Netz(n)))); assert!(sieht(&a, "Getrennt") && sieht(&a, "Aus"));
}
#[test] fn mobilfunk() {
    let mut a = app(Seite::Internet, false); a.d.netz.as_mut().unwrap().mobil = vec![Netzgeraet { pfad: s("/m"), name: s("wwan0"), stand: Netzstand::Getrennt, anbieter: s("Beispielnetz"), pin: true, ..Default::default() }]; assert!(sieht(&a, "Die SIM-Karte braucht die richtige PIN")); a.d.netz.as_mut().unwrap().hotspot = Some(Hotspot::default());
    klick(&mut a, "Bearbeiten"); assert_eq!(formular(&a).blatt, Blatt::Zugang); tippen(&mut a, Zeile::Apn, "internet"); tippen(&mut a, Zeile::Pin, "1234"); bild(&a, "hell-9F-Mobilfunk"); klick(&mut a, "Anlegen"); let Tat::VerbSichern(x) = letzte(&a) else { panic!() }; assert!(x.pfad.is_none() && x.neu.apn == "internet" && x.neu.pin.0 == "1234" && !format!("{x:?}").contains("1234"));
}
#[test] fn verbindung_bearbeiten() {
    let mut a = app(Seite::Kabel, false); a.hoehe = 1100.0; klick(&mut a, "Bearbeiten"); assert_eq!(letzte(&a), &Tat::VerbLesen(s("/kabel"))); bearbeiten(&mut a, kabelangaben()); assert!(sieht(&a, "„Netzwerk zu Hause“ bearbeiten")); klick(&mut a, "IPv4"); waehlen(&mut a, Liste::Weg(false), "Von Hand"); assert_eq!(formular(&a).neu.v4.weg, Weg::Hand);
    // Falsches bleibt im Dialog, mit einem Grund, und nichts wird gesendet
    let n = a.getan.len(); klick(&mut a, "Speichern"); assert!(sieht(&a, "Bitte eine Adresse eingeben") && a.getan.len() == n); tippen(&mut a, Zeile::Adressen(false), "192.168.1.50/24"); assert!(!sieht(&a, "Bitte eine Adresse eingeben")); tippen(&mut a, Zeile::Gateway(false), "192.168.9.1"); klick(&mut a, "Allgemein"); klick(&mut a, "Speichern"); assert!(formular(&a).blatt == Blatt::V4 && sieht(&a, "Das Gateway liegt nicht im selben Netz wie die Adresse")); bild(&a, "hell-9A-Bearbeiten-Fehler");
    tippen(&mut a, Zeile::Gateway(false), "192.168.1.1"); tippen(&mut a, Zeile::Dns(false), "1.1.1.1, 9.9.9.9"); bild(&a, "hell-9A-Bearbeiten"); klick(&mut a, "Speichern"); let Tat::VerbSichern(x) = letzte(&a).clone() else { panic!() }; assert_eq!((x.pfad.as_deref(), x.neu.v4.adressen.as_str(), &x.vor), (Some("/kabel"), "192.168.1.50/24", &kabelangaben()));
    // Während es läuft, ändert sich nichts mehr; scheitert es, bleiben die Eingaben stehen
    assert!(sieht(&a, "Einen Augenblick …")); tippen(&mut a, Zeile::Name, "quer"); assert_eq!(formular(&a).neu.name, "Netzwerk zu Hause"); getan(&mut a, Some(VERBINDUNG), None, Some("Damit kam keine Verbindung zustande. Die alten Angaben gelten wieder")); assert!(sieht(&a, "Damit kam keine Verbindung zustande. Die alten Angaben gelten wieder") && a.meldung.is_none() && formular(&a).neu.v4.adressen == "192.168.1.50/24");
    klick(&mut a, "Speichern"); getan(&mut a, Some(VERBINDUNG), Some(Folge::VerbFertig(Some(s("Netzwerk zu Hause")))), None); assert!(a.dialog.is_none() && sieht(&a, "„Netzwerk zu Hause“ ist geändert")); bild(&a, "hell-9B-Rueckgaengig"); klick(&mut a, "Rückgängig"); assert_eq!(letzte(&a), &Tat::NetzZurueck); getan(&mut a, Some(VERBINDUNG), Some(Folge::NetzZurueck), None); assert!(!sieht(&a, "„Netzwerk zu Hause“ ist geändert"));
    // Nichts geändert: nichts zu tun
    bearbeiten(&mut a, kabelangaben()); let n = a.getan.len(); klick(&mut a, "Speichern"); assert!(a.dialog.is_none() && a.getan.len() == n);
    // Dialog während des Speicherns geschlossen: Der Fehler kommt als Meldung
    bearbeiten(&mut a, kabelangaben()); tippen(&mut a, Zeile::Name, "Neu"); klick(&mut a, "Speichern"); klick(&mut a, "Abbrechen"); getan(&mut a, Some(VERBINDUNG), None, Some("Das Netz antwortet nicht")); assert_eq!(a.meldung.map(|m| m.0), Some("Das Netz antwortet nicht"));
}
#[test] fn kabel_verwalten() {
    let mut a = app(Seite::Kabel, false); a.hoehe = 1200.0; klick(&mut a, "Verwenden"); assert_eq!(letzte(&a), &Tat::VerbAn(s("/labor"))); klick(&mut a, "Entfernen"); assert!(matches!(a.dialog, Some(Dialog::VerbWeg { .. }))); let _ = a.update(Message::DialogOk); assert_ne!(letzte(&a), &Tat::VerbWeg(s("/labor")), "dieselbe Verbindung ist noch beschäftigt"); assert!(matches!(a.dialog, Some(Dialog::VerbWeg { .. })), "die Frage bleibt stehen"); a.warten.clear(); let _ = a.update(Message::DialogOk); assert!(a.dialog.is_none()); assert_eq!(letzte(&a), &Tat::VerbWeg(s("/labor")));
    klick(&mut a, "Anlegen"); assert_eq!(formular(&a).neu.name, "Kabel"); klick(&mut a, "Gerät"); waehlen(&mut a, Liste::Mac, "Von Hand"); waehlen(&mut a, Liste::Tempo, "100 Mbit/s"); waehlen(&mut a, Liste::Wecken, "Mit einem Weckpaket"); bild(&a, "hell-9C-KabelGeraet"); tippen(&mut a, Zeile::Mac, "01:00:00:00:00:00"); los(&mut a); assert!(sieht(&a, "Kennung (MAC) bitte so eingeben: 02:12:34:56:78:9A")); tippen(&mut a, Zeile::Mac, "02:12:34:56:78:9a"); los(&mut a); assert!(matches!(letzte(&a), Tat::VerbSichern(x) if x.neu.tempo == 100 && x.neu.wecken == 64));
    getan(&mut a, Some(VERBINDUNG), Some(Folge::VerbFertig(None)), None); assert_eq!(a.meldung.map(|m| m.0), Some("Die Verbindung ist gespeichert")); assert!(a.dialog.is_none());
}
#[test] fn wlan_gespeichert_und_teilen() {
    let mut a = app(Seite::Wlan, false); a.hoehe = 1300.0; assert!(!sieht(&a, "Ferienhaus")); klick(&mut a, "Zeigen"); assert!(sieht(&a, "Ferienhaus") && sieht(&a, "Verbindet sich von selbst")); bild(&a, "hell-9D-WlanGespeichert"); klick(&mut a, "Teilen"); assert_eq!(letzte(&a), &Tat::WlanWort { pfad: s("/berg"), name: s("Bergblick") });
    getan(&mut a, None, Some(Folge::WlanWort { name: s("Bergblick"), wort: Geheim(s("beispiel-wort")), versteckt: false }), None); assert!(sieht(&a, "beispiel-wort") && matches!(&a.dialog, Some(Dialog::WlanTeilen { bild: Some(_), .. }))); bild(&a, "hell-9E-WlanTeilen"); let _ = a.update(Message::DialogZu); assert!(a.dialog.is_none());
}
#[test] fn verstecktes_und_firmennetz() {
    let mut a = app(Seite::Wlan, false); a.hoehe = 1100.0; let neu = Angaben { versteckt: true, schutz: Schutz::Wpa, ..Angaben::neu(Art::Wlan) }; let _ = a.update(Message::Netz(Nm::Neu(Box::new(neu)))); assert!(sieht(&a, "Mit verstecktem Netz verbinden")); los(&mut a); assert!(sieht(&a, "Der Name des Netzes hat 1 bis 32 Zeichen")); tippen(&mut a, Zeile::Ssid, "Keller"); tippen(&mut a, Zeile::Wort, "beispiel-wort"); los(&mut a); assert!(matches!(letzte(&a), Tat::VerbSichern(x) if x.neu.ssid == "Keller" && x.neu.versteckt && !x.neu.alle));
    let mut a = app(Seite::Wlan, false); let neu = Angaben { ssid: s("Firma"), schutz: Schutz::Firma, ..Angaben::neu(Art::Wlan) }; let _ = a.update(Message::Netz(Nm::Neu(Box::new(neu)))); assert!(sieht(&a, "Mit „Firma“ verbinden")); tippen(&mut a, Zeile::Konto, "anna@firma.ch"); bild(&a, "hell-9G-Firmennetz"); los(&mut a); assert!(sieht(&a, "Bitte das Passwort eingeben"));
    waehlen(&mut a, Liste::Eap, "TTLS"); waehlen(&mut a, Liste::Innen, "PAP"); waehlen(&mut a, Liste::Eap, "PEAP"); assert_eq!(formular(&a).neu.firma.innen.name(), "MSCHAPv2", "PAP gibt es bei PEAP nicht"); waehlen(&mut a, Liste::Pruefung, "Mit eigener Datei"); getan(&mut a, None, Some(Folge::Netzdatei(Datei::Ca, s("/home/anna/firma.pem"))), None); assert_eq!((formular(&a).neu.firma.pruefung, formular(&a).neu.firma.ca.as_str()), (Pruefung::Datei, "/home/anna/firma.pem"));
    tippen(&mut a, Zeile::Firmenwort, "w"); los(&mut a); getan(&mut a, Some(VERBINDUNG), None, Some(suieinstellungen::dienste::netz::ABGELEHNT)); assert!(formular(&a).blatt == Blatt::Zugang && formular(&a).neu.firma.eap == Eap::Peap && sieht(&a, "Die Anmeldung wurde abgelehnt. Stimmt das Passwort?"));
}
#[test] fn hotspot() {
    let mut a = app(Seite::Internet, false); klick(&mut a, "Einrichten"); getan(&mut a, None, Some(Folge::Hotspot { name: s("Annas PC"), wort: Geheim(s("beispiel-wort")), band: Default::default() }), None); bild(&a, "hell-9H-Hotspot"); let _ = a.update(Message::Eingabe(1, Geheim(s("kurz")))); let n = a.getan.len(); let _ = a.update(Message::DialogOk); assert!(a.dialog.is_some() && a.getan.len() == n); let _ = a.update(Message::Eingabe(1, Geheim(s("lang-genug")))); klick(&mut a, "2,4 GHz"); klick(&mut a, "Einschalten"); assert_eq!(letzte(&a), &Tat::Hotspot { name: s("Annas PC"), wort: Geheim(s("lang-genug")), band: suieinstellungen::netz::Band::Lang });
    a.warten.clear(); a.d.netz.as_mut().unwrap().hotspot = Some(Hotspot { pfad: s("/h"), name: s("Annas PC"), an: true }); assert!(sieht(&a, "Andere Geräte finden ihn als „Annas PC“")); schalten(&mut a, "Hotspot"); assert_eq!(letzte(&a), &Tat::HotspotAn(false));
}
#[test] fn proxy() {
    let mut a = app(Seite::Proxy, false); klick(&mut a, "Von Hand"); assert!(a.getan.is_empty() && sieht(&a, "Noch nicht angewendet")); let t = |a: &mut App, i, w: &str| { let _ = a.update(Message::Netz(Nm::Proxytext(i, s(w)))); }; klick(&mut a, "Anwenden"); assert!(sieht(&a, "Bitte mindestens einen Proxy eingeben")); t(&mut a, 1, "proxy.firma.ch"); t(&mut a, 2, "8080"); t(&mut a, 7, "intranet.firma.ch"); bild(&a, "hell-9I-ProxyHand");
    klick(&mut a, "Anwenden"); let p = (s("proxy.firma.ch"), s("8080")); assert_eq!(letzte(&a), &Tat::Proxy(Proxy { art: Proxyart::Hand, http: p.clone(), https: p, ausser: s("intranet.firma.ch"), ..Default::default() })); assert!(!sieht(&a, "Noch nicht angewendet")); klick(&mut a, "Kein Proxy"); assert!(matches!(letzte(&a), Tat::Proxy(p) if p.art == Proxyart::Kein), "Ausschalten gilt sofort");
    // Halb Getipptes ist beim Verlassen der Seite vergessen
    klick(&mut a, "Automatisch"); t(&mut a, 0, "http://x"); let _ = a.update(Message::Zurueck); assert!(a.netzi.proxy.is_none());
}
#[test] fn jede_liste_hat_genau_eine_wahl() {
    for art in [Art::Kabel, Art::Wlan, Art::Mobil, Art::WireGuard, Art::Vpn] { let mut a = app(Seite::Internet, false); let _ = a.update(Message::Netz(Nm::Neu(Box::new(Angaben { getaktet: 0, ..Angaben::neu(art) }))));
        use Liste::*; for l in [Weg(false), Weg(true), Getaktet, Dot, Geraet, Mac, Wecken, Tempo, Band, Sparen, Schutz, Eap, Innen, Pruefung, Privat] { let v = suieinstellungen::seiten::moeglichkeiten(&a, &Feld::Netz(l)); assert_eq!(v.iter().filter(|x| x.2).count(), 1, "{art:?} {l:?}") } }
}
/// Alle Blätter aller Arten in Hell und Dunkel, dazu ein kleines Fenster. Andere Sprache: `LANGUAGE=fr LC_ALL=fr_CH.UTF-8 SPRACHBILD=fr- ./bauen test --test netzseiten bilder`
#[test] fn bilder() {
    let von = std::env::var("SPRACHBILD").unwrap_or_default(); let bild = |a: &App, n: &str| bild(a, &format!("{von}{n}")); for (z, n) in [(Seite::Internet, "Internet"), (Seite::Kabel, "Kabel"), (Seite::Wlan, "Wlan"), (Seite::Vpn, "Vpn"), (Seite::Proxy, "Proxy")] { let mut a = app(z, false); if z == Seite::Proxy { let _ = a.update(Message::Netz(Nm::Proxy(Box::new(Proxy { art: Proxyart::Hand, ..Default::default() })))); } bild(&a, &format!("hell-9N-{n}")) }
    for dunkel in [false, true] { let h = if dunkel { "dunkel" } else { "hell" };
        for (n, art, blaetter) in [("Kabel", Art::Kabel, vec![Blatt::Allgemein, Blatt::V6]), ("Wlan", Art::Wlan, vec![Blatt::Zugang, Blatt::Geraet]), ("WireGuard", Art::WireGuard, vec![Blatt::Zugang])] { for b in blaetter {
            let mut a = app(Seite::Internet, dunkel); let mut v = Angaben { name: s("Beispiel"), ssid: s("Bergblick"), schutz: if art == Art::Wlan { Schutz::Wpa } else { Schutz::Offen }, ..Angaben::leer(art) }; if art == Art::WireGuard { v.gegen = Some(suieinstellungen::netz::Gegen { ziel: s("vpn.beispiel.ch:51820"), netze: s("0.0.0.0/0, ::/0"), wach: s("25") }) } bearbeiten(&mut a, v); let _ = a.update(Message::Netz(Nm::Blatt(b))); if b == Blatt::V6 { let _ = a.update(Message::Netz(Nm::Mehr)); } bild(&a, &format!("{h}-9K-{n}-{b:?}")); } } 
        let mut a = app(Seite::Kabel, dunkel); bearbeiten(&mut a, kabelangaben()); let _ = a.update(Message::Netz(Nm::Blatt(Blatt::V4))); waehlen(&mut a, Liste::Weg(false), suieinstellungen::texte::t("Von Hand")); tippen(&mut a, Zeile::Adressen(false), "192.168.1.50/24"); tippen(&mut a, Zeile::Gateway(false), "192.168.1.1"); bild(&a, &format!("{h}-9L-Hand")); }
    let mut a = app(Seite::Kabel, false); (a.breite, a.hoehe) = (560.0, 600.0); bearbeiten(&mut a, kabelangaben()); bild(&a, "hell-9M-klein"); let _ = a.update(Message::Netz(Nm::Blatt(Blatt::Geraet))); bild(&a, "hell-9M-kleinGeraet");
}
