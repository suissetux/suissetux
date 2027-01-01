// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Termine (VEVENT) und Aufgaben (VTODO) als bearbeitbare Daten.
//!
//! `from_component` liest die Felder, die die App kennt. `apply_to` schreibt sie
//! zurück in die ursprüngliche Komponente und lässt alles andere unverändert.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::ical::{self, Component, IcalTime, Property};

pub const PRODID: &str = "-//SuiCalendar//SuiCalendar 0.1//DE";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemKind {
    Event,
    Task,
}

impl ItemKind {
    pub fn component_name(self) -> &'static str {
        match self {
            ItemKind::Event => "VEVENT",
            ItemKind::Task => "VTODO",
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Event => "event",
            ItemKind::Task => "task",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "event" => Some(ItemKind::Event),
            "task" => Some(ItemKind::Task),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------ Erinnerungen

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlarmTrigger {
    /// Relativ zum Beginn (oder Ende, wenn `related_end`); negativ = vorher.
    Relative { offset_secs: i64, related_end: bool },
    Absolute(DateTime<Utc>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub trigger: AlarmTrigger,
    pub action: String,
    pub description: Option<String>,
}

impl Alarm {
    pub fn before_minutes(min: i64) -> Self {
        Alarm {
            trigger: AlarmTrigger::Relative { offset_secs: -min * 60, related_end: false },
            action: "DISPLAY".into(),
            description: None,
        }
    }

    pub fn from_component(c: &Component) -> Option<Self> {
        let trig = c.prop("TRIGGER")?;
        let trigger = if trig.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME")) {
            match IcalTime::from_property(trig).ok()? {
                IcalTime::Utc(u) => AlarmTrigger::Absolute(u),
                other => AlarmTrigger::Absolute(other.to_utc(&chrono_tz::UTC)),
            }
        } else {
            let d = ical::parse_duration(&trig.value).ok()?;
            AlarmTrigger::Relative {
                offset_secs: d.num_seconds(),
                related_end: trig.param("RELATED").is_some_and(|r| r.eq_ignore_ascii_case("END")),
            }
        };
        Some(Alarm {
            trigger,
            action: c.prop("ACTION").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_else(|| "DISPLAY".into()),
            description: c.text("DESCRIPTION"),
        })
    }

    pub fn to_component(&self, fallback_text: &str) -> Component {
        let mut c = Component::new("VALARM");
        c.push(Property::new("ACTION", if self.action.is_empty() { "DISPLAY" } else { &self.action }));
        match &self.trigger {
            AlarmTrigger::Relative { offset_secs, related_end } => {
                let mut p = Property::new("TRIGGER", ical::format_duration(Duration::seconds(*offset_secs)));
                if *related_end {
                    p.set_param("RELATED", "END");
                }
                c.push(p);
            }
            AlarmTrigger::Absolute(u) => {
                c.push(Property::new("TRIGGER", u.format("%Y%m%dT%H%M%SZ").to_string()).with_param("VALUE", "DATE-TIME"))
            }
        }
        c.push(Property::text("DESCRIPTION", self.description.as_deref().unwrap_or(fallback_text)));
        c
    }

    /// Minuten vor Beginn, falls die Erinnerung so ausgedrückt werden kann.
    pub fn minutes_before(&self) -> Option<i64> {
        match self.trigger {
            AlarmTrigger::Relative { offset_secs, related_end: false } if offset_secs <= 0 => Some(-offset_secs / 60),
            _ => None,
        }
    }
}

fn read_alarms(c: &Component) -> Vec<Alarm> {
    c.children_named("VALARM").filter_map(Alarm::from_component).collect()
}

/// Ersetzt die VALARM-Kinder nur, wenn sich die Erinnerungen wirklich geändert haben.
fn write_alarms(c: &mut Component, alarms: &[Alarm], summary: &str) {
    if read_alarms(c) == alarms {
        return;
    }
    c.children.retain(|ch| ch.name != "VALARM");
    for a in alarms {
        c.children.push(a.to_component(summary));
    }
}

// ------------------------------------------------------------------ Teilnehmer

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attendee {
    pub email: String,
    pub name: Option<String>,
    /// NEEDS-ACTION, ACCEPTED, DECLINED, TENTATIVE, DELEGATED
    pub partstat: String,
    pub role: String,
}

fn read_attendees(c: &Component) -> Vec<Attendee> {
    c.props_named("ATTENDEE")
        .map(|p| Attendee {
            email: p.value.trim().trim_start_matches("mailto:").trim_start_matches("MAILTO:").to_string(),
            name: p.param("CN").map(str::to_string),
            partstat: p.param("PARTSTAT").unwrap_or("NEEDS-ACTION").to_ascii_uppercase(),
            role: p.param("ROLE").unwrap_or("REQ-PARTICIPANT").to_ascii_uppercase(),
        })
        .collect()
}

fn write_attendees(c: &mut Component, list: &[Attendee]) {
    if read_attendees(c) == list {
        return;
    }
    // Vorhandene Einträge mit gleicher Adresse behalten ihre übrigen Parameter (RSVP, CUTYPE …).
    let old: Vec<Property> = c.props_named("ATTENDEE").cloned().collect();
    c.remove("ATTENDEE");
    for a in list {
        let mut p = old
            .iter()
            .find(|o| o.value.to_ascii_lowercase().ends_with(&a.email.to_ascii_lowercase()))
            .cloned()
            .unwrap_or_else(|| Property::new("ATTENDEE", format!("mailto:{}", a.email)));
        p.value = format!("mailto:{}", a.email);
        match &a.name {
            Some(n) if !n.is_empty() => p.set_param("CN", n),
            _ => p.remove_param("CN"),
        }
        p.set_param("PARTSTAT", &a.partstat);
        p.set_param("ROLE", &a.role);
        c.push(p);
    }
}

// ------------------------------------------------------------------ Gemeinsam

fn read_time(c: &Component, name: &str) -> Option<IcalTime> {
    c.prop(name).and_then(|p| IcalTime::from_property(p).ok())
}

fn write_time(c: &mut Component, name: &str, t: Option<&IcalTime>) {
    match t {
        Some(t) => {
            if read_time(c, name).as_ref() != Some(t) {
                c.set(t.to_property(name));
            }
        }
        None => c.remove(name),
    }
}

fn read_categories(c: &Component) -> Vec<String> {
    c.props_named("CATEGORIES").flat_map(|p| ical::split_list(&p.value)).collect()
}

fn write_categories(c: &mut Component, cats: &[String]) {
    if read_categories(c) == cats {
        return;
    }
    c.remove("CATEGORIES");
    if !cats.is_empty() {
        let v: Vec<String> = cats.iter().map(|s| ical::escape_text(s)).collect();
        c.push(Property::new("CATEGORIES", v.join(",")));
    }
}

fn read_exdates(c: &Component) -> Vec<IcalTime> {
    let mut out = Vec::new();
    for p in c.props_named("EXDATE") {
        for v in p.value.split(',') {
            let mut single = p.clone();
            single.value = v.trim().to_string();
            if let Ok(t) = IcalTime::from_property(&single) {
                out.push(t);
            }
        }
    }
    out
}

fn write_exdates(c: &mut Component, list: &[IcalTime]) {
    if read_exdates(c) == list {
        return;
    }
    c.remove("EXDATE");
    for t in list {
        c.push(t.to_property("EXDATE"));
    }
}

fn now_stamp() -> String {
    Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

fn touch(c: &mut Component, bump_sequence: bool) {
    let stamp = now_stamp();
    c.set(Property::new("DTSTAMP", stamp.clone()));
    c.set(Property::new("LAST-MODIFIED", stamp));
    if bump_sequence {
        let seq = c.prop("SEQUENCE").and_then(|p| p.value.trim().parse::<i64>().ok()).unwrap_or(0);
        c.set(Property::new("SEQUENCE", (seq + 1).to_string()));
    }
}

pub fn new_uid() -> String {
    format!("{}@suicalendar", uuid::Uuid::new_v4())
}

/// Leeres VCALENDAR-Gerüst.
pub fn new_calendar() -> Component {
    let mut cal = Component::new("VCALENDAR");
    cal.push(Property::new("VERSION", "2.0"));
    cal.push(Property::new("PRODID", PRODID));
    cal
}

// ------------------------------------------------------------------ Termin

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventData {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub description: String,
    pub start: IcalTime,
    pub end: IcalTime,
    pub rrule: Option<String>,
    pub exdates: Vec<IcalTime>,
    pub recurrence_id: Option<IcalTime>,
    pub alarms: Vec<Alarm>,
    /// CONFIRMED, TENTATIVE, CANCELLED
    pub status: String,
    /// true = „frei“ (TRANSPARENT), false = „beschäftigt“
    pub transparent: bool,
    /// PUBLIC, PRIVATE, CONFIDENTIAL
    pub class: String,
    pub url: String,
    pub categories: Vec<String>,
    /// CSS3-Farbname oder #rrggbb (RFC 7986 COLOR)
    pub color: Option<String>,
    pub organizer: Option<String>,
    pub attendees: Vec<Attendee>,
}

impl EventData {
    pub fn new(summary: &str, start: IcalTime, end: IcalTime) -> Self {
        EventData {
            uid: new_uid(),
            summary: summary.to_string(),
            location: String::new(),
            description: String::new(),
            start,
            end,
            rrule: None,
            exdates: Vec::new(),
            recurrence_id: None,
            alarms: Vec::new(),
            status: "CONFIRMED".into(),
            transparent: false,
            class: "PUBLIC".into(),
            url: String::new(),
            categories: Vec::new(),
            color: None,
            organizer: None,
            attendees: Vec::new(),
        }
    }

    pub fn is_all_day(&self) -> bool {
        self.start.is_date()
    }

    pub fn from_component(c: &Component) -> Option<Self> {
        let start = read_time(c, "DTSTART")?;
        let end = match read_time(c, "DTEND") {
            Some(e) => e,
            None => match c.prop("DURATION").and_then(|p| ical::parse_duration(&p.value).ok()) {
                Some(d) => start.add(d),
                // RFC 5545: ohne Ende dauert ein Datumstermin einen Tag, sonst 0.
                None if start.is_date() => start.add(Duration::days(1)),
                None => start.clone(),
            },
        };
        Some(EventData {
            uid: c.text("UID").unwrap_or_default(),
            summary: c.text("SUMMARY").unwrap_or_default(),
            location: c.text("LOCATION").unwrap_or_default(),
            description: c.text("DESCRIPTION").unwrap_or_default(),
            start,
            end,
            rrule: c.prop("RRULE").map(|p| p.value.trim().to_string()),
            exdates: read_exdates(c),
            recurrence_id: read_time(c, "RECURRENCE-ID"),
            alarms: read_alarms(c),
            status: c.prop("STATUS").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_else(|| "CONFIRMED".into()),
            transparent: c.prop("TRANSP").is_some_and(|p| p.value.trim().eq_ignore_ascii_case("TRANSPARENT")),
            class: c.prop("CLASS").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_else(|| "PUBLIC".into()),
            url: c.prop("URL").map(|p| p.value.trim().to_string()).unwrap_or_default(),
            categories: read_categories(c),
            color: c.prop("COLOR").map(|p| p.value.trim().to_string()),
            organizer: c.prop("ORGANIZER").map(|p| p.value.trim().trim_start_matches("mailto:").to_string()),
            attendees: read_attendees(c),
        })
    }

    /// Schreibt die Daten in eine vorhandene (oder neue) VEVENT-Komponente.
    pub fn apply_to(&self, c: &mut Component) {
        let old = EventData::from_component(c);
        let significant = old.as_ref().is_none_or(|o| {
            o.start != self.start || o.end != self.end || o.rrule != self.rrule || o.location != self.location
        });
        c.set_text("UID", &self.uid);
        c.set_text("SUMMARY", &self.summary);
        c.set_opt_text("LOCATION", Some(&self.location));
        c.set_opt_text("DESCRIPTION", Some(&self.description));
        write_time(c, "DTSTART", Some(&self.start));
        // DTEND statt DURATION verwenden – das verstehen alle Gegenstellen.
        c.remove("DURATION");
        write_time(c, "DTEND", Some(&self.end));
        match &self.rrule {
            Some(r) if !r.is_empty() => {
                if c.prop("RRULE").map(|p| p.value.trim()) != Some(r.as_str()) {
                    c.set(Property::new("RRULE", r.clone()));
                }
            }
            _ => c.remove("RRULE"),
        }
        write_exdates(c, &self.exdates);
        write_time(c, "RECURRENCE-ID", self.recurrence_id.as_ref());
        set_enum(c, "STATUS", &self.status, "CONFIRMED");
        set_enum(c, "CLASS", &self.class, "PUBLIC");
        if self.transparent {
            c.set(Property::new("TRANSP", "TRANSPARENT"));
        } else if c.prop("TRANSP").is_some() {
            c.set(Property::new("TRANSP", "OPAQUE"));
        }
        match self.url.trim() {
            "" => c.remove("URL"),
            u => {
                if c.prop("URL").map(|p| p.value.trim()) != Some(u) {
                    c.set(Property::new("URL", u))
                }
            }
        }
        write_categories(c, &self.categories);
        match &self.color {
            Some(col) if !col.is_empty() => c.set(Property::new("COLOR", col.clone())),
            _ => c.remove("COLOR"),
        }
        write_attendees(c, &self.attendees);
        write_alarms(c, &self.alarms, &self.summary);
        touch(c, significant);
    }

    /// Erzeugt ein vollständiges VCALENDAR für einen neuen Termin.
    pub fn to_new_calendar(&self) -> Component {
        let mut cal = new_calendar();
        let mut ev = Component::new("VEVENT");
        ev.push(Property::new("CREATED", now_stamp()));
        self.apply_to(&mut ev);
        cal.children.push(ev);
        cal
    }
}

fn set_enum(c: &mut Component, name: &str, value: &str, default: &str) {
    let v = value.trim().to_ascii_uppercase();
    if v.is_empty() || (v == default && c.prop(name).is_none()) {
        return;
    }
    if c.prop(name).map(|p| p.value.trim().to_ascii_uppercase()) != Some(v.clone()) {
        c.set(Property::new(name, v));
    }
}

// ------------------------------------------------------------------ Aufgabe

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskData {
    pub uid: String,
    pub summary: String,
    pub description: String,
    pub location: String,
    pub due: Option<IcalTime>,
    pub start: Option<IcalTime>,
    pub completed: Option<DateTime<Utc>>,
    /// NEEDS-ACTION, IN-PROCESS, COMPLETED, CANCELLED
    pub status: String,
    pub percent: u8,
    /// 0 = keine, 1 = höchste … 9 = niedrigste
    pub priority: u8,
    /// UID der übergeordneten Aufgabe (RELATED-TO;RELTYPE=PARENT)
    pub parent: Option<String>,
    pub categories: Vec<String>,
    pub alarms: Vec<Alarm>,
    pub rrule: Option<String>,
    pub url: String,
    pub class: String,
    pub sort_order: Option<i64>,
}

impl TaskData {
    pub fn new(summary: &str) -> Self {
        TaskData {
            uid: new_uid(),
            summary: summary.to_string(),
            description: String::new(),
            location: String::new(),
            due: None,
            start: None,
            completed: None,
            status: "NEEDS-ACTION".into(),
            percent: 0,
            priority: 0,
            parent: None,
            categories: Vec::new(),
            alarms: Vec::new(),
            rrule: None,
            url: String::new(),
            class: "PUBLIC".into(),
            sort_order: None,
        }
    }

    pub fn is_done(&self) -> bool {
        self.status == "COMPLETED" || self.completed.is_some()
    }

    pub fn set_done(&mut self, done: bool) {
        if done {
            self.status = "COMPLETED".into();
            self.percent = 100;
            self.completed = Some(Utc::now());
        } else {
            self.status = "NEEDS-ACTION".into();
            self.percent = 0;
            self.completed = None;
        }
    }

    pub fn from_component(c: &Component) -> Option<Self> {
        if !c.name.eq_ignore_ascii_case("VTODO") {
            return None;
        }
        let parent = c
            .props_named("RELATED-TO")
            .find(|p| p.param("RELTYPE").is_none_or(|t| t.eq_ignore_ascii_case("PARENT")))
            .map(|p| p.text_value());
        let start = read_time(c, "DTSTART");
        let due = read_time(c, "DUE").or_else(|| {
            let d = c.prop("DURATION").and_then(|p| ical::parse_duration(&p.value).ok())?;
            start.as_ref().map(|s| s.add(d))
        });
        Some(TaskData {
            uid: c.text("UID").unwrap_or_default(),
            summary: c.text("SUMMARY").unwrap_or_default(),
            description: c.text("DESCRIPTION").unwrap_or_default(),
            location: c.text("LOCATION").unwrap_or_default(),
            due,
            start,
            completed: read_time(c, "COMPLETED").map(|t| t.to_utc(&chrono_tz::UTC)),
            status: c.prop("STATUS").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_else(|| "NEEDS-ACTION".into()),
            percent: c.prop("PERCENT-COMPLETE").and_then(|p| p.value.trim().parse().ok()).unwrap_or(0).min(100),
            priority: c.prop("PRIORITY").and_then(|p| p.value.trim().parse().ok()).unwrap_or(0).min(9),
            parent,
            categories: read_categories(c),
            alarms: read_alarms(c),
            rrule: c.prop("RRULE").map(|p| p.value.trim().to_string()),
            url: c.prop("URL").map(|p| p.value.trim().to_string()).unwrap_or_default(),
            class: c.prop("CLASS").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_else(|| "PUBLIC".into()),
            sort_order: c.prop("X-APPLE-SORT-ORDER").and_then(|p| p.value.trim().parse().ok()),
        })
    }

    pub fn apply_to(&self, c: &mut Component) {
        c.set_text("UID", &self.uid);
        c.set_text("SUMMARY", &self.summary);
        c.set_opt_text("DESCRIPTION", Some(&self.description));
        c.set_opt_text("LOCATION", Some(&self.location));
        c.remove("DURATION");
        write_time(c, "DUE", self.due.as_ref());
        write_time(c, "DTSTART", self.start.as_ref());
        match self.completed {
            Some(u) => {
                if read_time(c, "COMPLETED").map(|t| t.to_utc(&chrono_tz::UTC)) != Some(u) {
                    c.set(IcalTime::Utc(u).to_property("COMPLETED"))
                }
            }
            None => c.remove("COMPLETED"),
        }
        set_enum(c, "STATUS", &self.status, "");
        if self.percent > 0 || c.prop("PERCENT-COMPLETE").is_some() {
            c.set(Property::new("PERCENT-COMPLETE", self.percent.min(100).to_string()));
        }
        if self.priority > 0 {
            c.set(Property::new("PRIORITY", self.priority.min(9).to_string()));
        } else {
            c.remove("PRIORITY");
        }
        // RELATED-TO mit anderen RELTYPE (SIBLING, CHILD) bleiben erhalten.
        c.props.retain(|p| {
            !(p.name == "RELATED-TO" && p.param("RELTYPE").is_none_or(|t| t.eq_ignore_ascii_case("PARENT")))
        });
        if let Some(parent) = &self.parent {
            if !parent.is_empty() {
                c.push(Property::text("RELATED-TO", parent).with_param("RELTYPE", "PARENT"));
            }
        }
        write_categories(c, &self.categories);
        match &self.rrule {
            Some(r) if !r.is_empty() => c.set(Property::new("RRULE", r.clone())),
            _ => c.remove("RRULE"),
        }
        match self.url.trim() {
            "" => c.remove("URL"),
            u => c.set(Property::new("URL", u)),
        }
        set_enum(c, "CLASS", &self.class, "PUBLIC");
        match self.sort_order {
            Some(s) => c.set(Property::new("X-APPLE-SORT-ORDER", s.to_string())),
            None => c.remove("X-APPLE-SORT-ORDER"),
        }
        write_alarms(c, &self.alarms, &self.summary);
        touch(c, false);
    }

    pub fn to_new_calendar(&self) -> Component {
        let mut cal = new_calendar();
        let mut t = Component::new("VTODO");
        t.push(Property::new("CREATED", now_stamp()));
        self.apply_to(&mut t);
        cal.children.push(t);
        cal
    }
}

// ------------------------------------------------------------------ Hilfen für Kalenderobjekte

/// Liefert die Hauptkomponente (ohne RECURRENCE-ID) eines Kalenderobjekts.
pub fn master<'a>(cal: &'a Component, kind: ItemKind) -> Option<&'a Component> {
    let name = kind.component_name();
    cal.children_named(name)
        .find(|c| c.prop("RECURRENCE-ID").is_none())
        .or_else(|| cal.children_named(name).next())
}

pub fn master_mut<'a>(cal: &'a mut Component, kind: ItemKind) -> Option<&'a mut Component> {
    let name = kind.component_name();
    let idx = cal
        .children
        .iter()
        .position(|c| c.name == name && c.prop("RECURRENCE-ID").is_none())
        .or_else(|| cal.children.iter().position(|c| c.name == name))?;
    Some(&mut cal.children[idx])
}

