// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Fenster ohne Bildschirm: jede Seite hell, dunkel und schmal zeichnen, dazu Klicks. Bilder nach arbeit/bilder-software.
#![allow(clippy::type_complexity)]
use iced_test::Simulator;
use kern::auswahl::CLAUDE_ID;
use kern::{firmware::{Firmware, Geraet, Update}, auftrag::{Art, Grund, Plan, Posten, Schritt}, flatpak::Eintrag, katalog::{Angebot, App, Bereich, Format, Katalog}};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Once}};
use suisoftware::{app::{Daten, Dialog, Laden, Message, Neues, Quelle, Seite, Tun, Umfang}, umgebung::Aussehen};

static EINMAL: Once = Once::new();
fn app(id: &str, name: &str, kurz: &str, b: Bereich, v: &[(Format, &str, &str)]) -> App {
    App { id: id.into(), name: name.into(), kurz: kurz.into(), bereiche: vec![b], hersteller: "KDE".into(), lizenz: "GPL-3.0".into(), webseite: "https://example.org".into(), text: vec!["Ein Absatz, der beschreibt, was die App kann. Er ist lang genug, damit er auf einem schmalen Fenster umbrechen muss.".into()],
        angebote: v.iter().map(|(f, p, w)| Angebot { version: (*w).into(), laden: 34 << 20, belegt: 140 << 20, start: (*p).into(), ..Angebot::neu(*f, p) }).collect(), ..Default::default() }
}
/// `text`: Vergrösserung; ins gleich grosse Fenster passt entsprechend weniger
fn laden(dunkel: bool, breite: f32) -> Laden { laden_mit(dunkel, breite, 1.0) }
fn laden_mit(dunkel: bool, breite: f32, text: f32) -> Laden {
    // SAFETY: vor dem ersten Zeichnen, die Tests laufen durch `Once` geordnet an
    EINMAL.call_once(|| { unsafe { std::env::set_var("ICED_TEST_BACKEND", "tiny-skia") }; kern::sprache::festlegen(match std::env::var("SUI_SPRACHE").as_deref() { Ok("fr") => kern::sprache::Sprache::Fr, Ok("it") => kern::sprache::Sprache::It, Ok("en") => kern::sprache::Sprache::En, _ => kern::sprache::Sprache::De }) });
    let mut apps = kern::auswahl::apps(kern::sprache::kuerzel(), &["suicalendar".into()]);
    use Format::*;
    apps.extend([
        app("org.kde.krita", "Krita", "Digitales Malen und Zeichnen", Bereich::Grafik, &[(Paket, "krita", "1:5.2.9+dfsg-1"), (Flatpak, "org.kde.krita", "5.2.11")]),
        app("org.kde.kdenlive", "Kdenlive", "Videos bearbeiten", Bereich::Medien, &[(Paket, "kdenlive", "4:25.04.2-1")]),
        app("com.nextcloud.desktopclient.nextcloud", "Nextcloud", "Dateien abgleichen", Bereich::Internet, &[(Paket, "nextcloud-desktop", "3.16.4-1")]),
        app("org.signal.signal", "Signal", "Private Nachrichten und Anrufe für alle", Bereich::Internet, &[(Flatpak, "org.signal.Signal", "7.80.0")]),
        app("org.keepassxc.keepassxc", "KeePassXC", "Passwörter sicher aufbewahren", Bereich::System, &[(Paket, "keepassxc", "2.7.10+dfsg.1-1")]),
        app("org.inkscape.inkscape", "Inkscape", "Vektorgrafiken gestalten", Bereich::Grafik, &[(Paket, "inkscape", "1.4.2-3")]),
    ]);
    let da = HashMap::from([("firefox", "161.0.1~build1"), ("thunderbird", "1:160.0~build1"), ("suicalendar", "1.0.202612"), ("suissetux-einstellungen", "1.0.202612280324"), ("suissetux-software", "1.0.202612280324"), ("nvidia-driver-620-open", "620.73.04-0ubuntu0.26.04.1"), ("keepassxc", "2.7.10+dfsg.1-1")].map(|(a, b)| (a.to_string(), b.to_string())));
    let mut l = Laden::leer(Aussehen { dunkel, design: "suissetux", symbole: Default::default(), tempo: 0.0, text, erinnern: true });
    (l.trocken, l.breite, l.hoehe) = (true, breite / text, 850.0 / text);
    let mut d = Daten::aus(Katalog { apps, ..Default::default() }, da, vec![
        Eintrag { kennung: "org.signal.Signal".into(), name: "Signal".into(), version: "7.80.0".into(), quelle: "flathub".into(), ..Default::default() },
        Eintrag { kennung: "com.github.tchx84.Flatseal".into(), name: "Flatseal".into(), version: "2.3.1".into(), quelle: "flathub".into(), ..Default::default() },
        Eintrag { kennung: "org.kde.Platform".into(), laufzeit: true, ..Default::default() }]);
    d.geprueft = Some(std::time::SystemTime::now());
    d.treiber = Some(suisoftware::app::Treiber { version: "620.73.04".into(), an: true, stand: kern::treiber::Stand { geprueft: kern::treiber::jetzt(), lage: kern::treiber::Lage::Aktuell, ..Default::default() } });
    let f = |n: &str| kern::kwin::Fassung::aus(n).unwrap();
    d.kwin = Some(suisoftware::app::Kwin { da: vec![f("6.8.5-1"), f("6.8.4-1")], system: "6.3.6".into(), laeuft: "6.8.4-1".into(), neu: true, an: true, umfeld: "7.3".into(), buch: Default::default(), stand: kern::kwin::Stand { geprueft: kern::treiber::jetzt(), lage: kern::kwin::Lage::Aktuell, ..Default::default() } });
    d.quellen = vec![Quelle { name: "SuisseTux".into(), ort: "opt".into(), format: Sui, geprueft: true }, Quelle { name: "Debian".into(), ort: "deb.debian.org".into(), format: Paket, geprueft: true }, Quelle { name: "Flathub".into(), ort: "dl.flathub.org".into(), format: Flatpak, geprueft: true }];
    let _ = l.update(Message::Gelesen(Arc::new(d), true));
    let p = |n: &str, a: &str, b: &str, g: u64| Posten { name: n.into(), alt: a.into(), neu: b.into(), groesse: g << 20, herkunft: String::new() };
    let _ = l.update(Message::Geprueft(Arc::new(Neues {
        plan: Plan { neu: vec![p("linux-image-7.0.0-56-generic", "", "7.0.0-56.56", 121)], hoch: vec![p("firefox", "161.0.1~build1", "162.0.2~build1", 68), p("libc6", "2.43-1", "2.43-2", 3), p("suissetux-desktop", "1.0.1", "1.0.2", 5), p("suicalendar", "1.0", "1.1", 9)], neustart: vec!["linux-image-7.0.0-56-generic".into()], laden: 206 << 20, ..Default::default() },
        flatpaks: vec![Eintrag { kennung: "org.signal.Signal".into(), name: "Signal".into(), version: "7.81.0".into(), groesse: 90 << 20, ..Default::default() }],
        firmware: Firmware { geraete: ["Sperrliste für Secure Boot", "WD_BLACK SN850X"].map(|n| Geraet { id: "a".repeat(40), name: n.into(), version: "20230501".into() }).to_vec(), updates: vec![Update { id: "a".repeat(40), name: "Sperrliste für Secure Boot".into(), hersteller: "Microsoft".into(), alt: "20230501".into(), neu: "20260707".into(), groesse: 17256, neustart: true, start: true }], geprueft: Some(std::time::SystemTime::now()), neustart: false },
        wann: Some(std::time::SystemTime::now()), ..Default::default() })));
    l
}
fn sim(l: &Laden) -> Simulator<'_, Message> {
    let s = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schrift");
    let fonts = ["Regular", "Medium", "SemiBold", "Bold"].iter().map(|n| std::fs::read(s.join(format!("Figtree-{n}.ttf"))).expect("Schrift fehlt").into()).collect();
    Simulator::with_size(iced::Settings { fonts, default_font: *suisoftware::stil::SCHRIFT, ..Default::default() }, iced::Size::new(l.breite, l.hoehe), l.ansicht())
}
fn bild(l: &Laden, name: &str) {
    let o = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../arbeit/bilder-software/test");
    std::fs::create_dir_all(&o).unwrap();
    let t = std::env::temp_dir().join(format!("suisoftware-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&t).unwrap();
    assert!(sim(l).snapshot(&l.thema()).unwrap().matches_image(t.join(name)).unwrap());
    let f = std::fs::read_dir(&t).unwrap().next().unwrap().unwrap().path();
    std::fs::copy(f, o.join(format!("{name}.png"))).unwrap();
    std::fs::remove_dir_all(t).unwrap();
}
fn klick(l: &mut Laden, was: &str) {
    let m: Vec<Message> = { let mut s = sim(l); s.click(was).unwrap_or_else(|e| panic!("„{was}“ nicht gefunden: {e:?}")); s.into_messages().collect() };
    assert!(!m.is_empty(), "„{was}“ tut nichts");
    for m in m { let _ = l.update(m); }
}
fn findet(l: &Laden, was: &str) -> bool { sim(l).find(was).is_ok() }
fn zu(l: &mut Laden, s: Seite) { let _ = l.update(Message::Zu(s)); }

#[test]
fn alle_seiten() {
    let zusatz = std::env::var("SUI_SPRACHE").map(|s| format!("-{s}")).unwrap_or_default();
    for (dunkel, breite, art) in [(false, 1320.0, "hell"), (true, 1320.0, "dunkel"), (false, 680.0, "schmal")] {
        let mut l = laden(dunkel, breite);
        for (n, s) in [("entdecken", Seite::Entdecken), ("kategorien", Seite::Kategorien), ("installiert", Seite::Installiert), ("updates", Seite::Updates), ("quellen", Seite::Quellen), ("bereich", Seite::Bereich(Bereich::Grafik)), ("app", Seite::App("org.kde.krita".into())), ("suissetux", Seite::Sui), ("signal", Seite::App("org.signal.signal".into())), ("claude", Seite::App(CLAUDE_ID.into()))] { zu(&mut l, s); bild(&l, &format!("{n}-{art}{zusatz}")); }
        let _ = l.update(Message::Suchen("kri".into()));
        assert_eq!(l.liste, ["org.kde.krita"]);
        bild(&l, &format!("suche-{art}{zusatz}"));
        zu(&mut l, Seite::App(CLAUDE_ID.into()));
        let _ = l.update(Message::Installieren(CLAUDE_ID.into()));
        bild(&l, &format!("dialog-claude-{art}{zusatz}"));
        let a = suisoftware::app::Auftrag { tun: Tun::Apt { art: Art::Installieren, pakete: vec!["krita".into()], bestaetigt: vec![] }, app: Some("org.kde.krita".into()), titel: "Krita".into() };
        l.dialog = Some(Dialog::Fehler { auftrag: a, grund: Grund::KeinNetz, einzelheiten: "E: Failed to fetch https://example.org/x".into(), offen: true });
        bild(&l, &format!("dialog-fehler-{art}{zusatz}"));
    }
}
/// Seite „Updates“ in voller Länge: aufgeklappt, alles aktuell, erste Suche; dazu die Frage vor der Firmware
#[test]
fn updates_ganz() {
    let zusatz = std::env::var("SUI_SPRACHE").map(|s| format!("-{s}")).unwrap_or_default();
    for (dunkel, breite, art) in [(false, 1320.0, "hell"), (true, 1320.0, "dunkel"), (false, 680.0, "schmal")] {
        let mut l = laden(dunkel, breite);
        l.hoehe = 2350.0;
        zu(&mut l, Seite::Updates);
        for k in ["flatpak", "firmware", "kwin"] { let _ = l.update(Message::Ausklappen(k)); }
        bild(&l, &format!("updates-ganz-{art}{zusatz}"));
        let mut n = (**l.neues.as_ref().unwrap()).clone();
        (n.plan, n.flatpaks) = Default::default();
        n.firmware.updates.clear();
        let _ = l.update(Message::Geprueft(Arc::new(n.clone())));
        l.offen.clear();
        l.hoehe = 1000.0;
        bild(&l, &format!("updates-aktuell-{art}{zusatz}"));
        if !zusatz.is_empty() { continue }
        assert!(findet(&l, "Alles ist aktuell"));
        n.firmware.geraete.clear();
        let _ = l.update(Message::Geprueft(Arc::new(n)));
        assert!(findet(&l, "Keine Firmware-Updates nötig"));
        Arc::get_mut(&mut l.daten).unwrap().liegengeblieben = true;
        assert!(!findet(&l, "Alles ist aktuell") && findet(&l, "Ein Update ist nicht fertig geworden") && findet(&l, "Nochmals versuchen"));
        bild(&l, &format!("updates-liegengeblieben-{art}"));
        let _ = l.update(Message::Fertigstellen);
        assert!(matches!(l.laeuft.as_ref().unwrap().auftrag.tun, Tun::Apt { art: Art::Reparieren, .. }));
        l.laeuft = None;
        Arc::get_mut(&mut l.daten).unwrap().liegengeblieben = false;
        l.neues = None;
        l.prueft = true;
        bild(&l, &format!("updates-sucht-{art}"));
        let mut l = laden(dunkel, breite);
        let u = l.neues.as_ref().unwrap().firmware.updates[0].clone();
        zu(&mut l, Seite::Updates);
        let _ = l.update(Message::Firmware(u));
        bild(&l, &format!("dialog-firmware-{art}"));
        let _ = l.update(Message::FirmwareJa);
        assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::Firmware(u) if u.neu == "20260707"));
        let n = l.laeuft.as_ref().unwrap().nummer;
        let _ = l.update(Message::Flat(n, suisoftware::flat::Lage::Anteil(Some(0.4))));
        assert!(!l.laeuft.as_ref().unwrap().abbrechbar, "Firmware darf man mittendrin nicht abbrechen");
        let _ = l.update(Message::Flat(n, suisoftware::flat::Lage::Fertig(Err("not on AC power".into()))));
        assert!(matches!(l.dialog, Some(Dialog::Fehler { grund: Grund::Netzteil, .. })));
    }
}
/// Fassung von KWin wählen; eine gesperrte lässt sich nochmals versuchen, und ohne die neue Sitzung steht dort nur, wie man hinkommt
#[test]
fn kwin_fassungen() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    l.hoehe = 2350.0;
    zu(&mut l, Seite::Updates);
    assert!(findet(&l, "6.8.4 läuft · Ab der nächsten Anmeldung 6.8.5"));
    klick(&mut l, "Fassung von KWin");
    let _ = l.update(Message::KwinWahl(Some(kern::kwin::SYSTEM.into())));
    assert!(findet(&l, "6.8.4 läuft · Ab der nächsten Anmeldung 6.3.6 (System)") && l.meldung.as_ref().unwrap().gut);
    let _ = l.update(Message::KwinWahl(None));
    let k = |l: &mut Laden, f: &dyn Fn(&mut suisoftware::app::Kwin)| f(Arc::make_mut(&mut l.daten).kwin.as_mut().unwrap());
    k(&mut l, &|k| { k.buch.schlecht.insert("6.8.5-1".into(), kwinwahl::Schlecht::neu("7.3", kwinwahl::Grund::Start)); });
    assert!(findet(&l, "6.8.4 läuft") && findet(&l, "Liess sich nicht starten"));
    bild(&l, "updates-kwin-gesperrt");
    klick(&mut l, "Nochmals versuchen");
    assert_eq!((l.daten.kwin.as_ref().unwrap().naechste().as_str(), l.daten.kwin.as_ref().unwrap().buch.wahl.as_deref()), ("6.8.5-1", Some("6.8.5-1")));
    k(&mut l, &|k| { k.neu = false; k.laeuft = kern::kwin::SYSTEM.into(); });
    assert!(findet(&l, "6.3.6 (System) läuft") && !findet(&l, "Immer die neuste"));
    bild(&l, "updates-kwin-bisher");
    let _ = l.update(Message::KwinAuto(false));
    assert!(!l.daten.kwin.as_ref().unwrap().an);
}
/// „Alles aktualisieren“ rührt Firmware nie an; der Schalter für den Treiber geht nach einem Nein zurück
/// `apt update` im Terminal oder der Zeitplan: Das offene Fenster zeigt das neue Update von selbst, ohne «Prüft …»
#[test]
fn updates_von_aussen() {
    let mut l = laden(false, 1320.0); zu(&mut l, Seite::Updates); let n = (**l.neues.as_ref().unwrap()).clone(); let leer = Neues { nicht_erreicht: vec!["https://example.org".into()], ..Default::default() };
    let _ = l.update(Message::Geprueft(Arc::new(leer))); assert_eq!(l.neues.as_ref().unwrap().zahl(), 0);
    let _ = l.update(Message::Nachgeprueft(Arc::new(n.clone()))); assert_eq!(l.neues.as_ref().unwrap().zahl(), n.zahl()); assert_eq!(l.neues.as_ref().unwrap().nicht_erreicht.len(), 1, "Quelle ohne Antwort bleibt genannt");
    let _ = l.update(Message::Nachgeprueft(Arc::new(Neues { grund: Some(Grund::KeinRecht), ..Default::default() }))); assert_eq!(l.neues.as_ref().unwrap().zahl(), n.zahl(), "Ohne Auskunft bleibt der bisherige Stand");
}

