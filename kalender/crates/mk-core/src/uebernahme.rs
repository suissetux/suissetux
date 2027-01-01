// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einmalige Übernahme der Daten aus Mint-Kalender.
//!
//! Alles wird KOPIERT. Das Original wird weder geändert noch gelöscht; auch SQLite öffnet nur die
//! Kopie, denn schon das Öffnen könnte neben dem Original Dateien anlegen oder zusammenführen.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::paths;

const ALT: &str = "mint-kalender";
/// Akzentfarbe, die Mint-Kalender von sich aus gesetzt hat
const ALTER_AKZENT: &str = "#43a047";

#[derive(Debug, Clone)]
pub struct Orte {
    pub alt_daten: PathBuf,
    pub alt_konfig: PathBuf,
    pub neu_daten: PathBuf,
    pub neu_konfig: PathBuf,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ergebnis {
    pub daten: bool,
    pub einstellungen: bool,
}

/// Vor dem ersten Öffnen der Datenbank aufrufen (Oberfläche, Übersicht und Dienst).
pub fn beim_start() -> Result<Ergebnis> {
    let o = Orte {
        alt_daten: paths::xdg("XDG_DATA_HOME", ".local/share").join(ALT),
        alt_konfig: paths::xdg("XDG_CONFIG_HOME", ".config").join(ALT),
        neu_daten: paths::data_dir(),
        neu_konfig: paths::config_dir(),
    };
    let e = uebernehmen(&o)?;
    if e.daten {
        tracing::info!("Daten von Mint-Kalender übernommen, Original unverändert");
    }
    Ok(e)
}

fn noetig(o: &Orte) -> (bool, bool) {
    let daten = !o.neu_daten.join("kalender.db").exists() && o.alt_daten.join("kalender.db").is_file();
    let konfig = !o.neu_konfig.join("einstellungen.toml").exists() && o.alt_konfig.join("einstellungen.toml").is_file();
    (daten, konfig)
}

pub fn uebernehmen(o: &Orte) -> Result<Ergebnis> {
    if noetig(o) == (false, false) {
        return Ok(Ergebnis::default());
    }
    paths::ensure_private_dir(&o.neu_daten)?;
    // Oberfläche und Dienst können gleichzeitig starten: nur einer übernimmt, der andere wartet.
    let sperre = fs::OpenOptions::new().create(true).truncate(false).write(true).open(o.neu_daten.join(".uebernahme.sperre"))?;
    sperre.lock()?;
    let (daten, konfig) = noetig(o);
    let mut e = Ergebnis::default();
    if konfig {
        einstellungen(o)?;
        e.einstellungen = true;
    }
    if daten {
        datenbank(o)?;
        e.daten = true;
    }
    Ok(e)
}

/// Einstellungen kopieren. Was Mint-Kalender als Standard gesetzt hat, folgt künftig SuisseTux.
fn einstellungen(o: &Orte) -> Result<()> {
    let text = fs::read_to_string(o.alt_konfig.join("einstellungen.toml"))?;
    let Ok(mut t) = toml::from_str::<toml::Table>(&text) else {
        tracing::warn!("Einstellungen von Mint-Kalender sind beschädigt und werden nicht übernommen");
        return Ok(());
    };
    if let Some(d) = t.get_mut("darstellung").and_then(|d| d.as_table_mut())
        && d.get("akzentfarbe").and_then(|a| a.as_str()).is_some_and(|a| a.eq_ignore_ascii_case(ALTER_AKZENT))
    {
        d.insert("akzentfarbe".into(), "".into());
    }
    if let Some(p) = t.get_mut("popup").and_then(|p| p.as_table_mut()) {
        for k in ["x", "y", "schliessen_bei_fokusverlust"] {
            p.remove(k);
        }
    }
    paths::ensure_private_dir(&o.neu_konfig)?;
    paths::write_private(&o.neu_konfig.join("einstellungen.toml"), toml::to_string_pretty(&t)?.as_bytes())
}

type Stand = Vec<Option<(u64, SystemTime)>>;

fn stand(quellen: &[PathBuf]) -> Stand {
    quellen.iter().map(|p| fs::metadata(p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)))).collect()
}

