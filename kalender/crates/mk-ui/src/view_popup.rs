// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Popup rechts unten (Entwurf 1): Uhr, „Als Nächstes“, Aufgaben, Monat/Agenda.

use mk_core::i18n::{Tx, tf};
use chrono::{Datelike, Duration};
use iced::widget::{Space, button, canvas, column, container, mouse_area, progress_bar, row, scrollable, stack, text};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use mk_core::model::ItemKind;
use mk_core::store::Occurrence;

use crate::app::{App, Message};
use crate::feld::{Stil, feld};
use crate::fmt;
use crate::neu::{self, Neu};
use crate::style::{self, Ui, hex};
use crate::widgets::{btn_ghost, check, hline, mit_bild, occ_row, t, tb, title};

pub fn view(app: &App) -> Element<'_, Message> {
    let ui = app.ui();
    let pal = ui.pal;
    let top = top_row(app, &ui);

    let month = app.popup_month;
    let header = row![
        row![tb(&ui, mk_core::i18n::gross(fmt::month(month.month())), 20.0, pal.text), t(&ui, month.year().to_string(), 20.0, pal.muted)]
            .spacing(ui.gap(6.0))
            .align_y(Alignment::Center),
        btn_ghost(&ui, "‹", 18.0, Message::PopupPrev),
        button(mit_bild(&ui, "heute", t(&ui, Tx::Today.s(), 13.0, pal.text2)))
            .on_press(Message::PopupToday)
            .padding(Padding::from([ui.gap(4.0), ui.gap(9.0)]))
            .style(style::ghost(pal, 999.0)),
        btn_ghost(&ui, "›", 18.0, Message::PopupNext),
        Space::new().width(Length::Fill),
        segment(&ui, app.popup_agenda),
        btn_ghost(&ui, Tx::OpenCalendar.s(), 13.0, Message::ShowMain),
        btn_ghost(&ui, "×", 18.0, Message::ClosePopup),
    ]
    .spacing(ui.gap(4.0))
    .align_y(Alignment::Center);

    let sicht = app.inhalt_sichtbar();
    let versatz = app.versatz();
    let body: Element<'_, Message> = style::mit_deckkraft(sicht, || {
        let ui = app.ui();
        if app.popup_agenda { agenda(app, &ui) } else { month_view(app, &ui) }
    });
    let body = container(body).padding(Padding { left: versatz.max(0.0), right: (-versatz).max(0.0), ..Padding::ZERO });

    let content = column![top, header, body].spacing(ui.gap(14.0));
    let r = ui.r(crate::popup::ECKE);
    let karte = container(scrollable(container(content).padding(Padding::from([0.0, ui.gap(4.0)]))).direction(style::balken()).spacing(ui.gap(6.0)).style(style::scroll(ui.pal)).height(Length::Fill))
        .padding(ui.gap(18.0))
        .width(Length::Fill)
        .height(Length::Fill);
    if pal.licht.is_none() {
        return karte.style(move |_| style::popup_card(pal, r)).into();
    }
    // Aus Glas: dieselbe Umrandung und Lichtkante wie Startmenü und Schnelleinstellungen
    stack![karte.style(move |_| style::glasflaeche(pal, r)), canvas(style::Kante { pal, radius: r }).width(Length::Fill).height(Length::Fill)].into()
}

fn segment<'a>(ui: &Ui, agenda: bool) -> Element<'a, Message> {
    let pal = ui.pal;
    let b = |label: &'a str, active: bool, msg: Message| {
        button(t(ui, label, 13.0, if active { pal.on_accent } else { pal.text2 }))
            .padding(Padding::from([ui.gap(4.0), ui.gap(12.0)]))
            .on_press(msg)
            .style(style::segment(pal, active, 7.0))
    };
    container(row![b(Tx::ViewMonth.s(), !agenda, Message::PopupAgenda(false)), b(Tx::ViewAgenda.s(), agenda, Message::PopupAgenda(true))])
        .padding(3)
        .style(move |_| style::rounded_bg(pal.field, 999.0))
        .into()
}

