// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Tests für lokale Kalender (vdir), komplett in einem temporären Ordner.

use std::os::unix::fs::PermissionsExt;

use mk_core::ical;
use mk_core::model::{self, ItemKind};
use mk_core::store::{Account, AccountKind, Store};
use mk_sync::vdir;
use serde_json::json;

fn ics(uid: &str, summary: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//khal//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261220T100000Z\r\nDTSTART:20261228T090000Z\r\nDTEND:20261228T100000Z\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
}

fn setup() -> (tempfile::TempDir, Store, Account) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let root = dir.path().join("lokal");
    let acc = store.add_account(AccountKind::Local, "Lokal", json!({"path": root.to_string_lossy()})).unwrap();
    (dir, store, acc)
}

fn mode(p: &std::path::Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[tokio::test]
async fn create_write_and_read_back() {
    let (tmp, store, acc) = setup();
    let cal = vdir::create_calendar(&store, &acc, "Privat & Familie", "#3794AC").unwrap();
    let root = tmp.path().join("lokal");
    let dir = root.join(&cal.remote_id);
    assert_eq!(cal.remote_id, "privat-familie");
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(std::fs::read_to_string(dir.join("displayname")).unwrap(), "Privat & Familie");
    assert_eq!(std::fs::read_to_string(dir.join("color")).unwrap(), "#3794ac");
    assert_eq!(mode(&dir.join("color")), 0o600);

    let c = ical::parse_calendar(&ics("termin-1@suicalendar", "Arzt")).unwrap();
    let it = store.save_local(&cal.id, None, &c, None).unwrap();
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.uploaded, 1);
    let f = dir.join("termin-1@suicalendar.ics");
    assert!(f.exists());
    assert_eq!(mode(&f), 0o600);
    let it = store.item(&it.id).unwrap();
    assert!(!it.dirty);
    assert_eq!(it.remote_id.as_deref(), Some("termin-1@suicalendar.ics"));

    // Zweiter Lauf: nichts zu tun
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!((rep.uploaded, rep.downloaded, rep.deleted_local), (0, 0, 0));

    // Ändern und löschen
    let mut c = it.calendar().unwrap();
    model::master_mut(&mut c, ItemKind::Event).unwrap().set_text("SUMMARY", "Arzt (neu)");
    store.save_local(&cal.id, Some(&it.id), &c, None).unwrap();
    vdir::sync_account(&store, &acc).await.unwrap();
    assert!(std::fs::read_to_string(&f).unwrap().contains("Arzt (neu)"));
    store.delete_local(&it.id).unwrap();
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!(rep.deleted_remote, 1);
    assert!(!f.exists());
    assert!(store.item(&it.id).is_err());
}

#[tokio::test]
async fn external_changes_are_picked_up() {
    let (tmp, store, acc) = setup();
    let root = tmp.path().join("lokal");
    // Kalender, den khal/vdirsyncer angelegt hat
    let dir = root.join("arbeit");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("displayname"), "Arbeit\n").unwrap();
    std::fs::write(dir.join("color"), "#FF2968FF\n").unwrap();
    std::fs::write(dir.join("a.ics"), ics("a", "Meeting")).unwrap();
    std::fs::write(dir.join("b.ics"), ics("b", "Review")).unwrap();
    std::fs::write(dir.join("kaputt.ics"), "das ist kein kalender").unwrap();
    std::fs::write(dir.join("notiz.txt"), "ignorieren").unwrap();

    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!(rep.downloaded, 2);
    assert_eq!(rep.errors.len(), 1, "{:?}", rep.errors);
    assert!(rep.errors[0].contains("kaputt.ics"));
    let cals = store.calendars_of(&acc.id).unwrap();
    assert_eq!(cals.len(), 1);
    assert_eq!(cals[0].name, "Arbeit");
    assert_eq!(cals[0].color, "#ff2968");
    let cid = cals[0].id.clone();

    // Von außen ändern, löschen, neu anlegen
    std::fs::write(dir.join("a.ics"), ics("a", "Meeting verschoben auf morgen")).unwrap();
    std::fs::remove_file(dir.join("b.ics")).unwrap();
    std::fs::write(dir.join("c.ics"), ics("c", "Neu von khal")).unwrap();
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!(rep.downloaded, 2);
    assert_eq!(rep.deleted_local, 1);
    assert_eq!(store.item_by_remote(&cid, "a.ics").unwrap().unwrap().event().unwrap().summary, "Meeting verschoben auf morgen");
    assert!(store.item_by_remote(&cid, "b.ics").unwrap().is_none());
    assert!(store.item_by_remote(&cid, "c.ics").unwrap().is_some());

    // Ganzer Ordner weg → Kalender weg
    std::fs::remove_dir_all(&dir).unwrap();
    vdir::sync_account(&store, &acc).await.unwrap();
    assert!(store.calendars_of(&acc.id).unwrap().is_empty());
}

