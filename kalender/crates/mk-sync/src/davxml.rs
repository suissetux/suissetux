// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Kleiner, sicherer XML-Leser für WebDAV/CalDAV-Antworten.
//!
//! - Namensräume werden aufgelöst; Präfixe sind beliebig (Nextcloud, Radicale, Baïkal …).
//! - Keine DTD, keine externen oder eigenen Entitäten (nur die fünf vordefinierten und
//!   Zeichenreferenzen) → kein XXE und keine „Billion Laughs“.
//! - Begrenzte Tiefe und Elementzahl (Schutz vor Speicher-DoS); die Größe begrenzt bereits
//!   `http::body_limited`.

use mk_core::i18n::{Tx, tf};
use anyhow::{Result, anyhow, bail};
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

pub const NS_DAV: &str = "DAV:";
pub const NS_CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub const NS_APPLE: &str = "http://apple.com/ns/ical/";
pub const NS_CS: &str = "http://calendarserver.org/ns/";
pub const NS_NC: &str = "http://nextcloud.org/ns";

const MAX_DEPTH: usize = 64;
const MAX_ELEMENTS: usize = 2_000_000;

/// Ein XML-Element mit aufgelöstem Namensraum.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Element {
    pub ns: String,
    pub name: String,
    pub children: Vec<Element>,
    pub text: String,
    /// Attribute ohne Namensraum (lokaler Name, Wert), z. B. `name` bei `<C:comp name="VTODO"/>`.
    pub attrs: Vec<(String, String)>,
}

impl Element {
    pub fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }

    pub fn child(&self, ns: &str, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.is(ns, name))
    }

    pub fn children_named<'a>(&'a self, ns: &'a str, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.is(ns, name))
    }

    /// Text des Elements (getrimmt).
    pub fn text(&self) -> &str {
        self.text.trim()
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Text eines Kindelements.
    pub fn child_text(&self, ns: &str, name: &str) -> Option<&str> {
        self.child(ns, name).map(|c| c.text())
    }
}

fn predefined_entity(name: &str) -> Option<char> {
    Some(match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "apos" => '\'',
        "quot" => '"',
        _ => return None,
    })
}

fn attrs_of(e: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for a in e.attributes().with_checks(true) {
        let a = a.map_err(|e| anyhow!(tf!(XmlBadE, e)))?;
        let key = a.key.into_inner();
        if key == "xmlns" || key.starts_with("xmlns:") || out.len() >= 32 {
            continue;
        }
        let local = key.rsplit(':').next().unwrap_or(key).to_string();
        let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.into_owned()).unwrap_or_default();
        out.push((local, v));
    }
    Ok(out)
}

/// Liest ein XML-Dokument und liefert das Wurzelelement.
pub fn parse(input: &str) -> Result<Element> {
    let mut reader = NsReader::from_str(input);
    let mut stack: Vec<Element> = Vec::new();
    let mut count = 0usize;
    let bad = |e: quick_xml::Error| anyhow!(tf!(XmlBadE, e));
    loop {
        let (res, ev) = reader.read_resolved_event().map_err(bad)?;
        let ns = match &res {
            ResolveResult::Bound(n) => n.into_inner().to_string(),
            _ => String::new(),
        };
        match ev {
            Event::Start(e) => {
                count += 1;
                if count > MAX_ELEMENTS || stack.len() >= MAX_DEPTH {
                    bail!(Tx::XmlTooBig.s());
                }
                stack.push(Element { ns, name: e.local_name().into_inner().to_string(), attrs: attrs_of(&e)?, ..Default::default() });
            }
            Event::Empty(e) => {
                count += 1;
                if count > MAX_ELEMENTS || stack.len() >= MAX_DEPTH {
                    bail!(Tx::XmlTooBig.s());
                }
                let el = Element { ns, name: e.local_name().into_inner().to_string(), attrs: attrs_of(&e)?, ..Default::default() };
                match stack.last_mut() {
                    Some(p) => p.children.push(el),
                    None => return Ok(el),
                }
            }
            Event::End(_) => {
                let el = stack.pop().ok_or_else(|| anyhow!(Tx::XmlBad.s()))?;
                match stack.last_mut() {
                    Some(p) => p.children.push(el),
                    None => return Ok(el),
                }
            }
            Event::Text(t) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(&t.xml10_content());
                }
            }
            Event::CData(t) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                let ch = if r.is_char_ref() {
                    r.resolve_char_ref().ok().flatten()
                } else {
                    predefined_entity(&r.xml10_content())
                };
                // Unbekannte Entitäten werden bewusst ignoriert (keine DTD-Auswertung).
                if let (Some(cur), Some(ch)) = (stack.last_mut(), ch) {
                    cur.text.push(ch);
                }
            }
            Event::Eof => bail!(Tx::XmlShort.s()),
            // Kommentare, Deklaration, Verarbeitungsanweisungen und DOCTYPE werden ignoriert.
            _ => {}
        }
    }
}

/// XML-Sonderzeichen für Text- und Attributinhalte maskieren.
pub fn escape(s: &str) -> String {
    quick_xml::escape::escape(s).into_owned()
}

