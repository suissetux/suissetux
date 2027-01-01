// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einstellungen mit Live-Vorschau sowie Konten-Verwaltung, Import und Export.

use mk_core::i18n::{Tx, tf};
use iced::widget::{Space, button, column, container, pick_list, row, scrollable, slider, text_input, toggler};
use iced::{Alignment, Color, Element, Length, Padding};
use mk_core::settings::{Density, ThemeMode};
use mk_core::store::AccountKind;

use crate::app::{AccField, AccMsg, App, BoolKey, Message, NumKey, SetMsg, StrKey};
use crate::style::{self, Ui, hex};
use crate::view_edit::Opt;
use crate::widgets::{barred, bild, btn, btn_primary, check, hline, konto_bild, swatch, t, tb};

fn section<'a>(ui: &Ui, title: &'a str, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let pal = ui.pal;
    let mut c = column![tb(ui, title, 18.0, pal.text)].spacing(ui.gap(10.0));
    for r in rows {
        c = c.push(r);
    }
    container(c).padding(ui.gap(16.0)).width(Length::Fill).style({ let rr = ui.r(12.0); move |_| style::card(pal.surface1, Some(pal.border), rr) }).into()
}

fn label_row<'a>(ui: &Ui, label: &'a str, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![container(t(ui, label, 13.0, ui.pal.text2)).width(ui.size(13.0) * 14.0), container(content).width(Length::Fill)]
        .spacing(ui.gap(12.0))
        .align_y(Alignment::Center)
        .into()
}

fn num<'a>(ui: &Ui, label: &'a str, v: f32, min: f32, max: f32, step: f32, key: NumKey, unit: &'a str) -> Element<'a, Message> {
    num_text(ui, label, v, min, max, step, key, format!("{}{unit}", v.round()))
}

fn hour<'a>(ui: &Ui, label: &'a str, v: u8, min: f32, max: f32, key: NumKey) -> Element<'a, Message> {
    let text = if v == 24 && mk_core::i18n::format() != mk_core::i18n::Format::Usa { "24:00".into() } else { crate::fmt::hour_label(v as u32) };
    num_text(ui, label, v as f32, min, max, 1.0, key, text)
}

#[allow(clippy::too_many_arguments)]
fn num_text<'a>(ui: &Ui, label: &'a str, v: f32, min: f32, max: f32, step: f32, key: NumKey, text: String) -> Element<'a, Message> {
    label_row(
        ui,
        label,
        row![
            slider(min..=max, v.clamp(min, max), move |x| Message::Set(SetMsg::Num(key, x))).step(step),
            container(t(ui, text, 13.0, ui.pal.text)).width(ui.size(13.0) * 5.0)
        ]
        .spacing(ui.gap(10.0))
        .align_y(Alignment::Center),
    )
}

fn flag<'a>(ui: &Ui, label: &'a str, v: bool, key: BoolKey) -> Element<'a, Message> {
    label_row(ui, label, toggler(v).on_toggle(move |b| Message::Set(SetMsg::Bool(key, b))).size(ui.s() + 5.0))
}

fn choice<'a, T: ToString + PartialEq + Clone + 'a>(ui: &Ui, label: &'a str, opts: Vec<(T, String)>, current: T, f: impl Fn(T) -> Message + 'a) -> Element<'a, Message> {
    let labels: Vec<String> = opts.iter().map(|(_, l)| l.clone()).collect();
    let sel = opts.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone());
    label_row(
        ui,
        label,
        crate::liste::liste(pick_list(labels, sel, move |l: String| {
            let v = opts.iter().find(|(_, x)| *x == l).map(|(v, _)| v.clone()).unwrap_or_else(|| current.clone());
            f(v)
        })
        .text_size(ui.s())
        .font(ui.font)
        .style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0)))),
    )
}

/// Auswahl aus sprachneutralem Schlüssel und Beschriftung
fn keyed(v: &[(&str, Tx)]) -> Vec<(String, String)> {
    v.iter().map(|(k, x)| (k.to_string(), x.s().to_string())).collect()
}