#[test]
fn firmware_nie_ungefragt() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let alle = |l: &Laden| l.laeuft.iter().map(|x| &x.auftrag).chain(&l.schlange).map(|a| matches!(a.tun, Tun::Firmware(_))).collect::<Vec<_>>();
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::Updates);
    let _ = l.update(Message::Umfang(Umfang::System)); assert_eq!(alle(&l), [false, false]);
    // Alles: zuerst die Hinweise zur Firmware, und sie kommt zuletzt
    let mut l = laden(false, 1320.0); let _ = l.update(Message::Umfang(Umfang::Alles)); assert!(alle(&l).is_empty() && matches!(l.dialog, Some(Dialog::Firmware { alles: true, .. }))); bild(&l, "dialog-alles"); let _ = l.update(Message::FirmwareJa); assert_eq!(alle(&l), [false, false, true]);
    let mut l = laden(false, 1320.0); let _ = l.update(Message::Umfang(Umfang::Firmware)); assert!(matches!(l.dialog, Some(Dialog::Firmware { alles: false, .. }))); let _ = l.update(Message::FirmwareJa); assert_eq!(alle(&l), [true]);
    // Ohne Netzteil bleibt das übrige möglich
    let mut l = laden(false, 1320.0); let u = l.neues.as_ref().unwrap().firmware.updates.clone(); l.dialog = Some(Dialog::Firmware { updates: u, akku: true, alles: true }); bild(&l, "dialog-alles-akku"); klick(&mut l, "Nur System und Apps"); assert!(l.dialog.is_none()); assert_eq!(alle(&l), [false, false]);
    // Fällt etwas weg, wird zuerst gefragt, und nach dem Ja kommt alles dran
    let mut l = laden(false, 1320.0); let mut n = (**l.neues.as_ref().unwrap()).clone(); n.plan.weg = vec![Posten { name: "alt".into(), ..Default::default() }]; let _ = l.update(Message::Geprueft(Arc::new(n))); let _ = l.update(Message::Umfang(Umfang::Alles)); let _ = l.update(Message::FirmwareJa); assert!(alle(&l).is_empty() && matches!(l.dialog, Some(Dialog::Bestaetigen { .. }))); let _ = l.update(Message::Bestaetigt); assert_eq!(alle(&l), [false, false, true]);
    let mut l = laden(false, 1320.0);
    let _ = l.update(Message::TreiberAuto(false));
    assert!(!l.daten.treiber.as_ref().unwrap().an);
    let _ = l.update(Message::TreiberGing(Err(Grund::KeinRecht)));
    assert!(l.daten.treiber.as_ref().unwrap().an && l.meldung.is_some());
}
/// Nur Eigenes im Bereich „SuisseTux“; was zum System gehört, bietet kein „Deinstallieren“ an
#[test]
fn bereich_suissetux() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    let mut v: Vec<String> = l.sui().iter().map(|a| a.id.clone()).collect();
    v.sort();
    assert_eq!(v, ["org.suissetux.suicalendar", "suicalc", "suieinstellungen", "suiscanner", "suisoftware", "suissetux-willkommen", "suisysteminfo"]);
    zu(&mut l, Seite::App("suieinstellungen".into()));
    assert!(findet(&l, "Gehört zum System") && !findet(&l, "Deinstallieren"));
    for s in ["Claude", "Claude Code"] { let _ = l.update(Message::Suchen(s.into())); assert_eq!(l.liste.first().map(String::as_str), Some(CLAUDE_ID), "{s}") }
    assert!(!l.daten.katalog.apps.iter().any(|a| a.angebote.iter().any(|x| x.paket == "claude-code")));
}
/// Textgrösse des Desktops: Das Fenster bleibt gleich gross, alles darin wächst
#[test]
fn textgroesse() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    for (breite, art) in [(1320.0, "breit"), (960.0, "schmal")] {
        for text in [1.5, 2.0] {
            let mut l = laden_mit(false, breite, text);
            for (n, s) in [("entdecken", Seite::Entdecken), ("updates", Seite::Updates), ("app", Seite::App("org.kde.krita".into())), ("installiert", Seite::Installiert), ("suissetux", Seite::Sui)] { zu(&mut l, s); bild(&l, &format!("text{}-{n}-{art}", (text * 100.0) as u32)); }
        }
    }
    let mut l = laden(false, 1320.0);
    let _ = l.update(Message::Aussehen(Aussehen { dunkel: true, design: "suissetux", symbole: Default::default(), tempo: 0.5, text: 1.5, erinnern: true }));
    assert_eq!((l.breite, l.dauer(1.0), l.p.dunkel), (880.0, 0.5, true));
    let _ = l.update(Message::Aussehen(Aussehen { dunkel: true, design: "suissetux", symbole: Default::default(), tempo: 0.5, text: 1.0, erinnern: true }));
    assert_eq!(l.breite, 1320.0);
}
#[test]
fn installieren_und_abbrechen() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::App("org.kde.krita".into()));
    klick(&mut l, "Installieren");
    assert!(l.wartet("org.kde.krita"));
    let a = suisoftware::app::Auftrag { tun: Tun::Apt { art: Art::Installieren, pakete: vec!["krita".into()], bestaetigt: vec![] }, app: Some("org.kde.krita".into()), titel: "Krita".into() };
    let _ = l.update(Message::Geplant(a.clone(), Ok(Plan { neu: vec![Posten { name: "krita".into(), ..Default::default() }], ..Default::default() })));
    let n = l.laeuft.as_ref().expect("läuft").nummer;
    let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Stand(kern::auftrag::Stand { schritt: Schritt::Laden, anteil: Some(0.4), abbrechbar: true, ..Default::default() })));
    bild(&l, "app-laeuft");
    klick(&mut l, "Abbrechen");
    assert!(!l.laeuft.as_ref().unwrap().abbrechbar);
    // Ein zweiter Auftrag wartet, bis der erste fertig ist
    let _ = l.update(Message::ClaudeJa);
    assert_eq!(l.schlange.len(), 1);
    let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: false, grund: Some(Grund::Abgebrochen), einzelheiten: String::new(), quellen: vec![] })));
    assert!(l.meldung.is_some() && l.dialog.is_none() && l.schlange.is_empty() && l.laeuft.is_some());
    // Die Wahl des Formats übersteht einen Abbruch, aber nicht den Erfolg
    for gut in [false, true] {
        l.laeuft = None;
        let _ = l.update(Message::Format("org.kde.krita".into(), kern::katalog::Format::Flatpak));
        let _ = l.update(Message::Geplant(a.clone(), Ok(Plan { neu: vec![Posten { name: "krita".into(), ..Default::default() }], ..Default::default() })));
        let n = l.laeuft.as_ref().expect("läuft").nummer;
        let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut, grund: (!gut).then_some(Grund::Abgebrochen), einzelheiten: String::new(), quellen: vec![] })));
        assert_eq!(l.gewaehlt.contains_key("org.kde.krita"), !gut);
    }
}
/// Erster Start ohne Katalog: Solange geholt wird, heisst es nicht „kein Internet“
#[test]
fn erster_start() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    l.daten = Default::default();
    l.prueft = true;
    bild(&l, "erster-start");
    assert!(findet(&l, "Apps werden geladen …") && !findet(&l, "Noch keine Apps"));
    l.prueft = false;
    assert!(findet(&l, "Noch keine Apps"));
}
#[test]
fn entfernen_fragt_zuerst() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::App("org.keepassxc.keepassxc".into()));
    klick(&mut l, "Deinstallieren");
    let a = suisoftware::app::Auftrag { tun: Tun::Apt { art: Art::Entfernen, pakete: vec!["keepassxc".into()], bestaetigt: vec![] }, app: Some("org.keepassxc.keepassxc".into()), titel: "KeePassXC".into() };
    let _ = l.update(Message::Geplant(a, Ok(Plan { weg: ["keepassxc", "keepassxc-full"].map(|n| Posten { name: n.into(), ..Default::default() }).to_vec(), ..Default::default() })));
    assert!(l.laeuft.is_none());
    bild(&l, "dialog-entfernen");
    let _ = l.update(Message::Bestaetigt);
    assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::Apt { bestaetigt, .. } if bestaetigt.len() == 2));
}
/// „Deinstallieren“ aus einem Rechtsklick-Menü des Desktops
#[test]
fn deinstallieren_von_aussen() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    use entfernbar::Art as Weg;
    use suisoftware::app::{Dialog, Weg as Fund};
    let ruf = |l: &mut Laden, i: &str, art| {
        let _ = l.update(Message::Ruf(suisoftware::bus::Ruf::Entfernen(i.into())));
        assert!(matches!(l.dialog, Some(Dialog::WegSucht { .. })));
        let _ = l.update(Message::WegGefunden(std::sync::Arc::new(Fund { id: i.into(), name: "KeePassXC".into(), bild: None, art, benutzer: false })));
    };
    let mut l = laden(false, 1320.0);
    ruf(&mut l, "org.keepassxc.KeePassXC", Some(Weg::Paket("keepassxc".into())));
    bild(&l, "weg-sucht");
    let a = suisoftware::app::Auftrag { tun: Tun::Apt { art: Art::Entfernen, pakete: vec!["keepassxc".into()], bestaetigt: vec![] }, app: Some("org.keepassxc.keepassxc".into()), titel: "KeePassXC".into() };
    let plan = || Plan { weg: vec![Posten { name: "keepassxc".into(), ..Default::default() }], ..Default::default() };
    // Abgebrochen, bevor die Prüfung fertig war: Es geht nichts mehr auf
    let _ = l.update(Message::DialogZu);
    let _ = l.update(Message::Geplant(a.clone(), Ok(plan())));
    assert!(l.dialog.is_none());
    ruf(&mut l, "org.keepassxc.KeePassXC", Some(Weg::Paket("keepassxc".into())));
    let _ = l.update(Message::Geplant(a, Ok(plan())));
    bild(&l, "weg-frage");
    assert!(findet(&l, "KeePassXC deinstallieren?") && l.laeuft.is_none());
    klick(&mut l, "Abbrechen");
    // Geschütztes und Unbekanntes
    ruf(&mut l, "org.kde.dolphin", None);
    bild(&l, "weg-geschuetzt");
    assert!(matches!(&l.dialog, Some(Dialog::Fehler { grund: Grund::Geschuetzt, .. })));
    let _ = l.update(Message::DialogZu);
    ruf(&mut l, "spiel", Some(Weg::Eigen("/gibt/es/nicht.desktop".into())));
    bild(&l, "weg-symbol");
    klick(&mut l, "Entfernen");
    assert!(l.dialog.is_none() && l.meldung.is_some());
}
/// Mehrere Apps nacheinander: Jede wartende ist mit ihrem Symbol zu sehen, und jede meldet am Schluss, wie es ausging
#[test]
fn warteschlange_und_mitteilungen() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    for dunkel in [false, true] {
        let mut l = laden(dunkel, 1320.0); let d = if dunkel { "-dunkel" } else { "" };
        let ids: Vec<(String, String)> = l.daten.katalog.apps.iter().filter(|a| a.installiert().is_none() && a.id != kern::auswahl::CLAUDE_ID).take(8).map(|a| (a.id.clone(), a.name.clone())).collect(); assert!(ids.len() >= 4);
        for (i, _) in &ids { let _ = l.update(Message::Installieren(i.clone())); }
        // Systempakete warten auf ihren Plan, Flatpaks in der Schlange: Beides ist zu sehen, keines vergisst das andere
        let geplant: Vec<_> = l.plant.clone(); let da = l.laeuft.is_some();
        if !da { let a = geplant[0].clone(); let _ = l.update(Message::Geplant(a, Ok(Plan::default()))); }
        assert_eq!(l.wartende().count() + 1, ids.len()); let laeuft = l.laeuft.as_ref().unwrap().auftrag.app.clone().unwrap();
        assert!(ids.iter().filter(|x| x.0 != laeuft).all(|x| l.wartet(&x.0)));
        let n = l.laeuft.as_ref().unwrap().nummer; let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Stand(kern::auftrag::Stand { schritt: Schritt::Laden, anteil: Some(0.4), abbrechbar: true, ..Default::default() })));
        bild(&l, &format!("warteschlange{d}")); l.breite = 700.0; bild(&l, &format!("warteschlange-schmal{d}")); l.breite = 1320.0;
        // Doch nicht: Die wartende App geht aus der Reihe
        let weg = l.wartende().nth(1).unwrap().app.clone().unwrap(); zu(&mut l, Seite::App(weg.clone())); assert_eq!(l.platz(&weg), Some(2)); bild(&l, &format!("wartet-seite{d}"));
        let _ = l.update(Message::NichtWarten(weg.clone())); assert!(!l.wartet(&weg)); assert_eq!(l.wartende().count() + 2, ids.len());
        // Kam der Plan der herausgenommenen App später noch an, geschieht nichts mehr
        if let Some(a) = geplant.iter().find(|a| a.app.as_deref() == Some(&weg)) { let _ = l.update(Message::Geplant(a.clone(), Ok(Plan::default()))); assert!(!l.wartet(&weg)); }
        let erg = |gut, grund| suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut, grund, einzelheiten: String::new(), quellen: vec![] });
        for (gut, grund, text) in [(true, None, "Ist installiert und bereit"), (false, Some(Grund::Abgebrochen), "Installation abgebrochen"), (false, Some(Grund::KeinNetz), "Nicht installiert: Keine Verbindung. Der Server")] {
            if l.laeuft.is_none() { let a = l.plant[0].clone(); let _ = l.update(Message::Geplant(a, Ok(Plan::default()))); }
            let (n, a) = { let x = l.laeuft.as_ref().unwrap(); (x.nummer, x.auftrag.clone()) }; let _ = l.update(Message::Apt(n, erg(gut, grund)));
            let m = l.gemeldet.last().unwrap(); assert!(m.text.starts_with(text), "{}", m.text); assert_eq!((&m.titel, Some(&m.ziel), m.gut), (&a.titel, a.app.as_ref(), gut));
        }
        assert_eq!(l.gemeldet.len(), 3);
    }
}
/// «Nochmals versuchen» nach einem unterbrochenen Update meldet das Update, nicht «Updates wurde installiert»
#[test]
fn fertigstellen_meldet_updates() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0); let _ = l.update(Message::Fertigstellen);
    if l.laeuft.is_none() { let a = l.plant[0].clone(); let _ = l.update(Message::Geplant(a, Ok(Plan::default()))); }
    let n = l.laeuft.as_ref().unwrap().nummer; let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: true, grund: None, einzelheiten: String::new(), quellen: vec![] })));
    let m = l.gemeldet.last().unwrap(); assert_eq!((m.titel.as_str(), m.text.as_str(), m.gut), ("Updates", "Updates sind installiert", true)); assert_eq!(l.meldung.as_ref().map(|m| m.text.as_str()), Some("Updates sind installiert"));
}
#[test]
fn alles_aktualisieren() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::Updates);
    let _ = l.update(Message::Umfang(Umfang::System));
    assert_eq!((l.laeuft.as_ref().unwrap().auftrag.art(), l.schlange.len()), (Art::Aktualisieren, 1));
    bild(&l, "updates-laeuft");
    let n = l.laeuft.as_ref().unwrap().nummer;
    let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: false, grund: Some(Grund::Abgebrochen), einzelheiten: String::new(), quellen: vec![] })));
    assert!(l.laeuft.is_none() && l.schlange.is_empty() && l.meldung.is_some());
    assert_eq!((l.gemeldet.len(), l.gemeldet[0].titel.as_str(), l.gemeldet[0].text.as_str(), l.gemeldet[0].ziel.as_str()), (1, "Updates", "Update abgebrochen", "updates"));
    // Zwei Aufträge, eine Erfolgsmeldung
    let _ = l.update(Message::Umfang(Umfang::System)); assert!(l.laeuft.is_some() && l.schlange.len() == 1);
    while let Some(n) = l.laeuft.as_ref().map(|x| x.nummer) { let _ = l.update(Message::Apt(n, suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: true, grund: None, einzelheiten: String::new(), quellen: vec![] }))); }
    assert_eq!((l.gemeldet.len(), l.gemeldet[1].text.as_str(), l.gemeldet[1].neustart), (2, "Updates sind installiert", false));
    // Mit Firmware eine einzige Meldung, und sie bietet den Neustart an
    let gut = || suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: true, grund: None, einzelheiten: String::new(), quellen: vec![] });
    let _ = l.update(Message::Umfang(Umfang::Alles)); let _ = l.update(Message::FirmwareJa); while let Some(n) = l.laeuft.as_ref().map(|x| x.nummer) { let _ = l.update(Message::Apt(n, gut())); }
    assert_eq!((l.gemeldet.len(), l.gemeldet[2].text.as_str(), l.gemeldet[2].neustart), (3, "Updates sind installiert. Starten Sie den Computer neu, damit sie wirken.", true));
    // Nur das System, aber mit neuem Kernel
    let mut d = (*l.daten).clone(); d.neustart = vec!["linux-image-7.3.8+deb13-amd64".into()]; l.daten = Arc::new(d); let _ = l.update(Message::Umfang(Umfang::System)); while let Some(n) = l.laeuft.as_ref().map(|x| x.nummer) { let _ = l.update(Message::Apt(n, gut())); }
    assert!(l.gemeldet.len() == 4 && l.gemeldet[3].neustart && l.gemeldet[3].text.contains("Starten Sie"));
    // Die Firmware ging nicht, der Rest schon: beides kommt an
    let _ = l.update(Message::Umfang(Umfang::Alles)); let _ = l.update(Message::FirmwareJa); for g in [true, true, false] { let n = l.laeuft.as_ref().unwrap().nummer; let _ = l.update(Message::Apt(n, if g { gut() } else { suisoftware::bus::Lage::Fertig(kern::auftrag::Ergebnis { gut: false, grund: Some(Grund::Netzteil), einzelheiten: String::new(), quellen: vec![] }) })); }
    assert!(l.gemeldet.len() == 6 && !l.gemeldet[4].gut && l.gemeldet[5].gut && l.gemeldet[5].neustart);
}

