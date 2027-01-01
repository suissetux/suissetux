// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Verlustfreier iCalendar-Parser und -Schreiber (RFC 5545).
//!
//! Die Daten werden als Baum aus Komponenten und Eigenschaften gehalten.
//! Unbekannte Eigenschaften und Parameter bleiben unverändert erhalten, damit
//! beim Zurückschreiben zu Nextcloud/Google/Outlook nichts verloren geht.
//!
//! Sicherheit: Eingaben gelten als nicht vertrauenswürdig. Größe, Zeilenlänge,
//! Verschachtelungstiefe und Anzahl der Komponenten sind begrenzt.

use crate::i18n::{Tx, tf};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};

/// Maximale Größe einer iCalendar-Datei (Bytes).
pub const MAX_INPUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximale Länge einer entfalteten Inhaltszeile.
pub const MAX_LINE_BYTES: usize = 256 * 1024;
/// Maximale Verschachtelungstiefe (VCALENDAR > VEVENT > VALARM ist 3).
pub const MAX_DEPTH: usize = 8;
/// Maximale Anzahl Komponenten in einer Datei.
pub const MAX_COMPONENTS: usize = 50_000;
/// Maximale Anzahl Parameter pro Eigenschaft.
pub const MAX_PARAMS: usize = 64;

#[derive(Debug, PartialEq)]
pub enum IcalError {
    TooLarge,
    LineTooLong(usize),
    BadLine(usize),
    UnexpectedEnd(usize, String),
    Unterminated(String),
    TooDeep,
    TooManyComponents,
    Empty,
    BadValue(String),
}

impl std::error::Error for IcalError {}

impl std::fmt::Display for IcalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Self::TooLarge => Tx::IcalTooBig.s().to_string(),
            Self::LineTooLong(z) => tf!(IcalLineLong, z),
            Self::BadLine(z) => tf!(IcalLineBad, z),
            Self::UnexpectedEnd(z, n) => tf!(IcalEndNoBegin, z, n),
            Self::Unterminated(n) => tf!(IcalNotClosed, n),
            Self::TooDeep => Tx::IcalTooDeep.s().to_string(),
            Self::TooManyComponents => Tx::IcalTooMany.s().to_string(),
            Self::Empty => Tx::IcalNone.s().to_string(),
            Self::BadValue(w) => tf!(IcalBadValue, w),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub params: Vec<Param>,
    /// Roher Wert, wie er in der Datei steht (Escapes NICHT aufgelöst).
    pub value: String,
}

impl Property {
    pub fn new(name: &str, value: impl Into<String>) -> Self {
        Self { name: name.to_ascii_uppercase(), params: Vec::new(), value: value.into() }
    }

    /// Eigenschaft mit Textwert; der Text wird korrekt maskiert.
    pub fn text(name: &str, text: &str) -> Self {
        Self::new(name, escape_text(text))
    }

    pub fn with_param(mut self, name: &str, value: &str) -> Self {
        self.set_param(name, value);
        self
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .and_then(|p| p.values.first())
            .map(|s| s.as_str())
    }

    pub fn set_param(&mut self, name: &str, value: &str) {
        let name_up = name.to_ascii_uppercase();
        if let Some(p) = self.params.iter_mut().find(|p| p.name == name_up) {
            p.values = vec![value.to_string()];
        } else {
            self.params.push(Param { name: name_up, values: vec![value.to_string()] });
        }
    }

    pub fn remove_param(&mut self, name: &str) {
        self.params.retain(|p| !p.name.eq_ignore_ascii_case(name));
    }

