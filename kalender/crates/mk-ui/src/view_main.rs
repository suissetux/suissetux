// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hauptfenster (Entwurf 2): Reiter, Wochenliste, Monat, Stundenraster, Agenda, Aufgaben,
//! Seitenleiste, Detailkarte und Hinweis-Leiste.

use mk_core::i18n::{Tx, tf};
use chrono::{Datelike, Duration, NaiveDate, Timelike};
use iced::widget::{
    Space, button, checkbox, column, container, mouse_area, opaque, pick_list, pin, row, scrollable, stack, text, text_input, toggler,
};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use mk_core::model::ItemKind;
use mk_core::store::{Occurrence, TaskRow};

use crate::app::{App, Message, Overlay, Page, RASTER_SCROLL, SEARCH_INPUT, TaskSort, View};
use crate::feld::{Stil, feld};
use crate::fmt;
use crate::neu::{self, Neu};
use crate::style::{self, Ui, hex};
use crate::widgets::{barred, bild, btn, btn_ghost, btn_primary, check, hline, konto_bild, mit_bild, swatch, t, tb, title, vbar};

pub fn view(app: &App) -> Element<'_, Message> {
    let ui = app.ui();
    let pal = ui.pal;
    let pad = ui.gap(18.0);
    let side_w = if app.settings.fenster.seitenleiste_sichtbar && app.main_size.width >= 700.0 { app.settings.fenster.seitenleiste_breite } else { 0.0 };
    let avail_w = (app.main_size.width - side_w - pad * 2.0 - if side_w > 0.0 { 1.0 } else { 0.0 }).max(200.0);

    let content: Element<'_, Message> = style::mit_deckkraft(app.inhalt_sichtbar(), || {
        let ui = app.ui();
        match app.page {
        Page::Kalender => match app.view {
            View::Woche => week_list(app, &ui, avail_w),
            View::Monat => month(app, &ui, avail_w),
            View::Tag => raster(app, &ui, avail_w, 1),
            View::Raster => raster(app, &ui, avail_w, 7),
            View::Agenda => agenda(app, &ui, avail_w),
            View::Aufgaben => tasks_view(app, &ui),
        },
        Page::Suche => search(app, &ui),
        Page::Einstellungen => crate::view_settings::settings(app, &ui),
        Page::Konten => crate::view_settings::accounts(app, &ui),
    }
    });
    let versatz = app.versatz();
    // Eigener Schlüssel je Ansicht: jede beginnt oben, statt die Rollstellung der letzten zu erben
    let content = iced::widget::keyed_column([((app.page, app.view), content)]).height(Length::Fill).width(Length::Fill);
    let content = container(content).padding(Padding { left: versatz.max(0.0), right: (-versatz).max(0.0), ..Padding::ZERO });

    let main_col = column![header(app, &ui), tabs(app, &ui), container(content).width(Length::Fill).height(Length::Fill)]
        .spacing(ui.gap(10.0))
        .padding(Padding { top: ui.gap(16.0), right: pad, bottom: 0.0, left: pad });

    let mut body = row![].height(Length::Fill);
    if side_w > 0.0 {
        body = body.push(sidebar(app, &ui, side_w));
        body = body.push(container(Space::new().width(1).height(Length::Fill)).style(move |_| style::bg(pal.border)));
    }
    body = body.push(main_col);
    let base = container(body).width(Length::Fill).height(Length::Fill).style(move |_| style::bg(pal.surface2));

    let mut layers = stack![base].width(Length::Fill).height(Length::Fill);
    if let Some(o) = &app.overlay {
        let sicht = app.fortschritt(|a| a == crate::app::WechselArt::Dialog);
        let modal = style::mit_deckkraft(sicht, || {
        let ui = app.ui();
        let pal = ui.pal;
        let card: Element<'_, Message> = match o {
            Overlay::Detail(d) => detail(app, &ui, d),
            Overlay::Event(f) => crate::view_edit::event_editor(app, &ui, f),
            Overlay::Task(f) => crate::view_edit::task_editor(app, &ui, f),
            Overlay::Scope(p) => crate::view_edit::scope_dialog(&ui, p),
            Overlay::Confirm { text, action } => crate::view_edit::confirm_dialog(&ui, text, action.label()),
        };
        let max_w = (app.main_size.width - ui.gap(40.0)).clamp(320.0, ui.size(13.0) * 52.0);
        container(
            container(card)
                .max_width(max_w)
                .max_height((app.main_size.height - ui.gap(40.0)).max(300.0))
                .style({ let r = ui.r(16.0); move |_| container::Style { background: Some(pal.surface2.into()), ..style::popup_card(pal, r) } }),
        )
        .center(Length::Fill)
        .padding(Padding { top: 12.0 * (1.0 - sicht), ..Padding::ZERO })
        .style(move |_| style::bg(Color { a: sicht * if pal.dark { 0.55 } else { 0.35 }, ..Color::BLACK }))
        });
        layers = layers.push(opaque(mouse_area(modal).on_press(Message::Noop)));
    }
    if let Some(toast) = &app.toast {
        let mut r = row![t(&ui, &toast.text, 13.0, hex("#ffffff"))].spacing(ui.gap(12.0)).align_y(Alignment::Center);
        if toast.undo && !app.undo.is_empty() {
            r = r.push(
                button(tb(&ui, Tx::Undo.s(), 13.0, hex(&mk_core::colors::mix(&pal.accent_hex(), "#ffffff", 0.55))))
                    .on_press(Message::Undo)
                    .padding(Padding::from([ui.gap(2.0), ui.gap(6.0)]))
                    .style(style::ghost(pal, 6.0)),
            );
        }
        r = r.push(button(t(&ui, "×", 15.0, hex("#ffffff"))).on_press(Message::DismissToast).padding(Padding::from([0.0, ui.gap(6.0)])).style(style::ghost(pal, 6.0)));
        let bar = container(r)
            .padding(Padding::from([ui.gap(10.0), ui.gap(16.0)]))
            .style({ let rr = ui.r(10.0); move |_| style::rounded_bg(hex("#323232"), rr) });
        layers = layers.push(
            container(bar).width(Length::Fill).height(Length::Fill).align_x(Alignment::Center).align_y(Alignment::End).padding(ui.gap(20.0)),
        );
    }
    auffrischen::auffrischen(layers, Tx::Refresh.s(), auffrischen::Farben { karte: pal.surface1, linie: pal.border, text: pal.text, matt: pal.muted, sanft: pal.hover }, ui.size(13.0), Message::Refresh)
}

// ------------------------------------------------------------------ Kopf

fn range_title(app: &App) -> (String, String) {
    let a = app.anchor;
    let wb = app.settings.kalender.wochenbeginn;
    match app.view {
        View::Woche | View::Raster => {
            let s = fmt::week_start(a, wb);
            let e = s + Duration::days(6);
            let sub = fmt::date_range(s, e);
            let title = if app.settings.kalender.kalenderwochen { tf!(WeekN, fmt::iso_week(s + Duration::days(3))) } else { Tx::ViewWeek.s().into() };
            (title, sub)
        }
        View::Monat => (mk_core::i18n::gross(fmt::month(a.month())), a.year().to_string()),
        View::Tag => (mk_core::i18n::gross(fmt::wd_long(a)), format!("{} {}", fmt::day_month(a), a.year())),
        View::Agenda => (Tx::ViewAgenda.s().into(), tf!(FromDate, fmt::date(a))),
        View::Aufgaben => (Tx::Tasks.s().into(), String::new()),
    }
}

