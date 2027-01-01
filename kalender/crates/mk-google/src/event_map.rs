// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Abbildung Google Event (JSON) ↔ iCalendar (VEVENT).
//!
//! Grundsatz (verlustfrei):
//! - Vom Server: Die Google-Felder werden in die vorhandene VEVENT-Komponente geschrieben
//!   ([`EventData::apply_to`]); Eigenschaften, die Google nicht kennt, bleiben erhalten.
//! - Zum Server: Aus dem ICS werden „abgeleitete Google-Felder“ berechnet ([`derive_event`]).
//!   Nur Felder, deren Ableitung sich gegenüber dem Stand beim letzten Abgleich geändert hat,
//!   überschreiben das gespeicherte Original-JSON ([`merge_changes`]). So bleiben
//!   `extendedProperties`, `conferenceData`, Anhänge usw. unverändert.
//! - Serie + Ausnahmen liegen in EINEM Kalenderobjekt (Master + RECURRENCE-ID-Komponenten).
//!   Abgesagte Einzeltermine werden als EXDATE beim Master geführt.

use mk_core::i18n::Tx;
use std::collections::BTreeMap;

use anyhow::{Result, anyhow};
use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, Utc};
use chrono_tz::Tz;
use mk_core::colors;
use mk_core::ical::{self, Component, IcalTime, Property};
use mk_core::model::{self, Alarm, AlarmTrigger, Attendee, EventData};
use serde_json::{Map, Value, json};

/// Kontext für die Abbildung eines Kalenders.
pub struct Ctx<'a> {
    /// Standard-Erinnerungen des Kalenders (für `reminders.useDefault`)
    pub defaults: &'a [Alarm],
    /// Zeitzone für schwebende Zeiten und Datumswerte (Einstellungen bzw. System)
    pub tz: Tz,
    /// Zeitzone des Google-Kalenders
    pub cal_tz: Option<String>,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

// ------------------------------------------------------------------ Zeiten

/// Google-Zeitobjekt (`{date}` oder `{dateTime, timeZone}`) → iCalendar-Zeit.
pub fn g_time(v: &Value, tz_hint: Option<&str>) -> Option<IcalTime> {
    if let Some(d) = v.get("date").and_then(Value::as_str) {
        return NaiveDate::parse_from_str(d, "%Y-%m-%d").ok().map(IcalTime::Date);
    }
    let dt = DateTime::parse_from_rfc3339(v.get("dateTime")?.as_str()?).ok()?;
    let name = v.get("timeZone").and_then(Value::as_str).filter(|t| !t.is_empty()).or(tz_hint);
    match name.and_then(ical::resolve_tz) {
        Some(tz) if tz != chrono_tz::UTC => Some(IcalTime::Zoned(dt.with_timezone(&tz).naive_local(), tz.name().to_string())),
        _ => Some(IcalTime::Utc(dt.with_timezone(&Utc))),
    }
}

/// iCalendar-Zeit → Google-Zeitobjekt. Schwebende Zeiten werden in `tz` gedeutet
/// (Google kennt keine schwebenden Zeiten). `need_tz`: Serien brauchen `timeZone`.
pub fn to_g_time(t: &IcalTime, tz: &Tz, need_tz: bool) -> Value {
    let zoned = |n: &chrono::NaiveDateTime, z: Tz| {
        let d = ical::local_to_tz(&z, *n);
        json!({"dateTime": d.to_rfc3339_opts(SecondsFormat::Secs, true), "timeZone": z.name()})
    };
    match t {
        IcalTime::Date(d) => json!({"date": d.format("%Y-%m-%d").to_string()}),
        IcalTime::Utc(u) => {
            let mut v = json!({"dateTime": u.to_rfc3339_opts(SecondsFormat::Secs, true)});
            if need_tz {
                v["timeZone"] = json!("UTC");
            }
            v
        }
        IcalTime::Zoned(n, name) => zoned(n, ical::resolve_tz(name).unwrap_or(*tz)),
        IcalTime::Floating(n) => zoned(n, *tz),
    }
}