fn paketdatei(art: kern::datei::Dateiart, kennung: &str, name: &str) -> kern::datei::Datei {
    use kern::datei::{Datei, Dateiart::*};
    Datei { pfad: format!("/home/a/Downloads/{kennung}{}", match art { Deb => "_1.0.146_amd64.deb", Buendel => ".flatpak", Verweis => ".flatpakref", Quelle => ".flatpakrepo" }).into(), art, kennung: kennung.into(), name: name.into(), version: String::new(), kurz: String::new(), hersteller: String::new(), von: String::new(), flathub: false, laufzeit: false, laden: 90 << 20, belegt: 0, rechte: None, bild: None, abdruck: "a".repeat(64), installiert: None, aelter: false }
}
#[test]
fn heruntergeladene_dateien() {
    use kern::{datei::{Datei, Dateiart::*, Fehler}, flatpak::Rechte};
    use suisoftware::bus::Ruf;
    let zusatz = std::env::var("SUI_SPRACHE").map(|s| format!("-{s}")).unwrap_or_default();
    let p = |n: &str| Posten { name: n.into(), neu: "1".into(), ..Default::default() };
    let deb = Datei { version: "1.0.146".into(), kurz: "Chat für Gruppen".into(), hersteller: "Discord Inc.".into(), von: "discord.com".into(), belegt: 260 << 20, ..paketdatei(Deb, "discord", "discord") };
    let gut = Plan { neu: vec![p("discord"), p("libappindicator3-1"), p("libdbusmenu-gtk3-4")], laden: 2 << 20, ..Default::default() };
    let buendel = Datei { version: "3.1".into(), kurz: "Notizen mit Struktur".into(), hersteller: "Beispiel GmbH".into(), von: "apps.example.ch".into(), rechte: Some(Rechte { netz: true, alle_dateien: true, ..Default::default() }), ..paketdatei(Buendel, "ch.example.Notizen", "Notizen") };
    let faelle: Vec<(&str, Datei, Option<Result<Plan, Grund>>)> = vec![
        ("deb", deb.clone(), Some(Ok(gut.clone()))),
        ("deb-plant", deb.clone(), None),
        ("deb-weg", deb.clone(), Some(Ok(Plan { weg: vec![p("keepassxc"), p("libalt1")], ..gut.clone() }))),
        ("deb-geschuetzt", deb.clone(), Some(Ok(Plan { weg: vec![p("sddm")], geschuetzt: vec!["sddm".into()], ..gut.clone() }))),
        ("deb-unvertraeglich", deb.clone(), Some(Err(Grund::Unvertraeglich))),
        ("deb-aelter", Datei { installiert: Some("2.0".into()), aelter: true, ..deb.clone() }, None),
        ("deb-bekannt", paketdatei(Deb, "krita", "krita"), Some(Ok(gut.clone()))),
        ("buendel", buendel.clone(), None),
        ("ref-flathub", Datei { flathub: true, von: "dl.flathub.org".into(), ..paketdatei(Verweis, "org.signal.Signal", "org.signal.Signal") }, None),
        ("ref-da", Datei { flathub: true, installiert: Some("7".into()), ..paketdatei(Verweis, "org.signal.Signal", "org.signal.Signal") }, None),
        ("ref-fremd", Datei { von: "apps.example.ch".into(), ..paketdatei(Verweis, "ch.example.Notizen", "Notizen") }, None),
        ("quelle", Datei { von: "apps.example.ch".into(), kurz: "Apps von Beispiel".into(), ..paketdatei(Quelle, "beispiel", "Beispiel") }, None),
    ];
    for (dunkel, breite, art) in [(false, 1320.0, "hell"), (true, 1320.0, "dunkel"), (false, 680.0, "schmal")] {
        for (n, d, plan) in &faelle {
            if art != "hell" && !["deb", "buendel"].contains(n) { continue }
            let mut l = laden(dunkel, breite);
            let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
            assert!(matches!(l.dialog, Some(Dialog::DateiLiest)));
            let d = Arc::new(d.clone());
            let _ = l.update(Message::DateiGelesen(Ok(d.clone())));
            if let Some(r) = plan { let _ = l.update(Message::DateiGeplant(d.clone(), r.clone())); }
            bild(&l, &format!("datei-{n}-{art}{zusatz}"));
        }
    }
    if !zusatz.is_empty() { return }
    // .deb: erst mit fertigem Plan, dann mit genau den bestätigten Entfernungen
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::Quellen);
    let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
    let d = Arc::new(deb);
    let _ = l.update(Message::DateiGelesen(Ok(d.clone())));
    let _ = l.update(Message::DateiJa);
    assert!(l.laeuft.is_none(), "ohne Plan darf nichts starten");
    let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
    let _ = l.update(Message::DateiGelesen(Ok(d.clone())));
    let _ = l.update(Message::DateiGeplant(d.clone(), Ok(Plan { weg: vec![p("libalt1")], ..gut })));
    klick(&mut l, "Installieren");
    assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::Datei { bestaetigt, .. } if bestaetigt == &["libalt1"]));
    // Flathub-Verweis geht den gewohnten Weg, ein fremdes Bündel als Datei über den Dienst (nur eine Passwortfrage)
    use suisoftware::flat::Was;
    for (d, flathub) in [(faelle[8].1.clone(), true), (buendel.clone(), false)] {
        let mut l = laden(false, 1320.0);
        zu(&mut l, Seite::Quellen);
        let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
        let _ = l.update(Message::DateiGelesen(Ok(Arc::new(d))));
        klick(&mut l, "Installieren");
        let tun = &l.laeuft.as_ref().unwrap().auftrag.tun;
        if flathub { assert!(matches!(tun, Tun::Flatpak { was, .. } if *was == Was::Installieren("org.signal.Signal".into()))) }
        else { assert!(matches!(tun, Tun::Datei { datei, .. } if datei.art == Buendel)) }
    }
    // Abgebrochen, bevor die Datei gelesen ist: geht nicht nachträglich auf
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::Quellen);
    let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
    klick(&mut l, "Abbrechen");
    let _ = l.update(Message::DateiGelesen(Ok(d)));
    assert!(l.dialog.is_none());
    let _ = l.update(Message::Ruf(Ruf::Datei("/x".into())));
    let _ = l.update(Message::DateiGelesen(Err((Fehler::Unbekannt, "kaputt.deb".into()))));
    bild(&l, "datei-kaputt");
}
/// Kommt Flathub erst später dazu, bleibt auf „Entdecken“ alles an seinem Platz
#[test]
fn beliebt_verrutscht_nicht() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    let ids = |l: &Laden| suisoftware::seiten::sichtbare(l).iter().map(|a| a.id.clone()).collect::<Vec<_>>();
    let voll = l.daten.katalog.apps.clone();
    let ohne: Vec<App> = voll.iter().filter(|a| a.id != "org.signal.signal").cloned().collect();
    let d = |v: Vec<App>| Arc::new(Daten::aus(Katalog { apps: v, ..Default::default() }, HashMap::new(), Vec::new()));
    zu(&mut l, Seite::Updates);
    let _ = l.update(Message::Gelesen(d(ohne), true));
    zu(&mut l, Seite::Entdecken);
    let vorher = ids(&l);
    let _ = l.update(Message::Gelesen(d(voll), true));
    let nachher = ids(&l);
    assert!(nachher.starts_with(&vorher) && nachher.last().unwrap() == "org.signal.signal", "{vorher:?} {nachher:?}");
    // Beim nächsten Öffnen gilt wieder die gewohnte Reihenfolge
    zu(&mut l, Seite::Updates);
    zu(&mut l, Seite::Entdecken);
    assert_ne!(ids(&l).last().unwrap(), "org.signal.signal");
}

