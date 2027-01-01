// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Headless-Tests der Oberfläche: Popup und Hauptfenster mit Beispieldaten wie in den
//! Entwürfen rendern, Klicks simulieren und Bildschirmfotos nach docs/design/screenshots/ schreiben.

use std::path::PathBuf;
use std::sync::{Arc, Once};

use chrono::{Datelike, NaiveDate, TimeZone};
use iced::widget::Id;
use iced::{Element, Size, window};
use iced_test::Simulator;
use mk_core::edit;
use mk_core::ical::IcalTime;
use mk_core::model::{Alarm, EventData, TaskData};
use mk_core::settings::{Settings, ThemeMode};
use mk_core::store::{AccountKind, Calendar, Store, TaskFilter};
use mk_ui::app::{AccMsg, App, EvMsg, Message, Overlay, Page, Remote, View};

static INIT: Once = Once::new();

fn init() {
    INIT.call_once(|| unsafe {
        std::env::set_var("TZ", "Europe/Berlin");
        std::env::set_var("ICED_TEST_BACKEND", "tiny-skia");
        mk_core::refresh_local_tz();
    });
}

fn z(y: i32, m: u32, d: u32, h: u32, min: u32) -> IcalTime {
    IcalTime::Zoned(NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap(), "Europe/Berlin".into())
}

struct Fx {
    store: Arc<Store>,
    familie: String,
    arbeit: String,
    privat: String,
    _dir: tempfile::TempDir,
    settings_path: PathBuf,
}

fn ev(store: &Store, cal: &str, title: &str, d: (u32, u32), from: (u32, u32), to: (u32, u32), loc: &str, note: &str, alarm: Option<i64>) -> String {
    let (m, day) = d;
    let mut e = EventData::new(title, z(2026, m, day, from.0, from.1), z(2026, m, day, to.0, to.1));
    e.location = loc.into();
    e.description = note.into();
    if let Some(a) = alarm {
        e.alarms.push(Alarm::before_minutes(a));
    }
    edit::create_event(store, cal, &e).unwrap().id
}

fn fixture() -> Fx {
    init();
    let store = Store::open_in_memory().unwrap();
    let nc = store.add_account(AccountKind::CalDav, "Nextcloud", serde_json::json!({"url": "https://cloud.example.org/remote.php/dav", "username": "anna", "server": "nextcloud"})).unwrap();
    let g = store.add_account(AccountKind::Google, "Google", serde_json::json!({"email": "anna@gmail.com"})).unwrap();
    let l = store.add_account(AccountKind::Local, "Lokal", serde_json::json!({"path": "/tmp/x"})).unwrap();
    let familie = store.upsert_calendar(&Calendar::new(&nc.id, "/familie/", "Familie", "#1d9e75")).unwrap().id;
    let arbeit = store.upsert_calendar(&Calendar::new(&g.id, "arbeit@group", "Arbeit", "#378add")).unwrap().id;
    let privat = store.upsert_calendar(&Calendar::new(&l.id, "privat", "Privat", "#7f77dd")).unwrap().id;
    let s = &store;
    ev(s, &arbeit, "Planung Q1", (12, 21), (9, 0), (10, 0), "Google Meet", "", Some(10));
    // Serie: Yoga jeden Montag
    let mut yoga = EventData::new("Yoga", z(2026, 12, 7, 17, 0), z(2026, 12, 7, 18, 0));
    yoga.location = "Studio Nord".into();
    yoga.description = "Matte mitnehmen".into();
    yoga.rrule = Some("FREQ=WEEKLY;BYDAY=MO".into());
    yoga.alarms.push(Alarm::before_minutes(30));
    edit::create_event(s, &privat, &yoga).unwrap();
    ev(s, &arbeit, "Team-Call", (12, 22), (9, 30), (10, 0), "Google Meet", "Quartalsplanung besprechen https://meet.google.com/abc-defg-hij", Some(10));
    ev(s, &familie, "Zahnarzt Dr. Keller", (12, 22), (15, 0), (15, 45), "Bahnhofstr. 12", "Versichertenkarte mitnehmen", Some(15));
    ev(s, &familie, "Paket abholen", (12, 22), (15, 30), (16, 30), "Postfiliale", "", None);
    ev(s, &privat, "Kino mit Lea", (12, 22), (19, 0), (21, 30), "Cineplex", "Tickets in der App", Some(60));
    ev(s, &arbeit, "Jahresabschluss", (12, 23), (10, 0), (12, 0), "Raum 3", "", Some(30));
    ev(s, &privat, "Handwerker", (12, 23), (10, 30), (11, 30), "Heizung prüfen", "", None);
    let mut hl = EventData::new("Heiligabend", IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()), IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()));
    hl.location = "bei Mama".into();
    hl.transparent = true;
    hl.alarms.push(Alarm { trigger: mk_core::model::AlarmTrigger::Relative { offset_secs: -6 * 3600, related_end: false }, action: "DISPLAY".into(), description: None });
    edit::create_event(s, &familie, &hl).unwrap();
    ev(s, &privat, "Geschenke einpacken", (12, 24), (14, 0), (15, 0), "", "", None);
    ev(s, &privat, "Kirche", (12, 24), (17, 0), (18, 0), "St. Marien", "", None);
    ev(s, &privat, "Familienessen", (12, 25), (12, 0), (15, 0), "bei Oma", "", None);
    ev(s, &privat, "Wochenmarkt", (12, 26), (10, 0), (11, 30), "Marktplatz", "", None);
    ev(s, &familie, "Elternabend", (12, 3), (19, 0), (20, 30), "Grundschule Mitte", "", Some(60));
    ev(s, &arbeit, "Code-Review", (12, 8), (14, 0), (15, 0), "Google Meet", "", Some(10));
    ev(s, &familie, "Friseur", (12, 11), (16, 0), (16, 45), "Salon Schnitt", "", Some(30));
    let mut sil = EventData::new("Silvesterparty", z(2026, 12, 31, 20, 0), z(2027, 1, 1, 2, 0));
    sil.location = "bei Jonas".into();
    edit::create_event(s, &privat, &sil).unwrap();

    let task = |cal: &str, title: &str, due: Option<(u32, u32)>, parent: Option<&str>| -> TaskData {
        let mut t = TaskData::new(title);
        t.due = due.map(|(m, d)| IcalTime::Date(NaiveDate::from_ymd_opt(2026, m, d).unwrap()));
        t.parent = parent.map(str::to_string);
        edit::create_task(s, cal, &t).unwrap();
        t
    };
    task(&familie, "Steuerunterlagen sortieren", Some((12, 21)), None);
    task(&privat, "Geschenke abholen", Some((12, 22)), None);
    let p = task(&arbeit, "Präsentation vorbereiten", Some((12, 28)), None);
    task(&privat, "Zug buchen", None, None);
    task(&arbeit, "Zahlen prüfen", None, Some(&p.uid));
    let mut done = TaskData::new("Folien entwerfen");
    done.parent = Some(p.uid.clone());
    done.set_done(true);
    edit::create_task(s, &arbeit, &done).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("einstellungen.toml");
    Fx { store: Arc::new(store), familie, arbeit, privat, _dir: dir, settings_path }
}