fn header<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let (title_s, sub) = match app.page {
        Page::Kalender => range_title(app),
        Page::Suche => (Tx::Search.s().into(), tf!(NHits, app.search_results.len())),
        Page::Einstellungen => (Tx::Settings.s().into(), Tx::PreviewLive.s().into()),
        Page::Konten => (Tx::AccountsCalendars.s().into(), String::new()),
    };
    let search = text_input(Tx::SearchHint.s(), &app.search)
        .id(SEARCH_INPUT)
        .on_input(Message::SearchChanged)
        .on_submit(Message::SearchSubmit)
        .size(ui.s())
        .font(ui.font)
        .padding(Padding::from([ui.gap(6.0), ui.gap(12.0)]))
        .width(ui.size(13.0) * 16.0)
        .style(style::input(pal, 999.0));
    row![
        button(t(ui, "☰", 16.0, pal.text2)).on_press(Message::ToggleSidebar).padding(Padding::from([ui.gap(4.0), ui.gap(8.0)])).style(style::ghost(pal, 8.0)),
        tb(ui, title_s, 22.0, pal.text),
        t(ui, sub, 15.0, pal.text2),
        Space::new().width(Length::Fill),
        search,
        btn_primary(ui, Tx::New.s(), Message::NewEvent(None, false)),
    ]
    .spacing(ui.gap(10.0))
    .align_y(Alignment::Center)
    .into()
}

fn tabs<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut r = row![].spacing(ui.gap(6.0)).align_y(Alignment::Center);
    for v in View::ALL {
        let active = app.page == Page::Kalender && app.view == v;
        r = r.push(
            button(t(ui, v.label(), 14.0, if active { pal.accent_text } else { pal.text2 }))
                .on_press(Message::SetView(v))
                .padding(Padding::from([ui.gap(5.0), ui.gap(14.0)]))
                .style(style::tab(pal, active, 8.0)),
        );
    }
    r = r.push(Space::new().width(Length::Fill));
    if app.page == Page::Kalender && app.view != View::Aufgaben {
        r = r.push(btn_ghost(ui, "‹", 18.0, Message::Prev));
        r = r.push(
            button(mit_bild(ui, "heute", t(ui, Tx::Today.s(), 13.0, pal.text)))
                .on_press(Message::Today)
                .padding(Padding::from([ui.gap(5.0), ui.gap(12.0)]))
                .style(style::outline(pal, ui.r(8.0))),
        );
        r = r.push(btn_ghost(ui, "›", 18.0, Message::Next));
    }
    r.into()
}

// ------------------------------------------------------------------ Seitenleiste

fn sidebar<'a>(app: &'a App, ui: &Ui, w: f32) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut col = column![mini_month(app, ui, w - ui.gap(28.0))].spacing(ui.gap(10.0));
    col = col.push(hline(pal.border, 1.0));
    col = col.push(tb(ui, Tx::Calendar.s(), 13.0, pal.text2));
    for a in &app.data.accounts {
        let cals: Vec<_> = app.data.calendars.iter().filter(|c| c.account_id == a.id && c.supports_events).collect();
        if cals.is_empty() {
            continue;
        }
        let mut name = crate::data::account_name(a);
        if !a.enabled {
            name.push_str(Tx::OffSuffix.s());
        }
        col = col.push(mit_bild(ui, konto_bild(a.kind), t(ui, name, 13.0, pal.muted)));
        for c in cals {
            let color = hex(&c.color);
            let id = c.id.clone();
            let label = if c.readonly { tf!(ReadonlySuffix, c.name) } else { c.name.clone() };
            col = col.push(
                checkbox(c.visible)
                    .label(label)
                    .on_toggle(move |b| Message::ToggleCalendar(id.clone(), b))
                    .size(ui.s() + 3.0)
                    .text_size(ui.s())
                    .font(ui.font)
                    .spacing(ui.gap(8.0))
                    .text_wrapping(iced::widget::text::Wrapping::Word)
                    .style(move |_, st| checkbox::Style {
                        background: if matches!(st, checkbox::Status::Active { is_checked: true } | checkbox::Status::Hovered { is_checked: true }) {
                            color.into()
                        } else {
                            Color::TRANSPARENT.into()
                        },
                        icon_color: hex(mk_core::colors::text_on(&style::to_hex(color))),
                        border: Border { color, width: 1.5, radius: 4.0.into() },
                        text_color: Some(pal.text),
                    }),
            );
        }
    }
    if app.data.accounts.is_empty() {
        col = col.push(t(ui, Tx::NoCalendars.s(), 13.0, pal.muted));
    }
    let lists: Vec<_> = app.data.calendars.iter().filter(|c| c.supports_tasks && c.visible).collect();
    col = col.push(hline(pal.border, 1.0));
    col = col.push(tb(ui, Tx::TaskLists.s(), 13.0, pal.text2));
    // Links eine Spalte gleicher Breite für Bild oder Farbe, damit alle Namen untereinander beginnen
    let spalte = (ui.size(13.0) * 1.4).round();
    let item = |label: String, zeichen: Element<'a, Message>, active: bool, msg: Message| -> Element<'a, Message> {
        let mut r = row![container(zeichen).center_x(spalte)].spacing(ui.gap(8.0)).align_y(Alignment::Center);
        r = r.push(t(ui, label, 13.0, if active { pal.accent_text } else { pal.text }));
        button(r).on_press(msg).width(Length::Fill).padding(Padding::from([ui.gap(4.0), ui.gap(8.0)])).style(style::tab(pal, active, 8.0)).into()
    };
    let in_tasks = app.view == View::Aufgaben && app.page == Page::Kalender;
    col = col.push(item(Tx::AllLists.s().into(), bild(ui, "listen", 13.0), in_tasks && app.task_list.is_none(), Message::SelectList(None)));
    for l in lists {
        let open = app.data.tasks.iter().filter(|t| t.calendar_id == l.id && !t.data.is_done()).count();
        let label = if open > 0 { format!("{} ({open})", l.name) } else { l.name.clone() };
        col = col.push(item(label, swatch(hex(&l.color), ui.s() * 0.8, 3.0), in_tasks && app.task_list.as_deref() == Some(&l.id), Message::SelectList(Some(l.id.clone()))));
    }
    col = col.push(hline(pal.border, 1.0));
    col = col.push(item(Tx::AccountsCalendars.s().into(), bild(ui, "konten", 13.0), app.page == Page::Konten, Message::OpenPage(Page::Konten)));
    col = col.push(item(Tx::Settings.s().into(), bild(ui, "einstellungen", 13.0), app.page == Page::Einstellungen, Message::OpenPage(Page::Einstellungen)));
    container(scrollable(container(col).padding(ui.gap(14.0))).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill))
        .width(w)
        .height(Length::Fill)
        .style(move |_| style::bg(pal.surface1))
        .into()
}

