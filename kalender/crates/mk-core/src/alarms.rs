// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Berechnung fälliger Erinnerungen für Termine und Aufgaben.
//!
//! Der Hintergrunddienst fragt regelmäßig [`due`] ab. Jede Erinnerung hat einen
//! eindeutigen Schlüssel; über [`crate::store::AlarmState`] wird sichergestellt, dass sie
//! genau einmal erscheint (auch nach Sync oder Neustart), Schlummern überlebt Neustarts.

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveTime, Utc};

use crate::ical::IcalTime;
use crate::model::{AlarmTrigger, ItemKind};
use crate::settings::Settings;
use crate::store::{AlarmState, Occurrence, Store, TaskFilter};

#[derive(Debug, Clone, PartialEq)]
pub struct PendingAlarm {
    /// Eindeutiger Schlüssel: Eintrag + Vorkommen + Erinnerung
    pub key: String,
    pub item_id: String,
    pub kind: ItemKind,
    pub title: String,
    pub location: String,
    pub url: String,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub all_day: bool,
    /// Wann die Erinnerung fällig ist (bzw. war)
    pub at: DateTime<Utc>,
    pub color: String,
    /// true = vom Benutzer geschlummert
    pub snoozed: bool,
}

/// Alle Erinnerungen, die zwischen `since` und `now` fällig geworden sind und noch nicht
/// angezeigt bzw. bestätigt wurden – inklusive abgelaufener Schlummerzeiten.
pub fn due(store: &Store, settings: &Settings, since: DateTime<Utc>, now: DateTime<Utc>) -> anyhow::Result<Vec<PendingAlarm>> {
    if !settings.erinnerungen.aktiv {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for a in candidates(store, settings, since, now)? {
        match store.alarm_state(&a.key)? {
            Some(st) if st.dismissed => continue,
            Some(AlarmState { snoozed_until: Some(until), .. }) => {
                if until <= now {
                    out.push(PendingAlarm { at: until, snoozed: true, ..a });
                }
            }
            Some(AlarmState { fired_at: Some(_), .. }) => continue,
            _ => {
                if a.at <= now && a.at >= since {
                    out.push(a);
                }
            }
        }
    }
    // Geschlummerte Erinnerungen, deren ursprünglicher Zeitpunkt vor `since` lag.
    for st in store.snoozed_due(now)? {
        if out.iter().any(|a| a.key == st.key) {
            continue;
        }
        let occ_ts: Option<i64> = st.key.split('|').nth(1).and_then(|v| v.parse().ok());
        let Some(occ) = occ_ts.and_then(|t| DateTime::<Utc>::from_timestamp(t, 0)) else { continue };
        let found = candidates(store, settings, occ - Duration::days(30), occ + Duration::days(1))?.into_iter().find(|a| a.key == st.key);
        if let Some(a) = found {
            out.push(PendingAlarm { at: st.snoozed_until.unwrap_or(now), snoozed: true, ..a });
        }
    }
    out.sort_by_key(|a| a.at);
    Ok(out)
}

/// Nächster Zeitpunkt, zu dem eine Erinnerung fällig wird (für den Zeitplan des Dienstes).
pub fn next_at(store: &Store, settings: &Settings, now: DateTime<Utc>, horizon: Duration) -> anyhow::Result<Option<DateTime<Utc>>> {
    let mut best: Option<DateTime<Utc>> = None;
    for a in candidates(store, settings, now, now + horizon)? {
        let at = match store.alarm_state(&a.key)? {
            Some(st) if st.dismissed => continue,
            Some(AlarmState { snoozed_until: Some(u), .. }) => u,
            Some(AlarmState { fired_at: Some(_), .. }) => continue,
            _ => a.at,
        };
        if at > now {
            best = Some(best.map_or(at, |b: DateTime<Utc>| b.min(at)));
        }
    }
    Ok(best)
}

/// Alle Erinnerungszeitpunkte im Fenster [from, to] (unabhängig vom Zustand).
pub fn candidates(store: &Store, settings: &Settings, from: DateTime<Utc>, to: DateTime<Utc>) -> anyhow::Result<Vec<PendingAlarm>> {
    let tz = settings.timezone();
    let r = &settings.erinnerungen;
    let mut out = Vec::new();
    // Termine: Erinnerungen liegen bis zu einigen Tagen vor Beginn – Fenster großzügig erweitern.
    let occ = store.occurrences(from - Duration::days(1), to + Duration::days(15), false)?;
    let mut own: HashMap<String, Vec<String>> = HashMap::new();
    for o in occ {
        if o.status == "CANCELLED" {
            continue;
        }
        if !r.bei_abgelehnten && declined(store, &o, own.entry(o.calendar_id.clone()).or_insert_with(|| own_addresses(store, &o.calendar_id))) {
            continue;
        }
        let mut triggers: Vec<(usize, DateTime<Utc>)> = Vec::new();
        for (i, a) in o.alarms.iter().enumerate() {
            if !a.action.eq_ignore_ascii_case("DISPLAY") && !a.action.eq_ignore_ascii_case("AUDIO") && !a.action.eq_ignore_ascii_case("EMAIL") {
                continue;
            }
            let at = match &a.trigger {
                AlarmTrigger::Absolute(u) => *u,
                AlarmTrigger::Relative { offset_secs, related_end } => {
                    let base = if *related_end { o.end_utc } else { o.start_utc };
                    base + Duration::seconds(*offset_secs)
                }
            };
            triggers.push((i, at));
        }
        if o.alarms.is_empty() {
            // Standard-Erinnerung der App für Termine ohne eigene Erinnerung.
            if o.all_day {
                if let Some(h) = r.ganztags_vortag_stunde {
                    let day = o.start.date(&tz) - Duration::days(1);
                    let at = crate::ical::local_to_utc(&tz, day.and_time(NaiveTime::from_hms_opt(h as u32, 0, 0).unwrap()));
                    triggers.push((99, at));
                }
            } else if let Some(m) = r.standard_termin_min {
                triggers.push((99, o.start_utc - Duration::minutes(m)));
            }
        }
        let occ_key = o.recurrence_id.as_ref().map(|r| r.to_utc(&tz).timestamp()).unwrap_or(o.start_utc.timestamp());
        for (i, at) in triggers {
            if at < from - Duration::days(14) || at > to {
                continue;
            }
            out.push(PendingAlarm {
                key: format!("{}|{}|{}", o.item_id, occ_key, i),
                item_id: o.item_id.clone(),
                kind: ItemKind::Event,
                title: o.summary.clone(),
                location: o.location.clone(),
                url: o.url.clone(),
                start: Some(o.start_utc),
                end: Some(o.end_utc),
                all_day: o.all_day,
                at,
                color: o.color.clone(),
                snoozed: false,
            });
        }
    }
    // Aufgaben: eigene Erinnerungen oder Fälligkeit.
    for t in store.tasks(TaskFilter::Open)? {
        let d = &t.data;
        if d.status == "CANCELLED" {
            continue;
        }
        let due_utc = d.due.as_ref().map(|due| match due {
            IcalTime::Date(day) => crate::ical::local_to_utc(&tz, day.and_time(NaiveTime::from_hms_opt(r.aufgaben_stunde as u32, 0, 0).unwrap())),
            other => other.to_utc(&tz),
        });
        let start_utc = d.start.as_ref().map(|s| s.to_utc(&tz));
        let mut triggers: Vec<(usize, DateTime<Utc>)> = Vec::new();
        for (i, a) in d.alarms.iter().enumerate() {
            let at = match &a.trigger {
                AlarmTrigger::Absolute(u) => Some(*u),
                AlarmTrigger::Relative { offset_secs, related_end } => {
                    // RFC 5545: bei VTODO bezieht sich RELATED=END auf DUE.
                    let base = if *related_end { due_utc } else { start_utc.or(due_utc) };
                    base.map(|b| b + Duration::seconds(*offset_secs))
                }
            };
            if let Some(at) = at {
                triggers.push((i, at));
            }
        }
        if d.alarms.is_empty() {
            if let Some(at) = due_utc {
                triggers.push((99, at));
            }
        }
        for (i, at) in triggers {
            if at < from - Duration::days(14) || at > to {
                continue;
            }
            out.push(PendingAlarm {
                key: format!("{}|{}|{}", t.item_id, due_utc.map(|d| d.timestamp()).unwrap_or(0), i),
                item_id: t.item_id.clone(),
                kind: ItemKind::Task,
                title: d.summary.clone(),
                location: d.location.clone(),
                url: d.url.clone(),
                start: due_utc,
                end: due_utc,
                all_day: d.due.as_ref().is_some_and(|x| x.is_date()),
                at,
                color: t.color.clone(),
                snoozed: false,
            });
        }
    }
    Ok(out)
}

/// Eigene Mail-Adressen eines Kontos (klein geschrieben): vom CalDAV-Server gemeldete
/// (`calendar-user-address-set`, beim Abgleich gespeichert), Google-Adresse, Benutzername.
fn own_addresses(store: &Store, calendar_id: &str) -> Vec<String> {
    let Ok(acc) = store.calendar(calendar_id).and_then(|k| store.account(&k.account_id)) else { return Vec::new() };
    let reported = acc.state.get("addresses").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str());
    let config = ["email", "username"].into_iter().filter_map(|k| acc.config.get(k).and_then(|v| v.as_str()));
    reported.chain(config).filter(|a| a.contains('@')).map(|a| a.trim().to_lowercase()).collect()
}

