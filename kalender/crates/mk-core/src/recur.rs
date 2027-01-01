// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Aufklappen wiederkehrender Termine in einzelne Vorkommen.
//!
//! Unterstützt RRULE, RDATE, EXDATE und geänderte Einzeltermine (RECURRENCE-ID).
//! Gegen manipulierte Regeln ist die Zahl der Vorkommen pro Abfrage begrenzt.

use chrono::{DateTime, Duration, Utc};
use rrule::{RRule, RRuleSet, Unvalidated};

use crate::ical::{Component, IcalTime};
use crate::model::{EventData, ItemKind};

/// Höchstzahl an Vorkommen eines Objekts pro Abfrage.
pub const MAX_INSTANCES: u16 = 2000;

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// Index der Komponente im VCALENDAR (Master oder Ausnahme).
    pub component: usize,
    pub start: IcalTime,
    pub end: IcalTime,
    /// Schlüssel des Vorkommens (RECURRENCE-ID) – bei Einzelterminen `None`.
    pub recurrence_id: Option<IcalTime>,
}

impl Instance {
    pub fn start_utc(&self, tz: &chrono_tz::Tz) -> DateTime<Utc> {
        self.start.to_utc(tz)
    }
    pub fn end_utc(&self, tz: &chrono_tz::Tz) -> DateTime<Utc> {
        self.end.to_utc(tz)
    }
}

fn key(t: &IcalTime, tz: &chrono_tz::Tz) -> i64 {
    t.to_utc(tz).timestamp()
}

fn rrule_tz(t: &IcalTime, default: &chrono_tz::Tz) -> rrule::Tz {
    match t {
        IcalTime::Utc(_) => rrule::Tz::UTC,
        IcalTime::Zoned(_, name) => rrule::Tz::Tz(crate::ical::resolve_tz(name).unwrap_or(*default)),
        _ => rrule::Tz::Tz(*default),
    }
}

/// Wandelt einen erzeugten Zeitpunkt zurück in die Form des DTSTART.
fn same_form(template: &IcalTime, dt: DateTime<rrule::Tz>) -> IcalTime {
    match template {
        IcalTime::Date(_) => IcalTime::Date(dt.date_naive()),
        IcalTime::Floating(_) => IcalTime::Floating(dt.naive_local()),
        IcalTime::Utc(_) => IcalTime::Utc(dt.with_timezone(&Utc)),
        IcalTime::Zoned(_, name) => IcalTime::Zoned(dt.naive_local(), name.clone()),
    }
}

