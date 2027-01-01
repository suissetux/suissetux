// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Formularzustände der Editoren (Termin, Aufgabe) und Umwandlung in/aus den Kerndaten.

use mk_core::i18n::{Tx, tf};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;
use iced::widget::text_editor;
use mk_core::ical::IcalTime;
use mk_core::model::{Alarm, EventData, TaskData};

use crate::fmt;

// ------------------------------------------------------------------ Wiederholung

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Keine,
    Taeglich,
    Woechentlich,
    Monatlich,
    Jaehrlich,
    /// Fremde, komplexe Regel: bleibt unverändert
    Benutzerdefiniert,
}

impl Freq {
    pub const ALL: [Freq; 5] = [Freq::Keine, Freq::Taeglich, Freq::Woechentlich, Freq::Monatlich, Freq::Jaehrlich];
}

impl std::fmt::Display for Freq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Freq::Keine => Tx::NoRepeat.s(),
            Freq::Taeglich => Tx::Daily.s(),
            Freq::Woechentlich => Tx::Weekly.s(),
            Freq::Monatlich => Tx::Monthly.s(),
            Freq::Jaehrlich => Tx::Yearly.s(),
            Freq::Benutzerdefiniert => Tx::Custom.s(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonthMode {
    /// am Tag X
    Tag,
    /// am n-ten Wochentag (bzw. letzten)
    Wochentag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatEnd {
    Nie,
    Anzahl,
    Bis,
}

impl std::fmt::Display for RepeatEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RepeatEnd::Nie => Tx::EndsNever.s(),
            RepeatEnd::Anzahl => Tx::EndsAfter.s(),
            RepeatEnd::Bis => Tx::EndsOn.s(),
        })
    }
}

const DAYCODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

#[derive(Debug, Clone, PartialEq)]
pub struct RepeatForm {
    pub freq: Freq,
    pub interval: String,
    pub weekdays: [bool; 7],
    pub month_mode: MonthMode,
    pub end: RepeatEnd,
    pub count: String,
    pub until: String,
    /// Originalregel (bei Benutzerdefiniert unverändert zurückschreiben)
    pub raw: Option<String>,
}

impl RepeatForm {
    pub fn none() -> Self {
        RepeatForm {
            freq: Freq::Keine,
            interval: "1".into(),
            weekdays: [false; 7],
            month_mode: MonthMode::Tag,
            end: RepeatEnd::Nie,
            count: "10".into(),
            until: String::new(),
            raw: None,
        }
    }