fn app(fx: &Fx) -> App {
    let mut settings = Settings::default();
    settings.kalender.feiertage = "DE".into();
    settings.darstellung.thema = ThemeMode::Hell;
    let now = chrono_tz::Europe::Berlin.with_ymd_and_hms(2026, 12, 22, 14, 45, 0).unwrap();
    let mut a = App::new(fx.store.clone(), settings, Some(fx.settings_path.clone()), Some(now));
    a.inline_io = true;
    a.font = mk_ui::sysinfo::font_for("");
    a.main = Some(window::Id::unique());
    a.main_size = Size::new(1280.0, 900.0);
    let _ = a.reload();
    a
}

fn screenshots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/screenshots")
}

fn sim<'a>(app: &App, el: Element<'a, Message>, size: Size) -> Simulator<'a, Message> {
    let schrift = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../quellen/schrift");
    let fonts = ["Regular", "Medium", "SemiBold", "Bold"].iter().map(|n| std::fs::read(schrift.join(format!("Figtree-{n}.ttf"))).expect("Schrift fehlt").into()).collect();
    let s = iced::Settings { fonts, default_font: app.font, default_text_size: app.settings.darstellung.schriftgroesse.into(), ..iced::Settings::default() };
    Simulator::with_size(s, size, el)
}

fn shot(app: &App, popup: bool, name: &str) {
    let size = if popup { Size::new(app.settings.popup.breite, app.settings.popup.hoehe) } else { app.main_size };
    let el = if popup { mk_ui::view_popup::view(app) } else { mk_ui::view_main::view(app) };
    let mut ui = sim(app, el, size);
    let snap = ui.snapshot(&app.theme()).unwrap();
    let dir = screenshots_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join(name);
    assert!(snap.matches_image(&p).unwrap());
    let produced = std::fs::read_dir(tmp.path()).unwrap().next().unwrap().unwrap().path();
    std::fs::copy(&produced, dir.join(format!("{name}.png"))).unwrap();
}

/// Klickt im Popup/Hauptfenster und gibt die erzeugten Nachrichten an die App weiter.
fn click_main(app: &mut App, sel: impl iced_test::Selector<Output = impl iced_test::selector::Bounded + Clone + Send + Sync + 'static> + Send) {
    let msgs: Vec<Message> = {
        let mut ui = sim(app, mk_ui::view_main::view(app), app.main_size);
        ui.click(sel).expect("Ziel nicht gefunden");
        ui.into_messages().collect()
    };
    assert!(!msgs.is_empty(), "Klick erzeugte keine Nachricht");
    for m in msgs {
        let _ = app.update(m);
    }
}

fn click_popup(app: &mut App, sel: impl iced_test::Selector<Output = impl iced_test::selector::Bounded + Clone + Send + Sync + 'static> + Send) {
    let size = Size::new(app.settings.popup.breite, app.settings.popup.hoehe);
    let msgs: Vec<Message> = {
        let mut ui = sim(app, mk_ui::view_popup::view(app), size);
        ui.click(sel).expect("Ziel nicht gefunden");
        ui.into_messages().collect()
    };
    for m in msgs {
        let _ = app.update(m);
    }
}

fn find_main(app: &App, text: &str) -> bool {
    let mut ui = sim(app, mk_ui::view_main::view(app), app.main_size);
    ui.find(text).is_ok()
}

#[test]
fn popup_klick_auf_tag_und_aufgabe() {
    let fx = fixture();
    let mut a = app(&fx);
    assert!(a.data.occ.len() > 10, "Beispieldaten fehlen");
    shot(&a, true, "popup");
    // Klick auf den 24. → Details
    click_popup(&mut a, Id::from("tag-2026-12-24"));
    assert_eq!(a.popup_selected, NaiveDate::from_ymd_opt(2026, 12, 24).unwrap());
    {
        let mut ui = sim(&a, mk_ui::view_popup::view(&a), Size::new(720.0, 780.0));
        assert!(ui.find("Do, 24. Dezember · 3 Termine").is_ok());
        assert!(ui.find("Kirche").is_ok());
    }
    // Aufgabe im Popup abhaken
    let steuer = fx.store.tasks(TaskFilter::Open).unwrap().into_iter().find(|t| t.data.summary == "Steuerunterlagen sortieren").unwrap();
    click_popup(&mut a, Id::from(format!("pcheck-{}", steuer.item_id)));
    assert!(fx.store.item(&steuer.item_id).unwrap().task().unwrap().is_done(), "Aufgabe wurde nicht abgehakt");
    // Agenda
    click_popup(&mut a, "Agenda");
    assert!(a.popup_agenda);
    shot(&a, true, "popup-agenda");
    // Dunkel
    let mut d = app(&fx);
    d.settings.darstellung.thema = ThemeMode::Dunkel;
    shot(&d, true, "popup-dunkel");
}