fn mini_month<'a>(app: &'a App, ui: &Ui, w: f32) -> Element<'a, Message> {
    let pal = ui.pal;
    let m = app.mini_month;
    let days = fmt::month_grid(m, app.settings.kalender.wochenbeginn);
    let today = app.today();
    let cell = (w / 7.0).floor().max(ui.s() * 1.6);
    let mut col = column![
        row![
            tb(ui, fmt::month_year(m), 13.0, pal.text),
            Space::new().width(Length::Fill),
            btn_ghost(ui, "‹", 15.0, Message::MiniPrev),
            btn_ghost(ui, "›", 15.0, Message::MiniNext)
        ]
        .align_y(Alignment::Center)
    ]
    .spacing(2);
    let mut head = row![];
    for d in days.iter().take(7) {
        head = head.push(container(t(ui, fmt::initial(fmt::wd_short(*d)), 13.0, pal.muted)).center_x(cell));
    }
    col = col.push(head);
    let sel_start = fmt::week_start(app.anchor, app.settings.kalender.wochenbeginn);
    for wk in days.chunks(7) {
        let mut r = row![];
        for &d in wk {
            let is_today = d == today;
            let other = d.month() != m.month();
            let in_sel = match app.view {
                View::Woche | View::Raster => d >= sel_start && d < sel_start + Duration::days(7),
                View::Tag => d == app.anchor,
                _ => false,
            };
            let fg = if is_today { pal.on_accent } else if other { pal.muted } else { pal.text };
            let has = app.data.by_day.contains_key(&d);
            let label = text(d.day().to_string()).size(ui.s()).color(fg).font(if has { ui.bold() } else { ui.font });
            let bgc = if is_today { pal.accent } else if in_sel { pal.bg_accent } else { Color::TRANSPARENT };
            r = r.push(
                button(container(label).center(Length::Fill))
                    .width(cell)
                    .height(cell)
                    .padding(0)
                    .on_press(Message::GoTo(d))
                    .style(style::tag(bgc, fg, pal)),
            );
        }
        col = col.push(r);
    }
    col.into()
}

// ------------------------------------------------------------------ Woche (Liste)

fn card<'a>(app: &'a App, ui: &Ui, o: &'a Occurrence, next_label: Option<String>) -> Element<'a, Message> {
    let pal = ui.pal;
    let tz = app.tz();
    let bg_hex = pal.event_bg_hex(&o.color);
    let fg = hex(mk_core::colors::text_on(&bg_hex));
    let fg2 = style::alpha(fg, 0.68);
    let mut time = fmt::occ_time(o, &tz);
    if let Some(n) = next_label {
        time = format!("{time} · {n}");
    }
    let mut title_s = o.summary.clone();
    if o.kind == ItemKind::Task {
        title_s = tf!(TaskNamed, title_s);
    }
    let cancelled = o.status == "CANCELLED";
    if cancelled {
        time = tf!(CancelledTime, time);
    } else if o.status == "TENTATIVE" {
        time = tf!(TentativeTime, time);
    }
    if o.class == "PRIVATE" || o.class == "CONFIDENTIAL" {
        title_s = tf!(PrivateTitle, title_s);
    }
    let mut col = column![t(ui, time, 13.0, fg2), title(ui, title_s, 15.0, if cancelled { fg2 } else { fg })].spacing(ui.gap(2.0));
    if !o.location.is_empty() {
        col = col.push(t(ui, &o.location, 13.0, fg2));
    }
    let bgc = hex(&bg_hex);
    let r = ui.r(10.0);
    let inner = barred(container(col).padding(Padding { top: ui.gap(8.0), right: ui.gap(12.0), bottom: ui.gap(8.0), left: ui.gap(11.0) }), hex(&o.color), 5.0, bgc, r);
    let msg = if o.kind == ItemKind::Task { Message::OpenTask(o.item_id.clone()) } else { Message::OpenDetail(o.item_id.clone(), o.recurrence_id.clone()) };
    mouse_area(container(inner).width(Length::Fill).clip(true).style(move |_| style::rounded_bg(bgc, r)))
        .on_press(msg)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

fn day_row<'a>(app: &'a App, ui: &Ui, d: NaiveDate, avail_w: f32, first: bool) -> Element<'a, Message> {
    let pal = ui.pal;
    let today = app.today();
    let is_today = d == today;
    let date_w = app.settings.fenster.datumsspalte_breite.max(ui.size(13.0) * 6.0);
    let mut date_col = column![
        t(ui, if is_today { tf!(TodayDot, fmt::wd_short(d)) } else { fmt::wd_long(d).to_string() }, 13.0, if is_today { pal.accent_text } else { pal.text2 }),
        tb(ui, format!("{}.", d.day()), 22.0, if is_today { pal.accent_text } else { pal.text }),
    ];
    if d.day() == 1 || first {
        date_col = date_col.push(t(ui, fmt::month(d.month()), 13.0, pal.muted));
    }
    for h in app.data.holidays.get(&d).into_iter().flatten() {
        date_col = date_col.push(t(ui, *h, 13.0, pal.accent_text));
    }
    let list = app.data.day(d);
    let gap = ui.gap(8.0);
    let cards_w = avail_w - date_w - ui.gap(14.0) - ui.gap(8.0) - 14.0 - ui.s() * 1.45 - 12.0;
    let kw = app.settings.fenster.kartenbreite;
    let ncol = (((cards_w + gap) / (kw + gap)).floor() as usize).max(1);
    let next = crate::view_popup::next_event(app);
    let right: Element<'a, Message> = if list.is_empty() {
        container(t(ui, Tx::Free.s(), 14.0, pal.muted)).padding(Padding { top: ui.gap(6.0), ..Padding::ZERO }).into()
    } else {
        let mut rows = column![].spacing(gap);
        for chunk in list.chunks(ncol) {
            let mut r = row![].spacing(gap);
            for o in chunk {
                let nl = match next {
                    Some((n, false)) if std::ptr::eq(n, *o) && is_today => Some(fmt::countdown(n.start_utc - app.now.to_utc())),
                    Some((n, true)) if std::ptr::eq(n, *o) => Some(Tx::Running.s().to_string()),
                    _ => None,
                };
                r = r.push(container(card(app, ui, o, nl)).width(Length::FillPortion(1)));
            }
            for _ in chunk.len()..ncol {
                r = r.push(Space::new().width(Length::FillPortion(1)));
            }
            rows = rows.push(r);
        }
        rows.into()
    };
    let content = row![
        mouse_area(container(date_col).width(date_w)).on_press(Message::GoToDay(d)).interaction(iced::mouse::Interaction::Pointer),
        container(right).width(Length::Fill)
    ]
    .spacing(ui.gap(14.0));
    let mut stil = Stil::neu(ui, if is_today { pal.bg_accent } else { Color::TRANSPARENT }, ui.r(12.0));
    if !is_today {
        stil.hell = pal.surface1;
    }
    // Rechts bleibt Platz für das Pluszeichen
    let platz = Padding { top: ui.gap(14.0), bottom: ui.gap(14.0), left: ui.gap(8.0), right: stil.plus + 12.0 };
    let tag = feld(container(content).padding(platz).width(Length::Fill), stil, move |ort, _| Message::Neu(Neu { tag: d, zeit: None, ort }));
    container(tag.auswahl(neu::auswahl(app, d, None, true))).id(format!("woche-{d}")).into()
}

fn week_list<'a>(app: &'a App, ui: &Ui, avail_w: f32) -> Element<'a, Message> {
    let pal = ui.pal;
    let start = fmt::week_start(app.anchor, app.settings.kalender.wochenbeginn);
    let today = app.today();
    let mut col = column![].spacing(0);
    let mut prev_today = false;
    for i in 0..7 {
        let d = start + Duration::days(i);
        if d != today && !prev_today {
            col = col.push(hline(pal.border, 1.0));
        }
        col = col.push(day_row(app, ui, d, avail_w, i == 0));
        prev_today = d == today;
    }
    col = col.push(Space::new().height(ui.gap(18.0)));
    col = col.push(hline(pal.border_strong, 1.5));
    col = col.push(week_tasks(app, ui));
    col = col.push(legend(app, ui));
    scrollable(container(col).padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill).into()
}

fn legend<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut r = row![].spacing(ui.gap(16.0));
    for c in app.data.calendars.iter().filter(|c| c.visible && c.supports_events) {
        r = r.push(row![swatch(hex(&c.color), ui.s() * 0.8, 3.0), t(ui, &c.name, 13.0, pal.text2)].spacing(ui.gap(6.0)).align_y(Alignment::Center));
    }
    container(r.wrap()).padding(Padding { top: ui.gap(12.0), ..Padding::ZERO }).into()
}

