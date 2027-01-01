// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zustand, Nachrichten und Logik der Oberfläche (Hauptfenster und Übersicht).

use mk_core::i18n::{Tx, tf};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use chrono_tz::Tz;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::text_editor;
use iced::{Element, Font, Size, Subscription, Task, Theme, window};
use mk_core::edit::{self, Scope};
use mk_core::ical::IcalTime;
use mk_core::model::{EventData, ItemKind, TaskData};
use mk_core::settings::{Settings, ThemeMode};
use mk_core::store::{Item, Revert, Store};

use crate::data::{self, Data};
use crate::forms::{AlarmForm, EventForm, EventRef, Freq, MonthMode, RepeatEnd, TaskForm, Unit};
use crate::style::Ui;
use crate::{dbus, fmt, sysinfo};

// ------------------------------------------------------------------ Typen

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Woche,
    Monat,
    Tag,
    Raster,
    Agenda,
    Aufgaben,
}

impl View {
    pub const ALL: [View; 6] = [View::Woche, View::Monat, View::Tag, View::Raster, View::Agenda, View::Aufgaben];
    pub fn label(self) -> &'static str {
        match self {
            View::Woche => Tx::ViewWeek.s(),
            View::Monat => Tx::ViewMonth.s(),
            View::Tag => Tx::ViewDay.s(),
            View::Raster => Tx::ViewGrid.s(),
            View::Agenda => Tx::ViewAgenda.s(),
            View::Aufgaben => Tx::Tasks.s(),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            View::Woche => "woche",
            View::Monat => "monat",
            View::Tag => "tag",
            View::Raster => "raster",
            View::Agenda => "agenda",
            View::Aufgaben => "aufgaben",
        }
    }
    pub fn parse(s: &str) -> View {
        View::ALL.into_iter().find(|v| v.key() == s).unwrap_or(View::Woche)
    }
}

impl std::fmt::Display for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Kalender,
    Suche,
    Einstellungen,
    Konten,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSort {
    Faelligkeit,
    Prioritaet,
    Titel,
    Manuell,
}

impl TaskSort {
    pub const ALL: [TaskSort; 4] = [TaskSort::Faelligkeit, TaskSort::Prioritaet, TaskSort::Titel, TaskSort::Manuell];
}

impl std::fmt::Display for TaskSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TaskSort::Faelligkeit => Tx::SortDue.s(),
            TaskSort::Prioritaet => Tx::SortPriority.s(),
            TaskSort::Titel => Tx::SortTitle.s(),
            TaskSort::Manuell => Tx::SortManual.s(),
        })
    }
}