pub fn settings<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let s = &app.settings;
    let d = &s.darstellung;
    let changed = app.settings != app.saved_settings;
    let thema = match d.thema {
        ThemeMode::System => "system",
        ThemeMode::Hell => "hell",
        ThemeMode::Dunkel => "dunkel",
    };
    let dichte = match d.dichte {
        Density::Kompakt => "kompakt",
        Density::Normal => "normal",
        Density::Gross => "gross",
    };
    let mut accents = row![].spacing(ui.gap(6.0)).align_y(Alignment::Center);
    for c in ["", "#0082c9", "#5484ed", "#7f77dd", "#d06b64", "#ff7537", "#607d8b"] {
        let sel = mk_core::colors::normalize(&d.akzentfarbe).unwrap_or_default() == c;
        let col = if c.is_empty() { style::standard_accent(pal.dark, app.desktop.design) } else { hex(c) };
        accents = accents.push(
            button(Space::new().width(ui.s() + 9.0).height(ui.s() + 9.0)).padding(0).on_press(Message::Set(SetMsg::Str(StrKey::Akzent, c.into()))).style(move |_, _| button::Style {
                background: Some(col.into()),
                border: iced::Border { color: if sel { pal.text } else { Color::TRANSPARENT }, width: 2.5, radius: 999.0.into() },
                ..button::Style::default()
            }),
        );
    }
    accents = accents.push(
        text_input(Tx::DefaultHint.s(), &d.akzentfarbe)
            .on_input(|v| Message::Set(SetMsg::Str(StrKey::Akzent, v)))
            .size(ui.s())
            .width(ui.size(13.0) * 7.0)
            .padding(Padding::from([ui.gap(4.0), ui.gap(8.0)]))
            .style(style::input(pal, ui.r(8.0))),
    );
    let darstellung = section(
        ui,
        Tx::Appearance.s(),
        vec![
            choice(ui, Tx::Theme.s(), keyed(&[("system", Tx::System), ("hell", Tx::Light), ("dunkel", Tx::Dark)]), thema.to_string(), |v| Message::Set(SetMsg::Str(StrKey::Thema, v))),
            label_row(
                ui,
                Tx::FontLabel.s(),
                text_input(Tx::SystemFont.s(), &d.schriftart)
                    .on_input(|v| Message::Set(SetMsg::Str(StrKey::Schriftart, v)))
                    .size(ui.s())
                    .padding(Padding::from([ui.gap(4.0), ui.gap(8.0)]))
                    .style(style::input(pal, ui.r(8.0))),
            ),
            num(ui, Tx::FontSize.s(), d.schriftgroesse, 9.0, 32.0, 1.0, NumKey::Schrift, " px"),
            choice(ui, Tx::Spacing.s(), keyed(&[("kompakt", Tx::Compact), ("normal", Tx::Normal), ("gross", Tx::Large)]), dichte.to_string(), |v| Message::Set(SetMsg::Str(StrKey::Dichte, v))),
            num(ui, Tx::CornerRadius.s(), d.eckenradius, 0.0, 32.0, 1.0, NumKey::Ecken, " px"),
            label_row(ui, Tx::AccentColour.s(), accents.wrap()),
            flag(ui, Tx::WrapTitles.s(), d.titel_umbrechen, BoolKey::Umbrechen),
        ],
    );
    let p = &s.popup;
    let popup = section(
        ui,
        Tx::PopupSection.s(),
        vec![
            num(ui, Tx::Width.s(), p.breite, 360.0, 1600.0, 10.0, NumKey::PopupBreite, " px"),
            num(ui, Tx::Height.s(), p.hoehe, 320.0, 1600.0, 10.0, NumKey::PopupHoehe, " px"),
            num(ui, Tx::TileHeight.s(), p.kachelhoehe, 40.0, 300.0, 2.0, NumKey::Kachel, " px"),
            num(ui, Tx::EntriesPerTile.s(), p.eintraege_pro_kachel as f32, 1.0, 10.0, 1.0, NumKey::Eintraege, ""),
            num(ui, Tx::EdgeDistance.s(), p.rand as f32, 0.0, 200.0, 1.0, NumKey::Rand, " px"),
            choice(ui, Tx::ViewOnOpen.s(), vec![("monat".to_string(), Tx::ViewMonth.s().to_string()), ("agenda".into(), Tx::ViewAgenda.s().into())], p.ansicht.clone(), |v| {
                Message::Set(SetMsg::Str(StrKey::PopupAnsicht, v))
            }),
            flag(ui, Tx::CloseOnClick.s(), p.schliessen_bei_fokusverlust, BoolKey::Fokusverlust),
        ],
    );
    let f = &s.fenster;
    let views: Vec<(String, String)> = crate::app::View::ALL.iter().map(|v| (v.key().to_string(), v.label().to_string())).collect();
    let fenster = section(
        ui,
        Tx::MainWindow.s(),
        vec![
            choice(ui, Tx::ViewOnStart.s(), views, f.ansicht.clone(), |v| Message::Set(SetMsg::Str(StrKey::Ansicht, v))),
            flag(ui, Tx::ShowSidebar.s(), f.seitenleiste_sichtbar, BoolKey::SeitenleisteSichtbar),
            num(ui, Tx::SidebarWidth.s(), f.seitenleiste_breite, 140.0, 600.0, 5.0, NumKey::Seitenleiste, " px"),
            num(ui, Tx::DateColWidth.s(), f.datumsspalte_breite, 50.0, 300.0, 5.0, NumKey::Datumsspalte, " px"),
            num(ui, Tx::MinCardWidth.s(), f.kartenbreite, 100.0, 800.0, 10.0, NumKey::Karte, " px"),
            num(ui, Tx::MinDayWidth.s(), f.min_spaltenbreite, 60.0, 800.0, 10.0, NumKey::MinSpalte, " px"),
            num(ui, Tx::HourHeight.s(), f.stundenhoehe, 20.0, 200.0, 2.0, NumKey::Stunde, " px"),
            num(ui, Tx::TaskColWidth.s(), f.aufgabenspalte_breite, 160.0, 900.0, 10.0, NumKey::Aufgabenspalte, " px"),
        ],
    );
    let k = &s.kalender;
    let wd: Vec<(u8, String)> = (1..=7u8).map(|i| (i, mk_core::i18n::wochentag_lang(i as usize - 1).to_string())).collect();
    let mut workdays = row![].spacing(ui.gap(4.0));
    for i in 1..=7u8 {
        let on = k.arbeitstage.contains(&i);
        workdays = workdays.push(
            button(t(ui, mk_core::i18n::wochentag_kurz(i as usize - 1), 13.0, if on { pal.on_accent } else { pal.text }))
                .on_press(Message::Set(SetMsg::Workday(i)))
                .padding(Padding::from([ui.gap(4.0), ui.gap(10.0)]))
                .style(style::filled(if on { pal.accent } else { pal.field }, pal.text, None, 999.0, pal.hover)),
        );
    }
    let mut cal_opts = vec![(String::new(), Tx::AutoCal.s().to_string())];
    cal_opts.extend(app.data.writable_event_calendars().into_iter().map(|c| (c.id.clone(), c.name.clone())));
    let mut list_opts = vec![(String::new(), Tx::AutoList.s().to_string())];
    list_opts.extend(app.data.writable_task_lists().into_iter().map(|c| (c.id.clone(), c.name.clone())));
    let regions: Vec<(String, String)> = mk_core::holidays::REGIONS.iter().map(|(c, n)| (c.to_string(), n.to_string())).collect();
    let durations: Vec<(i64, String)> = [15, 30, 45, 60, 90, 120].iter().map(|m| (*m as i64, tf!(NMinutes, m))).collect();
    let kalender = section(
        ui,
        Tx::Calendar.s(),
        vec![
            choice(ui, Tx::WeekStartsOn.s(), wd, k.wochenbeginn, |v| Message::Set(SetMsg::Num(NumKey::Wochenbeginn, v as f32))),
            flag(ui, Tx::ShowWeekNumbers.s(), k.kalenderwochen, BoolKey::Kw),
            label_row(ui, Tx::WorkDays.s(), workdays),
            hour(ui, Tx::WorkStart.s(), k.arbeitsbeginn, 0.0, 23.0, NumKey::Arbeitsbeginn),
            hour(ui, Tx::WorkEnd.s(), k.arbeitsende, 1.0, 24.0, NumKey::Arbeitsende),
            choice(ui, Tx::NewDuration.s(), durations, k.standarddauer_min, |v| Message::Set(SetMsg::Num(NumKey::Dauer, v as f32))),
            choice(ui, Tx::NewEventCal.s(), cal_opts, k.standardkalender.clone().unwrap_or_default(), |v| Message::Set(SetMsg::Str(StrKey::Standardkalender, v))),
            choice(ui, Tx::NewTaskList.s(), list_opts, k.standardliste.clone().unwrap_or_default(), |v| Message::Set(SetMsg::Str(StrKey::Standardliste, v))),
            choice(ui, Tx::Holidays.s(), regions, k.feiertage.clone(), |v| Message::Set(SetMsg::Str(StrKey::Feiertage, v))),
            flag(ui, Tx::TasksInCalendar.s(), k.aufgaben_im_kalender, BoolKey::AufgabenImKalender),
            label_row(
                ui,
                Tx::ZoneLabel.s(),
                text_input(mk_core::system_tz().name(), &k.zeitzone)
                    .on_input(|v| Message::Set(SetMsg::Str(StrKey::Zeitzone, v)))
                    .size(ui.s())
                    .padding(Padding::from([ui.gap(4.0), ui.gap(8.0)]))
                    .style(style::input(pal, ui.r(8.0))),
            ),
        ],
    );
    let r = &s.erinnerungen;
    let mut std_opts: Vec<(i64, String)> = vec![(-1, Tx::RegionNone.s().into())];
    std_opts.extend([0i64, 5, 10, 15, 30, 60, 120, 1440].iter().map(|m| (*m, crate::fmt::minutes_text(*m))));
    let mut hours: Vec<(i64, String)> = vec![(-1, Tx::RegionNone.s().into())];
    hours.extend((0..24i64).map(|h| (h, tf!(EveBeforeAt, crate::fmt::hour_label(h as u32)))));
    let erinnerungen = section(
        ui,
        Tx::Reminders.s(),
        vec![
            flag(ui, Tx::ShowReminders.s(), r.aktiv, BoolKey::ErinnerungAktiv),
            choice(ui, Tx::DefaultReminder.s(), std_opts, r.standard_termin_min.unwrap_or(-1), |v| Message::Set(SetMsg::Num(NumKey::StandardErinnerung, v as f32))),
            choice(ui, Tx::AllDayEvents.s(), hours, r.ganztags_vortag_stunde.map(|h| h as i64).unwrap_or(-1), |v| {
                Message::Set(SetMsg::Num(NumKey::GanztagsStunde, v as f32))
            }),
            hour(ui, Tx::TasksRemindAt.s(), r.aufgaben_stunde, 0.0, 23.0, NumKey::AufgabenStunde),
            flag(ui, Tx::StickyReminder.s(), r.bis_bestaetigt, BoolKey::BisBestaetigt),
            flag(ui, Tx::ForDeclined.s(), r.bei_abgelehnten, BoolKey::Abgelehnte),
            num(ui, Tx::CatchUp.s(), r.nachholen_stunden as f32, 0.0, 336.0, 1.0, NumKey::Nachholen, Tx::HoursShort.s()),
            flag(ui, Tx::PlaySound.s(), r.ton, BoolKey::Ton),
            label_row(ui, Tx::Test.s(), btn(ui, Tx::TestNotification.s(), Message::TestNotification)),
        ],
    );
    let sync = section(ui, Tx::Sync.s(), vec![num(ui, Tx::SyncEvery.s(), s.sync.intervall_min as f32, 1.0, 240.0, 1.0, NumKey::Intervall, " min")]);
    let kuerzel = match mk_core::i18n::sprache() { mk_core::i18n::Sprache::De => "de", mk_core::i18n::Sprache::Fr => "fr", mk_core::i18n::Sprache::It => "it", mk_core::i18n::Sprache::En => "en" };
    let ueber = section(ui, "SuiCalendar", vec![label_row(ui, Tx::AboutLabel.s(), btn(ui, herkunft::ueber("suicalendar", kuerzel), Message::About))]);

    let mut bar = row![].spacing(ui.gap(8.0)).align_y(Alignment::Center);
    bar = bar.push(t(ui, if changed { Tx::Unsaved.s() } else { Tx::AllSaved.s() }, 13.0, if changed { pal.accent_text } else { pal.text2 }));
    bar = bar.push(Space::new().width(Length::Fill));
    bar = bar.push(btn(ui, Tx::Defaults.s(), Message::DefaultSettings));
    bar = bar.push(btn(ui, Tx::Discard.s(), Message::RevertSettings));
    bar = bar.push(btn_primary(ui, Tx::Save.s(), Message::SaveSettings));
    if let Some(st) = &app.status {
        bar = bar.push(t(ui, st, 13.0, pal.text2));
    }

    let left = scrollable(
        container(column![darstellung, popup, fenster, kalender, erinnerungen, sync, ueber].spacing(ui.gap(14.0)))
            .padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO }),
    )
    .direction(style::balken())
    .style(style::scroll(ui.pal))
    .height(Length::Fill);
    let body: Element<'a, Message> = if app.main_size.width > 1050.0 {
        row![container(left).width(Length::FillPortion(3)), container(preview(app, ui)).width(Length::FillPortion(2))].spacing(ui.gap(16.0)).into()
    } else {
        left.into()
    };
    column![bar, body].spacing(ui.gap(10.0)).into()
}