/// Hat der Benutzer dieses Vorkommen abgelehnt? (Bei Serien zählt die Antwort auf das einzelne Vorkommen.)
fn declined(store: &Store, o: &Occurrence, own: &[String]) -> bool {
    let Ok(it) = store.item(&o.item_id) else { return false };
    let Ok(ev) = crate::edit::event_for_occurrence(store, &o.item_id, o.recurrence_id.as_ref()) else { return false };
    let from_item = it.extra.get("self_email").and_then(|v| v.as_str()).map(str::to_lowercase);
    let mut mine = ev
        .attendees
        .iter()
        .filter(|a| {
            let mail = a.email.trim().to_lowercase();
            from_item.as_deref() == Some(mail.as_str()) || own.contains(&mail)
        })
        .peekable();
    mine.peek().is_some() && mine.all(|a| a.partstat == "DECLINED")
}

/// Erinnerung als angezeigt markieren.
pub fn mark_fired(store: &Store, a: &PendingAlarm, now: DateTime<Utc>) -> anyhow::Result<()> {
    store.set_alarm_state(&AlarmState { key: a.key.clone(), item_id: a.item_id.clone(), fired_at: Some(now), snoozed_until: None, dismissed: false })
}

/// Schlummern bis `until`.
pub fn snooze(store: &Store, key: &str, item_id: &str, until: DateTime<Utc>) -> anyhow::Result<()> {
    store.set_alarm_state(&AlarmState { key: key.into(), item_id: item_id.into(), fired_at: Some(Utc::now()), snoozed_until: Some(until), dismissed: false })
}