/// Schlüssel einer Instanz wie in Google-Instanz-IDs: `20261224T080000Z` bzw. `20261224`.
pub fn instance_key(t: &IcalTime, tz: &Tz) -> String {
    match t {
        IcalTime::Date(d) => d.format("%Y%m%d").to_string(),
        other => other.to_utc(tz).format("%Y%m%dT%H%M%SZ").to_string(),
    }
}

fn g_key(v: &Value, tz: &Tz) -> Option<String> {
    g_time(v, None).map(|t| instance_key(&t, tz))
}

// ------------------------------------------------------------------ Hilfen

/// Sehr einfache HTML→Text-Umwandlung für Google-Beschreibungen (Google erlaubt HTML).
pub fn html_to_text(src: &str) -> String {
    if !src.contains('<') && !src.contains('&') {
        return src.to_string();
    }
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for t in chars.by_ref() {
                if t == '>' {
                    break;
                }
                if tag.len() < 32 {
                    tag.push(t.to_ascii_lowercase());
                }
            }
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let closing = tag.starts_with('/');
            match name.as_str() {
                "br" => out.push('\n'),
                "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "ul" | "ol" if closing => out.push('\n'),
                "li" => out.push_str("• "),
                _ => {}
            }
        } else if c == '&' {
            let mut ent = String::new();
            while let Some(&n) = chars.peek() {
                if n == ';' || ent.len() > 8 {
                    break;
                }
                ent.push(n);
                chars.next();
            }
            let rep = match ent.as_str() {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "#39" | "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => None,
            };
            match (rep, chars.peek()) {
                (Some(r), Some(';')) => {
                    chars.next();
                    out.push(r);
                }
                _ => {
                    out.push('&');
                    out.push_str(&ent);
                }
            }
        } else {
            out.push(c);
        }
    }
    out.trim_end().to_string()
}

fn looks_like_html(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    ["<br", "<p", "<a ", "<b>", "<i>", "<u>", "<ul", "<ol", "<li", "<div", "<span", "<strong", "<em"].iter().any(|t| l.contains(t))
}

/// Parst eine einzelne iCalendar-Zeile (z. B. `EXDATE;TZID=Europe/Berlin:20261224T090000`).
pub fn parse_prop(line: &str) -> Option<Property> {
    let clean: String = line.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    let src = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n{clean}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let cal = ical::parse_calendar(&src).ok()?;
    cal.children.first()?.props.first().cloned()
}

/// Eine Eigenschaft als iCalendar-Zeile (ungefaltet).
pub fn prop_line(p: &Property) -> String {
    let mut line = p.name.clone();
    for prm in &p.params {
        line.push(';');
        line.push_str(&prm.name);
        if !prm.values.is_empty() {
            line.push('=');
            let vals: Vec<String> = prm
                .values
                .iter()
                .map(|v| {
                    let v: String = v.chars().filter(|c| *c != '"' && *c != '\r' && *c != '\n').collect();
                    if v.contains([':', ';', ',']) { format!("\"{v}\"") } else { v }
                })
                .collect();
            line.push_str(&vals.join(","));
        }
    }
    line.push(':');
    line.push_str(&p.value);
    line
}

fn split_values(p: &Property) -> Vec<Property> {
    p.value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| {
            let mut single = p.clone();
            single.value = v.to_string();
            single
        })
        .collect()
}

fn alarm_from_minutes(min: i64, method: &str) -> Alarm {
    Alarm {
        trigger: AlarmTrigger::Relative { offset_secs: -min * 60, related_end: false },
        action: if method == "email" { "EMAIL".into() } else { "DISPLAY".into() },
        description: None,
    }
}