    /// Liest eine RRULE; was der einfache Editor nicht abbilden kann, wird „Benutzerdefiniert“.
    pub fn parse(rule: Option<&str>, start: NaiveDate) -> Self {
        let mut f = RepeatForm::none();
        let Some(rule) = rule else { return f };
        f.raw = Some(rule.to_string());
        let custom = |mut f: RepeatForm| {
            f.freq = Freq::Benutzerdefiniert;
            f
        };
        let parts: Vec<(String, String)> = rule
            .trim_start_matches("RRULE:")
            .split(';')
            .filter(|p| !p.trim().is_empty())
            .filter_map(|p| p.split_once('=').map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase())))
            .collect();
        let mut freq = None;
        for (k, v) in &parts {
            match k.as_str() {
                "FREQ" => {
                    freq = Some(match v.as_str() {
                        "DAILY" => Freq::Taeglich,
                        "WEEKLY" => Freq::Woechentlich,
                        "MONTHLY" => Freq::Monatlich,
                        "YEARLY" => Freq::Jaehrlich,
                        _ => return custom(f),
                    })
                }
                "INTERVAL" => match v.parse::<u32>() {
                    Ok(n) if n >= 1 => f.interval = n.to_string(),
                    _ => return custom(f),
                },
                "COUNT" => {
                    f.end = RepeatEnd::Anzahl;
                    f.count = v.clone();
                }
                "UNTIL" => match NaiveDate::parse_from_str(v.get(..8).unwrap_or(v), "%Y%m%d") {
                    Ok(d) => {
                        f.end = RepeatEnd::Bis;
                        f.until = fmt::date(d);
                    }
                    Err(_) => return custom(f),
                },
                "WKST" => {}
                "BYDAY" | "BYMONTHDAY" | "BYMONTH" => {}
                _ => return custom(f),
            }
        }
        let Some(freq) = freq else { return custom(f) };
        f.freq = freq;
        let get = |k: &str| parts.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
        match freq {
            Freq::Woechentlich => {
                if get("BYMONTHDAY").is_some() || get("BYMONTH").is_some() {
                    return custom(f);
                }
                if let Some(days) = get("BYDAY") {
                    for d in days.split(',') {
                        match DAYCODES.iter().position(|c| *c == d.trim()) {
                            Some(i) => f.weekdays[i] = true,
                            None => return custom(f),
                        }
                    }
                } else {
                    f.weekdays[start.weekday().num_days_from_monday() as usize] = true;
                }
            }
            Freq::Monatlich => {
                if get("BYMONTH").is_some() {
                    return custom(f);
                }
                match (get("BYDAY"), get("BYMONTHDAY")) {
                    (None, None) => f.month_mode = MonthMode::Tag,
                    (None, Some(md)) if md.parse::<u32>().ok() == Some(start.day()) => f.month_mode = MonthMode::Tag,
                    (Some(bd), None) if bd == nth_weekday_code(start) || bd == last_weekday_code(start) => {
                        f.month_mode = MonthMode::Wochentag
                    }
                    _ => return custom(f),
                }
            }
            Freq::Jaehrlich => {
                let ok_m = get("BYMONTH").is_none_or(|m| m.parse::<u32>().ok() == Some(start.month()));
                let ok_d = get("BYMONTHDAY").is_none_or(|m| m.parse::<u32>().ok() == Some(start.day()));
                if !ok_m || !ok_d || get("BYDAY").is_some() {
                    return custom(f);
                }
            }
            Freq::Taeglich
                if (get("BYDAY").is_some() || get("BYMONTHDAY").is_some() || get("BYMONTH").is_some()) => {
                    return custom(f);
                }
            _ => {}
        }
        f
    }

    /// Baut die Regel. `Err` mit Meldung bei ungültigen Eingaben.
    pub fn build(&self, start: NaiveDate, all_day: bool, tz: &Tz) -> Result<Option<String>, String> {
        let mut p: Vec<String> = Vec::new();
        match self.freq {
            Freq::Keine => return Ok(None),
            Freq::Benutzerdefiniert => return Ok(self.raw.clone()),
            Freq::Taeglich => p.push("FREQ=DAILY".into()),
            Freq::Woechentlich => p.push("FREQ=WEEKLY".into()),
            Freq::Monatlich => p.push("FREQ=MONTHLY".into()),
            Freq::Jaehrlich => p.push("FREQ=YEARLY".into()),
        }
        let n: u32 = self.interval.trim().parse().map_err(|_| Tx::IntervalNumber.s().to_string())?;
        if n == 0 || n > 999 {
            return Err(Tx::IntervalRange.s().into());
        }
        if n > 1 {
            p.push(format!("INTERVAL={n}"));
        }
        match self.freq {
            Freq::Woechentlich => {
                let days: Vec<&str> = DAYCODES.iter().enumerate().filter(|(i, _)| self.weekdays[*i]).map(|(_, c)| *c).collect();
                if !days.is_empty() {
                    p.push(format!("BYDAY={}", days.join(",")));
                }
            }
            Freq::Monatlich => match self.month_mode {
                MonthMode::Tag => p.push(format!("BYMONTHDAY={}", start.day())),
                MonthMode::Wochentag => p.push(format!("BYDAY={}", nth_weekday_code(start))),
            },
            _ => {}
        }
        match self.end {
            RepeatEnd::Nie => {}
            RepeatEnd::Anzahl => {
                let c: u32 = self.count.trim().parse().map_err(|_| Tx::CountNumber.s().to_string())?;
                if c == 0 {
                    return Err(Tx::CountMin.s().into());
                }
                p.push(format!("COUNT={c}"));
            }
            RepeatEnd::Bis => {
                let d = fmt::parse_date(&self.until, start.year()).ok_or(Tx::UntilBad.s())?;
                if d < start {
                    return Err(Tx::UntilBefore.s().into());
                }
                if all_day {
                    p.push(format!("UNTIL={}", d.format("%Y%m%d")));
                } else {
                    let end = mk_core::ical::local_to_utc(tz, d.and_hms_opt(23, 59, 59).unwrap_or_default());
                    p.push(format!("UNTIL={}", end.format("%Y%m%dT%H%M%SZ")));
                }
            }
        }
        Ok(Some(p.join(";")))
    }
}