#[test]
fn hauptfenster_ansichten() {
    let fx = fixture();
    let mut a = app(&fx);
    assert_eq!(a.view, View::Woche);
    shot(&a, false, "woche");
    assert!(find_main(&a, "Zahnarzt Dr. Keller"));
    assert!(find_main(&a, "Frei"));
    click_main(&mut a, "Monat");
    assert_eq!(a.view, View::Monat);
    shot(&a, false, "monat");
    click_main(&mut a, "Stundenraster");
    assert_eq!(a.view, View::Raster);
    shot(&a, false, "raster");
    a.settings.darstellung.thema = ThemeMode::Dunkel;
    shot(&a, false, "raster-dunkel");
    a.settings.darstellung.thema = ThemeMode::Hell;
    // schmales Fenster: weniger Tage statt kleiner Schrift
    a.main_size = Size::new(760.0, 800.0);
    assert!(find_main(&a, "Zur Wochenliste"));
    shot(&a, false, "raster-schmal");
    a.main_size = Size::new(1280.0, 900.0);
    click_main(&mut a, "Agenda");
    shot(&a, false, "agenda");
    click_main(&mut a, "Tag");
    shot(&a, false, "tag");
    click_main(&mut a, "Aufgaben");
    assert_eq!(a.view, View::Aufgaben);
    assert!(find_main(&a, "1/2"), "Fortschritt der Unteraufgaben fehlt");
    shot(&a, false, "aufgaben");
    // Tastenkürzel
    let _ = a.main_key(iced::keyboard::Key::Character("w".into()), iced::keyboard::Modifiers::default());
    assert_eq!(a.view, View::Woche);
    let _ = a.main_key(iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowRight), iced::keyboard::Modifiers::default());
    assert_eq!(a.anchor, NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
    let _ = a.main_key(iced::keyboard::Key::Character("t".into()), iced::keyboard::Modifiers::default());
    assert_eq!(a.anchor, NaiveDate::from_ymd_opt(2026, 12, 22).unwrap());
}

#[test]
fn neuer_termin_ueber_editor() {
    let fx = fixture();
    let mut a = app(&fx);
    click_main(&mut a, "+ Neu");
    assert!(matches!(a.overlay, Some(Overlay::Event(_))));
    let _ = a.update(Message::Ev(EvMsg::Title("Arzttermin Kontrolle".into())));
    let _ = a.update(Message::Ev(EvMsg::StartDate("23.12.2026".into())));
    let _ = a.update(Message::Ev(EvMsg::StartTime("10:00".into())));
    let _ = a.update(Message::Ev(EvMsg::Location("Praxis am Markt".into())));
    let _ = a.update(Message::Ev(EvMsg::Freq(mk_ui::forms::Freq::Woechentlich)));
    shot(&a, false, "editor");
    // Überschneidung mit „Jahresabschluss“ wird gemeldet, blockiert aber nicht
    if let Some(Overlay::Event(f)) = &a.overlay {
        assert!(f.warning.as_deref().unwrap_or("").contains("Jahresabschluss"), "Überschneidung nicht erkannt: {:?}", f.warning);
        assert_eq!(f.end_time, "11:00", "Ende wurde nicht mitverschoben");
    }
    click_main(&mut a, "Speichern");
    assert!(a.overlay.is_none(), "Editor blieb offen");
    let found = fx.store.search("Arzttermin", 10).unwrap();
    assert_eq!(found.len(), 1);
    let e = found[0].event().unwrap();
    assert_eq!(e.location, "Praxis am Markt");
    assert!(e.rrule.as_deref().unwrap().contains("FREQ=WEEKLY"));
    // Rückgängig entfernt ihn wieder
    let _ = a.update(Message::Undo);
    assert!(fx.store.search("Arzttermin", 10).unwrap().is_empty(), "Rückgängig hat nicht funktioniert");
    let _ = a.update(Message::Redo);
    assert_eq!(fx.store.search("Arzttermin", 10).unwrap().len(), 1);

    // Validierung: Ende vor Beginn
    let _ = a.update(Message::NewEvent(None, false));
    let _ = a.update(Message::Ev(EvMsg::Title("Falsch".into())));
    let _ = a.update(Message::Ev(EvMsg::EndDate("01.12.2026".into())));
    let _ = a.update(Message::SaveEvent);
    match &a.overlay {
        Some(Overlay::Event(f)) => assert!(f.error.as_deref().unwrap_or("").contains("Ende"), "{:?}", f.error),
        _ => panic!("Fehler wurde nicht angezeigt"),
    }
}

#[test]
fn detailkarte_bearbeiten_loeschen_serie() {
    let fx = fixture();
    let mut a = app(&fx);
    // Klick auf die Karte „Zahnarzt Dr. Keller“ in der Wochenliste
    click_main(&mut a, "Zahnarzt Dr. Keller");
    assert!(matches!(a.overlay, Some(Overlay::Detail(_))));
    shot(&a, false, "detail");
    // Löschen → Toast mit Rückgängig
    click_main(&mut a, "Löschen");
    assert!(a.toast.as_ref().is_some_and(|t| t.undo));
    assert!(fx.store.search("Zahnarzt", 5).unwrap().is_empty());
    shot(&a, false, "toast");
    click_main(&mut a, "Rückgängig");
    assert_eq!(fx.store.search("Zahnarzt", 5).unwrap().len(), 1, "Rückgängig nach Löschen fehlgeschlagen");

    // Serie: Yoga am 21.12. → nur diesen Termin löschen
    let yoga = a.data.day(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()).into_iter().find(|o| o.summary == "Yoga").cloned().unwrap();
    let _ = a.update(Message::OpenDetail(yoga.item_id.clone(), yoga.recurrence_id.clone()));
    let _ = a.update(Message::DeleteDetail);
    assert!(matches!(a.overlay, Some(Overlay::Scope(_))));
    shot(&a, false, "serie-frage");
    click_main(&mut a, "Nur dieser Termin");
    assert!(!a.data.day(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()).iter().any(|o| o.summary == "Yoga"));
    assert!(a.data.day(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()).iter().any(|o| o.summary == "Yoga"));
}