/// Nächster Termin: (Vorkommen, läuft gerade?)
pub fn next_event(app: &App) -> Option<(&Occurrence, bool)> {
    let now = app.now.to_utc();
    let ok = |o: &&Occurrence| o.kind == ItemKind::Event && !o.all_day && o.status != "CANCELLED";
    if let Some(o) = app.data.occ.iter().filter(ok).filter(|o| o.start_utc > now).min_by_key(|o| o.start_utc) {
        return Some((o, false));
    }
    app.data.occ.iter().filter(ok).find(|o| o.start_utc <= now && o.end_utc > now).map(|o| (o, true))
}

fn top_row<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let now = app.now;
    let today = app.today();
    let mut clock = column![
        text(fmt::hm(now.time())).size(ui.size(46.0)).font(ui.bold()).color(pal.text),
    ]
    .spacing(ui.gap(4.0));
    let feiertag = app.data.holidays.get(&today);
    let kw = app.settings.kalender.kalenderwochen.then(|| t(ui, tf!(KwN, fmt::iso_week(today)), 13.0, pal.muted));
    let datum = t(ui, fmt::day_long(today), 13.0, pal.text2);
    // Drei Zeilen, damit alles ohne Rollen Platz hat: An Feiertagen steht die Kalenderwoche neben dem Datum
    clock = match (feiertag.is_some(), kw) {
        (true, Some(kw)) => clock.push(row![datum, kw].spacing(ui.gap(8.0))),
        (_, kw) => clock.push(datum).push(kw),
    };
    if let Some(h) = feiertag {
        clock = clock.push(t(ui, h.join(", "), 13.0, pal.accent_text));
    }

    // Als Nächstes
    let tz = app.tz();
    let next: Element<'a, Message> = match next_event(app) {
        Some((o, running)) => {
            let now_u = now.to_utc();
            let (label, progress) = if running {
                let total = (o.end_utc - o.start_utc).num_seconds().max(1) as f32;
                (tf!(RunningDot, fmt::remaining(o.end_utc - now_u)), (now_u - o.start_utc).num_seconds() as f32 / total)
            } else {
                let rem = o.start_utc - now_u;
                (tf!(NextDot, fmt::countdown(rem)), 1.0 - (rem.num_minutes().min(60) as f32 / 60.0))
            };
            let mut meta = fmt::occ_time(o, &tz);
            let start_day = o.start_utc.with_timezone(&tz).date_naive();
            if start_day != today {
                meta = format!("{} · {meta}", fmt::date_short(start_day));
            }
            if !o.location.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&o.location);
            }
            let bar = progress_bar(0.0..=1.0, progress.clamp(0.0, 1.0)).girth(4).style(move |_| iced::widget::progress_bar::Style {
                background: pal.border.into(),
                bar: pal.accent.into(),
                border: Border { radius: 2.0.into(), ..Border::default() },
            });
            let id = o.item_id.clone();
            let rid = o.recurrence_id.clone();
            mouse_area(
                container(column![t(ui, label, 13.0, pal.accent_text), title(ui, &o.summary, 14.0, pal.text), t(ui, meta, 13.0, pal.text2), bar].spacing(ui.gap(3.0)))
                    .padding(Padding::from([ui.gap(10.0), ui.gap(12.0)]))
                    .width(Length::Fill)
                    .style(move |_| style::rounded_bg(pal.bg_accent, ui_r(12.0, app))),
            )
            .on_press(Message::OpenDetail(id, rid))
            .into()
        }
        None => container(column![t(ui, Tx::Next.s(), 13.0, pal.accent_text), t(ui, Tx::NoMoreEvents.s(), 14.0, pal.text2)].spacing(ui.gap(3.0)))
            .padding(Padding::from([ui.gap(10.0), ui.gap(12.0)]))
            .width(Length::Fill)
            .style(move |_| style::rounded_bg(pal.bg_accent, ui_r(12.0, app)))
            .into(),
    };

    // Aufgaben
    let open: Vec<_> = app.data.tasks.iter().filter(|t| !t.data.is_done()).collect();
    let mut tasks = column![t(ui, tf!(TasksOpenN, open.len()), 13.0, pal.text2)].spacing(ui.gap(4.0));
    for tr in open.iter().take(3) {
        let (due, overdue, is_today) = fmt::due_label(tr.data.due.as_ref(), now, false);
        let dc = if overdue { pal.danger } else if is_today { pal.accent_text } else { pal.muted };
        let id = tr.item_id.clone();
        tasks = tasks.push(
            row![
                container(check(ui, false, hex(&tr.color), 16.0, (!tr.readonly).then(|| Message::ToggleTask(id.clone(), true)))).id(format!("pcheck-{id}")),
                mouse_area(container(t(ui, &tr.data.summary, 13.0, pal.text)).width(Length::Fill)).on_press(Message::OpenTask(id.clone())),
                t(ui, due, 13.0, dc),
            ]
            .spacing(ui.gap(8.0))
            .align_y(Alignment::Center),
        );
    }
    tasks = tasks.push(btn_ghost(ui, Tx::AddTask.s(), 13.0, Message::NewTask(None)).padding(Padding::from([ui.gap(2.0), 0.0])));

    row![
        container(clock).width(Length::Shrink),
        container(next).width(Length::FillPortion(1)),
        container(tasks).width(Length::FillPortion(1))
    ]
    .spacing(ui.gap(16.0))
    .into()
}