/// Endgültig bestätigen.
pub fn dismiss(store: &Store, key: &str, item_id: &str) -> anyhow::Result<()> {
    store.set_alarm_state(&AlarmState { key: key.into(), item_id: item_id.into(), fired_at: Some(Utc::now()), snoozed_until: None, dismissed: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Alarm, EventData, TaskData};
    use crate::store::{AccountKind, Calendar};
    use chrono::{NaiveDate, TimeZone};

    #[test]
    fn event_and_task_alarms_fire_once_and_snooze() {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_account(AccountKind::Local, "L", serde_json::Value::Null).unwrap();
        let k = s.upsert_calendar(&Calendar::new(&a.id, "p", "P", "#00ff00")).unwrap();
        let mut set = Settings::default();
        set.kalender.zeitzone = "Europe/Berlin".into();
        let start = IcalTime::Utc(Utc.with_ymd_and_hms(2026, 12, 22, 14, 0, 0).unwrap());
        let mut ev = EventData::new("Zahnarzt", start.clone(), start.add(Duration::minutes(45)));
        ev.alarms = vec![Alarm::before_minutes(15), Alarm::before_minutes(60)];
        s.save_local(&k.id, None, &ev.to_new_calendar(), None).unwrap();
        // Termin ohne eigene Erinnerung → Standard 15 min
        let ev2 = EventData::new("Team", IcalTime::Utc(Utc.with_ymd_and_hms(2026, 12, 22, 8, 30, 0).unwrap()), IcalTime::Utc(Utc.with_ymd_and_hms(2026, 12, 22, 9, 0, 0).unwrap()));
        s.save_local(&k.id, None, &ev2.to_new_calendar(), None).unwrap();
        // Aufgabe mit Fälligkeitsdatum → 9 Uhr Ortszeit (= 8 Uhr UTC)
        let mut t = TaskData::new("Geschenke");
        t.due = Some(IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
        s.save_local(&k.id, None, &t.to_new_calendar(), None).unwrap();

        let since = Utc.with_ymd_and_hms(2026, 12, 22, 0, 0, 0).unwrap();
        // Nächster Zeitpunkt (vor dem Anzeigen)
        let n = next_at(&s, &set, since, Duration::days(2)).unwrap().unwrap();
        assert_eq!(n, Utc.with_ymd_and_hms(2026, 12, 22, 8, 0, 0).unwrap());
        let now = Utc.with_ymd_and_hms(2026, 12, 22, 13, 50, 0).unwrap();
        let d = due(&s, &set, since, now).unwrap();
        let titles: Vec<&str> = d.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(titles, vec!["Geschenke", "Team", "Zahnarzt", "Zahnarzt"]);
        for a in &d {
            mark_fired(&s, a, now).unwrap();
        }
        assert!(due(&s, &set, since, now).unwrap().is_empty());
        // Schlummern
        let z = &d[3];
        snooze(&s, &z.key, &z.item_id, now + Duration::minutes(5)).unwrap();
        assert!(due(&s, &set, since, now + Duration::minutes(4)).unwrap().is_empty());
        let again = due(&s, &set, since, now + Duration::minutes(6)).unwrap();
        assert_eq!(again.len(), 1);
        assert!(again[0].snoozed);
        // auch wenn der Dienst nur das letzte kurze Fenster prüft
        let late = now + Duration::minutes(6);
        let again2 = due(&s, &set, late - Duration::seconds(30), late).unwrap();
        assert_eq!(again2.len(), 1);
        mark_fired(&s, &again2[0], late).unwrap();
        assert!(due(&s, &set, late - Duration::seconds(30), late).unwrap().is_empty());
        snooze(&s, &z.key, &z.item_id, now + Duration::minutes(5)).unwrap();
        dismiss(&s, &z.key, &z.item_id).unwrap();
        assert!(due(&s, &set, since, now + Duration::minutes(10)).unwrap().is_empty());
        // Abgeschaltet
        set.erinnerungen.aktiv = false;
        assert!(due(&s, &set, since, now + Duration::hours(1)).unwrap().is_empty());
    }

    #[test]
    fn abgelehntes_einzelnes_vorkommen() {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_account(AccountKind::CalDav, "N", serde_json::json!({"username": "Anna@Example.org"})).unwrap();
        let k = s.upsert_calendar(&Calendar::new(&a.id, "p", "P", "#00ff00")).unwrap();
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:s\r\nDTSTART:20261221T090000Z\r\nDTEND:20261221T100000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Serie\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:anna@example.org\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s\r\nRECURRENCE-ID:20261222T090000Z\r\nDTSTART:20261222T090000Z\r\nDTEND:20261222T100000Z\r\nSUMMARY:Serie\r\nATTENDEE;PARTSTAT=DECLINED:mailto:anna@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        s.upsert_remote(&k.id, "/s.ics", Some("1"), ics, serde_json::Value::Null).unwrap();
        let t = |d| Utc.with_ymd_and_hms(2026, 12, d, 0, 0, 0).unwrap();
        let tage: Vec<u32> = candidates(&s, &Settings::default(), t(20), t(25)).unwrap().iter().map(|a| chrono::Datelike::day(&a.start.unwrap())).collect();
        assert_eq!(tage, [21, 23]);
    }
}