fn task_line<'a>(app: &'a App, ui: &Ui, tr: &'a TaskRow, size: f32, depth: usize, children: Option<(usize, usize)>) -> Element<'a, Message> {
    let pal = ui.pal;
    let done = tr.data.is_done();
    let (mut due, overdue, is_today) = fmt::due_label(tr.data.due.as_ref(), app.now, true);
    if tr.data.due.is_some() && !overdue && !is_today
        && let Some(c) = app.data.calendar(&tr.calendar_id) {
            due = format!("{due} · {}", c.name);
        }
    let dc = if done { pal.muted } else if overdue { pal.danger } else if is_today { pal.accent_text } else if tr.data.due.is_none() { pal.muted } else { pal.text2 };
    let id = tr.item_id.clone();
    let mut r = row![
        Space::new().width(ui.gap(22.0) * depth as f32),
        container(check(ui, done, hex(&tr.color), 18.0, (!tr.readonly).then(|| Message::ToggleTask(id.clone(), !done)))).id(format!("check-{id}")),
        mouse_area(container(t(ui, &tr.data.summary, size, if done { pal.muted } else { pal.text })).width(Length::Fill))
            .on_press(Message::OpenTask(id.clone()))
            .interaction(iced::mouse::Interaction::Pointer),
    ]
    .spacing(ui.gap(12.0))
    .align_y(Alignment::Center);
    if let Some((d, n)) = children {
        r = r.push(t(ui, format!("{d}/{n}"), 13.0, pal.text2));
    }
    if (1..=4).contains(&tr.data.priority) && !done {
        r = r.push(container(t(ui, Tx::High.s(), 13.0, pal.danger)).padding(Padding::from([0.0, ui.gap(6.0)])).style(move |_| style::rounded_bg(style::alpha(pal.danger, 0.1), 999.0)));
    }
    r = r.push(t(ui, due, 13.0, dc));
    column![hline(pal.border, 1.0), container(r).padding(Padding::from([ui.gap(10.0), 0.0]))].into()
}

fn week_tasks<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let open: Vec<&TaskRow> = app.data.tasks.iter().filter(|t| !t.data.is_done()).collect();
    let mut col = column![
        row![tb(ui, Tx::Tasks.s(), 18.0, pal.text), Space::new().width(Length::Fill), t(ui, tf!(OpenN, open.len()), 14.0, pal.text2)]
            .align_y(Alignment::Center)
    ]
    .spacing(0)
    .padding(Padding { top: ui.gap(14.0), ..Padding::ZERO });
    let max = 10;
    for tr in open.iter().take(max) {
        col = col.push(task_line(app, ui, tr, 15.0, 0, None));
    }
    let mut foot = row![btn_ghost(ui, Tx::AddTask.s(), 13.0, Message::NewTask(None))].spacing(ui.gap(8.0));
    if open.len() > max {
        foot = foot.push(btn_ghost(ui, Tx::ShowAllTasks.s(), 13.0, Message::SetView(View::Aufgaben)));
    }
    col.push(hline(pal.border, 1.0)).push(foot).into()
}

// ------------------------------------------------------------------ Monat

fn month<'a>(app: &'a App, ui: &Ui, avail_w: f32) -> Element<'a, Message> {
    let pal = ui.pal;
    let m = fmt::first_of_month(app.anchor);
    let days = fmt::month_grid(m, app.settings.kalender.wochenbeginn);
    let weeks = days.len() / 7;
    let today = app.today();
    let gap = ui.gap(4.0);
    let line = ui.line(ui.s());
    let avail_h = app.main_size.height - ui.gap(16.0) - ui.size(22.0) * 1.4 - ui.size(14.0) * 2.4 - line - ui.gap(40.0);
    let tile_h = (avail_h / weeks as f32 - gap).max(app.settings.popup.kachelhoehe);
    let kw_w = if app.settings.kalender.kalenderwochen { ui.size(13.0) * 2.4 + gap } else { 0.0 };
    let tile_w = (avail_w - kw_w - 6.0 * gap) / 7.0 - 2.0 * ui.gap(5.0) - ui.gap(6.0);
    let entry_h = line * 2.0 + ui.gap(4.0) + gap;
    let max = (((tile_h - line - ui.gap(14.0)) / entry_h).floor() as usize).max(1);
    let mut grid = column![].spacing(gap);
    let mut head = row![].spacing(gap);
    if app.settings.kalender.kalenderwochen {
        head = head.push(Space::new().width(ui.size(13.0) * 2.4));
    }
    for d in days.iter().take(7) {
        head = head.push(container(t(ui, fmt::wd_short(*d), 13.0, pal.muted)).center_x(Length::FillPortion(1)));
    }
    grid = grid.push(head);
    for wk in days.chunks(7) {
        let mut r = row![].spacing(gap);
        if app.settings.kalender.kalenderwochen {
            r = r.push(container(t(ui, format!("{}", fmt::iso_week(wk[3])), 13.0, pal.muted)).width(ui.size(13.0) * 2.4).padding(Padding { top: ui.gap(6.0), ..Padding::ZERO }));
        }
        for &d in wk {
            let other = d.month() != m.month();
            let is_today = d == today;
            let num_c = if is_today { pal.on_accent } else if other { pal.muted } else { pal.text };
            let mut col = column![
                row![
                    // Die Zahl öffnet den Tag, der Rest des Felds fragt nach Termin oder Aufgabe
                    button(text(d.day().to_string()).size(ui.s()).font(ui.bold()).color(num_c))
                        .padding(Padding::from([0.0, ui.gap(7.0)]))
                        .on_press(Message::GoToDay(d))
                        .style(style::tag(if is_today { pal.accent } else { Color::TRANSPARENT }, num_c, pal)),
                    Space::new().width(Length::Fill),
                ]
            ]
            .spacing(ui.gap(3.0));
            let mut entries: Vec<Element<'a, Message>> = Vec::new();
            for h in app.data.holidays.get(&d).into_iter().flatten() {
                entries.push(t(ui, *h, 13.0, pal.accent_text).into());
            }
            let list = app.data.day(d);
            for o in &list {
                let bgc = hex(&pal.event_bg_hex(&o.color));
                let fg = hex(mk_core::colors::text_on(&style::to_hex(bgc)));
                let starts_here = o.start_utc.with_timezone(&app.tz()).date_naive() == d;
                let label = if o.all_day || !starts_here { o.summary.clone() } else { format!("{} {}", fmt::hm(o.start_utc.with_timezone(&app.tz()).time()), o.summary) };
                let label = crate::widgets::fit_words(&label, tile_w, ui.s());
                let msg = if o.kind == ItemKind::Task { Message::OpenTask(o.item_id.clone()) } else { Message::OpenDetail(o.item_id.clone(), o.recurrence_id.clone()) };
                let eintrag = container(text(label).size(ui.s()).color(fg).font(ui.font).wrapping(iced::widget::text::Wrapping::Word))
                    .padding(Padding::from([ui.gap(2.0), ui.gap(5.0)]))
                    .width(Length::Fill)
                    .max_height(line * 2.0 + ui.gap(4.0))
                    .clip(true);
                entries.push(feld(eintrag, eintragstil(ui, bgc, &o.color), move |_, _| msg.clone()).into());
            }
            let total = entries.len();
            let shown = if total > max { max.saturating_sub(1).max(1) } else { total };
            for e in entries.into_iter().take(shown) {
                col = col.push(e);
            }
            if total > shown {
                col = col.push(
                    button(t(ui, tf!(NMore, total - shown), 13.0, pal.accent_text))
                        .padding(0)
                        .on_press(Message::GoToDay(d))
                        .style(style::ghost(pal, 4.0)),
                );
            }
            // Karte wie überall auf dem Fenstergrund; die Feldfarbe wäre hell nicht zu sehen
            // Tage der Nachbarmonate haben dasselbe Kästchen, nur blasser
            let bgc = if other { style::blend(pal.surface2, style::alpha(pal.surface1, 0.45)) } else { pal.surface1 };
            let stil = Stil::neu(ui, bgc, ui.r(10.0)).rand(if other { style::alpha(pal.border, 0.7) } else { pal.border });
            let tile = container(col).padding(ui.gap(5.0)).width(Length::Fill).height(tile_h).clip(true);
            let tile = feld(tile, stil, move |ort, _| Message::Neu(Neu { tag: d, zeit: None, ort })).auswahl(neu::auswahl(app, d, None, true));
            r = r.push(container(tile).width(Length::FillPortion(1)).id(format!("monat-{d}")));
        }
        grid = grid.push(r);
    }
    scrollable(container(grid).padding(Padding { right: ui.gap(12.0), bottom: ui.gap(16.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill).into()
}

// ------------------------------------------------------------------ Stundenraster

struct Placed<'a> {
    o: &'a Occurrence,
    start_min: i64,
    end_min: i64,
    lane: usize,
    lanes: usize,
}

fn layout_day<'a>(list: &[&'a Occurrence], d: NaiveDate, tz: &chrono_tz::Tz, min_dur: i64) -> Vec<Placed<'a>> {
    let mut v: Vec<Placed<'a>> = list
        .iter()
        .filter(|o| !o.all_day)
        .map(|o| {
            let s = o.start_utc.with_timezone(tz);
            let e = o.end_utc.with_timezone(tz);
            let sm = if s.date_naive() < d { 0 } else { (s.hour() * 60 + s.minute()) as i64 };
            let em = if e.date_naive() > d { 24 * 60 } else { (e.hour() * 60 + e.minute()) as i64 };
            Placed { o, start_min: sm, end_min: em.max(sm + min_dur).min(24 * 60), lane: 0, lanes: 1 }
        })
        .collect();
    v.sort_by_key(|p| (p.start_min, -p.end_min));
    // Gruppen überlappender Termine, darin Spuren vergeben
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        let mut group_end = v[i].end_min;
        let mut lane_ends: Vec<i64> = Vec::new();
        while j < v.len() && (j == i || v[j].start_min < group_end) {
            let lane = match lane_ends.iter().position(|e| *e <= v[j].start_min) {
                Some(l) => l,
                None => {
                    lane_ends.push(0);
                    lane_ends.len() - 1
                }
            };
            lane_ends[lane] = v[j].end_min;
            v[j].lane = lane;
            group_end = group_end.max(v[j].end_min);
            j += 1;
        }
        for p in &mut v[i..j] {
            p.lanes = lane_ends.len();
        }
        i = j;
    }
    v
}