/// Google `defaultReminders`/`overrides` → Erinnerungen.
pub fn reminders_to_alarms(list: Option<&Value>) -> Vec<Alarm> {
    list.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    let min = r.get("minutes").and_then(Value::as_i64)?;
                    Some(alarm_from_minutes(min.clamp(0, 40320), s(r, "method")))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn event_alarms(ev: &Value, defaults: &[Alarm]) -> Vec<Alarm> {
    let r = ev.get("reminders");
    let use_default = r.and_then(|r| r.get("useDefault")).and_then(Value::as_bool).unwrap_or(true);
    if use_default { defaults.to_vec() } else { reminders_to_alarms(r.and_then(|r| r.get("overrides"))) }
}

fn color_hex(color_id: &str) -> Option<String> {
    colors::GOOGLE_EVENT_COLORS.iter().find(|(id, _, _)| *id == color_id).map(|(_, _, h)| h.to_string())
}

fn ics_status(g: &str) -> &'static str {
    match g {
        "tentative" => "TENTATIVE",
        "cancelled" => "CANCELLED",
        _ => "CONFIRMED",
    }
}

fn set_or_remove(c: &mut Component, name: &str, value: Option<&str>) {
    match value.filter(|v| !v.is_empty()) {
        Some(v) => c.set(Property::new(name, v)),
        None => c.remove(name),
    }
}

fn stamp(rfc: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(rfc).ok().map(|d| d.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string())
}

/// Eigene E-Mail-Adresse aus einem Event (Teilnehmer mit `self` oder Organisator mit `self`).
pub fn self_email(ev: &Value) -> Option<String> {
    ev.get("attendees")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|x| x.get("self").and_then(Value::as_bool) == Some(true)))
        .or_else(|| ev.get("organizer").filter(|o| o.get("self").and_then(Value::as_bool) == Some(true)))
        .and_then(|x| x.get("email").and_then(Value::as_str))
        .map(str::to_string)
}

// ------------------------------------------------------------------ Google → ICS

