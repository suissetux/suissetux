// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Editoren für Termine und Aufgaben sowie die Rückfragen.

use mk_core::i18n::{Tx, tf};
use iced::widget::{Space, button, checkbox, column, container, pick_list, row, scrollable, slider, text_editor, text_input};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use mk_core::edit::Scope;
use mk_core::store::AccountKind;

use crate::auswahl::{self, Feld, datum_muster};
use crate::app::{App, EvMsg, Message, Pending, TkMsg};
use crate::forms::{self, EventForm, Freq, MonthMode, RepeatEnd, RepeatForm, TaskForm, Unit};
use crate::style::{self, Ui, hex};
use crate::widgets::{btn, btn_ghost, btn_primary, hline, t, tb, timezones};
use crate::{data::Data, fmt};

/// Auswahl-Eintrag mit ID und Anzeigename
#[derive(Debug, Clone, PartialEq)]
pub struct Opt {
    pub id: String,
    pub label: String,
}

impl std::fmt::Display for Opt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn cal_opts(data: &Data, tasks: bool) -> Vec<Opt> {
    let list = if tasks { data.writable_task_lists() } else { data.writable_event_calendars() };
    list.into_iter()
        .map(|c| {
            let acc = data.accounts.iter().find(|a| a.id == c.account_id).map(crate::data::account_name).unwrap_or_default();
            Opt { id: c.id.clone(), label: if acc.is_empty() { c.name.clone() } else { format!("{} ({acc})", c.name) } }
        })
        .collect()
}

fn input<'a>(ui: &Ui, ph: &str, v: &str, f: impl Fn(String) -> Message + 'a) -> text_input::TextInput<'a, Message> {
    text_input(ph, v)
        .on_input(f)
        .size(ui.s())
        .font(ui.font)
        .padding(Padding::from([ui.gap(6.0), ui.gap(10.0)]))
        .style(style::input(ui.pal, ui.r(8.0)))
}

fn field<'a>(ui: &Ui, label: &'a str, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![container(t(ui, label, 13.0, ui.pal.text2)).width(ui.size(13.0) * 9.0).padding(Padding { top: ui.gap(6.0), ..Padding::ZERO }), container(content).width(Length::Fill)]
        .spacing(ui.gap(10.0))
        .into()
}

fn cb<'a>(ui: &Ui, label: &'a str, v: bool, f: impl Fn(bool) -> Message + 'a) -> Element<'a, Message> {
    checkbox(v).label(label).on_toggle(f).size(ui.s() + 3.0).text_size(ui.s()).font(ui.font).spacing(ui.gap(8.0)).style(style::kasten(ui.pal)).into()
}

fn chip<'a>(ui: &Ui, label: String, active: bool, msg: Message) -> Element<'a, Message> {
    let pal = ui.pal;
    button(t(ui, label, 13.0, if active { pal.on_accent } else { pal.text }))
        .on_press(msg)
        .padding(Padding::from([ui.gap(4.0), ui.gap(10.0)]))
        .style(style::filled(if active { pal.accent } else { pal.field }, if active { pal.on_accent } else { pal.text }, Some((pal.border_strong, if active { 0.0 } else { 1.0 })), 999.0, pal.hover))
        .into()
}