    /// Textwert mit aufgelösten Escapes.
    pub fn text_value(&self) -> String {
        unescape_text(&self.value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Component {
    pub name: String,
    pub props: Vec<Property>,
    pub children: Vec<Component>,
}

impl Component {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_ascii_uppercase(), props: Vec::new(), children: Vec::new() }
    }

    pub fn prop(&self, name: &str) -> Option<&Property> {
        self.props.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn props_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Property> + 'a {
        self.props.iter().filter(move |p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.prop(name).map(|p| p.text_value())
    }

    /// Ersetzt alle Eigenschaften dieses Namens durch genau eine.
    /// Vorhandene unbekannte Parameter der alten Eigenschaft gehen dabei bewusst verloren,
    /// weil sich der Wert geändert hat (z. B. TZID passt nicht mehr).
    pub fn set(&mut self, prop: Property) {
        if let Some(pos) = self.props.iter().position(|p| p.name == prop.name) {
            self.props[pos] = prop;
            let name = self.props[pos].name.clone();
            let mut seen = false;
            self.props.retain(|p| {
                if p.name == name {
                    if seen {
                        return false;
                    }
                    seen = true;
                }
                true
            });
        } else {
            self.props.push(prop);
        }
    }

    /// Setzt einen Textwert nur, wenn er sich vom vorhandenen unterscheidet –
    /// so bleiben Parameter wie LANGUAGE oder ALTREP bei unverändertem Text erhalten.
    pub fn set_text(&mut self, name: &str, text: &str) {
        if self.text(name).as_deref() == Some(text) {
            return;
        }
        self.set(Property::text(name, text));
    }

    /// Setzt einen optionalen Text; leer oder `None` entfernt die Eigenschaft.
    pub fn set_opt_text(&mut self, name: &str, text: Option<&str>) {
        match text {
            Some(t) if !t.is_empty() => self.set_text(name, t),
            _ => self.remove(name),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.props.retain(|p| !p.name.eq_ignore_ascii_case(name));
    }

    pub fn push(&mut self, prop: Property) {
        self.props.push(prop);
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Component> + 'a {
        self.children.iter().filter(move |c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn to_ics(&self) -> String {
        let mut out = String::new();
        write_component(self, &mut out);
        out
    }
}

// ---------------------------------------------------------------- Parsen

/// Parst iCalendar-Text und liefert alle Komponenten der obersten Ebene
/// (normalerweise genau ein VCALENDAR).
pub fn parse(input: &str) -> Result<Vec<Component>, IcalError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(IcalError::TooLarge);
    }
    let lines = unfold(input)?;
    let mut stack: Vec<Component> = Vec::new();
    let mut roots = Vec::new();
    let mut count = 0usize;

    for (lineno, line) in lines {
        if line.trim().is_empty() {
            continue;
        }
        let prop = parse_line(&line).ok_or(IcalError::BadLine(lineno))?;
        if prop.name == "BEGIN" {
            count += 1;
            if count > MAX_COMPONENTS {
                return Err(IcalError::TooManyComponents);
            }
            if stack.len() >= MAX_DEPTH {
                return Err(IcalError::TooDeep);
            }
            stack.push(Component::new(prop.value.trim()));
        } else if prop.name == "END" {
            let name = prop.value.trim().to_ascii_uppercase();
            let Some(comp) = stack.pop() else {
                return Err(IcalError::UnexpectedEnd(lineno, name));
            };
            if comp.name != name {
                return Err(IcalError::UnexpectedEnd(lineno, name));
            }
            if let Some(parent) = stack.last_mut() {
                parent.children.push(comp);
            } else {
                roots.push(comp);
            }
        } else if let Some(cur) = stack.last_mut() {
            cur.props.push(prop);
        }
        // Eigenschaften außerhalb jeder Komponente werden ignoriert.
    }
    if let Some(c) = stack.pop() {
        return Err(IcalError::Unterminated(c.name));
    }
    if roots.is_empty() {
        return Err(IcalError::Empty);
    }
    Ok(roots)
}

/// Parst genau ein VCALENDAR.
pub fn parse_calendar(input: &str) -> Result<Component, IcalError> {
    let roots = parse(input)?;
    roots
        .into_iter()
        .find(|c| c.name == "VCALENDAR")
        .ok_or(IcalError::Empty)
}

fn unfold(input: &str) -> Result<Vec<(usize, String)>, IcalError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut out: Vec<(usize, String)> = Vec::new();
    for (i, raw) in input.split('\n').enumerate() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !out.is_empty() {
            let last = out.last_mut().unwrap();
            last.1.push_str(&raw[1..]);
            if last.1.len() > MAX_LINE_BYTES {
                return Err(IcalError::LineTooLong(last.0));
            }
        } else {
            if raw.len() > MAX_LINE_BYTES {
                return Err(IcalError::LineTooLong(i + 1));
            }
            out.push((i + 1, raw.to_string()));
        }
    }
    Ok(out)
}

fn parse_line(line: &str) -> Option<Property> {
    // name *(";" param) ":" value  – Doppelpunkte in Parameterwerten in Anführungszeichen beachten.
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] != b';' && bytes[i] != b':' {
        i += 1;
    }
    if i == 0 || i >= bytes.len() {
        return None;
    }
    let name = line[..i].trim().to_ascii_uppercase();
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let mut params = Vec::new();
    while i < bytes.len() && bytes[i] == b';' {
        i += 1;
        let start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b';' && bytes[i] != b':' {
            i += 1;
        }
        let pname = line[start..i].trim().to_ascii_uppercase();
        let mut values = Vec::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            loop {
                let v;
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                    let s = i;
                    while i < bytes.len() && bytes[i] != b'"' {
                        i += 1;
                    }
                    if i >= bytes.len() {
                        return None;
                    }
                    v = line[s..i].to_string();
                    i += 1;
                } else {
                    let s = i;
                    while i < bytes.len() && bytes[i] != b',' && bytes[i] != b';' && bytes[i] != b':' {
                        i += 1;
                    }
                    v = line[s..i].to_string();
                }
                values.push(v);
                if i < bytes.len() && bytes[i] == b',' {
                    i += 1;
                    continue;
                }
                break;
            }
        }
        if !pname.is_empty() {
            params.push(Param { name: pname, values });
            if params.len() > MAX_PARAMS {
                return None;
            }
        }
    }
    if i >= bytes.len() || bytes[i] != b':' {
        return None;
    }
    Some(Property { name, params, value: line[i + 1..].to_string() })
}