/// Schreibt ein Google-Event in eine VEVENT-Komponente. Unbekannte Eigenschaften bleiben.
pub fn apply_event(ev: &Value, comp: &mut Component, ctx: &Ctx, cancelled: &[IcalTime], master_tz: Option<&str>) {
    let hint = ev.pointer("/start/timeZone").and_then(Value::as_str).or(master_tz).or(ctx.cal_tz.as_deref());
    let start = ev
        .get("start")
        .and_then(|v| g_time(v, hint))
        .or_else(|| ev.get("originalStartTime").and_then(|v| g_time(v, hint)))
        .unwrap_or_else(|| IcalTime::Utc(Utc::now()));
    let end_hint = ev.pointer("/end/timeZone").and_then(Value::as_str).or(hint);
    let end = ev.get("end").and_then(|v| g_time(v, end_hint)).unwrap_or_else(|| {
        if start.is_date() { start.add(Duration::days(1)) } else { start.clone() }
    });

    let mut ed = EventData::from_component(comp).unwrap_or_else(|| EventData::new("", start.clone(), end.clone()));
    ed.uid = match s(ev, "iCalUID") {
        "" => format!("{}@google.com", s(ev, "id")),
        u => u.to_string(),
    };
    ed.summary = s(ev, "summary").to_string();
    ed.location = s(ev, "location").to_string();
    let desc = s(ev, "description");
    ed.description = html_to_text(desc);
    ed.start = start;
    ed.end = end;

    // Wiederholung
    let mut rrule = None;
    let mut exdates: Vec<IcalTime> = Vec::new();
    let mut others: Vec<Property> = Vec::new();
    for line in ev.get("recurrence").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        let Some(p) = parse_prop(line) else { continue };
        match p.name.as_str() {
            "RRULE" if rrule.is_none() => rrule = Some(p.value.trim().to_string()),
            "EXDATE" => exdates.extend(split_values(&p).iter().filter_map(|x| IcalTime::from_property(x).ok())),
            _ => others.push(p),
        }
    }
    for c in cancelled {
        if !exdates.contains(c) {
            exdates.push(c.clone());
        }
    }
    ed.rrule = rrule;
    ed.exdates = exdates;
    ed.recurrence_id = if ev.get("recurringEventId").is_some() {
        ev.get("originalStartTime").and_then(|v| g_time(v, master_tz.or(hint)))
    } else {
        None
    };

    ed.alarms = event_alarms(ev, ctx.defaults);
    ed.status = ics_status(s(ev, "status")).to_string();
    ed.transparent = s(ev, "transparency") == "transparent";
    ed.class = match s(ev, "visibility") {
        "private" => "PRIVATE",
        "confidential" => "CONFIDENTIAL",
        _ => "PUBLIC",
    }
    .to_string();
    let conference = ev
        .pointer("/conferenceData/entryPoints")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|e| s(e, "entryPointType") == "video"))
        .map(|e| s(e, "uri").to_string());
    ed.url = ev
        .pointer("/source/url")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| ev.get("hangoutLink").and_then(Value::as_str).map(str::to_string))
        .or(conference.clone())
        .unwrap_or_default();
    ed.categories = ev
        .pointer("/extendedProperties/private/mk_categories")
        .and_then(Value::as_str)
        .and_then(|j| serde_json::from_str::<Vec<String>>(j).ok())
        .unwrap_or_default();
    ed.color = ev.get("colorId").and_then(Value::as_str).and_then(color_hex);
    ed.attendees = ev
        .get("attendees")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|a| !s(a, "email").is_empty())
        .map(|a| Attendee {
            email: s(a, "email").to_string(),
            name: a.get("displayName").and_then(Value::as_str).map(str::to_string),
            partstat: match s(a, "responseStatus") {
                "accepted" => "ACCEPTED",
                "declined" => "DECLINED",
                "tentative" => "TENTATIVE",
                _ => "NEEDS-ACTION",
            }
            .into(),
            role: if a.get("optional").and_then(Value::as_bool) == Some(true) { "OPT-PARTICIPANT" } else { "REQ-PARTICIPANT" }.into(),
        })
        .collect();
    ed.apply_to(comp);

    // Was EventData nicht abdeckt:
    if matches!(s(ev, "visibility"), "" | "default") {
        comp.remove("CLASS");
    }
    comp.remove("RDATE");
    comp.remove("EXRULE");
    for p in others {
        comp.push(p);
    }
    match ev.get("organizer").filter(|o| !s(o, "email").is_empty()) {
        Some(o) => {
            let mut p = Property::new("ORGANIZER", format!("mailto:{}", s(o, "email")));
            if let Some(n) = o.get("displayName").and_then(Value::as_str) {
                p.set_param("CN", n);
            }
            comp.set(p);
        }
        None => comp.remove("ORGANIZER"),
    }
    let resources: Vec<String> = ev
        .get("attendees")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|a| a.get("resource").and_then(Value::as_bool) == Some(true))
        .map(|a| s(a, "email").to_ascii_lowercase())
        .collect();
    for p in comp.props.iter_mut().filter(|p| p.name == "ATTENDEE") {
        if resources.iter().any(|r| p.value.to_ascii_lowercase().ends_with(r.as_str())) {
            p.set_param("CUTYPE", "RESOURCE");
        }
    }
    match ev.get("sequence").and_then(Value::as_i64) {
        Some(n) => comp.set(Property::new("SEQUENCE", n.to_string())),
        None => comp.remove("SEQUENCE"),
    }
    if let Some(c) = stamp(s(ev, "created")) {
        comp.set(Property::new("CREATED", c));
    }
    if let Some(u) = stamp(s(ev, "updated")) {
        comp.set(Property::new("LAST-MODIFIED", u.clone()));
        comp.set(Property::new("DTSTAMP", u));
    }
    set_or_remove(comp, "X-GOOGLE-HTMLLINK", ev.get("htmlLink").and_then(Value::as_str));
    set_or_remove(comp, "X-GOOGLE-CONFERENCE", ev.get("hangoutLink").and_then(Value::as_str).or(conference.as_deref()));
    set_or_remove(comp, "X-GOOGLE-EVENT-TYPE", ev.get("eventType").and_then(Value::as_str).filter(|t| *t != "default"));
    if looks_like_html(desc) {
        comp.set(Property::new("X-ALT-DESC", desc.replace(['\r', '\n'], " ")).with_param("FMTTYPE", "text/html"));
    } else {
        comp.remove("X-ALT-DESC");
    }
}

