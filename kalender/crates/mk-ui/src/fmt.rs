// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Datums-, Zeit- und Textformate in der Sprache und Schreibweise des Nutzers (siehe `mk_core::i18n`).

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Weekday};
use chrono_tz::Tz;
use mk_core::i18n::{self, Format, Sprache, Tx, tf};
use mk_core::ical::IcalTime;
use mk_core::model::{Alarm, AlarmTrigger};
use mk_core::store::Occurrence;

pub fn wd_short(d: NaiveDate) -> &'static str {
    i18n::wochentag_kurz(d.weekday().num_days_from_monday() as usize)
}
/// Erster Buchstabe (als ganzes Zeichen, nicht als Byte).
pub fn initial(s: &str) -> &str {
    s.chars().next().map_or("", |c| &s[..c.len_utf8()])
}
pub fn wd_long(d: NaiveDate) -> &'static str {
    i18n::wochentag_lang(d.weekday().num_days_from_monday() as usize)
}
pub fn month(m: u32) -> &'static str {
    i18n::monat(m)
}

/// „Dezember 2026“ als Titel
pub fn month_year(d: NaiveDate) -> String {
    format!("{} {}", i18n::gross(month(d.month())), d.year())
}

/// „Di, 22. Dezember“
pub fn day_long(d: NaiveDate) -> String {
    match i18n::sprache() {
        Sprache::De => format!("{}, {}", wd_short(d), i18n::tag_monat(d)),
        _ => format!("{} {}", wd_short(d), i18n::tag_monat(d)),
    }
}

/// „21. – 27. Dezember 2026“, „28. Dezember 2026 – 3. Januar 2027“
pub fn date_range(s: NaiveDate, e: NaiveDate) -> String {
    let usa = i18n::sprache() == Sprache::En && i18n::format() == Format::Usa;
    if s.year() != e.year() {
        format!("{} {} – {} {}", i18n::tag_monat(s), s.year(), i18n::tag_monat(e), e.year())
    } else if s.month() == e.month() && usa {
        format!("{} – {}, {}", i18n::tag_monat(s), e.day(), e.year())
    } else if s.month() == e.month() {
        let punkt = if i18n::sprache() == Sprache::De { "." } else { "" };
        format!("{}{punkt} – {} {}", s.day(), i18n::tag_monat(e), e.year())
    } else {
        format!("{} – {} {}", i18n::tag_monat(s), i18n::tag_monat(e), e.year())
    }
}

/// „22. Dezember“
pub fn day_month(d: NaiveDate) -> String {
    i18n::tag_monat(d)
}

/// „22.12.2026“
pub fn date(d: NaiveDate) -> String {
    i18n::datum(d)
}

/// „28.12.“
pub fn day_dot_month(d: NaiveDate) -> String {
    i18n::datum_ohne_jahr(d)
}

/// „Mo 28.12.“
pub fn date_short(d: NaiveDate) -> String {
    format!("{} {}", wd_short(d), i18n::datum_ohne_jahr(d))
}

pub fn hm(t: NaiveTime) -> String {
    i18n::zeit(t)
}

/// Stundenbeschriftung im Raster: „08:00“ bzw. „8 AM“
pub fn hour_label(h: u32) -> String {
    let t = NaiveTime::from_hms_opt(h % 24, 0, 0).unwrap_or(NaiveTime::MIN);
    if i18n::format() == Format::Usa { hm(t).replace(":00", "") } else { hm(t) }
}

pub fn weekday_index(d: NaiveDate) -> u8 {
    d.weekday().number_from_monday() as u8
}

pub fn weekday_from(n: u8) -> Weekday {
    match n {
        1 => Weekday::Mon,
        2 => Weekday::Tue,
        3 => Weekday::Wed,
        4 => Weekday::Thu,
        5 => Weekday::Fri,
        6 => Weekday::Sat,
        _ => Weekday::Sun,
    }
}

/// Erster Tag der Woche, die `d` enthält (Wochenbeginn 1 = Montag … 7 = Sonntag).
pub fn week_start(d: NaiveDate, start: u8) -> NaiveDate {
    let wd = weekday_index(d) as i64;
    let diff = (wd - start as i64).rem_euclid(7);
    d - Duration::days(diff)
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + n;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    let mut day = d.day();
    loop {
        if let Some(x) = NaiveDate::from_ymd_opt(y, m, day) {
            return x;
        }
        day -= 1;
    }
}