#[test]
fn esc_schliesst_zuerst_nur_die_liste() {
    use iced::keyboard::{Key, Modifiers, key::Named};
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::NewEvent(None, false));
    if let Some(Overlay::Event(f)) = &mut a.overlay {
        f.title = "Viel getippt".into();
    }
    let esc = |a: &mut App| {
        let id = a.main.expect("Fenster");
        let _ = a.update(Message::Key(id, Key::Named(Named::Escape), Modifiers::empty()));
    };
    let v: Vec<Message> = {
        let mut ui = sim(&a, mk_ui::view_main::view(&a), a.main_size);
        // Auswahllisten verraten ihre Aufschrift nicht: das Feld neben der Beschriftung „Wiederholen“ anklicken
        let b = ui.find(mk_core::i18n::Tx::Repeat.s()).expect("Beschriftung fehlt").visible_bounds().expect("nicht sichtbar");
        ui.point_at(iced::Point::new(b.x + 170.0, b.center_y()));
        let _ = ui.simulate(iced_test::simulator::click());
        let _ = ui.tap_key(Named::Escape);
        ui.into_messages().collect()
    };
    assert!(v.iter().any(|m| matches!(m, Message::ListeZu)), "{v:?}");
    for m in v {
        let _ = a.update(m);
    }
    esc(&mut a);
    assert!(matches!(&a.overlay, Some(Overlay::Event(f)) if f.title == "Viel getippt"), "das Formular muss bleiben");
    esc(&mut a);
    assert!(a.overlay.is_none());
}

#[test]
fn serie_zeigt_ihre_wiederholung() {
    let fx = fixture();
    let mut a = app(&fx);
    let yoga = a.data.day(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()).into_iter().find(|o| o.summary == "Yoga").cloned().unwrap();
    let _ = a.update(Message::OpenDetail(yoga.item_id.clone(), yoga.recurrence_id.clone()));
    let _ = a.update(Message::EditDetail);
    let Some(Overlay::Event(f)) = &mut a.overlay else { panic!("kein Formular") };
    assert!(f.repeat.freq != mk_ui::forms::Freq::Keine && !f.regel_neu());
    f.title = "Yoga am Abend".into();
    let _ = a.update(Message::SaveEvent);
    assert!(find_main(&a, "Nur dieser Termin"));
    let _ = a.update(Message::CloseOverlay);
    // Regel geändert: Nur für einen Termin geht das nicht
    let _ = a.update(Message::OpenDetail(yoga.item_id.clone(), yoga.recurrence_id.clone()));
    let _ = a.update(Message::EditDetail);
    if let Some(Overlay::Event(f)) = &mut a.overlay {
        f.repeat.freq = mk_ui::forms::Freq::Keine;
    }
    let _ = a.update(Message::SaveEvent);
    assert!(!find_main(&a, "Nur dieser Termin") && find_main(&a, "Alle Termine der Serie"));
    click_main(&mut a, "Alle Termine der Serie");
    assert!(a.data.day(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()).iter().any(|o| o.summary == "Yoga"));
    assert!(!a.data.day(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()).iter().any(|o| o.summary == "Yoga"));
}

#[test]
fn aufgaben_abhaken_und_schnelleingabe() {
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::SetView(View::Aufgaben));
    let zug = fx.store.tasks(TaskFilter::Open).unwrap().into_iter().find(|t| t.data.summary == "Zug buchen").unwrap();
    click_main(&mut a, Id::from(format!("check-{}", zug.item_id)));
    assert!(fx.store.item(&zug.item_id).unwrap().task().unwrap().is_done());
    let _ = a.update(Message::QuickTaskChanged("Milch kaufen".into()));
    let _ = a.update(Message::QuickTaskSubmit);
    assert!(fx.store.tasks(TaskFilter::Open).unwrap().iter().any(|t| t.data.summary == "Milch kaufen"));
    // Aufgaben-Editor
    click_main(&mut a, "Geschenke abholen");
    assert!(matches!(a.overlay, Some(Overlay::Task(_))));
    shot(&a, false, "aufgabe-editor");
    let _ = a.update(Message::Tk(mk_ui::app::TkMsg::Priority(1)));
    click_main(&mut a, "Speichern");
    let g = fx.store.tasks(TaskFilter::Open).unwrap().into_iter().find(|t| t.data.summary == "Geschenke abholen").unwrap();
    assert_eq!(g.data.priority, 1);
}

#[test]
fn einstellungen_live_und_speichern() {
    let fx = fixture();
    let mut a = app(&fx);
    click_main(&mut a, "Einstellungen");
    assert_eq!(a.page, Page::Einstellungen);
    shot(&a, false, "einstellungen");
    let _ = a.update(Message::Set(mk_ui::app::SetMsg::Num(mk_ui::app::NumKey::Schrift, 15.0)));
    assert_eq!(a.settings.darstellung.schriftgroesse, 15.0);
    click_main(&mut a, "Speichern");
    let loaded = Settings::load_from(&fx.settings_path);
    assert_eq!(loaded.darstellung.schriftgroesse, 15.0);
    // Größere Schrift: Woche bleibt lesbar
    let _ = a.update(Message::OpenPage(Page::Kalender));
    shot(&a, false, "woche-schrift15");
    // Konten-Seite
    let _ = a.update(Message::OpenPage(Page::Konten));
    shot(&a, false, "konten");
    // Kalender ausblenden über die Seitenleiste
    let _ = a.update(Message::ToggleCalendar(fx.privat.clone(), false));
    assert!(!fx.store.calendar(&fx.privat).unwrap().visible);
    assert!(!a.data.occ.iter().any(|o| o.calendar_id == fx.privat));
    let _ = (&fx.familie, &fx.arbeit);
}