#[tokio::test]
async fn path_traversal_uid_stays_inside() {
    let (tmp, store, acc) = setup();
    let cal = vdir::create_calendar(&store, &acc, "Test", "#000000").unwrap();
    for uid in ["../../boese", "/etc/passwd", "a/b", ".versteckt", "x\\y"] {
        let c = ical::parse_calendar(&ics(uid, "Angriff")).unwrap();
        store.save_local(&cal.id, None, &c, None).unwrap();
    }
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.uploaded, 5);
    let dir = tmp.path().join("lokal").join(&cal.remote_id);
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".ics")).collect();
    assert_eq!(names.len(), 5);
    for n in &names {
        assert!(!n.contains("..") && !n.starts_with('.') && !n.contains('\\'), "{n}");
    }
    assert!(!tmp.path().join("boese.ics").exists());
    assert!(!tmp.path().join("lokal").join("boese.ics").exists());
    // UIDs bleiben trotz anderem Dateinamen erhalten
    let uids: Vec<String> = store.items_of(&cal.id).unwrap().into_iter().map(|i| i.uid).collect();
    assert!(uids.contains(&"../../boese".to_string()));
}

#[tokio::test]
async fn symlinks_are_not_followed() {
    let (tmp, store, acc) = setup();
    let cal = vdir::create_calendar(&store, &acc, "Test", "#000000").unwrap();
    let secret = tmp.path().join("geheim.ics");
    std::fs::write(&secret, ics("geheim", "Geheim")).unwrap();
    let dir = tmp.path().join("lokal").join(&cal.remote_id);
    std::os::unix::fs::symlink(&secret, dir.join("link.ics")).unwrap();
    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!(rep.downloaded, 0);
    assert!(store.items_of(&cal.id).unwrap().is_empty());
}

#[tokio::test]
async fn conflict_with_external_edit_keeps_both() {
    let (tmp, store, acc) = setup();
    let cal = vdir::create_calendar(&store, &acc, "Test", "#000000").unwrap();
    let dir = tmp.path().join("lokal").join(&cal.remote_id);
    let c = ical::parse_calendar(&ics("k1", "Original")).unwrap();
    let it = store.save_local(&cal.id, None, &c, None).unwrap();
    vdir::sync_account(&store, &acc).await.unwrap();

    // Gleichzeitig: lokal in der App und von außen geändert
    let mut c = store.item(&it.id).unwrap().calendar().unwrap();
    model::master_mut(&mut c, ItemKind::Event).unwrap().set_text("SUMMARY", "In der App geändert");
    store.save_local(&cal.id, Some(&it.id), &c, None).unwrap();
    std::fs::write(dir.join("k1.ics"), ics("k1", "Mit khal geändert")).unwrap();

    let rep = vdir::sync_account(&store, &acc).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(rep.conflicts, 1);
    assert_eq!(store.item(&it.id).unwrap().event().unwrap().summary, "Mit khal geändert");
    let items = store.items_of(&cal.id).unwrap();
    assert_eq!(items.len(), 2);
    let copy = items.iter().find(|i| i.id != it.id).unwrap();
    assert!(copy.event().unwrap().summary.contains("In der App geändert"));
    assert!(!copy.dirty, "Konfliktkopie wird im selben Lauf geschrieben");
    assert!(dir.join(copy.remote_id.as_deref().unwrap()).exists());
}

