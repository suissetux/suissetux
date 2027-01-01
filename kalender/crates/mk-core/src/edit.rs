// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bearbeiten von Terminen und Aufgaben – inklusive Serien („nur dieser“,
//! „dieser und folgende“, „alle“), Verschieben, Duplizieren und Rückgängig.
//!
//! Alle Funktionen arbeiten verlustfrei auf dem gespeicherten iCalendar-Text.

use crate::i18n::Tx;
use anyhow::{Result, anyhow, bail};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

use crate::ical::{self, Component, IcalTime, Property};
use crate::model::{self, EventData, ItemKind, TaskData};
use crate::store::{Item, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Nur dieses Vorkommen
    This,
    /// Dieses und alle folgenden Vorkommen (Serie wird geteilt)
    ThisAndFollowing,
    /// Die ganze Serie
    All,
}

fn tz() -> chrono_tz::Tz {
    crate::local_tz()
}

fn key(t: &IcalTime) -> i64 {
    t.to_utc(&tz()).timestamp()
}

fn same_instant(a: &IcalTime, b: &IcalTime) -> bool {
    key(a) == key(b)
}

/// Bringt einen Zeitwert in dieselbe Form wie eine Vorlage (Datum/Zone/UTC/schwebend).
fn conform(t: &IcalTime, template: &IcalTime) -> IcalTime {
    let zone = tz();
    match template {
        IcalTime::Date(_) => IcalTime::Date(t.date(&zone)),
        IcalTime::Utc(_) => IcalTime::Utc(t.to_utc(&zone)),
        IcalTime::Floating(_) => IcalTime::Floating(t.to_tz(&zone).naive_local()),
        IcalTime::Zoned(_, name) => {
            let target = ical::resolve_tz(name).unwrap_or(zone);
            IcalTime::Zoned(t.to_utc(&zone).with_timezone(&target).naive_local(), name.clone())
        }
    }
}

fn components_mut(cal: &mut Component, kind: ItemKind) -> impl Iterator<Item = &mut Component> {
    let name = kind.component_name();
    cal.children.iter_mut().filter(move |c| c.name == name)
}

fn override_index(cal: &Component, kind: ItemKind, rid: &IcalTime) -> Option<usize> {
    cal.children.iter().position(|c| {
        c.name == kind.component_name()
            && c.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok()).is_some_and(|r| same_instant(&r, rid))
    })
}

fn save(store: &Store, it: &Item, cal: &Component) -> Result<Item> {
    store.save_local(&it.calendar_id, Some(&it.id), cal, None)
}

// ------------------------------------------------------------------ Wiederholungsregeln

fn rule_parts(rule: &str) -> Vec<(String, String)> {
    rule.trim()
        .trim_start_matches("RRULE:")
        .split(';')
        .filter_map(|p| p.split_once('=').map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().to_string())))
        .collect()
}

fn join_rule(parts: &[(String, String)]) -> String {
    parts.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";")
}

/// Beendet eine Regel vor `before` (setzt UNTIL, entfernt COUNT).
fn end_rule_before(rule: &str, dtstart: &IcalTime, before: &IcalTime) -> String {
    let mut parts: Vec<(String, String)> = rule_parts(rule).into_iter().filter(|(k, _)| k != "COUNT" && k != "UNTIL").collect();
    let until = match dtstart {
        IcalTime::Date(_) => (before.date(&tz()) - Duration::days(1)).format("%Y%m%d").to_string(),
        IcalTime::Floating(_) => (before.to_tz(&tz()).naive_local() - Duration::seconds(1)).format("%Y%m%dT%H%M%S").to_string(),
        _ => (before.to_utc(&tz()) - Duration::seconds(1)).format("%Y%m%dT%H%M%SZ").to_string(),
    };
    parts.push(("UNTIL".into(), until));
    join_rule(&parts)
}

/// Anzahl der Vorkommen einer Serie vor einem Zeitpunkt (für COUNT beim Teilen).
fn occurrences_before(cal: &Component, kind: ItemKind, master_start: &IcalTime, before: &IcalTime) -> usize {
    let zone = tz();
    crate::recur::expand(cal, kind, master_start.to_utc(&zone) - Duration::seconds(1), before.to_utc(&zone), &zone)
        .into_iter()
        .filter(|i| i.recurrence_id.is_some())
        .count()
}

// ------------------------------------------------------------------ Termine