fn dialog_frame<'a>(ui: &Ui, heading: &'a str, body: Element<'a, Message>, buttons: Element<'a, Message>, error: Option<&'a str>, warning: Option<&'a str>, long: bool) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut foot = column![].spacing(ui.gap(8.0));
    if let Some(e) = error {
        foot = foot.push(container(t(ui, e, 13.0, pal.danger)).padding(Padding::from([ui.gap(6.0), ui.gap(10.0)])).width(Length::Fill).style(move |_| style::rounded_bg(style::alpha(pal.danger, 0.1), 8.0)));
    }
    if let Some(w) = warning {
        foot = foot.push(container(t(ui, w, 13.0, pal.text)).padding(Padding::from([ui.gap(6.0), ui.gap(10.0)])).width(Length::Fill).style(move |_| style::rounded_bg(style::alpha(hex("#f9a825"), 0.18), 8.0)));
    }
    foot = foot.push(buttons);
    column![
        container(tb(ui, heading, 20.0, pal.text)).padding(Padding { top: ui.gap(20.0), right: ui.gap(22.0), bottom: ui.gap(8.0), left: ui.gap(22.0) }),
        if long {
            Element::from(scrollable(container(body).padding(Padding { top: ui.gap(6.0), right: ui.gap(22.0), bottom: ui.gap(12.0), left: ui.gap(22.0) })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill))
        } else {
            container(body).padding(Padding { top: ui.gap(6.0), right: ui.gap(22.0), bottom: ui.gap(12.0), left: ui.gap(22.0) }).into()
        },
        hline(pal.border, 1.0),
        container(foot).padding(Padding::from([ui.gap(14.0), ui.gap(22.0)])),
    ]
    .into()
}