// ------------------------------------------------------------------ ICS → Google

fn recurrence_lines(comp: &Component, tz: &Tz) -> Vec<Value> {
    let mut out = Vec::new();
    for name in ["RRULE", "EXRULE", "RDATE", "EXDATE"] {
        for p in comp.props_named(name) {
            let singles = if name == "RRULE" || name == "EXRULE" { vec![p.clone()] } else { split_values(p) };
            for mut x in singles {
                if let Some(t) = x.param("TZID").map(str::to_string) {
                    x.set_param("TZID", ical::resolve_tz(&t).map(|z| z.name()).unwrap_or(tz.name()));
                } else if (name == "RDATE" || name == "EXDATE") && x.value.len() > 8 && !x.value.ends_with(['Z', 'z']) && x.param("VALUE").is_none() {
                    x.set_param("TZID", tz.name()); // schwebend → Zeitzone der Einstellungen
                }
                out.push(Value::String(prop_line(&x)));
            }
        }
    }
    out
}

/// Abgeleitete Google-Felder einer VEVENT-Komponente. Schlüssel mit `_` werden beim Zusammenführen
/// besonders behandelt (`_url` → `source`, `_categories` → `extendedProperties.private`).
pub fn derive_event(comp: &Component, tz: &Tz, is_master: bool) -> Value {
    let Some(ed) = EventData::from_component(comp) else { return json!({}) };
    let recurring = ed.rrule.is_some() || comp.prop("RDATE").is_some();
    let mut m = Map::new();
    m.insert("summary".into(), json!(ed.summary));
    m.insert("description".into(), json!(ed.description));
    m.insert("location".into(), json!(ed.location));
    m.insert("start".into(), to_g_time(&ed.start, tz, recurring));
    m.insert("end".into(), to_g_time(&ed.end, tz, recurring));
    if is_master {
        m.insert("recurrence".into(), Value::Array(recurrence_lines(comp, tz)));
    }
    m.insert("status".into(), json!(ed.status.to_ascii_lowercase()));
    m.insert("transparency".into(), json!(if ed.transparent { "transparent" } else { "opaque" }));
    let vis = match comp.prop("CLASS").map(|p| p.value.trim().to_ascii_uppercase()) {
        None => "default",
        Some(v) if v == "PUBLIC" => "public",
        Some(v) if v == "CONFIDENTIAL" => "confidential",
        Some(_) => "private",
    };
    m.insert("visibility".into(), json!(vis));
    let color = ed.color.as_deref().and_then(colors::normalize).map(|h| colors::nearest_google_event_color(&h).to_string());
    m.insert("colorId".into(), color.map(Value::String).unwrap_or(Value::Null));
    let mut ov: Vec<(i64, &str)> = ed
        .alarms
        .iter()
        .filter_map(|a| {
            let min = a.minutes_before()?;
            let method = match a.action.as_str() {
                "EMAIL" => "email",
                "DISPLAY" | "AUDIO" => "popup",
                _ => return None,
            };
            (min <= 40320).then_some((min, method))
        })
        .collect();
    ov.sort();
    ov.dedup();
    ov.truncate(5);
    let overrides: Vec<Value> = ov.iter().map(|(m, k)| json!({"method": k, "minutes": m})).collect();
    m.insert("reminders".into(), json!({"useDefault": false, "overrides": overrides}));
    let att: Vec<Value> = ed
        .attendees
        .iter()
        .map(|a| {
            let mut o = json!({
                "email": a.email,
                "responseStatus": match a.partstat.as_str() {
                    "ACCEPTED" => "accepted",
                    "DECLINED" => "declined",
                    "TENTATIVE" => "tentative",
                    _ => "needsAction",
                },
            });
            if let Some(n) = a.name.as_ref().filter(|n| !n.is_empty()) {
                o["displayName"] = json!(n);
            }
            if a.role == "OPT-PARTICIPANT" {
                o["optional"] = json!(true);
            }
            o
        })
        .collect();
    m.insert("attendees".into(), Value::Array(att));
    m.insert("_url".into(), json!(ed.url));
    m.insert("_categories".into(), json!(ed.categories));
    Value::Object(m)
}