/// Tage eines Monatsrasters (volle Wochen).
pub fn month_grid(month_first: NaiveDate, week_begin: u8) -> Vec<NaiveDate> {
    let start = week_start(month_first, week_begin);
    let next = add_months(month_first, 1);
    let mut v = Vec::new();
    let mut d = start;
    while d < next || !v.len().is_multiple_of(7) {
        v.push(d);
        d += Duration::days(1);
    }
    v
}

/// Lokales Beginn-/Endedatum eines Vorkommens (Ende inklusive).
pub fn occ_days(o: &Occurrence, tz: &Tz) -> (NaiveDate, NaiveDate) {
    if o.all_day {
        let s = o.start.date(tz);
        let e = o.end.date(tz);
        (s, if e > s { e - Duration::days(1) } else { s })
    } else {
        let s = o.start_utc.with_timezone(tz);
        let e = o.end_utc.with_timezone(tz);
        let mut ed = e.date_naive();
        if e > s && e.time() == NaiveTime::MIN {
            ed -= Duration::days(1);
        }
        (s.date_naive(), ed.max(s.date_naive()))
    }
}

/// Zeittext eines Vorkommens: „09:30 – 10:00“, „ganztägig“, „Fr 18:00 – So 14:00“.
pub fn occ_time(o: &Occurrence, tz: &Tz) -> String {
    let (sd, ed) = occ_days(o, tz);
    if o.all_day {
        if ed > sd { tf!(AllDayUntil, date_short(ed)) } else { Tx::AllDayLow.s().into() }
    } else {
        let s = o.start_utc.with_timezone(tz);
        let e = o.end_utc.with_timezone(tz);
        if ed > sd {
            format!("{} {} – {} {}", wd_short(sd), hm(s.time()), wd_short(e.date_naive()), hm(e.time()))
        } else if s == e {
            hm(s.time())
        } else {
            format!("{} – {}", hm(s.time()), hm(e.time()))
        }
    }
}

/// „in 15 Min“, „in 2 Std 5 Min“, „in 3 Tagen“
pub fn countdown(d: Duration) -> String {
    let m = d.num_minutes().max(0);
    let (h, r) = (m / 60, m % 60);
    match m {
        0 => Tx::Now.s().into(),
        1..60 => tf!(InMin, m),
        60..1440 if r == 0 => tf!(InHours, h),
        60..1440 => tf!(InHoursMin, h, r),
        1440..2880 => Tx::TomorrowLow.s().into(),
        _ => tf!(InDays, m / 1440),
    }
}

pub fn remaining(d: Duration) -> String {
    let m = d.num_minutes().max(0);
    let (h, r) = (m / 60, m % 60);
    match (h, r) {
        (0, _) => tf!(LeftMin, m),
        (_, 0) => tf!(LeftHours, h),
        _ => tf!(LeftHoursMin, h, r),
    }
}

/// Dauer in Minuten als Text: „1 Woche“, „2 Tage“, „3 Std“, „15 Min“
fn duration_text(min: i64) -> String {
    const TAG: i64 = 24 * 60;
    match min {
        m if m == 7 * TAG => Tx::OneWeek.s().into(),
        m if m % (7 * TAG) == 0 => tf!(NWeeks, m / (7 * TAG)),
        TAG => Tx::OneDay.s().into(),
        m if m % TAG == 0 => tf!(NDays, m / TAG),
        m if m % 60 == 0 => tf!(NHoursShort, m / 60),
        m => tf!(NMinShort, m),
    }
}

pub fn minutes_text(min: i64) -> String {
    if min == 0 { Tx::AtStart.s().into() } else { tf!(Before, duration_text(min)) }
}

fn secs_time(secs: i64) -> String {
    hm(NaiveTime::from_num_seconds_from_midnight_opt(secs.rem_euclid(86_400) as u32, 0).unwrap_or(NaiveTime::MIN))
}