fn repeat_ui<'a, F>(app: &'a App, ui: &Ui, bis: Feld, r: &'a RepeatForm, start: Option<chrono::NaiveDate>, weekly_days: bool, map: F) -> Element<'a, Message>
where
    F: Fn(RepMsg) -> Message + Clone + 'a,
{
    let pal = ui.pal;
    if r.freq == Freq::Benutzerdefiniert {
        let raw = r.raw.clone().unwrap_or_default();
        let m2 = map.clone();
        return column![
            t(ui, tf!(CustomRule, fmt::rrule_text(&raw)), 13.0, pal.text),
            t(ui, Tx::CustomRuleKept.s(), 13.0, pal.text2),
            row![btn(ui, Tx::ReplaceRule.s(), m2(RepMsg::Freq(Freq::Woechentlich))), btn(ui, Tx::RemoveRepeat.s(), map(RepMsg::Freq(Freq::Keine)))].spacing(ui.gap(8.0)),
        ]
        .spacing(ui.gap(6.0))
        .into();
    }
    let m = map.clone();
    let mut col = column![crate::liste::liste(pick_list(Freq::ALL, Some(r.freq), move |f| m(RepMsg::Freq(f))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))].spacing(ui.gap(8.0));
    if r.freq == Freq::Keine {
        return col.into();
    }
    let unit = match r.freq {
        Freq::Taeglich => Tx::DaysUnit.s(),
        Freq::Woechentlich => Tx::WeeksUnit.s(),
        Freq::Monatlich => Tx::MonthsUnit.s(),
        _ => Tx::YearsUnit.s(),
    };
    let m = map.clone();
    col = col.push(row![t(ui, Tx::Every.s(), 13.0, pal.text2), input(ui, "1", &r.interval, move |s| m(RepMsg::Interval(s))).width(ui.size(13.0) * 4.0), t(ui, unit, 13.0, pal.text2)].spacing(ui.gap(8.0)).align_y(Alignment::Center));
    if r.freq == Freq::Woechentlich && weekly_days {
        let mut days = row![].spacing(ui.gap(4.0));
        for (i, n) in (0..7).map(|i| (i, mk_core::i18n::wochentag_kurz(i))) {
            days = days.push(chip(ui, n.to_string(), r.weekdays[i], map(RepMsg::Weekday(i))));
        }
        col = col.push(days);
    }
    if r.freq == Freq::Monatlich
        && let Some(d) = start {
            let (a, b) = forms::month_mode_labels(d);
            col = col.push(row![chip(ui, a, r.month_mode == MonthMode::Tag, map(RepMsg::MonthMode(MonthMode::Tag))), chip(ui, b, r.month_mode == MonthMode::Wochentag, map(RepMsg::MonthMode(MonthMode::Wochentag)))].spacing(ui.gap(6.0)));
        }
    let m = map.clone();
    let mut end = row![crate::liste::liste(pick_list([RepeatEnd::Nie, RepeatEnd::Anzahl, RepeatEnd::Bis], Some(r.end), move |e| m(RepMsg::End(e))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    match r.end {
        RepeatEnd::Anzahl => {
            let m = map.clone();
            end = end.push(input(ui, "10", &r.count, move |s| m(RepMsg::Count(s))).width(ui.size(13.0) * 4.0)).push(t(ui, Tx::Times.s(), 13.0, pal.text2));
        }
        RepeatEnd::Bis => {
            let m = map.clone();
            end = end.push(auswahl::feld(app, ui, bis, &r.until, ui.size(13.0) * 8.0, input(ui, &datum_muster(), &r.until, move |s| m(RepMsg::Until(s)))));
        }
        RepeatEnd::Nie => {}
    }
    col.push(end).into()
}

#[derive(Debug, Clone)]
pub enum RepMsg {
    Freq(Freq),
    Interval(String),
    Weekday(usize),
    MonthMode(MonthMode),
    End(RepeatEnd),
    Count(String),
    Until(String),
}

fn ev_rep(m: RepMsg) -> Message {
    Message::Ev(match m {
        RepMsg::Freq(f) => EvMsg::Freq(f),
        RepMsg::Interval(s) => EvMsg::Interval(s),
        RepMsg::Weekday(i) => EvMsg::Weekday(i),
        RepMsg::MonthMode(x) => EvMsg::MonthMode(x),
        RepMsg::End(e) => EvMsg::End(e),
        RepMsg::Count(s) => EvMsg::Count(s),
        RepMsg::Until(s) => EvMsg::Until(s),
    })
}

fn tk_rep(m: RepMsg) -> Message {
    Message::Tk(match m {
        RepMsg::Freq(f) => TkMsg::Freq(f),
        RepMsg::Interval(s) => TkMsg::Interval(s),
        RepMsg::Weekday(_) | RepMsg::MonthMode(_) => return Message::Noop,
        RepMsg::End(e) => TkMsg::End(e),
        RepMsg::Count(s) => TkMsg::Count(s),
        RepMsg::Until(s) => TkMsg::Until(s),
    })
}

fn alarms_ui<'a>(ui: &Ui, alarms: &'a [forms::AlarmForm], kept: usize, task: bool) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut col = column![].spacing(ui.gap(6.0));
    for (i, a) in alarms.iter().enumerate() {
        let (am, un, rm): (Message, Box<dyn Fn(String) -> Message>, Box<dyn Fn(Unit) -> Message>) = if task {
            (Message::Tk(TkMsg::AlarmRemove(i)), Box::new(move |s| Message::Tk(TkMsg::AlarmAmount(i, s))), Box::new(move |u| Message::Tk(TkMsg::AlarmUnit(i, u))))
        } else {
            (Message::Ev(EvMsg::AlarmRemove(i)), Box::new(move |s| Message::Ev(EvMsg::AlarmAmount(i, s))), Box::new(move |u| Message::Ev(EvMsg::AlarmUnit(i, u))))
        };
        col = col.push(
            row![
                input(ui, "15", &a.amount, un).width(ui.size(13.0) * 4.0),
                crate::liste::liste(pick_list(Unit::ALL, Some(a.unit), rm).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0)))),
                btn_ghost(ui, Tx::Remove.s(), 13.0, am),
            ]
            .spacing(ui.gap(8.0))
            .align_y(Alignment::Center),
        );
    }
    if kept > 0 {
        col = col.push(t(ui, tf!(KeptReminders, kept), 13.0, pal.text2));
    }
    col.push(btn_ghost(ui, Tx::AddReminder.s(), 13.0, if task { Message::Tk(TkMsg::AlarmAdd) } else { Message::Ev(EvMsg::AlarmAdd) })).into()
}