fn ui_r(px: f32, app: &App) -> f32 {
    px * app.settings.darstellung.eckenradius / 12.0
}

fn month_view<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let s = &app.settings;
    let days = fmt::month_grid(app.popup_month, s.kalender.wochenbeginn);
    let today = app.today();
    let week = fmt::week_start(today, s.kalender.wochenbeginn);
    let gap = ui.gap(4.0);
    let mut grid = column![].spacing(gap);
    // Kopfzeile
    let mut head = row![].spacing(gap);
    for i in 0..7 {
        let d = days[i];
        head = head.push(container(t(ui, fmt::wd_short(d), 13.0, pal.muted)).center_x(Length::FillPortion(1)));
    }
    grid = grid.push(head);
    let max = s.popup.eintraege_pro_kachel.max(1);
    let line = ui.line(ui.s());
    for w in days.chunks(7) {
        let mut r = row![].spacing(gap);
        for &d in w {
            let other = d.month() != app.popup_month.month();
            let is_today = d == today;
            let in_week = d >= week && d < week + Duration::days(7) && !is_today;
            let selected = d == app.popup_selected;
            let num_color = if is_today { pal.on_accent } else if other { pal.muted } else { pal.text };
            let num = container(text(d.day().to_string()).size(ui.s()).font(ui.bold()).color(num_color))
                .padding(Padding::from([0.0, ui.gap(7.0)]))
                .style(move |_| if is_today { style::rounded_bg(pal.accent, 999.0) } else { container::Style::default() });
            let mut col = column![num].spacing(ui.gap(3.0));
            if !other {
                let mut entries: Vec<(String, Color, Color)> = Vec::new();
                for h in app.data.holidays.get(&d).into_iter().flatten() {
                    entries.push((h.to_string(), pal.field, pal.accent_text));
                }
                for o in app.data.day(d) {
                    let bgc = hex(&pal.event_bg_hex(&o.color));
                    entries.push((o.summary.clone(), bgc, hex(mk_core::colors::text_on(&style::to_hex(bgc)))));
                }
                let total = entries.len();
                let shown = if total > max { max } else { total };
                let tile_w = (s.popup.breite - 2.0 * s.popup.rand as f32 - 6.0 * gap) / 7.0 - 2.0 * ui.gap(5.0) - ui.gap(14.0);
                for (label, bgc, fg) in entries.into_iter().take(shown) {
                    let label = crate::widgets::fit_words(&label, tile_w, ui.s());
                    col = col.push(
                        container(text(label).size(ui.s()).color(fg).font(ui.font).wrapping(iced::widget::text::Wrapping::Word))
                            .padding(Padding::from([ui.gap(2.0), ui.gap(5.0)]))
                            .width(Length::Fill)
                            .max_height(line * 2.0 + ui.gap(4.0))
                            .clip(true)
                            .style(move |_| style::rounded_bg(bgc, ui_r(5.0, app))),
                    );
                }
                if total > shown {
                    col = col.push(t(ui, tf!(NMore, total - shown), 13.0, pal.accent_text));
                }
            }
            let bgc = if other {
                Color { a: pal.field.a * 0.45, ..pal.field }
            } else if in_week {
                style::blend(pal.field, Color { a: pal.bg_accent.a * 0.5, ..pal.bg_accent })
            } else {
                pal.field
            };
            let border = if selected && !other { pal.accent } else { Color::TRANSPARENT };
            let tile = container(col).padding(ui.gap(5.0)).width(Length::Fill).height(s.popup.kachelhoehe).clip(true);
            let mut stil = Stil::neu(ui, bgc, ui_r(10.0, app)).rand(border);
            (stil.dick, stil.eigen) = (1.5, true);
            // Ein Klick zeigt den Tag, das Plus legt dort etwas Neues an
            let tile = feld(tile, stil, move |ort, plus| if plus { Message::Neu(Neu { tag: d, zeit: None, ort }) } else { Message::PopupSelect(d) }).auswahl(neu::auswahl(app, d, None, false));
            r = r.push(container(tile).width(Length::FillPortion(1)).id(format!("tag-{d}")));
        }
        grid = grid.push(r);
    }
    column![grid, day_detail(app, ui)].spacing(ui.gap(12.0)).into()
}