pub fn create_event(store: &Store, calendar_id: &str, data: &EventData) -> Result<Item> {
    validate_event(data)?;
    let mut d = data.clone();
    if d.uid.is_empty() {
        d.uid = model::new_uid();
    }
    store.save_local(calendar_id, None, &d.to_new_calendar(), None)
}

fn validate_event(d: &EventData) -> Result<()> {
    let zone = tz();
    if d.end.to_utc(&zone) < d.start.to_utc(&zone) {
        bail!(Tx::EndBeforeStart.s());
    }
    if d.start.is_date() != d.end.is_date() {
        bail!(Tx::AllDayMixed.s());
    }
    Ok(())
}

/// Daten eines bestimmten Vorkommens (für Anzeige und Editor).
pub fn event_for_occurrence(store: &Store, item_id: &str, recurrence_id: Option<&IcalTime>) -> Result<EventData> {
    let it = store.item(item_id)?;
    let cal = it.calendar()?;
    let master = model::master(&cal, ItemKind::Event).and_then(EventData::from_component).ok_or_else(|| anyhow!(Tx::NotAnEvent.s()))?;
    let Some(rid) = recurrence_id else { return Ok(master) };
    if let Some(i) = override_index(&cal, ItemKind::Event, rid) {
        if let Some(d) = EventData::from_component(&cal.children[i]) {
            return Ok(d);
        }
    }
    let zone = tz();
    let dur = master.end.to_utc(&zone) - master.start.to_utc(&zone);
    let mut d = master.clone();
    d.start = conform(rid, &master.start);
    d.end = match (&master.start, &master.end) {
        (IcalTime::Date(a), IcalTime::Date(b)) => d.start.add(Duration::days((*b - *a).num_days())),
        _ => d.start.add(dur),
    };
    d.recurrence_id = Some(conform(rid, &master.start));
    d.rrule = None;
    d.exdates.clear();
    Ok(d)
}

/// Wandert ein Termin auf einen anderen Tag, wandert der Tag in der Regel mit: Aus „jeden Donnerstag“ wird „jeden Freitag“. Ohne das bliebe die Serie am alten Tag.
fn regel_schieben(rule: &str, alt: NaiveDate, neu: NaiveDate) -> String {
    const TAGE: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let code = |d: NaiveDate| TAGE[d.weekday().num_days_from_monday() as usize];
    let letzter = |d: NaiveDate| (d + Duration::days(7)).month() != d.month();
    let nter = |d: NaiveDate| (d.day() - 1) / 7 + 1;
    let tage = (neu - alt).num_days().rem_euclid(7) as usize;
    let mut teile = rule_parts(rule);
    let woechentlich = teile.iter().any(|(k, v)| k == "FREQ" && v.eq_ignore_ascii_case("WEEKLY"));
    for (k, v) in &mut teile {
        match k.as_str() {
            "BYDAY" if woechentlich => {
                let w: Vec<usize> = v.split(',').filter_map(|c| TAGE.iter().position(|t| t.eq_ignore_ascii_case(c.trim()))).collect();
                if w.len() == v.split(',').count() {
                    let mut w: Vec<usize> = w.into_iter().map(|i| (i + tage) % 7).collect();
                    w.sort();
                    *v = w.into_iter().map(|i| TAGE[i]).collect::<Vec<_>>().join(",");
                }
            }
            "BYDAY" if *v == format!("-1{}", code(alt)) && letzter(alt) => *v = if letzter(neu) { format!("-1{}", code(neu)) } else { format!("{}{}", nter(neu), code(neu)) },
            "BYDAY" if *v == format!("{}{}", nter(alt), code(alt)) => *v = if nter(neu) >= 5 { format!("-1{}", code(neu)) } else { format!("{}{}", nter(neu), code(neu)) },
            "BYMONTHDAY" if *v == alt.day().to_string() => *v = neu.day().to_string(),
            "BYMONTH" if *v == alt.month().to_string() => *v = neu.month().to_string(),
            _ => {}
        }
    }
    join_rule(&teile)
}

/// Kalendertag, wie ihn der Termin selbst nennt
fn tag(t: &IcalTime, zone: &chrono_tz::Tz) -> NaiveDate {
    match t {
        IcalTime::Zoned(n, _) | IcalTime::Floating(n) => n.date(),
        _ => t.date(zone),
    }
}