fn color_ui<'a>(app: &'a App, ui: &Ui, cal_id: &str, current: Option<&'a String>) -> Element<'a, Message> {
    let pal = ui.pal;
    let kind = app.data.account_of(cal_id).map(|a| a.kind);
    let mut palette: Vec<(String, String)> = Vec::new();
    let google: Vec<(String, String)> = mk_core::colors::GOOGLE_EVENT_COLORS.iter().map(|(_, n, h)| (n.to_string(), h.to_string())).collect();
    let nc: Vec<(String, String)> = mk_core::colors::NEXTCLOUD_COLORS.iter().map(|h| (h.to_string(), h.to_string())).collect();
    match kind {
        Some(AccountKind::Google) => palette.extend(google),
        Some(AccountKind::CalDav) => palette.extend(nc),
        _ => {
            palette.extend(google);
            palette.extend(nc);
        }
    }
    let cal_color = app.data.calendar(cal_id).map(|c| c.color.clone()).unwrap_or_else(|| mk_core::colors::LOCAL_DEFAULT.into());
    let sz = ui.s() + 9.0;
    let sw = |hexc: String, selected: bool, msg: Message| -> Element<'a, Message> {
        let c = hex(&hexc);
        button(Space::new().width(sz).height(sz))
            .padding(0)
            .on_press(msg)
            .style(move |_, _| button::Style {
                background: Some(c.into()),
                border: Border { color: if selected { pal.text } else { Color::TRANSPARENT }, width: if selected { 2.5 } else { 0.0 }, radius: 999.0.into() },
                ..button::Style::default()
            })
            .into()
    };
    let mut r = row![
        row![sw(cal_color, current.is_none(), Message::Ev(EvMsg::Color(None))), t(ui, Tx::CalendarColor.s(), 13.0, pal.text2)].spacing(ui.gap(6.0)).align_y(Alignment::Center)
    ]
    .spacing(ui.gap(6.0))
    .align_y(Alignment::Center);
    for (_name, h) in palette {
        let sel = current.and_then(|c| mk_core::colors::normalize(c)).as_deref() == Some(h.as_str());
        r = r.push(sw(h.clone(), sel, Message::Ev(EvMsg::Color(Some(h)))));
    }
    r.wrap().into()
}