/// Alle Vorkommen eines Kalenderobjekts, die den Zeitraum [from, to) berühren.
pub fn expand(cal: &Component, kind: ItemKind, from: DateTime<Utc>, to: DateTime<Utc>, tz: &chrono_tz::Tz) -> Vec<Instance> {
    let name = kind.component_name();
    let mut out = Vec::new();
    let mut overrides: Vec<(usize, EventData)> = Vec::new();
    let mut master: Option<(usize, EventData)> = None;

    for (i, c) in cal.children.iter().enumerate() {
        if c.name != name {
            continue;
        }
        let Some(d) = event_like(c, kind) else { continue };
        if d.recurrence_id.is_some() {
            overrides.push((i, d));
        } else if master.is_none() {
            master = Some((i, d));
        }
    }

    let overlaps = |s: &IcalTime, e: &IcalTime| {
        let su = s.to_utc(tz);
        let eu = e.to_utc(tz);
        // Termine ohne Dauer zählen, wenn ihr Beginn im Zeitraum liegt.
        if eu <= su { su >= from && su < to } else { su < to && eu > from }
    };

    let override_keys: Vec<i64> =
        overrides.iter().filter_map(|(_, d)| d.recurrence_id.as_ref().map(|r| key(r, tz))).collect();

    if let Some((idx, m)) = &master {
        let dur = m.end.to_utc(tz) - m.start.to_utc(tz);
        let dur_days = match (&m.start, &m.end) {
            (IcalTime::Date(a), IcalTime::Date(b)) => Some((*b - *a).num_days()),
            _ => None,
        };
        let end_for = |s: &IcalTime| match (s, dur_days) {
            (IcalTime::Date(d), Some(n)) => IcalTime::Date(*d + Duration::days(n)),
            _ => s.add(dur),
        };
        let exdates: Vec<i64> = m.exdates.iter().map(|e| key(e, tz)).collect();
        let excluded = |t: &IcalTime| {
            let k = key(t, tz);
            exdates.contains(&k) || override_keys.contains(&k)
        };

        let starts = match &m.rrule {
            Some(rule) => recurrence_starts(&m.start, rule, rdates(&cal.children[*idx]), from - dur, to, tz),
            None => None,
        };
        match starts {
            Some(list) => {
                for s in list {
                    if excluded(&s) {
                        continue;
                    }
                    let e = end_for(&s);
                    if overlaps(&s, &e) {
                        out.push(Instance { component: *idx, start: s.clone(), end: e, recurrence_id: Some(s) });
                    }
                }
            }
            None => {
                if !excluded(&m.start) && overlaps(&m.start, &m.end) {
                    out.push(Instance { component: *idx, start: m.start.clone(), end: m.end.clone(), recurrence_id: None });
                }
            }
        }
    }

    for (idx, d) in overrides {
        if d.status == "CANCELLED" {
            continue;
        }
        if overlaps(&d.start, &d.end) {
            out.push(Instance { component: idx, start: d.start.clone(), end: d.end.clone(), recurrence_id: d.recurrence_id.clone() });
        }
    }
    out.sort_by_key(|i| i.start.to_utc(tz));
    out
}

fn rdates(c: &Component) -> Vec<IcalTime> {
    let mut v = Vec::new();
    for p in c.props_named("RDATE") {
        if p.param("VALUE").is_some_and(|x| x.eq_ignore_ascii_case("PERIOD")) {
            continue;
        }
        for part in p.value.split(',') {
            let mut single = p.clone();
            single.value = part.trim().to_string();
            if let Ok(t) = IcalTime::from_property(&single) {
                v.push(t);
            }
        }
    }
    v
}

/// Startzeitpunkte einer Serie zwischen `from` und `to`. `None` bei ungültiger Regel
/// (dann wird der Termin als Einzeltermin behandelt).
fn recurrence_starts(
    start: &IcalTime,
    rule: &str,
    rdates: Vec<IcalTime>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    tz: &chrono_tz::Tz,
) -> Option<Vec<IcalTime>> {
    let rtz = rrule_tz(start, tz);
    let rule = normalize_rule(rule, start, tz);
    // 0, negative oder riesige Abstände sind ungültig (rrule rechnet mit u16).
    let interval: u16 = match rule_part(&rule, "INTERVAL") {
        Some(v) => v.parse().ok().filter(|n| *n >= 1)?,
        None => 1,
    };
    // Bei Serien ohne COUNT darf der Startpunkt um ganze Perioden nach vorn
    // geschoben werden. Das hält auch sehr alte oder sehr dichte Serien schnell.
    let effective_start = jump_start(start, &rule, interval, from, tz);
    let dtstart = effective_start.to_utc(tz).with_timezone(&rtz);
    let parsed: RRule<Unvalidated> = rule.parse().ok()?;
    let mut set: RRuleSet = match parsed.build(dtstart) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("ungültige Wiederholungsregel {rule:?}: {e}");
            return None;
        }
    };
    for r in &rdates {
        set = set.rdate(r.to_utc(tz).with_timezone(&rtz));
    }
    let from_r = (from - Duration::seconds(1)).with_timezone(&rtz);
    let to_r = to.with_timezone(&rtz);
    let mut out = Vec::new();
    // Harte Obergrenze für die Rechenschritte gegen manipulierte Regeln.
    for (steps, d) in set.into_iter().enumerate() {
        if steps >= MAX_STEPS || d >= to_r || out.len() >= MAX_INSTANCES as usize {
            break;
        }
        if d > from_r {
            out.push(same_form(start, d));
        }
    }
    Some(out)
}