// ---------------------------------------------------------------- Schreiben

fn write_component(c: &Component, out: &mut String) {
    fold_into(&format!("BEGIN:{}", c.name), out);
    for p in &c.props {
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
        // Zeilenumbrüche im Rohwert wären ein Format-Bruch: sicherheitshalber maskieren.
        line.push_str(&p.value.replace("\r\n", "\\n").replace('\n', "\\n").replace('\r', ""));
        fold_into(&line, out);
    }
    for ch in &c.children {
        write_component(ch, out);
    }
    fold_into(&format!("END:{}", c.name), out);
}

/// Faltet nach 75 Oktetts, ohne UTF-8-Zeichen zu zerschneiden.
fn fold_into(line: &str, out: &mut String) {
    let mut width = 0usize;
    let mut first = true;
    for ch in line.chars() {
        let len = ch.len_utf8();
        let limit = if first { 75 } else { 74 };
        if width + len > limit {
            out.push_str("\r\n ");
            width = 0;
            first = false;
        }
        out.push(ch);
        width += len;
    }
    out.push_str("\r\n");
}

// ---------------------------------------------------------------- Text

pub fn escape_text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => o.push_str("\\\\"),
            ';' => o.push_str("\\;"),
            ',' => o.push_str("\\,"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            c => o.push(c),
        }
    }
    o
}

pub fn unescape_text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(ch) = it.next() {
        if ch == '\\' {
            match it.next() {
                Some('n') | Some('N') => o.push('\n'),
                Some(c) => o.push(c),
                None => o.push('\\'),
            }
        } else {
            o.push(ch);
        }
    }
    o
}