pub fn event_editor<'a>(app: &'a App, ui: &Ui, f: &'a EventForm) -> Element<'a, Message> {
    let pal = ui.pal;
    let local = app.tz();
    let opts = cal_opts(&app.data, false);
    let sel = opts.iter().find(|o| o.id == f.calendar_id).cloned();
    let start = f.parsed_start().map(|d| d.date());
    let mut col = column![
        input(ui, Tx::AddTitle.s(), &f.title, |s| Message::Ev(EvMsg::Title(s))).size(ui.size(18.0)).id("editor-titel"),
        field(ui, Tx::Calendar.s(), crate::liste::liste(pick_list(opts, sel, |o: Opt| Message::Ev(EvMsg::Calendar(o.id))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))),
        field(ui, "", cb(ui, Tx::AllDay.s(), f.all_day, |b| Message::Ev(EvMsg::AllDay(b)))),
    ]
    .spacing(ui.gap(10.0));
    let dw = ui.size(13.0) * 8.0;
    let tw = ui.size(13.0) * 5.0;
    let muster = datum_muster();
    let mut beg = row![auswahl::feld(app, ui, Feld::Beginn, &f.start_date, dw, input(ui, &muster, &f.start_date, |s| Message::Ev(EvMsg::StartDate(s))))].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    let mut end = row![auswahl::feld(app, ui, Feld::Ende, &f.end_date, dw, input(ui, &muster, &f.end_date, |s| Message::Ev(EvMsg::EndDate(s))))].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    if !f.all_day {
        beg = beg.push(auswahl::feld(app, ui, Feld::BeginnZeit, &f.start_time, tw, input(ui, "09:00", &f.start_time, |s| Message::Ev(EvMsg::StartTime(s)))));
        end = end.push(auswahl::feld(app, ui, Feld::EndeZeit, &f.end_time, tw, input(ui, "10:00", &f.end_time, |s| Message::Ev(EvMsg::EndTime(s)))));
    }
    if let Some(d) = start {
        beg = beg.push(t(ui, fmt::wd_long(d), 13.0, pal.text2));
    }
    col = col.push(field(ui, Tx::Start.s(), beg));
    col = col.push(field(ui, Tx::End.s(), end));
    if !f.all_day {
        let tzs = timezones(&f.tz, local.name());
        col = col.push(field(ui, Tx::TimeZone.s(), crate::liste::liste(pick_list(tzs, Some(f.tz.clone()), |s| Message::Ev(EvMsg::Tz(s))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))));
    }
    col = col.push(field(ui, Tx::Place.s(), input(ui, Tx::PlaceHint.s(), &f.location, |s| Message::Ev(EvMsg::Location(s)))));
    col = col.push(field(
        ui,
        Tx::Description.s(),
        text_editor(&f.description)
            .on_action(|a| Message::Ev(EvMsg::Description(a)))
            .size(ui.s())
            .font(ui.font)
            .height(ui.line(ui.s()) * 4.0 + 12.0)
            .padding(ui.gap(8.0))
            .style(style::editor(ui.pal, ui.r(9.0))),
    ));
    col = col.push(field(ui, Tx::Repeat.s(), repeat_ui(app, ui, Feld::Bis, &f.repeat, start, true, ev_rep)));
    col = col.push(field(ui, Tx::Reminders.s(), alarms_ui(ui, &f.alarms, f.kept_alarms.len(), false)));
    col = col.push(field(
        ui,
        Tx::ShowAs.s(),
        row![chip(ui, Tx::Busy.s().into(), f.busy, Message::Ev(EvMsg::Busy(true))), chip(ui, Tx::Free.s().into(), !f.busy, Message::Ev(EvMsg::Busy(false)))].spacing(ui.gap(6.0)),
    ));
    let mut st = row![].spacing(ui.gap(6.0));
    for (l, v) in [(Tx::Confirmed.s(), "CONFIRMED"), (Tx::Tentative.s(), "TENTATIVE"), (Tx::StatusCancelled.s(), "CANCELLED")] {
        st = st.push(chip(ui, l.into(), f.status == v, Message::Ev(EvMsg::Status(v.into()))));
    }
    col = col.push(field(ui, Tx::Status.s(), st));
    col = col.push(field(ui, Tx::Visibility.s(), cb(ui, Tx::PrivateHint.s(), f.private, |b| Message::Ev(EvMsg::Private(b)))));
    col = col.push(field(ui, Tx::Colour.s(), color_ui(app, ui, &f.calendar_id, f.color.as_ref())));
    col = col.push(field(ui, Tx::Categories.s(), input(ui, Tx::CategoriesHint.s(), &f.categories, |s| Message::Ev(EvMsg::Categories(s)))));
    col = col.push(field(ui, Tx::Link.s(), input(ui, "https://…", &f.url, |s| Message::Ev(EvMsg::Url(s)))));

    let buttons = row![Space::new().width(Length::Fill), btn(ui, Tx::Cancel.s(), Message::CloseOverlay), btn_primary(ui, Tx::Save.s(), Message::SaveEvent)].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    let heading = if f.target.is_some() { Tx::EditEvent.s() } else { Tx::NewEvent.s() };
    dialog_frame(ui, heading, col.into(), buttons.into(), f.error.as_deref(), f.warning.as_deref(), true)
}

