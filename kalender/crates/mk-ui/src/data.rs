// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Momentaufnahme der Datenbank für die Anzeige (wird im Hintergrund geladen).

use mk_core::i18n::tf;
use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use mk_core::store::{Account, Calendar, Occurrence, Store, TaskFilter, TaskRow};

use crate::fmt;

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub accounts: Vec<Account>,
    pub calendars: Vec<Calendar>,
    pub occ: Vec<Occurrence>,
    /// Geladener Zeitraum (inklusive)
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// Tag → Indizes in `occ`
    pub by_day: BTreeMap<NaiveDate, Vec<usize>>,
    pub tasks: Vec<TaskRow>,
    pub holidays: BTreeMap<NaiveDate, Vec<&'static str>>,
    pub version: i64,
    pub error: Option<String>,
    /// Feiertagsregion, mit der geladen wurde
    pub region: String,
    /// Zeitzone, nach der auf Tage verteilt wurde
    pub tz: Option<chrono_tz::Tz>,
}

/// Was geladen werden soll.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub region: String,
    pub tasks_in_calendar: bool,
}

pub fn load(store: &Arc<Store>, req: &Request) -> Data {
    let tz = mk_core::local_tz();
    let version = store.data_version();
    let mut d = Data { from: Some(req.from), to: Some(req.to), version, tz: Some(tz), ..Data::default() };
    let res = (|| -> anyhow::Result<()> {
        d.accounts = store.accounts()?;
        let mut cals = store.calendars()?;
        cals.sort_by(|a, b| (a.account_id.as_str(), a.sort, a.name.to_lowercase()).cmp(&(b.account_id.as_str(), b.sort, b.name.to_lowercase())));
        d.calendars = cals;
        let from = mk_core::ical::local_to_utc(&tz, req.from.and_hms_opt(0, 0, 0).unwrap_or_default());
        let to = mk_core::ical::local_to_utc(&tz, (req.to + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap_or_default());
        d.occ = store.occurrences(from, to, req.tasks_in_calendar)?;
        // Erledigte Aufgaben nicht als Termin zeigen.
        d.occ.retain(|o| !(o.kind == mk_core::model::ItemKind::Task && o.done));
        d.tasks = store.tasks(TaskFilter::All)?;
        Ok(())
    })();
    if let Err(e) = res {
        d.error = Some(tf!(DataLoadFail, e));
    }
    for (i, o) in d.occ.iter().enumerate() {
        let (s, e) = fmt::occ_days(o, &tz);
        let mut day = s.max(req.from);
        let last = e.min(req.to);
        while day <= last {
            d.by_day.entry(day).or_default().push(i);
            day += Duration::days(1);
        }
    }
    for h in mk_core::holidays::between(&req.region, req.from, req.to) {
        d.holidays.entry(h.date).or_default().push(h.name);
    }
    d
}

/// Anzeigename eines Kontos; das lokale Konto heisst in jeder Sprache passend.
pub fn account_name(a: &Account) -> String {
    if a.kind == mk_core::store::AccountKind::Local { mk_core::i18n::Tx::OnThisComputer.s().into() } else { a.name.clone() }
}

impl Data {
    pub fn day(&self, d: NaiveDate) -> Vec<&Occurrence> {
        self.by_day.get(&d).map(|v| v.iter().map(|i| &self.occ[*i]).collect()).unwrap_or_default()
    }

    pub fn covers(&self, from: NaiveDate, to: NaiveDate) -> bool {
        matches!((self.from, self.to), (Some(a), Some(b)) if a <= from && b >= to)
    }

    pub fn calendar(&self, id: &str) -> Option<&Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }

    pub fn account_of(&self, cal_id: &str) -> Option<&Account> {
        let c = self.calendar(cal_id)?;
        self.accounts.iter().find(|a| a.id == c.account_id)
    }

    /// Quelle für die Anzeige: Kalendername
    pub fn source(&self, cal_id: &str) -> String {
        self.calendar(cal_id).map(|c| c.name.clone()).unwrap_or_default()
    }

    pub fn writable_event_calendars(&self) -> Vec<&Calendar> {
        let enabled: Vec<&str> = self.accounts.iter().filter(|a| a.enabled).map(|a| a.id.as_str()).collect();
        self.calendars.iter().filter(|c| c.supports_events && !c.readonly && enabled.contains(&c.account_id.as_str())).collect()
    }

    pub fn writable_task_lists(&self) -> Vec<&Calendar> {
        let enabled: Vec<&str> = self.accounts.iter().filter(|a| a.enabled).map(|a| a.id.as_str()).collect();
        self.calendars.iter().filter(|c| c.supports_tasks && !c.readonly && enabled.contains(&c.account_id.as_str())).collect()
    }

    pub fn task(&self, item_id: &str) -> Option<&TaskRow> {
        self.tasks.iter().find(|t| t.item_id == item_id)
    }
}