#[test]
fn raster_ziehen_verschiebt_termin() {
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::SetView(View::Raster));
    let o = a.data.day(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()).into_iter().find(|o| o.summary == "Handwerker").cloned().unwrap();
    let tz = mk_core::local_tz();
    let s = o.start_utc.with_timezone(&tz).naive_local();
    let e = o.end_utc.with_timezone(&tz).naive_local();
    let hh = a.settings.fenster.stundenhoehe;
    let _ = a.update(Message::DragStart(o.item_id.clone(), None, false, false, s, e));
    let d = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    let _ = a.update(Message::DragMove(d, 10.5 * hh + 5.0));
    let _ = a.update(Message::DragMove(d, 13.5 * hh + 5.0));
    let _ = a.update(Message::DragEnd);
    let ev = fx.store.item(&o.item_id).unwrap().event().unwrap();
    assert_eq!(ev.start.to_tz(&tz).naive_local().format("%H:%M").to_string(), "13:30");
    assert_eq!(ev.end.to_tz(&tz).naive_local().format("%H:%M").to_string(), "14:30");
}

#[test]
fn startargumente() {
    let p = |a: &[&str]| mk_ui::parse_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let b = |a: &[&str]| p(a).unwrap().befehle;
    assert_eq!(b(&[]), [Remote::ShowMain]);
    assert_eq!(b(&["--popup"]), [Remote::TogglePopup]);
    assert_eq!(b(&["--popup", "--datum", "2026-12-24"]), [Remote::ShowPopup(Some("2026-12-24".into()))]);
    assert_eq!(b(&["--datum", "2026-12-24"]), [Remote::ShowDate("2026-12-24".into())]);
    assert_eq!(b(&["--date", "2026-1-5"]), [Remote::ShowDate("2026-01-05".into())]);
    assert_eq!(b(&["--neu"]), [Remote::NewEvent]);
    assert_eq!(b(&["--datum", "2026-12-24", "--neu"]), [Remote::NewEventAt("2026-12-24".into())]);
    assert_eq!(b(&["--aufgabe"]), [Remote::NewTask]);
    assert_eq!(b(&["--aufgabe", "--datum", "2026-12-24"]), [Remote::NewTaskAt("2026-12-24".into())]);
    assert_eq!(b(&["--einstellungen"]), [Remote::Settings]);
    assert_eq!(b(&["/tmp/x.ics"]), [Remote::OpenUri("/tmp/x.ics".into())]);
    assert!(p(&["--hintergrund"]).unwrap().hintergrund && b(&["--hintergrund"]).is_empty());
    for falsch in [&["--unsinn"][..], &["--datum"], &["--datum", "24.12.2026"], &["--datum", "2026-02-30"], &["--item"]] {
        assert!(p(falsch).is_err_and(|e| !e.is_empty()), "{falsch:?}");
    }
    assert_eq!(p(&["--help"]).unwrap_err(), "");
}

#[test]
fn datum_und_zeit_mit_der_maus() {
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::NewEvent(None, false));
    let _ = a.update(Message::Ev(EvMsg::Title("Mausprobe".into())));
    let f = |a: &App| match &a.overlay {
        Some(Overlay::Event(f)) => (f.start_date.clone(), f.start_time.clone(), f.end_date.clone(), f.end_time.clone()),
        _ => panic!("Editor zu"),
    };
    click_main(&mut a, Id::from("wahl-Beginn"));
    assert!(a.picker.is_some());
    shot(&a, false, "datumswahl");
    click_main(&mut a, Id::from("wahl-vor"));
    shot(&a, false, "datumswahl-januar");
    click_main(&mut a, Id::from("wahltag-2027-01-14"));
    assert!(a.picker.is_none(), "Auswahl blieb nach der Wahl offen");
    assert_eq!((f(&a).0.as_str(), f(&a).2.as_str()), ("14.01.2027", "14.01.2027"), "Ende muss mitgehen");
    click_main(&mut a, Id::from("wahl-BeginnZeit"));
    shot(&a, false, "zeitwahl");
    click_main(&mut a, Id::from("wahlstunde-16"));
    assert!(a.picker.is_some(), "nach der Stunde folgt die Minute");
    click_main(&mut a, Id::from("wahlminute-25"));
    assert!(a.picker.is_none());
    assert_eq!(f(&a).1, "16:25");
    // Tippen geht weiterhin und beide Wege vertragen sich
    let _ = a.update(Message::Ev(EvMsg::StartDate("3.2.2027".into())));
    click_main(&mut a, Id::from("wahl-Beginn"));
    click_main(&mut a, Id::from("wahltag-2027-02-05"));
    assert_eq!(f(&a).0, "05.02.2027");
    // Klick daneben schliesst nur die Auswahl, nicht den Editor
    click_main(&mut a, Id::from("wahl-Ende"));
    let msgs: Vec<Message> = {
        let mut ui = sim(&a, mk_ui::view_main::view(&a), a.main_size);
        ui.point_at(iced::Point::new(4.0, 4.0));
        ui.simulate(iced_test::simulator::click());
        ui.into_messages().collect()
    };
    for m in msgs {
        let _ = a.update(m);
    }
    assert!(a.picker.is_none() && a.overlay.is_some());
    // Esc ebenso
    click_main(&mut a, Id::from("wahl-Ende"));
    let _ = a.main_key(iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), iced::keyboard::Modifiers::default());
    assert!(a.picker.is_none() && a.overlay.is_some(), "Esc schliesst zuerst die Auswahl");
    click_main(&mut a, "Speichern");
    let g = fx.store.search("Mausprobe", 5).unwrap();
    assert_eq!(g[0].event().unwrap().start.to_tz(&mk_core::local_tz()).naive_local().to_string(), "2027-02-05 16:25:00");
}