/// Erinnerung als kurzer Text. Bei ganztägigen Terminen: „Vortag 18:00“.
pub fn alarm_text(a: &Alarm, all_day: bool, tz: &Tz) -> String {
    match &a.trigger {
        AlarmTrigger::Relative { offset_secs, related_end } => {
            let m = offset_secs / 60;
            if *related_end {
                return if m <= 0 { tf!(BeforeEnd, duration_text(-m)) } else { tf!(AfterEnd, duration_text(m)) };
            }
            if all_day && *offset_secs < 0 && offset_secs % 86_400 != 0 {
                // z. B. -PT6H → Vortag 18:00
                let secs = -offset_secs;
                let days = secs / 86_400 + 1;
                let t = secs_time(86_400 * days - secs);
                return if days == 1 { tf!(DayBeforeAt, t) } else { tf!(DaysBeforeAt, days, t) };
            }
            if *offset_secs > 0 {
                return tf!(AfterStart, duration_text(m));
            }
            minutes_text(-m)
        }
        AlarmTrigger::Absolute(u) => {
            let l = u.with_timezone(tz);
            tf!(OnDateAt, date(l.date_naive()), hm(l.time()))
        }
    }
}

/// Fälligkeit einer Aufgabe: (Text, überfällig?, heute?)
pub fn due_label(due: Option<&IcalTime>, now: DateTime<Tz>, long: bool) -> (String, bool, bool) {
    let Some(due) = due else { return (Tx::NoDate.s().into(), false, false) };
    let tz = now.timezone();
    let today = now.date_naive();
    let d = due.date(&tz);
    let time = if due.is_date() { None } else { Some(due.to_tz(&tz).time()) };
    let overdue = match time {
        Some(_) => due.to_utc(&tz) < now.to_utc(),
        None => d < today,
    };
    let tstr = time.map(|t| format!(" {}", hm(t))).unwrap_or_default();
    let text = if d == today {
        format!("{}{tstr}", Tx::TodayLow)
    } else if d == today - Duration::days(1) {
        if long { Tx::YesterdayDue.s().into() } else { Tx::YesterdayLow.s().into() }
    } else if d == today + Duration::days(1) {
        format!("{}{tstr}", Tx::TomorrowLow)
    } else if d < today {
        tf!(SinceDate, i18n::datum_ohne_jahr(d))
    } else {
        format!("{}{tstr}", date_short(d))
    };
    (text, overdue, d == today)
}

/// Kalenderwoche nach ISO 8601
pub fn iso_week(d: NaiveDate) -> u32 {
    d.iso_week().week()
}

/// Datum aus Benutzereingabe: „24.12.2026“, „24.12.“, „24/12/2026“, „2026-12-24“, „24.12.26“.
/// Mit Schrägstrich gilt in den USA Monat/Tag, sonst Tag/Monat.
pub fn parse_date(s: &str, fallback_year: i32) -> Option<NaiveDate> {
    let s = s.trim();
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let parts: Vec<&str> = s.split(['.', '/']).map(str::trim).collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let (mut day, mut m): (u32, u32) = (parts[0].parse().ok()?, parts[1].parse().ok()?);
    if s.contains('/') && i18n::format() == Format::Usa {
        std::mem::swap(&mut day, &mut m);
    }
    let y = match parts.get(2).filter(|p| !p.is_empty()) {
        Some(p) => {
            let v: i32 = p.parse().ok()?;
            if (0..100).contains(&v) { 2000 + v } else { v }
        }
        None => fallback_year,
    };
    NaiveDate::from_ymd_opt(y, m, day)
}

