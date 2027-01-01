// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alle Seiten mit den Beispieldaten des Entwurfs zeichnen und bedienen, ohne etwas am PC zu ändern.
//! Bilder liegen danach in `bau/arbeit/bilder-systeminfo`.
use daten::{bild::Bild, modell::*, smart::Zustand, vorfuehrung};
use iced::{Size, keyboard::{self, Key, Location, Modifiers, key::{Named, NativeCode, Physical}}};
use iced_test::Simulator;
use std::{path::PathBuf, sync::{Arc, Once}};
use suisysteminfo::{app::{App, FENSTER, Message, Spalte, Versuch}, programmseite, stil::{self, Farben}, symbole};

fn vor() { static E: Once = Once::new(); E.call_once(|| {
    let _ = suisysteminfo::teile::LOGO_ORT.set(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../logos"));
    // SAFETY: vor dem ersten Zeichnen, die anderen Tests warten hier
    unsafe { std::env::set_var("ICED_TEST_BACKEND", "tiny-skia") } let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schrift"); let mut z = iced::advanced::graphics::text::font_system().write().unwrap(); for n in ["Regular", "Medium", "SemiBold", "Bold"] { z.load_font(std::fs::read(o.join(format!("Figtree-{n}.ttf"))).unwrap().into()) } }) }
fn app(s: Seite, dunkel: bool) -> App { vor(); let mut a = App::neu(s); a.text = 1.0; a.f = Farben::neu(dunkel); a.bild = Arc::new(vorfuehrung::bild(0, dunkel)); (a.breite, a.hoehe) = (FENSTER.width, FENSTER.height); a }
fn sim(a: &App) -> Simulator<'_, Message> { Simulator::with_size(iced::Settings { default_font: stil::schrift(), ..Default::default() }, Size::new(a.breite, a.hoehe), a.view()) }
fn bild(a: &App, name: &str) { let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../arbeit/bilder-systeminfo"); std::fs::create_dir_all(&o).unwrap(); let _ = std::fs::remove_file(o.join(format!("{name}-tiny-skia.png"))); let mut u = sim(a); assert!(u.snapshot(&a.thema()).unwrap().matches_image(o.join(format!("{name}.png"))).unwrap()) }
fn mit_symbolen(a: &mut App) { let v: Vec<_> = a.bild.programme.apps.iter().chain(&a.bild.programme.prozesse).map(|p| symbole::app(&p.schluessel, &p.symbol, a.f.dunkel)).collect(); let _ = a.update(Message::Symbole(v.into_iter().map(|w| { let b = symbole::bild(&w); (w, b) }).collect())); }
fn klick(a: &mut App, was: &str) { let m: Vec<Message> = { let mut u = sim(a); u.click(was).unwrap_or_else(|e| panic!("{was}: {e}")); u.into_messages().collect() }; assert!(!m.is_empty(), "„{was}“ tut nichts"); for m in m { let _ = a.update(m); } }
fn sieht(a: &App, was: &str) -> bool { sim(a).find(was).is_ok() }
fn taste(a: &mut App, k: Named, m: Modifiers) { let _ = a.update(Message::Taste(keyboard::Event::KeyPressed { key: Key::Named(k), modified_key: Key::Named(k), physical_key: Physical::Unidentified(NativeCode::Unidentified), location: Location::Standard, modifiers: m, text: None, repeat: false })); }

#[test] fn aktualisieren() { let mut a = app(Seite::Laufwerke, false); let mut u = sim(&a); u.tap_key(Key::Named(Named::F5)); let v: Vec<_> = u.into_messages().collect(); assert!(matches!(v[..], [Message::Neu]), "{v:?}"); for m in v { let _ = a.update(m); } }
#[test] fn bilder() {
    for dunkel in [false, true] { let h = if dunkel { "dunkel" } else { "hell" };
        for (i, s) in Seite::ALLE.into_iter().enumerate() { let mut a = app(s, dunkel); if s == Seite::Programme { mit_symbolen(&mut a) } bild(&a, &format!("{h}-{:02}-{}", i + 1, s.kennung())); }
        for s in [Seite::Prozessor, Seite::Speicher, Seite::Laufwerke] { let mut a = app(s, dunkel); a.hoehe = 1200.0; bild(&a, &format!("{h}-20-ganz-{}", s.kennung())) }
        // Gesundheit der Laufwerke: jedes Urteil, ganze Seite, mit allen Werten
        for (n, nr, alle) in [("40-gut", 0, false), ("41-alle-werte", 2, true), ("42-festplatte", 4, true), ("43-sata-ssd", 3, false)] { let mut a = app(Seite::Laufwerke, dunkel); a.laufwerk = Some(a.bild.laufwerke[nr].kennung.clone()); a.alle_werte = alle; a.hoehe = 1750.0; bild(&a, &format!("{h}-{n}")) }
        let mut a = ersetzen(dunkel); a.hoehe = 1500.0; bild(&a, &format!("{h}-44-ersetzen"));
        let mut a = app(Seite::Programme, dunkel); mit_symbolen(&mut a); a.versuche.insert("firefox".into(), Versuch::Bleibt); let _ = a.update(Message::Fragen("firefox".into())); bild(&a, &format!("{h}-21-nachfrage"));
    }
    for (n, b, h) in [("30-schmal", 900.0, 2100.0), ("31-text200", 680.0, 2700.0)] { let mut a = app(Seite::Laufwerke, false); (a.breite, a.hoehe, a.alle_werte) = (b, h, true); bild(&a, &format!("hell-{n}-laufwerke")) }
    // Schmal, und mit doppelter Textgrösse in einem gewöhnlichen Fenster
    for (n, b, h) in [("30-schmal", 900.0, 1500.0), ("31-text200", 680.0, 1700.0)] { for s in [Seite::Uebersicht, Seite::Grafik, Seite::System, Seite::Netzwerk, Seite::Programme] { let mut a = app(s, false); mit_symbolen(&mut a); (a.breite, a.hoehe) = (b, h); bild(&a, &format!("hell-{n}-{}", s.kennung())) } }
}

/// Zwei Laufwerke: eines meldet selbst seinen Ausfall, das andere kann keine Gesundheitswerte
fn ersetzen(dunkel: bool) -> App {
    let mut a = app(Seite::Laufwerke, dunkel); let mut b = vorfuehrung::bild(0, dunkel); let mut lw = (*b.laufwerke).clone(); lw.retain(|l| matches!(l.art, "ssd" | "usb")); let mut m = (**b.smart.as_ref().unwrap()).clone(); let Some(Zustand::Ata(x)) = m.get_mut(&lw[0].kennung) else { panic!() }; x.faellt = true; for w in &mut x.werte { if w.id == 187 { w.zaehler = 12 } } b.laufwerke = Arc::new(lw); b.smart = Some(Arc::new(m)); a.bild = Arc::new(b); a
}
#[test] fn gesundheit() {
    // Ohne Wahl steht das ernsteste Urteil da; ein Klick auf ein anderes Laufwerk zeigt dessen Werte
    let mut a = app(Seite::Laufwerke, false); a.hoehe = 2600.0; assert!(sieht(&a, "Gesundheit") && sieht(&a, "Ersetzte Blöcke") && !sieht(&a, "Schwebende Sektoren") && sieht(&a, "Bietet keine Gesundheitswerte an")); klick(&mut a, "Einige Sektoren lassen sich nicht sicher lesen. Sichern Sie Ihre Daten."); assert_eq!(a.laufwerk.as_deref(), Some("Festplatte")); assert!(sieht(&a, "Schwebende Sektoren") && !sieht(&a, "Ersetzte Blöcke"));
    assert!(!sieht(&a, "Suchfehlerrate")); klick(&mut a, "Alle Werte anzeigen"); assert!(sieht(&a, "Suchfehlerrate") && sieht(&a, "87 Punkte, Grenze 45")); klick(&mut a, "Weniger anzeigen"); assert!(!a.alle_werte);
    let mut a = ersetzen(false); a.hoehe = 1500.0; assert!(sieht(&a, "Bald ersetzen") && sieht(&a, "Das Laufwerk meldet selbst einen baldigen Ausfall. Sichern Sie Ihre Daten jetzt."));
    // Noch nichts gelesen, kein Laufwerk mit Werten, Dienst antwortet nicht, Laufwerk ausgesteckt
    let mit = |f: &dyn Fn(&mut Bild)| { let mut a = app(Seite::Laufwerke, false); a.hoehe = 2600.0; a.laufwerk = Some("weg".into()); let mut b = vorfuehrung::bild(0, false); f(&mut b); a.bild = Arc::new(b); a };
    let a = mit(&|b| b.smart = None); assert!(sieht(&a, "Wird gelesen …") && !sieht(&a, "Gesundheit")); let a = mit(&|b| b.smart = Some(Arc::new(b.laufwerke.iter().map(|l| (l.kennung.clone(), Zustand::Keine)).collect()))); assert!(sieht(&a, "Keines der Laufwerke bietet Gesundheitswerte an. Bei USB-Sticks, Speicherkarten und virtuellen Laufwerken ist das normal."));
    let a = mit(&|b| b.smart = Some(Arc::default())); assert!(sieht(&a, "Gesundheit nicht messbar")); let a = mit(&|_| {}); assert!(sieht(&a, "Seagate NVMe SSD") && sieht(&a, "Alle Werte anzeigen"));
}
/// Der Bericht nennt Urteil und Werte
#[test] fn gesundheit_im_bericht() { let mut a = app(Seite::Uebersicht, false); klick(&mut a, "Bericht kopieren"); let s = &a.getan[0]; assert!(s.contains("Festplatte, Gesundheit: Beobachten, ") && s.contains("Samsung NVMe SSD, Gesundheit: Gut, Temperatur 46 °C") && !s.contains("USB-Stick, Gesundheit"), "{s}") }

/// Jedes Logo, das laut Liste ins Paket kommt, liegt bei, hat eine Lizenz und enthält nur Formen
#[test] fn logos_vollstaendig() {
    let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../logos"); let v: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(o.join("logos.json")).unwrap()).unwrap(); let mut n = 0;
    for l in &v { let d = l["datei"].as_str().unwrap(); let hinein = l["vorhanden"] == true && l["darf_mitgeliefert_werden"] == true; assert_eq!(o.join(d).exists(), hinein, "{d}"); if !hinein { assert!(l["grund"].as_str().is_some_and(|g| !g.is_empty()), "{d}"); continue }
        n += 1; assert!(["quelle", "lizenz_datei"].iter().all(|k| l[*k].as_str().is_some_and(|s| !s.is_empty())), "{d}"); let t = std::fs::read_to_string(o.join(d)).unwrap(); assert!(!["<script", "href", "<image", "url(", "<!"].iter().any(|b| t.contains(b)) && t.contains("fill=\"#") && !t.to_lowercase().contains("fill=\"#ffffff\""), "{d}") }
    // Nur diese beiden sind ohne Bewilligung erlaubt; alles andere braucht einen Eintrag in Wissen/05-Bauen-Pruefen-Ausliefern.md
    assert_eq!(n, 2); assert_eq!(std::fs::read_dir(&o).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "svg")).count(), 2);
}