pub fn task_editor<'a>(app: &'a App, ui: &Ui, f: &'a TaskForm) -> Element<'a, Message> {
    let pal = ui.pal;
    let opts = cal_opts(&app.data, true);
    let sel = opts.iter().find(|o| o.id == f.list_id).cloned();
    let dw = ui.size(13.0) * 8.0;
    let tw = ui.size(13.0) * 5.0;
    let mut parents: Vec<Opt> = vec![Opt { id: String::new(), label: Tx::NoParent.s().into() }];
    for tr in app.data.tasks.iter().filter(|t| t.calendar_id == f.list_id && Some(&t.item_id) != f.item_id.as_ref() && !t.data.is_done() && t.data.uid != f.base.uid) {
        parents.push(Opt { id: tr.data.uid.clone(), label: tr.data.summary.clone() });
    }
    let psel = parents.iter().find(|p| Some(&p.id) == f.parent.as_ref()).cloned().or_else(|| parents.first().cloned());
    let rstart = fmt::parse_date(&f.due_date, chrono::Datelike::year(&app.today()));
    let col = column![
        input(ui, Tx::TaskTitle.s(), &f.title, |s| Message::Tk(TkMsg::Title(s))).size(ui.size(18.0)).id("aufgabe-titel"),
        field(ui, Tx::List.s(), crate::liste::liste(pick_list(opts, sel, |o: Opt| Message::Tk(TkMsg::List(o.id))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))),
        field(
            ui,
            Tx::Due.s(),
            row![
                auswahl::feld(app, ui, Feld::Faellig, &f.due_date, dw, input(ui, &datum_muster(), &f.due_date, |s| Message::Tk(TkMsg::DueDate(s)))),
                auswahl::feld(app, ui, Feld::FaelligZeit, &f.due_time, tw * 2.1, input(ui, Tx::TimeOptional.s(), &f.due_time, |s| Message::Tk(TkMsg::DueTime(s))))
            ]
            .spacing(ui.gap(8.0))
        ),
        field(ui, Tx::Start.s(), auswahl::feld(app, ui, Feld::AufgabeBeginn, &f.start_date, dw, input(ui, &datum_muster(), &f.start_date, |s| Message::Tk(TkMsg::StartDate(s))))),
        field(ui, Tx::Priority.s(), {
            let mut r = row![].spacing(ui.gap(6.0));
            for l in forms::PRIORITIES {
                r = r.push(chip(ui, forms::priority_label(l).into(), f.priority == l, Message::Tk(TkMsg::Priority(l))));
            }
            r
        }),
        field(ui, Tx::Status.s(), {
            let mut r = row![].spacing(ui.gap(6.0));
            for l in forms::TASK_STATUS {
                r = r.push(chip(ui, forms::task_status_label(l).into(), f.status == l, Message::Tk(TkMsg::Status(l))));
            }
            r
        }),
        field(
            ui,
            Tx::Progress.s(),
            row![slider(0.0..=100.0, f.percent, |p| Message::Tk(TkMsg::Percent(p))).step(10.0_f32), t(ui, format!("{} %", f.percent.round()), 13.0, pal.text)]
                .spacing(ui.gap(10.0))
                .align_y(Alignment::Center)
        ),
        field(ui, Tx::Parent.s(), crate::liste::liste(pick_list(parents, psel, |o: Opt| Message::Tk(TkMsg::Parent((!o.id.is_empty()).then_some(o.id)))).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0))))),
        field(
            ui,
            Tx::Notes.s(),
            text_editor(&f.notes).on_action(|a| Message::Tk(TkMsg::Notes(a))).size(ui.s()).font(ui.font).height(ui.line(ui.s()) * 4.0 + 12.0).padding(ui.gap(8.0)).style(style::editor(ui.pal, ui.r(9.0)))
        ),
        field(ui, Tx::Reminders.s(), alarms_ui(ui, &f.alarms, f.kept_alarms.len(), true)),
        field(ui, Tx::Repeat.s(), repeat_ui(app, ui, Feld::AufgabeBis, &f.repeat, rstart, false, tk_rep)),
        field(ui, Tx::Categories.s(), input(ui, Tx::TaskCategoriesHint.s(), &f.categories, |s| Message::Tk(TkMsg::Categories(s)))),
    ]
    .spacing(ui.gap(10.0));
    let mut buttons = row![].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    if let Some(id) = &f.item_id {
        buttons = buttons.push(
            button(t(ui, Tx::Delete.s(), 13.0, pal.danger)).on_press(Message::DeleteTask(id.clone())).padding(Padding::from([ui.gap(5.0), ui.gap(12.0)])).style(style::danger_outline(pal, ui.r(8.0))),
        );
        buttons = buttons.push(btn_ghost(ui, Tx::AddSubtask.s(), 13.0, Message::NewTask(Some(f.base.uid.clone()))));
    }
    buttons = buttons.push(Space::new().width(Length::Fill)).push(btn(ui, Tx::Cancel.s(), Message::CloseOverlay)).push(btn_primary(ui, Tx::Save.s(), Message::SaveTask));
    let heading = if f.item_id.is_some() { Tx::EditTask.s() } else { Tx::NewTask.s() };
    dialog_frame(ui, heading, col.into(), buttons.into(), f.error.as_deref(), None, true)
}