/// Speichert Änderungen an einem Termin bzw. Vorkommen. Bei einer Serie heisst `rrule`: `None` die Regel bleibt, leer die Serie endet und der bearbeitete Termin bleibt als einziger.
pub fn update_event(store: &Store, item_id: &str, recurrence_id: Option<&IcalTime>, data: &EventData, scope: Scope) -> Result<()> {
    validate_event(data)?;
    let it = store.item(item_id)?;
    let mut cal = it.calendar()?;
    let master_data = model::master(&cal, ItemKind::Event).and_then(EventData::from_component).ok_or_else(|| anyhow!(Tx::NotAnEvent.s()))?;
    let is_series = master_data.rrule.is_some() && master_data.recurrence_id.is_none();

    let rid = match recurrence_id {
        Some(r) if is_series || override_index(&cal, ItemKind::Event, r).is_some() => r.clone(),
        _ => {
            // Einzeltermin oder ganze Serie über den Master bearbeiten.
            let mut d = data.clone();
            d.recurrence_id = None;
            d.uid = master_data.uid.clone();
            d.rrule = d.rrule.filter(|r| !r.is_empty());
            if !is_series {
                d.exdates = master_data.exdates.clone();
            }
            d.apply_to(model::master_mut(&mut cal, ItemKind::Event).unwrap());
            save(store, &it, &cal)?;
            return Ok(());
        }
    };

    let scope = if scope == Scope::ThisAndFollowing && same_instant(&rid, &master_data.start) { Scope::All } else { scope };
    match scope {
        Scope::This => {
            let mut d = data.clone();
            d.uid = master_data.uid.clone();
            d.rrule = None;
            d.exdates.clear();
            d.recurrence_id = Some(conform(&rid, &master_data.start));
            match override_index(&cal, ItemKind::Event, &rid) {
                Some(i) => d.apply_to(&mut cal.children[i]),
                None => {
                    // Neue Ausnahme aus dem Master ableiten (übernimmt unbekannte Felder).
                    let mut comp = model::master(&cal, ItemKind::Event).unwrap().clone();
                    for p in ["RRULE", "EXDATE", "RDATE", "EXRULE", "RECURRENCE-ID"] {
                        comp.remove(p);
                    }
                    d.apply_to(&mut comp);
                    cal.children.push(comp);
                }
            }
            save(store, &it, &cal)?;
        }
        Scope::All => {
            // Verschiebung des Vorkommens auf die ganze Serie übertragen.
            let zone = tz();
            let orig = event_for_occurrence(store, item_id, Some(&rid))?;
            let delta = data.start.to_utc(&zone) - orig.start.to_utc(&zone);
            let dur = data.end.to_utc(&zone) - data.start.to_utc(&zone);
            let mut d = data.clone();
            d.uid = master_data.uid.clone();
            d.recurrence_id = None;
            if data.rrule.as_deref() == Some("") {
                d.rrule = None;
                d.exdates.clear();
                cal.children.retain(|c| !(c.name == "VEVENT" && c.prop("RECURRENCE-ID").is_some()));
                d.apply_to(model::master_mut(&mut cal, ItemKind::Event).unwrap());
                save(store, &it, &cal)?;
                return Ok(());
            }
            d.start = if delta.is_zero() { master_data.start.clone() } else { shift_keep_form(&master_data.start, &data.start, delta) };
            d.end = match (&d.start, &data.start, &data.end) {
                (IcalTime::Date(s), IcalTime::Date(a), IcalTime::Date(b)) => IcalTime::Date(*s + (*b - *a)),
                (s, _, _) => s.add(dur),
            };
            if d.rrule.is_none() || d.rrule == master_data.rrule {
                d.rrule = master_data.rrule.as_deref().map(|r| regel_schieben(r, tag(&orig.start, &zone), tag(&data.start, &zone)));
            }
            d.exdates = master_data.exdates.iter().map(|x| x.add(delta)).collect();
            d.apply_to(model::master_mut(&mut cal, ItemKind::Event).unwrap());
            save(store, &it, &cal)?;
        }
        Scope::ThisAndFollowing => {
            split_series(store, &it, cal, &master_data, &rid, Some(data))?;
        }
    }
    Ok(())
}

/// Verschiebt den Master um `delta`, übernimmt aber die Form (Zone/Datum) des neuen Beginns.
fn shift_keep_form(master_start: &IcalTime, new_start: &IcalTime, delta: Duration) -> IcalTime {
    let moved = master_start.add(delta);
    if master_start.is_date() != new_start.is_date() { conform(&moved, new_start) } else { moved }
}