/// Bestimmt Art und UID eines Kalenderobjekts.
pub fn detect(cal: &Component) -> Option<(ItemKind, String)> {
    for kind in [ItemKind::Event, ItemKind::Task] {
        if let Some(m) = master(cal, kind) {
            return Some((kind, m.text("UID").unwrap_or_default()));
        }
    }
    None
}

/// Teilt eine beliebige .ics-Datei (Import, Abonnement) in einzelne Kalenderobjekte
/// pro UID auf. Benötigte VTIMEZONE-Komponenten werden mitkopiert.
/// Stabile UID für Einträge ohne UID (z. B. in manchen Abonnements): Hash über Typ,
/// Beginn, Titel und Wiederholungs-ID, damit derselbe Eintrag bei jedem Abruf dieselbe UID erhält.
fn stable_uid(c: &Component) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [Some(c.name.clone()), c.prop("DTSTART").map(|p| p.value.clone()), c.text("SUMMARY"), c.prop("RECURRENCE-ID").map(|p| p.value.clone()), c.prop("DUE").map(|p| p.value.clone())] {
        for b in part.unwrap_or_default().bytes().chain(std::iter::once(0u8)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    // Der Zusatz bleibt, damit übernommene Einträge ohne UID ihre Kennung behalten.
    format!("{h:016x}@mint-kalender.stabil")
}

pub fn split_objects(cal: &Component) -> Vec<Component> {
    let tzs: Vec<&Component> = cal.children_named("VTIMEZONE").collect();
    let mut groups: Vec<(String, Component)> = Vec::new();
    for child in &cal.children {
        if child.name != "VEVENT" && child.name != "VTODO" {
            continue;
        }
        let uid = child.text("UID").filter(|u| !u.is_empty()).unwrap_or_else(|| stable_uid(child));
        let mut child = child.clone();
        if child.prop("UID").is_none() {
            child.push(Property::text("UID", &uid));
        }
        if let Some(g) = groups.iter_mut().find(|(u, _)| *u == uid) {
            g.1.children.push(child);
        } else {
            let mut obj = new_calendar();
            for tz in &tzs {
                obj.children.push((*tz).clone());
            }
            obj.children.push(child);
            groups.push((uid, obj));
        }
    }
    groups.into_iter().map(|(_, c)| c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn dt(s: &str) -> IcalTime {
        IcalTime::Zoned(ical::parse_datetime(s).unwrap(), "Europe/Berlin".into())
    }

    #[test]
    fn event_roundtrip_keeps_unknown() {
        let src = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nBEGIN:VEVENT\r\nUID:u1\r\nDTSTART;TZID=Europe/Berlin:20261222T150000\r\nDTEND;TZID=Europe/Berlin:20261222T154500\r\nSUMMARY:Zahnarzt\r\nX-GOOGLE-CONFERENCE:https://meet.example\r\nATTENDEE;RSVP=TRUE;CN=Lea;PARTSTAT=NEEDS-ACTION:mailto:lea@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut cal = ical::parse_calendar(src).unwrap();
        let ev = master_mut(&mut cal, ItemKind::Event).unwrap();
        let mut d = EventData::from_component(ev).unwrap();
        assert_eq!(d.summary, "Zahnarzt");
        d.summary = "Zahnarzt Dr. Keller".into();
        d.alarms.push(Alarm::before_minutes(15));
        d.attendees[0].partstat = "ACCEPTED".into();
        d.apply_to(ev);
        let out = cal.to_ics();
        assert!(out.contains("X-GOOGLE-CONFERENCE:https://meet.example"));
        assert!(out.contains("RSVP=TRUE"));
        assert!(out.contains("PARTSTAT=ACCEPTED"));
        assert!(out.contains("TRIGGER:-PT15M"));
        let back = EventData::from_component(master(&ical::parse_calendar(&out).unwrap(), ItemKind::Event).unwrap()).unwrap();
        assert_eq!(back.summary, "Zahnarzt Dr. Keller");
        assert_eq!(back.alarms[0].minutes_before(), Some(15));
        assert_eq!(back.start, dt("20261222T150000"));
    }

    #[test]
    fn duration_and_allday_end() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20261224\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART:20261224T100000Z\r\nDURATION:PT90M\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let cal = ical::parse_calendar(src).unwrap();
        let a = EventData::from_component(&cal.children[0]).unwrap();
        assert_eq!(a.end, IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()));
        let b = EventData::from_component(&cal.children[1]).unwrap();
        assert_eq!((b.end.to_utc(&chrono_tz::UTC) - b.start.to_utc(&chrono_tz::UTC)).num_minutes(), 90);
    }

    #[test]
    fn task_roundtrip() {
        let mut t = TaskData::new("Steuerunterlagen; sortieren");
        t.due = Some(IcalTime::Date(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()));
        t.priority = 1;
        t.parent = Some("eltern@x".into());
        t.categories = vec!["Zuhause".into()];
        let cal = t.to_new_calendar();
        let txt = cal.to_ics();
        assert!(txt.contains("SUMMARY:Steuerunterlagen\\; sortieren"));
        assert!(txt.contains("RELATED-TO;RELTYPE=PARENT:eltern@x"));
        let mut back = TaskData::from_component(master(&cal, ItemKind::Task).unwrap()).unwrap();
        assert_eq!(back, TaskData { ..back.clone() });
        assert_eq!(back.summary, t.summary);
        back.set_done(true);
        let mut cal2 = cal.clone();
        back.apply_to(master_mut(&mut cal2, ItemKind::Task).unwrap());
        let txt2 = cal2.to_ics();
        assert!(txt2.contains("STATUS:COMPLETED"));
        assert!(txt2.contains("PERCENT-COMPLETE:100"));
        assert!(txt2.contains("COMPLETED:"));
    }

    #[test]
    fn split_import() {
        let src = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261224T100000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20261231T100000Z\r\nDTSTART:20261231T120000Z\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nSUMMARY:ohne uid\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let objs = split_objects(&ical::parse_calendar(src).unwrap());
        assert_eq!(objs.len(), 2);
        assert_eq!(objs[0].children.len(), 3);
        assert_eq!(detect(&objs[1]).unwrap().0, ItemKind::Task);
        assert!(!detect(&objs[1]).unwrap().1.is_empty());
    }

    #[test]
    fn stable_uid_without_uid() {
        let src = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nBEGIN:VEVENT\r\nDTSTART:20261224T180000Z\r\nSUMMARY:Bescherung\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261225T180000Z\r\nSUMMARY:Essen\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let a = split_objects(&crate::ical::parse_calendar(src).unwrap());
        let b = split_objects(&crate::ical::parse_calendar(src).unwrap());
        let ua: Vec<_> = a.iter().map(|o| o.children[0].text("UID").unwrap()).collect();
        let ub: Vec<_> = b.iter().map(|o| o.children[0].text("UID").unwrap()).collect();
        assert_eq!(ua, ub);
        assert_eq!(ua.len(), 2);
        assert_ne!(ua[0], ua[1]);
    }
}