pub fn scope_dialog<'a>(ui: &Ui, p: &'a Pending) -> Element<'a, Message> {
    let pal = ui.pal;
    let what = match p {
        Pending::Save { .. } => Tx::SeriesChange.s(),
        Pending::Delete { .. } => Tx::SeriesDelete.s(),
        Pending::Move { .. } => Tx::SeriesMove.s(),
        Pending::Resize { .. } => Tx::SeriesResize.s(),
    };
    let opt = |label: &'a str, sub: &'a str, scope: Scope| -> Element<'a, Message> {
        button(column![tb(ui, label, 15.0, pal.text), t(ui, sub, 13.0, pal.text2)].spacing(2))
            .on_press(Message::ScopeChosen(scope))
            .width(Length::Fill)
            .padding(Padding::from([ui.gap(10.0), ui.gap(14.0)]))
            .style(style::outline(pal, ui.r(10.0)))
            .into()
    };
    let weg = matches!(p, Pending::Delete { .. });
    let mut body = column![t(ui, if weg { Tx::WhichEventsDelete.s() } else { Tx::WhichEvents.s() }, 15.0, pal.text)].spacing(ui.gap(10.0));
    if !matches!(p, Pending::Save { regel: true, .. }) {
        body = body.push(opt(Tx::OnlyThis.s(), Tx::OnlyThisSub.s(), Scope::This));
    }
    body = body
        .push(opt(Tx::ThisAndFollowing.s(), Tx::ThisAndFollowingSub.s(), Scope::ThisAndFollowing))
        .push(opt(Tx::WholeSeries.s(), if weg { Tx::WholeSeriesDeleteSub.s() } else { Tx::WholeSeriesSub.s() }, Scope::All));
    let buttons = row![Space::new().width(Length::Fill), btn(ui, Tx::Cancel.s(), Message::CloseOverlay)];
    dialog_frame(ui, what, body.into(), buttons.into(), None, None, false)
}

pub fn confirm_dialog<'a>(ui: &Ui, text: &'a str, yes: &'a str) -> Element<'a, Message> {
    let pal = ui.pal;
    let buttons = row![
        Space::new().width(Length::Fill),
        btn(ui, Tx::Cancel.s(), Message::CloseOverlay),
        button(t(ui, yes, 14.0, hex("#ffffff"))).on_press(Message::Confirmed).padding(Padding::from([ui.gap(6.0), ui.gap(14.0)])).style(style::filled(pal.danger, hex("#ffffff"), None, ui.r(9.0), style::alpha(Color::BLACK, 0.15))),
    ]
    .spacing(ui.gap(8.0));
    dialog_frame(ui, Tx::PleaseConfirm.s(), t(ui, text, 15.0, pal.text).into(), buttons.into(), None, None, false)
}