pub fn nth_weekday_code(d: NaiveDate) -> String {
    let n = (d.day() - 1) / 7 + 1;
    let code = DAYCODES[d.weekday().num_days_from_monday() as usize];
    if n >= 5 { format!("-1{code}") } else { format!("{n}{code}") }
}

fn last_weekday_code(d: NaiveDate) -> String {
    format!("-1{}", DAYCODES[d.weekday().num_days_from_monday() as usize])
}

/// Beschriftungen für „monatlich am …“
pub fn month_mode_labels(d: NaiveDate) -> (String, String) {
    let n = (d.day() - 1) / 7 + 1;
    let wd = fmt::wd_long(d);
    let second = if n >= 5 || (d + Duration::days(7)).month() != d.month() { tf!(OnLastWd, wd) } else { tf!(OnNthWd, fmt::ordinal(n as i32), wd) };
    (tf!(OnDayN, d.day()), second)
}

// ------------------------------------------------------------------ Erinnerungen

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Minuten,
    Stunden,
    Tage,
    Wochen,
}

impl Unit {
    pub const ALL: [Unit; 4] = [Unit::Minuten, Unit::Stunden, Unit::Tage, Unit::Wochen];
    pub fn minutes(self) -> i64 {
        match self {
            Unit::Minuten => 1,
            Unit::Stunden => 60,
            Unit::Tage => 24 * 60,
            Unit::Wochen => 7 * 24 * 60,
        }
    }
}