/// Ein Eintrag im Feld: unter der Maus mit Rand in seiner Farbe
fn eintragstil(ui: &Ui, grund: Color, farbe: &str) -> Stil {
    Stil { hell: grund, akzent: hex(farbe), plus: 0.0, ..Stil::neu(ui, grund, 5.0) }
}

fn raster<'a>(app: &'a App, ui: &Ui, avail_w: f32, wanted: usize) -> Element<'a, Message> {
    let pal = ui.pal;
    let tz = app.tz();
    let s = &app.settings;
    let hh = s.fenster.stundenhoehe;
    let time_w = ui.size(13.0) * 3.8;
    let cols_w = avail_w - time_w - ui.gap(14.0);
    let n = ((cols_w / s.fenster.min_spaltenbreite).floor() as usize).clamp(1, wanted);
    let colw = (cols_w / n as f32).floor();
    let start = if wanted == 1 {
        app.anchor
    } else {
        let ws = fmt::week_start(app.anchor, s.kalender.wochenbeginn);
        if n < 7 {
            let off = (app.anchor - ws).num_days().clamp(0, (7 - n) as i64);
            ws + Duration::days(off)
        } else {
            ws
        }
    };
    let days: Vec<NaiveDate> = (0..n).map(|i| start + Duration::days(i as i64)).collect();
    let today = app.today();
    let line = ui.line(ui.s());

    let mut col = column![].spacing(ui.gap(6.0));
    if n < wanted {
        col = col.push(
            container(
                row![
                    t(ui, tf!(TooNarrow, wanted, n), 13.0, pal.text2),
                    Space::new().width(Length::Fill),
                    btn_ghost(ui, Tx::ToWeekList.s(), 13.0, Message::SetView(View::Woche)),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([ui.gap(6.0), ui.gap(10.0)]))
            .style({ let rr = ui.r(8.0); move |_| style::rounded_bg(pal.field, rr) }),
        );
    }
    // Kopfzeile
    let mut head = row![Space::new().width(time_w)];
    for &d in &days {
        let is_today = d == today;
        let c = if is_today { pal.accent_text } else { pal.text2 };
        let mut h = column![row![t(ui, fmt::wd_short(d), 13.0, c), tb(ui, format!("{}.", d.day()), 18.0, if is_today { pal.accent_text } else { pal.text })].spacing(ui.gap(6.0)).align_y(Alignment::Center)];
        for hd in app.data.holidays.get(&d).into_iter().flatten() {
            h = h.push(t(ui, *hd, 13.0, pal.accent_text));
        }
        head = head.push(button(h).width(colw).padding(Padding::from([0.0, ui.gap(6.0)])).on_press(Message::GoToDay(d)).style(style::punkt(pal, ui.r(6.0))));
    }
    col = col.push(head);
    // Ganztagszeile
    let mut allday = row![container(t(ui, Tx::AllDayShort.s(), 13.0, pal.muted)).width(time_w)];
    let mut any_allday = false;
    for &d in &days {
        let mut c = column![].spacing(ui.gap(3.0));
        for o in app.data.day(d).into_iter().filter(|o| o.all_day) {
            any_allday = true;
            let bgc = hex(&pal.event_bg_hex(&o.color));
            let fg = hex(mk_core::colors::text_on(&style::to_hex(bgc)));
            let msg = if o.kind == ItemKind::Task { Message::OpenTask(o.item_id.clone()) } else { Message::OpenDetail(o.item_id.clone(), o.recurrence_id.clone()) };
            c = c.push(feld(container(text(&o.summary).size(ui.s()).color(fg).font(ui.font)).width(Length::Fill).padding(Padding::from([ui.gap(2.0), ui.gap(6.0)])), eintragstil(ui, bgc, &o.color), move |_, _| msg.clone()));
        }
        allday = allday.push(
            mouse_area(container(c).width(colw).padding(Padding::from([0.0, 2.0])))
                .on_double_click(Message::NewEvent(d.and_hms_opt(0, 0, 0), true)),
        );
    }
    if any_allday {
        col = col.push(allday);
    }
    col = col.push(hline(pal.border_strong, 1.0));

    // Stundenraster
    let mut times = column![];
    for h in 0..24 {
        times = times.push(container(t(ui, fmt::hour_label(h as u32), 13.0, pal.muted)).height(hh).width(time_w).padding(Padding { top: 0.0, right: ui.gap(8.0), ..Padding::ZERO }).align_x(Alignment::End));
    }
    let mut grid = row![times];
    let min_dur = ((line + 6.0) / hh * 60.0).ceil() as i64;
    for &d in &days {
        let work = s.kalender.arbeitstage.contains(&fmt::weekday_index(d));
        let mut bgcol = column![];
        for halb in 0..48u32 {
            let h = halb / 2;
            let in_work = work && h >= s.kalender.arbeitsbeginn as u32 && h < s.kalender.arbeitsende as u32;
            let zeit = chrono::NaiveTime::from_hms_opt(h, halb % 2 * 30, 0);
            let mut stil = Stil::neu(ui, if in_work { Color::TRANSPARENT } else { pal.field }, 0.0);
            stil.hell = style::blend(pal.surface1, pal.bg_accent);
            stil.plus = stil.plus.min(hh / 2.0 - 4.0);
            stil.marke = zeit.map(|z| (fmt::hm(z), ui.bold(), ui.s()));
            // Die Linie gehört zur vollen Stunde
            let linie: Element<'a, Message> = if halb % 2 == 0 { hline(pal.border, 1.0) } else { Space::new().into() };
            let zelle = container(linie).width(colw).height(hh / 2.0);
            bgcol = bgcol.push(container(feld(zelle, stil, move |ort, _| Message::Neu(Neu { tag: d, zeit, ort })).auswahl(neu::auswahl(app, d, zeit, false))).id(format!("stunde-{d}-{halb}")));
        }
        let mut layers = stack![container(bgcol).width(colw).height(hh * 24.0)];
        let placed = layout_day(&app.data.day(d), d, &tz, min_dur);
        let min_w = (ui.size(13.0) * 5.0).min(colw - 4.0);
        for p in placed {
            let o = p.o;
            let avail = colw - 6.0;
            let (x, w) = if avail / p.lanes as f32 >= min_w {
                let w = avail / p.lanes as f32;
                (2.0 + p.lane as f32 * w, w - 2.0)
            } else {
                let step = if p.lanes > 1 { (avail - min_w) / (p.lanes - 1) as f32 } else { 0.0 };
                (2.0 + p.lane as f32 * step, min_w)
            };
            let y = p.start_min as f32 / 60.0 * hh;
            let h = ((p.end_min - p.start_min) as f32 / 60.0 * hh - 2.0).max(line + 4.0);
            let bgc = hex(&pal.event_bg_hex(&o.color));
            let fg = hex(mk_core::colors::text_on(&style::to_hex(bgc)));
            let st = o.start_utc.with_timezone(&tz);
            let tm = fmt::hm(st.time());
            let two_lines = h >= line * 2.0 + 6.0;
            let content: Element<'a, Message> = if two_lines {
                column![
                    text(crate::widgets::fit_words(&o.summary, w - ui.gap(12.0), ui.s())).size(ui.s()).font(ui.bold()).color(fg).wrapping(iced::widget::text::Wrapping::Word),
                    text(if o.location.is_empty() { fmt::occ_time(o, &tz) } else { format!("{} · {}", fmt::occ_time(o, &tz), o.location) })
                        .size(ui.s())
                        .color(style::alpha(fg, 0.75))
                        .font(ui.font)
                ]
                .into()
            } else {
                text(format!("{} · {tm}", o.summary)).size(ui.s()).font(ui.bold()).color(fg).wrapping(iced::widget::text::Wrapping::None).into()
            };
            let boxed = container(row![vbar(hex(&o.color), 4.0, 0.0), container(content).padding(Padding::from([ui.gap(2.0), ui.gap(5.0)])).width(Length::Fill)])
                .width(w)
                .height(h)
                .clip(true)
                .style(move |_| container::Style {
                    background: Some(bgc.into()),
                    border: Border { color: pal.surface2, width: 1.0, radius: 6.0.into() },
                    ..container::Style::default()
                });
            let local_start = st.naive_local();
            let local_end = o.end_utc.with_timezone(&tz).naive_local();
            let movable = !o.readonly && o.kind == ItemKind::Event && !o.all_day;
            let el: Element<'a, Message> = if movable {
                let handle = mouse_area(container(Space::new()).width(Length::Fill).height(6))
                    .interaction(iced::mouse::Interaction::ResizingVertically)
                    .on_press(Message::DragStart(o.item_id.clone(), o.recurrence_id.clone(), o.recurring, true, local_start, local_end));
                mouse_area(stack![boxed, container(handle).height(h).align_y(Alignment::End)])
                    .on_press(Message::DragStart(o.item_id.clone(), o.recurrence_id.clone(), o.recurring, false, local_start, local_end))
                    .interaction(iced::mouse::Interaction::Grab)
                    .into()
            } else {
                let msg = if o.kind == ItemKind::Task { Message::OpenTask(o.item_id.clone()) } else { Message::OpenDetail(o.item_id.clone(), o.recurrence_id.clone()) };
                mouse_area(boxed).on_press(msg).into()
            };
            layers = layers.push(pin(el).x(x).y(y));
        }
        // Ziehen: Vorschau
        if let Some(dr) = &app.drag
            && let Some((td, mins)) = dr.target
                && td == d && dr.moved {
                    let (y, h) = if dr.resize {
                        let sm = (dr.start.hour() * 60 + dr.start.minute()) as f32;
                        (sm / 60.0 * hh, ((mins as f32 - sm) / 60.0 * hh).max(hh / 4.0))
                    } else {
                        (mins as f32 / 60.0 * hh, ((dr.end - dr.start).num_minutes() as f32 / 60.0 * hh).max(hh / 4.0))
                    };
                    let label = if dr.resize { String::new() } else { fmt::hm(chrono::NaiveTime::from_hms_opt((mins / 60) as u32 % 24, (mins % 60) as u32, 0).unwrap_or_default()) };
                    layers = layers.push(
                        pin(container(t(ui, label, 13.0, pal.accent_text)).width(colw - 6.0).height(h).padding(4).style(move |_| container::Style {
                            background: Some(style::alpha(pal.accent, 0.12).into()),
                            border: Border { color: pal.accent, width: 2.0, radius: 6.0.into() },
                            ..container::Style::default()
                        }))
                        .x(3.0)
                        .y(y),
                    );
                }
        // Jetzt-Linie
        if d == today {
            let y = (app.now.hour() * 60 + app.now.minute()) as f32 / 60.0 * hh;
            let red = hex("#d93025");
            layers = layers.push(pin(container(Space::new()).width(colw).height(2).style(move |_| style::bg(red))).x(0.0).y(y - 1.0));
            layers = layers.push(pin(container(Space::new()).width(10).height(10).style(move |_| style::rounded_bg(red, 5.0))).x(-5.0).y(y - 5.0));
        }
        let mut area = mouse_area(container(layers).width(colw).height(hh * 24.0));
        if app.drag.is_some() {
            area = area.on_move(move |p| Message::DragMove(d, p.y)).on_release(Message::DragEnd);
        }
        grid = grid.push(column![container(area).style(move |_| container::Style {
            border: Border { color: pal.border, width: 0.5, radius: 0.0.into() },
            ..container::Style::default()
        })]);
    }
    col = col.push(scrollable(grid).id(RASTER_SCROLL).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill));
    col.into()
}

