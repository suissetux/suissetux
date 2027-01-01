// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppStream-Daten von Flathub (XML)
use crate::{dep11::lizenz, katalog::{Angebot, App, Bereich, Bild, FLATHUB, Format, schluessel}, text};
use quick_xml::{Reader, events::{BytesStart, Event}};
use std::path::PathBuf;

fn wert(e: &BytesStart, name: &str) -> Option<String> { e.attributes().flatten().find(|a| a.key.as_ref() == name).map(|a| a.value.replace("&amp;", "&")) }
/// 3 = gewünschte Sprache, 1 = ohne Angabe, 0 = fremd
fn passt(e: &BytesStart, s: &str) -> u8 { match wert(e, "xml:lang") { None => 1, Some(l) if l == s => 3, Some(l) if l.split(['-', '_']).next() == Some(s) => 2, _ => 0 } }

#[derive(Default)]
struct Bau { art: String, kennung: String, name: (u8, String), kurz: (u8, String), text: (u8, String), hersteller: String, gruppe: String, lizenz: String, webseite: String, kategorien: Vec<String>, worte: Vec<String>, bilder: Vec<Bild>, foto: Vec<(u32, bool, String)>, version: String, start: String, geprueft: bool, symbol: bool, bundle: bool }

pub fn lesen(xml: &str, sprache: &str) -> Vec<App> {
    let mut r = Reader::from_str(xml);
    r.config_mut().check_end_names = false;
    let mut aus = Vec::new();
    let (mut b, mut sammelt) = (Bau::default(), false);
    // Offene Marken innerhalb einer Komponente; die erste bestimmt, worum es geht
    let mut weg: Vec<String> = Vec::new();
    let mut inhalt = String::new();
    // Güte der Sprache an der äusseren und an der innersten Marke
    let (mut aussen, mut guete) = (1u8, 1u8);
    let mut angabe = (0u32, false, String::new());
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let n = e.name().as_ref().to_string();
                if n == "component" { b = Bau { art: wert(&e, "type").unwrap_or_default(), ..Default::default() }; weg.clear(); continue }
                guete = passt(&e, sprache);
                if weg.is_empty() {
                    aussen = guete;
                    if n == "description" { sammelt = guete > b.text.0; if sammelt { b.text = (guete, String::new()) } }
                    if n == "icon" { b.symbol |= wert(&e, "type").as_deref() == Some("cached") && wert(&e, "width").as_deref() == Some("128") }
                    if n == "url" { angabe.2 = wert(&e, "type").unwrap_or_default() }
                } else if weg[0] == "description" {
                    if sammelt && (n == "p" || n == "li") { b.text.1 += &format!("<{n}>") }
                } else {
                    if n == "image" { angabe.0 = wert(&e, "width").and_then(|w| w.parse().ok()).unwrap_or(0); angabe.1 = wert(&e, "type").as_deref() == Some("source") }
                    if n == "value" { angabe.2 = wert(&e, "key").unwrap_or_default() }
                    if n == "release" && b.version.is_empty() { b.version = wert(&e, "version").unwrap_or_default() }
                }
                inhalt.clear();
                weg.push(n);
            }
            Ok(Event::Empty(e)) => if e.name().as_ref() == "release" && b.version.is_empty() { b.version = wert(&e, "version").unwrap_or_default() },
            Ok(Event::Text(t)) => {
                let t: &str = t.as_ref();
                if weg.first().is_some_and(|w| w == "description") { if sammelt { b.text.1 += t } } else { inhalt += t }
            }
            Ok(Event::GeneralRef(e)) => {
                let z = match e.as_ref() { "lt" => "<".into(), "gt" => ">".into(), "quot" => "\"".into(), "apos" => "'".into(), "amp" => "&".into(), _ => e.resolve_char_ref().ok().flatten().map(String::from).unwrap_or_default() };
                if weg.first().is_some_and(|w| w == "description") {
                    // Hier folgt noch das Entfernen der Auszeichnungen, also wieder verpacken
                    if sammelt { b.text.1 += &z.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
                } else { inhalt += &z }
            }
            Ok(Event::End(e)) => {
                let n = e.name().as_ref().to_string();
                if n == "component" { if let Some(a) = app(std::mem::take(&mut b)) { aus.push(a) } weg.clear(); continue }
                match (weg.first().map_or("", String::as_str), n.as_str()) {
                    ("description", "p" | "li") if sammelt => b.text.1 += &format!("</{n}>"),
                    ("id", _) => b.kennung = inhalt.trim().into(),
                    ("name", _) if guete > b.name.0 => b.name = (guete, inhalt.clone()),
                    ("summary", _) if guete > b.kurz.0 => b.kurz = (guete, inhalt.clone()),
                    ("developer", "name") if guete > 0 && (b.hersteller.is_empty() || guete > 1) => b.hersteller = inhalt.clone(),
                    ("developer_name", _) if aussen > 0 && b.hersteller.is_empty() => b.hersteller = inhalt.clone(),
                    ("project_group", _) => b.gruppe = inhalt.clone(),
                    ("project_license", _) => b.lizenz = inhalt.clone(),
                    ("url", _) if angabe.2 == "homepage" => b.webseite = inhalt.clone(),
                    ("categories", "category") => b.kategorien.push(inhalt.trim().into()),
                    ("keywords", "keyword") if aussen > 0 && guete > 0 && b.worte.len() < 30 => b.worte.push(text::zeile(&inhalt, 40)),
                    ("launchable", _) if b.start.is_empty() => b.start = inhalt.trim().into(),
                    ("bundle", _) => b.bundle = inhalt.trim().starts_with("app/"),
                    ("screenshots", "image") if guete > 0 => b.foto.push((angabe.0, angabe.1, inhalt.trim().into())),
                    ("screenshots", "screenshot") => foto(&mut b),
                    (_, "value") if angabe.2 == "flathub::verification::verified" => b.geprueft = inhalt.trim() == "true",
                    _ => {}
                }
                weg.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    aus
}

fn foto(b: &mut Bau) {
    let f = std::mem::take(&mut b.foto);
    let fertig: Vec<&(u32, bool, String)> = f.iter().filter(|x| !x.1).collect();
    let klein = fertig.iter().filter(|x| x.0 >= 600).min_by_key(|x| x.0).or_else(|| fertig.iter().max_by_key(|x| x.0)).map(|x| x.2.clone());
    let gross = fertig.iter().max_by_key(|x| x.0).map(|x| x.2.clone());
    if let (Some(klein), Some(gross)) = (klein, gross) && b.bilder.len() < 6 { b.bilder.push(Bild { klein, gross }) }
}

fn app(b: Bau) -> Option<App> {
    if !b.art.starts_with("desktop") || !b.bundle { return None }
    let id = b.kennung.strip_suffix(".desktop").filter(|_| b.start.trim_end_matches(".desktop") != b.kennung).unwrap_or(&b.kennung).to_string();
    if !crate::namen::flatpak(&id) { return None }
    Some(App {
        id: schluessel(&id),
        name: text::zeile(&b.name.1, 80),
        kurz: text::zeile(&b.kurz.1, 160),
        text: text::absaetze(&b.text.1),
        hersteller: text::zeile(if b.hersteller.is_empty() { &b.gruppe } else { &b.hersteller }, 80),
        lizenz: lizenz(&b.lizenz),
        webseite: text::webadresse(&b.webseite).unwrap_or_default(),
        bereiche: Bereich::aus(b.kategorien.iter().map(String::as_str)),
        worte: b.worte,
        bilder: b.bilder,
        symbol: String::new(),
        angebote: vec![Angebot {
            version: text::zeile(&b.version, 40),
            start: if b.start.is_empty() { id.clone() } else { b.start.trim_end_matches(".desktop").into() },
            bild: b.symbol.then(|| PathBuf::from(FLATHUB).join("icons/128x128").join(format!("{}.png", b.kennung))),
            geprueft: b.geprueft,
            quelle: "flathub".into(),
            ..Angebot::neu(Format::Flatpak, &id)
        }],
        such: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROBE: &str = r#"<components><component type="desktop-application"><id>org.videolan.VLC</id><name>VLC</name><name xml:lang="de">VLC de</name><name xml:lang="fr">x</name><summary>Player &amp; more</summary>
<description><p>One</p><ul><li>a</li></ul></description><description xml:lang="fr"><p>Un</p></description><description xml:lang="de"><p>Eins &lt;b&gt;</p><ul><li>b</li></ul></description><developer><name>Video&lt;LAN</name></developer><project_license>GPL-2.0+</project_license>
<icon height="128" type="cached" width="128">org.videolan.VLC.png</icon><url type="homepage">https://v.org</url><url type="donation">https://no</url><categories><category>AudioVideo</category></categories>
<launchable type="desktop-id">org.videolan.VLC.desktop</launchable><screenshots><screenshot type="default"><image type="source">https://o</image><image type="thumbnail" width="224">https://k</image><image type="thumbnail" width="752">https://m</image></screenshot></screenshots>
<releases><release version="3.0.23" timestamp="1"><description><p>neu</p></description></release><release version="3.0.22"/></releases><bundle type="flatpak" runtime="x">app/org.videolan.VLC/x86_64/stable</bundle><custom><value key="flathub::verification::verified">true</value></custom></component>
<component type="addon"><id>a.b.C</id><name>n</name><bundle type="flatpak">runtime/a/b/c</bundle></component></components>"#;
    #[test]
    fn liest_xml() {
        let v = lesen(PROBE, "de");
        assert_eq!(v.len(), 1);
        let a = &v[0];
        assert_eq!((a.id.as_str(), a.name.as_str(), a.kurz.as_str(), a.hersteller.as_str(), a.webseite.as_str()), ("org.videolan.vlc", "VLC de", "Player & more", "Video<LAN", "https://v.org"));
        assert_eq!(a.text, ["Eins <b>", "•  b"]);
        assert_eq!(a.bilder, [Bild { klein: "https://m".into(), gross: "https://m".into() }]);
        assert_eq!((a.angebote[0].version.as_str(), a.angebote[0].geprueft, a.angebote[0].paket.as_str()), ("3.0.23", true, "org.videolan.VLC"));
        assert_eq!(lesen(PROBE, "it")[0].text, ["One", "•  a"]);
        assert!(lesen("<components><component", "de").is_empty());
    }
}