#[test]
fn aufgabe_faellig_mit_der_maus_und_wieder_leer() {
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::NewTask(None));
    let f = |a: &App| match &a.overlay {
        Some(Overlay::Task(f)) => (f.due_date.clone(), f.due_time.clone()),
        _ => panic!("Editor zu"),
    };
    click_main(&mut a, Id::from("wahl-Faellig"));
    shot(&a, false, "aufgabe-datumswahl");
    click_main(&mut a, Id::from("wahltag-2026-12-30"));
    assert_eq!(f(&a).0, "30.12.2026");
    click_main(&mut a, Id::from("wahl-FaelligZeit"));
    click_main(&mut a, Id::from("wahlminute-30"));
    assert_eq!(f(&a).1, "09:30");
    click_main(&mut a, Id::from("wahl-FaelligZeit"));
    click_main(&mut a, "Keine Uhrzeit");
    assert_eq!(f(&a), ("30.12.2026".to_string(), String::new()));
}

#[test]
fn uebersicht_reicht_an_das_hauptfenster_weiter() {
    let fx = fixture();
    let a = app(&fx);
    let w = |m: Message| mk_ui::popup::weiterleiten(&a, &m);
    let yoga = a.data.day(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()).into_iter().find(|o| o.summary == "Yoga").cloned().unwrap();
    match w(Message::OpenDetail(yoga.item_id.clone(), yoga.recurrence_id.clone())) {
        Some(Remote::ShowOccurrence(id, start)) => assert_eq!((id, start.as_str()), (yoga.item_id.clone(), "2026-12-28T16:00:00+00:00")),
        x => panic!("{x:?}"),
    }
    assert_eq!(w(Message::ShowMain), Some(Remote::ShowMain));
    assert_eq!(w(Message::NewTask(None)), Some(Remote::NewTask));
    assert_eq!(w(Message::NewTaskAt(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(), None)), Some(Remote::NewTaskAt("2026-12-24".into())));
    assert_eq!(w(Message::NewEvent(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap().and_hms_opt(9, 0, 0), false)), Some(Remote::NewEventAt("2026-12-24T09:00".into())));
    assert_eq!(w(Message::PopupNext), None);
    // Das Hauptfenster zeigt danach genau dieses Vorkommen der Serie
    let mut h = app(&fx);
    let _ = h.update(Message::Remote(Remote::ShowOccurrence(yoga.item_id.clone(), "2026-12-28T16:00:00+00:00".into())));
    match &h.overlay {
        Some(Overlay::Detail(_)) => assert!(find_main(&h, "Yoga")),
        _ => panic!("Detail fehlt"),
    }
}

#[test]
fn klick_auf_die_leistenuhr_schliesst_und_oeffnet_nicht_wieder() {
    use mk_ui::popup::{Msg, Uebersicht};
    let fx = fixture();
    let mut u = Uebersicht::new(app(&fx));
    let _ = u.update(Msg::Remote(Remote::TogglePopup));
    let id = u.flaeche.expect("Übersicht offen");
    u.app.animationen = false; // Öffnen liest die Einstellung des Desktops neu
    let _ = u.update(Msg::Fenster(id, iced::window::Event::Unfocused));
    assert!(u.flaeche.is_none());
    // Derselbe Klick: bleibt zu. Der nächste Klick öffnet wieder.
    let _ = u.update(Msg::Remote(Remote::TogglePopup));
    assert!(u.flaeche.is_none());
    let _ = u.update(Msg::Remote(Remote::TogglePopup));
    assert!(u.flaeche.is_some());
}

#[test]
fn befehl_verwirft_keine_eingaben() {
    let fx = fixture();
    let mut a = app(&fx);
    let _ = a.update(Message::NewEvent(None, false));
    let _ = a.update(Message::Ev(EvMsg::Title("Angefangen".into())));
    for r in [Remote::NewEventAt("2026-12-30".into()), Remote::NewTask, Remote::Settings, Remote::ShowDate("2027-01-01".into())] {
        let _ = a.update(Message::Remote(r));
        assert!(matches!(&a.overlay, Some(Overlay::Event(f)) if f.title == "Angefangen"));
    }
    assert!(a.toast.is_some());
}

/// Jede Ansicht in jeder Sprache: nichts stürzt ab, keine deutschen Reste in den Reitern.
#[test]
fn alle_sprachen_zeichnen() {
    use mk_core::i18n::{Format, Sprache, mit_sprache};
    for (sprache, format, kurz, monat, agenda) in [
        (Sprache::Fr, Format::Punkt, "fr", "Mois", "Agenda"),
        (Sprache::It, Format::Punkt, "it", "Mese", "Agenda"),
        (Sprache::En, Format::Strich, "en", "Month", "Agenda"),
    ] {
        mit_sprache(sprache, format, || {
            let fx = fixture();
            let mut a = app(&fx);
            shot(&a, true, &format!("popup-{kurz}"));
            click_main(&mut a, monat);
            assert_eq!(a.view, View::Monat);
            assert!(!find_main(&a, "Monat") && !find_main(&a, "Aufgaben"));
            click_main(&mut a, agenda);
            assert_eq!(a.view, View::Agenda);
            let _ = a.update(Message::NewEvent(None, false));
            click_main(&mut a, Id::from("wahl-Beginn"));
            shot(&a, false, &format!("editor-{kurz}"));
            let _ = a.update(Message::CloseOverlay);
            let _ = a.update(Message::OpenPage(Page::Einstellungen));
            shot(&a, false, &format!("einstellungen-{kurz}"));
        });
    }
}