impl std::fmt::Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Unit::Minuten => Tx::MinutesBefore.s(),
            Unit::Stunden => Tx::HoursBefore.s(),
            Unit::Tage => Tx::DaysBefore.s(),
            Unit::Wochen => Tx::WeeksBefore.s(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlarmForm {
    pub amount: String,
    pub unit: Unit,
}

impl AlarmForm {
    pub fn from_minutes(m: i64) -> Self {
        let unit = if m != 0 && m % (7 * 24 * 60) == 0 {
            Unit::Wochen
        } else if m != 0 && m % (24 * 60) == 0 {
            Unit::Tage
        } else if m != 0 && m % 60 == 0 {
            Unit::Stunden
        } else {
            Unit::Minuten
        };
        AlarmForm { amount: (m / unit.minutes()).to_string(), unit }
    }
}

/// Trennt Erinnerungen in einfach bearbeitbare (Minuten vorher) und unveränderte übrige.
pub fn split_alarms(alarms: &[Alarm]) -> (Vec<AlarmForm>, Vec<Alarm>) {
    let mut simple = Vec::new();
    let mut other = Vec::new();
    for a in alarms {
        match a.minutes_before() {
            Some(m) if a.action == "DISPLAY" || a.action.is_empty() => simple.push(AlarmForm::from_minutes(m)),
            _ => other.push(a.clone()),
        }
    }
    (simple, other)
}

fn build_alarms(forms: &[AlarmForm], kept: &[Alarm]) -> Result<Vec<Alarm>, String> {
    let mut out = kept.to_vec();
    for f in forms {
        let n: i64 = f.amount.trim().parse().map_err(|_| Tx::ReminderNumber.s().to_string())?;
        if !(0..=10_000).contains(&n) {
            return Err(Tx::ReminderRange.s().into());
        }
        let a = Alarm::before_minutes(n * f.unit.minutes());
        if !out.contains(&a) {
            out.push(a);
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ Termin

/// Bezug auf einen bestehenden Termin
#[derive(Debug, Clone, PartialEq)]
pub struct EventRef {
    pub item_id: String,
    pub recurrence_id: Option<IcalTime>,
    pub recurring: bool,
    pub calendar_id: String,
}

pub struct EventForm {
    pub target: Option<EventRef>,
    pub base: EventData,
    pub title: String,
    pub calendar_id: String,
    pub all_day: bool,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub tz: String,
    pub location: String,
    pub description: text_editor::Content,
    pub repeat: RepeatForm,
    /// Wie die Wiederholung beim Öffnen stand
    pub repeat_vor: RepeatForm,
    pub alarms: Vec<AlarmForm>,
    pub kept_alarms: Vec<Alarm>,
    pub busy: bool,
    pub status: String,
    pub private: bool,
    pub color: Option<String>,
    pub categories: String,
    pub url: String,
    pub error: Option<String>,
    pub warning: Option<String>,
    /// Letzte gültige Dauer (für „Ende verschiebt mit“)
    pub duration: Duration,
}

impl std::fmt::Debug for EventForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventForm").field("title", &self.title).field("target", &self.target).finish()
    }
}

/// Zeitzonenname eines Zeitwerts (Anzeige im Editor)
fn tz_name(t: &IcalTime, local: &Tz) -> String {
    match t {
        IcalTime::Zoned(_, n) => mk_core::ical::resolve_tz(n).map(|z| z.name().to_string()).unwrap_or_else(|| local.name().to_string()),
        IcalTime::Utc(_) => "UTC".into(),
        _ => local.name().to_string(),
    }
}

impl EventForm {
    pub fn from_data(data: EventData, target: Option<EventRef>, calendar_id: String, local: &Tz) -> Self {
        let tzn = tz_name(&data.start, local);
        let ztz: Tz = tzn.parse().unwrap_or(*local);
        let all_day = data.is_all_day();
        let (sd, st, ed, et) = if all_day {
            let s = data.start.date(local);
            let e = data.end.date(local);
            let e_incl = if e > s { e - Duration::days(1) } else { s };
            (s, NaiveTime::from_hms_opt(9, 0, 0).unwrap(), e_incl, NaiveTime::from_hms_opt(10, 0, 0).unwrap())
        } else {
            let s = data.start.to_tz(&ztz);
            let e = data.end.to_tz(&ztz);
            (s.date_naive(), s.time(), e.date_naive(), e.time())
        };
        let duration = if all_day { Duration::hours(1) } else { data.end.to_utc(local) - data.start.to_utc(local) };
        let (alarms, kept) = split_alarms(&data.alarms);
        EventForm {
            title: data.summary.clone(),
            calendar_id,
            all_day,
            start_date: fmt::date(sd),
            start_time: fmt::hm(st),
            end_date: fmt::date(ed),
            end_time: fmt::hm(et),
            tz: tzn,
            location: data.location.clone(),
            description: text_editor::Content::with_text(&data.description),
            repeat: RepeatForm::parse(data.rrule.as_deref(), sd),
            repeat_vor: RepeatForm::parse(data.rrule.as_deref(), sd),
            alarms,
            kept_alarms: kept,
            busy: !data.transparent,
            status: if data.status.is_empty() { "CONFIRMED".into() } else { data.status.clone() },
            private: data.class == "PRIVATE" || data.class == "CONFIDENTIAL",
            color: data.color.clone(),
            categories: data.categories.join(", "),
            url: data.url.clone(),
            error: None,
            warning: None,
            duration: if duration > Duration::zero() { duration } else { Duration::zero() },
            target,
            base: data,
        }
    }

    /// Hat jemand die Wiederholung geändert?
    pub fn regel_neu(&self) -> bool {
        self.repeat != self.repeat_vor
    }

    pub fn parsed_start(&self) -> Option<NaiveDateTime> {
        let d = fmt::parse_date(&self.start_date, chrono::Utc::now().with_timezone(&mk_core::local_tz()).year())?;
        let t = if self.all_day { NaiveTime::MIN } else { fmt::parse_time(&self.start_time)? };
        Some(d.and_time(t))
    }

    pub fn parsed_end(&self) -> Option<NaiveDateTime> {
        let d = fmt::parse_date(&self.end_date, chrono::Utc::now().with_timezone(&mk_core::local_tz()).year())?;
        let t = if self.all_day { NaiveTime::MIN } else { fmt::parse_time(&self.end_time)? };
        Some(d.and_time(t))
    }

    /// Nach Änderung des Beginns: Ende um dieselbe Dauer mitschieben.
    pub fn shift_end_with_start(&mut self, old_start: Option<NaiveDateTime>) {
        let (Some(old), Some(new)) = (old_start, self.parsed_start()) else { return };
        let Some(end) = self.parsed_end() else { return };
        let dur = end - old;
        if dur >= Duration::zero() {
            let ne = new + dur;
            self.end_date = fmt::date(ne.date());
            if !self.all_day {
                self.end_time = fmt::hm(ne.time());
            }
        }
    }

    pub fn tz(&self, local: &Tz) -> Tz {
        self.tz.parse().unwrap_or(*local)
    }

    /// Erzeugt die Termindaten. Unbekannte Felder aus `base` bleiben erhalten.
    pub fn build(&self, local: &Tz) -> Result<EventData, String> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(Tx::TitleNeeded.s().into());
        }
        let sd = fmt::parse_date(&self.start_date, chrono::Utc::now().with_timezone(&mk_core::local_tz()).year()).ok_or(Tx::StartDateBad.s())?;
        let ed = fmt::parse_date(&self.end_date, sd.year()).ok_or(Tx::EndDateBad.s())?;
        let mut d = self.base.clone();
        d.summary = title.to_string();
        if self.all_day {
            if ed < sd {
                return Err(Tx::EndBeforeStart.s().into());
            }
            d.start = IcalTime::Date(sd);
            d.end = IcalTime::Date(ed + Duration::days(1));
        } else {
            let st = fmt::parse_time(&self.start_time).ok_or(Tx::StartTimeBad.s())?;
            let et = fmt::parse_time(&self.end_time).ok_or(Tx::EndTimeBad.s())?;
            let (s, e) = (sd.and_time(st), ed.and_time(et));
            if e < s {
                return Err(Tx::EndBeforeStart.s().into());
            }
            let ztz = self.tz(local);
            // Form der ursprünglichen Zeitangabe beibehalten, wenn die Zone gleich bleibt.
            let make = |n: NaiveDateTime, orig: &IcalTime| -> IcalTime {
                match orig {
                    IcalTime::Floating(_) if ztz == *local => IcalTime::Floating(n),
                    IcalTime::Utc(_) if ztz.name() == "UTC" => IcalTime::Utc(chrono::Utc.from_utc_datetime(&n)),
                    IcalTime::Zoned(_, name) if mk_core::ical::resolve_tz(name) == Some(ztz) => IcalTime::Zoned(n, name.clone()),
                    _ => IcalTime::Zoned(n, ztz.name().to_string()),
                }
            };
            d.start = make(s, &self.base.start);
            d.end = make(e, &self.base.end);
        }
        d.location = self.location.trim().to_string();
        d.description = self.description.text().trim_end().to_string();
        d.rrule = self.repeat.build(sd, self.all_day, &self.tz(local))?;
        if d.rrule.is_none() {
            d.exdates.clear();
        }
        d.alarms = build_alarms(&self.alarms, &self.kept_alarms)?;
        d.transparent = !self.busy;
        d.status = self.status.clone();
        d.class = if self.private {
            if self.base.class == "CONFIDENTIAL" { "CONFIDENTIAL".into() } else { "PRIVATE".into() }
        } else {
            "PUBLIC".into()
        };
        d.color = self.color.clone();
        d.categories = self.categories.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let url = self.url.trim();
        if !url.is_empty() && !fmt::safe_link(url) {
            return Err(Tx::LinkBad.s().into());
        }
        d.url = url.to_string();
        Ok(d)
    }
}