/// Teilt eine Werteliste (z. B. CATEGORIES) an unmaskierten Kommas.
pub fn split_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for ch in raw.chars() {
        if esc {
            cur.push('\\');
            cur.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == ',' {
            out.push(unescape_text(&cur));
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() || !out.is_empty() {
        out.push(unescape_text(&cur));
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

// ---------------------------------------------------------------- Datum/Zeit

/// Ein iCalendar-Zeitwert in seiner ursprünglichen Form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum IcalTime {
    /// Ganztägig (VALUE=DATE)
    Date(NaiveDate),
    /// „Schwebende“ Ortszeit ohne Zeitzone
    Floating(NaiveDateTime),
    /// UTC (endet auf Z)
    Utc(DateTime<Utc>),
    /// Ortszeit in einer benannten Zeitzone
    Zoned(NaiveDateTime, String),
}

impl IcalTime {
    pub fn is_date(&self) -> bool {
        matches!(self, IcalTime::Date(_))
    }

    pub fn from_property(p: &Property) -> Result<Self, IcalError> {
        let v = p.value.trim();
        let is_date = p.param("VALUE").is_some_and(|x| x.eq_ignore_ascii_case("DATE")) || v.len() == 8;
        if is_date {
            return parse_date(v).map(IcalTime::Date);
        }
        if let Some(stripped) = v.strip_suffix('Z').or_else(|| v.strip_suffix('z')) {
            let ndt = parse_datetime(stripped)?;
            return Ok(IcalTime::Utc(Utc.from_utc_datetime(&ndt)));
        }
        let ndt = parse_datetime(v)?;
        match p.param("TZID") {
            Some(tz) if !tz.is_empty() => Ok(IcalTime::Zoned(ndt, tz.to_string())),
            _ => Ok(IcalTime::Floating(ndt)),
        }
    }

    pub fn to_property(&self, name: &str) -> Property {
        match self {
            IcalTime::Date(d) => Property::new(name, d.format("%Y%m%d").to_string()).with_param("VALUE", "DATE"),
            IcalTime::Floating(n) => Property::new(name, n.format("%Y%m%dT%H%M%S").to_string()),
            IcalTime::Utc(u) => Property::new(name, u.format("%Y%m%dT%H%M%SZ").to_string()),
            IcalTime::Zoned(n, tz) => {
                Property::new(name, n.format("%Y%m%dT%H%M%S").to_string()).with_param("TZID", tz)
            }
        }
    }

    /// Wandelt in einen absoluten Zeitpunkt. Ganztägige und schwebende Werte
    /// werden in der angegebenen Standard-Zeitzone (normalerweise Ortszeit) gedeutet.
    pub fn to_utc(&self, default_tz: &chrono_tz::Tz) -> DateTime<Utc> {
        match self {
            IcalTime::Date(d) => local_to_utc(default_tz, d.and_time(NaiveTime::MIN)),
            IcalTime::Floating(n) => local_to_utc(default_tz, *n),
            IcalTime::Utc(u) => *u,
            IcalTime::Zoned(n, tz) => local_to_utc(&resolve_tz(tz).unwrap_or(*default_tz), *n),
        }
    }

    /// Lokale Darstellung in der Zielzeitzone.
    pub fn to_tz(&self, tz: &chrono_tz::Tz) -> DateTime<chrono_tz::Tz> {
        match self {
            IcalTime::Date(d) => local_to_tz(tz, d.and_time(NaiveTime::MIN)),
            IcalTime::Floating(n) => local_to_tz(tz, *n),
            _ => self.to_utc(tz).with_timezone(tz),
        }
    }

    pub fn date(&self, tz: &chrono_tz::Tz) -> NaiveDate {
        match self {
            IcalTime::Date(d) => *d,
            _ => self.to_tz(tz).date_naive(),
        }
    }

    /// Verschiebt um eine Dauer und behält die Form bei.
    pub fn add(&self, d: Duration) -> IcalTime {
        match self {
            IcalTime::Date(x) => IcalTime::Date(*x + Duration::days(d.num_days())),
            IcalTime::Floating(n) => IcalTime::Floating(*n + d),
            IcalTime::Utc(u) => IcalTime::Utc(*u + d),
            IcalTime::Zoned(n, tz) => IcalTime::Zoned(*n + d, tz.clone()),
        }
    }
}

/// Lokale Zeit in UTC umwandeln; bei Zeitumstellungs-Lücken wird nach vorn verschoben.
pub fn local_to_utc(tz: &chrono_tz::Tz, n: NaiveDateTime) -> DateTime<Utc> {
    local_to_tz(tz, n).with_timezone(&Utc)
}

pub fn local_to_tz(tz: &chrono_tz::Tz, n: NaiveDateTime) -> DateTime<chrono_tz::Tz> {
    use chrono::LocalResult;
    match tz.from_local_datetime(&n) {
        LocalResult::Single(d) => d,
        LocalResult::Ambiguous(a, _) => a,
        LocalResult::None => {
            // Lücke (Sommerzeit-Beginn): eine Stunde später ist eindeutig.
            match tz.from_local_datetime(&(n + Duration::hours(1))) {
                LocalResult::Single(d) | LocalResult::Ambiguous(d, _) => d,
                LocalResult::None => tz.from_utc_datetime(&n),
            }
        }
    }
}

pub fn parse_date(v: &str) -> Result<NaiveDate, IcalError> {
    NaiveDate::parse_from_str(v.get(..8).unwrap_or(v), "%Y%m%d").map_err(|_| IcalError::BadValue(v.to_string()))
}

pub fn parse_datetime(v: &str) -> Result<NaiveDateTime, IcalError> {
    NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M"))
        .map_err(|_| IcalError::BadValue(v.to_string()))
}

/// Löst einen TZID-Namen auf: IANA-Namen, Präfixe wie „/mozilla.org/…/“ und
/// gängige Windows-Namen (Outlook/Exchange).
pub fn resolve_tz(name: &str) -> Option<chrono_tz::Tz> {
    let mut n = name.trim().trim_matches('"');
    if let Ok(tz) = n.parse::<chrono_tz::Tz>() {
        return Some(tz);
    }
    // „/freeassociation.sourceforge.net/Tzfile/Europe/Berlin“ u. ä.
    while let Some(pos) = n.find('/') {
        if let Ok(tz) = n.parse::<chrono_tz::Tz>() {
            return Some(tz);
        }
        n = &n[pos + 1..];
    }
    if let Ok(tz) = n.parse::<chrono_tz::Tz>() {
        return Some(tz);
    }
    windows_tz(name)
}

fn windows_tz(name: &str) -> Option<chrono_tz::Tz> {
    use chrono_tz::Tz::*;
    let n = name.trim();
    let tz = match n {
        "W. Europe Standard Time" | "W. Europe Daylight Time" => Europe__Berlin,
        "Central Europe Standard Time" => Europe__Budapest,
        "Central European Standard Time" => Europe__Warsaw,
        "Romance Standard Time" => Europe__Paris,
        "GMT Standard Time" => Europe__London,
        "Greenwich Standard Time" => Atlantic__Reykjavik,
        "E. Europe Standard Time" => Europe__Chisinau,
        "FLE Standard Time" => Europe__Kyiv,
        "GTB Standard Time" => Europe__Bucharest,
        "Russian Standard Time" => Europe__Moscow,
        "Turkey Standard Time" => Europe__Istanbul,
        "Eastern Standard Time" => America__New_York,
        "Central Standard Time" => America__Chicago,
        "Mountain Standard Time" => America__Denver,
        "Pacific Standard Time" => America__Los_Angeles,
        "UTC" | "Coordinated Universal Time" | "GMT" => UTC,
        "China Standard Time" => Asia__Shanghai,
        "Tokyo Standard Time" => Asia__Tokyo,
        "India Standard Time" => Asia__Kolkata,
        "AUS Eastern Standard Time" => Australia__Sydney,
        _ => return None,
    };
    Some(tz)
}

/// Dauer nach RFC 5545 (z. B. `-PT15M`, `P1D`, `P1W`).
pub fn parse_duration(v: &str) -> Result<Duration, IcalError> {
    let err = || IcalError::BadValue(v.to_string());
    let s = v.trim();
    let (neg, s) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else {
        (false, s.strip_prefix('+').unwrap_or(s))
    };
    let s = s.strip_prefix('P').ok_or_else(err)?;
    let mut total = Duration::zero();
    let mut num = String::new();
    let mut in_time = false;
    let mut any = false;
    for ch in s.chars() {
        match ch {
            '0'..='9' => num.push(ch),
            'T' => in_time = true,
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().map_err(|_| err())?;
                if n > 1_000_000 {
                    return Err(err());
                }
                num.clear();
                any = true;
                total += match (ch, in_time) {
                    ('W', _) => Duration::weeks(n),
                    ('D', _) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return Err(err()),
                };
            }
            _ => return Err(err()),
        }
    }
    if !any || !num.is_empty() {
        return Err(err());
    }
    Ok(if neg { -total } else { total })
}

pub fn format_duration(d: Duration) -> String {
    let neg = d < Duration::zero();
    let mut secs = d.num_seconds().abs();
    let mut out = String::from(if neg { "-P" } else { "P" });
    if secs == 0 {
        return "PT0S".into();
    }
    let days = secs / 86_400;
    secs %= 86_400;
    if days > 0 {
        if days % 7 == 0 && secs == 0 {
            out.push_str(&format!("{}W", days / 7));
            return out;
        }
        out.push_str(&format!("{days}D"));
    }
    if secs > 0 {
        out.push('T');
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            out.push_str(&format!("{h}H"));
        }
        if m > 0 {
            out.push_str(&format!("{m}M"));
        }
        if s > 0 {
            out.push_str(&format!("{s}S"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//DE\r\nBEGIN:VEVENT\r\nUID:abc\r\nDTSTART;TZID=Europe/Berlin:20261222T150000\r\nDTEND;TZID=Europe/Berlin:20261222T154500\r\nSUMMARY:Zahnarzt\\, Dr. Keller\r\nDESCRIPTION:Zeile 1\\nZeile 2\r\nX-UNBEKANNT;X-PARAM=\"a:b\":wert\r\nATTENDEE;CN=\"Lea, M.\";PARTSTAT=ACCEPTED:mailto:lea@example.org\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn roundtrip_lossless() {
        let cal = parse_calendar(SAMPLE).unwrap();
        let out = cal.to_ics();
        let again = parse_calendar(&out).unwrap();
        assert_eq!(cal, again);
        let ev = &cal.children[0];
        assert_eq!(ev.text("SUMMARY").unwrap(), "Zahnarzt, Dr. Keller");
        assert_eq!(ev.text("DESCRIPTION").unwrap(), "Zeile 1\nZeile 2");
        assert_eq!(ev.prop("X-UNBEKANNT").unwrap().param("X-PARAM"), Some("a:b"));
        assert_eq!(ev.prop("ATTENDEE").unwrap().param("CN"), Some("Lea, M."));
        assert_eq!(ev.children[0].name, "VALARM");
    }

    #[test]
    fn folding_utf8() {
        let mut c = Component::new("VEVENT");
        let long = "Ä".repeat(200);
        c.push(Property::text("SUMMARY", &long));
        let s = c.to_ics();
        for line in s.split("\r\n") {
            assert!(line.len() <= 75, "Zeile zu lang: {}", line.len());
        }
        let back = parse(&s).unwrap();
        assert_eq!(back[0].text("SUMMARY").unwrap(), long);
    }

    #[test]
    fn limits() {
        let deep = "BEGIN:A\n".repeat(20) + &"END:A\n".repeat(20);
        assert_eq!(parse(&deep), Err(IcalError::TooDeep));
        assert!(matches!(parse("BEGIN:VCALENDAR\nEND:VEVENT\n"), Err(IcalError::UnexpectedEnd(..))));
        assert!(matches!(parse("BEGIN:VCALENDAR\n"), Err(IcalError::Unterminated(_))));
        let big = "X".repeat(MAX_INPUT_BYTES + 1);
        assert_eq!(parse(&big), Err(IcalError::TooLarge));
    }

    #[test]
    fn times() {
        let p = Property::new("DTSTART", "20261224").with_param("VALUE", "DATE");
        assert!(IcalTime::from_property(&p).unwrap().is_date());
        let p = Property::new("DTSTART", "20261224T100000Z");
        assert!(matches!(IcalTime::from_property(&p).unwrap(), IcalTime::Utc(_)));
        let p = Property::new("DTSTART", "20261224T100000").with_param("TZID", "W. Europe Standard Time");
        let t = IcalTime::from_property(&p).unwrap();
        assert_eq!(t.to_utc(&chrono_tz::UTC).format("%H").to_string(), "09");
        assert_eq!(resolve_tz("/mozilla.org/20050126_1/Europe/Berlin"), Some(chrono_tz::Europe::Berlin));
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("-PT15M").unwrap(), -Duration::minutes(15));
        assert_eq!(parse_duration("P1DT2H").unwrap(), Duration::hours(26));
        assert_eq!(parse_duration("P2W").unwrap(), Duration::days(14));
        assert!(parse_duration("P").is_err());
        assert!(parse_duration("PT5X").is_err());
        assert_eq!(format_duration(-Duration::minutes(15)), "-PT15M");
        assert_eq!(format_duration(Duration::days(7)), "P1W");
        assert_eq!(format_duration(Duration::hours(26)), "P1DT2H");
    }

    #[test]
    fn list_split() {
        assert_eq!(split_list("Arbeit,Privat\\,Familie, X"), vec!["Arbeit", "Privat,Familie", "X"]);
    }
}