#[tokio::test]
async fn update_and_delete_calendar() {
    let (tmp, store, acc) = setup();
    let mut cal = vdir::create_calendar(&store, &acc, "Alt", "#000000").unwrap();
    cal.name = "Neu".into();
    cal.color = "#b6469d".into();
    vdir::update_calendar(&acc, &cal).unwrap();
    let dir = tmp.path().join("lokal").join(&cal.remote_id);
    assert_eq!(std::fs::read_to_string(dir.join("displayname")).unwrap(), "Neu");
    vdir::sync_account(&store, &acc).await.unwrap();
    assert_eq!(store.calendar(&cal.id).unwrap().name, "Neu");
    vdir::delete_calendar(&store, &acc, &cal).unwrap();
    assert!(!dir.exists());
    assert!(store.calendar(&cal.id).is_err());
}

// ------------------------------------------------------------------ Kein Datenverlust

fn termin(store: &Store, cal: &str, uid: &str, titel: &str) -> String {
    store.save_local(cal, None, &ical::parse_calendar(&ics(uid, titel)).unwrap(), None).unwrap().id
}

fn umbenennen(store: &Store, id: &str, titel: &str) {
    let it = store.item(id).unwrap();
    let mut c = it.calendar().unwrap();
    model::master_mut(&mut c, ItemKind::Event).unwrap().set_text("SUMMARY", titel);
    store.save_local(&it.calendar_id, Some(id), &c, None).unwrap();
}

#[tokio::test]
async fn verschwundener_ordner_verwirft_keine_ungespeicherten_aenderungen() {
    let (tmp, store, acc) = setup();
    let a = vdir::create_calendar(&store, &acc, "A", "#000000").unwrap();
    vdir::create_calendar(&store, &acc, "B", "#000000").unwrap();
    let alt = termin(&store, &a.id, "alt", "Unverändert");
    let neu = termin(&store, &a.id, "neu", "Vorher");
    vdir::sync_account(&store, &acc).await.unwrap();
    umbenennen(&store, &neu, "Nur in der App");
    let dir = tmp.path().join("lokal").join(&a.remote_id);
    std::fs::remove_dir_all(&dir).unwrap();

    let rep = vdir::sync_account(&store, &store.account(&acc.id).unwrap()).await.unwrap();
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(store.item(&neu).unwrap().event().unwrap().summary, "Nur in der App");
    assert!(!store.item(&neu).unwrap().dirty);
    assert!(std::fs::read_to_string(dir.join("neu.ics")).unwrap().contains("Nur in der App"), "Ordner wird dafür neu angelegt");
    assert_eq!(std::fs::read_to_string(dir.join("displayname")).unwrap(), "A");
    assert!(store.item(&alt).is_err(), "bewusst entfernte, unveränderte Datei bleibt entfernt");
}

#[tokio::test]
async fn fehlender_oder_ausgetauschter_wurzelordner_loescht_nichts() {
    let (tmp, store, acc) = setup();
    let a = vdir::create_calendar(&store, &acc, "A", "#000000").unwrap();
    let id = termin(&store, &a.id, "t", "Termin");
    vdir::sync_account(&store, &acc).await.unwrap();
    let root = tmp.path().join("lokal");
    let weg = tmp.path().join("ausgehaengt");
    std::fs::rename(&root, &weg).unwrap();
    // zweimal, denn der erste Lauf legt einen leeren Wurzelordner an
    for _ in 0..2 {
        let rep = vdir::sync_account(&store, &store.account(&acc.id).unwrap()).await.unwrap();
        assert!(store.item(&id).is_ok(), "z. B. nicht eingehängtes Laufwerk");
        assert_eq!(rep.errors.len(), 1, "{:?}", rep.errors);
    }
    // Wieder eingehängt: alles wie vorher
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::rename(&weg, &root).unwrap();
    let rep = vdir::sync_account(&store, &store.account(&acc.id).unwrap()).await.unwrap();
    assert_eq!(rep, Default::default());
    assert!(store.item(&id).is_ok());
}