// ------------------------------------------------------------------ Aufgabe

/// Wählbare Prioritäten (Werte nach RFC 5545)
pub const PRIORITIES: [u8; 4] = [0, 1, 5, 9];
/// Wählbare Zustände einer Aufgabe (Werte nach RFC 5545)
pub const TASK_STATUS: [&str; 4] = ["NEEDS-ACTION", "IN-PROCESS", "COMPLETED", "CANCELLED"];

/// Stufe, die in der Auswahl als gewählt gilt (1–4 = hoch, 6–9 = niedrig)
pub fn priority_step(p: u8) -> u8 {
    match p {
        0 => 0,
        1..=4 => 1,
        5 => 5,
        _ => 9,
    }
}

pub fn priority_label(p: u8) -> &'static str {
    match priority_step(p) {
        0 => Tx::NoRepeat.s(),
        1 => Tx::High.s(),
        5 => Tx::Medium.s(),
        _ => Tx::Low.s(),
    }
}

pub fn task_status_label(status: &str) -> &'static str {
    match status {
        "IN-PROCESS" => Tx::StatusInProgress.s(),
        "COMPLETED" => Tx::Done.s(),
        "CANCELLED" => Tx::StatusCancelled.s(),
        _ => Tx::StatusOpen.s(),
    }
}