fn sample_range() -> String {
    let t = |h, m| crate::fmt::hm(chrono::NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default());
    format!("{} – {}", t(9, 30), t(10, 0))
}

fn sample_week() -> String {
    let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap_or_default();
    crate::fmt::date_range(d, d + chrono::Duration::days(6))
}

/// Vorschau mit Beispielinhalten in den aktuellen (noch ungespeicherten) Einstellungen.
fn preview<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let blue = "#378add";
    let bg = pal.event_bg_hex(blue);
    let fg = hex(mk_core::colors::text_on(&bg));
    let bgc = hex(&bg);
    let card = barred(
        container(column![t(ui, sample_range(), 13.0, style::alpha(fg, 0.68)), tb(ui, Tx::SampleTeam.s(), 15.0, fg), t(ui, "Google Meet", 13.0, style::alpha(fg, 0.68))].spacing(2))
            .padding(Padding { top: ui.gap(8.0), right: ui.gap(12.0), bottom: ui.gap(8.0), left: ui.gap(11.0) }),
        hex(blue),
        5.0,
        bgc,
        ui.r(10.0),
    );
    let tile_bg = hex(&pal.event_bg_hex("#1d9e75"));
    let tile = container(
        column![
            container(t(ui, "22", 13.0, pal.on_accent)).padding(Padding::from([0.0, ui.gap(7.0)])).style(move |_| style::rounded_bg(pal.accent, 999.0)),
            container(t(ui, Tx::SampleDentist.s(), 13.0, hex(mk_core::colors::text_on(&style::to_hex(tile_bg))))).padding(Padding::from([ui.gap(2.0), ui.gap(5.0)])).width(Length::Fill).style(move |_| style::rounded_bg(tile_bg, 5.0)),
            t(ui, Tx::TwoMore.s(), 13.0, pal.accent_text),
        ]
        .spacing(ui.gap(3.0)),
    )
    .padding(ui.gap(5.0))
    .width(ui.size(13.0) * 9.0)
    .height(app.settings.popup.kachelhoehe)
    .clip(true)
    .style({ let rr = ui.r(10.0); move |_| style::rounded_bg(pal.field, rr) });
    let task = row![check(ui, false, pal.accent, 18.0, None), t(ui, Tx::SampleTax.s(), 15.0, pal.text), Space::new().width(Length::Fill), t(ui, Tx::YesterdayDue.s(), 13.0, pal.danger)]
        .spacing(ui.gap(12.0))
        .align_y(Alignment::Center);
    container(
        column![
            tb(ui, Tx::Preview.s(), 18.0, pal.text),
            t(ui, Tx::PreviewText.s(), 13.0, pal.text2),
            card,
            row![tile, column![tb(ui, tf!(WeekN, 52), 22.0, pal.text), t(ui, sample_week(), 15.0, pal.text2)].spacing(2)].spacing(ui.gap(12.0)),
            hline(pal.border, 1.0),
            task,
        ]
        .spacing(ui.gap(12.0)),
    )
    .padding(ui.gap(16.0))
    .style({ let rr = ui.r(12.0); move |_| style::card(pal.surface1, Some(pal.border), rr) })
    .into()
}