fn datenbank(o: &Orte) -> Result<()> {
    let arbeit = o.neu_daten.join(".uebernahme");
    if arbeit.exists() {
        fs::remove_dir_all(&arbeit)?; // Rest eines abgebrochenen eigenen Versuchs
    }
    paths::ensure_private_dir(&arbeit)?;
    let ziel = arbeit.join("kalender.db");
    let quellen = [o.alt_daten.join("kalender.db"), o.alt_daten.join("kalender.db-wal")];
    let mut fertig = false;
    for _ in 0..20 {
        // Schreibt Mint-Kalender gerade, passen Datei und Protokoll nicht zusammen → nochmals.
        let vorher = stand(&quellen);
        fs::copy(&quellen[0], &ziel)?;
        let wal = arbeit.join("kalender.db-wal");
        let _ = fs::remove_file(&wal);
        if vorher[1].is_some() {
            match fs::copy(&quellen[1], &wal) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                r => drop(r?),
            }
        }
        if stand(&quellen) == vorher && pruefen(&ziel)? {
            fertig = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = fs::remove_file(arbeit.join("kalender.db-shm"));
    }
    if !fertig {
        bail!(crate::i18n::Tx::CopyDamaged.s());
    }
    let alt_lokal = o.alt_daten.join("lokal");
    let neu_lokal = o.neu_daten.join("lokal");
    if alt_lokal.is_dir() && !neu_lokal.exists() {
        let t = arbeit.join("lokal");
        ordner(&alt_lokal, &t, 0)?;
        fs::rename(&t, &neu_lokal)?;
    }
    anpassen(&ziel, &alt_lokal, &neu_lokal)?;
    paths::restrict_file(&ziel)?;
    // Letzter Schritt: erst jetzt gilt die Übernahme als erledigt.
    fs::rename(&ziel, o.neu_daten.join("kalender.db"))?;
    let _ = fs::remove_dir_all(&arbeit);
    Ok(())
}

/// Protokoll in die Kopie einarbeiten und prüfen.
fn pruefen(db: &Path) -> Result<bool> {
    let c = Connection::open(db)?;
    let ok = c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)).is_ok_and(|s| s == "ok");
    if ok {
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        c.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()))?;
    }
    drop(c);
    Ok(ok)
}

/// Nur gewöhnliche Dateien und Ordner; Verknüpfungen könnten aus dem Ordner hinausführen.
fn ordner(von: &Path, nach: &Path, tiefe: u32) -> Result<()> {
    paths::ensure_private_dir(nach)?;
    for e in fs::read_dir(von)? {
        let e = e?;
        let art = e.file_type()?;
        let ziel = nach.join(e.file_name());
        if art.is_dir() && tiefe < 8 {
            ordner(&e.path(), &ziel, tiefe + 1)?;
        } else if art.is_file() {
            fs::copy(e.path(), &ziel).with_context(|| ziel.display().to_string())?;
            paths::restrict_file(&ziel)?;
        } else {
            tracing::warn!("Nicht übernommen: {}", e.path().display());
        }
    }
    Ok(())
}