/// Teilt eine Serie bei `rid`: alte Serie endet davor, ab `rid` entsteht eine neue Serie
/// (mit `data`, oder ohne neue Serie, wenn `data` None ist = „dieser und folgende löschen“).
fn split_series(store: &Store, it: &Item, mut cal: Component, master: &EventData, rid: &IcalTime, data: Option<&EventData>) -> Result<()> {
    let zone = tz();
    let rule = master.rrule.clone().unwrap_or_default();
    let count_before = occurrences_before(&cal, ItemKind::Event, &master.start, rid);
    let orig_count: Option<usize> = rule_parts(&rule).into_iter().find(|(k, _)| k == "COUNT").and_then(|(_, v)| v.parse().ok());

    // Alte Serie beenden, spätere Ausnahmen und Ausnahmedaten entfernen.
    let cut = key(rid);
    let new_rule_old = end_rule_before(&rule, &master.start, rid);
    {
        let m = model::master_mut(&mut cal, ItemKind::Event).unwrap();
        m.set(Property::new("RRULE", new_rule_old));
        let ex: Vec<IcalTime> = EventData::from_component(m).map(|e| e.exdates).unwrap_or_default();
        let keep: Vec<IcalTime> = ex.into_iter().filter(|x| key(x) < cut).collect();
        m.remove("EXDATE");
        for x in &keep {
            m.push(x.to_property("EXDATE"));
        }
        let mut seq_m = EventData::from_component(m).unwrap();
        seq_m.exdates = keep;
        seq_m.apply_to(m);
    }
    let later_overrides: Vec<Component> = cal
        .children
        .iter()
        .filter(|c| {
            c.name == "VEVENT" && c.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok()).is_some_and(|r| key(&r) >= cut)
        })
        .cloned()
        .collect();
    cal.children.retain(|c| !(c.name == "VEVENT" && later_overrides.contains(c)));
    save(store, it, &cal)?;

    let Some(data) = data else { return Ok(()) };
    // Neue Serie ab dem gewählten Vorkommen.
    let orig_occ = event_for_occurrence_from(&cal, master, rid);
    let delta = data.start.to_utc(&zone) - orig_occ.start.to_utc(&zone);
    let mut d = data.clone();
    d.uid = model::new_uid();
    d.recurrence_id = None;
    let mut new_rule = data.rrule.clone().or(master.rrule.clone()).unwrap_or_default();
    if data.rrule.as_deref().is_none_or(|r| r == rule) {
        if let Some(c) = orig_count {
            let remaining = c.saturating_sub(count_before).max(1);
            let parts: Vec<(String, String)> = rule_parts(&new_rule)
                .into_iter()
                .map(|(k, v)| if k == "COUNT" { (k, remaining.to_string()) } else { (k, v) })
                .collect();
            new_rule = join_rule(&parts);
        }
        new_rule = regel_schieben(&new_rule, tag(&orig_occ.start, &zone), tag(&data.start, &zone));
    }
    d.rrule = if new_rule.is_empty() { None } else { Some(new_rule) };
    d.exdates = master.exdates.iter().filter(|x| key(x) > cut).map(|x| x.add(delta)).collect();
    let mut new_cal = d.to_new_calendar();
    // Spätere Ausnahmen in die neue Serie übernehmen (verschoben, neue UID).
    for mut o in later_overrides {
        if key(&o.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok()).unwrap()) == cut {
            continue; // das bearbeitete Vorkommen selbst ist jetzt der neue Beginn
        }
        if let Some(mut od) = EventData::from_component(&o) {
            od.uid = d.uid.clone();
            od.recurrence_id = od.recurrence_id.map(|r| conform(&r.add(delta), &d.start));
            od.apply_to(&mut o);
            new_cal.children.push(o);
        }
    }
    store.save_local(&it.calendar_id, None, &new_cal, None)?;
    Ok(())
}

fn event_for_occurrence_from(cal: &Component, master: &EventData, rid: &IcalTime) -> EventData {
    if let Some(i) = override_index(cal, ItemKind::Event, rid) {
        if let Some(d) = EventData::from_component(&cal.children[i]) {
            return d;
        }
    }
    let mut d = master.clone();
    d.start = conform(rid, &master.start);
    d
}