// ------------------------------------------------------------------ Agenda

fn agenda<'a>(app: &'a App, ui: &Ui, avail_w: f32) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut col = column![].spacing(0);
    let mut n = 0;
    for i in 0..60 {
        let d = app.anchor + Duration::days(i);
        if app.data.day(d).is_empty() && !app.data.holidays.contains_key(&d) {
            continue;
        }
        if d != app.today() {
            col = col.push(hline(pal.border, 1.0));
        }
        col = col.push(day_row(app, ui, d, avail_w, true));
        n += 1;
    }
    if n == 0 {
        col = col.push(t(ui, Tx::NoEvents60.s(), 15.0, pal.muted));
    }
    scrollable(container(col).padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill).into()
}

// ------------------------------------------------------------------ Aufgaben

fn sorted<'a>(app: &'a App, mut v: Vec<&'a TaskRow>) -> Vec<&'a TaskRow> {
    let tz = app.tz();
    match app.task_sort {
        TaskSort::Faelligkeit => {}
        TaskSort::Prioritaet => v.sort_by_key(|t| (if t.data.priority == 0 { 10 } else { t.data.priority }, t.data.due.as_ref().map(|d| d.to_utc(&tz)))),
        TaskSort::Titel => v.sort_by_key(|t| t.data.summary.to_lowercase()),
        TaskSort::Manuell => v.sort_by_key(|t| (t.data.sort_order.is_none(), t.data.sort_order, t.data.summary.to_lowercase())),
    }
    v
}