#[test] fn seiten_wechseln() {
    let mut a = app(Seite::Uebersicht, false); for (was, s) in [("Prozessor", Seite::Prozessor), ("Laufwerke", Seite::Laufwerke), ("Programme", Seite::Programme), ("Firmware", Seite::Firmware)] { klick(&mut a, was); assert_eq!(a.seite, s, "{was}") }
    let k = Modifiers::CTRL; taste(&mut a, Named::PageDown, k); assert_eq!(a.seite, Seite::Geraete); taste(&mut a, Named::PageUp, k); taste(&mut a, Named::PageUp, k); assert_eq!(a.seite, Seite::Usb);
    a.seite = Seite::ALLE[0]; taste(&mut a, Named::Tab, k | Modifiers::SHIFT); assert_eq!(a.seite, *Seite::ALLE.last().unwrap()); taste(&mut a, Named::Tab, k); assert_eq!(a.seite, Seite::ALLE[0]);
    let _ = a.update(Message::Zeigen(Some(Seite::Netzwerk))); assert_eq!(a.seite, Seite::Netzwerk); let _ = a.update(Message::Zeigen(None)); assert_eq!(a.seite, Seite::Netzwerk);
}
#[test] fn suchen_und_sortieren() {
    let mut a = app(Seite::Programme, false); let namen = |a: &App| programmseite::zeilen(a).iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(namen(&a)[0], "Firefox"); klick(&mut a, "Name"); assert_eq!((a.spalte, namen(&a)[0].as_str()), (Spalte::Name, "Dateien")); let _ = a.update(Message::Sortieren(Spalte::Name)); assert_eq!(namen(&a)[0], "Thunderbird"); let _ = a.update(Message::Sortieren(Spalte::Prozessor)); assert_eq!(namen(&a)[..2], ["Firefox", "Steam"]);
    let _ = a.update(Message::Suche(" E-MAIL ".into())); assert_eq!(namen(&a), ["Thunderbird"]); let _ = a.update(Message::Suche("gibt es nicht".into())); assert!(namen(&a).is_empty() && sieht(&a, "Nichts gefunden.")); taste(&mut a, Named::Escape, Modifiers::empty()); assert_eq!(namen(&a).len(), 6);
    klick(&mut a, "Alle Prozesse"); assert!(a.alle && namen(&a).contains(&"kwin_wayland".to_string())); klick(&mut a, "Apps"); assert!(!a.alle);
}
#[test] fn beenden() {
    let mut a = app(Seite::Programme, false); let _ = a.update(Message::Suche("webbrowser".into())); klick(&mut a, "Beenden"); assert_eq!(a.getan, ["beenden firefox"]); assert!(sieht(&a, "Wird beendet …") && !sieht(&a, "Beenden"));
    // Reagiert die App nicht, gibt es nach einer Nachfrage den harten Weg
    let Some(Versuch::Laeuft(s)) = a.versuche.get_mut("firefox") else { panic!() }; *s -= std::time::Duration::from_secs(5); let _ = a.update(Message::Uhr); assert_eq!(a.versuche["firefox"], Versuch::Bleibt);
    klick(&mut a, "Sofort beenden"); assert!(a.nachfrage.is_some() && sieht(&a, "Firefox sofort beenden?")); assert_eq!(a.getan.len(), 1); taste(&mut a, Named::Escape, Modifiers::empty()); assert!(a.nachfrage.is_none());
    klick(&mut a, "Sofort beenden"); klick(&mut a, "Abbrechen"); assert!(a.nachfrage.is_none()); let _ = a.update(Message::Fragen("firefox".into())); let _ = a.update(Message::Sofort); assert_eq!(a.getan, ["beenden firefox", "sofort firefox"]); assert!(a.nachfrage.is_none());
    let _ = a.update(Message::Beendet("firefox".into(), 0)); assert!(sieht(&a, "Nicht möglich"));
    // Ist sie weg, wird auch der Versuch vergessen
    let mut b = vorfuehrung::bild(1, false); let mut p = (*b.programme).clone(); p.apps.retain(|p| p.schluessel != "firefox"); b.programme = Arc::new(p); let _ = a.update(Message::Messung(Arc::new(b))); assert!(a.versuche.is_empty() && sieht(&a, "Nichts gefunden."));
}
#[test] fn desktop_ist_geschuetzt() {
    let mut a = app(Seite::Programme, false); let _ = a.update(Message::Alle(true)); let _ = a.update(Message::Suche("kwin".into())); assert!(sieht(&a, "Geschützt") && !sieht(&a, "Beenden"));
    // Auch ohne Knopf darf nichts durchkommen
    for m in [Message::Beenden("1630-1".into()), Message::Fragen("1630-1".into()), Message::Sofort, Message::Beenden("gibt-es-nicht".into())] { let _ = a.update(m); } assert!(a.getan.is_empty() && a.nachfrage.is_none() && a.versuche.is_empty());
}
#[test] fn bericht_ohne_persoenliches() {
    let mut a = app(Seite::Uebersicht, false); klick(&mut a, "Bericht kopieren"); assert_eq!(a.getan.len(), 1); let s = &a.getan[0]; assert!(s.contains("Prozessor") && s.len() > 500); for w in ["192.0.2", "suissetux-pc"] { assert!(!s.contains(w), "{w}") } assert!(sieht(&a, "Bericht kopiert"));
}
#[test] fn updates_und_aussehen() {
    let mut a = app(Seite::Firmware, false); klick(&mut a, "Updates öffnen"); assert_eq!(a.getan, ["updates"]); klick(&mut a, "Dunkel anzeigen"); assert!(a.f.dunkel); klick(&mut a, "Hell anzeigen"); assert!(!a.f.dunkel);
}
/// Vor der ersten Messung und ganz ohne Hardware: jede Seite steht, nichts bricht ab
#[test] fn ohne_werte() { for s in Seite::ALLE { for b in [Bild::default(), Bild { programme: Default::default(), grafik: vec![], ..vorfuehrung::bild(0, false) }] { let mut a = app(s, true); a.bild = Arc::new(b); for (b, h) in [(1360.0, 896.0), (640.0, 480.0)] { (a.breite, a.hoehe) = (b, h); let _ = sim(&a).snapshot(&a.thema()).unwrap(); } } } }
/// Viele Prozesse: Aufbau und Anordnen der ganzen Liste bleiben schnell genug, um beim Rollen nicht zu stocken
#[test] fn lange_liste() {
    let mut a = app(Seite::Programme, false); let mut b = vorfuehrung::bild(0, false); let mut p = (*b.programme).clone(); let m = p.prozesse[0].clone(); p.prozesse = (0..400).map(|i| daten::programme::Programm { schluessel: format!("{i}-1"), name: format!("prozess-{i}"), zusatz: format!("{}", 1000 + i), speicher: (i as u64) << 20, ..m.clone() }).collect(); b.programme = Arc::new(p); let _ = a.update(Message::Messung(Arc::new(b))); let _ = a.update(Message::Alle(true));
    let t = std::time::Instant::now(); assert_eq!(programmseite::zeilen(&a).len(), 400); let auf = t.elapsed(); let mut u = sim(&a); let bau = t.elapsed(); u.snapshot(&a.thema()).unwrap(); println!("sortieren {auf:?}, aufbauen {bau:?}, zeichnen {:?}", t.elapsed() - bau); assert!(bau.as_millis() < 1500, "{bau:?}");
}
/// Die Farben des gewählten Designs
#[test] fn design() { for (id, d) in [("indigo", false), ("kupfer", true)] { assert_eq!(Farben::design(d, "suissetux"), Farben::neu(d)); for s in [Seite::Uebersicht, Seite::Programme] { let mut a = app(s, d); mit_symbolen(&mut a); a.f = Farben::design(d, id); bild(&a, &format!("design-{id}-{}", s.kennung())) } } }