/// Löscht einen Termin bzw. Vorkommen.
pub fn delete_event(store: &Store, item_id: &str, recurrence_id: Option<&IcalTime>, scope: Scope) -> Result<()> {
    let it = store.item(item_id)?;
    let mut cal = it.calendar()?;
    let master = model::master(&cal, ItemKind::Event).and_then(EventData::from_component).ok_or_else(|| anyhow!(Tx::NotAnEvent.s()))?;
    let is_series = master.rrule.is_some() && master.recurrence_id.is_none();
    let Some(rid) = recurrence_id.filter(|_| is_series) else {
        return store.delete_local(item_id);
    };
    let scope = if scope == Scope::ThisAndFollowing && same_instant(rid, &master.start) { Scope::All } else { scope };
    match scope {
        Scope::All => store.delete_local(item_id),
        Scope::This => {
            if let Some(i) = override_index(&cal, ItemKind::Event, rid) {
                cal.children.remove(i);
            }
            let m = model::master_mut(&mut cal, ItemKind::Event).unwrap();
            let mut d = EventData::from_component(m).unwrap();
            d.exdates.push(conform(rid, &d.start));
            d.apply_to(m);
            save(store, &it, &cal)?;
            Ok(())
        }
        Scope::ThisAndFollowing => split_series(store, &it, cal, &master, rid, None),
    }
}

/// Verschiebt einen Termin (Drag & Drop); die Dauer bleibt erhalten.
pub fn move_event(store: &Store, item_id: &str, recurrence_id: Option<&IcalTime>, new_start: IcalTime, scope: Scope) -> Result<()> {
    let mut d = event_for_occurrence(store, item_id, recurrence_id)?;
    let zone = tz();
    let new_start = if d.start.is_date() == new_start.is_date() { new_start } else { conform(&new_start, &d.start) };
    match (&d.start, &d.end, &new_start) {
        (IcalTime::Date(a), IcalTime::Date(b), IcalTime::Date(n)) => {
            d.end = IcalTime::Date(*n + (*b - *a));
        }
        _ => {
            let dur = d.end.to_utc(&zone) - d.start.to_utc(&zone);
            d.end = new_start.add(dur);
        }
    }
    d.start = new_start;
    update_event(store, item_id, recurrence_id, &d, scope)
}

/// Ändert die Dauer (Ziehen am unteren Rand).
pub fn resize_event(store: &Store, item_id: &str, recurrence_id: Option<&IcalTime>, new_end: IcalTime, scope: Scope) -> Result<()> {
    let mut d = event_for_occurrence(store, item_id, recurrence_id)?;
    d.end = conform(&new_end, &d.end);
    update_event(store, item_id, recurrence_id, &d, scope)
}

// ------------------------------------------------------------------ Aufgaben

pub fn create_task(store: &Store, calendar_id: &str, data: &TaskData) -> Result<Item> {
    let mut d = data.clone();
    if d.uid.is_empty() {
        d.uid = model::new_uid();
    }
    store.save_local(calendar_id, None, &d.to_new_calendar(), None)
}

pub fn update_task(store: &Store, item_id: &str, data: &TaskData) -> Result<()> {
    let it = store.item(item_id)?;
    let mut cal = it.calendar()?;
    let m = model::master_mut(&mut cal, ItemKind::Task).ok_or_else(|| anyhow!(Tx::NotATask.s()))?;
    let mut d = data.clone();
    d.uid = m.text("UID").unwrap_or(d.uid);
    d.apply_to(m);
    save(store, &it, &cal)?;
    Ok(())
}

/// Erledigt/offen. Wiederkehrende Aufgaben rücken beim Erledigen zum nächsten Termin vor.
pub fn set_task_done(store: &Store, item_id: &str, done: bool) -> Result<()> {
    let it = store.item(item_id)?;
    let mut cal = it.calendar()?;
    let m = model::master_mut(&mut cal, ItemKind::Task).ok_or_else(|| anyhow!(Tx::NotATask.s()))?;
    let mut d = TaskData::from_component(m).ok_or_else(|| anyhow!(Tx::NotATask.s()))?;
    if done && d.rrule.is_some() {
        if let Some(next) = next_task_occurrence(&d) {
            let zone = tz();
            let delta = next.to_utc(&zone) - d.due.as_ref().or(d.start.as_ref()).unwrap().to_utc(&zone);
            d.due = d.due.map(|x| x.add(delta));
            d.start = d.start.map(|x| x.add(delta));
            // COUNT herunterzählen
            if let Some(r) = &d.rrule {
                let parts: Vec<(String, String)> = rule_parts(r)
                    .into_iter()
                    .map(|(k, v)| if k == "COUNT" { (k, v.parse::<i64>().map(|c| (c - 1).max(1).to_string()).unwrap_or(v)) } else { (k, v) })
                    .collect();
                d.rrule = Some(join_rule(&parts));
            }
            d.status = "NEEDS-ACTION".into();
            d.percent = 0;
            d.completed = None;
            d.apply_to(m);
            save(store, &it, &cal)?;
            return Ok(());
        }
    }
    d.set_done(done);
    d.apply_to(m);
    save(store, &it, &cal)?;
    Ok(())
}