/// Pfade der Kopie auf den neuen Ordner umstellen und die Konten als übernommen kennzeichnen.
fn anpassen(db: &Path, alt: &Path, neu: &Path) -> Result<()> {
    let mut c = Connection::open(db)?;
    let tx = c.transaction()?;
    let konten: Vec<(String, String, String, String)> = tx
        .prepare("SELECT id, kind, config, state FROM accounts")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, art, config, state) in konten {
        let mut k: Value = serde_json::from_str(&config).unwrap_or(Value::Null);
        let mut s: Value = serde_json::from_str(&state).unwrap_or(Value::Null);
        if !k.is_object() {
            k = json!({});
        }
        if art == "local"
            && let Some(p) = k.get("path").and_then(Value::as_str).map(PathBuf::from)
            && let Ok(rest) = p.strip_prefix(alt)
        {
            k["path"] = json!(if rest.as_os_str().is_empty() { neu.to_path_buf() } else { neu.join(rest) });
            // Kennung des alten Ordners gilt für die Kopie nicht
            if let Some(m) = s.as_object_mut() {
                m.remove("root_id");
            }
        }
        // Mint-Kalender nutzt dieselben Zugänge vielleicht weiter: beim Entfernen hier nicht widerrufen.
        k["uebernommen"] = json!(true);
        tx.execute("UPDATE accounts SET config=?2, state=?3 WHERE id=?1", (id, k.to_string(), s.to_string()))?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EventData;
    use crate::store::{AccountKind, Calendar, Store, TaskFilter};
    use std::collections::BTreeMap;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    /// Inhalt, Zeiten, Rechte und Inode aller Dateien
    fn abbild(d: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime, u32, u64)> {
        let mut m = BTreeMap::new();
        let mut offen = vec![d.to_path_buf()];
        while let Some(p) = offen.pop() {
            for e in fs::read_dir(&p).unwrap() {
                let e = e.unwrap().path();
                let md = fs::symlink_metadata(&e).unwrap();
                let inhalt = if md.is_file() { fs::read(&e).unwrap() } else { Vec::new() };
                m.insert(e.clone(), (inhalt, md.modified().unwrap(), md.permissions().mode(), md.ino()));
                if md.is_dir() {
                    offen.push(e);
                }
            }
        }
        m
    }

    fn orte(w: &Path) -> Orte {
        Orte { alt_daten: w.join("share/mint-kalender"), alt_konfig: w.join("config/mint-kalender"), neu_daten: w.join("share/suicalendar"), neu_konfig: w.join("config/suicalendar") }
    }

    /// Legt alte Daten an. Rückgabe: noch offene Datenbank, damit das WAL-Protokoll gefüllt bleibt.
    fn alte_daten(o: &Orte) -> Store {
        let s = Store::open(&o.alt_daten.join("kalender.db")).unwrap();
        let lokal = o.alt_daten.join("lokal");
        let l = s.add_account(AccountKind::Local, "Auf diesem Computer", json!({"path": lokal.to_string_lossy()})).unwrap();
        s.add_account(AccountKind::CalDav, "Cloud", json!({"url": "https://cloud.example.org", "server": "nextcloud"})).unwrap();
        let k = s.upsert_calendar(&Calendar::new(&l.id, "privat", "Privat", "#7f77dd")).unwrap();
        let t = |h| crate::ical::IcalTime::Utc(chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 12, 24, h, 0, 0).unwrap());
        crate::edit::create_event(&s, &k.id, &EventData::new("Heiligabend", t(17), t(18))).unwrap();
        fs::create_dir_all(lokal.join("privat")).unwrap();
        fs::write(lokal.join("privat/a.ics"), "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", lokal.join("privat/link.ics")).unwrap();
        fs::create_dir_all(&o.alt_konfig).unwrap();
        fs::write(o.alt_konfig.join("einstellungen.toml"), "[darstellung]\nakzentfarbe = \"#43a047\"\nschriftgroesse = 17.0\n[popup]\nx = 5\ny = 6\nkachelhoehe = 100.0\n[kalender]\nfeiertage = \"CH-ZH\"\n").unwrap();
        s
    }

    #[test]
    fn kopiert_und_laesst_das_original_unveraendert() {
        let w = tempfile::tempdir().unwrap();
        let o = orte(w.path());
        let offen = alte_daten(&o);
        assert!(fs::metadata(o.alt_daten.join("kalender.db-wal")).unwrap().len() > 0, "Prüfung braucht ein gefülltes Protokoll");
        let (d, k) = (abbild(&o.alt_daten), abbild(&o.alt_konfig));
        assert_eq!(uebernehmen(&o).unwrap(), Ergebnis { daten: true, einstellungen: true });
        assert_eq!(abbild(&o.alt_daten), d, "Original der Daten verändert");
        assert_eq!(abbild(&o.alt_konfig), k, "Original der Einstellungen verändert");
        drop(offen);

        let neu = Store::open(&o.neu_daten.join("kalender.db")).unwrap();
        let konten = neu.accounts().unwrap();
        assert_eq!(konten.len(), 2);
        let lokal = konten.iter().find(|a| a.kind == AccountKind::Local).unwrap();
        assert_eq!(lokal.config["path"], json!(o.neu_daten.join("lokal").to_string_lossy()));
        assert!(konten.iter().all(|a| a.config["uebernommen"] == json!(true)));
        assert_eq!(neu.search("Heiligabend", 10).unwrap().len(), 1);
        assert!(neu.tasks(TaskFilter::Open).unwrap().is_empty());
        assert!(o.neu_daten.join("lokal/privat/a.ics").is_file());
        assert!(!o.neu_daten.join("lokal/privat/link.ics").exists());
        assert!(!o.neu_daten.join(".uebernahme").exists());
        assert_eq!(fs::metadata(o.neu_daten.join("kalender.db")).unwrap().permissions().mode() & 0o777, 0o600);
        let s = crate::settings::Settings::load_from(&o.neu_konfig.join("einstellungen.toml"));
        assert_eq!((s.darstellung.akzentfarbe.as_str(), s.darstellung.schriftgroesse, s.popup.kachelhoehe, s.kalender.feiertage.as_str()), ("", 17.0, 100.0, "CH-ZH"));
    }

    #[test]
    fn nur_einmal_und_nie_ueber_eigene_daten() {
        let w = tempfile::tempdir().unwrap();
        let o = orte(w.path());
        assert_eq!(uebernehmen(&o).unwrap(), Ergebnis::default());
        assert!(!o.neu_daten.exists(), "ohne alte Daten nichts anlegen");
        drop(alte_daten(&o));
        // Schon eigene Daten: nichts überschreiben
        drop(Store::open(&o.neu_daten.join("kalender.db")).unwrap());
        assert_eq!(uebernehmen(&o).unwrap(), Ergebnis { daten: false, einstellungen: true });
        assert!(Store::open(&o.neu_daten.join("kalender.db")).unwrap().accounts().unwrap().is_empty());
        assert_eq!(uebernehmen(&o).unwrap(), Ergebnis::default());
    }

    #[test]
    fn beschaedigte_datenbank_wird_nicht_uebernommen() {
        let w = tempfile::tempdir().unwrap();
        let o = orte(w.path());
        fs::create_dir_all(&o.alt_daten).unwrap();
        fs::write(o.alt_daten.join("kalender.db"), vec![7u8; 9000]).unwrap();
        let vorher = abbild(&o.alt_daten);
        assert!(uebernehmen(&o).is_err());
        assert!(!o.neu_daten.join("kalender.db").exists());
        assert_eq!(abbild(&o.alt_daten), vorher);
    }

    #[test]
    fn gleichzeitige_starts() {
        let w = tempfile::tempdir().unwrap();
        let o = orte(w.path());
        drop(alte_daten(&o));
        let v: Vec<_> = (0..4).map(|_| { let o = o.clone(); std::thread::spawn(move || uebernehmen(&o).unwrap()) }).collect();
        let n = v.into_iter().map(|t| t.join().unwrap()).filter(|e| e.daten).count();
        assert_eq!(n, 1);
    }
}