pub struct TaskForm {
    pub item_id: Option<String>,
    pub base: TaskData,
    pub title: String,
    pub list_id: String,
    pub due_date: String,
    pub due_time: String,
    pub start_date: String,
    pub priority: u8,
    /// iCalendar-Wert, siehe [`TASK_STATUS`]
    pub status: &'static str,
    pub percent: f32,
    pub parent: Option<String>,
    pub notes: text_editor::Content,
    pub alarms: Vec<AlarmForm>,
    pub kept_alarms: Vec<Alarm>,
    pub repeat: RepeatForm,
    pub categories: String,
    pub error: Option<String>,
}

impl std::fmt::Debug for TaskForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskForm").field("title", &self.title).field("item_id", &self.item_id).finish()
    }
}

impl TaskForm {
    pub fn from_data(data: TaskData, item_id: Option<String>, list_id: String, local: &Tz) -> Self {
        let (due_date, due_time) = match &data.due {
            Some(IcalTime::Date(d)) => (fmt::date(*d), String::new()),
            Some(t) => {
                let l = t.to_tz(local);
                (fmt::date(l.date_naive()), fmt::hm(l.time()))
            }
            None => (String::new(), String::new()),
        };
        let start_date = data.start.as_ref().map(|t| fmt::date(t.date(local))).unwrap_or_default();
        let (alarms, kept) = split_alarms(&data.alarms);
        let rstart = data.due.as_ref().or(data.start.as_ref()).map(|t| t.date(local)).unwrap_or_else(|| chrono::Utc::now().with_timezone(&mk_core::local_tz()).date_naive());
        TaskForm {
            item_id,
            title: data.summary.clone(),
            list_id,
            due_date,
            due_time,
            start_date,
            priority: priority_step(data.priority),
            status: TASK_STATUS.into_iter().find(|v| *v == data.status).unwrap_or(TASK_STATUS[0]),
            percent: data.percent as f32,
            parent: data.parent.clone(),
            notes: text_editor::Content::with_text(&data.description),
            alarms,
            kept_alarms: kept,
            repeat: RepeatForm::parse(data.rrule.as_deref(), rstart),
            categories: data.categories.join(", "),
            error: None,
            base: data,
        }
    }

