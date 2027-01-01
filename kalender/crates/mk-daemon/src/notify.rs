// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Desktop-Benachrichtigungen über org.freedesktop.Notifications (eigene Leiste von SuisseTux, GNOME, KDE …).

use mk_core::i18n::{self, Tx, tf};
use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use mk_core::alarms::PendingAlarm;
use mk_core::model::ItemKind;
use zbus::Variant as Value;

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
pub trait Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;
    fn close_notification(&self, id: u32) -> zbus::Result<()>;
    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;
    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

/// Maskiert Text für Benachrichtigungen mit Markup (Fremddaten dürfen kein Markup einschleusen).
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c if c.is_control() && c != '\n' => {}
            c => o.push(c),
        }
    }
    o
}

/// Kürzt sehr lange Fremdtexte (Schutz vor überlangen Benachrichtigungen).
fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max).collect::<String>()) }
}

fn day_label(t: DateTime<Utc>, now: DateTime<Utc>, tz: &Tz) -> String {
    let d = t.with_timezone(tz).date_naive();
    let today = now.with_timezone(tz).date_naive();
    match (d - today).num_days() {
        0 => Tx::Today.s().into(),
        1 => Tx::Tomorrow.s().into(),
        -1 => Tx::Yesterday.s().into(),
        2 => Tx::DayAfterTomorrow.s().into(),
        _ => {
            use chrono::Datelike;
            format!("{} {}", i18n::wochentag_kurz(d.weekday().num_days_from_monday() as usize), i18n::datum(d))
        }
    }
}

fn hm(t: DateTime<Utc>, tz: &Tz) -> String {
    i18n::zeit(t.with_timezone(tz).time())
}

fn relative(t: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let mins = (t - now).num_seconds() as f64 / 60.0;
    let m = mins.abs().round() as i64;
    let amount = if m < 60 {
        if m == 1 { Tx::OneMinute.s().to_string() } else { tf!(NMinutes, m) }
    } else if m < 60 * 48 {
        let h = (m as f64 / 60.0).round() as i64;
        if h == 1 { Tx::OneHour.s().to_string() } else { tf!(NHours, h) }
    } else {
        tf!(NDaysDat, (m as f64 / 1440.0).round() as i64)
    };
    if m == 0 {
        Tx::Now.s().into()
    } else if mins > 0.0 {
        tf!(InTime, amount)
    } else {
        tf!(AgoTime, amount)
    }
}

/// Überschrift und Text einer Erinnerung (ohne Markup-Maskierung).
pub fn format_alarm(a: &PendingAlarm, now: DateTime<Utc>, tz: &Tz) -> (String, String) {
    let title = if a.title.trim().is_empty() { Tx::Untitled.s().to_string() } else { clip(&a.title, 200) };
    let mut lines: Vec<String> = Vec::new();
    match a.kind {
        ItemKind::Event => {
            if let Some(start) = a.start {
                if a.all_day {
                    lines.push(tf!(DayAllDay, day_label(start, now, tz)));
                } else {
                    let mut l = format!("{}, {}", day_label(start, now, tz), hm(start, tz));
                    if let Some(end) = a.end {
                        if end > start {
                            if end.with_timezone(tz).date_naive() == start.with_timezone(tz).date_naive() {
                                l.push_str(&format!("–{}", hm(end, tz)));
                            } else {
                                l = tf!(RangeTo, l, format!("{}, {}", day_label(end, now, tz), hm(end, tz)));
                            }
                        }
                    }
                    lines.push(tf!(OClock, l));
                    let status = match a.end {
                        Some(end) if start <= now && now < end => Tx::RunningNow.s().to_string(),
                        Some(end) if end <= now => Tx::AlreadyOver.s().to_string(),
                        _ if start <= now => tf!(Began, relative(start, now)),
                        _ => tf!(Begins, relative(start, now)),
                    };
                    lines.push(status);
                }
            }
        }
        ItemKind::Task => {
            if let Some(due) = a.start {
                let when = if a.all_day { day_label(due, now, tz) } else { tf!(DayAtTime, day_label(due, now, tz), hm(due, tz)) };
                if due < now && (now - due) > Duration::minutes(1) {
                    lines.push(tf!(TaskOverdueSince, when));
                } else {
                    lines.push(tf!(TaskDue, when));
                }
            } else {
                lines.push(Tx::Task.s().into());
            }
        }
    }
    if !a.location.trim().is_empty() {
        lines.push(tf!(PlaceIs, clip(&a.location, 200)));
    }
    if a.snoozed {
        lines.push(Tx::AgainReminder.s().into());
    } else if now - a.at > Duration::minutes(5) {
        lines.push(tf!(MissedReminder, hm(a.at, tz)));
    }
    (title, lines.join("\n"))
}