fn merge_attendees(base: Option<&Value>, new: &Value) -> Value {
    let base: Vec<Value> = base.and_then(Value::as_array).cloned().unwrap_or_default();
    let list = new.as_array().cloned().unwrap_or_default();
    Value::Array(
        list.into_iter()
            .map(|n| {
                let email = s(&n, "email").to_ascii_lowercase();
                match base.iter().find(|b| s(b, "email").to_ascii_lowercase() == email) {
                    Some(b) => {
                        let mut b = b.clone();
                        for (k, v) in n.as_object().into_iter().flatten() {
                            b[k] = v.clone();
                        }
                        if n.get("optional").is_none() && b.get("optional").is_some() {
                            b["optional"] = json!(false);
                        }
                        b
                    }
                    None => n,
                }
            })
            .collect(),
    )
}

/// Überträgt geänderte abgeleitete Felder (`new` ≠ `old`) in das Original-JSON `base`.
/// Gibt die geänderten Schlüssel zurück.
pub fn merge_changes(base: &mut Value, old: &Value, new: &Value) -> Vec<String> {
    if !base.is_object() {
        *base = json!({});
    }
    let mut changed = Vec::new();
    for (k, v) in new.as_object().into_iter().flatten() {
        if old.get(k) == Some(v) {
            continue;
        }
        changed.push(k.clone());
        let obj = base.as_object_mut().expect("Objekt");
        match k.as_str() {
            "_url" => match v.as_str().unwrap_or("") {
                "" => {
                    obj.remove("source");
                }
                u => {
                    let title = obj.get("source").map(|s0| s(s0, "title").to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| u.to_string());
                    obj.insert("source".into(), json!({"url": u, "title": title}));
                }
            },
            "_categories" => {
                let cats: Vec<String> = serde_json::from_value(v.clone()).unwrap_or_default();
                let ext = obj.entry("extendedProperties").or_insert_with(|| json!({}));
                if !ext.is_object() {
                    *ext = json!({});
                }
                let private = ext.as_object_mut().expect("Objekt").entry("private").or_insert_with(|| json!({}));
                if !private.is_object() {
                    *private = json!({});
                }
                let p = private.as_object_mut().expect("Objekt");
                if cats.is_empty() {
                    p.remove("mk_categories");
                } else {
                    p.insert("mk_categories".into(), json!(serde_json::to_string(&cats).unwrap_or_default()));
                }
            }
            "attendees" => {
                let merged = merge_attendees(obj.get("attendees"), v);
                obj.insert("attendees".into(), merged);
            }
            _ if v.is_null() => {
                obj.remove(k);
            }
            _ => {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
    changed
}

/// Sollen Teilnehmer benachrichtigt werden? Nur wenn man selbst Organisator ist, es Gäste gibt
/// und sich etwas Wesentliches geändert hat.
pub fn send_updates(ev: &Value, changed: &[String]) -> &'static str {
    let organizer_self = ev.pointer("/organizer/self").and_then(Value::as_bool).unwrap_or(true);
    let guests = ev
        .get("attendees")
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|x| x.get("self").and_then(Value::as_bool) != Some(true)));
    let significant = changed.is_empty()
        || changed.iter().any(|k| matches!(k.as_str(), "start" | "end" | "recurrence" | "summary" | "location" | "attendees" | "status"));
    if organizer_self && guests && significant { "all" } else { "none" }
}