fn mit(l: &mut Laden, e: impl IntoIterator<Item = iced::Event>) { let m: Vec<Message> = { let mut s = sim(l); s.point_at(iced::Point::new(l.breite * 0.6, l.hoehe * 0.6)); s.simulate(e); s.into_messages().collect() }; for m in m { let _ = l.update(m); } }
/// Dreht am Rad; ohne Bewegungen (`tempo` 0) springt der Inhalt sofort
fn rad(l: &mut Laden, schritte: f32) { mit(l, [iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: -schritte } })]) }
/// „Zurück“ führt über mehrere Schritte genau dorthin, wo man war: Seite, Suchtext, Filter, Länge der Liste und Rollstand
#[test]
fn zurueck_zur_letzten_stelle() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    use suisoftware::app::Stelle;
    let krita = || Seite::App("org.kde.krita".into());
    let mut l = laden(false, 1320.0);
    l.hoehe = 500.0;
    // Allererste Seite: Der Knopf steht da, tut aber nichts
    let klicks = |l: &Laden| { let mut s = sim(l); s.click("Zurück").unwrap(); s.into_messages().count() };
    assert_eq!(klicks(&l), 0);
    rad(&mut l, 2.0);
    let y = l.rollstand.get();
    assert!(y > 100.0, "{y}");
    zu(&mut l, krita());
    assert_eq!((l.rollstand.get(), l.verlauf.len()), (0.0, 1));
    assert_eq!(l.verlauf[0], Stelle { seite: Seite::Entdecken, frage: String::new(), filter: None, grenze: 48, rollstand: y });
    zu(&mut l, Seite::Updates);
    zu(&mut l, Seite::Updates);
    zu(&mut l, Seite::Installiert);
    let _ = l.update(Message::Filter(Some(Format::Sui)));
    l.grenze = 96;
    zu(&mut l, Seite::App("suicalc".into()));
    let _ = l.update(Message::Suchen("k".into()));
    let _ = l.update(Message::Suchen("kr".into()));
    klick(&mut l, "Krita");
    assert_eq!((l.seite.clone(), l.verlauf.len()), (krita(), 6));
    // Überall am gleichen Ort und benutzbar
    klick(&mut l, "Zurück");
    assert_eq!((l.seite.clone(), l.frage.as_str(), l.liste.len()), (Seite::Suche, "kr", 1));
    klick(&mut l, "Zurück");
    assert_eq!((l.seite.clone(), l.frage.as_str()), (Seite::App("suicalc".into()), ""));
    klick(&mut l, "Zurück");
    assert_eq!((l.seite.clone(), l.filter, l.grenze), (Seite::Installiert, Some(Format::Sui), 96));
    klick(&mut l, "Zurück");
    assert_eq!((l.seite.clone(), l.filter), (Seite::Updates, None));
    // Wieder vor, und nochmals zurück bis zum Anfang
    let _ = l.update(Message::Vorwaerts);
    assert_eq!((l.seite.clone(), l.filter, l.grenze), (Seite::Installiert, Some(Format::Sui), 96));
    for s in [Seite::Updates, krita(), Seite::Entdecken] { klick(&mut l, "Zurück"); assert_eq!(l.seite, s) }
    assert_eq!((l.rollstand.get(), klicks(&l), l.voraus.len()), (y, 0, 6));
    let _ = l.update(Message::Zurueck);
    assert_eq!(l.seite, Seite::Entdecken);
    // Wer neu abbiegt, kann nicht mehr vor
    zu(&mut l, Seite::Quellen);
    assert!(l.voraus.is_empty());
    // Hinter einer Frage bleibt die Seite stehen
    l.dialog = Some(Dialog::Neustart);
    let _ = l.update(Message::Zurueck);
    assert!(l.seite == Seite::Quellen && l.dialog.is_some());
}
/// Die Suche ist ein einziger Schritt; wer sie leert, steht wieder dort, wo er sie begann
#[test]
fn suche_und_zurueck() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    let mut l = laden(false, 1320.0);
    zu(&mut l, Seite::Updates);
    for s in ["k", "kr", "kri"] { let _ = l.update(Message::Suchen(s.into())); }
    assert_eq!((l.seite.clone(), l.verlauf.len(), l.leistenpunkt().clone()), (Seite::Suche, 2, Seite::Suche));
    let _ = l.update(Message::Suchen(String::new()));
    assert_eq!((l.seite.clone(), l.verlauf.len(), l.frage.as_str()), (Seite::Updates, 1, ""));
    let _ = l.update(Message::Suchen("kri".into()));
    let _ = l.update(Message::SucheLeeren);
    assert_eq!((l.seite.clone(), l.verlauf.len()), (Seite::Updates, 1));
    // Links bleibt markiert, woher man kam
    zu(&mut l, Seite::App("org.kde.krita".into()));
    assert_eq!(l.leistenpunkt(), &Seite::Updates);
    zu(&mut l, Seite::Kategorien);
    zu(&mut l, Seite::Bereich(Bereich::Grafik));
    zu(&mut l, Seite::App("org.kde.krita".into()));
    assert_eq!(l.leistenpunkt(), &Seite::Kategorien);
    // Auf jeder Seite am gleichen Ort, im breiten wie im schmalen Fenster
    for breite in [1320.0, 680.0] {
        l.breite = breite;
        let mut orte = Vec::new();
        for s in [Seite::Entdecken, Seite::Kategorien, Seite::Bereich(Bereich::Grafik), Seite::Sui, Seite::Extras, Seite::App("org.kde.krita".into()), Seite::Installiert, Seite::Updates, Seite::Quellen] {
            zu(&mut l, s);
            let mut f = sim(&l);
            orte.push(f.find(iced_test::selector::id(suisoftware::app::SUCHFELD)).expect("Suchfeld fehlt").bounds());
        }
        assert!(orte.windows(2).all(|w| w[0] == w[1]), "{orte:?}");
    }
}
/// Signal fragt beim ersten Öffnen auf Englisch; und eine App, die gleich mit einem Fehler endet, bleibt nicht unbemerkt
#[test]
fn hinweis_und_fehlstart() {
    use suisoftware::umgebung::Start;
    let zusatz = std::env::var("SUI_SPRACHE").map(|s| format!("-{s}")).unwrap_or_default();
    let signal = "org.signal.signal";
    for (dunkel, breite, art) in [(false, 1320.0, "hell"), (true, 1320.0, "dunkel"), (false, 680.0, "schmal")] {
        let mut l = laden(dunkel, breite);
        zu(&mut l, Seite::App("org.kde.krita".into()));
        assert!(l.erststart.is_none());
        let _ = l.update(Message::Geoeffnet("org.kde.krita".into(), Start::Gut));
        assert!(l.dialog.is_none() && l.meldung.is_none());
        let _ = l.update(Message::Geoeffnet("org.kde.krita".into(), Start::Beendet("krita: error while loading shared libraries".into())));
        let _ = l.update(Message::Einzelheiten);
        bild(&l, &format!("dialog-beendet-{art}{zusatz}"));
        // Eine zweite Meldung verdrängt die offene Frage nicht
        let _ = l.update(Message::Geoeffnet(signal.into(), Start::Beendet(String::new())));
        assert!(matches!(&l.dialog, Some(Dialog::Beendet { id, .. }) if id == "org.kde.krita") && l.meldung.is_some());
        let _ = l.update(Message::DialogZu);
        l.meldung = None;
        zu(&mut l, Seite::App(signal.into()));
        assert_eq!(l.erststart.map(|e| e.id), Some(signal));
        let _ = l.update(Message::Geoeffnet(signal.into(), Start::Beendet(String::new())));
        bild(&l, &format!("dialog-signal-{art}{zusatz}"));
        let _ = l.update(Message::DialogZu);
        let _ = l.update(Message::Geoeffnet(String::new(), Start::Nicht("xdg-open: Programm fehlt".into())));
        assert!(l.dialog.is_none() && l.meldung.is_some());
    }
}