/// Geöffneter Termin in der Detailkarte
#[derive(Debug, Clone)]
pub struct Detail {
    pub item_id: String,
    pub recurrence_id: Option<IcalTime>,
    pub recurring: bool,
    pub calendar_id: String,
    pub readonly: bool,
    pub data: EventData,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// Aktion, die auf die Antwort „nur dieser / folgende / alle“ wartet
#[derive(Debug, Clone)]
pub enum Pending {
    Save { item_id: String, rid: Option<IcalTime>, data: Box<EventData>, move_to: Option<String>, /// Die Wiederholung selbst ist geändert: gilt nie nur für einen Termin
        regel: bool },
    Delete { item_id: String, rid: Option<IcalTime> },
    Move { item_id: String, rid: Option<IcalTime>, start: IcalTime },
    Resize { item_id: String, rid: Option<IcalTime>, end: IcalTime },
}

pub enum Overlay {
    Detail(Box<Detail>),
    Event(Box<EventForm>),
    Task(Box<TaskForm>),
    Scope(Pending),
    Confirm { text: String, action: ConfirmAction },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConfirmAction {
    RemoveAccount(String),
    OverwriteExport { calendar: String, path: PathBuf },
}

impl ConfirmAction {
    /// Beschriftung des Bestätigungsknopfs
    pub fn label(&self) -> &'static str {
        match self {
            ConfirmAction::RemoveAccount(_) => Tx::Remove.s(),
            ConfirmAction::OverwriteExport { .. } => Tx::Overwrite.s(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub undo: bool,
    pub until: Instant,
}

#[derive(Debug, Clone)]
pub struct UndoEntry {
    pub label: String,
    /// (Eintrag, vorher, nachher)
    pub items: Vec<(String, Option<Item>, Option<Item>)>,
}

/// Was sich gerade bewegt
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WechselArt {
    /// Neuer Inhalt; −1/0/1 = von links, ohne Richtung, von rechts
    Inhalt(i8),
    Dialog,
    Auswahl,
}

#[derive(Debug, Clone, Copy)]
pub struct Wechsel {
    pub art: WechselArt,
    pub seit: Instant,
}

/// Dauer der kurzen Bewegungen bei „Normal“
pub const DAUER: std::time::Duration = std::time::Duration::from_millis(160);

/// Weiches Auslaufen, 0..=1
pub fn weich(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// Ziehen im Stundenraster
#[derive(Debug, Clone)]
pub struct Drag {
    pub item_id: String,
    pub rid: Option<IcalTime>,
    pub recurring: bool,
    pub resize: bool,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    /// Abstand Mauszeiger ↔ Kartenoberkante (px), beim ersten Bewegen ermittelt
    pub grab: Option<f32>,
    /// Ziel (Tag, Minuten ab Mitternacht)
    pub target: Option<(NaiveDate, i64)>,
    pub moved: bool,
}

/// Formularfelder der Konten-Seite. Debug ist von Hand geschrieben, damit Passwort und
/// Client-Secret nie in Logs landen.
#[derive(Clone, Default)]
pub struct AccountForms {
    pub nextcloud_url: String,
    pub caldav_url: String,
    pub caldav_user: String,
    pub caldav_pass: String,
    pub google_id: String,
    pub google_secret: String,
    pub webcal_url: String,
    pub webcal_name: String,
    pub local_name: String,
    pub local_color: String,
    pub io_calendar: Option<String>,
    pub io_path: String,
    pub busy: bool,
}

/// Befehle von außen (D-Bus / zweiter Programmstart)
#[derive(Debug, Clone, PartialEq)]
pub enum Remote {
    TogglePopup,
    /// Dasselbe vom Desktop, mit der Luft unter der Taskleiste in Punkten
    TogglePopupAbove(u32),
    /// Übersicht öffnen, mit Tag (JJJJ-MM-TT) oder heute
    ShowPopup(Option<String>),
    HidePopup,
    ShowMain,
    ShowItem(String),
    /// Eintrag und Beginn des Vorkommens (RFC 3339 oder JJJJ-MM-TT)
    ShowOccurrence(String, String),
    ShowDate(String),
    NewEvent,
    /// JJJJ-MM-TT oder JJJJ-MM-TTThh:mm
    NewEventAt(String),
    NewTask,
    /// Fällig am JJJJ-MM-TT oder JJJJ-MM-TTThh:mm
    NewTaskAt(String),
    Settings,
    /// .ics-Datei (Pfad/file://) oder webcal://-Adresse
    OpenUri(String),
}

// ------------------------------------------------------------------ Nachrichten

#[derive(Debug, Clone)]
pub enum Message {
    /// Esc hat nur eine Auswahlliste geschlossen
    ListeZu,
    Tick,
    /// Herkunft, Lizenz und Hinweise
    About,
    /// „Aktualisieren“: F5 oder Rechtsklick auf eine freie Stelle
    Refresh,
    /// Bild einer laufenden Bewegung
    Frame,
    Picker(Option<crate::auswahl::Picker>),
    Pick(crate::auswahl::Feld, crate::auswahl::Wert),
    Loaded(Box<Data>),
    WindowOpened(window::Id),
    WindowEvent(window::Id, window::Event),
    Key(window::Id, Key, Modifiers),
    Remote(Remote),
    TogglePopup,
    ShowMain,
    ClosePopup,
    // Navigation
    SetView(View),
    Prev,
    Next,
    Today,
    GoTo(NaiveDate),
    GoToDay(NaiveDate),
    MiniPrev,
    MiniNext,
    PopupPrev,
    PopupNext,
    PopupToday,
    PopupSelect(NaiveDate),
    PopupAgenda(bool),
    ToggleSidebar,
    ToggleCalendar(String, bool),
    SelectList(Option<String>),
    // Einträge
    OpenDetail(String, Option<IcalTime>),
    OpenTask(String),
    CloseOverlay,
    ToggleTask(String, bool),
    NewEvent(Option<NaiveDateTime>, bool),
    NewTask(Option<String>),
    NewTaskAt(NaiveDate, Option<NaiveTime>),
    /// Klick auf ein freies Feld: kleine Auswahl an dieser Stelle
    Neu(crate::neu::Neu),
    NeuZu,
    EditDetail,
    DeleteDetail,
    DuplicateDetail,
    ExportDetail,
    OpenLink(String),
    OpenMap(String),
    DeleteTask(String),
    Ev(EvMsg),
    Tk(TkMsg),
    SaveEvent,
    SaveTask,
    ScopeChosen(Scope),
    Confirmed,
    // Rückgängig
    Undo,
    Redo,
    DismissToast,
    // Suche
    SearchChanged(String),
    SearchSubmit,
    SearchClose,
    // Aufgaben
    QuickTaskChanged(String),
    QuickTaskSubmit,
    SortTasks(TaskSort),
    ShowDone(bool),
    // Ziehen
    DragStart(String, Option<IcalTime>, bool, bool, NaiveDateTime, NaiveDateTime),
    DragMove(NaiveDate, f32),
    DragEnd,
    // Seiten
    OpenPage(Page),
    Set(SetMsg),
    SaveSettings,
    RevertSettings,
    DefaultSettings,
    TestNotification,
    Acc(AccMsg),
    DbusDone(String, Result<String, String>),
    PickedFile(Result<Option<String>, String>),
    Noop,
}

#[derive(Debug, Clone)]
pub enum EvMsg {
    Title(String),
    Calendar(String),
    AllDay(bool),
    StartDate(String),
    StartTime(String),
    EndDate(String),
    EndTime(String),
    Tz(String),
    Location(String),
    Description(text_editor::Action),
    Freq(Freq),
    Interval(String),
    Weekday(usize),
    MonthMode(MonthMode),
    End(RepeatEnd),
    Count(String),
    Until(String),
    AlarmAmount(usize, String),
    AlarmUnit(usize, Unit),
    AlarmAdd,
    AlarmRemove(usize),
    Busy(bool),
    Status(String),
    Private(bool),
    Color(Option<String>),
    Categories(String),
    Url(String),
}

#[derive(Debug, Clone)]
pub enum TkMsg {
    Title(String),
    List(String),
    DueDate(String),
    DueTime(String),
    StartDate(String),
    Priority(u8),
    Status(&'static str),
    Percent(f32),
    Parent(Option<String>),
    Notes(text_editor::Action),
    Freq(Freq),
    Interval(String),
    End(RepeatEnd),
    Count(String),
    Until(String),
    AlarmAmount(usize, String),
    AlarmUnit(usize, Unit),
    AlarmAdd,
    AlarmRemove(usize),
    Categories(String),
}

/// Einstellungsänderung (Live-Vorschau)
#[derive(Debug, Clone)]
pub enum SetMsg {
    Num(NumKey, f32),
    Bool(BoolKey, bool),
    Str(StrKey, String),
    Workday(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumKey {
    Schrift,
    Ecken,
    PopupBreite,
    PopupHoehe,
    Kachel,
    Eintraege,
    Rand,
    Seitenleiste,
    Aufgabenspalte,
    MinSpalte,
    Stunde,
    Datumsspalte,
    Karte,
    Wochenbeginn,
    Arbeitsbeginn,
    Arbeitsende,
    Dauer,
    AufgabenStunde,
    Nachholen,
    Intervall,
    StandardErinnerung,
    GanztagsStunde,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolKey {
    Umbrechen,
    Fokusverlust,
    SeitenleisteSichtbar,
    Kw,
    AufgabenImKalender,
    ErinnerungAktiv,
    BisBestaetigt,
    Abgelehnte,
    Ton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrKey {
    Thema,
    Schriftart,
    Akzent,
    Dichte,
    PopupAnsicht,
    Ansicht,
    Standardkalender,
    Standardliste,
    Feiertage,
    Zeitzone,
}

#[derive(Debug, Clone)]
pub enum AccMsg {
    Field(AccField, String),
    AddNextcloud,
    AddCaldav,
    AddGoogle,
    AddWebcal,
    AddLocal,
    Remove(String),
    SyncNow,
    PickFile(bool),
    Import,
    Export,
    IoCalendar(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccField {
    NextcloudUrl,
    CaldavUrl,
    CaldavUser,
    CaldavPass,
    GoogleId,
    GoogleSecret,
    WebcalUrl,
    WebcalName,
    LocalName,
    LocalColor,
    IoPath,
}

// ------------------------------------------------------------------ Zustand

pub struct App {
    pub store: Arc<Store>,
    pub settings: Settings,
    pub saved_settings: Settings,
    pub settings_path: Option<PathBuf>,
    pub font: Font,
    pub system_dark: bool,
    pub now: DateTime<Tz>,
    pub freeze_now: bool,
    /// Tests: Datenbankzugriffe sofort ausführen statt im Hintergrund, kein D-Bus
    pub inline_io: bool,
    /// Tests: Ordner für Exporte ohne Pfadangabe (sonst „Dokumente“)
    pub export_dir: Option<PathBuf>,
    pub data: Data,
    pub loading: bool,
    /// Einstellung des Desktops: Bewegung an oder aus
    pub animationen: bool,
    /// Vorgaben des Desktops (Tempo der Bewegungen, Textgrösse)
    pub desktop: mk_core::desktop::Desktop,
    /// Die Übersicht liegt auf Glas (Einstellung des Desktops, und KWin zeichnet weich)
    pub glas: bool,
    desktop_stand: Option<std::time::SystemTime>,
    pub main: Option<window::Id>,
    pub main_size: Size,
    pub main_focused: bool,
    /// Laufende kurze Bewegung beim Wechsel von Ansicht, Monat oder Dialog
    pub wechsel: Option<Wechsel>,
    /// Offene Datums- oder Zeitauswahl
    pub picker: Option<crate::auswahl::Picker>,
    /// Befehle, die auf die ersten Daten warten
    wartend: Vec<Remote>,
    geladen: bool,
    pub popup_month: NaiveDate,
    pub popup_selected: NaiveDate,
    pub popup_agenda: bool,
    pub view: View,
    pub page: Page,
    pub anchor: NaiveDate,
    pub mini_month: NaiveDate,
    pub neu: Option<crate::neu::Neu>,
    /// Die nächste Esc-Taste galt schon einer Auswahlliste
    liste_zu: bool,
    pub overlay: Option<Overlay>,
    pub toast: Option<Toast>,
    pub undo: Vec<UndoEntry>,
    pub redo: Vec<UndoEntry>,
    pub search: String,
    pub search_results: Vec<Item>,
    pub task_list: Option<String>,
    pub task_sort: TaskSort,
    pub show_done: bool,
    pub quick_task: String,
    pub drag: Option<Drag>,
    pub acc: AccountForms,
    pub status: Option<String>,
    pub pending_open: Vec<Message>,
}

impl std::fmt::Debug for AccountForms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountForms").field("caldav_url", &self.caldav_url).field("caldav_user", &self.caldav_user).field("caldav_pass", &"***").field("google_secret", &"***").finish_non_exhaustive()
    }
}

pub const RASTER_SCROLL: &str = "raster-scroll";
pub const SEARCH_INPUT: &str = "suche";

impl App {
    /// Erzeugt den Zustand. `now` = feste Uhrzeit (Tests) oder `None` (echte Uhr).
    pub fn new(store: Arc<Store>, settings: Settings, settings_path: Option<PathBuf>, now: Option<DateTime<Tz>>) -> App {
        settings.apply_timezone();
        let tz = mk_core::local_tz();
        let freeze = now.is_some();
        let now = now.map_or_else(|| Utc::now().with_timezone(&tz), |n| n.with_timezone(&tz));
        let today = now.date_naive();
        let view = View::parse(&settings.fenster.ansicht);
        App {
            store,
            popup_agenda: settings.popup.ansicht == "agenda",
            saved_settings: settings.clone(),
            settings,
            settings_path,
            font: Font::DEFAULT,
            system_dark: false,
            now,
            freeze_now: freeze,
            inline_io: false,
            export_dir: None,
            data: Data::default(),
            loading: false,
            animationen: true,
            desktop: mk_core::desktop::Desktop::default(),
            glas: false,
            desktop_stand: None,
            main: None,
            main_size: Size::new(1200.0, 780.0),
            main_focused: false,
            wechsel: None,
            picker: None,
            wartend: Vec::new(),
            geladen: false,
            popup_month: fmt::first_of_month(today),
            popup_selected: today,
            view,
            page: Page::Kalender,
            anchor: today,
            mini_month: fmt::first_of_month(today),
            overlay: None,
            neu: None,
            liste_zu: false,
            toast: None,
            undo: Vec::new(),
            redo: Vec::new(),
            search: String::new(),
            search_results: Vec::new(),
            task_list: None,
            task_sort: TaskSort::Faelligkeit,
            show_done: false,
            quick_task: String::new(),
            drag: None,
            acc: AccountForms { local_color: mk_core::colors::LOCAL_DEFAULT.into(), ..AccountForms::default() },
            status: None,
            pending_open: Vec::new(),
        }
    }

    pub fn tz(&self) -> Tz {
        mk_core::local_tz()
    }

    /// Nach jeder Änderung der Einstellungen: Zeitzone übernehmen. Rückgabe: hat sie gewechselt?
    fn apply_timezone(&mut self) -> bool {
        self.settings.apply_timezone();
        let changed = self.now.timezone() != self.tz();
        self.now = self.now.with_timezone(&self.tz());
        changed
    }

    pub fn today(&self) -> NaiveDate {
        self.now.date_naive()
    }

    pub fn dark(&self) -> bool {
        match self.settings.darstellung.thema {
            ThemeMode::Hell => false,
            ThemeMode::Dunkel => true,
            ThemeMode::System => self.system_dark,
        }
    }

    pub fn ui(&self) -> Ui {
        let u = self.ui_deckend();
        Ui { pal: if self.glas { u.pal.glas(self.desktop.design) } else { u.pal }, ..u }
    }

    /// Dasselbe ohne Glas
    pub fn ui_deckend(&self) -> Ui {
        let u = Ui::new(&self.settings, self.dark(), self.font);
        Ui { pal: u.pal.design(self.desktop.design, &self.settings.darstellung.akzentfarbe), ..u }
    }

    pub fn theme(&self) -> Theme {
        self.ui().pal.theme()
    }

    fn request(&self) -> data::Request {
        let today = self.today();
        let pts = [self.anchor, self.popup_month, today, self.mini_month];
        let from = pts.iter().map(|d| fmt::week_start(fmt::first_of_month(*d), self.settings.kalender.wochenbeginn)).min().unwrap_or(today)
            - Duration::days(7);
        let to = pts.iter().map(|d| fmt::add_months(fmt::first_of_month(*d), 1) + Duration::days(14)).max().unwrap_or(today);
        let to = to.max(self.anchor + Duration::days(70)).max(today + Duration::days(70));
        data::Request {
            from,
            to,
            region: self.settings.kalender.feiertage.clone(),
            tasks_in_calendar: self.settings.kalender.aufgaben_im_kalender,
        }
    }

    /// Lädt die Daten neu (im Hintergrund; in Tests sofort).
    pub fn reload(&mut self) -> Task<Message> {
        let req = self.request();
        if self.inline_io {
            self.data = data::load(&self.store, &req);
            self.data.region = req.region;
            return Task::none();
        }
        if self.loading {
            return Task::none();
        }
        self.loading = true;
        let store = self.store.clone();
        Task::perform(
            async move {
                let region = req.region.clone();
                let mut d = tokio::task::spawn_blocking(move || data::load(&store, &req)).await.unwrap_or_default();
                d.region = region;
                d
            },
            |d| Message::Loaded(Box::new(d)),
        )
    }

    fn ensure_range(&mut self) -> Task<Message> {
        let r = self.request();
        if self.data.covers(r.from, r.to) && self.data.region == r.region && self.data.tz == Some(self.tz()) { Task::none() } else { self.reload() }
    }

    /// Nach dem Blättern im Tag steht dessen erster Termin im Bild
    fn blaettern(&mut self) -> Task<Message> {
        let t = self.ensure_range();
        if self.page == Page::Kalender && matches!(self.view, View::Raster | View::Tag) { Task::batch([t, self.scroll_to_now()]) } else { t }
    }

    fn sync_now(&self) -> Task<Message> {
        if self.inline_io {
            return Task::none();
        }
        Task::perform(dbus::call_daemon_string("SyncNow", ()), |_| Message::Noop)
    }

    fn toast(&mut self, text: impl Into<String>, undo: bool) {
        self.toast = Some(Toast { text: text.into(), undo, until: Instant::now() + std::time::Duration::from_secs(8) });
    }

    /// Führt eine Änderung aus: Schnappschuss vorher/nachher (für Rückgängig).
    fn op(&mut self, label: &str, ids: Vec<String>, f: impl FnOnce(&Store) -> anyhow::Result<Vec<String>>) -> Result<Vec<String>, String> {
        let before: Vec<(String, Option<Item>)> =
            ids.iter().map(|id| (id.clone(), edit::snapshot(&self.store, id).ok().flatten())).collect();
        match f(&self.store) {
            Ok(new_ids) => {
                let mut items: Vec<(String, Option<Item>, Option<Item>)> = before
                    .into_iter()
                    .map(|(id, b)| {
                        let a = edit::snapshot(&self.store, &id).ok().flatten();
                        (id, b, a)
                    })
                    .collect();
                for id in &new_ids {
                    if !items.iter().any(|(i, _, _)| i == id) {
                        items.push((id.clone(), None, edit::snapshot(&self.store, id).ok().flatten()));
                    }
                }
                self.undo.push(UndoEntry { label: label.to_string(), items });
                if self.undo.len() > 100 {
                    self.undo.remove(0);
                }
                self.redo.clear();
                Ok(new_ids)
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn after_change(&mut self) -> Task<Message> {
        Task::batch([self.reload(), self.sync_now()])
    }

    fn apply_undo(&mut self, redo: bool) -> Task<Message> {
        let entry = if redo { self.redo.pop() } else { self.undo.pop() };
        let Some(entry) = entry else {
            self.toast(if redo { Tx::NothingRedo.s() } else { Tx::NothingUndo.s() }, false);
            return Task::none();
        };
        let steps: Vec<Revert> = entry
            .items
            .iter()
            .cloned()
            .map(|(item_id, before, after)| if redo { Revert { item_id, expected: before, target: after } } else { Revert { item_id, expected: after, target: before } })
            .collect();
        match self.store.revert_all(&steps) {
            Ok(()) => {
                self.toast(if redo { tf!(Redone, entry.label) } else { tf!(Undone, entry.label) }, false);
                if redo { self.undo.push(entry) } else { self.redo.push(entry) }
            }
            // Der Schritt entfällt: Der Stand, auf dem er aufbaut, kommt nicht wieder.
            Err(e) => self.toast(tf!(UndoFail, e), false),
        }
        self.overlay = None;
        self.after_change()
    }

    // -------------------------------------------------------------- Fenster

    pub fn main_settings(&self) -> window::Settings {
        let f = &self.settings.fenster;
        window::Settings {
            size: Size::new(f.breite, f.hoehe),
            min_size: Some(Size::new(480.0, 360.0)),
            position: window::Position::Centered,
            exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific { application_id: "suicalendar".into(), override_redirect: false },
            ..window::Settings::default()
        }
    }

    /// Öffnet das Hauptfenster oder holt es nach vorn. Unter Wayland darf ein Programm sein Fenster
    /// nicht selbst aktivieren; ein verdecktes Fenster wird darum neu geöffnet, der Zustand bleibt.
    pub fn open_main(&mut self) -> Task<Message> {
        let mut vorher = Task::none();
        let mut groesse = Size::new(self.settings.fenster.breite, self.settings.fenster.hoehe);
        if let Some(id) = self.main {
            if self.main_focused || self.inline_io {
                return Task::none();
            }
            vorher = window::close(id);
            groesse = self.main_size;
        }
        let (id, t) = window::open(window::Settings { size: groesse, ..self.main_settings() });
        self.main = Some(id);
        self.main_size = groesse;
        // Bis das Fenster den Fokus meldet, nicht nochmals öffnen
        self.main_focused = true;
        Task::batch([t.map(Message::WindowOpened), vorher, self.ensure_range()])
    }

    fn close_window(&mut self, id: window::Id) -> Task<Message> {
        if self.main != Some(id) {
            return window::close(id);
        }
        self.main = None;
        self.overlay = None;
        Task::batch([window::close(id), iced::exit()])
    }

    /// Übersicht zeigt diesen Tag
    pub fn popup_show(&mut self, d: NaiveDate) -> Task<Message> {
        self.popup_month = fmt::first_of_month(d);
        self.popup_selected = d;
        self.ensure_range()
    }

    /// Einstellungen des Desktops übernehmen (Hell/Dunkel, Bewegung). `true`, wenn neu gelesen wurde.
    pub fn read_desktop(&mut self, immer: bool) {
        let stand = mk_core::desktop::stand();
        if !immer && stand == self.desktop_stand {
            return;
        }
        self.desktop_stand = stand;
        let d = mk_core::desktop::laden();
        self.system_dark = d.dunkel.unwrap_or_else(sysinfo::system_dark);
        self.animationen = d.animationen;
        symbole::setzen(symbole::Wahl::aus(&d.symbolsatz, "", d.design));
        self.desktop = d;
        self.font = sysinfo::font_for(&self.settings.darstellung.schriftart);
    }

    /// Einstellungen neu einlesen (die Übersicht läuft länger als das Hauptfenster).
    pub fn reload_settings(&mut self) {
        let Some(p) = &self.settings_path else { return };
        let neu = Settings::load_from(p);
        if neu == self.settings {
            return;
        }
        self.font = sysinfo::font_for(&neu.darstellung.schriftart);
        self.settings = neu.clone();
        self.saved_settings = neu;
        self.apply_timezone();
    }

    // -------------------------------------------------------------- Bewegung

    /// Dauer der kurzen Bewegungen in der gewählten Stufe
    pub fn dauer(&self) -> std::time::Duration {
        DAUER.mul_f32(self.desktop.tempo.max(0.01))
    }

    /// Vergrösserung nach der Textgrösse des Desktops
    pub fn vergroesserung(&self) -> f32 {
        self.desktop.text
    }

    /// Fortschritt einer Bewegung, 0..=1 (1 = in Ruhe)
    pub fn fortschritt(&self, was: impl Fn(WechselArt) -> bool) -> f32 {
        match &self.wechsel {
            Some(w) if was(w.art) => weich(w.seit.elapsed().as_secs_f32() / self.dauer().as_secs_f32()),
            _ => 1.0,
        }
    }

    /// Deckkraft neuer Inhalte
    pub fn inhalt_sichtbar(&self) -> f32 {
        self.fortschritt(|a| matches!(a, WechselArt::Inhalt(_)))
    }

    /// Seitlicher Versatz neuer Inhalte in px
    pub fn versatz(&self) -> f32 {
        match &self.wechsel {
            Some(Wechsel { art: WechselArt::Inhalt(r), .. }) => f32::from(*r) * 18.0 * (1.0 - self.inhalt_sichtbar()),
            _ => 0.0,
        }
    }

    fn lage(&self) -> (Page, View, NaiveDate, NaiveDate, bool) {
        (self.page, self.view, self.anchor, self.popup_month, self.popup_agenda)
    }

    /// Verarbeitet eine Nachricht und stösst bei einem sichtbaren Wechsel die kurze Bewegung an.
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        let (vorher, dialog, wahl, neu) = (self.lage(), self.overlay.is_some(), self.picker.map(|p| p.feld), self.neu);
        let t = self.handle(msg);
        if self.overlay.is_none() {
            self.picker = None;
        }
        if self.overlay.is_some() || self.lage() != vorher {
            self.neu = None;
        }
        if self.animationen && !self.freeze_now {
            let jetzt = self.lage();
            if self.overlay.is_some() && !dialog {
                self.wechsel = Some(Wechsel { art: WechselArt::Dialog, seit: Instant::now() });
            } else if (self.picker.is_some() && self.picker.map(|p| p.feld) != wahl) || (self.neu.is_some() && self.neu != neu) {
                self.wechsel = Some(Wechsel { art: WechselArt::Auswahl, seit: Instant::now() });
            } else if jetzt != vorher {
                let (alt, neu) = ((vorher.2, vorher.3), (jetzt.2, jetzt.3));
                let r = if (vorher.0, vorher.1, vorher.4) != (jetzt.0, jetzt.1, jetzt.4) { 0 } else if neu > alt { 1 } else { -1 };
                self.wechsel = Some(Wechsel { art: WechselArt::Inhalt(r), seit: Instant::now() });
            }
        }
        if self.overlay.is_some() && !dialog { Task::batch([t, self.focus_title()]) } else { t }
    }

    /// Neuer Eintrag: gleich lostippen können
    fn focus_title(&self) -> Task<Message> {
        match &self.overlay {
            Some(Overlay::Event(f)) if f.title.is_empty() => iced::widget::operation::focus("editor-titel"),
            Some(Overlay::Task(f)) if f.title.is_empty() => iced::widget::operation::focus("aufgabe-titel"),
            _ => Task::none(),
        }
    }

    // -------------------------------------------------------------- Öffnen

    pub fn open_detail(&mut self, item_id: &str, rid: Option<IcalTime>) {
        let tz = self.tz();
        let Ok(it) = self.store.item(item_id) else { return };
        if it.kind == ItemKind::Task {
            self.open_task(item_id);
            return;
        }
        let data = match edit::event_for_occurrence(&self.store, item_id, rid.as_ref()) {
            Ok(d) => d,
            Err(e) => {
                self.toast(tf!(EventUnreadable, e), false);
                return;
            }
        };
        let readonly = self.store.calendar(&it.calendar_id).map(|c| c.readonly).unwrap_or(false);
        let master_rule = it.event().and_then(|e| e.rrule).is_some();
        let recurring = rid.is_some() || master_rule;
        self.overlay = Some(Overlay::Detail(Box::new(Detail {
            item_id: item_id.to_string(),
            recurrence_id: rid.or_else(|| data.recurrence_id.clone()),
            recurring,
            calendar_id: it.calendar_id.clone(),
            readonly,
            start: data.start.to_utc(&tz),
            end: data.end.to_utc(&tz),
            data,
        })));
    }

    pub fn open_task(&mut self, item_id: &str) {
        let tz = self.tz();
        let Ok(it) = self.store.item(item_id) else { return };
        let Some(t) = it.task() else { return };
        self.overlay = Some(Overlay::Task(Box::new(TaskForm::from_data(t, Some(item_id.to_string()), it.calendar_id.clone(), &tz))));
    }

    fn default_event_calendar(&self) -> Option<String> {
        let w = self.data.writable_event_calendars();
        if let Some(id) = &self.settings.kalender.standardkalender
            && w.iter().any(|c| &c.id == id) {
                return Some(id.clone());
            }
        w.first().map(|c| c.id.clone())
    }

    fn default_task_list(&self) -> Option<String> {
        let w = self.data.writable_task_lists();
        if let Some(id) = &self.task_list
            && w.iter().any(|c| &c.id == id) {
                return Some(id.clone());
            }
        if let Some(id) = &self.settings.kalender.standardliste
            && w.iter().any(|c| &c.id == id) {
                return Some(id.clone());
            }
        w.first().map(|c| c.id.clone())
    }

    pub fn new_event(&mut self, at: Option<NaiveDateTime>, all_day: bool) {
        let tz = self.tz();
        let Some(cal) = self.default_event_calendar() else {
            self.toast(Tx::NoWritableCal.s(), false);
            self.page = Page::Konten;
            return;
        };
        let start = at.unwrap_or_else(|| {
            let h = (self.now.hour() + 1).min(23);
            let day = if self.anchor == self.today() || self.view == View::Aufgaben { self.today() } else { self.anchor };
            day.and_time(NaiveTime::from_hms_opt(h, 0, 0).unwrap_or_default())
        });
        let dur = Duration::minutes(self.settings.kalender.standarddauer_min);
        let zone = self.settings.timezone();
        let mut d = if all_day {
            EventData::new("", IcalTime::Date(start.date()), IcalTime::Date(start.date() + Duration::days(1)))
        } else {
            EventData::new("", IcalTime::Zoned(start, zone.name().to_string()), IcalTime::Zoned(start + dur, zone.name().to_string()))
        };
        if all_day {
            d.transparent = true;
        }
        if let Some(m) = self.settings.erinnerungen.standard_termin_min.filter(|_| !all_day) {
            d.alarms.push(mk_core::model::Alarm::before_minutes(m));
        }
        let mut f = EventForm::from_data(d, None, cal, &tz);
        f.tz = zone.name().to_string();
        self.overlay = Some(Overlay::Event(Box::new(f)));
    }

    /// Neue Aufgabe, fällig an diesem Tag
    pub fn new_task_at(&mut self, d: NaiveDate, zeit: Option<NaiveTime>) {
        self.new_task(None);
        let due = zeit.map_or(IcalTime::Date(d), |z| IcalTime::Zoned(d.and_time(z), self.settings.timezone().name().to_string()));
        let tz = self.tz();
        if let Some(Overlay::Task(f)) = &mut self.overlay {
            let mut t = TaskData::new("");
            t.due = Some(due);
            **f = TaskForm::from_data(t, None, f.list_id.clone(), &tz);
        }
    }

    pub fn new_task(&mut self, parent: Option<String>) {
        let tz = self.tz();
        let Some(list) = self.default_task_list() else {
            self.toast(Tx::NoTaskListAcc.s(), false);
            self.page = Page::Konten;
            return;
        };
        let mut t = TaskData::new("");
        t.parent = parent;
        self.overlay = Some(Overlay::Task(Box::new(TaskForm::from_data(t, None, list, &tz))));
    }

    // -------------------------------------------------------------- Speichern

    fn exec_pending(&mut self, p: Pending, scope: Scope) -> Task<Message> {
        let res = match p {
            Pending::Save { item_id, rid, data, move_to, regel: _ } => {
                let id = item_id.clone();
                self.op(Tx::EventChanged.s(), vec![item_id.clone()], |s| {
                    edit::update_event(s, &id, rid.as_ref(), &data, scope)?;
                    let mut out = Vec::new();
                    if let Some(target) = &move_to {
                        out.push(s.move_item(&id, target)?.id);
                    }
                    Ok(out)
                })
                .map(|_| Tx::Saved.s())
            }
            Pending::Delete { item_id, rid } => {
                let id = item_id.clone();
                self.op(Tx::EventDeleted.s(), vec![item_id], |s| edit::delete_event(s, &id, rid.as_ref(), scope).map(|_| Vec::new()))
                    .map(|_| Tx::Deleted.s())
            }
            Pending::Move { item_id, rid, start } => {
                let id = item_id.clone();
                self.op(Tx::EventMoved.s(), vec![item_id], |s| edit::move_event(s, &id, rid.as_ref(), start, scope).map(|_| Vec::new()))
                    .map(|_| Tx::Moved.s())
            }
            Pending::Resize { item_id, rid, end } => {
                let id = item_id.clone();
                self.op(Tx::DurationChanged.s(), vec![item_id], |s| edit::resize_event(s, &id, rid.as_ref(), end, scope).map(|_| Vec::new()))
                    .map(|_| Tx::DurationChanged.s())
            }
        };
        match res {
            Ok(msg) => {
                self.overlay = None;
                self.toast(msg, true);
                self.after_change()
            }
            Err(e) => {
                match &mut self.overlay {
                    Some(Overlay::Event(f)) => f.error = Some(e),
                    _ => self.toast(e, false),
                }
                Task::none()
            }
        }
    }

    fn save_event(&mut self) -> Task<Message> {
        let tz = self.tz();
        let Some(Overlay::Event(form)) = &mut self.overlay else { return Task::none() };
        let mut data = match form.build(&tz) {
            Ok(d) => d,
            Err(e) => {
                form.error = Some(e);
                return Task::none();
            }
        };
        let regel = form.regel_neu();
        if form.target.as_ref().is_some_and(|t| t.recurring) {
            // Unverändert: genau die Regel der Serie, auch wenn das Formular sie anders schriebe. Leer: Die Serie soll keine mehr sein
            data.rrule = if regel { Some(data.rrule.take().unwrap_or_default()) } else { form.base.rrule.clone() };
        }
        let cal = form.calendar_id.clone();
        match form.target.clone() {
            None => {
                let d = data.clone();
                match self.op(Tx::EventCreated.s(), vec![], |s| edit::create_event(s, &cal, &d).map(|it| vec![it.id])) {
                    Ok(_) => {
                        self.overlay = None;
                        self.anchor = data.start.date(&tz);
                        self.mini_month = fmt::first_of_month(self.anchor);
                        self.toast(Tx::EventCreated.s(), true);
                        self.after_change()
                    }
                    Err(e) => {
                        if let Some(Overlay::Event(f)) = &mut self.overlay {
                            f.error = Some(e);
                        }
                        Task::none()
                    }
                }
            }
            Some(t) => {
                let move_to = (t.calendar_id != cal).then_some(cal);
                let pending = Pending::Save { item_id: t.item_id.clone(), rid: t.recurrence_id.clone(), data: Box::new(data), move_to, regel };
                if t.recurring {
                    self.overlay = Some(Overlay::Scope(pending));
                    Task::none()
                } else {
                    self.exec_pending(pending, Scope::All)
                }
            }
        }
    }

    fn save_task(&mut self) -> Task<Message> {
        let tz = self.tz();
        let Some(Overlay::Task(form)) = &mut self.overlay else { return Task::none() };
        let data = match form.build(&tz) {
            Ok(d) => d,
            Err(e) => {
                form.error = Some(e);
                return Task::none();
            }
        };
        let list = form.list_id.clone();
        let item = form.item_id.clone();
        let res = match item {
            None => self.op(Tx::TaskCreated.s(), vec![], |s| edit::create_task(s, &list, &data).map(|it| vec![it.id])),
            Some(id) => {
                let i2 = id.clone();
                self.op(Tx::TaskChanged.s(), vec![id], |s| {
                    edit::update_task(s, &i2, &data)?;
                    let it = s.item(&i2)?;
                    if it.calendar_id != list { Ok(vec![s.move_item(&i2, &list)?.id]) } else { Ok(vec![]) }
                })
            }
        };
        match res {
            Ok(_) => {
                self.overlay = None;
                self.toast(Tx::TaskSaved.s(), true);
                self.after_change()
            }
            Err(e) => {
                if let Some(Overlay::Task(f)) = &mut self.overlay {
                    f.error = Some(e);
                }
                Task::none()
            }
        }
    }

    fn update_conflicts(&mut self) {
        let tz = self.tz();
        let store = self.store.clone();
        let Some(Overlay::Event(f)) = &mut self.overlay else { return };
        f.warning = None;
        if f.all_day || !f.busy {
            return;
        }
        let (Some(s), Some(e)) = (f.parsed_start(), f.parsed_end()) else { return };
        let ztz = f.tz(&tz);
        let (s, e) = (mk_core::ical::local_to_utc(&ztz, s), mk_core::ical::local_to_utc(&ztz, e));
        if e <= s {
            return;
        }
        let ignore = f.target.as_ref().map(|t| t.item_id.clone());
        if let Ok(c) = edit::conflicts(&store, s, e, ignore.as_deref())
            && !c.is_empty() {
                let names: Vec<String> = c.iter().take(3).map(|o| mk_core::i18n::zitat(&o.summary)).collect();
                f.warning = Some(tf!(OverlapsWith, names.join(", ")));
            }
    }

    // -------------------------------------------------------------- Navigation

    fn step(&mut self, dir: i64) {
        self.anchor = match self.view {
            View::Woche | View::Raster => self.anchor + Duration::days(7 * dir),
            View::Tag => self.anchor + Duration::days(dir),
            View::Agenda => self.anchor + Duration::days(14 * dir),
            View::Monat => fmt::add_months(self.anchor, dir as i32),
            View::Aufgaben => self.anchor,
        };
        self.mini_month = fmt::first_of_month(self.anchor);
    }

    fn with_main(&mut self, f: impl FnOnce(&mut App)) -> Task<Message> {
        let t = self.open_main();
        f(self);
        t
    }

    // -------------------------------------------------------------- update

    fn handle(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Noop => Task::none(),
            // F5 oder Rechtsklick: gespeicherte Termine neu lesen und mit den Konten abgleichen
            Message::Refresh => {
                if self.animationen && !self.freeze_now && self.overlay.is_none() {
                    self.wechsel = Some(Wechsel { art: WechselArt::Inhalt(0), seit: Instant::now() });
                }
                self.after_change()
            }
            Message::Frame => {
                if self.wechsel.is_some_and(|w| w.seit.elapsed() >= self.dauer()) {
                    self.wechsel = None;
                }
                Task::none()
            }
            Message::Picker(p) => {
                self.picker = p;
                Task::none()
            }
            Message::Pick(feld, wert) => self.pick(feld, wert),
            Message::ListeZu => {
                self.liste_zu = true;
                Task::none()
            }
            Message::Tick => {
                if !self.freeze_now {
                    self.now = Utc::now().with_timezone(&self.tz());
                }
                if let Some(t) = &self.toast
                    && Instant::now() > t.until {
                        self.toast = None;
                    }
                if !self.inline_io {
                    self.read_desktop(false);
                }
                if !self.loading && self.store.data_version() != self.data.version {
                    return self.reload();
                }
                self.ensure_range()
            }
            Message::Loaded(d) => {
                self.loading = false;
                self.data = *d;
                self.geladen = true;
                if let Some(e) = &self.data.error {
                    tracing::warn!("{e}");
                }
                let r = self.request();
                let mut t = vec![if !self.data.covers(r.from, r.to) || self.data.tz != Some(self.tz()) { self.reload() } else { Task::none() }];
                for r in std::mem::take(&mut self.wartend) {
                    t.push(self.remote(r));
                }
                Task::batch(t)
            }
            Message::WindowOpened(_) => Task::none(),
            Message::WindowEvent(id, ev) => match ev {
                window::Event::Opened { size, .. } if Some(id) == self.main => {
                    self.main_size = size;
                    Task::none()
                }
                window::Event::Resized(s) if Some(id) == self.main => {
                    self.main_size = s;
                    Task::none()
                }
                window::Event::Focused if Some(id) == self.main => {
                    self.main_focused = true;
                    self.focus_title()
                }
                window::Event::Unfocused if Some(id) == self.main => {
                    self.main_focused = false;
                    Task::none()
                }
                window::Event::CloseRequested => self.close_window(id),
                window::Event::Closed => {
                    if self.main == Some(id) {
                        self.main = None;
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Message::Key(id, key, mods) => self.on_key(id, key, mods),
            Message::Remote(r) => self.remote(r),
            // Das Hauptfenster hat keine eigene Übersicht; `popup.rs` fängt beide selbst ab.
            Message::TogglePopup => self.remote(Remote::TogglePopup),
            Message::ClosePopup => Task::none(),
            Message::ShowMain => self.open_main(),
            Message::SetView(v) => {
                self.view = v;
                self.page = Page::Kalender;
                let t = self.ensure_range();
                if matches!(v, View::Raster | View::Tag) {
                    return Task::batch([t, self.scroll_to_now()]);
                }
                t
            }
            Message::Prev => {
                self.step(-1);
                self.blaettern()
            }
            Message::Next => {
                self.step(1);
                self.blaettern()
            }
            Message::Today => {
                self.anchor = self.today();
                self.mini_month = fmt::first_of_month(self.anchor);
                Task::batch([self.ensure_range(), self.scroll_to_now()])
            }
            Message::GoTo(d) => {
                self.anchor = d;
                self.mini_month = fmt::first_of_month(d);
                self.page = Page::Kalender;
                if self.view == View::Aufgaben {
                    self.view = View::Woche;
                }
                self.ensure_range()
            }
            Message::GoToDay(d) => {
                self.anchor = d;
                self.mini_month = fmt::first_of_month(d);
                self.page = Page::Kalender;
                self.view = View::Tag;
                Task::batch([self.ensure_range(), self.scroll_to_now()])
            }
            Message::MiniPrev => {
                self.mini_month = fmt::add_months(self.mini_month, -1);
                self.ensure_range()
            }
            Message::MiniNext => {
                self.mini_month = fmt::add_months(self.mini_month, 1);
                self.ensure_range()
            }
            Message::PopupPrev => {
                self.popup_month = fmt::add_months(self.popup_month, -1);
                self.ensure_range()
            }
            Message::PopupNext => {
                self.popup_month = fmt::add_months(self.popup_month, 1);
                self.ensure_range()
            }
            Message::PopupToday => {
                self.popup_month = fmt::first_of_month(self.today());
                self.popup_selected = self.today();
                self.ensure_range()
            }
            Message::PopupSelect(d) => {
                self.popup_selected = d;
                if fmt::first_of_month(d) != self.popup_month && !self.popup_agenda {
                    self.popup_month = fmt::first_of_month(d);
                }
                self.ensure_range()
            }
            Message::PopupAgenda(a) => {
                self.popup_agenda = a;
                Task::none()
            }
            Message::ToggleSidebar => {
                self.settings.fenster.seitenleiste_sichtbar = !self.settings.fenster.seitenleiste_sichtbar;
                self.saved_settings.fenster.seitenleiste_sichtbar = self.settings.fenster.seitenleiste_sichtbar;
                self.persist_saved();
                Task::none()
            }
            Message::ToggleCalendar(id, visible) => {
                let res = self.store.calendar(&id).and_then(|mut c| {
                    c.visible = visible;
                    self.store.update_calendar(&c)
                });
                if let Err(e) = res {
                    self.toast(tf!(CalChangeFail, e), false);
                }
                if let Some(c) = self.data.calendars.iter_mut().find(|c| c.id == id) {
                    c.visible = visible;
                }
                self.reload()
            }
            Message::SelectList(l) => {
                self.task_list = l;
                self.view = View::Aufgaben;
                self.page = Page::Kalender;
                Task::none()
            }
            Message::OpenDetail(id, rid) => self.with_main(|a| {
                a.page = Page::Kalender;
                a.open_detail(&id, rid);
            }),
            Message::OpenTask(id) => self.with_main(|a| a.open_task(&id)),
            Message::CloseOverlay => {
                self.overlay = None;
                Task::none()
            }
            Message::ToggleTask(id, done) => {
                let i2 = id.clone();
                match self.op(if done { Tx::TaskDone.s() } else { Tx::TaskReopened.s() }, vec![id], |s| {
                    edit::set_task_done(s, &i2, done).map(|_| vec![])
                }) {
                    Ok(_) => {
                        self.toast(if done { Tx::Done.s() } else { Tx::Reopened.s() }, true);
                        self.after_change()
                    }
                    Err(e) => {
                        self.toast(e, false);
                        Task::none()
                    }
                }
            }
            Message::NewEvent(at, all_day) => self.with_main(|a| {
                a.page = Page::Kalender;
                a.new_event(at, all_day);
                a.update_conflicts();
            }),
            Message::NewTask(parent) => self.with_main(|a| a.new_task(parent)),
            Message::NewTaskAt(d, zeit) => self.with_main(|a| a.new_task_at(d, zeit)),
            Message::Neu(n) => {
                self.neu = Some(n);
                Task::none()
            }
            Message::NeuZu => {
                self.neu = None;
                Task::none()
            }
            Message::EditDetail => {
                let tz = self.tz();
                if let Some(Overlay::Detail(d)) = self.overlay.take() {
                    if d.readonly {
                        self.toast(Tx::CalReadonly.s(), false);
                        self.overlay = Some(Overlay::Detail(d));
                        return Task::none();
                    }
                    let target = EventRef {
                        item_id: d.item_id.clone(),
                        recurrence_id: d.recurrence_id.clone(),
                        recurring: d.recurring,
                        calendar_id: d.calendar_id.clone(),
                    };
                    // Ein einzelnes Vorkommen trägt die Regel nicht selbst; im Formular soll sie stehen
                    let mut data = d.data;
                    if d.recurring && data.rrule.is_none() {
                        data.rrule = self.store.item(&d.item_id).ok().and_then(|i| i.event()).and_then(|e| e.rrule);
                    }
                    self.overlay = Some(Overlay::Event(Box::new(EventForm::from_data(data, Some(target), d.calendar_id, &tz))));
                    self.update_conflicts();
                }
                Task::none()
            }
            Message::DeleteDetail => {
                if let Some(Overlay::Detail(d)) = self.overlay.take() {
                    if d.readonly {
                        self.toast(Tx::CalReadonly.s(), false);
                        self.overlay = Some(Overlay::Detail(d));
                        return Task::none();
                    }
                    let p = Pending::Delete { item_id: d.item_id.clone(), rid: d.recurrence_id.clone() };
                    if d.recurring {
                        self.overlay = Some(Overlay::Scope(p));
                        return Task::none();
                    }
                    return self.exec_pending(p, Scope::All);
                }
                Task::none()
            }
            Message::DuplicateDetail => {
                let Some(Overlay::Detail(d)) = &self.overlay else { return Task::none() };
                let id = d.item_id.clone();
                match self.op(Tx::EventDuplicated.s(), vec![], |s| edit::duplicate(s, &id).map(|it| vec![it.id])) {
                    Ok(ids) => {
                        self.toast(Tx::CopyCreated.s(), true);
                        if let Some(n) = ids.first() {
                            self.open_detail(n, None);
                        }
                        self.after_change()
                    }
                    Err(e) => {
                        self.toast(e, false);
                        Task::none()
                    }
                }
            }
            Message::ExportDetail => {
                let Some(Overlay::Detail(d)) = &self.overlay else { return Task::none() };
                match self.store.item(&d.item_id) {
                    Ok(it) => {
                        let name = sysinfo::file_name(&d.data.summary, "termin");
                        match mk_core::paths::write_unique(&self.export_dir(), &name, "ics", it.ics.as_bytes()) {
                            Ok(path) => self.toast(tf!(ExportedTo, path.display()), false),
                            Err(e) => self.toast(tf!(ExportFail, e), false),
                        }
                    }
                    Err(e) => self.toast(tf!(ExportFail, e), false),
                }
                Task::none()
            }
            Message::OpenLink(url) => {
                if fmt::safe_link(&url) && !self.inline_io {
                    sysinfo::open_url(&url);
                }
                Task::none()
            }
            Message::OpenMap(place) => {
                let q: String = place
                    .bytes()
                    .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
                    .collect();
                if !self.inline_io {
                    sysinfo::open_url(&format!("https://www.openstreetmap.org/search?query={q}"));
                }
                Task::none()
            }
            Message::DeleteTask(id) => {
                let mut ids = vec![id.clone()];
                if let Some(t) = self.data.task(&id) {
                    let uid = t.data.uid.clone();
                    ids.extend(self.data.tasks.iter().filter(|c| c.data.parent.as_deref() == Some(&uid)).map(|c| c.item_id.clone()));
                }
                let i2 = id.clone();
                match self.op(Tx::TaskDeleted.s(), ids, |s| edit::delete_task(s, &i2).map(|_| vec![])) {
                    Ok(_) => {
                        self.overlay = None;
                        self.toast(Tx::Deleted.s(), true);
                        self.after_change()
                    }
                    Err(e) => {
                        self.toast(e, false);
                        Task::none()
                    }
                }
            }
            Message::Ev(m) => {
                self.ev(m);
                Task::none()
            }
            Message::Tk(m) => {
                self.tk(m);
                Task::none()
            }
            Message::SaveEvent => self.save_event(),
            Message::SaveTask => self.save_task(),
            Message::ScopeChosen(scope) => match self.overlay.take() {
                Some(Overlay::Scope(p)) => self.exec_pending(p, scope),
                other => {
                    self.overlay = other;
                    Task::none()
                }
            },
            Message::Confirmed => match self.overlay.take() {
                Some(Overlay::Confirm { action: ConfirmAction::RemoveAccount(id), .. }) => {
                    self.status = Some(Tx::AccountRemoving.s().into());
                    self.dbus(Tx::AccountRemoved.s(), "RemoveAccount", (id,))
                }
                Some(Overlay::Confirm { action: ConfirmAction::OverwriteExport { calendar, path }, .. }) => {
                    let res = self.store.export_calendar(&calendar).and_then(|t| mk_core::paths::write_private(&path, t.as_bytes()));
                    self.export_done(res.map(|_| path));
                    Task::none()
                }
                other => {
                    self.overlay = other;
                    Task::none()
                }
            },
            Message::Undo => self.apply_undo(false),
            Message::Redo => self.apply_undo(true),
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
            Message::SearchChanged(s) => {
                self.search = s;
                if self.search.trim().chars().count() >= 2 {
                    self.run_search();
                } else if self.search.trim().is_empty() && self.page == Page::Suche {
                    self.page = Page::Kalender;
                }
                Task::none()
            }
            Message::SearchSubmit => {
                self.run_search();
                Task::none()
            }
            Message::SearchClose => {
                self.search.clear();
                self.search_results.clear();
                self.page = Page::Kalender;
                Task::none()
            }
            Message::QuickTaskChanged(s) => {
                self.quick_task = s;
                Task::none()
            }
            Message::QuickTaskSubmit => {
                let title = self.quick_task.trim().to_string();
                if title.is_empty() {
                    return Task::none();
                }
                let Some(list) = self.default_task_list() else {
                    self.toast(Tx::NoTaskList.s(), false);
                    return Task::none();
                };
                let data = TaskData::new(&title);
                match self.op(Tx::TaskCreated.s(), vec![], |s| edit::create_task(s, &list, &data).map(|it| vec![it.id])) {
                    Ok(_) => {
                        self.quick_task.clear();
                        self.toast(Tx::TaskCreated.s(), true);
                        self.after_change()
                    }
                    Err(e) => {
                        self.toast(e, false);
                        Task::none()
                    }
                }
            }
            Message::SortTasks(s) => {
                self.task_sort = s;
                Task::none()
            }
            Message::ShowDone(b) => {
                self.show_done = b;
                Task::none()
            }
            Message::DragStart(id, rid, recurring, resize, start, end) => {
                self.drag = Some(Drag { item_id: id, rid, recurring, resize, start, end, grab: None, target: None, moved: false });
                Task::none()
            }
            Message::DragMove(day, y) => {
                let hh = self.settings.fenster.stundenhoehe;
                if let Some(d) = &mut self.drag {
                    let anchor = if d.resize { d.end } else { d.start };
                    let top = (anchor.hour() as f32 * 60.0 + anchor.minute() as f32) / 60.0 * hh;
                    if d.grab.is_none() {
                        d.grab = Some(y - top);
                    }
                    let y0 = y - d.grab.unwrap_or(0.0);
                    let mins = (((y0 / hh * 60.0) / 15.0).round() as i64 * 15).clamp(0, 24 * 60 - 15);
                    let target = Some((day, mins));
                    if d.target.is_some() && target != d.target {
                        d.moved = true;
                    }
                    d.target = target;
                }
                Task::none()
            }
            Message::DragEnd => {
                let Some(d) = self.drag.take() else { return Task::none() };
                if !d.moved {
                    self.open_detail(&d.item_id, d.rid.clone());
                    return Task::none();
                }
                let Some((day, mins)) = d.target else { return Task::none() };
                let tz = self.tz();
                let at = day.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(mins);
                let p = if d.resize {
                    let end = at.max(d.start + Duration::minutes(15));
                    if end == d.end {
                        return Task::none();
                    }
                    Pending::Resize { item_id: d.item_id, rid: d.rid, end: IcalTime::Zoned(end, tz.name().to_string()) }
                } else {
                    if at == d.start {
                        return Task::none();
                    }
                    Pending::Move { item_id: d.item_id, rid: d.rid, start: IcalTime::Zoned(at, tz.name().to_string()) }
                };
                if d.recurring {
                    self.overlay = Some(Overlay::Scope(p));
                    Task::none()
                } else {
                    self.exec_pending(p, Scope::All)
                }
            }
            Message::OpenPage(p) => {
                if self.page != p {
                    // Meldungen gehören zu der Seite, auf der sie entstanden sind
                    self.status = None;
                }
                self.page = p;
                self.overlay = None;
                if p == Page::Konten {
                    return self.load_status();
                }
                Task::none()
            }
            Message::Set(m) => {
                let region = self.settings.kalender.feiertage.clone();
                let tasks = self.settings.kalender.aufgaben_im_kalender;
                self.set(m);
                if self.apply_timezone() || region != self.settings.kalender.feiertage || tasks != self.settings.kalender.aufgaben_im_kalender {
                    return self.reload();
                }
                Task::none()
            }
            Message::SaveSettings => {
                self.settings = self.settings.clone().sanitized();
                self.apply_timezone();
                self.saved_settings = self.settings.clone();
                self.persist_saved();
                self.toast(Tx::SettingsSaved.s(), false);
                self.reload()
            }
            Message::RevertSettings => {
                self.settings = self.saved_settings.clone();
                self.apply_timezone();
                self.font = sysinfo::font_for(&self.settings.darstellung.schriftart);
                self.reload()
            }
            Message::DefaultSettings => {
                self.settings = Settings::default();
                self.apply_timezone();
                self.font = sysinfo::font_for("");
                self.reload()
            }
            Message::About => { herkunft::zeigen("suicalendar"); Task::none() }
            Message::TestNotification => self.dbus(Tx::TestSent.s(), "TestNotification", ()),
            Message::Acc(m) => self.acc(m),
            Message::DbusDone(ctx, res) => {
                self.acc.busy = false;
                match res {
                    Ok(v) => {
                        self.status = Some(if v.starts_with("https://") {
                            tf!(FinishInBrowser, ctx)
                        } else {
                            ctx
                        });
                    }
                    Err(e) => self.status = Some(tf!(ErrorE, e)),
                }
                self.reload()
            }
            Message::PickedFile(p) => {
                match p {
                    Ok(Some(p)) => self.acc.io_path = p,
                    Ok(None) => {}
                    Err(e) => self.status = Some(e),
                }
                Task::none()
            }
        }
    }

    fn remote(&mut self, r: Remote) -> Task<Message> {
        // Beim Start kommt der Befehl oft vor den Daten an: Fenster schon zeigen, Befehl nachholen.
        if !self.geladen && !self.inline_io {
            self.wartend.push(r);
            return self.open_main();
        }
        // Angefangene Eingaben nie durch einen Befehl von aussen verwerfen
        if matches!(self.overlay, Some(Overlay::Event(_) | Overlay::Task(_))) && !dbus::is_popup(&r) && r != Remote::ShowMain {
            self.toast(Tx::EditorOpen.s(), false);
            return self.open_main();
        }
        match r {
            Remote::TogglePopup | Remote::TogglePopupAbove(_) | Remote::ShowPopup(_) | Remote::HidePopup => {
                if self.inline_io {
                    return Task::none();
                }
                Task::perform(async move { dbus::forward_to_popup(&[r]).await }, |_| Message::Noop)
            }
            Remote::ShowMain => self.open_main(),
            Remote::ShowItem(id) => {
                let t = self.open_main();
                self.page = Page::Kalender;
                if let Ok(it) = self.store.item(&id)
                    && let Some(e) = it.event() {
                        self.anchor = e.start.date(&self.tz());
                        self.mini_month = fmt::first_of_month(self.anchor);
                    }
                self.open_detail(&id, None);
                Task::batch([t, self.ensure_range()])
            }
            Remote::ShowOccurrence(id, start) => {
                let tz = self.tz();
                let start = start.trim();
                let tag = NaiveDate::parse_from_str(start, "%Y-%m-%d").ok();
                let zeit = DateTime::parse_from_rfc3339(start).ok().map(|d| d.to_utc());
                let Some(d) = tag.or_else(|| zeit.map(|z| z.with_timezone(&tz).date_naive())) else {
                    return self.remote(Remote::ShowItem(id));
                };
                let von = mk_core::ical::local_to_utc(&tz, d.and_time(NaiveTime::MIN));
                let rid = self
                    .store
                    .occurrences(von - Duration::days(1), von + Duration::days(2), true)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|o| o.item_id == id && if tag.is_some() { o.start.date(&tz) == d } else { Some(o.start_utc) == zeit })
                    .and_then(|o| o.recurrence_id);
                let t = self.open_main();
                self.page = Page::Kalender;
                self.anchor = d;
                self.mini_month = fmt::first_of_month(d);
                self.open_detail(&id, rid);
                Task::batch([t, self.ensure_range()])
            }
            Remote::NewEventAt(s) => {
                let s = s.trim();
                let at = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
                    .ok()
                    .or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(9, 0, 0)));
                if let Some(a) = at {
                    self.anchor = a.date();
                    self.mini_month = fmt::first_of_month(self.anchor);
                }
                self.handle(Message::NewEvent(at, false))
            }
            Remote::NewTask => self.handle(Message::NewTask(None)),
            Remote::NewTaskAt(s) => {
                let s = s.trim();
                let zeit = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok();
                match zeit.map(|z| z.date()).or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()) {
                    Some(d) => self.handle(Message::NewTaskAt(d, zeit.map(|z| z.time()))),
                    None => self.handle(Message::NewTask(None)),
                }
            }
            Remote::ShowDate(s) => {
                if let Ok(d) = NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d") {
                    self.anchor = d;
                    self.mini_month = fmt::first_of_month(d);
                    self.page = Page::Kalender;
                }
                Task::batch([self.open_main(), self.ensure_range()])
            }
            Remote::NewEvent => self.update(Message::NewEvent(None, false)),
            Remote::Settings => self.with_main(|a| {
                a.page = Page::Einstellungen;
                a.overlay = None;
            }),
            Remote::OpenUri(uri) => {
                let u = uri.trim().to_string();
                let lower = u.to_ascii_lowercase();
                self.with_main(|a| {
                    a.page = Page::Konten;
                    a.overlay = None;
                    if lower.starts_with("webcal://") || lower.starts_with("webcals://") {
                        a.acc.webcal_url = u.clone();
                        a.status = Some(Tx::CheckSubscription.s().into());
                    } else {
                        a.acc.io_path = sysinfo::path_from_uri(&u);
                        if a.acc.io_calendar.is_none() {
                            a.acc.io_calendar = a.default_event_calendar();
                        }
                        a.status = Some(Tx::ChooseTarget.s().into());
                    }
                })
            }
        }
    }

    /// Stunde, bei der Tag und Stundenraster beginnen: heute die aktuelle, sonst der früheste Termin, spätestens acht Uhr
    pub fn erste_stunde(&self) -> f32 {
        let (von, tage) = match self.view {
            View::Tag => (self.anchor, 1),
            _ => (fmt::week_start(self.anchor, self.settings.kalender.wochenbeginn), 7),
        };
        let heute = self.today();
        if heute >= von && heute < von + Duration::days(tage) {
            return (self.now.hour() as f32 - 1.5).max(0.0);
        }
        let tz = self.tz();
        (0..tage)
            .flat_map(|i| self.data.day(von + Duration::days(i)).into_iter().map(move |o| (von + Duration::days(i), o)))
            .filter(|(_, o)| !o.all_day)
            .map(|(d, o)| {
                let t = o.start_utc.with_timezone(&tz);
                if t.date_naive() < d { 0.0 } else { t.hour() as f32 }
            })
            .fold(8.0, f32::min)
            - 0.5
    }

    fn scroll_to_now(&mut self) -> Task<Message> {
        let hh = self.settings.fenster.stundenhoehe;
        let y = self.erste_stunde().max(0.0) * hh;
        iced::widget::operation::scroll_to(RASTER_SCROLL, iced::widget::scrollable::AbsoluteOffset { x: None, y: Some(y) })
    }

    fn run_search(&mut self) {
        let q = self.search.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.search_results = self.store.search(&q, 100).unwrap_or_default();
        self.page = Page::Suche;
    }

    fn persist_saved(&mut self) {
        if let Some(p) = &self.settings_path
            && let Err(e) = self.saved_settings.save_to(p) {
                self.toast(tf!(SettingsNotSaved, e), false);
            }
    }

    fn on_key(&mut self, id: window::Id, key: Key, mods: Modifiers) -> Task<Message> {
        if Some(id) != self.main {
            return Task::none();
        }
        self.main_key(key, mods)
    }

    /// Tastenkürzel im Hauptfenster.
    pub fn main_key(&mut self, key: Key, mods: Modifiers) -> Task<Message> {
        if mods.command() {
            if let Key::Character(c) = &key {
                return match c.to_lowercase().as_str() {
                    "z" if mods.shift() => self.update(Message::Redo),
                    "z" => self.update(Message::Undo),
                    "y" => self.update(Message::Redo),
                    "f" => iced::widget::operation::focus(SEARCH_INPUT),
                    "n" => self.update(Message::NewEvent(None, false)),
                    _ => Task::none(),
                };
            }
            return Task::none();
        }
        if let (Key::Named(Named::Enter), Some(n)) = (&key, self.neu) {
            return self.update(n.termin());
        }
        if let Key::Named(Named::Escape) = key {
            if std::mem::take(&mut self.liste_zu) {
                return Task::none();
            }
            if self.neu.is_some() {
                self.neu = None;
            } else if self.picker.is_some() {
                self.picker = None;
            } else if self.overlay.is_some() {
                self.overlay = None;
            } else if self.drag.is_some() {
                self.drag = None;
            } else if self.page != Page::Kalender {
                self.page = Page::Kalender;
            } else if self.toast.is_some() {
                self.toast = None;
            }
            return Task::none();
        }
        if self.overlay.is_some() {
            if let (Key::Named(Named::Delete), Some(Overlay::Detail(_))) = (&key, &self.overlay) {
                return self.update(Message::DeleteDetail);
            }
            return Task::none();
        }
        if self.page != Page::Kalender && self.page != Page::Suche {
            return Task::none();
        }
        match key {
            Key::Named(Named::ArrowLeft) => self.update(Message::Prev),
            Key::Named(Named::ArrowRight) => self.update(Message::Next),
            Key::Character(c) => match c.as_str() {
                "t" => self.update(Message::Today),
                "d" => self.update(Message::SetView(View::Tag)),
                "w" => self.update(Message::SetView(View::Woche)),
                "m" => self.update(Message::SetView(View::Monat)),
                "a" => self.update(Message::SetView(View::Agenda)),
                "r" => self.update(Message::SetView(View::Raster)),
                "u" => self.update(Message::SetView(View::Aufgaben)),
                "k" | "p" => self.update(Message::Prev),
                "j" => self.update(Message::Next),
                "n" | "c" => self.update(Message::NewEvent(None, false)),
                "/" => iced::widget::operation::focus(SEARCH_INPUT),
                _ => Task::none(),
            },
            _ => Task::none(),
        }
    }

    /// Übernimmt eine Wahl aus der Datums- oder Zeitauswahl ins Textfeld.
    fn pick(&mut self, feld: crate::auswahl::Feld, wert: crate::auswahl::Wert) -> Task<Message> {
        use crate::auswahl::{Feld, Wert};
        let bisher = match (&self.overlay, feld) {
            (Some(Overlay::Event(f)), Feld::BeginnZeit) => fmt::parse_time(&f.start_time),
            (Some(Overlay::Event(f)), Feld::EndeZeit) => fmt::parse_time(&f.end_time),
            (Some(Overlay::Task(f)), Feld::FaelligZeit) => fmt::parse_time(&f.due_time),
            _ => None,
        };
        let zeit = |h: u32, m: u32| NaiveTime::from_hms_opt(h, m, 0).map(fmt::hm).unwrap_or_default();
        let text = match wert {
            Wert::Tag(d) => fmt::date(d),
            Wert::Stunde(h) => zeit(h, bisher.map_or(0, |b| b.minute())),
            Wert::Minute(m) => zeit(bisher.map_or(9, |b| b.hour()), m),
            Wert::Leer => String::new(),
        };
        // Nach der Stunde folgt meist noch die Minute: Auswahl offen lassen
        if !matches!(wert, Wert::Stunde(_)) {
            self.picker = None;
        }
        self.handle(match feld {
            Feld::Beginn => Message::Ev(EvMsg::StartDate(text)),
            Feld::BeginnZeit => Message::Ev(EvMsg::StartTime(text)),
            Feld::Ende => Message::Ev(EvMsg::EndDate(text)),
            Feld::EndeZeit => Message::Ev(EvMsg::EndTime(text)),
            Feld::Bis => Message::Ev(EvMsg::Until(text)),
            Feld::Faellig => Message::Tk(TkMsg::DueDate(text)),
            Feld::FaelligZeit => Message::Tk(TkMsg::DueTime(text)),
            Feld::AufgabeBeginn => Message::Tk(TkMsg::StartDate(text)),
            Feld::AufgabeBis => Message::Tk(TkMsg::Until(text)),
        })
    }

    fn ev(&mut self, m: EvMsg) {
        let Some(Overlay::Event(f)) = &mut self.overlay else { return };
        let mut check = false;
        match m {
            EvMsg::Title(s) => f.title = s,
            EvMsg::Calendar(s) => f.calendar_id = s,
            EvMsg::AllDay(b) => {
                f.all_day = b;
                f.busy = !b;
                check = true;
            }
            EvMsg::StartDate(s) => {
                let old = f.parsed_start();
                f.start_date = s;
                f.shift_end_with_start(old);
                check = true;
            }
            EvMsg::StartTime(s) => {
                let old = f.parsed_start();
                f.start_time = s;
                f.shift_end_with_start(old);
                check = true;
            }
            EvMsg::EndDate(s) => {
                f.end_date = s;
                check = true;
            }
            EvMsg::EndTime(s) => {
                f.end_time = s;
                check = true;
            }
            EvMsg::Tz(s) => f.tz = s,
            EvMsg::Location(s) => f.location = s,
            EvMsg::Description(a) => f.description.perform(a),
            EvMsg::Freq(fr) => {
                f.repeat.freq = fr;
                if fr == Freq::Woechentlich && !f.repeat.weekdays.iter().any(|x| *x)
                    && let Some(s) = f.parsed_start() {
                        f.repeat.weekdays[s.weekday().num_days_from_monday() as usize] = true;
                    }
            }
            EvMsg::Interval(s) => f.repeat.interval = s,
            EvMsg::Weekday(i) => f.repeat.weekdays[i] = !f.repeat.weekdays[i],
            EvMsg::MonthMode(mm) => f.repeat.month_mode = mm,
            EvMsg::End(e) => f.repeat.end = e,
            EvMsg::Count(s) => f.repeat.count = s,
            EvMsg::Until(s) => f.repeat.until = s,
            EvMsg::AlarmAmount(i, s) => {
                if let Some(a) = f.alarms.get_mut(i) {
                    a.amount = s;
                }
            }
            EvMsg::AlarmUnit(i, u) => {
                if let Some(a) = f.alarms.get_mut(i) {
                    a.unit = u;
                }
            }
            EvMsg::AlarmAdd => f.alarms.push(AlarmForm { amount: "15".into(), unit: Unit::Minuten }),
            EvMsg::AlarmRemove(i) => {
                if i < f.alarms.len() {
                    f.alarms.remove(i);
                }
            }
            EvMsg::Busy(b) => {
                f.busy = b;
                check = true;
            }
            EvMsg::Status(s) => f.status = s,
            EvMsg::Private(b) => f.private = b,
            EvMsg::Color(c) => f.color = c,
            EvMsg::Categories(s) => f.categories = s,
            EvMsg::Url(s) => f.url = s,
        }
        f.error = None;
        if check {
            self.update_conflicts();
        }
    }

    fn tk(&mut self, m: TkMsg) {
        let Some(Overlay::Task(f)) = &mut self.overlay else { return };
        match m {
            TkMsg::Title(s) => f.title = s,
            TkMsg::List(s) => {
                if f.list_id != s {
                    f.parent = None;
                }
                f.list_id = s
            }
            TkMsg::DueDate(s) => f.due_date = s,
            TkMsg::DueTime(s) => f.due_time = s,
            TkMsg::StartDate(s) => f.start_date = s,
            TkMsg::Priority(s) => f.priority = s,
            TkMsg::Status(s) => {
                if s == "COMPLETED" {
                    f.percent = 100.0;
                }
                f.status = s
            }
            TkMsg::Percent(p) => {
                f.percent = p;
                if p >= 100.0 {
                    f.status = "COMPLETED";
                } else if p > 0.0 && f.status == "NEEDS-ACTION" {
                    f.status = "IN-PROCESS";
                }
            }
            TkMsg::Parent(p) => f.parent = p,
            TkMsg::Notes(a) => f.notes.perform(a),
            TkMsg::Freq(fr) => f.repeat.freq = fr,
            TkMsg::Interval(s) => f.repeat.interval = s,
            TkMsg::End(e) => f.repeat.end = e,
            TkMsg::Count(s) => f.repeat.count = s,
            TkMsg::Until(s) => f.repeat.until = s,
            TkMsg::AlarmAmount(i, s) => {
                if let Some(a) = f.alarms.get_mut(i) {
                    a.amount = s;
                }
            }
            TkMsg::AlarmUnit(i, u) => {
                if let Some(a) = f.alarms.get_mut(i) {
                    a.unit = u;
                }
            }
            TkMsg::AlarmAdd => f.alarms.push(AlarmForm { amount: "0".into(), unit: Unit::Minuten }),
            TkMsg::AlarmRemove(i) => {
                if i < f.alarms.len() {
                    f.alarms.remove(i);
                }
            }
            TkMsg::Categories(s) => f.categories = s,
        }
        f.error = None;
    }

    fn set(&mut self, m: SetMsg) {
        let s = &mut self.settings;
        match m {
            SetMsg::Num(k, v) => match k {
                NumKey::Schrift => s.darstellung.schriftgroesse = v.round(),
                NumKey::Ecken => s.darstellung.eckenradius = v.round(),
                NumKey::PopupBreite => s.popup.breite = v.round(),
                NumKey::PopupHoehe => s.popup.hoehe = v.round(),
                NumKey::Kachel => s.popup.kachelhoehe = v.round(),
                NumKey::Eintraege => s.popup.eintraege_pro_kachel = v.round() as usize,
                NumKey::Rand => s.popup.rand = v.round() as i32,
                NumKey::Seitenleiste => s.fenster.seitenleiste_breite = v.round(),
                NumKey::Aufgabenspalte => s.fenster.aufgabenspalte_breite = v.round(),
                NumKey::MinSpalte => s.fenster.min_spaltenbreite = v.round(),
                NumKey::Stunde => s.fenster.stundenhoehe = v.round(),
                NumKey::Datumsspalte => s.fenster.datumsspalte_breite = v.round(),
                NumKey::Karte => s.fenster.kartenbreite = v.round(),
                NumKey::Wochenbeginn => s.kalender.wochenbeginn = v as u8,
                NumKey::Arbeitsbeginn => {
                    s.kalender.arbeitsbeginn = v as u8;
                    if s.kalender.arbeitsende <= s.kalender.arbeitsbeginn {
                        s.kalender.arbeitsende = (s.kalender.arbeitsbeginn + 1).min(24);
                    }
                }
                NumKey::Arbeitsende => s.kalender.arbeitsende = (v as u8).max(s.kalender.arbeitsbeginn + 1),
                NumKey::Dauer => s.kalender.standarddauer_min = v as i64,
                NumKey::AufgabenStunde => s.erinnerungen.aufgaben_stunde = v as u8,
                NumKey::Nachholen => s.erinnerungen.nachholen_stunden = v as i64,
                NumKey::Intervall => s.sync.intervall_min = v as u64,
                NumKey::StandardErinnerung => s.erinnerungen.standard_termin_min = (v >= 0.0).then_some(v as i64),
                NumKey::GanztagsStunde => s.erinnerungen.ganztags_vortag_stunde = (v >= 0.0).then_some(v as u8),
            },
            SetMsg::Bool(k, b) => match k {
                BoolKey::Umbrechen => s.darstellung.titel_umbrechen = b,
                BoolKey::Fokusverlust => s.popup.schliessen_bei_fokusverlust = b,
                BoolKey::SeitenleisteSichtbar => s.fenster.seitenleiste_sichtbar = b,
                BoolKey::Kw => s.kalender.kalenderwochen = b,
                BoolKey::AufgabenImKalender => s.kalender.aufgaben_im_kalender = b,
                BoolKey::ErinnerungAktiv => s.erinnerungen.aktiv = b,
                BoolKey::BisBestaetigt => s.erinnerungen.bis_bestaetigt = b,
                BoolKey::Abgelehnte => s.erinnerungen.bei_abgelehnten = b,
                BoolKey::Ton => s.erinnerungen.ton = b,
            },
            SetMsg::Str(k, v) => match k {
                StrKey::Thema => {
                    s.darstellung.thema = match v.as_str() {
                        "hell" => ThemeMode::Hell,
                        "dunkel" => ThemeMode::Dunkel,
                        _ => ThemeMode::System,
                    }
                }
                StrKey::Schriftart => {
                    s.darstellung.schriftart = v;
                    self.font = sysinfo::font_for(&s.darstellung.schriftart);
                }
                StrKey::Akzent => s.darstellung.akzentfarbe = v,
                StrKey::Dichte => {
                    s.darstellung.dichte = match v.as_str() {
                        "kompakt" => mk_core::settings::Density::Kompakt,
                        "gross" => mk_core::settings::Density::Gross,
                        _ => mk_core::settings::Density::Normal,
                    }
                }
                StrKey::PopupAnsicht => {
                    s.popup.ansicht = v;
                    self.popup_agenda = s.popup.ansicht == "agenda";
                }
                StrKey::Ansicht => s.fenster.ansicht = v,
                StrKey::Standardkalender => s.kalender.standardkalender = (!v.is_empty()).then_some(v),
                StrKey::Standardliste => s.kalender.standardliste = (!v.is_empty()).then_some(v),
                StrKey::Feiertage => s.kalender.feiertage = v,
                StrKey::Zeitzone => s.kalender.zeitzone = v,
            },
            SetMsg::Workday(d) => {
                if let Some(p) = s.kalender.arbeitstage.iter().position(|x| *x == d) {
                    s.kalender.arbeitstage.remove(p);
                } else {
                    s.kalender.arbeitstage.push(d);
                    s.kalender.arbeitstage.sort();
                }
            }
        }
    }

    fn dbus<B>(&mut self, ctx: &str, method: &'static str, body: B) -> Task<Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType + Send + Sync + 'static,
    {
        let ctx = ctx.to_string();
        if self.inline_io {
            self.status = Some(tf!(TestMode, ctx));
            return Task::none();
        }
        self.acc.busy = true;
        Task::perform(dbus::call_daemon_string(method, body), move |r| Message::DbusDone(ctx.clone(), r))
    }

    fn load_status(&mut self) -> Task<Message> {
        if self.inline_io {
            return Task::none();
        }
        Task::perform(dbus::call_daemon_string(Tx::Status.s(), ()), |r| match r {
            Ok(_) => Message::Noop,
            Err(_) => Message::DbusDone(Tx::DaemonNotRunningHint.s().into(), Ok(String::new())),
        })
    }

    fn acc(&mut self, m: AccMsg) -> Task<Message> {
        match m {
            AccMsg::Field(f, v) => {
                let a = &mut self.acc;
                match f {
                    AccField::NextcloudUrl => a.nextcloud_url = v,
                    AccField::CaldavUrl => a.caldav_url = v,
                    AccField::CaldavUser => a.caldav_user = v,
                    AccField::CaldavPass => a.caldav_pass = v,
                    AccField::GoogleId => a.google_id = v,
                    AccField::GoogleSecret => a.google_secret = v,
                    AccField::WebcalUrl => a.webcal_url = v,
                    AccField::WebcalName => a.webcal_name = v,
                    AccField::LocalName => a.local_name = v,
                    AccField::LocalColor => a.local_color = v,
                    AccField::IoPath => a.io_path = v,
                }
                Task::none()
            }
            AccMsg::AddNextcloud => {
                let url = self.acc.nextcloud_url.trim().to_string();
                if !url.starts_with("https://") && !url.starts_with("http://") {
                    self.status = Some(Tx::NcUrlNeeded.s().into());
                    return Task::none();
                }
                self.dbus(Tx::NcStarted.s(), "StartNextcloudLogin", (url,))
            }
            AccMsg::AddCaldav => {
                let (u, n) = (self.acc.caldav_url.trim().to_string(), self.acc.caldav_user.trim().to_string());
                if u.is_empty() || n.is_empty() || self.acc.caldav_pass.is_empty() {
                    self.status = Some(Tx::CaldavNeeded.s().into());
                    return Task::none();
                }
                let p = std::mem::take(&mut self.acc.caldav_pass);
                self.dbus(Tx::CaldavAdded.s(), "AddCaldavAccount", (u, n, p))
            }
            AccMsg::AddGoogle => {
                let i = self.acc.google_id.trim().to_string();
                if i.is_empty() {
                    self.status = Some(Tx::GClientNeeded.s().into());
                    return Task::none();
                }
                let s = std::mem::take(&mut self.acc.google_secret);
                self.dbus(Tx::GStarted.s(), "StartGoogleLogin", (i, s.trim().to_string()))
            }
            AccMsg::AddWebcal => {
                let (u, n) = (self.acc.webcal_url.trim().to_string(), self.acc.webcal_name.trim().to_string());
                if u.is_empty() {
                    self.status = Some(Tx::SubUrlNeeded.s().into());
                    return Task::none();
                }
                self.acc.webcal_url.clear();
                self.acc.webcal_name.clear();
                self.dbus(Tx::SubAdded.s(), "AddWebcal", (u, if n.is_empty() { Tx::KindSubscription.s().to_string() } else { n }))
            }
            AccMsg::AddLocal => {
                let n = self.acc.local_name.trim().to_string();
                if n.is_empty() {
                    self.status = Some(Tx::CalNameNeeded.s().into());
                    return Task::none();
                }
                let c = mk_core::colors::normalize(&self.acc.local_color).unwrap_or_else(|| mk_core::colors::LOCAL_DEFAULT.into());
                self.acc.local_name.clear();
                self.dbus(Tx::LocalAdded.s(), "AddLocalCalendar", (n, c))
            }
            AccMsg::Remove(id) => {
                let name = self.data.accounts.iter().find(|a| a.id == id).map(crate::data::account_name).unwrap_or_default();
                self.overlay = Some(Overlay::Confirm {
                    text: tf!(AskRemoveAccount, name),
                    action: ConfirmAction::RemoveAccount(id),
                });
                Task::none()
            }
            AccMsg::SyncNow => self.dbus(Tx::SyncStarted.s(), "SyncNow", ()),
            AccMsg::IoCalendar(id) => {
                self.acc.io_calendar = Some(id);
                Task::none()
            }
            AccMsg::PickFile(save) => {
                if self.inline_io {
                    return Task::none();
                }
                Task::perform(crate::portal::datei_waehlen(save), Message::PickedFile)
            }
            AccMsg::Import => {
                let Some(cal) = self.acc.io_calendar.clone() else {
                    self.status = Some(Tx::TargetNeeded.s().into());
                    return Task::none();
                };
                let path = self.acc.io_path.trim().to_string();
                match std::fs::metadata(&path) {
                    Ok(m) if m.len() > mk_core::ical::MAX_INPUT_BYTES as u64 => {
                        self.status = Some(Tx::FileTooBig.s().into());
                        return Task::none();
                    }
                    Ok(m) if !m.is_file() => {
                        self.status = Some(Tx::IcsNeeded.s().into());
                        return Task::none();
                    }
                    Err(e) => {
                        self.status = Some(tf!(FileUnreadable, e));
                        return Task::none();
                    }
                    _ => {}
                }
                match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| self.store.import_ics(&cal, &t)) {
                    Ok((n, u, errs)) => {
                        self.status = Some(tf!(ImportDone, n, u, if errs.is_empty() { String::new() } else { tf!(ImportErrs, errs.len(), errs[0]) }));
                        self.after_change()
                    }
                    Err(e) => {
                        self.status = Some(tf!(ImportFail, e));
                        Task::none()
                    }
                }
            }
            AccMsg::Export => {
                let Some(cal) = self.acc.io_calendar.clone() else {
                    self.status = Some(Tx::CalNeeded.s().into());
                    return Task::none();
                };
                let text = match self.store.export_calendar(&cal) {
                    Ok(t) => t,
                    Err(e) => {
                        self.export_done(Err(e));
                        return Task::none();
                    }
                };
                let path = PathBuf::from(self.acc.io_path.trim());
                let res = if path.as_os_str().is_empty() {
                    let name = self.data.calendar(&cal).map(|c| c.name.clone()).unwrap_or_default();
                    mk_core::paths::write_unique(&self.export_dir(), &sysinfo::file_name(&name, "kalender"), "ics", text.as_bytes())
                } else {
                    mk_core::paths::write_new(&path, text.as_bytes()).map(|_| path.clone())
                };
                match res {
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && path.is_file() => {
                        self.overlay = Some(Overlay::Confirm {
                            text: tf!(AskOverwrite, path.display()),
                            action: ConfirmAction::OverwriteExport { calendar: cal, path },
                        });
                    }
                    res => self.export_done(res.map_err(Into::into)),
                }
                Task::none()
            }
        }
    }

    fn export_done(&mut self, res: anyhow::Result<PathBuf>) {
        let text = match res {
            Ok(p) => tf!(ExportedTo, p.display()),
            Err(e) => tf!(ExportFail, e),
        };
        // Der Knopf steht weit unten, die Zeile oben auf der Seite
        self.toast(text.clone(), false);
        self.status = Some(text);
    }

    fn export_dir(&self) -> PathBuf {
        self.export_dir.clone().unwrap_or_else(sysinfo::documents_dir)
    }

    // -------------------------------------------------------------- iced

    pub fn view(&self, _id: window::Id) -> Element<'_, Message> {
        crate::view_main::view(self)
    }

    pub fn title(&self, _id: window::Id) -> String {
        "SuiCalendar".into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let bewegung = if self.wechsel.is_some() { window::frames().map(|_| Message::Frame) } else { Subscription::none() };
        Subscription::batch([
            bewegung,
            iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::Tick),
            window::events().map(|(id, e)| Message::WindowEvent(id, e)),
            iced::event::listen_with(|ev, status, id| match (ev, status) {
                (iced::Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::Escape), modifiers, .. }), _) => {
                    Some(Message::Key(id, Key::Named(Named::Escape), modifiers))
                }
                (iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }), iced::event::Status::Ignored) => {
                    Some(Message::Key(id, key, modifiers))
                }
                _ => None,
            }),
            Subscription::run(dbus::remote_stream).map(Message::Remote),
        ])
    }
}