fn next_task_occurrence(d: &TaskData) -> Option<IcalTime> {
    let base = d.due.clone().or(d.start.clone())?;
    let rule = d.rrule.clone()?;
    if rule_parts(&rule).iter().any(|(k, v)| k == "COUNT" && v.trim() == "1") {
        return None;
    }
    let zone = tz();
    let mut ev = EventData::new("x", base.clone(), base.clone());
    ev.rrule = Some(rule);
    let cal = ev.to_new_calendar();
    let after = base.to_utc(&zone) + Duration::seconds(1);
    crate::recur::expand(&cal, ItemKind::Event, after, after + Duration::days(366 * 5), &zone).into_iter().map(|i| i.start).next()
}

/// Löscht eine Aufgabe samt Unteraufgaben.
pub fn delete_task(store: &Store, item_id: &str) -> Result<()> {
    let it = store.item(item_id)?;
    let children: Vec<Item> = store
        .items_of(&it.calendar_id)?
        .into_iter()
        .filter(|c| !c.deleted && c.kind == ItemKind::Task && c.task().and_then(|t| t.parent).as_deref() == Some(it.uid.as_str()))
        .collect();
    for c in children {
        delete_task(store, &c.id)?;
    }
    store.delete_local(item_id)
}

// ------------------------------------------------------------------ Allgemein

/// Kopie mit neuer UID im selben Kalender.
pub fn duplicate(store: &Store, item_id: &str) -> Result<Item> {
    let it = store.item(item_id)?;
    let mut cal = it.calendar()?;
    let uid = model::new_uid();
    for c in components_mut(&mut cal, it.kind) {
        c.set_text("UID", &uid);
        c.remove("CREATED");
    }
    // Teilnehmer und Organisator nicht mitkopieren (sonst gingen Einladungen erneut raus).
    for c in components_mut(&mut cal, it.kind) {
        c.remove("ATTENDEE");
        c.remove("ORGANIZER");
    }
    store.save_local(&it.calendar_id, None, &cal, None)
}

/// Zustand vor einer Änderung (für Rückgängig).
pub fn snapshot(store: &Store, item_id: &str) -> Result<Option<Item>> {
    Ok(store.item(item_id).ok())
}

/// Stellt den Zustand `before` wieder her. `before = None` heißt: der Eintrag war neu → wieder entfernen.
pub fn revert(store: &Store, before: Option<Item>, item_id: &str) -> Result<()> {
    match before {
        Some(b) => store.restore(&b),
        None => match store.item(item_id) {
            Ok(_) => store.delete_local(item_id),
            Err(_) => Ok(()),
        },
    }
}