/// Verhält sich wie das echte Fenster: Rollstand und Eingabe bleiben zwischen den Ansichten, Aufgaben wie `scroll_to` werden ausgeführt
struct Echt { l: Laden, ablage: Option<iced_test::runtime::user_interface::Cache>, r: iced::Renderer, zeiger: iced::Point }
impl Echt {
    fn neu(l: Laden) -> Self {
        use iced::advanced::renderer::Headless;
        let r = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(*suisoftware::stil::SCHRIFT, 16.0.into(), Some("tiny-skia"))).expect("Zeichner");
        let zeiger = iced::Point::new(l.breite * 0.6, l.hoehe * 0.6);
        Echt { l, ablage: Some(Default::default()), r, zeiger }
    }
    fn ereignis(&mut self, e: iced::Event) {
        let mut post = Vec::new();
        let mut ui = iced_test::runtime::UserInterface::build(self.l.ansicht(), iced::Size::new(self.l.breite, self.l.hoehe), self.ablage.take().unwrap(), &mut self.r);
        let (_, s) = ui.update(std::slice::from_ref(&e), iced::mouse::Cursor::Available(self.zeiger), &mut self.r, &mut iced::advanced::clipboard::Null, &mut post);
        self.ablage = Some(ui.into_cache());
        post.extend(suisoftware::app::wege(e, s[0], iced::window::Id::unique()));
        for m in post { self.nachricht(m) }
    }
    fn nachricht(&mut self, m: Message) {
        use iced::{advanced::widget::operation::Outcome, futures::StreamExt};
        use iced_test::runtime::Action;
        let Some(mut s) = iced_test::runtime::task::into_stream(self.l.update(m)) else { return };
        // Eines nach dem anderen: Manche Aufgabe wartet darauf, dass ihre letzte Handlung ausgeführt ist
        while let Some(a) = iced::futures::executor::block_on(s.next()) {
            match a {
                Action::Output(m) => self.nachricht(m),
                Action::Widget(o) => {
                    let mut ui = iced_test::runtime::UserInterface::build(self.l.ansicht(), iced::Size::new(self.l.breite, self.l.hoehe), self.ablage.take().unwrap(), &mut self.r);
                    let mut o = Some(o);
                    while let Some(mut x) = o.take() { ui.operate(&self.r, &mut x); if let Outcome::Chain(n) = x.finish() { o = Some(n) } }
                    self.ablage = Some(ui.into_cache());
                }
                _ => {}
            }
        }
    }
    fn rad(&mut self, schritte: f32) { self.ereignis(iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: -schritte } })) }
    fn taste(&mut self, k: iced::keyboard::key::Named) { for e in iced_test::simulator::tap_key(k, None) { self.ereignis(e) } }
    /// Wie weit wirklich gerollt ist, vom Fenster abgelesen
    fn stand(&mut self) -> f32 { self.l.rollstand.set(-1.0); self.ereignis(iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: self.zeiger })); self.l.rollstand.get() }
}
/// Der Rollstand kommt auch im Fenster selbst zurück, und die Rücktaste gehört dem Suchfeld, solange dort geschrieben wird
#[test]
fn rollstand_und_tasten_im_fenster() {
    if std::env::var_os("SUI_SPRACHE").is_some() { return }
    use iced::{keyboard::key::Named, mouse::{Button, Event as Maus}};
    let mut l = laden(false, 1320.0);
    l.hoehe = 500.0;
    let mut e = Echt::neu(l);
    e.rad(3.0);
    let y = e.stand();
    assert!(y > 200.0, "{y}");
    e.nachricht(Message::Zu(Seite::App("org.signal.signal".into())));
    assert_eq!(e.stand(), 0.0, "neue Seiten beginnen oben");
    e.rad(1.0);
    let unten = e.stand();
    assert!(unten > 50.0, "{unten}");
    e.taste(Named::Backspace);
    assert_eq!((e.l.seite.clone(), e.stand()), (Seite::Entdecken, y));
    e.ereignis(iced::Event::Mouse(Maus::ButtonPressed(Button::Forward)));
    assert_eq!((e.l.seite.clone(), e.stand()), (Seite::App("org.signal.signal".into()), unten));
    e.ereignis(iced::Event::Mouse(Maus::ButtonPressed(Button::Back)));
    assert_eq!((e.l.seite.clone(), e.stand()), (Seite::Entdecken, y));
    // Im Suchfeld: Die Rücktaste löscht Buchstaben. Ist es leer, bleibt man, wo man die Suche begann
    e.nachricht(Message::Zu(Seite::Quellen));
    e.zeiger = iced::Point::new(700.0, 46.0);
    for m in [Maus::ButtonPressed(Button::Left), Maus::ButtonReleased(Button::Left)] { e.ereignis(iced::Event::Mouse(m)) }
    for x in iced_test::simulator::typewrite("kr") { e.ereignis(x) }
    assert_eq!((e.l.seite.clone(), e.l.frage.as_str()), (Seite::Suche, "kr"));
    e.taste(Named::Backspace);
    assert_eq!((e.l.seite.clone(), e.l.frage.as_str()), (Seite::Suche, "k"));
    for _ in 0..3 { e.taste(Named::Backspace) }
    assert_eq!((e.l.seite.clone(), e.l.frage.as_str()), (Seite::Quellen, ""));
    // Nach einem Wechsel hat das Suchfeld die Tasten nicht mehr
    for x in iced_test::simulator::typewrite("kr") { e.ereignis(x) }
    e.nachricht(Message::Zu(Seite::App("org.kde.krita".into())));
    e.taste(Named::Backspace);
    assert_eq!((e.l.seite.clone(), e.l.frage.as_str()), (Seite::Suche, "kr"));
}
/// Die Farben des gewählten Designs, auch bei gleichem Hell oder Dunkel sofort
#[test]
fn design() {
    for (id, dunkel) in [("indigo", false), ("kupfer", true)] {
        let mut l = laden(dunkel, 1180.0); let vorher = l.p; let _ = l.update(Message::Aussehen(Aussehen { dunkel, design: id, symbole: Default::default(), tempo: 0.0, text: 1.0, erinnern: true })); assert_ne!(l.p, vorher);
        bild(&l, &format!("design-{id}")); l.seite = Seite::Updates; bild(&l, &format!("design-{id}-updates"));
        let _ = l.update(Message::Aussehen(Aussehen { dunkel, design: "suissetux", symbole: Default::default(), tempo: 0.0, text: 1.0, erinnern: true })); assert_eq!(l.p, vorher);
    }
}