#[test]
fn export_fragt_vor_dem_ueberschreiben() {
    let fx = fixture();
    let mut a = app(&fx);
    let dir = tempfile::tempdir().unwrap();
    let ziel = dir.path().join("wichtig.ics");
    std::fs::write(&ziel, "nicht verlieren").unwrap();
    a.acc.io_calendar = Some(fx.familie.clone());
    a.acc.io_path = ziel.display().to_string();
    let _ = a.update(Message::Acc(AccMsg::Export));
    assert_eq!(std::fs::read_to_string(&ziel).unwrap(), "nicht verlieren");
    assert!(matches!(a.overlay, Some(Overlay::Confirm { .. })));
    // Abbrechen
    let _ = a.update(Message::CloseOverlay);
    assert_eq!(std::fs::read_to_string(&ziel).unwrap(), "nicht verlieren");
    // Bestätigen (Knopf heisst nicht „Entfernen“)
    let _ = a.update(Message::Acc(AccMsg::Export));
    click_main(&mut a, "Überschreiben");
    assert!(a.overlay.is_none());
    assert!(std::fs::read_to_string(&ziel).unwrap().contains("BEGIN:VCALENDAR"));
    // Neue Datei: ohne Rückfrage
    a.acc.io_path = dir.path().join("neu.ics").display().to_string();
    let _ = a.update(Message::Acc(AccMsg::Export));
    assert!(a.overlay.is_none());
    assert!(dir.path().join("neu.ics").exists());
    // Ohne Pfad: freier Name im Standardordner
    a.export_dir = Some(dir.path().join("dokumente"));
    a.acc.io_path.clear();
    for _ in 0..2 {
        let _ = a.update(Message::Acc(AccMsg::Export));
    }
    assert!(a.overlay.is_none());
    assert!(dir.path().join("dokumente/Familie.ics").exists() && dir.path().join("dokumente/Familie (2).ics").exists());
    // Ordner statt Datei: Meldung, keine Rückfrage
    a.acc.io_path = dir.path().display().to_string();
    let _ = a.update(Message::Acc(AccMsg::Export));
    assert!(a.overlay.is_none() && a.status.as_deref().unwrap().contains("fehlgeschlagen"));
}

#[test]
fn rueckgaengig_ueberschreibt_keine_fremde_aenderung() {
    let fx = fixture();
    let mut a = app(&fx);
    let id = fx.store.search("Zahnarzt", 1).unwrap()[0].id.clone();
    let mut d = fx.store.item(&id).unwrap().event().unwrap();
    d.summary = "Zahnarzt neu".into();
    a.overlay = Some(Overlay::Event(Box::new(mk_ui::forms::EventForm::from_data(
        d,
        Some(mk_ui::forms::EventRef { item_id: id.clone(), recurrence_id: None, recurring: false, calendar_id: fx.familie.clone() }),
        fx.familie.clone(),
        &chrono_tz::Europe::Berlin,
    ))));
    let _ = a.update(Message::SaveEvent);
    let titel = || fx.store.item(&id).unwrap().event().unwrap().summary;
    assert_eq!(titel(), "Zahnarzt neu");
    // Abgleich: hochgeladen, danach kommt eine Änderung vom Handy
    let it = fx.store.item(&id).unwrap();
    fx.store.mark_synced(&it, "/z.ics", Some("2"), None, None).unwrap();
    let _ = a.update(Message::Undo);
    assert_eq!(titel(), "Zahnarzt Dr. Keller", "nach dem Hochladen geht Rückgängig weiterhin");
    assert_eq!(fx.store.item(&id).unwrap().etag.as_deref(), Some("2"));
    let _ = a.update(Message::Redo);
    assert_eq!(titel(), "Zahnarzt neu");
    let it = fx.store.item(&id).unwrap();
    fx.store.mark_synced(&it, "/z.ics", Some("3"), None, None).unwrap();
    fx.store.upsert_remote(&fx.familie, "/z.ics", Some("4"), &it.ics.replace("Zahnarzt neu", "Vom Handy"), serde_json::Value::Null).unwrap();
    let _ = a.update(Message::Undo);
    assert_eq!(titel(), "Vom Handy");
    assert!(a.toast.as_ref().unwrap().text.contains("geändert"));
}

/// Farben des Designs aus den Einstellungen des Desktops; eine eigene Akzentfarbe des Kalenders bleibt
#[test]
fn farben_des_designs() {
    let fx = fixture();
    let mut a = app(&fx);
    let grund = a.ui().pal;
    for (id, thema) in [("indigo", ThemeMode::Hell), ("kupfer", ThemeMode::Dunkel)] {
        a.desktop.design = id;
        a.settings.darstellung.thema = thema;
        let p = a.ui().pal;
        assert_ne!(p.accent, grund.accent);
        assert_eq!(p.frame_width, 2.0);
        shot(&a, false, &format!("design-{id}"));
        shot(&a, true, &format!("design-{id}-popup"));
    }
    a.settings.darstellung.akzentfarbe = "#d06b64".into();
    assert_eq!(a.ui().pal.accent_hex(), "#d06b64");
    a.settings.darstellung.akzentfarbe = String::new();
    a.settings.darstellung.thema = ThemeMode::Hell;
    a.desktop.design = "suissetux";
    assert_eq!(a.ui().pal, grund);
}

/// Übersicht auf Glas: durchsichtig, und jede Schriftfarbe bleibt in jedem Design lesbar, was auch immer dahinter liegt
#[test]
fn uebersicht_auf_glas() {
    let fx = fixture();
    let mut a = app(&fx);
    let zahl = |c: iced::Color| u32::from_str_radix(&mk_ui::style::to_hex(c)[1..], 16).unwrap();
    for d in &designs::ALLE {
        for thema in [ThemeMode::Hell, ThemeMode::Dunkel] {
            a.desktop.design = d.id;
            a.settings.darstellung.thema = thema;
            a.glas = false;
            assert_eq!(a.ui().pal.surface1.a, 1.0);
            a.glas = true;
            let p = a.ui().pal;
            assert!((0.6..0.8).contains(&p.surface1.a));
            for hinten in [0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF] {
                let glas = designs::misch(hinten, zahl(p.surface1), p.surface1.a);
                for grund in [glas, designs::misch(glas, zahl(p.field), p.field.a), designs::misch(glas, zahl(p.bg_accent), p.bg_accent.a)] {
                    for f in [p.text, p.text2, p.muted, p.accent_text, p.danger] {
                        let k = designs::kontrast(zahl(f), grund);
                        assert!(k >= 4.5, "{} {thema:?}: {:06X} auf {grund:06X} nur {k:.2}", d.id, zahl(f));
                    }
                }
            }
        }
    }
    a.desktop.design = "suissetux";
    a.settings.darstellung.thema = ThemeMode::Hell;
    shot(&a, true, "glas-hell-popup");
    a.settings.darstellung.thema = ThemeMode::Dunkel;
    shot(&a, true, "glas-dunkel-popup");
}