/// Termine, die sich mit dem gegebenen Zeitraum überschneiden (Warnung im Editor).
pub fn conflicts(store: &Store, start: DateTime<Utc>, end: DateTime<Utc>, ignore_item: Option<&str>) -> Result<Vec<crate::store::Occurrence>> {
    Ok(store
        .occurrences(start, end, false)?
        .into_iter()
        .filter(|o| !o.all_day && !o.transparent && o.status != "CANCELLED" && Some(o.item_id.as_str()) != ignore_item)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountKind, Calendar};
    use chrono::TimeZone;

    fn setup() -> (Store, String) {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_account(AccountKind::Local, "L", serde_json::Value::Null).unwrap();
        let k = s.upsert_calendar(&Calendar::new(&a.id, "p", "P", "#00ff00")).unwrap();
        (s, k.id)
    }

    fn z(s: &str) -> IcalTime {
        IcalTime::Zoned(ical::parse_datetime(s).unwrap(), "Europe/Berlin".into())
    }

    fn weekly(s: &Store, k: &str, count: Option<u32>) -> Item {
        let mut e = EventData::new("Yoga", z("20261201T180000"), z("20261201T190000"));
        e.rrule = Some(match count {
            Some(c) => format!("FREQ=WEEKLY;COUNT={c}"),
            None => "FREQ=WEEKLY".into(),
        });
        create_event(s, k, &e).unwrap()
    }

    fn starts(s: &Store) -> Vec<String> {
        let from = Utc.with_ymd_and_hms(2026, 11, 1, 0, 0, 0).unwrap();
        let to = Utc.with_ymd_and_hms(2027, 2, 1, 0, 0, 0).unwrap();
        s.occurrences(from, to, false)
            .unwrap()
            .iter()
            .map(|o| format!("{} {}", o.start.to_tz(&chrono_tz::Europe::Berlin).format("%d.%m %H"), o.summary))
            .collect()
    }

    #[test]
    fn this_only() {
        let (s, k) = setup();
        let it = weekly(&s, &k, Some(4));
        let rid = z("20261215T180000");
        let mut d = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        d.summary = "Yoga spät".into();
        d.start = z("20261215T200000");
        d.end = z("20261215T210000");
        update_event(&s, &it.id, Some(&rid), &d, Scope::This).unwrap();
        assert_eq!(starts(&s), vec!["01.12 18 Yoga", "08.12 18 Yoga", "15.12 20 Yoga spät", "22.12 18 Yoga"]);
        // dasselbe Vorkommen erneut bearbeiten → Ausnahme wird aktualisiert, nicht verdoppelt
        let mut d2 = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        assert_eq!(d2.summary, "Yoga spät");
        d2.summary = "Yoga sehr spät".into();
        update_event(&s, &it.id, Some(&rid), &d2, Scope::This).unwrap();
        assert_eq!(starts(&s).len(), 4);
        delete_event(&s, &it.id, Some(&z("20261208T180000")), Scope::This).unwrap();
        assert_eq!(starts(&s), vec!["01.12 18 Yoga", "15.12 20 Yoga sehr spät", "22.12 18 Yoga"]);
    }

    #[test]
    fn all_shifts_series() {
        let (s, k) = setup();
        let it = weekly(&s, &k, Some(3));
        let rid = z("20261208T180000");
        let mut d = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        d.start = z("20261208T170000");
        d.end = z("20261208T180000");
        d.summary = "Yoga früh".into();
        update_event(&s, &it.id, Some(&rid), &d, Scope::All).unwrap();
        assert_eq!(starts(&s), vec!["01.12 17 Yoga früh", "08.12 17 Yoga früh", "15.12 17 Yoga früh"]);
    }

    #[test]
    fn serie_wandert_auf_den_neuen_wochentag() {
        let (s, k) = setup();
        // Der 1. Dezember 2026 ist ein Dienstag
        let mut e = EventData::new("Yoga", z("20261201T180000"), z("20261201T190000"));
        e.rrule = Some("FREQ=WEEKLY;BYDAY=TU;COUNT=3".into());
        let it = create_event(&s, &k, &e).unwrap();
        move_event(&s, &it.id, Some(&z("20261208T180000")), z("20261209T180000"), Scope::All).unwrap();
        assert_eq!(starts(&s), vec!["02.12 18 Yoga", "09.12 18 Yoga", "16.12 18 Yoga"]);
        move_event(&s, &it.id, Some(&z("20261209T180000")), z("20261210T180000"), Scope::ThisAndFollowing).unwrap();
        assert_eq!(starts(&s), vec!["02.12 18 Yoga", "10.12 18 Yoga", "17.12 18 Yoga"]);
        let t = |j, m, d| NaiveDate::from_ymd_opt(j, m, d).unwrap();
        assert_eq!(regel_schieben("FREQ=WEEKLY;BYDAY=MO,SU", t(2026, 12, 7), t(2026, 12, 8)), "FREQ=WEEKLY;BYDAY=MO,TU");
        assert_eq!(regel_schieben("FREQ=MONTHLY;BYDAY=1TU", t(2026, 12, 1), t(2026, 12, 9)), "FREQ=MONTHLY;BYDAY=2WE");
        assert_eq!(regel_schieben("FREQ=MONTHLY;BYDAY=-1TH", t(2026, 12, 31), t(2026, 12, 30)), "FREQ=MONTHLY;BYDAY=-1WE");
        assert_eq!(regel_schieben("FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=31", t(2026, 12, 31), t(2027, 1, 1)), "FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1");
        for r in ["FREQ=DAILY;COUNT=3", "FREQ=MONTHLY;BYDAY=MO,WE;BYSETPOS=1"] {
            assert_eq!(regel_schieben(r, t(2026, 12, 1), t(2026, 12, 2)), r);
        }
    }

    #[test]
    fn regel_aendern_und_aufheben() {
        let (s, k) = setup();
        let it = weekly(&s, &k, Some(3));
        let rid = z("20261208T180000");
        let mut d = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        d.rrule = Some("FREQ=DAILY;COUNT=2".into());
        update_event(&s, &it.id, Some(&rid), &d, Scope::All).unwrap();
        assert_eq!(starts(&s), vec!["01.12 18 Yoga", "02.12 18 Yoga"]);
        // „Keine“ für alle: Es bleibt der Termin, der im Formular stand
        let (s, k) = setup();
        let it = weekly(&s, &k, Some(3));
        delete_event(&s, &it.id, Some(&z("20261215T180000")), Scope::This).unwrap();
        let mut d = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        d.rrule = Some(String::new());
        update_event(&s, &it.id, Some(&rid), &d, Scope::All).unwrap();
        assert_eq!(starts(&s), vec!["08.12 18 Yoga"]);
        // „Keine“ ab hier: Frühere Termine bleiben
        let (s, k) = setup();
        let it = weekly(&s, &k, None);
        update_event(&s, &it.id, Some(&rid), &d, Scope::ThisAndFollowing).unwrap();
        assert_eq!(starts(&s), vec!["01.12 18 Yoga", "08.12 18 Yoga"]);
    }

    #[test]
    fn this_and_following_split() {
        let (s, k) = setup();
        let it = weekly(&s, &k, Some(5));
        let rid = z("20261215T180000");
        let mut d = event_for_occurrence(&s, &it.id, Some(&rid)).unwrap();
        d.summary = "Yoga neu".into();
        d.start = z("20261215T190000");
        d.end = z("20261215T200000");
        update_event(&s, &it.id, Some(&rid), &d, Scope::ThisAndFollowing).unwrap();
        assert_eq!(
            starts(&s),
            vec!["01.12 18 Yoga", "08.12 18 Yoga", "15.12 19 Yoga neu", "22.12 19 Yoga neu", "29.12 19 Yoga neu"]
        );
        // dieser und folgende löschen (unendliche Serie)
        let (s2, k2) = setup();
        let it2 = weekly(&s2, &k2, None);
        delete_event(&s2, &it2.id, Some(&z("20261215T180000")), Scope::ThisAndFollowing).unwrap();
        assert_eq!(starts(&s2), vec!["01.12 18 Yoga", "08.12 18 Yoga"]);
    }

    #[test]
    fn move_and_undo() {
        let (s, k) = setup();
        let e = EventData::new("Zahnarzt", z("20261222T150000"), z("20261222T154500"));
        let it = create_event(&s, &k, &e).unwrap();
        let before = snapshot(&s, &it.id).unwrap();
        move_event(&s, &it.id, None, z("20261223T090000"), Scope::All).unwrap();
        assert_eq!(starts(&s), vec!["23.12 09 Zahnarzt"]);
        let d = s.item(&it.id).unwrap().event().unwrap();
        assert_eq!((d.end.to_utc(&tz()) - d.start.to_utc(&tz())).num_minutes(), 45);
        revert(&s, before, &it.id).unwrap();
        assert_eq!(starts(&s), vec!["22.12 15 Zahnarzt"]);
        // Ende vor Beginn wird abgelehnt
        let mut bad = e.clone();
        bad.end = z("20261222T140000");
        assert!(create_event(&s, &k, &bad).is_err());
        // Duplizieren
        let dup = duplicate(&s, &it.id).unwrap();
        assert_ne!(dup.uid, it.uid);
        assert_eq!(starts(&s).len(), 2);
        // Löschen + Rückgängig
        let snap = snapshot(&s, &dup.id).unwrap();
        delete_event(&s, &dup.id, None, Scope::All).unwrap();
        assert_eq!(starts(&s).len(), 1);
        revert(&s, snap, &dup.id).unwrap();
        assert_eq!(starts(&s).len(), 2);
    }

    #[test]
    fn recurring_task_advances() {
        let (s, k) = setup();
        let mut t = TaskData::new("Müll rausbringen");
        t.due = Some(IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
        t.rrule = Some("FREQ=WEEKLY;COUNT=2".into());
        let it = create_task(&s, &k, &t).unwrap();
        set_task_done(&s, &it.id, true).unwrap();
        let d = s.item(&it.id).unwrap().task().unwrap();
        assert!(!d.is_done());
        assert_eq!(d.due, Some(IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap())));
        assert_eq!(d.rrule.as_deref(), Some("FREQ=WEEKLY;COUNT=1"));
        set_task_done(&s, &it.id, true).unwrap();
        assert!(s.item(&it.id).unwrap().task().unwrap().is_done());
        // Unteraufgaben werden mitgelöscht
        let mut child = TaskData::new("Kind");
        child.parent = Some(it.uid.clone());
        create_task(&s, &k, &child).unwrap();
        delete_task(&s, &it.id).unwrap();
        assert!(s.tasks(crate::store::TaskFilter::All).unwrap().is_empty());
    }
}