/// Maximale Anzahl erzeugter Zeitpunkte, die pro Abfrage geprüft werden.
pub const MAX_STEPS: usize = 200_000;

fn rule_part<'a>(rule: &'a str, key: &str) -> Option<&'a str> {
    rule.split(';').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim().eq_ignore_ascii_case(key).then_some(v.trim())
    })
}

/// Verschiebt DTSTART um ganze Perioden nahe an `from` (nur bei Regeln ohne COUNT,
/// deren Muster sich mit jeder Periode exakt wiederholt).
fn jump_start(start: &IcalTime, rule: &str, interval: u16, from: DateTime<Utc>, tz: &chrono_tz::Tz) -> IcalTime {
    if rule_part(rule, "COUNT").is_some() {
        return start.clone();
    }
    let unit = match rule_part(rule, "FREQ").map(|f| f.to_ascii_uppercase()).as_deref() {
        Some("SECONDLY") => Duration::seconds(1),
        Some("MINUTELY") => Duration::minutes(1),
        Some("HOURLY") => Duration::hours(1),
        Some("DAILY") => Duration::days(1),
        // WEEKLY mit BYDAY wiederholt sich wochenweise; BYWEEKNO/BYYEARDAY gibt es nur bei YEARLY.
        Some("WEEKLY") => Duration::weeks(1),
        _ => return start.clone(),
    };
    // Bei Tages-/Wochenregeln in Ortszeit springen wir in Ortszeit (Sommerzeit bleibt korrekt).
    let period = unit * i32::from(interval);
    let gap = from - start.to_utc(tz) - Duration::days(8);
    if gap <= period {
        return start.clone();
    }
    let k = gap.num_seconds() / period.num_seconds().max(1);
    if unit < Duration::days(1) && !matches!(start, IcalTime::Utc(_)) {
        // Stunden-/Minutenregeln in Ortszeit: über Zeitumstellungen hinweg nicht exakt – nicht springen,
        // die Schrittgrenze schützt trotzdem.
        if k * period.num_seconds() > 86_400 * 180 {
            return start.clone();
        }
    }
    start.add(Duration::seconds(k * period.num_seconds()))
}

/// Passt UNTIL an die Form von DTSTART an (RFC 5545 verlangt das, viele Programme halten sich nicht daran).
fn normalize_rule(rule: &str, start: &IcalTime, tz: &chrono_tz::Tz) -> String {
    let parts: Vec<String> = rule
        .trim()
        .trim_start_matches("RRULE:")
        .split(';')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let Some(v) = p.strip_prefix("UNTIL=").or_else(|| p.strip_prefix("until=")) else {
                return p.to_string();
            };
            let until = if v.len() == 8 {
                crate::ical::parse_date(v).ok().map(|d| {
                    // Datum: Ende des Tages in der Ortszeit des Termins.
                    let local = d.and_hms_opt(23, 59, 59).unwrap();
                    match start {
                        IcalTime::Zoned(_, n) => crate::ical::local_to_utc(&crate::ical::resolve_tz(n).unwrap_or(*tz), local),
                        _ => crate::ical::local_to_utc(tz, local),
                    }
                })
            } else if let Some(s) = v.strip_suffix('Z') {
                crate::ical::parse_datetime(s).ok().map(|n| chrono::TimeZone::from_utc_datetime(&Utc, &n))
            } else {
                crate::ical::parse_datetime(v).ok().map(|n| crate::ical::local_to_utc(tz, n))
            };
            match until {
                Some(u) => format!("UNTIL={}", u.format("%Y%m%dT%H%M%SZ")),
                None => p.to_string(),
            }
        })
        .collect();
    parts.join(";")
}