fn tasks_view<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let list_name = app.task_list.as_ref().and_then(|id| app.data.calendar(id)).map(|c| c.name.clone()).unwrap_or_else(|| Tx::AllLists.s().into());
    let all: Vec<&TaskRow> = app.data.tasks.iter().filter(|t| app.task_list.as_ref().is_none_or(|l| &t.calendar_id == l)).collect();
    let open_n = all.iter().filter(|t| !t.data.is_done()).count();
    let done_n = all.len() - open_n;
    let quick = text_input(Tx::QuickTaskHint.s(), &app.quick_task)
        .id("schnelleingabe")
        .on_input(Message::QuickTaskChanged)
        .on_submit(Message::QuickTaskSubmit)
        .size(ui.size(15.0))
        .font(ui.font)
        .padding(Padding::from([ui.gap(8.0), ui.gap(14.0)]))
        .style(style::input(pal, ui.r(10.0)));
    let top = row![
        tb(ui, list_name, 18.0, pal.text),
        t(ui, tf!(OpenDoneCount, open_n, done_n), 14.0, pal.text2),
        Space::new().width(Length::Fill),
        crate::liste::liste(pick_list(TaskSort::ALL, Some(app.task_sort), Message::SortTasks).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0)))),
        toggler(app.show_done).label(Tx::ShowDone.s()).on_toggle(Message::ShowDone).text_size(ui.s()).font(ui.font).size(ui.s() + 5.0),
    ]
    .spacing(ui.gap(12.0))
    .align_y(Alignment::Center);
    let mut col = column![top, row![quick, btn(ui, Tx::WithDetails.s(), Message::NewTask(None))].spacing(ui.gap(8.0)).align_y(Alignment::Center)].spacing(ui.gap(10.0));

    let visible: Vec<&TaskRow> = all.iter().copied().filter(|t| app.show_done || !t.data.is_done()).collect();
    let uids: std::collections::HashSet<&str> = all.iter().map(|t| t.data.uid.as_str()).collect();
    let roots: Vec<&TaskRow> = visible.iter().copied().filter(|t| t.data.parent.as_deref().is_none_or(|p| !uids.contains(p))).collect();
    let mut list = column![];
    fn push_tree<'a>(app: &'a App, ui: &Ui, all: &[&'a TaskRow], visible: &[&'a TaskRow], t: &'a TaskRow, depth: usize, list: &mut Vec<Element<'a, Message>>) {
        let kids_all: Vec<&TaskRow> = all.iter().copied().filter(|c| c.data.parent.as_deref() == Some(t.data.uid.as_str())).collect();
        let prog = (!kids_all.is_empty()).then(|| (kids_all.iter().filter(|c| c.data.is_done()).count(), kids_all.len()));
        list.push(task_line(app, ui, t, 15.0, depth, prog));
        if depth >= 6 {
            return;
        }
        let kids: Vec<&TaskRow> = visible.iter().copied().filter(|c| c.data.parent.as_deref() == Some(t.data.uid.as_str())).collect();
        for k in sorted(app, kids) {
            push_tree(app, ui, all, visible, k, depth + 1, list);
        }
    }
    let mut elems = Vec::new();
    for r in sorted(app, roots) {
        push_tree(app, ui, &all, &visible, r, 0, &mut elems);
    }
    let empty = elems.is_empty();
    for e in elems {
        list = list.push(e);
    }
    if empty {
        list = list.push(container(t(ui, Tx::NoOpenTasks.s(), 15.0, pal.muted)).padding(Padding::from([ui.gap(16.0), 0.0])));
    } else {
        list = list.push(hline(pal.border, 1.0));
    }
    col = col.push(scrollable(container(list).padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill));
    col.into()
}

// ------------------------------------------------------------------ Suche

fn search<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let tz = app.tz();
    let mut col = column![row![t(ui, tf!(ResultsFor, app.search.trim()), 15.0, pal.text2), Space::new().width(Length::Fill), btn(ui, Tx::CloseSearch.s(), Message::SearchClose)].align_y(Alignment::Center)].spacing(0);
    if app.search_results.is_empty() {
        col = col.push(container(t(ui, Tx::NothingFound.s(), 15.0, pal.muted)).padding(Padding::from([ui.gap(16.0), 0.0])));
    }
    for it in &app.search_results {
        let cal = app.data.calendar(&it.calendar_id);
        let color = cal.map(|c| hex(&c.color)).unwrap_or(pal.muted);
        let cal_name = cal.map(|c| c.name.clone()).unwrap_or_default();
        let (title_s, when, place, msg) = match it.kind {
            ItemKind::Event => {
                let e = it.event();
                let title_s = e.as_ref().map(|e| e.summary.clone()).unwrap_or_default();
                let when = e
                    .as_ref()
                    .map(|e| {
                        let d = e.start.date(&tz);
                        let mut s = format!("{}, {}", fmt::wd_short(d), fmt::date(d));
                        if !e.is_all_day() {
                            s.push_str(&format!(" · {}", fmt::hm(e.start.to_tz(&tz).time())));
                        }
                        if e.rrule.is_some() {
                            s.push_str(Tx::SeriesSuffix.s());
                        }
                        s
                    })
                    .unwrap_or_default();
                (title_s, when, e.map(|e| e.location).unwrap_or_default(), Message::OpenDetail(it.id.clone(), None))
            }
            ItemKind::Task => {
                let td = it.task();
                let title_s = td.as_ref().map(|t| tf!(TaskNamed, t.summary)).unwrap_or_default();
                let when = td.as_ref().map(|t| fmt::due_label(t.due.as_ref(), app.now, true).0).unwrap_or_default();
                (title_s, when, String::new(), Message::OpenTask(it.id.clone()))
            }
        };
        let mut meta = when;
        if !place.is_empty() {
            meta.push_str(" · ");
            meta.push_str(&place);
        }
        meta.push_str(" · ");
        meta.push_str(&cal_name);
        col = col.push(hline(pal.border, 1.0));
        col = col.push(
            mouse_area(
                container(barred(container(column![title(ui, title_s, 15.0, pal.text), t(ui, meta, 13.0, pal.text2)].spacing(2)).padding(Padding { left: ui.gap(10.0), ..Padding::ZERO }), color, 4.0, pal.surface2, 0.0))
                    .padding(Padding::from([ui.gap(10.0), 0.0]))
                    .width(Length::Fill),
            )
            .on_press(msg)
            .interaction(iced::mouse::Interaction::Pointer),
        );
    }
    scrollable(container(col).padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill).into()
}

// ------------------------------------------------------------------ Detailkarte