// ------------------------------------------------------------------ Bündel (Serie + Ausnahmen)

/// Alle Google-Daten eines Kalenderobjekts: Master, geänderte Instanzen, abgesagte Instanzen.
#[derive(Debug, Clone, Default)]
pub struct Bundle {
    pub master: Value,
    /// Schlüssel = [`instance_key`] der ursprünglichen Startzeit
    pub exceptions: BTreeMap<String, Value>,
    /// Abgesagte Instanzen: Schlüssel → `{id, originalStartTime}`
    pub cancelled: BTreeMap<String, Value>,
}

impl Bundle {
    pub fn new(master: Value) -> Self {
        Bundle { master, ..Default::default() }
    }

    pub fn from_extra(extra: &Value) -> Option<Bundle> {
        let master = extra.get("event")?.clone();
        let map = |k: &str| -> BTreeMap<String, Value> {
            extra.get(k).and_then(Value::as_object).map(|o| o.iter().map(|(a, b)| (a.clone(), b.clone())).collect()).unwrap_or_default()
        };
        Some(Bundle { master, exceptions: map("exceptions"), cancelled: map("cancelled") })
    }

    pub fn to_extra(&self, derived: Value) -> Value {
        let self_mail = self_email(&self.master).or_else(|| self.exceptions.values().find_map(self_email));
        json!({
            "google": "event",
            "event": self.master,
            "exceptions": self.exceptions,
            "cancelled": self.cancelled,
            "derived": derived,
            "self_email": self_mail,
        })
    }

    pub fn id(&self) -> &str {
        s(&self.master, "id")
    }
    pub fn etag(&self) -> Option<&str> {
        self.master.get("etag").and_then(Value::as_str)
    }
    pub fn is_instance(&self) -> bool {
        self.master.get("recurringEventId").is_some()
    }
}

fn rid_key(c: &Component, tz: &Tz) -> Option<String> {
    c.prop("RECURRENCE-ID").and_then(|p| IcalTime::from_property(p).ok()).map(|t| instance_key(&t, tz))
}

/// Index der Hauptkomponente (VEVENT ohne RECURRENCE-ID).
pub fn master_index(cal: &Component, any: bool) -> Option<usize> {
    cal.children
        .iter()
        .position(|c| c.name == "VEVENT" && (any || c.prop("RECURRENCE-ID").is_none()))
        .or_else(|| cal.children.iter().position(|c| c.name == "VEVENT"))
}

/// Baut das Kalenderobjekt aus den Google-Daten (auf Basis des vorhandenen ICS) und liefert
/// es zusammen mit den abgeleiteten Feldern (Stand für den nächsten Vergleich).
pub fn build(existing_ics: Option<&str>, b: &Bundle, ctx: &Ctx) -> Result<(String, Value)> {
    let mut cal = existing_ics
        .and_then(|i| ical::parse_calendar(i).ok())
        .filter(|c| c.children.iter().any(|x| x.name == "VEVENT"))
        .unwrap_or_else(model::new_calendar);
    let master_tz: Option<String> = b.master.pointer("/start/timeZone").and_then(Value::as_str).map(str::to_string).or(ctx.cal_tz.clone());
    let idx = match master_index(&cal, b.is_instance()) {
        Some(i) => i,
        None => {
            cal.children.push(Component::new("VEVENT"));
            cal.children.len() - 1
        }
    };
    let cancelled: Vec<IcalTime> = b
        .cancelled
        .values()
        .filter_map(|v| v.get("originalStartTime").and_then(|o| g_time(o, master_tz.as_deref())))
        .collect();
    apply_event(&b.master, &mut cal.children[idx], ctx, &cancelled, master_tz.as_deref());
    if b.master.get("start").is_none() {
        return Err(anyhow!(Tx::EventNoStart.s()));
    }

    let mut derived_exc = Map::new();
    if !b.is_instance() {
        let tz = ctx.tz;
        // Ausnahmen, die es bei Google nicht (mehr) gibt, entfernen.
        let mut i = 0;
        cal.children.retain(|c| {
            let keep = c.name != "VEVENT"
                || i == idx
                || c.prop("RECURRENCE-ID").is_none()
                || rid_key(c, &tz).is_some_and(|k| b.exceptions.contains_key(&k));
            i += 1;
            keep
        });
        for (key, ev) in &b.exceptions {
            let pos = cal.children.iter().position(|c| c.name == "VEVENT" && rid_key(c, &tz).as_deref() == Some(key.as_str()));
            let pos = match pos {
                Some(p) => p,
                None => {
                    cal.children.push(Component::new("VEVENT"));
                    cal.children.len() - 1
                }
            };
            apply_event(ev, &mut cal.children[pos], ctx, &[], master_tz.as_deref());
            derived_exc.insert(key.clone(), derive_event(&cal.children[pos], &tz, false));
        }
    }
    let midx = master_index(&cal, b.is_instance()).unwrap_or(0);
    let derived = json!({
        "master": derive_event(&cal.children[midx], &ctx.tz, !b.is_instance()),
        "exceptions": derived_exc,
    });
    Ok((cal.to_ics(), derived))
}