/// Uhrzeit aus Benutzereingabe: „9:30“, „09.30“, „930“, „9“, „6:30 PM“
pub fn parse_time(s: &str) -> Option<NaiveTime> {
    let mut s = s.trim().replace('.', ":").to_ascii_lowercase();
    let mut nachmittag = None;
    for (endung, pm) in [("am", false), ("pm", true), ("a:m:", false), ("p:m:", true)] {
        if let Some(r) = s.strip_suffix(endung) {
            nachmittag = Some(pm);
            s = r.trim().to_string();
            break;
        }
    }
    let (h, m): (u32, u32) = if let Some((h, m)) = s.split_once(':') {
        (h.trim().parse().ok()?, m.trim().parse().ok()?)
    } else {
        let n: u32 = s.parse().ok()?;
        match s.len() {
            1 | 2 => (n, 0),
            3 | 4 => (n / 100, n % 100),
            _ => return None,
        }
    };
    let h = match nachmittag {
        None => h,
        Some(_) if !(1..=12).contains(&h) => return None,
        Some(pm) => h % 12 + if pm { 12 } else { 0 },
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

/// Nur sichere Links öffnen (http, https, mailto, tel).
pub fn safe_link(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:") || l.starts_with("tel:"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Links in einem Text finden (für klickbare Links in Beschreibungen).
pub fn find_links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"' || c == '(' || c == ')') {
        let w = w.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if safe_link(w) && w.len() < 2048 && !out.iter().any(|x| x == w) {
            out.push(w.to_string());
        }
    }
    out
}

pub fn partstat_text(p: &str) -> &'static str {
    match p {
        "ACCEPTED" => Tx::PAccepted.s(),
        "DECLINED" => Tx::PDeclined.s(),
        "TENTATIVE" => Tx::PTentative.s(),
        "DELEGATED" => Tx::PDelegated.s(),
        _ => Tx::PPending.s(),
    }
}

/// Wiederholungsregel als Text („jede Woche am Mo, Mi“).
pub fn rrule_text(rule: &str) -> String {
    let parts: Vec<(String, String)> = rule
        .trim_start_matches("RRULE:")
        .split(';')
        .filter_map(|p| p.split_once('=').map(|(k, v)| (k.to_ascii_uppercase(), v.to_string())))
        .collect();
    let get = |k: &str| parts.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
    let n: u32 = get("INTERVAL").and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut s = match (get("FREQ").unwrap_or(""), n) {
        ("DAILY", 1) => Tx::RDaily.s().to_string(),
        ("DAILY", n) => tf!(RDays, n),
        ("WEEKLY", 1) => Tx::RWeekly.s().to_string(),
        ("WEEKLY", n) => tf!(RWeeks, n),
        ("MONTHLY", 1) => Tx::RMonthly.s().to_string(),
        ("MONTHLY", n) => tf!(RMonths, n),
        ("YEARLY", 1) => Tx::RYearly.s().to_string(),
        ("YEARLY", n) => tf!(RYears, n),
        (f, _) => tf!(RRule, f),
    };
    if let Some(days) = get("BYDAY") {
        let names: Vec<String> = days.split(',').map(byday_text).collect();
        s.push_str(&tf!(ROnDays, names.join(", ")));
    }
    if let Some(md) = get("BYMONTHDAY") {
        s.push_str(&tf!(ROnDay, md));
    }
    if let Some(c) = get("COUNT") {
        s.push_str(&tf!(RCount, c));
    }
    if let Some(u) = get("UNTIL")
        && let Ok(d) = NaiveDate::parse_from_str(u.get(..8).unwrap_or(u), "%Y%m%d")
    {
        s.push_str(&tf!(RUntil, date(d)));
    }
    s
}

/// „2.“, „2e“, „2º“, „2nd“
pub fn ordinal(n: i32) -> String {
    match i18n::sprache() {
        Sprache::De => format!("{n}."),
        Sprache::Fr => if n == 1 { "1er".into() } else { format!("{n}e") },
        Sprache::It => format!("{n}º"),
        Sprache::En => {
            let e = match (n.rem_euclid(10), n.rem_euclid(100)) {
                (_, 11..=13) => "th",
                (1, _) => "st",
                (2, _) => "nd",
                (3, _) => "rd",
                _ => "th",
            };
            format!("{n}{e}")
        }
    }
}