fn detail<'a>(app: &'a App, ui: &Ui, d: &'a crate::app::Detail) -> Element<'a, Message> {
    let pal = ui.pal;
    let tz = app.tz();
    let e = &d.data;
    let mut col = column![].spacing(ui.gap(10.0));
    let mut head = row![title(ui, &e.summary, 20.0, pal.text)].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    if e.status == "CANCELLED" {
        head = head.push(t(ui, Tx::CancelledLow.s(), 13.0, pal.danger));
    }
    if e.class == "PRIVATE" || e.class == "CONFIDENTIAL" {
        head = head.push(t(ui, Tx::PrivateLow.s(), 13.0, pal.text2));
    }
    col = col.push(head);
    let sd = e.start.date(&tz);
    let when = if e.is_all_day() {
        let ed = e.end.date(&tz) - Duration::days(1);
        if ed > sd { tf!(RangeAllDay, fmt::day_long(sd), fmt::day_long(ed)) } else { tf!(DateYearAllDay, fmt::day_long(sd), sd.year()) }
    } else {
        let s = d.start.with_timezone(&tz);
        let en = d.end.with_timezone(&tz);
        if s.date_naive() == en.date_naive() {
            format!("{} {} · {} – {}", fmt::day_long(sd), sd.year(), fmt::hm(s.time()), fmt::hm(en.time()))
        } else {
            format!("{} {} – {} {}", fmt::day_long(s.date_naive()), fmt::hm(s.time()), fmt::day_long(en.date_naive()), fmt::hm(en.time()))
        }
    };
    col = col.push(t(ui, when, 15.0, pal.text));
    if let mk_core::ical::IcalTime::Zoned(_, z) = &e.start
        && mk_core::ical::resolve_tz(z).is_some_and(|zz| zz != tz) {
            col = col.push(t(ui, tf!(EventZone, z), 13.0, pal.text2));
        }
    if d.recurring {
        let rule = app.store.item(&d.item_id).ok().and_then(|i| i.event()).and_then(|m| m.rrule);
        col = col.push(t(ui, tf!(RepeatIs, rule.as_deref().map(fmt::rrule_text).unwrap_or_else(|| Tx::PartOfSeries.s().into())), 13.0, pal.text2));
    }
    let cal = app.data.calendar(&d.calendar_id);
    let field = |label: &'a str, content: Element<'a, Message>| -> Element<'a, Message> {
        row![container(t(ui, label, 13.0, pal.muted)).width(ui.size(13.0) * 8.0), container(content).width(Length::Fill)].spacing(ui.gap(10.0)).into()
    };
    if let Some(c) = cal {
        let acc = app.data.account_of(&c.id).map(|a| format!(" · {}", a.kind.label())).unwrap_or_default();
        col = col.push(field(
            Tx::Calendar.s(),
            row![swatch(hex(&c.color), ui.s() * 0.9, 3.0), t(ui, format!("{}{acc}{}", c.name, if c.readonly { Tx::ReadonlyDot.s() } else { "" }), 13.0, pal.text)]
                .spacing(ui.gap(6.0))
                .align_y(Alignment::Center)
                .into(),
        ));
    }
    if !e.location.is_empty() {
        let mut r = row![t(ui, &e.location, 13.0, pal.text)].spacing(ui.gap(8.0)).align_y(Alignment::Center);
        r = r.push(btn_ghost(ui, Tx::Map.s(), 13.0, Message::OpenMap(e.location.clone())));
        if fmt::safe_link(&e.location) {
            r = r.push(btn_ghost(ui, Tx::Open.s(), 13.0, Message::OpenLink(e.location.clone())));
        }
        col = col.push(field(Tx::Place.s(), r.into()));
    }
    if !e.description.trim().is_empty() {
        let mut c = column![t(ui, e.description.trim(), 13.0, pal.text)].spacing(ui.gap(4.0));
        for l in fmt::find_links(&e.description).into_iter().take(5) {
            let label = if l.contains("meet.google") || l.contains("zoom.us") || l.contains("teams.microsoft") || l.contains("/call/") { tf!(JoinLink, l) } else { l.clone() };
            c = c.push(button(t(ui, label, 13.0, pal.accent_text)).padding(0).on_press(Message::OpenLink(l)).style(style::ghost(pal, 4.0)));
        }
        col = col.push(field(Tx::Note.s(), c.into()));
    }
    if !e.url.is_empty() && fmt::safe_link(&e.url) {
        col = col.push(field(Tx::Link.s(), button(t(ui, &e.url, 13.0, pal.accent_text)).padding(0).on_press(Message::OpenLink(e.url.clone())).style(style::ghost(pal, 4.0)).into()));
    }
    if let Some(org) = &e.organizer {
        col = col.push(field(Tx::Organizer.s(), t(ui, org.trim_start_matches("mailto:").trim_start_matches("MAILTO:"), 13.0, pal.text).into()));
    }
    if !e.attendees.is_empty() {
        let mut c = column![].spacing(ui.gap(3.0));
        for a in &e.attendees {
            let name = a.name.clone().filter(|n| !n.is_empty()).map(|n| format!("{n} <{}>", a.email)).unwrap_or_else(|| a.email.clone());
            let st = fmt::partstat_text(&a.partstat);
            let sc = match a.partstat.as_str() {
                "ACCEPTED" => pal.accent_text,
                "DECLINED" => pal.danger,
                _ => pal.text2,
            };
            let opt = if a.role == "OPT-PARTICIPANT" { Tx::OptionalSuffix.s() } else { "" };
            c = c.push(row![t(ui, name, 13.0, pal.text), t(ui, format!("{st}{opt}"), 13.0, sc)].spacing(ui.gap(8.0)));
        }
        col = col.push(field(Tx::Attendees.s(), c.into()));
    }
    let alarms = if e.alarms.is_empty() { cal.map(|c| c.default_alarms.clone()).unwrap_or_default() } else { e.alarms.clone() };
    if !alarms.is_empty() {
        let s: Vec<String> = alarms.iter().map(|a| fmt::alarm_text(a, e.is_all_day(), &tz)).collect();
        col = col.push(field(Tx::Reminder.s(), t(ui, s.join(", "), 13.0, pal.text).into()));
    }
    let status = match e.status.as_str() {
        "TENTATIVE" => Tx::TentativeLow.s(),
        "CANCELLED" => Tx::CancelledLow.s(),
        _ => Tx::ConfirmedLow.s(),
    };
    col = col.push(field(Tx::Status.s(), t(ui, tf!(StatusShowAs, status, if e.transparent { Tx::FreeLow.s() } else { Tx::BusyLow.s() }), 13.0, pal.text).into()));
    if !e.categories.is_empty() {
        col = col.push(field(Tx::Categories.s(), t(ui, e.categories.join(", "), 13.0, pal.text).into()));
    }
    let mut buttons = row![].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    if !d.readonly {
        buttons = buttons.push(btn_primary(ui, Tx::Edit.s(), Message::EditDetail));
        buttons = buttons.push(btn(ui, Tx::Duplicate.s(), Message::DuplicateDetail));
    }
    buttons = buttons.push(btn(ui, Tx::Export.s(), Message::ExportDetail));
    if !d.readonly {
        buttons = buttons.push(
            button(t(ui, Tx::Delete.s(), 13.0, pal.danger)).on_press(Message::DeleteDetail).padding(Padding::from([ui.gap(5.0), ui.gap(12.0)])).style(style::danger_outline(pal, ui.r(8.0))),
        );
    }
    buttons = buttons.push(Space::new().width(Length::Fill));
    buttons = buttons.push(btn(ui, Tx::Close.s(), Message::CloseOverlay));
    col = col.push(hline(pal.border, 1.0));
    col = col.push(buttons.wrap());
    scrollable(container(col).padding(ui.gap(22.0)).id("detailkarte")).direction(style::balken()).style(style::scroll(ui.pal)).into()
}