pub struct Options {
    pub persistent: bool,
    pub sound: bool,
    pub snooze_min: i64,
    pub markup: bool,
    pub actions: bool,
}

/// Zeigt eine Erinnerung an und liefert die ID der Benachrichtigung.
pub async fn show(proxy: &NotificationsProxy<'_>, a: &PendingAlarm, now: DateTime<Utc>, tz: &Tz, o: &Options) -> zbus::Result<u32> {
    let (summary, body) = format_alarm(a, now, tz);
    let (summary, body) = if o.markup { (escape(&summary), escape(&body)) } else { (summary, body) };
    let snooze_label = tf!(SnoozeMin, o.snooze_min);
    let mut actions: Vec<&str> = Vec::new();
    if o.actions {
        actions.extend(["default", Tx::Open.s(), "snooze", snooze_label.as_str()]);
        if a.kind == ItemKind::Task {
            actions.extend(["done", Tx::Done.s()]);
        }
        actions.extend(["dismiss", "OK"]);
    }
    let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
    hints.insert("urgency", Value::U8(if o.persistent { 2 } else { 1 }));
    hints.insert("resident", Value::Bool(o.persistent));
    hints.insert("desktop-entry", Value::from("suicalendar"));
    hints.insert("category", Value::from("x-suicalendar.reminder"));
    if o.sound {
        hints.insert("sound-name", Value::from("message-new-instant"));
    } else {
        hints.insert("suppress-sound", Value::Bool(true));
    }
    proxy
        .notify("SuiCalendar", 0, "suicalendar", &summary, &body, &actions, hints, if o.persistent { 0 } else { -1 })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn alarm(kind: ItemKind, start: DateTime<Utc>, end: Option<DateTime<Utc>>, all_day: bool) -> PendingAlarm {
        PendingAlarm {
            key: "k".into(),
            item_id: "i".into(),
            kind,
            title: "Zahnarzt <b>Kontrolle</b>".into(),
            location: "Praxis Dr. Weber & Partner".into(),
            url: String::new(),
            start: Some(start),
            end,
            all_day,
            at: start - Duration::minutes(15),
            color: "#0b5fcc".into(),
            snoozed: false,
        }
    }

    #[test]
    fn texts() {
        let tz = chrono_tz::Europe::Berlin;
        let start = Utc.with_ymd_and_hms(2026, 12, 22, 14, 0, 0).unwrap(); // 15:00 MEZ
        let a = alarm(ItemKind::Event, start, Some(start + Duration::minutes(45)), false);
        let (s, b) = format_alarm(&a, start - Duration::minutes(15), &tz);
        assert_eq!(s, "Zahnarzt <b>Kontrolle</b>");
        assert_eq!(b, "Heute, 15:00–15:45 Uhr\nbeginnt in 15 Minuten\nOrt: Praxis Dr. Weber & Partner");
        assert_eq!(escape(&s), "Zahnarzt &lt;b&gt;Kontrolle&lt;/b&gt;");
        assert!(escape(&b).contains("Weber &amp; Partner"));
        let (_, b) = format_alarm(&a, start + Duration::minutes(10), &tz);
        assert!(b.contains("läuft gerade"));
        let mut early = a.clone();
        early.at = start - Duration::hours(4);
        let (_, b) = format_alarm(&early, start - Duration::hours(1), &tz);
        assert!(b.contains("(verpasste Erinnerung von 11:00 Uhr)"), "{b}");
        let day = Utc.with_ymd_and_hms(2026, 12, 23, 23, 0, 0).unwrap();
        let g = alarm(ItemKind::Event, day, None, true);
        let (_, b) = format_alarm(&g, Utc.with_ymd_and_hms(2026, 12, 23, 17, 0, 0).unwrap(), &tz);
        assert!(b.starts_with("Morgen · ganztägig"), "{b}");
        let t = alarm(ItemKind::Task, start, None, false);
        let (_, b) = format_alarm(&t, start + Duration::hours(2), &tz);
        assert!(b.starts_with("Aufgabe überfällig seit Heute, 15:00 Uhr"), "{b}");
        assert_eq!(relative(start + Duration::hours(25), start), "in 25 Stunden");
        assert_eq!(escape("a\u{7}b"), "ab");
    }
}