fn day_detail<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let d = app.popup_selected;
    let list = app.data.day(d);
    let mut head = fmt::day_long(d);
    if !list.is_empty() {
        head.push_str(&format!(" · {} {}", list.len(), if list.len() == 1 { Tx::EventOne.s() } else { Tx::EventMany.s() }));
    }
    let mut kopf = row![tb(ui, head, 13.0, pal.text)].spacing(ui.gap(10.0));
    if let Some(h) = app.data.holidays.get(&d) {
        kopf = kopf.push(t(ui, tf!(HolidayIs, h.join(", ")), 13.0, pal.accent_text));
    }
    let mut col = column![kopf].spacing(0);
    col = col.push(Space::new().height(ui.gap(6.0)));
    if list.is_empty() {
        col = col.push(t(ui, Tx::FreeDayHint.s(), 13.0, pal.muted));
    } else {
        for o in list {
            col = col.push(occ_row(app, ui, o, true));
        }
    }
    col = col.push(
        row![
            Space::new().width(Length::Fill),
            btn_ghost(ui, Tx::AddTaskDay.s(), 13.0, Message::NewTaskAt(d, None)),
            btn_ghost(ui, Tx::AddEventDay.s(), 13.0, Message::NewEvent(d.and_hms_opt(9, 0, 0), false))
        ],
    );
    container(col)
        .padding(Padding::from([ui.gap(10.0), ui.gap(14.0)]))
        .width(Length::Fill)
        .id("tagesdetails")
        .style(move |_| style::card(pal.surface2, Some(pal.border), ui_r(12.0, app)))
        .into()
}

fn agenda<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let today = app.today();
    let mut col = column![].spacing(0);
    let mut count = 0;
    for i in 0..60 {
        let d = today + Duration::days(i);
        let list = app.data.day(d);
        if list.is_empty() {
            continue;
        }
        let label = if d == today { tf!(TodayDot, fmt::day_long(d)) } else { fmt::day_long(d) };
        col = col.push(
            container(tb(ui, label, 13.0, if d == today { pal.accent_text } else { pal.text2 }))
                .padding(Padding { top: ui.gap(12.0), bottom: ui.gap(2.0), ..Padding::ZERO }),
        );
        for o in list {
            col = col.push(occ_row(app, ui, o, true));
        }
        count += 1;
        if count >= 30 {
            break;
        }
    }
    if count == 0 {
        col = col.push(t(ui, Tx::NoEvents60.s(), 13.0, pal.muted));
    }
    col = col.push(hline(pal.border, 1.0));
    col.into()
}