fn byday_text(code: &str) -> String {
    let code = code.trim();
    // Fremddaten: „2 Bytes vor dem Ende“ kann mitten in einem Zeichen liegen.
    let (num, day) = code.split_at_checked(code.len().saturating_sub(2)).unwrap_or(("", code));
    let idx = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == day);
    let name = idx.map(i18n::wochentag_kurz).unwrap_or(day);
    match num.parse::<i32>() {
        Ok(-1) => tf!(LastWd, name),
        Ok(n) => format!("{} {name}", ordinal(n)),
        Err(_) => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        assert_eq!(day_long(d), "Di, 22. Dezember");
        assert_eq!(iso_week(d), 52);
        assert_eq!(week_start(d, 1), NaiveDate::from_ymd_opt(2026, 12, 21).unwrap());
        assert_eq!(week_start(d, 7), NaiveDate::from_ymd_opt(2026, 12, 20).unwrap());
        assert_eq!(month_grid(first_of_month(d), 1).len(), 35);
        assert_eq!(parse_date("24.12.", 2026), NaiveDate::from_ymd_opt(2026, 12, 24));
        assert_eq!(parse_time("930"), NaiveTime::from_hms_opt(9, 30, 0));
        assert_eq!(countdown(Duration::minutes(15)), "in 15 Min");
        assert!(safe_link("https://x.org/a"));
        assert!(!safe_link("javascript:alert(1)"));
        assert!(!safe_link("file:///etc/passwd"));
        assert_eq!(find_links("Treffen: https://meet.google.com/abc. Danke"), vec!["https://meet.google.com/abc"]);
        assert_eq!(rrule_text("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE"), "alle 2 Wochen am Mo, Mi");
        assert_eq!(add_months(NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(), 1), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    #[test]
    fn regeln_mit_umlauten_stuerzen_nicht_ab() {
        for r in ["FREQ=WEEKLY;BYDAY=ä", "FREQ=WEEKLY;BYDAY=€", "FREQ=WEEKLY;BYDAY=1€O,MO", "FREQ=DAILY;UNTIL=2026122ä", "FREQ=DAILY;UNTIL=ääääääää", "BYDAY=", "FREQ=ü;INTERVAL=ß"] {
            rrule_text(r);
        }
        assert_eq!(rrule_text("FREQ=MONTHLY;BYDAY=-1FR"), "jeden Monat am letzten Fr");
        assert_eq!(rrule_text("FREQ=DAILY;UNTIL=20261224T120000Z"), format!("täglich, bis {}", date(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap())));
        assert_eq!(initial("Österreich"), "Ö");
        assert_eq!(initial(""), "");
    }

    #[test]
    fn eingaben_je_land() {
        let d = |y, m, t| NaiveDate::from_ymd_opt(y, m, t);
        assert_eq!(parse_date("3/4/2026", 2026), d(2026, 4, 3));
        assert_eq!(parse_time("6:30 PM"), NaiveTime::from_hms_opt(18, 30, 0));
        assert_eq!(parse_time("12 am"), NaiveTime::from_hms_opt(0, 0, 0));
        assert_eq!(parse_time("25:00"), None);
        assert_eq!(parse_time("13 pm"), None);
        i18n::mit_sprache(Sprache::En, Format::Usa, || {
            assert_eq!(parse_date("3/4/2026", 2026), d(2026, 3, 4));
            // Jede Ausgabe muss sich wieder einlesen lassen
            for h in 0..24 {
                let t = NaiveTime::from_hms_opt(h, 5, 0).unwrap();
                assert_eq!(parse_time(&hm(t)), Some(t));
            }
            let x = d(2026, 12, 3).unwrap();
            assert_eq!(parse_date(&date(x), 2000), Some(x));
        });
        for f in [Format::Punkt, Format::Strich] {
            i18n::mit_sprache(Sprache::Fr, f, || {
                let x = d(2026, 2, 11).unwrap();
                assert_eq!(parse_date(&date(x), 2000), Some(x));
            });
        }
    }

    #[test]
    fn texte_in_anderen_sprachen() {
        i18n::mit_sprache(Sprache::Fr, Format::Punkt, || {
            assert_eq!(day_long(NaiveDate::from_ymd_opt(2026, 8, 1).unwrap()), "sam 1er août");
            assert_eq!(rrule_text("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE"), "toutes les 2 semaines le lun, mer");
            assert_eq!(minutes_text(15), "15 min avant");
        });
        i18n::mit_sprache(Sprache::En, Format::Strich, || {
            assert_eq!(rrule_text("FREQ=MONTHLY;BYDAY=2TU"), "every month on 2nd Tue");
            assert_eq!(countdown(Duration::minutes(125)), "in 2 h 5 min");
        });
    }
}