/// AppImages: Frage vor dem Einrichten, Installiert, Seite der App, Updates, Entfernen
#[test]
fn appimages() {
    use appimage::{Eintrag as Bild, Herkunft, Inhalt, Neu, Quelle as Ort, quelle::Befund, lesen::Bild as Logo};
    use suisoftware::{appbild::{Fund, Was, Wunsch, als_app}, bus::Ruf};
    let zusatz = std::env::var("SUI_SPRACHE").map(|s| format!("-{s}")).unwrap_or_default();
    let ort = Ort::GitHub { besitzer: "beispiel".into(), projekt: "tuxmalen".into(), kanal: "latest".into(), muster: "Tuxmalen-*-x86_64.AppImage".into() };
    let logo = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="#0E8A6B"/><circle cx="32" cy="32" r="17" fill="#FFD866"/></svg>"##.to_vec();
    let i = Inhalt { name: "Tuxmalen".into(), urname: "Tuxmalen".into(), kurz: "Bilder malen wie auf Papier".into(), kennung: "org.beispiel.Tuxmalen".into(), version: "2.4.1".into(), hersteller: "Tuxmalen-Team".into(), lizenz: "GPL-3.0".into(), sha256: "a".repeat(64), groesse: 148 << 20, bild: Some(Logo { daten: logo, svg: true }), starter: Some("[Desktop Entry]\nCategories=Qt;Graphics;".into()), ..Default::default() };
    let e = Bild { id: "appimage-org.beispiel.tuxmalen".into(), name: i.name.clone(), urname: i.name.clone(), kurz: i.kurz.clone(), kennung: i.kennung.clone(), version: "2.4.0".into(), hersteller: i.hersteller.clone(), lizenz: i.lizenz.clone(), groesse: i.groesse, bereich: "Graphics".into(), sha256: "b".repeat(64), quelle: Some(ort.clone()), herkunft: Herkunft::Bestaetigt, auto: true, geprueft: kern::treiber::jetzt(), datei: "/x/Tuxmalen.AppImage".into(), vorher: Some(appimage::buch::Vorher { version: "2.3.9".into(), ..Default::default() }), ..Default::default() };
    let ohne = Bild { id: "appimage-notizblock".into(), name: "Notizblock".into(), urname: "Notizblock".into(), version: "0.9".into(), quelle: None, herkunft: Herkunft::Unbekannt, vorher: None, auto: false, sha256: "c".repeat(64), ..e.clone() };
    let fund = |da: Option<Bild>| Wunsch::Gelesen(Ok(Box::new(Fund { pfad: "/home/x/Downloads/Tuxmalen-2.4.1-x86_64.AppImage".into(), inhalt: Arc::new(i.clone()), befund: None, da, wahl: appimage::Wahl { bereich: "Graphics".into(), schreibtisch: false, auto: true } })));
    let mit = |dunkel: bool, breite: f32| { let mut l = laden(dunkel, breite); let mut d = (*l.daten).clone(); d.appimages = vec![e.clone(), ohne.clone()]; d.lose = vec!["/x/AppImages/Karten-1.0.AppImage".into()]; d.sonst.extend(d.appimages.iter().map(als_app)); let d = d.ordnen(); let _ = l.update(Message::Gelesen(Arc::new(d), true));
        let mut n = (**l.neues.as_ref().unwrap()).clone(); n.appimages = vec![Bild { neu: Some(Neu { version: "2.4.1".into(), groesse: 148 << 20, ..Default::default() }), ..e.clone() }]; let _ = l.update(Message::Geprueft(Arc::new(n))); l };
    for (dunkel, breite, art) in [(false, 1320.0, "hell"), (true, 1320.0, "dunkel"), (false, 680.0, "schmal")] {
        for (n, h, da) in [("laeuft", None, None), ("gut", Some(Herkunft::Bestaetigt), None), ("genannt", Some(Herkunft::Genannt), Some(e.clone())), ("fremd", Some(Herkunft::Unbekannt), None), ("veraendert", Some(Herkunft::Abweichend), None), ("da", None, Some(Bild { sha256: i.sha256.clone(), ..e.clone() }))] {
            if art != "hell" && n != "gut" { continue }
            let mut l = laden(dunkel, breite); let _ = l.update(Message::Ruf(Ruf::Datei("/x".into()))); let _ = l.update(Message::AppImage(fund(da)));
            if let Some(h) = h { let _ = l.update(Message::AppImage(Wunsch::Geprueft(i.sha256.clone(), Befund { herkunft: h, quelle: (h != Herkunft::Unbekannt).then(|| ort.clone()), ..Default::default() }))); }
            bild(&l, &format!("appimage-{n}-{art}{zusatz}"));
        }
        let mut l = mit(dunkel, breite); zu(&mut l, Seite::Installiert); let _ = l.update(Message::Filter(Some(Format::AppImage))); bild(&l, &format!("appimage-installiert-{art}{zusatz}"));
        zu(&mut l, Seite::App(e.id.clone())); bild(&l, &format!("appimage-app-{art}{zusatz}")); zu(&mut l, Seite::App(ohne.id.clone())); bild(&l, &format!("appimage-ohne-{art}{zusatz}")); zu(&mut l, Seite::Quellen); bild(&l, &format!("appimage-quellen-{art}{zusatz}"));
        zu(&mut l, Seite::Updates); l.hoehe = 1500.0; bild(&l, &format!("appimage-updates-{art}{zusatz}"));
    }
    if !zusatz.is_empty() { return }
    // Einrichten erst nach der Prüfung, mit den gewählten Angaben und genau der gesehenen Datei
    let mut l = laden(false, 1320.0); zu(&mut l, Seite::Quellen); let _ = l.update(Message::Ruf(Ruf::Datei("/x".into()))); let _ = l.update(Message::AppImage(fund(None))); { let mut s = sim(&l); let _ = s.click("Installieren"); assert!(s.into_messages().count() == 0, "vor der Prüfung gesperrt") }
    let _ = l.update(Message::AppImage(Wunsch::Geprueft("andere".into(), Befund::default()))); assert!(matches!(&l.dialog, Some(Dialog::AppImage(f)) if f.befund.is_none()), "Antwort zu einer anderen Datei zählt nicht");
    let _ = l.update(Message::AppImage(Wunsch::Geprueft(i.sha256.clone(), Befund { herkunft: Herkunft::Bestaetigt, quelle: Some(ort.clone()), ..Default::default() }))); klick(&mut l, "Dienstprogramme"); klick(&mut l, "Auch auf den Desktop legen"); klick(&mut l, "Installieren");
    assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::AppImage(Was::Einrichten { abdruck, wahl, .. }) if *abdruck == i.sha256 && wahl.bereich == "Utility" && wahl.schreibtisch && wahl.auto));
    // Ohne bekannte Herkunft nie Updates von selbst
    let mut l = laden(false, 1320.0); zu(&mut l, Seite::Quellen); let _ = l.update(Message::Ruf(Ruf::Datei("/x".into()))); let _ = l.update(Message::AppImage(fund(None))); let _ = l.update(Message::AppImage(Wunsch::Geprueft(i.sha256.clone(), Befund::default()))); klick(&mut l, "Installieren"); assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::AppImage(Was::Einrichten { wahl, .. }) if !wahl.auto));
    // Nur die gewählte Art erscheint, Entfernen fragt zuerst
    let mut l = mit(false, 1320.0); zu(&mut l, Seite::Installiert); klick(&mut l, "AppImages"); assert!(findet(&l, "Notizblock") && !findet(&l, "Signal")); zu(&mut l, Seite::App(e.id.clone())); klick(&mut l, "Deinstallieren"); assert!(l.laeuft.is_none() && matches!(l.dialog, Some(Dialog::Bestaetigen { .. }))); bild(&l, "appimage-entfernen");
    let _ = l.update(Message::Bestaetigt); assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::AppImage(Was::Entfernen(x)) if *x == e.id));
    // Ein einzelnes Update; die Zeile steht mit altem und neuem Stand da
    let mut l = mit(false, 1320.0); zu(&mut l, Seite::Updates); l.hoehe = 1500.0; assert!(findet(&l, "Tuxmalen") && findet(&l, "2.4.0 → 2.4.1")); let _ = l.update(Message::Aktualisieren(vec![e.id.clone()], "Tuxmalen".into(), false)); assert!(matches!(&l.laeuft.as_ref().unwrap().auftrag.tun, Tun::AppImage(Was::Aktualisieren(v)) if *v == [e.id.clone()]));
}