    pub fn build(&self, local: &Tz) -> Result<TaskData, String> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(Tx::TitleNeeded.s().into());
        }
        let year = chrono::Utc::now().with_timezone(&mk_core::local_tz()).year();
        let mut d = self.base.clone();
        d.summary = title.to_string();
        d.due = if self.due_date.trim().is_empty() {
            None
        } else {
            let date = fmt::parse_date(&self.due_date, year).ok_or(Tx::DueDateBad.s())?;
            if self.due_time.trim().is_empty() {
                Some(IcalTime::Date(date))
            } else {
                let t = fmt::parse_time(&self.due_time).ok_or(Tx::DueTimeBad.s())?;
                Some(IcalTime::Zoned(date.and_time(t), local.name().to_string()))
            }
        };
        d.start = if self.start_date.trim().is_empty() {
            None
        } else {
            Some(IcalTime::Date(fmt::parse_date(&self.start_date, year).ok_or(Tx::StartDateBad.s())?))
        };
        if let (Some(s), Some(e)) = (&d.start, &d.due)
            && s.date(local) > e.date(local) {
                return Err(Tx::StartAfterDue.s().into());
            }
        // Feinere fremde Werte (z. B. 3) nur ändern, wenn die Stufe geändert wurde
        if priority_step(d.priority) != self.priority {
            d.priority = self.priority;
        }
        let status = self.status;
        let was_done = self.base.is_done();
        d.status = status.to_string();
        d.percent = (self.percent.round() as i64).clamp(0, 100) as u8;
        if status == "COMPLETED" && !was_done {
            d.set_done(true);
        } else if status != "COMPLETED" && was_done {
            d.completed = None;
            if d.percent == 100 {
                d.percent = 0;
            }
        }
        d.parent = self.parent.clone();
        d.description = self.notes.text().trim_end().to_string();
        d.alarms = build_alarms(&self.alarms, &self.kept_alarms)?;
        let rstart = d.due.as_ref().or(d.start.as_ref()).map(|t| t.date(local)).unwrap_or_else(|| chrono::Utc::now().with_timezone(&mk_core::local_tz()).date_naive());
        if self.repeat.freq != Freq::Keine && d.due.is_none() && d.start.is_none() {
            return Err(Tx::RepeatNeedsDue.s().into());
        }
        d.rrule = self.repeat.build(rstart, true, local)?;
        d.categories = self.categories.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_roundtrip() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let tz: Tz = "Europe/Berlin".parse().unwrap();
        let f = RepeatForm::parse(Some("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=5"), d);
        assert_eq!(f.freq, Freq::Woechentlich);
        assert!(f.weekdays[0] && f.weekdays[3]);
        assert_eq!(f.build(d, false, &tz).unwrap().unwrap(), "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=5");
        let c = RepeatForm::parse(Some("FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU"), d);
        assert_eq!(c.freq, Freq::Benutzerdefiniert);
        assert_eq!(c.build(d, false, &tz).unwrap().unwrap(), "FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU");
        let m = RepeatForm::parse(Some("FREQ=MONTHLY;BYDAY=4TH"), d);
        assert_eq!(m.month_mode, MonthMode::Wochentag);
        assert_eq!(nth_weekday_code(d), "4TH");
        // Nicht-ASCII in fremden Regeln: kein Absturz, Regel bleibt unverändert erhalten
        for r in ["FREQ=DAILY;UNTIL=2026122ä", "FREQ=WEEKLY;BYDAY=€", "FREQ=MONTHLY;BYDAY=1ä", "FREQ=MONTHLY;BYDAY=ä"] {
            assert_eq!(RepeatForm::parse(Some(r), d).freq, Freq::Benutzerdefiniert, "{r}");
        }
    }
}