/// Vorlage für eine neue Ausnahme (Instanz einer Serie): Kopie des Masters ohne Serienfelder.
pub fn instance_template(master: &Value, rid: &IcalTime, tz: &Tz) -> Value {
    let mut t = master.clone();
    if let Some(o) = t.as_object_mut() {
        for k in ["id", "etag", "recurrence", "htmlLink", "iCalUID", "created", "updated", "sequence"] {
            o.remove(k);
        }
        o.insert("recurringEventId".into(), json!(s(master, "id")));
        o.insert("originalStartTime".into(), to_g_time(rid, tz, true));
    }
    t
}

/// Schlüssel einer Google-Instanz (aus `originalStartTime`).
pub fn key_of_instance(ev: &Value, tz: &Tz) -> Option<String> {
    ev.get("originalStartTime").and_then(|o| g_key(o, tz))
}

/// Schlüssel einer RECURRENCE-ID-Komponente.
pub fn key_of_component(c: &Component, tz: &Tz) -> Option<String> {
    rid_key(c, tz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        let t = g_time(&json!({"dateTime": "2026-12-24T10:00:00+01:00", "timeZone": "Europe/Berlin"}), None).unwrap();
        assert_eq!(t, IcalTime::Zoned(ical::parse_datetime("20261224T100000").unwrap(), "Europe/Berlin".into()));
        let back = to_g_time(&t, &chrono_tz::UTC, false);
        assert_eq!(back, json!({"dateTime": "2026-12-24T10:00:00+01:00", "timeZone": "Europe/Berlin"}));
        assert_eq!(instance_key(&t, &chrono_tz::UTC), "20261224T090000Z");
        let d = g_time(&json!({"date": "2026-12-24"}), None).unwrap();
        assert_eq!(to_g_time(&d, &chrono_tz::UTC, true), json!({"date": "2026-12-24"}));
        let u = g_time(&json!({"dateTime": "2026-12-24T09:00:00Z"}), None).unwrap();
        assert!(matches!(u, IcalTime::Utc(_)));
    }

    #[test]
    fn html() {
        assert_eq!(html_to_text("Hallo<br>Welt &amp; <b>mehr</b>"), "Hallo\nWelt & mehr");
        assert_eq!(html_to_text("A & B"), "A & B");
    }

    #[test]
    fn recurrence_line_roundtrip() {
        let p = parse_prop("EXDATE;TZID=Europe/Berlin:20261224T090000,20261231T090000").unwrap();
        assert_eq!(split_values(&p).len(), 2);
        assert_eq!(prop_line(&split_values(&p)[1]), "EXDATE;TZID=Europe/Berlin:20261231T090000");
    }
}