// ------------------------------------------------------------------ Konten

fn acc_input<'a>(ui: &Ui, ph: &str, v: &str, field: AccField, secure: bool) -> Element<'a, Message> {
    text_input(ph, v)
        .on_input(move |s| Message::Acc(AccMsg::Field(field, s)))
        .secure(secure)
        .size(ui.s())
        .font(ui.font)
        .padding(Padding::from([ui.gap(6.0), ui.gap(10.0)]))
        .style(style::input(ui.pal, ui.r(8.0)))
        .into()
}

pub fn accounts<'a>(app: &'a App, ui: &Ui) -> Element<'a, Message> {
    let pal = ui.pal;
    let a = &app.acc;
    let mut list = column![].spacing(ui.gap(8.0));
    for acc in &app.data.accounts {
        let cals: Vec<String> = app.data.calendars.iter().filter(|c| c.account_id == acc.id).map(|c| c.name.clone()).collect();
        let last = acc
            .last_sync
            .map(|d| tf!(LastSync, { let l = d.with_timezone(&app.tz()); format!("{} {}", crate::fmt::date(l.date_naive()), crate::fmt::hm(l.time())) }))
            .unwrap_or_else(|| Tx::NeverSynced.s().into());
        let mut c = column![
            row![tb(ui, crate::data::account_name(acc), 15.0, pal.text), t(ui, if acc.kind == AccountKind::Local { "" } else { acc.kind.label() }, 13.0, pal.text2)].spacing(ui.gap(8.0)).align_y(Alignment::Center),
            t(ui, format!("{} · {}", if cals.is_empty() { Tx::NoCalendarsLow.s().into() } else { cals.join(", ") }, last), 13.0, pal.text2),
        ]
        .spacing(2);
        if let Some(e) = &acc.last_error {
            c = c.push(t(ui, tf!(ErrorE, e), 13.0, pal.danger));
        }
        list = list.push(
            container(
                row![bild(ui, konto_bild(acc.kind), 20.0), c.width(Length::Fill), button(t(ui, Tx::Remove.s(), 13.0, pal.danger)).on_press(Message::Acc(AccMsg::Remove(acc.id.clone()))).padding(Padding::from([ui.gap(5.0), ui.gap(12.0)])).style(style::danger_outline(pal, ui.r(8.0)))]
                    .spacing(ui.gap(10.0))
                    .align_y(Alignment::Center),
            )
            .padding(ui.gap(12.0))
            .style({ let rr = ui.r(10.0); move |_| style::card(pal.surface2, Some(pal.border), rr) }),
        );
    }
    if app.data.accounts.is_empty() {
        list = list.push(t(ui, Tx::NoAccounts.s(), 13.0, pal.text2));
    }
    let mut head = row![t(ui, Tx::CredsInKeyring.s(), 13.0, pal.text2), Space::new().width(Length::Fill), btn_primary(ui, Tx::SyncNow.s(), Message::Acc(AccMsg::SyncNow))]
        .spacing(ui.gap(8.0))
        .align_y(Alignment::Center);
    if a.busy {
        head = head.push(t(ui, Tx::PleaseWait.s(), 13.0, pal.text2));
    }
    let mut konten = vec![head.into()];
    if let Some(s) = &app.status {
        konten.push(container(t(ui, s, 13.0, pal.text)).padding(Padding::from([ui.gap(6.0), ui.gap(10.0)])).width(Length::Fill).style({ let rr = ui.r(8.0); move |_| style::rounded_bg(pal.bg_accent, rr) }).into());
    }
    konten.push(list.into());
    let konten = section(ui, Tx::Accounts.s(), konten);

    let w = ui.size(13.0) * 22.0;
    let add = section(
        ui,
        Tx::AddAccount.s(),
        vec![
            tb(ui, Tx::NcRecommended.s(), 13.0, pal.text).into(),
            row![container(acc_input(ui, "https://cloud.example.org", &a.nextcloud_url, AccField::NextcloudUrl, false)).width(w), btn(ui, Tx::SignInBrowser.s(), Message::Acc(AccMsg::AddNextcloud))]
                .spacing(ui.gap(8.0))
                .into(),
            hline(pal.border, 1.0),
            tb(ui, Tx::CaldavManual.s(), 13.0, pal.text).into(),
            row![
                container(acc_input(ui, "https://server/remote.php/dav", &a.caldav_url, AccField::CaldavUrl, false)).width(w),
                container(acc_input(ui, Tx::UserName.s(), &a.caldav_user, AccField::CaldavUser, false)).width(w * 0.55),
            ]
            .spacing(ui.gap(8.0))
            .into(),
            row![container(acc_input(ui, Tx::AppPassword.s(), &a.caldav_pass, AccField::CaldavPass, true)).width(w), btn(ui, Tx::Add.s(), Message::Acc(AccMsg::AddCaldav))].spacing(ui.gap(8.0)).into(),
            t(ui, Tx::AppPwTip.s(), 13.0, pal.text2).into(),
            hline(pal.border, 1.0),
            tb(ui, Tx::GoogleTitle.s(), 13.0, pal.text).into(),
            t(ui, Tx::GoogleHint.s(), 13.0, pal.text2).into(),
            row![
                container(acc_input(ui, Tx::ClientId.s(), &a.google_id, AccField::GoogleId, false)).width(w),
                container(acc_input(ui, Tx::ClientSecret.s(), &a.google_secret, AccField::GoogleSecret, true)).width(w * 0.55),
                btn(ui, Tx::SignInBrowser.s(), Message::Acc(AccMsg::AddGoogle)),
            ]
            .spacing(ui.gap(8.0))
            .into(),
            hline(pal.border, 1.0),
            tb(ui, Tx::SubscribeTitle.s(), 13.0, pal.text).into(),
            row![
                container(acc_input(ui, Tx::SubUrlHint.s(), &a.webcal_url, AccField::WebcalUrl, false)).width(w),
                container(acc_input(ui, Tx::Name.s(), &a.webcal_name, AccField::WebcalName, false)).width(w * 0.55),
                btn(ui, Tx::Subscribe.s(), Message::Acc(AccMsg::AddWebcal)),
            ]
            .spacing(ui.gap(8.0))
            .into(),
            hline(pal.border, 1.0),
            tb(ui, Tx::LocalTitle.s(), 13.0, pal.text).into(),
            row![
                container(acc_input(ui, Tx::LocalNameHint.s(), &a.local_name, AccField::LocalName, false)).width(w),
                swatch(hex(&mk_core::colors::normalize(&a.local_color).unwrap_or_else(|| mk_core::colors::LOCAL_DEFAULT.into())), ui.s() + 10.0, 999.0),
                container(acc_input(ui, "#7f77dd", &a.local_color, AccField::LocalColor, false)).width(ui.size(13.0) * 7.0),
                btn(ui, Tx::Create.s(), Message::Acc(AccMsg::AddLocal)),
            ]
            .spacing(ui.gap(8.0))
            .align_y(Alignment::Center)
            .into(),
        ],
    );

    let opts: Vec<Opt> = app.data.calendars.iter().map(|c| Opt { id: c.id.clone(), label: c.name.clone() }).collect();
    let sel = a.io_calendar.as_ref().and_then(|id| opts.iter().find(|o| &o.id == id).cloned());
    let io = section(
        ui,
        Tx::ImportExport.s(),
        vec![
            row![
                t(ui, Tx::Calendar.s(), 13.0, pal.text2),
                crate::liste::liste(pick_list(opts, sel, |o: Opt| Message::Acc(AccMsg::IoCalendar(o.id))).placeholder(Tx::ChooseCalendar.s()).text_size(ui.s()).font(ui.font).style(style::pick(ui.pal, ui.r(9.0))).menu_style(style::menu(ui.pal, ui.r(9.0)))),
            ]
            .spacing(ui.gap(8.0))
            .align_y(Alignment::Center)
            .into(),
            row![
                container(acc_input(ui, Tx::IcsPath.s(), &a.io_path, AccField::IoPath, false)).width(Length::Fill),
                btn(ui, Tx::ChooseFile.s(), Message::Acc(AccMsg::PickFile(false))),
                btn(ui, Tx::Import.s(), Message::Acc(AccMsg::Import)),
                btn(ui, Tx::Export.s(), Message::Acc(AccMsg::Export)),
            ]
            .spacing(ui.gap(8.0))
            .align_y(Alignment::Center)
            .into(),
            t(ui, Tx::ImportHint.s(), 13.0, pal.text2).into(),
        ],
    );
    scrollable(container(column![konten, add, io].spacing(ui.gap(14.0))).padding(Padding { right: ui.gap(14.0), bottom: ui.gap(24.0), ..Padding::ZERO })).direction(style::balken()).style(style::scroll(ui.pal)).height(Length::Fill).into()
}