/// Termin- oder aufgabenähnliche Sicht auf eine Komponente.
fn event_like(c: &Component, kind: ItemKind) -> Option<EventData> {
    match kind {
        ItemKind::Event => EventData::from_component(c),
        ItemKind::Task => {
            // Aufgaben erscheinen im Kalender an ihrem Fälligkeitstermin.
            let t = crate::model::TaskData::from_component(c)?;
            let at = t.due.clone().or(t.start.clone())?;
            let mut d = EventData::new(&t.summary, at.clone(), at);
            d.rrule = t.rrule;
            d.recurrence_id = c.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok());
            Some(d)
        }
    }
}

/// Zeitspanne, die ein Objekt insgesamt belegen kann (für die Datenbank-Vorauswahl).
/// Liefert (Beginn, Ende) als Unix-Zeit; unendliche Serien enden bei `i64::MAX`.
pub fn coverage(cal: &Component, kind: ItemKind, tz: &chrono_tz::Tz) -> Option<(i64, i64)> {
    let name = kind.component_name();
    let mut lo = i64::MAX;
    let mut hi = i64::MIN;
    for c in cal.children.iter().filter(|c| c.name == name) {
        let Some(d) = event_like(c, kind) else { continue };
        let s = d.start.to_utc(tz).timestamp();
        let e = d.end.to_utc(tz).timestamp().max(s);
        lo = lo.min(s);
        hi = hi.max(e);
        if let Some(rule) = &d.rrule {
            let r = rule.to_ascii_uppercase();
            if r.contains("COUNT=") || r.contains("UNTIL=") {
                // Endliche Serie: genau ausrechnen (begrenzt).
                let far = Utc::now() + Duration::days(365 * 200);
                let dur = d.end.to_utc(tz) - d.start.to_utc(tz);
                if let Some(list) = recurrence_starts(&d.start, rule, rdates(c), d.start.to_utc(tz), far, tz) {
                    if list.len() >= MAX_INSTANCES as usize {
                        hi = i64::MAX;
                    } else if let Some(last) = list.last() {
                        hi = hi.max((last.to_utc(tz) + dur).timestamp());
                    }
                }
            } else {
                hi = i64::MAX;
            }
        }
    }
    (lo != i64::MAX).then_some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ical::parse_calendar;
    use chrono::TimeZone;

    fn utc(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 0, 0, 0).unwrap()
    }

    const BERLIN: chrono_tz::Tz = chrono_tz::Europe::Berlin;

    #[test]
    fn weekly_with_exdate_and_override() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:y\r\nDTSTART;TZID=Europe/Berlin:20261201T180000\r\nDTEND;TZID=Europe/Berlin:20261201T190000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU\r\nEXDATE;TZID=Europe/Berlin:20261208T180000\r\nSUMMARY:Yoga\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:y\r\nRECURRENCE-ID;TZID=Europe/Berlin:20261215T180000\r\nDTSTART;TZID=Europe/Berlin:20261216T190000\r\nDTEND;TZID=Europe/Berlin:20261216T200000\r\nSUMMARY:Yoga (verschoben)\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let cal = parse_calendar(src).unwrap();
        let inst = expand(&cal, ItemKind::Event, utc(2026, 12, 1), utc(2027, 1, 1), &BERLIN);
        let days: Vec<String> = inst.iter().map(|i| i.start.to_tz(&BERLIN).format("%d.%H").to_string()).collect();
        // 1., (8. ausgenommen), 15. verschoben auf 16., 22., 29.
        assert_eq!(days, vec!["01.18", "16.19", "22.18", "29.18"]);
        // Sommerzeit-Wechsel: Ortszeit bleibt 18 Uhr
        let summer = expand(&cal, ItemKind::Event, utc(2027, 6, 1), utc(2027, 6, 9), &BERLIN);
        assert_eq!(summer[0].start.to_tz(&BERLIN).format("%H:%M").to_string(), "18:00");
    }

    #[test]
    fn allday_multiday_and_until_date() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:w\r\nDTSTART;VALUE=DATE:20261225\r\nDTEND;VALUE=DATE:20261227\r\nRRULE:FREQ=YEARLY;UNTIL=20281231\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let cal = parse_calendar(src).unwrap();
        let inst = expand(&cal, ItemKind::Event, utc(2026, 1, 1), utc(2040, 1, 1), &BERLIN);
        assert_eq!(inst.len(), 3);
        assert!(inst[0].start.is_date());
        assert_eq!(inst[0].end, IcalTime::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap()));
        let cov = coverage(&cal, ItemKind::Event, &BERLIN).unwrap();
        assert!(cov.1 < i64::MAX);
        // Ein Termin, der über die Abfragegrenze ragt, wird gefunden.
        let part = expand(&cal, ItemKind::Event, Utc.with_ymd_and_hms(2026, 12, 26, 12, 0, 0).unwrap(), utc(2026, 12, 27), &BERLIN);
        assert_eq!(part.len(), 1);
    }

    #[test]
    fn hostile_rule_is_bounded() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:h\r\nDTSTART:20000101T000000Z\r\nRRULE:FREQ=SECONDLY\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let cal = parse_calendar(src).unwrap();
        let t = std::time::Instant::now();
        let inst = expand(&cal, ItemKind::Event, utc(2026, 1, 1), utc(2027, 1, 1), &BERLIN);
        assert!(inst.len() <= MAX_INSTANCES as usize);
        assert!(t.elapsed().as_secs() < 5);
        assert_eq!(coverage(&cal, ItemKind::Event, &BERLIN).unwrap().1, i64::MAX);
    }

    #[test]
    fn broken_rule_falls_back_to_single() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART:20261224T100000Z\r\nDTEND:20261224T110000Z\r\nRRULE:FREQ=UNSINN\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let cal = parse_calendar(src).unwrap();
        let inst = expand(&cal, ItemKind::Event, utc(2026, 12, 1), utc(2027, 1, 1), &BERLIN);
        assert_eq!(inst.len(), 1);
    }

    #[test]
    fn extreme_regeln_stuerzen_nicht_ab() {
        let intervalle = ["0", "-1", "1", "65535", "65536", "2147483647", "2147483648", "4294967295", "4294967296", "715827883", "9223372036854775807", "99999999999999999999", "ä", ""];
        for start in ["DTSTART:19700101T000000Z", "DTSTART;TZID=Europe/Berlin:19700101T000000", "DTSTART;VALUE=DATE:19700101"] {
            for freq in ["SECONDLY", "MINUTELY", "HOURLY", "DAILY", "WEEKLY", "MONTHLY", "YEARLY"] {
                for i in intervalle {
                    for rest in ["", ";COUNT=3", ";UNTIL=20270101", ";BYDAY=ÄÖ", ";UNTIL=2027010ä"] {
                        let src = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:i\r\n{start}\r\nRRULE:FREQ={freq};INTERVAL={i}{rest}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
                        let cal = parse_calendar(&src).unwrap();
                        // Es genügt, dass nichts abstürzt; jede Fassung bleibt an ihrem Beginn sichtbar.
                        expand(&cal, ItemKind::Event, utc(2026, 1, 1), utc(2026, 1, 2), &BERLIN);
                        let am_beginn = expand(&cal, ItemKind::Event, utc(1969, 12, 31), utc(1970, 1, 2), &BERLIN);
                        assert!(!am_beginn.is_empty(), "{src}");
                    }
                }
            }
        }
        // Grosses, aber gültiges Intervall: springt richtig
        let cal = parse_calendar("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:i\r\nDTSTART:19700101T000000Z\r\nRRULE:FREQ=DAILY;INTERVAL=1000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let tage: Vec<i64> = expand(&cal, ItemKind::Event, utc(2020, 1, 1), utc(2027, 1, 1), &BERLIN).iter().map(|i| i.start_utc(&BERLIN).timestamp() / 86_400).collect();
        assert_eq!(tage, [19_000, 20_000]);
    }
}