/// Ein Klick auf ein freies Feld fragt genau dort nach Termin oder Aufgabe, mit Tag und Uhrzeit.
#[test]
fn klick_ins_freie_feld() {
    let fx = fixture();
    let mut a = app(&fx);
    let tag = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
    a.view = View::Monat;
    // Auch ein Tag des Nachbarmonats nimmt den Klick an
    for (id, d) in [("monat-2026-12-16", tag(12, 16)), ("monat-2026-11-30", tag(11, 30))] {
        click_main(&mut a, Id::from(id));
        assert_eq!(a.neu.map(|n| (n.tag, n.zeit)), Some((d, None)), "{id}");
        assert!(find_main(&a, "Neuer Termin") && find_main(&a, "Neue Aufgabe") && find_main(&a, "Tag öffnen"));
        shot(&a, false, if d.month() == 12 { "monat-neu" } else { "monat-neu-rand" });
        let _ = a.main_key(iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), iced::keyboard::Modifiers::empty());
        assert!(a.neu.is_none() && a.view == View::Monat, "Esc schliesst nur die Auswahl");
    }
    click_main(&mut a, Id::from("monat-2026-12-16"));
    click_main(&mut a, Id::from("neu-termin"));
    match &a.overlay {
        Some(Overlay::Event(f)) => assert_eq!((f.start_date.as_str(), f.start_time.as_str()), ("16.12.2026", "09:00")),
        _ => panic!("kein Editor"),
    }
    assert!(a.neu.is_none());
    a.overlay = None;
    click_main(&mut a, Id::from("monat-2026-12-16"));
    click_main(&mut a, Id::from("neu-aufgabe"));
    match &a.overlay {
        Some(Overlay::Task(f)) => assert_eq!((f.due_date.as_str(), f.due_time.as_str()), ("16.12.2026", "")),
        _ => panic!("keine Aufgabe"),
    }
    a.overlay = None;
    click_main(&mut a, Id::from("monat-2026-12-16"));
    click_main(&mut a, Id::from("neu-tag"));
    assert_eq!((a.view, a.anchor), (View::Tag, tag(12, 16)));
    // Stundenraster: die halbe Stunde unter der Maus
    let _ = a.update(Message::GoToDay(tag(12, 16)));
    click_main(&mut a, Id::from("stunde-2026-12-16-3"));
    assert_eq!(a.neu.and_then(|n| n.zeit).map(|z| z.format("%H:%M").to_string()).as_deref(), Some("01:30"));
    shot(&a, false, "tag-neu");
    click_main(&mut a, Id::from("neu-aufgabe"));
    match &a.overlay {
        Some(Overlay::Task(f)) => assert_eq!((f.due_date.as_str(), f.due_time.as_str()), ("16.12.2026", "01:30")),
        _ => panic!("keine Aufgabe"),
    }
    // Wochenliste
    a.overlay = None;
    a.view = View::Woche;
    click_main(&mut a, Id::from("woche-2026-12-18"));
    assert_eq!(a.neu.map(|n| n.tag), Some(tag(12, 18)));
    shot(&a, false, "woche-neu");
    // Blättern schliesst die Auswahl, ein Eintrag öffnet sich weiterhin selbst
    let _ = a.update(Message::Next);
    assert!(a.neu.is_none());
    let _ = a.update(Message::Remote(Remote::NewTaskAt("2026-12-30T14:30".into())));
    assert!(matches!(&a.overlay, Some(Overlay::Task(f)) if f.due_date == "30.12.2026" && f.due_time == "14:30"));
}

/// Übersicht: Ein Klick zeigt den Tag, das Plus in der Ecke legt dort etwas Neues an.
#[test]
fn plus_in_der_uebersicht() {
    let fx = fixture();
    let mut a = app(&fx);
    let d = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
    let groesse = Size::new(720.0, 780.0);
    let mitte = {
        let mut ui = sim(&a, mk_ui::view_popup::view(&a), groesse);
        ui.find(iced_test::selector::id(Id::from("tag-2026-12-16"))).unwrap().visible_bounds().unwrap()
    };
    let klick = |a: &mut App, p: iced::Point| {
        let m: Vec<Message> = {
            let mut ui = sim(a, mk_ui::view_popup::view(a), groesse);
            ui.point_at(p);
            let _ = ui.simulate(iced_test::simulator::click());
            ui.into_messages().collect()
        };
        for m in m {
            let _ = a.update(m);
        }
    };
    klick(&mut a, mitte.center());
    assert!(a.popup_selected == d && a.neu.is_none());
    klick(&mut a, iced::Point::new(mitte.x + mitte.width - 12.0, mitte.y + 12.0));
    assert_eq!(a.neu.map(|n| n.tag), Some(d));
    shot(&a, true, "popup-neu");
    // Aus Glas: die Umrandung des Designs bleibt, dazu die Lichtkante wie im Startmenü
    a.neu = None;
    a.glas = true;
    for (design, dick) in [("suissetux", 1.0), ("indigo", 2.0)] {
        a.desktop.design = design;
        let p = a.ui().pal;
        assert!(p.frame_width == dick && p.licht.is_some() && p.frame == a.ui_deckend().pal.frame, "{design}");
        shot(&a, true, &format!("popup-glas-{design}"));
    }
}