/// Ein `response`-Element aus einer `multistatus`-Antwort.
#[derive(Debug, Clone, Default)]
pub struct DavResponse {
    pub href: String,
    /// Status auf Ebene der Antwort (z. B. 404 bei gelöschten Einträgen im sync-collection-Bericht).
    pub status: Option<u16>,
    /// (Status, Eigenschaften) je `propstat`.
    pub propstats: Vec<(u16, Vec<Element>)>,
}

impl DavResponse {
    /// Eigenschaft mit erfolgreichem Status (2xx).
    pub fn prop(&self, ns: &str, name: &str) -> Option<&Element> {
        self.propstats
            .iter()
            .filter(|(s, _)| (200..300).contains(s))
            .flat_map(|(_, p)| p.iter())
            .find(|e| e.is(ns, name))
    }

    pub fn prop_text(&self, ns: &str, name: &str) -> Option<String> {
        self.prop(ns, name).map(|e| e.text().to_string()).filter(|s| !s.is_empty())
    }

    /// `href`-Kindelement einer Eigenschaft (z. B. current-user-principal).
    pub fn prop_href(&self, ns: &str, name: &str) -> Option<String> {
        self.prop(ns, name).and_then(|e| e.child_text(NS_DAV, "href")).map(str::to_string).filter(|s| !s.is_empty())
    }

    /// Gilt die Antwort als „nicht vorhanden“ (404/410)?
    pub fn is_gone(&self) -> bool {
        matches!(self.status, Some(404 | 410))
    }
}

/// Liest „HTTP/1.1 200 OK“ → 200.
pub fn parse_status(s: &str) -> Option<u16> {
    s.split_whitespace().nth(1).and_then(|c| c.parse().ok())
}

/// Ausgewertete `multistatus`-Antwort.
#[derive(Debug, Clone, Default)]
pub struct Multistatus {
    pub responses: Vec<DavResponse>,
    pub sync_token: Option<String>,
}

pub fn parse_multistatus(input: &str) -> Result<Multistatus> {
    let root = parse(input)?;
    if !root.is(NS_DAV, "multistatus") {
        bail!(Tx::XmlNoMulti.s());
    }
    let mut ms = Multistatus { sync_token: root.child_text(NS_DAV, "sync-token").map(str::to_string).filter(|s| !s.is_empty()), ..Default::default() };
    for r in root.children_named(NS_DAV, "response") {
        let Some(href) = r.child_text(NS_DAV, "href") else { continue };
        let mut resp = DavResponse { href: href.to_string(), status: r.child_text(NS_DAV, "status").and_then(parse_status), propstats: Vec::new() };
        for ps in r.children_named(NS_DAV, "propstat") {
            let status = ps.child_text(NS_DAV, "status").and_then(parse_status).unwrap_or(200);
            let props = ps.child(NS_DAV, "prop").map(|p| p.children.clone()).unwrap_or_default();
            resp.propstats.push((status, props));
        }
        ms.responses.push(resp);
    }
    Ok(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespaces_and_entities() {
        let x = r#"<?xml version="1.0"?>
<!DOCTYPE d [<!ENTITY boom "xxxxxxxx">]>
<x:multistatus xmlns:x="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/">
 <x:response><x:href>/dav/cal/a%20b/</x:href>
  <x:propstat><x:prop><x:displayname>A &amp; B &#x263A;&boom;</x:displayname><a:calendar-color>#FF2968FF</a:calendar-color></x:prop><x:status>HTTP/1.1 200 OK</x:status></x:propstat>
  <x:propstat><x:prop><x:getctag/></x:prop><x:status>HTTP/1.1 404 Not Found</x:status></x:propstat>
 </x:response>
 <x:sync-token>http://sabre.io/ns/sync/5</x:sync-token>
</x:multistatus>"#;
        let ms = parse_multistatus(x).unwrap();
        assert_eq!(ms.sync_token.as_deref(), Some("http://sabre.io/ns/sync/5"));
        let r = &ms.responses[0];
        assert_eq!(r.href, "/dav/cal/a%20b/");
        assert_eq!(r.prop_text(NS_DAV, "displayname").as_deref(), Some("A & B ☺"));
        assert_eq!(r.prop_text(NS_APPLE, "calendar-color").as_deref(), Some("#FF2968FF"));
        assert!(r.prop(NS_DAV, "getctag").is_none());
    }

    #[test]
    fn rejects_garbage_and_depth() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("kein xml").is_err());
        let deep = "<a>".repeat(100) + &"</a>".repeat(100);
        assert!(parse(&deep).is_err());
        assert!(parse_multistatus("<foo/>").is_err());
    }

    #[test]
    fn default_namespace_and_cdata() {
        let x = r#"<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><response><href>/x.ics</href><propstat><prop><C:calendar-data><![CDATA[BEGIN:VCALENDAR
END:VCALENDAR]]></C:calendar-data></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        let ms = parse_multistatus(x).unwrap();
        assert!(ms.responses[0].prop_text(NS_CALDAV, "calendar-data").unwrap().starts_with("BEGIN:VCALENDAR"));
    }
}
